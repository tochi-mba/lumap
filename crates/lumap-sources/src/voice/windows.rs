//! The Windows speaker and the thread its speech helper lives on: the frame loop never waits
//! for the helper.
//!
//! The helper is a `PowerShell` process that loads `System.Speech` when it starts (a second or
//! more) and then turns one line into one WAV file, answering each line with its id. Starting
//! it, writing a line to it and stopping it all used to happen on the thread that called
//! [`Speaker::say`], which is the frame loop: a long line written while the helper was still
//! starting, busy or hung waited for the pipe, and the show froze with it.
//!
//! Here, as with the input helper (`live_input/input_helper.rs`), the helper lives on a thread of
//! its own, starts there the first time it is needed, is reported when it stops answering, and
//! rests before it is started again. Its [`LineHelper`] and [`HelperStarter`] are the input
//! helper's own; the queue is not, because a line to speak that waits too long is better
//! skipped than heard late, so a full queue drops its oldest line instead of refusing the new.
//!
//! A helper stuck on one line (`PowerShell` waiting on something that never comes) is ended:
//! the first call that finds it silent past the line's patience ([`patience_for`]) kills it
//! through its [`Ender`] while the helper's thread is still blocked reading its answer, that line
//! is skipped, and a fresh helper starts at once without the rest, so the voice comes back by
//! itself. The patience grows with the line, so a long line still being written is never ended.

use super::{drain_rx, format_worker_line, lock_unpoisoned, Speaker, SpeechOutput, LINE_ENDED};
use crate::live_input::input_inject::{Ender, HelperStarter, LineHelper};
use crate::live_input::os::windows_speech_command;
use lumap_core::flight::{self, Doing};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// Lines that may wait for the helper; one more drops the oldest waiting.
const WAITING: usize = 4;
/// A helper that has taken this long to start, or over one short line, has stopped answering.
const SILENT: Duration = Duration::from_secs(20);
/// What each character of a line adds to [`SILENT`]. A line is written to a WAV file, which is
/// faster than saying it aloud, and people say about 15 characters a second; this allows 10, so a
/// line still being written, however long (a streamed reply can run to thousands of characters),
/// is never taken for a stuck one. A 2000-character reply may take 20 + 200 seconds.
const PER_CHAR: Duration = Duration::from_millis(100);
/// How long a helper that would not start, or that went, is left before it is started again.
const REST: Duration = Duration::from_secs(2);
/// What the helper's thread is doing with nothing to say, for the log of a hang.
const RESTING: &str = "waiting for something to say";
/// Said when the helper has stopped answering.
const STOPPED: &str = "The speech helper stopped answering.";

/// A WAV the helper has been asked for and not yet answered.
pub(super) struct PendingWav {
    pub(super) path: PathBuf,
    pub(super) cancelled: bool,
}

pub(super) type Pending = Mutex<HashMap<u64, PendingWav>>;

/// How long the helper may take over the line `text` before it counts as stopped: `base` (which
/// is [`SILENT`]) and [`PER_CHAR`] for each character.
fn patience_for(text: &str, base: Duration) -> Duration {
    let chars = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    base.saturating_add(PER_CHAR.saturating_mul(chars))
}

/// One line for the helper.
struct Job {
    id: u64,
    line: String,
    /// How long the helper may take over it ([`patience_for`]).
    patience: Duration,
}

/// What the speaker and the helper's thread share.
#[derive(Default)]
struct Shared {
    waiting: VecDeque<Job>,
    /// Start the helper now, before there is anything to say.
    warm: bool,
    /// The speaker has gone: the thread ends after the line it is on.
    closed: bool,
    /// A warm-up start failed; cleared when the speaker is asked to start again.
    down: bool,
    /// When the helper was handed what it is working on (or, once started, its line).
    busy_since: Option<Instant>,
    /// How long it may take over that.
    patience: Duration,
    /// How to end the running helper, while one runs.
    ender: Option<Ender>,
    /// Where ending a silent helper and starting a fresh one has got to.
    restart: Restart,
}

/// Ending a helper that stopped answering and starting a fresh one.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Restart {
    /// Nothing being ended.
    #[default]
    None,
    /// The running helper was ended for being silent: its line fails and the next work starts
    /// a fresh helper at once, without the rest.
    Ended,
    /// Its line has failed and the fresh helper has not answered yet.
    Starting,
}

impl Shared {
    fn silent(&self) -> bool {
        self.busy_since
            .is_some_and(|at| at.elapsed() >= self.patience)
    }
}

/// The queue and the bell the thread waits on.
#[derive(Default)]
struct Link {
    shared: Mutex<Shared>,
    bell: Condvar,
}

