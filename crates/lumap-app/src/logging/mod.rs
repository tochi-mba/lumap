//! Where lumap's log lines go: stderr (as a terminal shows them), two files per run under the
//! app's local data folder (`%LOCALAPPDATA%\lumap\logs` on Windows), and a ring of recent lines
//! that the lab harness serves at `GET /lab/logs`. This is lumap's flight recorder: see
//! `docs/developers/logs.md` and `docs/adr/0014-flight-recorder.md`.
//!
//! Each run writes `lumap-<run>.log`, text for a person, and `lumap-<run>.jsonl`, the same
//! events as one JSON object a line with fixed fields ([`mod@line`]). An event is a `log::` call
//! with an `event` key from `lumap_core::flight`; a call without one is the event `log`.
//! Lines travel through a bounded queue to a writer thread ([`queue`]), so logging never holds
//! up a frame. A panic, a hang and the end of a run are written and flushed on the thread that
//! reports them, before the process can die. [`runs`] names the files, finds a run that died
//! and prunes the old ones; [`why`] reads a run back and says how it ended. A long run's
//! files stop at a size ([`capped`]): the start and the newest lines are kept, the middle is
//! dropped and says so, and [`stitch`] reads them back as one.
//!
//! The level per module comes from `LUMAP_LOG` in the usual `env_logger` form,
//! for example `info,lumap::editor::scan=trace`. Without it, lumap's own modules log at
//! debug and everything else at info, with the chatty GPU crates at warn. `LUMAP_LOG_DIR` puts
//! the files in another folder (tests use it).

#[cfg(test)]
mod cap_tests;
pub mod capped;
mod filter;
pub mod line;
pub mod machine;
pub mod queue;
pub mod read;
pub mod report;
pub mod runs;
pub mod stitch;
pub mod why;
#[cfg(test)]
pub mod why_tests;

use capped::Capped;
pub use filter::Filter;
use filter::DEFAULT_FILTER;
use line::Entry;
use log::{Level, Log, Metadata, Record};
use lumap_core::flight;
use queue::{Msg, Queue, Sink};
use serde_json::Value;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Runs kept: the newest ones (and, on top, the newest that died: [`runs::KEEP_DIED`]).
pub const KEEP_FILES: usize = 20;
/// Recent lines kept in memory for the lab.
const RING: usize = 5000;
/// How long a panic or a hang waits for the writer thread before it writes by itself.
const WAIT_FOR_WRITER: Duration = Duration::from_secs(1);
/// How long a flush (the end of a run, a panic) waits for the terminal to show what it was
/// left: the files are written by then, and a terminal nobody reads must not hold up the end.
const WAIT_FOR_TERMINAL: Duration = Duration::from_millis(250);
/// Events written and flushed on the thread that reports them: the process may not live to
/// see the queue emptied.
const AT_ONCE: [&str; 5] = [
    flight::RUN_PANIC,
    flight::RUN_HANG,
    flight::RUN_HANG_ENDED,
    flight::RUN_RESTARTING,
    flight::RUN_ENDED,
];
/// Events only the JSON file keeps: a line a second would bury the text a person reads.
const JSON_ONLY: [&str; 1] = [flight::HEARTBEAT];
/// Events the JSON file keeps whatever `LUMAP_LOG` says: how a run ended is read from them, so
/// a quiet filter must not make a clean run look killed. The filter still decides whether they
/// also reach the text file and the terminal. All are at info or more severe.
const ALWAYS: [&str; 12] = [
    flight::RUN_STARTED,
    flight::RUN_MACHINE,
    flight::RUN_GPU,
    flight::RUN_PREVIOUS_ENDED_UNCLEAN,
    flight::RUN_PANIC,
    flight::RUN_HANG,
    flight::RUN_HANG_ENDED,
    flight::RUN_RESTARTING,
    flight::RUN_ENDED,
    flight::SHOW_OPENED,
    flight::SHOW_STARTED,
    flight::SHOW_ENDED,
];
/// The least severe level an [`ALWAYS`] event is logged at: whatever the filter, calls at
/// this level must reach the logger for it to see them.
const ALWAYS_AT: log::LevelFilter = log::LevelFilter::Info;

