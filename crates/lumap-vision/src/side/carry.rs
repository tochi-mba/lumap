//! Carries each fitted side from undistorted camera space to projector space using only its
//! owner's correspondence readings (`>= 2 px` inside the side), never wall readings across a
//! depth step.
//!
//! A straight line `l = [nx, ny, c]` carries as a covector via `l' = H^{-T} l`, keeping every
//! sample along the side tied to one shared plane error. After carrying, the `10%` inside/outside
//! consistency check refuses any line whose owner's readings fall outside it or whose background
//! readings fall inside it.

use crate::correspondence::Correspondence;
use crate::homography::{self, RansacSettings};
use crate::lens::LensDistortion;
use crate::side_snap::lines::Side;
use lumap_core::geom::{Homography, Vec2};

/// Minimum inward clearance (camera pixels) so correspondence points never bleed across a step.
pub const OWNER_INSET_PX: f64 = 2.0;
/// Minimum owner correspondence readings required for a reliable homography fit.
pub const MIN_OWNER_READINGS: usize = 30;
/// Maximum readings sampled per owner fit (evenly subsampled when more exist).
const MAX_OWNER_SAMPLES: usize = 2000;
/// Maximum share (10%) of owner or outside readings allowed on the wrong side of the line.
pub const MAX_MISPLACED_SHARE: f64 = 0.10;
/// Boundary tolerance (projector pixels) when checking inside/outside consistency.
const SIDE_CHECK_TOL_PX: f64 = 1.5;

/// Why a side could not be carried reliably by its owner plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CarryFallback {
    /// Fewer than [`MIN_OWNER_READINGS`] valid readings lay inside the owner region.
    TooFewReadings,
    /// Robust homography fit failed (degenerate or collinear points).
    DegeneratePlane,
    /// Transformed line covector was degenerate or non-finite.
    InvalidLine,
    /// More than 10% of owner or outside readings disagreed with the carried line.
    OwnerCheckFailed,
}

/// A validated side line carried into projector space strictly on its owner's plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarriedSide {
    /// Normalized homogeneous projector-space line `[a, b, c]` (`a*x + b*y + c = 0`,
    /// `hypot(a, b) == 1.0`, oriented so interior points satisfy `signed_distance <= 0`).
    pub line: [f64; 3],
    /// Owner plane homography (undistorted camera -> projector).
    pub owner_h: Homography,
    /// Number of RANSAC inliers used by the owner fit.
    pub inliers: usize,
    /// RMS reprojection error of owner inliers (projector pixels).
    pub rms_px: f64,
    /// Share of owner readings lying outside the carried line (`<= 0.10`).
    pub owner_violation_share: f64,
    /// Share of background readings lying inside the carried line (`<= 0.10`).
    pub outside_violation_share: f64,
    /// True when the line is marginal or came close to the consistency threshold.
    pub unsure: bool,
}

impl CarriedSide {
    /// Signed perpendicular distance from `proj_p` to the line (`<= 0` is inside the owner).
    #[must_use]
    pub fn signed_distance(&self, proj_p: Vec2) -> f64 {
        self.line[0] * proj_p.x + self.line[1] * proj_p.y + self.line[2]
    }

    /// Intersection of two carried projector-space lines, or `None` when nearly parallel.
    #[must_use]
    pub fn intersect(&self, other: &Self) -> Option<Vec2> {
        let [a1, b1, c1] = self.line;
        let [a2, b2, c2] = other.line;
        let det = a1 * b2 - a2 * b1;
        if !det.is_finite() || det.abs() < 1e-6 {
            return None;
        }
        let p = Vec2::new((b1 * c2 - b2 * c1) / det, (c1 * a2 - c2 * a1) / det);
        p.is_finite().then_some(p)
    }
}

/// Result of attempting to carry a camera-space side into projector space by its owner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CarryOutcome {
    /// Successfully fitted, carried, and validated.
    Carried(CarriedSide),
    /// Could not validate cleanly; caller should keep guard pull or mark unsure.
    Fallback {
        /// Reason the carry fell back.
        reason: CarryFallback,
        /// Optional unvalidated line when the fit succeeded but the consistency check failed.
        line: Option<[f64; 3]>,
    },
}

