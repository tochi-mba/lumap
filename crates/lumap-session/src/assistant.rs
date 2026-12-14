//! Claude room-assistant sidecar bridge, approval workflow, cost/step tracking, and
//! single-click undo back to the pre-run project snapshot (`assistant-panel`).

use super::Editor;
use crate::settings::AssistantSettings;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

/// Pending interactive confirmation requested by the assistant sidecar before an action runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingApproval {
    /// Sidecar request identifier.
    pub id: String,
    /// Short action name (`"apply_surface"`, `"send_room_photo"`, etc.).
    pub action: String,
    /// Plain-language description of what will happen.
    pub summary: String,
    /// True when executing the step sends a room photograph to the AI model.
    pub uses_photo: bool,
}

/// Structured event streamed from the assistant sidecar to the editor panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssistantEvent {
    /// Progress step shown in the dockable Assistant panel.
    Step {
        /// Short step headline.
        title: String,
        /// Optional step detail.
        detail: String,
    },
    /// Action waiting for explicit user approval.
    ApprovalNeeded {
        /// Unique approval identifier.
        id: String,
        /// Tool / action slug.
        action: String,
        /// Plain summary of changes.
        summary: String,
        /// True when room imagery is attached.
        uses_photo: bool,
    },
    /// Updated cumulative token/cost telemetry.
    Cost {
        /// Total session cost in USD.
        usd: f64,
        /// Cumulative input+output tokens.
        tokens: u64,
    },
    /// Run completed normally.
    Done {
        /// Closing summary shown to the user.
        summary: String,
    },
    /// Sidecar failure or user cancellation message.
    Error(String),
}

/// Command sent from the editor to the assistant sidecar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SidecarRequest {
    /// Start a new prompt run with explicit model, budget, photo consent, and show-mode lock.
    Start {
        /// User question or instruction.
        prompt: String,
        /// Model name.
        model: String,
        /// Max USD budget.
        max_budget_usd: f64,
        /// Photo-sending consent flag.
        allow_photos: bool,
        /// True while a live show prevents mutating the room/stage.
        read_only: bool,
    },
    /// Answer a pending [`PendingApproval`].
    Approve {
        /// Approval id from [`AssistantEvent::ApprovalNeeded`].
        id: String,
        /// True to allow, false to deny.
        allow: bool,
    },
    /// Abort the active run immediately.
    Stop,
}

/// Transport-independent assistant sidecar trait (mocked via [`FakeSidecar`] in tests).
pub trait AssistantSidecar: Send {
    /// Delivers a request to the sidecar process or fake backend.
    fn send(&mut self, req: SidecarRequest) -> Result<(), String>;
    /// Drains all events received since the previous poll.
    fn poll(&mut self) -> Vec<AssistantEvent>;
    /// True while the sidecar has an active session in flight.
    fn is_running(&self) -> bool;
}

/// Scripted in-memory sidecar for deterministic UI and approval tests.
#[derive(Debug, Default)]
pub struct FakeSidecar {
    /// Events delivered on the next `poll()` before pausing on `ApprovalNeeded`.
    pub before_approval: VecDeque<AssistantEvent>,
    /// Events delivered once `Approve { allow: true, .. }` arrives.
    pub on_approve: VecDeque<AssistantEvent>,
    /// Events delivered if `Approve { allow: false, .. }` arrives.
    pub on_deny: VecDeque<AssistantEvent>,
    /// All requests sent by [`AssistantState`].
    pub sent: Vec<SidecarRequest>,
    outbox: VecDeque<AssistantEvent>,
    running: bool,
    waiting_approval: bool,
}

impl FakeSidecar {
    /// Builds a scripted fake sidecar delivering `before_approval`, pausing for approval, then
    /// running `on_approve` or `on_deny`.
    #[must_use]
    pub fn scripted(
        before_approval: Vec<AssistantEvent>,
        on_approve: Vec<AssistantEvent>,
        on_deny: Vec<AssistantEvent>,
    ) -> Self {
        Self {
            before_approval: before_approval.into(),
            on_approve: on_approve.into(),
            on_deny: on_deny.into(),
            sent: Vec::new(),
            outbox: VecDeque::new(),
            running: false,
            waiting_approval: false,
        }
    }
}

