//! Companion memory, Co-Pilot conversation history, daily-cap enforcement, retry,
//! missing-key check, and design-from-prompt approval card helpers for [`AssistantState`].

use super::{
    AssistantState, CompanionExchange, Editor, TurnMessage, COMPANION_HISTORY_MAX,
    COMPANION_HISTORY_MAX_AGE,
};
use crate::assistant_errors::{
    daily_cap_reached_sentence, plain_error, MAX_QUEUED_PROMPTS, QUEUE_FULL_SENTENCE,
};
use crate::assistant_loop::ModelTurn;
use crate::assistant_tools::{design_from_prompt_with_ledger, preview_design, DesignSummary};
use crate::settings::AssistantSettings;
use lumap_core::words::count;
use std::time::Instant;

impl AssistantState {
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

    /// True when the drawer should show the missing-key setup empty state.
    #[must_use]
    pub fn needs_api_key(&self) -> bool {
        !self.has_api_key() && !self.has_custom_sidecar
    }

    /// Clears the active Co-Pilot conversation history and visible steps, starting fresh.
    pub fn new_chat(&mut self) {
        self.conversation.clear();
        self.steps.clear();
        self.streaming.clear();
        self.last_summary = None;
        self.last_error = None;
        self.active_prompt = None;
        self.last_prompt = None;
        self.pending_design = None;
        self.design_card = None;
        self.pending_approval = None;
        self.queued_prompts.clear();
    }

    /// Re-runs the last Co-Pilot prompt after a retryable error.
    pub fn retry_last(&mut self, editor: &Editor, settings: &AssistantSettings) -> bool {
        let Some(prompt) = self.last_prompt.clone() else {
            return false;
        };
        self.start_run(editor, settings, prompt);
        true
    }

    /// Checks queue bound; returns `false` and records a plain-English message when full.
    pub(super) fn try_enqueue_prompt(&mut self, trimmed: &str) -> bool {
        self.open = true;
        if self.queued_prompts.len() >= MAX_QUEUED_PROMPTS {
            self.last_error = Some(QUEUE_FULL_SENTENCE.to_string());
            return false;
        }
        self.queued_prompts.push_back(trimmed.to_string());
        self.record_phone_event("queued", "Queued", trimmed);
        self.steps.push(("Queued".into(), trimmed.to_string()));
        true
    }

    /// Checks the Co-Pilot daily spending cap and returns the remaining budget allowed for this
    /// run (capped by `settings.max_budget_usd` and any explicit `cap_usd`), or `Err` if the
    /// daily cap is already reached.
    pub(super) fn copilot_run_budget(
        &mut self,
        settings: &AssistantSettings,
        cap_usd: Option<f64>,
    ) -> Result<f64, String> {
        let run_cap = if settings.max_budget_usd.is_finite() {
            settings.max_budget_usd.max(0.05)
        } else {
            0.05
        };
        self.roll_to_today();
        let day_limit = settings.copilot_day_limit_usd;
        if !day_limit.is_finite() || day_limit < 0.0 || !self.copilot_today_cost_usd.is_finite() {
            let msg = daily_cap_reached_sentence(self.copilot_today_cost_usd, day_limit);
            self.last_error = Some(msg.clone());
            return Err(msg);
        }
        let remaining_day = if day_limit > 0.0 {
            let left = day_limit - self.copilot_today_cost_usd;
            if !left.is_finite() || left <= 0.0 {
                let msg = daily_cap_reached_sentence(self.copilot_today_cost_usd, day_limit);
                self.last_error = Some(msg.clone());
                return Err(msg);
            }
            Some(left)
        } else {
            None
        };
        let mut budget = run_cap;
        if let Some(left) = remaining_day {
            budget = budget.min(left);
        }
        if let Some(cap) = cap_usd {
            if !cap.is_finite() || cap <= 0.0 {
                let msg = daily_cap_reached_sentence(self.copilot_today_cost_usd, day_limit);
                self.last_error = Some(msg.clone());
                return Err(msg);
            }
            budget = budget.min(cap);
        }
        Ok(budget)
    }

    /// Prepares a design-from-prompt approval card instead of rewriting surfaces immediately.
    pub fn request_design(&mut self, editor: &Editor, prompt: &str) {
        self.open = true;
        match preview_design(editor, prompt) {
            Ok(preview) => {
                self.last_error = None;
                self.pending_design = Some(preview);
            }
            Err(why) => {
                self.last_error = Some(plain_error(&why));
            }
        }
    }

