//! Multi-camera fusion in projector space (`multicam-merge`):
//!
//! Combines multiple calibrated views of the same projector scan pixel by pixel:
//! - Reached by any camera (`reached`, `view_count`).
//! - Picks the cleanest, sharpest view per projector pixel and per mapped surface.
//! - Resolves glare/clipping troubles whenever another camera sees the same projector pixel cleanly.
//! - Flags `unsure` pixels where cameras disagree with the fitted room geometry (a flat homography
//!   for planar walls or the eight-point epipolar fit in [`crate::stereo_fit`] for 3D rooms) by
//!   more than three times the usual noise (via [`crate::agreement_check`]), catching bounced or
//!   mirror light without using a broken single-shift comparison.

use crate::agreement_check::{
    check_epipolar_agreement, check_flat_agreement, epipolar_line_distance, AgreementVerdict,
    MeaningfulAgreement, SharedObservation, MIN_AGREE_SHARE, MIN_SHARED_POINTS, MOVED_MESSAGE,
    SCAN_AGAIN_LABEL, TOO_FEW_MESSAGE,
};
use crate::correspondence::{pixel_near, Correspondence};
use crate::stereo_fit::{mul_v, transpose, Pair};
use crate::{trouble, Gray};
use lumap_core::geom::Vec2;
use std::collections::HashMap;

/// Legacy constant retained for API compatibility; real agreement uses robust 3-sigma noise
/// bounds inside [`crate::agreement_check`].
pub const DISAGREE_PX: f64 = 2.0;

/// Maximum median residual (pixels) accepted for a flat-wall or epipolar room fit.
const MAX_MODEL_MEDIAN_PX: f64 = 2.5;

/// One camera's decoded scan data aligned onto a projector's coordinate grid.
#[derive(Debug, Clone, Copy)]
pub struct CameraViewInput<'a> {
    /// Logical camera identifier (`"main"`, `"side"`, etc.).
    pub camera_id: &'a str,
    /// Decoded camera-to-projector correspondence map.
    pub corr: &'a Correspondence,
    /// Full-white camera frame.
    pub white: &'a Gray,
    /// Full-black camera frame.
    pub black: &'a Gray,
    /// Optional per-pixel finest-unread stripe map (`255` = unlit).
    pub unread: Option<&'a Gray>,
}

/// Summary of what one camera added to the merged projector map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraContribution {
    /// Camera identifier matching [`CameraViewInput::camera_id`].
    pub camera_id: String,
    /// Projector pixels reached by this camera.
    pub pixels_reached: usize,
    /// Projector pixels where this camera won best quality/sharpness.
    pub pixels_best: usize,
    /// Blind spots (not reached by camera 0) filled by this camera.
    pub blind_spots_filled: usize,
    /// Projector pixels where camera 0 suffered glare/washing/clipping but this camera was clean.
    pub glare_rescued: usize,
    /// Projector pixels where this camera disagreed with another view by `> DISAGREE_PX`.
    pub unsure_pixels: usize,
}

/// Per-projector-pixel fusion result across all participating cameras.
#[derive(Debug, Clone)]
pub struct MergedProjectorMap {
    /// Projector width in pixels.
    pub proj_w: u32,
    /// Projector height in pixels.
    pub proj_h: u32,
    /// Participating camera ids in order (index 0 = Main when present).
    pub camera_ids: Vec<String>,
    /// `255` when at least one camera decoded this projector pixel, `0` otherwise.
    pub reached: Vec<u8>,
    /// Number of cameras reaching each projector pixel.
    pub view_count: Vec<u8>,
    /// Winning camera index per projector pixel (`None` when unreached).
    pub best_camera: Vec<Option<u16>>,
    /// Confidence of the winning camera (`0..=255`).
    pub best_confidence: Vec<u8>,
    /// Sharpness/contrast score of the winning camera at each projector pixel.
    pub best_sharpness: Vec<f32>,
    /// True where views disagree by more than [`DISAGREE_PX`] (for example bounced light).
    pub unsure: Vec<bool>,
    /// True only when *every* camera reaching this projector pixel had trouble (clipped/washed/blur).
    pub trouble_everywhere: Vec<bool>,
    /// Per-camera statistics and additions beyond the primary view.
    pub contributions: Vec<CameraContribution>,
    /// Per-auxiliary-camera geometric agreement report against camera 0.
    pub pair_agreements: Vec<(String, MeaningfulAgreement)>,
}

#[derive(Debug, Clone, Copy)]
struct Sample {
    cam_idx: u16,
    conf: u8,
    sharpness: f32,
    has_trouble: bool,
}

