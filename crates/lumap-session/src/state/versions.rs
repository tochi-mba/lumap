//! The open show's side of its earlier versions (`crate::versions`): a copy before a save
//! writes over the file, one as the show goes live, and putting one back.
//!
//! While editing, a copy is made before the save, on the same disk and as small as the save
//! itself; what the copies there say was read on a thread as the show was opened. Going live
//! waits for no disk here: all of it is done on a thread.

use super::Editor;
use crate::versions::{self, reader, words, Before, Store, Why, NO_COPY};
use lumap_core::project::Project;
use lumap_sources::live_input::camera::CameraBackend;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Said when a version is to be put back during a show.
pub const NOT_LIVE: &str = "Leave the show first: nothing is put back while it is on the wall.";

/// What the undo step that put a version back starts with.
pub const PUT_BACK_STEP: &str = "Put back the show from";

/// Said while a rule is being tried.
const TRYING: &str = "Put back or keep the rule you are trying first.";

/// What the open show's copies have to say. A thread that makes one shares it.
#[derive(Debug, Clone, Default)]
pub struct Versions(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    /// Why the last copy could not be made, until it is said.
    trouble: Mutex<Option<String>>,
    /// It was said, and none has been made since.
    said: AtomicBool,
    /// How many threads are making one.
    busy: AtomicUsize,
    /// The show whose versions were looked at ahead of its first save.
    looked: Mutex<Option<PathBuf>>,
}

impl Versions {
    /// Takes in how making a copy went.
    fn note(&self, done: Result<(), String>) {
        match done {
            Ok(()) => self.0.said.store(false, Ordering::Relaxed),
            Err(why) => {
                log::warn!("{NO_COPY} {why}");
                *self.trouble() = Some(why);
            }
        }
    }

    fn trouble(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0
            .trouble
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `make` on a thread of its own, so a slow disk never holds a frame.
    fn make_aside(&self, make: impl FnOnce() -> Result<(), String> + Send + 'static) {
        self.0.busy.fetch_add(1, Ordering::SeqCst);
        let mine = self.clone();
        let started = std::thread::Builder::new()
            .name("lumap-versions".into())
            .spawn(move || {
                mine.note(make());
                mine.0.busy.fetch_sub(1, Ordering::SeqCst);
            });
        if let Err(e) = started {
            self.0.busy.fetch_sub(1, Ordering::SeqCst);
            self.note(Err(e.to_string()));
        }
    }

    /// Reads what the versions of the show at `path` say, once, on a thread: a hundred of them on
    /// a slow share would hold up its first save.
    fn look_ahead(&self, path: &Path) {
        let mut looked = self.0.looked.lock().unwrap_or_else(PoisonError::into_inner);
        if looked.as_deref() == Some(path) {
            return;
        }
        *looked = Some(path.to_path_buf());
        let show = path.to_path_buf();
        let started = std::thread::Builder::new()
            .name("lumap-versions-ahead".into())
            .spawn(move || Store::of(&show).look_ahead());
        if let Err(e) = started {
            log::info!("earlier versions are read as they are needed: {e}");
        }
    }

    /// True while a thread is making a copy.
    #[cfg(test)]
    #[must_use]
    pub fn busy(&self) -> bool {
        self.0.busy.load(Ordering::SeqCst) > 0
    }
}

impl Editor {
    /// Writes `project` to `path` as the show's file, after a copy of what that file holds now.
    /// A copy that cannot be made is said and stops nothing, but for a file that does not open:
    /// that one is not written over without a copy. During a show the copy is made on a thread,
    /// from what was read before the file was written, but for such a file. A file that cannot be
    /// read is looked at again for a moment, never during a show; it counts as one that does not
    /// open only when it did not open for this editor.
    pub(super) fn write_show(&self, path: &Path, project: &Project) -> Result<(), String> {
        let file = self.for_the_file(project);
        let new = file.to_toml().map_err(|e| e.to_string())?;
        // The same file under another spelling is no other show's.
        let open = self.path.as_deref();
        let arrives = open.is_none_or(|open| !versions::one_file(open, path));
        let mut before = Before::read(path, &new, arrives);
        for wait in [25, 50, 75] {
            if self.show_mode || !before.is_held() {
                break;
            }
            std::thread::sleep(Duration::from_millis(wait));
            before = Before::read(path, &new, arrives);
        }
        if self.file_did_not_open && !arrives {
            before = before.did_not_open();
        }
        let kept = self.kept.versions.clone();
        let said = |e| crate::state::safety_copy::save_words(path, &e);
        if self.show_mode && !before.must_be_kept() {
            // One try: a wait here would hold the picture, GO and Blackout.
            file.save_at_once(path).map_err(said)?;
            kept.make_aside(move || {
                let made = before.keep().map(|_| ());
                made.and(before.saved())
            });
            return Ok(());
        }
        let made = before.keep_around(|| {
            let saved = if self.show_mode {
                file.save_at_once(path)
            } else {
                file.save(path)
            };
            saved.map_err(said)
        })?;
        kept.note(made);
        Ok(())
    }

