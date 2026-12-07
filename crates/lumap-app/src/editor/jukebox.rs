//! The show's music, playing: the right song sounding at the right place for wherever the cue
//! list is, started a moment early so it is heard on time, and the cues told to wait when the
//! sound runs behind them. Headless: it plays through an [`AudioOut`], which tests fake.

use lumap_core::soundtrack::{Segment, Soundtrack};
use lumap_sources::audio::player::{AudioOut, Ffplay, Play, Voice};
use std::path::Path;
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
        }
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
        self.stop();
        self.trouble = None;
        self.origin = Some(now - at.max(0.0));
    }

    /// Stops the music.
    pub fn stop(&mut self) {
        self.sounding.clear();
        self.done.clear();
        self.origin = None;
    }

    /// Keeps the right songs sounding at clock time `now`, files resolved against `base`.
    /// Returns how many seconds the cues should wait when the sound has turned out to run
    /// behind them (or ahead: a negative wait), so the two stay in step.
    pub fn tick(&mut self, soundtrack: &Soundtrack, base: &Path, now: f64) -> Option<f64> {
        let t = now - self.origin?;
        let segments = soundtrack.segments();
        let (done, trouble) = (&mut self.done, &mut self.trouble);
        self.sounding.retain_mut(|s| {
            let over = s.voice.finished();
            if over {
                done.push(s.segment.track);
                // A song that ends without ever being heard did not play: say which.
                if !s.checked && s.voice.position().is_none() {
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
            };
            match self
                .out
                .start(&lumap_sources::resolve(&track.path, base), &play)
            {
                Ok(voice) => self.sounding.push(Sounding {
                    segment: *segment,
                    voice,
                    checked: false,
                    early: t < segment.start,
                }),
                Err(why) => {
                    log::warn!("soundtrack: {why}");
                    self.trouble = Some(why);
                    self.done.push(segment.track);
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
    use lumap_core::soundtrack::Track;
    use lumap_sources::audio::player::FakeOut;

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
