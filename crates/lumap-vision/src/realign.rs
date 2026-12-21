//! Compare scans, realign maps and room models from two photos after a bump, and reject
//! unimproved or obscured captures cleanly.

mod dots;
mod warp;

pub use dots::{detect_dot_matches, dot_patterns, select_guard_spots};
pub use warp::{warp_correspondence, warp_projector_map, warp_room_model};

use crate::{
    correspondence::{Correspondence, ProjectorMap},
    framing, homography,
    shift::{self, EccSettings},
    sides::{self, Answer},
    Gray,
};
use lumap_core::geom::{Homography, Vec2};
use std::collections::HashMap;

/// Drift summary in projector pixels.
#[derive(Debug, Clone, Copy, Default)]
pub struct Drift {
    /// Mean displacement across sampled projector points, in pixels.
    pub mean: f64,
    /// Peak displacement observed, in pixels.
    pub max: f64,
    /// Fraction of sampled projector points matched between scans.
    pub valid_fraction: f64,
}

/// A well-read, matte guard spot chosen at the end of a scan for fast post-bump recovery.
#[derive(Debug, Clone, PartialEq)]
pub struct GuardSpot {
    /// Position in projector pixels.
    pub proj: Vec2,
    /// Position in scan camera pixels.
    pub cam: Vec2,
    /// Optional face or object identifier containing this spot.
    pub face_id: Option<String>,
    /// Selection quality score in `0..=1`.
    pub quality: f64,
}

/// Appearance settings for the two complementary dot-check patterns (`plus` and `minus`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DotPatternConfig {
    /// Dot radius in projector pixels (`0.0` picks a camera-matched default).
    pub radius_proj: f64,
    /// Mid-level background luma so `plus` and `minus` keep steady camera auto-exposure.
    pub background: u8,
    /// Bright dot peak in `plus` (`low` in `minus`).
    pub high: u8,
    /// Dark dot peak in `minus` (`high` in `plus`).
    pub low: u8,
}

impl Default for DotPatternConfig {
    fn default() -> Self {
        Self {
            radius_proj: 0.0,
            background: 128,
            high: 248,
            low: 8,
        }
    }
}

/// One matched guard dot observed in the two live dot photos.
#[derive(Debug, Clone, PartialEq)]
pub struct DotMatch {
    /// Index into the input `GuardSpot` slice.
    pub spot_index: usize,
    /// Guard spot coordinate in projector pixels.
    pub proj: Vec2,
    /// Detected dot centroid in live camera pixels.
    pub cam_now: Vec2,
    /// Signed disagreement strength `(plus - minus)` above local surround.
    pub diff_strength: f64,
    /// Optional face identifier carried from the guard spot.
    pub face_id: Option<String>,
}

/// Tuning and acceptance thresholds for two-photo post-bump realignment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealignSettings {
    /// Maximum search radius in camera pixels around each expected dot position.
    pub reach_cam: u32,
    /// Minimum fraction of guard spots that must match (`0.5` = at least half).
    pub min_spot_fraction: f64,
    /// Absolute minimum number of matched spots needed to fit a homography.
    pub min_spots: usize,
    /// Displacements under this many camera pixels leave everything untouched.
    pub still_cam_px: f64,
    /// Maximum allowed inlier RMS residual in camera pixels after realignment.
    pub max_fit_rms_cam_px: f64,
    /// Camera ECC homography settings.
    pub ecc: EccSettings,
}

impl Default for RealignSettings {
    fn default() -> Self {
        Self {
            reach_cam: 80,
            min_spot_fraction: 0.5,
            min_spots: 6,
            still_cam_px: 1.0,
            max_fit_rms_cam_px: 2.5,
            ecc: EccSettings::default(),
        }
    }
}

/// Diagnosis of what moved between the scan and the live check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovedSubject {
    /// Everything stayed within 1 camera pixel.
    None,
    /// Only the camera moved; the projector stayed put on the room.
    Camera,
    /// The projector moved (and possibly the camera too); one homography repairs all surfaces.
    Projector,
    /// Most spots fit cleanly while one or a few objects moved independently.
    Object {
        /// Identifiers of the faces/objects whose spots disagreed with the global fit.
        faces: Vec<String>,
    },
}

