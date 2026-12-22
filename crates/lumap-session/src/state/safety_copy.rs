//! The safety copy (the autosave) when the folder of the show cannot be written.
//!
//! A read-only folder, a full disk or a share that went away must not be tried again on every
//! frame, and must not leave the person's work in memory only. So the copy is kept in lumap's
//! own folder instead (`autosave::fallback_path`), the show's folder is tried again after a
//! wait that doubles from 5 seconds to 5 minutes, and it is said once, with what to do. When
//! the folder can be written again the copy goes back beside the show by itself. During a show a
//! folder that failed is not tried at all until the show ends.
//!
//! A copy that is somebody's is never written over, the one a person opened because the show's
//! folder is away above all: this editor's goes beside it under the next free name
//! (`autosave::safety_copies`).

use super::Editor;
use crate::autosave::{self, Backoff, FALLBACK_DIR, LONGEST_RETRY};
use lumap_core::project::{Project, ProjectError};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What every notice about a safety copy that cannot be written starts with.
pub const CANNOT: &str = "lumap cannot save a safety copy";

/// Why nothing is written beside a show whose folder is away. Making the folder anew would put the
/// copy where nobody looks: under the drive, once that is plugged in again.
const AWAY: &str = "the show's folder is not there";

/// Said on the status line when the folder of the show can be written again.
pub const SAVED_AGAIN: &str = "Safety copy saved";

/// The safety copy cannot be written beside the show.
#[derive(Debug, Clone)]
pub struct Trouble {
    /// The file beside the show that cannot be written.
    pub beside: PathBuf,
    /// Why, in the system's words (for the log and for someone helping).
    pub why: String,
    /// Where the copy is kept meanwhile; `None` when lumap's own folder failed too.
    pub kept_in: Option<PathBuf>,
    /// How often the show's folder has been tried and failed.
    pub tries: u32,
    /// The show's folder is not tried again before this.
    pub retry_at: Instant,
    backoff: Backoff,
    /// False until the person has been told (it waits while a show runs).
    said: bool,
}

impl Trouble {
    /// True when the person is to be told: not told yet, and either it failed twice, or the work
    /// is kept nowhere, or the show's own file did not open either (`opened`).
    fn to_say(&self, opened: bool) -> bool {
        !self.said && (opened || self.tries > 1 || self.kept_in.is_none())
    }

    /// The same trouble for another show in that folder, whose copy would go to `beside`: it is
    /// not tried first to find out. Nothing of that show has been kept or said yet.
    pub(super) fn for_another(&self, beside: PathBuf) -> Self {
        Self {
            beside,
            kept_in: None,
            said: false,
            ..self.clone()
        }
    }

    /// The notice for the person: what is wrong, that the work is safe, and what to do.
    pub fn notice(&self) -> String {
        if self.kept_in.is_some() {
            let why = if self.why == AWAY {
                "its folder is not there (a drive unplugged, or a network folder that is away)"
            } else {
                "the folder cannot be written (or the disk is full)"
            };
            format!(
                "{CANNOT} next to your show: {why}. Your work is still open. The safety copy is \
                 now kept in lumap's own folder, {FALLBACK_DIR}. To keep the show, use Save As and \
                 choose another folder."
            )
        } else {
            format!(
                "{CANNOT}: neither the show's folder nor lumap's own folder can be written \
                 (or the disk is full, or 20 older safety copies of this show are there). Your \
                 work is still open, but it is not kept anywhere. \
                 Use Save As now and choose another folder or disk."
            )
        }
    }
}

/// Why a save failed, with what to do when the file or its folder would not be written: the
/// usual cause is a program that syncs or scans the file and holds it for a moment.
pub fn save_words(path: &Path, e: &ProjectError) -> String {
    use std::io::ErrorKind::{PermissionDenied, ResourceBusy, WouldBlock};
    match e {
        ProjectError::Io(io)
            if matches!(io.kind(), PermissionDenied | ResourceBusy | WouldBlock)
                || lumap_sources::live_input::os::held_by_another_program(io) =>
        {
            format!(
                "{} could not be saved: the file is in use by another program (often OneDrive \
                 or an antivirus), or its folder cannot be written. Wait a moment and press \
                 Save again, or save somewhere else. ({io})",
                path.file_name().unwrap_or_default().to_string_lossy()
            )
        }
        _ => e.to_string(),
    }
}

