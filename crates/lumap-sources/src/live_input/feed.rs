//! What keeps the small helper programs going: the ones that print this computer's
//! notifications, its song and its load, line by line, and the one that holds the displays on.
//!
//! A room runs for a week, and a helper does not always: Windows ends it, it loses what it was
//! reading, or it hangs without a word. `watch` starts it again, sooner at first and then more
//! and more rarely ([`Revive`]), so a helper that can never run costs next to nothing. A helper
//! that says nothing for longer than it ever should counts as gone too. The silence is counted in
//! the time spent listening, never by the clock, so a computer that slept for a night does not
//! take a sound helper for a dead one.
//!
//! How each is doing stands on a [`Board`], which the editor reads for its *Room health* line
//! ([`health`]). Only the first stop and the third in a row are written to the log.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// The first wait before a helper is started again; each one after it is twice as long.
const FIRST_WAIT: Duration = Duration::from_secs(2);
/// The longest wait.
pub const LONGEST_WAIT: Duration = Duration::from_mins(5);
/// A helper that ran this long was well: its next stop is a first one again.
const SETTLED: Duration = Duration::from_mins(10);
/// This many stops in a row, and the helper is said to be missing.
const MISSING_AFTER: u32 = 3;
/// How long one listen lasts, and how often a wait looks whether the helper is still wanted.
const SLICE: Duration = Duration::from_secs(5);
/// Lines a helper may be ahead of its reader.
const AHEAD: usize = 64;

/// A helper lumap keeps going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// Prints this computer's notifications.
    Notices,
    /// Prints the song that plays, the volume and the level.
    Music,
    /// Prints how busy the computer is.
    Load,
    /// Holds the displays on.
    Displays,
}

impl Reader {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Notices, Self::Music, Self::Load, Self::Displays];

    /// Its name in the log.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Notices => "notification reader",
            Self::Music => "media reader",
            Self::Load => "computer load reader",
            Self::Displays => "helper that holds the displays on",
        }
    }
}

/// How a helper is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Health {
    /// Nothing needs it now.
    #[default]
    Idle,
    /// It runs and is heard.
    Well,
    /// It stopped and is being started again.
    Returning,
    /// It stopped three times in a row or more: it is still tried, but rarely.
    Missing,
}

/// How every helper is doing.
#[derive(Debug, Default)]
pub struct Board(Mutex<[Health; Reader::ALL.len()]>);

impl Board {
    /// A board where nothing runs.
    #[must_use]
    pub const fn new() -> Self {
        Self(Mutex::new([Health::Idle; Reader::ALL.len()]))
    }

    /// How `reader` is doing.
    #[must_use]
    pub fn health(&self, reader: Reader) -> Health {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)[reader as usize]
    }

    /// Notes how `reader` is doing.
    pub fn report(&self, reader: Reader, health: Health) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)[reader as usize] = health;
    }
}

/// The app's own board.
pub static BOARD: Board = Board::new();

/// How `reader` is doing in this app.
#[must_use]
pub fn health(reader: Reader) -> Health {
    BOARD.health(reader)
}

/// Whether what `reader` said last can no longer be trusted: it stopped, and is not back yet.
#[must_use]
pub fn is_lost(reader: Reader) -> bool {
    matches!(health(reader), Health::Returning | Health::Missing)
}

/// When a helper that stops is started again: after 2 s, 4 s, 8 s and so on up to
/// [`LONGEST_WAIT`], and from the start again once it has run for ten minutes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Revive {
    stops: u32,
}

impl Revive {
    /// It stopped after running for `ran` (nothing, when it would not start). How long to wait
    /// before it is started again.
    pub fn stopped(&mut self, ran: Duration) -> Duration {
        if ran >= SETTLED {
            self.stops = 0;
        }
        self.stops = self.stops.saturating_add(1);
        FIRST_WAIT
            .saturating_mul(1_u32 << (self.stops - 1).min(16))
            .min(LONGEST_WAIT)
    }

    /// Stops in a row.
    #[must_use]
    pub const fn stops(self) -> u32 {
        self.stops
    }

    /// How a helper that is not running now is doing.
    #[must_use]
    pub const fn health(self) -> Health {
        if self.stops >= MISSING_AFTER {
            Health::Missing
        } else {
            Health::Returning
        }
    }
}

/// One line a helper printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Line {
    /// Its words, without its end.
    Text(String),
    /// Longer than lumap reads: read to its end without being kept.
    TooLong,
}

impl Line {
    fn of(bytes: &[u8], over: bool) -> Self {
        if over {
            Self::TooLong
        } else {
            Self::Text(String::from_utf8_lossy(bytes).into_owned())
        }
    }
}

