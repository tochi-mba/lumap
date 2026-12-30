//! Non-blocking subprocess I/O bridge for the companion microphone helper (`lumap-ears`).
//!
//! All pipe writes run on a dedicated `lumap-ears-stdin` thread fed by a bounded queue (oldest
//! line dropped when full) and child termination runs on a detached `lumap-ears-reaper` thread so
//! the frame thread never blocks on a full pipe or a hung process.

use super::find_ears_helper;
use lumap_core::companion::privacy::{
    parse_ear_line, split_command_line, EarControl, EarEvent, MicSttBridge,
};
use lumap_sources::live_input::background;
use serde_json::json;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Maximum queued control lines waiting for the ear helper's stdin writer thread.
const STDIN_QUEUE_CAP: usize = 64;
/// Maximum time a single control write/flush may stall before the helper is treated as hung.
const DEFAULT_STALL_TIMEOUT: Duration = Duration::from_secs(2);
/// Delay before trying to respawn the helper after unexpected exit or stall.
const RETRY_COOLDOWN: Duration = Duration::from_secs(3);
/// How long cached helper availability stays fresh before re-checking the filesystem.
const AVAILABILITY_TTL: Duration = Duration::from_secs(5);
/// Minimum interval between rate-limited queue-full warnings in the log.
const DROP_WARN_INTERVAL: Duration = Duration::from_secs(5);
/// Calm plain-English notice emitted when the microphone helper stops accepting control lines.
pub(super) const MIC_STOPPED_MESSAGE: &str =
    "The microphone stopped listening. Turn it on again in Companion settings.";

/// Shared state tracking a helper child currently being reaped on a background thread.
pub(super) type ClosingState = Arc<Mutex<Option<(Instant, Arc<AtomicBool>)>>>;

fn lock_unpoisoned<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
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
            let _doing = lumap_core::flight::thread(
                if is_err {
                    "microphone errors"
                } else {
                    "microphone reader"
                },
                "reading microphone helper",
            );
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

#[derive(Default)]
struct StdinQueueState {
    lines: VecDeque<String>,
    closed: bool,
    failed: bool,
    writing_since: Option<Instant>,
    dropped_since_warn: usize,
    total_dropped: usize,
    last_drop_warn: Option<Instant>,
}

/// Non-blocking handle to the dedicated `lumap-ears-stdin` writer thread.
#[derive(Clone)]
struct StdinWriter {
    shared: Arc<(Mutex<StdinQueueState>, Condvar)>,
}

impl StdinWriter {
    fn spawn(mut writer: impl Write + Send + 'static) -> Option<Self> {
        let shared = Arc::new((Mutex::new(StdinQueueState::default()), Condvar::new()));
        let bg = Arc::clone(&shared);
        let res = std::thread::Builder::new()
            .name("lumap-ears-stdin".into())
            .spawn(move || {
                let doing = lumap_core::flight::thread("microphone writer", "waiting for command");
                let (lock, cv) = &*bg;
                loop {
                    let line = {
                        let mut st = lock_unpoisoned(lock);
                        loop {
                            if st.closed {
                                return;
                            }
                            if let Some(line) = st.lines.pop_front() {
                                st.writing_since = Some(Instant::now());
                                break line;
                            }
                            st = cv.wait(st).unwrap_or_else(PoisonError::into_inner);
                        }
                    };
                    doing.now("writing to microphone helper");
                    let ok = writeln!(writer, "{line}").is_ok() && writer.flush().is_ok();
                    doing.now("waiting for command");
                    let mut st = lock_unpoisoned(lock);
                    st.writing_since = None;
                    if !ok {
                        st.failed = true;
                        st.closed = true;
                        st.lines.clear();
                        return;
                    }
                }
            });
        match res {
            Ok(_) => Some(Self { shared }),
            Err(e) => {
                log::warn!("Could not start ear helper stdin thread: {e}");
                None
            }
        }
    }

