//! Person-comes-first concurrency guards for lab automation.
//!
//! When the person at the editor is dragging, typing in a field, or interacting with a modal,
//! mutating lab requests wait up to `BUSY_WAIT` (and return `409` if still busy). For
//! [`NO_STEAL_WINDOW`] after real platform user input, the presenter avoids switching steps
//! or selection under the user's hands.
//!
//! Only a person holds the lab up, never the lab itself: the caret its `type` left in a field, a
//! dialog its click opened and a scan it started are its own to go on with. And only a person
//! who is there: after [`AWAY`] without a key, a click or a move, nothing that was left open
//! counts any more.
//!
//! A phone's question and the web pages of `web_page_ui.rs` are a person's alone. While such a
//! question is up the lab can press nothing at all, and [`lab_was_last`] tells the editor whose
//! click it has just heard.

use super::plugin::{Opened, Shared};
use crate::editor::scan::Phase as ScanPhase;
use crate::editor::LumapApp;
use lumap_control::lab::{Action, LabRequest};
use std::time::{Duration, Instant};

pub use lumap_session::lab::guard::NO_STEAL_WINDOW;
use lumap_session::lab::guard::{AWAY, TYPING_WINDOW};

/// Returns why the person at the editor is currently busy, or `None` when idle.
#[must_use]
pub fn person_busy_reason(app: &LumapApp, shared: &Shared, now: Instant) -> Option<&'static str> {
    hands_busy(app, shared, now).or_else(|| adjusting_a_scan(app, shared, now))
}

/// Why `request` has to wait for the person at the editor, or `None` when it can go on: it
/// changes nothing, nobody is busy, or it answers the very scan that waits.
#[must_use]
pub fn holds_up(
    app: &LumapApp,
    shared: &Shared,
    request: &LabRequest,
    now: Instant,
) -> Option<&'static str> {
    if !request.is_mutating() {
        return None;
    }
    // Not only its yes: whatever is clicked now could be the question's next frame.
    if matches!(request, LabRequest::UiInput(_)) && app.editor.window_question().is_some() {
        return Some("answering a phone's question");
    }
    hands_busy(app, shared, now)
        .or_else(|| adjusting_a_scan(app, shared, now).filter(|_| !answers_a_scan(request)))
}

/// Sees which dialogs are open and who opened them; call once a frame, before any request is
/// looked at.
pub fn watch_dialogs(app: &LumapApp, shared: &mut Shared, now: Instant) {
    let pressed = shared.pressed_at;
    // The lab's if its events were the last thing done here, a moment ago.
    let by_lab = shared
        .lab_at
        .is_some_and(|at| within(Some(at), NO_STEAL_WINDOW, now) && pressed.is_none_or(|p| p < at));
    let seen = |was: Option<Opened>, open: bool| {
        open.then(|| match was {
            None => Opened { at: now, by_lab },
            // A person who clicks or types in it has taken it over.
            Some(o) => Opened {
                by_lab: o.by_lab && pressed.is_none_or(|p| p <= o.at),
                ..o
            },
        })
    };
    shared.golive = seen(shared.golive, app.panels.golive);
    shared.settings = seen(shared.settings, app.panels.settings_open);
    shared.prompt = seen(shared.prompt, app.editor.pending.is_some());
    shared.asks = seen(shared.asks, asks(app));
}

/// True while the show's own questions stand over the editor.
fn asks(app: &LumapApp) -> bool {
    crate::editor::panels::steps::smart_home_calls::stands_open(
        &app.editor,
        app.panels.golive || app.panels.settings_open,
    )
}

/// The last click or key at the editor came from the lab. One in the same frame as a person's
/// counts as the lab's.
#[must_use]
pub fn lab_was_last(shared: &Shared) -> bool {
    shared
        .lab_at
        .is_some_and(|lab| shared.pressed_at.is_none_or(|person| person <= lab))
}

/// True when the person at the editor interacted within [`NO_STEAL_WINDOW`].
#[must_use]
pub fn person_recent(shared: &Shared, now: Instant) -> bool {
    within(shared.person_at, NO_STEAL_WINDOW, now)
}

/// True when `at` is less than `window` ago.
fn within(at: Option<Instant>, window: Duration, now: Instant) -> bool {
    at.is_some_and(|at| now.saturating_duration_since(at) < window)
}

/// What a person has under their hands, whatever is asked of the lab.
fn hands_busy(app: &LumapApp, shared: &Shared, now: Instant) -> Option<&'static str> {
    // A person holds the button until it is let go, or until they have long been gone.
    if shared.pointer_down
        && shared
            .person_at
            .is_none_or(|at| within(Some(at), AWAY, now))
    {
        return Some("dragging with the pointer");
    }
    // The caret is the lab's when its events came after the person's last key or click.
    let lab_caret = shared
        .lab_at
        .is_some_and(|lab| shared.pressed_at.is_none_or(|p| p < lab));
    if shared.wants_keyboard && !lab_caret && within(shared.person_at, TYPING_WINDOW, now) {
        return Some("typing in a field");
    }
    let theirs = |open: bool, dialog: Option<Opened>| {
        open && dialog.is_none_or(|o| {
            !o.by_lab && (within(Some(o.at), AWAY, now) || within(shared.person_at, AWAY, now))
        })
    };
    if theirs(app.panels.golive, shared.golive) {
        return Some("has Go live open");
    }
    if theirs(app.panels.settings_open, shared.settings) {
        return Some("has Settings open");
    }
    if theirs(app.editor.pending.is_some(), shared.prompt) {
        return Some("answering a prompt");
    }
    if theirs(shared.asks.is_some(), shared.asks) {
        return Some("answering what the show asks");
    }
    None
}

/// A scan a person started has stopped for them to put the camera right. One the lab started
/// waits for the lab.
fn adjusting_a_scan(app: &LumapApp, shared: &Shared, now: Instant) -> Option<&'static str> {
    let waits = app
        .scan_session()
        .is_some_and(|s| matches!(s.phase(), ScanPhase::Adjust(_)));
    let there = shared
        .person_at
        .is_none_or(|at| within(Some(at), AWAY, now));
    (waits && !app.live.lab_scan && there).then_some("adjusting a camera scan")
}

/// The requests that answer a scan waiting for its camera to be put right: going on with it,
/// starting it again, or the buttons of its own sheet.
fn answers_a_scan(request: &LabRequest) -> bool {
    match request {
        LabRequest::Scan { .. } | LabRequest::Realign | LabRequest::UiInput(_) => true,
        LabRequest::Act(actions) => matches!(actions.first(), Some(Action::ScanControl { .. })),
        _ => false,
    }
}
