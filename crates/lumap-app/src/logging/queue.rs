//! Lines on their way to the disk: a bounded queue the frame loop never waits on, and the
//! thread that empties it.
//!
//! Whoever logs builds its line and leaves it in the queue; when the queue is full the line is
//! dropped and counted, and the count is written once the writer has caught up. The writer
//! flushes at every warning or error and at least once a second, so a process that is killed
//! loses about a second of calm lines at most. A panic and a hang do not go through the queue:
//! they ask it to empty itself, then write and flush on their own thread ([`Sink`] is shared for
//! that).
//!
//! The terminal gets its copy last and from a thread of its own ([`Mirror`]): a parent that
//! pipes stderr and never reads it, or a closed stderr, must never hold up or kill the writing
//! of the files. When the terminal falls behind, its lines are dropped, never the files'.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Lines that may wait for the writer before any is dropped.
pub const CAPACITY: usize = 4096;
/// Calm lines reach the disk at least this often.
pub const FLUSH_EVERY: Duration = Duration::from_secs(1);
/// How often the writer looks up when nothing arrives.
const TICK: Duration = Duration::from_millis(250);
/// Lines that may wait for the terminal before its copy of them is dropped.
const MIRROR_CAPACITY: usize = 1024;

/// What travels to the terminal's thread.
enum Shown {
    /// A text line.
    Line(String),
    /// Answer once every line before this is on stderr.
    Flush(SyncSender<()>),
}

/// The copy of the text lines a terminal shows, written to stderr by a thread of its own so
/// that nobody who logs, and no lock, ever waits for a terminal.
#[derive(Debug, Clone)]
pub struct Mirror {
    tx: SyncSender<Shown>,
}

impl Mirror {
    /// A mirror to stderr, with its thread; none when the thread cannot start.
    pub fn to_stderr() -> Option<Self> {
        Self::to(|| std::io::stderr().lock())
    }

    /// A mirror to what `out` opens each time, with its thread.
    fn to<W: Write>(out: impl Fn() -> W + Send + 'static) -> Option<Self> {
        let (tx, rx) = sync_channel::<Shown>(MIRROR_CAPACITY);
        std::thread::Builder::new()
            .name("lumap-log-mirror".into())
            .spawn(move || {
                for shown in rx {
                    match shown {
                        // A closed or broken stderr is not worth a word, and never a panic.
                        Shown::Line(line) => {
                            let _ = writeln!(out(), "{line}");
                        }
                        Shown::Flush(ack) => {
                            let _ = out().flush();
                            let _ = ack.try_send(());
                        }
                    }
                }
            })
            .ok()?;
        Some(Self { tx })
    }

    /// Leaves a line for the terminal, never waiting: dropped when the terminal is behind.
    fn show(&self, line: &str) {
        let _ = self.tx.try_send(Shown::Line(line.to_string()));
    }

    /// Waits up to `wait` for the terminal to have shown every line left for it.
    pub fn flush(&self, wait: Duration) -> bool {
        let (ack, done) = sync_channel(1);
        self.tx.try_send(Shown::Flush(ack)).is_ok() && done.recv_timeout(wait).is_ok()
    }
}

/// What travels through the queue.
#[derive(Debug)]
pub enum Msg {
    /// One event: its text line (none for an event that only the JSON file keeps), its JSON
    /// line, and whether it must reach the disk at once.
    Line {
        /// For the text file and the terminal.
        text: Option<String>,
        /// For the JSON file.
        json: String,
        /// A warning or an error.
        urgent: bool,
    },
    /// Write everything before this, flush, and answer.
    Flush(SyncSender<()>),
}

/// The sending end.
#[derive(Debug, Clone)]
pub struct Queue {
    tx: SyncSender<Msg>,
    dropped: Arc<AtomicU64>,
}

impl Queue {
    /// A queue of `capacity` lines and its receiving end.
    pub fn new(capacity: usize) -> (Self, Receiver<Msg>) {
        let (tx, rx) = sync_channel(capacity);
        (
            Self {
                tx,
                dropped: Arc::default(),
            },
            rx,
        )
    }

