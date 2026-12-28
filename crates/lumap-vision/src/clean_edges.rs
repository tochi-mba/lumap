//! Edge-preserving correspondence cleaning (`clean-without-moving-edges`).
//!
//! Replaces `Correspondence::median_filter`'s destructive overwrite rule with a filter that:
//! - **Never writes a neighbour's value into any reading.** Every surviving pixel keeps its exact
//!   original bit pattern for both coordinates and confidence.
//! - **Only removes unsupported readings** using a 5x5 neighbourhood: a reading is supported if
//!   at least [`MIN_SUPPORTING_NEIGHBOURS`] (2) neighbours predict it within
//!   `3 * sigma_px + max_slope_per_px * dist`.
//! - Supports optional per-pixel error probability (`chance_wrong > 0.05` drops unsupported
//!   readings) and stage-four line residual checks (`> 3.0 sigma` drops).
//! - Preserves thin frames, shelf fronts, and corners (including 3 px wide bars) instead of
//!   smearing them into the wall behind.

use crate::correspondence::Correspondence;

/// Half-width of the neighbourhood window (`2` gives a 5x5 window).
pub const WINDOW_RADIUS: i32 = 2;

/// Minimum supporting neighbours inside 5x5 needed to keep a reading without other proof.
pub const MIN_SUPPORTING_NEIGHBOURS: usize = 2;

/// Default sigma multiplier for neighbour prediction tolerance.
pub const SIGMA_MULT: f32 = 3.0;

/// Default per-pixel reading noise floor (projector pixels).
pub const DEFAULT_SIGMA_PX: f32 = 1.0;

/// Default maximum projector-pixel change per camera pixel along one continuous surface.
pub const DEFAULT_MAX_SLOPE: f32 = 2.5;

/// Probability-of-error threshold above which an unsupported reading is dropped (5%).
pub const MAX_CHANCE_WRONG: f32 = 0.05;

/// Stage-four line residual cutoff in sigma units.
pub const MAX_LINE_SIGMA: f32 = 3.0;

/// Optional per-pixel diagnostics supplied alongside a [`Correspondence`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadingEvidence {
    /// Estimated chance this reading is wrong (`0.0..=1.0`).
    pub chance_wrong: f32,
    /// Distance from stage four's fitted line, in sigma units (`>= 0.0`).
    pub line_residual_sigma: Option<f32>,
}

/// Tuning parameters for [`drop_unsupported`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CleanOptions {
    /// Per-pixel reading noise estimate in projector pixels.
    pub sigma_px: f32,
    /// Maximum allowed projector-pixel slope per camera pixel inside one surface.
    pub max_slope_per_px: f32,
    /// Minimum supporting neighbours in 5x5.
    pub min_support: usize,
    /// Maximum allowed chance wrong for an unsupported reading.
    pub max_chance_wrong: f32,
    /// Maximum allowed stage-four line residual in sigma units.
    pub max_line_sigma: f32,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self {
            sigma_px: DEFAULT_SIGMA_PX,
            max_slope_per_px: DEFAULT_MAX_SLOPE,
            min_support: MIN_SUPPORTING_NEIGHBOURS,
            max_chance_wrong: MAX_CHANCE_WRONG,
            max_line_sigma: MAX_LINE_SIGMA,
        }
    }
}

impl CleanOptions {
    fn sanitized(self) -> Self {
        Self {
            sigma_px: if self.sigma_px.is_finite() && self.sigma_px > 0.0 {
                self.sigma_px
            } else {
                DEFAULT_SIGMA_PX
            },
            max_slope_per_px: if self.max_slope_per_px.is_finite() && self.max_slope_per_px >= 0.0 {
                self.max_slope_per_px
            } else {
                DEFAULT_MAX_SLOPE
            },
            min_support: self.min_support.max(1),
            max_chance_wrong: if self.max_chance_wrong.is_finite() {
                self.max_chance_wrong.clamp(0.0, 1.0)
            } else {
                MAX_CHANCE_WRONG
            },
            max_line_sigma: if self.max_line_sigma.is_finite() && self.max_line_sigma > 0.0 {
                self.max_line_sigma
            } else {
                MAX_LINE_SIGMA
            },
        }
    }
}

