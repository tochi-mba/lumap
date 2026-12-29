//! Companion memory, Co-Pilot conversation history, daily-cap enforcement, retry,
//! missing-key check, and design-from-prompt approval card helpers for [`AssistantState`].

use super::assistant_loop::ModelTurn;
use super::{
    AssistantState, CompanionExchange, Editor, TurnMessage, COMPANION_HISTORY_MAX,
    COMPANION_HISTORY_MAX_AGE,
};
use crate::assistant_errors::{
    daily_cap_reached_sentence, plain_error, MAX_QUEUED_PROMPTS, QUEUE_FULL_SENTENCE,
};
use crate::assistant_tools::{design_from_prompt_with_ledger, preview_design, DesignSummary};
use crate::settings::AssistantSettings;
use lumap_core::words::count;
use std::time::Instant;

impl AssistantState {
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

    /// Checks the Co-Pilot daily spending cap when `cap_usd` is `None`.
    /// Returns the remaining budget allowed for this run, or `Err` if already capped.
    pub(super) fn copilot_run_budget(
        &mut self,
        settings: &AssistantSettings,
        cap_usd: Option<f64>,
    ) -> Result<f64, String> {
        let run_cap = settings.max_budget_usd.max(0.05);
        if let Some(cap) = cap_usd {
            return Ok(run_cap.min(cap));
        }
        self.roll_to_today();
        let day_limit = settings.copilot_day_limit_usd;
        if day_limit > 0.0 {
            let left = day_limit - self.copilot_today_cost_usd;
            if left <= 0.0 {
                let msg = daily_cap_reached_sentence(self.copilot_today_cost_usd, day_limit);
                self.last_error = Some(msg.clone());
                return Err(msg);
            }
            return Ok(run_cap.min(left));
        }
        Ok(run_cap)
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

#[cfg(test)]
#[path = "assistant_state_ux_tests.rs"]
mod tests;
