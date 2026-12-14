//! The beat map of a take: where the show's music sits in the film.
//!
//! When a recording ends lumap knows which stretch of the music was heard at which second of
//! the film (the same reckoning that lays the music under it, [`super::sound`]). That is kept
//! beside the film as `<take>.beats.json`, so the take can be cut to the music later without
//! the show running: a bar of the score, on the music's timeline, becomes a stretch of the
//! film ([`film_bars`]), and the songs heard under a piece of the film follow it into the cut
//! ([`cut_clips`]).

use crate::jukebox::Heard;
use crate::record::Clip;
use lumap_core::cut_plan::BarEnergy;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// What a take's beat map is called after its film: `<take>.beats.json`.
pub const SUFFIX: &str = ".beats.json";
/// A stretch shorter than this, in seconds, is not worth keeping.
const SHORTEST: f64 = 0.01;

/// A stretch of the music's timeline as it sits in the film.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// Where it starts on the music's timeline (the show's timeline, as the score has it).
    pub music: f64,
    /// The second of the film it starts at.
    pub film: f64,
    /// How long it is.
    pub seconds: f64,
}

/// Where the music is in one take, and what was heard in it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BeatMap {
    /// The music's timeline in the film, in order.
    pub spans: Vec<Span>,
    /// The songs heard in the film, as they were (to be) laid under it.
    pub clips: Vec<Clip>,
    /// The film has those songs as its sound.
    pub sound: bool,
    /// How long the film is, in seconds.
    pub seconds: f64,
}

/// Where the beat map of `film` is kept.
#[must_use]
pub fn path_for(film: &Path) -> PathBuf {
    let stem = film.file_stem().unwrap_or(film.as_os_str());
    let mut name = stem.to_os_string();
    name.push(SUFFIX);
    film.with_file_name(name)
}

/// Where the music's timeline sits in a film: the stretches of `heard` as seconds of the film.
/// `zero` is the cue clock at the film's first picture, `lag` how far the camera runs behind,
/// `seconds` the film's length and `gaps` the time it leaves out, as [`super::sound::clips`]
/// takes them.
#[must_use]
pub fn spans(heard: &[Heard], zero: f64, lag: f64, seconds: f64, gaps: &[(f64, f64)]) -> Vec<Span> {
    let left_out: f64 = gaps.iter().map(|(_, len)| len).sum();
    let length = seconds + left_out;
    let mut out = Vec::new();
    if ![zero, lag, length].iter().all(|v| v.is_finite()) {
        return out;
    }
    for stretch in heard {
        let (from, to) = (stretch.from, stretch.until - stretch.origin);
        let start = stretch.origin + from - zero + lag;
        if !(start.is_finite() && to.is_finite()) {
            continue;
        }
        let (a, b) = (start.max(0.0), (start + (to - from)).min(length));
        if b - a < SHORTEST {
            continue;
        }
        let music = from + (a - start);
        let (mut kept_from, mut cut) = (0.0, 0.0);
        let ends = gaps
            .iter()
            .map(|(at, len)| (*at, *len))
            .chain([(f64::INFINITY, 0.0)]);
        for (gap, len) in ends {
            let (pa, pb) = (a.max(kept_from), b.min(gap));
            if pb - pa >= SHORTEST {
                out.push(Span {
                    music: music + (pa - a),
                    film: pa - cut,
                    seconds: pb - pa,
                });
            }
            kept_from = gap + len;
            cut += len;
        }
    }
    out.sort_by(|x, y| x.film.total_cmp(&y.film));
    out
}

/// The bars of the score (on the music's timeline) as stretches of the film, in the film's
/// order. A bar the film did not see is left out; one it saw part of is cut to that part.
#[must_use]
pub fn film_bars(spans: &[Span], bars: &[BarEnergy]) -> Vec<BarEnergy> {
    let mut out = Vec::new();
    for bar in bars {
        for span in spans {
            let a = bar.start_secs.max(span.music);
            let b = bar.end_secs.min(span.music + span.seconds);
            if b - a >= SHORTEST {
                out.push(BarEnergy {
                    start_secs: span.film + (a - span.music),
                    end_secs: span.film + (b - span.music),
                    energy: bar.energy,
                });
            }
        }
    }
    out.sort_by(|x, y| x.start_secs.total_cmp(&y.start_secs));
    out
}

