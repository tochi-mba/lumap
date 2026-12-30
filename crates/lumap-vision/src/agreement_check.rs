//! Meaningful multi-view agreement scoring for *agreement-that-means-something*.
//!
//! Replaces both false checks named in `todo/agreement-that-means-something.md`:
//! - Never compares two views with a single sideways shift (`build_local_translation`).
//! - Never prints empty comfort (`"Agrees within 0.0 px"`) when fewer than
//!   [`MIN_SHARED_POINTS`] correspondences exist.
//!
//! Instead, checks whether both views fit one room:
//! - For flat walls, fits a robust homography via [`crate::homography::ransac_trusted`].
//! - For 3D rooms with a known fundamental matrix `F`, measures symmetric distance to each
//!   point's epipolar line ([`epipolar_line_distance`]).
//! - Computes robust usual noise via `MAD * 1.4826` (floored at [`MIN_NOISE_PX`]) and marks a
//!   point *unsure* when its residual exceeds [`OUTLIER_SIGMA_MULT`] (`3.0`) times that noise.
//! - Rejects a join when under [`MIN_AGREE_SHARE`] (60%) of shared points agree, leaving the
//!   show unchanged.

use crate::homography::{ransac_trusted, PairTrust, RansacSettings};
use lumap_core::geom::Vec2;

/// Minimum shared correspondences required before reporting any agreement figure.
pub const MIN_SHARED_POINTS: usize = 60;

/// Minimum agreeing share (`60%`) required before accepting two looks as the same room.
pub const MIN_AGREE_SHARE: f64 = 0.60;

/// Multiplier of usual noise above which a correspondence is flagged *unsure*.
pub const OUTLIER_SIGMA_MULT: f64 = 3.0;

/// Floor on the robust noise estimate (pixels) so sub-pixel jitter never looks like a fault.
pub const MIN_NOISE_PX: f64 = 0.5;

/// Plain-English message when fewer than [`MIN_SHARED_POINTS`] points overlap.
pub const TOO_FEW_MESSAGE: &str = "The two looks share too little of the wall to compare.";

/// Plain-English message when under [`MIN_AGREE_SHARE`] of shared points agree.
pub const MOVED_MESSAGE: &str =
    "The projector or something large moved since the first look. Scan again from the first place.";

/// Plain-English wording for patches lit by bounced/mirror light.
pub const MIRROR_BOUNCE_LINE: &str = "light reaches here off a mirror or a shiny thing";

/// Recovery button label shown beside [`MOVED_MESSAGE`].
pub const SCAN_AGAIN_LABEL: &str = "Scan again";

/// One correspondence observed by both views at a shared projector pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedObservation {
    /// Camera A pixel coordinate.
    pub cam_a: Vec2,
    /// Camera B pixel coordinate.
    pub cam_b: Vec2,
    /// Optional flag indicating strong specular/mirror cue at this point.
    pub mirror_hint: bool,
}

/// Overall decision returned by [`check_flat_agreement`] or [`check_epipolar_agreement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AgreementVerdict {
    /// Fewer than [`MIN_SHARED_POINTS`] shared points; report nothing about agreement.
    TooFewPoints,
    /// At least 60% of shared points fit one model within 3 sigma of usual noise.
    Agreed,
    /// Under 60% agree: projector or large scene object moved; refuse the join.
    Moved,
}

/// Full agreement report replacing `"Agrees within 0.0 px"`.
#[derive(Debug, Clone, PartialEq)]
pub struct MeaningfulAgreement {
    /// High-level verdict.
    pub verdict: AgreementVerdict,
    /// Total valid shared correspondences evaluated.
    pub shared_count: usize,
    /// Correspondences fitting within `3 * sigma_px`.
    pub inlier_count: usize,
    /// Correspondences exceeding `3 * sigma_px` (*unsure*).
    pub unsure_count: usize,
    /// Share of valid points that agreed (`0.0..=1.0`).
    pub agree_share: f64,
    /// Share of valid points marked *unsure* (`0.0..=1.0`).
    pub unsure_share: f64,
    /// Median residual of all valid correspondences (pixels), if computed.
    pub median_err_px: Option<f64>,
    /// Robust noise scale (`max(1.4826 * MAD, MIN_NOISE_PX)`), if computed.
    pub sigma_px: Option<f64>,
    /// Indices of correspondences flagged *unsure* (for hatched overlay drawing).
    pub unsure_indices: Vec<usize>,
    /// Indices of outliers also carrying a mirror/bounce hint.
    pub mirror_indices: Vec<usize>,
    /// Plain-English line shown in *Place by light* and on the scan's last page.
    pub headline: String,
    /// Optional button label (`Some("Scan again")` when `Moved`).
    pub action_label: Option<&'static str>,
}

