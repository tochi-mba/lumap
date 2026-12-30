//! The Co-Pilot's hands in the editor: each frame, run the tool steps its thread asks for
//! through the command bus (never while the person is mid-gesture, see `lab::guard`), log each
//! one in the Lab activity list, and point the presenter ring at what changed.

use super::lab::{guard, presenter};
use super::{Editor, LumapApp};
use lumap_control::lab::Action;
use lumap_core::command::Command;
use lumap_core::params::ParamValue;
use lumap_session::assistant::ServicedStep;
use std::time::Instant;

/// Who the Lab activity list says made a Co-Pilot step.
pub const COPILOT_WHO: &str = "Co-Pilot";

/// The part of a frame (for the freeze log) that hands the companion's answer to its bubble,
/// its note and its voice.
pub const ANSWER_PART: &str = "the companion's answer and its voice";

/// The part of a frame (for the freeze log) that writes what the Co-Pilot spent today to the
/// settings file.
pub const SPEND_PART: &str = "saving what the Co-Pilot spent today";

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
        for step in &steps {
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
        self.poll_claude_key_job();
        self.canvas
            .ghost
            .sync(self.live.assistant.pending_approval.as_ref());
        // Named apart, so a frame that hangs once the companion was told something says
        // whether it hung running a step, giving the answer its voice, or saving what it cost.
        self.part(ANSWER_PART);
        self.answer_companion(now, clock, &steps);
        self.part(SPEND_PART);
        self.sync_assistant_daily_spend();
    }

    fn poll_claude_key_job(&mut self) {
        use super::panels::settings::settings_claude::ClaudeKeyJob;
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = self.panels.claude_key_job.as_ref() else {
            return;
        };
        let job = match rx.try_recv() {
            Ok(job) => job,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.panels.claude_key_job = None;
                self.panels.claude_key_testing = false;
                self.panels.claude_key_status =
                    Some((false, "Claude key task ended unexpectedly.".into()));
                return;
            }
        };
        self.panels.claude_key_job = None;
        self.panels.claude_key_testing = false;
        match job {
            ClaudeKeyJob::Loaded(maybe) => {
                self.panels.claude_key_stored = Some(maybe.is_some());
                self.live.assistant.api_key = maybe;
            }
            ClaudeKeyJob::Saved(Ok(key)) => {
                self.panels.claude_key_stored = Some(true);
                self.live.assistant.api_key = Some(key);
                self.live.assistant.last_try_ok = true;
                self.panels.claude_key_status = Some((true, "Saved in password store.".into()));
            }
            ClaudeKeyJob::Saved(Err(e)) | ClaudeKeyJob::Forgotten(Err(e)) => {
                self.panels.claude_key_status = Some((false, e));
            }
            ClaudeKeyJob::Forgotten(Ok(())) => {
                self.panels.claude_key_stored = Some(false);
                self.live.assistant.api_key = None;
                self.panels.claude_key_status = Some((true, "Removed from password store.".into()));
            }
            ClaudeKeyJob::Tested {
                key,
                saved,
                save_error,
                result,
            } => {
                if saved && save_error.is_none() && !key.trim().is_empty() {
                    self.live.assistant.api_key = Some(key);
                    self.panels.claude_key_stored = Some(true);
                }
                match (result, save_error) {
                    (Ok(()), None) => {
                        self.live.assistant.last_try_ok = true;
                        self.panels.claude_key_status =
                            Some((true, "Claude key works and reached Anthropic.".into()));
                    }
                    (Ok(()), Some(se)) => {
                        self.live.assistant.last_try_ok = true;
                        self.panels.claude_key_status = Some((
                            false,
                            format!("Claude key works, but saving it failed: {se}"),
                        ));
                    }
                    (Err(e), _) => {
                        self.live.assistant.last_try_ok = false;
                        self.panels.claude_key_status =
                            Some((false, lumap_session::assistant_errors::plain_error(&e)));
                    }
                }
            }
        }
    }

    fn sync_assistant_daily_spend(&mut self) {
        self.panels.companion_today_usd = self.live.assistant.today_cost_usd;
        if !self.settings_applied {
            return;
        }
        let day = self.live.assistant.today_day;
        let cost = self.live.assistant.today_cost_usd;
        let copilot_cost = self.live.assistant.copilot_today_cost_usd;
        if self.settings.assistant.today_day != day
            || (self.settings.assistant.today_cost_usd - cost).abs() > 1e-6
            || (self.settings.assistant.copilot_today_cost_usd - copilot_cost).abs() > 1e-6
        {
            self.settings.assistant.today_day = day;
            self.settings.assistant.today_cost_usd = cost;
            self.settings.assistant.copilot_today_cost_usd = copilot_cost;
            // Written on a thread of its own: this frame never waits for the disk.
            self.live.spend_keep.keep(
                crate::settings::spend::Spend { day, usd: cost },
                &self.settings,
            );
        }
    }

    /// lumap is closing: a spend the writer's thread has not kept within
    /// [`super::spend_keep::LAST_WRITE`] is saved here with the whole settings, which are
    /// current in memory (a held settings file is still never written).
    pub(super) fn finish_spend(&mut self) {
        if !self.live.spend_keep.finish(super::spend_keep::LAST_WRITE) && self.settings_applied {
            self.settings.save();
        }
    }

    /// Hands what was typed to the companion to the Co-Pilot when it is the one to answer (see
    /// `state::companion_tell`), streams sentences as they arrive, looks at modified wall places
    /// while acting (`Doing`), and restores mood cleanly.
    #[allow(clippy::too_many_lines)]
    fn answer_companion(&mut self, now: Instant, clock: f64, serviced: &[ServicedStep]) {
        let key_present = self
            .editor
            .companion
            .tell
            .claude_key_override
            .unwrap_or_else(|| self.live.assistant.has_api_key());
        self.editor.companion.tell.claude_key_present = key_present;
        self.editor.companion.tell.claude_last_try_ok = self.live.assistant.last_try_ok;
        self.editor.companion.tell.claude_today_usd = self.live.assistant.today_cost_usd;
        self.editor.companion.tell.claude_day_limit_usd =
            self.settings.assistant.companion_day_limit_usd;
        self.editor.companion.tell.copilot_ready =
            self.settings.assistant.enabled && key_present && self.live.assistant.last_try_ok;
        let _ = self.editor.fallback_outside_ai_at(now);
        if std::mem::take(&mut self.editor.companion.tell.stop_requested) {
            self.live.assistant.cancel_companion_run();
            self.editor.close_companion_reply_note();
            self.editor.companion.mood = self.editor.companion.turn.finish();
            return;
        }
        if !self.live.assistant.running
            && self.live.assistant.pending_approval.is_none()
            && !self
                .live
                .assistant
                .drain_queued_run(&self.editor, &self.settings.assistant)
        {
            if let Some(msg) = self.editor.take_companion_message_asked() {
                // Over a cent asks first; the run's steps carry who sent the message.
                let cents = self.live.assistant.companion_run_estimate_cents(
                    &self.editor,
                    &self.settings.assistant,
                    &msg.text,
                );
                if self.editor.companion_may_spend(&msg, cents, clock) {
                    self.live.assistant.start_companion_run_as(
                        &self.editor,
                        &self.settings.assistant,
                        &msg.text,
                        msg.asker,
                        msg.who,
                    );
                }
            }
        }
        if self.live.assistant.clear_companion_waiting_if_resolved() {
            self.editor.companion.speech = None;
            self.editor.companion.turn.set_step(clock, "Continuing");
        }
        for (title, detail) in self.live.assistant.take_companion_steps() {
            let label = if detail.trim().is_empty() {
                title
            } else {
                detail
            };
            self.editor.companion.turn.set_step(clock, label);
        }
        if self.live.assistant.companion.active {
            for step in serviced.iter().filter(|s| s.ok) {
                let target = step
                    .command
                    .as_ref()
                    .and_then(|cmd| command_wall_target(&self.editor, cmd));
                self.editor.companion.turn.doing(&step.summary, target);
            }
        }
        if let Some((live_text, sentences)) = self.live.assistant.take_companion_stream() {
            for s in &sentences {
                self.editor.speak_companion_fragment(s);
            }
            // One private note per answer, written into as it streams in.
            self.editor
                .file_next_companion_reply(lumap_session::state::ReplyNote::Streaming);
            self.editor
                .apply_companion_command(lumap_core::companion::CompanionCommand::Say {
                    text: live_text,
                    mood: None,
                    duration: Some(30.0),
                    speak: Some(false),
                });
            if self.editor.companion.voice.is_speaking() {
                if let Some(sp) = &mut self.editor.companion.speech {
                    sp.speaking = true;
                }
            }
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
            if !reply.is_approval {
                self.editor
                    .file_next_companion_reply(lumap_session::state::ReplyNote::Final);
                self.editor.record_companion_reply(
                    lumap_session::state::companion_tell::TellFrom::Lumap,
                    &reply.text,
                );
            }
            self.editor
                .apply_companion_command(lumap_core::companion::CompanionCommand::Say {
                    text: reply.text,
                    mood,
                    duration: reply.is_approval.then_some(30.0),
                    speak: speak_now,
                });
            if !reply.is_approval && self.editor.companion.voice.is_speaking() {
                if let Some(sp) = &mut self.editor.companion.speech {
                    sp.speaking = true;
                }
            }
            if let Some(handover) = reply.hand_over_prompt {
                // A hand-over spends under the same day limit as the companion.
                if let Err(why) = self.live.assistant.start_hand_over_run(
                    &self.editor,
                    &self.settings.assistant,
                    &handover,
                ) {
                    self.editor.status.clone_from(&why);
                    self.editor.apply_companion_command(
                        lumap_core::companion::CompanionCommand::Say {
                            text: why,
                            mood: None,
                            duration: None,
                            speak: None,
                        },
                    );
                }
            }
        }
    }
}