/// Fitted camera and projector realignment transforms and diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct RealignResult {
    /// What moved in the room.
    pub subject: MovedSubject,
    /// Camera homography (`scan_cam -> now_cam`).
    pub camera_move: Homography,
    /// Projector homography (`old_proj -> new_proj`) carrying mapped points into the new frame.
    pub projector_move: Homography,
    /// Camera ECC correlation score (`-1..=1`).
    pub camera_score: f64,
    /// Maximum camera corner shift in camera pixels.
    pub camera_shift_px: f64,
    /// Maximum projector corner shift in projector pixels.
    pub projector_shift_px: f64,
    /// Number of guard spots matched.
    pub matched_spots: usize,
    /// Total guard spots evaluated.
    pub total_spots: usize,
    /// Number of spots supporting the accepted projector homography.
    pub inliers: usize,
    /// Inlier RMS reprojection residual in projector pixels.
    pub rms_proj_px: f64,
    /// Inlier RMS reprojection residual in camera pixels.
    pub rms_cam_px: f64,
    /// Pre-realignment RMS error in projector pixels on the same inliers.
    pub rms_before_proj_px: f64,
}

/// Safe outcome of a two-photo post-bump realignment attempt.
#[derive(Debug, Clone, PartialEq)]
pub enum RealignVerdict {
    /// Under 1 camera pixel everywhere: leave everything unchanged.
    Unchanged(RealignResult),
    /// Verified realignment ready to apply to surfaces, scan map, and room model.
    Repaired(RealignResult),
    /// One or a few objects moved independently while the rest fit.
    ObjectMoved(RealignResult),
    /// Rejected bad/insufficient capture: never corrupt the existing map.
    ScanAgain {
        /// Human-readable reason explaining why a rescan is needed.
        reason: String,
    },
}

/// Maps an old projector point through the fixed camera reference into the new scan.
pub fn realign_point(old: &ProjectorMap, new: &Correspondence, p: Vec2) -> Option<Vec2> {
    old.sample(p).and_then(|c| new.sample(c))
}

/// Measures displacement between old and new scans.
pub fn drift(old: &ProjectorMap, new: &Correspondence) -> Drift {
    let (mut n, mut sum, mut max) = (0, 0.0f64, 0.0f64);
    for y in (0..old.proj_h).step_by(8) {
        for x in (0..old.proj_w).step_by(8) {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if let Some(q) = realign_point(old, new, p) {
                let d = p.distance(q);
                sum += d;
                max = max.max(d);
                n += 1;
            }
        }
    }
    let total = f64::from((old.proj_w.div_ceil(8) * old.proj_h.div_ceil(8)).max(1));
    Drift {
        mean: if n == 0 { 0.0 } else { sum / f64::from(n) },
        max,
        valid_fraction: f64::from(n) / total,
    }
}