    fn enqueue(&self, line: String) -> bool {
        let (lock, cv) = &*self.shared;
        let warn_dropped = {
            let mut st = lock_unpoisoned(lock);
            if st.closed || st.failed {
                return false;
            }
            let mut warn = 0usize;
            if st.lines.len() >= STDIN_QUEUE_CAP {
                st.lines.pop_front();
                st.dropped_since_warn += 1;
                st.total_dropped += 1;
                if st
                    .last_drop_warn
                    .is_none_or(|t| t.elapsed() >= DROP_WARN_INTERVAL)
                {
                    warn = st.dropped_since_warn;
                    st.dropped_since_warn = 0;
                    st.last_drop_warn = Some(Instant::now());
                }
            }
            st.lines.push_back(line);
            warn
        };
        cv.notify_one();
        if warn_dropped > 0 {
            log::warn!(
                "Ear helper control queue full (cap {STDIN_QUEUE_CAP}); dropped {} oldest.",
                lumap_core::words::count(warn_dropped, "line")
            );
        }
        true
    }

    fn is_stalled(&self, timeout: Duration) -> bool {
        let st = lock_unpoisoned(&self.shared.0);
        !st.closed && st.writing_since.is_some_and(|t| t.elapsed() >= timeout)
    }

    fn close(&self) {
        let (lock, cv) = &*self.shared;
        {
            let mut st = lock_unpoisoned(lock);
            st.closed = true;
            st.lines.clear();
        }
        cv.notify_all();
    }

    #[cfg(test)]
    fn total_dropped(&self) -> usize {
        lock_unpoisoned(&self.shared.0).total_dropped
    }
}

fn reap_child_async(
    mut child: Child,
    kill: bool,
    running: Arc<AtomicBool>,
    closing: Option<Arc<AtomicBool>>,
) {
    let fallback_running = Arc::clone(&running);
    let fallback_closing = closing.clone();
    let spawned = std::thread::Builder::new()
        .name("lumap-ears-reaper".into())
        .spawn(move || {
            if kill {
                let _ = child.kill();
            }
            let _ = child.wait();
            running.store(false, Ordering::Release);
            if let Some(c) = closing {
                c.store(false, Ordering::Release);
            }
        });
    if spawned.is_err() {
        // Never block the frame thread waiting on a child process.
        fallback_running.store(false, Ordering::Release);
        if let Some(c) = fallback_closing {
            c.store(false, Ordering::Release);
        }
    }
}

/// Shared helper returning elapsed close time in ms while a terminated helper is still alive.
pub(super) fn closing_elapsed_ms(closing: &ClosingState) -> Option<u64> {
    let mut guard = lock_unpoisoned(closing);
    match guard.as_ref() {
        Some((since, alive)) if alive.load(Ordering::Acquire) => {
            Some(u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX))
        }
        Some(_) => {
            *guard = None;
            None
        }
        None => None,
    }
}

/// True when `LUMAP_STT_CMD` is set to a shell or batch wrapper rather than a direct recogniser.
pub(super) fn env_stt_cmd_is_wrapper() -> bool {
    std::env::var("LUMAP_STT_CMD")
        .ok()
        .is_some_and(|raw| lumap_core::mic_status::looks_like_wrapper_command(&raw))
}

/// Privacy-gated background subprocess bridge (`lumap-ears` or `LUMAP_STT_CMD`).
pub struct SystemMicStt {
    child: Option<Child>,
    stdin: Option<StdinWriter>,
    tx: Option<Sender<EarEvent>>,
    rx: Option<Receiver<EarEvent>>,
    last_sent_ctrl: Option<EarControl>,
    retry_after: Option<Instant>,
    running: Arc<AtomicBool>,
    closing: ClosingState,
    stall_timeout: Duration,
    ptt_active: bool,
    availability_cache: Mutex<Option<(Option<String>, Instant, bool)>>,
}

impl Default for SystemMicStt {
    fn default() -> Self {
        Self::with_closing(Arc::default())
    }
}

impl SystemMicStt {
    pub(super) fn with_closing(closing: ClosingState) -> Self {
        Self {
            child: None,
            stdin: None,
            tx: None,
            rx: None,
            last_sent_ctrl: None,
            retry_after: None,
            running: Arc::new(AtomicBool::new(false)),
            closing,
            stall_timeout: DEFAULT_STALL_TIMEOUT,
            ptt_active: false,
            availability_cache: Mutex::new(None),
        }
    }