impl MergedProjectorMap {
    /// Human-readable one-line summary per auxiliary camera describing blind spots and glare fixed.
    #[must_use]
    pub fn summary_lines(&self) -> Vec<String> {
        self.contributions
            .iter()
            .enumerate()
            .map(|(idx, c)| {
                if idx == 0 {
                    format!(
                        "{}: reached {} px (best {} px, {} unsure)",
                        c.camera_id, c.pixels_reached, c.pixels_best, c.unsure_pixels
                    )
                } else {
                    format!(
                        "{}: +{} blind spot px filled, {} glare px rescued, best for {} px ({} unsure)",
                        c.camera_id, c.blind_spots_filled, c.glare_rescued, c.pixels_best, c.unsure_pixels
                    )
                }
            })
            .collect()
    }

    /// Returns `(mean_best_sharpness, sharpest_camera_id)` over `proj_box` (`[x, y, w, h]`).
    #[must_use]
    pub fn surface_focus_score(&self, proj_box: [u32; 4]) -> (f32, Option<&str>) {
        let [bx, by, bw, bh] = proj_box;
        let x0 = bx.min(self.proj_w);
        let y0 = by.min(self.proj_h);
        let x1 = bx.saturating_add(bw).min(self.proj_w);
        let y1 = by.saturating_add(bh).min(self.proj_h);
        let mut cam_sums = vec![(0.0_f64, 0usize); self.camera_ids.len()];
        let mut total = 0.0_f64;
        let mut count = 0usize;

        for py in y0..y1 {
            for px in x0..x1 {
                let idx = (py * self.proj_w + px) as usize;
                if let Some(cam) = self.best_camera[idx] {
                    let s = f64::from(self.best_sharpness[idx]);
                    total += s;
                    count += 1;
                    if let Some(entry) = cam_sums.get_mut(usize::from(cam)) {
                        entry.0 += s;
                        entry.1 += 1;
                    }
                }
            }
        }
        let best_cam = cam_sums
            .iter()
            .enumerate()
            .filter(|(_, (_, c))| *c > 0)
            .max_by(|(_, a), (_, b)| (a.0 / a.1 as f64).total_cmp(&(b.0 / b.1 as f64)))
            .and_then(|(i, _)| self.camera_ids.get(i).map(String::as_str));
        let mean = if count > 0 {
            (total / count as f64) as f32
        } else {
            0.0
        };
        (mean, best_cam)
    }

    /// Fraction of reached pixels inside `proj_box` where *every* camera seeing them had trouble.
    #[must_use]
    pub fn unresolved_trouble_fraction(&self, proj_box: [u32; 4]) -> f64 {
        let [bx, by, bw, bh] = proj_box;
        let x0 = bx.min(self.proj_w);
        let y0 = by.min(self.proj_h);
        let x1 = bx.saturating_add(bw).min(self.proj_w);
        let y1 = by.saturating_add(bh).min(self.proj_h);
        let (mut reached, mut troubled) = (0usize, 0usize);
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = (py * self.proj_w + px) as usize;
                if self.reached[idx] > 0 {
                    reached += 1;
                    if self.trouble_everywhere[idx] {
                        troubled += 1;
                    }
                }
            }
        }
        if reached == 0 {
            0.0
        } else {
            troubled as f64 / reached as f64
        }
    }
}

struct SharedPair {
    proj_xy: (u32, u32),
    obs: SharedObservation,
}

