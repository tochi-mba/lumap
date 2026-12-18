//! Per-pair sum-rule verification during a scan: after each stripe pair `(P, Q)`, checks that
//! `e(x) = (P/g + Q/h) / S - 1` stays within normal camera spread against `S = W/g_w + B/g_b`
//! on a box-averaged thumbnail.
//!
//! When at least 2% of the lit view exceeds 15%, the residual shape classifies the cause:
//! - Late camera frame (collapsed contrast or residual correlated with the previous pattern):
//!   repeat the pair and wait longer for the rest of the projector.
//! - Camera moved (both signs along strong edges): measure the shift with `shift::estimate`;
//!   under 1 px carry on, up to 4 px correct the later photos and repeat, more than 4 px start
//!   the stripes over.
//! - Daylight or lamp change (smooth and growing over several pairs, or a large instant smooth
//!   shift): take black and white again and store the nearest-in-time baseline.
//! - Something moved in the light (compact blob): repeat the pair.
//!
//! Limits: at most 2 repeats per pair and 8 repeats per scan. If more than a third of the pairs
//! fail (after at least 6 checked pairs), verification switches itself off for the scan.

use super::story::{BaselineSnapshot, RepeatReason, SuspectPair};
use super::sync;
use lumap_vision::exposure;
use lumap_vision::graycode::Axis;
use lumap_vision::shift;
use lumap_vision::Gray;

/// Relative sum-rule error magnitude that alarms a thumbnail cell (15%).
pub(super) const ALARM_RESIDUAL: f64 = 0.15;
/// Minimum share of lit thumbnail cells that must alarm to trigger (2%).
pub(super) const ALARM_AREA: f64 = 0.02;
/// Maximum repeats allowed for any single stripe pair.
pub(super) const MAX_REPEATS_PER_PAIR: u8 = 2;
/// Maximum repeats allowed across one projector scan.
pub(super) const MAX_REPEATS_PER_SCAN: u32 = 8;
/// Distinct pairs checked before the one-third auto-disable rule may fire.
const MIN_PAIRS_FOR_DISABLE: usize = 6;
/// Minimum baseline sum `W/g_w + B/g_b` for a thumbnail cell to be judged.
const MIN_SUM: f64 = 24.0;
/// Minimum valid lit thumbnail cells required to run the check.
const MIN_LIT_PIXELS: usize = 20;
/// Correlation magnitude with the previous pair's signed difference that marks a late photo.
const LATE_CORR: f64 = 0.45;
/// Correlation magnitude with the current pair's own signed difference on the very first pair.
const LATE_CORR_SELF: f64 = 0.60;
/// Minimum share of positive and of negative alarms for a residual to count as both signs.
const MIN_EDGE_SIGN_SHARE: f64 = 0.20;
/// Minimum baseline gradient magnitude (levels) for an edge cell.
const MIN_EDGE_GRAD: f64 = 8.0;
/// Ratio of alarmed mean gradient to non-alarmed mean gradient indicating edge-aligned shift.
const EDGE_GRAD_RATIO: f64 = 1.8;
/// Share of alarmed cells sitting on strong baseline edges indicating shift.
const EDGE_OVERLAP_SHARE: f64 = 0.50;
/// Share of alarmed cells in the largest connected component for a compact blob.
const BLOB_DOMINANT_SHARE: f64 = 0.55;
/// Upper bound on lit-view share for a compact blob.
const BLOB_MAX_LIT_SHARE: f64 = 0.60;
/// Minimum bounding-box fill ratio for a compact blob.
const BLOB_MIN_FILL: f64 = 0.25;
/// Maximum neighbour-difference / mean-magnitude ratio for a smooth daylight residual.
const SMOOTH_RATIO_MAX: f64 = 0.38;
/// Minimum same-sign share for a smooth daylight residual.
const SMOOTH_SIGN_SHARE: f64 = 0.72;
/// Minimum prior mean |e| required in a growing smooth daylight trend.
const DAYLIGHT_HISTORY_FLOOR: f64 = 0.035;
/// Minimum relative growth between the oldest and current smooth residuals.
const DAYLIGHT_GROWTH: f64 = 1.15;
/// Alarmed lit share above which an instant smooth same-sign shift counts as a light change.
const DAYLIGHT_INSTANT_AREA: f64 = 0.45;
/// Search radius in camera pixels passed to `shift::estimate`.
const SHIFT_REACH: u32 = 20;
/// Shifts strictly below this distance (px) are carried on without correction.
const SHIFT_CARRY_ON_PX: f64 = 1.0;
/// Shifts up to this distance (px) are corrected on later photos; above this, stripes restart.
const SHIFT_CORRECT_MAX_PX: f64 = 4.0;
/// Number of recent clean pairs retained to stabilize online `exposure::solve`.
const MAX_CLEAN_HISTORY: usize = 4;
/// Maximum late-photo wait multiplier applied to subsequent pattern timeouts.
const MAX_WAIT_BUMPS: u32 = 2;
/// Minimum fraction of cell pixels that must be below `CLIPPED` to count as unclipped.
const CLIP_CELL_NUM: usize = 10;

