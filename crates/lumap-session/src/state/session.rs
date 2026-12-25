//! Files, pending actions, autosave, show mode and recovery.

use super::{Editor, Pending, Selection};
use crate::autosave::{self};
use crate::displays::{placed_on, MonitorInfo};
use crate::scan::home;
use lumap_core::project::{Output, Project};
use lumap_core::words::count;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[path = "versions.rs"]
mod versions;
pub use versions::{no_scan_words, Versions, NOT_LIVE, PUT_BACK_STEP};

/// What the status line says when the autosave on offer is the unsaved work of the show a file
/// held before another show was saved over it (see `autosave::set_aside`), followed by its path.
pub const REPLACED_FOUND: &str = "Found the unsaved work of the show this file held before \
     another show was saved over it. Recover would put that older show in place of this one:";

/// What the status line says when the autosave on offer is the unsaved work another lumap
/// window had for this file when this file was saved from a different one (see
/// `autosave::keep_aside`), followed by its path.
pub const OTHER_FOUND: &str = "Found unsaved work that another lumap window had for this show \
     when the show was saved from a different window. Recover would put it in place of what is \
     open:";

/// What the status line says, once, when this editor's autosave is not written because another
/// window's unsaved work for this show is where it goes and could not be set aside.
pub const AUTOSAVE_HELD: &str = "Your changes are not being kept by themselves for now: \
     another lumap window's unsaved work for this show is where they would go. Save to keep them.";

/// Why the show of a party is not saved over the show that waits behind it.
pub const NOT_OVER_MINE: &str = "That file is your own show, which waits until the party is over. \
     Save the party's show under another name.";

/// The autosaves an editor gave up (see [`Editor::give_up_autosaves`]).
#[derive(Debug, Default)]
pub struct GivenUp {
    /// The one that held its edits, put back when the show does not go after all.
    pub autosaved: Option<PathBuf>,
    /// Every file of its own to delete once the show has gone.
    files: Vec<PathBuf>,
}

impl GivenUp {
    /// Deletes them now that the show has gone, but the one `on_offer` to the next show.
    pub fn remove_unless_on_offer(self, on_offer: Option<&PathBuf>) {
        for file in self.files.iter().filter(|f| Some(*f) != on_offer) {
            autosave::remove(file);
        }
    }
}

impl Editor {
    /// Asks to do `action`; returns true when it may proceed now, false when the user must
    /// first decide about unsaved changes (the action is parked in `pending`).
    pub fn request(&mut self, action: Pending) -> bool {
        if self.dirty {
            self.pending = Some(action);
            false
        } else {
            true
        }
    }

    /// Resolves a pending action: `discard` drops the changes, otherwise they were saved.
    /// Returns the action to carry out, if any.
    pub fn resolve_pending(&mut self, proceed: bool) -> Option<Pending> {
        let action = self.pending.take();
        if proceed {
            action
        } else {
            None
        }
    }

