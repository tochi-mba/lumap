//! The Windows speaker with a stand-in helper the test holds and releases (the seam
//! `live_input/input_helper.rs` uses): nothing it does waits on the caller's thread.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::audio::player::FakeOut;
use crate::voice::{write_test_wav, VoicePlayer, VOICE_STARTING_AGAIN};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::RecvTimeoutError;

/// Long enough for a thread that is not held to have answered.
const PATIENCE: Duration = Duration::from_secs(20);

/// A helper that answers only when the test lets it: each line it is sent goes to the test,
/// and each answer comes from the test.
struct HeldHelper {
    sent: Sender<String>,
    answers: Arc<Mutex<Receiver<String>>>,
    /// Set when the speaker ends this helper.
    killed: Arc<AtomicBool>,
}

impl LineHelper for HeldHelper {
    fn exchange(&mut self, line: &str) -> Result<String, String> {
        let _ = self.sent.send(line.to_string());
        let answers = self.answers.lock().unwrap();
        answers
            .recv()
            .map_err(|_| "speech helper closed".to_string())
    }

    fn ender(&self) -> Option<Ender> {
        let killed = Arc::clone(&self.killed);
        Some(Arc::new(move || killed.store(true, Ordering::SeqCst)))
    }
}

struct Held {
    speaker: WindowsSpeaker,
    /// Each `()` lets one start of the helper go ahead; `Err` makes that start fail.
    start: Sender<Result<(), String>>,
    sent: Receiver<String>,
    answers: Sender<String>,
    killed: Arc<AtomicBool>,
    dir: tempfile::TempDir,
}

/// A speaker whose helper is slow to start (it waits for `start`) and then answers only what
/// the test sends.
fn held() -> Held {
    let dir = tempfile::tempdir().unwrap();
    let (start_tx, start_rx) = channel::<Result<(), String>>();
    let (sent_tx, sent_rx) = channel::<String>();
    let (answer_tx, answer_rx) = channel::<String>();
    let start_rx = Arc::new(Mutex::new(start_rx));
    let answers = Arc::new(Mutex::new(answer_rx));
    let killed = Arc::new(AtomicBool::new(false));
    let helper_killed = Arc::clone(&killed);
    let starter: HelperStarter = Arc::new(move || {
        start_rx
            .lock()
            .unwrap()
            .recv()
            .map_err(|e| e.to_string())??;
        Ok(Box::new(HeldHelper {
            sent: sent_tx.clone(),
            answers: Arc::clone(&answers),
            killed: Arc::clone(&helper_killed),
        }) as Box<dyn LineHelper>)
    });
    Held {
        speaker: WindowsSpeaker::with_helper(dir.path().to_path_buf(), starter),
        start: start_tx,
        sent: sent_rx,
        answers: answer_tx,
        killed,
        dir,
    }
}

/// Runs `call` on the speaker from another thread and hands the speaker back, failing (rather
/// than hanging the test) if the call waits for the helper.
fn returns_at_once<T: Send + 'static>(
    mut speaker: WindowsSpeaker,
    call: impl FnOnce(&mut WindowsSpeaker) -> T + Send + 'static,
) -> (WindowsSpeaker, T) {
    let (done_tx, done_rx) = channel();
    std::thread::spawn(move || {
        let out = call(&mut speaker);
        let _ = done_tx.send((speaker, out));
    });
    match done_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(back) => back,
        Err(RecvTimeoutError::Timeout) => panic!("the call waited for the speech helper"),
        Err(RecvTimeoutError::Disconnected) => panic!("the call panicked"),
    }
}

/// The line the helper is sent for `id` and `text`.
fn line_for(dir: &tempfile::TempDir, id: u64, text: &str) -> String {
    format_worker_line(id, &dir.path().join(format!("voice-{id}.wav")), text)
}

/// Polls the speaker until it has given `count` outputs.
fn outputs(speaker: &mut WindowsSpeaker, count: usize) -> Vec<SpeechOutput> {
    let deadline = Instant::now() + PATIENCE;
    let mut got = Vec::new();
    while got.len() < count {
        assert!(Instant::now() < deadline, "only {got:?} came back");
        got.extend(speaker.poll_ready());
        std::thread::yield_now();
    }
    got
}