impl Link {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        lock_unpoisoned(&self.shared)
    }

    /// True while a helper that stopped answering has been ended and a fresh one is starting.
    /// The first call that finds the helper silent past its patience ends it, never waiting,
    /// and asks for a fresh helper at once. A helper silent while it starts cannot be ended
    /// (there is nothing to end yet) and is only reported, as before.
    fn end_if_silent(&self) -> bool {
        let ender = {
            let mut shared = self.lock();
            if shared.restart != Restart::None {
                return true;
            }
            if !shared.silent() {
                return false;
            }
            let Some(ender) = shared.ender.clone() else {
                return false;
            };
            shared.restart = Restart::Ended;
            shared.warm = true;
            ender
        };
        log::warn!("The speech helper stopped answering: ending it so a fresh one can start.");
        ender();
        self.bell.notify_all();
        true
    }
}

/// Persistent Windows `System.Speech` worker kept open across utterances, on a thread of its
/// own: every call returns at once.
pub struct WindowsSpeaker {
    cache_dir: PathBuf,
    start: HelperStarter,
    /// How long the helper may take to start or over a short line ([`SILENT`]).
    patience: Duration,
    link: Option<Arc<Link>>,
    tx: Sender<SpeechOutput>,
    rx: Receiver<SpeechOutput>,
    pending: Arc<Pending>,
}

impl std::fmt::Debug for WindowsSpeaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsSpeaker")
            .field("cache_dir", &self.cache_dir)
            .field("running", &self.link.is_some())
            .finish_non_exhaustive()
    }
}

impl WindowsSpeaker {
    /// Creates a Windows speaker writing WAV files under `cache_dir`.
    #[must_use]
    pub fn new(cache_dir: PathBuf) -> Self {
        let dir = cache_dir.clone();
        let start: HelperStarter = Arc::new(move || {
            let worker = SpeechWorker::spawn(&dir)?;
            Ok(Box::new(worker) as Box<dyn LineHelper>)
        });
        Self::with_helper(cache_dir, start)
    }

