//! Multi-view camera and projector calibration from carried-camera tag views and the final
//! scan map (`tags-while-you-carry-the-camera`).
//!
//! Solves one shared lens (focal length and radial bend `k1`) across all views of one camera,
//! six pose numbers per view (five on the reference view to fix overall scale), and one free
//! 3x4 projector matrix (holding keystone squash and lean). Points are triangulated across
//! views and refined jointly via Schur-complement Levenberg-Marquardt with Huber weighting and
//! explicit stray rejection.

use crate::depth::{add3, cross3, dot3, len3, scale3, sub3, CameraPose, StereoRoomCloud};
use crate::lens::LensDistortion;
use crate::stereo_fit::{
    least, median, mul, mul_v, ray, refine, transpose, turn, Dice, Fit, Pair, Refine, Step,
    CAMERAS, M3, PROJECTOR,
};
use crate::stereo_pose::{seen_at, Eye, Match, NotKnown, Seen};
use crate::tags::Tag;
use lumap_core::geom::Vec2;
use std::collections::HashMap;

/// Maximum matched points kept from any single view to bound multi-view solve cost.
pub const MAX_MULTI_VIEW_POINTS: usize = 500;
/// Minimum shared points needed to initialize the seed camera pair.
const MIN_PAIR_POINTS: usize = 40;
/// Minimum 3D-to-2D correspondences required to localize an extra view via `PnP`.
const MIN_PNP_POINTS: usize = 6;
/// Focal lengths tried during seed-pair initialization, as shares of picture width.
const FOCAL_SCALES: [f64; 8] = [0.45, 0.55, 0.67, 0.82, 1.0, 1.22, 1.5, 1.85];
/// Share of points on one flat plane over which a two-view-only set is treated as flat.
const FLAT_TWO_VIEW: f64 = 0.90;
/// Huber cutoff in robust sigmas during bundle adjustment.
const HUBER: f64 = 2.0;
/// Maximum allowed robust reprojection sigma (camera pixels) for an accepted solution.
const MAX_MULTI_ERROR_PX: f64 = 2.5;
/// Minimum share of observations kept after stray rejection.
const MIN_INLIER_SHARE: f64 = 0.5;
/// Maximum scene-distance to baseline ratio before refusing as too close together.
const MAX_FAR_RATIO: f64 = 30.0;
/// Maximum one-sigma relative uncertainty on the shared focal length.
const MAX_FOCAL_UNSURE: f64 = 0.05;
/// Minimum pixel residual threshold when explicitly dropping stray observations.
const STRAY_FLOOR_PX: f64 = 2.5;

/// One projector pixel observed at one camera pixel in a view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewMatch {
    /// Projector pixel position.
    pub p: Vec2,
    /// Camera pixel position (with lens bend).
    pub c: Vec2,
}

/// One view of the static room captured by the shared camera.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewInput {
    /// Picture width and height, pixels.
    pub size: (u32, u32),
    /// Observed `(projector, camera)` matches.
    pub matches: Vec<ViewMatch>,
}

/// Solved poses and shared lens from multiple views of one camera and one projector.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiPose {
    /// One [`CameraPose`] per input view that localized cleanly, in view 0's world frame
    /// (right, up, forward; unit distance to the seed reference view).
    pub views: Vec<CameraPose>,
    /// Shared focal length in pixels.
    pub focal_px: f64,
    /// Shared quadratic radial distortion coefficient (`k1`).
    pub k1: f64,
    /// Robust reprojection residual sigma, in camera pixels.
    pub error_px: f64,
    /// Share of original camera observations retained as inliers.
    pub inlier_share: f64,
    /// Free 3x4 projector matrix mapping world points (in fit axes) to normalized projector rays.
    pub projector: [[f64; 4]; 3],
}

/// The solved multi-view room with its sparse/dense cloud and optional metric scale.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiRoom {
    /// Camera poses, shared lens, and projector matrix.
    pub pose: MultiPose,
    /// Triangulated room points in view 0's world frame.
    pub cloud: StereoRoomCloud,
    /// Known baseline scale in metres, once supplied.
    pub metres: Option<f64>,
}

