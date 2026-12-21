//! Whether `ffplay` is there, asked once for each `ffplay` and never on the thread that draws.
//!
//! Asking runs `ffplay -version`, which takes a moment and longer on a computer whose virus
//! scanner looks at each program started. The question is put on a thread of its own as soon as
//! lumap makes its players at start-up ([`ask_early`]); whoever needs the answer later
//! ([`answer`]) has it at once, and only waits when asking before it has come. Each `ffplay` is
//! asked once a run: a reload asks nothing again, and choosing another ffmpeg asks its `ffplay`.

use crate::video::{Tools, PROBE_TIMEOUT};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// One `ffplay`'s answer, and whether a thread is already asking for it.
#[derive(Default)]
struct Asked {
    answer: Arc<OnceLock<bool>>,
    asking: bool,
}

fn asked() -> &'static Mutex<HashMap<PathBuf, Asked>> {
    static ASKED: OnceLock<Mutex<HashMap<PathBuf, Asked>>> = OnceLock::new();
    ASKED.get_or_init(Mutex::default)
}

/// The answer for `program`, and whether this caller is the first to want it asked aside.
fn slot(program: &Path, aside: bool) -> (Arc<OnceLock<bool>>, bool) {
    let mut asked = asked().lock().unwrap_or_else(PoisonError::into_inner);
    let entry = asked.entry(program.to_path_buf()).or_default();
    let first = aside && !entry.asking && entry.answer.get().is_none();
    if first {
        entry.asking = true;
    }
    (Arc::clone(&entry.answer), first)
}

/// True when `program` answers `-version` within [`PROBE_TIMEOUT`].
fn runs(program: &Path) -> bool {
    let mut command = crate::live_input::background(program);
    command.arg("-version").stdin(Stdio::null());
    crate::video::probe::run_with_timeout(&mut command, PROBE_TIMEOUT, Path::new(""), program)
        .is_ok_and(|out| out.status.success())
}

/// Starts asking whether `program` is there, through `check`, on a thread of its own, unless it
/// is answered or being asked already. Never waits.
pub(crate) fn ask_early_with(program: &Path, check: impl FnOnce(&Path) -> bool + Send + 'static) {
    let (answer, first) = slot(program, true);
    if !first {
        return;
    }
    let asked_for = program.to_path_buf();
    let spawned = std::thread::Builder::new()
        .name("lumap-ffplay-check".into())
        .spawn(move || {
            answer.get_or_init(|| check(&asked_for));
        });
    if spawned.is_err() {
        // Nobody asks aside: the first to need the answer asks.
        if let Some(entry) = asked()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(program)
        {
            entry.asking = false;
        }
    }
}

/// Starts asking whether the `ffplay` beside `tools`' ffmpeg is there. Never waits.
pub fn ask_early(tools: &Tools) {
    ask_early_with(&super::ffplay(tools), runs);
}

/// What `program` answered, without waiting: `None` while nobody has the answer yet.
#[cfg(test)]
#[must_use]
fn answered(program: &Path) -> Option<bool> {
    slot(program, false).0.get().copied()
}

/// Whether `program` is there, through `check`: at once when it has been answered, else waiting
/// for the thread asking it (or asking here when none is).
pub(crate) fn answer_with(program: &Path, check: impl FnOnce(&Path) -> bool) -> bool {
    let (answer, _) = slot(program, false);
    *answer.get_or_init(|| check(program))
}

/// Whether the `ffplay` beside `tools`' ffmpeg is there (see [`answer_with`]).
#[must_use]
pub fn answer(tools: &Tools) -> bool {
    answer_program(&super::ffplay(tools))
}

/// Whether the `ffplay` at `program` is there (see [`answer_with`]).
#[must_use]
pub(crate) fn answer_program(program: &Path) -> bool {
    answer_with(program, runs)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn ffplay_is_asked_aside_once_and_the_answer_comes_later() {
        let program = PathBuf::from(format!("/test/lumap-held-ffplay-{}", std::process::id()));
        let (release, held) = channel::<()>();
        let asked_count = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked_count);
        // The check waits for the test: asking early must return before it ends.
        ask_early_with(&program, move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            held.recv().is_ok()
        });
        assert_eq!(answered(&program), None, "the answer has not come yet");
        // Asking early again starts no second check.
        ask_early_with(&program, |_| panic!("asked twice"));
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        while answered(&program).is_none() {
            assert!(Instant::now() < deadline, "the answer never came");
            std::thread::yield_now();
        }
        assert_eq!(answered(&program), Some(true));
        // Once answered, whoever needs it has it without another check.
        assert!(answer_with(&program, |_| panic!("asked again")));
        assert_eq!(asked_count.load(Ordering::SeqCst), 1);
    }
}
