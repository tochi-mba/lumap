//! The input helper's own thread: the frame loop never waits for it.
//!
//! The Windows helper is a `PowerShell` process that compiles its code when it starts (a second
//! or more) and answers one line at a time. Asking it from the frame loop held up every frame
//! of a show with a screen in it four times a second, and for ever when it hung. Here it lives
//! on a thread of its own: a move or a key is queued and the call returns at once, and the
//! desktop's state and the cursor are answered from what the helper said last while a fresh
//! answer is asked for. A move the helper could not make is reported by the next call.
//!
//! A helper stuck on one line (`PowerShell` waiting on something that never comes) is reported
//! after [`SILENT`] and then ended: whoever asks next kills it through its [`Ender`] while its
//! thread is still blocked on the line, the line fails, and the line after it starts a fresh
//! helper at once.

use super::{
    parse_cursor_reply, parse_desktop_reply, parse_helper_reply, DesktopSecurityState,
    InjectOutcome,
};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// A running helper: one line in, one line out.
pub trait LineHelper: Send {
    /// Sends `line` and returns the helper's one-line answer.
    ///
    /// # Errors
    /// The helper has gone: it is started again for the next line.
    fn exchange(&mut self, line: &str) -> Result<String, String>;

    /// A way to end the helper from another thread while [`LineHelper::exchange`] is blocked
    /// on a line it never answers, so that the exchange fails. `None` when it cannot be ended.
    fn ender(&self) -> Option<Ender> {
        None
    }
}

/// Ends a helper from any thread. Never waits for it to be gone.
pub type Ender = Arc<dyn Fn() + Send + Sync>;

/// Starts a helper. It runs on the helper's thread, never on the thread that asks.
pub type HelperStarter = Arc<dyn Fn() -> Result<Box<dyn LineHelper>, String> + Send + Sync>;

/// Moves and keys that may wait for the helper before more are refused.
const WAITING: usize = 64;
/// A helper that has taken this long over one line has stopped answering.
pub const SILENT: Duration = Duration::from_secs(10);
/// How long a helper that would not start, or that went, is left before it is started again.
const REST: Duration = Duration::from_secs(2);

/// Said when the helper has more waiting than it can take.
pub const BUSY: &str = "The computer is still busy with the last moves. Try again in a moment.";
/// Said when the helper has stopped answering.
pub const STOPPED: &str = "The computer's input helper stopped answering.";

enum Ask {
    Inject(String),
    Desk,
    Cursor,
    /// The pointer in the pixels of the displays, however Windows scales them.
    Pixel,
}

impl Ask {
    fn line(&self) -> &str {
        match self {
            Self::Inject(line) => line,
            Self::Desk => "Q",
            Self::Cursor => "P",
            Self::Pixel => "PX",
        }
    }
}

/// What the helper said last.
#[allow(clippy::struct_excessive_bools)] // each is a question of its own
struct Heard {
    desktop: DesktopSecurityState,
    cursor: Option<(i32, i32)>,
    /// The pointer's pixel, and a moment no later than it was read.
    pixel: Option<((i32, i32), Instant)>,
    pixel_asked: bool,
    /// What went wrong with the last move or key, until one goes through.
    fault: Option<InjectOutcome>,
    /// Moves and keys that wait for the helper, the one it is at included.
    waiting: usize,
    /// Moves and keys it is through with, whatever came of them.
    done: u64,
    desk_asked: bool,
    cursor_asked: bool,
    /// When the helper was handed the line it is working on.
    busy_since: Option<Instant>,
    /// How long a line may take before the helper counts as stopped ([`SILENT`]).
    patience: Duration,
    /// How to end the running helper, while one runs.
    ender: Option<Ender>,
    /// The running helper was ended for being silent: the next line starts a fresh one at
    /// once, without the rest a helper that went by itself gets.
    ended: bool,
}

impl Heard {
    fn silent(&self) -> bool {
        self.busy_since
            .is_some_and(|at| at.elapsed() >= self.patience)
    }
}

/// The helper's thread, started the first time it is needed, and what it said last.
pub(super) struct HelperLink {
    start: HelperStarter,
    queue: OnceLock<Option<SyncSender<Ask>>>,
    heard: Arc<Mutex<Heard>>,
}

