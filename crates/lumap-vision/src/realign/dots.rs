//! Guard-spot selection, complementary dot patterns, and subpixel dot matching.

use super::{proj_per_cam, DotMatch, DotPatternConfig, GuardSpot};
use crate::{correspondence::Correspondence, features::polygon_area, Gray};
use lumap_core::geom::{Homography, Vec2};
use std::f64::consts::PI;

/// Selects ~24 well-read, matte, spatially spread guard spots across the scan (and named faces).
pub fn select_guard_spots(
    corr: &Correspondence,
    white: &Gray,
    black: &Gray,
    faces: &[(&str, &[[f64; 2]])],
    target_count: usize,
) -> Vec<GuardSpot> {
    select_guard_spots_with_gains(corr, white, black, faces, target_count, (1.0, 1.0))
}

/// Like [`select_guard_spots`], multiplying normalised `(white, black)` back by saved exposure
/// `gains = (white_gain, black_gain)` before rejecting clipped guard spots.
pub fn select_guard_spots_with_gains(
    corr: &Correspondence,
    white: &Gray,
    black: &Gray,
    faces: &[(&str, &[[f64; 2]])],
    target_count: usize,
    gains: (f64, f64),
) -> Vec<GuardSpot> {
    let ok_sz = white.width == corr.cam_w
        && white.height == corr.cam_h
        && black.width == corr.cam_w
        && black.height == corr.cam_h;
    if target_count == 0 || corr.cam_w < 16 || corr.cam_h < 16 || !ok_sz {
        return Vec::new();
    }
    let cands = gather_candidates(corr, white, black, gains);
    let (mut chosen, mut used) = (Vec::with_capacity(target_count), vec![false; cands.len()]);
    let p_area = f64::from(corr.proj_w.max(1)) * f64::from(corr.proj_h.max(1));
    for &(fid, poly) in faces {
        if chosen.len() >= target_count || poly.len() < 3 {
            continue;
        }
        let pv: Vec<Vec2> = poly.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        let q = if polygon_area(&pv) / p_area >= 0.05 {
            4
        } else {
            2
        };
        let quota = q.min(target_count - chosen.len());
        let pool: Vec<usize> = (0..cands.len())
            .filter(|&i| !used[i] && point_in_poly(cands[i].proj, poly))
            .collect();
        pick_farthest(&cands, &pool, quota, Some(fid), &mut used, &mut chosen);
    }
    let rest: Vec<usize> = (0..cands.len()).filter(|&i| !used[i]).collect();
    let rem = target_count.saturating_sub(chosen.len());
    pick_farthest(&cands, &rest, rem, None, &mut used, &mut chosen);
    chosen
}

fn sensor_level(normalised: u8, gain: f64) -> u8 {
    let g = if gain.is_finite() && gain > 0.0 {
        gain
    } else {
        1.0
    };
    (f64::from(normalised) * g).round().clamp(0.0, 255.0) as u8
}