#[test]
fn say_returns_while_the_helper_has_not_started() {
    let h = held();
    // The helper is still starting (the test has not let it): the line is queued and the call
    // returns. The old speaker started the helper and wrote to it right here.
    let (mut speaker, said) = returns_at_once(h.speaker, |s| s.say(1, "Hello there."));
    assert_eq!(said, Ok(()));
    let (speaker_back, warmed) = returns_at_once(speaker, Speaker::start);
    speaker = speaker_back;
    assert_eq!(warmed, Ok(()));
    assert!(speaker.is_alive(), "a helper that is starting is not stuck");
    assert!(speaker.poll_ready().is_empty());
    h.start.send(Ok(())).unwrap();
    assert_eq!(
        h.sent.recv_timeout(PATIENCE).unwrap(),
        line_for(&h.dir, 1, "Hello there.")
    );
    h.answers.send("1\r\n".into()).unwrap();
    let got = outputs(&mut speaker, 1);
    assert_eq!(got[0].id, 1);
    assert_eq!(
        got[0].result,
        Ok(h.dir.path().join("voice-1.wav")),
        "the helper's answer brings the WAV it was asked for"
    );
}

#[test]
fn lines_are_spoken_in_order() {
    let mut h = held();
    for (id, text) in [(1, "One."), (2, "Two."), (3, "Three.")] {
        h.speaker.say(id, text).unwrap();
    }
    h.start.send(Ok(())).unwrap();
    for (id, text) in [(1, "One."), (2, "Two."), (3, "Three.")] {
        assert_eq!(
            h.sent.recv_timeout(PATIENCE).unwrap(),
            line_for(&h.dir, id, text)
        );
        h.answers.send(id.to_string()).unwrap();
    }
    let ids: Vec<u64> = outputs(&mut h.speaker, 3).iter().map(|o| o.id).collect();
    assert_eq!(ids, vec![1, 2, 3]);
}

#[test]
fn a_held_helper_never_blocks_the_caller_and_the_oldest_waiting_line_is_dropped() {
    let h = held();
    let mut speaker = h.speaker;
    speaker.say(1, "First.").unwrap();
    h.start.send(Ok(())).unwrap();
    // The helper has line 1 and the test holds it there.
    assert_eq!(
        h.sent.recv_timeout(PATIENCE).unwrap(),
        line_for(&h.dir, 1, "First.")
    );
    // One more line than may wait: every call still returns at once.
    let last = 2 + WAITING as u64;
    for id in 2..=last {
        let (back, said) = returns_at_once(speaker, move |s| s.say(id, &format!("Line {id}.")));
        speaker = back;
        assert_eq!(said, Ok(()));
    }
    // Line 2, the oldest waiting, was dropped: once the helper is released it is sent the
    // rest in order and never line 2.
    h.answers.send("1".into()).unwrap();
    for id in 3..=last {
        assert_eq!(
            h.sent.recv_timeout(PATIENCE).unwrap(),
            line_for(&h.dir, id, &format!("Line {id}."))
        );
        h.answers.send(id.to_string()).unwrap();
    }
    let ids: Vec<u64> = outputs(&mut speaker, WAITING + 1)
        .iter()
        .map(|o| o.id)
        .collect();
    let mut want = vec![1];
    want.extend(3..=last);
    assert_eq!(ids, want);
    assert!(
        h.sent.recv_timeout(Duration::from_millis(200)).is_err(),
        "the dropped line is never sent"
    );
}

