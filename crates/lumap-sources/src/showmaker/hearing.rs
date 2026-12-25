//! Listening to songs by themselves, as soon as they are there: one at a time, while nobody
//! waits. What was heard is remembered for as long as lumap runs, so taking a song off and
//! bringing it back (or undoing and redoing that) needs no second listening.

use super::{song_beat, Message, Report, ShowMaker};
use crate::audio::listen::HeardDetail;
use crate::audio::Ear;
use crate::SourceError;
use lumap_core::beatmap::SongBeat;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// A file as it was when it was listened to: its length and when it was last written. `None`
/// for one that cannot be asked.
type Stamp = Option<(u64, std::time::SystemTime)>;

fn stamp(file: &Path) -> Stamp {
    let meta = std::fs::metadata(file).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// The songs listened to by themselves: the one now, and what became of the others.
#[derive(Default)]
pub(super) struct Hearing {
    now: Option<PathBuf>,
    /// How many are done since there was last nothing to listen to.
    done: usize,
    known: BTreeMap<PathBuf, (Stamp, SongBeat)>,
    unheard: BTreeMap<PathBuf, String>,
}

impl Hearing {
    pub fn now(&self) -> Option<&Path> {
        self.now.as_deref()
    }

    /// Takes in what became of `file`; the report of it when it was heard.
    pub fn done(&mut self, file: PathBuf, heard: Result<Box<SongBeat>, String>) -> Option<Report> {
        self.now = None;
        self.done += 1;
        match heard {
            Ok(beat) => {
                self.known
                    .insert(file.clone(), (stamp(&file), (*beat).clone()));
                Some(Report::Heard { file, beat })
            }
            Err(why) => {
                self.unheard.insert(file, why);
                None
            }
        }
    }
}

/// One song is listened to at a time, whoever asked: listening holds the whole song and keeps
/// one processor busy. It remembers what was heard last, for whoever waited for the same song.
#[derive(Clone, Default)]
pub(super) struct Turn(Arc<Mutex<Option<(PathBuf, HeardDetail)>>>);

impl Turn {
    /// Listens to `file` when it is its turn. Unless it is to be heard `afresh`, a song that
    /// was heard while this waited is not listened to again.
    pub fn hear(
        &self,
        ear: &dyn Ear,
        file: &Path,
        afresh: bool,
    ) -> Result<HeardDetail, SourceError> {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, heard)) = last.as_ref().filter(|(of, _)| !afresh && of == file) {
            return Ok(heard.clone());
        }
        let heard = ear.hear_detail(file)?;
        *last = Some((file.to_path_buf(), heard.clone()));
        Ok(heard)
    }
}

impl ShowMaker {
    /// Listens to the song the project calls `path`, the file `file`, by itself. Reports
    /// [`Report::Heard`], or keeps why not ([`ShowMaker::why_unheard`]). False while
    /// another one is listened to.
    pub fn hear(&mut self, path: &str, file: &Path) -> bool {
        if self.hearing.now.is_some() {
            return false;
        }
        let (tx, ear, turn) = (self.tx.clone(), Arc::clone(&self.ear), self.turn.clone());
        let (path, of) = (path.to_string(), file.to_path_buf());
        let started = std::thread::Builder::new()
            .name("lumap-listening".into())
            .spawn(move || {
                // A file that trips the listening up is one song unheard, never a list that
                // stands still.
                let heard = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Result<Box<SongBeat>, String> {
                        crate::local_path::check_song(&path)?;
                        turn.hear(ear.as_ref(), &of, true)
                            .map(|h| Box::new(song_beat(&path, &h)))
                            .map_err(|e| e.to_string())
                    },
                ))
                .unwrap_or_else(|_| Err("lumap could not make sense of its sound.".into()));
                let _ = tx.send(Message::Heard(of, heard));
            })
            .is_ok();
        if started {
            self.hearing.now = Some(file.to_path_buf());
        }
        started
    }

    /// The file that is listened to by itself now.
    pub fn hearing(&self) -> Option<&Path> {
        self.hearing.now()
    }

    /// How many songs were listened to by themselves since there was last nothing to do.
    pub fn heard_so_far(&self) -> usize {
        self.hearing.done
    }

    /// Nothing is left to listen to: the next song counts from one again.
    pub fn all_heard(&mut self) {
        self.hearing.done = 0;
    }

    /// Why `file` could not be listened to, when it was tried.
    pub fn why_unheard(&self, file: &Path) -> Option<&str> {
        self.hearing.unheard.get(file).map(String::as_str)
    }

    /// Forgets that songs could not be heard: they are tried again.
    pub fn retry_unheard(&mut self) {
        self.hearing.unheard.clear();
    }

    /// What was heard in `file` earlier while lumap runs, for the song the project calls
    /// `path`: `None` when it was not, or the file has changed since.
    pub fn known(&self, path: &str, file: &Path) -> Option<SongBeat> {
        let (when, beat) = self.hearing.known.get(file)?;
        (*when == stamp(file)).then(|| SongBeat {
            path: path.to_string(),
            ..beat.clone()
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "hearing_tests.rs"]
mod tests;
