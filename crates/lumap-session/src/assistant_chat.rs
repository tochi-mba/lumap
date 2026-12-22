//! The Co-Pilot's chat: what was asked and answered since *New chat*, so a follow-up question
//! knows what came before, what a failed run says in plain words, asking it again, and the most
//! the Co-Pilot may spend in a day.

use super::assistant::{AssistantState, CompanionExchange};
use super::assistant_anthropic::{is_offline_error, OFFLINE_ERROR_PREFIX};
use super::assistant_loop::{ModelTurn, TurnMessage, TURN_STEP};
use super::Editor;
use crate::settings::AssistantSettings;
use std::collections::VecDeque;
use std::time::Instant;

/// Earlier questions and answers kept in one chat.
pub const CHAT_MAX: usize = 12;
/// Characters kept of one earlier question or answer.
const CLIP_CHARS: usize = 4_000;
/// Characters of the chat sent along with a new question (the newest exchanges that fit): about
/// two cents of input on the default model, so a long chat cannot use up a small run budget.
const SEND_CHARS: usize = 12_000;
/// Questions that may wait while a run is going; each one may spend a whole run budget.
pub const QUEUE_MAX: usize = 5;
/// What is said when a question is turned away because [`QUEUE_MAX`] already wait.
pub const QUEUE_FULL: &str =
    "Five questions are already waiting for the Co-Pilot. Ask again when one is answered.";
/// How [`day_limit_sentence`] starts.
const DAY_LIMIT_START: &str = "The Co-Pilot has reached its limit for today";

/// The question the drawer shows now.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Question {
    prompt: String,
    fix_scan: bool,
    /// Asked under somebody else's limit (a companion's hand-over): the day's whole cost it may
    /// reach, asked again or not.
    until_usd: Option<f64>,
    /// What Claude answered (as far as it got, when the run failed).
    answer: Option<String>,
}

/// The chat since *New chat* (kept in memory only).
#[derive(Debug, Clone, Default)]
pub struct Chat {
    earlier: VecDeque<CompanionExchange>,
    now: Option<Question>,
    /// Why the run for the question shown now failed.
    failed: Option<String>,
}

impl Chat {
    /// The exchanges before the question shown now, oldest first.
    pub fn earlier(&self) -> impl Iterator<Item = &CompanionExchange> {
        self.earlier.iter()
    }

    /// The question asked last, answered or not.
    #[must_use]
    pub fn asked(&self) -> Option<&str> {
        self.now.as_ref().map(|q| q.prompt.as_str())
    }

    /// Files the question shown now with the earlier ones when it was answered; one that never
    /// was is let go.
    pub(crate) fn file_now(&mut self) {
        self.failed = None;
        let Some(q) = self.now.take() else {
            return;
        };
        let Some(answer) = q.answer else {
            return;
        };
        if self.earlier.len() >= CHAT_MAX {
            self.earlier.pop_front();
        }
        self.earlier.push_back(CompanionExchange {
            user: clip(&q.prompt),
            assistant: clip(&answer),
            at: Instant::now(),
        });
    }

    /// A new question is being asked; `until_usd` is the day's cost it may reach when a limit
    /// other than the Co-Pilot's own holds it.
    pub(crate) fn begin(&mut self, prompt: &str, fix_scan: bool, until_usd: Option<f64>) {
        self.file_now();
        self.now = Some(Question {
            prompt: prompt.to_string(),
            fix_scan,
            until_usd,
            answer: None,
        });
    }

    /// The run for the question shown now ended with `answer`.
    pub(crate) fn answered(&mut self, answer: &str) {
        if let Some(q) = &mut self.now {
            // An answer that only made changes has no words; Claude is still told it was done.
            let answer = answer.trim();
            q.answer = Some(if answer.is_empty() { "Done." } else { answer }.to_string());
        }
    }

