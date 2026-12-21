//! The widget settings that name a file, a folder or a place (`/source/<id>/path` and
//! `/source/<id>/place`): the owner sets them at the computer, in the inspector (an undoable
//! edit) or by opening a show file. A phone, OSC, MIDI, a rule, the lab or an assistant that
//! tries is refused, and the status line says so in a sentence; a cue an older show saved with
//! one still runs and leaves it as it is.

use super::Editor;
use lumap_core::cues::{owner_only_values, Cue};
use lumap_core::project::{owner_only_address, owner_only_refusal, ProjectError};

/// The error a refused `SetParam` answers with: the owner-only sentence for a widget's file,
/// folder or place, else `<what> <address>`.
pub(super) fn refused(address: &str, what: &str) -> String {
    if owner_only_address(address) {
        owner_only_refusal(address)
    } else {
        format!("{what} {address}")
    }
}

impl Editor {
    /// A controller's patch the project refused: `false`, after saying why on the status line
    /// when the patch named a widget's file, folder or place.
    pub(super) fn control_refused(&mut self, e: &ProjectError) -> bool {
        if let ProjectError::OwnerOnly(address) = e {
            log::warn!("control: {e}");
            self.status = owner_only_refusal(address);
        } else {
            log::debug!("control: {e}");
        }
        false
    }

    /// Starts `cue` (at `index`) at `at` on the cue runner, then [`Self::note_owner_only_cue`].
    pub(super) fn go_noting_owner_only(&mut self, cue: &Cue, index: usize, at: f64) {
        self.cues.go(&self.project, cue, index, at);
        self.note_owner_only_cue(cue);
    }

    /// Says on the status line, once per GO, that `cue` stores a widget's file, folder or place
    /// that it leaves as it is.
    pub(super) fn note_owner_only_cue(&mut self, cue: &Cue) {
        let kept = owner_only_values(cue);
        if let Some(first) = kept.first() {
            self.status = format!(
                "Cue {} stores {first}, which names a file, a folder or a place: the cue runs \
                 without it, and the widget keeps the one set in its inspector.",
                if cue.name.is_empty() {
                    &cue.id
                } else {
                    &cue.name
                }
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "owner_only_tests.rs"]
mod tests;