/// Collects 1:1 shared correspondences keyed by rounded projector pixel `(px, py)`.
///
/// Picks the highest-confidence camera reading in each view when multiple camera pixels map to
/// the same projector pixel.
fn collect_shared_observations(
    cam0: &Correspondence,
    camk: &Correspondence,
    pw: u32,
    ph: u32,
    cam0_mirror: Option<&[bool]>,
    camk_mirror: Option<&[bool]>,
) -> Vec<SharedPair> {
    let mut cam0_best: HashMap<(u32, u32), (u8, Vec2, bool)> = HashMap::new();
    for cy in 0..cam0.cam_h {
        for cx in 0..cam0.cam_w {
            let Some(p) = cam0.get(cx, cy) else {
                continue;
            };
            if p.x < 0.0 || p.y < 0.0 || p.x >= f64::from(pw) || p.y >= f64::from(ph) {
                continue;
            }
            let at = pixel_near(p, pw, ph);
            let c_idx = (cy * cam0.cam_w + cx) as usize;
            let conf = cam0.confidence.get(c_idx).copied().unwrap_or(128);
            let mirror = cam0_mirror
                .and_then(|m| m.get(c_idx).copied())
                .unwrap_or(false);
            let replace = cam0_best
                .get(&at)
                .is_none_or(|&(prev_conf, _, _)| conf > prev_conf);
            if replace {
                cam0_best.insert(at, (conf, Vec2::new(f64::from(cx), f64::from(cy)), mirror));
            }
        }
    }

    let mut camk_best: HashMap<(u32, u32), (u8, Vec2, bool)> = HashMap::new();
    for cy in 0..camk.cam_h {
        for cx in 0..camk.cam_w {
            let Some(p) = camk.get(cx, cy) else {
                continue;
            };
            if p.x < 0.0 || p.y < 0.0 || p.x >= f64::from(pw) || p.y >= f64::from(ph) {
                continue;
            }
            let at = pixel_near(p, pw, ph);
            if !cam0_best.contains_key(&at) {
                continue;
            }
            let c_idx = (cy * camk.cam_w + cx) as usize;
            let conf = camk.confidence.get(c_idx).copied().unwrap_or(128);
            let mirror = camk_mirror
                .and_then(|m| m.get(c_idx).copied())
                .unwrap_or(false);
            let replace = camk_best
                .get(&at)
                .is_none_or(|&(prev_conf, _, _)| conf > prev_conf);
            if replace {
                camk_best.insert(at, (conf, Vec2::new(f64::from(cx), f64::from(cy)), mirror));
            }
        }
    }

    let mut out: Vec<SharedPair> = camk_best
        .into_iter()
        .filter_map(|(proj_xy, (_, cam_b, mb))| {
            let &(_, cam_a, ma) = cam0_best.get(&proj_xy)?;
            Some(SharedPair {
                proj_xy,
                obs: SharedObservation {
                    cam_a,
                    cam_b,
                    mirror_hint: ma || mb,
                },
            })
        })
        .collect();
    // Deterministic order so RANSAC seeds give repeatable results.
    out.sort_by_key(|p| (p.proj_xy.1, p.proj_xy.0));
    out
}

/// Converts a fundamental matrix from normalised half-width camera coords into pixel coords.
fn fundamental_to_pixels(
    f: &[[f64; 3]; 3],
    a: (f64, Vec2),
    b: (f64, Vec2),
) -> Option<[[f64; 3]; 3]> {
    let sa = (a.0 * 0.5).max(1.0);
    let sb = (b.0 * 0.5).max(1.0);
    let t_a = [
        [1.0 / sa, 0.0, -a.1.x / sa],
        [0.0, 1.0 / sa, -a.1.y / sa],
        [0.0, 0.0, 1.0],
    ];
    let t_b = [
        [1.0 / sb, 0.0, -b.1.x / sb],
        [0.0, 1.0 / sb, -b.1.y / sb],
        [0.0, 0.0, 1.0],
    ];
    let tmp: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| f[i][0] * t_a[0][j] + f[i][1] * t_a[1][j] + f[i][2] * t_a[2][j])
    });
    let mut out: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            t_b[0][i] * tmp[0][j] + t_b[1][i] * tmp[1][j] + t_b[2][i] * tmp[2][j]
        })
    });
    let peak = out
        .iter()
        .flatten()
        .fold(0.0_f64, |acc, &v| acc.max(v.abs()));
    if !peak.is_finite() || peak < 1e-18 {
        return None;
    }
    for row in &mut out {
        for v in row {
            *v /= peak;
        }
    }
    Some(out)
}

fn epipolar_hit_error(l1: [f64; 3], l2: [f64; 3], pt: Vec2) -> f64 {
    let denom = l1[0].hypot(l1[1]) * l2[0].hypot(l2[1]);
    let cw = l1[0] * l2[1] - l1[1] * l2[0];
    if denom < 1e-12
        || !denom.is_finite()
        || !cw.is_finite()
        || cw.abs() <= 0.15 * denom
        || cw.abs() < 1e-12
    {
        return 0.0;
    }
    let cx = l1[1] * l2[2] - l1[2] * l2[1];
    let cy = l1[2] * l2[0] - l1[0] * l2[2];
    Vec2::new(cx / cw, cy / cw).distance(pt)
}

