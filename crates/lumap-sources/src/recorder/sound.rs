//! The show's music under a recording.
//!
//! The camera films without sound. While a recording runs the jukebox takes note of what it
//! plays and when ([`Heard`]); when the film is written, that is turned into what sounded at
//! which second of the film ([`clips`]), and a thread lays those songs under the pictures
//! ([`lay`]) before the recording is called finished. The film with sound takes the silent
//! one's place only once it is complete; whatever goes wrong, the silent film stays.
//!
//! Sound and picture agree: the camera shows the wall as it was a moment ago (its lag), so the
//! music belonging to a picture is the music that sounded that much earlier.

use super::files;
use super::mark::FileMark;
use crate::jukebox::Heard;
use crate::record::{plain, Clip, Encoders, Halt, HALTED};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A stretch of sound shorter than this is not worth a clip, in seconds.
const SHORTEST: f64 = 0.01;

/// Whether a finished recording has the show's music.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Sound {
    /// No music played while it was filmed: it is silent, as it should be.
    #[default]
    None,
    /// The music is in it.
    Added,
    /// Music played, but could not be added (why): the video is silent.
    Failed(String),
}

/// What the app tells the recorder about the music when a film has been written.
#[derive(Debug, Clone, Default)]
pub struct Music {
    /// What was heard while the recording ran.
    pub heard: Vec<Heard>,
    /// The cue clock's time now: `heard` is told in it.
    pub clock: f64,
    /// How far the show's camera's pictures run behind the wall.
    pub lag: Duration,
    /// The same of the other cameras whose delay is known, by the name their films carry.
    pub lags: Vec<(String, Duration)>,
}

impl Music {
    /// How far the pictures of `take`'s camera run behind the wall, in seconds. A camera nobody
    /// measured is taken to run like the show's own.
    fn lag_of(&self, take: &Take) -> f64 {
        let own = take.camera.as_ref().and_then(|camera| {
            let mut known = self.lags.iter();
            known.find(|(name, _)| name == camera).map(|(_, lag)| *lag)
        });
        own.unwrap_or(self.lag).as_secs_f64()
    }
}

/// One finished file of a recording, as its writer left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    /// The file.
    pub file: PathBuf,
    /// The camera that filmed it, by the name its film carries; `None` is the show's own.
    pub camera: Option<String>,
    /// When its first picture was due: the film's time zero.
    pub t0: Instant,
    /// How long the film is, in seconds.
    pub seconds: f64,
    /// Time the film leaves out because the computer could not keep up: seconds after `t0`
    /// at which each gap starts, and how long it is. In order.
    pub gaps: Vec<(f64, f64)>,
}

/// A film to lay sound under.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    /// The silent film, which the film with sound replaces.
    pub file: PathBuf,
    /// What was heard in it.
    pub clips: Vec<Clip>,
    /// How long it is, in seconds.
    pub seconds: f64,
}

/// What sounded at which second of a film. `zero` is the cue clock's time at the film's first
/// picture, `lag` how many seconds the camera runs behind, `seconds` the film's length and
/// `gaps` the time it leaves out (see [`Take::gaps`]).
///
/// A song heard at clock time `c` belongs to the picture the camera delivered `lag` later, so
/// it sits at `c - zero + lag` seconds of real time into the recording; time the film left out
/// is cut from the sound as well, so everything after a gap stays in step.
pub fn clips(heard: &[Heard], zero: f64, lag: f64, seconds: f64, gaps: &[(f64, f64)]) -> Vec<Clip> {
    let left_out: f64 = gaps.iter().map(|(_, len)| len).sum();
    let length = seconds + left_out;
    let mut out = Vec::new();
    if ![zero, lag, length].iter().all(|v| v.is_finite()) {
        return out;
    }
    for stretch in heard {
        for (file, segment) in &stretch.songs {
            // The part of the song that sounded, on the music's timeline.
            let from = segment.start.max(stretch.from);
            let to = (segment.start + segment.end).min(stretch.until - stretch.origin);
            // The same, in seconds since the film's first picture, cut to the film.
            let start = stretch.origin + from - zero + lag;
            if !(start.is_finite() && to.is_finite()) {
                continue;
            }
            let (a, b) = (start.max(0.0), (start + (to - from)).min(length));
            if b - a < SHORTEST {
                continue;
            }
            let in_song = from - segment.start + (a - start);
            // What the film kept of it: the stretches between the gaps, moved up by the gaps
            // before them.
            let (mut kept_from, mut cut) = (0.0, 0.0);
            let ends = gaps
                .iter()
                .map(|(at, len)| (*at, *len))
                .chain([(f64::INFINITY, 0.0)]);
            for (gap, len) in ends {
                let (pa, pb) = (a.max(kept_from), b.min(gap));
                if pb - pa >= SHORTEST {
                    out.push(Clip {
                        file: file.clone(),
                        at: pa - cut,
                        from: in_song + (pa - a),
                        to: in_song + (pb - a),
                        fade_in: segment.fade_in,
                        fade_out: segment.fade_out,
                        end: segment.end,
                    });
                }
                kept_from = gap + len;
                cut += len;
            }
        }
    }
    out
}

