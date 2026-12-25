//! The widget settings that name a file, a folder or a place (`/source/<id>/path` and
//! `/source/<id>/place`) are not live values. Every parameter change to them is refused,
//! whoever sends it (a phone, OSC, MIDI, a rule, an assistant, MCP, and the lab's `set_param`),
//! and the status line says so in a sentence; a cue an older show saved with one still runs and
//! leaves it as it is. They are set in the inspector (an undoable edit), by opening a show file,
//! or by the lab adding a whole source that already names its file: the lab has the owner's
//! power by design (this computer only, the session's token, any show it likes), as opening a
//! show does.

use super::Editor;
use lumap_core::cues::{owner_only_values, Cue};
use lumap_core::project::{owner_only_address, owner_only_refusal, ProjectError};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The error a refused `SetParam` answers with: the owner-only sentence for a widget's file,
/// folder or place, else `<what> <address>`.
pub(super) fn refused(address: &str, what: &str) -> String {
    if owner_only_address(address) {
        owner_only_refusal(address)
    } else {
        format!("{what} {address}")
    }
}

/// Whether `address` is refused for the first time in this run.
fn first_refusal(address: &str) -> bool {
    static WARNED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    WARNED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(address.to_string())
}

impl Editor {
    /// A controller's patch the project refused: `false`, after saying why on the status line
    /// when the patch named a widget's file, folder or place.
    /// The log is warned once per address in a run: a MIDI fader mapped to one sends many.
    pub(super) fn control_refused(&mut self, e: &ProjectError) -> bool {
        match e {
            ProjectError::OwnerOnly(address) => {
                if first_refusal(address) {
                    log::warn!("control: {e}");
                }
                let why = owner_only_refusal(address);
                self.status.clone_from(&why);
                self.bus.osc_waiting.last_refusal = Some((address.clone(), why));
            }
            ProjectError::UnknownParam(address) => {
                log::debug!("control: {e}");
                self.bus.osc_waiting.last_refusal = Some((
                    address.clone(),
                    format!("{address} is not an address lumap knows"),
                ));
            }
            ProjectError::BadValue(address, _) => {
                log::debug!("control: {e}");
                self.bus.osc_waiting.last_refusal = Some((
                    address.clone(),
                    format!("{address} cannot take that value"),
                ));
            }
            _ => {
                log::debug!("control: {e}");
            }
        }
        false
    }

    /// Starts `cue` (at `index`) at `at` on the cue runner, then [`Self::note_owner_only_cue`].
    pub(super) fn go_noting_owner_only(&mut self, cue: &Cue, index: usize, at: f64) {
        self.cues.go(&self.project, cue, index, at);
        self.send_cue_feedback();
        self.note_owner_only_cue(cue);
        self.moments.come_with(cue);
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
