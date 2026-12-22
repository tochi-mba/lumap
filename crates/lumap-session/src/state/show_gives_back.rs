//! A made show gives back what it took.
//!
//! Unless **Keep my surfaces** is on, every scene of a made show fades the person's own
//! surfaces out. Those levels are theirs, not the show's: what each was before a made cue
//! first moved it is remembered here ([`Taken`]), and put back when the show is stopped and
//! when it is removed. When it has played to its end, in the dark, they come up over
//! [`COME_UP`] seconds. The file that is saved while the show plays holds them too, so a show
//! never opens dark because it was saved in the middle.
//!
//! A level the person (or a controller, or a cue of their own) sets while the show plays is
//! theirs: it is never put back over. A party has a show of its own and is left alone.

use super::undo_live::other_name;
use super::Editor;
use lumap_core::autoshow;
use lumap_core::cues::blend_value;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::Project;
use std::collections::HashMap;

/// How long the person's surfaces take to come up after the made show's dark end, in seconds.
const COME_UP: f64 = 2.0;

/// A value of the person's that a made show holds.
#[derive(Debug, Clone)]
struct Held {
    /// What it was before the made show first moved it.
    was: ParamValue,
    /// What the made show last left it at. Anything else there now was set by someone since.
    left: ParamValue,
}

/// What the made show has taken from the person's own surfaces since it last gave them back.
#[derive(Debug, Clone, Default)]
pub(super) struct Taken {
    held: HashMap<ParamAddress, Held>,
    /// When they began to come up after the show's end, and `held` as it was then.
    coming: Option<(f64, HashMap<ParamAddress, Held>)>,
}

impl Taken {
    /// Puts into `project` every value that is still where the made show left it.
    /// Returns what was put back.
    fn put_back(&self, project: &mut Project) -> Vec<ParamPatch> {
        let mut back = Vec::new();
        for (address, held) in &self.held {
            if held.was == held.left || project.get_param(address).as_ref() != Some(&held.left) {
                continue;
            }
            let patch = ParamPatch {
                address: address.clone(),
                value: held.was.clone(),
            };
            if project.apply_patch(&patch).is_ok() {
                back.push(patch);
            }
        }
        back
    }
}

impl Editor {
    /// Whether the cue that is on is one the show maker made. `None` when it is in the show no
    /// more (its making was undone), though its fade may run on.
    pub(super) fn made_cue_is_on(&self) -> Option<bool> {
        let on = self.cues.current.and_then(|i| self.project.cues.get(i))?;
        Some(autoshow::is_made(&on.id))
    }

    /// Applies a value a cue moves. When the cue is of the made show (`made`) and the value is
    /// one of the person's own, what it was is remembered first; a cue of their own makes it
    /// theirs again, and one that is gone (`None`) takes nothing new. False when the show has no
    /// such value.
    pub(super) fn apply_cue_value(&mut self, patch: &ParamPatch, made: Option<bool>) -> bool {
        if made == Some(false) {
            self.taken.held.remove(&patch.address);
        }
        // Only what a surface shows: never the blackout or a projector a cue was given by hand.
        let own = made.unwrap_or_else(|| self.taken.held.contains_key(&patch.address))
            && !self.party_on()
            && patch.address.seg(0) == Some("surface")
            && !autoshow::is_made_address(&patch.address.to_string());
        let before = own
            .then(|| self.project.get_param(&patch.address))
            .flatten();
        if self.project.apply_patch(patch).is_err() {
            return false;
        }
        let (Some(before), Some(left)) = (before, self.project.get_param(&patch.address)) else {
            return true;
        };
        if let Some(held) = self.taken.held.get_mut(&patch.address) {
            if held.left != before {
                // Someone set it since the show last moved it: that is what it was.
                held.was = before;
            }
            held.left = left;
        } else {
            let held = Held { was: before, left };
            self.taken.held.insert(patch.address.clone(), held);
        }
        true
    }