    /// Leaves a line for the writer, never waiting: false when it was dropped (and counted).
    pub fn push(&self, msg: Msg) -> bool {
        match self.tx.try_send(msg) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// Asks the writer to write and flush everything queued, and waits up to `wait` for it.
    /// False when the queue is full, the writer is gone or it did not answer in time.
    pub fn flush(&self, wait: Duration) -> bool {
        let (ack, done) = sync_channel(1);
        self.tx.try_send(Msg::Flush(ack)).is_ok() && done.recv_timeout(wait).is_ok()
    }

    /// The count of dropped lines, shared with the [`Sink`].
    pub fn dropped(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.dropped)
    }
}

/// Makes the text and JSON line that says `n` lines were dropped.
pub type DroppedLine = Box<dyn Fn(u64) -> (String, String) + Send>;

/// Where lines end up: the text file, the JSON file and the terminal.
pub struct Sink {
    text: Option<Box<dyn Write + Send>>,
    json: Option<Box<dyn Write + Send>>,
    /// Lines are shown on stderr too, as a terminal expects.
    mirror: Option<Mirror>,
    dirty: bool,
    flushed: Option<Instant>,
    dropped: Arc<AtomicU64>,
    dropped_line: DroppedLine,
}

impl std::fmt::Debug for Sink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sink")
            .field("text", &self.text.is_some())
            .field("json", &self.json.is_some())
            .field("dirty", &self.dirty)
            .finish_non_exhaustive()
    }
}

impl Sink {
    /// A sink over the two files (either may be missing).
    pub fn new(
        text: Option<Box<dyn Write + Send>>,
        json: Option<Box<dyn Write + Send>>,
        mirror: Option<Mirror>,
        dropped: Arc<AtomicU64>,
        dropped_line: DroppedLine,
    ) -> Self {
        Self {
            text,
            json,
            mirror,
            dirty: false,
            flushed: None,
            dropped,
            dropped_line,
        }
    }

    /// Writes one event at `now`. An urgent one is flushed at once, and so is any line once
    /// [`FLUSH_EVERY`] has passed since the last flush. Lines dropped before it are owned up
    /// to first.
    pub fn write(&mut self, text: Option<&str>, json: &str, urgent: bool, now: Instant) {
        let lost = self.dropped.swap(0, Ordering::Relaxed);
        if lost > 0 {
            let (text, json) = (self.dropped_line)(lost);
            self.put(Some(&text), &json);
            self.flush(now);
        }
        self.put(text, json);
        if urgent {
            self.flush(now);
        } else {
            self.tick(now);
        }
    }

    /// The files first; the terminal's copy is only handed on, never waited for.
    fn put(&mut self, text: Option<&str>, json: &str) {
        if let (Some(text), Some(f)) = (text, self.text.as_mut()) {
            let _ = writeln!(f, "{text}");
        }
        if let Some(f) = self.json.as_mut() {
            let _ = writeln!(f, "{json}");
        }
        self.dirty = true;
        if let (Some(text), Some(mirror)) = (text, &self.mirror) {
            mirror.show(text);
        }
    }

    /// The terminal's copy, when lines are shown there.
    #[cfg(test)]
    pub fn mirror(&self) -> Option<&Mirror> {
        self.mirror.as_ref()
    }

    /// Flushes when something is waiting and the last flush is [`FLUSH_EVERY`] old.
    pub fn tick(&mut self, now: Instant) {
        let due = self
            .flushed
            .is_none_or(|at| now.saturating_duration_since(at) >= FLUSH_EVERY);
        if self.dirty && due {
            self.flush(now);
        }
    }

    /// Everything written so far reaches the disk.
    pub fn flush(&mut self, now: Instant) {
        if let Some(f) = self.text.as_mut() {
            let _ = f.flush();
        }
        if let Some(f) = self.json.as_mut() {
            let _ = f.flush();
        }
        self.dirty = false;
        self.flushed = Some(now);
    }
}