/// The cue clock at the first picture of `take`, told from `music.clock` read at `now`.
#[must_use]
pub fn zero(take: &Take, music: &Music, now: Instant) -> f64 {
    let ago = now.saturating_duration_since(take.t0).as_secs_f64()
        - take.t0.saturating_duration_since(now).as_secs_f64();
    music.clock - ago
}

/// The beat map of every film of a recording that heard music: where the music's timeline sits
/// in it and the songs `work` lays under it (see [`super::beats`]). `now` is the moment
/// `music.clock` was read.
pub fn beat_maps(
    takes: &[Take],
    music: &Music,
    work: &[Work],
    now: Instant,
) -> Vec<(PathBuf, super::beats::BeatMap)> {
    takes
        .iter()
        .filter_map(|take| {
            let spans = super::beats::spans(
                &music.heard,
                zero(take, music, now),
                music.lag_of(take),
                take.seconds,
                &take.gaps,
            );
            if spans.is_empty() {
                return None;
            }
            let clips = work
                .iter()
                .find(|w| w.file == take.file)
                .map(|w| w.clips.clone())
                .unwrap_or_default();
            let map = super::beats::BeatMap {
                spans,
                clips,
                sound: false,
                seconds: take.seconds,
            };
            Some((take.file.clone(), map))
        })
        .collect()
}

/// The films of a recording that music was heard in, each with what was heard. `now` is the
/// moment `music.clock` was read.
pub fn plan(takes: &[Take], music: &Music, now: Instant) -> Vec<Work> {
    takes
        .iter()
        .filter_map(|take| {
            let clips = clips(
                &music.heard,
                zero(take, music, now),
                music.lag_of(take),
                take.seconds,
                &take.gaps,
            );
            (!clips.is_empty()).then(|| Work {
                file: take.file.clone(),
                clips,
                seconds: take.seconds,
            })
        })
        .collect()
}

/// Makes the file `temp` that a film with music is written into. One that lumap left there when
/// it stopped under it goes first (a beat cut is made under the same name again); any other file
/// is not written over, and not removed either.
fn make_temp(temp: &Path) -> Result<(), String> {
    if let Some(mark) = FileMark::take(temp).filter(FileMark::fits) {
        let _ = std::fs::remove_file(temp);
        mark.settle();
    }
    files::make_new(temp).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => "a file is in its way".to_string(),
        _ => plain(&e.to_string()),
    })
}

