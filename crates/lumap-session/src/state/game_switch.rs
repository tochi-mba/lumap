//! Game Mode switched on or off whole: the one way the Game step, the wall line's *Stop game
//! mode*, OSC (`/game/enabled`), the lab, the command bus (`ToggleGameMode`), the stage's owner
//! and Undo all take. The flag, who owns the wall and the Spout receiver change together.
//!
//! - Editing: a person (the Game step, the palette, a shortcut, the lab) leaves one step in
//!   Undo; a controller (OSC, MIDI, the phone, a rule, an assistant) leaves none. Undo and Redo
//!   of the flag bring the wall and the receiver along (`follow_game_flag`).
//! - Live: who has the wall is the show's runtime, never its saved settings. A switch during a
//!   show is an override that ends with it: the project is not marked modified, Save and the
//!   autosave keep what the show says ([`Editor::saved_game_flag`]), and leaving show mode puts
//!   Game Mode back the way the show has it. A cue GO, the countdown, the playlist, a resume
//!   and the rest of the stage never end a game the show itself has on.
//!
//! A game's OSC that lumap refuses says why: on the status line, to the controller's OSC
//! feedback (`/lumap/refused`) and in the command bus's reply.

use super::super::stage::StageTarget;
use super::super::Editor;
use lumap_core::command::Actor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_sources::live_input::Provider;

/// The address that switches Game Mode over OSC.
pub const ENABLED: &str = "/game/enabled";
/// Where a refused game message's reason goes to the controller's OSC feedback, as text.
pub const REFUSED: &str = "/lumap/refused";
/// The most of a sender's own text a refusal quotes.
const QUOTED_MAX: usize = 32;

/// A sender's own text as a refusal quotes it: no control characters, at most
/// `QUOTED_MAX` characters.
#[must_use]
pub fn quoted(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(QUOTED_MAX)
        .collect()
}

impl Editor {
    /// Switches Game Mode on or off whole as a person does (one step in Undo while editing):
    /// on takes the wall (the built-in game and the ambient scene give it up), sets the flag
    /// and opens the Spout receiver; off stops the receiver, hands the light bar back and clears
    /// the flag. During a show it is an override that ends with the show. True when the flag
    /// changed; the status line says where Game Mode stands.
    pub fn toggle_game_mode(&mut self, enabled: bool) -> bool {
        self.switch_game_mode(enabled, true)
    }

    /// [`Self::toggle_game_mode`], with the flag's change one step in Undo when `undo` and the
    /// show is being edited.
    fn switch_game_mode(&mut self, enabled: bool, undo: bool) -> bool {
        if !enabled && self.project.game.enabled {
            self.follow_game_flag(false);
        }
        let changed = self.set_game_flag(enabled, undo);
        if enabled {
            self.follow_game_flag(true);
        }
        if enabled || changed {
            self.status = self.game_mode_said();
        }
        changed
    }

    /// What goes with the flag: on asks for the wall and opens the receiver; off lets the
    /// receiver go (only Game Mode's own: a built-in game is left be when Game Mode was off)
    /// and hands the light bar back to the Room Lamp. Undo and Redo of the flag come here too.
    pub(crate) fn follow_game_flag(&mut self, enabled: bool) {
        if enabled {
            self.request_stage_owner(StageTarget::SpoutGame, "Game Mode (Spout)");
            self.sync_game_source();
        } else {
            self.stop_builtin_game_runtime();
            self.game.dev.osc_lightbar = None;
            self.game.dev.feed.reset();
        }
    }

    /// The flag alone. Live: the override, kept beside what the show says and never marked as a
    /// change to it. Editing: one step in Undo when `undo`, else a controller's change (marked,
    /// with no step).
    fn set_game_flag(&mut self, enabled: bool, undo: bool) -> bool {
        let was = self.project.game.enabled;
        if self.show_mode {
            if was == enabled {
                return false;
            }
            let saved = *self.game.live_saved.get_or_insert(was);
            if saved == enabled {
                self.game.live_saved = None;
            }
            self.project.game.enabled = enabled;
            self.invalidate_frame_scenes();
            return true;
        }
        if undo {
            return self.game_settings(|g| g.enabled = enabled);
        }
        if was != enabled {
            self.project.game.enabled = enabled;
            self.dirty = true;
            self.invalidate_frame_scenes();
        }
        was != enabled
    }

