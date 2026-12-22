//! One lumap at a time. Two editors on one computer fight over the projector windows, the OSC,
//! remote and lab ports, the autosave, `last-night.toml` and the settings (the last to write
//! wins), which happens when lumap starts with the computer and somebody opens it by hand too.
//!
//! The editor and `lumap show` hold the system's lock on a marker file beside the settings for
//! as long as they run (see [`lumap_session::folders::hold_lock`]). The system lets go of it
//! when the process ends, however it ends, so a crash never leaves lumap refusing to start; the
//! file staying behind means nothing. A second start finds the lock held, says so in a plain
//! sentence and closes. One started with a show (a double-click on it) first hands the show to
//! the open lumap (see [`hand_to_the_open_one`] and [`lumap_control::hand_over`]), which opens
//! it as Menu > Open does and comes forward, and closes quietly. The headless commands
//! (`render`, `validate`, `migrate`, `new` and the rest) never ask for it: they run beside an
//! open editor. A lumap that started itself again
//! after the graphics card stopped answering waits for the one before to finish ending.
//!
//! A process stuck in the graphics driver can outlast that wait, and the restart starts
//! without the lock rather than leave the wall dark. It then keeps asking for the lock on a
//! thread of its own, every [`POLL`], and keeps it from the moment the stuck one ends, in the
//! same [`Guard`] a lock taken at start lives in. While the stuck one lives it holds the lock,
//! so a start by hand is turned away; between its end and the next ask (at most one [`POLL`],
//! a tenth of a second) a start by hand could get in, and the restart then never gets the lock.
//!
//! The marker sits in the settings folder, so `LUMAP_CONFIG_DIR` pointing somewhere else is a
//! lumap of its own, and a test build's lock is inside its own sandbox.

use lumap_control::hand_over;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The marker's name, beside `settings.toml`.
pub const FILE: &str = "lumap.lock";

/// How long a lumap that started itself again waits for the one before to let go: that one
/// ends straight after starting it, but a process stuck in the graphics driver can take a while.
pub const RESTART_WAIT: Duration = Duration::from_secs(20);

/// How often the lock is asked for again while waiting, and by a restart that started without
/// it: the longest a start by hand could slip in after the lumap before ends.
pub const POLL: Duration = Duration::from_millis(100);

/// What a second lumap says before it closes.
pub const ALREADY_OPEN: &str = "lumap is open already on this computer, so this second one has \
     closed. Use the lumap window that is open, or close it and then start lumap again.";

/// The exit code of a start turned away because lumap is open already.
pub const ALREADY_OPEN_CODE: u8 = 4;

/// What asking for the lock came to.
#[derive(Debug)]
pub enum Start {
    /// This is the only lumap: keep the file open for as long as the editor runs.
    Only(File),
    /// Another lumap holds the lock.
    AlreadyOpen,
    /// The marker could not be made or opened (no settings folder, a read-only one): lumap
    /// starts without the guard rather than not at all.
    Unguarded,
}

/// Where the marker is: beside the settings file, or nowhere when there is no settings folder.
#[must_use]
pub fn marker() -> Option<PathBuf> {
    crate::settings::settings_path().map(|p| p.with_file_name(FILE))
}

/// Asks for the lock on `marker`, asking again until `wait` has passed while another lumap
/// holds it.
#[must_use]
pub fn take(marker: Option<&Path>, wait: Duration) -> Start {
    let Some(marker) = marker else {
        return Start::Unguarded;
    };
    let until = Instant::now() + wait;
    loop {
        match lumap_session::folders::hold_lock(marker) {
            Ok(file) => return Start::Only(file),
            Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(POLL),
            Err(TryLockError::WouldBlock) => return Start::AlreadyOpen,
            Err(TryLockError::Error(e)) => {
                log::warn!("could not make the one-lumap marker, starting without it: {e}");
                return Start::Unguarded;
            }
        }
    }
}

/// The one-lumap lock of a running editor: the open marker, or nothing while it runs without
/// one. Kept for as long as the editor runs; dropping it lets the lock go. A restart that
/// started without the lock has it filled in by [`take_later`] once the lumap before ends.
#[derive(Debug)]
pub struct Guard {
    slot: Arc<Mutex<Option<File>>>,
}

/// True once this process holds the lock (see [`alone`]).
static HELD: AtomicBool = AtomicBool::new(false);

/// Said when another lumap holds the lock.
pub const ANOTHER_OPEN: &str = "Another lumap is open on this computer, and lumap cannot see what its Undo and Redo bring back. Close it first.";

