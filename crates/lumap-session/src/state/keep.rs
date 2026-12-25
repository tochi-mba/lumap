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
use crate::autosave;
use lumap_core::params::ParamPatch;
use lumap_core::project::{Project, ProjectError, OWN_SOURCE};
use lumap_core::words::count;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Seconds after the last change before it is written: a fader being moved writes once.
pub const SETTLE_SECONDS: f64 = 2.0;

/// Snapshot of the ambient scene and its rig-owned lamp shade and generated sources.
#[derive(Debug, Clone)]
pub struct AmbientKeep {
    ambient: lumap_core::project::Ambient,
    ambient_lamp: lumap_core::haptics::AmbientLampMode,
    ambient_rgb: [u8; 3],
    own_sources: Vec<lumap_core::project::Source>,
}

impl AmbientKeep {
    /// Captures the ambient state of `project`.
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        Self {
            ambient: project.ambient.clone(),
            ambient_lamp: project.game.lightbar.ambient_lamp,
            ambient_rgb: project.game.lightbar.ambient_rgb,
            own_sources: project
                .sources
                .iter()
                .filter(|s| s.id.starts_with(OWN_SOURCE))
                .cloned()
                .collect(),
        }
    }

    /// Writes this ambient snapshot into `show`, leaving every other part of `show` intact.
    pub fn apply_to(&self, show: &mut Project) {
        show.ambient = self.ambient.clone();
        show.game.lightbar.ambient_lamp = self.ambient_lamp;
        show.game.lightbar.ambient_rgb = self.ambient_rgb;
        show.sources.retain(|s| !s.id.starts_with(OWN_SOURCE));
        show.sources.extend(self.own_sources.iter().cloned());
    }
}

/// Live changes and real unsaved edits for a show that left the wall in a playlist whose folder
/// could not be written at the switch.
///
/// Summary of every failure row handled by [`Kept`] and [`autosave`]:
///
/// | Row | Kept in | Draw thread writes? | Close / reopen behaviour |
/// |---|---|---|---|
/// | Folder unwritable | `Kept::left` + settings fallback | No (backoff 5 s..5 min) | Flushed when show ends; else closing warns |
/// | Folder away | `Kept::left` + settings fallback | No (dead folder skipped) | Next-show error names the safety copy |
/// | Settings folder unwritable too | `Kept::left` in memory only | No | Never claims safety copy; closing warns |
/// | lumap closed from the show | Flushed on exit (1 read/show) | N/A | Failures stay in `Kept::left` and warn |
/// | Power cut | Settings fallback on disk | N/A | `autosave::recoverable` finds it on restart |
#[derive(Debug, Clone)]
pub struct LeftShow {
    /// Path of the show file these changes belong to.
    pub path: PathBuf,
    /// Rig settings changed live (`/output/...`), oldest first, never cue levels.
    pub patches: Vec<ParamPatch>,
    /// Ambient scene changed live, if any.
    pub ambient: Option<AmbientKeep>,
    /// Automation rules changed live, if any.
    pub rules: Option<Vec<lumap_core::rules::Rule>>,
    /// Full project snapshot ONLY when the person actually had unsaved edits (`dirty == true`).
    pub unsaved: Option<Project>,
    /// Fallback safety copy path in lumap's own folder, if written.
    pub fallback_path: Option<PathBuf>,
    /// True ONLY when the last write to `fallback_path` succeeded.
    pub fallback_written: bool,
    /// Error from the last fallback write attempt, if it failed.
    pub fallback_error: Option<String>,
    /// Editor writer id used when storing the fallback safety copy.
    pub autosave_id: String,
    /// Plain-English notes when two rounds of the same show changed the same rig setting.
    pub round_conflicts: Vec<String>,
}

impl LeftShow {
    /// True when this record holds any real live rig change or unsaved person edit.
    #[must_use]
    pub fn has_changes(&self) -> bool {
        !self.patches.is_empty()
            || self.ambient.is_some()
            || self.rules.is_some()
            || self.unsaved.is_some()
    }

