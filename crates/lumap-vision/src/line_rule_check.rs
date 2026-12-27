//! Epipolar line-rule check that detects underestimated scan errors and doubles them once
//! (`errors-checked-against-the-line-rule`).
//!
//! When a whole patch slides between photos or bounced light shifts a region together, no single
//! pixel's fit reveals the error. Testing readings called good against the two-view epipolar
//! rule catches it from outside:
//! - If over [`MAX_OUTLIER_SHARE`] (2 %) of good readings miss their epipolar line by over
//!   [`OUTLIER_SIGMAS`] (3) of their own sigmas, every sigma in the scan's error layer is
//!   doubled **once**.
//! - A persisted `already_doubled` flag prevents loading from ever doubling again.
//! - With no rule (a flat wall or a rule that did not fit), no check runs.

use crate::correspondence::Correspondence;
use crate::reading_error::{error_at, ReadingError, KIND_OLD};
use crate::Rgba;

/// Sigma multiple above which a reading misses its epipolar line.
pub const OUTLIER_SIGMAS: f64 = 3.0;
/// Maximum allowed share of good readings missing their line before doubling (2 %).
pub const MAX_OUTLIER_SHARE: f64 = 0.02;
/// Factor applied once to every sigma when the line-rule check triggers.
pub const DOUBLED_SCALE: f64 = 2.0;
/// Maximum `wrong` probability for a reading to count as "called good".
pub const GOOD_READING_MAX_WRONG: f64 = 0.05;
/// Plain-English line shown in scan details (deliberately avoids the word `"sigma"`).
pub const LESS_EXACT_MSG: &str =
    "This scan was less exact than it looked, so lumap trusts it less.";

/// Projector-space epipolar line `a * x + b * y + c = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpipolarLine {
    /// Coefficient on projector `x`.
    pub a: f64,
    /// Coefficient on projector `y`.
    pub b: f64,
    /// Constant term.
    pub c: f64,
}

impl EpipolarLine {
    /// Unit normal `(nx, ny)` perpendicular to the line, or `None` when degenerate.
    #[must_use]
    pub fn unit_normal(&self) -> Option<(f64, f64)> {
        let len = self.a.hypot(self.b);
        if !len.is_finite() || len < 1e-12 {
            return None;
        }
        Some((self.a / len, self.b / len))
    }

    /// Perpendicular signed distance (projector pixels) from `(px, py)` to this line.
    #[must_use]
    pub fn signed_distance(&self, px: f64, py: f64) -> Option<f64> {
        let len = self.a.hypot(self.b);
        if !len.is_finite() || len < 1e-12 || !px.is_finite() || !py.is_finite() {
            return None;
        }
        Some((self.a * px + self.b * py + self.c) / len)
    }

    /// Standard deviation of `(sigma_x, sigma_y)` projected perpendicular to this line.
    #[must_use]
    pub fn projected_sigma(&self, sigma: [f64; 2]) -> Option<f64> {
        let (nx, ny) = self.unit_normal()?;
        let s = (nx * sigma[0]).hypot(ny * sigma[1]);
        s.is_finite().then_some(s)
    }
}

/// Two-view epipolar rule matrix `F` such that `p_proj^T * F * p_cam = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FundamentalRule {
    /// Row-major 3x3 fundamental matrix mapping camera homogeneous points to projector lines.
    pub f: [[f64; 3]; 3],
}

impl FundamentalRule {
    /// Computes the projector-space epipolar line corresponding to camera pixel `(cx, cy)`.
    #[must_use]
    pub fn line_for_camera(&self, cx: f64, cy: f64) -> Option<EpipolarLine> {
        if !cx.is_finite() || !cy.is_finite() {
            return None;
        }
        let a = self.f[0][0] * cx + self.f[0][1] * cy + self.f[0][2];
        let b = self.f[1][0] * cx + self.f[1][1] * cy + self.f[1][2];
        let c = self.f[2][0] * cx + self.f[2][1] * cy + self.f[2][2];
        let line = EpipolarLine { a, b, c };
        line.unit_normal()?;
        Some(line)
    }
}

