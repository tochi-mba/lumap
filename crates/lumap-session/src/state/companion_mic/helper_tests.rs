//! The ear helper with stand-ins that hang where a real one can (as the speech helper's tests
//! do): nothing the frame loop calls waits for it, and Blackout answers all the while.
#![allow(clippy::unwrap_used)]

use super::super::CompanionMicHub;
use super::*;
use crate::state::Editor;
use lumap_core::companion::PrivacyTier;
use lumap_core::project::demo_project;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Long enough for a thread that is not held to have answered.
const PATIENCE: Duration = Duration::from_secs(20);
/// How long a hung stand-in hangs. A call that waits for it takes this long and fails the test,
/// where one that hung for ever would hang the test.
const HANG: Duration = Duration::from_secs(30);
/// No call of the frame loop may take this long, on a slow and busy machine either.
const AT_ONCE: Duration = Duration::from_secs(5);

/// Runs `call`, failing when it waited for the helper.
fn at_once<T>(what: &str, call: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let out = call();
    let took = began.elapsed();
    assert!(took < AT_ONCE, "{what} waited {took:?} for the helper");
    out
}

/// A helper that is handed one line and never takes it, until it is ended (if it can be).
struct Stuck {
    handed: Sender<String>,
    end: Sender<()>,
    ended: Receiver<()>,
    endable: bool,
}

impl EarHelper for Stuck {
    fn tell(&mut self, line: &str) -> Result<(), String> {
        let _ = self.handed.send(line.into());
        let _ = self.ended.recv_timeout(HANG);
        Err("ear helper closed".into())
    }

    fn gone(&mut self) -> bool {
        false
    }

    fn ender(&self) -> Option<Ender> {
        let (end, endable) = (self.end.clone(), self.endable);
        Some(Arc::new(move || {
            if endable {
                let _ = end.send(());
            }
        }))
    }
}

/// A starter of [`Stuck`] helpers, the lines they are handed, and how many were started.
fn stuck(endable: bool) -> (EarStarter, Receiver<String>, Arc<AtomicUsize>) {
    let (handed, lines) = channel();
    let starts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&starts);
    let start: EarStarter = Arc::new(move |_tx: &Sender<EarEvent>| {
        counted.fetch_add(1, Ordering::SeqCst);
        let (end, ended) = channel();
        Ok(Box::new(Stuck {
            handed: handed.clone(),
            end,
            ended,
            endable,
        }) as Box<dyn EarHelper>)
    });
    (start, lines, starts)
}

/// An editor whose companion may listen while Talk is held, and the microphone behind `bridge`.
fn listening(bridge: SystemMicStt) -> (Editor, CompanionMicHub) {
    let mut ed = Editor::new(demo_project(), None);
    ed.project.companion.enabled = true;
    ed.project.companion.speak_audio = false;
    PrivacyTier::AskFirst.apply(&mut ed.project.companion);
    let mut hub = CompanionMicHub::default();
    hub.set_bridge(Box::new(bridge));
    (ed, hub)
}

/// One frame's look at the microphone, which must not wait.
fn frame(ed: &mut Editor, hub: &mut CompanionMicHub) {
    at_once("a frame", || ed.poll_companion_mic(hub));
}