/// Brightness-invariant view difference in `0..=1`.
pub fn camera_moved(a: &Gray, b: &Gray) -> f64 {
    if a.data.len() != b.data.len() || a.data.is_empty() {
        return 1.0;
    }
    let n = a.data.len() as f64;
    let ma = a.data.iter().map(|&v| f64::from(v)).sum::<f64>() / n;
    let mb = b.data.iter().map(|&v| f64::from(v)).sum::<f64>() / n;
    let (mut dot, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.data.iter().zip(&b.data) {
        let (dx, dy) = (f64::from(x) - ma, f64::from(y) - mb);
        dot += dx * dy;
        aa += dx * dx;
        bb += dy * dy;
    }
    if aa == 0.0 || bb == 0.0 {
        0.0
    } else {
        (1.0 - dot / (aa * bb).sqrt()).clamp(0.0, 1.0)
    }
}

/// Samples a correspondence map with discontinuity-aware bilinear interpolation.
pub fn sample_corr_bilinear(corr: &Correspondence, cam: Vec2) -> Option<Vec2> {
    if !cam.is_finite() || corr.cam_w < 2 || corr.cam_h < 2 {
        return corr.sample(cam);
    }
    let (fx, fy) = (cam.x - 0.5, cam.y - 0.5);
    let (mw, mh) = (f64::from(corr.cam_w - 1), f64::from(corr.cam_h - 1));
    if fx < 0.0 || fy < 0.0 || fx >= mw || fy >= mh {
        let in_r = cam.x >= 0.0 && cam.y >= 0.0 && cam.x <= mw + 1.0 && cam.y <= mh + 1.0;
        return in_r.then(|| corr.sample(cam)).flatten();
    }
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (a, b, c, d) = (
        corr.get(x0, y0)?,
        corr.get(x0 + 1, y0)?,
        corr.get(x0, y0 + 1)?,
        corr.get(x0 + 1, y0 + 1)?,
    );
    if a.distance(b).max(a.distance(c)).max(a.distance(d)) > 8.0 * proj_per_cam(corr) {
        return corr.sample(cam);
    }
    let (tx, ty) = (fx - f64::from(x0), fy - f64::from(y0));
    Some(a.lerp(b, tx).lerp(c.lerp(d, tx), ty))
}

/// Runs two-photo post-bump realignment from complementary dot photos `(plus_now, minus_now)`.
pub fn realign_from_dot_photos(
    scan_white: &Gray,
    scan_black: &Gray,
    scan_corr: &Correspondence,
    spots: &[GuardSpot],
    plus_now: &Gray,
    minus_now: &Gray,
    settings: &RealignSettings,
) -> RealignVerdict {
    if let Some(reason) =
        validate_photo_inputs(scan_white, scan_black, scan_corr, plus_now, minus_now)
    {
        return RealignVerdict::ScanAgain { reason };
    }
    if spots.len() < settings.min_spots {
        return RealignVerdict::ScanAgain {
            reason: "Too few guard spots were saved with the scan; scan again.".into(),
        };
    }
    let room_now = blend_mid(plus_now, minus_now);
    let cam = match estimate_camera_move(
        scan_white,
        scan_black,
        NowPhotos::Mid(&room_now),
        scan_corr,
        settings,
    ) {
        Ok(ok) => ok,
        Err(reason) => return RealignVerdict::ScanAgain { reason },
    };
    let matches = detect_dot_matches(
        plus_now,
        minus_now,
        spots,
        &cam.0,
        proj_per_cam(scan_corr),
        settings.reach_cam,
    );
    if matches.len() < settings.min_spots
        || (matches.len() as f64) < (spots.len() as f64) * settings.min_spot_fraction
    {
        let reason = format!(
            "Only {} of {} guard spots could be read; scan again.",
            matches.len(),
            spots.len()
        );
        return RealignVerdict::ScanAgain { reason };
    }
    let (mut pairs, mut tags) = (
        Vec::with_capacity(matches.len()),
        Vec::with_capacity(matches.len()),
    );
    for m in &matches {
        if let Some(p_old) = cam
            .0
            .unmap(m.cam_now)
            .and_then(|c| sample_corr_bilinear(scan_corr, c))
        {
            pairs.push((p_old, m.proj));
            tags.push(m.face_id.as_deref());
        }
    }
    if pairs.len() < settings.min_spots
        || (pairs.len() as f64) < (spots.len() as f64) * settings.min_spot_fraction
    {
        return RealignVerdict::ScanAgain {
            reason: "Too many matched spots landed outside the scanned map; scan again.".into(),
        };
    }
    evaluate_projector_fit(
        &pairs,
        &tags,
        spots.len(),
        matches.len(),
        scan_corr,
        cam,
        settings,
    )
}

fn evaluate_projector_fit(
    pairs: &[(Vec2, Vec2)],
    tags: &[Option<&str>],
    total_spots: usize,
    matched_spots: usize,
    corr: &Correspondence,
    (cam_move, camera_score, camera_shift_px): (Homography, f64, f64),
    settings: &RealignSettings,
) -> RealignVerdict {
    let ppc = proj_per_cam(corr);
    let rms_all = rms_for_mask(pairs, &vec![true; pairs.len()], &Homography::identity());
    let mut res = RealignResult {
        subject: MovedSubject::None,
        camera_move: Homography::identity(),
        projector_move: Homography::identity(),
        camera_score,
        camera_shift_px,
        projector_shift_px: 0.0,
        matched_spots,
        total_spots,
        inliers: pairs.len(),
        rms_proj_px: rms_all,
        rms_cam_px: rms_all / ppc,
        rms_before_proj_px: rms_all,
    };
    if camera_shift_px < settings.still_cam_px && rms_all / ppc < settings.still_cam_px {
        return RealignVerdict::Unchanged(res);
    }
    let Some((proj_move, mask)) = homography::ransac(
        pairs,
        &homography::RansacSettings {
            threshold: (2.8 * ppc).max(3.5),
            iterations: 450,
            seed: 1,
        },
    ) else {
        return RealignVerdict::ScanAgain {
            reason: "Could not fit a consistent realignment homography; scan again.".into(),
        };
    };
    let inliers = mask.iter().filter(|&&k| k).count();
    let max_r = corr.proj_w.max(corr.proj_h);
    if inliers < settings.min_spots
        || inliers * 2 < pairs.len()
        || !shift::is_sane_homography(&proj_move, corr.proj_w, corr.proj_h, max_r)
    {
        return RealignVerdict::ScanAgain {
            reason: "Too few spots agreed on a valid projective move; scan again.".into(),
        };
    }
    let (rms_after, rms_before) = (
        rms_for_mask(pairs, &mask, &proj_move),
        rms_for_mask(pairs, &mask, &Homography::identity()),
    );
    let (rms_cam, proj_shift) = (
        rms_after / ppc,
        shift::measure_shifts(&proj_move, corr.proj_w, corr.proj_h).0,
    );
    if rms_cam > settings.max_fit_rms_cam_px
        || (proj_shift >= settings.still_cam_px * ppc && rms_after >= rms_before * 0.90)
    {
        let reason = format!(
            "Realignment fit did not improve accuracy ({rms_cam:.1} camera px); scan again."
        );
        return RealignVerdict::ScanAgain { reason };
    }
    res.camera_move = cam_move;
    res.inliers = inliers;
    res.rms_proj_px = rms_after;
    res.rms_cam_px = rms_cam;
    res.rms_before_proj_px = rms_before;
    if let Some(faces) = detect_moved_objects(pairs, tags, &mask, &proj_move, ppc) {
        res.projector_move = proj_move;
        res.projector_shift_px = proj_shift;
        res.subject = MovedSubject::Object { faces };
        return RealignVerdict::ObjectMoved(res);
    }
    if proj_shift < settings.still_cam_px * ppc {
        if camera_shift_px < settings.still_cam_px {
            // Neither the projector nor the camera moved by a camera pixel (the camera's move
            // was taken as none): the dots the fit left out were misread, not a move, and a
            // thing that moved was answered above. Nothing to repair.
            return RealignVerdict::Unchanged(res);
        }
        res.subject = MovedSubject::Camera;
    } else {
        res.subject = MovedSubject::Projector;
        res.projector_move = proj_move;
        res.projector_shift_px = proj_shift;
    }
    RealignVerdict::Repaired(res)
}

fn detect_moved_objects(
    pairs: &[(Vec2, Vec2)],
    tags: &[Option<&str>],
    mask: &[bool],
    h: &Homography,
    ppc: f64,
) -> Option<Vec<String>> {
    let min_err = 3.5 * ppc;
    let (mut by_face, mut total, mut untagged) = (HashMap::<&str, usize>::new(), 0usize, 0usize);
    for ((&(old_p, new_p), &inlier), tag) in pairs.iter().zip(mask).zip(tags) {
        if inlier || h.map(old_p).map_or(f64::INFINITY, |q| q.distance(new_p)) < min_err {
            continue;
        }
        total += 1;
        if let Some(f) = tag {
            *by_face.entry(f).or_insert(0) += 1;
        } else {
            untagged += 1;
        }
    }
    if total < 2 || untagged * 2 > total {
        return None;
    }
    let mut faces: Vec<String> = by_face
        .into_iter()
        .filter(|&(_, c)| c >= 2)
        .map(|(id, _)| id.to_string())
        .collect();
    faces.sort();
    (!faces.is_empty()).then_some(faces)
}

/// Fallback two-photo realignment from plain `white` and `black` photos when dot patterns were not captured.
pub fn realign_from_white_black(
    scan_white: &Gray,
    scan_black: &Gray,
    scan_corr: &Correspondence,
    now_white: &Gray,
    now_black: &Gray,
    settings: &RealignSettings,
) -> RealignVerdict {
    if let Some(reason) =
        validate_photo_inputs(scan_white, scan_black, scan_corr, now_white, now_black)
    {
        return RealignVerdict::ScanAgain { reason };
    }
    let cam = match estimate_camera_move(
        scan_white,
        scan_black,
        NowPhotos::WhiteBlack(now_white, now_black),
        scan_corr,
        settings,
    ) {
        Ok(ok) => ok,
        Err(reason) => return RealignVerdict::ScanAgain { reason },
    };
    let Ok(cam_inv) = Homography::from_matrix(*cam.0.inverse_matrix()) else {
        return RealignVerdict::ScanAgain {
            reason: "Camera homography was singular; scan again.".into(),
        };
    };
    let then_fp = framing::check(scan_white, scan_black).footprint;
    let now_fp = framing::check(
        &shift::warp_gray(now_white, &cam_inv),
        &shift::warp_gray(now_black, &cam_inv),
    )
    .footprint;
    let (Some((then_c, old_q)), Some((now_c, now_q))) = (
        footprint_corners_cam(&then_fp),
        footprint_corners_cam(&now_fp),
    ) else {
        return RealignVerdict::ScanAgain {
            reason: "Not enough of the projector's footprint is visible; scan again.".into(),
        };
    };
    if matches!(
        sides::answer(&sides::sides(&then_fp, &now_fp, scan_corr, (0.0, 0.0))),
        Answer::InTheWay
    ) && now_q < 0.70
    {
        return RealignVerdict::ScanAgain {
            reason: "Something stands in the projector's light; step out and check again.".into(),
        };
    }
    if old_q < 0.70 || now_q < 0.70 {
        return RealignVerdict::ScanAgain {
            reason: "Something blocks part of the projector's edges; step out and check again."
                .into(),
        };
    }
    finish_white_black(scan_corr, cam, then_c, now_c, settings)
}

fn finish_white_black(
    corr: &Correspondence,
    (cam_move, camera_score, camera_shift_px): (Homography, f64, f64),
    then_c: [Vec2; 4],
    now_c: [Vec2; 4],
    settings: &RealignSettings,
) -> RealignVerdict {
    let mut res = RealignResult {
        subject: MovedSubject::None,
        camera_move: Homography::identity(),
        projector_move: Homography::identity(),
        camera_score,
        camera_shift_px,
        projector_shift_px: 0.0,
        matched_spots: 4,
        total_spots: 4,
        inliers: 4,
        rms_proj_px: 0.0,
        rms_cam_px: 0.0,
        rms_before_proj_px: 0.0,
    };
    if then_c
        .iter()
        .zip(&now_c)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max)
        < settings.still_cam_px
    {
        if camera_shift_px < settings.still_cam_px {
            return RealignVerdict::Unchanged(res);
        }
        res.subject = MovedSubject::Camera;
        res.camera_move = cam_move;
        return RealignVerdict::Repaired(res);
    }
    let pc = shift::image_corners(corr.proj_w, corr.proj_h);
    let (Ok(ho), Ok(hn)) = (
        Homography::from_points(pc, then_c),
        Homography::from_points(pc, now_c),
    ) else {
        return RealignVerdict::ScanAgain {
            reason: "Degenerate projector footprint corners; scan again.".into(),
        };
    };
    let Ok(proj_move) = Homography::from_matrix(hn.inverse_matrix().mul(ho.matrix()).normalised())
    else {
        return RealignVerdict::ScanAgain {
            reason: "Footprint homography was singular; scan again.".into(),
        };
    };
    if !shift::is_sane_homography(
        &proj_move,
        corr.proj_w,
        corr.proj_h,
        corr.proj_w.max(corr.proj_h),
    ) {
        return RealignVerdict::ScanAgain {
            reason: "Footprint homography was ill-conditioned; scan again.".into(),
        };
    }
    let ps = shift::measure_shifts(&proj_move, corr.proj_w, corr.proj_h).0;
    res.subject = MovedSubject::Projector;
    res.camera_move = cam_move;
    res.projector_move = proj_move;
    res.projector_shift_px = ps;
    res.rms_before_proj_px = ps;
    RealignVerdict::Repaired(res)
}

