//! The shows of a playlist that have left the wall with something of theirs not in their file.
//!
//! A playlist going to its next show does not end the live session, so a folder that failed is
//! left alone until the session ends (see `safety_copy.rs`), and what was changed live in each show
//! waits here. Meanwhile it is in that show's safety copy. When the same show comes round again it
//! goes on with those changes, as it would have from its file. When the session ends each file is
//! tried once. What cannot be kept anywhere stays here, is said, and holds the closing of lumap.
//!
//! Two rounds are never merged: a round with edits nobody saved keeps its own copy as it is, and
//! the next round writes another (`autosave::safety_copies`). Both are offered in turn.

use super::Kept;
use crate::autosave;
use crate::state::safety_copy::Trouble;
use crate::state::{newer_file, private_here, Editor};
use lumap_core::project::{parts_lost, Project, ProjectError};
use std::path::{Path, PathBuf};

/// A show as it left the wall.
#[derive(Debug, Clone)]
pub(super) struct Left {
    /// Its own file.
    path: PathBuf,
    /// What was changed live and is not in that file.
    waiting: Kept,
    /// The show as it played: its ambient scene and its rules are taken from here.
    show: Project,
    /// The show as its safety copy holds it.
    file: Project,
    /// The id of the editor it was open in, which its safety copy is marked with.
    by: String,
    /// Its safety copy; `None` when none could be written.
    copy: Option<PathBuf>,
    /// It has edits nobody saved: they are in the copy and never go into the file by themselves.
    edited: bool,
    /// What belongs to this computer in its file is on this computer's disk.
    private_safe: bool,
    /// Its folder failed.
    trouble: Option<Trouble>,
}

/// Why a show's file was not written.
struct NotWritten {
    /// The folder or the disk did not take it, so no other file there is tried now.
    folder_failed: bool,
    why: String,
}

impl NotWritten {
    fn because(why: impl Into<String>) -> Self {
        Self {
            folder_failed: false,
            why: why.into(),
        }
    }
}

impl From<ProjectError> for NotWritten {
    fn from(e: ProjectError) -> Self {
        Self {
            folder_failed: matches!(e, ProjectError::Io(_)),
            why: e.to_string(),
        }
    }
}

impl Left {
    fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// Puts what waits into the show's file, read once and written with one try, and into the
    /// copies of its unsaved edits, so bringing one back does not turn a projector back.
    fn write(&self) -> Result<(), NotWritten> {
        let text = std::fs::read_to_string(&self.path).map_err(ProjectError::from)?;
        if let Some(lost) = parts_lost(&text) {
            return Err(NotWritten::because(newer_file::not_saved(&lost)));
        }
        let mut show = Project::from_toml(&text)?;
        if !show.take_private().is_empty() && !self.private_safe {
            return Err(NotWritten::because(private_here::NOT_SAFE_YET));
        }
        self.waiting.put_in(&mut show, &self.show);
        show.save_at_once(&self.path)?;
        for auto in autosave::written_places(&self.path).filter(|a| a.is_file()) {
            if !self.edited && self.copy.as_ref() == Some(&auto) && self.copy_is_there() {
                // It held the file and what was changed live, which the file has now.
                autosave::remove(&auto);
                continue;
            }
            let written = Project::load(&auto).and_then(|mut kept| {
                self.waiting.put_in(&mut kept, &self.show);
                autosave::save_keeping_mark(&kept, &auto)
            });
            if let Err(e) = written {
                log::warn!("what was changed live is not in an autosave: {e}");
            }
        }
        Ok(())
    }

    /// Asked of the disk each time: a copy may have been written over or deleted since.
    fn copy_is_there(&self) -> bool {
        let by = self.copy.as_deref().and_then(autosave::written_by);
        by.as_deref() == Some(self.by.as_str())
    }

    /// Writes the safety copy that could not be written before, under a free name.
    fn try_a_copy(&mut self) {
        let written = autosave::write_new_safety_copy(&self.file, &self.path, &self.by);
        self.copy = written.unwrap_or_else(|e| {
            log::warn!("a show that left the wall has no safety copy: {e}");
            None
        });
    }
}