static RECENT: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
static FILE: OnceLock<PathBuf> = OnceLock::new();
static STATE: OnceLock<Arc<State>> = OnceLock::new();
/// The frame the app is in.
static FRAME: AtomicU64 = AtomicU64::new(0);

/// A folder a test reads and writes its logs in, in place of the person's own.
static TEST_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Points [`dir`] at `folder` for a test (none to end it).
#[cfg(test)]
pub fn use_dir(folder: Option<PathBuf>) {
    *TEST_DIR.lock().unwrap_or_else(PoisonError::into_inner) = folder;
}

/// The folder log files go in: `LUMAP_LOG_DIR` when set, else the app's local data folder.
pub fn dir() -> Option<PathBuf> {
    if let Some(folder) = TEST_DIR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
    {
        return Some(folder);
    }
    std::env::var_os("LUMAP_LOG_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| lumap_session::folders::local_data_dir().map(|d| d.join("lumap").join("logs")))
}

/// This run's text file, once logging started and the file could be made.
pub fn current_file() -> Option<&'static Path> {
    FILE.get().map(PathBuf::as_path)
}

/// This run's id, once logging started.
pub fn current_run() -> Option<&'static str> {
    STATE.get().map(|s| s.run.as_str())
}

/// A new frame begins: every event from here on carries its number.
pub fn next_frame() -> u64 {
    FRAME.fetch_add(1, Ordering::Relaxed) + 1
}

/// How many lines were dropped and not yet owned up to in the file.
pub fn dropped() -> u64 {
    STATE
        .get()
        .map_or(0, |s| s.queue.dropped().load(Ordering::Relaxed))
}

/// What a run shares between whoever logs and the writer thread.
struct State {
    run: String,
    start: Instant,
    queue: Queue,
    sink: Arc<Mutex<Sink>>,
    /// The terminal's copy, when lines are shown there.
    mirror: Option<queue::Mirror>,
    /// This run's marker, held locked while it runs.
    marker: Mutex<Option<(File, PathBuf)>>,
    /// Where the marker goes once the run has really started.
    marker_path: Option<PathBuf>,
    /// Runs found dead when this one opened its files.
    dead: Mutex<Vec<runs::Run>>,
}

impl State {
    fn entry(&self, level: Level, target: &str, event: &str, msg: String) -> Entry {
        Entry {
            time: SystemTime::now(),
            ms: self.start.elapsed().as_millis() as u64,
            frame: FRAME.load(Ordering::Relaxed),
            level,
            target: target.to_string(),
            thread: std::thread::current().name().unwrap_or("-").to_string(),
            event: event.to_string(),
            msg,
            kv: Vec::new(),
        }
    }

    /// Sends an event on its way: through the queue, or straight to the disk when it is one
    /// that may be the run's last. `json_only` keeps it out of the text file, the terminal and
    /// the lab's ring (an [`ALWAYS`] event the filter turned away).
    fn submit(&self, entry: &Entry, json_only: bool) {
        let text = (!json_only && !JSON_ONLY.contains(&entry.event.as_str())).then(|| entry.text());
        if let Some(text) = &text {
            remember(text.clone());
        }
        let json = entry.json(&self.run);
        if AT_ONCE.contains(&entry.event.as_str()) {
            self.write_now(text.as_deref(), &json);
        } else {
            self.queue.push(Msg::Line {
                text,
                json,
                urgent: entry.level <= Level::Warn,
            });
        }
    }

    /// Writes and flushes on the calling thread, after what was queued before it.
    fn write_now(&self, text: Option<&str>, json: &str) {
        let on_writer = std::thread::current().name() == Some("lumap-log");
        if !on_writer {
            self.queue.flush(WAIT_FOR_WRITER);
        }
        if let Some(mut sink) = self.sink_soon(WAIT_FOR_WRITER) {
            sink.write(text, json, true, Instant::now());
        }
    }

