//! Works one shared window: a tap, a scroll, keys or text, on a thread of its own.
//!
//! The helper is asked twice for a tap. `LOOK` brings the window forward (and back from
//! minimised) and says how big it is; the spot is worked out from that; `TAP` then checks
//! everything again and presses only when the window is still that size and that spot still
//! belongs to it. Nothing typed is ever logged.
//!
//! [`WindowHand::call_off`] is for whoever stops a phone: what still waits, and the act that
//! has only looked so far, is then never done. Only closing a window goes on.

use super::{refusal, ERR_BUSY, ERR_CALLED_OFF, ERR_HELPER, ERR_OUTSIDE, ERR_WINDOWS_ONLY};
use crate::live_input::input_inject::{Ender, HelperStarter, LineHelper};
use lumap_core::web_page::spot_in_window;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Acts that may wait before more are refused.
const WAITING: usize = 8;
/// A helper that takes longer than this over one line is ended and started afresh. The first
/// line also pays for the helper's start, which takes a few seconds on a slow computer.
const PATIENCE: Duration = Duration::from_secs(12);

/// Keys pressed together, as Windows virtual-key codes, the last one being the letter.
pub type Chord = Vec<u16>;

/// What is done to a window.
#[derive(Clone, PartialEq)]
pub enum Act {
    /// Press at a place in the picture (0 to 1 across the whole frame).
    Tap {
        /// Across.
        x: f64,
        /// Down.
        y: f64,
        /// The right button.
        right: bool,
        /// Twice.
        double: bool,
    },
    /// Turn the wheel over a place in the picture. Positive `dy` goes up the page.
    Scroll {
        /// Across.
        x: f64,
        /// Down.
        y: f64,
        /// Notches to the right.
        dx: i32,
        /// Notches up.
        dy: i32,
    },
    /// Type text.
    Text(String),
    /// Press keys, one chord after another.
    Keys(Vec<Chord>),
    /// Press one of the computer's own volume keys. It goes to no window.
    Volume(u16),
    /// Ask the window to close, as its own cross does.
    Close,
}

/// Never what was typed.
impl std::fmt::Debug for Act {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Tap { .. } => "Tap",
            Self::Scroll { .. } => "Scroll",
            Self::Text(_) => "Text",
            Self::Keys(_) => "Keys",
            Self::Volume(_) => "Volume",
            Self::Close => "Close",
        })
    }
}

/// An act, and the one window it is for.
#[derive(Debug, Clone, PartialEq)]
pub struct ActOn {
    /// The window.
    pub hwnd: u64,
    /// The program it belonged to when it was shared.
    pub pid: u32,
    /// The size of the picture the place was read on.
    pub frame: (u32, u32),
    /// What to do.
    pub act: Act,
}

/// What came of the act a ticket was given for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandAnswer {
    /// The ticket [`WindowHand::ask`] gave.
    pub ticket: u64,
    /// Done, or why nothing was.
    pub result: Result<(), String>,
}

#[derive(Default)]
struct Shared {
    answers: Vec<HandAnswer>,
    busy_since: Option<Instant>,
    ender: Option<Ender>,
}

/// One act on its way to the hand's thread.
struct Asked {
    ticket: u64,
    /// The time it was asked in: over once somebody calls everything off.
    time: u64,
    on: ActOn,
}

/// The one hand that works shared windows. Nothing here waits, except [`WindowHand::finish`].
pub struct WindowHand {
    start: Option<HelperStarter>,
    queue: OnceLock<Option<SyncSender<Asked>>>,
    shared: Arc<Mutex<Shared>>,
    time: Arc<AtomicU64>,
    next: Mutex<u64>,
}