/// The next line of `reader`, or `None` once it has ended. A line longer than `most` bytes is
/// [`Line::TooLong`].
fn bounded_line(reader: &mut impl BufRead, most: usize) -> Option<Line> {
    let mut line = Vec::new();
    let mut over = false;
    loop {
        let (ended, used) = match reader.fill_buf() {
            Ok([]) => return (over || !line.is_empty()).then(|| Line::of(&line, over)),
            Ok(buf) => {
                let end = buf.iter().position(|&b| b == b'\n');
                let take = end.unwrap_or(buf.len());
                if !over {
                    line.extend_from_slice(&buf[..take]);
                }
                (end.is_some(), end.map_or(take, |e| e + 1))
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        reader.consume(used);
        if line.len() > most {
            over = true;
            line = Vec::new();
        }
        if ended {
            return Some(Line::of(&line, over));
        }
    }
}

/// What listening to a helper for a moment brought.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Said {
    Line(Line),
    Nothing,
    Ended,
}

/// A helper that runs. Dropping it ends it.
pub(super) trait Talk {
    /// Listens for at most `wait`.
    fn next(&mut self, wait: Duration) -> Said;
}

/// Something that starts a helper; `None` when it will not start.
pub(super) trait Helper {
    fn start(&mut self) -> Option<Box<dyn Talk>>;
}

/// The time [`watch`] goes by, so a test can run a week of it.
pub(super) trait Pace {
    fn now(&self) -> Duration;
    fn sleep(&self, wait: Duration);
}

/// The computer's own time.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RealPace;

impl Pace for RealPace {
    fn now(&self) -> Duration {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }
    fn sleep(&self, wait: Duration) {
        std::thread::sleep(wait);
    }
}

/// What [`watch`] tells its caller.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// The helper printed this.
    Line(Line),
    /// It did not come back at the first try: what it said last is no longer known to be true.
    Lost,
}

/// Which helper is watched, how long it may be silent, and where its health is noted.
pub(super) struct Watched<'a> {
    pub reader: Reader,
    pub silence: Duration,
    pub board: &'a Board,
}

/// Keeps `helper` going and hands on what it prints, until `wanted` says no. `wanted` is asked
/// after every listen and all through a wait; once it has said no it is not asked again.
pub(super) fn watch(
    what: &Watched<'_>,
    helper: &mut dyn Helper,
    pace: &dyn Pace,
    wanted: &mut dyn FnMut() -> bool,
    tell: &mut dyn FnMut(Heard),
) {
    let mut revive = Revive::default();
    loop {
        let Some(ran) = listen(what, helper, pace, wanted, tell) else {
            what.board.report(what.reader, Health::Idle);
            return;
        };
        let wait = revive.stopped(ran);
        what.board.report(what.reader, revive.health());
        let name = what.reader.name();
        match revive.stops() {
            1 => log::warn!("the {name} stopped: starting it again"),
            MISSING_AFTER => log::warn!(
                "the {name} keeps stopping: from now on it is tried every few minutes at most"
            ),
            n => log::debug!("the {name} stopped, {n} times in a row"),
        }
        if revive.stops() >= 2 {
            tell(Heard::Lost);
        }
        let mut left = wait;
        while !left.is_zero() {
            let step = left.min(SLICE);
            pace.sleep(step);
            left -= step;
            if !wanted() {
                what.board.report(what.reader, Health::Idle);
                return;
            }
        }
    }
}

/// One run of the helper: how long it ran, or `None` when it is no longer wanted.
fn listen(
    what: &Watched<'_>,
    helper: &mut dyn Helper,
    pace: &dyn Pace,
    wanted: &mut dyn FnMut() -> bool,
    tell: &mut dyn FnMut(Heard),
) -> Option<Duration> {
    let mut ran = Duration::ZERO;
    let Some(mut talk) = helper.start() else {
        return Some(ran);
    };
    let mut quiet = Duration::ZERO;
    let mut heard = false;
    loop {
        let before = pace.now();
        match talk.next(SLICE) {
            Said::Line(line) => {
                quiet = Duration::ZERO;
                if !heard {
                    heard = true;
                    what.board.report(what.reader, Health::Well);
                }
                tell(Heard::Line(line));
            }
            Said::Nothing => quiet += SLICE,
            Said::Ended => return Some(ran),
        }
        // A computer that slept in the middle of a listen did not listen that long.
        ran += pace.now().saturating_sub(before).min(SLICE);
        if !wanted() {
            return None;
        }
        if quiet >= what.silence {
            log::debug!("the {} has gone silent: ending it", what.reader.name());
            return Some(ran);
        }
    }
}

/// A program that prints lines: `make` gives the command, made afresh for every start.
pub(super) struct Program<F> {
    /// What its thread is called.
    pub thread: &'static str,
    /// The longest line that is read.
    pub most: usize,
    pub make: F,
}

impl<F: FnMut() -> Command> Helper for Program<F> {
    fn start(&mut self) -> Option<Box<dyn Talk>> {
        let child = (self.make)()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let (lines, heard) = sync_channel(AHEAD);
        // From here on dropping it ends the program, whatever goes wrong.
        let mut running = Running { child, heard };
        let mut out = BufReader::new(running.child.stdout.take()?);
        let most = self.most;
        std::thread::Builder::new()
            .name(self.thread.into())
            .spawn(move || {
                while let Some(line) = bounded_line(&mut out, most) {
                    if lines.send(line).is_err() {
                        return;
                    }
                }
            })
            .ok()?;
        Some(Box::new(running))
    }
}

/// A [`Program`] that runs, and the lines its thread reads from it.
struct Running {
    child: Child,
    heard: Receiver<Line>,
}

impl Talk for Running {
    fn next(&mut self, wait: Duration) -> Said {
        match self.heard.recv_timeout(wait) {
            Ok(line) => Said::Line(line),
            Err(RecvTimeoutError::Timeout) => Said::Nothing,
            Err(RecvTimeoutError::Disconnected) => Said::Ended,
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "feed_tests.rs"]
mod tests;