fn footprint_corners_cam(fp: &Gray) -> Option<([Vec2; 4], f64)> {
    let (w, h) = (fp.width, fp.height);
    let (mut left, mut right, mut top, mut bot) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in (2..h.saturating_sub(2)).step_by(2) {
        if let Some(x) =
            (2..w.saturating_sub(2)).find(|&x| fp.get(x - 1, y) < 128 && fp.get(x, y) >= 128)
        {
            left.push(Vec2::new(f64::from(x), f64::from(y) + 0.5));
        }
        if let Some(x) = (2..w.saturating_sub(2))
            .rev()
            .find(|&x| fp.get(x, y) >= 128 && fp.get(x + 1, y) < 128)
        {
            right.push(Vec2::new(f64::from(x) + 1.0, f64::from(y) + 0.5));
        }
    }
    for x in (2..w.saturating_sub(2)).step_by(2) {
        if let Some(y) =
            (2..h.saturating_sub(2)).find(|&y| fp.get(x, y - 1) < 128 && fp.get(x, y) >= 128)
        {
            top.push(Vec2::new(f64::from(x) + 0.5, f64::from(y)));
        }
        if let Some(y) = (2..h.saturating_sub(2))
            .rev()
            .find(|&y| fp.get(x, y) >= 128 && fp.get(x, y + 1) < 128)
        {
            bot.push(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 1.0));
        }
    }
    let ((lt, ql), (rt, qr), (tp, qt), (bt, qb)) = (
        fit_line_irls(&left)?,
        fit_line_irls(&right)?,
        fit_line_irls(&top)?,
        fit_line_irls(&bot)?,
    );
    let ix = |l1: [f64; 3], l2: [f64; 3]| -> Option<Vec2> {
        let d = l1[0] * l2[1] - l1[1] * l2[0];
        (d.abs() > 1e-9).then(|| {
            Vec2::new(
                (l1[1] * l2[2] - l1[2] * l2[1]) / d,
                (l1[2] * l2[0] - l1[0] * l2[2]) / d,
            )
        })
    };
    Some((
        [ix(tp, lt)?, ix(tp, rt)?, ix(bt, rt)?, ix(bt, lt)?],
        ql.min(qr).min(qt).min(qb),
    ))
}

