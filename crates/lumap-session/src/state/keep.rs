//! Keeping what was changed while live, and going live by itself when the computer starts.
//!
//! In show mode edits are locked and a controller's values are not edits: they move the show
//! and are gone when it closes. A projector's own settings are different. A soft edge widened
//! from the phone or the lab while the room was live (`/output/<id>/blend/<edge>/width`), a
//! brightness turned down for the evening, belong to the rig, not to the moment, and a room
//! that comes back after a restart must come back with them. So every value under `/output/`
//! that arrives while live is written to the show file by itself, a moment after the last one.
//! So is the ambient scene: a clock or a sound put on the wall while live is part of the room,
//! and a restart must not take it away. So are the automation rules: a rule switched on,
//! edited or added while live runs the room tomorrow too. Nothing else of the live show is
//! written.

use super::Editor;
use lumap_core::params::ParamPatch;
use lumap_core::project::{Project, OWN_SOURCE};
use lumap_core::words::count;
use std::path::Path;

/// Seconds after the last change before it is written: a fader being moved writes once.
pub const SETTLE_SECONDS: f64 = 2.0;

/// Output settings changed while live and not yet in the show file.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    /// The changes, oldest first; a later one for the same address replaces the earlier.
    patches: Vec<ParamPatch>,
    /// The ambient scene was changed while live.
    ambient: bool,
    /// The automation rules were changed while live.
    rules: bool,
    /// When the last one came, on the show clock.
    last: Option<f64>,
    /// The earlier versions being kept, and what they have to say.
    pub(super) versions: super::session::Versions,
}

impl Kept {
    /// True while something waits to be written.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !self.patches.is_empty() || self.ambient || self.rules
    }
}

/// Puts `from`'s ambient scene, and the sources made for its pieces, into `show`; every other
/// part of `show` stays as it is.
pub fn keep_ambient(show: &mut Project, from: &Project) {
    show.ambient = from.ambient.clone();
    // The room lamp's ambient shade goes with the scene (an atmosphere sets it).
    show.game.lightbar.ambient_lamp = from.game.lightbar.ambient_lamp;
    show.game.lightbar.ambient_rgb = from.game.lightbar.ambient_rgb;
    show.sources.retain(|s| !s.id.starts_with(OWN_SOURCE));
    show.sources.extend(
        from.sources
            .iter()
            .filter(|s| s.id.starts_with(OWN_SOURCE))
            .cloned(),
    );
}

/// True for a value that belongs to a projector and is kept when changed live.
#[must_use]
pub fn kept_when_live(patch: &ParamPatch) -> bool {
    patch.address.segments().first().map(String::as_str) == Some("output")
}

impl Editor {
    /// Notes a controller's value that was applied while live, if it is one that is kept.
    /// A rule's value is not kept: the rule sets it again the next time it fires, and the
    /// projector's own setting stays the one a person chose.
    pub(super) fn keep_live(&mut self, patch: &ParamPatch, now: f64) {
        if !self.show_mode || !kept_when_live(patch) || self.path.is_none() || self.rule_is_acting()
        {
            return;
        }
        self.kept.patches.retain(|p| p.address != patch.address);
        self.kept.patches.push(patch.clone());
        self.kept.last = Some(now);
    }

    /// Notes that the ambient scene was changed while live, to be written with the rest.
    pub(super) fn keep_ambient_live(&mut self) {
        if !self.show_mode || self.path.is_none() {
            return;
        }
        self.kept.ambient = true;
        self.kept.last = Some(self.sources.time());
    }

    /// Notes that the automation rules were changed while live, to be written with the rest.
    pub(super) fn keep_rules_live(&mut self) {
        if !self.show_mode || self.path.is_none() {
            return;
        }
        self.kept.rules = true;
        self.kept.last = Some(self.sources.time());
    }