impl MultiRoom {
    /// Scales the solved room so the distance between views 0 and 1 equals `between` metres.
    #[must_use]
    pub fn in_metres(&self, between: f64) -> Self {
        let current = if let Some(m) = self.metres {
            m
        } else if self.pose.views.len() >= 2 {
            len3(sub3(self.pose.views[1].origin, self.pose.views[0].origin))
        } else {
            1.0
        };
        let k = if current > 1e-12 {
            between / current
        } else {
            between
        };
        let mut out = self.clone();
        for p in out.cloud.points.iter_mut().flatten() {
            *p = scale3(*p, k);
        }
        for v in &mut out.pose.views {
            v.origin = scale3(v.origin, k);
        }
        out.metres = Some(between);
        out
    }
}

/// Builds a [`ViewInput`] by sampling a full scan map at the given projector coordinates,
/// keeping at most [`MAX_MULTI_VIEW_POINTS`] evenly spaced matches.
#[must_use]
pub fn view_from_scan_at(seen: &Seen<'_>, proj_points: &[Vec2]) -> ViewInput {
    let sampled: Vec<ViewMatch> = proj_points
        .iter()
        .filter_map(|&p| {
            let c = seen_at(seen.corr, seen.map, p)?;
            (p.is_finite() && c.is_finite()).then_some(ViewMatch { p, c })
        })
        .collect();
    ViewInput {
        size: (seen.corr.cam_w, seen.corr.cam_h),
        matches: cap_matches(sampled),
    }
}

/// Solves a shared camera lens, per-view poses, and projector matrix directly from detected tags.
pub fn solve_many_from_tags(
    eye: &Eye,
    projector: (u32, u32),
    views: &[&[Tag]],
) -> Result<MultiPose, NotKnown> {
    let inputs: Vec<ViewInput> = views
        .iter()
        .map(|tags| {
            let mut matches = Vec::with_capacity(tags.len() * 4);
            for tag in *tags {
                for i in 0..4 {
                    matches.push(ViewMatch {
                        p: tag.projector[i],
                        c: tag.camera[i],
                    });
                }
            }
            ViewInput {
                size: eye.size,
                matches: cap_matches(matches),
            }
        })
        .collect();
    solve_many(eye, projector, &inputs)
}

/// Solves one camera lens, per-view poses, and one projector matrix from `>= 2` views.
pub fn solve_many(
    eye: &Eye,
    projector: (u32, u32),
    views: &[ViewInput],
) -> Result<MultiPose, NotKnown> {
    if views.len() < 2 || projector.0 == 0 || projector.1 == 0 || eye.size.0 == 0 || eye.size.1 == 0
    {
        return Err(NotKnown::TooFew);
    }
    let capped: Vec<Vec<ViewMatch>> = views
        .iter()
        .map(|v| cap_matches(v.matches.clone()))
        .collect();
    let tracks = build_tracks(&capped);
    if tracks.len() < MIN_PAIR_POINTS {
        return Err(NotKnown::TooFew);
    }
    let (va, vb, pair_matches) = choose_seed_pair(eye, &tracks)?;
    let proj_frame = (
        f64::from(projector.0),
        Vec2::new(f64::from(projector.0) * 0.5, f64::from(projector.1) * 0.5),
    );
    let mut state = init_from_pair(eye, proj_frame, views.len(), va, vb, &pair_matches)?;
    localize_remaining(eye, &tracks, &mut state);
    if state.localized_count() < 2 {
        return Err(NotKnown::TooFew);
    }
    let proj_half = f64::from(projector.0) * 0.5;
    let proj_mid = proj_frame.1;
    let mut pts = triangulate_all(eye, &tracks, &state);
    if pts.iter().flatten().count() < MIN_PAIR_POINTS / 2 {
        return Err(NotKnown::Disagree);
    }
    let Some(proj_mat) = fit_projector_matrix(&tracks, &pts, proj_half, proj_mid) else {
        return Err(NotKnown::Disagree);
    };
    state.projector = proj_mat;
    rebase_to_view_zero(&mut state, &mut pts);
    let active_tracks = collect_active_tracks(&tracks, &pts, &state.poses);
    if active_tracks.len() < MIN_PAIR_POINTS / 2 {
        return Err(NotKnown::Disagree);
    }
    let cam_scale = (eye.width() / f64::from(projector.0)).max(0.25);
    let mut ba = BundleProblem::new(eye, (proj_half, proj_mid, cam_scale), &state, active_tracks);
    ba.run_pass(15, 0.15);
    let (kept_obs, total_obs) = ba.drop_strays();
    let inlier_share = kept_obs as f64 / total_obs.max(1) as f64;
    if inlier_share < MIN_INLIER_SHARE || ba.valid_track_count() < MIN_PAIR_POINTS / 2 {
        return Err(NotKnown::Disagree);
    }
    let (sigma, unsure_ln_f) = ba.run_pass(20, 0.05).ok_or(NotKnown::Unsure)?;
    validate_and_build(eye, &ba, sigma, unsure_ln_f, inlier_share)
}