fn fit_line_irls(pts: &[Vec2]) -> Option<([f64; 3], f64)> {
    if pts.len() < 8 {
        return None;
    }
    let (mut w, mut line) = (vec![1.0; pts.len()], [0.0; 3]);
    for _ in 0..4 {
        let sw: f64 = w.iter().sum();
        if sw <= 1e-6 {
            return None;
        }
        let mx = pts.iter().zip(&w).map(|(p, &wt)| wt * p.x).sum::<f64>() / sw;
        let my = pts.iter().zip(&w).map(|(p, &wt)| wt * p.y).sum::<f64>() / sw;
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for (p, &wt) in pts.iter().zip(&w) {
            let (dx, dy) = (p.x - mx, p.y - my);
            xx += wt * dx * dx;
            xy += wt * dx * dy;
            yy += wt * dy * dy;
        }
        let th = 0.5 * (2.0 * xy).atan2(xx - yy);
        let (a, b) = (-th.sin(), th.cos());
        line = [a, b, -(a * mx + b * my)];
        for (p, wt) in pts.iter().zip(w.iter_mut()) {
            let err = (line[0] * p.x + line[1] * p.y + line[2]).abs();
            *wt = if err <= 2.5 {
                1.0
            } else {
                (2.5 / err).powi(2).max(0.02)
            };
        }
    }
    let inliers = pts
        .iter()
        .filter(|p| (line[0] * p.x + line[1] * p.y + line[2]).abs() <= 3.0)
        .count();
    Some((line, inliers as f64 / pts.len() as f64))
}