    /// The earlier exchanges sent with the next question: the newest that fit [`SEND_CHARS`].
    pub(crate) fn history(&self) -> Vec<TurnMessage> {
        let mut left = SEND_CHARS;
        let mut keep = 0;
        for ex in self.earlier.iter().rev() {
            let size = ex.user.chars().count() + ex.assistant.chars().count();
            if size > left {
                break;
            }
            left -= size;
            keep += 1;
        }
        as_history(self.earlier.iter().skip(self.earlier.len() - keep))
    }
}

/// The first [`CLIP_CHARS`] characters of `text`.
fn clip(text: &str) -> String {
    text.trim().chars().take(CLIP_CHARS).collect()
}

/// Exchanges as the user and assistant messages Claude is sent.
pub(crate) fn as_history<'a>(
    exchanges: impl Iterator<Item = &'a CompanionExchange>,
) -> Vec<TurnMessage> {
    exchanges
        .flat_map(|ex| {
            [
                TurnMessage::user(&ex.user),
                TurnMessage::assistant(&ModelTurn {
                    text: ex.assistant.clone(),
                    ..ModelTurn::default()
                }),
            ]
        })
        .collect()
}

/// Why a run failed, for a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    /// What happened and what to do about it.
    pub says: String,
    /// True when the cure is in Settings (the key, or a limit).
    pub in_settings: bool,
}

/// `raw` (the API's own error, a curl line, or a sentence of lumap's) in plain words. A sentence
/// that is already plain comes back as it is.
#[must_use]
pub fn trouble(raw: &str) -> Trouble {
    // What the API reports arrives as "kind: message".
    let (kind, message) = raw.split_once(": ").unwrap_or(("", raw));
    let no_money = ["credit balance", "usage limits"]
        .iter()
        .any(|s| message.contains(s));
    let (says, in_settings) = match kind {
        // Both sentences about a missing key name the variable; no API error does.
        _ if raw.contains("ANTHROPIC_API_KEY") => (NO_KEY, true),
        _ if raw.starts_with(OFFLINE_ERROR_PREFIX) => (OFFLINE, false),
        _ if raw.starts_with("the Claude API stream ended") => (BROKE_OFF, false),
        _ if IN_SETTINGS.iter().any(|s| raw.starts_with(s)) => (raw, true),
        "cannot run curl" | "cannot talk to curl" => (NO_CURL, false),
        "authentication_error" => (WRONG_KEY, true),
        "permission_error" => (KEY_MAY_NOT, true),
        "billing_error" => (NO_MONEY, false),
        "invalid_request_error" | "rate_limit_error" if no_money => (NO_MONEY, false),
        "invalid_request_error" => (message, false),
        "not_found_error" => (NO_MODEL, false),
        "rate_limit_error" => (TOO_FAST, false),
        "overloaded_error" | "api_error" | "timeout_error" => (BUSY, false),
        "request_too_large" => (TOO_LONG, false),
        _ => (raw, false),
    };
    Trouble {
        says: says.to_string(),
        in_settings,
    }
}

/// Said when there is no key at all.
pub const NO_KEY: &str = "The Co-Pilot needs a Claude key, and there is none yet. Add one in Settings, under Companion / AI.";
/// Said when Anthropic refuses the key.
pub const WRONG_KEY: &str =
    "Claude did not accept the key. Check it in Settings, under Companion / AI.";
const KEY_MAY_NOT: &str =
    "This Claude key is not allowed to do that. Use another key in Settings, under Companion / AI.";
/// Said when the request never reached Claude.
pub const OFFLINE: &str =
    "lumap could not reach Claude. Check that this computer is on the internet.";
const BROKE_OFF: &str = "The connection to Claude broke off before the answer was finished.";
const NO_CURL: &str =
    "lumap could not start curl, the small program it uses to reach the internet.";
/// Said when Claude is overloaded or failing.
pub const BUSY: &str = "Claude is busy or having trouble right now. Wait a minute first.";
const TOO_FAST: &str = "That was too much at once for your Anthropic account. Wait a minute first.";
const NO_MODEL: &str =
    "Anthropic does not have the Claude model lumap asked for, or this key may not use it.";
const TOO_LONG: &str =
    "That was too long to send to Claude. Start a new chat and ask for less at once.";
