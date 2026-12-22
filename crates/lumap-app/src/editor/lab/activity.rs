//! Visible lab activity log, pause/resume gate, and top-bar pill / toast summaries.

use lumap_control::lab::{Action, LabRequest, Pace};
use lumap_control::mcp::McpProfile;
use lumap_control::web::mcp_gate::McpSeen;
use lumap_sources::Frame;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Weak;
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

/// Shared UI & gate state for the top-bar Lab pill, pause button, toasts, and show-mode line.
#[derive(Debug, Default, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct LabUiState {
    /// True once `--lab` is active or any lab request has arrived in-process.
    pub active: bool,
    /// True while the user clicked `"Pause the lab"` (`423` on mutating requests).
    pub paused: bool,
    /// Why the programs are paused when nobody pressed Pause since lumap started.
    pub paused_why: Option<&'static str>,
    /// When Pause or Resume is written down for the next start: not written yet while set.
    pub keep_pause_at: Option<Instant>,
    /// What was under way when Pause was pressed has been stopped.
    pub stopped: bool,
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
    /// The pattern `show_pattern` put on the wall, while it is there: Pause takes it off.
    pub pattern: Option<Weak<Frame>>,
    /// Until when the lab holds the camera open, as `live.camera_hold` then said.
    pub camera_held: Option<Instant>,
    /// The recording running now is one the lab started.
    pub recording: bool,
    /// The lab asked for a recording that waits until the one before it is finished.
    pub recording_next: bool,
    /// The keys outside AIs come in with over MCP, and when each was last used.
    pub mcp: Vec<McpSeen>,
    /// A key the person asked to revoke, taken by the editor.
    pub revoke: Option<McpProfile>,
    /// Presenter navigation & foreground highlight ring state.
    pub presenter: super::presenter::PresenterState,
}

impl LabUiState {
    /// True when a program has worked here, through the lab or over MCP: then the pill shows.
    #[must_use]
    pub fn shown(&self) -> bool {
        self.active || self.paused || self.mcp.iter().any(|m| m.used.is_some())
    }

    /// Display name for this lab session (`X-Lumap-Lab-Client`, or `"Lab"`).
    #[must_use]
    pub fn display_name(&self) -> &str {
        self.client_name.as_deref().unwrap_or("Lab")
    }

    /// True while a request is running or finished within the last 3 seconds.
    #[must_use]
    pub fn is_working(&self, now: Instant) -> bool {
        self.busy
            || self
                .last_activity_at
                .is_some_and(|at| now.saturating_duration_since(at) < WORKING_LINGER)
    }

    /// Accessible label shown on the top-bar Lab pill (`idle`, `working`, or `paused`).
    #[must_use]
    pub fn pill_label(&self, now: Instant) -> String {
        let who = self.display_name();
        if self.paused {
            format!("{who} paused")
        } else if self.is_working(now) {
            format!("{who} working")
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

/// Records incoming lab activity onto `app.panels.lab` and pushes `'Lab: ...'` toasts outside
/// Show Mode. Returns `false` when the lab is paused and a mutating request must reply `423`.
pub(super) fn before_handle(
    app: &mut crate::editor::LumapApp,
    pending: &lumap_control::lab::Pending,
    now: Instant,
) -> bool {
    app.panels.lab.active = true;
    if let Some(name) = pending.client.clone() {
        app.panels.lab.client_name = Some(name);
    }
    let who = pending
        .client
        .as_deref()
        .or(app.panels.lab.client_name.as_deref())
        .unwrap_or("Lab")
        .to_string();
    let mutating = pending.request.is_mutating();
    if app.panels.lab.paused && mutating && !pending.by_person {
        let summary = describe_request(&pending.request);
        let msg = app.panels.lab.record(
            &who,
            summary,
            false,
            Some("Paused at the editor".into()),
            now,
        );
        if !app.editor.show_mode {
            push_toast(&mut app.panels.toasts, msg, now);
        }
        return false;
    }
    if mutating {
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
    true
}

fn push_toast(toasts: &mut Vec<crate::editor::panels::shell::Toast>, text: String, now: Instant) {
    toasts.push(crate::editor::panels::shell::Toast { text, born: now });
    let excess = toasts.len().saturating_sub(3);
    toasts.drain(..excess);
}

/// Builds the JSON reply for `GET /lab/activity?since=N`.
pub(super) fn activity_reply(lab: &LabUiState, since: Option<u64>) -> lumap_control::lab::Reply {
    let entries: Vec<&ActivityEntry> = lab
        .entries
        .iter()
        .filter(|e| since.is_none_or(|s| e.seq > s))
        .collect();
    lumap_control::lab::Reply::Json(serde_json::json!({
        "paused": lab.paused,
        "client": lab.client_name,
        "entries": entries,
    }))
}