/// Draws frames until `done`.
fn frames_until(
    ed: &mut Editor,
    hub: &mut CompanionMicHub,
    what: &str,
    mut done: impl FnMut(&Editor) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    while !done(ed) {
        assert!(Instant::now() < deadline, "never saw {what}");
        frame(ed, hub);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Blackout goes on and off again, at once.
fn blackout_answers(ed: &mut Editor) {
    for want in [true, false] {
        assert!(at_once("Blackout", || ed.toggle_blackout(1.0)));
        assert_eq!(ed.project.blackout, want);
    }
}

#[test]
fn a_helper_that_never_reads_holds_no_frame_and_blackout_still_answers() {
    let (start, lines, starts) = stuck(true);
    let bridge = SystemMicStt::with_helper(start).with_patience(Duration::from_secs(3));
    let (mut ed, mut hub) = listening(bridge);
    frame(&mut ed, &mut hub);
    // The helper has its first line and does not take it: from here on it is stuck.
    lines.recv_timeout(PATIENCE).unwrap();
    for i in 0..60 {
        // Each press and release is one more line, far more than may wait.
        hub.set_push_to_talk(i % 2 == 0);
        frame(&mut ed, &mut hub);
    }
    blackout_answers(&mut ed);
    // It is given up on, which is said once and in plain words, and left alone.
    frames_until(&mut ed, &mut hub, "the plain line", |ed| {
        ed.status == STOPPED
    });
    assert_eq!(ed.ears_snapshot().error.as_deref(), Some(STOPPED));
    ed.status = "something else".into();
    for _ in 0..20 {
        frame(&mut ed, &mut hub);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ed.status, "something else", "said once");
    assert!(!ed.ears_snapshot().helper_running);
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    blackout_answers(&mut ed);

    // What the line says to do works: Mute on and off again starts a fresh helper.
    ed.project.companion.mic.muted = true;
    frame(&mut ed, &mut hub);
    assert_eq!(ed.ears_snapshot().error, None);
    ed.project.companion.mic.muted = false;
    frames_until(&mut ed, &mut hub, "a fresh helper", |_| {
        starts.load(Ordering::SeqCst) == 2
    });
    // Closing lumap with a stuck helper does not wait either.
    lines.recv_timeout(PATIENCE).unwrap();
    at_once("closing", || drop(hub));
}

#[test]
fn a_helper_that_never_starts_holds_no_frame_and_blackout_still_answers() {
    let (asked, starting) = channel();
    let start: EarStarter = Arc::new(move |_tx: &Sender<EarEvent>| {
        let _ = asked.send(());
        std::thread::sleep(HANG);
        Err("ear helper closed".into())
    });
    let bridge = SystemMicStt::with_helper(start).with_patience(Duration::from_secs(2));
    let (mut ed, mut hub) = listening(bridge);
    frame(&mut ed, &mut hub);
    starting.recv_timeout(PATIENCE).unwrap();
    frame(&mut ed, &mut hub);
    blackout_answers(&mut ed);
    frames_until(&mut ed, &mut hub, "the plain line", |ed| {
        ed.status == STOPPED
    });
    at_once("closing", || drop(hub));
}

#[test]
fn a_helper_that_cannot_be_ended_holds_no_frame_and_is_said() {
    let (start, lines, starts) = stuck(false);
    let bridge = SystemMicStt::with_helper(start).with_patience(Duration::from_secs(2));
    let (mut ed, mut hub) = listening(bridge);
    frame(&mut ed, &mut hub);
    lines.recv_timeout(PATIENCE).unwrap();
    // Muted: the helper is ended, which does nothing, and no frame waits for it to be gone.
    ed.project.companion.mic.muted = true;
    frame(&mut ed, &mut hub);
    assert!(!ed.ears_snapshot().helper_running);
    blackout_answers(&mut ed);
    // Listening again at once does not put a second helper on the microphone.
    ed.project.companion.mic.muted = false;
    frame(&mut ed, &mut hub);
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    ed.project.companion.mic.muted = true;
    frames_until(&mut ed, &mut hub, "that it did not close", |ed| {
        ed.status == NOT_CLOSED
    });
    // It is said for as long as it is so, and turning Mute off and on, which is what the other
    // line says to do, never puts a second helper on the microphone beside it.
    for muted in [true, false, true] {
        ed.project.companion.mic.muted = muted;
        frame(&mut ed, &mut hub);
        frame(&mut ed, &mut hub);
        assert_eq!(ed.ears_snapshot().error.as_deref(), Some(NOT_CLOSED));
    }
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    at_once("closing", || drop(hub));
}

/// A helper that takes every line, or that has said something and gone.
struct Willing {
    handed: Sender<String>,
    gone: bool,
}

impl EarHelper for Willing {
    fn tell(&mut self, line: &str) -> Result<(), String> {
        self.handed.send(line.into()).map_err(|e| e.to_string())
    }

    fn gone(&mut self) -> bool {
        self.gone
    }

    fn ender(&self) -> Option<Ender> {
        None
    }
}

fn wake_word(word: &str) -> EarControl {
    EarControl {
        should_run: true,
        wake_word: word.into(),
        ..EarControl::default()
    }
}

#[test]
fn a_full_queue_drops_its_oldest_lines_and_keeps_the_newest() {
    let (handed, lines) = channel();
    let (go, wait) = channel::<()>();
    let wait = Mutex::new(wait);
    let start: EarStarter = Arc::new(move |_tx: &Sender<EarEvent>| {
        let _ = unpoisoned(&wait).recv_timeout(HANG);
        Ok(Box::new(Willing {
            handed: handed.clone(),
            gone: false,
        }) as Box<dyn EarHelper>)
    });
    let mut bridge = SystemMicStt::with_helper(start);
    let sent = WAITING + 5;
    for i in 0..sent {
        bridge.sync_control(&wake_word(&format!("Nova {i}")));
    }
    // The same again is not a new line.
    bridge.sync_control(&wake_word(&format!("Nova {}", sent - 1)));
    go.send(()).unwrap();
    for i in 5..sent {
        let line = lines.recv_timeout(PATIENCE).unwrap();
        assert!(line.contains(&format!("\"Nova {i}\"")), "{i}: {line}");
    }
    assert!(lines.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn a_helper_that_goes_by_itself_is_heard_out_and_is_not_called_stuck() {
    let (handed, _lines) = channel();
    let start: EarStarter = Arc::new(move |tx: &Sender<EarEvent>| {
        let _ = tx.send(EarEvent::Final {
            text: "last words".into(),
            start_s: None,
            end_s: None,
        });
        Ok(Box::new(Willing {
            handed: handed.clone(),
            gone: true,
        }) as Box<dyn EarHelper>)
    });
    let mut bridge = SystemMicStt::with_helper(start);
    bridge.sync_control(&wake_word("Nova"));
    let deadline = Instant::now() + PATIENCE;
    let mut heard = Vec::new();
    while bridge.is_running() || heard.is_empty() {
        assert!(Instant::now() < deadline, "still running, heard {heard:?}");
        heard.extend(bridge.poll_transcripts());
        std::thread::yield_now();
    }
    assert_eq!(heard, ["last words"]);
    assert_eq!(bridge.fault(), None);
}

/// Passed to this test program when it stands in for a helper process.
const HOLD: &str = "stand-in-that-never-reads";

/// Not a test of its own: [`a_real_process_that_never_reads_is_ended_from_another_thread`] runs
/// this program again with only this one, as a process that never reads what it is sent.
#[test]
fn stand_in_process() {
    if std::env::args().any(|arg| arg == HOLD) {
        std::thread::sleep(HANG);
    }
}

#[test]
fn a_real_process_that_never_reads_is_ended_from_another_thread() {
    let program = std::env::current_exe().unwrap();
    let (_, here) = module_path!().split_once("::").unwrap();
    let args = [
        "--exact".to_string(),
        format!("{here}::stand_in_process"),
        HOLD.to_string(),
    ];
    let (tx, _rx) = channel();
    let mut helper = EarProcess::spawn(&program.to_string_lossy(), &args, &tx).unwrap();
    assert!(!helper.gone());
    let end = helper.ender().unwrap();
    let (done, told) = channel();
    std::thread::spawn(move || {
        // Far more than a pipe holds: the write waits for a reader that never comes.
        let taken = helper.tell(&"x".repeat(8 << 20));
        drop(helper);
        let _ = done.send(taken);
    });
    assert!(
        told.recv_timeout(Duration::from_millis(500)).is_err(),
        "the write was expected to wait"
    );
    at_once("ending it", || end());
    assert!(told.recv_timeout(PATIENCE).unwrap().is_err());
}
