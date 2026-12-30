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

#[path = "verify_math.rs"]
mod math;

use super::story::{BaselineSnapshot, RepeatReason, SuspectPair};
use super::sync;
use lumap_vision::graycode::{Axis, PatternFrame};
use lumap_vision::shift;
use lumap_vision::Gray;
use math::{
    abs_corr, box_thumb, build_baseline, is_compact_blob, max_pair_sum, pair_gains, residual_stats,
    scaled_sum_gray, signed_diff, Baseline, ResidualStats, Thumb, ALARM_AREA, MIN_LIT_PIXELS,
};

/// Maximum repeats allowed for any single stripe pair.
pub(super) const MAX_REPEATS_PER_PAIR: u8 = 2;
/// Maximum repeats allowed across one projector scan.
pub(super) const MAX_REPEATS_PER_SCAN: u32 = 8;
/// Distinct pairs checked before the one-third auto-disable rule may fire.
const MIN_PAIRS_FOR_DISABLE: usize = 6;
/// Correlation magnitude with the previous pair's signed difference that marks a late photo.
const LATE_CORR: f64 = 0.45;
/// Correlation magnitude with the current pair's own signed difference on the very first pair.
const LATE_CORR_SELF: f64 = 0.60;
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
    /// Daylight or a room lamp changed; retake black and white and resume at this pair.
    RetakeWhiteBlack {
        /// Pattern frame index to resume at once fresh black and white are captured.
        resume_frame: usize,
    },
}

impl Outcome {
    /// Why the session is photographing again, or `None` when the pair was accepted.
    pub(super) fn reason(&self) -> Option<RepeatReason> {
        match self {
            Self::Accept => None,
            Self::Repeat { reason, .. } => Some(*reason),
            Self::RepeatShifted { .. } | Self::RestartStripes { .. } => {
                Some(RepeatReason::CameraMoved)
            }
            Self::RetakeWhiteBlack { .. } => Some(RepeatReason::Daylight),
        }
    }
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
    /// Saved resume frame index while retaking black and white for daylight drift.
    pub(super) retaking_wb: Option<usize>,
    /// Pending daylight black frame while capturing its matching white frame.
    pub(super) retake_black: Option<Gray>,
    /// Step for closing black (`Some(0)`) and closing white (`Some(1)`).
    pub(super) closing_wb: Option<u8>,
    /// Captured closing black frame.
    pub(super) closing_black: Option<Gray>,
    /// True once closing black and white have been checked (or skipped).
    pub(super) closing_checked: bool,
    /// Reason flagged by closing black/white vs first white/black, if any.
    pub(super) closing_check: Option<RepeatReason>,
    /// Suspect pairs handed to the next stage.
    pub(super) suspect_pairs: Vec<SuspectPair>,
    /// Timestamped white/black baselines recorded during this projector scan.
    pub(super) baselines: Vec<BaselineSnapshot>,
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
        self.retake_black = None;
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

    /// True when closing black and white should be photographed after the last stripe pair.
    pub(super) fn should_close_wb(&self) -> bool {
        !self.disabled && !self.closing_checked && self.first_baseline.is_some()
    }

    /// Begins photographing closing black, then closing white.
    pub(super) fn begin_closing_wb(&mut self) {
        self.closing_wb = Some(0);
        self.closing_black = None;
    }

    /// Current pattern to project while capturing closing black/white, if active.
    pub(super) fn closing_pattern(&self) -> Option<PatternFrame> {
        match self.closing_wb {
            Some(0) => Some(PatternFrame::Black),
            Some(1) => Some(PatternFrame::White),
            _ => None,
        }
    }

    /// Checks one completed stripe pair and returns what the session should do next.
    #[allow(clippy::too_many_lines)]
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
        let (g_w, g_b, g_p, g_q, fallback) = pair_gains(&base, &p_thumb, &q_thumb, input.balanced);
        let stats = residual_stats(&base, &p_thumb, &q_thumb, (g_w, g_b, g_p, g_q));
        let collapsed = sync::collapsed(input.contrast, input.coarser);
        let curr_sig = signed_diff(&p_thumb, &q_thumb, &base, (g_w, g_b, g_p, g_q));

        let alarm =
            collapsed || (stats.lit_count >= MIN_LIT_PIXELS && stats.alarm_fraction >= ALARM_AREA);
        if !alarm {
            self.record_clean(
                &p_thumb,
                &q_thumb,
                input.balanced,
                (g_w, g_b, fallback),
                &stats,
                curr_sig,
            );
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
                self.retake_black = None;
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
            "{}: {:?} bit {} still suspect after {} ({})",
            input.id,
            input.axis,
            input.bit,
            lumap_core::words::count(usize::from(self.current_pair_repeats), "repeat"),
            reason.words()
        );
        self.mark_suspect(input, reason, &stats);
        self.prev_sig = Some(curr_sig);
        Outcome::Accept
    }

    /// Records a frozen-stream trouble line into `scan.stats.troubles` when closing check or
    /// suspect pairs reported a late/frozen camera stream.
    pub(super) fn attach_frozen_trouble(&self, scan: &mut crate::scan::ScanData) {
        let froze = self.closing_check == Some(RepeatReason::Late)
            || self
                .suspect_pairs
                .iter()
                .any(|p| p.reason == RepeatReason::Late);
        if froze {
            super::story::record_frozen_trouble(scan);
        }
    }

    /// Compares closing white and black against the first white and black in the same way.
    pub(super) fn check_closing(
        &mut self,
        id: &str,
        white: &Gray,
        black: &Gray,
    ) -> Option<RepeatReason> {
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
        } else if stats.smooth_same_sign && stats.alarm_fraction >= DAYLIGHT_INSTANT_AREA {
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
        let measured =
            shift::estimate(&s0_full, &pair_full, SHIFT_REACH).filter(shift::Shift::sure);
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
        if self.pairs_checked >= MIN_PAIRS_FOR_DISABLE && self.pairs_failed * 3 > self.pairs_checked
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

#[cfg(test)]
#[path = "verify_tests.rs"]
mod tests;
