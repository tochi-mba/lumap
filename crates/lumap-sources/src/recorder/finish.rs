//! What is left to do once a take's films are written: lay the show's music under them and
//! keep beside each film the small files a beat cut reads (its sync, `<film>.sync.json`, and
//! its beat map, `<film>.beats.json`).
//!
//! All of it touches the take's disk, which may be the one that just stopped answering, so it
//! runs on the thread that finishes the take and never on the app's frame loop: the recorder
//! only asks how it went ([`super::Recorder::poll_with`]). A take whose disk was found hung
//! keeps nothing beside its films. A file that cannot be kept is said in the take's result,
//! the way the rest of a take that goes wrong is.

use super::angles::Sync;
use super::beats::{self, BeatMap};
use super::sound::{self, Sound, Work};
use crate::record::{plain, Encoders, Halt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Writes a small file beside a film: the disk itself ([`on_disk`]), or a test's stand-in.
pub type Keep = Arc<dyn Fn(&Path, &[u8]) -> std::io::Result<()> + Send + std::marker::Sync>;

/// The real one: the bytes go to the file.
#[must_use]
pub fn on_disk() -> Keep {
    Arc::new(|path: &Path, bytes: &[u8]| std::fs::write(path, bytes))
}

/// What is left to do for a take whose films are written.
#[derive(Debug, Clone, Default)]
pub struct Finish {
    /// How each film lines up with the show's camera's, to keep beside it.
    pub syncs: Vec<(PathBuf, Sync)>,
    /// Where the music is in each film that heard some, to keep beside it.
    pub beats: Vec<(PathBuf, BeatMap)>,
    /// The films to lay the music under.
    pub work: Vec<Work>,
}

/// How finishing a take went.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Finished {
    /// Whether the music is in the films.
    pub sound: Sound,
    /// A sentence for each file that could not be kept.
    pub notes: Vec<String>,
}

impl Finish {
    /// True when there is nothing to do.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.syncs.is_empty() && self.beats.is_empty() && self.work.is_empty()
    }

    /// True when music is to be laid under a film.
    #[must_use]
    pub fn lays_music(&self) -> bool {
        !self.work.is_empty()
    }

    /// Does it, on the calling thread (the one that finishes the take): the syncs, then the
    /// music, then the beat maps, which say whether the music is in the film.
    #[must_use]
    pub fn run(self, encoders: &dyn Encoders, keep: &Keep, halt: &Halt) -> Finished {
        let mut notes = Vec::new();
        for (film, sync) in &self.syncs {
            if let Err(why) = keep(&Sync::path_for(film), sync.json().as_bytes()) {
                log::warn!("cannot keep the sync of {}: {why}", film.display());
                notes.push(format!(
                    "lumap could not keep how {} lines up with the take's other films ({}).",
                    name(film),
                    plain(&why.to_string())
                ));
            }
        }
        let sound = if self.work.is_empty() {
            Sound::None
        } else {
            sound::lay(encoders, &self.work, halt)
        };
        let added = sound == Sound::Added;
        for (film, mut map) in self.beats {
            map.sound = added;
            if let Err(why) = keep(
                &beats::path_for(&film),
                map.to_json().to_string().as_bytes(),
            ) {
                log::warn!("cannot keep the beat map of {}: {why}", film.display());
                notes.push(format!(
                    "lumap could not keep where the music is in {} ({}), so it cannot be cut \
                     to the beat.",
                    name(&film),
                    plain(&why.to_string())
                ));
            }
        }
        Finished { sound, notes }
    }

    /// What is said instead when the take's disk stopped answering: nothing is written to it,
    /// the music is not laid and nothing is kept beside the films.
    #[must_use]
    pub fn skipped(&self) -> Finished {
        let mut notes = Vec::new();
        if !self.syncs.is_empty() || !self.beats.is_empty() {
            notes.push(
                "Its disk stopped answering, so lumap kept nothing beside the films for a beat \
                 cut."
                    .to_string(),
            );
        }
        let sound = if self.work.is_empty() {
            Sound::None
        } else {
            Sound::Failed("its disk stopped answering".into())
        };
        Finished { sound, notes }
    }

    /// What is said when no thread could be started to do it (`why`): nothing is written.
    #[must_use]
    pub fn unstarted(&self, why: &str) -> Finished {
        let mut notes = Vec::new();
        if !self.syncs.is_empty() || !self.beats.is_empty() {
            notes.push(format!(
                "lumap kept nothing beside the films for a beat cut: it could not start a thread \
                 for it ({why})."
            ));
        }
        let sound = if self.work.is_empty() {
            Sound::None
        } else {
            Sound::Failed(format!("lumap could not start a thread for it ({why})"))
        };
        Finished { sound, notes }
    }
}

/// A film's name, for a sentence.
pub(super) fn name(film: &Path) -> String {
    film.file_name().map_or_else(
        || film.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}
