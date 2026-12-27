//! Human-only gate protecting *Friends are here*, approvals, and personal notices (D12).
//!
//! Design rule D12: **a program is not a person.** Holding a copied one-tap Full or Room link
//! token, sending `written: true`, or calling over Lab HTTP, OSC, MIDI, MCP, the Assistant,
//! the Companion, or automation rules must never end *Friends are here*, approve an ask, or
//! say yes for the owner.
//!
//! Reuses [`crate::command::Actor`] and [`crate::recording_consent::PhoneLinkRole`] with zero
//! duplication. Pure Rust, no I/O, no external dependencies.

use crate::command::Actor;
use crate::recording_consent::PhoneLinkRole;

/// Default lifetime (seconds) for a pending phone request asking the computer to end
/// *Friends are here*.
pub const END_ASK_TTL_SECS: f64 = 30.0;

/// Prompt shown at the computer when a phone asks to end *Friends are here* under
/// [`HumanCheckPolicy::AskAtComputer`].
pub const ASK_AT_COMPUTER_END_PROMPT: &str = "A phone wants to end Friends are here. Allow?";
/// Message shown on a one-tap link when it tries to end *Friends are here*.
pub const ONE_TAP_CANNOT_END_MSG: &str = "Ask at the computer to end this.";
/// Message returned when a program attempts to end *Friends are here*.
pub const PROGRAM_CANNOT_END_MSG: &str =
    "A program cannot end Friends are here. Only a person at lumap or a paired phone can.";
/// Message returned when a program attempts to approve an ask or answer yes for the owner.
pub const PROGRAM_CANNOT_APPROVE_MSG: &str =
    "A program cannot approve this or say yes for the owner.";
/// Message returned when a scoped phone link (Guest, Show, Game) tries to end *Friends are here*.
pub const SCOPED_LINK_DENY_MSG: &str =
    "This link cannot end Friends are here. Use a paired phone or the computer.";
/// Placeholder replacing private message bodies and codes when sent to non-paired callers.
pub const PERSONAL_REDACTED_MSG: &str =
    "Personal message hidden. Check a paired phone or this computer.";

/// How a phone-remote request proved it came from a person rather than a copied token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhoneProof {
    /// Device completed explicit pairing with this computer.
    PairedPhone,
    /// Default one-tap token link (a script holding the URL can imitate it).
    OneTapLink,
    /// Explicit API or automation token.
    ApiToken,
}

/// Owner policy deciding how a phone may end *Friends are here*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HumanCheckPolicy {
    /// D12 default: only this computer or a paired phone (Full or Room) may end it;
    /// one-tap links may still turn *Friends are here* on.
    #[default]
    PairedPhoneOrLocal,
    /// Strictest: any phone request queues an approval ask at this computer.
    AskAtComputer,
}

/// Privileged action guarded by D12.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrivilegedAction {
    /// Enable *Friends are here* (privacy-protective; always safe).
    TurnFriendsOn,
    /// Disable *Friends are here* (human-only under D12).
    EndFriends,
    /// Approve a pending permission ask (human-only under D12).
    ApproveAsk,
    /// Answer yes on the owner's behalf (human-only under D12).
    SayYesForOwner,
}

/// Authenticated context describing who sent a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallerContext {
    /// Source actor from `lumap_core::command`.
    pub actor: Actor,
    /// Phone link role when `actor == Actor::PhoneRemote`.
    pub phone_role: Option<PhoneLinkRole>,
    /// Phone pairing proof when `actor == Actor::PhoneRemote`.
    pub phone_proof: Option<PhoneProof>,
    /// True when the request was flagged as a local desktop interaction.
    pub is_local_desktop: bool,
    /// Caller-supplied `written` claim (never trusted as proof of a human under D12).
    pub written_flag: bool,
}

impl CallerContext {
    /// A person directly at this computer's desktop UI, palette, or keyboard shortcut.
    #[must_use]
    pub const fn local_person(actor: Actor) -> Self {
        Self {
            actor,
            phone_role: None,
            phone_proof: None,
            is_local_desktop: true,
            written_flag: true,
        }
    }

    /// A phone-remote request with explicit role and pairing proof.
    #[must_use]
    pub const fn phone(role: PhoneLinkRole, proof: PhoneProof) -> Self {
        Self {
            actor: Actor::PhoneRemote,
            phone_role: Some(role),
            phone_proof: Some(proof),
            is_local_desktop: false,
            written_flag: false,
        }
    }