/// What `verify_pair` asks `ScanSession` to do next.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// Pair accepted (clean, verification disabled, or repeat cap reached).
    Accept,
    /// Repeat this pair from its non-inverted pattern.
    Repeat {
        /// Why the pair is being repeated.
        reason: RepeatReason,
        /// True when a late frame asked the scan to wait longer for subsequent patterns.
        wait_longer: bool,
    },
    /// Camera moved 1..=4 px; `camera_shift` was updated; repeat this pair corrected.
    RepeatShifted {
        /// Incremental X shift measured by `shift::estimate`.
        dx: f64,
        /// Incremental Y shift measured by `shift::estimate`.
        dy: f64,
    },
    /// Camera moved more than 4 px; start the stripes over from white and black.
    RestartStripes {
        /// Total measured displacement in camera pixels.
        dist: f64,
    },
    /// Daylight or a room lamp changed; retake white and black and resume at this pair.
    RetakeWhiteBlack {
        /// Pattern frame index to resume at once fresh white and black are captured.
        resume_frame: usize,
    },
}

/// Box-averaged thumbnail with per-cell clipping flag.
#[derive(Debug, Clone)]
pub(super) struct Thumb {
    pub(super) gray: Gray,
    pub(super) clipped: Vec<bool>,
}

/// Active white/black baseline thumbnails and online exposure anchor state.
#[derive(Debug, Clone)]
struct Baseline {
    white: Thumb,
    black: Thumb,
    lit: Vec<bool>,
    ring: Vec<bool>,
    anchor: Vec<usize>,
    g_w: f64,
    g_b: f64,
    clean_history: Vec<(Thumb, Thumb, bool)>,
}

/// Inputs describing one stripe pair to check.
pub(super) struct PairCheck<'a> {
    pub(super) id: &'a str,
    pub(super) axis: Axis,
    pub(super) bit: u32,
    pub(super) balanced: bool,
    pub(super) resume_frame: usize,
    pub(super) contrast: f64,
    pub(super) coarser: Option<f64>,
    pub(super) pattern: &'a Gray,
    pub(super) inverse: &'a Gray,
    pub(super) white: &'a Gray,
    pub(super) black: &'a Gray,
    pub(super) footprint: &'a Gray,
    pub(super) can_restart: bool,
    pub(super) max_pair_repeats: u8,
}

/// Per-projector state for pair sum-rule verification.
#[derive(Debug, Clone, Default)]
pub(super) struct VerifyState {
    first_baseline: Option<Baseline>,
    current: Option<Baseline>,
    /// Previous accepted pair's normalized signed difference on the thumbnail.
    prev_sig: Option<Vec<f64>>,
    /// Recent `(mean_abs_e, smooth_same_sign)` entries for detecting growing daylight drift.
    smooth_history: Vec<(f64, bool)>,
    /// Cumulative camera shift `(dx, dy)` in full-res camera pixels.
    pub(super) camera_shift: (f64, f64),
    /// Distinct stripe pairs checked (excluding repeats).
    pairs_checked: usize,
    /// Distinct stripe pairs that failed at least once.
    pairs_failed: usize,
    /// Whether the current pair has already been counted in `pairs_checked`/`pairs_failed`.
    counted_key: Option<(Axis, u32)>,
    failed_key: Option<(Axis, u32)>,
    /// Repeats used on the pair currently being photographed.
    pub(super) current_pair_repeats: u8,
    /// Reason recorded for the pair currently being photographed.
    pub(super) current_pair_reason: Option<RepeatReason>,
    /// Total repeats used across this projector scan.
    pub(super) total_repeats: u32,
    /// Number of times a late frame asked subsequent patterns to wait longer (0..=2).
    late_wait_bumps: u32,
    /// True once more than a third of checked pairs failed and verification switched off.
    pub(super) disabled: bool,
    /// Saved resume frame index while retaking white and black for daylight drift.
    pub(super) retaking_wb: Option<usize>,
    /// Pending daylight white frame while capturing its matching black frame.
    pub(super) retake_white: Option<Gray>,
    /// Step for closing white (`Some(0)`) and closing black (`Some(1)`).
    pub(super) closing_wb: Option<u8>,
    /// Captured closing white frame.
    pub(super) closing_white: Option<Gray>,
    /// True once closing white and black have been checked (or skipped).
    pub(super) closing_checked: bool,
    /// Reason flagged by closing white/black vs first white/black, if any.
    pub(super) closing_check: Option<RepeatReason>,
    /// Suspect pairs handed to the next stage.
    pub(super) suspect_pairs: Vec<SuspectPair>,
    /// Timestamped white/black baselines recorded during this projector scan.
    pub(super) baselines: Vec<BaselineSnapshot>,
}

/// Residual statistics computed over valid thumbnail cells.
struct ResidualStats {
    tw: usize,
    th: usize,
    e: Vec<f64>,
    valid: Vec<bool>,
    grad: Vec<f64>,
    alarm: Vec<bool>,
    lit_count: usize,
    alarm_count: usize,
    pos_count: usize,
    neg_count: usize,
    alarm_fraction: f64,
    peak_error: f64,
    mean_abs_e: f64,
    smooth_same_sign: bool,
    edge_aligned: bool,
}

impl VerifyState {
    /// Records the initial white and black photos and footprint for a projector.
    pub(super) fn set_initial_wb(&mut self, white: &Gray, black: &Gray, footprint: &Gray) {
        let baseline = build_baseline(white, black, footprint);
        self.first_baseline = Some(baseline.clone());
        self.current = Some(baseline);
        self.prev_sig = None;
        self.smooth_history.clear();
        self.baselines.clear();
        self.baselines.push(BaselineSnapshot {
            from_frame: 0,
            white: white.clone(),
            black: black.clone(),
        });
    }

