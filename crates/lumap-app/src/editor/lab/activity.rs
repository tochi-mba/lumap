//! Visible activity log of other programs (the lab, and an AI over the network), and the
//! top-bar pill / toast summaries.

use lumap_control::lab::{Action, LabRequest, Pace};
use serde::Serialize;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Maximum number of recent lab entries kept for the pill popover and `/lab/activity`.
const MAX_ENTRIES: usize = 50;
/// How long the pill stays in its `"working"` state after the last lab action completes.
const WORKING_LINGER: Duration = Duration::from_secs(3);

/// One recorded lab request / intent in the activity popover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActivityEntry {
    /// Monotonic sequence number (1-based).
    pub seq: u64,
    /// Wall-clock `HH:MM:SS` UTC timestamp.
    pub time: String,
    /// Client label (`"Lab"`, or `X-Lumap-Lab-Client` such as `"Claude"`).
    pub who: String,
    /// Plain-language description of what ran.
    pub summary: String,
    /// True when accepted / succeeded.
    pub ok: bool,
    /// Error message when refused (e.g. `Paused at the editor`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Who a request over MCP or the companion API is said to be from.
const OUTSIDE_AI: &str = "Outside AI";

/// Shared UI state for the top-bar pill, toasts, and show-mode line. Whether other programs are
/// paused is the editor's (`Editor::outside_paused`).
#[derive(Debug, Default, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct LabUiState {
    /// True once `--lab` is active or any lab request has arrived in-process.
    pub active: bool,
    /// True once an outside AI asked for a change over the network (MCP, the companion API).
    pub outside_seen: bool,
    /// Last sanitized `X-Lumap-Lab-Client` header seen (e.g. `"Claude"`).
    pub client_name: Option<String>,
    /// True while any async `LabCore` wait is currently in flight.
    pub busy: bool,
    /// Timestamp of the last lab request.
    pub last_activity_at: Option<Instant>,
    /// Single compact line rendered on the Show Mode booth screen.
    pub last_line: Option<String>,
    /// Up to 50 recent entries (oldest at front, newest at back).
    pub entries: VecDeque<ActivityEntry>,
    /// Next sequence number.
    pub next_seq: u64,
    /// True while the pill's activity popover is open.
    pub popover_open: bool,
    /// Active long-task progress card (closeup, check, placed, preview, /lab/record).
    pub progress: Option<super::progress::TaskProgress>,
    /// Set by the floating progress card's `"Stop"` button to cancel active long tasks.
    pub stop_requested: bool,
    /// Current visible pace (`instant`, `watch`, `slow`).
    pub pace: Pace,
    /// Upcoming action preview sentence in `slow` pace (`"Lab is about to: ..."`).
    pub upcoming: Option<String>,
    /// Presenter navigation & foreground highlight ring state.
    pub presenter: super::presenter::PresenterState,
}

impl LabUiState {
    /// True once another program has been at work here, so the pill is there to pause it.
    #[must_use]
    pub fn seen(&self) -> bool {
        self.active || self.outside_seen
    }

    /// Who is at work: `X-Lumap-Lab-Client` or `"Lab"`, or the outside AI when there is no lab.
    #[must_use]
    pub fn display_name(&self) -> &str {
        let other = if self.outside_seen && !self.active {
            OUTSIDE_AI
        } else {
            "Lab"
        };
        self.client_name.as_deref().unwrap_or(other)
    }

    /// True while a request is running or finished within the last 3 seconds.
    #[must_use]
    pub fn is_working(&self, now: Instant) -> bool {
        self.busy
            || self
                .last_activity_at
                .is_some_and(|at| now.saturating_duration_since(at) < WORKING_LINGER)
    }

    /// Accessible label shown on the top-bar pill (idle, at work, or `paused`).
    #[must_use]
    pub fn pill_label(&self, now: Instant, paused: bool) -> String {
        let who = self.display_name();
        if paused {
            format!("{who} paused")
        } else if self.is_working(now) {
            format!("{who} is working here")
        } else {
            who.to_string()
        }
    }

    /// Records an entry (capping at 50), updates `last_line`, and returns a toast sentence.
    pub fn record(
        &mut self,
        who: &str,
        summary: String,
        ok: bool,
        error: Option<String>,
        now: Instant,
    ) -> String {
        self.active = true;
        self.last_activity_at = Some(now);
        self.next_seq = self.next_seq.saturating_add(1);
        let line = match &error {
            Some(err) if !ok => format!("{who} couldn't {summary}: {err}"),
            _ => format!("{who}: {summary}"),
        };
        self.last_line = Some(line.clone());
        self.entries.push_back(ActivityEntry {
            seq: self.next_seq,
            time: utc_hms(),
            who: who.to_string(),
            summary,
            ok,
            error,
        });
        while self.entries.len() > MAX_ENTRIES {
            self.entries.pop_front();
        }
        line
    }
}

fn utc_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