    /// Saves to the current path.
    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("no file name; use Save As".into());
        };
        self.save_as(&path)
    }

    /// Where this show's scans are kept: beside its file, or in a waiting folder of its own
    /// until it has one.
    pub fn scan_root(&self) -> PathBuf {
        if let Some(path) = &self.path {
            return crate::scan::scan_root(path);
        }
        // A show brought back from its draft goes on in the folder it had.
        self.project
            .outputs
            .iter()
            .filter_map(|o| Path::new(o.scan.as_deref()?).parent())
            .find(|root| home::is_unsaved(root))
            .map_or_else(|| self.homes.unsaved.clone(), Path::to_path_buf)
    }

    /// Where this show's walkaround photos are kept: beside its scans, or in the folder its file
    /// names when Save As found another show's photos there (see `scan::home::bring_home`).
    pub fn walkaround_dir(&self) -> PathBuf {
        crate::scan::walkaround_store::photos_of(&self.project, &self.base_dir(), &self.scan_root())
    }

    /// [`Editor::save_as`] without looking at what the file at `path` holds.
    pub(super) fn write_and_adopt(&mut self, path: &Path) -> Result<(), String> {
        lumap_core::project::register_sharing_violation_check(
            lumap_control::platform::is_sharing_violation,
        );
        if self.waits_behind_the_party(path) {
            return Err(NOT_OVER_MINE.into());
        }
        self.stop_trying();
        // A rule still being tried is ended first: the file never keeps what was only tried as
        // the clean show (`rule_tries.rs`).
        let try_ended = self.settle_try_for_saving();
        // What belongs to this computer is on its disk before the file is written without it.
        let settled = self.settle_private();
        if !settled.safe {
            return Err(super::private_here::NOT_SAFE_YET.into());
        }
        let mut project = self.project.clone();
        let left_behind = home::bring_home(&mut project, self.path.as_deref(), path);
        // Another file's autosave is not this window's to delete: it is checked against that
        // file as it was before this show goes over it (see `autosave::set_aside`).
        let replaced = (self.path.as_deref() != Some(path)
            && autosave::autosave_path(path).is_file())
        .then(|| Project::load(path).ok());
        // The file keeps the consents its author gave; only this computer's book decides
        // what is on here. What it held before is kept as an earlier version.
        self.write_show(path, &project)?;
        // Copies of this editor's work set aside beside the file it had are saved here now.
        if let Some(old) = self.path.as_deref().filter(|old| *old != path) {
            self.drop_own_asides(old);
        }
        let moved = self.path.as_deref() != Some(path);
        let before = self.base_dir();
        // After the file is written: a save that fails leaves the photos where they were.
        let folder = super::folder_of(Some(path));
        let photos_stay = crate::scan::tape::follow_save(&self.project, &before, &project, &folder);
        if moved {
            if self.path.is_some() {
                self.homes.before.push(self.base_dir());
            }
            self.path = Some(path.to_path_buf());
        }
        if moved || project != self.project {
            let base = self.base_dir();
            for output in &project.outputs {
                if let Some(scan) = &output.scan {
                    let folder = lumap_sources::resolve(scan, &base);
                    self.scans.relocate(&output.id, &folder);
                }
            }
            // What is opened again stops for a moment, on the wall and in the speakers: only
            // when a file is named otherwise, or from another folder.
            let names = home::media_names(&project);
            let relative = |name: &String| !name.is_empty() && Path::new(name).is_relative();
            let again = names != home::media_names(&self.project)
                || (base != before && names.iter().any(relative));
            self.project = project;
            if again {
                self.reload_sources();
            }
        }
        let beside = autosave::autosave_path(path);
        let ours = self.recovery.as_ref() == Some(&beside) || self.wrote_autosave(&beside);
        match replaced {
            // Saved over another show: its unsaved work is kept aside and offered at its next
            // open, said as from before this file was replaced.
            Some(before) if !ours => {
                autosave::set_aside(path, before.as_ref());
            }
            // One on offer is still somebody's to decide about; this window's own goes below.
            _ if self.recovery.as_ref() == Some(&beside) => {}
            // Only what this editor wrote goes: another window's stays, aside.
            _ => self.settle_autosaves(path),
        }
        // A draft that is not this show's may be the only copy of another: it stays.
        self.drop_autosave();
        self.dirty = false;
        let old_fb = self.autosave.fallback_path().map(Path::to_path_buf);
        let recovered = self.autosave.mark_recovered(Instant::now());
        if let Some(fb) = old_fb.filter(|p| p.is_file() && self.wrote_autosave(p)) {
            autosave::remove(&fb);
        }
        self.kept.mark_folder_alive(path);
        self.status = if recovered {
            log::info!(
                event = lumap_core::flight::AUTOSAVE_SAVED;
                "autosave recovered"
            );
            autosave::SAVED_STATUS.into()
        } else {
            format!("saved {}", path.display())
        };
        let here_kept = self.here_saved_as(path) && settled.kept;
        if !left_behind.is_empty() {
            let what = left_behind.join(", ");
            log::warn!("not brought beside the show: {what}");
            self.status = format!("saved {}. Still in its old place: {what}", path.display());
        } else if photos_stay {
            self.status = format!("saved {}. {}", path.display(), crate::scan::tape::STAY);
        }
        if !here_kept {
            self.status = format!(
                "saved {}. {}",
                path.display(),
                crate::this_computer::NOT_NOW
            );
        }
        if let Some(ended) = try_ended {
            self.status = format!("{}. {ended}", self.status.trim_end_matches('.'));
        }
        // The scans the file now names are never removed; folders this window made that never
        // reached a file and nothing can name any more go.
        crate::scan::takes::written(self);
        crate::scan::takes::tidy(self);
        // What was agreed to while it had no file, or another, goes with it to its new name:
        // after the project is as saved, so nothing below puts back what this turns off.
        self.keep_consents();
        self.say_versions();
        Ok(())
    }

    /// True when the autosave `auto` is this editor's: marked with its id, or the one it brought
    /// back, still with the mark it had then (an older lumap's has none). One another window or
    /// lumap wrote, or wrote over since, is not.
    pub fn wrote_autosave(&self, auto: &Path) -> bool {
        let by = autosave::written_by(auto);
        by.as_deref() == Some(self.autosave_id.as_str())
            || self
                .autosave_adopted
                .as_ref()
                .is_some_and(|(adopted, mark)| adopted == auto && *mark == by)
    }

    /// Takes the autosaves holding this editor's edits, to give them up: the one it keeps them
    /// in (`None` when it has none, or when another window or lumap has written over it since,
    /// as that is their work) and the copies of its work another editor's save set aside.
    pub fn give_up_autosaves(&mut self) -> GivenUp {
        let autosaved = self.autosaved.take().filter(|a| self.wrote_autosave(a));
        let asides = self.path.as_deref().map(|p| self.own_asides(p));
        let files = autosaved
            .iter()
            .cloned()
            .chain(asides.into_iter().flatten());
        GivenUp {
            files: files.collect(),
            autosaved,
        }
    }

    /// The copies of this editor's work set aside beside `path` by another editor's save.
    fn own_asides(&self, path: &Path) -> Vec<PathBuf> {
        autosave::other_paths(path)
            .filter(|aside| aside.is_file() && self.wrote_autosave(aside))
            .collect()
    }

    /// After `path` was saved from this editor: the autosaves of it this editor wrote are done
    /// with and go, beside the file and set aside alike. One another editor wrote beside it
    /// is that editor's unsaved work: it is set aside (`autosave::keep_aside`) so this editor's
    /// next autosave does not write over it, and offered at the next open.
    fn settle_autosaves(&self, path: &Path) {
        let beside = autosave::autosave_path(path);
        for auto in std::iter::once(beside.clone())
            .chain(autosave::fallback_autosave_path(path))
            .chain(autosave::fallback_session_paths(path))
            .chain(autosave::other_paths(path))
        {
            if auto.is_file() && self.wrote_autosave(&auto) {
                autosave::remove(&auto);
            }
        }
        if beside.is_file() {
            autosave::keep_aside(path);
        }
    }

    /// Removes the copies of this editor's work set aside by another editor's save of `path`,
    /// and any fallback safety copy this editor wrote for `path` in lumap's own folder: the
    /// autosave or save it has just written holds all of it, so only one is ever offered.
    fn drop_own_asides(&self, path: &Path) {
        for aside in self.own_asides(path) {
            autosave::remove(&aside);
        }
        for fb in autosave::fallback_autosave_path(path)
            .into_iter()
            .chain(autosave::fallback_session_paths(path))
        {
            if fb.is_file() && self.wrote_autosave(&fb) {
                autosave::remove(&fb);
            }
        }
    }

    /// Makes way for this editor's autosave at `auto`: one there that another window or lumap
    /// wrote is set aside first (`autosave::keep_aside`), as it may be the only copy of that
    /// window's work. False when it is still there, so nothing is written over it; that is
    /// said once on the status line (never during a show), and the next save keeps the edits.
    pub(super) fn make_way_for_autosave(&mut self, auto: &Path) -> bool {
        let Some(path) = self.path.clone() else {
            return true;
        };
        if auto.is_file() && !self.wrote_autosave(auto) {
            autosave::keep_aside(&path);
        }
        let clear = !auto.is_file() || self.wrote_autosave(auto);
        if !clear && !self.autosave_held {
            log::warn!("{AUTOSAVE_HELD} {}", auto.display());
            if !self.show_mode {
                self.status = AUTOSAVE_HELD.into();
            }
        }
        self.autosave_held = !clear;
        clear
    }

    /// Time until the next autosave would be due (zero when due or not applicable).
    pub fn autosave_due_in(&self, now: Instant) -> Duration {
        self.autosave.due_in(now)
    }

    /// Notice card state for a failing autosave (`None` during show mode so no card covers the
    /// lock bar).
    #[must_use]
    pub fn autosave_notice(&self) -> Option<&autosave::AutosaveFailure> {
        self.autosave.notice(self.show_mode)
    }

    /// Small status-line mark shown during a live show while the show's folder cannot be written.
    #[must_use]
    pub fn autosave_status_mark(&self) -> Option<&'static str> {
        self.autosave.status_mark()
    }

    /// Retries autosave immediately (called when the person presses *Try again*).
    pub fn retry_autosave_now(&mut self, now: Instant) -> bool {
        self.autosave.retry_now();
        self.maybe_autosave(now)
    }

    /// Attempts to write a fallback safety copy inside lumap's own settings folder when the
    /// show's own folder cannot be written. Never overwrites another editor's safety copy.
    fn write_fallback_autosave(&self) -> Result<PathBuf, String> {
        let Some(path) = self.path.as_deref() else {
            return Err("no settings folder fallback for an untitled draft".into());
        };
        let Some(mut fb) = autosave::fallback_autosave_path(path) else {
            return Err("lumap's settings folder is not available".into());
        };
        if fb.is_file() && !self.wrote_autosave(&fb) {
            let name = fb
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            fb = fb.with_file_name(format!("{name}.session-{}.autosave", self.autosave_id));
        }
        autosave::write(&self.for_the_file(&self.project), &fb, &self.autosave_id)
            .map_err(|e| e.to_string())?;
        Ok(fb)
    }

    /// Writes the autosave file if one is due. Never retries every frame: a failing folder backs
    /// off from 5 s doubling to 5 min and falls back to lumap's own settings folder.
    /// Returns true when the primary autosave wrote.
    pub fn maybe_autosave(&mut self, now: Instant) -> bool {
        self.say_versions();
        // Nor while a rule is tried: what is only tried is not brought back as the show.
        let tried = self.rules.tried.is_some();
        if self.show_mode || self.trying().is_some() || tried || !self.autosave.due(self.dirty, now)
        {
            return false;
        }
        match self.write_autosave(now) {
            Ok(wrote) => wrote,
            Err(e) => {
                let (using_fallback, fb_path) = match self.write_fallback_autosave() {
                    Ok(fb) => (true, Some(fb)),
                    Err(fb_err) => {
                        log::warn!("fallback autosave also failed: {fb_err}");
                        (false, None)
                    }
                };
                if let Some(path) = self.path.clone() {
                    self.kept.mark_folder_dead(&path);
                }
                let notice = if using_fallback {
                    autosave::FALLBACK_NOTICE
                } else {
                    autosave::BOTH_FAILED_NOTICE
                };
                match self
                    .autosave
                    .record_failure(now, notice.into(), using_fallback, fb_path)
                {
                    autosave::FailureEvent::Started => {
                        log::warn!(
                            event = lumap_core::flight::AUTOSAVE_FAILED,
                            why = e.as_str(),
                            fallback = using_fallback;
                            "autosave failed, backing off: {e}"
                        );
                        self.problem(notice);
                    }
                    autosave::FailureEvent::ReachedMax => {
                        log::warn!(
                            event = lumap_core::flight::AUTOSAVE_FAILED,
                            wait_secs = autosave::MAX_BACKOFF.as_secs();
                            "autosave wait reached maximum (5 min): {e}"
                        );
                    }
                    autosave::FailureEvent::Waiting => {}
                }
                self.status = format!("autosave failed: {notice}");
                false
            }
        }
    }

    /// Puts edits nobody saved and any pending live rig changes into the show's file or
    /// fallback safety copy before this show is replaced by a playlist, without retrying a dead
    /// folder.
    pub fn keep_unsaved(&mut self) {
        self.keep_for_playlist_switch();
    }

    /// Writes the autosave now. `Ok(false)` when there is nowhere to write it, or the file is
    /// one still on offer.
    pub(super) fn write_autosave(&mut self, now: Instant) -> Result<bool, String> {
        lumap_core::project::register_sharing_violation_check(
            lumap_control::platform::is_sharing_violation,
        );
        // A party's show is no draft: the person's own unsaved show keeps that file.
        if self.path.is_none() && self.party_on() {
            return Ok(false);
        }
        let auto = if let Some(path) = &self.path {
            autosave::autosave_path(path)
        } else {
            let Some(draft) = autosave::draft_autosave_path() else {
                return Ok(false);
            };
            draft
        };
        // One still on offer is somebody's unsaved work until they have said what to do with it.
        if self.recovery.as_ref() == Some(&auto) || !self.make_way_for_autosave(&auto) {
            return Ok(false);
        }
        if !self.settle_private().safe {
            return Err(super::private_here::NOT_SAFE_YET.into());
        }
        autosave::write(&self.for_the_file(&self.project), &auto, &self.autosave_id)
            .map_err(|e| e.to_string())?;
        if let Some(path) = self.path.clone() {
            self.drop_own_asides(&path);
            self.kept.mark_folder_alive(&path);
            for fb in autosave::fallback_autosave_path(&path)
                .into_iter()
                .chain(autosave::fallback_session_paths(&path))
            {
                if fb.is_file() && self.wrote_autosave(&fb) {
                    autosave::remove(&fb);
                }
            }
        }
        let recovered = self.autosave.mark_recovered(now);
        if recovered {
            log::info!(
                event = lumap_core::flight::AUTOSAVE_SAVED,
                draft = self.path.is_none();
                "autosave recovered"
            );
            self.status = autosave::SAVED_STATUS.into();
        } else {
            log::info!(
                event = lumap_core::flight::AUTOSAVE_SAVED,
                draft = self.path.is_none();
                "the show was saved by itself"
            );
        }
        // A set-aside autosave that was brought back lives on in this one now.
        if let Some(before) = self.autosaved.replace(auto) {
            let aside = self.path.as_deref().is_some_and(|p| {
                autosave::is_replaced(p, &before) || autosave::is_other(p, &before)
            });
            if aside && self.autosaved.as_ref() != Some(&before) && self.wrote_autosave(&before) {
                autosave::remove(&before);
            }
        }
        // The draft may be brought back: the scans it names are never removed.
        crate::scan::takes::written(self);
        Ok(true)
    }

    /// Enters show mode: edits locked, the projector windows opened (`windows_at_go_live`: an
    /// output that is off but on a display of its own gets one too, black until it is switched
    /// on), a test pattern taken down. Edits nobody has saved are written to the autosave
    /// first, as nothing writes it during the show, and the show as it is played is kept as an
    /// earlier version (`versions.rs`). A rule or zone still being tried is ended
    /// first (`rule_tries.rs`): the show goes live as it was before the try, never to be put
    /// back by the try once it runs.
    pub fn enter_show_mode(&mut self) {
        self.stop_trying();
        let try_ended = if self.show_mode {
            None
        } else {
            self.settle_try_for_the_show()
        };
        self.history.commit();
        let not_kept = if self.dirty && !self.show_mode {
            self.write_autosave(Instant::now()).err()
        } else {
            None
        };
        if !self.show_mode {
            self.keep_played();
        }
        self.show_mode = true;
        let placing = self.stop_placing();
        // A test pattern left up (a Set up tool, the lab's ShowPattern) would cover the show on
        // its projector: the show takes the wall back. A real scan stops itself on show mode.
        self.exit_tool_stage();
        self.scan_pattern = None;
        // A question asked before the show was about the room as it was; it does not carry over.
        self.forget_companion_ask();
        self.preview_hour = None;
        self.escape_armed = None;
        let monitors = &self.screens.monitors;
        let editor_monitor = self.screens.editor_monitor.as_deref();
        self.open_outputs = windows_at_go_live(&self.project, monitors, editor_monitor);
        let off = stays_off_for_the_show(&self.project, monitors, editor_monitor);
        self.ambient
            .arrive(self.sources.time(), self.project.ambient.after_seconds);
        let said = match not_kept {
            Some(e) => {
                log::warn!("autosave before the show: {e}");
                format!("Live, but your unsaved edits could not be kept in case lumap stops: {e}")
            }
            None => match off {
                Some(off) => format!("show mode: press Escape twice to leave. {off}"),
                None => "show mode: press Escape twice to leave".into(),
            },
        };
        self.status = match try_ended {
            Some(ended) => format!("{}. {ended}", said.trim_end_matches('.')),
            None => said,
        };
        if placing {
            let said = self.status.trim_end_matches('.');
            self.status = format!("{said}. Placing the lamp has stopped.");
        }
    }

    /// Leaves show mode.
    pub fn exit_show_mode(&mut self) {
        // A switch of Game Mode during the show ends with it.
        self.end_live_game_mode();
        self.write_kept(f64::INFINITY);
        self.show_mode = false;
        self.forget_companion_ask();
        self.escape_armed = None;
        // Surface any deferred autosave failure or unwritten playlist changes now that the show ended.
        if let Some(warn) = self.unwritten_left_warning() {
            self.problem(warn);
        } else if let Some(fail) = self.autosave.failure() {
            self.problem(fail.notice.clone());
        }
        // An untick that could not be kept is still said.
        self.status = super::consent_keep::said_at_closing(&self.status)
            .map_or_else(|| "editing".into(), |said| format!("editing. {said}"));
    }

    /// Applies a saved or imported `.lumap-map.toml` room mapping to the current show as a
    /// single undoable step (preserving existing surface content by id) and reloads companion
    /// camera scans.
    pub fn apply_mapping_file(
        &mut self,
        map_path: &Path,
    ) -> Result<lumap_core::mapping::ApplyReport, String> {
        if self.show_mode {
            return Err("Leave show mode to apply a mapping.".into());
        }
        let mut applied_name = String::new();
        let mut out_report = lumap_core::mapping::ApplyReport::default();
        let mut err_msg: Option<String> = None;
        let show_path = self.path.clone();
        let before = self.project.clone();

        self.edit(
            |p| match crate::mappings::apply_to_project(p, show_path.as_deref(), map_path) {
                Ok((m, rep)) => {
                    applied_name = m.name;
                    out_report = rep;
                }
                Err(e) => err_msg = Some(e),
            },
        );
        if let Some(e) = err_msg {
            return Err(e);
        }
        crate::scan::takes::note_applied(self, &before);

        self.extra_selected.clear();
        self.selection = self
            .project
            .outputs
            .first()
            .map_or(Selection::None, |o| Selection::Output(o.id.clone()));
        let base = self.base_dir();
        self.scans.sync(&self.project, &base);
        self.reload_sources();

        let label = if applied_name.trim().is_empty() {
            map_path
                .file_stem()
                .map_or_else(|| "mapping".into(), |s| s.to_string_lossy().into_owned())
        } else {
            applied_name
        };
        self.history.name_top(format!("Apply mapping {label}"));
        self.status = if out_report.scans > 0 {
            format!(
                "Loaded spot \"{label}\" ({projectors}, {surfaces} + scan). \
                 Moved the projector slightly? Run Check alignment.",
                projectors = count(out_report.outputs, "projector"),
                surfaces = count(out_report.surfaces, "surface")
            )
        } else {
            format!(
                "Loaded spot \"{label}\" ({projectors}, {surfaces}).",
                projectors = count(out_report.outputs, "projector"),
                surfaces = count(out_report.surfaces, "surface")
            )
        };
        Ok(out_report)
    }

    /// Handles an Escape press: a Set up tool comes off the wall, else the selection is let go;
    /// in show mode two presses within `window` exit. Returns true when show mode was left.
    pub fn press_escape(&mut self, now: Instant, window: Duration) -> bool {
        if !self.show_mode {
            if self.exit_tool_stage() {
                return false;
            }
            self.selection = Selection::None;
            return false;
        }
        match self.escape_armed {
            Some(t) if now.duration_since(t) <= window => {
                self.exit_show_mode();
                true
            }
            _ => {
                self.escape_armed = Some(now);
                self.status = "press Escape again to leave show mode".into();
                false
            }
        }
    }

    /// Offers the autosave `auto` to bring back, said after whatever opening the show said
    /// (what its file turned on that stays off here, what was put right), never instead of it.
    pub fn offer_recovery(&mut self, auto: PathBuf) {
        let replaced = self
            .path
            .as_deref()
            .is_some_and(|p| autosave::is_replaced(p, &auto));
        let other = self
            .path
            .as_deref()
            .is_some_and(|p| autosave::is_other(p, &auto));
        let found = if replaced {
            format!("{REPLACED_FOUND} {}", auto.display())
        } else if other {
            format!("{OTHER_FOUND} {}", auto.display())
        } else {
            format!("autosave found: {}", auto.display())
        };
        self.status = if self.status.is_empty() || self.status == "ready" {
            found
        } else {
            format!("{} {found}", self.status)
        };
        self.recovery = Some(auto);
    }

    /// Replaces the project with the autosave on offer. Returns false when none is pending.
    pub fn recover(&mut self) -> bool {
        let Some(auto) = self.recovery.take() else {
            return false;
        };
        match Project::load(&auto) {
            Ok(mut p) => {
                // A draft is a show's file like any other: it turns on only what this computer
                // agreed to for the show, and what it says is what saving writes back.
                self.take_in_private(&mut p);
                let said = crate::consents::ShowConsents::of(&p);
                let off = crate::consents::gate(
                    &mut p,
                    self.path.as_deref(),
                    self.consents.dir.as_deref(),
                );
                let prev = std::mem::replace(&mut self.project, p);
                self.consents_from_draft(said);
                self.history.clear();
                // What named the scans made before is gone with the history: all are kept.
                self.scans.forget_created();
                self.dirty = true;
                self.reconcile_after_project_change(&prev);
                self.reload_sources();
                // Still the only copy until it is saved, and this editor's from now on.
                self.autosave_adopted = Some((auto.clone(), autosave::written_by(&auto)));
                self.autosaved = Some(auto);
                self.status = "recovered autosave; save to keep it".into();
                for more in off.into_iter().chain(self.here_opening()) {
                    self.status = format!("{}. {more}", self.status.trim_end_matches('.'));
                }
                true
            }
            Err(e) => {
                self.problem(format!("cannot recover: {e}"));
                false
            }
        }
    }

    /// Declines the autosave on offer and deletes it.
    pub fn discard_recovery(&mut self) {
        // The file itself, not the one beside the open show: a show never saved has its draft
        // in the settings folder.
        if let Some(auto) = self.recovery.take() {
            autosave::remove(&auto);
            if autosave::draft_autosave_path().as_ref() == Some(&auto) {
                self.here_draft_gone();
            }
        }
    }

    /// Deletes the autosave holding this editor's edits, now that they are saved or were given
    /// up on purpose. One that is on offer again stays, and so does one another window or lumap
    /// has written over since (see [`Self::wrote_autosave`]).
    pub fn drop_autosave(&mut self) {
        if let Some(auto) = self.autosaved.take() {
            if self.recovery.as_ref() != Some(&auto) && self.wrote_autosave(&auto) {
                autosave::remove(&auto);
                if self.path.is_none() {
                    self.here_draft_gone();
                }
            }
        }
        if let Some(path) = self.path.clone() {
            self.drop_own_asides(&path);
            for fb in autosave::fallback_autosave_path(&path)
                .into_iter()
                .chain(autosave::fallback_session_paths(&path))
            {
                if fb.is_file() && self.wrote_autosave(&fb) {
                    autosave::remove(&fb);
                }
            }
        }
        self.autosave_adopted = None;
    }

    /// Toggles an output window.
    pub fn toggle_output_window(&mut self, id: &str) {
        if let Some(i) = self.open_outputs.iter().position(|o| o == id) {
            self.open_outputs.remove(i);
        } else {
            self.open_outputs.push(id.to_string());
        }
    }

    /// Window title.
    pub fn title(&self) -> String {
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(|| "untitled".into(), |n| n.to_string_lossy().into_owned());
        format!("{}{name} - lumap", if self.dirty { "*" } else { "" })
    }
}