    /// Installs fresh white and black photos after a daylight retake, keeping `first_baseline`.
    pub(super) fn install_fresh_wb(
        &mut self,
        white: &Gray,
        black: &Gray,
        resume_frame: usize,
        footprint: &Gray,
    ) {
        self.current = Some(build_baseline(white, black, footprint));
        self.smooth_history.clear();
        self.retaking_wb = None;
        self.retake_white = None;
        self.baselines.push(BaselineSnapshot {
            from_frame: resume_frame,
            white: white.clone(),
            black: black.clone(),
        });
    }

    /// True when a non-zero sub-4 px camera shift correction is active.
    pub(super) fn has_shift(&self) -> bool {
        self.camera_shift.0.abs() >= 1e-6 || self.camera_shift.1.abs() >= 1e-6
    }

    /// Wait multiplier applied to pattern timeouts after late frames (`1`, `2`, or `4`).
    pub(super) fn wait_multiplier(&self) -> u32 {
        1u32 << self.late_wait_bumps.min(MAX_WAIT_BUMPS)
    }

    /// True when closing white and black should be photographed after the last stripe pair.
    pub(super) fn should_close_wb(&self) -> bool {
        !self.disabled && !self.closing_checked && self.first_baseline.is_some()
    }

    /// Begins photographing closing white and black.
    pub(super) fn begin_closing_wb(&mut self) {
        self.closing_wb = Some(0);
        self.closing_white = None;
    }

    /// Current pattern to project while capturing closing white/black, if active.
    pub(super) fn closing_pattern(&self) -> Option<lumap_vision::graycode::PatternFrame> {
        match self.closing_wb {
            Some(0) => Some(lumap_vision::graycode::PatternFrame::White),
            Some(1) => Some(lumap_vision::graycode::PatternFrame::Black),
            _ => None,
        }
    }

    /// Checks one completed stripe pair and returns what the session should do next.
    pub(super) fn check_pair(&mut self, input: &PairCheck<'_>) -> Outcome {
        if self.disabled {
            return Outcome::Accept;
        }
        if self.current.is_none() {
            self.set_initial_wb(input.white, input.black, input.footprint);
        }
        let key = (input.axis, input.bit);
        let first_try = self.counted_key != Some(key);
        if first_try {
            self.counted_key = Some(key);
            self.pairs_checked += 1;
            self.current_pair_repeats = 0;
            self.current_pair_reason = None;
        }

        let Some(base) = self.current.clone() else {
            return Outcome::Accept;
        };
        let p_thumb = box_thumb(input.pattern);
        let q_thumb = box_thumb(input.inverse);
        let (g_w, g_b, g_p, g_q, fallback) =
            pair_gains(&base, &p_thumb, &q_thumb, input.balanced);
        let stats = residual_stats(&base, &p_thumb, &q_thumb, (g_w, g_b, g_p, g_q));
        let collapsed = sync::collapsed(input.contrast, input.coarser);
        let curr_sig = signed_diff(&p_thumb, &q_thumb, &base, (g_w, g_b, g_p, g_q));

        let alarm = collapsed || (stats.lit_count >= MIN_LIT_PIXELS && stats.alarm_fraction >= ALARM_AREA);
        if !alarm {
            self.record_clean(&p_thumb, &q_thumb, input.balanced, (g_w, g_b, fallback), &stats, curr_sig);
            return Outcome::Accept;
        }

        let reason = self.classify(collapsed, &stats, &curr_sig);
        let newly_failed = self.failed_key != Some(key);
        if newly_failed {
            self.failed_key = Some(key);
            self.pairs_failed += 1;
        }
        if reason != RepeatReason::CameraMoved && self.maybe_disable(input.id) {
            self.prev_sig = Some(curr_sig);
            return Outcome::Accept;
        }
        self.current_pair_reason = Some(reason);
        self.record_smooth(&stats);

        let can_repeat = self.current_pair_repeats < input.max_pair_repeats
            && self.total_repeats < MAX_REPEATS_PER_SCAN;

        if reason == RepeatReason::CameraMoved {
            let saved = (
                self.camera_shift,
                self.current_pair_repeats,
                self.total_repeats,
            );
            let outcome = self.handle_shift(input, (g_w, g_b, g_p, g_q), &stats, can_repeat);
            if outcome == Outcome::Accept && self.current_pair_reason.is_none() {
                // Sub-1 px shift: carried on, so do not count this pair as failed.
                if newly_failed {
                    self.failed_key = None;
                    self.pairs_failed = self.pairs_failed.saturating_sub(1);
                }
                self.prev_sig = Some(curr_sig);
            } else if self.maybe_disable(input.id) {
                (
                    self.camera_shift,
                    self.current_pair_repeats,
                    self.total_repeats,
                ) = saved;
                self.prev_sig = Some(curr_sig);
                return Outcome::Accept;
            }
            return outcome;
        }

        if reason == RepeatReason::Daylight {
            if can_repeat {
                self.current_pair_repeats += 1;
                self.total_repeats += 1;
                self.retaking_wb = Some(input.resume_frame);
                self.retake_white = None;
                log::info!(
                    target: "lumap::scan",
                    "{}: {:?} bit {} saw {:.1}% residual (peak {:.0}%): {}; retaking black and white",
                    input.id,
                    input.axis,
                    input.bit,
                    stats.alarm_fraction * 100.0,
                    stats.peak_error * 100.0,
                    reason.words()
                );
                return Outcome::RetakeWhiteBlack {
                    resume_frame: input.resume_frame,
                };
            }
            self.mark_suspect(input, reason, &stats);
            self.prev_sig = Some(curr_sig);
            return Outcome::Accept;
        }

        if can_repeat {
            self.current_pair_repeats += 1;
            self.total_repeats += 1;
            let wait_longer = reason == RepeatReason::Late;
            if wait_longer {
                self.late_wait_bumps = (self.late_wait_bumps + 1).min(MAX_WAIT_BUMPS);
            }
            log::info!(
                target: "lumap::scan",
                "{}: {:?} bit {} saw {:.1}% residual (peak {:.0}%): {}; repeating pair ({}/{})",
                input.id,
                input.axis,
                input.bit,
                stats.alarm_fraction * 100.0,
                stats.peak_error * 100.0,
                reason.words(),
                self.current_pair_repeats,
                input.max_pair_repeats
            );
            return Outcome::Repeat {
                reason,
                wait_longer,
            };
        }

        log::warn!(
            target: "lumap::scan",
            "{}: {:?} bit {} still suspect after {} repeat(s) ({})",
            input.id,
            input.axis,
            input.bit,
            self.current_pair_repeats,
            reason.words()
        );
        self.mark_suspect(input, reason, &stats);
        self.prev_sig = Some(curr_sig);
        Outcome::Accept
    }

