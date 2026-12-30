//! Transient hiding and exact restoration of ambient pieces while a bumped-projector alert
//! waits for a choice (`bumped-leave-it-gives-the-pieces-back`).
//!
//! Guarantees every invariant required by the todo without mutating saved `Piece::visible`:
//! - Only pieces that were **visible** before the bump are added to the transient hide set;
//!   manually hidden pieces stay hidden after **all three** choices (`LeaveIt`, `PutItBack`,
//!   `ApplyRedesign`).
//! - Answering **Leave it where it is** restores exactly the pieces the alert hid, without
//!   moving any surface or adding an Undo entry.
//! - Answering while Blackout is active never lights anything.
//! - Pieces return softly over [`RESTORE_FADE_SECS`], never in a flash.
//! - Closing lumap or opening another show discards the transient hide set cleanly so no saved
//!   show file is ever left with pieces hidden.

use std::collections::BTreeSet;

/// Default soft fade-in duration (seconds) when transiently hidden pieces return.
pub const RESTORE_FADE_SECS: f64 = 1.5;

/// Button label kept verbatim for dismissing the alert without moving surfaces.
pub const LEAVE_IT_LABEL: &str = "Leave it where it is";

/// Plain-English status line shown while the alert is waiting for an answer.
#[must_use]
pub fn waiting_bar_line(projector: &str) -> String {
    let name = projector.trim();
    if name.is_empty() {
        "The pieces on this projector are hidden until you choose.".to_owned()
    } else {
        format!("The pieces on {name} are hidden until you choose.")
    }
}

/// Which answer the person chose on a bumped-projector alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BumpChoice {
    /// Dismiss the alert, keep surfaces where they are, and show the paused pieces again.
    LeaveIt,
    /// Shift surfaces back onto the wall and show the paused pieces again.
    PutItBack,
    /// Apply proposed redesign warps and show the paused pieces again.
    ApplyRedesign,
}

impl BumpChoice {
    /// True when this choice should move surfaces (`false` for [`Self::LeaveIt`]).
    #[must_use]
    pub const fn moves_surfaces(self) -> bool {
        matches!(self, Self::PutItBack | Self::ApplyRedesign)
    }

    /// True when this choice creates an Undo entry (`false` for [`Self::LeaveIt`]).
    #[must_use]
    pub const fn records_undo(self) -> bool {
        matches!(self, Self::PutItBack | Self::ApplyRedesign)
    }
}

/// Minimal snapshot of one piece's saved visibility used when opening a bump alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceVisibilitySnapshot {
    /// Piece identifier.
    pub id: String,
    /// Projector/output id this piece lives on.
    pub projector: String,
    /// Saved `piece.visible` flag set by the user before the bump.
    pub saved_visible: bool,
}

/// Effective render state returned by [`BumpHideState::render_state`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceRenderState {
    /// Whether the piece should be drawn at all this frame.
    pub draw: bool,
    /// Soft brightness multiplier (`0.0..=1.0`, always `0.0` under Blackout or while hidden).
    pub gain: f64,
}

/// Non-persistent runtime state hiding affected pieces only while a bump alert stands.
#[derive(Debug, Clone, PartialEq)]
pub struct BumpHideState {
    projector: Option<String>,
    hidden_ids: BTreeSet<String>,
    fading_ids: BTreeSet<String>,
    fade_gain: f64,
    fade_secs: f64,
    last_choice: Option<BumpChoice>,
}

impl Default for BumpHideState {
    fn default() -> Self {
        Self::new()
    }
}

impl BumpHideState {
    /// Creates an empty state with no active bump alert.
    #[must_use]
    pub fn new() -> Self {
        Self {
            projector: None,
            hidden_ids: BTreeSet::new(),
            fading_ids: BTreeSet::new(),
            fade_gain: 1.0,
            fade_secs: RESTORE_FADE_SECS,
            last_choice: None,
        }
    }

