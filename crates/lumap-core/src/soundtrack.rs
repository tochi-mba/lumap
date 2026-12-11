//! The music a show plays along its cue list: songs in playing order, each overlapping the next
//! by a crossfade, on the timeline the self-running cues keep (see [`crate::cues::start_times`]).
//! This is the arithmetic only: which song sounds when, and how it fades. Playing the files is
//! the app's business.

use serde::{Deserialize, Serialize};

/// The fade that ends the music when [`Soundtrack::length`] cuts a song short, in seconds.
pub const END_FADE: f64 = 6.0;

/// One song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// The audio file, relative to the project file when not absolute.
    pub path: String,
    /// What the list calls it; the file's name when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Its length in seconds, measured when it was added.
    pub seconds: f64,
}

impl Track {
    /// The name shown for the song: its title, or its file name without the extension.
    #[must_use]
    pub fn label(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.trim().to_string();
        }
        let name = self.path.rsplit(['/', '\\']).next().unwrap_or(&self.path);
        match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => name.to_string(),
        }
    }
}

/// A show's music.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Soundtrack {
    /// Seconds a song and the next one overlap, one fading out while the other fades in.
    #[serde(skip_serializing_if = "is_zero")]
    pub crossfade: f64,
    /// Where the music ends, fading out, in seconds from its start. `None` plays the last song
    /// to its end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// The songs, in playing order.
    pub tracks: Vec<Track>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// How one song is played: where it sits on the show's timeline and how it fades.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// Which song.
    pub track: usize,
    /// When it starts, in seconds on the show's timeline.
    pub start: f64,
    /// How much of the file plays, in seconds from its beginning.
    pub end: f64,
    /// Seconds it takes to fade in from its beginning (`0` starts at full level).
    pub fade_in: f64,
    /// Seconds it takes to fade out, ending at `end` (`0` plays to the end at full level).
    pub fade_out: f64,
}

impl Segment {
    /// True while the song sounds at timeline time `t`.
    #[must_use]
    pub fn sounds_at(&self, t: f64) -> bool {
        t >= self.start && t < self.start + self.end
    }
}

impl Soundtrack {
    /// No songs: left out of saved project files.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// The overlap between neighbouring songs: the crossfade, never negative and never more
    /// than half the shortest song.
    #[must_use]
    pub fn overlap(&self) -> f64 {
        let shortest = self
            .tracks
            .iter()
            .map(|t| length_of(t) / 2.0)
            .fold(f64::INFINITY, f64::min);
        if !self.crossfade.is_finite() || !shortest.is_finite() {
            return 0.0;
        }
        self.crossfade.clamp(0.0, shortest)
    }

    /// How every song is played, in order. A song the music's length ends before is left out.
    #[must_use]
    pub fn segments(&self) -> Vec<Segment> {
        let overlap = self.overlap();
        let limit = self
            .length
            .filter(|l| l.is_finite() && *l > 0.0)
            .unwrap_or(f64::INFINITY);
        let last = self.tracks.len().saturating_sub(1);
        let mut out = Vec::new();
        let mut start = 0.0;
        for (i, track) in self.tracks.iter().enumerate() {
            let seconds = length_of(track);
            if start >= limit || seconds <= 0.0 {
                break;
            }
            let cut = limit - start < seconds;
            let end = seconds.min(limit - start);
            let fade_out = if cut {
                END_FADE.max(overlap).min(end)
            } else if i < last {
                overlap
            } else {
                0.0
            };
            out.push(Segment {
                track: i,
                start,
                end,
                fade_in: if i == 0 { 0.0 } else { overlap },
                fade_out,
            });
            start += seconds - overlap;
        }
        out
    }

    /// How long the music lasts, in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.segments().last().map_or(0.0, |s| s.start + s.end)
    }

    /// How long the music lasts when played to the end of its last song, ignoring `length`.
    #[must_use]
    pub fn total_seconds(&self) -> f64 {
        let overlap = self.overlap();
        let mut start = 0.0;
        let mut end_total = 0.0;
        for track in &self.tracks {
            let seconds = length_of(track);
            if seconds <= 0.0 {
                break;
            }
            end_total = start + seconds;
            start += seconds - overlap;
        }
        end_total
    }

    /// The song heard at timeline time `t`: during a crossfade, the one coming in.
    #[must_use]
    pub fn track_at(&self, t: f64) -> Option<usize> {
        self.segments()
            .iter()
            .rev()
            .find(|s| s.sounds_at(t))
            .map(|s| s.track)
    }
}

/// A song's usable length: its seconds when they are a positive number, else nothing.
fn length_of(track: &Track) -> f64 {
    if track.seconds.is_finite() {
        track.seconds.max(0.0)
    } else {
        0.0
    }
}