    /// Compares closing white and black against the first white and black in the same way.
    pub(super) fn check_closing(&mut self, id: &str, white: &Gray, black: &Gray) -> Option<RepeatReason> {
        let base = self.first_baseline.clone()?;
        let w_thumb = box_thumb(white);
        let b_thumb = box_thumb(black);
        let (g_w, g_b, g_cw, g_cb, _) = pair_gains(&base, &w_thumb, &b_thumb, false);
        let stats = residual_stats(&base, &w_thumb, &b_thumb, (g_w, g_b, g_cw, g_cb));
        if stats.lit_count < MIN_LIT_PIXELS || stats.alarm_fraction < ALARM_AREA {
            self.closing_check = None;
            return None;
        }
        let reason = if stats.edge_aligned {
            RepeatReason::CameraMoved
        } else if stats.smooth_same_sign {
            RepeatReason::Daylight
        } else if self
            .prev_sig
            .as_ref()
            .is_some_and(|p| abs_corr(&stats.e, p, &stats.valid) >= LATE_CORR)
        {
            RepeatReason::Late
        } else {
            RepeatReason::MovedObject
        };
        log::warn!(
            target: "lumap::scan",
            "{id}: closing white and black differ from the first ({:.1}% residual, peak {:.0}%): {}",
            stats.alarm_fraction * 100.0,
            stats.peak_error * 100.0,
            reason.words()
        );
        self.closing_check = Some(reason);
        Some(reason)
    }

    fn handle_shift(
        &mut self,
        input: &PairCheck<'_>,
        gains: (f64, f64, f64, f64),
        stats: &ResidualStats,
        can_repeat: bool,
    ) -> Outcome {
        let (g_w, g_b, g_p, g_q) = gains;
        let max_s = max_pair_sum(input.white, g_w, input.black, g_b)
            .max(max_pair_sum(input.pattern, g_p, input.inverse, g_q))
            .max(255.0);
        let scale = 255.0 / max_s;
        let s0_full = scaled_sum_gray(input.white, g_w, input.black, g_b, scale);
        let pair_full = scaled_sum_gray(input.pattern, g_p, input.inverse, g_q, scale);
        let measured = shift::estimate(&s0_full, &pair_full, SHIFT_REACH).filter(shift::Shift::sure);
        let Some(m) = measured else {
            if can_repeat {
                self.current_pair_repeats += 1;
                self.total_repeats += 1;
                return Outcome::Repeat {
                    reason: RepeatReason::CameraMoved,
                    wait_longer: false,
                };
            }
            self.mark_suspect(input, RepeatReason::CameraMoved, stats);
            return Outcome::Accept;
        };
        let step_dist = m.distance();
        if step_dist < SHIFT_CARRY_ON_PX {
            log::debug!(
                target: "lumap::scan",
                "{}: {:?} bit {} shift {:.2} px < 1 px; carrying on",
                input.id,
                input.axis,
                input.bit,
                step_dist
            );
            self.current_pair_reason = None;
            return Outcome::Accept;
        }
        let next_shift = (self.camera_shift.0 + m.dx, self.camera_shift.1 + m.dy);
        let total_dist = next_shift.0.hypot(next_shift.1);
        if total_dist <= SHIFT_CORRECT_MAX_PX && can_repeat {
            self.camera_shift = next_shift;
            self.current_pair_repeats += 1;
            self.total_repeats += 1;
            log::info!(
                target: "lumap::scan",
                "{}: {:?} bit {} camera moved {:.2} px ({:+.2}, {:+.2}); correcting later photos and repeating",
                input.id,
                input.axis,
                input.bit,
                total_dist,
                next_shift.0,
                next_shift.1
            );
            return Outcome::RepeatShifted { dx: m.dx, dy: m.dy };
        }
        if total_dist > SHIFT_CORRECT_MAX_PX && input.can_restart {
            log::warn!(
                target: "lumap::scan",
                "{}: {:?} bit {} camera moved {:.2} px (> 4 px); starting stripes over",
                input.id,
                input.axis,
                input.bit,
                total_dist
            );
            return Outcome::RestartStripes { dist: total_dist };
        }
        self.mark_suspect(input, RepeatReason::CameraMoved, stats);
        Outcome::Accept
    }