/// One piece of a cut: `from..to` seconds of its film, placed at `at` seconds into the cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The film it is copied from.
    pub film: PathBuf,
    /// Where in the film it starts.
    pub from: f64,
    /// Where it ends.
    pub to: f64,
    /// The second of the cut it starts at.
    pub at: f64,
}

/// The songs under a cut: what was heard under each piece of the take, moved to where the
/// piece sits in the cut.
#[must_use]
pub fn cut_clips(clips: &[Clip], pieces: &[Piece]) -> Vec<Clip> {
    let mut out = Vec::new();
    for piece in pieces {
        for clip in clips {
            let end = clip.at + clip.seconds();
            let (a, b) = (clip.at.max(piece.from), end.min(piece.to));
            if b - a < SHORTEST {
                continue;
            }
            out.push(Clip {
                file: clip.file.clone(),
                at: piece.at + (a - piece.from),
                from: clip.from + (a - clip.at),
                to: clip.from + (b - clip.at),
                fade_in: clip.fade_in,
                fade_out: clip.fade_out,
                end: clip.end,
            });
        }
    }
    out
}

impl BeatMap {
    /// The map as the file keeps it.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "version": 1,
            "seconds": self.seconds,
            "sound": self.sound,
            "spans": self
                .spans
                .iter()
                .map(|s| json!([s.music, s.film, s.seconds]))
                .collect::<Vec<_>>(),
            "clips": self.clips.iter().map(|c| json!({
                "file": c.file.display().to_string(),
                "at": c.at,
                "from": c.from,
                "to": c.to,
                "fade_in": c.fade_in,
                "fade_out": c.fade_out,
                "end": c.end,
            })).collect::<Vec<_>>(),
        })
    }

    /// A map read back; `None` for anything that is not one.
    #[must_use]
    pub fn from_json(value: &Value) -> Option<Self> {
        let num = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64);
        let spans = value
            .get("spans")?
            .as_array()?
            .iter()
            .map(|s| {
                let s = s.as_array()?;
                Some(Span {
                    music: s.first()?.as_f64()?,
                    film: s.get(1)?.as_f64()?,
                    seconds: s.get(2)?.as_f64()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let clips = value
            .get("clips")
            .and_then(Value::as_array)
            .map(|clips| {
                clips
                    .iter()
                    .filter_map(|c| {
                        Some(Clip {
                            file: PathBuf::from(c.get("file")?.as_str()?),
                            at: num(c, "at")?,
                            from: num(c, "from")?,
                            to: num(c, "to")?,
                            fade_in: num(c, "fade_in").unwrap_or(0.0),
                            fade_out: num(c, "fade_out").unwrap_or(0.0),
                            end: num(c, "end")?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            spans,
            clips,
            sound: value.get("sound").and_then(Value::as_bool).unwrap_or(false),
            seconds: num(value, "seconds").unwrap_or(0.0),
        })
    }

    /// Keeps the map beside `film`.
    pub fn write(&self, film: &Path) -> std::io::Result<()> {
        std::fs::write(path_for(film), self.to_json().to_string())
    }

    /// The map kept beside `film`, when there is one that can be read.
    #[must_use]
    pub fn read(film: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path_for(film)).ok()?;
        Self::from_json(&serde_json::from_str(&text).ok()?)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn heard(origin: f64, from: f64, until: f64) -> Heard {
        Heard {
            origin,
            from,
            until,
            songs: Vec::new(),
        }
    }

    #[test]
    fn the_music_sits_in_the_film_where_it_was_heard_and_skips_the_gaps() {
        // The film starts at clock 100, GO at 103, the camera 0.5 s behind, a minute of film.
        let s = spans(&[heard(103.0, 0.0, 500.0)], 100.0, 0.5, 60.0, &[]);
        assert_eq!(s.len(), 1);
        assert!(near(s[0].music, 0.0) && near(s[0].film, 3.5) && near(s[0].seconds, 56.5));
        // Music that started before the film: the film begins part way into it.
        let s = spans(&[heard(90.0, 0.0, 500.0)], 100.0, 0.0, 30.0, &[]);
        assert!(near(s[0].music, 10.0) && near(s[0].film, 0.0) && near(s[0].seconds, 30.0));
        // A two second gap at 10 s: the music after it moves up by two seconds.
        let s = spans(
            &[heard(100.0, 0.0, 500.0)],
            100.0,
            0.0,
            20.0,
            &[(10.0, 2.0)],
        );
        assert_eq!(s.len(), 2);
        assert!(near(s[0].film, 0.0) && near(s[0].seconds, 10.0));
        assert!(near(s[1].music, 12.0) && near(s[1].film, 10.0) && near(s[1].seconds, 10.0));
        // Music stopped before the film began: nothing.
        assert!(spans(&[heard(10.0, 0.0, 20.0)], 100.0, 0.0, 20.0, &[]).is_empty());
        assert!(spans(&[heard(100.0, 0.0, 500.0)], f64::NAN, 0.0, 20.0, &[]).is_empty());
    }

    #[test]
    fn bars_become_stretches_of_the_film() {
        let spans = [
            Span {
                music: 10.0,
                film: 0.0,
                seconds: 5.0,
            },
            // The music was stopped and started again from 40 s.
            Span {
                music: 40.0,
                film: 8.0,
                seconds: 4.0,
            },
        ];
        let bar = |s, e, energy| BarEnergy {
            start_secs: s,
            end_secs: e,
            energy,
        };
        let bars = [
            bar(8.0, 12.0, 0.2),
            bar(12.0, 16.0, 0.9),
            bar(20.0, 24.0, 0.5),
            bar(40.0, 42.0, 0.7),
        ];
        let film = film_bars(&spans, &bars);
        assert_eq!(film.len(), 3, "the bar the film never saw is left out");
        // Only the part the film saw: music 10..12 is film 0..2.
        assert!(near(film[0].start_secs, 0.0) && near(film[0].end_secs, 2.0));
        assert!(near(film[1].start_secs, 2.0) && near(film[1].end_secs, 5.0));
        assert!(near(film[2].start_secs, 8.0) && near(film[2].end_secs, 10.0));
        assert!((film[2].energy - 0.7).abs() < 1e-6);
    }

    #[test]
    fn the_songs_follow_their_pieces_into_the_cut() {
        let clip = Clip {
            file: "a.flac".into(),
            at: 2.0,
            from: 0.0,
            to: 20.0,
            fade_in: 0.0,
            fade_out: 2.0,
            end: 20.0,
        };
        let piece = |from, to, at| Piece {
            film: "take.mp4".into(),
            from,
            to,
            at,
        };
        let clips = cut_clips(&[clip], &[piece(0.0, 4.0, 0.0), piece(10.0, 12.0, 4.0)]);
        assert_eq!(clips.len(), 2);
        // Film 2..4 is song 0..2, at the start of the cut plus 2 s.
        assert!(near(clips[0].at, 2.0) && near(clips[0].from, 0.0) && near(clips[0].to, 2.0));
        // Film 10..12 is song 8..10, four seconds into the cut.
        assert!(near(clips[1].at, 4.0) && near(clips[1].from, 8.0) && near(clips[1].to, 10.0));
        assert!(near(clips[1].fade_out, 2.0) && near(clips[1].end, 20.0));
        // A piece with no music under it adds nothing.
        assert!(cut_clips(&clips, &[piece(30.0, 40.0, 0.0)]).is_empty());
    }

    #[test]
    fn a_beat_map_is_kept_beside_its_film_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("Dream - take 01.mp4");
        assert_eq!(
            path_for(&film),
            dir.path().join("Dream - take 01.beats.json")
        );
        assert_eq!(BeatMap::read(&film), None);
        let map = BeatMap {
            spans: vec![Span {
                music: 1.0,
                film: 2.0,
                seconds: 3.0,
            }],
            clips: vec![Clip {
                file: "song one.flac".into(),
                at: 2.0,
                from: 1.0,
                to: 4.0,
                fade_in: 0.5,
                fade_out: 0.0,
                end: 100.0,
            }],
            sound: true,
            seconds: 9.0,
        };
        map.write(&film).unwrap();
        assert_eq!(BeatMap::read(&film), Some(map));
        std::fs::write(path_for(&film), "not json").unwrap();
        assert_eq!(BeatMap::read(&film), None);
        assert_eq!(BeatMap::from_json(&json!({"spans": [[1.0]]})), None);
        let bare = BeatMap::from_json(&json!({"spans": []})).unwrap();
        assert!(bare.clips.is_empty() && !bare.sound);
    }
}