/// `mm:ss` for a number of seconds, as the interface shows times.
#[must_use]
pub fn clock(seconds: f64) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.0).round() as u64
    } else {
        0
    };
    format!("{}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn song(path: &str, seconds: f64) -> Track {
        Track {
            path: path.into(),
            title: String::new(),
            seconds,
        }
    }

    #[test]
    fn songs_follow_each_other_and_overlap_by_the_crossfade() {
        let mut s = Soundtrack {
            tracks: vec![
                song("a.mp3", 100.0),
                song("b.mp3", 60.0),
                song("c.mp3", 80.0),
            ],
            ..Soundtrack::default()
        };
        let plain = s.segments();
        assert_eq!(plain.len(), 3);
        assert_eq!(
            plain.iter().map(|p| p.start).collect::<Vec<_>>(),
            vec![0.0, 100.0, 160.0]
        );
        assert!(plain.iter().all(|p| p.fade_in == 0.0 && p.fade_out == 0.0));
        assert_eq!(s.seconds(), 240.0);
        s.crossfade = 4.0;
        let faded = s.segments();
        assert_eq!(
            faded.iter().map(|p| p.start).collect::<Vec<_>>(),
            vec![0.0, 96.0, 152.0]
        );
        assert_eq!((faded[0].fade_in, faded[0].fade_out), (0.0, 4.0));
        assert_eq!((faded[1].fade_in, faded[1].fade_out), (4.0, 4.0));
        assert_eq!(
            (faded[2].fade_in, faded[2].fade_out),
            (4.0, 0.0),
            "the last song plays out"
        );
        assert_eq!(s.seconds(), 232.0);
        assert_eq!(s.track_at(10.0), Some(0));
        assert_eq!(s.track_at(97.0), Some(1), "the song coming in");
        assert_eq!(s.track_at(231.9), Some(2));
        assert_eq!(s.track_at(232.0), None);
        assert_eq!(s.track_at(-1.0), None);
    }

    #[test]
    fn a_length_cuts_the_music_with_a_fade_and_drops_songs_after_it() {
        let mut s = Soundtrack {
            crossfade: 2.0,
            length: Some(130.0),
            tracks: vec![
                song("a.mp3", 100.0),
                song("b.mp3", 60.0),
                song("c.mp3", 80.0),
            ],
        };
        let plan = s.segments();
        assert_eq!(plan.len(), 2, "the third song starts after the end");
        assert_eq!(plan[1].start, 98.0);
        assert_eq!(plan[1].end, 32.0);
        assert_eq!(plan[1].fade_out, END_FADE);
        assert_eq!(s.seconds(), 130.0);
        s.length = Some(3.0);
        let short = s.segments();
        assert_eq!(short.len(), 1);
        assert_eq!(short[0].fade_out, 3.0, "never longer than what plays");
        s.length = Some(f64::NAN);
        assert_eq!(s.segments().len(), 3, "a length that is no number is none");
        s.length = Some(1e9);
        assert_eq!(s.seconds(), 236.0);
        assert_eq!(s.segments()[2].fade_out, 0.0);
    }

    #[test]
    fn odd_numbers_are_tolerated() {
        let mut s = Soundtrack::default();
        assert!(s.is_empty());
        assert_eq!(s.seconds(), 0.0);
        assert_eq!(s.overlap(), 0.0);
        assert!(s.segments().is_empty());
        s.tracks = vec![song("a.mp3", 10.0), song("b.mp3", 4.0)];
        s.crossfade = 30.0;
        assert_eq!(s.overlap(), 2.0, "half the shortest song at most");
        s.crossfade = -3.0;
        assert_eq!(s.overlap(), 0.0);
        s.crossfade = f64::NAN;
        assert_eq!(s.overlap(), 0.0);
        s.tracks[1].seconds = f64::INFINITY;
        assert_eq!(s.segments().len(), 1, "a song with no length ends the list");
        s.tracks[0].seconds = -5.0;
        assert!(s.segments().is_empty());
    }

    #[test]
    fn songs_are_named_and_times_are_said_plainly() {
        let mut t = song("C:\\Music\\046 Coping Mechanism.flac", 169.0);
        assert_eq!(t.label(), "046 Coping Mechanism");
        t.path = "songs/plain".into();
        assert_eq!(t.label(), "plain");
        t.path = ".hidden".into();
        assert_eq!(t.label(), ".hidden");
        t.title = "  Coping Mechanism  ".into();
        assert_eq!(t.label(), "Coping Mechanism");
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(169.4), "2:49");
        assert_eq!(clock(600.0), "10:00");
        assert_eq!(clock(-4.0), "0:00");
        assert_eq!(clock(f64::NAN), "0:00");
    }

    #[test]
    fn a_soundtrack_round_trips_through_toml_and_leaves_defaults_out() {
        let s = Soundtrack {
            crossfade: 3.5,
            length: Some(600.0),
            tracks: vec![Track {
                path: "a.flac".into(),
                title: "A".into(),
                seconds: 12.5,
            }],
        };
        let text = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<Soundtrack>(&text).unwrap(), s);
        let plain = Soundtrack {
            tracks: vec![song("a.flac", 1.0)],
            ..Soundtrack::default()
        };
        let text = toml::to_string(&plain).unwrap();
        assert!(!text.contains("crossfade") && !text.contains("length") && !text.contains("title"));
        assert_eq!(toml::from_str::<Soundtrack>(&text).unwrap(), plain);
    }
}