    /// Merges a later round of the same show into this one without three-way merging by id.
    /// Surface/cue ordering, renames, and deletions from the unsaved project are preserved intact.
    /// Where both rounds changed the same `/output/...` setting to different values, the later
    /// wins and a plain-English note is added to [`Self::round_conflicts`].
    pub fn merge_round(&mut self, later: Self) {
        for patch in later.patches {
            if let Some(pos) = self.patches.iter().position(|p| p.address == patch.address) {
                if self.patches[pos].value != patch.value {
                    self.round_conflicts.push(format!(
                        "{} was changed twice in {} (later value kept).",
                        patch.address,
                        self.path.display()
                    ));
                }
                self.patches[pos] = patch;
            } else {
                self.patches.push(patch);
            }
        }
        if later.ambient.is_some() {
            self.ambient = later.ambient;
        }
        if later.rules.is_some() {
            self.rules = later.rules;
        }
        if later.unsaved.is_some() {
            self.unsaved = later.unsaved;
        }
        self.round_conflicts.extend(later.round_conflicts);
    }

    /// Applies the live rig changes (patches, ambient, rules) onto `show`.
    pub fn apply_rig_to(&self, show: &mut Project) {
        for patch in &self.patches {
            if let Err(e) = show.apply_patch(patch) {
                log::warn!("not kept in the show: {e}");
            }
        }
        if let Some(ambient) = &self.ambient {
            ambient.apply_to(show);
        }
        if let Some(rules) = &self.rules {
            show.rules.clone_from(rules);
        }
    }

    /// Builds the project to write to the fallback safety copy, starting from `unsaved` if the
    /// person had unsaved edits or from `live_project` otherwise.
    #[must_use]
    pub fn snapshot_for_fallback(&self, fallback_base: &Project) -> Project {
        let mut copy = self
            .unsaved
            .clone()
            .unwrap_or_else(|| fallback_base.clone());
        self.apply_rig_to(&mut copy);
        copy
    }
}

/// Summary returned by [`Editor::flush_left_with`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FlushReport {
    /// Number of waiting shows successfully written to their own files.
    pub written: usize,
    /// Number of waiting shows still kept in memory because their files could not be written.
    pub failed: usize,
    /// Errors reported for shows that stayed in memory.
    pub errors: Vec<String>,
}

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
    /// Shows that left the wall during a playlist with changes not yet in their show file.
    pub left: Vec<LeftShow>,
    /// Folders that already failed during this live session (never written on the draw thread).
    dead_folders: Vec<PathBuf>,
    /// The earlier versions being kept, and what they have to say.
    pub(super) versions: super::session::Versions,
}