/// Evenly samples `matches` down to at most [`MAX_MULTI_VIEW_POINTS`] finite points.
fn cap_matches(matches: Vec<ViewMatch>) -> Vec<ViewMatch> {
    let finite: Vec<ViewMatch> = matches
        .into_iter()
        .filter(|m| m.p.is_finite() && m.c.is_finite())
        .collect();
    if finite.len() <= MAX_MULTI_VIEW_POINTS {
        return finite;
    }
    let step = finite.len() as f64 / MAX_MULTI_VIEW_POINTS as f64;
    (0..MAX_MULTI_VIEW_POINTS)
        .map(|i| finite[(i as f64 * step).floor() as usize])
        .collect()
}

#[derive(Debug, Clone)]
struct Track {
    p: Vec2,
    obs: Vec<(usize, Vec2)>,
}

fn build_tracks(views: &[Vec<ViewMatch>]) -> Vec<Track> {
    let mut map: HashMap<(i64, i64), Track> = HashMap::new();
    for (vi, matches) in views.iter().enumerate() {
        for m in matches {
            let key = ((m.p.x * 2.0).round() as i64, (m.p.y * 2.0).round() as i64);
            let entry = map.entry(key).or_insert_with(|| Track {
                p: m.p,
                obs: Vec::new(),
            });
            if !entry.obs.iter().any(|(idx, _)| *idx == vi) {
                entry.obs.push((vi, m.c));
            }
        }
    }
    let mut tracks: Vec<Track> = map.into_values().filter(|t| t.obs.len() >= 2).collect();
    tracks.sort_by(|a, b| {
        a.p.y
            .total_cmp(&b.p.y)
            .then_with(|| a.p.x.total_cmp(&b.p.x))
    });
    tracks
}

fn pair_matches_for(tracks: &[Track], va: usize, vb: usize) -> Vec<Match> {
    tracks
        .iter()
        .filter_map(|t| {
            let ca = t.obs.iter().find(|(v, _)| *v == va)?.1;
            let cb = t.obs.iter().find(|(v, _)| *v == vb)?.1;
            Some(Match {
                a: ca,
                b: cb,
                p: t.p,
            })
        })
        .collect()
}

fn choose_seed_pair(eye: &Eye, tracks: &[Track]) -> Result<(usize, usize, Vec<Match>), NotKnown> {
    let max_view = tracks
        .iter()
        .flat_map(|t| t.obs.iter().map(|(v, _)| *v))
        .max()
        .unwrap_or(0);
    let pair = Pair {
        a: (eye.width(), eye.middle()),
        b: (eye.width(), eye.middle()),
    };
    let mut best: Option<(f64, usize, usize, Vec<Match>)> = None;
    let mut saw_enough = false;
    let mut best_flat = 0.0_f64;
    for va in 0..=max_view {
        for vb in (va + 1)..=max_view {
            let shared = pair_matches_for(tracks, va, vb);
            if shared.len() < MIN_PAIR_POINTS {
                continue;
            }
            saw_enough = true;
            let pts: Vec<(Vec2, Vec2)> = shared
                .iter()
                .map(|m| (eye.lens.undistort(m.a), eye.lens.undistort(m.b)))
                .collect();
            let flat = pair.flat_share(&pts);
            best_flat = best_flat.max(flat);
            let score = shared.len() as f64 * (1.0 - flat).max(0.05);
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, va, vb, shared));
            }
        }
    }
    if !saw_enough {
        return Err(NotKnown::TooFew);
    }
    let Some((_, va, vb, shared)) = best else {
        return Err(NotKnown::TooFew);
    };
    if max_view <= 1 && best_flat > FLAT_TWO_VIEW {
        return Err(NotKnown::Flat);
    }
    Ok((va, vb, shared))
}

