//! The black a start holds the wall in after lumap stopped without being closed (see
//! [`crate::held_black`]).
//!
//! It is not the show's Blackout. That is a value which a cue, OSC, MIDI, a rule, Undo or the
//! next show may change; this stands above it, and whatever the show says the projectors stay
//! black. While it is held the show's Blackout is kept on as well, so all that asks for it (the
//! top bar, the music, the lamps, the phone) sees a dark wall. Only
//! [`Editor::lift_held_black`], by a person at this computer, ends it.

use super::Editor;
use crate::held_black::{Held, Why};
use lumap_core::command::Actor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::Project;

/// Said when something other than a person at this computer asks for the light.
pub const REFUSED: &str = "The wall is held black since lumap stopped. Only somebody at this \
                           computer can bring the light back.";

/// Said when a phone or the lab may have been the one that pressed.
pub const NOT_YOU: &str = "A phone or the lab used this computer a moment ago, so that does not \
                           count. Wait a second, then press it again.";

const BLACKOUT: &str = "/show/blackout";

/// The held black of an editor.
#[derive(Debug, Default)]
pub(super) struct HeldBlack {
    held: Option<Held>,
    /// What the show itself says of Blackout: what its file is given meanwhile.
    show_says: bool,
    /// What is pressed at this computer now is the lab's, or a phone's that has the pointer.
    by_program: bool,
}

impl Editor {
    /// Holds the wall black. `told` is true when Blackout is on only because a restart put it
    /// back, which is not the show's own.
    pub fn hold_black(&mut self, held: Held, told: bool) {
        let show_says = self.project.blackout && !told;
        self.black.held = Some(held);
        self.darken_held();
        self.black.show_says = show_says;
    }

    /// Why the wall is held black, while it is.
    #[must_use]
    pub fn held_black(&self) -> Option<&Held> {
        self.black.held.as_ref()
    }

    /// True while no projector may show anything, whatever the show's Blackout says.
    #[must_use]
    pub fn wall_held_black(&self) -> bool {
        self.black.held.is_some()
    }

    /// Called every frame, before any key is read: puts the show's Blackout back on when
    /// something took it off, and notes whether what is pressed now may be a program's.
    pub fn keep_held_black(&mut self, by_program: bool) {
        self.black.by_program = by_program;
        if self.wall_held_black() {
            self.darken_held();
        }
    }

    /// True while a key or click of this frame may be the lab's or a phone's.
    #[must_use]
    pub fn pressed_by_a_program(&self) -> bool {
        self.black.by_program
    }

    fn darken_held(&mut self) {
        if self.project.blackout {
            return;
        }
        self.project.blackout = true;
        // Whatever took it off (a cue, another show, a draft brought back) speaks for the show.
        self.black.show_says = false;
        self.trigger_rumble(lumap_core::game::RumblePulse::STOP);
        self.sync_music_mute();
        self.invalidate_frame_scenes();
    }

    /// Brings the light back, for a person at this computer. False when nothing is held, or when
    /// it may be a program that pressed.
    pub fn lift_held_black(&mut self) -> bool {
        if !self.wall_held_black() {
            return false;
        }
        if self.black.by_program {
            self.status = NOT_YOU.into();
            return false;
        }
        self.black.held = None;
        self.project.blackout = false;
        // The show's own Blackout goes with it, as with any press of B.
        self.dirty |= self.black.show_says;
        self.sync_music_mute();
        if let Ok(address) = ParamAddress::parse(BLACKOUT) {
            let patch = ParamPatch {
                address,
                value: ParamValue::Bool(false),
            };
            // Undo never brings the black of the restart back.
            self.note_live_values([&patch]);
            if let Some(fb) = &self.feedback {
                fb.send(&patch);
            }
        }
        self.invalidate_frame_scenes();
        self.status = "The light is back.".into();
        log::info!("the wall held black since the start was lit again by a person");
        true
    }

    /// The answer *Keep it black*: nothing is asked any more, and the wall stays as it is.
    pub fn keep_it_black(&mut self) {
        if let Some(held) = &mut self.black.held {
            held.asks = false;
        }
    }

    /// What the next start should hold the wall black for, if lumap stopped now.
    #[must_use]
    pub fn black_after_a_stop(&self) -> Option<Why> {
        if let Some(held) = &self.black.held {
            Some(held.why)
        } else if self.project.blackout {
            Some(Why::Blackout)
        } else {
            self.show_mode.then_some(Why::Show)
        }
    }

    /// True, and said, when `address` set to `value` would light a wall that is held black.
    pub(super) fn held_black_refuses(&mut self, address: &str, value: &ParamValue) -> bool {
        if !self.wall_held_black() || address != BLACKOUT || value.as_bool() == Some(true) {
            return false;
        }
        self.status = REFUSED.into();
        self.game.dev.said_no = Some((BLACKOUT.into(), REFUSED.into()));
        // A phone that drew the light back already is shown the wall as it is.
        self.remote_dirty = true;
        true
    }

    /// [`Editor::toggle_blackout`] for `actor`: only a person at this computer lifts a held black.
    pub(super) fn toggle_blackout_by(&mut self, actor: Actor, now: f64) -> Result<bool, String> {
        let here = matches!(actor, Actor::Person | Actor::Palette);
        if !here && self.held_black_refuses(BLACKOUT, &ParamValue::Bool(false)) {
            return Err(REFUSED.into());
        }
        Ok(self.toggle_blackout(now))
    }

    /// Gives a show's `file` the Blackout the show itself has, never the held one.
    pub(super) fn held_black_in_file(&self, file: &mut Project) {
        if self.wall_held_black() {
            file.blackout = self.black.show_says;
        }
    }

    /// Takes the held black over from `old`, whose show this one replaces.
    pub(super) fn adopt_held_black(&mut self, old: &mut Self) {
        if let Some(held) = old.black.held.take() {
            old.project.blackout = old.black.show_says;
            self.black.by_program = old.black.by_program;
            self.hold_black(held, false);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "held_black_tests.rs"]
mod tests;
