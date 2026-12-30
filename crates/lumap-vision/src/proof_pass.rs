//! Pure-Rust proof-pass decision, keep-or-undo verification, and plain-English summary logic.
//!
//! After a room scan fits surfaces, the proof pass measures each side on the wall, tries a
//! corner update, keeps updates whose actual gain exceeds a quarter of the predicted gain, and
//! undoes anything that fails to help or regresses. Surfaces are never left worse than they began
//! by more than [`MAX_REGRESS_PX`]. All user-facing copy avoids jargon and em dashes.

/// Maximum refinement rounds run during a single automatic proof pass.
pub const MAX_ROUNDS: usize = 3;
/// Minimum ratio of actual gain to predicted gain required to keep a surface update.
pub const GAIN_KEEP_RATIO: f64 = 0.25;
/// Stop refining when the largest predicted gain falls below this (camera pixels).
pub const MIN_PREDICTED_GAIN_PX: f64 = 0.2;
/// Default alignment error goal for a readable side (camera pixels).
pub const GOAL_ERROR_PX: f64 = 1.0;
/// Maximum allowed regression before an update is unconditionally undone (camera pixels).
pub const MAX_REGRESS_PX: f64 = 0.2;
/// Number of rejected updates before leaving a surface alone and marking it to check.
pub const MAX_REJECTED_ATTEMPTS: u8 = 2;
/// Maximum whole-picture pattern changes allowed per second during the proof pass.
pub const MAX_PATTERN_CHANGES_PER_SEC: f64 = 3.0;

/// Plain-English undo step name.
pub const UNDO_LABEL: &str = "Check the edges";
/// Skip button label shown while the proof pass runs.
pub const SKIP_BUTTON: &str = "Skip the check";
/// Retry button label shown when the camera stops mid-check.
pub const RETRY_BUTTON: &str = "Try the check again";
/// Summary shown when the user skips the automatic proof pass.
pub const SKIPPED_MSG: &str = "Edges not checked. You can check them later with Re-align.";
/// Summary shown when the camera stops delivering frames mid-check.
pub const CAMERA_STOPPED_MSG: &str =
    "The camera stopped. The scan is kept; the edges were not checked.";
/// Summary shown when a show starts, blackout triggers, or Escape cancels the check.
pub const STOPPED_MSG: &str = "Edges check stopped. The scan's own outlines were kept.";

/// Overall status of a surface or complete proof pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProofStatus {
    /// Outlines sit cleanly on their measured edges.
    Pass,
    /// Usable, or stopped/skipped, with something worth noting.
    Warn,
    /// Repeated updates failed to improve alignment; user check recommended.
    Fail,
}

impl ProofStatus {
    /// Plain-English status word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pass => "Pass",
            Self::Warn => "Check",
            Self::Fail => "Needs check",
        }
    }

    /// Distinct non-colour shape cue so status never relies on colour alone.
    #[must_use]
    pub const fn shape_hint(self) -> &'static str {
        match self {
            Self::Pass => "solid outline",
            Self::Warn => "dashed outline",
            Self::Fail => "cross mark",
        }
    }
}

/// Keep-or-undo decision for one surface round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoundDecision {
    /// Keep the updated corners.
    Keep,
    /// Revert to the starting corners and halve the step for one retry.
    UndoAndHalve,
    /// Revert to the starting corners, stop retrying, and mark the surface to check.
    LeaveAndMark,
}

/// Inputs describing one surface before and after a candidate proof-pass update.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceProofInput {
    /// Surface identifier.
    pub id: String,
    /// Human-readable surface name (for example, `"Shelf"`).
    pub name: String,
    /// Corners before this round (projector pixels).
    pub start_corners: [[f64; 2]; 4],
    /// Candidate updated corners (projector pixels).
    pub candidate_corners: [[f64; 2]; 4],
    /// Measured alignment error before applying the update (camera pixels).
    pub before_error_px: f64,
    /// Measured alignment error after applying the update (camera pixels).
    pub after_error_px: f64,
    /// Predicted improvement reported by the solver (camera pixels).
    pub predicted_gain_px: f64,
    /// Stated uncertainty of the measured side (camera pixels), when known.
    pub side_error_px: Option<f64>,
    /// How many times this surface has already been undone.
    pub rejected_before: u8,
    /// Optional plain-English reason for a warning or failure (for example, `"moved"`).
    pub issue: Option<String>,
}