    /// The sink, unless the writer thread holds it for longer than `wait` (a disk that hangs
    /// must not hang the thread that reports a hang).
    fn sink_soon(&self, wait: Duration) -> Option<std::sync::MutexGuard<'_, Sink>> {
        let asked = Instant::now();
        loop {
            match self.sink.try_lock() {
                Ok(sink) => return Some(sink),
                Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => {
                    if asked.elapsed() >= wait {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }

    fn flush(&self) {
        if !self.queue.flush(WAIT_FOR_WRITER) {
            if let Some(mut sink) = self.sink_soon(WAIT_FOR_WRITER) {
                sink.flush(Instant::now());
            }
        }
        if let Some(mirror) = &self.mirror {
            mirror.flush(WAIT_FOR_TERMINAL);
        }
    }
}

/// Keeps a text line in the ring the lab reads.
fn remember(line: String) {
    let ring = RECENT.get_or_init(|| Mutex::new(VecDeque::with_capacity(RING)));
    let mut ring = ring.lock().unwrap_or_else(PoisonError::into_inner);
    if ring.len() == RING {
        ring.pop_front();
    }
    ring.push_back(line);
}

/// True when lumap was started to read logs (`lumap logs ...`): such a run writes none of its
/// own, so asking why the last run failed never changes which run is the last.
fn reads_logs(mut args: impl Iterator<Item = String>) -> bool {
    args.nth(1).is_some_and(|a| a == "logs")
}

/// Starts logging for this run: the filter, the two files (old runs pruned), the writer thread
/// and the panic hook. Returns the text file's path. Safe to call once; later calls change
/// nothing.
pub fn init() -> Option<PathBuf> {
    // Use a lumap-specific switch. A machine-wide RUST_LOG (often `warn` for development
    // tools) must not silently turn off the diagnostic history users rely on after a failure.
    let spec = std::env::var("LUMAP_LOG").unwrap_or_else(|_| DEFAULT_FILTER.to_string());
    let filter = Filter::parse(&spec);
    let max = filter.max();
    let folder = if reads_logs(std::env::args()) {
        None
    } else {
        dir()
    };
    let dead = folder
        .as_deref()
        .map(|d| runs::settle(d, ""))
        .unwrap_or_default();
    let opened = folder.as_deref().and_then(open_file);
    let run = opened
        .as_ref()
        .and_then(|(_, p)| run_of(p))
        .unwrap_or_else(|| runs::id(SystemTime::now(), std::process::id()));
    let begun = Instant::now();
    let json = opened.as_ref().and_then(|(_, p)| {
        let path = runs::json_beside(p);
        let file = File::create(&path).ok()?;
        Some(Capped::run_file(
            boxed(file),
            &path,
            &run,
            capped::JSON,
            true,
            begun,
        ))
    });
    let path = opened.as_ref().map(|(_, p)| p.clone());
    let text =
        opened.map(|(f, p)| Capped::run_file(boxed(f), &p, &run, capped::TEXT, false, begun));
    let state = Arc::new(start(
        run,
        text,
        json,
        true,
        path.as_deref().map(runs::marker_beside),
        dead,
    ));
    let logger = Logger {
        filter,
        state: Arc::clone(&state),
    };
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        return None;
    }
    // The filter's own level, but never quieter than the events the JSON file always keeps.
    log::set_max_level(max.max(ALWAYS_AT));
    let _ = STATE.set(state);
    if let Some(p) = &path {
        let _ = FILE.set(p.clone());
    }
    install_panic_hook();
    path
}

fn boxed(file: File) -> Box<dyn Write + Send> {
    Box::new(BufWriter::new(file))
}

/// The run id in a text file's name.
fn run_of(text: &Path) -> Option<String> {
    text.file_stem()?
        .to_str()?
        .strip_prefix("lumap-")
        .map(str::to_string)
}

/// The shared state of a run that writes to `text` and `json`, and its writer thread.
fn start(
    run: String,
    text: Option<Capped>,
    json: Option<Capped>,
    mirror: bool,
    marker_path: Option<PathBuf>,
    dead: Vec<runs::Run>,
) -> State {
    let (queue, rx) = Queue::new(queue::CAPACITY);
    let begun = Instant::now();
    let dropped_run = run.clone();
    let dropped_line: queue::DroppedLine = Box::new(move |n| {
        let entry = Entry {
            time: SystemTime::now(),
            ms: begun.elapsed().as_millis() as u64,
            frame: FRAME.load(Ordering::Relaxed),
            level: Level::Warn,
            target: "lumap::logging".into(),
            thread: "lumap-log".into(),
            event: flight::LOG_DROPPED.into(),
            msg: format!("{n} log lines were dropped: the writer could not keep up"),
            kv: vec![("dropped".into(), Value::from(n))],
        };
        (entry.text(), entry.json(&dropped_run))
    });
    let mirror = if mirror {
        queue::Mirror::to_stderr()
    } else {
        None
    };
    let sink = Arc::new(Mutex::new(Sink::new(
        text,
        json,
        mirror.clone(),
        queue.dropped(),
        dropped_line,
    )));
    queue::spawn(rx, Arc::clone(&sink));
    State {
        run,
        start: begun,
        queue,
        sink,
        mirror,
        marker: Mutex::new(None),
        marker_path,
        dead: Mutex::new(dead),
    }
}

/// What the run was started to do, for its first event.
#[derive(Debug, Clone, Copy)]
pub struct Started<'a> {
    /// `editor`, `show`, or the name of a command such as `render`.
    pub kind: &'a str,
    /// Processors this run may use.
    pub cpus: usize,
}

/// The run has really started (its arguments made sense): marks it as running, says which
/// earlier runs died, and writes `run.started`.
pub fn started(what: &Started<'_>) {
    let Some(state) = STATE.get() else {
        return;
    };
    if let Some(marker) = &state.marker_path {
        if let Some(file) = runs::mark_running(marker) {
            *state.marker.lock().unwrap_or_else(PoisonError::into_inner) =
                Some((file, marker.clone()));
        }
    }
    let dead = std::mem::take(&mut *state.dead.lock().unwrap_or_else(PoisonError::into_inner));
    for run in dead {
        let name = |p: &Option<PathBuf>| {
            p.as_deref()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        log::warn!(
            target: "lumap::logging",
            event = flight::RUN_PREVIOUS_ENDED_UNCLEAN,
            previous_run = run.id.as_str(),
            text_file = name(&run.text),
            json_file = name(&run.json);
            "the run {} did not end the way it should: it crashed, hung or was killed; its \
             files are kept (`lumap logs why --run {}` says what they show)",
            run.id,
            run.id
        );
    }
    log::info!(
        target: "lumap::logging",
        event = flight::RUN_STARTED,
        version = env!("CARGO_PKG_VERSION"),
        kind = what.kind,
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        cpus = what.cpus,
        pid = std::process::id(),
        debug_build = cfg!(debug_assertions);
        "lumap {} ({}) on {} {}, {} processors",
        env!("CARGO_PKG_VERSION"),
        what.kind,
        std::env::consts::OS,
        std::env::consts::ARCH,
        what.cpus
    );
}

/// The run ends the way it should: writes `run.ended` (flushed before this returns) and takes
/// the marker away. `error` is what went wrong, when the run ends by saying so.
pub fn ended(error: Option<&str>) {
    let Some(state) = STATE.get() else {
        return;
    };
    let lasted = state.start.elapsed().as_millis() as u64;
    match error {
        None => log::info!(
            target: "lumap::logging",
            event = flight::RUN_ENDED,
            ok = true,
            lasted_ms = lasted;
            "lumap ended"
        ),
        Some(error) => log::warn!(
            target: "lumap::logging",
            event = flight::RUN_ENDED,
            ok = false,
            lasted_ms = lasted;
            "lumap ended with an error: {error}"
        ),
    }
    state.flush();
    let held = state
        .marker
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .map(|(file, _)| file);
    if let Some(marker) = &state.marker_path {
        runs::end(marker, held);
    }
}

/// The most recent `lines` lines at `level` or more severe, containing `contains` when given
/// (case-insensitive), oldest first.
pub fn recent(lines: usize, level: Level, contains: Option<&str>) -> Vec<String> {
    let needle = contains.map(str::to_lowercase);
    let Some(ring) = RECENT.get() else {
        return Vec::new();
    };
    let ring = ring.lock().unwrap_or_else(PoisonError::into_inner);
    let mut out: Vec<String> = ring
        .iter()
        .rev()
        .filter(|l| line_level(l).is_some_and(|lv| lv <= level))
        .filter(|l| needle.as_ref().is_none_or(|n| l.to_lowercase().contains(n)))
        .take(lines)
        .cloned()
        .collect();
    out.reverse();
    out
}

/// A line's level, read back from its text.
fn line_level(line: &str) -> Option<Level> {
    let word = line.split_whitespace().nth(1)?;
    word.parse().ok()
}

fn open_file(dir: &Path) -> Option<(File, PathBuf)> {
    std::fs::create_dir_all(dir).ok()?;
    prune(dir, KEEP_FILES.saturating_sub(1));
    let run = runs::id(SystemTime::now(), std::process::id());
    let path = runs::path(dir, &run, "log");
    File::create(&path).ok().map(|f| (f, path))
}

/// Deletes the oldest runs' files so at most `keep` runs remain, not counting the runs that
/// died and are kept for the asking (see [`runs::prune`]), then more of the oldest while every
/// run's files hold more than leaves room for a run that grows to its cap ([`runs::cap_total`]).
pub fn prune(dir: &Path, keep: usize) {
    runs::prune(dir, keep, runs::KEEP_DIED);
    runs::cap_total(dir, capped::TOTAL_MOST - capped::RUN_MOST, runs::KEEP_DIED);
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let place = info
            .location()
            .map(|l| format!("{}:{}", file_name_of(l.file()), l.line()))
            .unwrap_or_default();
        // `run.panic` is written and flushed here, on this thread, before the process dies.
        log::error!(
            target: "lumap::panic",
            event = flight::RUN_PANIC,
            panicked_thread = name,
            place = place.as_str(),
            threads = flight::threads_line(&flight::threads(Instant::now()));
            "thread '{name}' panicked: {info}\n{backtrace}"
        );
        log::logger().flush();
        crate::recover::after_panic(info.location().map(std::panic::Location::file));
        previous(info);
    }));
}

