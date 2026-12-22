//! Putting in what the show maker has finished. Reading songs and listening to them takes a
//! while, and a show may have been started meanwhile: then what is ready waits, and goes in when
//! the show is unlocked and over. Nothing that runs is ever stopped for it.

use super::{Editor, CROSSFADE};
use lumap_core::autoshow::Score;
use lumap_core::beatmap::SongBeat;
use lumap_core::soundtrack::{Soundtrack, Track};
use std::path::PathBuf;

mod party;

/// What is ready and has not gone in yet, and the party that is on: what is made during one
/// goes in at once.
#[derive(Default)]
pub struct Waiting {
    songs: Vec<Track>,
    /// What was heard in songs that were listened to by themselves, by file.
    heard: Vec<(PathBuf, SongBeat)>,
    /// The show, and the music it was made to.
    show: Option<(NewShow, Vec<Track>)>,
    party: Option<party::Party>,
}

/// All a new show is made from.
#[derive(Debug, Clone)]
pub(super) struct NewShow {
    /// How long it is to be, in seconds.
    pub seconds: f64,
    /// What was heard in the music; `None` for a show without any.
    pub score: Option<Score>,
    /// One line per song that could not be heard.
    pub failed: Vec<String>,
    /// What was heard in each song, for the project to keep.
    pub beats: Vec<SongBeat>,
}

impl NewShow {
    pub fn new(seconds: f64, score: Option<Score>) -> Self {
        Self {
            seconds,
            score,
            failed: Vec::new(),
            beats: Vec::new(),
        }
    }
}

/// `1 song`, `2 songs`.
fn songs(n: usize) -> String {
    format!("{n} song{}", if n == 1 { "" } else { "s" })
}

impl Editor {
    /// True while a show is in front of people, or about to be: its cues run (or are paused, or
    /// wait for GO), its last look is on with the music playing out, a cue fades in, or it is
    /// counted down to. Music played by itself, to hear it, is none.
    #[must_use]
    pub fn show_is_on(&self) -> bool {
        self.countdown.is_some()
            || self.cues.is_fading()
            || (self.cues.since.is_some() && self.show_running())
    }

    /// Until when a new show and new songs have to wait; `None` when they can go in now.
    pub(super) fn waits_until(&self) -> Option<&'static str> {
        match (self.show_mode, self.show_is_on()) {
            (true, true) => Some("until you unlock and this show is over"),
            (true, false) => Some("until you unlock"),
            (false, true) => Some("until this show is over, or you press Stop all"),
            (false, false) => None,
        }
    }

    /// What is ready and waits, and until when. `None` when nothing does.
    #[must_use]
    pub fn new_show_note(&self) -> Option<String> {
        let until = self.waits_until()?;
        let n = self.waiting.songs.len();
        let ready = match (self.waiting.show.is_some(), n) {
            (false, 0) => return None,
            (true, 0) => "The new show is ready. It waits".to_string(),
            (false, 1) => "1 song is ready for the music. It waits".to_string(),
            (false, _) => format!("{} are ready for the music. They wait", songs(n)),
            (true, _) => format!("The new show and {} are ready. They wait", songs(n)),
        };
        Some(format!("{ready} {until}."))
    }

    /// True when something has waited and can go in now, at the next tick.
    pub(super) fn new_show_due(&self) -> bool {
        let waiting = self.waiting.show.is_some()
            || !self.waiting.songs.is_empty()
            || !self.waiting.heard.is_empty();
        waiting && self.waits_until().is_none()
    }

    /// Puts in what has waited, once nothing stands in its way any more.
    pub(super) fn put_in_waiting(&mut self) {
        self.tick_party();
        if !self.new_show_due() {
            return;
        }
        let songs = std::mem::take(&mut self.waiting.songs);
        let heard = std::mem::take(&mut self.waiting.heard);
        let show = self.waiting.show.take();
        for (file, beat) in heard {
            self.keep_heard(&file, &beat);
        }
        if !songs.is_empty() {
            self.put_in_songs(songs, &[]);
        }
        let Some((new, music)) = show else {
            return;
        };
        if music == self.project.soundtrack.tracks {
            self.put_in_show(new);
            return;
        }
        // The music has changed while it waited: it is made to the music there is now, after
        // listening to what nobody has heard yet.
        self.keep_beats(new.beats);
        self.make_show(new.seconds);
    }

    /// Keeps what was heard in the songs with the project, whether or not a show can be made of
    /// it: the next make needs no listening. Cuts between parts that a person moved stay where
    /// they were put. Returns how many did.
    fn keep_beats(&mut self, beats: Vec<SongBeat>) -> usize {
        self.dirty |= !beats.is_empty();
        let mut moved = 0;
        for beat in beats {
            let beat = match self.project.beatmap.song(&beat.path) {
                Some(old) => beat.keeping_cuts_of(old),
                None => beat,
            };
            moved += beat.moved_cuts.len();
            self.project.beatmap.set(beat);
        }
        moved
    }

    /// Keeps what was heard in a song that was listened to by itself, or has it wait: the looks
    /// of a show that is on go on keeping the beat they kept.
    pub(super) fn put_in_heard(&mut self, file: PathBuf, beat: SongBeat) {
        if self.waits_until().is_some() {
            self.waiting.heard.push((file, beat));
        } else {
            self.keep_heard(&file, &beat);
        }
    }

    /// Adds songs that were read to the music, or has them wait. `failed` says which picked
    /// files are none.
    pub(super) fn put_in_songs(&mut self, tracks: Vec<Track>, failed: &[String]) {
        if self.party_on() {
            self.party_songs(tracks, failed);
            return;
        }
        let n = tracks.len();
        let said = if n == 0 {
            None
        } else if self.waits_until().is_some() {
            self.waiting.songs.extend(tracks);
            self.new_show_note()
        } else {
            let added = self.edit_soundtrack(move |s: &mut Soundtrack| {
                if s.tracks.is_empty() && s.crossfade == 0.0 {
                    s.crossfade = CROSSFADE;
                }
                s.tracks.extend(tracks);
            });
            added.then(|| format!("Added {} to the music.", songs(n)))
        };
        if let Some(status) = failed.first().cloned().or(said) {
            self.status = status;
        }
    }

    /// Makes `new` the show, or has it wait.
    pub(super) fn put_in_show(&mut self, new: NewShow) {
        if self.party_on() {
            self.party_show(new);
            return;
        }
        if self.waits_until().is_some() {
            let music = self.project.soundtrack.tracks.clone();
            self.waiting.show = Some((new, music));
            self.status = self.new_show_note().unwrap_or_default();
            return;
        }
        let moved = self.keep_beats(new.beats);
        // The show is made to the parts as they were put, not as they were heard.
        let score = if moved > 0 {
            Some(self.project.beatmap.score(&self.project.soundtrack))
        } else {
            new.score
        };
        if self.finish_show(new.seconds, score.as_ref()) {
            if moved > 0 {
                let them = if moved == 1 { "it" } else { "them" };
                self.status = format!(
                    "{} {} you moved stayed where you put {them}.",
                    self.status,
                    lumap_core::words::count(moved, "part")
                );
            }
            if let Some(why) = new.failed.first() {
                self.status = format!("{} But {why}", self.status);
            }
        }
    }
}