impl AssistantSidecar for FakeSidecar {
    fn send(&mut self, req: SidecarRequest) -> Result<(), String> {
        self.sent.push(req.clone());
        match req {
            SidecarRequest::Start { .. } => {
                self.running = true;
                self.waiting_approval = false;
                while let Some(ev) = self.before_approval.pop_front() {
                    let is_pause = matches!(ev, AssistantEvent::ApprovalNeeded { .. });
                    let is_done =
                        matches!(ev, AssistantEvent::Done { .. } | AssistantEvent::Error(_));
                    self.outbox.push_back(ev);
                    if is_pause {
                        self.waiting_approval = true;
                        break;
                    }
                    if is_done {
                        self.running = false;
                        break;
                    }
                }
            }
            SidecarRequest::Approve { allow, .. } => {
                self.waiting_approval = false;
                let source = if allow {
                    &mut self.on_approve
                } else {
                    &mut self.on_deny
                };
                while let Some(ev) = source.pop_front() {
                    if matches!(ev, AssistantEvent::Done { .. } | AssistantEvent::Error(_)) {
                        self.running = false;
                    }
                    self.outbox.push_back(ev);
                }
            }
            SidecarRequest::Stop => {
                self.running = false;
                self.waiting_approval = false;
                self.outbox
                    .push_back(AssistantEvent::Error("Stopped by user.".into()));
            }
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<AssistantEvent> {
        self.outbox.drain(..).collect()
    }

    fn is_running(&self) -> bool {
        self.running
    }
}

/// Real subprocess bridge talking newline-delimited JSON to `python -m lumap_assistant`.
#[derive(Default)]
pub struct SubprocessSidecar {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    rx: Option<Receiver<AssistantEvent>>,
    pending_errors: Vec<AssistantEvent>,
    running: bool,
}

impl SubprocessSidecar {
    fn ensure_spawned(&mut self) -> Result<(), String> {
        if self.child.is_some() {
            return Ok(());
        }
        let cmd = std::env::var("LUMAP_ASSISTANT_BIN").unwrap_or_else(|_| "python".to_string());
        let mut child = Command::new(&cmd)
            .args(["-m", "lumap_assistant", "--stdio"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Assistant sidecar unavailable ({cmd}): {e}"))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let (tx, rx) = channel();
        if let Some(out) = stdout {
            std::thread::Builder::new()
                .name("lumap-assistant-stdout".into())
                .spawn(move || {
                    for line in BufReader::new(out).lines().map_while(Result::ok) {
                        if let Ok(ev) = serde_json::from_str::<AssistantEvent>(&line) {
                            if tx.send(ev).is_err() {
                                break;
                            }
                        }
                    }
                })
                .ok();
        }
        self.child = Some(child);
        self.stdin = stdin;
        self.rx = Some(rx);
        Ok(())
    }

    fn kill_child(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.stdin = None;
        self.rx = None;
        self.running = false;
    }
}

impl Drop for SubprocessSidecar {
    fn drop(&mut self) {
        self.kill_child();
    }
}

impl AssistantSidecar for SubprocessSidecar {
    fn send(&mut self, req: SidecarRequest) -> Result<(), String> {
        if matches!(req, SidecarRequest::Stop) {
            self.kill_child();
            return Ok(());
        }
        self.ensure_spawned()?;
        let line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
        let Some(stdin) = self.stdin.as_mut() else {
            return Err("Assistant sidecar stdin closed.".into());
        };
        if let Err(e) = writeln!(stdin, "{line}").and_then(|()| stdin.flush()) {
            self.kill_child();
            let msg = format!("Assistant sidecar disconnected: {e}");
            self.pending_errors.push(AssistantEvent::Error(msg.clone()));
            return Err(msg);
        }
        if matches!(req, SidecarRequest::Start { .. }) {
            self.running = true;
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<AssistantEvent> {
        let mut out = std::mem::take(&mut self.pending_errors);
        if let Some(rx) = &self.rx {
            while let Ok(ev) = rx.try_recv() {
                if matches!(ev, AssistantEvent::Done { .. } | AssistantEvent::Error(_)) {
                    self.running = false;
                }
                out.push(ev);
            }
        }
        out
    }

    fn is_running(&self) -> bool {
        self.running
    }
}

/// UI + runtime state for the dockable Claude Assistant panel on `live::LiveState`.
pub struct AssistantState {
    /// True while the dockable Assistant panel is visible.
    pub open: bool,
    /// User prompt draft in the input field.
    pub prompt: String,
    /// Steps emitted by the current or most recent run `(title, detail)`.
    pub steps: Vec<(String, String)>,
    /// Active action waiting for user consent/approval.
    pub pending_approval: Option<PendingApproval>,
    /// Cumulative run cost reported in USD.
    pub cost_usd: f64,
    /// Cumulative tokens reported by the sidecar.
    pub total_tokens: u64,
    /// True while a sidecar run is active.
    pub running: bool,
    /// True when started while a live show forced read-only mode.
    pub read_only: bool,
    /// Summary of the most recent completed run.
    pub last_summary: Option<String>,
    /// Error message from the most recent run, if any.
    pub last_error: Option<String>,
    /// `editor.history.undo_len()` snapshot taken before Claude ran so one click undoes all edits.
    pub undo_checkpoint: Option<usize>,
    /// Number of prior actions undone for telemetry/test clarity.
    pub last_undone_steps: usize,
    /// Monotonic event sequence for Phone Remote `GET /remote/assistant?since=N`.
    pub phone_seq: u64,
    /// Buffered events served to Phone Remote `GET /remote/assistant`.
    pub phone_events: Vec<serde_json::Value>,
    sidecar: Box<dyn AssistantSidecar>,
}

impl Default for AssistantState {
    fn default() -> Self {
        Self {
            open: false,
            prompt: String::new(),
            steps: Vec::new(),
            pending_approval: None,
            cost_usd: 0.0,
            total_tokens: 0,
            running: false,
            read_only: false,
            last_summary: None,
            last_error: None,
            undo_checkpoint: None,
            last_undone_steps: 0,
            phone_seq: 0,
            phone_events: Vec::new(),
            sidecar: Box::new(SubprocessSidecar::default()),
        }
    }
}

impl AssistantState {
    /// Installs a custom sidecar backend (used by headless UI tests via [`FakeSidecar`]).
    pub fn set_sidecar(&mut self, sidecar: Box<dyn AssistantSidecar>) {
        self.sidecar = sidecar;
    }

    /// Opens the panel and starts an assistant run with the current undo checkpoint and show lock.
    #[allow(clippy::needless_pass_by_value)]
    pub fn start_run(&mut self, editor: &Editor, settings: &AssistantSettings, prompt: String) {
        let trimmed = prompt.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if !settings.enabled {
            self.last_error = Some("Assistant is disabled in Settings.".into());
            return;
        }
        self.open = true;
        self.steps.clear();
        self.pending_approval = None;
        self.last_summary = None;
        self.last_error = None;
        self.last_undone_steps = 0;
        self.record_phone_event("prompt", "Asked", &trimmed);
        self.undo_checkpoint = Some(editor.history.undo_len());
        self.read_only = !editor.wall_can_be_borrowed();
        let req = SidecarRequest::Start {
            prompt: trimmed,
            model: settings.model.clone(),
            max_budget_usd: settings.max_budget_usd.max(0.05),
            allow_photos: settings.allow_photos,
            read_only: self.read_only,
        };
        if let Err(why) = self.sidecar.send(req) {
            self.running = false;
            self.last_error = Some(why);
        } else {
            self.running = true;
            self.tick();
        }
    }

    /// Opens the Assistant panel from a finished scan and asks Claude to review/fix it.
    pub fn start_fix_scan(
        &mut self,
        editor: &Editor,
        settings: &AssistantSettings,
        projector: &str,
    ) {
        let target = if projector.trim().is_empty() {
            "this projector scan".to_string()
        } else {
            format!("projector '{projector}' scan")
        };
        let prompt = format!(
            "Review {target}, diagnose trouble zones or alignment gaps, and propose safe surface fixes."
        );
        self.prompt.clone_from(&prompt);
        self.start_run(editor, settings, prompt);
    }

    /// Approves or denies the pending sidecar action (`allow == true` is blocked during live shows).
    pub fn decide_approval(&mut self, allow: bool, live_read_only: bool) {
        let Some(pending) = self.pending_approval.clone() else {
            return;
        };
        if allow && live_read_only {
            self.last_error = Some("Show is live: assistant is read-only.".into());
            return;
        }
        self.pending_approval = None;
        if let Err(why) = self.sidecar.send(SidecarRequest::Approve {
            id: pending.id,
            allow,
        }) {
            self.last_error = Some(why);
            self.running = false;
        } else {
            self.tick();
        }
    }

    /// Aborts the running assistant session immediately.
    pub fn stop(&mut self) {
        let _ = self.sidecar.send(SidecarRequest::Stop);
        self.running = false;
        self.pending_approval = None;
        self.tick();
    }

    /// True when the show has undo steps recorded since the last assistant run started.
    #[must_use]
    pub fn can_undo(&self, editor: &Editor) -> bool {
        self.undo_checkpoint
            .is_some_and(|cp| editor.history.undo_len() > cp)
    }

    /// Reverts every edit pushed onto [`Editor::history`] since this assistant run started.
    pub fn undo_changes(&mut self, editor: &mut Editor) -> usize {
        let Some(cp) = self.undo_checkpoint.take() else {
            return 0;
        };
        let count = editor.history.undo_to(&mut editor.project, cp);
        if count > 0 {
            editor.dirty = true;
            editor.sync_companion_source();
            editor.sources.sync(&editor.project);
            editor.status = format!("Undid {count} assistant change(s).");
        }
        self.last_undone_steps = count;
        count
    }

    /// Undoes the last run's changes because the phone asked (`POST /remote/assistant/undo`).
    /// Refused, with nothing undone, while a show is live or a run is still going: an Undo
    /// tapped on a phone must never pull the picture out from under an audience, or fight
    /// the assistant in the middle of an edit.
    pub fn undo_from_phone(&mut self, editor: &mut Editor, live_read_only: bool) -> usize {
        if live_read_only || self.running {
            editor.status =
                "The phone asked to undo the assistant's changes: not during a show or a run."
                    .into();
            return 0;
        }
        let count = self.undo_changes(editor);
        editor.remote_dirty = true;
        count
    }

    /// Appends an assistant progress event for `GET /remote/assistant?since=N`.
    pub fn record_phone_event(&mut self, kind: &str, title: &str, detail: &str) {
        self.phone_seq += 1;
        self.phone_events.push(serde_json::json!({
            "seq": self.phone_seq,
            "kind": kind,
            "title": title,
            "detail": detail,
        }));
        if self.phone_events.len() > 64 {
            let drop_n = self.phone_events.len() - 64;
            self.phone_events.drain(..drop_n);
        }
    }

    /// Snapshot JSON published into [`lumap_control::web::RemoteState::assistant`]. `can_undo`
    /// is whether the phone's Undo would do anything now (see [`Self::can_undo`]; never while
    /// a live show has made the assistant read-only).
    #[must_use]
    pub fn phone_snapshot(
        &self,
        settings: &AssistantSettings,
        live_read_only: bool,
        can_undo: bool,
    ) -> serde_json::Value {
        serde_json::json!({
            "enabled": settings.enabled,
            "allow_photos": settings.allow_photos,
            "can_undo": can_undo && !live_read_only && !self.running,
            "running": self.running,
            "read_only": self.read_only || live_read_only,
            "cost_usd": self.cost_usd,
            "max_budget_usd": settings.max_budget_usd,
            "latest_seq": self.phone_seq,
            "events": self.phone_events,
            "pending_approval": self.pending_approval,
            "last_summary": self.last_summary,
            "last_error": self.last_error,
        })
    }

    /// Polls pending events from the sidecar backend.
    pub fn tick(&mut self) {
        for ev in self.sidecar.poll() {
            match ev {
                AssistantEvent::Step { title, detail } => {
                    self.record_phone_event("step", &title, &detail);
                    self.steps.push((title, detail));
                }
                AssistantEvent::ApprovalNeeded {
                    id,
                    action,
                    summary,
                    uses_photo,
                } => {
                    self.record_phone_event("approval", &action, &summary);
                    self.pending_approval = Some(PendingApproval {
                        id,
                        action,
                        summary,
                        uses_photo,
                    });
                }
                AssistantEvent::Cost { usd, tokens } => {
                    if usd.is_finite() && usd >= 0.0 {
                        self.cost_usd = usd;
                    }
                    self.total_tokens = tokens;
                }
                AssistantEvent::Done { summary } => {
                    self.running = false;
                    self.pending_approval = None;
                    self.record_phone_event("done", "Done", &summary);
                    self.last_summary = Some(summary);
                }
                AssistantEvent::Error(why) => {
                    self.running = false;
                    self.pending_approval = None;
                    self.record_phone_event("error", "Error", &why);
                    self.last_error = Some(why);
                }
            }
        }
        if !self.sidecar.is_running() && self.pending_approval.is_none() {
            self.running = false;
        }
    }
}

#[cfg(test)]
#[path = "assistant_phone_tests.rs"]
mod phone_tests;