/// Verified outcome for one surface after applying the keep-or-undo rule.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceProofOutcome {
    /// Surface identifier.
    pub id: String,
    /// Human-readable surface name.
    pub name: String,
    /// Corners kept after verification (never worse than `start_corners` by `> MAX_REGRESS_PX`).
    pub final_corners: [[f64; 2]; 4],
    /// Decision taken for this round.
    pub decision: RoundDecision,
    /// Status badge matching the verified result.
    pub status: ProofStatus,
    /// Step multiplier for the next round (`1.0`, `0.5`, or `0.0` when stopped).
    pub step_scale: f64,
    /// Updated rejection count.
    pub rejected_count: u8,
    /// Error of `final_corners` (camera pixels).
    pub final_error_px: f64,
    /// Plain-English note when this surface should be checked by the user.
    pub note: Option<String>,
}

/// Interruption flags that must stop the proof pass immediately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The flags describe independent conditions."
)]
pub struct StopSignal {
    /// A live show began.
    pub show_started: bool,
    /// Blackout was pressed.
    pub blackout: bool,
    /// Escape was pressed.
    pub escaped: bool,
    /// User pressed **Skip the check**.
    pub skipped: bool,
    /// Camera stopped delivering pictures mid-check.
    pub camera_stopped: bool,
}

impl StopSignal {
    /// True when any interruption requires halting immediately.
    #[must_use]
    pub const fn should_stop(self) -> bool {
        self.show_started || self.blackout || self.escaped || self.skipped || self.camera_stopped
    }

    /// Plain-English recovery sentence for the active stop signal, if any.
    #[must_use]
    pub const fn interrupt_message(self) -> Option<&'static str> {
        if self.skipped {
            Some(SKIPPED_MSG)
        } else if self.camera_stopped {
            Some(CAMERA_STOPPED_MSG)
        } else if self.show_started || self.blackout || self.escaped {
            Some(STOPPED_MSG)
        } else {
            None
        }
    }
}

/// Final summary of a proof pass ready to display on the scan finish card.
#[derive(Debug, Clone, PartialEq)]
pub struct ProofPassSummary {
    /// Overall pass, warn, or fail status.
    pub status: ProofStatus,
    /// Plain-English one-line verdict naming any surfaces to check.
    pub headline: String,
    /// Number of outlines that sit cleanly on their edges.
    pub kept: usize,
    /// Flagged `(surface_name, reason)` pairs rendered as clickable buttons.
    pub flagged: Vec<(String, String)>,
    /// Per-surface verified outcomes.
    pub outcomes: Vec<SurfaceProofOutcome>,
    /// True when stopped early before finishing all planned rounds.
    pub stopped_early: bool,
    /// Plain progress line corresponding to the last round.
    pub progress_label: String,
}

/// Formats the plain-English progress line shown during the proof pass.
#[must_use]
pub fn progress_line(round: usize, total_rounds: usize) -> String {
    let total = total_rounds.max(1);
    let current = round.clamp(1, total);
    format!("Checking the edges on the wall ({current} of {total})")
}

/// Applies the keep-or-undo rule to one surface's candidate proof-pass update.
#[must_use]
pub fn decide_surface_round(input: &SurfaceProofInput) -> SurfaceProofOutcome {
    let before = if input.before_error_px.is_finite() {
        input.before_error_px.max(0.0)
    } else {
        0.0
    };
    let predicted = if input.predicted_gain_px.is_finite() {
        input.predicted_gain_px.max(0.0)
    } else {
        0.0
    };
    let after_valid = input.after_error_px.is_finite() && input.after_error_px >= 0.0;
    let regressed = !after_valid || input.after_error_px > before + MAX_REGRESS_PX;
    let actual_gain = if after_valid {
        before - input.after_error_px
    } else {
        f64::NEG_INFINITY
    };
    let gain_ok = !regressed && actual_gain > GAIN_KEEP_RATIO * predicted;
    let goal = input
        .side_error_px
        .filter(|e| e.is_finite() && *e > 0.0)
        .map_or(GOAL_ERROR_PX, |e| GOAL_ERROR_PX.max(2.0 * e));

    if gain_ok {
        let final_error = input.after_error_px;
        let status = if final_error <= goal {
            ProofStatus::Pass
        } else {
            ProofStatus::Warn
        };
        let note = (status != ProofStatus::Pass).then(|| {
            input
                .issue
                .clone()
                .unwrap_or_else(|| "still slightly off".to_string())
        });
        return SurfaceProofOutcome {
            id: input.id.clone(),
            name: input.name.clone(),
            final_corners: input.candidate_corners,
            decision: RoundDecision::Keep,
            status,
            step_scale: 1.0,
            rejected_count: 0,
            final_error_px: final_error,
            note,
        };
    }

    let rejected_count = input.rejected_before.saturating_add(1);
    let (decision, status, step_scale, note) = if rejected_count >= MAX_REJECTED_ATTEMPTS {
        let reason = input
            .issue
            .clone()
            .unwrap_or_else(|| "could not confirm edge".to_string());
        (
            RoundDecision::LeaveAndMark,
            ProofStatus::Fail,
            0.0,
            Some(reason),
        )
    } else {
        (RoundDecision::UndoAndHalve, ProofStatus::Warn, 0.5, None)
    };
    SurfaceProofOutcome {
        id: input.id.clone(),
        name: input.name.clone(),
        final_corners: input.start_corners,
        decision,
        status,
        step_scale,
        rejected_count,
        final_error_px: before,
        note,
    }
}