/// Concise plain-language summary for a [`LabRequest`] shown in toasts and the popover.
#[must_use]
pub fn describe_request(req: &LabRequest) -> String {
    match req {
        LabRequest::Act(actions) => {
            let names: Vec<String> = actions
                .iter()
                .filter(|a| !matches!(a, Action::Wait { .. }))
                .take(3)
                .map(describe_action)
                .collect();
            if names.is_empty() {
                "wait".into()
            } else if actions.len() > 3 {
                format!("{} (+{})", names.join(", "), actions.len() - 3)
            } else {
                names.join(", ")
            }
        }
        LabRequest::UiInput(ev) => match ev {
            lumap_control::lab::UiEvent::Click { label, .. } => format!("click {label}"),
            lumap_control::lab::UiEvent::Type { label: Some(l), .. } => format!("type into {l}"),
            _ => "send UI input".into(),
        },
        LabRequest::Scan {
            projector: Some(p), ..
        } => format!("scan {p}"),
        LabRequest::Scan {
            projector: None, ..
        } => "scan the room".into(),
        LabRequest::Closeup { projector, .. } => format!("look closer on {projector}"),
        LabRequest::ProjectorCheck { projector } => format!("check {projector}'s position"),
        LabRequest::OutlineCheck { projector, .. } => format!("check outlines on {projector}"),
        LabRequest::Preview { projector, .. } => format!("preview picture on {projector}"),
        LabRequest::Record { .. } => "record camera frames".into(),
        LabRequest::Realign => "re-align projectors".into(),
        LabRequest::LocateController { pad: None } => "locate controller lightbar".into(),
        LabRequest::LocateController { pad: Some(pad) } => format!("locate {pad} by its light"),
        _ => "read state".into(),
    }
}

fn describe_action(action: &Action) -> String {
    serde_json::to_value(action)
        .ok()
        .and_then(|v| v.get("do")?.as_str().map(|s| s.replace('_', " ")))
        .unwrap_or_else(|| "act".into())
}

/// Action label shared with the slow-pace `"Lab is about to: ..."` preview.
pub(super) fn describe_action_text(action: &Action) -> String {
    describe_action(action)
}

/// Shows what came over the network from an outside AI since the last frame in the same list as
/// the lab's. It opens no lab, so nothing says that a program may ask for pictures through one.
pub(super) fn note_outside(app: &mut crate::editor::LumapApp, now: Instant) {
    for heard in app.editor.take_outside_heard() {
        let lab = &mut app.panels.lab;
        let active = lab.active;
        let ok = heard.refused.is_none();
        lab.record(OUTSIDE_AI, heard.says, ok, heard.refused, now);
        lab.active = active;
        lab.outside_seen = true;
    }
}

/// Whose request `pending` is, remembered as who is at work.
fn who_asks(app: &mut crate::editor::LumapApp, pending: &lumap_control::lab::Pending) -> String {
    app.panels.lab.active = true;
    if let Some(name) = pending.client.clone() {
        app.panels.lab.client_name = Some(name);
    }
    app.panels.lab.display_name().to_string()
}

/// Records a lab request that was refused, or stopped part way, and says so in a toast outside
/// Show Mode.
pub(super) fn refused(
    app: &mut crate::editor::LumapApp,
    pending: &lumap_control::lab::Pending,
    why: &str,
    now: Instant,
) {
    let who = who_asks(app, pending);
    let summary = describe_request(&pending.request);
    let msg = app
        .panels
        .lab
        .record(&who, summary, false, Some(why.into()), now);
    if !app.editor.show_mode {
        push_toast(&mut app.panels.toasts, msg, now);
    }
}

/// Records incoming lab activity onto `app.panels.lab` and pushes `'Lab: ...'` toasts outside
/// Show Mode.
pub(super) fn before_handle(
    app: &mut crate::editor::LumapApp,
    pending: &lumap_control::lab::Pending,
    now: Instant,
) {
    let who = who_asks(app, pending);
    if pending.request.is_mutating() {
        let summary = describe_request(&pending.request);
        if summary == "wait" {
            app.panels.lab.last_activity_at = Some(now);
        } else {
            let msg = app.panels.lab.record(&who, summary, true, None, now);
            if !app.editor.show_mode {
                push_toast(&mut app.panels.toasts, msg, now);
            }
        }
    }
}

fn push_toast(toasts: &mut Vec<crate::editor::panels::shell::Toast>, text: String, now: Instant) {
    toasts.push(crate::editor::panels::shell::Toast { text, born: now });
    let excess = toasts.len().saturating_sub(3);
    toasts.drain(..excess);
}

/// Builds the JSON reply for `GET /lab/activity?since=N`.
pub(super) fn activity_reply(
    app: &crate::editor::LumapApp,
    since: Option<u64>,
) -> lumap_control::lab::Reply {
    let lab = &app.panels.lab;
    let entries: Vec<&ActivityEntry> = lab
        .entries
        .iter()
        .filter(|e| since.is_none_or(|s| e.seq > s))
        .collect();
    lumap_control::lab::Reply::Json(serde_json::json!({
        "paused": app.editor.outside_paused(),
        "client": lab.client_name,
        "entries": entries,
    }))
}