/// Checks three-view consistency across camera A, camera B, and the projector using pairwise
/// epipolar distances and two-line intersections, returning `(strict_inlier_share, median_px)`.
fn trifocal_agreement(
    shared: &[SharedPair],
    f_ab: &[[f64; 3]; 3],
    f_pa: &[[f64; 3]; 3],
    f_pb: &[[f64; 3]; 3],
) -> (f64, f64) {
    let (f_ab_t, f_pa_t, f_pb_t) = (transpose(f_ab), transpose(f_pa), transpose(f_pb));
    let mut errs = Vec::with_capacity(shared.len());
    let mut strict_ok = 0usize;
    for s in shared {
        let p = Vec2::new(f64::from(s.proj_xy.0), f64::from(s.proj_xy.1));
        let (a, b) = (s.obs.cam_a, s.obs.cam_b);
        let e_ab = epipolar_line_distance(f_ab, a, b).unwrap_or(f64::INFINITY);
        let e_pa = epipolar_line_distance(f_pa, p, a).unwrap_or(f64::INFINITY);
        let e_pb = epipolar_line_distance(f_pb, p, b).unwrap_or(f64::INFINITY);
        let (vp, va, vb) = ([p.x, p.y, 1.0], [a.x, a.y, 1.0], [b.x, b.y, 1.0]);
        let eb = epipolar_hit_error(mul_v(f_ab, va), mul_v(f_pb, vp), b);
        let ea = epipolar_hit_error(mul_v(&f_ab_t, vb), mul_v(f_pa, vp), a);
        let ep = epipolar_hit_error(mul_v(&f_pa_t, va), mul_v(&f_pb_t, vb), p);
        let err = e_ab.max(e_pa).max(e_pb).max(eb).max(ea).max(ep);
        strict_ok += usize::from(err <= DISAGREE_PX);
        errs.push(err);
    }
    if errs.is_empty() {
        return (0.0, f64::INFINITY);
    }
    errs.sort_by(f64::total_cmp);
    (strict_ok as f64 / errs.len() as f64, errs[errs.len() / 2])
}

/// Checks whether two views and the projector fit one room using a planar homography for flat
/// walls or three-view epipolar consistency (camera A, camera B, and projector) for 3D rooms.
fn check_room_agreement(
    cam0: &Correspondence,
    camk: &Correspondence,
    shared: &[SharedPair],
) -> MeaningfulAgreement {
    let obs: Vec<SharedObservation> = shared.iter().map(|s| s.obs).collect();
    if obs.len() < MIN_SHARED_POINTS {
        return check_flat_agreement(&obs, 42);
    }
    let flat = check_flat_agreement(&obs, 42);
    if flat.verdict == AgreementVerdict::Agreed
        && flat.median_err_px.is_some_and(|m| m <= MAX_MODEL_MEDIAN_PX)
    {
        return flat;
    }

    let spec = |w: u32, h: u32| {
        (
            f64::from(w.max(1)),
            Vec2::new(f64::from(w) * 0.5, f64::from(h) * 0.5),
        )
    };
    let a_spec = spec(cam0.cam_w, cam0.cam_h);
    let b_spec = spec(camk.cam_w, camk.cam_h);
    let p_spec = spec(cam0.proj_w.max(camk.proj_w), cam0.proj_h.max(camk.proj_h));
    let proj_pt = |s: &SharedPair| Vec2::new(f64::from(s.proj_xy.0), f64::from(s.proj_xy.1));
    let ab_pts: Vec<(Vec2, Vec2)> = obs.iter().map(|o| (o.cam_a, o.cam_b)).collect();
    let pa_pts: Vec<(Vec2, Vec2)> = shared.iter().map(|s| (proj_pt(s), s.obs.cam_a)).collect();
    let pb_pts: Vec<(Vec2, Vec2)> = shared.iter().map(|s| (proj_pt(s), s.obs.cam_b)).collect();
    let pair_ab = Pair {
        a: a_spec,
        b: b_spec,
    };
    let pair_pa = Pair {
        a: p_spec,
        b: a_spec,
    };
    let pair_pb = Pair {
        a: p_spec,
        b: b_spec,
    };
    // If view A already sees a flat wall, a failed flat fit against view B proves motion.
    if pair_pa.flat_share(&pa_pts) <= 0.90 {
        if let (Some(tie_ab), Some(tie_pa), Some(tie_pb)) = (
            pair_ab.tie(&ab_pts),
            pair_pa.tie(&pa_pts),
            pair_pb.tie(&pb_pts),
        ) {
            let strict_share =
                tie_ab.agree.iter().filter(|&&ok| ok).count() as f64 / obs.len() as f64;
            if let (Some(f_ab), Some(f_pa), Some(f_pb)) = (
                fundamental_to_pixels(&tie_ab.f, a_spec, b_spec),
                fundamental_to_pixels(&tie_pa.f, p_spec, a_spec),
                fundamental_to_pixels(&tie_pb.f, p_spec, b_spec),
            ) {
                let (tri_share, tri_med) = trifocal_agreement(shared, &f_ab, &f_pa, &f_pb);
                let mut epi = check_epipolar_agreement(&obs, &f_ab);
                let epi_ok = epi.verdict == AgreementVerdict::Agreed
                    && epi.median_err_px.is_some_and(|m| m <= MAX_MODEL_MEDIAN_PX)
                    && strict_share >= MIN_AGREE_SHARE
                    && tri_share >= MIN_AGREE_SHARE
                    && tri_med <= MAX_MODEL_MEDIAN_PX;
                if epi_ok {
                    return epi;
                }
                if epi.verdict != AgreementVerdict::Moved {
                    epi.verdict = AgreementVerdict::Moved;
                    MOVED_MESSAGE.clone_into(&mut epi.headline);
                    epi.action_label = Some(SCAN_AGAIN_LABEL);
                }
                return epi;
            }
        }
    }
    if flat.verdict == AgreementVerdict::Moved {
        return flat;
    }
    MeaningfulAgreement {
        verdict: AgreementVerdict::Moved,
        shared_count: obs.len(),
        inlier_count: flat.inlier_count,
        unsure_count: obs.len().saturating_sub(flat.inlier_count),
        agree_share: flat.agree_share,
        unsure_share: 1.0 - flat.agree_share,
        median_err_px: flat.median_err_px,
        sigma_px: flat.sigma_px,
        unsure_indices: flat.unsure_indices,
        mirror_indices: flat.mirror_indices,
        headline: MOVED_MESSAGE.to_owned(),
        action_label: Some(SCAN_AGAIN_LABEL),
    }
}

