//! The show's music, playing: the right song sounding at the right place for wherever the cue
//! list is, started a moment early so it is heard on time, and the cues told to wait when the
//! sound runs behind them. Headless: it plays through an [`AudioOut`], which tests fake.
//!
//! While someone takes note ([`Jukebox::note`], the recorder does), it also keeps what was
//! heard and when ([`Heard`]), so a film of the show can be given the same music afterwards.

use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use lumap_core::soundtrack::{Segment, Soundtrack};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// How long a player is assumed to take from being asked to being heard, until one has been
/// timed. The next song is asked for this much early.
const LEAD: f64 = 0.3;
/// The longest a player may take to be heard before the wait is put down to something else.
const LONGEST_LEAD: f64 = 2.0;
/// Sound within this of the cues is in step.
const IN_STEP: f64 = 0.02;

/// One song sounding.
struct Sounding {
    segment: Segment,
    voice: Box<dyn Voice>,
    /// Its position has been compared with the cues once.
    checked: bool,
    /// It was asked for before its place on the timeline, to be heard on time.
    early: bool,
    /// How loud it plays, 0 to 1.
    volume: f64,
}

/// A stretch of the music as it was heard in the room: from one start of the music to its
/// stop (or to now, while it plays).
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// The clock time at which the music's timeline was at zero.
    pub origin: f64,
    /// Where on its timeline the music started, in seconds.
    pub from: f64,
    /// The clock time at which it stopped.
    pub until: f64,
    /// The songs it played, each with its file and how it was played. A song that would not
    /// play is not among them.
    pub songs: Vec<(PathBuf, Segment)>,
}

/// The music since it last started.
struct Span {
    /// Where on the timeline it started.
    from: f64,
    /// The songs it plays, once the first tick has seen the soundtrack.
    songs: Option<Vec<(PathBuf, Segment)>>,
}

/// Plays a [`Soundtrack`] along a clock.
pub struct Jukebox {
    out: Arc<dyn AudioOut>,
    sounding: Vec<Sounding>,
    /// Songs that have played out (or would not start) since the music last started.
    done: Vec<usize>,
    /// The clock time at which the music's timeline is at zero, while it plays.
    origin: Option<f64>,
    lead: f64,
    /// Whether the player is there, once asked.
    able: OnceLock<bool>,
    /// Why the music does not play, when it should.
    pub trouble: Option<String>,
    /// The music since it last started, while it plays.
    span: Option<Span>,
    /// What was heard and has stopped, while someone takes note.
    heard: Vec<Heard>,
    noting: bool,
    /// The clock time the jukebox last saw.
    last: f64,
    /// How loud songs play, 0 to 1.
    volume: f64,
}

impl Default for Jukebox {
    fn default() -> Self {
        Self::new(Arc::new(Ffplay))
    }
}

impl Jukebox {
    /// A jukebox that plays through `out`.
    pub fn new(out: Arc<dyn AudioOut>) -> Self {
        Self {
            out,
            sounding: Vec::new(),
            done: Vec::new(),
            origin: None,
            lead: LEAD,
            able: OnceLock::new(),
            trouble: None,
            span: None,
            heard: Vec::new(),
            noting: false,
            last: 0.0,
            volume: 1.0,
        }
    }

    /// How loud songs play, 0 to 1.
    pub fn volume(&self) -> f64 {
        self.volume
    }

    /// Sets how loud songs play, 0 to 1 (anything else is taken as the nearest of the two, and
    /// not-a-number as 1). Every song that starts from now on plays at it; a song that is
    /// sounding changes at once when its player can do that while it plays.
    pub fn set_volume(&mut self, volume: f64) {
        let volume = if volume.is_nan() {
            1.0
        } else {
            volume.clamp(0.0, 1.0)
        };
        if (volume - self.volume).abs() < 1e-9 {
            return;
        }
        self.volume = volume;
        for s in &mut self.sounding {
            if s.voice.set_volume(volume) {
                s.volume = volume;
            }
        }
    }

    /// True while a song sounds at an older level than [`Jukebox::volume`]: its player cannot
    /// change the level of a song that is already playing, so the new one is heard from the
    /// next song.
    pub fn volume_waits(&self) -> bool {
        self.sounding
            .iter()
            .any(|s| (s.volume - self.volume).abs() > 1e-9)
    }

    /// How loud the songs are right now, left and right, 0 to 1: `None` when the player has
    /// no meter to read.
    pub fn levels(&self) -> Option<[f32; 2]> {
        self.out.levels()
    }