    /// Keeps the show as it goes live, and what its file holds when that is something else.
    /// Called before show mode is on. The files are read and written on a thread, so a slow disk
    /// never holds the first frames of the show. A save that comes first keeps what it writes
    /// over itself.
    pub(super) fn keep_played(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let Ok(playing) = self.for_the_file(&self.project).to_toml() else {
            return;
        };
        let unsaved = self.dirty;
        // The copy may be put back: the scans it names are never removed.
        crate::scan::takes::written(self);
        self.kept.versions.make_aside(move || {
            let saved = unsaved.then(|| Before::read(&path, &playing, false));
            let first = saved.map_or(Ok(None), |saved| saved.keep());
            let store = Store::of(&path);
            let played = store.keep(&playing, versions::now_secs(), Why::Played);
            store.prune();
            first.and(played).map(|_| ())
        });
    }

    /// Reads the versions of a show just opened ahead of its first save, on a thread, and says,
    /// once until a copy is made again, that one could not be. Never during a show: it is
    /// said when that is over.
    pub(super) fn say_versions(&mut self) {
        if self.show_mode {
            return;
        }
        if let Some(path) = &self.path {
            self.kept.versions.look_ahead(path);
        }
        let Some(why) = self.kept.versions.trouble().take() else {
            return;
        };
        if self.kept.versions.0.said.swap(true, Ordering::Relaxed) {
            return;
        }
        let said = format!("{NO_COPY} {why}.");
        self.status = if self.status.is_empty() || self.status == "ready" {
            said
        } else {
            format!("{}. {said}", self.status.trim_end_matches('.'))
        };
    }

    /// The show as its file would hold it now: what an earlier version is compared with.
    #[must_use]
    pub fn as_saved_now(&self) -> Option<Project> {
        let text = self.for_the_file(&self.project).to_toml().ok()?;
        Project::from_toml(&text).ok()
    }

    /// The newest earlier version of the show at `path`, open as that show and not saved yet, for
    /// a file that will not open itself; `None` when no version reads. The file is not touched.
    #[must_use]
    pub fn open_newest_version(path: &Path, cameras: Arc<dyn CameraBackend>) -> Option<Self> {
        let (project, when, repaired) = versions::newest_that_reads(path)?;
        let mut editor = Self::with_cameras(project, Some(path.to_path_buf()), cameras);
        editor.dirty = true;
        editor.file_did_not_open = true;
        let name = path.file_name().unwrap_or(path.as_os_str());
        let mut said = vec![format!(
            "This is the show as it was {}. {} was not changed: save to put this in its place. \
             Menu > Earlier versions has the others.",
            words::in_a_sentence(&when),
            name.to_string_lossy()
        )];
        let no_scan = reader::without_scan(&editor.project, &editor.base_dir());
        if !no_scan.is_empty() {
            said.push(no_scan_words(&no_scan));
        }
        said.extend(repaired);
        // What the version turns on that this computer has not agreed to for this show.
        said.extend(editor.consents.opening.take());
        said.extend(editor.here_opening());
        editor.status = said.join(" ");
        Some(editor)
    }

    /// Puts the earlier version in the file `copy`, from `when` in words, in place of the open
    /// show, as one undo step. What is open now is kept as a version first; when it cannot be,
    /// nothing is put back. The show's file is not touched until it is saved.
    pub fn put_back_version(&mut self, copy: &Path, when: &str) -> Result<(), String> {
        if self.show_mode {
            return Err(NOT_LIVE.into());
        }
        if self.trying_a_rule() {
            return Err(TRYING.into());
        }
        let path = self.path.clone().ok_or(versions::NOT_SAVED)?;
        let text = versions::body_of(copy)
            .map_err(|why| format!("The show from {when} could not be read: {why}."))?;
        let (mut old, repaired) = Project::from_toml_repaired(&text)
            .map_err(|e| format!("The show from {when} could not be read: {e}."))?;
        // No copy lumap makes holds any of these; one somebody changed by hand brings none in.
        old.take_private();
        // Neither is the show's to bring back: only Save As moves the walk's photos, and where
        // a controller lay then says nothing of where it is now.
        old.walkaround.clone_from(&self.project.walkaround);
        old.game.controller_location = None;

        self.stop_trying();
        let now = self
            .for_the_file(&self.project)
            .to_toml()
            .map_err(|e| e.to_string())?;
        let store = Store::of(&path);
        let kept = store.keep(&now, versions::now_secs(), Why::PutBack);
        kept.map_err(|why| {
            format!(
                "Nothing was put back, because what is open now could not be kept first: {why}."
            )
        })?;
        store.prune();
        crate::scan::takes::written(self);

        let no_scan = reader::without_scan(&old, &self.base_dir());
        let ambient = self.project.ambient.clone();
        // What the edit itself says (a permission that stays off) is said after it.
        self.status.clear();
        let label = format!("{PUT_BACK_STEP} {}", words::in_a_sentence(when));
        if !self.edit_named(label.clone(), |p| *p = old) {
            return Err("The show cannot be changed just now.".into());
        }
        if ambient != self.project.ambient {
            self.keep_room_ambient();
        }
        let more = std::mem::take(&mut self.status);
        let mut said = format!("{label}. Save to keep it, or Undo for what was open before.");
        if !no_scan.is_empty() {
            said = format!("{said} {}", no_scan_words(&no_scan));
        }
        for sentence in repaired
            .into_iter()
            .chain((!more.is_empty()).then_some(more))
        {
            said = format!("{said} {sentence}");
        }
        self.status = said;
        Ok(())
    }
}

/// What to do about the scans a version names that are gone.
#[must_use]
pub fn no_scan_words(projectors: &[String]) -> String {
    format!(
        "The room scan it was made with is not on this computer any more ({}): scan the room \
         again, or look in Remove unused scans.",
        projectors.join(", ")
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "versions_tests.rs"]
mod tests;
