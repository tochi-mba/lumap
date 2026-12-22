//! Songs listened to by themselves: one at a time, never twice for nothing, and one that
//! cannot be heard says why and stops nothing.

use super::*;
use crate::audio::{FakeEar, SongInfo};
use lumap_core::soundtrack::{Soundtrack, Track};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The fake ear, counting how often it listens and how many listen at once; a song called
/// `broken` trips it up.
#[derive(Default)]
struct Counting {
    times: AtomicUsize,
    at_once: AtomicUsize,
    most: AtomicUsize,
}

impl Ear for Counting {
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError> {
        FakeEar::default().probe(path)
    }

    fn hear_detail(&self, path: &Path) -> Result<HeardDetail, SourceError> {
        assert!(!path.to_string_lossy().contains("broken"), "a broken song");
        self.times.fetch_add(1, Ordering::SeqCst);
        let now = self.at_once.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        self.at_once.fetch_sub(1, Ordering::SeqCst);
        FakeEar::default().hear_detail(path)
    }
}

fn settle(maker: &mut ShowMaker) -> Vec<Report> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut out = maker.poll();
    while maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        out.extend(maker.poll());
    }
    assert!(!maker.busy(), "the listening never finished");
    out
}

#[test]
fn a_song_is_heard_by_itself_and_remembered() {
    let mut maker = ShowMaker::new(Arc::new(FakeEar::default()));
    let file = Path::new("music/a.flac");
    assert!(maker.hear("a.flac", file));
    assert!(maker.busy() && !maker.making(), "it holds nobody up");
    assert_eq!(maker.hearing(), Some(file));
    assert!(!maker.hear("b.flac", Path::new("b.flac")), "one at a time");
    let reports = settle(&mut maker);
    let [Report::Heard { file: of, beat }] = reports.as_slice() else {
        panic!("{reports:?}");
    };
    assert_eq!((of.as_path(), beat.path.as_str()), (file, "a.flac"));
    assert_eq!(beat.bpm, 120.0);
    assert_eq!((maker.hearing(), maker.heard_so_far()), (None, 1));
    // Known by another name in another show, it is the same song.
    assert_eq!(maker.known("x/a.flac", file).unwrap().path, "x/a.flac");
    assert_eq!(maker.known("b.flac", Path::new("b.flac")), None);
    maker.all_heard();
    assert_eq!(maker.heard_so_far(), 0);
}

#[test]
fn a_file_that_changed_is_not_known_any_more() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.flac");
    std::fs::write(&file, "one").unwrap();
    let mut maker = ShowMaker::new(Arc::new(FakeEar::default()));
    maker.hear("a.flac", &file);
    settle(&mut maker);
    assert!(maker.known("a.flac", &file).is_some());
    std::fs::write(&file, "another song").unwrap();
    assert_eq!(maker.known("a.flac", &file), None);
}

#[test]
fn a_song_that_cannot_be_heard_says_why_until_it_is_tried_again() {
    let mut maker = ShowMaker::new(Arc::new(Counting::default()));
    for (path, said) in [
        ("notes.txt", "could not decode"),
        ("https://radio.example/live.mp3", "did not play it"),
        ("broken.flac", "could not make sense"),
    ] {
        let file = Path::new(path);
        maker.hear(path, file);
        assert!(settle(&mut maker).is_empty());
        let why = maker.why_unheard(file).unwrap();
        assert!(why.contains(said), "{why}");
    }
    // The next song is listened to all the same.
    maker.hear("a.flac", Path::new("a.flac"));
    assert_eq!(settle(&mut maker).len(), 1);
    assert!(maker.why_unheard(Path::new("broken.flac")).is_some());
    maker.retry_unheard();
    assert!(maker.why_unheard(Path::new("broken.flac")).is_none());
}

#[test]
fn making_a_show_meanwhile_does_not_listen_to_the_same_song_twice() {
    let ear = Arc::new(Counting::default());
    let mut maker = ShowMaker::new(Arc::clone(&ear) as Arc<dyn Ear>);
    let music = Soundtrack {
        tracks: vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }],
        ..Soundtrack::default()
    };
    let file = crate::resolve("a.flac", Path::new("."));
    maker.hear("a.flac", &file);
    // It is under way before the show is asked for.
    let deadline = Instant::now() + Duration::from_secs(20);
    while ear.times.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    maker.listen_to_the_rest(&music, Path::new("."), 60.0, vec![None]);
    assert!(maker.making());
    assert_eq!(settle(&mut maker).len(), 2, "the song and the show");
    assert_eq!(ear.times.load(Ordering::SeqCst), 1);
    // Asked to listen afresh, it does, and never two at once.
    maker.listen(&music, Path::new("."), 60.0);
    maker.listen(&music, Path::new("."), 60.0);
    settle(&mut maker);
    assert_eq!(ear.times.load(Ordering::SeqCst), 3);
    assert_eq!(ear.most.load(Ordering::SeqCst), 1);
}
