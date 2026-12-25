//! The slow parts of a show's music, off the editor's thread: asking what a picked file is
//! (how long, what it is called) and listening to every song for its tempo, bars, loud
//! passages and parts. The editor starts a job and polls for its report; it never waits for a file.
//!
//! A song that was only just added is listened to by itself, one song at a time
//! ([`ShowMaker::hear`]); see `showmaker/hearing.rs`.

use crate::audio::listen::HeardDetail;
use crate::audio::{Ear, Ffmpeg};
use lumap_core::autoshow::{Score, Song};
use lumap_core::beatmap::SongBeat;
use lumap_core::song_parts::{placed, SongPart};
use lumap_core::soundtrack::{Soundtrack, Track};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

mod hearing;

use hearing::{Hearing, Turn};

/// A file picked as a song: where it is, and the path the project will keep for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    /// The file.
    pub file: PathBuf,
    /// The path the project stores (relative to the project when it can be).
    pub stored: String,
}

/// What a finished job reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    /// Picked files that are songs, and why the others are not.
    Songs {
        /// The songs, in the order picked.
        tracks: Vec<Track>,
        /// One line per file that is not a song.
        failed: Vec<String>,
    },
    /// A soundtrack, listened to.
    Score {
        /// What was heard, on the show's timeline.
        score: Score,
        /// How long the show was asked to be, in seconds.
        seconds: f64,
        /// One line per song that could not be heard (the show treats it as steady).
        failed: Vec<String>,
        /// What was heard in each song that could be, in its own seconds, for the project to
        /// keep: the show can then be made again without listening.
        beats: Vec<SongBeat>,
    },
    /// A song that was listened to by itself ([`ShowMaker::hear`]) and has a beat to keep. One
    /// that could not be heard is not reported: [`ShowMaker::why_unheard`] says why.
    Heard {
        /// The file that was listened to.
        file: PathBuf,
        /// What was heard in it.
        beat: Box<SongBeat>,
    },
}

enum Message {
    Doing(String),
    Done(u64, Report),
    Heard(PathBuf, Result<Box<SongBeat>, String>),
}

/// Runs the jobs and holds what they are doing for the interface.
pub struct ShowMaker {
    ear: Arc<dyn Ear>,
    tx: Sender<Message>,
    rx: Receiver<Message>,
    busy: usize,
    /// The newest listening job: an older one's score is out of date.
    listening: u64,
    /// The songs listened to by themselves.
    hearing: Hearing,
    /// Whose turn it is to listen, and what was heard last.
    turn: Turn,
    /// What is being worked on now, while something is.
    pub doing: Option<String>,
}

impl Default for ShowMaker {
    fn default() -> Self {
        Self::new(Arc::new(Ffmpeg))
    }
}

impl ShowMaker {
    /// A show maker that listens through `ear`.
    pub fn new(ear: Arc<dyn Ear>) -> Self {
        let (tx, rx) = channel();
        Self {
            ear,
            tx,
            rx,
            busy: 0,
            listening: 0,
            hearing: Hearing::default(),
            turn: Turn::default(),
            doing: None,
        }
    }

    /// True while anything runs, also a song that is listened to by itself: its report wants
    /// picking up.
    pub fn busy(&self) -> bool {
        self.making() || self.hearing.now().is_some()
    }

    /// True while songs are read or a show is made: another one has to wait. A song listened to
    /// by itself holds nobody up.
    pub fn making(&self) -> bool {
        self.busy > 0
    }

    fn run(&mut self, what: &str, job: impl FnOnce(&Sender<Message>, &dyn Ear) + Send + 'static) {
        let (tx, ear) = (self.tx.clone(), Arc::clone(&self.ear));
        let started = std::thread::Builder::new()
            .name("lumap-showmaker".into())
            .spawn(move || job(&tx, ear.as_ref()))
            .is_ok();
        if started {
            self.busy += 1;
            self.doing = Some(what.to_string());
        }
    }

    /// Asks what the picked files are. Reports [`Report::Songs`].
    pub fn read(&mut self, picked: Vec<Picked>) {
        self.run("Reading the songs", move |tx, ear| {
            let (mut tracks, mut failed) = (Vec::new(), Vec::new());
            for p in picked {
                let _ = tx.send(Message::Doing(format!("Reading {}", name(&p.file))));
                match ear.probe(&p.file) {
                    Ok(info) => tracks.push(Track {
                        path: p.stored,
                        title: info.label(),
                        seconds: info.seconds,
                    }),
                    Err(e) => failed.push(e.to_string()),
                }
            }
            let _ = tx.send(Message::Done(0, Report::Songs { tracks, failed }));
        });
    }

