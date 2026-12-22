//! Locked surfaces. A lock holds a surface's shape, its cut-outs and the surface itself: every
//! edit of those asks here first, and here is where it is refused, with one sentence on the
//! status line. What a locked surface shows, how bright it is, and what cues play on it is not
//! held.

use super::Editor;

impl Editor {
    /// Why the shape of surface `id` may not be changed; `None` while it is not locked.
    #[must_use]
    pub fn locked_refusal(&self, id: &str) -> Option<String> {
        self.is_locked(id)
            .then(|| format!("{id} is locked. Press L to unlock it."))
    }

    /// True when surface `id` is locked, which the status line then says.
    pub fn refuse_locked(&mut self, id: &str) -> bool {
        let Some(why) = self.locked_refusal(id) else {
            return false;
        };
        self.status = why;
        true
    }

    /// Says that `locked`, out of several chosen surfaces, stay as they are. The L key is for
    /// the first chosen surface alone, so with several chosen it names the button instead.
    pub(super) fn say_locked(&mut self, locked: &[String]) {
        match locked {
            [] => {}
            [id] if self.selected_surfaces().len() == 1 => {
                self.refuse_locked(id);
            }
            [id] => {
                self.status =
                    format!("{id} is locked and stays as it is. Press Unlock all to change it.");
            }
            many => {
                self.status = format!(
                    "{} surfaces are locked and stay as they are. Press Unlock all to change them.",
                    many.len()
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "locks_tests.rs"]
#[allow(clippy::unwrap_used)]
mod tests;
