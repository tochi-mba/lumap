//! Joint Gauss-Newton proof-pass solver with Huber weighting, soft priors, keep-or-undo gating,
//! and camera-shift removal.
//!
//! Each surface's 4 corners (8 unknowns in projector pixels) are solved as one small `8 x 8`
//! damped system using measurements from [`super::inset`], evaluated with [`super::score`], and
//! kept only when measured gain exceeds [`KEEP_GAIN_SHARE`] (25%) of predicted gain.

use super::inset::InsetReading;
use super::score::{self, ProvenReport, SampleReading, SideInput, DEFAULT_GOAL_PX};
use lumap_core::geom::Vec2;

/// Huber limit in multiples of a sample's combined error sigma.
pub const HUBER_SIGMA: f64 = 1.5;
/// Minimum ratio of measured gain to predicted gain required to keep a correction (25%).
pub const KEEP_GAIN_SHARE: f64 = 0.25;
/// Predicted gain (camera px) below which a surface is considered converged.
pub const STOP_GAIN_PX: f64 = 0.2;
/// Maximum proof-pass Gauss-Newton rounds.
pub const MAX_ROUNDS: usize = 3;
/// Maximum consecutive rejected steps before leaving a surface alone.
pub const MAX_REJECTED: u8 = 2;
/// Undo history label for the automatic proof pass.
pub const UNDO_LABEL: &str = "Check the edges";
/// Plain-English line when the user skips the check.
pub const SKIPPED_LINE: &str = "Edges not checked. You can check them later with Re-align.";
/// Plain-English line when the camera stops mid-check.
pub const CAMERA_STOPPED_LINE: &str =
    "The camera stopped. The scan is kept; the edges were not checked.";

/// Local 2x2 Jacobian mapping projector-pixel deltas to camera-pixel deltas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jac2 {
    /// Row-major matrix `[[dcam_x/dproj_x, dcam_x/dproj_y], [dcam_y/dproj_x, dcam_y/dproj_y]]`.
    pub m: [[f64; 2]; 2],
}

impl Jac2 {
    /// Uniform isotropic scale `s` camera pixels per projector pixel.
    #[must_use]
    pub const fn uniform(s: f64) -> Self {
        Self {
            m: [[s, 0.0], [0.0, s]],
        }
    }

    /// Computes `M^T * v` (pulling a camera-space normal back to projector-space corner slope).
    #[must_use]
    pub fn mul_t(self, v: Vec2) -> Vec2 {
        Vec2::new(
            self.m[0][0] * v.x + self.m[1][0] * v.y,
            self.m[0][1] * v.x + self.m[1][1] * v.y,
        )
    }
}

/// One light-minus-edge measurement along one side of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProofSample {
    /// Side index (`0..4`: corner `side` to corner `(side + 1) % 4`).
    pub side: usize,
    /// Fraction `t` along the side (`0.0..=1.0`).
    pub t: f64,
    /// Unit normal across the side in camera pixels.
    pub normal_cam: Vec2,
    /// Signed residual `n . (light - edge)` in camera pixels.
    pub residual_cam_px: f64,
    /// 1-sigma uncertainty of the projected light position (camera pixels).
    pub light_error_px: f64,
    /// 1-sigma uncertainty of the object's true edge position (camera pixels).
    pub edge_error_px: f64,
    /// Local camera-per-projector Jacobian at this sample.
    pub jac: Jac2,
    /// True when photographed after the most recent correction.
    pub after_correction: bool,
    /// True when light spilled past the edge.
    pub has_spill: bool,
}

impl ProofSample {
    /// Builds a proof sample directly from an [`InsetReading`] against an observed edge position.
    #[must_use]
    pub fn from_inset(
        side: usize,
        t: f64,
        normal_cam: Vec2,
        reading: &InsetReading,
        edge_pos: f64,
        edge_error_px: f64,
        jac: Jac2,
    ) -> Self {
        Self {
            side,
            t,
            normal_cam,
            residual_cam_px: reading.edge_pos - edge_pos,
            light_error_px: reading.sigma_px,
            edge_error_px,
            jac,
            after_correction: true,
            has_spill: false,
        }
    }

