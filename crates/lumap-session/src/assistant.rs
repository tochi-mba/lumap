//! Lumap Co-Pilot state: the in-process agent run ([`NativeSidecar`]), approval cards with a
//! structured diff and canvas ghost, cost/step tracking, and actor-tagged undo that takes back
//! only the Co-Pilot's own edits (`assistant-panel`).

use super::assistant_bus::{AssistantEdit, BusTools};
pub use super::assistant_day::{
    current_epoch_day, current_epoch_day_or, current_local_day, local_day, DayClock,
};
use super::assistant_loop::{ModelTurn, ToolCall, ToolExecutor, TurnMessage};
pub use super::assistant_native::{NativeSidecar, ToolJob};
use super::Editor;
use crate::settings::AssistantSettings;
use crate::state::copilot_card::{needs_yes_at_computer, YesFrom, NEEDS_YES_AT_COMPUTER};
use lumap_core::words::count;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Maximum companion conversation exchanges kept in short-term memory.
pub const COMPANION_HISTORY_MAX: usize = 6;
/// Maximum age of the newest companion exchange before short-term memory expires (10 minutes).
pub const COMPANION_HISTORY_MAX_AGE: Duration = Duration::from_mins(10);

/// One completed companion small-talk exchange kept in short-term memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionExchange {
    /// What the person asked.
    pub user: String,
    /// What the companion answered.
    pub assistant: String,
    /// When the exchange finished.
    pub at: Instant,
}

/// One before/after line of what a step changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    /// Where in the show (`surfaces[logo].opacity`, `master`, `stage`).
    pub path: String,
    /// The value now.
    pub before: String,
    /// The value after the step.
    pub after: String,
}

/// How a ghosted surface is affected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostKind {
    /// The step creates it.
    Added,
    /// The step changes it.
    Changed,
    /// The step removes it.
    Removed,
}

/// A surface outline as it would be after a step, drawn translucent on the approval card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostShape {
    /// Projector output the surface is on.
    pub output: String,
    /// Surface id.
    pub surface: String,
    /// Outline in normalised output space.
    pub points: Vec<[f32; 2]>,
    /// Added, changed or removed.
    pub kind: GhostKind,
}

/// Pending interactive confirmation requested by the Co-Pilot before an action runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingApproval {
    /// Sidecar request identifier.
    pub id: String,
    /// Short action name (`"lumap_command"`, `"send_room_photo"`, etc.).
    pub action: String,
    /// Plain-language description of what will happen.
    pub summary: String,
    /// True when executing the step sends a room photograph to the AI model.
    pub uses_photo: bool,
    /// What the step changes, line by line.
    #[serde(default)]
    pub diff: Vec<DiffLine>,
    /// Surfaces it touches, as they would be after it.
    #[serde(default)]
    pub ghost: Vec<GhostShape>,
}