#[derive(Debug, Clone)]
struct MultiState {
    focal_px: f64,
    k1: f64,
    poses: Vec<Option<Step>>,
    ref_view: usize,
    projector: [[f64; 4]; 3],
}

impl MultiState {
    fn localized_count(&self) -> usize {
        self.poses.iter().filter(|p| p.is_some()).count()
    }
}

fn identity_step() -> Step {
    Step {
        turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        way: [0.0; 3],
    }
}

fn init_from_pair(
    eye: &Eye,
    proj_frame: (f64, Vec2),
    num_views: usize,
    va: usize,
    vb: usize,
    matches: &[Match],
) -> Result<MultiState, NotKnown> {
    let pair = Pair {
        a: (eye.width(), eye.middle()),
        b: (eye.width(), eye.middle()),
    };
    let straight: Vec<(Vec2, Vec2)> = matches
        .iter()
        .map(|m| (eye.lens.undistort(m.a), eye.lens.undistort(m.b)))
        .collect();
    let tie = pair.tie(&straight).ok_or(NotKnown::Disagree)?;
    let kept: Vec<Match> = matches
        .iter()
        .zip(&tie.agree)
        .filter_map(|(m, &ok)| ok.then_some(*m))
        .collect();
    if kept.len() < MIN_PAIR_POINTS / 2 {
        return Err(NotKnown::Disagree);
    }
    let straight_kept: Vec<(Vec2, Vec2)> = kept
        .iter()
        .map(|m| (eye.lens.undistort(m.a), eye.lens.undistort(m.b)))
        .collect();
    let focals = FOCAL_SCALES.map(|s| s * eye.width());
    let mut seeds: Vec<(f64, Step)> = Vec::new();
    for f in focals {
        for (_, (fa, _), step) in pair.guesses(&tie.f, &straight_kept, &[f], &[f]) {
            let apart = seeds.iter().all(|(was, _)| (was / fa).ln().abs() > 0.25);
            if seeds.len() < 4 && apart {
                seeds.push((fa, step));
            }
        }
    }
    let mut best: Option<(f64, f64, f64, Step)> = None;
    for (f, first) in seeds {
        let alone = Refine::new((*eye, *eye), proj_frame, &kept, first);
        let mut x = vec![0.0; CAMERAS];
        (x[0], x[1]) = (f.ln(), f.ln());
        (x[7], x[8]) = (eye.lens.k1, eye.lens.k1);
        let Some(Fit { mut x, .. }) = refine(&alone, x) else {
            continue;
        };
        let Some(v_alone) = alone.views(&x) else {
            continue;
        };
        let Some(p_init) = alone.projector_of(&v_alone) else {
            continue;
        };
        let Some(together) = alone.with_projector(&kept, &p_init) else {
            continue;
        };
        x.extend([0.0; PROJECTOR]);
        let Some(fit) = refine(&together, x) else {
            continue;
        };
        let Some(v) = together.views(&fit.x) else {
            continue;
        };
        let front = kept
            .iter()
            .filter(|m| {
                let (ra, rb) = together.rays(&v, m);
                v.b.in_front(ra, rb)
            })
            .count();
        if front as f64 > 0.85 * kept.len() as f64 && best.as_ref().is_none_or(|b| fit.sigma < b.0)
        {
            let f_avg = (v.fa * v.fb).sqrt();
            let k_avg = 0.5 * (v.lens.0.k1 + v.lens.1.k1);
            best = Some((fit.sigma, f_avg, k_avg, v.b));
        }
    }
    let Some((_, focal_px, k1, step_b)) = best else {
        return Err(NotKnown::Unsure);
    };
    let mut poses = vec![None; num_views];
    poses[va] = Some(identity_step());
    poses[vb] = Some(step_b);
    Ok(MultiState {
        focal_px,
        k1,
        poses,
        ref_view: vb,
        projector: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
    })
}

fn lens_of(eye: &Eye, k1: f64) -> LensDistortion {
    LensDistortion { k1, ..eye.lens }
}

