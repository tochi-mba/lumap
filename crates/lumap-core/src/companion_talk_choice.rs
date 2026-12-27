//! Persistent preference, owner-link gating, and instant speech rules for the companion's
//! **When it talks** control.
//!
//! Reuses [`crate::companion::manners::TalkPolicy`] and
//! [`crate::companion::manners::UnpromptedReason`] directly (zero duplication). Ensures:
//! - The choice is saved cleanly across restarts (corrupt files fall back to
//!   [`TalkPolicy::OnlyWhenAsked`]).
//! - Switching to [`TalkPolicy::NeverSpeaks`] stops a sentence immediately mid-speech.
//! - A person's own timer always rings even when speech is silenced.
//! - Global mute (`M`, D3) and Hush (`"Quiet until ..."`) always win over the policy.
//! - Only the owner's phone link may see or change the choice on the phone remote.

use crate::companion::manners::{TalkPolicy, UnpromptedReason};
use serde::{Deserialize, Serialize};

/// Format version for [`SavedTalkChoice`].
pub const TALK_CHOICE_VERSION: u32 = 1;
/// Exact combo-box label on the companion card and owner phone page.
pub const WHEN_IT_TALKS_LABEL: &str = "When it talks";

/// Returns the three combo-box options in canonical UI order using [`TalkPolicy::label`].
#[must_use]
pub fn combo_options() -> [(&'static str, TalkPolicy); 3] {
    TalkPolicy::ALL.map(|p| (p.label(), p))
}

/// Returns `true` if the phone remote may show and edit **When it talks**.
///
/// Restricted strictly to the owner's link.
#[must_use]
pub const fn can_change_on_phone(is_owner_link: bool) -> bool {
    is_owner_link
}

/// Returns `true` when changing policy or muting/hushing must interrupt active speech at once.
#[must_use]
pub const fn should_interrupt_now(
    new_policy: TalkPolicy,
    global_muted: bool,
    hushed: bool,
) -> bool {
    global_muted || hushed || matches!(new_policy, TalkPolicy::NeverSpeaks)
}

/// Persisted **When it talks** setting saved across restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTalkChoice {
    /// Schema version (currently [`TALK_CHOICE_VERSION`]).
    #[serde(default = "default_version")]
    pub version: u32,
    /// Chosen talk policy (defaults to [`TalkPolicy::OnlyWhenAsked`]).
    #[serde(default)]
    pub policy: TalkPolicy,
}

const fn default_version() -> u32 {
    TALK_CHOICE_VERSION
}

impl Default for SavedTalkChoice {
    fn default() -> Self {
        Self {
            version: TALK_CHOICE_VERSION,
            policy: TalkPolicy::OnlyWhenAsked,
        }
    }
}

impl SavedTalkChoice {
    /// Wraps `policy` in a versioned record ready for saving.
    #[must_use]
    pub const fn new(policy: TalkPolicy) -> Self {
        Self {
            version: TALK_CHOICE_VERSION,
            policy,
        }
    }

    /// Serialises to pretty JSON.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Parses JSON, safely falling back to [`TalkPolicy::OnlyWhenAsked`] if corrupt or newer.
    #[must_use]
    pub fn from_json_or_default(text: &str) -> Self {
        let Ok(parsed) = serde_json::from_str::<Self>(text) else {
            return Self::default();
        };
        if parsed.version > TALK_CHOICE_VERSION {
            return Self::default();
        }
        parsed
    }
}

/// What triggered a companion remark or alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechTrigger {
    /// A person directly spoke or typed to the companion.
    AskedByPerson,
    /// A person's own timer finished (must always ring).
    OwnerTimer,
    /// A scheduled or due remark when allowed to speak first.
    DueRemark,
    /// Another unprompted reason from [`UnpromptedReason`].
    Unprompted(UnpromptedReason),
}

/// Live room context evaluated by [`evaluate_speech`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct SpeechContext {
    /// Current talk policy chosen on the companion card.
    pub policy: TalkPolicy,
    /// What triggered this speech.
    pub trigger: SpeechTrigger,
    /// Global mute (`M` key, D3) - always wins.
    pub global_muted: bool,
    /// Active Hush (`"Quiet until ..."`) - always wins over `policy`.
    pub hushed: bool,
    /// True during quiet hours.
    pub in_quiet_hours: bool,
    /// True while a live show is running.
    pub in_live_show: bool,
}