/// Outcome of checking a scan's error layer against the two-view epipolar line rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineRuleCheckReport {
    /// Number of good readings tested against their epipolar line.
    pub checked_count: usize,
    /// Number of tested readings missing their line by over [`OUTLIER_SIGMAS`] sigmas.
    pub outlier_count: usize,
    /// Fraction of tested readings that missed (`0.0..=1.0`).
    pub outlier_share: f64,
    /// True when this call doubled the error layer.
    pub doubled: bool,
    /// True when a saved flag indicated doubling already happened on an earlier run.
    pub already_doubled: bool,
    /// True when no rule was available so no check ran.
    pub skipped_no_rule: bool,
    /// Plain-English scan detail notice when errors were (or had been) doubled.
    pub detail_line: Option<&'static str>,
}

/// Returns a copy of `layer` with both sigmas multiplied by [`DOUBLED_SCALE`] on every valid pixel.
#[must_use]
pub fn double_error_layer(layer: &Rgba) -> Rgba {
    let mut out = layer.clone();
    for px in out.data.chunks_exact_mut(4) {
        if let Some(mut e) = ReadingError::decode([px[0], px[1], px[2], px[3]]) {
            if e.kind() != KIND_OLD {
                e.sigma = [e.sigma[0] * DOUBLED_SCALE, e.sigma[1] * DOUBLED_SCALE];
                px.copy_from_slice(&e.encode());
            }
        }
    }
    out
}

/// Checks `error_layer` against `rule` and doubles every sigma once when over 2 % of good
/// readings miss their epipolar line by over 3 of their own sigmas.
#[must_use]
pub fn check_and_double_errors(
    corr: &Correspondence,
    error_layer: &Rgba,
    rule: Option<&FundamentalRule>,
    already_doubled: bool,
) -> (Rgba, LineRuleCheckReport) {
    if already_doubled {
        return (
            error_layer.clone(),
            LineRuleCheckReport {
                checked_count: 0,
                outlier_count: 0,
                outlier_share: 0.0,
                doubled: false,
                already_doubled: true,
                skipped_no_rule: false,
                detail_line: Some(LESS_EXACT_MSG),
            },
        );
    }
    let Some(rule) = rule else {
        return (
            error_layer.clone(),
            LineRuleCheckReport {
                checked_count: 0,
                outlier_count: 0,
                outlier_share: 0.0,
                doubled: false,
                already_doubled: false,
                skipped_no_rule: true,
                detail_line: None,
            },
        );
    };

    let (checked_count, outlier_count) = count_line_outliers(corr, error_layer, rule);
    let nf = u32::try_from(checked_count).map_or(f64::from(u32::MAX), f64::from);
    let of = u32::try_from(outlier_count).map_or(f64::from(u32::MAX), f64::from);
    let outlier_share = if checked_count > 0 { of / nf } else { 0.0 };
    let should_double = checked_count > 0 && outlier_share > MAX_OUTLIER_SHARE;
    let out = if should_double {
        double_error_layer(error_layer)
    } else {
        error_layer.clone()
    };

    (
        out,
        LineRuleCheckReport {
            checked_count,
            outlier_count,
            outlier_share,
            doubled: should_double,
            already_doubled: should_double,
            skipped_no_rule: false,
            detail_line: should_double.then_some(LESS_EXACT_MSG),
        },
    )
}

