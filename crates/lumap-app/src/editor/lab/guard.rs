//! Person-comes-first concurrency guards for lab automation.
//!
//! When the person at the editor is dragging, typing in a field, or interacting with a modal,
//! mutating lab requests wait up to [`BUSY_WAIT`] (and return `409` if still busy). For
//! [`NO_STEAL_WINDOW`] after real platform user input, the presenter avoids switching steps
//! or selection under the user's hands.

use super::plugin;
use crate::editor::scan::Phase as ScanPhase;
use crate::editor::LumapApp;
use std::time::{Duration, Instant};

/// Maximum duration a mutating lab request waits for an active person before returning `409`.
pub const BUSY_WAIT: Duration = Duration::from_secs(10);

/// Window after recent human input during which the presenter will not steal step/selection.
pub const NO_STEAL_WINDOW: Duration = Duration::from_secs(2);

/// Returns why the person at the editor is currently busy, or `None` when idle.
#[must_use]
pub fn person_busy_reason(app: &LumapApp, shared: &plugin::Shared) -> Option<&'static str> {
    if shared.pointer_down {
        return Some("dragging with the pointer");
    }
    if shared.wants_keyboard {
        return Some("typing in a field");
    }
    if app.panels.golive {
        return Some("has Go live open");
    }
    if app.panels.settings_open {
        return Some("has Settings open");
    }
    if app.editor.pending.is_some() {
        return Some("answering a prompt");
    }
    if app
        .scan_session()
        .is_some_and(|s| matches!(s.phase(), ScanPhase::Adjust(_)))
    {
        return Some("adjusting a camera scan");
    }
    None
}

/// True when the person at the editor interacted within [`NO_STEAL_WINDOW`].
#[must_use]
pub fn person_recent(shared: &plugin::Shared, now: Instant) -> bool {
    shared
        .person_at
        .is_some_and(|at| now.saturating_duration_since(at) < NO_STEAL_WINDOW)
}