fn mirror_flags(view: &CameraViewInput<'_>) -> Vec<bool> {
    let w = view.corr.cam_w;
    let h = view.corr.cam_h;
    let mut flags = vec![false; (w * h) as usize];
    for cy in 0..h {
        for cx in 0..w {
            let idx = (cy * w + cx) as usize;
            let white = view.white.get(cx, cy);
            let black = view.black.at(i64::from(cx), i64::from(cy));
            let unread = view.unread.map_or(0, |u| u.get(cx, cy));
            flags[idx] = white >= trouble::CLIPPED
                || (unread >= 4 && unread != trouble::UNLIT)
                || black > 180;
        }
    }
    flags
}

/// Evaluates all auxiliary views against camera 0 and flags `unsure` projector pixels.
fn evaluate_pairwise_agreements(
    views: &[CameraViewInput<'_>],
    pw: u32,
    ph: u32,
    unsure: &mut [bool],
    contributions: &mut [CameraContribution],
) -> Vec<(String, MeaningfulAgreement)> {
    let mut pair_agreements = Vec::new();
    if views.len() <= 1 {
        return pair_agreements;
    }
    let cam0 = &views[0];
    let cam0_mirror = mirror_flags(cam0);
    for (k, camk) in views.iter().enumerate().skip(1) {
        let camk_mirror = mirror_flags(camk);
        let shared = collect_shared_observations(
            cam0.corr,
            camk.corr,
            pw,
            ph,
            Some(&cam0_mirror),
            Some(&camk_mirror),
        );
        let rep = check_room_agreement(cam0.corr, camk.corr, &shared);
        if rep.verdict != AgreementVerdict::TooFewPoints {
            for &idx in &rep.unsure_indices {
                if let Some(pair) = shared.get(idx) {
                    let pidx = (pair.proj_xy.1 * pw + pair.proj_xy.0) as usize;
                    if pidx < unsure.len() && !unsure[pidx] {
                        unsure[pidx] = true;
                        if let Some(c) = contributions.get_mut(k) {
                            c.unsure_pixels += 1;
                        }
                    }
                }
            }
        }
        pair_agreements.push((camk.camera_id.to_string(), rep));
    }
    pair_agreements
}

/// Merges every camera view onto a common `(proj_w, proj_h)` grid.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn merge_projector_views(views: &[CameraViewInput<'_>]) -> MergedProjectorMap {
    let (pw, ph) = views
        .first()
        .map_or((0, 0), |v| (v.corr.proj_w.max(1), v.corr.proj_h.max(1)));
    let n_proj = (pw * ph) as usize;
    let mut buckets: Vec<Vec<Sample>> = vec![Vec::new(); n_proj];
    let camera_ids: Vec<String> = views.iter().map(|v| v.camera_id.to_string()).collect();

    for (cam_idx, v) in views.iter().enumerate() {
        for cy in 0..v.corr.cam_h {
            for cx in 0..v.corr.cam_w {
                let Some(p) = v.corr.get(cx, cy) else {
                    continue;
                };
                if p.x < 0.0 || p.y < 0.0 || p.x >= f64::from(pw) || p.y >= f64::from(ph) {
                    continue;
                }
                let (px, py) = pixel_near(p, pw, ph);
                let c_idx = (cy * v.corr.cam_w + cx) as usize;
                let w = v.white.get(cx, cy);
                let b = v.black.at(i64::from(cx), i64::from(cy));
                let contrast = f32::from(w.saturating_sub(b));
                let band = v.corr.band(c_idx);
                let conf = v.corr.confidence.get(c_idx).copied().unwrap_or(128);
                let unread_val = v.unread.map_or(0, |u| u.get(cx, cy));
                let has_trouble = w >= trouble::CLIPPED
                    || trouble::washed(w, b)
                    || (unread_val >= 4 && unread_val != trouble::UNLIT);
                let sharpness = (contrast + 1.0) / f32::from(1 + band);
                let idx = (py * pw + px) as usize;
                buckets[idx].push(Sample {
                    cam_idx: cam_idx as u16,
                    conf,
                    sharpness,
                    has_trouble,
                });
            }
        }
    }

    let mut reached = vec![0u8; n_proj];
    let mut view_count = vec![0u8; n_proj];
    let mut best_camera = vec![None; n_proj];
    let mut best_confidence = vec![0u8; n_proj];
    let mut best_sharpness = vec![0.0_f32; n_proj];
    let mut unsure = vec![false; n_proj];
    let mut trouble_everywhere = vec![false; n_proj];

    let mut contributions: Vec<CameraContribution> = camera_ids
        .iter()
        .map(|id| CameraContribution {
            camera_id: id.clone(),
            pixels_reached: 0,
            pixels_best: 0,
            blind_spots_filled: 0,
            glare_rescued: 0,
            unsure_pixels: 0,
        })
        .collect();

    // Detect cross-camera disagreement (e.g. bounced light or moved projector) against the
    // room geometry: homography for flat walls, eight-point epipolar fit for 3D rooms.
    let pair_agreements =
        evaluate_pairwise_agreements(views, pw, ph, &mut unsure, &mut contributions);

    for (idx, samples) in buckets.iter().enumerate() {
        if samples.is_empty() {
            continue;
        }
        reached[idx] = 255;

        let mut seen_mask = 0u64;
        let mut cam0_present = false;
        let mut cam0_had_trouble = false;
        let mut any_clean = false;

        for s in samples {
            if s.cam_idx < 64 {
                let bit = 1u64 << s.cam_idx;
                if (seen_mask & bit) == 0 {
                    seen_mask |= bit;
                    contributions[usize::from(s.cam_idx)].pixels_reached += 1;
                }
            }
            if s.cam_idx == 0 {
                cam0_present = true;
                if s.has_trouble {
                    cam0_had_trouble = true;
                }
            }
            if !s.has_trouble {
                any_clean = true;
            }
        }
        view_count[idx] = seen_mask.count_ones().min(255) as u8;
        trouble_everywhere[idx] = !any_clean;

        // Best camera: prefer clean views over troubled views, then highest (sharpness * conf).
        let winner = samples
            .iter()
            .max_by(|a, b| {
                let a_clean = !a.has_trouble;
                let b_clean = !b.has_trouble;
                a_clean
                    .cmp(&b_clean)
                    .then_with(|| a.sharpness.total_cmp(&b.sharpness))
                    .then_with(|| a.conf.cmp(&b.conf))
            })
            .copied();

        if let Some(best) = winner {
            let cidx = usize::from(best.cam_idx);
            best_camera[idx] = Some(best.cam_idx);
            best_confidence[idx] = best.conf;
            best_sharpness[idx] = best.sharpness;
            contributions[cidx].pixels_best += 1;
            if best.cam_idx != 0 && !cam0_present {
                contributions[cidx].blind_spots_filled += 1;
            }
            if best.cam_idx != 0 && cam0_had_trouble && !best.has_trouble {
                contributions[cidx].glare_rescued += 1;
            }
        }
    }

    MergedProjectorMap {
        proj_w: pw,
        proj_h: ph,
        camera_ids,
        reached,
        view_count,
        best_camera,
        best_confidence,
        best_sharpness,
        unsure,
        trouble_everywhere,
        contributions,
        pair_agreements,
    }
}