/// The projector windows a show opens as it goes live: every output that is on, and every one
/// that is off but has a display to itself, so a cue, a controller or the menu that switches it
/// on during the show lights the wall. Until then the off one's window paints black (see
/// `dark_in_show` in the app). Its window is opened now, with the others and before the
/// audience is watching, rather than in the middle of the show when it is switched on.
///
/// An off output gets that black full-screen window only on a display nothing else needs: not
/// one an output that is on is placed on (two outputs may be placed on one display), not the
/// editor's own (`editor_monitor`; when it is not known, the first display, as
/// `free_displays_excluding` does), and not one an earlier off output already took. Otherwise
/// the black window could open over the live picture or the operator's screen, so it stays
/// closed, and `stays_off_for_the_show` says so.
fn windows_at_go_live(
    project: &Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> Vec<String> {
    let dark = dark_windows(project, monitors, editor_monitor);
    project
        .outputs
        .iter()
        .filter(|o| o.enabled || dark.contains(&o.id.as_str()))
        .map(|o| o.id.clone())
        .collect()
}

/// The display `output` is placed on, by name with no leading backslashes: the connected one
/// it matches (see `placed_on`), else the name it was placed with; `None` when it is placed on
/// no named display that can be told.
fn display_of(output: &Output, monitors: &[MonitorInfo]) -> Option<String> {
    let name = match placed_on(output, monitors) {
        Some(m) => m.name.as_str(),
        None => output.placement.as_ref()?.monitor.as_str(),
    };
    let name = name.trim_start_matches('\\');
    (!name.is_empty()).then(|| name.to_string())
}

/// The switched-off outputs that get a black window at go-live (see [`windows_at_go_live`]).
fn dark_windows<'p>(
    project: &'p Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> Vec<&'p str> {
    let editor = editor_monitor
        .or_else(|| monitors.first().map(|m| m.name.as_str()))
        .map(|name| name.trim_start_matches('\\').to_string());
    let mut taken: Vec<String> = project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .filter_map(|o| display_of(o, monitors))
        .chain(editor)
        .collect();
    let mut dark = Vec::new();
    for o in project.outputs.iter().filter(|o| !o.enabled) {
        if let Some(display) = display_of(o, monitors) {
            if !taken.contains(&display) {
                taken.push(display);
                dark.push(o.id.as_str());
            }
        }
    }
    dark
}

/// The sentence that tells the person going live which switched-off projectors have no window
/// in this show, because they are on no display or their display is needed by something else;
/// `None` when there are none.
fn stays_off_for_the_show(
    project: &Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> Option<String> {
    let dark = dark_windows(project, monitors, editor_monitor);
    let closed = |o: &&Output| !o.enabled && !dark.contains(&o.id.as_str());
    let (nowhere, shared): (Vec<&Output>, Vec<&Output>) = project
        .outputs
        .iter()
        .filter(closed)
        .partition(|o| display_of(o, monitors).is_none());
    let said: Vec<String> = [
        say_closed(
            &ids(&nowhere),
            ["is off and on no display", "are off and on no display"],
        ),
        say_closed(
            &ids(&shared),
            [
                "is off and shares its display with another projector or this window",
                "are off and share their display with another projector or this window",
            ],
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// The ids of `list`.
fn ids<'p>(list: &[&'p Output]) -> Vec<&'p str> {
    list.iter().map(|o| o.id.as_str()).collect()
}

/// "Projector a `why`, so it stays dark for the whole show.", for one (`why[0]`) or more
/// (`why[1]`).
fn say_closed(ids: &[&str], why: [&str; 2]) -> Option<String> {
    match ids {
        [] => None,
        [one] => Some(format!(
            "Projector {one} {}, so it stays dark for the whole show.",
            why[0]
        )),
        many => Some(format!(
            "Projectors {} {}, so they stay dark for the whole show.",
            many.join(", "),
            why[1]
        )),
    }
}