impl HelperLink {
    pub(super) fn new(start: HelperStarter) -> Self {
        Self::with_patience(start, SILENT)
    }

    /// A link whose helper counts as stopped after `patience` on one line (tests wait less
    /// than [`SILENT`]).
    pub(super) fn with_patience(start: HelperStarter, patience: Duration) -> Self {
        Self {
            start,
            queue: OnceLock::new(),
            heard: Arc::new(Mutex::new(Heard {
                desktop: DesktopSecurityState::Unknown,
                cursor: None,
                pixel: None,
                pixel_asked: false,
                fault: None,
                waiting: 0,
                done: 0,
                desk_asked: false,
                cursor_asked: false,
                busy_since: None,
                patience,
                ender: None,
                ended: false,
            })),
        }
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        lock(&self.heard)
    }

    /// True when the helper has been working on one line for longer than its patience. The
    /// first call that finds it so ends it, so its thread is freed and the next line gets a
    /// fresh helper. Never waits.
    fn silent(&self) -> bool {
        let ender = {
            let mut heard = self.heard();
            if !heard.silent() {
                return false;
            }
            if heard.ended {
                None
            } else {
                let ender = heard.ender.clone();
                heard.ended = ender.is_some();
                ender
            }
        };
        if let Some(end) = ender {
            log::warn!("the input helper stopped answering: ending it so a fresh one can start");
            end();
        }
        true
    }

    fn queue(&self) -> Option<&SyncSender<Ask>> {
        self.queue
            .get_or_init(|| serve_aside(Arc::clone(&self.start), Arc::clone(&self.heard)))
            .as_ref()
    }

    /// Queues one move or key line. Never waits.
    pub(super) fn inject(&self, line: String) -> InjectOutcome {
        if self.silent() {
            return InjectOutcome::Unavailable(STOPPED.into());
        }
        let fault = {
            let heard = self.heard();
            if heard.desktop == DesktopSecurityState::LockedOrSecureDesktop {
                return InjectOutcome::SecureDesktop;
            }
            heard.fault.clone()
        };
        let Some(queue) = self.queue() else {
            return InjectOutcome::Unavailable(STOPPED.into());
        };
        // Counted before it is sent, so there is no moment at which it is under way uncounted.
        self.heard().waiting += 1;
        let refused = match queue.try_send(Ask::Inject(line)) {
            Ok(()) => return fault.unwrap_or(InjectOutcome::Applied),
            Err(TrySendError::Full(_)) => BUSY,
            Err(TrySendError::Disconnected(_)) => STOPPED,
        };
        self.heard().waiting -= 1;
        InjectOutcome::Unavailable(refused.into())
    }

    /// How many moves and keys are still to be done, and how many are over. A helper that
    /// hangs on one is ended here too. Never waits.
    pub(super) fn injections(&self) -> (usize, u64) {
        let _ = self.silent();
        let heard = self.heard();
        (heard.waiting, heard.done)
    }

    /// The desktop's state as the helper said it last, asking it afresh. Never waits.
    pub(super) fn desktop_state(&self) -> DesktopSecurityState {
        if self.silent() {
            return DesktopSecurityState::Unknown;
        }
        let (state, ask) = {
            let mut heard = self.heard();
            let ask = !heard.desk_asked;
            heard.desk_asked = true;
            (heard.desktop, ask)
        };
        if ask && self.queue().is_none_or(|q| q.try_send(Ask::Desk).is_err()) {
            self.heard().desk_asked = false;
        }
        state
    }

    /// The cursor as the helper said it last, asking it afresh. Never waits.
    pub(super) fn cursor_position(&self) -> Option<(i32, i32)> {
        if self.silent() {
            return None;
        }
        let (cursor, ask) = {
            let mut heard = self.heard();
            let ask = !heard.cursor_asked;
            heard.cursor_asked = true;
            (heard.cursor, ask)
        };
        if ask
            && self
                .queue()
                .is_none_or(|q| q.try_send(Ask::Cursor).is_err())
        {
            self.heard().cursor_asked = false;
        }
        cursor
    }

