//! The ear helper (`lumap-ears`, or the program in `LUMAP_STT_CMD`) and the thread it lives on:
//! the frame loop never waits for it.
//!
//! Starting the helper, writing a control line to it and waiting for it to be gone all used to
//! happen in [`Editor::poll_companion_mic`](crate::state::Editor::poll_companion_mic), which is
//! the frame loop: a helper that stopped reading, or that Windows could not end, held the editor
//! and every projector still. Here, as with the speech helper (`voice/windows.rs` in
//! `lumap-sources`), all of that happens on a thread of the helper's own, and the frame loop only
//! queues lines, looks at what the thread has noted and kills through an [`Ender`], which never
//! waits.
//!
//! Unlike the speech helper, one that stops taking its lines is not started again by itself: it
//! is ended and the person is told once how to turn the microphone on again.

use super::find_ears_helper;
use lumap_core::companion::privacy::{
    parse_ear_line, split_command_line, EarControl, EarEvent, MicSttBridge,
};
use lumap_sources::live_input::background;
use lumap_sources::live_input::input_inject::Ender;
use serde_json::json;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// Control lines that may wait for the helper; one more drops the oldest waiting.
const WAITING: usize = 16;
/// A helper that has taken this long to start, to take one line or to be gone once ended has
/// stopped answering. The same as the speech helper's.
const SILENT: Duration = Duration::from_secs(20);
/// How long a helper that would not start, or that went, is left before it is started again.
const REST: Duration = Duration::from_secs(3);
/// How often the helper's thread looks whether the helper is still there.
const LOOK: Duration = Duration::from_millis(250);
/// Said when the helper stopped taking its lines and was ended.
const STOPPED: &str = "The microphone stopped listening: its helper stopped answering. \
     To listen again, turn Mute microphone on and off again.";
/// Said when the helper was ended and is still there.
const NOT_CLOSED: &str = "The microphone's helper did not close when asked, so the \
     microphone may still be on. Restart the computer to be sure that it is off.";

/// A running ear helper. What it hears comes through the sender its [`EarStarter`] was given.
pub trait EarHelper: Send {
    /// Hands the helper one control line. May wait for the helper: only its own thread calls it.
    ///
    /// # Errors
    /// The helper did not take the line.
    fn tell(&mut self, line: &str) -> Result<(), String>;

    /// True once the helper has ended by itself. Never waits.
    fn gone(&mut self) -> bool;

    /// A way to end the helper from another thread while [`EarHelper::tell`] is blocked.
    fn ender(&self) -> Option<Ender>;
}

/// Starts an ear helper that sends what it hears. It runs on the helper's thread, never on the
/// frame loop.
pub type EarStarter =
    Arc<dyn Fn(&Sender<EarEvent>) -> Result<Box<dyn EarHelper>, String> + Send + Sync>;

/// What the bridge and one helper's thread share.
#[derive(Default)]
struct Shared {
    waiting: VecDeque<String>,
    /// The helper is not wanted any more: the thread ends it.
    closed: bool,
    /// The helper has gone and the thread is through.
    gone: bool,
    /// Since when the helper has been starting or taking a line.
    busy_since: Option<Instant>,
    /// How to end the running helper, while one runs.
    ender: Option<Ender>,
}

/// One helper's queue and the bell its thread waits on.
#[derive(Default)]
struct Link {
    shared: Mutex<Shared>,
    bell: Condvar,
}

impl Link {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        unpoisoned(&self.shared)
    }

    /// Ends the helper and lets its thread go. Never waits for either.
    fn end(&self) {
        let ender = {
            let mut shared = self.lock();
            shared.closed = true;
            shared.waiting.clear();
            shared.ender.take()
        };
        self.bell.notify_all();
        if let Some(end) = ender {
            end();
        }
    }
}

fn unpoisoned<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Privacy-gated background subprocess bridge (`lumap-ears` or `LUMAP_STT_CMD`): every call
/// returns at once.
pub struct SystemMicStt {
    /// Starts the helper in place of the installed one.
    stand_in: Option<EarStarter>,
    /// How long the helper may take over anything ([`SILENT`]).
    patience: Duration,
    link: Option<Arc<Link>>,
    /// A helper that was ended and is not known to be gone, and since when. No other is started
    /// meanwhile, however long that is, so that two never hold the microphone.
    ending: Option<(Arc<Link>, Instant)>,
    /// The helper in `ending` has not gone in time: the microphone may still be on.
    lingers: bool,
    rx: Option<Receiver<EarEvent>>,
    last_sent: Option<EarControl>,
    retry_after: Option<Instant>,
    /// The helper stopped answering: none is started until the microphone is turned off and on.
    given_up: bool,
}

impl Default for SystemMicStt {
    fn default() -> Self {
        Self {
            stand_in: None,
            patience: SILENT,
            link: None,
            ending: None,
            lingers: false,
            rx: None,
            last_sent: None,
            retry_after: None,
            given_up: false,
        }
    }
}