/// Ok when no other lumap with these settings is open: this one holds the lock, or nobody does.
/// An editor started with another settings folder is not seen.
///
/// # Errors
///
/// [`ANOTHER_OPEN`] while another lumap holds the lock, and a sentence when it cannot be asked.
pub fn alone() -> Result<(), &'static str> {
    if HELD.load(Ordering::Relaxed) {
        return Ok(());
    }
    let Some(marker) = marker() else {
        return Err(
            "lumap has no settings folder here, so it cannot tell whether another lumap is open.",
        );
    };
    // Asked a few times: another thread of this lumap may be asking at the same moment.
    for _ in 0..5 {
        match lumap_session::folders::hold_lock(&marker) {
            Ok(_) => return Ok(()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(40)),
            Err(TryLockError::Error(_)) => {
                return Err("lumap could not tell whether another lumap is open on this computer.")
            }
        }
    }
    Err(ANOTHER_OPEN)
}

impl Guard {
    fn with(file: Option<File>) -> Self {
        if file.is_some() {
            HELD.store(true, Ordering::Relaxed);
        }
        Self {
            slot: Arc::new(Mutex::new(file)),
        }
    }

    /// True when this lumap holds the lock now.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }
}

/// The lock for an editor about to start, kept open while it runs (a [`Guard`] holding nothing
/// when it starts without one), or `Err` when another lumap is open and this one is to close.
///
/// A lumap that started itself again (`resumed`) waits up to `restart_wait` for the one before
/// to end, and starts even if it has not by then: the show coming back matters more, and the
/// one before is on its way out. It then takes the lock as soon as that one ends (see
/// [`take_later`]).
///
/// # Errors
///
/// [`AlreadyOpen`] when another lumap holds the lock and this is not a restart.
pub fn guard(
    marker: Option<&Path>,
    resumed: bool,
    restart_wait: Duration,
) -> Result<Guard, AlreadyOpen> {
    let wait = if resumed {
        restart_wait
    } else {
        Duration::ZERO
    };
    match take(marker, wait) {
        Start::Only(file) => Ok(Guard::with(Some(file))),
        Start::Unguarded => Ok(Guard::with(None)),
        Start::AlreadyOpen if resumed => {
            log::warn!(
                "the lumap before this restart still holds the one-lumap marker after {} s; \
                 starting anyway and taking it once that one ends",
                restart_wait.as_secs()
            );
            let guard = Guard::with(None);
            if let Some(marker) = marker {
                take_later(marker.to_path_buf(), &guard);
            }
            Ok(guard)
        }
        Start::AlreadyOpen => Err(AlreadyOpen),
    }
}

/// Asks for the lock on `marker` every [`POLL`] on a thread of its own and puts it in `guard`
/// once it is free. The thread holds only a weak link to the guard, so it stops at the next
/// ask after the guard is dropped and never takes the lock for an editor that has ended; it is
/// never joined, and the process ending stops it too.
fn take_later(marker: PathBuf, guard: &Guard) {
    let slot = Arc::downgrade(&guard.slot);
    let spawned = std::thread::Builder::new()
        .name("one-lumap-later".into())
        .spawn(move || keep_asking(&marker, &slot));
    if let Err(e) = spawned {
        log::warn!("could not keep asking for the one-lumap marker: {e}");
    }
}

fn keep_asking(marker: &Path, slot: &Weak<Mutex<Option<File>>>) {
    loop {
        std::thread::sleep(POLL);
        let Some(slot) = slot.upgrade() else {
            return;
        };
        match lumap_session::folders::hold_lock(marker) {
            Ok(file) => {
                *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(file);
                HELD.store(true, Ordering::Relaxed);
                log::info!("the lumap before this restart has ended; this one holds the marker");
                return;
            }
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) => {
                log::warn!("stopped asking for the one-lumap marker: {e}");
                return;
            }
        }
    }
}

/// Another lumap is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyOpen;

/// True when a person is likely at the screen of a start turned away, so a message box may wait
/// for their click: not a lab start (`--lab`, an agent or a script drives it), not a start with
/// the computer (`lumap show --start-up`) and not lumap starting itself again (`resumed`).
#[must_use]
pub fn asks_with_a_box(lab: bool, start_up: bool, resumed: bool) -> bool {
    !lab && !start_up && !resumed
}