/// Result of placing and coarse-scanning a second camera (`multicam-place-by-light`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlacementReport {
    /// Share of projector pixels reached by the new camera that Main missed (`0..=1`).
    /// Zero when the join is refused because the projector or something large moved.
    pub added_coverage_fraction: f64,
    /// Median agreement residual in pixels, or `None` when fewer than
    /// [`MIN_SHARED_POINTS`] projector pixels overlap.
    pub median_agreement_px: Option<f64>,
    /// Detailed room-agreement result backing [`Self::summary`], when computed.
    pub agreement: Option<MeaningfulAgreement>,
    /// Plain summary shown in Place by light and on the scan's last page.
    pub summary: String,
}

/// Projects REX signal colour `[215, 255, 63, 255]` on every projector pixel no Main camera
/// pixel reaches, leaving already-seen pixels black (`[0, 0, 0, 255]`).
#[must_use]
pub fn unreached_signal_pattern(main_corr: &Correspondence) -> crate::Rgba {
    let pw = main_corr.proj_w.max(1);
    let ph = main_corr.proj_h.max(1);
    let mut reached = vec![false; (pw * ph) as usize];
    for cy in 0..main_corr.cam_h {
        for cx in 0..main_corr.cam_w {
            if let Some(p) = main_corr.get(cx, cy) {
                let (px, py) = pixel_near(p, pw, ph);
                reached[(py * pw + px) as usize] = true;
            }
        }
    }
    let mut data = Vec::with_capacity((pw * ph * 4) as usize);
    for r in reached {
        if r {
            data.extend_from_slice(&[0, 0, 0, 255]);
        } else {
            data.extend_from_slice(&[215, 255, 63, 255]);
        }
    }
    crate::Rgba {
        width: pw,
        height: ph,
        data,
    }
}