/// The arguments lumap was started with, as the log may keep them: a path as its file name
/// (a whole path names the person), and whatever follows `--token` not at all.
pub fn safe_args(args: impl Iterator<Item = String>) -> Vec<String> {
    let mut secret_next = false;
    args.map(|arg| {
        if std::mem::take(&mut secret_next) {
            return "(hidden)".to_string();
        }
        if let Some((name, value)) = arg.split_once('=').filter(|_| arg.starts_with("--")) {
            return if name.contains("token") {
                format!("{name}=(hidden)")
            } else {
                format!("{name}={}", file_name_of(value))
            };
        }
        secret_next = arg.starts_with("--") && arg.contains("token");
        if arg.starts_with("--") {
            arg
        } else {
            file_name_of(&arg).to_string()
        }
    })
    .collect()
}

/// The last part of a path, whichever way its slashes lean.
pub fn file_name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

struct Logger {
    filter: Filter,
    state: Arc<State>,
}

/// Gathers a record's key-values: the event's name, and the rest as JSON.
#[derive(Default)]
struct Pairs {
    event: Option<String>,
    kv: Vec<(String, Value)>,
}

impl<'kvs> log::kv::VisitSource<'kvs> for Pairs {
    fn visit_pair(
        &mut self,
        key: log::kv::Key<'kvs>,
        value: log::kv::Value<'kvs>,
    ) -> Result<(), log::kv::Error> {
        if key.as_str() == "event" {
            self.event = Some(value.to_string());
        } else {
            self.kv.push((key.as_str().to_string(), json_of(&value)));
        }
        Ok(())
    }
}