#[test]
fn stopping_and_dropping_never_wait_for_a_held_helper() {
    let h = held();
    let mut speaker = h.speaker;
    speaker.say(1, "Held.").unwrap();
    speaker.say(2, "Waiting.").unwrap();
    h.start.send(Ok(())).unwrap();
    assert_eq!(
        h.sent.recv_timeout(PATIENCE).unwrap(),
        line_for(&h.dir, 1, "Held.")
    );
    let (speaker, ()) = returns_at_once(speaker, Speaker::stop);
    // Dropping the speaker while the helper is held returns at once too.
    let (dropped_tx, dropped_rx) = channel();
    std::thread::spawn(move || {
        drop(speaker);
        let _ = dropped_tx.send(());
    });
    assert!(
        dropped_rx.recv_timeout(Duration::from_secs(5)).is_ok(),
        "dropping the speaker waited for the speech helper"
    );
    // The stopped line says nothing and the waiting one is never sent.
    h.answers.send("1".into()).unwrap();
    assert!(h.sent.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn a_helper_that_cannot_start_is_tried_again_after_a_rest() {
    let mut h = held();
    h.start.send(Err("no speech here".into())).unwrap();
    h.speaker.say(1, "Too soon.").unwrap();
    let failed = outputs(&mut h.speaker, 1);
    assert_eq!(failed[0].id, 1);
    assert_eq!(failed[0].result, Err("no speech here".to_string()));
    let failed_at = Instant::now();
    h.start.send(Ok(())).unwrap();
    h.speaker.say(2, "Again.").unwrap();
    assert_eq!(
        h.sent.recv_timeout(PATIENCE).unwrap(),
        line_for(&h.dir, 2, "Again.")
    );
    assert!(
        failed_at.elapsed() + Duration::from_millis(500) >= REST,
        "the helper rests before it is started again"
    );
    h.answers.send("2".into()).unwrap();
    assert_eq!(outputs(&mut h.speaker, 1)[0].id, 2);
}

/// A helper stuck on every line until it is ended (the first one started), or one that answers
/// every line at once with its WAV (every one after it). The lines it is sent go to `sent`.
struct Stuck {
    ended: Receiver<()>,
    end: Sender<()>,
    answers: bool,
    dir: PathBuf,
    sent: Sender<u64>,
}

impl LineHelper for Stuck {
    fn exchange(&mut self, line: &str) -> Result<String, String> {
        let id: u64 = line.split('|').next().unwrap().parse().unwrap();
        let _ = self.sent.send(id);
        if self.answers {
            let wav = self.dir.join(format!("voice-{id}.wav"));
            write_test_wav(&wav, 16_000, &[4000; 1_600]).map_err(|e| e.to_string())?;
            return Ok(id.to_string());
        }
        // Blocked on the line, as a PowerShell waiting on something that never comes.
        let _ = self.ended.recv();
        Err("speech helper closed".into())
    }

    fn ender(&self) -> Option<Ender> {
        let end = Mutex::new(self.end.clone());
        Some(Arc::new(move || {
            let _ = end.lock().unwrap().send(());
        }))
    }
}

/// A starter whose first helper is stuck and whose later ones answer; how many were started,
/// and the ids each was sent.
fn stuck_first(dir: &Path) -> (HelperStarter, Arc<AtomicUsize>, Receiver<u64>) {
    let starts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&starts);
    let (sent_tx, sent_rx) = channel();
    let sent_tx = Mutex::new(sent_tx);
    let dir = dir.to_path_buf();
    let starter: HelperStarter = Arc::new(move || {
        let n = counted.fetch_add(1, Ordering::SeqCst);
        let (end, ended) = channel();
        Ok(Box::new(Stuck {
            ended,
            end,
            answers: n > 0,
            dir: dir.clone(),
            sent: sent_tx.lock().unwrap().clone(),
        }) as Box<dyn LineHelper>)
    });
    (starter, starts, sent_rx)
}

/// Short-line patience in these tests.
const BASE: Duration = Duration::from_millis(200);

#[test]
fn a_helper_that_never_answers_is_ended_and_the_next_line_gets_a_fresh_one() {
    let dir = tempfile::tempdir().unwrap();
    let (starter, starts, sent) = stuck_first(dir.path());
    let mut speaker =
        WindowsSpeaker::with_helper(dir.path().to_path_buf(), starter).with_patience(BASE);
    speaker.say(1, "Stuck.").unwrap();
    assert_eq!(sent.recv_timeout(PATIENCE).unwrap(), 1);
    std::thread::sleep(patience_for("Stuck.", BASE) + Duration::from_millis(100));
    // Silent past its patience. The old speaker refused to start (STOPPED) and stayed so; now
    // the call ends the helper, without waiting for it, and the voice starts again by itself.
    let (back, started_again) = returns_at_once(speaker, Speaker::start);
    speaker = back;
    let ended_at = Instant::now();
    assert_eq!(started_again, Ok(()));
    assert!(
        speaker.is_alive(),
        "a helper being started again is not dead"
    );
    let failed = outputs(&mut speaker, 1);
    assert_eq!(failed[0].id, 1);
    assert_eq!(failed[0].result, Err(LINE_ENDED.to_string()));
    // The next line is spoken by a fresh helper, at once and without the rest.
    speaker.say(2, "Hello again.").unwrap();
    let got = outputs(&mut speaker, 1);
    assert_eq!(got[0].id, 2);
    assert_eq!(got[0].result, Ok(dir.path().join("voice-2.wav")));
    assert!(ended_at.elapsed() < REST, "the fresh helper did not rest");
    assert_eq!(starts.load(Ordering::SeqCst), 2);
    assert_eq!(sent.recv_timeout(PATIENCE).unwrap(), 2);
    assert!(!speaker.starting_again());
    assert!(speaker.is_alive());
}

#[test]
fn a_long_line_that_is_slow_but_answering_is_never_ended() {
    let h = held();
    let mut speaker = h.speaker.with_patience(BASE);
    let text = "A long line that takes the helper a while to write out.";
    assert!(
        patience_for(text, BASE) > BASE * 20,
        "the line's patience grows with it"
    );
    speaker.say(1, text).unwrap();
    h.start.send(Ok(())).unwrap();
    assert_eq!(
        h.sent.recv_timeout(PATIENCE).unwrap(),
        line_for(&h.dir, 1, text)
    );
    // Well past a short line's patience, inside this line's own.
    std::thread::sleep(BASE * 5);
    assert!(
        !speaker.starting_again(),
        "a line still being written is ended"
    );
    assert!(speaker.is_alive());
    assert_eq!(speaker.start(), Ok(()));
    assert!(!h.killed.load(Ordering::SeqCst), "the helper was killed");
    h.answers.send("1".into()).unwrap();
    let got = outputs(&mut speaker, 1);
    assert_eq!(got[0].result, Ok(h.dir.path().join("voice-1.wav")));
    assert!(!h.killed.load(Ordering::SeqCst));
}

#[test]
fn the_card_says_the_voice_is_starting_again_and_the_next_line_is_heard() {
    let dir = tempfile::tempdir().unwrap();
    let (starter, starts, sent) = stuck_first(dir.path());
    let speaker =
        WindowsSpeaker::with_helper(dir.path().to_path_buf(), starter).with_patience(BASE);
    let out = Arc::new(FakeOut::new(0.0));
    let mut player = VoicePlayer::new(Box::new(speaker), out.clone(), dir.path().to_path_buf());
    player.warm_up();
    player.say("Stuck.");
    let _ = player.tick();
    assert_eq!(sent.recv_timeout(PATIENCE).unwrap(), 1);
    player.say("The next line.");
    std::thread::sleep(patience_for("Stuck.", BASE) + Duration::from_millis(100));
    // The frame finds the helper silent: the card says it is being started again (the old
    // player said "Voice is not working" for good, until lumap restarted).
    let _ = player.tick();
    assert_eq!(player.status_warning(), Some(VOICE_STARTING_AGAIN));
    // The next line plays through the fresh helper and the warning goes.
    let deadline = Instant::now() + PATIENCE;
    while out.started().is_empty() {
        assert!(Instant::now() < deadline, "the next line was never heard");
        let _ = player.tick();
        std::thread::yield_now();
    }
    assert_eq!(player.status_warning(), None);
    assert_eq!(starts.load(Ordering::SeqCst), 2);
    // The stuck line is skipped, never said late: the fresh helper was sent only the next one.
    assert_eq!(sent.recv_timeout(PATIENCE).unwrap(), 2);
    assert!(sent.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn a_hang_names_the_voice_while_its_helper_holds_a_line() {
    let mut h = held();
    h.speaker.say(1, "Hello there.").unwrap();
    h.start.send(Ok(())).unwrap();
    // The helper has the line and does not answer: this is what a hang's line lists.
    h.sent.recv_timeout(PATIENCE).unwrap();
    let line = flight::threads_line(&flight::threads(Instant::now()));
    assert!(
        line.contains("companion's voice: waiting for the speech helper to say a line ("),
        "{line}"
    );
    h.answers.send("1\r\n".into()).unwrap();
    assert_eq!(outputs(&mut h.speaker, 1).len(), 1);
}