impl Editor {
    /// The notice to show while the safety copy cannot be written beside the show.
    pub fn safety_notice(&self) -> Option<String> {
        self.safety.as_ref().map(Trouble::notice)
    }

    /// Tries the show's folder again now, as the person asked, whatever the wait. True when
    /// the safety copy was written (beside the show or in lumap's own folder).
    pub fn retry_safety_copy(&mut self, now: Instant) -> bool {
        if let Some(trouble) = &mut self.safety {
            trouble.retry_at = now;
        }
        self.dirty && !self.no_autosave_now() && self.autosave_or_wait(now)
    }

    /// Writes the autosave, and when that fails says so once and waits before the next try.
    pub(super) fn autosave_or_wait(&mut self, now: Instant) -> bool {
        let written = self.write_autosave(now);
        self.say_safety();
        match written {
            Ok(wrote) => wrote,
            Err(e) => {
                let first = !self.autosave.failing();
                self.autosave.mark_failed(now);
                if first {
                    log::warn!(
                        event = lumap_core::flight::AUTOSAVE_FAILED,
                        why = e.as_str();
                        "autosave failed: {e}"
                    );
                    if !e.starts_with(CANNOT) {
                        self.problem(format!("autosave failed: {e}"));
                    }
                }
                false
            }
        }
    }

    /// Tells the person about a safety copy in trouble, once, and never during a show. A
    /// first failure with the work safe in lumap's own folder is not said yet: a program that
    /// syncs or scans the file for a moment is no reason to save somewhere else.
    pub(super) fn say_safety(&mut self) {
        if self.show_mode {
            return;
        }
        let opened = self.file_did_not_open;
        let Some(trouble) = self.safety.as_mut().filter(|t| t.to_say(opened)) else {
            return;
        };
        trouble.said = true;
        let notice = trouble.notice();
        self.problem(notice);
    }

    /// Writes the safety copy `file` to `beside`, or to lumap's own folder while the show's
    /// folder cannot be written. Returns where it went.
    pub(super) fn write_safety_copy(
        &mut self,
        file: &Project,
        beside: &Path,
        now: Instant,
    ) -> Result<PathBuf, String> {
        // Trouble with another show's folder says nothing about this one.
        if self.safety.as_ref().is_some_and(|t| t.beside != beside) {
            self.safety = None;
        }
        if !self.waits_to_retry(beside, now) {
            // Another window's copy that would not move is never written over (an untitled
            // show has no such place, `make_way_for_autosave`).
            let theirs = || self.path.is_some() && beside.is_file() && !self.wrote_autosave(beside);
            let written = if self.folder_is_away() {
                Err(AWAY.to_string())
            } else if theirs() {
                Err("another window's copy is there and cannot be moved".to_string())
            } else {
                autosave::write(file, beside, &self.autosave_id).map_err(|e| e.to_string())
            };
            match written {
                Ok(()) => {
                    self.safety_copy_works();
                    return Ok(beside.to_path_buf());
                }
                Err(why) => self.safety_copy_failed(beside, why, now),
            }
        }
        let kept = self.keep_in_own_folder(file);
        let Some(trouble) = self.safety.as_mut() else {
            return kept.ok_or_else(|| CANNOT.to_string());
        };
        if trouble.kept_in.is_some() != kept.is_some() {
            // It got better or worse: said again, with the words for where the work is now.
            trouble.said = false;
        }
        trouble.kept_in.clone_from(&kept);
        kept.ok_or_else(|| trouble.notice())
    }

