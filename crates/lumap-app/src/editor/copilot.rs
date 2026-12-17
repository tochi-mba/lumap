//! The Co-Pilot's hands in the editor: each frame, run the tool steps its thread asks for
//! through the command bus (never while the person is mid-gesture, see `lab::guard`), log each
//! one in the Lab activity list, and point the presenter ring at what changed.

use super::lab::{guard, presenter};
use super::LumapApp;
use lumap_control::lab::Action;
use lumap_core::command::Command;
use lumap_core::params::ParamValue;
use std::time::Instant;

/// Who the Lab activity list says made a Co-Pilot step.
pub const COPILOT_WHO: &str = "Co-Pilot";

impl LumapApp {
    /// Services the Co-Pilot's pending tool steps and drains its events.
    pub(super) fn tick_copilot(&mut self, now: Instant, clock: f64) {
        let plugin = self.lab.plugin_handle();
        let busy = plugin
            .lock()
            .ok()
            .and_then(|shared| guard::person_busy_reason(self, &shared, now));
        let steps = self.live.assistant.service_tools(
            &mut self.editor,
            &self.settings.assistant,
            clock,
            busy,
        );
        for step in steps {
            let _ = self.panels.lab.record(
                COPILOT_WHO,
                step.summary.clone(),
                step.ok,
                step.error.clone(),
                now,
            );
            if let Some(action) = step
                .command
                .as_ref()
                .filter(|_| step.ok)
                .and_then(presenter_action)
            {
                presenter::present(self, &plugin, &action, now);
            }
        }
        self.live.assistant.tick();
        self.canvas
            .ghost
            .sync(self.live.assistant.pending_approval.as_ref());
        self.answer_companion(clock);
    }

    /// Hands what was typed to the companion to the Co-Pilot when it is the one to answer (see
    /// `state::companion_tell`), streams sentences as they arrive, and restores mood cleanly.
    fn answer_companion(&mut self, clock: f64) {
        self.editor.companion.tell.copilot_ready = self.settings.assistant.enabled;
        if !self.live.assistant.running && self.live.assistant.pending_approval.is_none() {
            if let Some(text) = self.editor.take_companion_message() {
                self.live.assistant.start_companion_run(
                    &self.editor,
                    &self.settings.assistant,
                    &text,
                );
            }
        }
        for (title, detail) in self.live.assistant.take_companion_steps() {
            let label = if detail.trim().is_empty() {
                title
            } else {
                detail
            };
            self.editor.companion.turn.set_step(clock, label);
        }
        if let Some((live_text, sentences)) = self.live.assistant.take_companion_stream() {
            for s in &sentences {
                self.editor.speak_companion_fragment(s);
            }
            self.editor
                .apply_companion_command(lumap_core::companion::CompanionCommand::Say {
                    text: live_text,
                    mood: None,
                    duration: Some(30.0),
                    speak: Some(false),
                });
        }
        if let Some(reply) = self.live.assistant.take_companion_reply_full() {
            let speak_now = if let Some(tail) = &reply.tts_tail {
                if tail == &reply.text {
                    None
                } else {
                    self.editor.speak_companion_fragment(tail);
                    Some(false)
                }
            } else {
                Some(false)
            };
            let mood = if reply.is_approval {
                Some(lumap_core::companion::CompanionMood::Alert)
            } else {
                None
            };
            self.editor
                .apply_companion_command(lumap_core::companion::CompanionCommand::Say {
                    text: reply.text,
                    mood,
                    duration: reply.is_approval.then_some(30.0),
                    speak: speak_now,
                });
        }
    }
}

/// The Lab action whose control the presenter ring should point at for `cmd`.
#[must_use]
pub fn presenter_action(cmd: &Command) -> Option<Action> {
    Some(match cmd.clone() {
        Command::SetParam { address, value } => Action::Param {
            address,
            value: match value {
                ParamValue::Bool(b) => serde_json::Value::Bool(b),
                ParamValue::Number(n) => serde_json::json!(n),
                ParamValue::Text(t) => serde_json::Value::String(t),
            },
        },
        Command::ApplyLook { look, surface } => Action::ApplyLook { look, surface },
        Command::RenameSurface { old, new } => Action::RenameSurface {
            surface: old,
            name: new,
        },
        Command::StoreCue { name, fade_seconds } => Action::StoreCue {
            name,
            fade: fade_seconds,
        },
        Command::GoCue { id } => Action::Go { cue: id },
        Command::StopShow => Action::StopShow,
        Command::Identify => Action::Identify,
        Command::SelectSurface { id } => Action::Select {
            what: "surface".into(),
            id: Some(id),
        },
        Command::AddSurface { output } => Action::AddSurface {
            projector: output,
            name: None,
            corners: None,
        },
        Command::OpenWindow { output } => Action::OpenWindow { projector: output },
        Command::CloseWindow { output } => Action::CloseWindow { projector: output },
        Command::GoLive => Action::GoLive,
        Command::LeaveLive => Action::LeaveLive,
        Command::Undo => Action::Undo,
        Command::Redo => Action::Redo,
        Command::Save => Action::Save { path: None },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_commands_map_to_presenter_actions() {
        let cmds = lumap_core::command::command_examples();
        let mapped = cmds.iter().filter_map(presenter_action).count();
        assert!(mapped >= 16, "{mapped}");
        assert!(matches!(
            presenter_action(&Command::SetParam {
                address: "/show/master".into(),
                value: ParamValue::Number(0.5),
            }),
            Some(Action::Param { address, .. }) if address == "/show/master"
        ));
        assert!(presenter_action(&Command::ToggleBlackout).is_none());
    }
}