impl SystemMicStt {
    /// A bridge whose helper is started by `start`, on the helper's own thread: tests give it a
    /// helper of their own.
    #[must_use]
    pub fn with_helper(start: EarStarter) -> Self {
        Self {
            stand_in: Some(start),
            ..Self::default()
        }
    }

    /// A bridge whose helper counts as stopped after `patience` (tests wait less than
    /// [`SILENT`]).
    #[cfg(test)]
    fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    fn resolve_command(models_dir: Option<&Path>) -> Option<(String, Vec<String>)> {
        if let Ok(raw) = std::env::var("LUMAP_STT_CMD") {
            let parts = split_command_line(&raw);
            if let Some((prog, args)) = parts.split_first() {
                return Some((prog.clone(), args.to_vec()));
            }
        }
        let dir = models_dir.map(|d| vec!["--models-dir".into(), d.to_string_lossy().into()]);
        Some((
            find_ears_helper()?.to_string_lossy().into(),
            dir.unwrap_or_default(),
        ))
    }

    /// How to start the helper; `None` when none is installed.
    fn starter(&self, models_dir: Option<&Path>) -> Option<EarStarter> {
        if let Some(start) = &self.stand_in {
            return Some(Arc::clone(start));
        }
        let (prog, args) = Self::resolve_command(models_dir)?;
        Some(Arc::new(move |tx: &Sender<EarEvent>| {
            let helper = EarProcess::spawn(&prog, &args, tx)?;
            Ok(Box::new(helper) as Box<dyn EarHelper>)
        }))
    }

    /// Ends the helper without waiting for it, and drops whatever it still had to say.
    fn stop(&mut self) {
        (self.rx, self.last_sent) = (None, None);
        if let Some(link) = self.link.take() {
            link.end();
            self.ending = Some((link, Instant::now()));
        }
    }

    /// Notes a helper that went by itself, stopped answering, or did not go when ended.
    fn look(&mut self) {
        let seen = self.link.as_ref().map(|link| {
            let shared = link.lock();
            let silent = shared
                .busy_since
                .is_some_and(|at| at.elapsed() >= self.patience);
            (shared.gone, silent)
        });
        match seen {
            Some((true, _)) => {
                // What it said last is still read from `rx`.
                (self.link, self.last_sent) = (None, None);
                self.retry_after = Some(Instant::now() + REST);
            }
            Some((false, true)) => {
                self.stop();
                self.given_up = true;
                log::warn!("{STOPPED}");
            }
            Some((false, false)) | None => {}
        }
        let ending = self
            .ending
            .as_ref()
            .map(|(link, since)| (link.lock().gone, since.elapsed() >= self.patience));
        match ending {
            Some((true, _)) => (self.ending, self.lingers) = (None, false),
            Some((false, true)) if !self.lingers => {
                self.lingers = true;
                log::warn!("{NOT_CLOSED}");
            }
            Some((false, _)) | None => {}
        }
    }

    /// Starts the helper's thread when no helper runs and one may.
    fn start_if_needed(&mut self, ctrl: &EarControl) {
        if self.link.is_some()
            || self.ending.is_some()
            || self.given_up
            || self.retry_after.is_some_and(|t| Instant::now() < t)
        {
            return;
        }
        let Some(start) = self.starter(ctrl.models_dir.as_deref()) else {
            return;
        };
        let link = Arc::new(Link::default());
        link.lock().busy_since = Some(Instant::now());
        let (tx, rx) = channel();
        let thread_link = Arc::clone(&link);
        let spawned = std::thread::Builder::new()
            .name("lumap-ears-helper".into())
            .spawn(move || serve(&thread_link, &start, &tx));
        if let Err(e) = spawned {
            log::warn!("cannot start the microphone helper's thread: {e}");
            self.retry_after = Some(Instant::now() + REST);
            return;
        }
        (self.link, self.rx) = (Some(link), Some(rx));
        (self.last_sent, self.retry_after) = (None, None);
    }

    /// Queues `ctrl` for the helper when it differs from the last one queued.
    fn queue(&mut self, ctrl: &EarControl) {
        let Some(link) = &self.link else {
            return;
        };
        if self.last_sent.as_ref() == Some(ctrl) {
            return;
        }
        let line = json!({ "type": "control", "push_to_talk": ctrl.push_to_talk, "ptt_active": ctrl.ptt_active, "deaf": ctrl.deaf, "wake_word": ctrl.wake_word }).to_string();
        let dropped = {
            let mut shared = link.lock();
            let full = shared.waiting.len() >= WAITING;
            if full {
                shared.waiting.pop_front();
            }
            shared.waiting.push_back(line);
            full
        };
        link.bell.notify_all();
        if dropped {
            log::warn!("The microphone's helper is behind: its oldest waiting line was dropped.");
        }
        self.last_sent = Some(ctrl.clone());
    }
}

impl Drop for SystemMicStt {
    fn drop(&mut self) {
        self.stop();
    }
}