/// Summary of one [`drop_unsupported`] pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanReport {
    /// Readings that survived completely unchanged.
    pub kept_count: usize,
    /// Unsupported or outlier readings removed (set to `NaN` with confidence `0`).
    pub dropped_count: usize,
    /// Always `0`: this filter never overwrites a surviving reading's value.
    pub values_modified: usize,
}

/// Drops unsupported readings from `corr` without ever overwriting surviving values.
///
/// When `evidence` is provided and matches `corr.proj.len()`, readings missing stage four's line
/// by more than `max_line_sigma` are removed, and unsupported readings with
/// `chance_wrong > max_chance_wrong` are removed.
pub fn drop_unsupported(
    corr: &mut Correspondence,
    evidence: Option<&[ReadingEvidence]>,
    options: CleanOptions,
) -> CleanReport {
    let opts = options.sanitized();
    let w = corr.cam_w as usize;
    let h = corr.cam_h as usize;
    let n = w.saturating_mul(h);
    if w == 0 || h == 0 || corr.proj.len() != n || corr.confidence.len() != n {
        return CleanReport {
            kept_count: 0,
            dropped_count: 0,
            values_modified: 0,
        };
    }
    let ev = evidence.filter(|slice| slice.len() == n);
    let old = corr.proj.clone();
    let mut kept_count = 0_usize;
    let mut dropped_count = 0_usize;

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let cur = old[idx];
            if !cur[0].is_finite() || !cur[1].is_finite() {
                continue;
            }
            let line_bad = ev.is_some_and(|slice| {
                slice[idx]
                    .line_residual_sigma
                    .is_some_and(|s| s.is_finite() && s > opts.max_line_sigma)
            });
            if line_bad {
                corr.proj[idx] = [f32::NAN; 2];
                corr.confidence[idx] = 0;
                dropped_count += 1;
                continue;
            }
            let support = count_support(&old, w, h, x, y, cur, opts);
            let supported = support >= opts.min_support;
            let risky = ev.is_some_and(|slice| {
                let c = slice[idx].chance_wrong;
                !c.is_finite() || c > opts.max_chance_wrong
            });
            if !supported && (ev.is_none() || risky) {
                corr.proj[idx] = [f32::NAN; 2];
                corr.confidence[idx] = 0;
                dropped_count += 1;
            } else {
                kept_count += 1;
            }
        }
    }
    CleanReport {
        kept_count,
        dropped_count,
        values_modified: 0,
    }
}

/// Counts how many neighbours in the 5x5 window predict `cur` within `3 * sigma + slope * dist`.
fn count_support(
    grid: &[[f32; 2]],
    w: usize,
    h: usize,
    cx: usize,
    cy: usize,
    cur: [f32; 2],
    opts: CleanOptions,
) -> usize {
    let mut support = 0_usize;
    let base_tol = SIGMA_MULT * opts.sigma_px;
    for dy in -WINDOW_RADIUS..=WINDOW_RADIUS {
        let ny = cy as i32 + dy;
        if ny < 0 || ny >= h as i32 {
            continue;
        }
        for dx in -WINDOW_RADIUS..=WINDOW_RADIUS {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = cx as i32 + dx;
            if nx < 0 || nx >= w as i32 {
                continue;
            }
            let other = grid[ny as usize * w + nx as usize];
            if !other[0].is_finite() || !other[1].is_finite() {
                continue;
            }
            let cam_dist = ((dx * dx + dy * dy) as f32).sqrt();
            let tol = base_tol + opts.max_slope_per_px * cam_dist;
            let err = (cur[0] - other[0]).hypot(cur[1] - other[1]);
            if err.is_finite() && err <= tol {
                support += 1;
                if support >= opts.min_support {
                    return support;
                }
            }
        }
    }
    support
}

