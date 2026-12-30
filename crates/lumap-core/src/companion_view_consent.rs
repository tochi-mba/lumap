//! Human-ask gate deciding when the companion's camera view may leave lumap.
//!
//! Implements owner decision D12 (`companion-view-waits-for-a-person`):
//! - A polling SDK client, MCP read tool, or lab probe is a **program**, not a person, and never
//!   opens the camera-view window.
//! - Only a person's spoken or typed ask opens the [`VIEW_ASK_WINDOW_SECS`] (30 s) window.
//! - When serving `/api/companion/view.png` or an MCP tool, [`CompanionViewGate::check_serve`]
//!   enforces the 30 s deadline immediately (without waiting for the next editor frame) and
//!   returns a clear plain-English refusal reason.
//! - Turning the camera off or turning camera viewing off blocks serving in every case.
//! - Records `"Last sent: HH:MM, after '...'"` and emits the laptop-only camera pill notice
//!   once per sent picture (never on the wall).

/// Seconds a camera picture may be served after a person's spoken or typed ask.
pub const VIEW_ASK_WINDOW_SECS: i64 = 30;
/// Maximum characters retained from a person's prompt in the `"Last sent"` summary.
pub const MAX_PROMPT_SUMMARY_CHARS: usize = 80;
/// Plain-English refusal returned when no person asked within the last 30 seconds.
pub const NO_ONE_ASKED_MSG: &str = "no one has asked in the last 30 s";
/// Plain-English refusal returned when the camera is switched off.
pub const CAMERA_OFF_MSG: &str = "the camera is turned off";
/// Plain-English refusal returned when companion camera viewing is disabled.
pub const VIEW_DISABLED_MSG: &str = "camera viewing is turned off for the companion";
/// Line shown under the tick before any picture has been sent today.
pub const NOT_SENT_TODAY_MSG: &str = "Not sent yet today";
/// Transient notice shown on the laptop camera pill when a picture leaves lumap.
pub const SENT_PILL_NOTICE: &str = "Sent one picture to the companion";
/// Exact wording for the companion camera-view setting tick.
pub const TICK_LABEL: &str = "The companion may look through the camera when you ask it something. The picture goes to the program you connected (for example Claude).";

/// What tried to trigger or fetch the companion's camera view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewTrigger {
    /// A person spoke aloud to the companion (opens the 30 s window).
    SpokenAsk,
    /// A person typed a question to the companion (opens the 30 s window).
    TypedAsk,
    /// An SDK or HTTP client polling `/api/companion/view.png` (never opens the window).
    PollingSdkClient,
    /// An MCP tool call requesting the picture (never opens the window).
    McpToolCall,
    /// An automated lab probe (never opens the window).
    LabHarness,
}

impl ViewTrigger {
    /// True only when triggered directly by a real person asking a question.
    #[must_use]
    pub const fn is_human_ask(self) -> bool {
        matches!(self, Self::SpokenAsk | Self::TypedAsk)
    }
}

/// Server-side context checked every time a picture might be served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewRequestInput {
    /// Whether the physical camera is currently permitted to run.
    pub camera_enabled: bool,
    /// Whether the user ticked the companion camera-view setting.
    pub allow_camera_view: bool,
    /// Current Unix timestamp in seconds.
    pub now_unix_secs: i64,
}

/// Decision returned before returning bytes on `/api/companion/view.png` or MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewDecision {
    /// Allowed to return a picture until `expires_at_unix_secs`.
    Allow {
        /// Unix timestamp when this window closes.
        expires_at_unix_secs: i64,
        /// Remaining whole seconds in `[1, VIEW_ASK_WINDOW_SECS]`.
        remaining_secs: i64,
    },
    /// Denied; return `reason` to the caller so clients stop polling blindly.
    Deny {
        /// Plain-English refusal reason.
        reason: &'static str,
    },
}

impl ViewDecision {
    /// True only when bytes may leave lumap.
    #[must_use]
    pub const fn is_allowed(self) -> bool {
        matches!(self, Self::Allow { .. })
    }

    /// Plain-English refusal reason, or `None` when allowed.
    #[must_use]
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Allow { .. } => None,
            Self::Deny { reason } => Some(reason),
        }
    }
}

/// Summary of the most recent camera picture sent to a connected companion program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastSentRecord {
    /// Local wall-clock time formatted as `"HH:MM"`.
    pub time_hhmm: String,
    /// Single-line truncated summary of the person's ask.
    pub prompt_summary: String,
}