impl Kept {
    /// True while something waits to be written for the open show.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !self.patches.is_empty() || self.ambient || self.rules
    }

    /// True when a folder is already known to be unwritable/away during this live session.
    #[must_use]
    pub fn folder_is_dead(&self, path: &Path) -> bool {
        let folder = path.parent().unwrap_or(path);
        self.dead_folders.iter().any(|d| d == folder)
    }

    /// Marks `path`'s folder as dead for the remainder of this live session (or until recovery).
    pub fn mark_folder_dead(&mut self, path: &Path) {
        let folder = path.parent().unwrap_or(path).to_path_buf();
        if !self.dead_folders.contains(&folder) {
            self.dead_folders.push(folder);
        }
    }

    /// Clears `path`'s folder from the dead list after a successful write.
    pub fn mark_folder_alive(&mut self, path: &Path) {
        let folder = path.parent().unwrap_or(path);
        self.dead_folders.retain(|d| d != folder);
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
    /// Carries waiting left-show records and dead-folder marks from `old` when a playlist moves
    /// to the next show.
    pub fn carry_kept_from(&mut self, old: &mut Editor) {
        for record in old.kept.left.drain(..) {
            if let Some(existing) = self.kept.left.iter_mut().find(|l| l.path == record.path) {
                existing.merge_round(record);
            } else {
                self.kept.left.push(record);
            }
        }
        for dead in old.kept.dead_folders.drain(..) {
            if !self.kept.dead_folders.contains(&dead) {
                self.kept.dead_folders.push(dead);
            }
        }
    }

    /// True when any show that left the wall still has changes not yet written to its show file.
    #[must_use]
    pub fn has_unwritten_left_shows(&self) -> bool {
        !self.kept.left.is_empty()
    }

    /// Plain-English warning to show before closing lumap when shows that left the wall still
    /// hold live changes or unsaved edits not yet written to their own files. Never claims the
    /// changes are in lumap's safety copy unless the last write there succeeded.
    #[must_use]
    pub fn unwritten_left_warning(&self) -> Option<String> {
        if self.kept.left.is_empty() {
            return None;
        }
        let mut in_copy = Vec::new();
        let mut nowhere = Vec::new();
        for item in &self.kept.left {
            let name = item.path.file_name().map_or_else(
                || item.path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            if item.fallback_written {
                in_copy.push(name);
            } else {
                nowhere.push(name);
            }
        }
        let mut parts = Vec::new();
        if !nowhere.is_empty() {
            parts.push(format!(
                "Live changes for {} could not be written to the show file or lumap's safety \
                 copy. Closing now loses them.",
                nowhere.join(", ")
            ));
        }
        if !in_copy.is_empty() {
            parts.push(format!(
                "Live changes for {} are in lumap's safety copy, not yet in the show file.",
                in_copy.join(", ")
            ));
        }
        Some(parts.join(" "))
    }

    /// Stashes the current show's pending live rig changes and (only if `self.dirty`) unsaved
    /// edits into [`Kept::left`] and attempts a safety copy inside `fallback_dir_override` (or
    /// lumap's own settings folder). Never overwrites another editor's safety copy.
    pub fn stash_left_show(&mut self, fallback_dir_override: Option<&Path>) -> bool {
        let Some(path) = self.path.clone() else {
            return false;
        };
        let has_rig = self.kept.waiting();
        if !has_rig && !self.dirty {
            return false;
        }
        let patches = std::mem::take(&mut self.kept.patches);
        let ambient = std::mem::take(&mut self.kept.ambient)
            .then(|| AmbientKeep::from_project(&self.project));
        let rules = std::mem::take(&mut self.kept.rules).then(|| self.project.rules.clone());
        self.kept.last = None;
        let unsaved = self.dirty.then(|| self.for_the_file(&self.project));
        let record = LeftShow {
            path: path.clone(),
            patches,
            ambient,
            rules,
            unsaved,
            fallback_path: None,
            fallback_written: false,
            fallback_error: None,
            autosave_id: self.autosave_id.clone(),
            round_conflicts: Vec::new(),
        };
        let idx = if let Some(pos) = self.kept.left.iter().position(|l| l.path == path) {
            self.kept.left[pos].merge_round(record);
            pos
        } else {
            self.kept.left.push(record);
            self.kept.left.len() - 1
        };

        let dir = fallback_dir_override
            .map(Path::to_path_buf)
            .or_else(autosave::fallback_dir);
        let snapshot = self.kept.left[idx].snapshot_for_fallback(&self.for_the_file(&self.project));
        let writer = self.autosave_id.clone();
        let entry = &mut self.kept.left[idx];
        if let Some(dir) = dir {
            let mut target = autosave::fallback_path_in(&dir, &path);
            // Never overwrite an earlier evening's / another editor's safety copy.
            if target.is_file() && autosave::written_by(&target).as_deref() != Some(writer.as_str())
            {
                let name = target
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                target = dir.join(format!("{name}.session-{writer}.autosave"));
            }
            match autosave::write(&snapshot, &target, &writer) {
                Ok(()) => {
                    entry.fallback_path = Some(target);
                    entry.fallback_written = true;
                    entry.fallback_error = None;
                    true
                }
                Err(e) => {
                    entry.fallback_written = false;
                    entry.fallback_error = Some(e.to_string());
                    log::warn!(
                        "safety copy for {} could not be written in lumap's folder: {e}",
                        path.display()
                    );
                    false
                }
            }
        } else {
            entry.fallback_written = false;
            entry.fallback_error = Some("lumap's settings folder is not available".into());
            false
        }
    }

    /// Flushes waiting shows from [`Kept::left`] using the provided `load` and `save` functions.
    /// Reads each waiting show's file **at most once** before writing. Any show that fails stays
    /// in [`Kept::left`] so nothing is dropped and closing still warns the person.
    pub fn flush_left_with(
        &mut self,
        mut load: impl FnMut(&Path) -> Result<Project, ProjectError>,
        mut save: impl FnMut(&Project, &Path) -> Result<(), ProjectError>,
    ) -> FlushReport {
        let mut report = FlushReport::default();
        let items = std::mem::take(&mut self.kept.left);
        let mut remaining = Vec::new();
        for mut item in items {
            let result = load(&item.path).and_then(|mut show| {
                show.take_private();
                item.apply_rig_to(&mut show);
                save(&show, &item.path)
            });
            match result {
                Ok(()) => {
                    report.written += 1;
                    self.kept.mark_folder_alive(&item.path);
                    let safe_to_drop_fallback = match &item.unsaved {
                        None => true,
                        Some(unsaved) => {
                            let sibling = autosave::autosave_path(&item.path);
                            let can_write = !sibling.is_file()
                                || autosave::written_by(&sibling).as_deref()
                                    == Some(item.autosave_id.as_str());
                            if can_write {
                                let mut snapshot = unsaved.clone();
                                item.apply_rig_to(&mut snapshot);
                                autosave::write(&snapshot, &sibling, &item.autosave_id).is_ok()
                            } else {
                                false
                            }
                        }
                    };
                    if safe_to_drop_fallback {
                        if let Some(fb) = item.fallback_path.take().filter(|fb| {
                            autosave::written_by(fb).as_deref() == Some(item.autosave_id.as_str())
                        }) {
                            autosave::remove(&fb);
                        }
                    } else if let Some(fb) = &item.fallback_path {
                        log::warn!(
                            "kept fallback {} (unsaved edits not beside {})",
                            fb.display(),
                            item.path.display()
                        );
                    }
                }
                Err(e) => {
                    report.failed += 1;
                    report.errors.push(format!("{}: {e}", item.path.display()));
                    self.kept.mark_folder_dead(&item.path);
                    // Preserve the item so closing still knows changes are not on disk!
                    remaining.push(item);
                }
            }
        }
        self.kept.left = remaining;
        report
    }

    /// Flushes all waiting shows that left the wall in a playlist to their real files, reading
    /// each show file at most once.
    pub fn flush_left(&mut self) -> FlushReport {
        self.flush_left_with(Project::load, Project::save)
    }

    /// Writes the kept output settings for a playlist switch without retrying a dead folder.
    /// If the folder is already failing/dead, or the single write fails, the changes are stashed
    /// into [`Kept::left`] with a fallback safety copy in lumap's own folder.
    pub fn keep_for_playlist_switch(&mut self) -> bool {
        let Some(path) = self.path.clone() else {
            return false;
        };
        if !self.kept.waiting() && !self.dirty {
            return false;
        }
        if self.autosave.is_failing() || self.kept.folder_is_dead(&path) {
            self.stash_left_show(None);
            return false;
        }
        let wrote_rig = if self.kept.waiting() {
            self.write_kept_once()
        } else {
            true
        };
        if !wrote_rig {
            self.stash_left_show(None);
            return false;
        }
        if self.dirty {
            if let Err(e) = self.write_autosave(Instant::now()) {
                log::warn!("autosave before the next show: {e}");
                self.stash_left_show(None);
                return false;
            }
        }
        true
    }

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
            let flushed = self.flush_left();
            if flushed.failed > 0 {
                log::warn!(
                    "some live changes from earlier playlist shows could not be written: {}",
                    flushed.errors.join("; ")
                );
            }
        } else {
            self.keep_consents();
            // Never touch a known-dead folder on the draw thread during a live show.
            if let Some(path) = self.path.as_deref() {
                if self.show_mode && (self.autosave.is_failing() || self.kept.folder_is_dead(path))
                {
                    return false;
                }
            }
        }
        let settled = self
            .kept
            .last
            .is_some_and(|last| now - last >= SETTLE_SECONDS);
        if !settled {
            return false;
        }
        self.write_kept_once()
    }

    /// Performs a single write of the open show's pending live rig settings (no retry loop).
    fn write_kept_once(&mut self) -> bool {
        if let Some(path) = self.path.clone() {
            // Both files are read and written again below: what either still holds that belongs
            // to this computer is on its disk first, or they stay as they are for now.
            self.take_in_file(&path);
            self.take_in_file(&autosave::autosave_path(&path));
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
                autosave::save_keeping_mark(&show, file).map(|()| show)
            })
        };
        let written = put_into(&path);
        // Edits nobody has saved wait in the autosave: bringing them back must not turn the
        // projector back to how it was before the show.
        let auto = autosave::autosave_path(&path);
        if auto.is_file() {
            if let Err(e) = put_into(&auto) {
                log::warn!("what was changed live is not in the autosave: {e}");
            }
        }
        match written {
            Ok(show) => {
                self.kept.mark_folder_alive(&path);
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
                self.kept.mark_folder_dead(&path);
                // Put the rig changes back and stash into fallback so nothing is lost.
                self.kept.patches = patches;
                self.kept.ambient = ambient;
                self.kept.rules = rules;
                self.stash_left_show(None);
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
        self.restore_night_sleep(self.sources.time());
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod playlist_tests {
    use super::*;
    use lumap_core::cues::Cue;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    use lumap_core::project::demo_project;

    fn rig_patch(addr: &str, v: f64) -> ParamPatch {
        ParamPatch {
            address: ParamAddress::parse(addr).unwrap(),
            value: ParamValue::Number(v),
        }
    }

    fn saved_show(dir: &Path, name: &str) -> (PathBuf, Editor) {
        let path = dir.join(name);
        demo_project().save(&path).unwrap();
        let e = Editor::open(&path).unwrap();
        (path, e)
    }

    /// Row 1: folder unwritable -> changes kept in `Kept::left` + settings fallback, no draw-thread retry.
    #[test]
    fn playlist_row_folder_unwritable_keeps_live_changes_in_fallback_and_backs_off() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "unwritable.lumap.toml");
        e.enter_show_mode();
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.72), 1.0));
        // Replace show file with a directory so writing fails on the real filesystem.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();

        assert!(!e.keep_for_playlist_switch());
        assert!(e.kept.folder_is_dead(&path));
        assert_eq!(e.kept.left.len(), 1);
        assert!(e.kept.left[0].fallback_written);
        let fb = e.kept.left[0].fallback_path.clone().unwrap();
        assert!(fb.is_file());
        assert_eq!(
            Project::load(&fb).unwrap().outputs[1].color.brightness,
            0.72
        );
        // Subsequent frames during show mode skip the dead folder immediately.
        assert!(!e.write_kept(100.0));
        let warn = e.unwritten_left_warning().unwrap();
        assert!(warn.contains("lumap's safety copy"), "{warn}");

        // Clean up fallback.
        let _ = std::fs::remove_file(&fb);
    }

    /// Row 2: folder away -> never writes on draw thread, missing-show notice names safety copy.
    #[test]
    fn playlist_row_folder_away_never_writes_on_draw_thread_and_names_safety_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "away.lumap.toml");
        e.enter_show_mode();
        assert!(e.handle_control(&rig_patch("/output/left/blend/right/width", 0.42), 1.0));
        // Simulate unmounted/removed folder.
        std::fs::remove_file(&path).unwrap();
        let away = dir.path().join("gone-drive").join("away.lumap.toml");
        e.path = Some(away.clone());
        e.kept.mark_folder_dead(&away);

        assert!(!e.keep_for_playlist_switch());
        assert!(!e.write_kept(50.0));
        let fb = e.kept.left[0].fallback_path.clone().unwrap();
        assert_eq!(autosave::recoverable(&away), Some(fb.clone()));

        let notice = autosave::missing_show_notice(&away, "The drive was disconnected");
        assert!(notice.contains("safety copy"), "{notice}");
        assert!(notice.contains(&fb.display().to_string()), "{notice}");
        let _ = std::fs::remove_file(&fb);
    }

    /// Row 3: settings folder unwritable too -> never claims safety copy, warns before close.
    #[test]
    fn playlist_row_settings_folder_unwritable_never_claims_safety_copy_and_warns_before_close() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "both-bad.lumap.toml");
        e.enter_show_mode();
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.55), 1.0));
        // Put a regular file where the fallback folder would be created so writing there fails.
        let blocked_fb = dir.path().join("blocked-settings-file");
        std::fs::write(&blocked_fb, b"not a dir").unwrap();

        assert!(!e.stash_left_show(Some(&blocked_fb)));
        assert_eq!(e.kept.left.len(), 1);
        assert!(!e.kept.left[0].fallback_written);
        assert!(e.kept.left[0].fallback_error.is_some());

        let warn = e.unwritten_left_warning().unwrap();
        assert!(
            !warn.contains("are in lumap's safety copy"),
            "must never falsely claim safety copy: {warn}"
        );
        assert!(warn.contains("Closing now loses them"), "{warn}");
        assert!(path.exists());
    }

    /// Row 4: lumap closed from the show -> each waiting show file read at most once, failures kept.
    #[test]
    fn playlist_row_closed_from_show_reads_each_file_at_most_once_and_retains_failures() {
        let dir = tempfile::tempdir().unwrap();
        let (p1, mut e1) = saved_show(dir.path(), "one.lumap.toml");
        let (p2, mut e2) = saved_show(dir.path(), "two.lumap.toml");
        e1.enter_show_mode();
        e2.enter_show_mode();
        assert!(e1.handle_control(&rig_patch("/output/right/brightness", 0.6), 1.0));
        assert!(e2.handle_control(&rig_patch("/output/right/brightness", 0.4), 1.0));
        let _ = e1.stash_left_show(None);
        let _ = e2.stash_left_show(None);
        e2.carry_kept_from(&mut e1);
        assert_eq!(e2.kept.left.len(), 2);

        let mut reads = std::collections::HashMap::<PathBuf, usize>::new();
        let report = e2.flush_left_with(
            |p| {
                *reads.entry(p.to_path_buf()).or_insert(0) += 1;
                if p == p2 {
                    Err(
                        std::io::Error::new(std::io::ErrorKind::TimedOut, "share did not answer")
                            .into(),
                    )
                } else {
                    Project::load(p)
                }
            },
            Project::save,
        );
        assert_eq!(reads.get(&p1).copied(), Some(1), "read show 1 once");
        assert_eq!(reads.get(&p2).copied(), Some(1), "read show 2 once");
        assert_eq!(report.written, 1);
        assert_eq!(report.failed, 1);
        assert_eq!(Project::load(&p1).unwrap().outputs[1].color.brightness, 0.6);
        // Failed show stays in `Kept::left` so closing still warns!
        assert_eq!(e2.kept.left.len(), 1);
        assert_eq!(e2.kept.left[0].path, p2);
        assert!(e2.unwritten_left_warning().is_some());

        if let Some(fb) = &e2.kept.left[0].fallback_path {
            let _ = std::fs::remove_file(fb);
        }
    }

    /// Row 5: power cut -> fallback written in settings folder is found by `autosave::recoverable`.
    #[test]
    fn playlist_row_power_cut_fallback_is_found_by_recoverable() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "powercut.lumap.toml");
        assert!(e.edit(|p| p.name = "evening edit".into()));
        e.enter_show_mode();
        // Simulate an unwritable folder where no sibling autosave could be kept.
        let _ = std::fs::remove_file(autosave::autosave_path(&path));
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.33), 1.0));
        assert!(e.stash_left_show(None));
        let fb = e.kept.left[0].fallback_path.clone().unwrap();
        drop(e);

        let recovered = autosave::recoverable(&path).unwrap();
        assert_eq!(recovered, fb);
        let loaded = Project::load(&recovered).unwrap();
        assert_eq!(loaded.name, "evening edit");
        assert_eq!(loaded.outputs[1].color.brightness, 0.33);
        let _ = std::fs::remove_file(&fb);
    }

    /// Bug 2: two rounds preserve surface/cue order & deletions without 3-way merge, and report conflicts.
    #[test]
    fn playlist_two_rounds_preserve_order_deletions_and_report_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "rounds.lumap.toml");
        // Round 1: reorder surfaces, delete a surface if more than 1, add cues in specific order, change brightness.
        let mut round1_proj = demo_project();
        let removed_id = round1_proj.surfaces.pop().map(|s| s.id);
        round1_proj.cues.push(Cue {
            id: "c2".into(),
            name: "Second".into(),
            fade_seconds: 1.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: std::collections::BTreeMap::new(),
        });
        round1_proj.cues.insert(
            0,
            Cue {
                id: "c1".into(),
                name: "First".into(),
                fade_seconds: 1.0,
                follow_seconds: None,
                wait_for_go: false,
                role: None,
                values: std::collections::BTreeMap::new(),
            },
        );
        let mut first = LeftShow {
            path: path.clone(),
            patches: vec![rig_patch("/output/right/brightness", 0.4)],
            ambient: None,
            rules: None,
            unsaved: Some(round1_proj.clone()),
            fallback_path: None,
            fallback_written: false,
            fallback_error: None,
            autosave_id: e.autosave_id.clone(),
            round_conflicts: Vec::new(),
        };
        let second = LeftShow {
            path: path.clone(),
            patches: vec![rig_patch("/output/right/brightness", 0.8)],
            ambient: None,
            rules: None,
            unsaved: None,
            fallback_path: None,
            fallback_written: false,
            fallback_error: None,
            autosave_id: e.autosave_id.clone(),
            round_conflicts: Vec::new(),
        };
        first.merge_round(second);
        assert_eq!(first.round_conflicts.len(), 1);
        assert!(first.round_conflicts[0].contains("later value kept"));
        let snap = first.snapshot_for_fallback(&e.project);
        assert_eq!(snap.outputs[1].color.brightness, 0.8);
        let cue_ids: Vec<_> = snap.cues.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(cue_ids, ["c1", "c2"]);
        if let Some(id) = removed_id {
            assert!(snap.surface(&id).is_none(), "deleted surface never returns");
        }
        e.kept.left.push(first);
    }

    /// Bug 3: cue levels alone leave no safety copy and no close warning.
    #[test]
    fn playlist_cues_only_leave_no_safety_copy_and_no_close_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cues-only.lumap.toml");
        let mut p = demo_project();
        let mut values = std::collections::BTreeMap::new();
        values.insert("/surface/logo/opacity".into(), ParamValue::Number(0.2));
        values.insert("/show/master".into(), ParamValue::Number(0.5));
        p.cues.push(Cue {
            id: "c1".into(),
            name: "Dim".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values,
        });
        p.save(&path).unwrap();
        let mut e = Editor::open(&path).unwrap();
        e.enter_show_mode();
        assert!(e.cue_go(0, 0.0));
        e.tick_show(0.1);
        assert!(!e.kept.waiting());
        assert!(!e.dirty);
        assert!(!e.stash_left_show(None));
        assert!(e.kept.left.is_empty());
        assert_eq!(e.unwritten_left_warning(), None);
    }

    /// Note from `hands-off-switch-while-live`: healthy switch writes live rig changes <2 s old.
    #[test]
    fn playlist_healthy_switch_keeps_live_change_made_under_two_seconds_ago() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "fast-switch.lumap.toml");
        e.enter_show_mode();
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.65), 10.0));
        // Only 0.1 s elapsed (< SETTLE_SECONDS = 2.0 s).
        assert!(!e.write_kept(10.1));
        assert!(e.keep_for_playlist_switch());
        assert_eq!(
            Project::load(&path).unwrap().outputs[1].color.brightness,
            0.65
        );
        assert!(e.kept.left.is_empty());
    }

    /// Regression test: flushing rig patches must NEVER delete a fallback holding unsaved edits.
    #[test]
    fn flush_left_with_preserves_unsaved_edits_in_sibling_or_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut e) = saved_show(dir.path(), "keep-unsaved.lumap.toml");
        assert!(e.edit(|p| p.name = "person unsaved edit".into()));
        e.enter_show_mode();
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.44), 1.0));
        assert!(e.stash_left_show(None));
        let fb = e.kept.left[0].fallback_path.clone().unwrap();
        // Case 1: sibling autosave belongs to another editor -> fallback must stay on disk!
        let sibling = autosave::autosave_path(&path);
        let mut other = demo_project();
        other.name = "other window".into();
        autosave::write(&other, &sibling, "other-editor-id").unwrap();
        assert_eq!(e.flush_left().written, 1);
        assert_eq!(
            Project::load(&path).unwrap().outputs[1].color.brightness,
            0.44
        );
        assert!(
            fb.is_file(),
            "fallback must NOT be deleted when sibling is occupied"
        );
        assert_eq!(Project::load(&fb).unwrap().name, "person unsaved edit");
        assert_eq!(Project::load(&sibling).unwrap().name, "other window");
        // Case 2: sibling is free -> unsaved edits move to sibling (with rig patch) before fallback goes.
        let _ = std::fs::remove_file(&sibling);
        e.dirty = true;
        e.project.name = "person unsaved edit two".into();
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.52), 2.0));
        assert!(e.stash_left_show(None));
        let fb2 = e.kept.left[0].fallback_path.clone().unwrap();
        assert_eq!(e.flush_left().written, 1);
        assert!(!fb2.exists(), "fallback removed only after sibling saved");
        let kept_sibling = Project::load(&sibling).unwrap();
        assert_eq!(kept_sibling.name, "person unsaved edit two");
        assert_eq!(kept_sibling.outputs[1].color.brightness, 0.52);
        // Case 3: no unsaved edits -> fallback removed cleanly after flushing rig patches.
        let _ = std::fs::remove_file(&sibling);
        e.dirty = false;
        assert!(e.handle_control(&rig_patch("/output/right/brightness", 0.61), 3.0));
        assert!(e.stash_left_show(None));
        let fb3 = e.kept.left[0].fallback_path.clone().unwrap();
        assert_eq!(e.flush_left().written, 1);
        assert!(!fb3.exists(), "clean rig-only fallback removed after flush");
    }
}