    /// True once an ended helper has not finished exiting after
    /// [`lumap_core::mic_status::CLOSING_GRACE_MS`].
    #[must_use]
    pub fn is_closing_slowly(&self) -> bool {
        self.closing_elapsed_ms()
            .is_some_and(|ms| ms >= lumap_core::mic_status::CLOSING_GRACE_MS)
    }

    /// Elapsed milliseconds since an ended helper was asked to stop, while it is not yet gone.
    pub(super) fn closing_elapsed_ms(&self) -> Option<u64> {
        closing_elapsed_ms(&self.closing)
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

    fn check_stall(&mut self) {
        let stalled = self
            .stdin
            .as_ref()
            .is_some_and(|w| w.is_stalled(self.stall_timeout));
        if stalled {
            if let Some(tx) = &self.tx {
                let _ = tx.send(EarEvent::Error {
                    message: MIC_STOPPED_MESSAGE.into(),
                    recoverable: true,
                });
            }
            self.stop_or_reap(true, true);
        }
    }

    fn stop_or_reap(&mut self, force: bool, stalled: bool) {
        let dead = self
            .child
            .as_mut()
            .is_some_and(|c| !matches!(c.try_wait(), Ok(None)));
        if !(force || dead) {
            return;
        }
        if let Some(stdin) = self.stdin.take() {
            stdin.close();
        }
        self.tx = None;
        self.last_sent_ctrl = None;
        let running = Arc::clone(&self.running);
        running.store(false, Ordering::Release);
        if let Some(child) = self.child.take() {
            let alive = Arc::new(AtomicBool::new(true));
            *lock_unpoisoned(&self.closing) = Some((Instant::now(), Arc::clone(&alive)));
            reap_child_async(child, force, running, Some(alive));
        }
        if stalled || (!force && dead) {
            self.retry_after = Some(Instant::now() + RETRY_COOLDOWN);
        } else if force {
            self.retry_after = None;
        }
    }

    fn attach_child(&mut self, mut ch: Child) {
        let (tx, rx) = channel();
        if let Some(o) = ch.stdout.take() {
            pipe_ear_stream(o, tx.clone(), false);
        }
        if let Some(e) = ch.stderr.take() {
            pipe_ear_stream(e, tx.clone(), true);
        }
        self.stdin = ch.stdin.take().and_then(StdinWriter::spawn);
        self.child = Some(ch);
        self.tx = Some(tx);
        self.rx = Some(rx);
        self.last_sent_ctrl = None;
        self.retry_after = None;
        self.running = Arc::new(AtomicBool::new(true));
    }

    fn enqueue_control(&mut self, ctrl: &EarControl) {
        if self.last_sent_ctrl.as_ref() != Some(ctrl) {
            if let Some(stdin) = &self.stdin {
                let line = json!({
                    "type": "control",
                    "push_to_talk": ctrl.push_to_talk,
                    "ptt_active": ctrl.ptt_active,
                    "deaf": ctrl.deaf,
                    "wake_word": ctrl.wake_word
                })
                .to_string();
                if stdin.enqueue(line) {
                    self.last_sent_ctrl = Some(ctrl.clone());
                }
            }
        }
    }

    fn spawn_and_sync(&mut self, ctrl: &EarControl) {
        if self.child.is_none() && self.retry_after.is_none_or(|t| Instant::now() >= t) {
            if let Some((prog, args)) = Self::resolve_command(ctrl.models_dir.as_deref()) {
                let mut cmd = background(&prog);
                cmd.args(&args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                match cmd.spawn() {
                    Ok(ch) => self.attach_child(ch),
                    Err(e) => {
                        self.retry_after = Some(Instant::now() + RETRY_COOLDOWN);
                        let (tx, rx) = channel();
                        let message = format!("Could not start ear helper {prog:?}: {e}");
                        let _ = tx.send(EarEvent::Error {
                            message,
                            recoverable: false,
                        });
                        self.rx = Some(rx);
                    }
                }
            }
        }
        self.enqueue_control(ctrl);
    }
}

impl Drop for SystemMicStt {
    fn drop(&mut self) {
        self.stop_or_reap(true, false);
    }
}

impl MicSttBridge for SystemMicStt {
    fn poll_events(&mut self) -> Vec<EarEvent> {
        self.check_stall();
        self.stop_or_reap(false, false);
        self.rx
            .as_ref()
            .map(|rx| std::iter::from_fn(|| rx.try_recv().ok()).collect())
            .unwrap_or_default()
    }
    fn set_push_to_talk(&mut self, active: bool) {
        self.ptt_active = active;
    }
    fn sync_control(&mut self, ctrl: &EarControl) {
        self.ptt_active = ctrl.ptt_active;
        self.check_stall();
        self.stop_or_reap(false, false);
        if ctrl.should_run {
            self.spawn_and_sync(ctrl);
        } else {
            self.stop_or_reap(true, false);
        }
    }
    fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }
    fn is_available(&self) -> bool {
        let env_cmd = std::env::var("LUMAP_STT_CMD").ok();
        {
            let cache = lock_unpoisoned(&self.availability_cache);
            if let Some((cached_env, at, ok)) = cache.as_ref() {
                if *cached_env == env_cmd && at.elapsed() < AVAILABILITY_TTL {
                    return *ok;
                }
            }
        }
        let ok = Self::resolve_command(None).is_some();
        *lock_unpoisoned(&self.availability_cache) = Some((env_cmd, Instant::now(), ok));
        ok
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::state::companion_mic::{CompanionMicHub, Editor};
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::os::{host_platform, HostPlatform};

    fn spawn_silent_helper() -> Child {
        let mut cmd = match host_platform() {
            HostPlatform::Windows => {
                let mut c = background("cmd");
                c.args(["/C", "ping -n 30 127.0.0.1 >nul"]);
                c
            }
            HostPlatform::MacOs | HostPlatform::Linux | HostPlatform::Other => {
                let mut c = background("sh");
                c.args(["-c", "sleep 30"]);
                c
            }
        };
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    struct BlockingWriter {
        gate: Arc<(Mutex<bool>, Condvar)>,
        seen: Arc<Mutex<Vec<String>>>,
        buf: String,
    }

    impl Write for BlockingWriter {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.buf.push_str(&String::from_utf8_lossy(data));
            while let Some(pos) = self.buf.find('\n') {
                let line = self.buf[..pos].to_string();
                self.buf.drain(..=pos);
                lock_unpoisoned(&self.seen).push(line);
                let (lock, cv) = &*self.gate;
                let mut open = lock_unpoisoned(lock);
                while !*open {
                    open = cv.wait(open).unwrap_or_else(PoisonError::into_inner);
                }
            }
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn stdin_queue_drops_oldest_when_full_and_never_blocks() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let writer = BlockingWriter {
            gate: Arc::clone(&gate),
            seen: Arc::clone(&seen),
            buf: String::new(),
        };
        let queue = StdinWriter::spawn(writer).unwrap();
        assert!(queue.enqueue("line-0".into()));

        // Wait until the writer thread is blocked inside the first write.
        let deadline = Instant::now() + Duration::from_secs(2);
        while lock_unpoisoned(&seen).is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(lock_unpoisoned(&seen).len(), 1);

        let total = STDIN_QUEUE_CAP + 10;
        for i in 1..=total {
            let start = Instant::now();
            assert!(queue.enqueue(format!("line-{i}")));
            assert!(
                start.elapsed() < Duration::from_millis(50),
                "enqueue blocked on line {i}"
            );
        }
        assert_eq!(queue.total_dropped(), 10);

        std::thread::sleep(Duration::from_millis(80));
        assert!(queue.is_stalled(Duration::from_millis(50)));

        // Release writer and wait for the bounded tail to drain.
        {
            let (lock, cv) = &*gate;
            *lock_unpoisoned(lock) = true;
            cv.notify_all();
        }
        let drain_deadline = Instant::now() + Duration::from_secs(2);
        while lock_unpoisoned(&seen).len() < STDIN_QUEUE_CAP + 1 && Instant::now() < drain_deadline
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        let got = lock_unpoisoned(&seen).clone();
        assert_eq!(got.first().map(String::as_str), Some("line-0"));
        assert_eq!(got.get(1).map(String::as_str), Some("line-11"));
        assert_eq!(
            got.last().map(String::as_str),
            Some(format!("line-{total}").as_str())
        );
        queue.close();
    }

    #[test]
    fn silent_helper_never_holds_frame_and_reports_plain_stop_notice() {
        let mut stt = SystemMicStt::default();
        stt.stall_timeout = Duration::from_millis(150);
        stt.attach_child(spawn_silent_helper());
        assert!(stt.is_running());

        let pad = "x".repeat(2048);
        for i in 0..(STDIN_QUEUE_CAP + 40) {
            let start = Instant::now();
            stt.sync_control(&EarControl {
                should_run: true,
                push_to_talk: true,
                ptt_active: i % 2 == 0,
                deaf: false,
                wake_word: format!("{pad}-{i}"),
                models_dir: None,
            });
            assert!(
                start.elapsed() < Duration::from_millis(50),
                "sync_control blocked on iteration {i}"
            );
        }

        let mut error_seen = None;
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            for ev in stt.poll_events() {
                if let EarEvent::Error {
                    message,
                    recoverable,
                } = ev
                {
                    error_seen = Some((message, recoverable));
                }
            }
            if error_seen.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            error_seen,
            Some((MIC_STOPPED_MESSAGE.to_string(), true)),
            "expected calm plain-English notice after stall timeout"
        );
        assert!(!stt.is_running());
        assert!(stt.retry_after.is_some());

        // Drop returns immediately even while the reaper thread terminates the child.
        let drop_start = Instant::now();
        drop(stt);
        assert!(drop_start.elapsed() < Duration::from_millis(50));
    }

    #[test]
    fn stall_notice_reaches_editor_ears_snapshot_without_blocking_poll() {
        let mut ed = Editor::new(demo_project(), None);
        ed.project.companion.enabled = true;
        ed.project.companion.mic.enabled = true;
        ed.project.companion.mic.muted = false;
        ed.project.companion.speak_audio = false;

        let mut stt = SystemMicStt::default();
        stt.stall_timeout = Duration::from_millis(120);
        stt.attach_child(spawn_silent_helper());
        let pad = "w".repeat(2048);
        for i in 0..(STDIN_QUEUE_CAP + 30) {
            stt.sync_control(&EarControl {
                should_run: true,
                push_to_talk: true,
                ptt_active: i % 2 == 0,
                deaf: false,
                wake_word: format!("{pad}-{i}"),
                models_dir: None,
            });
        }

        let mut hub = CompanionMicHub::default();
        hub.set_bridge(Box::new(stt));
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            let t = Instant::now();
            let _ = ed.poll_companion_mic(&mut hub);
            assert!(t.elapsed() < Duration::from_millis(50));
            if ed.ears_snapshot().error.as_deref() == Some(MIC_STOPPED_MESSAGE) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            ed.ears_snapshot().error.as_deref(),
            Some(MIC_STOPPED_MESSAGE)
        );
    }

    #[test]
    fn lingering_helper_reports_closing_after_grace_before_20s() {
        let alive = Arc::new(AtomicBool::new(true));
        let closing: ClosingState =
            Arc::new(Mutex::new(Some((Instant::now(), Arc::clone(&alive)))));
        let stt = SystemMicStt::with_closing(Arc::clone(&closing));
        // Before 500 ms grace: silent (no flicker on a fast close).
        assert!(!stt.is_closing_slowly());

        // Past 500 ms grace (well under 20 s) while helper has not exited: reported closing.
        *lock_unpoisoned(&closing) = Some((
            Instant::now()
                .checked_sub(Duration::from_millis(600))
                .unwrap(),
            Arc::clone(&alive),
        ));
        assert!(stt.is_closing_slowly());

        let mut ed = Editor::new(demo_project(), None);
        ed.project.companion.enabled = true;
        ed.project.companion.mic.enabled = true;
        ed.project.companion.mic.muted = true;
        let mut hub = CompanionMicHub {
            sys_closing: Arc::clone(&closing),
            ..CompanionMicHub::default()
        };
        hub.set_bridge(Box::new(stt));
        let _ = ed.poll_companion_mic(&mut hub);
        assert!(ed.ears_mic_closing());

        // Once the reaper confirms exit, the closing notice clears immediately.
        alive.store(false, Ordering::Release);
        let _ = ed.poll_companion_mic(&mut hub);
        assert!(!ed.ears_mic_closing());
    }
}