    /// Sets the soft return fade duration in seconds (always `>= 0.1`).
    #[must_use]
    pub fn with_fade_secs(mut self, fade_secs: f64) -> Self {
        self.fade_secs = if fade_secs.is_finite() && fade_secs >= 0.1 {
            fade_secs
        } else {
            RESTORE_FADE_SECS
        };
        self
    }

    /// True while a bump alert is holding pieces hidden.
    #[must_use]
    pub const fn is_waiting(&self) -> bool {
        self.projector.is_some()
    }

    /// Active projector id while waiting for a choice, if any.
    #[must_use]
    pub fn waiting_projector(&self) -> Option<&str> {
        self.projector.as_deref()
    }

    /// Status-bar message while waiting for a choice, or `None` when idle.
    #[must_use]
    pub fn status_line(&self) -> Option<String> {
        self.projector.as_deref().map(waiting_bar_line)
    }

    /// Last choice applied, if any.
    #[must_use]
    pub const fn last_choice(&self) -> Option<BumpChoice> {
        self.last_choice
    }

    /// Piece ids currently held hidden by the active alert (never includes manually hidden ones).
    #[must_use]
    pub fn hidden_ids(&self) -> &BTreeSet<String> {
        &self.hidden_ids
    }

    /// Opens a transient hide for `projector`, recording **only** pieces whose `saved_visible`
    /// flag is `true`.
    ///
    /// Never modifies any saved project state.
    pub fn begin_alert(&mut self, projector: &str, pieces: &[PieceVisibilitySnapshot]) {
        self.projector = Some(projector.to_owned());
        self.hidden_ids.clear();
        self.fading_ids.clear();
        self.fade_gain = 0.0;
        self.last_choice = None;
        for pc in pieces {
            if pc.projector == projector && pc.saved_visible {
                self.hidden_ids.insert(pc.id.clone());
            }
        }
    }

    /// Answers the active alert with `choice` and begins softly restoring the paused pieces.
    ///
    /// Returns the piece ids that were released back to their saved visibility (empty if no alert
    /// was active).
    pub fn answer(&mut self, choice: BumpChoice) -> BTreeSet<String> {
        let released = std::mem::take(&mut self.hidden_ids);
        self.projector = None;
        self.last_choice = Some(choice);
        self.fading_ids.clone_from(&released);
        self.fade_gain = 0.0;
        released
    }