    /// Writes the kept output settings into the show file once they have settled for
    /// [`SETTLE_SECONDS`] (at once with `now = f64::INFINITY`). Only those values change in the
    /// file: an edit made before going live and not saved stays unsaved. Returns true when it
    /// wrote.
    pub fn write_kept(&mut self, now: f64) -> bool {
        // A consent change not kept yet is tried again here, on every frame (at most every
        // few seconds), until it is; on closing and leaving show mode once more in full.
        if now.is_infinite() {
            self.keep_consents_before_closing();
        } else {
            self.keep_consents();
        }
        let settled = self
            .kept
            .last
            .is_some_and(|last| now - last >= SETTLE_SECONDS);
        if !settled {
            return false;
        }
        if let Some(path) = self.path.clone() {
            // Both files are read and written again below: what either still holds that belongs
            // to this computer is on its disk first, or they stay as they are for now.
            self.take_in_file(&path);
            for auto in crate::autosave::written_places(&path) {
                self.take_in_file(&auto);
            }
            if !self.settle_private().safe {
                self.kept.last = Some(self.sources.time());
                self.status = format!(
                    "what was changed live was not saved: {}",
                    super::private_here::NOT_SAFE_YET
                );
                log::warn!("{}", self.status);
                return false;
            }
        }
        if self.kept_out_of_newer_file() {
            self.kept.patches.clear();
            (self.kept.ambient, self.kept.rules) = (false, false);
            self.kept.last = None;
            return false;
        }
        let patches = std::mem::take(&mut self.kept.patches);
        let ambient = std::mem::take(&mut self.kept.ambient);
        let rules = std::mem::take(&mut self.kept.rules);
        self.kept.last = None;
        let Some(path) = self.path.clone() else {
            return false;
        };
        let put_into = |file: &Path| {
            Project::load(file).and_then(|mut show| {
                show.take_private();
                for patch in &patches {
                    if let Err(e) = show.apply_patch(patch) {
                        log::warn!("not kept in the show: {e}");
                    }
                }
                if ambient {
                    keep_ambient(&mut show, &self.project);
                }
                if rules {
                    show.rules.clone_from(&self.project.rules);
                }
                // An autosave stays the work of the editor that wrote it.
                crate::autosave::save_keeping_mark(&show, file).map(|()| show)
            })
        };
        let written = put_into(&path);
        // Edits nobody has saved wait in the autosave: bringing them back must not turn the
        // projector back to how it was before the show.
        for auto in crate::autosave::written_places(&path).filter(|a| a.is_file()) {
            let brought_back = self
                .autosave_adopted
                .as_ref()
                .is_some_and(|(adopted, _)| *adopted == auto)
                && self.wrote_autosave(&auto);
            match put_into(&auto) {
                // Still the work this editor brought back, now with what was changed live.
                Ok(_) if brought_back => {
                    let holds = std::fs::read_to_string(&auto).ok();
                    self.autosave_adopted = Some((auto, holds));
                }
                Ok(_) => {}
                Err(e) => log::warn!("what was changed live is not in the autosave: {e}"),
            }
        }
        match written {
            Ok(show) => {
                log::info!(
                    "kept {settings}{}{} changed live in {}",
                    if ambient {
                        " and the ambient scene"
                    } else {
                        ""
                    },
                    if rules { " and the rules" } else { "" },
                    path.display(),
                    settings = count(patches.len(), "projector setting")
                );
                if show == self.project {
                    self.dirty = false;
                    self.drop_autosave();
                }
                true
            }
            Err(e) => {
                self.status = format!("what was changed live was not saved: {e}");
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
        // Asked for whatever the scene holds: one with nothing to draw now keeps the wall dark,
        // and lights it when the clock reaches a part of the day it has a piece for.
        self.ambient.show();
        self.status = "started with the computer: live".into();
        log::info!(
            "started with the computer: live with {windows}{}",
            if self.project.ambient.pieces.is_empty() {
                ", no ambient scene"
            } else {
                ", the ambient scene up"
            },
            windows = count(self.open_outputs.len(), "projector window")
        );
    }
}