fn triangulate_point(
    eye: &Eye,
    k1: f64,
    f: f64,
    obs: &[(usize, Vec2)],
    poses: &[Option<Step>],
) -> Option<[f64; 3]> {
    let lens = lens_of(eye, k1);
    let mid = eye.middle();
    let mut rows: Vec<[f64; 4]> = Vec::with_capacity(obs.len() * 2);
    let mut used = 0usize;
    for &(vi, c) in obs {
        let Some(p) = poses.get(vi).and_then(|s| s.as_ref()) else {
            continue;
        };
        let u = ray(lens.undistort(c), f, mid);
        let r = p.turn;
        let t = p.way;
        rows.push([
            u[0] * r[2][0] - r[0][0],
            u[0] * r[2][1] - r[0][1],
            u[0] * r[2][2] - r[0][2],
            u[0] * t[2] - t[0],
        ]);
        rows.push([
            u[1] * r[2][0] - r[1][0],
            u[1] * r[2][1] - r[1][1],
            u[1] * r[2][2] - r[1][2],
            u[1] * t[2] - t[1],
        ]);
        used += 1;
    }
    if used < 2 {
        return None;
    }
    let v = least(&rows)?;
    if v[3].abs() < 1e-12 {
        return None;
    }
    let x = [v[0] / v[3], v[1] / v[3], v[2] / v[3]];
    if !x.iter().all(|c| c.is_finite()) {
        return None;
    }
    let front = obs
        .iter()
        .filter_map(|(vi, _)| poses.get(*vi)?.as_ref())
        .all(|p| add3(mul_v(&p.turn, x), p.way)[2] > 0.01);
    front.then_some(x)
}

fn triangulate_all(eye: &Eye, tracks: &[Track], state: &MultiState) -> Vec<Option<[f64; 3]>> {
    tracks
        .iter()
        .map(|t| triangulate_point(eye, state.k1, state.focal_px, &t.obs, &state.poses))
        .collect()
}

fn localize_remaining(eye: &Eye, tracks: &[Track], state: &mut MultiState) {
    let mut dice = Dice(99);
    for _ in 0..state.poses.len() {
        let pts = triangulate_all(eye, tracks, state);
        let next = (0..state.poses.len())
            .filter(|&vi| state.poses[vi].is_none())
            .map(|vi| {
                let pairs: Vec<([f64; 3], Vec2)> = tracks
                    .iter()
                    .zip(&pts)
                    .filter_map(|(t, x)| {
                        let x = (*x)?;
                        let c = t.obs.iter().find(|(v, _)| *v == vi)?.1;
                        Some((x, c))
                    })
                    .collect();
                (pairs.len(), vi, pairs)
            })
            .max_by_key(|(n, _, _)| *n);
        let Some((count, vi, pairs)) = next else {
            break;
        };
        if count < MIN_PNP_POINTS {
            break;
        }
        if let Some(step) = solve_pnp(eye, state.focal_px, state.k1, &pairs, &mut dice) {
            state.poses[vi] = Some(step);
        } else {
            break;
        }
    }
}

fn project_px(step: &Step, x: [f64; 3], f: f64, mid: Vec2, lens: &LensDistortion) -> Option<Vec2> {
    let q = add3(mul_v(&step.turn, x), step.way);
    if q[2] <= 1e-6 {
        return None;
    }
    let ideal = Vec2::new(f * q[0] / q[2] + mid.x, f * q[1] / q[2] + mid.y);
    Some(lens.distort(ideal))
}

fn invert_3x3(m: &M3) -> Option<M3> {
    let c0 = cross3(m[1], m[2]);
    let c1 = cross3(m[2], m[0]);
    let c2 = cross3(m[0], m[1]);
    let det = dot3(m[0], c0);
    if det.abs() < 1e-18 || !det.is_finite() {
        return None;
    }
    let inv = 1.0 / det;
    Some(transpose(&[
        scale3(c0, inv),
        scale3(c1, inv),
        scale3(c2, inv),
    ]))
}

fn project_so3(raw: M3) -> Option<M3> {
    let mut r = raw;
    for _ in 0..8 {
        let inv = invert_3x3(&r)?;
        let inv_t = transpose(&inv);
        r = [0, 1, 2].map(|i| [0, 1, 2].map(|j| 0.5 * (r[i][j] + inv_t[i][j])));
    }
    let det = dot3(r[0], cross3(r[1], r[2]));
    if det < 0.0 {
        return None;
    }
    Some(r)
}