    /// Gives the person's own surfaces back as they were before the made show took them: the
    /// show was stopped, is over or goes. Moved live, like what a cue does: no step in Undo.
    pub(super) fn give_back_surfaces(&mut self) {
        if self.taken.held.is_empty() {
            return;
        }
        let taken = std::mem::take(&mut self.taken);
        let back = taken.put_back(&mut self.project);
        // One that was deleted meanwhile has its own level again when Undo brings it back.
        let gone: Vec<ParamPatch> = taken
            .held
            .into_iter()
            .filter(|(address, _)| self.project.get_param(address).is_none())
            .map(|(address, held)| ParamPatch {
                address,
                value: held.was,
            })
            .collect();
        self.put_live_values_aside(gone);
        if back.is_empty() {
            return;
        }
        self.say_moved(&back);
        self.remote_dirty = true;
    }

    /// Stops the show for a photo of the cue that is on: the person's surfaces stay as it left
    /// them until the next [`Editor::cue_stop`], or the photo would be of another picture.
    pub fn cue_stop_for_a_photo(&mut self) {
        let taken = std::mem::take(&mut self.taken);
        self.cue_stop();
        self.taken = taken;
    }

    /// The show without what the made show holds: what a copy of the room's surfaces (a saved
    /// spot) is made from.
    #[must_use]
    pub fn with_own_levels(&self) -> Project {
        let mut project = self.project.clone();
        self.give_back_in_file(&mut project);
        project
    }

    /// True while they come up after the show's end, which needs every frame.
    pub(super) fn surfaces_come_up(&self) -> bool {
        self.taken.coming.is_some()
    }

    /// Tells Undo, controllers and the picture of values moved live here.
    fn say_moved(&mut self, moved: &[ParamPatch]) {
        self.note_live_values(moved);
        if let Some(feedback) = &self.feedback {
            for patch in moved {
                feedback.send(patch);
            }
        }
        self.invalidate_frame_scenes();
    }

    /// True when the made show has played to its end: nothing fades, nothing follows on, no
    /// music plays, nobody paused it, and GO would not go on with it.
    fn made_show_is_over(&self) -> bool {
        let next = self.cues.next_stop(&self.project.cues);
        let goes_on = next.is_some_and(|i| autoshow::is_made(&self.project.cues[i].id));
        // Stopped for a photo ([`Editor::cue_stop_for_a_photo`]), its last cue stays too.
        let stands = self.cues.current.is_some() && self.cues.since.is_none();
        !(goes_on
            || stands
            || self.show_is_on()
            || self.cues.paused.is_some()
            || self.cues.waiting.is_some()
            || self.jukebox.paused())
    }

    /// Brings them up once the made show has played to its end. Called every frame.
    pub(super) fn give_back_when_over(&mut self, now: f64) {
        if self.taken.held.is_empty() {
            return;
        }
        if !self.made_show_is_over() {
            self.taken.coming = None;
            return;
        }
        let held = &self.taken.held;
        let coming = self.taken.coming.get_or_insert_with(|| (now, held.clone()));
        let t = (now - coming.0) / COME_UP;
        if t >= 1.0 {
            self.give_back_surfaces();
            return;
        }
        let mut moved = Vec::new();
        for (address, held) in &mut self.taken.held {
            let Some(from) = coming.1.get(address) else {
                continue;
            };
            let value = blend_value(&from.left, &held.was, t);
            // One that somebody set since is theirs.
            if value == held.left || self.project.get_param(address).as_ref() != Some(&held.left) {
                continue;
            }
            let patch = ParamPatch {
                address: address.clone(),
                value,
            };
            if self.project.apply_patch(&patch).is_ok() {
                if let Some(left) = self.project.get_param(address) {
                    held.left = left;
                }
                moved.push(patch);
            }
        }
        if !moved.is_empty() {
            self.say_moved(&moved);
        }
    }

    /// Follows a surface that got another name since `prev`, so what was taken from it still
    /// goes back to it.
    pub(super) fn keep_taken_names(&mut self, prev: &Project) {
        let gone: Vec<ParamAddress> = self
            .taken
            .held
            .keys()
            .filter(|address| self.project.get_param(address).is_none())
            .cloned()
            .collect();
        for address in gone {
            if let Some(new) = other_name(&address, prev, &self.project) {
                if let Some(held) = self.taken.held.remove(&address) {
                    self.taken.held.insert(new, held);
                }
            }
        }
    }

    /// `file` with what the made show holds put back: the show's file keeps the person's own
    /// levels even when it is saved while the show plays.
    pub(super) fn give_back_in_file(&self, file: &mut Project) {
        self.taken.put_back(file);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "show_gives_back_tests.rs"]
mod tests;