/// Evaluates whether two views of a flat wall fit a single homography.
///
/// Returns [`AgreementVerdict::TooFewPoints`] (never a `"0.0 px"` comfort message) when fewer
/// than [`MIN_SHARED_POINTS`] finite correspondences are supplied.
#[must_use]
pub fn check_flat_agreement(observations: &[SharedObservation], seed: u64) -> MeaningfulAgreement {
    let valid: Vec<(usize, &SharedObservation)> = observations
        .iter()
        .enumerate()
        .filter(|(_, o)| o.cam_a.is_finite() && o.cam_b.is_finite())
        .collect();
    if valid.len() < MIN_SHARED_POINTS {
        return too_few_report(valid.len());
    }
    let pairs: Vec<(Vec2, Vec2)> = valid.iter().map(|(_, o)| (o.cam_a, o.cam_b)).collect();
    let trust = vec![PairTrust::round(1.0, 2.5); pairs.len()];
    let settings = RansacSettings {
        threshold: 2.5,
        iterations: 240,
        seed,
    };

    let Some((h, _)) = ransac_trusted(&pairs, &trust, &settings) else {
        return moved_report(valid.len(), &valid, None, None);
    };
    let residuals: Vec<(usize, f64, bool)> = valid
        .iter()
        .map(|&(orig_idx, o)| {
            let err = h
                .map(o.cam_a)
                .map_or(f64::INFINITY, |mapped| mapped.distance(o.cam_b));
            (orig_idx, err, o.mirror_hint)
        })
        .collect();
    summarize_residuals(&residuals)
}

/// Evaluates whether two views of a 3D room fit a known 3x3 fundamental matrix `f`
/// (`cam_b^T * f * cam_a = 0`).
#[must_use]
pub fn check_epipolar_agreement(
    observations: &[SharedObservation],
    f: &[[f64; 3]; 3],
) -> MeaningfulAgreement {
    let valid: Vec<(usize, &SharedObservation)> = observations
        .iter()
        .enumerate()
        .filter(|(_, o)| o.cam_a.is_finite() && o.cam_b.is_finite())
        .collect();
    if valid.len() < MIN_SHARED_POINTS {
        return too_few_report(valid.len());
    }
    let residuals: Vec<(usize, f64, bool)> = valid
        .iter()
        .map(|&(orig_idx, o)| {
            let err = epipolar_line_distance(f, o.cam_a, o.cam_b).unwrap_or(f64::INFINITY);
            (orig_idx, err, o.mirror_hint)
        })
        .collect();
    summarize_residuals(&residuals)
}

/// Symmetric point-to-epipolar-line distance (pixels) for correspondence `(a, b)` under `f`.
///
/// Returns `None` if `f` or either point is non-finite or produces a degenerate epipolar line.
#[must_use]
pub fn epipolar_line_distance(f: &[[f64; 3]; 3], a: Vec2, b: Vec2) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let fa0 = f[0][0] * a.x + f[0][1] * a.y + f[0][2];
    let fa1 = f[1][0] * a.x + f[1][1] * a.y + f[1][2];
    let fa2 = f[2][0] * a.x + f[2][1] * a.y + f[2][2];

    let ftb0 = f[0][0] * b.x + f[1][0] * b.y + f[2][0];
    let ftb1 = f[0][1] * b.x + f[1][1] * b.y + f[2][1];

    let norm_a = fa0.hypot(fa1);
    let norm_b = ftb0.hypot(ftb1);
    if !norm_a.is_finite() || !norm_b.is_finite() || norm_a < 1e-9 || norm_b < 1e-9 {
        return None;
    }
    let alg = (b.x * fa0 + b.y * fa1 + fa2).abs();
    if !alg.is_finite() {
        return None;
    }
    Some(0.5 * (alg / norm_a + alg / norm_b))
}