    /// The pointer's pixel as the helper said it last and a moment no later than it was read,
    /// asking it afresh. Never waits.
    pub(super) fn pointer_pixel(&self) -> Option<((i32, i32), Instant)> {
        if self.silent() {
            return None;
        }
        let (pixel, ask) = {
            let mut heard = self.heard();
            let ask = !heard.pixel_asked;
            heard.pixel_asked = true;
            (heard.pixel, ask)
        };
        if ask && self.queue().is_none_or(|q| q.try_send(Ask::Pixel).is_err()) {
            self.heard().pixel_asked = false;
        }
        pixel
    }
}

fn lock(heard: &Mutex<Heard>) -> MutexGuard<'_, Heard> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the thread that owns the helper. `None` when no thread can be started.
fn serve_aside(start: HelperStarter, heard: Arc<Mutex<Heard>>) -> Option<SyncSender<Ask>> {
    let (queue, asks) = sync_channel::<Ask>(WAITING);
    std::thread::Builder::new()
        .name("lumap-input-helper".into())
        .spawn(move || serve(&start, &asks, &heard))
        .ok()?;
    Some(queue)
}

/// Hands each line to the helper and keeps its answer, until nobody can ask any more. The
/// helper goes with the thread, so stopping it never holds up the frame loop either.
fn serve(start: &HelperStarter, asks: &Receiver<Ask>, heard: &Mutex<Heard>) {
    let mut helper: Option<Box<dyn LineHelper>> = None;
    let mut rest_until: Option<Instant> = None;
    for ask in asks {
        let asked = Instant::now();
        lock(heard).busy_since = Some(asked);
        let reply = answer(start, &mut helper, &mut rest_until, heard, ask.line());
        let mut heard = lock(heard);
        heard.busy_since = None;
        match ask {
            Ask::Inject(_) => {
                heard.waiting = heard.waiting.saturating_sub(1);
                heard.done += 1;
                heard.fault = match reply.map(|r| parse_helper_reply(&r)) {
                    Ok(InjectOutcome::Applied) => None,
                    Ok(other) => Some(other),
                    Err(why) => Some(InjectOutcome::Unavailable(why)),
                };
            }
            Ask::Desk => {
                heard.desk_asked = false;
                heard.desktop =
                    reply.map_or(DesktopSecurityState::Unknown, |r| parse_desktop_reply(&r));
            }
            Ask::Cursor => {
                heard.cursor_asked = false;
                heard.cursor = reply.ok().and_then(|r| parse_cursor_reply(&r));
            }
            Ask::Pixel => {
                heard.pixel_asked = false;
                heard.pixel = reply
                    .ok()
                    .and_then(|r| parse_cursor_reply(&r))
                    .map(|at| (at, asked));
            }
        }
    }
}