/// Normalised `[x, y]` centre on the companion's projector for the surface/place modified by
/// `cmd`, so the companion looks at what it is changing (`Doing`).
#[must_use]
pub fn command_wall_target(editor: &Editor, cmd: &Command) -> Option<[f32; 2]> {
    let out_id = editor.companion_projector()?;
    let rects = editor.companion_surface_rects(&out_id);
    let find_surface = |name: &str| {
        let lower = name.trim().to_ascii_lowercase();
        if let Some((_, r)) = rects
            .iter()
            .find(|(id, _)| id.to_ascii_lowercase() == lower)
        {
            return Some([r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]);
        }
        editor
            .project
            .surfaces_for_output(&out_id)
            .into_iter()
            .find(|s| {
                s.nicknames
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(name.trim()))
            })
            .and_then(|s| rects.iter().find(|(id, _)| id == &s.id))
            .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5])
    };
    match cmd {
        Command::SelectSurface { id } | Command::SetSurfaceNicknames { surface: id, .. } => {
            find_surface(id)
        }
        Command::RenameSurface { old, new } => find_surface(new).or_else(|| find_surface(old)),
        Command::ApplyLook { surface, .. } => surface.as_deref().and_then(find_surface),
        Command::SetParam { address, .. } => address
            .strip_prefix("/surface/")
            .and_then(|rest| rest.split('/').next())
            .and_then(find_surface),
        Command::AmbientAddPiece { place, .. } => find_surface(place),
        Command::AmbientMovePiece { to, .. } => find_surface(to),
        Command::AmbientRemovePiece { piece, place, .. }
        | Command::AmbientReplacePiece { piece, place, .. } => piece
            .as_deref()
            .and_then(|id| editor.project.ambient.piece(id))
            .and_then(|p| find_surface(&p.surface))
            .or_else(|| place.as_deref().and_then(find_surface)),
        _ => None,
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
        Command::MapRoom {
            projector,
            leave_out,
        } => Action::MapRoom {
            projector,
            leave_out,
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