fn pnp_dlt(sample: &[([f64; 3], Vec2)]) -> Option<Step> {
    let n = sample.len() as f64;
    let mut mean = [0.0; 3];
    for (x, _) in sample {
        mean = add3(mean, *x);
    }
    mean = scale3(mean, 1.0 / n);
    let avg_dist = sample
        .iter()
        .map(|(x, _)| len3(sub3(*x, mean)))
        .sum::<f64>()
        / n;
    if avg_dist < 1e-9 {
        return None;
    }
    let s = 3.0_f64.sqrt() / avg_dist;
    let mut rows: Vec<[f64; 12]> = Vec::with_capacity(sample.len() * 2);
    for (x, u) in sample {
        let xn = scale3(sub3(*x, mean), s);
        let p = [xn[0], xn[1], xn[2], 1.0];
        rows.push([
            p[0],
            p[1],
            p[2],
            p[3],
            0.0,
            0.0,
            0.0,
            0.0,
            -u.x * p[0],
            -u.x * p[1],
            -u.x * p[2],
            -u.x * p[3],
        ]);
        rows.push([
            0.0,
            0.0,
            0.0,
            0.0,
            p[0],
            p[1],
            p[2],
            p[3],
            -u.y * p[0],
            -u.y * p[1],
            -u.y * p[2],
            -u.y * p[3],
        ]);
    }
    let v = least(&rows)?;
    let mut r_raw: M3 = [0, 1, 2].map(|i| [0, 1, 2].map(|j| v[i * 4 + j] * s));
    let mut t_raw = [0, 1, 2]
        .map(|i| v[i * 4 + 3] - dot3([v[i * 4], v[i * 4 + 1], v[i * 4 + 2]], scale3(mean, s)));
    let front = sample
        .iter()
        .filter(|(x, _)| add3(mul_v(&r_raw, *x), t_raw)[2] > 0.0)
        .count();
    if front * 2 < sample.len() {
        r_raw = r_raw.map(|row| scale3(row, -1.0));
        t_raw = scale3(t_raw, -1.0);
    }
    let scale = (len3([r_raw[0][0], r_raw[1][0], r_raw[2][0]])
        + len3([r_raw[0][1], r_raw[1][1], r_raw[2][1]])
        + len3([r_raw[0][2], r_raw[1][2], r_raw[2][2]]))
        / 3.0;
    if scale < 1e-12 {
        return None;
    }
    let r = project_so3(r_raw.map(|row| scale3(row, 1.0 / scale)))?;
    let t = scale3(t_raw, 1.0 / scale);
    Some(Step { turn: r, way: t })
}

fn solve_pnp(
    eye: &Eye,
    f: f64,
    k1: f64,
    pairs: &[([f64; 3], Vec2)],
    dice: &mut Dice,
) -> Option<Step> {
    let lens = lens_of(eye, k1);
    let mid = eye.middle();
    let norm_pairs: Vec<([f64; 3], Vec2)> = pairs
        .iter()
        .map(|&(x, c)| {
            let cu = lens.undistort(c);
            (x, Vec2::new((cu.x - mid.x) / f, (cu.y - mid.y) / f))
        })
        .collect();
    let mut best: Option<(usize, f64, Step)> = None;
    for _ in 0..80 {
        let sample: Vec<_> = (0..6)
            .map(|_| norm_pairs[dice.below(norm_pairs.len())])
            .collect();
        let Some(step) = pnp_dlt(&sample) else {
            continue;
        };
        let mut errs: Vec<f64> = pairs
            .iter()
            .filter_map(|&(x, c)| project_px(&step, x, f, mid, &lens).map(|p| p.distance(c)))
            .collect();
        let inliers = errs.iter().filter(|&&e| e < 8.0).count();
        let Some(med) = median(&mut errs) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|b| inliers > b.0 || (inliers == b.0 && med < b.1))
        {
            best = Some((inliers, med, step));
        }
    }
    let (_, _, init) = best?;
    let inliers: Vec<([f64; 3], Vec2)> = pairs
        .iter()
        .filter(|&&(x, c)| {
            project_px(&init, x, f, mid, &lens).is_some_and(|p| p.distance(c) < 12.0)
        })
        .copied()
        .collect();
    if inliers.len() < MIN_PNP_POINTS {
        return Some(init);
    }
    refine_pnp(init, &inliers, f, mid, &lens)
}