/// One tool step the UI thread ran for the Co-Pilot (for the lab activity log and presenter).
#[derive(Debug, Clone, PartialEq)]
pub struct ServicedStep {
    /// Plain-language summary.
    pub summary: String,
    /// True when it succeeded.
    pub ok: bool,
    /// Why it failed.
    pub error: Option<String>,
    /// The command it ran, if it was one.
    pub command: Option<lumap_core::command::Command>,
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
        /// What the step changes, line by line.
        #[serde(default)]
        diff: Vec<DiffLine>,
        /// Surfaces it touches, as they would be after it.
        #[serde(default)]
        ghost: Vec<GhostShape>,
    },
    /// A fragment of the model's answer as it streams in.
    Delta {
        /// The text fragment.
        text: String,
    },
    /// Updated cumulative token/cost telemetry.
    Cost {
        /// Total session cost in USD.
        usd: f64,
        /// Cumulative input+output tokens.
        tokens: u64,
    },
    /// Companion run handed over to the full Co-Pilot for real show work.
    HandOver {
        /// Plain-English summary of the requested show work.
        reason: String,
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
        /// Effort (`low`, `high`, `xhigh`); `high` when absent.
        #[serde(default)]
        effort: Option<String>,
        /// True for a scan review (`fix-scan` prompt mode).
        #[serde(default)]
        fix_scan: bool,
        /// `<show>.assistant/notes.md`, when the show is saved.
        #[serde(default)]
        notes_file: Option<String>,
        /// Lightweight companion small-talk run (Haiku, low effort, 4 turns, companion tools only).
        #[serde(default)]
        companion: bool,
        /// Custom system prompt replacing the show-maker checklist.
        #[serde(default)]
        system_prompt: Option<String>,
        /// Prior conversation messages prepended before `prompt`.
        #[serde(default)]
        history: Vec<TurnMessage>,
        /// Optional turn cap override.
        #[serde(default)]
        max_turns: Option<usize>,
        /// Optional output token cap override.
        #[serde(default)]
        max_tokens: Option<u32>,
        /// Optional Claude API key loaded from OS password store (never serialized).
        #[serde(skip)]
        api_key: Option<String>,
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
    /// Tool calls waiting for the UI thread (the in-process runtime's only).
    fn take_tool_jobs(&mut self) -> Vec<ToolJob> {
        Vec::new()
    }
    /// USD a stopped run was billed after it was stopped, not yet reported (taken once).
    fn take_late_spend(&mut self) -> f64 {
        0.0
    }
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

/// UI + runtime state for the Lumap Co-Pilot drawer on `live::LiveState`.
#[allow(clippy::struct_excessive_bools)]
pub struct AssistantState {
    /// True while the Co-Pilot drawer is visible.
    pub open: bool,
    /// User prompt draft in the input field.
    pub prompt: String,
    /// Steps emitted by the current or most recent run `(title, detail)`.
    pub steps: Vec<(String, String)>,
    /// The model's answer streaming in for the current turn.
    pub streaming: String,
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
    /// Every change the Co-Pilot made in the current run, for actor-tagged undo.
    pub ledger: Vec<AssistantEdit>,
    /// Number of Co-Pilot changes the last undo took back.
    pub last_undone_steps: usize,
    /// Places a person had changed since, which the last undo left alone.
    pub last_undo_kept: Vec<String>,
    /// Monotonic event sequence for Phone Remote `GET /remote/assistant?since=N`.
    pub phone_seq: u64,
    /// Buffered events served to Phone Remote `GET /remote/assistant`.
    pub phone_events: Vec<serde_json::Value>,
    /// Approved steps waiting for the person at the editor to finish what they are doing.
    pub waiting: VecDeque<ToolJob>,
    /// A person has the programs paused (see `assistant_pause`).
    pub(crate) paused: bool,
    /// The current run answers a message typed to the companion (see `assistant_companion`).
    pub companion: super::assistant_companion::CompanionRun,
    /// Prompts queued while another run or approval card is active (Phone Ask / desktop).
    pub queued_prompts: VecDeque<String>,
    /// Short-term companion conversation memory (up to 6 exchanges, < 10 min old).
    pub companion_history: VecDeque<CompanionExchange>,
    /// Optional Claude API key loaded from the OS password store.
    pub api_key: Option<String>,
    /// True until a network/connectivity failure occurs (reset on success or *Test*).
    pub last_try_ok: bool,
    /// Local day (days since 1970 in local time, see [`local_day`]) of [`Self::today_cost_usd`].
    pub today_day: u64,
    /// Cumulative USD spent today across companion/assistant runs.
    pub today_cost_usd: f64,
    pub(crate) run_cost_credited: f64,
    pub(crate) has_custom_sidecar: bool,
    /// True once [`Self::today_day`] came from a known time zone: before that the first day
    /// the clock says is taken as it is, never as a new day.
    day_known: bool,
    day_clock: DayClock,
    sidecar: Box<dyn AssistantSidecar>,
}

impl Default for AssistantState {
    fn default() -> Self {
        Self {
            open: false,
            prompt: String::new(),
            steps: Vec::new(),
            streaming: String::new(),
            pending_approval: None,
            cost_usd: 0.0,
            total_tokens: 0,
            running: false,
            read_only: false,
            last_summary: None,
            last_error: None,
            ledger: Vec::new(),
            last_undone_steps: 0,
            last_undo_kept: Vec::new(),
            phone_seq: 0,
            phone_events: Vec::new(),
            waiting: VecDeque::new(),
            paused: false,
            companion: super::assistant_companion::CompanionRun::default(),
            queued_prompts: VecDeque::new(),
            companion_history: VecDeque::new(),
            api_key: None,
            last_try_ok: true,
            today_day: current_epoch_day(),
            today_cost_usd: 0.0,
            run_cost_credited: 0.0,
            has_custom_sidecar: false,
            day_known: current_local_day().is_some(),
            day_clock: std::sync::Arc::new(current_local_day),
            sidecar: Box::new(NativeSidecar::default()),
        }
    }
}

impl AssistantState {
    /// Installs a custom sidecar backend (used by headless UI tests via [`FakeSidecar`]).
    pub fn set_sidecar(&mut self, sidecar: Box<dyn AssistantSidecar>) {
        self.has_custom_sidecar = true;
        self.sidecar = sidecar;
    }

    /// True when a Claude API key is present either in memory (OS store) or `ANTHROPIC_API_KEY`.
    #[must_use]
    pub fn has_api_key(&self) -> bool {
        self.api_key
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty())
            || super::state::companion_tell::anthropic_key_set()
    }

    /// Resets [`Self::today_cost_usd`] when the day rolls over and syncs with `settings`.
    pub fn rollover_day(&mut self, day: u64) {
        if day != self.today_day {
            self.today_day = day;
            self.today_cost_usd = 0.0;
        }
    }

    /// Uses `clock` to say which local day it is (tests pass a fixed one).
    pub fn set_day_clock(&mut self, clock: DayClock) {
        self.day_clock = clock;
    }

    /// Asks the day clock which local day it is and starts a new spending day at local
    /// midnight. While the time zone is not known nothing changes; the first day it says after
    /// that is taken as today, not as a new day.
    pub fn roll_to_today(&mut self) {
        let Some(day) = (self.day_clock)() else {
            return;
        };
        if self.day_known {
            self.rollover_day(day);
        } else {
            self.day_known = true;
            self.today_day = day;
        }
    }

    /// Loads initial daily spend from persisted `settings` if `settings.today_day` matches `day`.
    pub fn init_daily_spend_from(&mut self, settings: &AssistantSettings, day: u64) {
        self.day_known = true;
        self.today_day = day;
        self.today_cost_usd = if settings.today_day == day && settings.today_cost_usd.is_finite() {
            settings.today_cost_usd.max(0.0)
        } else {
            0.0
        };
    }

    /// Records a completed companion exchange in short-term memory (capped at 6).
    pub fn record_companion_exchange_at(&mut self, user: &str, assistant: &str, at: Instant) {
        let u = user.trim();
        let a = assistant.trim();
        if u.is_empty() || a.is_empty() {
            return;
        }
        if self
            .companion_history
            .back()
            .is_some_and(|prev| at.saturating_duration_since(prev.at) >= COMPANION_HISTORY_MAX_AGE)
        {
            self.companion_history.clear();
        }
        if self.companion_history.len() >= COMPANION_HISTORY_MAX {
            self.companion_history.pop_front();
        }
        self.companion_history.push_back(CompanionExchange {
            user: u.to_string(),
            assistant: a.to_string(),
            at,
        });
    }

    /// Up to 6 recent companion exchanges as `TurnMessage` pairs if the newest is under 10 minutes old.
    #[must_use]
    pub fn recent_companion_history_at(&self, now: Instant) -> Vec<TurnMessage> {
        let Some(newest) = self.companion_history.back() else {
            return Vec::new();
        };
        if now.saturating_duration_since(newest.at) >= COMPANION_HISTORY_MAX_AGE {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.companion_history.len() * 2);
        for ex in &self.companion_history {
            out.push(TurnMessage::user(&ex.user));
            out.push(TurnMessage::assistant(&ModelTurn {
                text: ex.assistant.clone(),
                ..ModelTurn::default()
            }));
        }
        out
    }

    /// Opens the drawer and starts a Co-Pilot run with the show lock (or queues if one is active).
    #[allow(clippy::needless_pass_by_value)]
    pub fn start_run(&mut self, editor: &Editor, settings: &AssistantSettings, prompt: String) {
        self.start(editor, settings, &prompt, false);
    }

    /// Starts the oldest queued prompt when no run or approval is active.
    pub fn drain_queued_run(&mut self, editor: &Editor, settings: &AssistantSettings) -> bool {
        if self.running || self.pending_approval.is_some() {
            return false;
        }
        let Some(next) = self.queued_prompts.pop_front() else {
            return false;
        };
        self.start(editor, settings, &next, false);
        true
    }

    fn start(
        &mut self,
        editor: &Editor,
        settings: &AssistantSettings,
        prompt: &str,
        fix_scan: bool,
    ) {
        self.start_capped(editor, settings, prompt, fix_scan, None);
    }

    /// Starts a run (see [`Self::start_run`]) spending at most `cap_usd` when given (what is
    /// left of a day limit), never more than the run budget in Settings.
    pub(crate) fn start_capped(
        &mut self,
        editor: &Editor,
        settings: &AssistantSettings,
        prompt: &str,
        fix_scan: bool,
        cap_usd: Option<f64>,
    ) {
        let trimmed = prompt.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if !settings.enabled {
            self.last_error = Some("Co-Pilot is disabled in Settings.".into());
            return;
        }
        if self.running || self.pending_approval.is_some() {
            self.open = true;
            self.queued_prompts.push_back(trimmed.clone());
            self.record_phone_event("queued", "Queued", &trimmed);
            self.steps.push(("Queued".into(), trimmed));
            return;
        }
        self.open = true;
        self.steps.clear();
        self.streaming.clear();
        self.pending_approval = None;
        self.companion.told_waiting = false;
        self.last_summary = None;
        self.last_error = None;
        self.last_undone_steps = 0;
        self.run_cost_credited = 0.0;
        self.ledger.clear();
        self.waiting.clear();
        self.companion = super::assistant_companion::CompanionRun::default();
        self.record_phone_event("prompt", "Asked", &trimmed);
        self.read_only = !editor.wall_can_be_borrowed();
        let req = SidecarRequest::Start {
            prompt: trimmed,
            model: settings.model.clone(),
            max_budget_usd: cap_usd.map_or(settings.max_budget_usd.max(0.05), |cap| {
                settings.max_budget_usd.max(0.05).min(cap)
            }),
            allow_photos: settings.allow_photos,
            read_only: self.read_only,
            effort: None,
            fix_scan,
            notes_file: super::assistant_tools::notes_path(editor.path.as_deref())
                .map(|p| p.to_string_lossy().into_owned()),
            companion: false,
            system_prompt: None,
            history: Vec::new(),
            max_turns: None,
            max_tokens: None,
            api_key: self.api_key.clone(),
        };
        self.dispatch_start_request(req);
    }

    pub(crate) fn dispatch_start_request(&mut self, req: SidecarRequest) {
        if let Err(why) = self.sidecar.send(req) {
            self.running = false;
            if super::assistant_anthropic::is_offline_error(&why) {
                self.last_try_ok = false;
                if self.companion.active {
                    self.companion.offline_error = true;
                }
            }
            self.last_error = Some(why);
        } else {
            self.running = true;
            self.tick();
        }
    }

    /// Opens the drawer from a finished scan and asks the Co-Pilot to review/fix it.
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
        self.start(editor, settings, &prompt, true);
    }

    /// Approves or denies the pending action at the computer (`allow == true` is blocked during
    /// live shows).
    pub fn decide_approval(&mut self, allow: bool, live_read_only: bool) {
        let _ = self.decide_approval_from(allow, live_read_only, YesFrom::Computer);
    }

    /// [`Self::decide_approval`] for an answer given `from` the computer or elsewhere (a phone).
    /// A yes from elsewhere to a card for one of lumap's own controls is refused with
    /// [`NEEDS_YES_AT_COMPUTER`] and the card stays up for the computer to answer.
    pub fn decide_approval_from(
        &mut self,
        allow: bool,
        live_read_only: bool,
        from: YesFrom,
    ) -> Result<(), String> {
        let Some(pending) = self.pending_approval.clone() else {
            return Ok(());
        };
        if allow && live_read_only {
            self.last_error = Some("Show is live: the Co-Pilot is read-only.".into());
            return Ok(());
        }
        if allow && self.paused {
            self.last_error = Some(super::assistant_pause::NOT_WHILE_PAUSED.into());
            return Ok(());
        }
        if allow && from != YesFrom::Computer && self.companion.card_needs_computer(&pending.id) {
            self.last_error = Some(NEEDS_YES_AT_COMPUTER.into());
            return Err(NEEDS_YES_AT_COMPUTER.into());
        }
        self.pending_approval = None;
        self.companion.told_waiting = false;
        self.companion.note_answer(&pending.id, allow, from);
        if let Err(why) = self.sidecar.send(SidecarRequest::Approve {
            id: pending.id,
            allow,
        }) {
            self.last_error = Some(why);
            self.running = false;
        } else {
            self.tick();
        }
        Ok(())
    }

    /// Aborts the running Co-Pilot session immediately.
    pub fn stop(&mut self) {
        let _ = self.sidecar.send(SidecarRequest::Stop);
        self.running = false;
        self.pending_approval = None;
        self.companion.told_waiting = false;
        self.waiting.clear();
        self.queued_prompts.clear();
        self.tick();
    }

    /// True when the Co-Pilot made changes in its last run that Undo can take back.
    #[must_use]
    pub fn can_undo(&self, _editor: &Editor) -> bool {
        !self.ledger.is_empty()
    }

    /// Takes back every change the Co-Pilot made in its last run, keeping what a person changed
    /// since; one undo step of its own. Returns how many Co-Pilot changes were taken back.
    pub fn undo_changes(&mut self, editor: &mut Editor) -> usize {
        if self.ledger.is_empty() {
            return 0;
        }
        let edits = std::mem::take(&mut self.ledger);
        let (project, report) = match super::assistant_undo::revert_edits(&editor.project, &edits) {
            Ok(done) => done,
            Err(why) => {
                self.ledger = edits;
                editor.status = format!("Could not undo the Co-Pilot's changes: {why}");
                return 0;
            }
        };
        if !editor.edit_named("Undo Co-Pilot changes", |p| *p = project) {
            self.ledger = edits;
            editor.status = "Leave show mode to undo the Co-Pilot's changes.".into();
            return 0;
        }
        editor.status = if report.kept.is_empty() {
            format!("Undid {}.", count(report.reverted, "Co-Pilot change"))
        } else {
            format!(
                "Undid {}; kept your later edits to {}.",
                count(report.reverted, "Co-Pilot change"),
                report.kept.join(", ")
            )
        };
        self.last_undone_steps = report.reverted;
        self.last_undo_kept = report.kept;
        report.reverted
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

    /// Runs one Co-Pilot tool call on `editor` right away as
    /// [`lumap_core::command::Actor::Assistant`], recording any change in the ledger.
    pub fn execute_tool(
        &mut self,
        editor: &mut Editor,
        settings: &AssistantSettings,
        call: &ToolCall,
        now: f64,
    ) -> super::assistant_loop::ToolResult {
        let mut tools = BusTools {
            editor,
            ledger: &mut self.ledger,
            auto_approve_read_only: settings.auto_approve_read_only,
            now,
        };
        tools.execute(call)
    }

    /// Answers the run's tool calls on the UI thread: previews right away, approved steps once
    /// the person at the editor is not busy (`person_busy` is why they are, from the lab guard).
    pub fn service_tools(
        &mut self,
        editor: &mut Editor,
        settings: &AssistantSettings,
        now: f64,
        person_busy: Option<&str>,
    ) -> Vec<ServicedStep> {
        let fresh = self.sidecar.take_tool_jobs();
        self.waiting.extend(fresh);
        // Answering the companion, its steps run as the companion for whoever asked.
        let (actor, who) = if self.companion.active {
            (
                lumap_core::command::Actor::Companion(self.companion.asker),
                self.companion.who.clone(),
            )
        } else {
            (lumap_core::command::Actor::Assistant, None)
        };
        let mut done = Vec::new();
        let mut still = VecDeque::new();
        while let Some(job) = self.waiting.pop_front() {
            let Some(job) = self.unless_paused(job) else {
                continue;
            };
            match job {
                ToolJob::Preview { call, reply } => {
                    let mut tools = BusTools {
                        editor: &mut *editor,
                        ledger: &mut self.ledger,
                        auto_approve_read_only: settings.auto_approve_read_only,
                        now,
                    };
                    let mut preview =
                        tools.preview_as(&call, self.companion.lightweight, actor, who.as_deref());
                    if self.companion.may_skip_approval(editor, &call) {
                        preview.needs_approval = false;
                    }
                    if self.companion.active && preview.needs_approval && preview.refused.is_none()
                    {
                        let at_computer = super::assistant_bus::parse_command(&call)
                            .is_ok_and(|c| needs_yes_at_computer(&c));
                        self.companion.note_card(&call.id, at_computer);
                    }
                    let _ = reply.send(preview);
                }
                ToolJob::Execute { call, reply } => {
                    let mutating = super::assistant_bus::call_is_mutating(&call);
                    if let (true, Some(why)) = (mutating, person_busy) {
                        editor.status = format!("Co-Pilot waits: the person is {why}.");
                        still.push_back(ToolJob::Execute { call, reply });
                        continue;
                    }
                    let mut tools = BusTools {
                        editor: &mut *editor,
                        ledger: &mut self.ledger,
                        auto_approve_read_only: settings.auto_approve_read_only,
                        now,
                    };
                    // Only a step whose card the owner approved runs with that yes; any other
                    // companion step meets the gate as it is.
                    let approved = self.companion.take_approval(&call.id);
                    let result = tools.execute_approved_as(
                        &call,
                        self.companion.lightweight,
                        actor,
                        who.as_deref(),
                        approved,
                    );
                    let command = super::assistant_bus::parse_command(&call).ok();
                    let summary = command
                        .as_ref()
                        .map_or_else(|| call.name.replace('_', " "), |c| c.meta().says);
                    done.push(ServicedStep {
                        summary,
                        ok: !result.is_error,
                        error: result.is_error.then(|| result.content.clone()),
                        command: command.filter(|_| mutating),
                    });
                    let _ = reply.send(result);
                }
            }
        }
        self.waiting = still;
        done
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
            "queued_count": self.queued_prompts.len(),
            "queued": self.queued_prompts.iter().collect::<Vec<_>>(),
            "latest_seq": self.phone_seq,
            "events": self.phone_events,
            "pending_approval": self.pending_approval,
            "last_summary": self.last_summary,
            "last_error": self.last_error,
        })
    }

    /// Polls pending events from the sidecar backend.
    pub fn tick(&mut self) {
        self.roll_to_today();
        for ev in self.sidecar.poll() {
            match ev {
                AssistantEvent::Delta { text } => self.streaming.push_str(&text),
                AssistantEvent::Step { title, detail } => {
                    self.streaming.clear();
                    self.record_phone_event("step", &title, &detail);
                    self.steps.push((title, detail));
                }
                AssistantEvent::ApprovalNeeded {
                    id,
                    action,
                    summary,
                    uses_photo,
                    diff,
                    ghost,
                } => {
                    self.record_phone_event("approval", &action, &summary);
                    self.pending_approval = Some(PendingApproval {
                        id,
                        action,
                        summary,
                        uses_photo,
                        diff,
                        ghost,
                    });
                }
                AssistantEvent::Cost { usd, tokens } => {
                    if usd.is_finite() && usd >= 0.0 {
                        let delta = (usd - self.run_cost_credited).max(0.0);
                        self.today_cost_usd += delta;
                        self.run_cost_credited = usd;
                        self.cost_usd = usd;
                    }
                    self.total_tokens = tokens;
                }
                AssistantEvent::HandOver { reason } => {
                    self.companion.hand_over_reason = Some(reason);
                }
                AssistantEvent::Done { summary } => {
                    self.running = false;
                    self.pending_approval = None;
                    self.companion.told_waiting = false;
                    self.last_try_ok = true;
                    if self.companion.active && self.companion.hand_over_reason.is_none() {
                        let user = self.companion.user_text.clone();
                        self.record_companion_exchange_at(&user, &summary, Instant::now());
                    }
                    self.record_phone_event("done", "Done", &summary);
                    self.last_summary = Some(summary);
                }
                AssistantEvent::Error(why) => {
                    self.running = false;
                    self.pending_approval = None;
                    self.companion.told_waiting = false;
                    if super::assistant_anthropic::is_offline_error(&why) {
                        self.last_try_ok = false;
                        if self.companion.active {
                            self.companion.offline_error = true;
                        }
                    }
                    self.record_phone_event("error", "Error", &why);
                    self.last_error = Some(why);
                }
            }
        }
        // What a stopped run was billed after the stop (the turn that was streaming) still
        // counts toward today's spend.
        let late = self.sidecar.take_late_spend();
        if late.is_finite() && late > 0.0 {
            self.today_cost_usd += late;
            if !self.running {
                self.cost_usd += late;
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
