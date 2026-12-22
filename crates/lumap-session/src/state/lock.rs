//! A locked surface keeps its shape and its place. Every edit of those asks here first, whichever
//! way it came: the canvas, a key, a number, a menu, the phone, OSC, a controller or the lab.
//! What it shows and how bright it is stay free, and the show's own cues are not held up.

use super::Editor;
use lumap_core::params::ParamAddress;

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

    /// Why `address` cannot be set, when a lock is the reason.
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