impl Kept {
    /// Takes along what the shows before left, for the editor that takes the place of `old`'s.
    pub(in crate::state) fn take_left(&mut self, old: &mut Self) {
        self.left.append(&mut old.left);
    }

    /// The person saved the show at `path` by hand: what an earlier round of it waits with is older
    /// and is not put over that. It stays in its safety copy, as edits nobody saved do.
    pub(in crate::state) fn saved_by_hand(&mut self, path: &Path) {
        let older = |l: &&mut Left| l.path == path && l.waiting.waiting();
        for left in self.left.iter_mut().filter(older) {
            left.waiting.clear();
            left.edited = true;
        }
    }

    /// Takes the changes that wait out of here.
    fn take_waiting(&mut self) -> Self {
        let waiting = Self {
            patches: std::mem::take(&mut self.patches),
            ambient: self.ambient,
            rules: self.rules,
            ..Self::default()
        };
        self.clear();
        waiting
    }
}

impl Editor {
    /// A playlist takes this show off the wall without a question. What nobody saved goes into
    /// its autosave, what was changed live into its file, or into its safety copy when the folder
    /// has failed. What is not in the file then is kept in mind for when the session ends.
    /// Called before the next show's editor takes over the services of this one.
    pub fn leave_the_wall(&mut self) {
        // A fader moved a moment ago is not waited for: this show has no later.
        self.write_kept(f64::MAX);
        let Some(path) = self.path.clone() else {
            self.keep_unsaved();
            return;
        };
        let edited = !self.nobody_edited();
        let safe = if edited {
            self.keep_unsaved()
        } else {
            !self.kept.waiting() || self.keep_live_in_own_folder(&path)
        };
        let failed = self.waits_for_the_show_to_end(&autosave::autosave_path(&path));
        if safe && !failed && !self.kept.waiting() {
            return;
        }
        let private_safe = self.settle_private().safe;
        let file = self.for_a_safety_copy();
        let left = Left {
            waiting: self.kept.take_waiting(),
            show: self.project.clone(),
            file,
            by: self.autosave_id.clone(),
            copy: self.autosaved.clone().filter(|_| safe),
            edited,
            private_safe,
            trouble: self.safety.clone().filter(|_| failed),
            path,
        };
        self.kept.left.push(left);
    }

    /// The show a playlist has just put on the wall goes on from its earlier round, when that left
    /// something waiting. In a folder that has failed already it is not tried again either.
    /// Called once this editor has the services of the one before, and its show mode.
    pub fn go_on_in_playlist(&mut self) {
        self.note_what_is_in_the_file();
        let Some(path) = self.path.clone() else {
            return;
        };
        // One that is here only because its edits are kept nowhere stays here.
        let waits =
            |l: &Left| l.path == path && (l.waiting.waiting() || !l.edited || l.copy.is_some());
        if let Some(at) = self.kept.left.iter().position(waits) {
            let left = self.kept.left.remove(at);
            self.go_on_from(left);
            return;
        }
        let beside = autosave::autosave_path(&path);
        let trouble = self
            .kept
            .left
            .iter()
            .filter(|l| l.path.parent() == path.parent())
            .find_map(|l| l.trouble.as_ref());
        self.safety = trouble.map(|t| t.for_another(beside));
    }

    fn go_on_from(&mut self, mut left: Left) {
        let waiting = left.waiting.take_waiting();
        if waiting.waiting() {
            waiting.put_in(&mut self.project, &left.show);
            if waiting.ambient {
                self.open_new_sources();
            }
            self.invalidate_frame_scenes();
            // In no copy yet: tried again once it has settled.
            self.kept.last = left.copy.is_none().then(|| self.sources.time());
        }
        self.kept.patches = waiting.patches;
        (self.kept.ambient, self.kept.rules) = (waiting.ambient, waiting.rules);
        self.safety = left.trouble.take();
        if left.edited {
            // Its copy stays as it is, under its own mark. With none, the edits are only here.
            if left.copy.is_none() {
                self.kept.left.push(left);
            }
        } else if let Some(copy) = left.copy {
            // It holds the file and what was changed live, as this round does: written on.
            self.autosave_id = left.by;
            self.autosaved = Some(copy);
        }
    }