fn validate_photo_inputs(
    sw: &Gray,
    sb: &Gray,
    corr: &Correspondence,
    na: &Gray,
    nb: &Gray,
) -> Option<String> {
    let (cw, ch) = (corr.cam_w, corr.cam_h);
    if cw < 16 || ch < 16 {
        return Some("Scan camera size is too small to realign.".into());
    }
    let ok = |g: &Gray| g.width == cw && g.height == ch && g.is_consistent();
    (!ok(sw) || !ok(sb) || !ok(na) || !ok(nb)).then(|| {
        format!("Camera photos must match the scan size ({cw}x{ch}); choose the same camera.")
    })
}

fn blend_mid(a: &Gray, b: &Gray) -> Gray {
    let data = a
        .data
        .iter()
        .zip(&b.data)
        .map(|(&x, &y)| x.midpoint(y))
        .collect();
    Gray {
        width: a.width,
        height: a.height,
        data,
    }
}

/// The photos taken now that the camera's move is measured on.
#[derive(Clone, Copy)]
enum NowPhotos<'a> {
    /// A white and a black photo, as the scan took them.
    WhiteBlack(&'a Gray, &'a Gray),
    /// The mean of the two dot photos: the room under the projector's mid grey.
    Mid(&'a Gray),
}

fn estimate_camera_move(
    sw: &Gray,
    sb: &Gray,
    now: NowPhotos<'_>,
    corr: &Correspondence,
    settings: &RealignSettings,
) -> Result<(Homography, f64, f64), String> {
    let (mask, cnt) = camera_mask(corr);
    let room_scan = blend_mid(sw, sb);
    let masked = |photo: &Gray| {
        (cnt >= 128)
            .then(|| shift::ecc_homography_masked(&room_scan, photo, Some(&mask), &settings.ecc))
            .flatten()
    };
    let res = match now {
        NowPhotos::WhiteBlack(nw, nb) => if has_texture(sb) {
            shift::ecc_homography(sb, nb, &settings.ecc)
        } else {
            None
        }
        .or_else(|| masked(nw)),
        // Like with like: the room under mid grey against the scan's mean of white and black
        // (the room under half light), never against the black photo alone, which lacks the
        // projector's light (its footprint, the shadows things cast) and was pulled by it a
        // camera pixel off in rooms that had not moved.
        NowPhotos::Mid(mid) => masked(mid),
    };
    if let Some(res) = res {
        let h = if res.moved(settings.still_cam_px) {
            res.homography
        } else {
            Homography::identity()
        };
        return Ok((h, res.score, res.max_corner_shift));
    }
    // No answer comes both when the scan's photos have too little texture to measure anything
    // (a bare wall: the camera is taken as still) and when they have enough and the photo now
    // does not match them (somebody in most of the picture, a blank photo): only the first may
    // be taken as a still camera.
    let measurable =
        has_texture(sb) || (cnt >= 128 && ecc_can_measure(&room_scan, &mask, &settings.ecc));
    if !measurable {
        return Ok((Homography::identity(), 1.0, 0.0));
    }
    Err("Camera view did not match the scan room photo (blocked, blank, or moved too far); scan again.".into())
}

