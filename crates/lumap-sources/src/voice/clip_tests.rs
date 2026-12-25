//! A line's WAV is read and started on a thread of its own: the player never waits for either.

#![allow(clippy::unwrap_used)]

use super::super::{ClipReader, FakeSpeaker, FakeSpeakerLog, VoicePlayer};
use crate::audio::player::{AudioOut, FakeOut, Play, Voice};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Asks `look` until it is true (the clip's thread answers in its own time).
fn until(what: &str, mut look: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !look() {
        assert!(Instant::now() < deadline, "{what} never happened");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Waits for the test to let one more go (and gives up after a while, so a broken test fails
/// instead of hanging).
fn gate() -> (Sender<()>, Arc<Mutex<Receiver<()>>>) {
    let (release, wait) = channel::<()>();
    (release, Arc::new(Mutex::new(wait)))
}

fn pass(wait: &Mutex<Receiver<()>>) {
    let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(30));
}

/// A disk that cannot hand a file over until the test lets it.
fn held_reader(wait: Arc<Mutex<Receiver<()>>>) -> ClipReader {
    Arc::new(move |path: &Path| {
        pass(&wait);
        std::fs::read(path)
    })
}

/// A player that cannot start a sound until the test lets it (as `ffplay` slow to start).
struct HeldOut {
    out: FakeOut,
    wait: Arc<Mutex<Receiver<()>>>,
    /// Starts asked for so far, counted as each one begins to wait: a line let go before its
    /// read is done is never started at all, so a test of a start that lands late waits for
    /// this first.
    asked: Arc<AtomicUsize>,
}

impl HeldOut {
    /// One held at its gate, with what tells the test a start is waiting there.
    fn new(out: FakeOut, wait: Arc<Mutex<Receiver<()>>>) -> (Self, Arc<AtomicUsize>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let held = Self {
            out,
            wait,
            asked: Arc::clone(&asked),
        };
        (held, asked)
    }
}

impl AudioOut for HeldOut {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        self.asked.fetch_add(1, Ordering::AcqRel);
        pass(&self.wait);
        self.out.start(path, play)
    }

    fn available(&self) -> bool {
        true
    }
}

fn aside_player(dir: &Path, out: Arc<dyn AudioOut>) -> VoicePlayer {
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.to_path_buf(), log)),
        out,
        dir.to_path_buf(),
    )
    .starting_aside()
}

#[test]
fn a_line_sounds_once_read_and_the_tick_never_waits_for_the_read() {
    let dir = tempfile::tempdir().unwrap();
    let (release, wait) = gate();
    let out = FakeOut::new(0.0);
    let mut player =
        aside_player(dir.path(), Arc::new(out.clone())).with_clip_reader(held_reader(wait));
    player.say("Hello from the wall.");
    // The read is held, so this returns before the WAV has been read.
    let tick = player.tick();
    assert!(tick.speaking, "a line being read is being said");
    assert_eq!(
        tick.mouth_open, None,
        "the mouth stays shut until the clip is read"
    );
    assert_eq!(tick.duration_secs, None);
    assert!(
        player.ducking(),
        "songs duck from the moment the line is on its way"
    );
    assert!(out.started().is_empty(), "nothing sounds before the read");
    release.send(()).unwrap();
    let mut tick = player.tick();
    until("the line sounding", || {
        tick = player.tick();
        tick.mouth_open.is_some()
    });
    assert_eq!(out.started().len(), 1);
    assert!(tick.duration_secs.is_some_and(|d| (d - 0.5).abs() < 0.01));
    assert_eq!(player.status_warning(), None);
}

#[test]
fn lines_play_in_order_while_their_reads_are_held() {
    let dir = tempfile::tempdir().unwrap();
    let (release, wait) = gate();
    let out = FakeOut::new(0.0);
    let mut player =
        aside_player(dir.path(), Arc::new(out.clone())).with_clip_reader(held_reader(wait));
    player.say("First.");
    let _ = player.tick();
    player.say("Second.");
    let _ = player.tick();
    assert!(out.started().is_empty());
    release.send(()).unwrap();
    until("the first line sounding", || {
        let _ = player.tick();
        !out.started().is_empty()
    });
    assert_eq!(out.started().len(), 1, "the second waits for the first");
    // The first plays out (0.5 s); the second is read and started after it, never before.
    out.set_now(0.6);
    release.send(()).unwrap();
    until("the second line sounding", || {
        let _ = player.tick();
        out.started().len() == 2
    });
    let started = out.started();
    assert!(started[0].path.ends_with("fake-voice-1.wav"), "{started:?}");
    assert!(started[1].path.ends_with("fake-voice-2.wav"), "{started:?}");
    until("the first line's sound being let go", || out.stopped() == 1);
}

#[test]
fn a_line_stopped_while_its_read_or_start_is_held_plays_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (release, wait) = gate();
    let out = FakeOut::new(0.0);
    let mut player =
        aside_player(dir.path(), Arc::new(out.clone())).with_clip_reader(held_reader(wait));
    player.say("Never heard.");
    let _ = player.tick();
    let wav = dir.path().join("fake-voice-1.wav");
    assert!(wav.exists());
    // Stop returns at once although the read is held.
    player.stop();
    assert!(!player.is_speaking());
    release.send(()).unwrap();
    until("the stopped line's WAV being deleted", || !wav.exists());
    assert!(
        out.started().is_empty(),
        "a line stopped while being read is never started"
    );
    assert!(!player.tick().speaking);

    // The same with the start held: it lands after the stop and is stopped there and then.
    let (release, wait) = gate();
    let fake = FakeOut::new(0.0);
    let (held, asked) = HeldOut::new(fake.clone(), wait);
    let mut player = aside_player(dir.path(), Arc::new(held));
    player.say("Never heard either.");
    // The read is not held: wait until the clip's thread is inside the held start, or the
    // stop would come before it and nothing would ever be started (also right, but not this).
    until("the start being held", || {
        let _ = player.tick();
        asked.load(Ordering::Acquire) == 1
    });
    player.stop();
    assert!(!player.is_speaking());
    release.send(()).unwrap();
    until("the late sound being stopped", || fake.stopped() == 1);
    assert_eq!(fake.started().len(), 1, "the one late start, and no other");
    assert_eq!(player.tick().mouth_open, None, "it never reached the mouth");
}

#[test]
fn dropping_the_player_never_waits_for_a_held_start() {
    let dir = tempfile::tempdir().unwrap();
    let (release, wait) = gate();
    let fake = FakeOut::new(0.0);
    let (held, asked) = HeldOut::new(fake.clone(), wait);
    let mut player = aside_player(dir.path(), Arc::new(held));
    player.say("Goodbye.");
    // The start is held: neither the tick nor dropping the player waits for it.
    until("the start being held", || {
        let _ = player.tick();
        asked.load(Ordering::Acquire) == 1
    });
    drop(player);
    release.send(()).unwrap();
    until("the sound that landed after the drop being stopped", || {
        fake.stopped() == 1
    });
    let wav = dir.path().join("fake-voice-1.wav");
    until("its WAV being deleted", || !wav.exists());
}
