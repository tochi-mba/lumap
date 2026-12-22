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
use lumap_core::project::{Project, ProjectError, OWN_SOURCE};
use lumap_core::words::count;
use std::path::Path;
use std::time::Instant;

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

    /// Nothing waits any more.
    pub(super) fn clear(&mut self) {
        self.patches.clear();
        (self.ambient, self.rules) = (false, false);
        self.last = None;
    }

    /// Puts what waits into `show`; the ambient scene and the rules are taken from `from`.
    fn put_in(&self, show: &mut Project, from: &Project) {
        for patch in &self.patches {
            if let Err(e) = show.apply_patch(patch) {
                log::warn!("not kept in the show: {e}");
            }
        }
        if self.ambient {
            keep_ambient(show, from);
        }
        if self.rules {
            show.rules.clone_from(&from.rules);
        }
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
    /// file: an edit made before going live and not saved stays unsaved. Once the show's folder
    /// has failed it is not tried again before the show ends: the changes wait, and are kept in
    /// lumap's own folder meanwhile. Returns true when it wrote the show file.
    pub fn write_kept(&mut self, now: f64) -> bool {
        // A consent change not kept yet is tried again here, on every frame (at most every
        // few seconds), until it is; on closing and leaving show mode once more in full.
        if now.is_infinite() {
            self.keep_consents_before_closing();
        } else {
            self.keep_consents();
        }
        let ending = now.is_infinite();
        let settled = self
            .kept
            .last
            .is_some_and(|last| now - last >= SETTLE_SECONDS);
        // At the end also what waited for it, because the show's folder failed during the show.
        if !settled && !(ending && self.kept.waiting()) {
            return false;
        }
        let Some(path) = self.path.clone() else {
            self.kept.clear();
            return false;
        };
        if !ending && self.waits_for_the_show_to_end(&crate::autosave::autosave_path(&path)) {
            self.kept.last = None;
            self.keep_live_in_own_folder(&path);
            return false;
        }
        // Both files are read and written again below: what either still holds that belongs to
        // this computer is on its disk first, or they stay as they are for now.
        self.take_in_file(&path);
        for auto in crate::autosave::written_places(&path) {
            self.take_in_file(&auto);
        }
        if !self.settle_private().safe {
            self.kept.last = Some(self.sources.time());
            // At the end the show's file is without them so far: closing asks.
            self.dirty |= ending;
            self.live_not_saved(super::private_here::NOT_SAFE_YET);
            return false;
        }
        if self.kept_out_of_newer_file() {
            self.kept.clear();
            return false;
        }
        match self.put_live_into(&path) {
            Ok(show) => {
                self.put_live_into_autosaves(&path);
                log::info!(
                    "kept {settings}{}{} changed live in {}",
                    if self.kept.ambient {
                        " and the ambient scene"
                    } else {
                        ""
                    },
                    if self.kept.rules {
                        " and the rules"
                    } else {
                        ""
                    },
                    path.display(),
                    settings = count(self.kept.patches.len(), "projector setting")
                );
                self.kept.clear();
                // The folder can be written: any notice about it is over.
                self.safety = None;
                if show == self.project {
                    self.dirty = false;
                    self.drop_autosave();
                }
                true
            }
            Err(e) => {
                let folder_failed = matches!(e, ProjectError::Io(_));
                if folder_failed {
                    // The folder is left alone from here until the show ends, its autosave too:
                    // the changes wait, and are in lumap's own folder meanwhile.
                    let beside = crate::autosave::autosave_path(&path);
                    self.safety_copy_failed(&beside, e.to_string(), Instant::now());
                    self.kept.last = None;
                    self.keep_live_in_own_folder(&path);
                } else {
                    self.put_live_into_autosaves(&path);
                }
                if ending || !folder_failed {
                    // The show's file is without them: closing asks, and the autosave goes on.
                    self.kept.clear();
                    self.dirty = true;
                }
                self.live_not_saved(&e.to_string());
                false
            }
        }
    }

    /// Says that what was changed live is not in the show's file, and `why`.
    fn live_not_saved(&mut self, why: &str) {
        self.status = format!("what was changed live was not saved: {why}");
        log::warn!("{}", self.status);
    }

    /// Puts what was changed live into the show in `file`. An autosave stays the work of the
    /// editor that wrote it.
    fn put_live_into(&self, file: &Path) -> Result<Project, ProjectError> {
        let mut show = Project::load(file)?;
        show.take_private();
        self.kept.put_in(&mut show, &self.project);
        crate::autosave::save_keeping_mark(&show, file)?;
        Ok(show)
    }

    /// Puts what was changed live into the autosaves of the show at `path` too: bringing back
    /// edits nobody has saved must not turn the projector back to how it was before the show. The
    /// one opened in place of a show that does not open stays as it was, wherever it is.
    fn put_live_into_autosaves(&mut self, path: &Path) {
        for auto in crate::autosave::written_places(path).filter(|a| a.is_file()) {
            if self.is_opened_autosave(&auto) {
                continue;
            }
            let adopted = self.autosave_adopted.as_ref();
            let brought_back =
                adopted.is_some_and(|(a, _)| *a == auto) && self.wrote_autosave(&auto);
            match self.put_live_into(&auto) {
                // Still the work this editor brought back, now with what was changed live.
                Ok(_) if brought_back => {
                    let holds = std::fs::read_to_string(&auto).ok();
                    self.autosave_adopted = Some((auto, holds));
                }
                Ok(_) => {}
                Err(e) => log::warn!("what was changed live is not in the autosave: {e}"),
            }
        }
    }

    /// While the show's folder is left alone until the show ends: puts what was changed live into
    /// the safety copy in lumap's own folder, with one write, and none when `autosave_now` has
    /// put it there already. The show's folder is not touched.
    fn keep_live_in_own_folder(&mut self, path: &Path) {
        if !self.settle_private().safe {
            self.live_not_saved(super::private_here::NOT_SAFE_YET);
            return;
        }
        let open = self.for_the_file(&self.project);
        // Only the copy that is this editor's latest: one left from before a later copy beside the
        // show lacks what that one holds, and would be offered in its place as the newer.
        let held = crate::autosave::fallback_path(path)
            .filter(|kept| self.autosaved.as_ref() == Some(kept) && self.wrote_autosave(kept))
            .and_then(|kept| Project::load(&kept).ok());
        let show = if let Some(held) = &held {
            let mut show = held.clone();
            self.kept.put_in(&mut show, &open);
            show
        } else {
            open
        };
        if held.as_ref() == Some(&show) {
            return;
        }
        let beside = crate::autosave::autosave_path(path);
        match self.write_safety_copy(&show, &beside, Instant::now()) {
            Ok(written) => self.autosaved = Some(written),
            Err(e) => self.live_not_saved(&e),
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