    /// Listens to every song of `soundtrack` (files resolved against `base`) for a show
    /// `seconds` long. Reports [`Report::Score`]; a newer call makes an older one's report
    /// vanish.
    pub fn listen(&mut self, soundtrack: &Soundtrack, base: &Path, seconds: f64) {
        self.listen_with(soundtrack, base, seconds, Vec::new(), true);
    }

    /// As [`ShowMaker::listen`], but only to the songs `kept` has nothing of (by track), and a
    /// song that is being listened to by itself right now is not listened to twice.
    pub fn listen_to_the_rest(
        &mut self,
        soundtrack: &Soundtrack,
        base: &Path,
        seconds: f64,
        kept: Vec<Option<HeardDetail>>,
    ) {
        self.listen_with(soundtrack, base, seconds, kept, false);
    }

    /// Listens to song `track` of `soundtrack` again, taking the others as `kept` has them
    /// (what was heard in each before, by track; a song with nothing kept is listened to as
    /// well). Reports [`Report::Score`] for the whole music, with the beats of the songs it
    /// listened to; a newer call makes an older one's report vanish.
    pub fn listen_one(
        &mut self,
        soundtrack: &Soundtrack,
        base: &Path,
        seconds: f64,
        track: usize,
        mut kept: Vec<Option<HeardDetail>>,
    ) {
        if let Some(slot) = kept.get_mut(track) {
            *slot = None;
        }
        self.listen_with(soundtrack, base, seconds, kept, true);
    }

    fn listen_with(
        &mut self,
        soundtrack: &Soundtrack,
        base: &Path,
        seconds: f64,
        kept: Vec<Option<HeardDetail>>,
        afresh: bool,
    ) {
        self.listening += 1;
        let job = self.listening;
        let mut whole = soundtrack.clone();
        whole.length = None;
        let base = base.to_path_buf();
        let turn = self.turn.clone();
        self.run("Listening to the music", move |tx, ear| {
            let count = whole.tracks.len();
            let (mut heard, mut failed, mut fresh) = (Vec::new(), Vec::new(), Vec::new());
            for (i, track) in whole.tracks.iter().enumerate() {
                if let Some(Some(h)) = kept.get(i) {
                    heard.push(Some(h.clone()));
                    fresh.push(false);
                    continue;
                }
                fresh.push(true);
                let _ = tx.send(Message::Doing(format!(
                    "Listening to {} ({} of {count})",
                    track.label(),
                    i + 1
                )));
                if let Err(why) = crate::local_path::check_song(&track.path) {
                    failed.push(why);
                    heard.push(None);
                    continue;
                }
                match turn.hear(ear, &crate::resolve(&track.path, &base), afresh) {
                    Ok(h) => heard.push(Some(h)),
                    Err(e) => {
                        failed.push(e.to_string());
                        heard.push(None);
                    }
                }
            }
            let beats = whole
                .tracks
                .iter()
                .zip(&heard)
                .zip(&fresh)
                .filter_map(|((track, h), fresh)| {
                    let h = h.as_ref().filter(|_| *fresh)?;
                    Some(song_beat(&track.path, h))
                })
                .collect();
            let report = Report::Score {
                score: score(&whole, &heard),
                seconds,
                failed,
                beats,
            };
            let _ = tx.send(Message::Done(job, report));
        });
    }

    /// The reports of the jobs that have finished since the last call.
    pub fn poll(&mut self) -> Vec<Report> {
        let mut out = Vec::new();
        while let Ok(message) = self.rx.try_recv() {
            match message {
                Message::Doing(what) => self.doing = Some(what),
                Message::Done(job, report) => {
                    self.busy = self.busy.saturating_sub(1);
                    let stale = matches!(report, Report::Score { .. }) && job != self.listening;
                    if !stale {
                        out.push(report);
                    }
                }
                Message::Heard(file, heard) => out.extend(self.hearing.done(file, heard)),
            }
        }
        if self.busy == 0 {
            self.doing = None;
        }
        out
    }
}

fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// What was heard in the song stored as `path`, for the project to keep: its tempo, bars and
/// loudness, its beats to the millisecond, its metre and how sure listening was (to a
/// hundredth), and its parts. A song with no clear beat keeps no beats and no metre.
pub fn song_beat(path: &str, heard: &HeardDetail) -> SongBeat {
    let h = &heard.heard;
    let clear = h.bpm.is_finite() && h.bpm > 0.0;
    let ms = |v: &f64| (v * 1000.0).round() / 1000.0;
    let hundredth = |v: f64| (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    SongBeat {
        path: path.to_string(),
        bpm: h.bpm,
        bars: h.bars.clone(),
        energy: h.energy.clone(),
        beats: if clear {
            h.beats.iter().map(ms).collect()
        } else {
            Vec::new()
        },
        per_bar: if clear { heard.per_bar } else { 0 },
        sure: heard.sure.is_finite().then(|| hundredth(heard.sure)),
        loudness: heard.loudness.map(|l| (l * 10.0).round() / 10.0),
        parts: heard
            .parts
            .iter()
            .map(|p| SongPart {
                from: ms(&p.from),
                to: ms(&p.to),
                sure: hundredth(p.sure),
                ..*p
            })
            .collect(),
        moved_cuts: Vec::new(),
    }
}

/// The score of a soundtrack from what was heard in each of its songs (`None` for one that
/// could not be heard): every song's bars moved to where it plays on the show's timeline, and
/// ending where the next song comes in.
pub fn score(soundtrack: &Soundtrack, heard: &[Option<HeardDetail>]) -> Score {
    let segments = soundtrack.segments();
    let songs = segments
        .iter()
        .enumerate()
        .map(|(i, segment)| {
            let own_end = segment.start + segment.end;
            let end = segments
                .get(i + 1)
                .map_or(own_end, |next| next.start.min(own_end));
            let mut song = Song {
                start: segment.start,
                end,
                ..Song::default()
            };
            if let Some(Some(d)) = heard.get(segment.track) {
                let h = &d.heard;
                song.bpm = h.bpm;
                song.per_bar = d.per_bar;
                song.loudness = d.loudness;
                song.parts = placed(&d.parts, segment.start, end);
                for (bar, energy) in h.bars.iter().zip(&h.energy) {
                    let at = segment.start + bar;
                    if at < end {
                        song.bars.push(at);
                        song.energy.push(*energy);
                    }
                }
            }
            song
        })
        .collect();
    Score { songs }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::audio::listen::Heard;
    use crate::audio::FakeEar;
    use lumap_core::song_parts::PartKind;
    use std::time::{Duration, Instant};

    fn track(path: &str, seconds: f64) -> Track {
        Track {
            path: path.into(),
            title: String::new(),
            seconds,
        }
    }

    /// Polls until the jobs running have reported.
    fn settle(maker: &mut ShowMaker) -> Vec<Report> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut out = maker.poll();
        while maker.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
            out.extend(maker.poll());
        }
        assert!(!maker.busy(), "the show maker never finished");
        out
    }

    #[test]
    fn bars_move_to_the_timeline_and_stop_where_the_next_song_comes_in() {
        let soundtrack = Soundtrack {
            crossfade: 4.0,
            length: None,
            tracks: vec![
                track("a.flac", 20.0),
                track("b.flac", 10.0),
                track("c.flac", 10.0),
            ],
        };
        let heard = |bpm: f64, seconds: f64| {
            let bar = 240.0 / bpm;
            let bars: Vec<f64> = (0..(seconds / bar) as usize)
                .map(|i| i as f64 * bar)
                .collect();
            Some(HeardDetail {
                heard: Heard {
                    bpm,
                    beats: Vec::new(),
                    energy: vec![0.5; bars.len()],
                    bars,
                },
                per_bar: 4,
                sure: 0.8,
                ..HeardDetail::default()
            })
        };
        let s = score(&soundtrack, &[heard(120.0, 20.0), None, heard(240.0, 10.0)]);
        assert_eq!(s.songs.len(), 3);
        assert_eq!((s.songs[0].start, s.songs[0].end), (0.0, 16.0));
        assert_eq!(
            s.songs[0].bars,
            vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0]
        );
        assert_eq!(s.songs[0].energy.len(), 8);
        assert_eq!(s.songs[0].bpm, 120.0);
        assert_eq!(s.songs[0].per_bar, 4, "the metre heard goes to the score");
        assert_eq!((s.songs[1].start, s.songs[1].end), (16.0, 22.0));
        assert!(
            s.songs[1].bars.is_empty(),
            "a song nobody heard has no bars"
        );
        assert_eq!(s.songs[1].bpm, 0.0);
        assert_eq!((s.songs[2].start, s.songs[2].end), (22.0, 32.0));
        assert_eq!(s.songs[2].bars.first(), Some(&22.0));
        assert_eq!(s.songs[2].bars.len(), 10);
        assert_eq!(s.seconds(), 32.0);
        assert!(score(&Soundtrack::default(), &[]).songs.is_empty());
    }

    #[test]
    fn what_is_kept_of_a_song_rounds_its_beats_and_drops_them_without_a_clear_beat() {
        let detail = HeardDetail {
            heard: Heard {
                bpm: 100.0,
                beats: vec![0.123_456, 0.723_49],
                bars: vec![0.123_456],
                energy: vec![0.7],
            },
            per_bar: 3,
            sure: 0.456,
            ..HeardDetail::default()
        };
        let kept = song_beat("w.flac", &detail);
        assert_eq!((kept.path.as_str(), kept.bpm), ("w.flac", 100.0));
        assert_eq!(kept.beats, vec![0.123, 0.723], "to the millisecond");
        assert_eq!(kept.bars, vec![0.123_456]);
        assert_eq!(kept.energy, vec![0.7]);
        assert_eq!((kept.per_bar, kept.sure), (3, Some(0.46)));
        // No clear beat: its bars are loudness windows, with no beats and no metre to keep.
        let swell = HeardDetail {
            heard: Heard {
                bpm: 0.0,
                beats: vec![1.0],
                bars: vec![0.0, 2.5],
                energy: vec![0.2, 0.4],
            },
            per_bar: 4,
            sure: f64::NAN,
            ..HeardDetail::default()
        };
        let none = song_beat("a.flac", &swell);
        assert!(none.beats.is_empty() && none.per_bar == 0 && none.sure.is_none());
        assert_eq!(none.bars, vec![0.0, 2.5]);
        let over = HeardDetail {
            sure: 1.7,
            ..detail
        };
        assert_eq!(song_beat("w.flac", &over).sure, Some(1.0));
    }

    #[test]
    fn picked_files_are_read_in_the_background() {
        let mut maker = ShowMaker::new(Arc::new(FakeEar::default()));
        assert!(!maker.busy());
        assert!(maker.poll().is_empty());
        let pick = |file: &str| Picked {
            file: PathBuf::from(file),
            stored: file.replace("music/", ""),
        };
        maker.read(vec![
            pick("music/one.flac"),
            pick("music/notes.txt"),
            pick("music/two.mp3"),
        ]);
        assert!(maker.busy());
        assert!(maker.doing.is_some());
        let reports = settle(&mut maker);
        assert_eq!(maker.doing, None);
        let [Report::Songs { tracks, failed }] = reports.as_slice() else {
            panic!("{reports:?}");
        };
        assert_eq!(
            tracks.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(),
            vec!["one.flac", "two.mp3"]
        );
        assert_eq!(tracks[0].seconds, 60.0);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].contains("notes.txt"), "{failed:?}");
    }

    #[test]
    fn listening_reports_a_score_and_only_the_newest_one() {
        let mut maker = ShowMaker::new(Arc::new(FakeEar::default()));
        let soundtrack = Soundtrack {
            crossfade: 0.0,
            length: Some(30.0),
            tracks: vec![track("a.flac", 60.0), track("notes.txt", 60.0)],
        };
        maker.listen(&soundtrack, Path::new("."), 90.0);
        maker.listen(&soundtrack, Path::new("."), 100.0);
        let reports = settle(&mut maker);
        let [Report::Score {
            score,
            seconds,
            failed,
            beats,
        }] = reports.as_slice()
        else {
            panic!("{reports:?}");
        };
        assert_eq!(*seconds, 100.0, "the older job's score is dropped");
        assert_eq!(
            score.songs.len(),
            2,
            "the whole music, whatever its length was cut to"
        );
        assert_eq!(score.songs[0].bars.len(), 30);
        assert!(score.songs[1].bars.is_empty());
        assert_eq!(failed.len(), 1);
        // What was heard in the song that could be is reported for the project to keep, in
        // the song's own seconds: the same bars the score has, for a song that starts at 0.
        assert_eq!(beats.len(), 1);
        assert_eq!(beats[0].path, "a.flac");
        assert_eq!(beats[0].bars.len(), 30);
        assert_eq!(beats[0].bars[..], score.songs[0].bars[..]);
        assert_eq!(beats[0].bpm, score.songs[0].bpm);
        // Its beats, its metre and how sure listening was are kept as well.
        assert_eq!(beats[0].beats.len(), 120);
        assert_eq!(beats[0].beats[1], 0.5);
        assert_eq!((beats[0].per_bar, beats[0].sure), (4, Some(1.0)));
        assert_eq!(score.songs[0].per_bar, 4);
        assert_eq!(name(Path::new("/music/a.flac")), "a.flac");
        assert_eq!(name(Path::new("/")), "/");
        assert!(!ShowMaker::default().busy());
    }

    #[test]
    fn listening_to_one_song_keeps_what_was_heard_in_the_others() {
        let mut maker = ShowMaker::new(Arc::new(FakeEar::default()));
        let soundtrack = Soundtrack {
            crossfade: 0.0,
            length: None,
            tracks: vec![track("a.flac", 60.0), track("b.flac", 60.0)],
        };
        let kept_a = HeardDetail {
            heard: Heard {
                bpm: 60.0,
                beats: Vec::new(),
                bars: vec![0.0, 4.0],
                energy: vec![0.2, 0.9],
            },
            per_bar: 0,
            sure: 0.0,
            ..HeardDetail::default()
        };
        let kept_b = HeardDetail {
            heard: Heard {
                bpm: 90.0,
                beats: Vec::new(),
                bars: vec![1.0],
                energy: vec![0.5],
            },
            ..HeardDetail::default()
        };
        maker.listen_one(
            &soundtrack,
            Path::new("."),
            120.0,
            1,
            vec![Some(kept_a.clone()), Some(kept_b)],
        );
        let reports = settle(&mut maker);
        let [Report::Score { score, beats, .. }] = reports.as_slice() else {
            panic!("{reports:?}");
        };
        // The first song is what was kept; only the second was listened to and reported.
        assert_eq!(score.songs[0].bars, kept_a.heard.bars);
        assert_eq!(score.songs[0].bpm, 60.0);
        assert_eq!(beats.len(), 1);
        assert_eq!(beats[0].path, "b.flac");
        assert_ne!(beats[0].bars, vec![1.0], "the song was heard afresh");
        // Nothing kept for a song: it is listened to as well.
        maker.listen_one(&soundtrack, Path::new("."), 120.0, 0, vec![]);
        let reports = settle(&mut maker);
        let [Report::Score { beats, .. }] = reports.as_slice() else {
            panic!("{reports:?}");
        };
        assert_eq!(beats.len(), 2);
    }

    #[test]
    fn the_parts_heard_are_kept_to_the_millisecond_and_go_to_the_timeline() {
        let part = |from: f64, to: f64, group: u16, kind: PartKind| SongPart {
            from,
            to,
            group,
            kind,
            sure: 0.456,
        };
        let heard = HeardDetail {
            heard: Heard {
                bpm: 120.0,
                beats: Vec::new(),
                bars: vec![0.0, 2.0, 4.0, 6.0],
                energy: vec![0.2, 0.2, 1.0, 1.0],
            },
            sure: 0.9,
            loudness: Some(-9.876),
            parts: vec![
                part(0.0, 4.000_4, 0, PartKind::Start),
                part(4.000_4, 8.0, 1, PartKind::Big),
            ],
            ..HeardDetail::default()
        };
        let kept = song_beat("a.flac", &heard);
        assert_eq!(kept.loudness, Some(-9.9));
        assert_eq!((kept.parts[0].to, kept.parts[1].from), (4.0, 4.0));
        assert_eq!(
            (kept.parts[1].group, kept.parts[1].kind),
            (1, PartKind::Big)
        );
        assert_eq!(kept.parts[1].sure, 0.46);
        let soundtrack = Soundtrack {
            crossfade: 2.0,
            length: None,
            tracks: vec![track("a.flac", 8.0), track("a.flac", 8.0)],
        };
        let s = score(&soundtrack, &[Some(heard.clone()), Some(heard)]);
        assert_eq!(s.songs[0].parts[1].to, 6.0, "until the next song comes in");
        assert_eq!(s.songs[1].parts[0].from, 6.0);
        assert_eq!(s.songs[1].loudness, Some(-9.876));
    }
}