/// A key-value's value as JSON: a truth, a number (to a thousandth) or words, with any
/// camera's name taken out.
pub(crate) fn json_of(value: &log::kv::Value<'_>) -> Value {
    if let Some(b) = value.to_bool() {
        Value::Bool(b)
    } else if let Some(n) = value.to_u64() {
        Value::from(n)
    } else if let Some(n) = value.to_i64() {
        Value::from(n)
    } else if let Some(f) = value.to_f64() {
        serde_json::Number::from_f64((f * 1000.0).round() / 1000.0)
            .map_or(Value::Null, Value::Number)
    } else {
        Value::String(lumap_sources::live_input::camera::without_names(
            &value.to_string(),
        ))
    }
}

/// True for an event the JSON file keeps whatever the filter says ([`ALWAYS`]). Cheap for
/// everything else: a record below [`ALWAYS_AT`] is not looked into.
fn always_kept(record: &Record<'_>) -> bool {
    if record.level() > ALWAYS_AT {
        return false;
    }
    let Some(event) = record.key_values().get(log::kv::Key::from_str("event")) else {
        return false;
    };
    match event.to_borrowed_str() {
        Some(name) => ALWAYS.contains(&name),
        None => ALWAYS.contains(&event.to_string().as_str()),
    }
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= self.filter.level_for(metadata.target())
    }

    fn log(&self, record: &Record<'_>) {
        let json_only = !self.enabled(record.metadata());
        if json_only && !always_kept(record) {
            return;
        }
        let mut pairs = Pairs::default();
        let _ = record.key_values().visit(&mut pairs);
        // Whoever wrote the line: ffmpeg's own words and the errors made of them name the camera.
        let words = lumap_sources::live_input::camera::without_names(&record.args().to_string());
        let mut entry = self.state.entry(
            record.level(),
            record.target(),
            pairs.event.as_deref().unwrap_or(flight::LOG),
            words,
        );
        entry.kv = pairs.kv;
        self.state.submit(&entry, json_only);
    }

    fn flush(&self) {
        self.state.flush();
    }
}