/// Returns `true` when the proof-pass loop should stop after `round`.
#[must_use]
pub fn should_stop_loop(
    round: usize,
    max_predicted_gain_px: f64,
    all_within_goal: bool,
    stop: &StopSignal,
) -> bool {
    stop.should_stop()
        || all_within_goal
        || round >= MAX_ROUNDS
        || (!max_predicted_gain_px.is_finite() || max_predicted_gain_px < MIN_PREDICTED_GAIN_PX)
}

/// Builds the final plain-English summary for the scan results card.
#[must_use]
pub fn summarize_proof_pass(
    outcomes: Vec<SurfaceProofOutcome>,
    round: usize,
    total_rounds: usize,
    stop: &StopSignal,
) -> ProofPassSummary {
    let progress_label = progress_line(round, total_rounds);
    if let Some(msg) = stop.interrupt_message() {
        return ProofPassSummary {
            status: ProofStatus::Warn,
            headline: msg.to_string(),
            kept: outcomes
                .iter()
                .filter(|o| o.status == ProofStatus::Pass)
                .count(),
            flagged: Vec::new(),
            outcomes,
            stopped_early: true,
            progress_label,
        };
    }

    let total = outcomes.len();
    let kept = outcomes
        .iter()
        .filter(|o| o.status == ProofStatus::Pass)
        .count();
    let flagged: Vec<(String, String)> = outcomes
        .iter()
        .filter(|o| o.status != ProofStatus::Pass)
        .filter_map(|o| o.note.as_ref().map(|note| (o.name.clone(), note.clone())))
        .collect();

    let (status, headline) = if total == 0 {
        (ProofStatus::Warn, "No outlines to check.".to_string())
    } else if flagged.is_empty() && kept == total {
        (
            ProofStatus::Pass,
            format!("All {total} outlines sit on their edges."),
        )
    } else {
        let names = flagged
            .iter()
            .map(|(n, r)| format!("{n} ({r})"))
            .collect::<Vec<_>>()
            .join(", ");
        let st = if kept == 0 {
            ProofStatus::Fail
        } else {
            ProofStatus::Warn
        };
        let line = if names.is_empty() {
            format!("{kept} of {total} outlines sit on their edges.")
        } else {
            format!("{kept} of {total} outlines sit on their edges. Check: {names}.")
        };
        (st, line)
    };

    ProofPassSummary {
        status,
        headline,
        kept,
        flagged,
        outcomes,
        stopped_early: false,
        progress_label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(
        name: &str,
        before: f64,
        after: f64,
        predicted: f64,
        rejected_before: u8,
        issue: Option<&str>,
    ) -> SurfaceProofInput {
        SurfaceProofInput {
            id: name.to_ascii_lowercase(),
            name: name.to_string(),
            start_corners: [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            candidate_corners: [[1.0, 0.0], [11.0, 0.0], [11.0, 10.0], [1.0, 10.0]],
            before_error_px: before,
            after_error_px: after,
            predicted_gain_px: predicted,
            side_error_px: Some(0.4),
            rejected_before,
            issue: issue.map(str::to_string),
        }
    }

    #[test]
    fn keeps_surface_when_actual_gain_exceeds_quarter_of_predicted() {
        let input = sample_input("Wall", 2.0, 0.8, 2.0, 0, None);
        let out = decide_surface_round(&input);
        assert_eq!(out.decision, RoundDecision::Keep);
        assert_eq!(out.status, ProofStatus::Pass);
        assert_eq!(out.final_corners, input.candidate_corners);
        assert!((out.final_error_px - 0.8).abs() < 1e-12);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn undoes_and_halves_then_leaves_and_marks_on_second_reject() {
        let first_in = sample_input("Shelf", 2.5, 2.3, 2.0, 0, Some("right side too dark"));
        let first = decide_surface_round(&first_in);
        assert_eq!(first.decision, RoundDecision::UndoAndHalve);
        assert_eq!(first.final_corners, first_in.start_corners);
        assert!((first.step_scale - 0.5).abs() < 1e-12);
        assert_eq!(first.rejected_count, 1);

        let second_in = sample_input("Shelf", 2.5, 2.4, 1.0, 1, Some("right side too dark"));
        let second = decide_surface_round(&second_in);
        assert_eq!(second.decision, RoundDecision::LeaveAndMark);
        assert_eq!(second.status, ProofStatus::Fail);
        assert_eq!(second.final_corners, second_in.start_corners);
        assert_eq!(second.step_scale, 0.0);
        assert_eq!(second.note.as_deref(), Some("right side too dark"));
    }

    #[test]
    fn never_keeps_a_regressed_surface_over_two_tenths_px() {
        let regressed = sample_input("Lamp", 1.2, 1.6, 0.5, 0, Some("moved"));
        let out = decide_surface_round(&regressed);
        assert_eq!(out.decision, RoundDecision::UndoAndHalve);
        assert_eq!(out.final_corners, regressed.start_corners);
        assert!((out.final_error_px - 1.2).abs() < 1e-12);

        let nan_case = sample_input("Lamp", 1.2, f64::NAN, 0.5, 1, Some("moved"));
        let out_nan = decide_surface_round(&nan_case);
        assert_eq!(out_nan.decision, RoundDecision::LeaveAndMark);
        assert_eq!(out_nan.final_corners, nan_case.start_corners);
    }

    #[test]
    fn summary_formats_exact_plain_english_without_jargon_or_em_dashes() {
        let a = decide_surface_round(&sample_input("Wall", 2.0, 0.5, 1.5, 0, None));
        let all_ok = summarize_proof_pass(vec![a.clone()], 2, 2, &StopSignal::default());
        assert_eq!(all_ok.status, ProofStatus::Pass);
        assert_eq!(all_ok.headline, "All 1 outlines sit on their edges.");
        assert_eq!(
            all_ok.progress_label,
            "Checking the edges on the wall (2 of 2)"
        );

        let b = decide_surface_round(&sample_input(
            "Shelf",
            2.5,
            2.6,
            1.0,
            1,
            Some("right side too dark"),
        ));
        let mixed = summarize_proof_pass(vec![a, b], 2, 2, &StopSignal::default());
        assert_eq!(mixed.status, ProofStatus::Warn);
        assert_eq!(
            mixed.headline,
            "1 of 2 outlines sit on their edges. Check: Shelf (right side too dark)."
        );
        let lower = mixed.headline.to_ascii_lowercase();
        for banned in ["solve", "residual", "gauss-newton"] {
            assert!(!lower.contains(banned), "jargon {banned} in {lower}");
        }
        assert!(!mixed.headline.contains('\u{2014}'));
    }

    #[test]
    fn stop_signals_halt_immediately_with_plain_recovery_copy() {
        let skip = StopSignal {
            skipped: true,
            ..StopSignal::default()
        };
        assert!(should_stop_loop(1, 5.0, false, &skip));
        assert_eq!(
            summarize_proof_pass(Vec::new(), 1, 2, &skip).headline,
            SKIPPED_MSG
        );

        let cam = StopSignal {
            camera_stopped: true,
            ..StopSignal::default()
        };
        assert_eq!(
            summarize_proof_pass(Vec::new(), 1, 2, &cam).headline,
            CAMERA_STOPPED_MSG
        );

        let show = StopSignal {
            show_started: true,
            ..StopSignal::default()
        };
        assert_eq!(
            summarize_proof_pass(Vec::new(), 1, 2, &show).headline,
            STOPPED_MSG
        );
    }
}