    fn classify(&self, collapsed: bool, stats: &ResidualStats, curr_sig: &[f64]) -> RepeatReason {
        if collapsed {
            return RepeatReason::Late;
        }
        if let Some(prev) = &self.prev_sig {
            if abs_corr(&stats.e, prev, &stats.valid) >= LATE_CORR {
                return RepeatReason::Late;
            }
        } else if abs_corr(&stats.e, curr_sig, &stats.valid) >= LATE_CORR_SELF {
            return RepeatReason::Late;
        }
        if stats.edge_aligned {
            return RepeatReason::CameraMoved;
        }
        if self.is_daylight(stats) {
            return RepeatReason::Daylight;
        }
        if is_compact_blob(stats) {
            return RepeatReason::MovedObject;
        }
        if stats.smooth_same_sign {
            RepeatReason::Daylight
        } else {
            RepeatReason::MovedObject
        }
    }

    fn is_daylight(&self, stats: &ResidualStats) -> bool {
        if !stats.smooth_same_sign {
            return false;
        }
        if stats.alarm_fraction >= DAYLIGHT_INSTANT_AREA {
            return true;
        }
        let n = self.smooth_history.len();
        if n < 2 {
            return false;
        }
        let (oldest, old_smooth) = self.smooth_history[n - 2];
        let (prev, prev_smooth) = self.smooth_history[n - 1];
        old_smooth
            && prev_smooth
            && prev >= DAYLIGHT_HISTORY_FLOOR
            && stats.mean_abs_e > prev
            && stats.mean_abs_e >= oldest * DAYLIGHT_GROWTH
    }

    fn record_clean(
        &mut self,
        p_thumb: &Thumb,
        q_thumb: &Thumb,
        balanced: bool,
        (g_w, g_b, fallback): (f64, f64, bool),
        stats: &ResidualStats,
        curr_sig: Vec<f64>,
    ) {
        if let Some(base) = &mut self.current {
            if base.anchor.is_empty() && !fallback && g_w.is_finite() && g_b.is_finite() {
                base.g_w = g_w;
                base.g_b = g_b;
            }
            base.clean_history
                .push((p_thumb.clone(), q_thumb.clone(), balanced));
            if base.clean_history.len() > MAX_CLEAN_HISTORY {
                base.clean_history.remove(0);
            }
        }
        self.record_smooth(stats);
        self.prev_sig = Some(curr_sig);
    }

    fn record_smooth(&mut self, stats: &ResidualStats) {
        self.smooth_history
            .push((stats.mean_abs_e, stats.smooth_same_sign));
        if self.smooth_history.len() > 6 {
            self.smooth_history.remove(0);
        }
    }

    fn maybe_disable(&mut self, id: &str) -> bool {
        if self.pairs_checked >= MIN_PAIRS_FOR_DISABLE
            && self.pairs_failed * 3 > self.pairs_checked
        {
            self.disabled = true;
            log::warn!(
                target: "lumap::scan",
                "{id}: {} of {} pairs failed the sum-rule check (over one third); switching pair verification off for this scan and carrying on",
                self.pairs_failed,
                self.pairs_checked
            );
            return true;
        }
        false
    }

    fn mark_suspect(&mut self, input: &PairCheck<'_>, reason: RepeatReason, stats: &ResidualStats) {
        let entry = SuspectPair {
            axis: input.axis,
            bit: input.bit,
            reason,
            alarm_fraction: stats.alarm_fraction,
            peak_error: stats.peak_error,
            repeats: self.current_pair_repeats,
        };
        if let Some(existing) = self
            .suspect_pairs
            .iter_mut()
            .find(|s| s.axis == input.axis && s.bit == input.bit)
        {
            *existing = entry;
        } else {
            self.suspect_pairs.push(entry);
        }
    }
}

