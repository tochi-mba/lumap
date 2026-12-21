//! Game Mode switched on or off whole: the one way the Game step, the wall line's *Stop game
//! mode*, OSC (`/game/enabled`), the lab and the command bus (`ToggleGameMode`) all take. The
//! flag, who owns the wall and the Spout receiver change together, in edit mode and live. The
//! Game step, the bus and the lab leave one step in Undo while editing; a controller (OSC, MIDI,
//! a rule) and anything during a show leave none, as a controller's other values do. A game's OSC that lumap
//! refuses says why: on the status line, to the controller's OSC feedback (`/lumap/refused`)
//! and in the command bus's reply.

use super::super::stage::StageTarget;
use super::super::Editor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_sources::live_input::Provider;

/// The address that switches Game Mode over OSC.
pub const ENABLED: &str = "/game/enabled";
/// Where a refused game message's reason goes to the controller's OSC feedback, as text.
pub const REFUSED: &str = "/lumap/refused";

impl Editor {
    /// Switches Game Mode on or off whole: on takes the wall (the built-in game and the ambient
    /// scene give it up), sets the flag and opens the Spout receiver; off stops the receiver,
    /// hands the light bar back and clears the flag. Works in edit mode and live. True when the
    /// flag changed; the status line says where Game Mode stands.
    pub fn toggle_game_mode(&mut self, enabled: bool) -> bool {
        self.switch_game_mode(enabled, true)
    }

    /// [`Self::toggle_game_mode`], with the flag's change one step in Undo when `undo` and the
    /// show is being edited.
    fn switch_game_mode(&mut self, enabled: bool, undo: bool) -> bool {
        if enabled {
            self.request_stage_owner(StageTarget::SpoutGame, "Game Mode (Spout)");
        } else if self.project.game.enabled {
            // Only Game Mode's own receiver goes: off while it is off leaves a built-in game be.
            self.stop_builtin_game_runtime();
            // The game is gone: its light bar goes back to the Room Lamp.
            self.game.dev.osc_lightbar = None;
            self.game.dev.feed.reset();
        }
        let changed = self.set_game_flag(enabled, undo && !self.show_mode);
        if enabled {
            self.sync_game_source();
        }
        if enabled || changed {
            self.status = self.game_mode_said();
        }
        changed
    }

    /// The flag alone: one step in Undo when `undo`, else a change with no step, as a
    /// controller's is (and as anything is during a show, whose settings are not edited).
    fn set_game_flag(&mut self, enabled: bool, undo: bool) -> bool {
        if undo {
            return self.game_settings(|g| g.enabled = enabled);
        }
        let changed = self.project.game.enabled != enabled;
        if changed {
            self.project.game.enabled = enabled;
            self.dirty = true;
            self.invalidate_frame_scenes();
        }
        changed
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
    pub(crate) fn game_mode_command(&mut self, enabled: bool) -> (bool, Option<String>) {
        let changed = self.toggle_game_mode(enabled);
        (changed, Some(self.game_mode_said()))
    }

    /// `/game/enabled` from a controller (OSC, MIDI, a rule, the phone; no step in Undo) or the
    /// lab's `set_param` (`undo`): 1 switches Game Mode on and 0 off, whole
    /// ([`Self::toggle_game_mode`]); anything else is refused with a reason. The state it ends
    /// in goes back on OSC feedback.
    pub(crate) fn game_enabled_control(&mut self, value: &ParamValue, undo: bool) -> bool {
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

    /// Refuses a game message to `address` because of `why` (a sentence): said on the status
    /// line and to OSC feedback, and kept for the command bus's reply ([`Self::refusal_for`]).
    /// Always `false`.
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

    /// Why a controller's message to `address` was refused, for the command bus's reply: the
    /// reason a game message gave, else the plain refusal.
    pub(crate) fn refusal_for(&mut self, address: &str) -> String {
        match self.game.dev.said_no.take() {
            Some((to, why)) if to == address => why,
            _ => super::super::owner_only::refused(address, "Refused"),
        }
    }
}

#[cfg(test)]
#[path = "game_switch_tests.rs"]
mod tests;