    /// The live session is over: what the shows that left the wall wait with goes into their
    /// files, one try each and none in a folder that has just failed (`failed`: this show's did).
    /// What does not go in stays in its safety copy, and that is said once. What is in no copy
    /// either stays here, to be tried at the next call. A show that is open again by hand has the
    /// newer of the two in its window: its file is not written from here.
    pub(super) fn write_left(&mut self, failed: bool) {
        if self.kept.left.is_empty() {
            return;
        }
        let own = self.path.as_deref().and_then(Path::parent);
        let mut dead: Vec<PathBuf> = own
            .filter(|_| failed)
            .map(PathBuf::from)
            .into_iter()
            .collect();
        let (mut in_copy, mut nowhere) = (Vec::new(), Vec::new());
        // Before any show's folder is touched: one that does not answer can hold this thread until
        // the watchdog starts lumap again, and what is only in memory is gone then.
        for left in &mut self.kept.left {
            if (left.waiting.waiting() || left.edited) && !left.copy_is_there() {
                left.try_a_copy();
            }
        }
        for mut left in std::mem::take(&mut self.kept.left) {
            if left.waiting.waiting() {
                let folder = left.path.parent().unwrap_or(Path::new("")).to_path_buf();
                let written = if self.path.as_ref() == Some(&left.path) {
                    Err(NotWritten::because("the show is open again"))
                } else if dead.contains(&folder) {
                    Err(NotWritten::because("its folder has just failed"))
                } else {
                    left.write()
                };
                match written {
                    Ok(()) => left.waiting.clear(),
                    Err(e) => {
                        log::warn!("what was changed live is not in a show's file: {}", e.why);
                        if e.folder_failed {
                            dead.push(folder);
                        }
                    }
                }
            }
            let unwritten = left.waiting.waiting();
            if !unwritten && !left.edited {
                continue;
            }
            if left.copy.is_none() {
                nowhere.push(left.name());
                self.kept.left.push(left);
            } else if unwritten {
                in_copy.push(left.name());
            }
        }
        self.say_left(&in_copy, &nowhere);
    }

    /// One notice about all of them, worst first.
    fn say_left(&mut self, in_copy: &[String], nowhere: &[String]) {
        let mut said = Vec::new();
        if !nowhere.is_empty() {
            said.push(format!(
                "What was changed in {} is not kept anywhere: neither the show's folder nor \
                 lumap's own folder can be written (or the disk is full, or 20 older safety \
                 copies of the show are there). Bring the folder back or make room, then close \
                 lumap: it tries again first. If it still cannot, closing once more, or \
                 installing an update, closes lumap and those changes are lost.",
                nowhere.join(", ")
            ));
        }
        if !in_copy.is_empty() {
            said.push(format!(
                "What was changed live in {} could not be put in the show's file. It is in a \
                 safety copy in lumap's own folder, {}: open that show again and lumap offers it.",
                in_copy.join(", "),
                autosave::FALLBACK_DIR
            ));
        }
        if !said.is_empty() {
            // Never in place of something else that has not been shown yet.
            said.extend(self.problem.take());
            self.problem(said.join(" "));
        }
    }

    /// True when closing now loses what a show of the playlist was changed to: asked after
    /// [`Self::write_kept`] has tried everything, and true once, so the person has been told and
    /// closing again closes.
    pub fn close_would_lose(&mut self) -> bool {
        if self.kept.left.is_empty() {
            self.kept.told = false;
            return false;
        }
        !std::mem::replace(&mut self.kept.told, true)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "left_shows_tests.rs"]
mod tests;