    /// Whether the show's own settings have Game Mode on: what the file says, whatever a switch
    /// during the show did.
    #[must_use]
    pub fn saved_game_flag(&self) -> bool {
        self.game.live_saved.unwrap_or(self.project.game.enabled)
    }

    /// Whether giving the wall to the show or the ambient scene ends Game Mode: always while
    /// editing, and live only when the switch during the show turned it on. A game the show
    /// itself has on stays on.
    #[must_use]
    pub fn game_mode_yields_to_stage(&self) -> bool {
        self.project.game.enabled && !(self.show_mode && self.saved_game_flag())
    }

    /// Ends a switch made during the show: Game Mode goes back the way the show has it. Called
    /// on leaving show mode.
    pub(crate) fn end_live_game_mode(&mut self) {
        if let Some(saved) = self.game.live_saved {
            self.switch_game_mode(saved, false);
            self.game.live_saved = None;
        }
    }

    /// Where Game Mode stands, in a sentence.
    #[must_use]
    pub fn game_mode_said(&self) -> String {
        let sender = &self.project.game.spout_sender;
        if !self.project.game.enabled {
            "Game Mode is off.".to_string()
        } else if Provider::Spout.available() {
            format!("Game Mode is on: waiting for the Spout sender \"{sender}\".")
        } else {
            format!(
                "Game Mode is on, but this computer cannot receive Spout, so the picture from \
                 \"{sender}\" will not arrive."
            )
        }
    }

    /// The command bus's `ToggleGameMode`: whether the flag changed, and where Game Mode stands.
    /// A person's own (the desktop, the palette, a shortcut, the lab) leaves one step in Undo
    /// while editing; a controller's, a rule's or an assistant's none.
    pub(crate) fn game_mode_command(&mut self, enabled: bool, by: Actor) -> (bool, Option<String>) {
        let person = matches!(
            by,
            Actor::Person | Actor::Palette | Actor::Shortcut | Actor::Lab
        );
        let changed = self.switch_game_mode(enabled, person);
        (changed, Some(self.game_mode_said()))
    }

    /// `/game/enabled` from a controller (OSC, MIDI, a rule, the phone; no step in Undo) or the
    /// lab's `set_param` (`undo`): 1 switches Game Mode on and 0 off, whole
    /// ([`Self::toggle_game_mode`]); anything else is refused with a reason. The state it ends
    /// in goes back on OSC feedback.
    pub(crate) fn game_enabled_control(&mut self, value: &ParamValue, undo: bool) -> bool {
        self.game.dev.said_no = None;
        let on = match value {
            ParamValue::Number(n) if !n.is_finite() => None,
            other => other.as_bool(),
        };
        let Some(on) = on else {
            return self.game_osc_refused(
                ENABLED,
                "Game Mode takes 1 to switch it on or 0 to switch it off.",
            );
        };
        self.switch_game_mode(on, undo);
        if let (Some(fb), Ok(address)) = (&self.feedback, ParamAddress::parse(ENABLED)) {
            fb.send(&ParamPatch {
                address,
                value: ParamValue::Bool(self.project.game.enabled),
            });
        }
        true
    }

    /// Refuses a game message to `address` because of `why` (a sentence, whose quotes of the
    /// sender's text went through [`quoted`]): said on the status line and to OSC feedback, and
    /// kept for the command bus's reply ([`Self::refusal_for`]). Always `false`.
    pub(crate) fn game_osc_refused(&mut self, address: &str, why: &str) -> bool {
        log::debug!("refused {address}: {why}");
        self.status = why.to_string();
        self.game.dev.said_no = Some((address.to_string(), why.to_string()));
        if let (Some(fb), Ok(to)) = (&self.feedback, ParamAddress::parse(REFUSED)) {
            fb.send(&ParamPatch {
                address: to,
                value: ParamValue::Text(why.to_string()),
            });
        }
        false
    }

    /// Why a message to `address` was refused, for the command bus's reply: the reason a game
    /// message gave (taken, so the next asker is not given it), else `<what> <address>`.
    pub(crate) fn refusal_for(&mut self, address: &str, what: &str) -> String {
        if let Some((to, why)) = self.game.dev.said_no.take() {
            if to == address {
                return why;
            }
        }
        if let Some((to, why)) = self.bus.osc_waiting.last_refusal.take() {
            if to == address {
                return why;
            }
        }
        super::super::owner_only::refused(address, what)
    }
}

#[cfg(test)]
#[path = "game_switch_tests.rs"]
mod tests;