    /// True when songs can be played: the player is there. Asked once and remembered until
    /// [`Jukebox::forget`].
    pub fn can_play(&self) -> bool {
        *self.able.get_or_init(|| self.out.available())
    }

    /// Forgets whether the player is there (the tools lumap uses may have changed).
    pub fn forget(&mut self) {
        self.able = OnceLock::new();
    }

    /// True while music plays (or is about to).
    pub fn playing(&self) -> bool {
        self.origin.is_some()
    }

    /// Where the music is on its timeline at clock time `now`, in seconds, while it plays.
    pub fn position(&self, now: f64) -> Option<f64> {
        self.origin.map(|origin| (now - origin).max(0.0))
    }

    /// Starts the music `at` seconds into its timeline, at clock time `now`. The songs
    /// themselves start on the next [`Jukebox::tick`].
    pub fn play(&mut self, at: f64, now: f64) {
        self.last = now;
        self.stop();
        self.trouble = None;
        self.origin = Some(now - at.max(0.0));
        self.span = Some(Span {
            from: at.max(0.0),
            songs: None,
        });
    }

    /// Stops the music.
    pub fn stop(&mut self) {
        if let (Some(span), Some(origin), true) = (self.span.take(), self.origin, self.noting) {
            self.heard.push(Heard {
                origin,
                from: span.from,
                until: self.last,
                songs: span.songs.unwrap_or_default(),
            });
        }
        self.sounding.clear();
        self.done.clear();
        self.origin = None;
    }

    /// Starts or stops taking note of what is heard. Music that already plays when the noting
    /// starts is noted from where it started; stopping forgets what was noted.
    pub fn note(&mut self, on: bool) {
        if on != self.noting {
            self.noting = on;
            self.heard.clear();
        }
    }

    /// What has been heard since the noting started, in order, up to clock time `now`.
    pub fn heard(&self, now: f64) -> Vec<Heard> {
        let mut heard = self.heard.clone();
        if let (Some(span), Some(origin), true) = (&self.span, self.origin, self.noting) {
            heard.push(Heard {
                origin,
                from: span.from,
                until: now,
                songs: span.songs.clone().unwrap_or_default(),
            });
        }
        heard
    }

    /// A song of the music that plays turned out not to sound: it was not heard.
    fn unheard(span: &mut Option<Span>, track: usize) {
        if let Some(songs) = span.as_mut().and_then(|s| s.songs.as_mut()) {
            songs.retain(|(_, segment)| segment.track != track);
        }
    }

