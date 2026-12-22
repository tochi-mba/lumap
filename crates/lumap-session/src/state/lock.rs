//! A locked surface keeps its shape and its place against a hand in the editor: the canvas, a
//! key, a number, a menu or the lab. Each such edit asks here first. What it shows and how bright
//! it is stay free.
//!
//! A lock never holds up a show: cues and their fades, rules, OSC, MIDI, the phone, Undo and
//! Redo, and opening a show all go past it ([`Editor::handle_control`] does not ask here).

use super::Editor;
use lumap_core::params::ParamAddress;
use lumap_core::words::count;

/// Why a control of a locked surface is greyed out.
pub const LOCKED: &str = "Locked. Press L to unlock.";

/// The status line of an edit that a lock refused.
#[must_use]
pub fn locked_words(id: &str) -> String {
    format!("{id} is locked. Press L to unlock it.")
}

/// The surface whose shape or place `address` is: a corner, or its layer. `None` for the rest.
fn shape_of(address: &ParamAddress) -> Option<&str> {
    match address.segments() {
        [kind, id, what, ..] if kind == "surface" && (what == "corner" || what == "z") => Some(id),
        _ => None,
    }
}

impl Editor {
    /// True when surface `id` is locked: the edit is refused, and the status line says so.
    pub fn refuse_locked(&mut self, id: &str) -> bool {
        let locked = self.is_locked(id);
        if locked {
            self.status = locked_words(id);
        }
        locked
    }

    /// [`Self::refuse_locked`] for the first locked one of `ids`.
    pub(super) fn refuse_locked_among(&mut self, ids: &[String]) -> bool {
        ids.iter().any(|id| self.refuse_locked(id))
    }

    /// [`Self::refuse_locked`] for a value that is a locked surface's shape or place.
    pub(super) fn refuse_locked_value(&mut self, address: &ParamAddress) -> bool {
        shape_of(address).is_some_and(|id| self.refuse_locked(id))
    }

    /// Says how many of `ids`, changed together, stayed as they are because they are locked.
    pub(super) fn say_left_locked(&mut self, ids: &[String]) {
        match ids.iter().filter(|id| self.is_locked(id)).count() {
            0 => {}
            1 => self.status = "Left 1 locked surface as it is.".into(),
            n => self.status = format!("Left {} as they are.", count(n, "locked surface")),
        }
    }

    /// Why `address` cannot be edited, when a lock is the reason.
    pub(super) fn lock_refusal(&self, address: &str) -> Option<String> {
        let address = ParamAddress::parse(address).ok()?;
        let id = shape_of(&address)?;
        self.is_locked(id).then(|| locked_words(id))
    }
}

#[cfg(test)]
#[path = "lock_tests.rs"]
#[allow(clippy::unwrap_used)]
mod tests;