/// The camera pixels the camera's move is measured on: those the scan mapped inside the
/// projector's picture away from its edges and, when enough are left, away from every pixel it
/// did not map by the reach of the measure's high-pass (`shift::high_pass`'s radius, plus one).
/// The edges of the projector's light (its footprint, the shadows things cast) move with the
/// projector and with the things, not with the camera, and would pull the measure. A stray
/// unread pixel is not such an edge: up to one in fifty around a pixel is let by.
fn camera_mask(corr: &Correspondence) -> (Vec<bool>, usize) {
    let (w, h) = (corr.cam_w as usize, corr.cam_h as usize);
    let (pw, ph) = (f64::from(corr.proj_w.max(1)), f64::from(corr.proj_h.max(1)));
    let r = (corr.cam_w.max(corr.cam_h) / 36).clamp(3, 12) as usize + 1;
    let mut sat = vec![0u32; (w + 1) * (h + 1)];
    for (y, cy) in (0..corr.cam_h).enumerate() {
        let mut row = 0u32;
        for (x, cx) in (0..corr.cam_w).enumerate() {
            row += u32::from(corr.get(cx, cy).is_none());
            sat[(y + 1) * (w + 1) + x + 1] = sat[y * (w + 1) + x + 1] + row;
        }
    }
    let (mut inner, mut away) = (vec![false; w * h], vec![false; w * h]);
    let (mut n_inner, mut n_away) = (0usize, 0usize);
    for (y, cy) in (0..corr.cam_h).enumerate() {
        for (x, cx) in (0..corr.cam_w).enumerate() {
            if !corr.get(cx, cy).is_some_and(|p| {
                (0.08 * pw..=0.92 * pw).contains(&p.x) && (0.08 * ph..=0.92 * ph).contains(&p.y)
            }) {
                continue;
            }
            inner[y * w + x] = true;
            n_inner += 1;
            let (x0, y0, x1, y1) = (
                x.saturating_sub(r),
                y.saturating_sub(r),
                (x + r + 1).min(w),
                (y + r + 1).min(h),
            );
            let unmapped = sat[y1 * (w + 1) + x1] + sat[y0 * (w + 1) + x0]
                - sat[y0 * (w + 1) + x1]
                - sat[y1 * (w + 1) + x0];
            if unmapped as usize * 50 <= (x1 - x0) * (y1 - y0) {
                away[y * w + x] = true;
                n_away += 1;
            }
        }
    }
    if n_away >= 128 {
        (away, n_away)
    } else {
        (inner, n_inner)
    }
}