/// Shifts `src` by `(-dx, -dy)` with clamped borders so what moved to `(x + dx, y + dy)`
/// returns to `(x, y)`.
pub(super) fn shift_back(src: &Gray, dx: f64, dy: f64) -> Gray {
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return src.clone();
    }
    Gray::from_fn(src.width, src.height, |x, y| {
        src.sample(f64::from(x) + 0.5 + dx, f64::from(y) + 0.5 + dy)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

/// Box-averaged thumbnail matching `sync::THUMB` (clamped down for tiny images).
pub(super) fn box_thumb(src: &Gray) -> Thumb {
    let tw = src.width.min(sync::THUMB.0).max(1);
    let th = src.height.min(sync::THUMB.1).max(1);
    let (w, h) = (src.width.max(1), src.height.max(1));
    let mut data = Vec::with_capacity((tw * th) as usize);
    let mut clipped = Vec::with_capacity((tw * th) as usize);
    for ty in 0..th {
        let y0 = (u64::from(ty) * u64::from(h) / u64::from(th)) as u32;
        let y1 = ((u64::from(ty + 1) * u64::from(h) / u64::from(th)) as u32)
            .max(y0 + 1)
            .min(h);
        for tx in 0..tw {
            let x0 = (u64::from(tx) * u64::from(w) / u64::from(tw)) as u32;
            let x1 = ((u64::from(tx + 1) * u64::from(w) / u64::from(tw)) as u32)
                .max(x0 + 1)
                .min(w);
            let (mut sum, mut count, mut clip) = (0u64, 0usize, 0usize);
            for y in y0..y1 {
                let row = y as usize * src.width as usize;
                for x in x0..x1 {
                    let v = src.data.get(row + x as usize).copied().unwrap_or(0);
                    sum += u64::from(v);
                    count += 1;
                    if v >= exposure::CLIPPED {
                        clip += 1;
                    }
                }
            }
            let c = count.max(1) as u64;
            data.push(((sum + c / 2) / c).min(255) as u8);
            clipped.push(clip * CLIP_CELL_NUM > count);
        }
    }
    Thumb {
        gray: Gray {
            width: tw,
            height: th,
            data,
        },
        clipped,
    }
}

fn footprint_masks(footprint: &Gray, tw: u32, th: u32) -> (Vec<bool>, Vec<bool>) {
    let (w, h) = (footprint.width.max(1), footprint.height.max(1));
    let n = (tw * th) as usize;
    let mut lit = vec![false; n];
    let mut any = vec![false; n];
    for ty in 0..th {
        let y0 = (u64::from(ty) * u64::from(h) / u64::from(th)) as u32;
        let y1 = ((u64::from(ty + 1) * u64::from(h) / u64::from(th)) as u32)
            .max(y0 + 1)
            .min(h);
        for tx in 0..tw {
            let x0 = (u64::from(tx) * u64::from(w) / u64::from(tw)) as u32;
            let x1 = ((u64::from(tx + 1) * u64::from(w) / u64::from(tw)) as u32)
                .max(x0 + 1)
                .min(w);
            let (mut on, mut count) = (0usize, 0usize);
            for y in y0..y1 {
                let row = y as usize * footprint.width as usize;
                for x in x0..x1 {
                    if footprint.data.get(row + x as usize).copied().unwrap_or(0) > 0 {
                        on += 1;
                    }
                    count += 1;
                }
            }
            let i = ty as usize * tw as usize + tx as usize;
            lit[i] = on * 2 >= count.max(1);
            any[i] = on > 0;
        }
    }
    let mut ring = vec![false; n];
    let (twu, thu) = (tw as usize, th as usize);
    for y in 0..thu {
        for x in 0..twu {
            let i = y * twu + x;
            if lit[i] {
                continue;
            }
            let mut touches = any[i];
            if !touches {
                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        let (nx, ny) = (x as isize + dx, y as isize + dy);
                        if (0..twu as isize).contains(&nx)
                            && (0..thu as isize).contains(&ny)
                            && lit[ny as usize * twu + nx as usize]
                        {
                            touches = true;
                        }
                    }
                }
            }
            ring[i] = touches;
        }
    }
    (lit, ring)
}

fn build_baseline(white: &Gray, black: &Gray, footprint: &Gray) -> Baseline {
    let wt = box_thumb(white);
    let bt = box_thumb(black);
    let (tw, th) = (wt.gray.width, wt.gray.height);
    let (lit, ring) = footprint_masks(footprint, tw, th);
    let mut g_w = 1.0;
    let mut anchor = Vec::new();
    if let Some(gw) = exposure::anchor_white_gain(&wt.gray, &bt.gray) {
        let mut idx = Vec::new();
        for i in 0..wt.gray.data.len() {
            let b = bt.gray.data[i];
            if !wt.clipped[i] && !bt.clipped[i] && (20..=240).contains(&b) {
                let r = f64::from(wt.gray.data[i]) / f64::from(b);
                if (r - gw).abs() <= 0.04 {
                    idx.push(i);
                }
            }
        }
        if idx.len() * 100 >= wt.gray.data.len() {
            g_w = gw;
            anchor = idx;
        }
    }
    Baseline {
        white: wt,
        black: bt,
        lit,
        ring,
        anchor,
        g_w,
        g_b: 1.0,
        clean_history: Vec::new(),
    }
}

fn anchor_pair_gains(base: &Baseline, p: &Thumb, q: &Thumb) -> Option<(f64, f64)> {
    if base.anchor.is_empty() {
        return None;
    }
    let median_ratio = |img: &Thumb| -> Option<f64> {
        let mut ratios: Vec<f64> = base
            .anchor
            .iter()
            .filter(|&&i| {
                i < img.gray.data.len()
                    && !img.clipped[i]
                    && !base.black.clipped[i]
                    && base.black.gray.data[i] >= 16
            })
            .map(|&i| f64::from(img.gray.data[i]) / f64::from(base.black.gray.data[i]))
            .collect();
        if ratios.len() * 2 < base.anchor.len() || ratios.len() < 8 {
            return None;
        }
        ratios.sort_by(f64::total_cmp);
        let med = ratios[ratios.len() / 2];
        if !med.is_finite() || med <= 0.05 {
            return None;
        }
        let spread = (ratios[ratios.len() * 4 / 5] - ratios[ratios.len() / 5]) / med;
        (spread <= 0.12).then(|| med.clamp(0.125, 8.0))
    };
    Some((median_ratio(p)?, median_ratio(q)?))
}

fn pair_gains(
    base: &Baseline,
    p: &Thumb,
    q: &Thumb,
    balanced: bool,
) -> (f64, f64, f64, f64, bool) {
    if let Some((gp, gq)) = anchor_pair_gains(base, p, q) {
        return (base.g_w, base.g_b, gp, gq, false);
    }
    let mut photos = Vec::with_capacity(4 + base.clean_history.len() * 2);
    let mut bal = Vec::with_capacity(4 + base.clean_history.len() * 2);
    photos.push(Some(base.white.gray.clone()));
    photos.push(Some(base.black.gray.clone()));
    bal.extend([false, false]);
    for (hp, hq, hb) in &base.clean_history {
        photos.push(Some(hp.gray.clone()));
        photos.push(Some(hq.gray.clone()));
        bal.extend([*hb, *hb]);
    }
    photos.push(Some(p.gray.clone()));
    photos.push(Some(q.gray.clone()));
    bal.extend([balanced, balanced]);
    let exp = exposure::solve(&photos, &bal);
    let n = exp.gains.len();
    let (gp, gq) = (
        exp.gains.get(n.saturating_sub(2)).copied().unwrap_or(1.0),
        exp.gains.get(n.saturating_sub(1)).copied().unwrap_or(1.0),
    );
    if exp.fallback {
        (base.g_w, base.g_b, gp, gq, true)
    } else {
        let gw = exp.gains.first().copied().unwrap_or(base.g_w);
        let gb = exp.gains.get(1).copied().unwrap_or(base.g_b);
        (gw, gb, gp, gq, false)
    }
}