/// Says [`ALREADY_OPEN`] in the log (which the console mirrors) and, for a start a person made
/// (`with_a_box`, see [`asks_with_a_box`]), in a message box, as a lumap started from the Start
/// menu has no console. An unattended start never waits on a box nobody will click. Gives the
/// exit code to close with.
pub fn say_already_open(with_a_box: bool) -> ExitCode {
    log::warn!("{ALREADY_OPEN}");
    if with_a_box {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title("lumap is open already")
            .set_description(ALREADY_OPEN)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    ExitCode::from(ALREADY_OPEN_CODE)
}

/// What a second lumap says when it handed its show over and the open one is running a show.
pub const SHOW_RUNNING: &str = "lumap is open already on this computer and a show is running \
     in it, so your show was not opened and this second one has closed. Open your show in that \
     lumap once the show is over.";

/// What a second lumap says when it handed its show over and the open one is waiting for an
/// answer to a question in its window (unsaved changes, say), which a show handed over must
/// never answer for the person.
pub const WAITING: &str = "lumap is open already on this computer and is waiting for you to \
     answer a question in its window, so your show was not opened and this second one has \
     closed. Answer the question in that lumap, then open your show again.";

/// Says [`SHOW_RUNNING`] the way [`say_already_open`] says its sentence, and gives the same
/// exit code.
pub fn say_show_running(with_a_box: bool) -> ExitCode {
    say_and_close("A show is running in lumap", SHOW_RUNNING, with_a_box)
}

/// Says [`WAITING`] the way [`say_already_open`] says its sentence, and gives the same exit
/// code. The open lumap has come forward by then, with its question.
pub fn say_waiting(with_a_box: bool) -> ExitCode {
    say_and_close("lumap is waiting for an answer", WAITING, with_a_box)
}

fn say_and_close(title: &str, text: &str, with_a_box: bool) -> ExitCode {
    log::warn!("{text}");
    if with_a_box {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    ExitCode::from(ALREADY_OPEN_CODE)
}

/// Hands `show` to the lumap holding the lock on `marker`, through the file it keeps beside
/// it (see [`lumap_control::hand_over`]). Nothing when there is no marker or the hand-over did
/// not come off in time (the log says why): the caller then says lumap is open already.
#[must_use]
pub fn hand_to_the_open_one(
    marker: Option<&Path>,
    show: &Path,
    within: Duration,
) -> Option<hand_over::Answer> {
    let dir = marker?.parent()?;
    let show = std::path::absolute(show).ok()?;
    match hand_over::hand(dir, &show, within) {
        Ok(answer) => Some(answer),
        Err(why) => {
            log::info!("could not hand the show to the lumap that is open: {why}");
            None
        }
    }
}

/// The open editor's hand-over listener, reached from its frame (see [`handed`]).
static LISTENING: Mutex<Option<hand_over::Listener>> = Mutex::new(None);

/// Keeps this lumap listening for shows a second start hands over; dropping it stops that and
/// takes the listener's file away.
#[derive(Debug)]
pub struct Listening;

impl Drop for Listening {
    fn drop(&mut self) {
        LISTENING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

/// Starts listening for shows a second start hands over, beside `marker`. A lumap that cannot
/// listen still runs; a second start then says lumap is open already, as before. It does not
/// listen from a settings folder whose files others could read (on Windows, one outside the
/// user's profile: see [`lumap_control::platform::folder_is_private`]), as the keys would be
/// readable there; a file a lumap before left there is taken away either way.
#[must_use]
pub fn listen(marker: Option<&Path>) -> Listening {
    if let Some(dir) = marker.and_then(Path::parent) {
        if !lumap_control::platform::folder_is_private(dir) {
            log::warn!(
                "the settings folder is outside your user profile, where others may read its \
                 files, so a second start cannot hand its show to this lumap"
            );
            hand_over::forget(dir);
            return Listening;
        }
        match hand_over::Listener::start(dir) {
            Ok(listener) => {
                *LISTENING.lock().unwrap_or_else(PoisonError::into_inner) = Some(listener);
            }
            Err(e) => log::warn!("a second start cannot hand its show to this lumap: {e}"),
        }
    }
    Listening
}

/// The shows handed over since the last frame; the listener wakes `ctx` when one comes. `live`
/// is what the installer hears when it asks whether lumap may be closed.
pub fn handed(ctx: &egui::Context, live: bool) -> Vec<hand_over::Asked> {
    let slot = LISTENING.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(listener) = slot.as_ref() else {
        return Vec::new();
    };
    listener.tell(live);
    listener.wake.attach(|| {
        let ctx = ctx.clone();
        Box::new(move || ctx.request_repaint())
    });
    listener.drain()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A marker inside this test process's sandbox, in a folder of its own per test.
    fn marker_in(name: &str) -> PathBuf {
        lumap_session::folders::sandbox_root()
            .join("one-lumap")
            .join(name)
            .join(FILE)
    }

    #[test]
    fn the_marker_sits_beside_the_settings_inside_the_sandbox() {
        let marker = marker().unwrap();
        assert_eq!(
            marker.parent(),
            crate::settings::settings_path().unwrap().parent()
        );
        assert!(
            marker.starts_with(lumap_session::folders::sandbox_root())
                || std::env::var_os("LUMAP_CONFIG_DIR").is_some(),
            "a test never locks the real settings folder: {}",
            marker.display()
        );
    }

    #[test]
    fn a_second_editor_is_turned_away_while_the_first_runs() {
        let marker = marker_in("second");
        let first = guard(Some(&marker), false, RESTART_WAIT).unwrap();
        assert!(first.holds(), "the first lumap holds the lock");
        let started = Instant::now();
        assert!(matches!(
            guard(Some(&marker), false, RESTART_WAIT),
            Err(AlreadyOpen)
        ));
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "a second start by hand does not wait for the first"
        );
        drop(first);
        assert!(guard(Some(&marker), false, RESTART_WAIT).unwrap().holds());
    }

    #[test]
    fn the_marker_left_behind_by_an_ended_lumap_turns_nobody_away() {
        let marker = marker_in("leftover");
        std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
        std::fs::write(&marker, b"from a lumap that crashed").unwrap();
        assert!(matches!(
            take(Some(&marker), Duration::ZERO),
            Start::Only(_)
        ));
    }

    #[test]
    fn a_restart_waits_for_the_lumap_before_to_end() {
        let marker = marker_in("restart");
        let before = guard(Some(&marker), false, RESTART_WAIT).unwrap();
        let ending = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            drop(before);
        });
        let started = Instant::now();
        let held = guard(Some(&marker), true, RESTART_WAIT).unwrap();
        assert!(held.holds(), "the restart took the lock once it was let go");
        assert!(started.elapsed() >= Duration::from_millis(300), "it waited");
        ending.join().unwrap();
    }

    #[test]
    fn a_restart_starts_anyway_when_the_lumap_before_never_lets_go() {
        let marker = marker_in("stuck");
        let _before = guard(Some(&marker), false, RESTART_WAIT).unwrap();
        let wait = Duration::from_millis(300);
        let started = Instant::now();
        assert!(!guard(Some(&marker), true, wait).unwrap().holds());
        assert!(started.elapsed() >= wait);
    }

    /// Asks `guard` until it holds the lock or `within` has passed.
    fn holds_within(guard: &Guard, within: Duration) -> bool {
        let until = Instant::now() + within;
        while Instant::now() < until {
            if guard.holds() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        guard.holds()
    }

    #[test]
    fn a_restart_that_started_without_the_lock_takes_it_once_the_lumap_before_ends() {
        let marker = marker_in("later");
        let stuck = guard(Some(&marker), false, RESTART_WAIT).unwrap();
        let restart = guard(Some(&marker), true, Duration::from_millis(200)).unwrap();
        assert!(!restart.holds(), "it started without the lock");
        assert!(
            matches!(guard(Some(&marker), false, RESTART_WAIT), Err(AlreadyOpen)),
            "while the stuck lumap lives, a start by hand is turned away"
        );
        drop(stuck);
        assert!(
            holds_within(&restart, Duration::from_secs(5)),
            "the restart took the lock soon after the stuck lumap ended"
        );
        assert!(
            matches!(guard(Some(&marker), false, RESTART_WAIT), Err(AlreadyOpen)),
            "a start by hand after that is turned away"
        );
        drop(restart);
        assert!(
            guard(Some(&marker), false, RESTART_WAIT).unwrap().holds(),
            "the restart's lock went when its guard did"
        );
    }

    #[test]
    fn a_restart_that_ended_without_the_lock_never_takes_it_afterwards() {
        let marker = marker_in("later-ended");
        let stuck = guard(Some(&marker), false, RESTART_WAIT).unwrap();
        let restart = guard(Some(&marker), true, Duration::from_millis(200)).unwrap();
        drop(restart);
        std::thread::sleep(POLL * 3);
        drop(stuck);
        std::thread::sleep(POLL * 5);
        assert!(
            guard(Some(&marker), false, RESTART_WAIT).unwrap().holds(),
            "nothing is left asking for the lock once the restart's guard is gone"
        );
    }

    #[test]
    fn only_a_start_a_person_made_waits_on_the_already_open_box() {
        assert!(asks_with_a_box(false, false, false), "a start by hand");
        assert!(!asks_with_a_box(true, false, false), "lumap --lab");
        assert!(
            !asks_with_a_box(false, true, false),
            "lumap show --start-up"
        );
        assert!(!asks_with_a_box(false, false, true), "a restart");
        // Unattended, it closes at once with the code, and nothing waits for a click.
        let started = Instant::now();
        assert_eq!(say_already_open(false), ExitCode::from(ALREADY_OPEN_CODE));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn no_settings_folder_or_an_unusable_one_starts_without_the_guard() {
        assert!(matches!(take(None, Duration::ZERO), Start::Unguarded));
        let blocked = lumap_session::folders::sandbox_root().join("one-lumap-a-file");
        std::fs::write(&blocked, b"not a folder").unwrap();
        let marker = blocked.join(FILE);
        assert!(matches!(
            take(Some(&marker), Duration::ZERO),
            Start::Unguarded
        ));
        assert!(!guard(Some(&marker), false, RESTART_WAIT).unwrap().holds());
    }
}