/// One line through the helper, starting it when it is not running (and has rested). Keeps
/// how to end the running helper in `heard`, for whoever finds it silent.
fn answer(
    start: &HelperStarter,
    helper: &mut Option<Box<dyn LineHelper>>,
    rest_until: &mut Option<Instant>,
    heard: &Mutex<Heard>,
    line: &str,
) -> Result<String, String> {
    if helper.is_none() {
        if rest_until.is_some_and(|until| Instant::now() < until) {
            return Err("The computer's input helper is not running.".into());
        }
        match start() {
            Ok(started) => {
                let mut heard = lock(heard);
                heard.ender = started.ender();
                heard.ended = false;
                *helper = Some(started);
            }
            Err(why) => {
                *rest_until = Some(Instant::now() + REST);
                return Err(why);
            }
        }
    }
    let Some(running) = helper.as_mut() else {
        return Err("The computer's input helper is not running.".into());
    };
    let reply = running.exchange(line);
    if reply.is_err() {
        *helper = None;
        let ended = {
            let mut heard = lock(heard);
            heard.ender = None;
            std::mem::take(&mut heard.ended)
        };
        // One ended for being silent is started afresh for the very next line.
        *rest_until = (!ended).then(|| Instant::now() + REST);
        if ended {
            return Err(STOPPED.into());
        }
    }
    reply
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{InputInjector, OsInputInjector, PointerInjectOp};
    use super::*;
    use std::sync::mpsc::{channel, Sender};

    /// A helper that answers only when the test lets it: each line it is sent goes to the
    /// test, and each answer comes from the test.
    struct HeldHelper {
        sent: Sender<String>,
        answers: Arc<Mutex<Receiver<String>>>,
    }

    impl LineHelper for HeldHelper {
        fn exchange(&mut self, line: &str) -> Result<String, String> {
            let _ = self.sent.send(line.to_string());
            let answers = self.answers.lock().unwrap();
            answers
                .recv()
                .map_err(|_| "Input helper closed".to_string())
        }
    }

    /// An injector whose helper is slow to start (it waits for `start`) and then answers
    /// only what the test sends.
    fn held() -> (
        OsInputInjector,
        Sender<()>,
        Receiver<String>,
        Sender<String>,
    ) {
        let (start_tx, start_rx) = channel::<()>();
        let (sent_tx, sent_rx) = channel::<String>();
        let (answer_tx, answer_rx) = channel::<String>();
        let start_rx = Arc::new(Mutex::new(start_rx));
        let answers = Arc::new(Mutex::new(answer_rx));
        let starter: HelperStarter = Arc::new(move || {
            start_rx.lock().unwrap().recv().map_err(|e| e.to_string())?;
            Ok(Box::new(HeldHelper {
                sent: sent_tx.clone(),
                answers: Arc::clone(&answers),
            }) as Box<dyn LineHelper>)
        });
        (
            OsInputInjector::with_helper(starter),
            start_tx,
            sent_rx,
            answer_tx,
        )
    }

    /// Asks `look` until it gives `want` (the helper's thread answers in its own time).
    fn until<T: PartialEq + std::fmt::Debug>(want: &T, mut look: impl FnMut() -> T) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let seen = look();
            if seen == *want {
                return;
            }
            assert!(Instant::now() < deadline, "still {seen:?}, wanted {want:?}");
            std::thread::yield_now();
        }
    }

    #[test]
    fn the_desktop_is_asked_without_waiting_and_the_answer_comes_later() {
        let (inj, start, sent, answers) = held();
        // The helper has not even started: the call returns at once, knowing nothing yet.
        assert_eq!(inj.desktop_state(), DesktopSecurityState::Unknown);
        // Asking again while the first question waits sends no second one.
        assert_eq!(inj.desktop_state(), DesktopSecurityState::Unknown);
        start.send(()).unwrap();
        assert_eq!(sent.recv().unwrap(), "Q");
        assert_eq!(inj.desktop_state(), DesktopSecurityState::Unknown);
        answers.send("DESK SECURE".into()).unwrap();
        until(&DesktopSecurityState::LockedOrSecureDesktop, || {
            inj.desktop_state()
        });
        // A locked desktop refuses moves at once, without asking the helper.
        assert_eq!(
            inj.inject_pointer(PointerInjectOp::MoveDelta { dx: 1, dy: 1 }),
            InjectOutcome::SecureDesktop
        );
    }

    #[test]
    fn a_move_is_queued_at_once_and_a_refusal_is_told_by_the_next_call() {
        let (inj, start, sent, answers) = held();
        // The helper is still starting: the move is queued and the call returns.
        assert_eq!(
            inj.inject_pointer(PointerInjectOp::MoveDelta { dx: 5, dy: -3 }),
            InjectOutcome::Applied
        );
        start.send(()).unwrap();
        assert_eq!(sent.recv().unwrap(), "M 5 -3");
        // The helper says Windows refused it. The helper takes its lines in order, so once it
        // is sent the next question the refusal has been kept.
        answers.send("BLOCKED".into()).unwrap();
        assert_eq!(inj.desktop_state(), DesktopSecurityState::Unknown);
        assert_eq!(sent.recv().unwrap(), "Q");
        answers.send("DESK USER".into()).unwrap();
        // The next move hears of the refusal, and is still queued.
        assert_eq!(
            inj.inject_pointer(PointerInjectOp::Click(super::super::MouseButton::Left)),
            InjectOutcome::BlockedByPrivilege(super::super::BLOCKED_BY_WINDOWS_MSG)
        );
        assert_eq!(sent.recv().unwrap(), "C L");
        answers.send("OK".into()).unwrap();
        // A move that goes through clears the refusal.
        assert_eq!(inj.cursor_position(), None);
        assert_eq!(sent.recv().unwrap(), "P");
        answers.send("POS 1 1".into()).unwrap();
        assert_eq!(
            inj.inject_pointer(PointerInjectOp::Scroll { dx: 0, dy: 1 }),
            InjectOutcome::Applied
        );
        assert_eq!(sent.recv().unwrap(), "W 0 1");
    }

    #[test]
    fn a_click_counts_as_under_way_until_the_helper_has_done_it() {
        let (inj, start, sent, answers) = held();
        assert_eq!(inj.injections(), (0, 0));
        // Queued while the helper is still starting: it can land any time from now.
        inj.inject_pointer(PointerInjectOp::Click(super::super::MouseButton::Left));
        assert_eq!(inj.injections(), (1, 0));
        start.send(()).unwrap();
        assert_eq!(sent.recv().unwrap(), "C L");
        assert_eq!(inj.injections(), (1, 0));
        answers.send("OK".into()).unwrap();
        until(&(0, 1), || inj.injections());
    }

    /// A helper stuck on its first line until it is ended (the first one started), or one that
    /// answers every line at once (every one after it).
    struct Stuck {
        ended: Receiver<()>,
        end: Sender<()>,
        answers: bool,
    }

    impl LineHelper for Stuck {
        fn exchange(&mut self, _line: &str) -> Result<String, String> {
            if self.answers {
                return Ok("POS 3 4".into());
            }
            // Blocked on the line, as a PowerShell that waits on something that never comes.
            let _ = self.ended.recv();
            Err("Input helper closed".into())
        }

        fn ender(&self) -> Option<Ender> {
            let end = Mutex::new(self.end.clone());
            Some(Arc::new(move || {
                let _ = end.lock().unwrap().send(());
            }))
        }
    }

    #[test]
    fn a_helper_that_never_answers_is_ended_and_the_next_line_gets_a_fresh_one() {
        let starts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&starts);
        let starter: HelperStarter = Arc::new(move || {
            let n = counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let (end, ended) = channel();
            Ok(Box::new(Stuck {
                ended,
                end,
                answers: n > 0,
            }) as Box<dyn LineHelper>)
        });
        let patience = Duration::from_millis(200);
        let inj = OsInputInjector {
            link: Some(HelperLink::with_patience(starter, patience)),
        };
        // The first helper takes the line and never answers.
        assert_eq!(inj.cursor_position(), None);
        until(&1, || starts.load(std::sync::atomic::Ordering::SeqCst));
        std::thread::sleep(patience + Duration::from_millis(100));
        // Silent past its limit: said, and ended, without waiting for it.
        let asked = Instant::now();
        assert_eq!(
            inj.inject_pointer(PointerInjectOp::MoveDelta { dx: 1, dy: 0 }),
            InjectOutcome::Unavailable(STOPPED.into())
        );
        assert!(asked.elapsed() < Duration::from_millis(500));
        // The next line starts a fresh helper, which answers.
        until(&Some((3, 4)), || inj.cursor_position());
        assert_eq!(starts.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[test]
    fn the_pointers_pixel_comes_with_a_moment_no_later_than_it_was_read() {
        let (inj, start, sent, answers) = held();
        assert_eq!(inj.pointer_pixel(), None);
        start.send(()).unwrap();
        assert_eq!(sent.recv().unwrap(), "PX");
        // The helper has the line: whatever it answers was read before this answer was sent.
        let answered = Instant::now();
        answers.send("POS 1900 40".into()).unwrap();
        until(&Some((1900, 40)), || inj.pointer_pixel().map(|(at, _)| at));
        let (_, read) = inj.pointer_pixel().unwrap();
        assert!(read <= answered);
    }

    #[test]
    fn the_cursor_is_asked_without_waiting_and_comes_from_the_helper_later() {
        let (inj, start, sent, answers) = held();
        assert_eq!(inj.cursor_position(), None);
        start.send(()).unwrap();
        assert_eq!(sent.recv().unwrap(), "P");
        answers.send("POS 12 -4".into()).unwrap();
        until(&Some((12, -4)), || inj.cursor_position());
    }
}