impl LastSentRecord {
    /// Formats the line shown under the setting tick.
    #[must_use]
    pub fn format_line(&self) -> String {
        if self.prompt_summary.is_empty() {
            format!("Last sent: {}", self.time_hhmm)
        } else {
            format!(
                "Last sent: {}, after '{}'",
                self.time_hhmm, self.prompt_summary
            )
        }
    }
}

/// Tracks the 30 s human-ask window, last-sent audit line, and one-shot pill notice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanionViewGate {
    last_human_ask_unix_secs: Option<i64>,
    last_prompt: String,
    last_sent: Option<LastSentRecord>,
    pending_pill_notice: bool,
}

impl CompanionViewGate {
    /// Creates a closed gate with no picture sent yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records an incoming event; only [`ViewTrigger::SpokenAsk`] and [`ViewTrigger::TypedAsk`]
    /// open the 30 s serving window.
    ///
    /// Returns `true` when the window was opened or refreshed.
    pub fn record_event(&mut self, trigger: ViewTrigger, prompt: &str, now_unix_secs: i64) -> bool {
        if !trigger.is_human_ask() {
            return false;
        }
        self.last_human_ask_unix_secs = Some(now_unix_secs);
        self.last_prompt = clean_prompt_summary(prompt);
        true
    }

    /// True if a person asked within [`VIEW_ASK_WINDOW_SECS`] strictly before `now_unix_secs`.
    #[must_use]
    pub const fn is_window_open_at(&self, now_unix_secs: i64) -> bool {
        match self.last_human_ask_unix_secs {
            Some(ask_at) => {
                now_unix_secs >= ask_at
                    && now_unix_secs.saturating_sub(ask_at) < VIEW_ASK_WINDOW_SECS
            }
            None => false,
        }
    }

    /// Clears the stored ask timestamp once the 30 s window has elapsed.
    ///
    /// Returns `true` when an expired window was cleared.
    pub fn expire_if_elapsed(&mut self, now_unix_secs: i64) -> bool {
        if let Some(ask_at) = self.last_human_ask_unix_secs {
            if now_unix_secs < ask_at
                || now_unix_secs.saturating_sub(ask_at) >= VIEW_ASK_WINDOW_SECS
            {
                self.last_human_ask_unix_secs = None;
                return true;
            }
        }
        false
    }

    /// Evaluates whether a picture may leave lumap right now.
    #[must_use]
    pub const fn check_serve(&self, input: &ViewRequestInput) -> ViewDecision {
        if !input.camera_enabled {
            return ViewDecision::Deny {
                reason: CAMERA_OFF_MSG,
            };
        }
        if !input.allow_camera_view {
            return ViewDecision::Deny {
                reason: VIEW_DISABLED_MSG,
            };
        }
        let Some(ask_at) = self.last_human_ask_unix_secs else {
            return ViewDecision::Deny {
                reason: NO_ONE_ASKED_MSG,
            };
        };
        if input.now_unix_secs < ask_at {
            return ViewDecision::Deny {
                reason: NO_ONE_ASKED_MSG,
            };
        }
        let elapsed = input.now_unix_secs.saturating_sub(ask_at);
        if elapsed >= VIEW_ASK_WINDOW_SECS {
            return ViewDecision::Deny {
                reason: NO_ONE_ASKED_MSG,
            };
        }
        ViewDecision::Allow {
            expires_at_unix_secs: ask_at.saturating_add(VIEW_ASK_WINDOW_SECS),
            remaining_secs: VIEW_ASK_WINDOW_SECS.saturating_sub(elapsed),
        }
    }

    /// Checks permission and, if allowed, records the sent summary and arms the pill notice.
    pub fn try_send(&mut self, time_hhmm: &str, input: &ViewRequestInput) -> ViewDecision {
        let decision = self.check_serve(input);
        if decision.is_allowed() {
            self.last_sent = Some(LastSentRecord {
                time_hhmm: time_hhmm.trim().to_string(),
                prompt_summary: self.last_prompt.clone(),
            });
            self.pending_pill_notice = true;
        } else {
            let _ = self.expire_if_elapsed(input.now_unix_secs);
        }
        decision
    }