    /// An automated/program caller (Lab, OSC, MIDI, MCP, Assistant, Companion, Rule).
    #[must_use]
    pub const fn program(actor: Actor, written_flag: bool) -> Self {
        Self {
            actor,
            phone_role: None,
            phone_proof: None,
            is_local_desktop: false,
            written_flag,
        }
    }
}

/// Machine-readable reason a request was denied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuardDenyReason {
    /// Automated/program caller cannot perform a human-only action (D12).
    ProgramNotHuman,
    /// Unpaired one-tap link cannot end *Friends are here* or approve asks.
    OneTapNotPaired,
    /// Phone role lacks authority (Guest, Show, or Game).
    ScopedPhoneRole,
}

/// Result of evaluating a D12-guarded action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardDecision {
    /// Permitted immediately.
    Allow,
    /// Queue an explicit approval prompt at this computer.
    AskAtComputer {
        /// Plain prompt text shown on the computer.
        prompt: &'static str,
    },
    /// Refused immediately with a plain-English explanation.
    Deny {
        /// Machine-readable denial reason.
        reason: GuardDenyReason,
        /// Plain-English message explaining why and what to do next.
        message: &'static str,
    },
}

/// Tracks a pending phone request waiting for a person at this computer to allow or decline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingEndAsk {
    /// Timestamp (seconds) when the ask expires if nobody answers.
    pub expires_at_secs: f64,
    /// Role of the phone that asked.
    pub role: PhoneLinkRole,
}

impl PendingEndAsk {
    /// Creates a new ask expiring after [`END_ASK_TTL_SECS`].
    #[must_use]
    pub fn new(now_secs: f64, role: PhoneLinkRole) -> Self {
        let base = if now_secs.is_finite() {
            now_secs.max(0.0)
        } else {
            0.0
        };
        Self {
            expires_at_secs: base + END_ASK_TTL_SECS,
            role,
        }
    }

    /// True while the ask has not yet expired at `now_secs`.
    #[must_use]
    pub fn is_valid_at(self, now_secs: f64) -> bool {
        now_secs.is_finite() && now_secs <= self.expires_at_secs
    }
}

/// True when `caller` is verified to be a person at this computer (desktop UI, palette, or
/// shortcut). Programs and spoofed `written_flag` values always return `false`.
#[must_use]
pub const fn is_local_human(caller: &CallerContext) -> bool {
    caller.is_local_desktop
        && matches!(
            caller.actor,
            Actor::Person | Actor::Palette | Actor::Shortcut
        )
}

/// True when `caller` is a paired phone with `Full` or `Room` role.
#[must_use]
pub const fn is_paired_host_phone(caller: &CallerContext) -> bool {
    matches!(caller.actor, Actor::PhoneRemote)
        && matches!(caller.phone_proof, Some(PhoneProof::PairedPhone))
        && matches!(
            caller.phone_role,
            Some(PhoneLinkRole::Full | PhoneLinkRole::Room)
        )
}

/// Evaluates whether `caller` may perform `action` under `policy`.
#[must_use]
pub const fn check_friends_action(
    action: PrivilegedAction,
    caller: &CallerContext,
    policy: HumanCheckPolicy,
) -> GuardDecision {
    // Turning privacy protection ON is always safe, even from a one-tap link or automation.
    if matches!(action, PrivilegedAction::TurnFriendsOn) {
        return GuardDecision::Allow;
    }

    if is_local_human(caller) {
        return GuardDecision::Allow;
    }

    if matches!(caller.actor, Actor::PhoneRemote) {
        return check_phone_action(action, caller, policy);
    }

    // Every other actor (Lab, OSC, MIDI, MCP, Assistant, Companion, Rule) is a program:
    // even if `written_flag` is true, D12 forbids ending Friends are here or approving asks.
    let message = match action {
        PrivilegedAction::EndFriends => PROGRAM_CANNOT_END_MSG,
        PrivilegedAction::ApproveAsk | PrivilegedAction::SayYesForOwner => {
            PROGRAM_CANNOT_APPROVE_MSG
        }
        PrivilegedAction::TurnFriendsOn => return GuardDecision::Allow,
    };
    GuardDecision::Deny {
        reason: GuardDenyReason::ProgramNotHuman,
        message,
    }
}