/// How lumap's own sentences about a limit in Settings start.
const IN_SETTINGS: [&str; 3] = [DAY_LIMIT_START, "Budget limit reached", "Only $"];
/// What an Anthropic account with nothing left to spend is told.
const NO_MONEY: &str = "The Anthropic account your key belongs to is out of credit or at a limit set there. Look under Billing at platform.claude.com.";

/// The Co-Pilot's own day limit in US dollars, or `None` when it is set to exactly zero (no
/// limit). One that makes no sense (below zero, not a number, endless) lets nothing be spent:
/// a damaged settings file never takes the limit away.
#[must_use]
pub fn copilot_day_limit(settings: &AssistantSettings) -> Option<f64> {
    let limit = settings.copilot_day_limit_usd;
    if limit == 0.0 {
        None
    } else if limit.is_finite() {
        Some(limit.max(0.0))
    } else {
        Some(0.0)
    }
}

/// What is said once the Co-Pilot has spent its limit for the day.
#[must_use]
pub fn day_limit_sentence(settings: &AssistantSettings) -> String {
    let limit_usd = copilot_day_limit(settings).unwrap_or(0.0);
    format!(
        "{DAY_LIMIT_START} (${limit_usd:.2}). Raise it in Settings, under Companion / AI, or go on tomorrow."
    )
}

impl AssistantState {
    /// What the Co-Pilot may still spend today; no end to it when the limit is zero.
    #[must_use]
    pub fn copilot_left_today(&self, settings: &AssistantSettings) -> f64 {
        copilot_day_limit(settings).map_or(f64::INFINITY, |limit| {
            (limit - self.today_cost_usd).max(0.0)
        })
    }

    /// The run ended (or never started) because of `why`. A Co-Pilot question keeps as much of
    /// its answer as had arrived, so "go on" makes sense, and can be asked again.
    pub(crate) fn run_failed(&mut self, why: String) {
        if is_offline_error(&why) {
            self.last_try_ok = false;
            if self.companion.active {
                self.companion.offline_error = true;
            }
        }
        self.record_phone_event("error", "Error", &trouble(&why).says);
        if !self.companion.active {
            let partial = self
                .steps
                .iter()
                .rev()
                .find(|(title, _)| title.starts_with(TURN_STEP))
                .map(|(_, text)| text.clone());
            if let Some(partial) = partial {
                self.chat.answered(&partial);
            }
            self.chat.failed = Some(why.clone());
        }
        self.last_error = Some(why);
    }

    /// Whether the error shown is a failed question's, which can be asked again now.
    #[must_use]
    pub fn can_try_again(&self) -> bool {
        !self.running
            && self.pending_approval.is_none()
            && self.chat.now.is_some()
            && self.chat.failed.is_some()
            && self.chat.failed == self.last_error
    }

    /// Asks the question that failed once more, under the same limits.
    pub fn try_again(&mut self, editor: &Editor, settings: &AssistantSettings) {
        if !settings.enabled || !self.can_try_again() {
            return;
        }
        self.roll_to_today();
        if let Some(q) = self.chat.now.take() {
            let cap_usd = q
                .until_usd
                .map(|until| (until - self.today_cost_usd).max(0.0));
            self.start_capped(editor, settings, &q.prompt, q.fix_scan, cap_usd);
        }
    }

    /// Whether the drawer has nothing in it yet: no question, step, answer or error.
    #[must_use]
    pub fn nothing_asked_yet(&self) -> bool {
        !self.running
            && self.pending_approval.is_none()
            && self.chat.now.is_none()
            && self.chat.earlier.is_empty()
            && self.steps.is_empty()
            && self.last_summary.is_none()
            && self.last_error.is_none()
    }

    /// *New chat*: the next question starts from nothing. What the last run changed can still be
    /// undone. Does nothing while a run or the companion's answer is going on.
    pub fn new_chat(&mut self) {
        if self.running || self.pending_approval.is_some() || self.companion.active {
            return;
        }
        self.chat = Chat::default();
        self.steps.clear();
        self.streaming.clear();
        self.last_summary = None;
        self.last_error = None;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_chat_tests.rs"]
mod tests;