impl std::fmt::Debug for WindowHand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowHand").finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WindowHand {
    /// A hand whose helper is started by `start`, on the hand's own thread, the first time it
    /// is needed. `None`: there is none on this system, and every ask says so.
    #[must_use]
    pub fn new(start: Option<HelperStarter>) -> Self {
        Self {
            start,
            queue: OnceLock::new(),
            shared: Arc::default(),
            time: Arc::default(),
            next: Mutex::new(0),
        }
    }

    /// This computer has a hand.
    #[must_use]
    pub const fn supported(&self) -> bool {
        self.start.is_some()
    }

    /// Queues one act and gives its ticket. [`WindowHand::poll`] says later what came of it.
    pub fn ask(&self, on: ActOn) -> Result<u64, String> {
        let Some(start) = &self.start else {
            return Err(ERR_WINDOWS_ONLY.into());
        };
        let queue = self
            .queue
            .get_or_init(|| {
                let parts = (Arc::clone(&self.shared), Arc::clone(&self.time));
                serve_aside(Arc::clone(start), parts.0, parts.1)
            })
            .as_ref()
            .ok_or(ERR_HELPER)?;
        let ticket = {
            let mut next = lock(&self.next);
            *next += 1;
            *next
        };
        let time = self.time.load(Ordering::SeqCst);
        match queue.try_send(Asked { ticket, time, on }) {
            Ok(()) => Ok(ticket),
            Err(TrySendError::Full(_)) => Err(ERR_BUSY.into()),
            Err(TrySendError::Disconnected(_)) => Err(ERR_HELPER.into()),
        }
    }

    /// Nothing asked before now is done any more, but for closing a window: each such act is
    /// answered with [`ERR_CALLED_OFF`]. One that is being pressed at this moment is past
    /// calling off.
    pub fn call_off(&self) {
        self.time.fetch_add(1, Ordering::SeqCst);
    }

    /// What has been done since the last call. Ends a helper that stopped answering, so the
    /// act it hangs on fails and the next one gets a fresh helper.
    pub fn poll(&self) -> Vec<HandAnswer> {
        let (answers, stuck) = {
            let mut shared = lock(&self.shared);
            let late = shared.busy_since.is_some_and(|at| at.elapsed() >= PATIENCE);
            let stuck = if late { shared.ender.take() } else { None };
            (std::mem::take(&mut shared.answers), stuck)
        };
        if let Some(end) = stuck {
            log::warn!("the window helper stopped answering: ending it so a fresh one can start");
            end();
        }
        answers
    }

    /// Waits up to `most` for the acts in `tickets` and gives what came of them: for closing
    /// lumap's own windows as lumap itself closes.
    pub fn finish(&self, mut tickets: Vec<u64>, most: Duration) -> Vec<HandAnswer> {
        let until = Instant::now() + most;
        let mut answers = Vec::new();
        while !tickets.is_empty() && Instant::now() < until {
            for done in self.poll() {
                tickets.retain(|t| *t != done.ticket);
                answers.push(done);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        answers
    }
}

fn serve_aside(
    start: HelperStarter,
    shared: Arc<Mutex<Shared>>,
    time: Arc<AtomicU64>,
) -> Option<SyncSender<Asked>> {
    let (queue, asks) = sync_channel(WAITING);
    std::thread::Builder::new()
        .name("lumap-window-hand".into())
        .spawn(move || serve(&start, &asks, &shared, &time))
        .ok()?;
    Some(queue)
}

fn serve(start: &HelperStarter, asks: &Receiver<Asked>, shared: &Mutex<Shared>, time: &AtomicU64) {
    let mut helper: Option<Box<dyn LineHelper>> = None;
    for Asked {
        ticket,
        time: asked_in,
        on,
    } in asks
    {
        let wanted = || on.act == Act::Close || time.load(Ordering::SeqCst) == asked_in;
        if helper.is_none() {
            helper = start().ok();
            lock(shared).ender = helper.as_ref().and_then(|h| h.ender());
        }
        let mut lost = false;
        let result = match helper.as_mut() {
            None => Err(ERR_HELPER.to_string()),
            Some(h) => perform(&on, &wanted, &mut |line| {
                lock(shared).busy_since = Some(Instant::now());
                let reply = h.exchange(line);
                lock(shared).busy_since = None;
                reply.map_err(|_| {
                    lost = true;
                    ERR_HELPER.to_string()
                })
            }),
        };
        if lost {
            helper = None;
        }
        lock(shared).answers.push(HandAnswer { ticket, result });
    }
}

/// Does `on` through `say`, which sends the helper one line and returns its answer, for as
/// long as it is `wanted`: asked before anything is done, and again once it has looked.
fn perform(
    on: &ActOn,
    wanted: &dyn Fn() -> bool,
    say: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<(), String> {
    if !wanted() {
        return Err(ERR_CALLED_OFF.into());
    }
    let (hwnd, pid) = (on.hwnd, on.pid);
    let mut done = |line: String| match say(&line)?.trim() {
        "OK" => Ok(()),
        word => Err(refusal(word).to_string()),
    };
    match &on.act {
        Act::Volume(vk) => return done(format!("VOL {vk}")),
        Act::Close => return done(format!("CLOSE {hwnd} {pid}")),
        _ => {}
    }
    let looked = say(&format!("LOOK {hwnd} {pid}"))?;
    let (w, h) = parse_size(&looked).ok_or_else(|| refusal(&looked).to_string())?;
    let spot = |x: f64, y: f64| spot_in_window(x, y, on.frame, (w, h)).ok_or(ERR_OUTSIDE);
    let line = match &on.act {
        Act::Tap {
            x,
            y,
            right,
            double,
        } => {
            let (px, py) = spot(*x, *y)?;
            let button = if *right { 'R' } else { 'L' };
            let times = if *double { 2 } else { 1 };
            format!("TAP {hwnd} {pid} {w} {h} {px} {py} {button} {times}")
        }
        Act::Scroll { x, y, dx, dy } => {
            let (px, py) = spot(*x, *y)?;
            format!("WHEEL {hwnd} {pid} {w} {h} {px} {py} {dx} {dy}")
        }
        Act::Text(text) => {
            let hex: Vec<String> = text.encode_utf16().map(|u| format!("{u:04x}")).collect();
            format!("TEXT {hwnd} {pid} {}", hex.join(","))
        }
        Act::Keys(chords) => {
            let keys: Vec<String> = chords
                .iter()
                .map(|c| c.iter().map(u16::to_string).collect::<Vec<_>>().join("+"))
                .collect();
            format!("KEYS {hwnd} {pid} {}", keys.join(","))
        }
        Act::Volume(_) | Act::Close => return Ok(()),
    };
    if !wanted() {
        return Err(ERR_CALLED_OFF.into());
    }
    match say(&line)?.trim() {
        "OK" => Ok(()),
        word => Err(refusal(word).to_string()),
    }
}

fn parse_size(reply: &str) -> Option<(u32, u32)> {
    let (w, h) = reply.trim().strip_prefix("AT ")?.split_once(' ')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}