fn point_in_poly(poly: &[Vec2], p: Vec2) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn band_weight(band: u8) -> f64 {
    let width = if band == 0 {
        1.0
    } else {
        f64::from(1u32 << band.min(8))
    };
    let sigma = (width / 3.5).max(0.5);
    1.0 / (sigma * sigma)
}

fn collect_owner_samples(
    corr: &Correspondence,
    owner_poly_cam: &[Vec2],
    side: Side,
    lens: Option<&LensDistortion>,
    inset_px: f64,
) -> Vec<(Vec2, Vec2, f64, f64)> {
    let mut raw = Vec::new();
    let w = corr.cam_w as usize;
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            let Some(proj_p) = corr.get(x, y) else {
                continue;
            };
            let obs = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let cam = lens.map_or(obs, |l| l.undistort(obs));
            if !point_in_poly(owner_poly_cam, cam) {
                continue;
            }
            // Keep strictly inside side by `inset_px` so depth-jump wall pixels never leak in.
            if (cam - side.a).dot(side.out) > -inset_px {
                continue;
            }
            let idx = y as usize * w + x as usize;
            let b = corr.band(idx);
            let tol = Correspondence::band_tolerance(b);
            raw.push((cam, proj_p, band_weight(b), tol));
        }
    }
    if raw.len() <= MAX_OWNER_SAMPLES {
        return raw;
    }
    let step = raw.len().div_ceil(MAX_OWNER_SAMPLES);
    raw.into_iter().step_by(step).collect()
}

/// Fits a robust owner-plane homography (undistorted camera -> projector) using only
/// correspondence readings at least [`OWNER_INSET_PX`] inside `side`.
///
/// Returns `(homography, inlier_count, rms_projector_px)`.
#[must_use]
pub fn fit_owner_homography(
    corr: &Correspondence,
    owner_poly_cam: &[Vec2],
    side: Side,
    lens: Option<&LensDistortion>,
) -> Option<(Homography, usize, f64)> {
    let samples = collect_owner_samples(corr, owner_poly_cam, side, lens, OWNER_INSET_PX);
    if samples.len() < MIN_OWNER_READINGS {
        return None;
    }
    let pairs: Vec<(Vec2, Vec2)> = samples.iter().map(|&(c, p, _, _)| (c, p)).collect();
    let weights: Vec<f64> = samples.iter().map(|&(_, _, w, _)| w).collect();
    let tols: Vec<f64> = samples.iter().map(|&(_, _, _, t)| t).collect();
    let settings = RansacSettings {
        threshold: 2.0,
        iterations: 250,
        seed: 17,
    };
    let (h, inliers) = homography::ransac_weighted(&pairs, &weights, &tols, &settings)?;
    let mut err_sq = 0.0_f64;
    let mut count = 0usize;
    for ((cam, proj), keep) in pairs.iter().zip(inliers) {
        if !keep {
            continue;
        }
        if let Some(mapped) = h.map(*cam) {
            let d = mapped.distance(*proj);
            if d.is_finite() {
                err_sq += d * d;
                count += 1;
            }
        }
    }
    if count < MIN_OWNER_READINGS {
        return None;
    }
    Some((h, count, (err_sq / count as f64).sqrt()))
}

/// Carries a camera-space line covector `l` into projector space via `l' = H^{-T} l`, normalized
/// so `hypot(a, b) == 1.0` and interior points satisfy `signed_distance <= 0`.
#[must_use]
pub fn carry_line_to_projector(side: Side, h: &Homography) -> Option<[f64; 3]> {
    let out_len = side.out.length();
    if !out_len.is_finite() || out_len < 1e-9 || !side.a.is_finite() || !side.b.is_finite() {
        return None;
    }
    let n = side.out.scale(1.0 / out_len);
    let l = [n.x, n.y, -n.dot(side.a)];
    let inv = h.inverse_matrix();
    // Transpose multiply: l' = (H^-1)^T * l.
    let mut lp = [
        inv.at(0, 0) * l[0] + inv.at(1, 0) * l[1] + inv.at(2, 0) * l[2],
        inv.at(0, 1) * l[0] + inv.at(1, 1) * l[1] + inv.at(2, 1) * l[2],
        inv.at(0, 2) * l[0] + inv.at(1, 2) * l[1] + inv.at(2, 2) * l[2],
    ];
    let norm = lp[0].hypot(lp[1]);
    if !norm.is_finite() || norm < 1e-12 {
        return None;
    }
    lp = lp.map(|v| v / norm);
    // Guarantee orientation: interior point stays on the negative side.
    let inside_cam = side.a.lerp(side.b, 0.5) - n;
    if let Some(inside_proj) = h.map(inside_cam) {
        if lp[0] * inside_proj.x + lp[1] * inside_proj.y + lp[2] > 0.0 {
            lp = lp.map(|v| -v);
        }
    }
    lp.iter().all(|v| v.is_finite()).then_some(lp)
}