fn refine_pnp(
    init: Step,
    pairs: &[([f64; 3], Vec2)],
    f: f64,
    mid: Vec2,
    lens: &LensDistortion,
) -> Option<Step> {
    let mut x = [0.0; 6];
    let step_at = |p: &[f64; 6]| Step {
        turn: mul(&turn([p[0], p[1], p[2]]), &init.turn),
        way: add3(init.way, [p[3], p[4], p[5]]),
    };
    let res_at = |p: &[f64; 6]| -> Option<Vec<f64>> {
        let s = step_at(p);
        let mut r = Vec::with_capacity(pairs.len() * 2);
        for &(pt, c) in pairs {
            let proj = project_px(&s, pt, f, mid, lens)?;
            r.push(proj.x - c.x);
            r.push(proj.y - c.y);
        }
        Some(r)
    };
    let mut r = res_at(&x)?;
    let mut damp = 1e-3;
    for _ in 0..15 {
        let mut abs_r: Vec<f64> = r.iter().map(|v| v.abs()).collect();
        let sigma = (1.4826 * median(&mut abs_r)?).max(0.2);
        let mut h = vec![vec![0.0; 6]; 6];
        let mut g = vec![0.0; 6];
        let mut cols = Vec::with_capacity(6);
        for k in 0..6 {
            let mut up = x;
            let mut dn = x;
            up[k] += 1e-6;
            dn[k] -= 1e-6;
            let ru = res_at(&up).unwrap_or_else(|| r.clone());
            let rd = res_at(&dn).unwrap_or_else(|| r.clone());
            let col: Vec<f64> = ru.iter().zip(&rd).map(|(u, d)| (u - d) / 2e-6).collect();
            cols.push(col);
        }
        for (i, &ri) in r.iter().enumerate() {
            let w = (HUBER * sigma / ri.abs().max(1e-12)).min(1.0);
            for a in 0..6 {
                g[a] += w * cols[a][i] * ri;
                for b in 0..6 {
                    h[a][b] += w * cols[a][i] * cols[b][i];
                }
            }
        }
        for (i, row) in h.iter_mut().enumerate() {
            row[i] += damp * row[i] + 1e-9;
        }
        let Some(dx) = crate::stereo_fit::solve(&h, &g) else {
            break;
        };
        let mut y = x;
        for (yi, di) in y.iter_mut().zip(&dx) {
            *yi -= *di;
        }
        if let Some(ry) = res_at(&y) {
            let cost = |v: &[f64]| v.iter().map(|e| huber_val(*e / sigma)).sum::<f64>();
            if cost(&ry) < cost(&r) {
                x = y;
                r = ry;
                damp = (damp * 0.3).max(1e-9);
                continue;
            }
        }
        damp *= 5.0;
    }
    Some(step_at(&x))
}