const fn check_phone_action(
    action: PrivilegedAction,
    caller: &CallerContext,
    policy: HumanCheckPolicy,
) -> GuardDecision {
    if !matches!(
        caller.phone_role,
        Some(PhoneLinkRole::Full | PhoneLinkRole::Room)
    ) {
        return GuardDecision::Deny {
            reason: GuardDenyReason::ScopedPhoneRole,
            message: SCOPED_LINK_DENY_MSG,
        };
    }

    match caller.phone_proof {
        Some(PhoneProof::ApiToken) => {
            let message = match action {
                PrivilegedAction::EndFriends => PROGRAM_CANNOT_END_MSG,
                _ => PROGRAM_CANNOT_APPROVE_MSG,
            };
            GuardDecision::Deny {
                reason: GuardDenyReason::ProgramNotHuman,
                message,
            }
        }
        Some(PhoneProof::OneTapLink) => match (action, policy) {
            (PrivilegedAction::EndFriends, HumanCheckPolicy::AskAtComputer) => {
                GuardDecision::AskAtComputer {
                    prompt: ASK_AT_COMPUTER_END_PROMPT,
                }
            }
            (PrivilegedAction::EndFriends, HumanCheckPolicy::PairedPhoneOrLocal) => {
                GuardDecision::Deny {
                    reason: GuardDenyReason::OneTapNotPaired,
                    message: ONE_TAP_CANNOT_END_MSG,
                }
            }
            _ => GuardDecision::Deny {
                reason: GuardDenyReason::OneTapNotPaired,
                message: PROGRAM_CANNOT_APPROVE_MSG,
            },
        },
        Some(PhoneProof::PairedPhone) => match (action, policy) {
            (PrivilegedAction::EndFriends, HumanCheckPolicy::AskAtComputer) => {
                GuardDecision::AskAtComputer {
                    prompt: ASK_AT_COMPUTER_END_PROMPT,
                }
            }
            _ => GuardDecision::Allow,
        },
        None => GuardDecision::Deny {
            reason: GuardDenyReason::OneTapNotPaired,
            message: ONE_TAP_CANNOT_END_MSG,
        },
    }
}

/// Evaluates an `/ambient/friends` parameter value (`>= 0.5` turns on, `< 0.5` tries to end).
#[must_use]
pub fn check_friends_param(
    value: f32,
    caller: &CallerContext,
    policy: HumanCheckPolicy,
) -> GuardDecision {
    let action = if value.is_finite() && value >= 0.5 {
        PrivilegedAction::TurnFriendsOn
    } else {
        PrivilegedAction::EndFriends
    };
    check_friends_action(action, caller, policy)
}

/// Whether `caller` may read whole personal messages (including codes) when
/// *Keep personal on phone* is enabled.
#[must_use]
pub const fn may_receive_personal_messages(
    caller: &CallerContext,
    keep_personal_on_phone: bool,
) -> bool {
    if !keep_personal_on_phone {
        return true;
    }
    is_local_human(caller) || is_paired_host_phone(caller)
}