fn residual_stats(
    base: &Baseline,
    p: &Thumb,
    q: &Thumb,
    (g_w, g_b, g_p, g_q): (f64, f64, f64, f64),
) -> ResidualStats {
    let (tw, th) = (base.white.gray.width as usize, base.white.gray.height as usize);
    let n = tw * th;
    let mut s0 = vec![0.0f64; n];
    for i in 0..n {
        s0[i] = f64::from(base.white.gray.data[i]) / g_w + f64::from(base.black.gray.data[i]) / g_b;
    }
    let mut grad = vec![0.0f64; n];
    for y in 0..th {
        for x in 0..tw {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(tw - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(th - 1);
            let gx = (s0[y * tw + x1] - s0[y * tw + x0]).abs();
            let gy = (s0[y1 * tw + x] - s0[y0 * tw + x]).abs();
            grad[y * tw + x] = gx.hypot(gy);
        }
    }
    let mut valid = vec![false; n];
    let mut e = vec![0.0f64; n];
    let mut alarm = vec![false; n];
    let (mut lit_count, mut alarm_count, mut pos_count, mut neg_count) = (0usize, 0usize, 0usize, 0usize);
    let (mut peak_error, mut sum_abs_e) = (0.0f64, 0.0f64);
    let mut grads_valid = Vec::with_capacity(n);
    for i in 0..n {
        if base.white.clipped[i] || base.black.clipped[i] || p.clipped[i] || q.clipped[i] || s0[i] < MIN_SUM {
            continue;
        }
        let in_lit = base.lit[i];
        let in_ring = base.ring[i] && grad[i] >= MIN_EDGE_GRAD;
        if !in_lit && !in_ring {
            continue;
        }
        valid[i] = true;
        let val = (f64::from(p.gray.data[i]) / g_p + f64::from(q.gray.data[i]) / g_q) / s0[i] - 1.0;
        e[i] = val;
        let ae = val.abs();
        if in_lit {
            lit_count += 1;
            sum_abs_e += ae;
            grads_valid.push(grad[i]);
        }
        if ae >= ALARM_RESIDUAL {
            alarm[i] = true;
            alarm_count += 1;
            if val > 0.0 {
                pos_count += 1;
            } else {
                neg_count += 1;
            }
            if ae > peak_error {
                peak_error = ae;
            }
        }
    }
    let alarm_fraction = if lit_count == 0 {
        0.0
    } else {
        alarm_count as f64 / lit_count as f64
    };
    let mean_abs_e = if lit_count == 0 {
        0.0
    } else {
        sum_abs_e / lit_count as f64
    };
    let smooth_same_sign = is_smooth_same_sign(tw, th, &e, &valid, alarm_count, pos_count, neg_count, mean_abs_e);
    let edge_aligned = is_edge_aligned(&grad, &grads_valid, &valid, &alarm, alarm_count, pos_count, neg_count);
    ResidualStats {
        tw,
        th,
        e,
        valid,
        grad,
        alarm,
        lit_count,
        alarm_count,
        pos_count,
        neg_count,
        alarm_fraction,
        peak_error,
        mean_abs_e,
        smooth_same_sign,
        edge_aligned,
    }
}

#[allow(clippy::too_many_arguments)]
fn is_smooth_same_sign(
    tw: usize,
    th: usize,
    e: &[f64],
    valid: &[bool],
    alarm_count: usize,
    pos_count: usize,
    neg_count: usize,
    mean_abs_e: f64,
) -> bool {
    if mean_abs_e <= 1e-4 {
        return false;
    }
    let (mut diff_sum, mut diff_n) = (0.0f64, 0usize);
    for y in 0..th {
        for x in 0..tw {
            let i = y * tw + x;
            if !valid[i] {
                continue;
            }
            if x + 1 < tw && valid[i + 1] {
                diff_sum += (e[i] - e[i + 1]).abs();
                diff_n += 1;
            }
            if y + 1 < th && valid[i + tw] {
                diff_sum += (e[i] - e[i + tw]).abs();
                diff_n += 1;
            }
        }
    }
    let smooth = diff_n > 0 && (diff_sum / diff_n as f64) <= mean_abs_e * SMOOTH_RATIO_MAX;
    let same_sign = if alarm_count > 0 {
        pos_count.max(neg_count) as f64 / alarm_count as f64 >= SMOOTH_SIGN_SHARE
    } else {
        let (mut p, mut m) = (0usize, 0usize);
        for (&v, &ok) in e.iter().zip(valid) {
            if ok && v.abs() >= 0.02 {
                if v > 0.0 {
                    p += 1;
                } else {
                    m += 1;
                }
            }
        }
        p + m == 0 || p.max(m) as f64 / (p + m) as f64 >= SMOOTH_SIGN_SHARE
    };
    smooth && same_sign
}

fn is_edge_aligned(
    grad: &[f64],
    grads_valid: &[f64],
    valid: &[bool],
    alarm: &[bool],
    alarm_count: usize,
    pos_count: usize,
    neg_count: usize,
) -> bool {
    if alarm_count < 4 || grads_valid.len() < MIN_LIT_PIXELS {
        return false;
    }
    let pos_share = pos_count as f64 / alarm_count as f64;
    let neg_share = neg_count as f64 / alarm_count as f64;
    if pos_share < MIN_EDGE_SIGN_SHARE || neg_share < MIN_EDGE_SIGN_SHARE {
        return false;
    }
    let mut sorted = grads_valid.to_vec();
    sorted.sort_by(f64::total_cmp);
    let strong_thr = sorted[sorted.len() * 3 / 4].max(MIN_EDGE_GRAD);
    let (mut g_alarm, mut g_other, mut n_other, mut on_edge) = (0.0f64, 0.0f64, 0usize, 0usize);
    for i in 0..valid.len() {
        if !valid[i] {
            continue;
        }
        if alarm[i] {
            g_alarm += grad[i];
            if grad[i] >= strong_thr {
                on_edge += 1;
            }
        } else {
            g_other += grad[i];
            n_other += 1;
        }
    }
    let mean_alarm = g_alarm / alarm_count as f64;
    let mean_other = if n_other == 0 {
        0.0
    } else {
        g_other / n_other as f64
    };
    let overlap = on_edge as f64 / alarm_count as f64;
    mean_alarm >= MIN_EDGE_GRAD
        && (overlap >= EDGE_OVERLAP_SHARE || mean_alarm >= mean_other.max(1.0) * EDGE_GRAD_RATIO)
}

fn is_compact_blob(stats: &ResidualStats) -> bool {
    if stats.alarm_count == 0 || stats.lit_count == 0 {
        return false;
    }
    let (tw, th) = (stats.tw, stats.th);
    let mut seen = vec![false; tw * th];
    let mut stack = Vec::new();
    let mut best = (0usize, 0usize);
    for start in 0..tw * th {
        if !stats.alarm[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut count, mut min_x, mut max_x, mut min_y, mut max_y) = (0usize, tw, 0usize, th, 0usize);
        while let Some(idx) = stack.pop() {
            let (x, y) = (idx % tw, idx / tw);
            count += 1;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < tw && ny < th {
                    let ni = ny * tw + nx;
                    if stats.alarm[ni] && !seen[ni] {
                        seen[ni] = true;
                        stack.push(ni);
                    }
                }
            }
        }
        if count > best.0 {
            let bbox = (max_x - min_x + 1) * (max_y - min_y + 1);
            best = (count, bbox);
        }
    }
    let (largest, bbox) = best;
    largest as f64 / stats.alarm_count as f64 >= BLOB_DOMINANT_SHARE
        && largest as f64 / stats.lit_count as f64 <= BLOB_MAX_LIT_SHARE
        && largest as f64 / bbox.max(1) as f64 >= BLOB_MIN_FILL
}