fn gather_candidates(
    corr: &Correspondence,
    white: &Gray,
    black: &Gray,
    gains: (f64, f64),
) -> Vec<GuardSpot> {
    let step = (corr.cam_w.max(corr.cam_h) / 96).max(2) as usize;
    let margin = (corr.cam_w.min(corr.cam_h) / 24).clamp(4, 16);
    let (pw, ph, jump) = (
        f64::from(corr.proj_w),
        f64::from(corr.proj_h),
        4.0 * proj_per_cam(corr),
    );
    let (mx, my) = (pw * 0.03, ph * 0.03);
    let mut out = Vec::new();
    for y in (margin..corr.cam_h.saturating_sub(margin)).step_by(step) {
        for x in (margin..corr.cam_w.saturating_sub(margin)).step_by(step) {
            let idx = y as usize * corr.cam_w as usize + x as usize;
            let Some(proj) = corr.get(x, y) else {
                continue;
            };
            if proj.x < mx || proj.y < my || proj.x > pw - mx || proj.y > ph - my {
                continue;
            }
            let conf = corr.confidence.get(idx).copied().unwrap_or(0);
            let (band, wv) = (corr.band(idx), white.get(x, y));
            let sensor_wv = sensor_level(wv, gains.0);
            let sensor_bv = sensor_level(black.get(x, y), gains.1);
            let lift = sensor_wv.saturating_sub(sensor_bv);
            if conf < 80 || band > 2 || lift < 18 || sensor_wv > 248 || !corr.agrees(x, y, proj) {
                continue;
            }
            let mut max_w = 0u8;
            let ok = [(-1i64, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .all(|&(dx, dy)| {
                    let (nx, ny) = ((i64::from(x) + dx) as u32, (i64::from(y) + dy) as u32);
                    corr.get(nx, ny).is_some_and(|np| {
                        max_w = max_w.max(white.get(nx, ny).abs_diff(wv));
                        np.distance(proj) <= jump
                    })
                });
            if !ok || max_w > 28 {
                continue;
            }
            let q = ((f64::from(lift) / 200.0).min(1.0) * (f64::from(conf) / 255.0)
                / ((1.0 + 0.06 * f64::from(max_w)) * (1.0 + f64::from(band))))
            .clamp(0.0, 1.0);
            let cam = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            out.push(GuardSpot {
                proj,
                cam,
                face_id: None,
                quality: q,
            });
        }
    }
    out
}

fn pick_farthest(
    cands: &[GuardSpot],
    pool: &[usize],
    count: usize,
    face_id: Option<&str>,
    used: &mut [bool],
    chosen: &mut Vec<GuardSpot>,
) {
    for _ in 0..count {
        let sc = |idx: usize| {
            let d = chosen
                .iter()
                .map(|g| g.proj.distance(cands[idx].proj))
                .fold(1000.0, f64::min);
            d * (0.4 + 0.6 * cands[idx].quality)
        };
        let Some(idx) = pool
            .iter()
            .copied()
            .filter(|&i| !used[i])
            .max_by(|&a, &b| sc(a).total_cmp(&sc(b)))
        else {
            break;
        };
        used[idx] = true;
        let mut spot = cands[idx].clone();
        if let Some(fid) = face_id {
            spot.face_id = Some(fid.to_string());
        }
        chosen.push(spot);
    }
}

fn point_in_poly(p: Vec2, poly: &[[f64; 2]]) -> bool {
    let (mut inside, mut j) = (false, poly.len() - 1);
    for i in 0..poly.len() {
        let ((xi, yi), (xj, yj)) = ((poly[i][0], poly[i][1]), (poly[j][0], poly[j][1]));
        if ((yi > p.y) != (yj > p.y)) && (p.x < (xj - xi) * (p.y - yi) / (yj - yi + 1e-12) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Renders complementary dot-check projector patterns `(plus, minus)` for `spots`.
pub fn dot_patterns(
    proj_w: u32,
    proj_h: u32,
    spots: &[GuardSpot],
    config: &DotPatternConfig,
) -> (Gray, Gray) {
    if proj_w == 0 || proj_h == 0 {
        return (Gray::new(0, 0), Gray::new(0, 0));
    }
    let rad = if config.radius_proj > 0.5 {
        config.radius_proj
    } else {
        (f64::from(proj_w.max(proj_h)) / 120.0).clamp(5.0, 24.0)
    };
    let rc = rad.ceil() as i64;
    let mut alpha = vec![0.0f64; proj_w as usize * proj_h as usize];
    for s in spots {
        let (x0, y0) = (
            ((s.proj.x.floor() as i64) - rc).max(0) as u32,
            ((s.proj.y.floor() as i64) - rc).max(0) as u32,
        );
        let (x1, y1) = (
            ((s.proj.x.ceil() as i64) + rc + 1).min(i64::from(proj_w)) as u32,
            ((s.proj.y.ceil() as i64) + rc + 1).min(i64::from(proj_h)) as u32,
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let d = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5).distance(s.proj);
                if d <= rad {
                    let t = if d <= rad * 0.55 {
                        1.0
                    } else {
                        0.5 * (1.0 + (PI * (d - rad * 0.55) / (rad * 0.45)).cos())
                    };
                    let idx = y as usize * proj_w as usize + x as usize;
                    alpha[idx] = alpha[idx].max(t);
                }
            }
        }
    }
    let (bg, up, dn) = (
        f64::from(config.background),
        f64::from(config.high) - f64::from(config.background),
        f64::from(config.background) - f64::from(config.low),
    );
    let to_gray = |delta: f64| Gray {
        width: proj_w,
        height: proj_h,
        data: alpha
            .iter()
            .map(|&a| (bg + a * delta).round().clamp(0.0, 255.0) as u8)
            .collect(),
    };
    (to_gray(up), to_gray(-dn))
}

/// Detects guard dots in `(plus, minus)` within `reach_cam` of `cam_move(spot.cam)`.
pub fn detect_dot_matches(
    plus: &Gray,
    minus: &Gray,
    spots: &[GuardSpot],
    cam_move: &Homography,
    proj_per_cam: f64,
    reach_cam: u32,
) -> Vec<DotMatch> {
    let ok = plus.width == minus.width
        && plus.height == minus.height
        && plus.width >= 8
        && plus.height >= 8
        && plus.is_consistent()
        && minus.is_consistent();
    if !ok {
        return Vec::new();
    }
    let (w, h, wu, hu) = (
        plus.width,
        plus.height,
        plus.width as usize,
        plus.height as usize,
    );
    let diff: Vec<f32> = plus
        .data
        .iter()
        .zip(&minus.data)
        .map(|(&p, &m)| f32::from(p) - f32::from(m))
        .collect();
    let step = (w.max(h) / 48).max(1) as usize;
    let mut bg_vals = Vec::new();
    for y in (0..hu).step_by(step) {
        for x in (0..wu).step_by(step) {
            bg_vals.push(f64::from(diff[y * wu + x]));
        }
    }
    bg_vals.sort_by(f64::total_cmp);
    let g_bg = bg_vals.get(bg_vals.len() / 2).copied().unwrap_or(0.0);
    let r_cam = (6.0 / proj_per_cam.max(0.5)).round().clamp(2.0, 6.0);
    let blobs = extract_dot_blobs(&diff, w, h, g_bg, r_cam);
    match_spots_to_blobs(spots, &blobs, cam_move, f64::from(reach_cam))
}

fn box3_at(diff: &[f32], wu: usize, x: usize, y: usize) -> f64 {
    let mut s = 0.0f32;
    for dy in -1..=1isize {
        for dx in -1..=1isize {
            s += diff[(y as isize + dy) as usize * wu + (x as isize + dx) as usize];
        }
    }
    f64::from(s) / 9.0
}

fn extract_dot_blobs(diff: &[f32], w: u32, h: u32, g_bg: f64, r_cam: f64) -> Vec<(Vec2, f64)> {
    let (wu, hu, sep, rad) = (
        w as usize,
        h as usize,
        (r_cam * 2.2).ceil() as isize,
        r_cam.ceil() as i64 + 1,
    );
    let mut cands = Vec::new();
    for y in 2..hu.saturating_sub(2) {
        for x in 2..wu.saturating_sub(2) {
            let v = box3_at(diff, wu, x, y);
            if v - g_bg < 10.0 {
                continue;
            }
            let peak = (-1..=1isize).all(|dy| {
                (-1..=1isize).all(|dx| {
                    v >= box3_at(
                        diff,
                        wu,
                        (x as isize + dx) as usize,
                        (y as isize + dy) as usize,
                    )
                })
            });
            if !peak {
                continue;
            }
            let r_bg = ring_median(diff, w, h, x as u32, y as u32, r_cam);
            if v - r_bg >= 14.0 && f64::from(diff[y * wu + x]) - r_bg >= 12.0 {
                cands.push((v - r_bg, x, y, r_bg));
            }
        }
    }
    cands.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut kept, mut blobs) = (Vec::<(usize, usize)>::new(), Vec::new());
    for (strength, x, y, r_bg) in cands {
        if kept.iter().any(|&(kx, ky)| {
            (x as isize - kx as isize).abs() <= sep && (y as isize - ky as isize).abs() <= sep
        }) {
            continue;
        }
        kept.push((x, y));
        let floor = (f64::from(diff[y * wu + x]) - r_bg).max(1.0) * 0.25;
        let (mut sx, mut sy, mut sw) = (0.0, 0.0, 0.0);
        for yy in (y as i64 - rad).max(0)..=(y as i64 + rad).min(i64::from(h) - 1) {
            for xx in (x as i64 - rad).max(0)..=(x as i64 + rad).min(i64::from(w) - 1) {
                let val = f64::from(diff[yy as usize * wu + xx as usize]) - r_bg;
                if val >= floor {
                    sx += (xx as f64 + 0.5) * val;
                    sy += (yy as f64 + 0.5) * val;
                    sw += val;
                }
            }
        }
        let p = if sw > 0.0 {
            Vec2::new(sx / sw, sy / sw)
        } else {
            Vec2::new(x as f64 + 0.5, y as f64 + 0.5)
        };
        blobs.push((p, strength));
    }
    blobs
}

fn ring_median(diff: &[f32], w: u32, h: u32, cx: u32, cy: u32, r_cam: f64) -> f64 {
    let (ri, ro) = (r_cam.ceil() as i64 + 2, r_cam.ceil() as i64 + 6);
    let mut vals = Vec::with_capacity(25);
    for dy in [-ro, -ri, 0, ri, ro] {
        for dx in [-ro, -ri, 0, ri, ro] {
            let (x, y) = (i64::from(cx) + dx, i64::from(cy) + dy);
            if (dx.abs() >= ri || dy.abs() >= ri)
                && (0..i64::from(w)).contains(&x)
                && (0..i64::from(h)).contains(&y)
            {
                vals.push(f64::from(diff[y as usize * w as usize + x as usize]));
            }
        }
    }
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(f64::total_cmp);
    vals[vals.len() / 2]
}

fn match_spots_to_blobs(
    spots: &[GuardSpot],
    blobs: &[(Vec2, f64)],
    cam_move: &Homography,
    reach: f64,
) -> Vec<DotMatch> {
    let expected: Vec<Option<Vec2>> = spots.iter().map(|s| cam_move.map(s.cam)).collect();
    let tol = offset_tolerance(&expected);
    let mut pairs = Vec::new();
    for (si, exp) in expected.iter().enumerate() {
        let Some(exp) = *exp else {
            continue;
        };
        for (bi, &(pos, _)) in blobs.iter().enumerate() {
            let d = pos.distance(exp);
            if d <= reach {
                pairs.push((si, bi, pos - exp, d));
            }
        }
    }
    if pairs.is_empty() {
        return Vec::new();
    }
    let (mut seed, mut best_c) = (Vec2::ZERO, 0usize);
    for &(_, _, delta, _) in &pairs {
        let (mut c, mut sum) = (0usize, Vec2::ZERO);
        for &(_, _, o, _) in &pairs {
            if delta.distance(o) <= tol {
                c += 1;
                sum = sum + o;
            }
        }
        if c > best_c {
            (best_c, seed) = (c, sum.scale(1.0 / c as f64));
        }
    }
    pairs.sort_by(|a, b| {
        a.2.distance(seed)
            .total_cmp(&b.2.distance(seed))
            .then(a.3.total_cmp(&b.3))
    });
    let (mut su, mut bu, mut out) = (
        vec![false; spots.len()],
        vec![false; blobs.len()],
        Vec::new(),
    );
    for (si, bi, _, _) in pairs {
        if !su[si] && !bu[bi] {
            su[si] = true;
            bu[bi] = true;
            out.push(DotMatch {
                spot_index: si,
                proj: spots[si].proj,
                cam_now: blobs[bi].0,
                diff_strength: blobs[bi].1,
                face_id: spots[si].face_id.clone(),
            });
        }
    }
    out
}

/// How close two dots' offsets must be to count as one move of the picture: 14 camera pixels,
/// or a third of the usual distance between neighbouring dots where that is less (not under
/// 2). With dots closer than 14 pixels apart, a dot paired with its neighbour's blob counted
/// as the same move as its own, so the move was taken between the two and about half of the
/// dots were then paired with a neighbour's blob, in rooms where nothing had moved.
fn offset_tolerance(expected: &[Option<Vec2>]) -> f64 {
    let pts: Vec<Vec2> = expected.iter().flatten().copied().collect();
    let mut nearest: Vec<f64> = pts
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            pts.iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, b)| a.distance(*b))
                .min_by(f64::total_cmp)
        })
        .collect();
    if nearest.is_empty() {
        return 14.0;
    }
    nearest.sort_by(f64::total_cmp);
    (nearest[nearest.len() / 2] / 3.0).clamp(2.0, 14.0)
}