/// Redacts personal message text and verification codes for any caller not allowed to view
/// them under *Keep personal on phone*.
#[must_use]
pub fn redact_personal_if_needed(
    text: &str,
    caller: &CallerContext,
    keep_personal_on_phone: bool,
) -> String {
    if may_receive_personal_messages(caller, keep_personal_on_phone) {
        text.to_owned()
    } else {
        PERSONAL_REDACTED_MSG.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::rights::CompanionAsker;

    #[test]
    fn programs_cannot_end_friends_even_with_written_flag_or_api_token() {
        let pol = HumanCheckPolicy::PairedPhoneOrLocal;
        let actors = [
            Actor::Lab,
            Actor::Osc,
            Actor::Midi,
            Actor::Mcp,
            Actor::Assistant,
            Actor::Companion(CompanionAsker::Voice),
            Actor::Rule,
        ];
        for actor in actors {
            let caller = CallerContext::program(actor, true);
            assert!(matches!(
                check_friends_action(PrivilegedAction::EndFriends, &caller, pol),
                GuardDecision::Deny {
                    reason: GuardDenyReason::ProgramNotHuman,
                    ..
                }
            ));
            assert!(matches!(
                check_friends_action(PrivilegedAction::ApproveAsk, &caller, pol),
                GuardDecision::Deny {
                    reason: GuardDenyReason::ProgramNotHuman,
                    ..
                }
            ));
            assert_eq!(
                check_friends_action(PrivilegedAction::TurnFriendsOn, &caller, pol),
                GuardDecision::Allow
            );
        }

        let api_full = CallerContext::phone(PhoneLinkRole::Full, PhoneProof::ApiToken);
        assert!(matches!(
            check_friends_param(0.0, &api_full, pol),
            GuardDecision::Deny {
                reason: GuardDenyReason::ProgramNotHuman,
                ..
            }
        ));
    }

    #[test]
    fn one_tap_link_can_turn_on_but_not_end_or_approve() {
        let pol = HumanCheckPolicy::PairedPhoneOrLocal;
        let one_tap_full = CallerContext::phone(PhoneLinkRole::Full, PhoneProof::OneTapLink);
        let one_tap_room = CallerContext::phone(PhoneLinkRole::Room, PhoneProof::OneTapLink);

        assert_eq!(
            check_friends_param(1.0, &one_tap_full, pol),
            GuardDecision::Allow
        );
        assert_eq!(
            check_friends_param(1.0, &one_tap_room, pol),
            GuardDecision::Allow
        );
        assert_eq!(
            check_friends_param(0.0, &one_tap_full, pol),
            GuardDecision::Deny {
                reason: GuardDenyReason::OneTapNotPaired,
                message: ONE_TAP_CANNOT_END_MSG,
            }
        );
        assert!(matches!(
            check_friends_action(PrivilegedAction::SayYesForOwner, &one_tap_room, pol),
            GuardDecision::Deny {
                reason: GuardDenyReason::OneTapNotPaired,
                ..
            }
        ));
    }

    #[test]
    fn paired_phone_and_local_person_follow_policy() {
        let local = CallerContext::local_person(Actor::Person);
        let paired_full = CallerContext::phone(PhoneLinkRole::Full, PhoneProof::PairedPhone);
        let guest = CallerContext::phone(PhoneLinkRole::Guest, PhoneProof::PairedPhone);

        assert_eq!(
            check_friends_param(0.0, &local, HumanCheckPolicy::PairedPhoneOrLocal),
            GuardDecision::Allow
        );
        assert_eq!(
            check_friends_param(0.0, &paired_full, HumanCheckPolicy::PairedPhoneOrLocal),
            GuardDecision::Allow
        );
        assert_eq!(
            check_friends_param(0.0, &paired_full, HumanCheckPolicy::AskAtComputer),
            GuardDecision::AskAtComputer {
                prompt: ASK_AT_COMPUTER_END_PROMPT
            }
        );
        assert_eq!(
            check_friends_param(0.0, &guest, HumanCheckPolicy::PairedPhoneOrLocal),
            GuardDecision::Deny {
                reason: GuardDenyReason::ScopedPhoneRole,
                message: SCOPED_LINK_DENY_MSG,
            }
        );
    }

    #[test]
    fn keep_personal_on_phone_redacts_codes_for_non_paired_callers() {
        let msg = "Your login code is 482910";
        let paired = CallerContext::phone(PhoneLinkRole::Full, PhoneProof::PairedPhone);
        let one_tap = CallerContext::phone(PhoneLinkRole::Full, PhoneProof::OneTapLink);
        let api = CallerContext::phone(PhoneLinkRole::Room, PhoneProof::ApiToken);
        let local = CallerContext::local_person(Actor::Person);

        assert_eq!(redact_personal_if_needed(msg, &paired, true), msg);
        assert_eq!(redact_personal_if_needed(msg, &local, true), msg);
        assert_eq!(
            redact_personal_if_needed(msg, &one_tap, true),
            PERSONAL_REDACTED_MSG
        );
        assert_eq!(
            redact_personal_if_needed(msg, &api, true),
            PERSONAL_REDACTED_MSG
        );
        assert_eq!(redact_personal_if_needed(msg, &one_tap, false), msg);
    }

    #[test]
    fn pending_end_ask_expires_after_ttl() {
        let ask = PendingEndAsk::new(10.0, PhoneLinkRole::Full);
        assert!(ask.is_valid_at(25.0));
        assert!(ask.is_valid_at(40.0));
        assert!(!ask.is_valid_at(40.1));
    }
}