    /// Advances the soft fade-in envelope for recently released pieces.
    ///
    /// Under Blackout, `fade_gain` stays at `0.0` so nothing lights prematurely.
    pub fn step_fade(&mut self, dt_secs: f64, blackout: bool) {
        if self.fading_ids.is_empty() {
            return;
        }
        if blackout {
            self.fade_gain = 0.0;
            return;
        }
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(10.0)
        } else {
            0.0
        };
        self.fade_gain = (self.fade_gain + dt / self.fade_secs).clamp(0.0, 1.0);
        if self.fade_gain >= 1.0 {
            self.fading_ids.clear();
        }
    }

    /// Clears transient alert state when closing lumap or opening another show.
    pub fn reset_for_show_change(&mut self) {
        self.projector = None;
        self.hidden_ids.clear();
        self.fading_ids.clear();
        self.fade_gain = 1.0;
        self.last_choice = None;
    }

    /// Evaluates whether a piece should draw this frame and at what soft brightness gain.
    ///
    /// - A piece with `saved_visible == false` (manually hidden) **always** stays hidden.
    /// - Under `blackout == true`, **nothing** draws.
    /// - While hidden by an active alert, the piece does not draw.
    /// - Right after an answer, released pieces fade softly from `0.0` to `1.0`.
    #[must_use]
    pub fn render_state(
        &self,
        piece_id: &str,
        saved_visible: bool,
        blackout: bool,
    ) -> PieceRenderState {
        if !saved_visible || blackout {
            return PieceRenderState {
                draw: false,
                gain: 0.0,
            };
        }
        if self.hidden_ids.contains(piece_id) {
            return PieceRenderState {
                draw: false,
                gain: 0.0,
            };
        }
        if self.fading_ids.contains(piece_id) {
            return PieceRenderState {
                draw: self.fade_gain > 0.0,
                gain: self.fade_gain,
            };
        }
        PieceRenderState {
            draw: true,
            gain: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_pieces() -> Vec<PieceVisibilitySnapshot> {
        vec![
            PieceVisibilitySnapshot {
                id: "shown-piece".to_owned(),
                projector: "proj-1".to_owned(),
                saved_visible: true,
            },
            PieceVisibilitySnapshot {
                id: "manual-hidden".to_owned(),
                projector: "proj-1".to_owned(),
                saved_visible: false,
            },
            PieceVisibilitySnapshot {
                id: "other-proj".to_owned(),
                projector: "proj-2".to_owned(),
                saved_visible: true,
            },
        ]
    }

    #[test]
    fn all_three_choices_restore_only_alert_hidden_pieces_and_keep_manual_hidden() {
        for choice in [
            BumpChoice::LeaveIt,
            BumpChoice::PutItBack,
            BumpChoice::ApplyRedesign,
        ] {
            let mut state = BumpHideState::new().with_fade_secs(1.0);
            state.begin_alert("proj-1", &two_pieces());
            assert_eq!(
                state.status_line().as_deref(),
                Some("The pieces on proj-1 are hidden until you choose.")
            );
            // Shown piece on proj-1 is paused; other projector is untouched; manual hidden stays off.
            assert!(!state.render_state("shown-piece", true, false).draw);
            assert!(!state.render_state("manual-hidden", false, false).draw);
            assert!(state.render_state("other-proj", true, false).draw);

            let released = state.answer(choice);
            assert_eq!(released.len(), 1);
            assert!(released.contains("shown-piece"));
            assert_eq!(state.status_line(), None);
            assert_eq!(choice.moves_surfaces(), choice != BumpChoice::LeaveIt);
            assert_eq!(choice.records_undo(), choice != BumpChoice::LeaveIt);

            // Soft fade brings released piece back gradually, never a jump.
            state.step_fade(0.5, false);
            let mid = state.render_state("shown-piece", true, false);
            assert!(mid.draw && mid.gain > 0.0 && mid.gain < 1.0);
            assert!(!state.render_state("manual-hidden", false, false).draw);

            state.step_fade(0.6, false);
            assert_eq!(
                state.render_state("shown-piece", true, false),
                PieceRenderState {
                    draw: true,
                    gain: 1.0
                }
            );
            assert!(!state.render_state("manual-hidden", false, false).draw);
        }
    }

    #[test]
    fn blackout_keeps_released_pieces_dark_until_lifted() {
        let mut state = BumpHideState::new().with_fade_secs(1.0);
        state.begin_alert("proj-1", &two_pieces());
        let _ = state.answer(BumpChoice::LeaveIt);
        state.step_fade(2.0, true);
        assert_eq!(
            state.render_state("shown-piece", true, true),
            PieceRenderState {
                draw: false,
                gain: 0.0
            }
        );
        assert_eq!(
            state.render_state("shown-piece", true, false),
            PieceRenderState {
                draw: false,
                gain: 0.0
            }
        );
        // Once Blackout lifts, fade begins softly from 0.
        state.step_fade(0.5, false);
        let soft = state.render_state("shown-piece", true, false);
        assert!(soft.draw && (soft.gain - 0.5).abs() < 1e-9);
    }

    #[test]
    fn reset_for_show_change_drops_transient_hides_without_touching_saved_flags() {
        let mut state = BumpHideState::new();
        let pieces = two_pieces();
        state.begin_alert("proj-1", &pieces);
        assert!(state.is_waiting());
        state.reset_for_show_change();
        assert!(!state.is_waiting());
        assert!(state.hidden_ids().is_empty());
        assert!(state.render_state("shown-piece", true, false).draw);
        assert!(!state.render_state("manual-hidden", false, false).draw);
    }
}