    /// Keeps the right songs sounding at clock time `now`, files resolved against `base`.
    /// Returns how many seconds the cues should wait when the sound has turned out to run
    /// behind them (or ahead: a negative wait), so the two stay in step.
    pub fn tick(&mut self, soundtrack: &Soundtrack, base: &Path, now: f64) -> Option<f64> {
        let t = now - self.origin?;
        self.last = now;
        let segments = soundtrack.segments();
        if let Some(span) = self.span.as_mut().filter(|s| s.songs.is_none()) {
            let songs = segments.iter().filter_map(|segment| {
                let track = soundtrack.tracks.get(segment.track)?;
                Some((crate::resolve(&track.path, base), *segment))
            });
            span.songs = Some(songs.collect());
        }
        let (done, trouble, span) = (&mut self.done, &mut self.trouble, &mut self.span);
        self.sounding.retain_mut(|s| {
            let over = s.voice.finished();
            if over {
                done.push(s.segment.track);
                // A song that ends without ever being heard did not play: say which.
                if !s.checked && s.voice.position().is_none() {
                    Self::unheard(span, s.segment.track);
                    if let Some(track) = soundtrack.tracks.get(s.segment.track) {
                        *trouble = Some(format!(
                            "{} would not play. Is it still an audio file lumap can read?",
                            track.label()
                        ));
                    }
                }
            }
            !over
        });
        for segment in &segments {
            let wanted = t >= segment.start - self.lead && t < segment.start + segment.end;
            let known = self.done.contains(&segment.track)
                || self
                    .sounding
                    .iter()
                    .any(|s| s.segment.track == segment.track);
            if !wanted || known {
                continue;
            }
            let Some(track) = soundtrack.tracks.get(segment.track) else {
                continue;
            };
            let play = Play {
                from: (t - segment.start).max(0.0),
                end: segment.end,
                fade_in: segment.fade_in,
                fade_out: segment.fade_out,
                looping: false,
                volume: self.volume,
            };
            match self.out.start(&crate::resolve(&track.path, base), &play) {
                Ok(voice) => self.sounding.push(Sounding {
                    segment: *segment,
                    voice,
                    checked: false,
                    early: t < segment.start,
                    volume: self.volume,
                }),
                Err(why) => {
                    log::warn!("soundtrack: {why}");
                    self.trouble = Some(why);
                    self.done.push(segment.track);
                    Self::unheard(&mut self.span, segment.track);
                }
            }
        }
        let over = segments.last().is_none_or(|s| t >= s.start + s.end);
        if over && self.sounding.is_empty() {
            self.stop();
            return None;
        }
        // The first time a song says where it is, compare it with where the cues are.
        let mut wait = None;
        for s in &mut self.sounding {
            if s.checked {
                continue;
            }
            let Some(position) = s.voice.position() else {
                continue;
            };
            s.checked = true;
            let behind = t - (s.segment.start + position);
            if !s.early && (0.0..=LONGEST_LEAD).contains(&behind) {
                self.lead = behind;
            }
            if behind.abs() > IN_STEP && behind.abs() <= LONGEST_LEAD && wait.is_none() {
                wait = Some(behind);
            }
        }
        if let (Some(wait), Some(origin)) = (wait, &mut self.origin) {
            *origin += wait;
        }
        wait
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::audio::player::FakeOut;
    use lumap_core::soundtrack::Track;

    fn two_songs() -> Soundtrack {
        Soundtrack {
            crossfade: 2.0,
            length: None,
            tracks: vec![
                Track {
                    path: "a.flac".into(),
                    title: String::new(),
                    seconds: 10.0,
                },
                Track {
                    path: "b.flac".into(),
                    title: String::new(),
                    seconds: 8.0,
                },
            ],
        }
    }

    fn tick(j: &mut Jukebox, out: &FakeOut, s: &Soundtrack, now: f64) -> Option<f64> {
        out.set_now(now);
        j.tick(s, Path::new("shows"), now)
    }

    #[test]
    fn songs_start_in_turn_and_the_cues_wait_for_the_first_one() {
        let out = FakeOut::new(0.25);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        assert!(!j.playing());
        assert_eq!(tick(&mut j, &out, &s, 100.0), None, "nothing plays yet");
        j.play(0.0, 100.0);
        assert!(j.playing());
        assert_eq!(tick(&mut j, &out, &s, 100.0), None);
        let started = out.started();
        assert_eq!(started.len(), 1);
        assert!(started[0].path.ends_with("a.flac"));
        assert!(started[0].path.starts_with("shows"));
        assert_eq!(started[0].play.from, 0.0);
        assert_eq!(started[0].play.fade_out, 2.0);
        // Not heard yet: no opinion. Once it is, the cues are told how far behind it runs.
        assert_eq!(tick(&mut j, &out, &s, 100.1), None);
        let wait = tick(&mut j, &out, &s, 100.5).unwrap();
        assert!((wait - 0.25).abs() < 1e-9, "{wait}");
        assert!(
            (j.position(100.5).unwrap() - 0.25).abs() < 1e-9,
            "the timeline waited"
        );
        assert_eq!(tick(&mut j, &out, &s, 101.0), None, "told once");
        // The second song is asked for early by what the first one took, so it is on time.
        assert_eq!(tick(&mut j, &out, &s, 107.9), None);
        assert_eq!(out.started().len(), 1);
        assert_eq!(tick(&mut j, &out, &s, 108.0), None);
        let started = out.started();
        assert_eq!(started.len(), 2, "8 s in, less the lead");
        assert_eq!(started[1].play.from, 0.0);
        assert_eq!(
            (started[1].play.fade_in, started[1].play.fade_out),
            (2.0, 0.0)
        );
        assert_eq!(
            tick(&mut j, &out, &s, 108.6),
            None,
            "heard on time: no wait"
        );
        // The first plays out and goes; the second plays to the end and the music stops.
        tick(&mut j, &out, &s, 110.4);
        assert_eq!(out.stopped(), 1);
        tick(&mut j, &out, &s, 116.4);
        assert!(!j.playing());
        assert_eq!(out.stopped(), 2);
        assert_eq!(j.position(120.0), None);
    }

    #[test]
    fn starting_in_the_middle_seeks_and_stop_silences() {
        let out = FakeOut::new(0.1);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        j.play(9.0, 50.0);
        tick(&mut j, &out, &s, 50.0);
        let started = out.started();
        assert_eq!(started.len(), 2, "both songs sound in the crossfade");
        assert_eq!(started[0].play.from, 9.0);
        assert_eq!(started[1].play.from, 1.0);
        let wait = tick(&mut j, &out, &s, 50.2).unwrap();
        assert!((wait - 0.1).abs() < 1e-9);
        j.stop();
        assert_eq!(out.stopped(), 2);
        assert!(!j.playing());
        // Playing again starts afresh; a negative place is the beginning.
        j.play(-4.0, 60.0);
        assert_eq!(j.position(60.0), Some(0.0));
    }

    #[test]
    fn a_player_that_will_not_start_is_reported_once_and_the_show_goes_on() {
        let out = FakeOut::broken("no ffplay");
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        j.play(0.0, 0.0);
        assert_eq!(tick(&mut j, &out, &s, 0.0), None);
        assert_eq!(j.trouble.as_deref(), Some("no ffplay"));
        assert!(!j.can_play());
        j.forget();
        assert!(!j.can_play(), "asked again, and still not there");
        assert!(Jukebox::new(Arc::new(FakeOut::new(0.0))).can_play());
        assert!(j.playing(), "the timeline keeps running");
        tick(&mut j, &out, &s, 1.0);
        assert!(out.started().is_empty());
        tick(&mut j, &out, &s, 30.0);
        assert!(!j.playing(), "past the end");
        j.play(0.0, 40.0);
        assert_eq!(j.trouble, None, "a new start is a new try");
        // No songs: nothing to play, and the music is over at once.
        let mut empty = Jukebox::default();
        empty.play(0.0, 0.0);
        assert_eq!(
            empty.tick(&Soundtrack::default(), Path::new("."), 0.0),
            None
        );
        assert!(!empty.playing());
    }

    #[test]
    fn a_song_that_ends_without_being_heard_is_named() {
        let out = FakeOut::mute();
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        j.play(0.0, 0.0);
        tick(&mut j, &out, &s, 0.0);
        assert_eq!(j.trouble, None, "it has only just been asked for");
        tick(&mut j, &out, &s, 0.1);
        let why = j.trouble.take().unwrap();
        assert!(why.starts_with("a would not play"), "{why}");
        tick(&mut j, &out, &s, 0.2);
        assert_eq!(j.trouble, None, "said once: the song is not tried again");
        assert!(j.playing(), "the show's clock runs on");
    }

    #[test]
    fn what_was_heard_is_noted_while_someone_takes_note() {
        let out = FakeOut::new(0.25);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        // Nobody takes note: nothing is kept.
        j.play(0.0, 10.0);
        tick(&mut j, &out, &s, 10.0);
        j.stop();
        assert!(j.heard(11.0).is_empty());
        // Music that already plays when the noting starts is noted from its start, at the
        // place the cues waited for it to be heard.
        j.play(0.0, 100.0);
        tick(&mut j, &out, &s, 100.0);
        j.note(true);
        j.note(true);
        tick(&mut j, &out, &s, 100.5);
        let heard = j.heard(103.0);
        assert_eq!(heard.len(), 1);
        assert_eq!(
            (heard[0].origin, heard[0].from, heard[0].until),
            (100.25, 0.0, 103.0)
        );
        let songs = &heard[0].songs;
        assert_eq!(songs.len(), 2);
        assert!(songs[0].0.ends_with("a.flac") && songs[0].0.starts_with("shows"));
        assert_eq!((songs[1].1.start, songs[1].1.fade_in), (8.0, 2.0));
        // Starting it somewhere else ends that stretch where the new one starts; stopping
        // ends the new one at the last time the jukebox saw.
        j.play(9.0, 104.0);
        tick(&mut j, &out, &s, 104.0);
        tick(&mut j, &out, &s, 105.0);
        j.stop();
        let heard = j.heard(200.0);
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].until, 104.0);
        assert_eq!((heard[1].from, heard[1].until), (9.0, 105.0));
        assert!((heard[1].origin - 95.0).abs() < 0.26, "{}", heard[1].origin);
        // Music that plays out is noted to its end; no more noting forgets it all.
        j.play(16.0, 300.0);
        tick(&mut j, &out, &s, 300.0);
        assert!(!j.playing());
        let heard = j.heard(400.0);
        assert_eq!((heard.len(), heard[2].until), (3, 300.0));
        j.note(false);
        assert!(j.heard(400.0).is_empty());
    }

    #[test]
    fn a_song_that_did_not_sound_is_not_noted_as_heard() {
        let s = two_songs();
        // The player will not start.
        let out = FakeOut::broken("no ffplay");
        let mut j = Jukebox::new(Arc::new(out.clone()));
        j.note(true);
        j.play(0.0, 0.0);
        tick(&mut j, &out, &s, 0.0);
        let heard = j.heard(1.0);
        assert_eq!(heard[0].songs.len(), 1, "only the song not tried yet");
        assert_eq!(heard[0].songs[0].1.track, 1);
        // It starts and ends without a sound.
        let out = FakeOut::mute();
        let mut j = Jukebox::new(Arc::new(out.clone()));
        j.note(true);
        j.play(0.0, 0.0);
        tick(&mut j, &out, &s, 0.0);
        assert_eq!(j.heard(0.0)[0].songs.len(), 2);
        tick(&mut j, &out, &s, 0.1);
        assert_eq!(j.heard(0.1)[0].songs.len(), 1);
        // Stopped before the first tick: a stretch with no songs.
        let mut j = Jukebox::new(Arc::new(FakeOut::new(0.0)));
        j.note(true);
        j.play(0.0, 5.0);
        j.stop();
        assert!(j.heard(6.0)[0].songs.is_empty());
    }

    #[test]
    fn the_level_reaches_a_sounding_song_and_every_song_after_it() {
        let out = FakeOut::new(0.0);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        assert_eq!(j.volume(), 1.0);
        j.set_volume(0.5);
        j.play(0.0, 0.0);
        tick(&mut j, &out, &s, 0.0);
        assert_eq!(out.started()[0].play.volume, 0.5, "it starts at the level");
        assert!(out.volume_changes().is_empty());
        // Changed while it sounds: this player can do that, so nothing waits.
        j.set_volume(0.25);
        assert_eq!(out.volume_changes(), [0.25]);
        assert!(!j.volume_waits());
        j.set_volume(0.25);
        assert_eq!(
            out.volume_changes(),
            [0.25],
            "the same level is not sent twice"
        );
        // Out of range and not-a-number are put right.
        j.set_volume(7.0);
        assert_eq!(j.volume(), 1.0);
        j.set_volume(-1.0);
        assert_eq!(j.volume(), 0.0);
        j.set_volume(f64::NAN);
        assert_eq!(j.volume(), 1.0);
        // The next song starts at the level set last.
        j.set_volume(0.75);
        tick(&mut j, &out, &s, 8.0);
        assert_eq!(out.started()[1].play.volume, 0.75);
        // This player has no meter until it is given one.
        assert_eq!(j.levels(), None);
        out.set_levels(Some([0.4, 0.2]));
        assert_eq!(j.levels(), Some([0.4, 0.2]));
    }

    /// A player like ffplay: its songs keep the level they started with.
    struct Fixed;
    struct FixedVoice;
    impl Voice for FixedVoice {
        fn position(&self) -> Option<f64> {
            Some(0.0)
        }
        fn finished(&mut self) -> bool {
            false
        }
    }
    impl AudioOut for Fixed {
        fn start(&self, _: &Path, _: &Play) -> Result<Box<dyn Voice>, String> {
            Ok(Box::new(FixedVoice))
        }
        fn available(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_player_that_cannot_change_a_playing_song_says_the_level_waits() {
        let mut j = Jukebox::new(Arc::new(Fixed));
        let s = two_songs();
        j.play(0.0, 0.0);
        j.tick(&s, Path::new("shows"), 0.0);
        assert!(!j.volume_waits());
        j.set_volume(0.3);
        assert!(j.volume_waits(), "the song that sounds keeps its level");
        assert_eq!(j.levels(), None, "and this player has no meter");
        // Back at the level it plays at: nothing waits. Stopped: nothing sounds.
        j.set_volume(1.0);
        assert!(!j.volume_waits());
        j.set_volume(0.3);
        j.stop();
        assert!(!j.volume_waits());
    }

    #[test]
    fn a_wait_too_long_to_be_the_player_is_ignored() {
        let out = FakeOut::new(5.0);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        j.play(0.0, 0.0);
        tick(&mut j, &out, &s, 0.0);
        assert_eq!(tick(&mut j, &out, &s, 5.5), None);
        assert_eq!(j.position(5.5), Some(5.5), "the cues are left alone");
    }
}