/// Exact action the companion should take right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct SpeechDecision {
    /// True if spoken audio should play.
    pub speak_aloud: bool,
    /// True if any mid-sentence speech already playing must stop at once.
    pub stop_current_speech: bool,
    /// True if the text bubble may still be shown quietly.
    pub show_bubble: bool,
    /// True if an owner timer must still ring.
    pub ring_timer: bool,
    /// Plain reason suitable for tests and diagnostics.
    pub why: &'static str,
}

/// Evaluates whether the companion may speak right now under `ctx`.
#[must_use]
pub const fn evaluate_speech(ctx: &SpeechContext) -> SpeechDecision {
    let is_timer = matches!(
        ctx.trigger,
        SpeechTrigger::OwnerTimer | SpeechTrigger::Unprompted(UnpromptedReason::OwnerTimer)
    );
    if ctx.global_muted {
        return SpeechDecision {
            speak_aloud: false,
            stop_current_speech: true,
            show_bubble: true,
            ring_timer: is_timer,
            why: "Muted with M",
        };
    }
    if ctx.hushed {
        return SpeechDecision {
            speak_aloud: false,
            stop_current_speech: true,
            show_bubble: true,
            ring_timer: is_timer,
            why: "Hushed for now",
        };
    }
    if matches!(ctx.policy, TalkPolicy::NeverSpeaks) {
        return SpeechDecision {
            speak_aloud: false,
            stop_current_speech: true,
            show_bubble: true,
            ring_timer: is_timer,
            why: "Set to Never speaks",
        };
    }
    match ctx.trigger {
        SpeechTrigger::AskedByPerson => SpeechDecision {
            speak_aloud: true,
            stop_current_speech: false,
            show_bubble: true,
            ring_timer: false,
            why: "Answered directly",
        },
        SpeechTrigger::OwnerTimer | SpeechTrigger::Unprompted(UnpromptedReason::OwnerTimer) => {
            let speak_aloud = matches!(ctx.policy, TalkPolicy::NowAndThen);
            SpeechDecision {
                speak_aloud,
                stop_current_speech: false,
                show_bubble: true,
                ring_timer: true,
                why: "Owner timer rings",
            }
        }
        SpeechTrigger::Unprompted(UnpromptedReason::AmbientChatter) => SpeechDecision {
            speak_aloud: false,
            stop_current_speech: false,
            show_bubble: false,
            ring_timer: false,
            why: "Ambient chatter stays silent",
        },
        SpeechTrigger::DueRemark
        | SpeechTrigger::Unprompted(
            UnpromptedReason::OwnerDoorbell | UnpromptedReason::OwnerRequestedAlert,
        ) => {
            if matches!(ctx.policy, TalkPolicy::OnlyWhenAsked) {
                SpeechDecision {
                    speak_aloud: false,
                    stop_current_speech: false,
                    show_bubble: true,
                    ring_timer: false,
                    why: "Only speaks when asked",
                }
            } else if ctx.in_quiet_hours || ctx.in_live_show {
                SpeechDecision {
                    speak_aloud: false,
                    stop_current_speech: false,
                    show_bubble: true,
                    ring_timer: false,
                    why: "Held back during quiet hours or live show",
                }
            } else {
                SpeechDecision {
                    speak_aloud: true,
                    stop_current_speech: false,
                    show_bubble: true,
                    ring_timer: false,
                    why: "Allowed by Now and then",
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(policy: TalkPolicy, trigger: SpeechTrigger) -> SpeechContext {
        SpeechContext {
            policy,
            trigger,
            global_muted: false,
            hushed: false,
            in_quiet_hours: false,
            in_live_show: false,
        }
    }

    #[test]
    fn reuses_canonical_talk_policy_labels_and_defaults() {
        let opts = combo_options();
        assert_eq!(
            opts[0],
            ("Only when I talk to it", TalkPolicy::OnlyWhenAsked)
        );
        assert_eq!(opts[1], ("Now and then", TalkPolicy::NowAndThen));
        assert_eq!(opts[2], ("Never speaks", TalkPolicy::NeverSpeaks));
        assert_eq!(SavedTalkChoice::default().policy, TalkPolicy::OnlyWhenAsked);
        assert_eq!(WHEN_IT_TALKS_LABEL, "When it talks");
    }

    #[test]
    fn never_speaks_stops_mid_sentence_and_still_rings_timer() {
        assert!(should_interrupt_now(TalkPolicy::NeverSpeaks, false, false));
        let asked = evaluate_speech(&ctx(TalkPolicy::NeverSpeaks, SpeechTrigger::AskedByPerson));
        assert!(!asked.speak_aloud);
        assert!(asked.stop_current_speech);
        assert!(asked.show_bubble);

        let timer = evaluate_speech(&ctx(TalkPolicy::NeverSpeaks, SpeechTrigger::OwnerTimer));
        assert!(!timer.speak_aloud);
        assert!(timer.stop_current_speech);
        assert!(timer.ring_timer);
    }

    #[test]
    fn only_when_asked_answers_direct_questions_but_holds_due_remarks() {
        assert!(
            evaluate_speech(&ctx(
                TalkPolicy::OnlyWhenAsked,
                SpeechTrigger::AskedByPerson
            ))
            .speak_aloud
        );
        let due = evaluate_speech(&ctx(TalkPolicy::OnlyWhenAsked, SpeechTrigger::DueRemark));
        assert!(!due.speak_aloud);
        assert!(due.show_bubble);

        let timer = evaluate_speech(&ctx(TalkPolicy::OnlyWhenAsked, SpeechTrigger::OwnerTimer));
        assert!(timer.ring_timer);
    }

    #[test]
    fn now_and_then_speaks_due_remarks_except_quiet_hours_and_live_show() {
        assert!(
            evaluate_speech(&ctx(TalkPolicy::NowAndThen, SpeechTrigger::DueRemark)).speak_aloud
        );
        let mut quiet = ctx(TalkPolicy::NowAndThen, SpeechTrigger::DueRemark);
        quiet.in_quiet_hours = true;
        assert!(!evaluate_speech(&quiet).speak_aloud);

        let mut show = ctx(TalkPolicy::NowAndThen, SpeechTrigger::DueRemark);
        show.in_live_show = true;
        assert!(!evaluate_speech(&show).speak_aloud);

        assert!(
            !evaluate_speech(&ctx(
                TalkPolicy::NowAndThen,
                SpeechTrigger::Unprompted(UnpromptedReason::AmbientChatter)
            ))
            .speak_aloud
        );
    }

    #[test]
    fn hush_and_global_mute_always_win_over_policy() {
        let mut hushed = ctx(TalkPolicy::NowAndThen, SpeechTrigger::AskedByPerson);
        hushed.hushed = true;
        let d_h = evaluate_speech(&hushed);
        assert!(!d_h.speak_aloud && d_h.stop_current_speech);

        let mut muted = ctx(TalkPolicy::NowAndThen, SpeechTrigger::OwnerTimer);
        muted.global_muted = true;
        let d_m = evaluate_speech(&muted);
        assert!(!d_m.speak_aloud && d_m.stop_current_speech && d_m.ring_timer);
    }

    #[test]
    fn persists_across_json_round_trip_and_restricts_phone_to_owner_link() {
        let saved = SavedTalkChoice::new(TalkPolicy::NowAndThen);
        let json = saved
            .to_json()
            .unwrap_or_else(|e| panic!("encode failed: {e}"));
        assert_eq!(SavedTalkChoice::from_json_or_default(&json), saved);
        assert_eq!(
            SavedTalkChoice::from_json_or_default("{not valid json"),
            SavedTalkChoice::default()
        );
        assert_eq!(
            SavedTalkChoice::from_json_or_default(r#"{"version": 99, "policy": "never_speaks"}"#),
            SavedTalkChoice::default()
        );
        assert!(can_change_on_phone(true));
        assert!(!can_change_on_phone(false));
    }
}