/// Fits the owner homography strictly inside `side`, carries `l' = H^{-T} l` to projector space,
/// and validates the `10%` inside/outside consistency rule.
#[must_use]
pub fn carry_side_by_owner(
    corr: &Correspondence,
    owner_poly_cam: &[Vec2],
    side: Side,
    lens: Option<&LensDistortion>,
    outside_proj_samples: &[Vec2],
) -> CarryOutcome {
    let raw_inside = collect_owner_samples(corr, owner_poly_cam, side, lens, OWNER_INSET_PX);
    if raw_inside.len() < MIN_OWNER_READINGS {
        return CarryOutcome::Fallback {
            reason: CarryFallback::TooFewReadings,
            line: None,
        };
    }
    let Some((owner_h, inliers, rms_px)) = fit_owner_homography(corr, owner_poly_cam, side, lens)
    else {
        return CarryOutcome::Fallback {
            reason: CarryFallback::DegeneratePlane,
            line: None,
        };
    };
    let Some(line) = carry_line_to_projector(side, &owner_h) else {
        return CarryOutcome::Fallback {
            reason: CarryFallback::InvalidLine,
            line: None,
        };
    };
    let signed = |p: Vec2| line[0] * p.x + line[1] * p.y + line[2];
    let owner_all = collect_owner_samples(corr, owner_poly_cam, side, lens, 0.0);
    let owner_bad = owner_all
        .iter()
        .filter(|&&(_, proj, _, _)| signed(proj) > SIDE_CHECK_TOL_PX)
        .count();
    let owner_violation_share = owner_bad as f64 / owner_all.len().max(1) as f64;
    let outside_bad = outside_proj_samples
        .iter()
        .filter(|&&proj| signed(proj) < -SIDE_CHECK_TOL_PX)
        .count();
    let outside_violation_share = if outside_proj_samples.is_empty() {
        0.0
    } else {
        outside_bad as f64 / outside_proj_samples.len() as f64
    };
    if owner_violation_share > MAX_MISPLACED_SHARE || outside_violation_share > MAX_MISPLACED_SHARE
    {
        return CarryOutcome::Fallback {
            reason: CarryFallback::OwnerCheckFailed,
            line: Some(line),
        };
    }
    let unsure = owner_violation_share > 0.05 || outside_violation_share > 0.05 || rms_px > 1.0;
    CarryOutcome::Carried(CarriedSide {
        line,
        owner_h,
        inliers,
        rms_px,
        owner_violation_share,
        outside_violation_share,
        unsure,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn homography_corr(
        cw: u32,
        ch: u32,
        pw: u32,
        ph: u32,
        map_px: impl Fn(Vec2) -> Vec2,
    ) -> Correspondence {
        let mut proj = Vec::with_capacity((cw * ch) as usize);
        for y in 0..ch {
            for x in 0..cw {
                let p = map_px(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                proj.push([p.x as f32, p.y as f32]);
            }
        }
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            proj,
            confidence: vec![255; (cw * ch) as usize],
            band: vec![0; (cw * ch) as usize],
        }
    }

    #[test]
    fn flat_wall_roundtrip_carries_within_005px() {
        let h_true = Homography::from_points(
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(160.0, 0.0),
                Vec2::new(160.0, 120.0),
                Vec2::new(0.0, 120.0),
            ],
            [
                Vec2::new(10.0, 8.0),
                Vec2::new(310.0, 14.0),
                Vec2::new(304.0, 232.0),
                Vec2::new(6.0, 224.0),
            ],
        )
        .unwrap();
        let corr = homography_corr(160, 120, 320, 240, |c| h_true.map(c).unwrap());
        let owner_poly = vec![
            Vec2::new(20.0, 20.0),
            Vec2::new(100.0, 20.0),
            Vec2::new(100.0, 90.0),
            Vec2::new(20.0, 90.0),
        ];
        let side = Side {
            a: Vec2::new(100.0, 20.0),
            b: Vec2::new(100.0, 90.0),
            out: Vec2::new(1.0, 0.0),
        };
        let CarryOutcome::Carried(carried) =
            carry_side_by_owner(&corr, &owner_poly, side, None, &[])
        else {
            panic!("expected carried side");
        };
        let mut errs: Vec<f64> = (0..10)
            .map(|k| {
                let t = f64::from(k) / 9.0;
                let true_proj = h_true.map(side.a.lerp(side.b, t)).unwrap();
                carried.signed_distance(true_proj).abs()
            })
            .collect();
        errs.sort_by(f64::total_cmp);
        assert!(
            errs[errs.len() / 2] < 0.05,
            "median carry error too high: {:?}",
            errs
        );
    }

    #[test]
    fn box_30cm_off_wall_carries_side_within_1_projector_px() {
        // Box occupies x in [20..80), y in [20..90) in camera pixels.
        // Wall behind jumps +28 projector px in x across the depth step!
        let corr = homography_corr(160, 120, 400, 300, |c| {
            let on_box = c.x < 80.0 && c.x >= 20.0 && c.y >= 20.0 && c.y < 90.0;
            let shift_x = if on_box { 0.0 } else { 28.0 };
            Vec2::new(c.x * 2.0 + shift_x, c.y * 2.0)
        });
        let box_poly = vec![
            Vec2::new(20.0, 20.0),
            Vec2::new(80.0, 20.0),
            Vec2::new(80.0, 90.0),
            Vec2::new(20.0, 90.0),
        ];
        let right_side = Side {
            a: Vec2::new(80.0, 20.0),
            b: Vec2::new(80.0, 90.0),
            out: Vec2::new(1.0, 0.0),
        };
        // True box right edge in projector space is x = 160.0.
        let outside_wall: Vec<Vec2> = (25..85)
            .step_by(5)
            .map(|y| Vec2::new(82.0 * 2.0 + 28.0, f64::from(y) * 2.0))
            .collect();
        let CarryOutcome::Carried(carried) =
            carry_side_by_owner(&corr, &box_poly, right_side, None, &outside_wall)
        else {
            panic!("expected box side to carry cleanly");
        };
        for k in 0..8 {
            let y = 20.0 + f64::from(k) * 10.0;
            let err = carried.signed_distance(Vec2::new(160.0, y * 2.0)).abs();
            assert!(err < 1.0, "box side err={err:.3} px at y={y}");
        }
    }

    #[test]
    fn too_few_readings_and_bad_outside_samples_fall_back() {
        let corr = homography_corr(80, 60, 160, 120, |c| c.scale(2.0));
        let tiny_poly = vec![
            Vec2::new(10.0, 10.0),
            Vec2::new(14.0, 10.0),
            Vec2::new(14.0, 14.0),
            Vec2::new(10.0, 14.0),
        ];
        let tiny_side = Side {
            a: Vec2::new(14.0, 10.0),
            b: Vec2::new(14.0, 14.0),
            out: Vec2::new(1.0, 0.0),
        };
        assert!(matches!(
            carry_side_by_owner(&corr, &tiny_poly, tiny_side, None, &[]),
            CarryOutcome::Fallback {
                reason: CarryFallback::TooFewReadings,
                ..
            }
        ));

        let box_poly = vec![
            Vec2::new(10.0, 10.0),
            Vec2::new(50.0, 10.0),
            Vec2::new(50.0, 40.0),
            Vec2::new(10.0, 40.0),
        ];
        let side = Side {
            a: Vec2::new(50.0, 10.0),
            b: Vec2::new(50.0, 40.0),
            out: Vec2::new(1.0, 0.0),
        };
        // Bogus outside points sit deep inside the box -> OwnerCheckFailed!
        let bad_outside = vec![Vec2::new(40.0, 40.0), Vec2::new(50.0, 50.0)];
        assert!(matches!(
            carry_side_by_owner(&corr, &box_poly, side, None, &bad_outside),
            CarryOutcome::Fallback {
                reason: CarryFallback::OwnerCheckFailed,
                line: Some(_),
            }
        ));
    }
}