/// Lays the music under every film of `work`: each is written beside its film and takes its
/// place when it is complete. Stops at the first that fails; that film and the ones after it
/// stay silent.
pub fn lay(encoders: &dyn Encoders, work: &[Work], halt: &Halt) -> Sound {
    for film in work {
        let temp = files::sound_temp(&film.file);
        let ready = if halt.raised() {
            Err(HALTED.to_string())
        } else {
            make_temp(&temp)
        };
        if let Err(why) = ready {
            log::warn!("no sound for {}: {why}", film.file.display());
            return Sound::Failed(why);
        }
        let mark = FileMark::put(&temp);
        let made = encoders.sound(&film.file, &film.clips, film.seconds, &temp, halt);
        let placed = made.and_then(|()| {
            if std::fs::metadata(&temp).map_or(0, |m| m.len()) == 0 {
                return Err("ffmpeg wrote nothing".to_string());
            }
            std::fs::rename(&temp, &film.file).map_err(|e| plain(&e.to_string()))
        });
        if placed.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        if let Some(mark) = mark {
            mark.settle();
        }
        if let Err(why) = placed {
            log::warn!("no sound for {}: {why}", film.file.display());
            return Sound::Failed(why);
        }
        log::info!("the music is in {}", film.file.display());
    }
    Sound::Added
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::record::{FakeEncoders, FAKE_SOUND};
    use lumap_core::soundtrack::{Soundtrack, Track};

    /// Two songs, 10 s and 8 s, crossfading over 2 s: the second starts at 8 s.
    fn songs() -> Vec<(PathBuf, lumap_core::soundtrack::Segment)> {
        let track = |path: &str, seconds| Track {
            path: path.into(),
            title: String::new(),
            seconds,
        };
        let soundtrack = Soundtrack {
            crossfade: 2.0,
            length: None,
            tracks: vec![track("a.flac", 10.0), track("b.flac", 8.0)],
        };
        soundtrack
            .segments()
            .into_iter()
            .map(|s| (PathBuf::from(&soundtrack.tracks[s.track].path), s))
            .collect()
    }

    fn heard(origin: f64, from: f64, until: f64) -> Heard {
        Heard {
            origin,
            from,
            until,
            songs: songs(),
        }
    }

    /// (file, at, from, to), rounded to the millisecond.
    fn told(clips: &[Clip]) -> Vec<(String, i64, i64, i64)> {
        let ms = |v: f64| (v * 1000.0).round() as i64;
        clips
            .iter()
            .map(|c| (c.file.display().to_string(), ms(c.at), ms(c.from), ms(c.to)))
            .collect()
    }

    #[test]
    fn music_that_starts_after_the_film_sits_where_it_was_heard() {
        // The film starts at clock 100; GO at 103; the film is a minute long.
        let clips = clips(&[heard(103.0, 0.0, 500.0)], 100.0, 0.0, 60.0, &[]);
        assert_eq!(
            told(&clips),
            vec![
                ("a.flac".into(), 3000, 0, 10_000),
                ("b.flac".into(), 11_000, 0, 8000),
            ]
        );
        // The songs keep the fades the show played them with.
        assert_eq!(
            (clips[0].fade_in, clips[0].fade_out, clips[0].end),
            (0.0, 2.0, 10.0)
        );
        assert_eq!(
            (clips[1].fade_in, clips[1].fade_out, clips[1].end),
            (2.0, 0.0, 8.0)
        );
    }

    #[test]
    fn the_cameras_lag_moves_the_sound_as_late_as_the_pictures_are() {
        // The camera runs 0.8 s behind: the picture of the GO is 0.8 s later in the film.
        let clips = clips(&[heard(103.0, 0.0, 500.0)], 100.0, 0.8, 60.0, &[]);
        assert_eq!(
            told(&clips),
            vec![
                ("a.flac".into(), 3800, 0, 10_000),
                ("b.flac".into(), 11_800, 0, 8000),
            ]
        );
    }

    #[test]
    fn music_is_cut_to_the_film_at_both_ends() {
        // The music started 4 s before the film and the film is 9 s long: song one is joined
        // 4 s in, song two is heard for a second.
        let clips = clips(&[heard(96.0, 0.0, 500.0)], 100.0, 0.0, 9.0, &[]);
        assert_eq!(
            told(&clips),
            vec![
                ("a.flac".into(), 0, 4000, 10_000),
                ("b.flac".into(), 4000, 0, 5000),
            ]
        );
        // With a lag, the sound from before the film's first picture belongs to it.
        let lagged = super::clips(&[heard(96.0, 0.0, 500.0)], 100.0, 1.0, 9.0, &[]);
        assert_eq!(told(&lagged)[0], ("a.flac".into(), 0, 3000, 10_000));
        // Music that was over before the film, or started after it, is not in it.
        assert!(super::clips(&[heard(50.0, 0.0, 70.0)], 100.0, 0.0, 9.0, &[]).is_empty());
        assert!(super::clips(&[heard(200.0, 0.0, 500.0)], 100.0, 0.0, 9.0, &[]).is_empty());
    }

    #[test]
    fn music_stopped_and_started_again_is_silent_in_between() {
        // GO at 101, stopped at 104; started again from the top at 110, and at 112 a cue
        // moved the music to 9 s on its timeline (in the crossfade), until the film ends.
        let heard = [
            heard(101.0, 0.0, 104.0),
            heard(110.0, 0.0, 112.0),
            heard(103.0, 9.0, 500.0),
        ];
        let clips = clips(&heard, 100.0, 0.0, 15.0, &[]);
        assert_eq!(
            told(&clips),
            vec![
                ("a.flac".into(), 1000, 0, 3000),
                ("a.flac".into(), 10_000, 0, 2000),
                ("a.flac".into(), 12_000, 9000, 10_000),
                ("b.flac".into(), 12_000, 1000, 4000),
            ]
        );
    }

    #[test]
    fn time_the_film_left_out_is_left_out_of_the_sound() {
        // The computer stalled from 5 s to 8 s after the film began: the film has 12 s of
        // the 15 that passed. Music from 2 s on.
        let clips = clips(&[heard(102.0, 0.0, 500.0)], 100.0, 0.0, 12.0, &[(5.0, 3.0)]);
        assert_eq!(
            told(&clips),
            vec![
                // Song one up to the gap, then on from where it was after it.
                ("a.flac".into(), 2000, 0, 3000),
                ("a.flac".into(), 5000, 6000, 10_000),
                // Song two started (at 10 s of real time) after the gap: 3 s earlier in the
                // film, and cut where the film ends.
                ("b.flac".into(), 7000, 0, 5000),
            ]
        );
        // Sound that fell wholly into a gap is gone.
        let short = [heard(105.5, 0.0, 107.5)];
        assert!(super::clips(&short, 100.0, 0.0, 12.0, &[(5.0, 3.0)]).is_empty());
    }

    #[test]
    fn nothing_heard_and_numbers_that_are_none_make_no_clips() {
        assert!(clips(&[], 100.0, 0.0, 60.0, &[]).is_empty());
        let none = Heard {
            songs: Vec::new(),
            ..heard(100.0, 0.0, 500.0)
        };
        assert!(clips(&[none], 100.0, 0.0, 60.0, &[]).is_empty());
        let h = [heard(100.0, 0.0, 500.0)];
        assert!(clips(&h, f64::NAN, 0.0, 60.0, &[]).is_empty());
        assert!(clips(&h, 100.0, f64::INFINITY, 60.0, &[]).is_empty());
        assert!(clips(&h, 100.0, 0.0, 0.0, &[]).is_empty());
        let odd = [heard(f64::NAN, 0.0, 500.0)];
        assert!(clips(&odd, 100.0, 0.0, 60.0, &[]).is_empty());
    }

    #[test]
    fn every_film_of_a_recording_gets_the_music_heard_in_it() {
        let now = Instant::now() + Duration::from_secs(100);
        let take = |file: &str, ago: u64, seconds| Take {
            file: file.into(),
            camera: None,
            t0: now.checked_sub(Duration::from_secs(ago)).unwrap(),
            seconds,
            gaps: Vec::new(),
        };
        // The clock reads 500 now. The first film began 60 s ago and is 20 s long, the second
        // 30 s ago and 30 s long, a third began and ended before any music. GO was 45 s ago.
        let takes = [
            take("one.mp4", 60, 20.0),
            take("two.mp4", 30, 30.0),
            take("early.mp4", 90, 5.0),
        ];
        let music = Music {
            heard: vec![heard(455.0, 0.0, 500.0)],
            clock: 500.0,
            lag: Duration::from_millis(500),
            lags: vec![("Sofa".into(), Duration::from_millis(100))],
        };
        let work = plan(&takes, &music, now);
        assert_eq!(work.len(), 2);
        assert_eq!(
            (work[0].file.as_path(), work[0].seconds),
            (Path::new("one.mp4"), 20.0)
        );
        assert_eq!(
            told(&work[0].clips),
            vec![("a.flac".into(), 15_500, 0, 4500)]
        );
        // The second film began 15 s into the music: the end of the second song is in it.
        assert_eq!(work[1].file, Path::new("two.mp4"));
        assert_eq!(told(&work[1].clips), vec![("b.flac".into(), 0, 6500, 8000)]);
        // Another camera's film of the same take gets its own delay; one nobody measured runs
        // like the show's.
        let beside = |camera: &str| Take {
            camera: Some(camera.into()),
            ..take("one.mp4", 60, 20.0)
        };
        let work = plan(&[beside("Sofa"), beside("Loft")], &music, now);
        let starts: Vec<i64> = work.iter().map(|w| told(&w.clips)[0].1).collect();
        assert_eq!(starts, [15_100, 15_500]);
        // No music: no work.
        assert!(plan(&takes, &Music::default(), now).is_empty());
        // A film whose first picture is still to come (its clock started after a slow start).
        let ahead = [Take {
            t0: now + Duration::from_secs(2),
            ..take("ahead.mp4", 0, 10.0)
        }];
        let music = Music {
            heard: vec![heard(500.0, 0.0, 600.0)],
            clock: 500.0,
            ..Music::default()
        };
        assert_eq!(
            told(&plan(&ahead, &music, now)[0].clips)[0],
            ("a.flac".into(), 0, 2000, 10_000)
        );
    }

    #[test]
    fn the_film_with_sound_takes_the_silent_ones_place_only_when_it_is_complete() {
        let dir = tempfile::tempdir().unwrap();
        crate::recorder::mark::needs_made_times(dir.path());
        let fake = FakeEncoders::default();
        let film = |name: &str| {
            let file = dir.path().join(name);
            std::fs::write(&file, b"film").unwrap();
            Work {
                file,
                clips: clips(&[heard(100.0, 0.0, 500.0)], 100.0, 0.0, 9.0, &[]),
                seconds: 9.0,
            }
        };
        let work = [film("a - take 01.mp4"), film("a - take 02.mp4")];
        assert_eq!(lay(&fake, &work, &Halt::default()), Sound::Added);
        for w in &work {
            let bytes = std::fs::read(&w.file).unwrap();
            assert!(bytes.ends_with(FAKE_SOUND), "sound under the same name");
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        assert_eq!(
            fake.sounded()[0].out,
            dir.path().join("a - take 01.sound.tmp")
        );
        assert_eq!(fake.sounded()[1].clips, work[1].clips);
        // It fails: the silent film is as it was, nothing is left beside it, and the reason
        // is the plain one.
        let work = [film("b - take 01.mp4"), film("b - take 02.mp4")];
        fake.sound_fails(true);
        assert_eq!(
            lay(&fake, &work, &Halt::default()),
            Sound::Failed("the disk is full".into())
        );
        assert_eq!(std::fs::read(&work[0].file).unwrap(), b"film");
        assert_eq!(fake.sounded().len(), 3, "the second is not tried");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 4);
        fake.sound_fails(false);
        // Given up before it began.
        let halt = Halt::default();
        halt.raise();
        assert_eq!(lay(&fake, &work, &halt), Sound::Failed(HALTED.into()));
        assert_eq!(fake.sounded().len(), 3);
        // The silent film has gone meanwhile: said, and nothing left behind.
        let gone = [Work {
            file: dir.path().join("gone.mp4"),
            ..work[0].clone()
        }];
        assert!(matches!(
            lay(&fake, &gone, &Halt::default()),
            Sound::Failed(_)
        ));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 4);
        // Somebody's file has the name the film with sound is written under: it stays.
        let theirs = files::sound_temp(&work[0].file);
        std::fs::write(&theirs, b"theirs").unwrap();
        assert!(matches!(
            lay(&fake, &work, &Halt::default()),
            Sound::Failed(_)
        ));
        assert_eq!(std::fs::read(&theirs).unwrap(), b"theirs");
        assert_eq!(std::fs::read(&work[0].file).unwrap(), b"film");
        // One lumap left there itself when it stopped is no hindrance.
        drop(FileMark::put(&theirs).unwrap());
        assert_eq!(lay(&fake, &work, &Halt::default()), Sound::Added);
        assert!(std::fs::read(&work[0].file).unwrap().ends_with(FAKE_SOUND));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 4);
    }
}
