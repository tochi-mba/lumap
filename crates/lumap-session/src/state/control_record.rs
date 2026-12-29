//! Single session gate deciding who may start, stop, or toggle a recording.
//!
//! Routes every recording request through [`lumap_core::recording_consent`] so local people,
//! plugged-in MIDI/game controllers, the owner's Full phone link, and loopback OSC are allowed,
//! while network OSC, camera movement, hand signs, rules, Assistant, MCP, Companion, Lab, and
//! scoped phone links are refused with a plain-English sentence.

use super::Editor;
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::recording_consent::{
    external_action_notice, is_recording_address, RecordingAction, RecordingAsker,
    RecordingDecision,
};

impl Editor {
    /// Applies a control patch on behalf of a specific [`RecordingAsker`].
    ///
    /// Identical to [`Self::handle_control`] for non-recording addresses, and enforces the single
    /// recording consent gate for `/record/...`.
    pub fn handle_control_as(
        &mut self,
        patch: &ParamPatch,
        asker: RecordingAsker,
        now: f64,
    ) -> bool {
        let addr = patch.address.to_string();
        if is_recording_address(&addr) {
            let segs: Vec<&str> = patch
                .address
                .segments()
                .iter()
                .map(String::as_str)
                .collect();
            let [_, verb] = segs.as_slice() else {
                return false;
            };
            return self.record_control_as(verb, &patch.value, asker, now);
        }
        self.handle_control(patch, now)
    }

    /// Single gate deciding whether `asker` may start, stop, or toggle a recording right now.
    ///
    /// Queues `self.record_ask` / `self.record_asker` when allowed. On refusal or live-show
    /// second-press hold, writes the plain-English line to `self.status` (once for legacy
    /// movement-to-record ties) and returns `Err(message)`.
    pub fn ask_recording_as(
        &mut self,
        asker: RecordingAsker,
        action: RecordingAction,
        now: f64,
    ) -> Result<(), &'static str> {
        let decision =
            self.record_stop_guard
                .check(asker, action, self.recording, self.show_mode, now);
        match decision {
            RecordingDecision::Allowed => {
                let ask = match action {
                    RecordingAction::Start => crate::record::Ask::Start,
                    RecordingAction::Stop => crate::record::Ask::Stop,
                    RecordingAction::Toggle => crate::record::Ask::Toggle,
                };
                self.record_ask = Some(ask);
                self.record_asker = Some(asker);
                let resolved = match action {
                    RecordingAction::Toggle if self.recording => RecordingAction::Stop,
                    RecordingAction::Toggle => RecordingAction::Start,
                    other => other,
                };
                if let Some(notice) = external_action_notice(asker, resolved) {
                    self.status = notice.to_string();
                }
                Ok(())
            }
            RecordingDecision::NeedsSecondPress { message } => {
                self.status = message.to_string();
                Err(message)
            }
            RecordingDecision::Refused { message } => {
                let shown = if matches!(asker, RecordingAsker::CameraMovement) {
                    self.legacy_movement_record_notice.take_once()
                } else {
                    Some(message)
                };
                if let Some(line) = shown {
                    self.status = line.to_string();
                }
                Err(message)
            }
        }
    }

    /// Handles `/record/start`, `/record/stop`, `/record/toggle`, and `/record/active` through
    /// the single recording gate. Buttons that send `0`/`false` on release are ignored for
    /// `start`, `stop`, and `toggle` (and still checked against permission so unauthorized
    /// callers never receive silent success).
    pub(super) fn record_control_as(
        &mut self,
        verb: &str,
        value: &ParamValue,
        asker: RecordingAsker,
        now: f64,
    ) -> bool {
        if !asker.is_allowed() {
            let err = self
                .ask_recording_as(asker, RecordingAction::Toggle, now)
                .err()
                .unwrap_or("Recording is not allowed from this source.");
            self.bus.osc_waiting.last_refusal = Some((format!("/record/{verb}"), err.to_string()));
            return false;
        }
        let on = value.as_bool().unwrap_or(true);
        let action = match verb {
            "active" => Some(if on {
                RecordingAction::Start
            } else {
                RecordingAction::Stop
            }),
            "start" if on => Some(RecordingAction::Start),
            "stop" if on => Some(RecordingAction::Stop),
            "toggle" if on => Some(RecordingAction::Toggle),
            "start" | "stop" | "toggle" => None,
            _ => return false,
        };
        let Some(action) = action else {
            return true;
        };
        match self.ask_recording_as(asker, action, now) {
            Ok(()) => true,
            Err(message) => {
                self.bus.osc_waiting.last_refusal =
                    Some((format!("/record/{verb}"), message.to_string()));
                false
            }
        }
    }
}

#[cfg(test)]
#[path = "control_record_tests.rs"]
mod tests;