/// Locks a sink that a panicking thread may have poisoned: it still holds the files.
pub fn lock(sink: &Mutex<Sink>) -> std::sync::MutexGuard<'_, Sink> {
    sink.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Empties the queue into the sink until every sender is gone.
pub fn run(rx: &Receiver<Msg>, sink: &Mutex<Sink>) {
    loop {
        match rx.recv_timeout(TICK) {
            Ok(Msg::Line { text, json, urgent }) => {
                lock(sink).write(text.as_deref(), &json, urgent, Instant::now());
            }
            Ok(Msg::Flush(ack)) => {
                lock(sink).flush(Instant::now());
                let _ = ack.try_send(());
            }
            Err(RecvTimeoutError::Timeout) => lock(sink).tick(Instant::now()),
            Err(RecvTimeoutError::Disconnected) => {
                lock(sink).flush(Instant::now());
                return;
            }
        }
    }
}

/// Starts the writer thread.
pub fn spawn(rx: Receiver<Msg>, sink: Arc<Mutex<Sink>>) {
    let _ = std::thread::Builder::new()
        .name("lumap-log".into())
        .spawn(move || {
            let _doing = lumap_core::flight::thread("log writer", "writing the log");
            run(&rx, &sink);
        });
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A file that keeps what was written and counts the flushes.
    #[derive(Debug, Clone, Default)]
    pub struct Paper {
        pub written: Arc<Mutex<Vec<u8>>>,
        pub flushes: Arc<AtomicU64>,
    }

    impl Paper {
        pub fn text(&self) -> String {
            let bytes = self.written.lock().unwrap_or_else(PoisonError::into_inner);
            String::from_utf8_lossy(&bytes).into_owned()
        }

        pub fn flushes(&self) -> u64 {
            self.flushes.load(Ordering::Relaxed)
        }
    }

    impl Write for Paper {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.flushes.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    fn sink(queue: &Queue) -> (Sink, Paper, Paper) {
        let (text, json) = (Paper::default(), Paper::default());
        let sink = Sink::new(
            Some(Box::new(text.clone())),
            Some(Box::new(json.clone())),
            None,
            queue.dropped(),
            Box::new(|n| (format!("dropped {n}"), format!("{{\"dropped\":{n}}}"))),
        );
        (sink, text, json)
    }

    fn line(n: usize) -> Msg {
        Msg::Line {
            text: Some(format!("text {n}")),
            json: format!("{{\"n\":{n}}}"),
            urgent: false,
        }
    }

    #[test]
    fn a_full_queue_drops_and_counts_and_never_holds_the_caller() {
        // Nobody reads the queue: the writer is blocked.
        let (queue, rx) = Queue::new(4);
        let kept = (0..10).filter(|n| queue.push(line(*n))).count();
        assert_eq!(kept, 4, "the caller came back every time");
        assert_eq!(queue.dropped().load(Ordering::Relaxed), 6);
        assert!(!queue.flush(Duration::ZERO), "no room to ask for a flush");
        // The writer comes back: it writes what waited and owns up to the rest, once.
        let (mut sink, text, json) = sink(&queue);
        let now = Instant::now();
        while let Ok(Msg::Line { text, json, urgent }) = rx.try_recv() {
            sink.write(text.as_deref(), &json, urgent, now);
        }
        assert_eq!(
            text.text(),
            "dropped 6\ntext 0\ntext 1\ntext 2\ntext 3\n",
            "the count is written before the first line after the gap"
        );
        assert_eq!(
            json.text(),
            "{\"dropped\":6}\n{\"n\":0}\n{\"n\":1}\n{\"n\":2}\n{\"n\":3}\n"
        );
        assert_eq!(queue.dropped().load(Ordering::Relaxed), 0);
        assert!(queue.push(line(4)), "there is room again");
    }

    #[test]
    fn warnings_flush_at_once_and_calm_lines_within_a_second() {
        let (queue, _rx) = Queue::new(4);
        let (mut sink, text, json) = sink(&queue);
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        sink.write(Some("a"), "{}", false, at(0));
        assert_eq!(text.flushes(), 1, "the first line starts the clock");
        sink.write(Some("b"), "{}", false, at(300));
        sink.write(Some("c"), "{}", false, at(900));
        assert_eq!(text.flushes(), 1, "calm lines wait");
        sink.tick(at(950));
        assert_eq!(text.flushes(), 1);
        sink.tick(at(1000));
        assert_eq!((text.flushes(), json.flushes()), (2, 2), "a second is up");
        sink.tick(at(5000));
        assert_eq!(text.flushes(), 2, "nothing new, nothing to flush");
        sink.write(Some("d"), "{}", true, at(5100));
        assert_eq!(text.flushes(), 3, "a warning is flushed at once");
        // An event the text file does not keep still reaches the JSON file.
        sink.write(None, "{\"event\":\"heartbeat\"}", false, at(5200));
        assert_eq!(text.text(), "a\nb\nc\nd\n");
        assert!(json.text().ends_with("{\"event\":\"heartbeat\"}\n"));
    }

    /// A terminal whose reader never reads: every write waits until the test lets go.
    struct Stuck(Arc<Mutex<()>>);

    impl Write for Stuck {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            drop(self.0.lock().unwrap_or_else(PoisonError::into_inner));
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A terminal that is closed: every write fails.
    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn a_terminal_that_never_reads_or_is_closed_never_holds_up_the_files() {
        let held = Arc::new(Mutex::new(()));
        let gate = held.lock().unwrap_or_else(PoisonError::into_inner);
        let stuck = {
            let held = Arc::clone(&held);
            Mirror::to(move || Stuck(Arc::clone(&held)))
        };
        let (queue, _rx) = Queue::new(4);
        let (text, json) = (Paper::default(), Paper::default());
        let mut sink = Sink::new(
            Some(Box::new(text.clone())),
            Some(Box::new(json.clone())),
            stuck,
            queue.dropped(),
            Box::new(|n| (format!("dropped {n}"), String::new())),
        );
        // Far more lines than the terminal can hold while it does not read: each call comes
        // back, and every line is in the files, flushed when it is urgent.
        let now = Instant::now();
        for n in 0..(MIRROR_CAPACITY * 2) {
            sink.write(Some(&format!("line {n}")), "{}", n % 100 == 0, now);
        }
        sink.flush(now);
        assert_eq!(text.text().lines().count(), MIRROR_CAPACITY * 2);
        assert_eq!(json.text().lines().count(), MIRROR_CAPACITY * 2);
        assert!(sink.mirror().is_some_and(|m| !m.flush(Duration::ZERO)));
        drop(gate);
        // A closed terminal: the writes fail quietly, nothing panics, the files go on.
        let mut closed = Sink::new(
            Some(Box::new(text.clone())),
            None,
            Mirror::to(|| Closed),
            queue.dropped(),
            Box::new(|n| (format!("dropped {n}"), String::new())),
        );
        closed.write(Some("after the terminal closed"), "{}", true, now);
        assert!(closed
            .mirror()
            .is_some_and(|m| m.flush(Duration::from_secs(30))));
        assert!(text.text().ends_with("after the terminal closed\n"));
    }

    #[test]
    fn the_writer_thread_answers_a_flush_and_stops_with_its_senders() {
        let (queue, rx) = Queue::new(8);
        let (sink, text, _json) = sink(&queue);
        let sink = Arc::new(Mutex::new(sink));
        let writer = {
            let sink = Arc::clone(&sink);
            std::thread::spawn(move || run(&rx, &sink))
        };
        assert!(queue.push(line(1)));
        assert!(queue.flush(Duration::from_secs(30)));
        assert_eq!(text.text(), "text 1\n");
        assert!(queue.push(line(2)));
        drop(queue);
        assert!(writer.join().is_ok());
        assert_eq!(text.text(), "text 1\ntext 2\n");
        assert!(text.flushes() >= 2);
    }
}