    fn combined_sigma(&self) -> f64 {
        self.light_error_px.hypot(self.edge_error_px).max(0.05)
    }
}

/// Soft geometric rule from fitting (dropped if measured lines fight it by `> 3` errors).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoftShapeRule {
    /// Opposite sides `sides[0]` and `sides[1]` should stay parallel within `sigma_rad`.
    Parallel {
        /// Pair of opposite side indices.
        sides: [usize; 2],
        /// Allowed angular spread in radians.
        sigma_rad: f64,
    },
    /// Corner `corner` should stay near 90 degrees within `sigma_rad`.
    Square {
        /// Corner index (`0..4`).
        corner: usize,
        /// Allowed angular spread in radians.
        sigma_rad: f64,
    },
}

/// Outcome of the keep-or-undo gate for one surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepStatus {
    /// Measured gain beat 25% of predicted gain: new corners kept.
    Kept,
    /// Measured gain fell short: old corners restored and step halved.
    Reverted,
    /// Rejected twice in a row: left at scanned position and flagged.
    LeftAlone,
    /// Already within goal or predicted gain below [`STOP_GAIN_PX`].
    Converged,
}

/// Result of one Gauss-Newton proof-pass step for one quad surface.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceSolveResult {
    /// Surface identifier.
    pub surface_id: String,
    /// Corners before this step (projector pixels).
    pub corners_before: [Vec2; 4],
    /// Candidate corners after this step (projector pixels).
    pub corners_after: [Vec2; 4],
    /// Estimated 1-sigma position uncertainty of each corner from `H^{-1}`.
    pub corner_sigma_px: [f64; 4],
    /// Linearly predicted RMS residual reduction (camera pixels).
    pub predicted_gain_px: f64,
    /// Actual measured RMS residual reduction (filled by [`decide_keep`]).
    pub measured_gain_px: f64,
    /// Keep-or-undo verdict.
    pub status: KeepStatus,
    /// Consecutive rejected step count.
    pub rejected_count: u8,
    /// Indices into `rules` that disagreed with measurements by `> 3` errors and were dropped.
    pub dropped_rules: Vec<usize>,
    /// Honest proven score computed from the surface's samples.
    pub report: ProvenReport,
}

/// Removes a known whole-room camera shift from every sample residual before solving.
pub fn remove_camera_shift(samples: &mut [ProofSample], camera_shift_px: Vec2) {
    for s in samples {
        s.residual_cam_px -= s.normal_cam.dot(camera_shift_px);
    }
}

/// Decides whether to keep or undo a step given predicted and measured RMS residual reductions.
#[must_use]
pub fn decide_keep(
    predicted_gain_px: f64,
    measured_gain_px: f64,
    prev_rejected: u8,
) -> (KeepStatus, f64, u8) {
    if !predicted_gain_px.is_finite() || predicted_gain_px < STOP_GAIN_PX {
        return (KeepStatus::Converged, 0.0, prev_rejected);
    }
    if measured_gain_px.is_finite() && measured_gain_px > KEEP_GAIN_SHARE * predicted_gain_px {
        return (KeepStatus::Kept, 1.0, 0);
    }
    let next_rejected = prev_rejected.saturating_add(1);
    if next_rejected >= MAX_REJECTED {
        (KeepStatus::LeftAlone, 0.0, next_rejected)
    } else {
        (KeepStatus::Reverted, 0.5, next_rejected)
    }
}