fn summarize_residuals(residuals: &[(usize, f64, bool)]) -> MeaningfulAgreement {
    let shared_count = residuals.len();
    let mut finite: Vec<f64> = residuals
        .iter()
        .map(|(_, e, _)| *e)
        .filter(|e| e.is_finite())
        .collect();
    if finite.is_empty() {
        return MeaningfulAgreement {
            verdict: AgreementVerdict::Moved,
            shared_count,
            inlier_count: 0,
            unsure_count: shared_count,
            agree_share: 0.0,
            unsure_share: 1.0,
            median_err_px: None,
            sigma_px: None,
            unsure_indices: residuals.iter().map(|(i, _, _)| *i).collect(),
            mirror_indices: residuals
                .iter()
                .filter(|(_, _, m)| *m)
                .map(|(i, _, _)| *i)
                .collect(),
            headline: MOVED_MESSAGE.to_owned(),
            action_label: Some(SCAN_AGAIN_LABEL),
        };
    }

    let med = median_sorted(&mut finite);
    let mut devs: Vec<f64> = finite.iter().map(|e| (e - med).abs()).collect();
    let mad = median_sorted(&mut devs);
    let sigma = (mad * 1.4826).max(MIN_NOISE_PX);
    let limit = OUTLIER_SIGMA_MULT * sigma;

    let mut inlier_count = 0_usize;
    let mut unsure_indices = Vec::new();
    let mut mirror_indices = Vec::new();
    for &(orig_idx, err, mirror_hint) in residuals {
        if err.is_finite() && err <= limit {
            inlier_count += 1;
        } else {
            unsure_indices.push(orig_idx);
            if mirror_hint {
                mirror_indices.push(orig_idx);
            }
        }
    }
    let unsure_count = unsure_indices.len();
    let agree_share = inlier_count as f64 / shared_count as f64;
    let unsure_share = unsure_count as f64 / shared_count as f64;

    if agree_share < MIN_AGREE_SHARE {
        MeaningfulAgreement {
            verdict: AgreementVerdict::Moved,
            shared_count,
            inlier_count,
            unsure_count,
            agree_share,
            unsure_share,
            median_err_px: Some(med),
            sigma_px: Some(sigma),
            unsure_indices,
            mirror_indices,
            headline: MOVED_MESSAGE.to_owned(),
            action_label: Some(SCAN_AGAIN_LABEL),
        }
    } else {
        MeaningfulAgreement {
            verdict: AgreementVerdict::Agreed,
            shared_count,
            inlier_count,
            unsure_count,
            agree_share,
            unsure_share,
            median_err_px: Some(med),
            sigma_px: Some(sigma),
            unsure_indices,
            mirror_indices,
            headline: format!("These two looks fit together ({med:.1} px)."),
            action_label: None,
        }
    }
}

fn too_few_report(shared_count: usize) -> MeaningfulAgreement {
    MeaningfulAgreement {
        verdict: AgreementVerdict::TooFewPoints,
        shared_count,
        inlier_count: 0,
        unsure_count: 0,
        agree_share: 0.0,
        unsure_share: 0.0,
        median_err_px: None,
        sigma_px: None,
        unsure_indices: Vec::new(),
        mirror_indices: Vec::new(),
        headline: TOO_FEW_MESSAGE.to_owned(),
        action_label: None,
    }
}

