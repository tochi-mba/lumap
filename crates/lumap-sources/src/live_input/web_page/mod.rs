//! A web page in a browser window of lumap's own, and a hand that works one shared window.
//!
//! [`opener`] looks an address up, starts the browser with a profile folder of lumap's own and
//! finds exactly the window that came of it. [`hand`] taps, scrolls and types in one window,
//! and checks at the last moment that the spot, or the keys, really go to that window. Both
//! talk to a small `PowerShell` helper (`win.rs`) one line at a time, so tests give them a
//! helper of their own ([`FakeDesktop`]) and never touch the real mouse.
//!
//! No debugging port is ever opened, and no switch that weakens the browser is ever given
//! (`browser_args`, and the test that reads it).

pub mod fake;
pub mod hand;
pub mod opener;
#[cfg(target_os = "windows")]
mod win;

pub use fake::{FakeBrowser, FakeDesktop, FakeNet, FakeWindow};
pub use hand::{Act, ActOn, Chord, HandAnswer, WindowHand};
pub use opener::{browser_args, Browser, Coming, Net, OpenAsk, OpenedWindow, PageOpener};

use super::input_inject::HelperStarter;

/// Said where there is no Windows.
pub const ERR_WINDOWS_ONLY: &str = "Opening a page on a surface, and working a shared window, \
     is only available on Windows for now.";
/// The window is gone, or its place was taken by another.
pub const ERR_GONE: &str = "That window was closed.";
/// The window belongs to a program run as administrator.
pub const ERR_ADMIN: &str = "That window belongs to a program that runs as administrator. \
     Windows only lets the computer's own mouse and keyboard work it.";
/// Something lies over the spot.
pub const ERR_COVERED: &str =
    "Something else is in front of that spot on the computer, so nothing was pressed.";
/// The computer is locked, or asks for an administrator's yes.
pub const ERR_LOCKED: &str =
    "The computer is locked, or it is asking for permission. Somebody has to answer it there.";
/// Somebody's hands are on the computer.
pub const ERR_HANDS: &str =
    "Somebody is using the computer's mouse or keyboard. Try again in a moment.";
/// Windows would not bring the window forward.
pub const ERR_BEHIND: &str = "Windows would not bring that window to the front. Click it once on \
     the computer, then try again.";
/// The tap fell on the black edge, or the window changed its size under it.
pub const ERR_OUTSIDE: &str = "That spot is not on the window any more, so nothing was pressed.";
/// Another window took the keys in the middle of a sentence.
pub const ERR_MOVED_AWAY: &str =
    "Another window came to the front, so lumap stopped typing. Check what was typed.";
/// The helper does not answer.
pub const ERR_HELPER: &str =
    "The computer did not answer. Try again; if it keeps happening, restart lumap.";
/// More was asked than the window can take.
pub const ERR_BUSY: &str = "The computer is still busy with the last taps. Try again in a moment.";

/// Somebody stopped it, covered the screens, blacked the wall out or started the show first.
pub const ERR_CALLED_OFF: &str =
    "The computer stopped it before it was done, so nothing was pressed.";

/// The sentence for one of the helper's refusals.
#[must_use]
pub fn refusal(word: &str) -> &'static str {
    match word.trim() {
        "GONE" => ERR_GONE,
        "ADMIN" => ERR_ADMIN,
        "COVERED" => ERR_COVERED,
        "LOCKED" => ERR_LOCKED,
        "HANDS" => ERR_HANDS,
        "BEHIND" => ERR_BEHIND,
        "OUTSIDE" => ERR_OUTSIDE,
        "MOVED" => ERR_MOVED_AWAY,
        _ => ERR_HELPER,
    }
}

/// How this computer's helper is started, or `None` where there is none.
#[must_use]
pub fn os_helper() -> Option<HelperStarter> {
    #[cfg(target_os = "windows")]
    {
        Some(std::sync::Arc::new(win::start))
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