/// Computes the plain-English summary sentence for a completed proof pass (no solver jargon).
#[must_use]
pub fn summary_sentence(results: &[SurfaceSolveResult]) -> String {
    let total = results.len();
    if total == 0 {
        return "No outlines needed checking.".into();
    }
    let mut bad = Vec::new();
    for r in results {
        let ok = matches!(r.status, KeepStatus::Kept | KeepStatus::Converged)
            && r.report.unsure_count == 0;
        if !ok {
            let reason = if r.status == KeepStatus::LeftAlone {
                "moved".to_string()
            } else {
                r.report
                    .sides
                    .iter()
                    .find_map(|s| match s.verdict {
                        score::SideVerdict::Unsure(w) => {
                            Some(format!("{} {}", s.side_name, w.plain()))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "needs a closer look".into())
            };
            bad.push(format!("{} ({reason})", r.surface_id));
        }
    }
    if bad.is_empty() {
        format!("All {total} outlines sit on their edges.")
    } else {
        format!(
            "{} of {total} outlines sit on their edges. Check: {}.",
            total - bad.len(),
            bad.join(", ")
        )
    }
}

/// Solves one damped `8 x 8` Gauss-Newton step for a single quad surface.
#[must_use]
pub fn solve_surface_step(
    surface_id: &str,
    corners: [Vec2; 4],
    prior_sigma_proj_px: f64,
    samples: &[ProofSample],
    rules: &[SoftShapeRule],
    damping: f64,
    step_scale: f64,
) -> SurfaceSolveResult {
    let prior_w = 1.0 / prior_sigma_proj_px.max(0.5).powi(2);
    let diag_reg = prior_w + damping.max(1e-6);
    let mut h = [[0.0_f64; 8]; 8];
    let mut g = [0.0_f64; 8];
    for (k, row) in h.iter_mut().enumerate() {
        row[k] = diag_reg;
    }
    let mut sum_r2 = 0.0_f64;
    let mut sum_w = 0.0_f64;
    for s in samples {
        let side = s.side % 4;
        let next = (side + 1) % 4;
        let t = s.t.clamp(0.0, 1.0);
        let sig = s.combined_sigma();
        let huber = {
            let abs_r = s.residual_cam_px.abs();
            let lim = HUBER_SIGMA * sig;
            if abs_r <= lim {
                1.0
            } else {
                lim / abs_r
            }
        };
        let w = huber / (sig * sig);
        let nm = s.jac.mul_t(s.normal_cam);
        let mut jac_row = [0.0_f64; 8];
        jac_row[side * 2] = (1.0 - t) * nm.x;
        jac_row[side * 2 + 1] = (1.0 - t) * nm.y;
        jac_row[next * 2] = t * nm.x;
        jac_row[next * 2 + 1] = t * nm.y;
        for i in 0..8 {
            g[i] -= w * jac_row[i] * s.residual_cam_px;
            for j in 0..8 {
                h[i][j] += w * jac_row[i] * jac_row[j];
            }
        }
        sum_r2 += w * s.residual_cam_px * s.residual_cam_px;
        sum_w += w;
    }
    let dropped_rules = filter_conflicting_rules(&corners, rules);
    let (delta, inv_diag) = solve_8x8_with_diag(&h, g);
    let scale = step_scale.clamp(0.0, 1.0);
    let mut corners_after = corners;
    let mut corner_sigma_px = [prior_sigma_proj_px; 4];
    for i in 0..4 {
        let step = Vec2::new(delta[i * 2] * scale, delta[i * 2 + 1] * scale);
        if step.is_finite() {
            corners_after[i] = corners[i] + step;
        }
        corner_sigma_px[i] = (inv_diag[i * 2] + inv_diag[i * 2 + 1]).max(0.0).sqrt();
    }
    let rms_before = if sum_w > 0.0 {
        (sum_r2 / sum_w).sqrt()
    } else {
        0.0
    };
    let rms_after = predicted_rms(samples, &delta, scale, sum_w);
    let predicted_gain_px = (rms_before - rms_after).max(0.0);
    let report = build_report(surface_id, &corners, samples);
    SurfaceSolveResult {
        surface_id: surface_id.into(),
        corners_before: corners,
        corners_after,
        corner_sigma_px,
        predicted_gain_px,
        measured_gain_px: 0.0,
        status: if predicted_gain_px < STOP_GAIN_PX {
            KeepStatus::Converged
        } else {
            KeepStatus::Kept
        },
        rejected_count: 0,
        dropped_rules,
        report,
    }
}

fn predicted_rms(samples: &[ProofSample], delta: &[f64; 8], scale: f64, sum_w: f64) -> f64 {
    if sum_w <= 0.0 {
        return 0.0;
    }
    let mut pred_r2 = 0.0_f64;
    for s in samples {
        let side = s.side % 4;
        let next = (side + 1) % 4;
        let t = s.t.clamp(0.0, 1.0);
        let sig = s.combined_sigma();
        let abs_r = s.residual_cam_px.abs();
        let lim = HUBER_SIGMA * sig;
        let huber = if abs_r <= lim { 1.0 } else { lim / abs_r };
        let w = huber / (sig * sig);
        let nm = s.jac.mul_t(s.normal_cam);
        let d_pred = (1.0 - t)
            * (nm.x * delta[side * 2] * scale + nm.y * delta[side * 2 + 1] * scale)
            + t * (nm.x * delta[next * 2] * scale + nm.y * delta[next * 2 + 1] * scale);
        let r_after = s.residual_cam_px + d_pred;
        pred_r2 += w * r_after * r_after;
    }
    (pred_r2 / sum_w).sqrt()
}

fn filter_conflicting_rules(corners: &[Vec2; 4], rules: &[SoftShapeRule]) -> Vec<usize> {
    let dir = |i: usize| {
        let d = corners[(i + 1) % 4] - corners[i];
        let l = d.length().max(1e-6);
        d.scale(1.0 / l)
    };
    let mut dropped = Vec::new();
    for (idx, rule) in rules.iter().enumerate() {
        let (err, sigma) = match *rule {
            SoftShapeRule::Parallel { sides, sigma_rad } => {
                let c = dir(sides[0]).dot(dir(sides[1])).abs().clamp(0.0, 1.0);
                (c.acos(), sigma_rad.max(0.01))
            }
            SoftShapeRule::Square { corner, sigma_rad } => {
                let prev = (corner + 3) % 4;
                let c = dir(prev).dot(dir(corner)).abs().clamp(0.0, 1.0);
                (
                    (std::f64::consts::FRAC_PI_2 - c.acos()).abs(),
                    sigma_rad.max(0.01),
                )
            }
        };
        if err > 3.0 * sigma {
            dropped.push(idx);
        }
    }
    dropped
}

fn build_report(surface_id: &str, corners: &[Vec2; 4], samples: &[ProofSample]) -> ProvenReport {
    const NAMES: [&str; 4] = ["top side", "right side", "bottom side", "left side"];
    let inputs: Vec<SideInput> = (0..4)
        .map(|i| {
            let side_samples: Vec<SampleReading> = samples
                .iter()
                .filter(|s| s.side % 4 == i)
                .map(|s| SampleReading {
                    miss_px: s.residual_cam_px,
                    sigma_px: s.combined_sigma(),
                    after_correction: s.after_correction,
                    has_spill: s.has_spill,
                    seen: true,
                })
                .collect();
            SideInput {
                surface_name: surface_id.into(),
                side_name: NAMES[i].into(),
                length_px: corners[i].distance(corners[(i + 1) % 4]),
                samples: side_samples,
                hidden: false,
            }
        })
        .collect();
    score::score_sides(&inputs, DEFAULT_GOAL_PX, 1.0, None, false)
}

/// Solves an `8 x 8` system `H * x = g` via Gauss-Jordan elimination, returning `(x, diag(H^-1))`.
fn solve_8x8_with_diag(h: &[[f64; 8]; 8], g: [f64; 8]) -> ([f64; 8], [f64; 8]) {
    let mut aug = [[0.0_f64; 17]; 8];
    for r in 0..8 {
        aug[r][..8].copy_from_slice(&h[r]);
        aug[r][8 + r] = 1.0;
        aug[r][16] = g[r];
    }
    for col in 0..8 {
        let mut pivot = col;
        for row in (col + 1)..8 {
            if aug[row][col].abs() > aug[pivot][col].abs() {
                pivot = row;
            }
        }
        if aug[pivot][col].abs() < 1e-12 || !aug[pivot][col].is_finite() {
            return ([0.0; 8], [1.0; 8]);
        }
        aug.swap(col, pivot);
        let div = aug[col][col];
        for v in &mut aug[col] {
            *v /= div;
        }
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = aug[row][col];
            let top = aug[col];
            for (v, u) in aug[row].iter_mut().zip(top) {
                *v -= factor * u;
            }
        }
    }
    let mut x = [0.0_f64; 8];
    let mut diag = [0.0_f64; 8];
    for r in 0..8 {
        x[r] = if aug[r][16].is_finite() {
            aug[r][16]
        } else {
            0.0
        };
        diag[r] = if aug[r][8 + r].is_finite() {
            aug[r][8 + r]
        } else {
            1.0
        };
    }
    (x, diag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displaced_quad_converges_and_unmeasured_side_stays_pinned() {
        let true_corners = [
            Vec2::new(100.0, 100.0),
            Vec2::new(300.0, 100.0),
            Vec2::new(300.0, 260.0),
            Vec2::new(100.0, 260.0),
        ];
        // Displace corner 0 and 1 upward by 6 projector px.
        let mut corners = true_corners;
        corners[0].y -= 6.0;
        corners[1].y -= 6.0;
        let jac = Jac2::uniform(0.5); // 0.5 camera px per projector px.
        let make_samples = |c: &[Vec2; 4]| {
            let mut out = Vec::new();
            // Measure only top side (0): residual = n . (light - edge).
            let n = Vec2::new(0.0, -1.0);
            for k in 0..5 {
                let t = 0.1 + f64::from(k) * 0.2;
                let cur = c[0].lerp(c[1], t);
                let truth = true_corners[0].lerp(true_corners[1], t);
                let r = n.dot((cur - truth).scale(0.5));
                out.push(ProofSample {
                    side: 0,
                    t,
                    normal_cam: n,
                    residual_cam_px: r,
                    light_error_px: 0.1,
                    edge_error_px: 0.1,
                    jac,
                    after_correction: true,
                    has_spill: false,
                });
            }
            out
        };
        let s0 = make_samples(&corners);
        let res = solve_surface_step("door", corners, 8.0, &s0, &[], 1e-4, 1.0);
        let s1 = make_samples(&res.corners_after);
        let r0 = s0.iter().map(|s| s.residual_cam_px.abs()).sum::<f64>() / s0.len() as f64;
        let r1 = s1.iter().map(|s| s.residual_cam_px.abs()).sum::<f64>() / s1.len() as f64;
        assert!(r1 < 0.2, "expected < 0.2 camera px after step, got {r1:.3}");
        assert!(res.corners_after[2].distance(corners[2]) < 1e-6);
        assert!(res.corners_after[3].distance(corners[3]) < 1e-6);
        let (status, _, _) = decide_keep(res.predicted_gain_px, r0 - r1, 0);
        assert_eq!(status, KeepStatus::Kept);
    }

    #[test]
    fn bad_step_reverts_then_leaves_alone_and_drops_conflicting_rule() {
        let (s1, scale1, rej1) = decide_keep(1.0, 0.05, 0);
        assert_eq!(s1, KeepStatus::Reverted);
        assert!((scale1 - 0.5).abs() < 1e-9);
        assert_eq!(rej1, 1);

        let (s2, scale2, rej2) = decide_keep(1.0, -0.2, rej1);
        assert_eq!(s2, KeepStatus::LeftAlone);
        assert!((scale2 - 0.0).abs() < 1e-9);
        assert_eq!(rej2, 2);

        let skewed = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(140.0, 100.0),
            Vec2::new(0.0, 100.0),
        ];
        let rule = [SoftShapeRule::Square {
            corner: 1,
            sigma_rad: 0.05,
        }];
        let mut samples = Vec::new();
        remove_camera_shift(&mut samples, Vec2::new(1.0, 0.5));
        let res = solve_surface_step("box", skewed, 8.0, &samples, &rule, 1e-3, 1.0);
        assert_eq!(res.dropped_rules, vec![0]);
        let line = summary_sentence(&[res]);
        assert!(!line.contains("Gauss-Newton") && !line.contains("residual"));
    }
}