    /// True when the show's folder is not there. For a show whose own file did not open, also
    /// when that file is not there: an unplugged drive can leave an empty folder in its place.
    fn folder_is_away(&self) -> bool {
        self.path.as_deref().is_some_and(|path| {
            let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
            folder.is_some_and(|f| !f.is_dir()) || (self.file_did_not_open && !path.is_file())
        })
    }

    /// True while a show runs whose folder has failed, before or during it: `beside` and the
    /// show's file are not tried again until it ends, as a folder that does not answer holds the
    /// thread that draws the picture.
    pub(super) fn waits_for_the_show_to_end(&self, beside: &Path) -> bool {
        self.show_mode && self.safety.as_ref().is_some_and(|t| t.beside == beside)
    }

    /// True while `beside` failed and is not to be tried again yet at `now`.
    pub(super) fn waits_to_retry(&self, beside: &Path, now: Instant) -> bool {
        self.waits_for_the_show_to_end(beside)
            || self
                .safety
                .as_ref()
                .is_some_and(|t| t.beside == beside && now < t.retry_at)
    }

    /// The show's folder failed: counts it and sets the wait, with one line in the log when it
    /// starts and one when the wait has reached its longest.
    pub(super) fn safety_copy_failed(&mut self, beside: &Path, why: String, now: Instant) {
        let trouble = self.safety.get_or_insert_with(|| {
            log::warn!(
                event = lumap_core::flight::AUTOSAVE_FAILED,
                why = why.as_str();
                "the safety copy beside the show cannot be written: {why}"
            );
            Trouble {
                beside: beside.to_path_buf(),
                why: String::new(),
                kept_in: None,
                tries: 0,
                retry_at: now,
                backoff: Backoff::default(),
                said: false,
            }
        });
        let before = trouble.backoff.wait();
        let wait = trouble.backoff.step();
        if wait == LONGEST_RETRY && before != Some(LONGEST_RETRY) {
            log::warn!(
                "the safety copy beside the show still cannot be written; tried every {} minutes \
                 from now",
                LONGEST_RETRY.as_secs() / 60
            );
        }
        trouble.tries += 1;
        trouble.retry_at = now + wait;
        trouble.why = why;
    }

    /// The show's folder took the copy: the one in lumap's own folder is done with, and the
    /// notice goes by itself.
    fn safety_copy_works(&mut self) {
        if self.safety.take().is_none() {
            return;
        }
        // Asked of the disk and not of the trouble: one written earlier is there still when a
        // later try in that folder failed too.
        for kept in self.path.iter().flat_map(|p| autosave::safety_copies(p)) {
            if self.is_mine_to_write(&kept) {
                autosave::remove(&kept);
            }
        }
        log::info!("the safety copy beside the show can be written again");
        if !self.show_mode {
            self.status = SAVED_AGAIN.into();
        }
    }

    /// True when the safety copy `kept` holds this editor's own work and nobody still has to
    /// decide about it: it is neither on offer nor the one opened in place of the show.
    fn is_mine_to_write(&self, kept: &Path) -> bool {
        self.recovery.as_deref() != Some(kept)
            && !self.is_opened_autosave(kept)
            && self.wrote_autosave(kept)
    }

    /// Writes the copy in lumap's own folder: over this editor's own, else under the first free
    /// name, never over one that is somebody else's. `None` when lumap has no folder, when it
    /// will not be written, or when every name is taken.
    fn keep_in_own_folder(&self, file: &Project) -> Option<PathBuf> {
        let path = self.path.as_deref()?;
        let mine = autosave::safety_copies(path).find(|copy| self.is_mine_to_write(copy));
        let written = match mine {
            Some(kept) => autosave::write(file, &kept, &self.autosave_id).map(|()| Some(kept)),
            None => autosave::write_new_safety_copy(file, path, &self.autosave_id),
        };
        written.unwrap_or_else(|e| {
            log::debug!("the safety copy in lumap's own folder was not written: {e}");
            None
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "safety_copy_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "opened_copy_tests.rs"]
mod opened_copy_tests;