    /// A speaker whose helper is started by `start`, on the helper's own thread: tests give it
    /// a helper of their own.
    #[must_use]
    pub fn with_helper(cache_dir: PathBuf, start: HelperStarter) -> Self {
        let (tx, rx) = channel();
        Self {
            cache_dir,
            start,
            patience: SILENT,
            link: None,
            tx,
            rx,
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// A speaker whose helper counts as stopped after `patience` (tests wait less than
    /// [`SILENT`]); a line still adds [`PER_CHAR`] for each character.
    #[cfg(test)]
    fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// The helper's thread, started the first time it is needed. Never waits.
    fn link(&mut self) -> Result<Arc<Link>, String> {
        if let Some(link) = &self.link {
            return Ok(Arc::clone(link));
        }
        let link = Arc::new(Link::default());
        let base = self.patience;
        let (thread_link, start, pending, tx) = (
            Arc::clone(&link),
            Arc::clone(&self.start),
            Arc::clone(&self.pending),
            self.tx.clone(),
        );
        std::thread::Builder::new()
            .name("lumap-voice-helper".into())
            .spawn(move || serve(&thread_link, base, &start, &pending, &tx))
            .map_err(|e| format!("cannot start the speech thread: {e}"))?;
        self.link = Some(Arc::clone(&link));
        Ok(link)
    }
}

impl Drop for WindowsSpeaker {
    /// Tells the thread to end and never waits for it: the helper goes with the thread.
    fn drop(&mut self) {
        let Some(link) = self.link.take() else {
            let leftover: Vec<PendingWav> = lock_unpoisoned(&self.pending)
                .drain()
                .map(|(_, v)| v)
                .collect();
            for entry in leftover {
                let _ = std::fs::remove_file(entry.path);
            }
            return;
        };
        let unsent: Vec<u64> = {
            let mut shared = link.lock();
            shared.closed = true;
            shared.waiting.drain(..).map(|job| job.id).collect()
        };
        link.bell.notify_all();
        let mut pending = lock_unpoisoned(&self.pending);
        for id in unsent {
            pending.remove(&id);
        }
        for entry in pending.values_mut() {
            entry.cancelled = true;
        }
    }
}

impl Speaker for WindowsSpeaker {
    fn start(&mut self) -> Result<(), String> {
        let link = self.link()?;
        let again = link.end_if_silent();
        {
            let mut shared = link.lock();
            if !again && shared.silent() {
                return Err(STOPPED.into());
            }
            shared.down = false;
            shared.warm = true;
        }
        link.bell.notify_one();
        Ok(())
    }

    fn say(&mut self, id: u64, text: &str) -> Result<(), String> {
        let link = self.link()?;
        let wav_path = self.cache_dir.join(format!("voice-{id}.wav"));
        let line = format_worker_line(id, &wav_path, text);
        let patience = patience_for(text, self.patience);
        lock_unpoisoned(&self.pending).insert(
            id,
            PendingWav {
                path: wav_path,
                cancelled: false,
            },
        );
        let dropped = {
            let mut shared = link.lock();
            let dropped = if shared.waiting.len() >= WAITING {
                shared.waiting.pop_front()
            } else {
                None
            };
            shared.waiting.push_back(Job { id, line, patience });
            dropped
        };
        link.bell.notify_one();
        if let Some(old) = dropped {
            lock_unpoisoned(&self.pending).remove(&old.id);
            log::warn!(
                "The speech helper is behind: line {} was skipped so that line {id} is not late.",
                old.id
            );
        }
        Ok(())
    }

    fn stop(&mut self) {
        let unsent: Vec<u64> = self.link.as_ref().map_or_else(Vec::new, |link| {
            link.lock().waiting.drain(..).map(|job| job.id).collect()
        });
        let mut pending = lock_unpoisoned(&self.pending);
        for id in unsent {
            pending.remove(&id);
        }
        for entry in pending.values_mut() {
            entry.cancelled = true;
        }
    }

    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        drain_rx(&self.rx)
    }

    fn is_alive(&mut self) -> bool {
        self.link.as_ref().is_none_or(|link| {
            if link.end_if_silent() {
                return true;
            }
            let shared = link.lock();
            !shared.down && !shared.silent()
        })
    }

    fn starting_again(&mut self) -> bool {
        self.link.as_ref().is_some_and(|link| link.end_if_silent())
    }
}

/// What the thread does next.
enum Work {
    Speak(Job),
    Warm,
}

/// Waits for the next line (or a warm-up, which may take `base`), resting first when the helper
/// has to be started and rested recently. `None` once the speaker has gone.
fn next_work(
    link: &Link,
    base: Duration,
    rest_until: Option<Instant>,
    need_start: bool,
) -> Option<Work> {
    let mut shared = link.lock();
    loop {
        if shared.closed {
            return None;
        }
        let left = rest_until.map_or(Duration::ZERO, |u| {
            u.saturating_duration_since(Instant::now())
        });
        if need_start && !left.is_zero() {
            shared = match link.bell.wait_timeout(shared, left) {
                Ok((guard, _)) => guard,
                Err(poisoned) => poisoned.into_inner().0,
            };
            continue;
        }
        if let Some(job) = shared.waiting.pop_front() {
            shared.busy_since = Some(Instant::now());
            shared.patience = job.patience;
            return Some(Work::Speak(job));
        }
        if std::mem::take(&mut shared.warm) && need_start {
            shared.busy_since = Some(Instant::now());
            shared.patience = base;
            return Some(Work::Warm);
        }
        shared = link
            .bell
            .wait(shared)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

/// Starts the helper when it is not running (keeping how to end it in `link`, and counting the
/// line's patience from then on), then hands it the line.
fn run(
    work: &Work,
    start: &HelperStarter,
    helper: &mut Option<Box<dyn LineHelper>>,
    link: &Link,
    doing: &Doing,
) -> Result<String, String> {
    if helper.is_none() {
        doing.now("starting the speech helper");
        let started = start()?;
        let mut shared = link.lock();
        shared.ender = started.ender();
        shared.busy_since = Some(Instant::now());
        *helper = Some(started);
    }
    let Some(running) = helper.as_mut() else {
        return Err("speech helper is not running".into());
    };
    match work {
        Work::Speak(job) => {
            doing.now("waiting for the speech helper to say a line");
            running.exchange(&job.line)
        }
        Work::Warm => Ok(String::new()),
    }
}

/// Hands each line to the helper until the speaker has gone. A helper that would not start or
/// that went is said once in the log and started again after [`REST`]; one ended for being
/// silent is started again for the very next work, and its line fails with [`LINE_ENDED`]. The
/// helper goes with the thread, so stopping it never holds up the frame loop either.
fn serve(
    link: &Link,
    base: Duration,
    start: &HelperStarter,
    pending: &Pending,
    tx: &Sender<SpeechOutput>,
) {
    let doing = flight::thread("companion's voice", RESTING);
    let mut helper: Option<Box<dyn LineHelper>> = None;
    let mut rest_until: Option<Instant> = None;
    let mut told = false;
    while let Some(work) = next_work(link, base, rest_until, helper.is_none()) {
        let mut result = run(&work, start, &mut helper, link, &doing);
        let ended = {
            let mut shared = link.lock();
            shared.busy_since = None;
            let ended = shared.restart == Restart::Ended;
            if ended || result.is_err() {
                shared.ender = None;
            }
            shared.restart = if ended {
                Restart::Starting
            } else {
                Restart::None
            };
            if result.is_err() && !ended && matches!(work, Work::Warm) {
                shared.down = true;
            }
            ended
        };
        if ended {
            // Killed: a fresh helper starts for the next work, at once.
            helper = None;
            rest_until = None;
            if result.is_err() {
                result = Err(LINE_ENDED.into());
            }
        } else {
            note(&result, &mut helper, &mut rest_until, &mut told);
        }
        if let Work::Speak(job) = work {
            settle(job.id, result, pending, tx);
        }
        doing.now(RESTING);
    }
    doing.now("ending the speech helper");
    drop(helper);
    let leftover: Vec<PendingWav> = lock_unpoisoned(pending).drain().map(|(_, v)| v).collect();
    for entry in leftover {
        let _ = std::fs::remove_file(entry.path);
    }
}

/// After a line the helper was not ended on: one that failed is dropped and rests for [`REST`]
/// (said once in the log), and one that works again after failing is said too.
fn note(
    result: &Result<String, String>,
    helper: &mut Option<Box<dyn LineHelper>>,
    rest_until: &mut Option<Instant>,
    told: &mut bool,
) {
    match result {
        Err(why) => {
            *helper = None;
            *rest_until = Some(Instant::now() + REST);
            if !*told {
                log::warn!("The speech helper is not working, trying again shortly: {why}");
                *told = true;
            }
        }
        Ok(_) if *told => {
            log::info!("The speech helper is working again.");
            *told = false;
        }
        Ok(_) => {}
    }
}

/// Passes the helper's answer to line `id` on: its WAV, or why there is none. A line that was
/// stopped meanwhile has its WAV deleted and says nothing.
pub(super) fn settle(
    id: u64,
    reply: Result<String, String>,
    pending: &Pending,
    tx: &Sender<SpeechOutput>,
) {
    let Some(entry) = lock_unpoisoned(pending).remove(&id) else {
        return;
    };
    let result = match reply {
        Ok(said) if said.trim() == id.to_string() => Ok(entry.path.clone()),
        Ok(_) => Err("speech synthesis failed".to_string()),
        Err(why) => Err(why),
    };
    if entry.cancelled || result.is_err() {
        let _ = std::fs::remove_file(&entry.path);
    }
    if !entry.cancelled {
        let _ = tx.send(SpeechOutput { id, result });
    }
}

/// The running `PowerShell` helper: one line in, one line out (the same shape as the input
/// helper's worker in `live_input/input_inject.rs`, which is private to Windows builds there).
struct SpeechWorker {
    /// Shared, so that a helper stuck on a line can be killed from another thread while
    /// `exchange` is blocked reading its answer ([`LineHelper::ender`]).
    child: Arc<Mutex<Child>>,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl SpeechWorker {
    /// Starts the helper. Called on the helper's own thread.
    fn spawn(cache_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
        let mut child = windows_speech_command()
            .spawn()
            .map_err(|e| format!("cannot start speech helper: {e}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "speech helper missing stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "speech helper missing stdout".to_string())?;
        Ok(Self {
            child: Arc::new(Mutex::new(child)),
            stdin,
            stdout: BufReader::new(stdout),
        })
    }
}

impl LineHelper for SpeechWorker {
    fn exchange(&mut self, line: &str) -> Result<String, String> {
        writeln!(self.stdin, "{line}").map_err(|e| e.to_string())?;
        self.stdin.flush().map_err(|e| e.to_string())?;
        let mut reply = String::new();
        let n = self
            .stdout
            .read_line(&mut reply)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("speech helper closed".into());
        }
        Ok(reply)
    }

    fn ender(&self) -> Option<Ender> {
        let child = Arc::clone(&self.child);
        // Killing never waits: the stuck read then ends, and the helper's own thread drops the
        // worker, which waits for the process there. A lock held means that drop is already
        // ending it, so this never waits on the lock either.
        Some(Arc::new(move || match child.try_lock() {
            Ok(mut child) => {
                let _ = child.kill();
            }
            Err(TryLockError::Poisoned(held)) => {
                let _ = held.into_inner().kill();
            }
            Err(TryLockError::WouldBlock) => {}
        }))
    }
}

impl Drop for SpeechWorker {
    fn drop(&mut self) {
        let mut child = lock_unpoisoned(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