/// Verifies that every surviving finite reading in `after` is bit-identical to `before`.
#[must_use]
pub fn surviving_values_unchanged(before: &Correspondence, after: &Correspondence) -> bool {
    if before.proj.len() != after.proj.len() || before.confidence.len() != after.confidence.len() {
        return false;
    }
    for i in 0..after.proj.len() {
        let a = after.proj[i];
        if a[0].is_finite() && a[1].is_finite() {
            let b = before.proj[i];
            if a[0].to_bits() != b[0].to_bits()
                || a[1].to_bits() != b[1].to_bits()
                || after.confidence[i] != before.confidence[i]
            {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_corr(w: u32, h: u32) -> Correspondence {
        let n = (w * h) as usize;
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: 640,
            proj_h: 360,
            proj: vec![[f32::NAN; 2]; n],
            confidence: vec![0; n],
            band: Vec::new(),
        }
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn thin_three_px_bar_keeps_at_least_ninety_percent_and_never_moves_values() {
        let (w, h) = (30_u32, 30_u32);
        let mut corr = empty_corr(w, h);
        // Vertical 3 px wide bar at x = 14..17 on a wall at proj=(50, y*2);
        // bar itself sits in front at proj=(400, y*2).
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if (14..17).contains(&x) {
                    corr.proj[i] = [400.0, y as f32 * 2.0];
                    corr.confidence[i] = 220;
                } else {
                    corr.proj[i] = [50.0, y as f32 * 2.0];
                    corr.confidence[i] = 200;
                }
            }
        }
        // Inject one isolated misread speck inside the wall.
        corr.proj[5 * w as usize + 5] = [580.0, 310.0];
        corr.confidence[5 * w as usize + 5] = 180;

        let before = corr.clone();
        let rep = drop_unsupported(&mut corr, None, CleanOptions::default());
        assert_eq!(rep.values_modified, 0);
        assert!(surviving_values_unchanged(&before, &corr));

        let mut bar_kept = 0_usize;
        let bar_total = (h * 3) as usize;
        for y in 0..h {
            for x in 14..17 {
                let i = (y * w + x) as usize;
                if corr.proj[i][0].is_finite() {
                    assert_eq!(corr.proj[i][0], 400.0);
                    bar_kept += 1;
                }
            }
        }
        assert!(
            bar_kept * 10 >= bar_total * 9,
            "bar_kept={bar_kept}/{bar_total}"
        );
        // Isolated speck was dropped.
        assert!(!corr.proj[5 * w as usize + 5][0].is_finite());
    }

    #[test]
    fn evidence_drops_stage_four_line_outliers_and_risky_unsupported_readings() {
        let mut corr = empty_corr(10, 10);
        let mut ev = vec![
            ReadingEvidence {
                chance_wrong: 0.01,
                line_residual_sigma: Some(0.5)
            };
            100
        ];
        for y in 2..5_usize {
            for x in 2..5_usize {
                corr.proj[y * 10 + x] = [100.0 + x as f32, 100.0 + y as f32];
                corr.confidence[y * 10 + x] = 200;
            }
        }
        // Stage-four outlier inside the supported patch is still removed.
        ev[3 * 10 + 3].line_residual_sigma = Some(4.2);
        // Unsupported risky reading at (8, 8) is removed.
        corr.proj[8 * 10 + 8] = [300.0, 300.0];
        corr.confidence[8 * 10 + 8] = 100;
        ev[8 * 10 + 8] = ReadingEvidence {
            chance_wrong: 0.12,
            line_residual_sigma: Some(0.4),
        };

        let before = corr.clone();
        let rep = drop_unsupported(&mut corr, Some(&ev), CleanOptions::default());
        assert_eq!(rep.dropped_count, 2);
        assert!(!corr.proj[3 * 10 + 3][0].is_finite());
        assert!(!corr.proj[8 * 10 + 8][0].is_finite());
        assert!(surviving_values_unchanged(&before, &corr));
    }
}
