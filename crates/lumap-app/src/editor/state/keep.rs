//! Keeping what was changed while live, and going live by itself when the computer starts.
//!
//! In show mode edits are locked and a controller's values are not edits: they move the show
//! and are gone when it closes. A projector's own settings are different. A soft edge widened
//! from the phone or the lab while the room was live (`/output/<id>/blend/<edge>/width`), a
//! brightness turned down for the evening, belong to the rig, not to the moment, and a room
//! that comes back after a restart must come back with them. So every value under `/output/`
//! that arrives while live is written to the show file by itself, a moment after the last one,
//! and nothing else of the live show is.

use super::Editor;
use lumap_core::params::ParamPatch;
use lumap_core::project::Project;

/// Seconds after the last change before it is written: a fader being moved writes once.
pub const SETTLE_SECONDS: f64 = 2.0;

/// Output settings changed while live and not yet in the show file.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    /// The changes, oldest first; a later one for the same address replaces the earlier.
    patches: Vec<ParamPatch>,
    /// When the last one came, on the show clock.
    last: Option<f64>,
}

impl Kept {
    /// True while something waits to be written.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !self.patches.is_empty()
    }
}

/// True for a value that belongs to a projector and is kept when changed live.
#[must_use]
pub fn kept_when_live(patch: &ParamPatch) -> bool {
    patch.address.segments().first().map(String::as_str) == Some("output")
}

impl Editor {
    /// Notes a controller's value that was applied while live, if it is one that is kept.
    pub(super) fn keep_live(&mut self, patch: &ParamPatch, now: f64) {
        if !self.show_mode || !kept_when_live(patch) || self.path.is_none() {
            return;
        }
        self.kept.patches.retain(|p| p.address != patch.address);
        self.kept.patches.push(patch.clone());
        self.kept.last = Some(now);
    }

    /// Writes the kept output settings into the show file once they have settled for
    /// [`SETTLE_SECONDS`] (at once with `now = f64::INFINITY`). Only those values change in the
    /// file: an edit made before going live and not saved stays unsaved. Returns true when it
    /// wrote.
    pub fn write_kept(&mut self, now: f64) -> bool {
        let settled = self
            .kept
            .last
            .is_some_and(|last| now - last >= SETTLE_SECONDS);
        if !settled {
            return false;
        }
        let patches = std::mem::take(&mut self.kept.patches);
        self.kept.last = None;
        let Some(path) = self.path.clone() else {
            return false;
        };
        let written = Project::load(&path).and_then(|mut show| {
            for patch in &patches {
                if let Err(e) = show.apply_patch(patch) {
                    log::warn!("not kept in the show: {e}");
                }
            }
            show.save(&path).map(|()| show)
        });
        match written {
            Ok(show) => {
                log::info!(
                    "kept {} projector setting(s) changed live in {}",
                    patches.len(),
                    path.display()
                );
                if show == self.project {
                    self.dirty = false;
                }
                true
            }
            Err(e) => {
                self.status = format!("the projector settings changed live were not saved: {e}");
                log::warn!("{}", self.status);
                false
            }
        }
    }

    /// Goes live the way a room that has just started by itself must: show mode with every
    /// projector window, and the ambient scene on the wall at once rather than after the usual
    /// quiet, until the first GO. Nothing here waits for the camera: camera content opens on
    /// a thread of its own and shows black until its first picture, and is tried again until
    /// it answers.
    pub fn start_up(&mut self) {
        self.enter_show_mode();
        // Asked for whatever the scene holds: one with nothing to draw now stays off the wall
        // by itself, and comes when the clock reaches a part of the day it has a piece for.
        self.ambient.show();
        self.status = "started with the computer: live".into();
        log::info!(
            "started with the computer: live with {} projector window(s){}",
            self.open_outputs.len(),
            if self.project.ambient.pieces.is_empty() {
                ", no ambient scene"
            } else {
                ", the ambient scene up"
            }
        );
    }
}