/// Whether `scan` has, where `mask` lets, the texture `shift::ecc_homography_masked` needs to
/// measure a move at all (its own test of the scan's photo): when it has, no answer from it
/// means the photo now did not match.
fn ecc_can_measure(scan: &Gray, mask: &[bool], ecc: &EccSettings) -> bool {
    let t: Vec<f32> = scan.data.iter().map(|&v| f32::from(v)).collect();
    shift::signal_rms(&shift::high_pass(&t, scan.width, scan.height), Some(mask)) >= ecc.min_signal
}

fn has_texture(g: &Gray) -> bool {
    if g.width < 8 || g.height < 8 {
        return false;
    }
    let (mut e, mut n) = (0.0, 0usize);
    for y in (1..g.height - 1).step_by(2) {
        for x in (1..g.width - 1).step_by(2) {
            let (gx, gy) = (
                f64::from(g.get(x + 1, y)) - f64::from(g.get(x - 1, y)),
                f64::from(g.get(x, y + 1)) - f64::from(g.get(x, y - 1)),
            );
            e += gx * gx + gy * gy;
            n += 1;
        }
    }
    n > 0 && (e / n as f64).sqrt() >= 3.5
}

pub(crate) fn proj_per_cam(corr: &Correspondence) -> f64 {
    (f64::from(corr.proj_w) / f64::from(corr.cam_w.max(1)))
        .max(f64::from(corr.proj_h) / f64::from(corr.cam_h.max(1)))
        .max(0.5)
}

fn rms_for_mask(pairs: &[(Vec2, Vec2)], mask: &[bool], h: &Homography) -> f64 {
    let (mut ss, mut c) = (0.0, 0usize);
    for (&(a, b), &k) in pairs.iter().zip(mask) {
        if k {
            if let Some(m) = h.map(a) {
                ss += m.distance(b).powi(2);
                c += 1;
            }
        }
    }
    if c == 0 {
        f64::INFINITY
    } else {
        (ss / c as f64).sqrt()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod rates_tests;