fn signed_diff(
    p: &Thumb,
    q: &Thumb,
    base: &Baseline,
    (g_w, g_b, g_p, g_q): (f64, f64, f64, f64),
) -> Vec<f64> {
    let n = base.white.gray.data.len();
    let mut out = vec![0.0f64; n];
    for i in 0..n {
        let s = f64::from(base.white.gray.data[i]) / g_w + f64::from(base.black.gray.data[i]) / g_b;
        if s >= MIN_SUM {
            out[i] = (f64::from(p.gray.data[i]) / g_p - f64::from(q.gray.data[i]) / g_q) / s;
        }
    }
    out
}

fn abs_corr(a: &[f64], b: &[f64], valid: &[bool]) -> f64 {
    if a.len() != b.len() || a.len() != valid.len() {
        return 0.0;
    }
    let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..valid.len() {
        if !valid[i] {
            continue;
        }
        let (va, vb) = (a[i], b[i]);
        n += 1.0;
        sa += va;
        sb += vb;
        saa += va * va;
        sbb += vb * vb;
        sab += va * vb;
    }
    if n < f64::from(MIN_LIT_PIXELS as u32) {
        return 0.0;
    }
    let va = saa - sa * sa / n;
    let vb = sbb - sb * sb / n;
    if va <= 1e-6 || vb <= 1e-6 {
        return 0.0;
    }
    ((sab - sa * sb / n) / (va * vb).sqrt()).abs()
}

fn max_pair_sum(a: &Gray, ga: f64, b: &Gray, gb: f64) -> f64 {
    let (inv_a, inv_b) = (1.0 / ga.max(1e-6), 1.0 / gb.max(1e-6));
    a.data
        .iter()
        .zip(&b.data)
        .map(|(&pa, &pb)| f64::from(pa) * inv_a + f64::from(pb) * inv_b)
        .fold(0.0, f64::max)
}

fn scaled_sum_gray(a: &Gray, ga: f64, b: &Gray, gb: f64, scale: f64) -> Gray {
    let (inv_a, inv_b) = (scale / ga.max(1e-6), scale / gb.max(1e-6));
    Gray {
        width: a.width,
        height: a.height,
        data: a
            .data
            .iter()
            .zip(&b.data)
            .map(|(&pa, &pb)| {
                (f64::from(pa) * inv_a + f64::from(pb) * inv_b)
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "verify_tests.rs"]
mod tests;