    /// Pops the one-shot laptop camera-pill notice when a picture was just sent.
    pub fn take_pill_notice(&mut self) -> Option<&'static str> {
        if self.pending_pill_notice {
            self.pending_pill_notice = false;
            Some(SENT_PILL_NOTICE)
        } else {
            None
        }
    }

    /// Plain-English line shown directly under the companion camera-view tick.
    #[must_use]
    pub fn last_sent_line(&self) -> String {
        self.last_sent.as_ref().map_or_else(
            || NOT_SENT_TODAY_MSG.to_string(),
            LastSentRecord::format_line,
        )
    }

    /// Always `false`: nothing about companion camera sending ever renders on the projector wall.
    #[must_use]
    pub const fn show_on_wall() -> bool {
        false
    }
}

fn clean_prompt_summary(prompt: &str) -> String {
    let single_line: String = prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\'', "");
    let mut out = String::new();
    for ch in single_line.chars().take(MAX_PROMPT_SUMMARY_CHARS) {
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(camera_enabled: bool, allow_camera_view: bool, now: i64) -> ViewRequestInput {
        ViewRequestInput {
            camera_enabled,
            allow_camera_view,
            now_unix_secs: now,
        }
    }

    #[test]
    fn polling_sdk_mcp_and_lab_never_open_the_camera_view_window() {
        let mut gate = CompanionViewGate::new();
        for trigger in [
            ViewTrigger::PollingSdkClient,
            ViewTrigger::McpToolCall,
            ViewTrigger::LabHarness,
        ] {
            assert!(!gate.record_event(trigger, "poll", 100));
            assert_eq!(
                gate.check_serve(&req(true, true, 100)),
                ViewDecision::Deny {
                    reason: NO_ONE_ASKED_MSG
                }
            );
        }
        assert_eq!(gate.last_sent_line(), NOT_SENT_TODAY_MSG);
        assert!(gate.take_pill_notice().is_none());
    }

    #[test]
    fn typed_ask_allows_picture_for_30_seconds_then_denies_with_reason() {
        let mut gate = CompanionViewGate::new();
        assert!(gate.record_event(ViewTrigger::TypedAsk, "what is on the shelf?", 1000));
        assert!(gate.is_window_open_at(1000));
        assert_eq!(
            gate.try_send("21:40", &req(true, true, 1012)),
            ViewDecision::Allow {
                expires_at_unix_secs: 1030,
                remaining_secs: 18,
            }
        );
        assert_eq!(
            gate.last_sent_line(),
            "Last sent: 21:40, after 'what is on the shelf?'"
        );
        assert_eq!(gate.take_pill_notice(), Some(SENT_PILL_NOTICE));
        assert!(gate.take_pill_notice().is_none());
        assert!(!CompanionViewGate::show_on_wall());

        // At exactly 30 s elapsed, serving stops automatically with plain refusal.
        let expired = gate.check_serve(&req(true, true, 1030));
        assert_eq!(
            expired,
            ViewDecision::Deny {
                reason: NO_ONE_ASKED_MSG
            }
        );
        assert!(gate.expire_if_elapsed(1030));
        assert!(!gate.is_window_open_at(1030));
    }

    #[test]
    fn camera_off_or_setting_off_always_denies_even_right_after_spoken_ask() {
        let mut gate = CompanionViewGate::new();
        assert!(gate.record_event(ViewTrigger::SpokenAsk, "look here", 500));
        assert_eq!(
            gate.check_serve(&req(false, true, 501)),
            ViewDecision::Deny {
                reason: CAMERA_OFF_MSG
            }
        );
        assert_eq!(
            gate.check_serve(&req(true, false, 501)),
            ViewDecision::Deny {
                reason: VIEW_DISABLED_MSG
            }
        );
        assert!(gate.take_pill_notice().is_none());
    }

    #[test]
    fn prompt_summary_sanitizes_whitespace_quotes_and_length() {
        let long = format!("  hello\n  world   'test'  {}", "a".repeat(120));
        let cleaned = clean_prompt_summary(&long);
        assert!(!cleaned.contains('\n'));
        assert!(!cleaned.contains('\''));
        assert_eq!(cleaned.chars().count(), MAX_PROMPT_SUMMARY_CHARS);
    }

    #[test]
    fn all_copy_has_no_em_dashes() {
        for s in [
            NO_ONE_ASKED_MSG,
            CAMERA_OFF_MSG,
            VIEW_DISABLED_MSG,
            NOT_SENT_TODAY_MSG,
            SENT_PILL_NOTICE,
            TICK_LABEL,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
