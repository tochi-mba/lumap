//! The input helper's own thread: the frame loop never waits for it.
//!
//! The Windows helper is a `PowerShell` process that compiles its code when it starts (a second
//! or more) and answers one line at a time. Asking it from the frame loop held up every frame
//! of a show with a screen in it four times a second, and for ever when it hung. Here it lives
//! on a thread of its own: a move or a key is queued and the call returns at once, and the
//! desktop's state and the cursor are answered from what the helper said last while a fresh
//! answer is asked for. A move the helper could not make is reported by the next call.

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
}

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
}

impl Ask {
    fn line(&self) -> &str {
        match self {
            Self::Inject(line) => line,
            Self::Desk => "Q",
            Self::Cursor => "P",
        }
    }
}

/// What the helper said last.
#[derive(Debug)]
struct Heard {
    desktop: DesktopSecurityState,
    cursor: Option<(i32, i32)>,
    /// What went wrong with the last move or key, until one goes through.
    fault: Option<InjectOutcome>,
    desk_asked: bool,
    cursor_asked: bool,
    /// When the helper was handed the line it is working on.
    busy_since: Option<Instant>,
}

impl Heard {
    fn silent(&self) -> bool {
        self.busy_since.is_some_and(|at| at.elapsed() >= SILENT)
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
        Self {
            start,
            queue: OnceLock::new(),
            heard: Arc::new(Mutex::new(Heard {
                desktop: DesktopSecurityState::Unknown,
                cursor: None,
                fault: None,
                desk_asked: false,
                cursor_asked: false,
                busy_since: None,
            })),
        }
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        lock(&self.heard)
    }

    fn queue(&self) -> Option<&SyncSender<Ask>> {
        self.queue
            .get_or_init(|| serve_aside(Arc::clone(&self.start), Arc::clone(&self.heard)))
            .as_ref()
    }

    /// Queues one move or key line. Never waits.
    pub(super) fn inject(&self, line: String) -> InjectOutcome {
        let fault = {
            let heard = self.heard();
            if heard.desktop == DesktopSecurityState::LockedOrSecureDesktop {
                return InjectOutcome::SecureDesktop;
            }
            if heard.silent() {
                return InjectOutcome::Unavailable(STOPPED.into());
            }
            heard.fault.clone()
        };
        let Some(queue) = self.queue() else {
            return InjectOutcome::Unavailable(STOPPED.into());
        };
        match queue.try_send(Ask::Inject(line)) {
            Ok(()) => fault.unwrap_or(InjectOutcome::Applied),
            Err(TrySendError::Full(_)) => InjectOutcome::Unavailable(BUSY.into()),
            Err(TrySendError::Disconnected(_)) => InjectOutcome::Unavailable(STOPPED.into()),
        }
    }

    /// The desktop's state as the helper said it last, asking it afresh. Never waits.
    pub(super) fn desktop_state(&self) -> DesktopSecurityState {
        let (state, ask) = {
            let mut heard = self.heard();
            if heard.silent() {
                return DesktopSecurityState::Unknown;
            }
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
        let (cursor, ask) = {
            let mut heard = self.heard();
            if heard.silent() {
                return None;
            }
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
        lock(heard).busy_since = Some(Instant::now());
        let reply = answer(start, &mut helper, &mut rest_until, ask.line());
        let mut heard = lock(heard);
        heard.busy_since = None;
        match ask {
            Ask::Inject(_) => {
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
        }
    }
}

/// One line through the helper, starting it when it is not running (and has rested).
fn answer(
    start: &HelperStarter,
    helper: &mut Option<Box<dyn LineHelper>>,
    rest_until: &mut Option<Instant>,
    line: &str,
) -> Result<String, String> {
    if helper.is_none() {
        if rest_until.is_some_and(|until| Instant::now() < until) {
            return Err("The computer's input helper is not running.".into());
        }
        match start() {
            Ok(started) => *helper = Some(started),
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
        *rest_until = Some(Instant::now() + REST);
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
    fn the_cursor_is_asked_without_waiting_and_comes_from_the_helper_later() {
        let (inj, start, sent, answers) = held();
        assert_eq!(inj.cursor_position(), None);
        start.send(()).unwrap();
        assert_eq!(sent.recv().unwrap(), "P");
        answers.send("POS 12 -4".into()).unwrap();
        until(&Some((12, -4)), || inj.cursor_position());
    }
}