fn moved_report(
    shared_count: usize,
    valid: &[(usize, &SharedObservation)],
    median_err_px: Option<f64>,
    sigma_px: Option<f64>,
) -> MeaningfulAgreement {
    MeaningfulAgreement {
        verdict: AgreementVerdict::Moved,
        shared_count,
        inlier_count: 0,
        unsure_count: shared_count,
        agree_share: 0.0,
        unsure_share: 1.0,
        median_err_px,
        sigma_px,
        unsure_indices: valid.iter().map(|(i, _)| *i).collect(),
        mirror_indices: valid
            .iter()
            .filter(|(_, o)| o.mirror_hint)
            .map(|(i, _)| *i)
            .collect(),
        headline: MOVED_MESSAGE.to_owned(),
        action_label: Some(SCAN_AGAIN_LABEL),
    }
}

fn median_sorted(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        0.5 * (values[mid - 1] + values[mid])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_homography_obs(count: usize, mirror_outliers: usize) -> Vec<SharedObservation> {
        let mut obs = Vec::with_capacity(count);
        for i in 0..count {
            let x = ((i % 10) as f64) * 40.0 + 20.0;
            let y = ((i / 10) as f64) * 40.0 + 20.0;
            // Mild perspective + rotation representing a ~30 deg view of one flat wall.
            let denom = 1.0 + 0.000_25 * x;
            let mut bx = (0.92 * x - 0.14 * y + 35.0) / denom;
            let mut by = (0.12 * x + 0.96 * y + 18.0) / denom;
            let mirror_hint = i < mirror_outliers;
            if mirror_hint {
                bx += 18.0;
                by -= 14.0;
            }
            obs.push(SharedObservation {
                cam_a: Vec2::new(x, y),
                cam_b: Vec2::new(bx, by),
                mirror_hint,
            });
        }
        obs
    }

    #[test]
    fn fewer_than_sixty_points_says_too_little_never_zero_px() {
        let few = grid_homography_obs(40, 0);
        let rep = check_flat_agreement(&few, 1);
        assert_eq!(rep.verdict, AgreementVerdict::TooFewPoints);
        assert_eq!(rep.headline, TOO_FEW_MESSAGE);
        assert!(!rep.headline.contains("0.0 px"));
        assert_eq!(rep.median_err_px, None);
    }

    #[test]
    fn agreeing_rotated_views_mark_under_five_percent_unsure_and_flag_mirror_patch() {
        let obs = grid_homography_obs(80, 3);
        let rep = check_flat_agreement(&obs, 7);
        assert_eq!(rep.verdict, AgreementVerdict::Agreed);
        assert!(
            rep.unsure_share <= 0.05,
            "unsure_share={}",
            rep.unsure_share
        );
        assert_eq!(rep.mirror_indices, vec![0, 1, 2]);
        assert!(rep.headline.starts_with("These two looks fit together ("));
    }

    #[test]
    fn epipolar_agreement_accepts_consistent_pair_and_rejects_moved_projector() {
        // Horizontal stereo translation along X: y_a == y_b => F = [[0,0,0],[0,0,-1],[0,1,0]].
        let f = [[0.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
        let mut good = Vec::new();
        for i in 0..80 {
            let x = f64::from(i % 10) * 30.0;
            let y = f64::from(i / 10) * 30.0;
            // Disparity varies with depth (not a flat wall!), yet epipolar error stays ~0.
            let disparity = 10.0 + f64::from(i % 5) * 6.0;
            good.push(SharedObservation {
                cam_a: Vec2::new(x, y),
                cam_b: Vec2::new(x + disparity, y + (f64::from(i % 3) - 1.0) * 0.2),
                mirror_hint: false,
            });
        }
        let ok = check_epipolar_agreement(&good, &f);
        assert_eq!(ok.verdict, AgreementVerdict::Agreed);
        assert_eq!(ok.unsure_count, 0);

        // Shift camera B vertically by 12 px on 60% of points to simulate a moved projector/scene.
        let mut bad = good;
        for (i, o) in bad.iter_mut().enumerate() {
            if i >= 30 {
                o.cam_b.y += 12.0;
            }
        }
        let moved = check_epipolar_agreement(&bad, &f);
        assert_eq!(moved.verdict, AgreementVerdict::Moved);
        assert_eq!(moved.headline, MOVED_MESSAGE);
        assert_eq!(moved.action_label, Some(SCAN_AGAIN_LABEL));
    }
}