impl MicSttBridge for SystemMicStt {
    fn poll_events(&mut self) -> Vec<EarEvent> {
        self.look();
        self.rx
            .as_ref()
            .map(|rx| std::iter::from_fn(|| rx.try_recv().ok()).collect())
            .unwrap_or_default()
    }
    /// Nothing to do: the helper hears of it with the rest, in `sync_control`.
    fn set_push_to_talk(&mut self, _active: bool) {}
    fn sync_control(&mut self, ctrl: &EarControl) {
        self.look();
        if ctrl.should_run {
            self.start_if_needed(ctrl);
            self.queue(ctrl);
        } else {
            self.stop();
            self.given_up = false;
        }
    }
    fn fault(&self) -> Option<&'static str> {
        if self.lingers {
            Some(NOT_CLOSED)
        } else {
            self.given_up.then_some(STOPPED)
        }
    }
    fn is_running(&self) -> bool {
        self.link.is_some()
    }
    fn is_available(&self) -> bool {
        self.stand_in.is_some() || Self::resolve_command(None).is_some()
    }
}

/// Starts the helper and hands it its lines until it goes or is not wanted any more. The helper
/// goes with the thread, so waiting for it to be gone holds up nothing else.
fn serve(link: &Link, start: &EarStarter, tx: &Sender<EarEvent>) {
    match start(tx) {
        Ok(mut helper) => {
            {
                let mut shared = link.lock();
                shared.ender = helper.ender();
                shared.busy_since = None;
            }
            let mut told = false;
            while let Some(line) = next_line(link, helper.as_mut()) {
                let taken = helper.tell(&line);
                link.lock().busy_since = None;
                // One that reads no lines may still listen: only its going ends it.
                if let (Err(why), false) = (taken, told) {
                    log::warn!("The microphone's helper did not take a line: {why}");
                    told = true;
                }
            }
            drop(helper);
        }
        Err(message) => {
            let _ = tx.send(EarEvent::Error {
                message,
                recoverable: false,
            });
        }
    }
    let mut shared = link.lock();
    (shared.gone, shared.ender) = (true, None);
}

/// Waits for the next line. `None` once the helper has gone or is not wanted any more.
fn next_line(link: &Link, helper: &mut dyn EarHelper) -> Option<String> {
    loop {
        if helper.gone() {
            return None;
        }
        let mut shared = link.lock();
        if shared.closed {
            return None;
        }
        if let Some(line) = shared.waiting.pop_front() {
            shared.busy_since = Some(Instant::now());
            return Some(line);
        }
        drop(link.bell.wait_timeout(shared, LOOK));
    }
}

/// The running helper process.
struct EarProcess {
    /// Shared, so that a helper that stopped reading can be killed from another thread while
    /// `tell` is blocked on its pipe ([`EarHelper::ender`]).
    child: Arc<Mutex<Child>>,
    stdin: ChildStdin,
}

impl EarProcess {
    /// Starts `prog` and the two threads that read it. Called on the helper's own thread.
    fn spawn(prog: &str, args: &[String], tx: &Sender<EarEvent>) -> Result<Self, String> {
        let mut child = background(prog)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start ear helper {prog:?}: {e}"))?;
        if let Some(out) = child.stdout.take() {
            pipe_ear_stream(out, tx.clone(), false);
        }
        if let Some(err) = child.stderr.take() {
            pipe_ear_stream(err, tx.clone(), true);
        }
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "ear helper missing stdin".to_string())?;
        Ok(Self {
            child: Arc::new(Mutex::new(child)),
            stdin,
        })
    }
}

impl EarHelper for EarProcess {
    fn tell(&mut self, line: &str) -> Result<(), String> {
        writeln!(self.stdin, "{line}").map_err(|e| e.to_string())?;
        self.stdin.flush().map_err(|e| e.to_string())
    }

    fn gone(&mut self) -> bool {
        !matches!(unpoisoned(&self.child).try_wait(), Ok(None))
    }

    fn ender(&self) -> Option<Ender> {
        let child = Arc::clone(&self.child);
        // Killing never waits: the stuck write then fails, and the helper's own thread drops the
        // process, which waits for it there. A lock held means that the thread is looking at the
        // process or already ending it, and it ends one that is not wanted: so this never waits
        // on the lock either.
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

impl Drop for EarProcess {
    fn drop(&mut self) {
        let mut child = unpoisoned(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn pipe_ear_stream(r: impl Read + Send + 'static, tx: Sender<EarEvent>, is_err: bool) {
    let name = if is_err {
        "lumap-ears-stderr"
    } else {
        "lumap-ears-stdout"
    };
    let _ = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            for line in BufReader::new(r).lines().map_while(Result::ok) {
                let ev = if is_err {
                    let m = line.trim().to_string();
                    (!m.is_empty()).then_some(EarEvent::Error {
                        message: m,
                        recoverable: true,
                    })
                } else {
                    parse_ear_line(&line)
                };
                if ev.is_some_and(|e| tx.send(e).is_err()) {
                    break;
                }
            }
        });
}

#[cfg(test)]
#[path = "helper_tests.rs"]
mod tests;