fn fit_projector_matrix(
    tracks: &[Track],
    pts: &[Option<[f64; 3]>],
    half: f64,
    mid: Vec2,
) -> Option<[[f64; 4]; 3]> {
    let seen: Vec<([f64; 3], [f64; 2])> = tracks
        .iter()
        .zip(pts)
        .filter_map(|(t, x)| Some(((*x)?, [(t.p.x - mid.x) / half, (t.p.y - mid.y) / half])))
        .collect();
    if seen.len() < 8 {
        return None;
    }
    let mut dists: Vec<f64> = seen.iter().map(|(x, _)| len3(*x)).collect();
    let size = 1.0 / median(&mut dists)?.max(1e-9);
    let mut weights = vec![1.0; seen.len()];
    let mut out = None;
    for _ in 0..4 {
        let mut rows: Vec<[f64; 12]> = Vec::with_capacity(seen.len() * 2);
        for ((x, q), &w) in seen.iter().zip(&weights) {
            let xs = scale3(*x, size * w);
            let a = [xs[0], xs[1], xs[2], w];
            rows.push([
                a[0],
                a[1],
                a[2],
                a[3],
                0.0,
                0.0,
                0.0,
                0.0,
                -q[0] * a[0],
                -q[0] * a[1],
                -q[0] * a[2],
                -q[0] * a[3],
            ]);
            rows.push([
                0.0,
                0.0,
                0.0,
                0.0,
                a[0],
                a[1],
                a[2],
                a[3],
                -q[1] * a[0],
                -q[1] * a[1],
                -q[1] * a[2],
                -q[1] * a[3],
            ]);
        }
        let v = least(&rows)?;
        let mat: [[f64; 4]; 3] = [
            [v[0] * size, v[1] * size, v[2] * size, v[3]],
            [v[4] * size, v[5] * size, v[6] * size, v[7]],
            [v[8] * size, v[9] * size, v[10] * size, v[11]],
        ];
        let errs: Vec<(f64, f64)> = seen
            .iter()
            .map(|(x, q)| {
                let y = proj_mul(&mat, *x);
                let d = (y[0] / y[2] - q[0]).hypot(y[1] / y[2] - q[1]) * half;
                (d, y[2].abs().max(1e-9))
            })
            .collect();
        let mut mags: Vec<f64> = errs.iter().map(|(d, _)| *d).collect();
        let usual = (1.5 * median(&mut mags)?).max(0.05);
        for (w, (d, z)) in weights.iter_mut().zip(errs) {
            *w = (usual / d.max(1e-9)).min(1.0) / z;
        }
        out = Some(mat);
    }
    out
}

fn proj_mul(p: &[[f64; 4]; 3], x: [f64; 3]) -> [f64; 3] {
    [
        p[0][0] * x[0] + p[0][1] * x[1] + p[0][2] * x[2] + p[0][3],
        p[1][0] * x[0] + p[1][1] * x[1] + p[1][2] * x[2] + p[1][3],
        p[2][0] * x[0] + p[2][1] * x[1] + p[2][2] * x[2] + p[2][3],
    ]
}

fn rebase_to_view_zero(state: &mut MultiState, pts: &mut [Option<[f64; 3]>]) {
    let Some(s0) = state.poses[0] else {
        return;
    };
    let r0_t = transpose(&s0.turn);
    let c0 = scale3(mul_v(&r0_t, s0.way), -1.0);
    // For every view: x_v = R_v * (R_0^T x' + c0) + t_v = (R_v R_0^T) x' + (R_v c0 + t_v)
    for slot in state.poses.iter_mut().flatten() {
        slot.way = add3(mul_v(&slot.turn, c0), slot.way);
        slot.turn = mul(&slot.turn, &r0_t);
    }
    for x in pts.iter_mut().flatten() {
        *x = add3(mul_v(&s0.turn, *x), s0.way);
    }
    // Projector: P * [R_0^T x' + c0; 1]
    let p_old = state.projector;
    let p_3x3 = [0, 1, 2].map(|i| [p_old[i][0], p_old[i][1], p_old[i][2]]);
    let p_new_3x3 = mul(&p_3x3, &r0_t);
    let p_t = [p_old[0][3], p_old[1][3], p_old[2][3]];
    let p_new_t = add3(mul_v(&p_3x3, c0), p_t);
    state.projector = [0, 1, 2].map(|i| {
        [
            p_new_3x3[i][0],
            p_new_3x3[i][1],
            p_new_3x3[i][2],
            p_new_t[i],
        ]
    });
    // Normalize scale so ref_view stays at unit distance from view 0.
    let ref_dist = state.poses[state.ref_view]
        .map_or(1.0, |s| len3(s.way))
        .max(1e-9);
    if (ref_dist - 1.0).abs() > 1e-6 {
        let inv = 1.0 / ref_dist;
        for slot in state.poses.iter_mut().flatten() {
            slot.way = scale3(slot.way, inv);
        }
        for x in pts.iter_mut().flatten() {
            *x = scale3(*x, inv);
        }
        for row in &mut state.projector {
            row[0] *= ref_dist;
            row[1] *= ref_dist;
            row[2] *= ref_dist;
        }
    }
}

#[path = "stereo_multi_ba.rs"]
mod ba;
use ba::{collect_active_tracks, huber_val, validate_and_build, BundleProblem};

#[cfg(test)]
#[path = "stereo_multi_tests.rs"]
mod tests;
