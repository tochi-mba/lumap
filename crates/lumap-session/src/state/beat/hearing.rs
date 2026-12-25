//! Listening to the songs as soon as they are there: added, dropped in, or in a show that was
//! saved before anybody listened to them. One song at a time, on the show maker's own thread,
//! while the songs can be played, moved and taken off as ever. While a show is on or the
//! editor is locked live nothing is listened to, and what was heard just before waits: the
//! picture on the wall never starts to keep another beat because a file was read.

use super::super::Editor;
use lumap_core::beatmap::SongBeat;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How far the listening is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    /// The song listened to now, as the list calls it; `None` while the rest waits.
    pub song: Option<String>,
    /// Which of the songs that were still to be heard it is, from 1.
    pub nth: usize,
    /// How many there were.
    pub of: usize,
    /// Why the rest waits, when it does.
    pub waits: Option<&'static str>,
}

/// A song that could not be listened to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unheard {
    /// Its place in the music.
    pub track: usize,
    /// What the list calls it.
    pub song: String,
    /// Why not, in words.
    pub why: String,
}

impl Editor {
    /// The songs nothing is kept of and that were not tried in vain, each file once: its place
    /// in the music and its file.
    fn songs_to_hear(&self) -> Vec<(usize, PathBuf)> {
        let base = self.base_dir();
        let mut seen = BTreeSet::new();
        self.project
            .soundtrack
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| self.project.beatmap.song(&t.path).is_none())
            .filter(|(_, t)| seen.insert(t.path.as_str()))
            .map(|(i, t)| (i, lumap_sources::resolve(&t.path, &base)))
            .filter(|(_, file)| self.maker.why_unheard(file).is_none())
            .collect()
    }

    /// Starts listening to the next song nobody has heard, when it is its time. Called every
    /// frame; it looks at the songs, not at what was just added, so undoing, redoing and
    /// opening an older show are taken care of too.
    pub(in crate::state) fn listen_on(&mut self) {
        let music = &self.project.soundtrack;
        if music
            .tracks
            .iter()
            .all(|t| self.project.beatmap.song(&t.path).is_some())
        {
            if self.maker.hearing().is_none() {
                self.maker.all_heard();
            }
            return;
        }
        if self.maker.making() || self.maker.hearing().is_some() || self.waits_until().is_some() {
            return;
        }
        for (track, file) in self.songs_to_hear() {
            let path = self.project.soundtrack.tracks[track].path.clone();
            if let Some(beat) = self.maker.known(&path, &file) {
                self.project.beatmap.set(beat);
            } else {
                self.maker.hear(&path, &file);
                return;
            }
        }
        self.maker.all_heard();
    }

    /// Keeps what was heard in `file` with every song of the music that is that file and has
    /// nothing kept. It is no edit: nothing to undo, and a show that was only opened is not
    /// called changed for it.
    pub(in crate::state) fn keep_heard(&mut self, file: &Path, beat: &SongBeat) {
        let base = self.base_dir();
        let paths: Vec<String> = self
            .project
            .soundtrack
            .tracks
            .iter()
            .filter(|t| self.project.beatmap.song(&t.path).is_none())
            .filter(|t| lumap_sources::resolve(&t.path, &base) == file)
            .map(|t| t.path.clone())
            .collect();
        for path in paths {
            self.project.beatmap.set(SongBeat {
                path,
                ..beat.clone()
            });
        }
    }

    /// How far listening to the songs is; `None` when there is nothing left to listen to.
    #[must_use]
    pub fn listening(&self) -> Option<Listening> {
        let left = self.songs_to_hear();
        let now = self.maker.hearing();
        if left.is_empty() {
            return None;
        }
        let song = now
            .and_then(|file| left.iter().find(|(_, f)| f == file))
            .and_then(|(i, _)| self.project.soundtrack.tracks.get(*i))
            .map(lumap_core::soundtrack::Track::label);
        let done = self.maker.heard_so_far();
        Some(Listening {
            waits: if now.is_some() {
                None
            } else {
                self.waits_until()
            },
            song,
            nth: done + 1,
            of: done + left.len(),
        })
    }

    /// The songs that could not be listened to, and why.
    #[must_use]
    pub fn unheard_songs(&self) -> Vec<Unheard> {
        let base = self.base_dir();
        self.project
            .soundtrack
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| self.project.beatmap.song(&t.path).is_none())
            .filter_map(|(track, t)| {
                let file = lumap_sources::resolve(&t.path, &base);
                Some(Unheard {
                    track,
                    song: t.label(),
                    why: self.maker.why_unheard(&file)?.to_string(),
                })
            })
            .collect()
    }

    /// Tries the songs that could not be listened to again: the file is back, or ffmpeg is.
    pub fn try_unheard_again(&mut self) {
        self.maker.retry_unheard();
        self.listen_on();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "hearing_tests.rs"]
mod tests;