    /// Applies the pending design card, records it in the undo ledger, and opens the Keep / Undo card.
    pub fn apply_pending_design(&mut self, editor: &mut Editor) -> Result<DesignSummary, String> {
        let Some(pending) = self.pending_design.take() else {
            return Err("No pending design to apply.".into());
        };
        let summary = design_from_prompt_with_ledger(editor, &pending.prompt, &mut self.ledger)
            .map_err(|why| {
                let msg = plain_error(&why);
                self.last_error = Some(msg.clone());
                msg
            })?;
        let msg = format!(
            "{} on {surfaces}, {cues}.",
            summary.theme,
            surfaces = count(summary.surfaces, "surface"),
            cues = count(summary.cues, "cue")
        );
        self.record_phone_event("design", "Design from prompt", &msg);
        self.steps.push(("Design from prompt".into(), msg.clone()));
        self.design_card = Some(msg);
        Ok(summary)
    }

    /// Dismisses the pending design approval card without changing the show.
    pub fn cancel_pending_design(&mut self) {
        self.pending_design = None;
    }

    /// Dismisses the applied design Keep / Undo card (keeping the change).
    pub fn keep_applied_design(&mut self) {
        self.design_card = None;
    }
}

impl std::fmt::Debug for super::SidecarRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Start {
                prompt,
                model,
                max_budget_usd,
                allow_photos,
                read_only,
                effort,
                fix_scan,
                notes_file,
                companion,
                system_prompt,
                history,
                max_turns,
                max_tokens,
                api_key,
            } => f
                .debug_struct("Start")
                .field("prompt", prompt)
                .field("model", model)
                .field("max_budget_usd", max_budget_usd)
                .field("allow_photos", allow_photos)
                .field("read_only", read_only)
                .field("effort", effort)
                .field("fix_scan", fix_scan)
                .field("notes_file", notes_file)
                .field("companion", companion)
                .field("system_prompt", system_prompt)
                .field("history", history)
                .field("max_turns", max_turns)
                .field("max_tokens", max_tokens)
                .field("api_key", &api_key.as_ref().map(|_| "<redacted>"))
                .finish(),
            Self::Approve { id, allow } => f
                .debug_struct("Approve")
                .field("id", id)
                .field("allow", allow)
                .finish(),
            Self::Stop => f.write_str("Stop"),
        }
    }
}

#[cfg(test)]
#[path = "assistant_state_ux_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::expect_used)]
mod copilot_cap_tests {
    use super::*;

    #[test]
    fn exhausted_copilot_daily_cap_refuses_even_with_explicit_cap_usd() {
        let mut state = AssistantState::default();
        let settings = AssistantSettings {
            copilot_day_limit_usd: 1.0,
            max_budget_usd: 2.0,
            ..AssistantSettings::default()
        };
        state.today_day = crate::assistant_day::current_epoch_day_or(None);
        state.copilot_today_cost_usd = 1.0;

        let err = state
            .copilot_run_budget(&settings, Some(0.50))
            .expect_err("exhausted daily cap must refuse explicit cap_usd");
        assert!(err.contains("spending limit"), "{err}");
        assert_eq!(state.last_error.as_deref(), Some(err.as_str()));

        state.copilot_today_cost_usd = 0.85;
        let ok = state
            .copilot_run_budget(&settings, Some(0.50))
            .expect("remaining daily budget should allow bounded run");
        assert!((ok - 0.15).abs() < 1e-12, "{ok}");

        // Non-finite or negative limits/spend/caps must fail closed, never disable the cap.
        let mut nan_limit = settings.clone();
        nan_limit.copilot_day_limit_usd = f64::NAN;
        assert!(state.copilot_run_budget(&nan_limit, Some(0.50)).is_err());
        state.copilot_today_cost_usd = f64::NAN;
        assert!(state.copilot_run_budget(&settings, Some(0.50)).is_err());
        state.copilot_today_cost_usd = 0.0;
        assert!(state.copilot_run_budget(&settings, Some(f64::NAN)).is_err());
    }

    #[test]
    fn sidecar_request_debug_redacts_api_key() {
        let secret = "example-secret-token-value-12345";
        let req = super::super::SidecarRequest::Start {
            prompt: "hi".into(),
            model: "claude-haiku-5-5".into(),
            max_budget_usd: 0.10,
            allow_photos: false,
            read_only: true,
            effort: None,
            fix_scan: false,
            notes_file: None,
            companion: true,
            system_prompt: None,
            history: Vec::new(),
            max_turns: Some(1),
            max_tokens: Some(64),
            api_key: Some(secret.into()),
        };
        let rendered = format!("{req:?}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
        assert!(!rendered.contains(secret), "{rendered}");
    }
}