/// UTC time as `2026-10-30T22:10:41.123Z`.
pub fn timestamp(t: SystemTime) -> String {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs();
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, day) = civil_from_days(days as i64);
    format!(
        "{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        d.subsec_millis()
    )
}

/// Year, month and day of a count of days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn timestamps_are_utc_iso() {
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        let t = UNIX_EPOCH + Duration::from_millis(1_793_398_970_123);
        assert_eq!(timestamp(t), "2026-10-30T22:22:50.123Z");
        let leap = UNIX_EPOCH + Duration::from_hours(264_384); // 2000-02-29
        assert!(timestamp(leap).starts_with("2000-02-29T"));
    }

    #[test]
    fn levels_are_read_back_from_lines() {
        assert_eq!(
            line_level("2026-10-30T22:22:50.123Z DEBUG [main] lumap: x"),
            Some(Level::Debug)
        );
        assert_eq!(
            line_level("2026-10-30T22:22:50.123Z WARN  [main] x: y"),
            Some(Level::Warn)
        );
        assert_eq!(line_level("garbage"), None);
    }

    #[test]
    fn pruning_keeps_the_newest_logs_only() {
        let dir = std::env::temp_dir().join(format!("lumap-log-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        for name in [
            "lumap-20261001-100000-1.log",
            "lumap-20261002-100000-1.log",
            "lumap-20261003-100000-1.log",
            "notes.txt",
        ] {
            std::fs::write(dir.join(name), "x").unwrap_or_default();
        }
        prune(&dir, 2);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .map(|r| {
                r.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        left.sort();
        assert_eq!(
            left,
            [
                "lumap-20261002-100000-1.log",
                "lumap-20261003-100000-1.log",
                "notes.txt"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_file_writes_inside_chosen_directory_without_touching_user_logs() {
        use std::io::Write;
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        let Some((mut file, path)) = open_file(dir.path()) else {
            panic!("open_file");
        };
        if let Err(err) = writeln!(file, "INFO lumap::logging::test logger smoke test") {
            panic!("write log line: {err}");
        }
        drop(file);
        let Ok(text) = std::fs::read_to_string(&path) else {
            panic!("read log line");
        };
        assert!(path.starts_with(dir.path()));
        assert!(text.contains("logger smoke test"), "{text:?}");
    }

    #[test]
    fn arguments_are_kept_without_whole_paths_and_without_tokens() {
        let args = [
            r"C:\Users\ada\Shows\friday.lumap.toml",
            "--lab",
            "--osc-port",
            "9000",
            "--token",
            "s3cret",
            "--resume-project=/home/ada/shows/friday.lumap.toml",
            "--remote-token=abc123",
            "logs",
        ];
        assert_eq!(
            safe_args(args.iter().map(ToString::to_string)),
            [
                "friday.lumap.toml",
                "--lab",
                "--osc-port",
                "9000",
                "--token",
                "(hidden)",
                "--resume-project=friday.lumap.toml",
                "--remote-token=(hidden)",
                "logs",
            ]
        );
        assert_eq!(file_name_of("plain"), "plain");
        let words = |a: &[&str]| a.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert!(reads_logs(words(&["lumap", "logs", "why"]).into_iter()));
        assert!(!reads_logs(words(&["lumap", "show", "logs"]).into_iter()));
        assert!(!reads_logs(words(&["lumap"]).into_iter()));
    }

    /// A run that writes to two papers, and the logger over it.
    fn paper_run() -> (Logger, queue::tests::Paper, queue::tests::Paper) {
        paper_run_with("debug,quiet=warn")
    }

    /// The same, with the filter `spec` (what `LUMAP_LOG` says).
    fn paper_run_with(spec: &str) -> (Logger, queue::tests::Paper, queue::tests::Paper) {
        let (text, json) = (
            queue::tests::Paper::default(),
            queue::tests::Paper::default(),
        );
        let state = start(
            "test-run".into(),
            Some(Capped::plain(Box::new(text.clone()))),
            Some(Capped::plain(Box::new(json.clone()))),
            false,
            None,
            Vec::new(),
        );
        let logger = Logger {
            filter: Filter::parse(spec),
            state: Arc::new(state),
        };
        (logger, text, json)
    }

    fn say(
        logger: &Logger,
        level: Level,
        target: &str,
        kv: &[(&str, log::kv::Value<'_>)],
        words: &str,
    ) {
        logger.log(
            &Record::builder()
                .level(level)
                .target(target)
                .key_values(&kv)
                .args(format_args!("{words}"))
                .build(),
        );
    }

    fn objects(json: &queue::tests::Paper) -> Vec<Value> {
        json.text()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    #[test]
    fn free_text_and_named_events_land_in_both_files_and_a_heartbeat_in_json_only() {
        use log::kv::Value as V;
        let (logger, text, json) = paper_run();
        say(&logger, Level::Info, "lumap::editor", &[], "plain words");
        say(&logger, Level::Info, "quiet::module", &[], "filtered out");
        say(
            &logger,
            Level::Info,
            "lumap::editor",
            &[
                ("event", V::from(flight::CUE_GO)),
                ("cue", V::from("c1")),
                ("fade_s", V::from(2.5_f32)),
                ("on_air", V::from(true)),
                ("frames", V::from(-3_i64)),
            ],
            "GO: c1",
        );
        say(
            &logger,
            Level::Debug,
            "lumap::flight",
            &[
                ("event", V::from(flight::HEARTBEAT)),
                ("frames", V::from(60_u64)),
            ],
            "60 frames",
        );
        assert!(logger.state.queue.flush(Duration::from_mins(2)));
        let lines = objects(&json);
        assert_eq!(lines.len(), 3, "{}", json.text());
        assert_eq!(lines[0]["event"], "log");
        assert_eq!(lines[0]["msg"], "plain words");
        assert_eq!(lines[0]["run"], "test-run");
        assert_eq!(lines[0]["part"], "lumap::editor");
        assert_eq!(lines[1]["event"], "cue.go");
        assert_eq!(lines[1]["cue"], "c1");
        assert_eq!(lines[1]["fade_s"], 2.5);
        assert_eq!(lines[1]["on_air"], true);
        assert_eq!(lines[1]["frames"], -3);
        assert_eq!(lines[2]["event"], "heartbeat");
        assert_eq!(lines[2]["frames"], 60);
        let text = text.text();
        assert!(text.contains("lumap::editor: plain words\n"), "{text}");
        assert!(text.contains("GO: c1 {cue.go cue=c1 fade_s=2.5"), "{text}");
        assert!(!text.contains("60 frames"), "{text}");
        assert!(!text.contains("filtered out"), "{text}");
    }

    #[test]
    fn a_panic_or_a_hang_is_on_the_disk_when_the_call_returns() {
        use log::kv::Value as V;
        let (logger, text, json) = paper_run();
        say(&logger, Level::Info, "lumap::editor", &[], "before");
        say(
            &logger,
            Level::Error,
            "lumap::panic",
            &[
                ("event", V::from(flight::RUN_PANIC)),
                ("place", V::from("frame.rs:9")),
            ],
            "thread 'main' panicked: boom",
        );
        // No flush asked for, and the writer thread not waited for: it is there already.
        let lines = objects(&json);
        let panic = lines.iter().find(|l| l["event"] == "run.panic");
        assert!(
            panic.is_some_and(|l| l["place"] == "frame.rs:9"),
            "{lines:?}"
        );
        assert!(text.text().contains("panicked: boom"));
        assert!(json.flushes() >= 1 && text.flushes() >= 1);
    }

    #[test]
    fn a_quiet_filter_still_leaves_how_the_run_ended_in_the_json_file() {
        use log::kv::Value as V;
        let (logger, text, json) = paper_run_with("warn");
        // The level every logging call is let through at is never quieter than these events.
        assert_eq!(logger.filter.max().max(ALWAYS_AT), log::LevelFilter::Info);
        let event = |name: &'static str| [("event", V::from(name))];
        say(
            &logger,
            Level::Info,
            "lumap::logging",
            &event(flight::RUN_STARTED),
            "lumap 0.16.0 (editor)",
        );
        say(
            &logger,
            Level::Info,
            "lumap::editor",
            &event(flight::SHOW_OPENED),
            "opened friday.lumap.toml",
        );
        say(&logger, Level::Info, "lumap::editor", &[], "calm words");
        say(
            &logger,
            Level::Info,
            "lumap::editor",
            &event(flight::CUE_GO),
            "GO: c1",
        );
        say(&logger, Level::Warn, "lumap::editor", &[], "a warning");
        assert!(logger.state.queue.flush(Duration::from_mins(2)));
        say(
            &logger,
            Level::Info,
            "lumap::logging",
            &event(flight::RUN_ENDED),
            "lumap ended",
        );
        // `run.ended` is written at once, on this thread.
        let events: Vec<String> = objects(&json)
            .iter()
            .map(|l| l["event"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(
            events,
            ["run.started", "show.opened", "log", "run.ended"],
            "{}",
            json.text()
        );
        // The filter still governs the text file (and the terminal, mirrored from the same
        // lines): only the warning is there.
        let text = text.text();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(text.contains("a warning"), "{text}");
        let verdict = why::verdict("test-run", &json.text(), false);
        assert_eq!(verdict.ending, why::Ending::Clean, "{}", verdict.summary);
    }

    #[test]
    fn the_logs_page_lists_every_event() {
        let page = include_str!("../../../../docs/developers/logs.md");
        for (name, what) in flight::EVENTS {
            assert!(
                page.contains(&format!("`{name}`")),
                "{name} ({what}) is not on the page"
            );
        }
    }
}