/// Evaluates how much unseen projector area `aux_corr` adds beyond `main_corr` and whether
/// both looks fit one room.
///
/// Refuses the join (`added_coverage_fraction = 0.0`) when under [`MIN_AGREE_SHARE`] agree, and
/// reports nothing about agreement when fewer than [`MIN_SHARED_POINTS`] projector pixels overlap.
#[must_use]
pub fn evaluate_second_camera_addition(
    main_corr: &Correspondence,
    aux_corr: &Correspondence,
) -> PlacementReport {
    let pw = main_corr.proj_w.max(aux_corr.proj_w).max(1);
    let ph = main_corr.proj_h.max(aux_corr.proj_h).max(1);
    let total = (pw * ph) as usize;
    let mut main_reached = vec![false; total];

    for cy in 0..main_corr.cam_h {
        for cx in 0..main_corr.cam_w {
            if let Some(p) = main_corr.get(cx, cy) {
                if p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(pw) && p.y < f64::from(ph) {
                    let (px, py) = pixel_near(p, pw, ph);
                    main_reached[(py * pw + px) as usize] = true;
                }
            }
        }
    }

    let mut aux_seen = vec![false; total];
    let mut added = 0usize;
    for cy in 0..aux_corr.cam_h {
        for cx in 0..aux_corr.cam_w {
            if let Some(p) = aux_corr.get(cx, cy) {
                if p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(pw) && p.y < f64::from(ph) {
                    let (px, py) = pixel_near(p, pw, ph);
                    let idx = (py * pw + px) as usize;
                    if !aux_seen[idx] {
                        aux_seen[idx] = true;
                        if !main_reached[idx] {
                            added += 1;
                        }
                    }
                }
            }
        }
    }

    let shared = collect_shared_observations(main_corr, aux_corr, pw, ph, None, None);
    let agreement = check_room_agreement(main_corr, aux_corr, &shared);
    let raw_coverage = added as f64 / total.max(1) as f64;
    let (added_coverage_fraction, median_agreement_px, summary) = match agreement.verdict {
        AgreementVerdict::TooFewPoints => (
            raw_coverage,
            None,
            format!(
                "Sees {:.0}% the wall camera cannot. {TOO_FEW_MESSAGE}",
                raw_coverage * 100.0
            ),
        ),
        AgreementVerdict::Moved => (0.0, agreement.median_err_px, agreement.headline.clone()),
        AgreementVerdict::Agreed => (
            raw_coverage,
            agreement.median_err_px,
            format!(
                "Sees {:.0}% the wall camera cannot. {}",
                raw_coverage * 100.0,
                agreement.headline
            ),
        ),
    };
    PlacementReport {
        added_coverage_fraction,
        median_agreement_px,
        agreement: Some(agreement),
        summary,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn identity_corr(w: u32, h: u32, min_x: u32, max_x: u32) -> Correspondence {
        let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
        let mut confidence = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in min_x..max_x.min(w) {
                let i = (y * w + x) as usize;
                proj[i] = [x as f32, y as f32];
                confidence[i] = 220;
            }
        }
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence,
            band: Vec::new(),
        }
    }

    #[test]
    fn aux_camera_fills_main_blind_spots_and_reports_contribution() {
        let main_corr = identity_corr(24, 24, 0, 12);
        let side_corr = identity_corr(24, 24, 8, 24);
        let white = Gray::from_fn(24, 24, |_, _| 200);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &white,
                black: &black,
                unread: None,
            },
        ]);

        assert!(merged.reached.iter().all(|&r| r == 255));
        assert_eq!(merged.contributions[1].blind_spots_filled, 12 * 24);
        assert!(merged
            .summary_lines()
            .iter()
            .any(|l| l.contains("blind spot px filled")));
    }

    #[test]
    fn clean_aux_view_clears_main_glare_trouble() {
        let main_corr = identity_corr(24, 24, 0, 24);
        let side_corr = identity_corr(24, 24, 0, 24);
        // Main clips on x in 6..12.
        let main_white = Gray::from_fn(24, 24, |x, _| if (6..12).contains(&x) { 255 } else { 200 });
        let side_white = Gray::from_fn(24, 24, |_, _| 190);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &main_white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &side_white,
                black: &black,
                unread: None,
            },
        ]);

        assert_eq!(merged.unresolved_trouble_fraction([0, 0, 24, 24]), 0.0);
        assert_eq!(merged.contributions[1].glare_rescued, 6 * 24);
    }

    #[test]
    fn bounced_light_disagreement_flags_unsure_pixels() {
        let main_corr = identity_corr(24, 24, 0, 24);
        let mut side_corr = identity_corr(24, 24, 0, 24);
        // Side camera suffers +4 px bounced-light error inside (8..12, 8..12).
        for y in 8..12 {
            for x in 8..12 {
                side_corr.proj[(y * 24 + x) as usize] = [(x + 4) as f32, y as f32];
            }
        }
        let white = Gray::from_fn(24, 24, |_, _| 200);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &white,
                black: &black,
                unread: None,
            },
        ]);

        assert!(merged.contributions[1].unsure_pixels >= 16);
        // Side's bounced-light ray from (9, 9) landed on projector pixel (13, 9), where it
        // disagrees with Main's reading of projector pixel (13, 9).
        assert!(merged.unsure[9 * 24 + 13]);
    }

    #[test]
    fn surface_focus_picks_sharpest_camera_view() {
        let mut main_corr = identity_corr(24, 24, 0, 24);
        main_corr.band = vec![3; 24 * 24]; // blurred / missed finest 3 bands
        let side_corr = identity_corr(24, 24, 0, 24); // exact band 0
        let main_white = Gray::from_fn(24, 24, |_, _| 140);
        let side_white = Gray::from_fn(24, 24, |_, _| 210);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &main_white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &side_white,
                black: &black,
                unread: None,
            },
        ]);

        let (score, best_cam) = merged.surface_focus_score([2, 2, 16, 16]);
        assert_eq!(best_cam, Some("side"));
        assert!(score > 100.0);
    }

    #[test]
    fn unreached_signal_and_placement_report_measure_added_coverage_and_agreement() {
        let main_corr = identity_corr(20, 20, 0, 12);
        let pattern = unreached_signal_pattern(&main_corr);
        // Column x=2 is reached -> black; column x=16 is unreached -> signal [215, 255, 63, 255].
        let reached_i = (5 * 20 + 2) * 4;
        assert_eq!(&pattern.data[reached_i..reached_i + 4], &[0, 0, 0, 255]);
        let unreached_i = (5 * 20 + 16) * 4;
        assert_eq!(
            &pattern.data[unreached_i..unreached_i + 4],
            &[215, 255, 63, 255]
        );

        let mut side_corr = identity_corr(20, 20, 8, 20);
        for y in 0..20 {
            for x in 8..12 {
                side_corr.proj[(y * 20 + x) as usize] = [x as f32 + 0.3, y as f32];
            }
        }
        let report = evaluate_second_camera_addition(&main_corr, &side_corr);
        assert!(
            (report.added_coverage_fraction - 0.40).abs() < 0.02,
            "{report:?}"
        );
        let Some(med) = report.median_agreement_px else {
            panic!("80 shared px >= 60");
        };
        assert!(med < 0.2, "{report:?}");
        assert!(report.summary.contains("40%"), "{report:?}");
        assert!(
            report.summary.contains("These two looks fit together ("),
            "{report:?}"
        );
        assert!(!report.summary.contains("agrees within"), "{report:?}");

        // Fewer than 60 shared projector pixels: never print "0.0 px" comfort.
        let small_main = identity_corr(20, 20, 0, 10);
        let small_side = identity_corr(20, 20, 8, 20); // only 2 * 20 = 40 shared px
        let too_few = evaluate_second_camera_addition(&small_main, &small_side);
        assert_eq!(too_few.median_agreement_px, None);
        assert!(too_few.summary.contains(TOO_FEW_MESSAGE), "{too_few:?}");
        assert!(!too_few.summary.contains("0.0 px"), "{too_few:?}");
    }
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod merge_tests;