fn count_line_outliers(
    corr: &Correspondence,
    error_layer: &Rgba,
    rule: &FundamentalRule,
) -> (usize, usize) {
    let mut checked = 0usize;
    let mut outliers = 0usize;
    for y in 0..corr.cam_h {
        let cy = f64::from(y) + 0.5;
        for x in 0..corr.cam_w {
            let idx = y as usize * corr.cam_w as usize + x as usize;
            let Some(&p) = corr.proj.get(idx) else {
                continue;
            };
            if !p[0].is_finite() || !p[1].is_finite() {
                continue;
            }
            let Some(err) = error_at(error_layer, corr, idx) else {
                continue;
            };
            if err.kind() == KIND_OLD || err.wrong > GOOD_READING_MAX_WRONG {
                continue;
            }
            let cx = f64::from(x) + 0.5;
            let Some(line) = rule.line_for_camera(cx, cy) else {
                continue;
            };
            let Some(dist) = line.signed_distance(f64::from(p[0]), f64::from(p[1])) else {
                continue;
            };
            let Some(sig) = line.projected_sigma(err.sigma) else {
                continue;
            };
            checked += 1;
            if dist.abs() > OUTLIER_SIGMAS * sig {
                outliers += 1;
            }
        }
    }
    (checked, outliers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading_error::KIND_FIT;

    /// Simple horizontal-scanline epipolar rule: projector `y == camera y` (`0*px + 1*py - cy = 0`).
    fn horizontal_rule() -> FundamentalRule {
        FundamentalRule {
            f: [
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, -1.0, 0.0],
            ],
        }
    }

    fn scan_with_vertical_slide(w: u32, h: u32, slide_px: f32) -> (Correspondence, Rgba) {
        let n = w as usize * h as usize;
        let mut proj = Vec::with_capacity(n);
        let mut layer = Rgba::new(w, h);
        let good = ReadingError {
            sigma: [0.1, 0.1],
            wrong: 0.0,
            reason: KIND_FIT,
        }
        .encode();
        for y in 0..h {
            for x in 0..w {
                proj.push([
                    f32::from(u16::try_from(x).unwrap_or(0)) + 0.5,
                    f32::from(u16::try_from(y).unwrap_or(0)) + 0.5 + slide_px,
                ]);
                layer.set(x, y, good);
            }
        }
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w + 10,
            proj_h: h + 10,
            proj,
            confidence: vec![255; n],
            band: Vec::new(),
        };
        (corr, layer)
    }

    #[test]
    fn clean_scan_is_not_doubled() {
        let (corr, layer) = scan_with_vertical_slide(10, 10, 0.0);
        let rule = horizontal_rule();
        let (out, report) = check_and_double_errors(&corr, &layer, Some(&rule), false);
        assert_eq!(report.checked_count, 100);
        assert_eq!(report.outlier_count, 0);
        assert!(!report.doubled);
        assert!(report.detail_line.is_none());
        assert_eq!(out.data, layer.data);
    }

    #[test]
    fn half_pixel_slide_doubles_errors_once_and_reload_never_doubles_again() {
        let (corr, layer) = scan_with_vertical_slide(10, 10, 0.5);
        let rule = horizontal_rule();
        let (doubled, report) = check_and_double_errors(&corr, &layer, Some(&rule), false);
        assert!(report.doubled);
        assert!(report.already_doubled);
        assert_eq!(report.detail_line, Some(LESS_EXACT_MSG));
        let before = error_at(&layer, &corr, 0).map_or(0.0, |e| e.sigma[0]);
        let after = error_at(&doubled, &corr, 0).map_or(0.0, |e| e.sigma[0]);
        assert!((after / before - 2.0).abs() < 0.08, "ratio={}", after / before);

        // Reloading with already_doubled = true never doubles a second time.
        let (reloaded, report2) = check_and_double_errors(&corr, &doubled, Some(&rule), true);
        assert!(!report2.doubled);
        assert!(report2.already_doubled);
        assert_eq!(report2.detail_line, Some(LESS_EXACT_MSG));
        assert_eq!(reloaded.data, doubled.data);
    }

    #[test]
    fn missing_rule_skips_check_cleanly() {
        let (corr, layer) = scan_with_vertical_slide(4, 4, 0.5);
        let (out, report) = check_and_double_errors(&corr, &layer, None, false);
        assert!(report.skipped_no_rule);
        assert!(!report.doubled);
        assert!(report.detail_line.is_none());
        assert_eq!(out.data, layer.data);
    }

    #[test]
    fn detail_copy_avoids_sigma_and_em_dashes() {
        assert!(!LESS_EXACT_MSG.to_ascii_lowercase().contains("sigma"));
        assert!(!LESS_EXACT_MSG.contains('\u{2014}'));
    }
}