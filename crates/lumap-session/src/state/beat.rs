//! The beat the show is made to, put right by hand: a song's tempo halved, doubled or tapped
//! in, whether making the show keeps your own surfaces lit, and whether the made show still
//! matches its music. Each change is one undo step on the project's
//! [`lumap_core::beatmap::Beatmap`].

use super::Editor;
use lumap_core::beatmap::SongBeat;
use lumap_core::cues::{part_of, start_times};
use lumap_sources::audio::listen::{Heard, HeardDetail};

mod hearing;
mod strip;

pub use hearing::{Listening, Unheard};
pub use strip::{TapGo, ONE_STEP};

impl Editor {
    /// What was heard in song `track` of the soundtrack, when it has been listened to.
    #[must_use]
    pub fn song_beat(&self, track: usize) -> Option<&SongBeat> {
        let path = &self.project.soundtrack.tracks.get(track)?.path;
        self.project.beatmap.song(path)
    }

    /// Changes what was heard in song `track` as one undo step. False when the editor is
    /// locked, the song was not heard, or nothing changes.
    fn edit_beat(&mut self, track: usize, f: impl FnOnce(&SongBeat) -> SongBeat) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(old) = self.song_beat(track).cloned() else {
            return false;
        };
        let new = f(&old);
        if new == old {
            return false;
        }
        let bpm = new.bpm;
        let ok = self.edit_named("Change the tempo", move |p| p.beatmap.set(new));
        if ok {
            self.status = format!("{bpm:.0} BPM. Make the show again to follow it.");
        }
        ok
    }

    /// Halves (`0.5`) or doubles (`2`) the tempo of song `track`: what to do when the show
    /// maker heard it twice too fast or too slow.
    pub fn scale_bpm(&mut self, track: usize, factor: f64) -> bool {
        self.edit_beat(track, |b| b.scaled(factor))
    }

    /// Sets the tempo of song `track` to `bpm` (a tapped one): its bars are laid out evenly
    /// at it.
    pub fn set_bpm(&mut self, track: usize, bpm: f64) -> bool {
        self.edit_beat(track, |b| b.at_bpm(bpm))
    }

    /// Whether making the show leaves your own surfaces as they are (one undo step).
    pub fn set_keep_surfaces(&mut self, keep: bool) -> bool {
        if self.show_mode || self.project.beatmap.keep_surfaces == keep {
            return false;
        }
        self.edit_named("Keep my surface content", move |p| {
            p.beatmap.keep_surfaces = keep;
        })
    }

    /// True when the made show was made from music, a tempo, a choice or surface corners that
    /// have changed since: it wants making again.
    #[must_use]
    pub fn made_show_stale(&self) -> bool {
        self.has_made_show()
            && (self.project.beatmap.stale(&self.project.soundtrack)
                || self
                    .project
                    .beatmap
                    .moved_surface_since_made(&self.project)
                    .is_some())
    }

    /// The first own surface moved since the made show was built, if any.
    #[must_use]
    pub fn moved_surface_since_made(&self) -> Option<String> {
        self.has_made_show()
            .then(|| self.project.beatmap.moved_surface_since_made(&self.project))
            .flatten()
    }

    /// Listens to song `track` again (its tempo, bars and loud passages) and makes the show
    /// from it and what was kept of the other songs, for a show `seconds` long: one song
    /// heard wrong is put right without listening to the whole music. False when locked or
    /// there is no such song.
    pub fn listen_to_song(&mut self, track: usize, seconds: f64) -> bool {
        if self.show_mode || track >= self.project.soundtrack.tracks.len() {
            return false;
        }
        let kept = self.kept_of_songs();
        let base = self.base_dir();
        self.maker
            .listen_one(&self.project.soundtrack, &base, seconds, track, kept);
        true
    }

    /// What was heard in each song before, by its place in the music, as the show maker takes it.
    pub(super) fn kept_of_songs(&self) -> Vec<Option<HeardDetail>> {
        let beatmap = &self.project.beatmap;
        let kept = |b: &SongBeat| HeardDetail {
            heard: Heard {
                bpm: b.bpm,
                beats: b.beats.clone(),
                bars: b.bars.clone(),
                energy: b.energy.clone(),
            },
            per_bar: b.per_bar,
            sure: b.sure.unwrap_or(0.0),
            parts: b.parts.clone(),
            loudness: b.loudness,
        };
        let tracks = &self.project.soundtrack.tracks;
        tracks
            .iter()
            .map(|t| beatmap.song(&t.path).map(kept))
            .collect()
    }

    /// Plays the music from `at` seconds on its timeline, to hear that place: the beat strip's
    /// playhead. A show that runs is moved there instead, cues and all. False without songs.
    pub fn play_music_from(&mut self, at: f64, now: f64) -> bool {
        if !at.is_finite() || self.project.soundtrack.is_empty() {
            return false;
        }
        if self.show_running() || self.show_paused() {
            return self.seek_show(at, now);
        }
        let at = at.clamp(0.0, self.project.soundtrack.seconds());
        self.jukebox.play(at, now);
        true
    }

    /// Plays the show from `at` seconds on its timeline, cues and music together: the song
    /// strip under the Storyboard. Cues that run (or a paused show) are moved there, as
    /// [`Self::play_music_from`] does. Cues that are stopped start at the moment `at` falls in,
    /// so that moment is the current one and the wall shows it, even while the music played by
    /// itself. A list with no timeline (its first cue waits for GO) only plays the music. One GO
    /// and at most one seek: nothing here waits on a source. False without songs.
    pub fn play_show_from(&mut self, at: f64, now: f64) -> bool {
        if !at.is_finite() || self.project.soundtrack.is_empty() {
            return false;
        }
        let times = start_times(&self.project.cues);
        let cues_run = self.cues.is_running(&self.project.cues) || self.show_paused();
        if cues_run || times.is_empty() {
            return self.play_music_from(at, now);
        }
        let at = at.clamp(0.0, self.project.soundtrack.seconds());
        let index = times.iter().rposition(|start| *start <= at).unwrap_or(0);
        // A hit only flashes: the show starts from the moment it belongs to.
        let part = part_of(&self.project.cues, index).unwrap_or(index);
        if !self.cue_go(part, now) {
            return false;
        }
        if (at - times[part]).abs() > 1e-3 {
            self.seek_show(at, now);
        }
        true
    }
}
