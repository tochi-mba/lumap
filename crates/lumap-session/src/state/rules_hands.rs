//! Enforces hand-sign safety rules for automations (`RuleTrigger::HandGesture`):
//! - A hand sign never starts a recording (D2).
//! - A hand sign never blacks the wall out unless `camera.hand_signs_may_blackout` is ticked.
//! - A hand sign never turns `/camera/hands` back on.
//!
//! Kept in its own file so `rules.rs` stays under the 1000-line workspace limit.

use super::Editor;
use lumap_core::camlearn::{is_blackout, is_camera_hands, starts_a_recording};
use lumap_core::rules::{FiredRule, RuleAction, RuleEvent};

/// Status sentence shown once when a saved hand-sign tie or automation tries to start recording.
pub const HAND_RECORD_REFUSED: &str =
    "Hand signs no longer start a recording. Use R or the Recording card.";

impl Editor {
    /// Warns once on the status line that hand signs no longer start recordings.
    pub fn warn_hand_sign_record_once(&mut self) {
        if !self.hands.record_warned {
            self.hands.record_warned = true;
            self.status = HAND_RECORD_REFUSED.into();
        }
    }

    /// Returns a copy of `fired` with actions forbidden for hand gestures removed (recording,
    /// blackout without opt-in, and turning `/camera/hands` on). Leaves non-gesture events
    /// unchanged.
    pub(super) fn filter_hand_rule_actions(
        &mut self,
        event: &RuleEvent,
        fired: &FiredRule,
    ) -> FiredRule {
        if !matches!(event, RuleEvent::HandGesture { .. }) {
            return fired.clone();
        }
        let allow_blackout = self.project.camera.hand_signs_may_blackout;
        let mut out = fired.clone();
        let mut warned_record = false;
        out.actions.retain(|action| match action {
            RuleAction::Blackout { .. } => allow_blackout,
            RuleAction::Param { address, value } => {
                if starts_a_recording(address) {
                    warned_record = true;
                    return false;
                }
                if is_blackout(address) && !allow_blackout {
                    return false;
                }
                if is_camera_hands(address) && value.as_bool() == Some(true) {
                    return false;
                }
                true
            }
            _ => true,
        });
        if warned_record {
            self.warn_hand_sign_record_once();
        }
        out
    }
}
