//! Finishing a take off the frame loop: the small files a beat cut reads (beat maps and syncs)
//! are kept by the thread that finishes the take, through a stand-in disk that notes which
//! thread wrote each one; never by the thread that polls, and never on a disk found hung.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::finish::Keep;
use super::sound_tests::{filmed_by, music};
use super::tests::{by_hand, eventually, plan, room, Cam, ROOMY};
use super::*;
use crate::record::FakeEncoders;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread::ThreadId;

/// A stand-in for the disk the small files go to: notes the thread and file of every write,
/// can be held (a write does not come back until it is let go, as on a disk that stalls) and
/// can fail, then writes the file.
#[derive(Clone, Default)]
struct Disk {
    writes: Arc<Mutex<Vec<(ThreadId, PathBuf)>>>,
    held: Arc<AtomicBool>,
    entered: Arc<AtomicBool>,
    fails: Arc<AtomicBool>,
}

impl Disk {
    fn keep(&self) -> Keep {
        let me = self.clone();
        Arc::new(move |path: &Path, bytes: &[u8]| {
            me.entered.store(true, Ordering::Release);
            // Held for ten seconds at most, so a test that goes wrong ends.
            let deadline = Instant::now() + Duration::from_secs(10);
            while me.held.load(Ordering::Acquire) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            me.writes
                .lock()
                .unwrap()
                .push((std::thread::current().id(), path.to_path_buf()));
            if me.fails.load(Ordering::Acquire) {
                return Err(std::io::Error::other("No space left on device"));
            }
            std::fs::write(path, bytes)
        })
    }

    fn writes(&self) -> Vec<(ThreadId, PathBuf)> {
        self.writes.lock().unwrap().clone()
    }
}

/// A recorder with music to lay, that keeps its small files through `disk`, has filmed into
/// `dir` and was told to stop.
fn filmed(dir: &Path, fake: &FakeEncoders, disk: &Disk, camera: &str) -> Recorder {
    let rec = Recorder::new(Arc::new(fake.clone())).with_keep(disk.keep());
    filmed_by(rec, dir, fake, camera)
}

/// Polls with the music until the recording says it is over.
fn finish(rec: &mut Recorder, at: impl Fn() -> Instant) -> Outcome {
    let music = music();
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll_with(at(), || music.clone());
        outcome.is_some()
    }));
    outcome.unwrap()
}

#[test]
fn a_take_that_ends_keeps_its_beat_map_on_another_thread_than_the_one_that_polls() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let disk = Disk::default();
    let mut rec = filmed(
        dir.path(),
        &fake,
        &disk,
        "camera for a take kept aside (record test)",
    );
    let outcome = finish(&mut rec, Instant::now);
    assert_eq!(outcome.sound, Sound::Added);
    let film = dir.path().join("Dream - take 01.mp4");
    let writes = disk.writes();
    assert_eq!(writes.len(), 1, "{writes:?}");
    assert_eq!(writes[0].1, beats::path_for(&film));
    let polling = std::thread::current().id();
    assert!(
        writes.iter().all(|(thread, _)| *thread != polling),
        "a small file was written on the polling thread: {writes:?}"
    );
    assert!(outcome.notes.is_empty(), "{:?}", outcome.notes);
}

#[test]
fn the_beat_map_is_on_disk_once_the_take_says_it_is_finished_and_not_before() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let disk = Disk::default();
    disk.held.store(true, Ordering::Release);
    let mut rec = filmed(
        dir.path(),
        &fake,
        &disk,
        "camera for a held disk (record test)",
    );
    let music = music();
    // The thread that finishes the take is stuck writing the beat map; every poll comes back
    // at once and says the take is not over yet.
    assert!(eventually(|| {
        assert!(rec.poll_with(Instant::now(), || music.clone()).is_none());
        disk.entered.load(Ordering::Acquire)
    }));
    let film = dir.path().join("Dream - take 01.mp4");
    for _ in 0..3 {
        assert!(rec.poll(Instant::now()).is_none(), "still finishing");
    }
    assert_eq!(rec.phase(), Phase::Finishing);
    assert!(!beats::path_for(&film).exists());
    // The disk answers: the take is over, and its beat map is there.
    disk.held.store(false, Ordering::Release);
    let outcome = finish(&mut rec, Instant::now);
    assert_eq!(outcome.files, vec![film.clone()]);
    let map = beats::BeatMap::read(&film).expect("the beat map is kept");
    assert!(map.sound && !map.spans.is_empty());
    assert_eq!(rec.phase(), Phase::Off);
}

#[test]
fn a_beat_map_that_cannot_be_kept_is_said_with_the_take() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let disk = Disk::default();
    disk.fails.store(true, Ordering::Release);
    let mut rec = filmed(
        dir.path(),
        &fake,
        &disk,
        "camera for a full disk aside (record test)",
    );
    let outcome = finish(&mut rec, Instant::now);
    assert_eq!(outcome.sound, Sound::Added, "the film itself has its music");
    assert_eq!(
        outcome.notes,
        vec![
            "lumap could not keep where the music is in Dream - take 01.mp4 (the disk is full), \
             so it cannot be cut to the beat."
                .to_string()
        ]
    );
    assert!(outcome
        .summary()
        .contains("so it cannot be cut to the beat."));
}

#[test]
fn a_take_whose_disk_hung_keeps_nothing_beside_its_film() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let disk = Disk::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let cam = Cam::new("camera for a hung disk with music (record test)");
    let mut rec = Recorder::new(Arc::new(fake.clone())).with_keep(disk.keep());
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    rec.feed(Some(Arc::clone(&cam.stream)));
    cam.show(room(90));
    assert!(eventually(|| fake.frames() >= 2));
    // The disk stops answering: the writer is stuck in a write and its encoder is ended by
    // force fifteen seconds after the stop.
    fake.stall(true);
    std::thread::sleep(Duration::from_millis(150));
    let now = Instant::now();
    assert!(rec.stop(Duration::ZERO, now));
    let outcome = finish(&mut rec, || now + HANG);
    assert_eq!(fake.kills(), 1);
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    assert!(outcome
        .problem
        .as_deref()
        .is_some_and(|why| why.contains("stopped answering")));
    assert_eq!(
        outcome.sound,
        Sound::Failed("its disk stopped answering".into())
    );
    assert!(disk.writes().is_empty(), "{:?}", disk.writes());
    assert!(fake.sounded().is_empty(), "nothing is laid on a hung disk");
    let kept: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        })
        .collect();
    assert!(kept.is_empty(), "{kept:?}");
    assert!(outcome.notes.iter().any(|n| n
        == "Its disk stopped answering, so lumap kept nothing beside the films for a beat cut."));
}
