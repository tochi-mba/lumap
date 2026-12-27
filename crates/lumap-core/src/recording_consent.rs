//! Single gate deciding who may start or stop a recording.
//!
//! Only a person at this computer (app UI, palette, shortcut, plugged-in MIDI or game
//! controller), the owner's Full phone link, loopback OSC from this same computer, or the
//! person's own earlier show choice (*Every live show* or a setlist tick) may start or stop a
//! recording. Network OSC, camera movement, hand signs, automation rules, the Assistant, MCP,
//! the AI Companion, the Lab HTTP endpoint, and scoped phone links (Show, Room, Guest, Game)
//! are refused with a plain-English sentence.
//!
//! Outside programs may still place a pending request that a person at this computer approves
//! or declines explicitly; the program can never begin filming by itself.

use crate::command::Actor;
use crate::companion::rights::CompanionAsker;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Second-press confirmation window (seconds) for stopping a recording during a live show.
pub const LIVE_STOP_CONFIRM_SECS: f64 = 2.0;

/// Default lifetime (seconds) for a program's pending request waiting on a person's answer.
pub const PENDING_REQUEST_TTL_SECS: f64 = 30.0;

/// Plain-English notice shown once when a show still contains a legacy movement-to-record tie.
pub const MOVEMENT_RECORD_NOTICE: &str =
    "Movement no longer starts a recording. Use R or the Recording card.";

/// Plain-English prompt shown when a person presses stop once during a live show.
pub const LIVE_STOP_CONFIRM_PROMPT: &str =
    "Press again within 2 seconds to stop recording this live show.";

/// Refusal returned for network OSC recording requests.
pub const REFUSE_NETWORK_OSC: &str =
    "OSC from the network cannot start or stop a recording. Use R, the Recording card, or the Full remote.";

/// Refusal returned for camera movement ties.
pub const REFUSE_CAMERA_MOVEMENT: &str = MOVEMENT_RECORD_NOTICE;

/// Refusal returned for hand-sign triggers.
pub const REFUSE_HAND_SIGN: &str =
    "Hand signs cannot start or stop a recording. Use R or the Recording card.";

/// Refusal returned for automation rules.
pub const REFUSE_RULE: &str =
    "Automations cannot start or stop a recording. Use R or the Recording card.";

/// Refusal returned for non-Full phone links (Show, Room, Guest, Game).
pub const REFUSE_SCOPED_PHONE: &str =
    "Only the owner's Full phone link can start or stop a recording.";

/// Refusal returned for the AI Assistant.
pub const REFUSE_ASSISTANT: &str =
    "The Assistant cannot start or stop a recording on its own. Ask on this laptop to approve it.";

/// Refusal returned for MCP tool calls.
pub const REFUSE_MCP: &str =
    "An outside program cannot start or stop a recording on its own. Approve it at this laptop.";

/// Refusal returned for the AI Companion.
pub const REFUSE_COMPANION: &str =
    "The Companion cannot start or stop a recording on its own. Approve it at this laptop.";

/// Refusal returned for the Lab HTTP automation endpoint.
pub const REFUSE_LAB: &str =
    "The Lab cannot start or stop a recording on its own. Use R or the Recording card.";

/// Phone-remote link role mirrored here so `lumap-core` stays independent of `lumap-control`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhoneLinkRole {
    /// Owner's full phone link (allowed to record).
    Full,
    /// Show operator link (cannot record).
    Show,
    /// Room link (cannot record).
    Room,
    /// Guest link (cannot record, safest default when role is unknown).
    #[default]
    Guest,
    /// Game pad link (cannot record).
    Game,
}

impl PhoneLinkRole {
    /// True only for the owner's Full phone link.
    #[must_use]
    pub const fn may_record(self) -> bool {
        matches!(self, Self::Full)
    }

    /// True when the phone UI should display a record button for this link.
    #[must_use]
    pub const fn shows_record_button(self) -> bool {
        self.may_record()
    }

    /// Converts this phone link role into its corresponding [`RecordingAsker`].
    #[must_use]
    pub const fn into_asker(self) -> RecordingAsker {
        match self {
            Self::Full => RecordingAsker::PhoneFull,
            Self::Show => RecordingAsker::PhoneShow,
            Self::Room => RecordingAsker::PhoneRoom,
            Self::Guest => RecordingAsker::PhoneGuest,
            Self::Game => RecordingAsker::PhoneGame,
        }
    }
}

/// Where an OSC message came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OscOrigin {
    /// Sent from loopback on this same computer.
    ThisComputer,
    /// Arrived from the network (safest default when origin is unknown).
    #[default]
    Network,
}

impl OscOrigin {
    /// Converts this OSC origin into its corresponding [`RecordingAsker`].
    #[must_use]
    pub const fn into_asker(self) -> RecordingAsker {
        match self {
            Self::ThisComputer => RecordingAsker::OscThisComputer,
            Self::Network => RecordingAsker::OscNetwork,
        }
    }
}

/// Extra transport context needed when mapping a command [`Actor`] to a [`RecordingAsker`].
///
/// Defaults fail closed (`PhoneLinkRole::Guest`, `OscOrigin::Network`) so a caller that omits
/// context never accidentally grants recording permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActorContext {
    /// Role of the phone link when `actor` is [`Actor::PhoneRemote`].
    pub phone_role: PhoneLinkRole,
    /// Source of the UDP packet when `actor` is [`Actor::Osc`].
    pub osc_origin: OscOrigin,
}

impl ActorContext {
    /// Context for the owner's Full phone link.
    #[must_use]
    pub const fn full_phone() -> Self {
        Self {
            phone_role: PhoneLinkRole::Full,
            osc_origin: OscOrigin::Network,
        }
    }

    /// Context for a loopback OSC message from this same computer.
    #[must_use]
    pub const fn local_osc() -> Self {
        Self {
            phone_role: PhoneLinkRole::Guest,
            osc_origin: OscOrigin::ThisComputer,
        }
    }
}

/// Every caller that can ask lumap to start, stop, or toggle a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecordingAsker {
    /// A button or control clicked directly in the desktop app.
    PersonUi,
    /// The `Ctrl+K` command palette used by the person at this computer.
    Palette,
    /// A keyboard shortcut such as `R` pressed on this computer.
    Shortcut,
    /// A MIDI controller plugged into this computer.
    MidiController,
    /// A game controller plugged into this computer.
    GameController,
    /// The owner's Full phone link.
    PhoneFull,
    /// The Show operator phone link.
    PhoneShow,
    /// The Room phone link.
    PhoneRoom,
    /// The Guest phone link.
    PhoneGuest,
    /// The Game pad phone link.
    PhoneGame,
    /// An OSC message sent from loopback on this same computer.
    OscThisComputer,
    /// An OSC message arriving over the network.
    OscNetwork,
    /// A camera movement zone or watch tie.
    CameraMovement,
    /// A hand sign seen by the camera.
    HandSign,
    /// An automation rule.
    Rule,
    /// The AI Room Assistant.
    Assistant,
    /// An outside MCP tool call.
    Mcp,
    /// The AI Companion acting on behalf of a specific requester.
    Companion(CompanionAsker),
    /// The local Lab HTTP automation endpoint.
    Lab,
    /// A saved show setting chosen earlier by the person (*Every live show* or setlist tick).
    SavedShowChoice,
}

impl RecordingAsker {
    /// Every distinct recording asker variant, including all [`CompanionAsker`] values.
    pub const ALL: [Self; 25] = [
        Self::PersonUi,
        Self::Palette,
        Self::Shortcut,
        Self::MidiController,
        Self::GameController,
        Self::PhoneFull,
        Self::PhoneShow,
        Self::PhoneRoom,
        Self::PhoneGuest,
        Self::PhoneGame,
        Self::OscThisComputer,
        Self::OscNetwork,
        Self::CameraMovement,
        Self::HandSign,
        Self::Rule,
        Self::Assistant,
        Self::Mcp,
        Self::Companion(CompanionAsker::Owner),
        Self::Companion(CompanionAsker::Phone),
        Self::Companion(CompanionAsker::GuestPhone),
        Self::Companion(CompanionAsker::Voice),
        Self::Companion(CompanionAsker::OutsideAi),
        Self::Companion(CompanionAsker::CoPilot),
        Self::Lab,
        Self::SavedShowChoice,
    ];

    /// Maps a command-bus [`Actor`] and its transport context to a [`RecordingAsker`].
    ///
    /// This match is intentionally exhaustive with no wildcard arm so adding a new [`Actor`]
    /// requires an explicit recording-permission decision at compile time.
    #[must_use]
    pub const fn from_actor(actor: Actor, ctx: ActorContext) -> Self {
        match actor {
            Actor::Person => Self::PersonUi,
            Actor::Palette => Self::Palette,
            Actor::Shortcut => Self::Shortcut,
            Actor::Lab => Self::Lab,
            Actor::PhoneRemote => ctx.phone_role.into_asker(),
            Actor::Osc => ctx.osc_origin.into_asker(),
            Actor::Midi => Self::MidiController,
            Actor::Mcp => Self::Mcp,
            Actor::Assistant => Self::Assistant,
            Actor::Companion(who) => Self::Companion(who),
            Actor::Rule => Self::Rule,
        }
    }

    /// Plain-English name for audit lines and editor notices.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PersonUi => "This computer",
            Self::Palette => "Command palette",
            Self::Shortcut => "Keyboard shortcut",
            Self::MidiController => "MIDI controller",
            Self::GameController => "Game controller",
            Self::PhoneFull => "Full phone link",
            Self::PhoneShow => "Show phone link",
            Self::PhoneRoom => "Room phone link",
            Self::PhoneGuest => "Guest phone link",
            Self::PhoneGame => "Game phone link",
            Self::OscThisComputer => "Local OSC",
            Self::OscNetwork => "Network OSC",
            Self::CameraMovement => "Camera movement",
            Self::HandSign => "Hand sign",
            Self::Rule => "Automation rule",
            Self::Assistant => "Assistant",
            Self::Mcp => "Outside program",
            Self::Companion(_) => "Companion",
            Self::Lab => "Lab",
            Self::SavedShowChoice => "Saved show setting",
        }
    }

    /// True when this asker is allowed to start, stop, or toggle a recording directly.
    #[must_use]
    pub const fn is_allowed(self) -> bool {
        matches!(
            self,
            Self::PersonUi
                | Self::Palette
                | Self::Shortcut
                | Self::MidiController
                | Self::GameController
                | Self::PhoneFull
                | Self::OscThisComputer
                | Self::SavedShowChoice
        )
    }

    /// True when stopping during a live show needs a second press within 2 seconds.
    #[must_use]
    pub const fn needs_live_stop_confirm(self) -> bool {
        matches!(
            self,
            Self::Shortcut | Self::MidiController | Self::GameController
        )
    }

    /// True when this caller may place a prompt on the laptop for a person to approve.
    ///
    /// It still cannot start or stop a recording without an explicit local yes.
    #[must_use]
    pub const fn may_request_human_approval(self) -> bool {
        matches!(
            self,
            Self::Assistant | Self::Mcp | Self::Companion(_) | Self::Lab
        )
    }

    /// True when this caller is strictly a person operating this computer directly.
    #[must_use]
    pub const fn is_local_human(self) -> bool {
        matches!(self, Self::PersonUi | Self::Palette | Self::Shortcut)
    }

    /// Plain-English refusal sentence when this asker is not allowed, or `None` when allowed.
    #[must_use]
    pub const fn refusal_message(self) -> Option<&'static str> {
        match self {
            Self::PersonUi
            | Self::Palette
            | Self::Shortcut
            | Self::MidiController
            | Self::GameController
            | Self::PhoneFull
            | Self::OscThisComputer
            | Self::SavedShowChoice => None,
            Self::PhoneShow | Self::PhoneRoom | Self::PhoneGuest | Self::PhoneGame => {
                Some(REFUSE_SCOPED_PHONE)
            }
            Self::OscNetwork => Some(REFUSE_NETWORK_OSC),
            Self::CameraMovement => Some(REFUSE_CAMERA_MOVEMENT),
            Self::HandSign => Some(REFUSE_HAND_SIGN),
            Self::Rule => Some(REFUSE_RULE),
            Self::Assistant => Some(REFUSE_ASSISTANT),
            Self::Mcp => Some(REFUSE_MCP),
            Self::Companion(_) => Some(REFUSE_COMPANION),
            Self::Lab => Some(REFUSE_LAB),
        }
    }
}

/// Requested recording action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecordingAction {
    /// Start recording.
    Start,
    /// Stop recording.
    Stop,
    /// Start if idle, or stop if currently recording.
    Toggle,
}

impl RecordingAction {
    /// Resolves `self` against the current recording state into a start or stop intent.
    #[must_use]
    pub const fn resolves_to_stop(self, is_recording: bool) -> bool {
        match self {
            Self::Start => false,
            Self::Stop => true,
            Self::Toggle => is_recording,
        }
    }
}

/// Outcome returned by the single recording gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingDecision {
    /// Allowed to proceed right now.
    Allowed,
    /// First press during a live show: keep filming and wait for a second press.
    NeedsSecondPress {
        /// Plain-English reminder to show on the laptop.
        message: &'static str,
    },
    /// Denied; display `message` on the laptop and return it to the caller if possible.
    Refused {
        /// Plain-English reason for refusal.
        message: &'static str,
    },
}

impl RecordingDecision {
    /// True only when the action should execute immediately.
    #[must_use]
    pub const fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed)
    }

    /// Plain-English message for refusals or live second-press prompts.
    #[must_use]
    pub const fn message(self) -> Option<&'static str> {
        match self {
            Self::Allowed => None,
            Self::NeedsSecondPress { message } | Self::Refused { message } => Some(message),
        }
    }
}

/// Checks whether `asker` may perform a recording action, without live-stop state.
#[must_use]
pub const fn check_recording_permission(asker: RecordingAsker) -> RecordingDecision {
    match asker.refusal_message() {
        None => RecordingDecision::Allowed,
        Some(message) => RecordingDecision::Refused { message },
    }
}

/// Tracks the 2-second second-press confirmation when stopping a recording in a live show.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LiveStopGuard {
    armed_at_secs: Option<f64>,
}

impl LiveStopGuard {
    /// Creates an unarmed guard.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            armed_at_secs: None,
        }
    }

    /// Clears any pending stop confirmation.
    pub fn reset(&mut self) {
        self.armed_at_secs = None;
    }

    /// True when a first stop press is currently waiting for confirmation at `now_secs`.
    #[must_use]
    pub fn is_armed(&self, now_secs: f64) -> bool {
        let Some(armed_at) = self.armed_at_secs else {
            return false;
        };
        if !now_secs.is_finite() || !armed_at.is_finite() || now_secs < armed_at {
            return false;
        }
        now_secs - armed_at <= LIVE_STOP_CONFIRM_SECS
    }

    /// Evaluates `action` from `asker` against live-show stop safety.
    ///
    /// - Refuses unauthorized callers before checking confirmation state.
    /// - Starting always proceeds for authorized callers and clears any armed stop.
    /// - Stopping (or toggling while recording) during a live show from a shortcut, MIDI
    ///   controller, or game controller needs two presses within [`LIVE_STOP_CONFIRM_SECS`].
    pub fn check(
        &mut self,
        asker: RecordingAsker,
        action: RecordingAction,
        is_recording: bool,
        in_live_show: bool,
        now_secs: f64,
    ) -> RecordingDecision {
        let permission = check_recording_permission(asker);
        if !permission.is_allowed() {
            return permission;
        }
        let stopping = action.resolves_to_stop(is_recording);
        if !stopping || !is_recording || !in_live_show || !asker.needs_live_stop_confirm() {
            self.reset();
            return RecordingDecision::Allowed;
        }
        if self.is_armed(now_secs) {
            self.reset();
            RecordingDecision::Allowed
        } else {
            self.armed_at_secs = now_secs.is_finite().then_some(now_secs);
            RecordingDecision::NeedsSecondPress {
                message: LIVE_STOP_CONFIRM_PROMPT,
            }
        }
    }
}

/// True if `address` targets any recording control path (`/record/...`).
#[must_use]
pub fn is_recording_address(address: &str) -> bool {
    let trimmed = address.trim();
    trimmed == "/record" || trimmed.starts_with("/record/")
}

/// One-time notice tracker for legacy shows containing movement-to-record ties or automations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LegacyMovementNotice {
    shown: bool,
}

impl LegacyMovementNotice {
    /// Creates a fresh tracker that has not yet shown the notice.
    #[must_use]
    pub const fn new() -> Self {
        Self { shown: false }
    }

    /// Returns [`MOVEMENT_RECORD_NOTICE`] the first time it is called, then `None`.
    pub fn take_once(&mut self) -> Option<&'static str> {
        if self.shown {
            None
        } else {
            self.shown = true;
            Some(MOVEMENT_RECORD_NOTICE)
        }
    }

    /// True if the notice has already been emitted for this show.
    #[must_use]
    pub const fn was_shown(self) -> bool {
        self.shown
    }
}

/// Editor status line announcing a recording started or stopped by an external allowed actor.
///
/// Local UI, shortcut, and palette actions show their own immediate feedback.
#[must_use]
pub const fn external_action_notice(
    asker: RecordingAsker,
    action: RecordingAction,
) -> Option<&'static str> {
    match (asker, action) {
        (RecordingAsker::MidiController, RecordingAction::Start) => {
            Some("Recording started from MIDI controller.")
        }
        (RecordingAsker::MidiController, RecordingAction::Stop) => {
            Some("Recording stopped from MIDI controller.")
        }
        (RecordingAsker::GameController, RecordingAction::Start) => {
            Some("Recording started from game controller.")
        }
        (RecordingAsker::GameController, RecordingAction::Stop) => {
            Some("Recording stopped from game controller.")
        }
        (RecordingAsker::PhoneFull, RecordingAction::Start) => {
            Some("Recording started from Full phone link.")
        }
        (RecordingAsker::PhoneFull, RecordingAction::Stop) => {
            Some("Recording stopped from Full phone link.")
        }
        (RecordingAsker::OscThisComputer, RecordingAction::Start) => {
            Some("Recording started from local OSC.")
        }
        (RecordingAsker::OscThisComputer, RecordingAction::Stop) => {
            Some("Recording stopped from local OSC.")
        }
        _ => None,
    }
}

/// A recording request from a program waiting for an explicit yes from a person on this laptop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingRecordingRequest {
    /// Program that asked to start or stop recording.
    pub requester: RecordingAsker,
    /// Action requested by that program.
    pub action: RecordingAction,
    /// Timestamp (seconds) when the request was placed.
    pub requested_at_secs: f64,
}

impl PendingRecordingRequest {
    /// Creates a pending request if `requester` is allowed to ask a person at this laptop.
    ///
    /// Returns `None` for callers that should not prompt (such as camera movement, hand signs,
    /// rules, network OSC, or scoped phone links) or for callers that are already allowed.
    #[must_use]
    pub fn try_create(
        requester: RecordingAsker,
        action: RecordingAction,
        now_secs: f64,
    ) -> Option<Self> {
        if !requester.may_request_human_approval() || !now_secs.is_finite() {
            return None;
        }
        Some(Self {
            requester,
            action,
            requested_at_secs: now_secs,
        })
    }

    /// True if this request has expired at `now_secs`.
    #[must_use]
    pub fn is_expired(&self, now_secs: f64) -> bool {
        !now_secs.is_finite()
            || now_secs < self.requested_at_secs
            || now_secs - self.requested_at_secs > PENDING_REQUEST_TTL_SECS
    }

    /// Approves this request only when confirmed by a local person and before expiry.
    #[must_use]
    pub fn approve(&self, approver: RecordingAsker, now_secs: f64) -> RecordingDecision {
        if !approver.is_local_human() {
            return RecordingDecision::Refused {
                message: "Only a person at this laptop can approve a recording request.",
            };
        }
        if self.is_expired(now_secs) {
            return RecordingDecision::Refused {
                message: "That recording request expired. Ask again if you still want to record.",
            };
        }
        RecordingDecision::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_askers_pass_gate() {
        let allowed = [
            RecordingAsker::PersonUi,
            RecordingAsker::Palette,
            RecordingAsker::Shortcut,
            RecordingAsker::MidiController,
            RecordingAsker::GameController,
            RecordingAsker::PhoneFull,
            RecordingAsker::OscThisComputer,
            RecordingAsker::SavedShowChoice,
        ];
        for asker in allowed {
            assert!(asker.is_allowed(), "expected allowed: {asker:?}");
            assert!(
                check_recording_permission(asker).is_allowed(),
                "expected Allowed decision for {asker:?}"
            );
            assert!(asker.refusal_message().is_none());
        }
    }

    #[test]
    fn denied_askers_return_plain_refusal() {
        let denied = [
            RecordingAsker::PhoneShow,
            RecordingAsker::PhoneRoom,
            RecordingAsker::PhoneGuest,
            RecordingAsker::PhoneGame,
            RecordingAsker::OscNetwork,
            RecordingAsker::CameraMovement,
            RecordingAsker::HandSign,
            RecordingAsker::Rule,
            RecordingAsker::Assistant,
            RecordingAsker::Mcp,
            RecordingAsker::Companion(CompanionAsker::Owner),
            RecordingAsker::Companion(CompanionAsker::Phone),
            RecordingAsker::Companion(CompanionAsker::GuestPhone),
            RecordingAsker::Companion(CompanionAsker::Voice),
            RecordingAsker::Companion(CompanionAsker::OutsideAi),
            RecordingAsker::Companion(CompanionAsker::CoPilot),
            RecordingAsker::Lab,
        ];
        for asker in denied {
            assert!(!asker.is_allowed(), "expected denied: {asker:?}");
            let decision = check_recording_permission(asker);
            assert!(!decision.is_allowed());
            let msg = decision.message().unwrap_or("");
            assert!(!msg.is_empty(), "empty refusal for {asker:?}");
            assert!(!msg.contains('\u{2014}'), "em dash in refusal for {asker:?}");
        }
    }

    #[test]
    fn all_list_covers_every_variant_partition() {
        let allowed_count = RecordingAsker::ALL
            .iter()
            .filter(|a| a.is_allowed())
            .count();
        let denied_count = RecordingAsker::ALL
            .iter()
            .filter(|a| !a.is_allowed())
            .count();
        assert_eq!(allowed_count, 8);
        assert_eq!(denied_count, 17);
        assert_eq!(allowed_count + denied_count, RecordingAsker::ALL.len());
    }

    #[test]
    fn actor_mapping_fails_closed_by_default() {
        let defaults = ActorContext::default();
        assert_eq!(
            RecordingAsker::from_actor(Actor::PhoneRemote, defaults),
            RecordingAsker::PhoneGuest
        );
        assert!(!check_recording_permission(RecordingAsker::from_actor(
            Actor::PhoneRemote,
            defaults
        ))
        .is_allowed());
        assert_eq!(
            RecordingAsker::from_actor(Actor::Osc, defaults),
            RecordingAsker::OscNetwork
        );
        assert!(!check_recording_permission(RecordingAsker::from_actor(
            Actor::Osc,
            defaults
        ))
        .is_allowed());
        assert!(check_recording_permission(RecordingAsker::from_actor(
            Actor::PhoneRemote,
            ActorContext::full_phone()
        ))
        .is_allowed());
        assert!(check_recording_permission(RecordingAsker::from_actor(
            Actor::Osc,
            ActorContext::local_osc()
        ))
        .is_allowed());
    }

    #[test]
    fn phone_roles_only_show_record_button_for_full() {
        assert!(PhoneLinkRole::Full.shows_record_button());
        for role in [
            PhoneLinkRole::Show,
            PhoneLinkRole::Room,
            PhoneLinkRole::Guest,
            PhoneLinkRole::Game,
        ] {
            assert!(!role.shows_record_button());
            assert!(!role.may_record());
            assert_eq!(
                check_recording_permission(role.into_asker()),
                RecordingDecision::Refused {
                    message: REFUSE_SCOPED_PHONE
                }
            );
        }
    }

    #[test]
    fn live_midi_toggle_requires_second_press_within_two_seconds() {
        let mut guard = LiveStopGuard::new();
        let first = guard.check(
            RecordingAsker::MidiController,
            RecordingAction::Toggle,
            true,
            true,
            10.0,
        );
        assert_eq!(
            first,
            RecordingDecision::NeedsSecondPress {
                message: LIVE_STOP_CONFIRM_PROMPT
            }
        );
        assert!(guard.is_armed(11.5));

        let second = guard.check(
            RecordingAsker::MidiController,
            RecordingAction::Toggle,
            true,
            true,
            11.8,
        );
        assert_eq!(second, RecordingDecision::Allowed);
        assert!(!guard.is_armed(11.9));
    }

    #[test]
    fn live_stop_confirmation_expires_and_skips_off_live_or_ui() {
        let mut guard = LiveStopGuard::new();
        assert!(matches!(
            guard.check(
                RecordingAsker::GameController,
                RecordingAction::Stop,
                true,
                true,
                5.0
            ),
            RecordingDecision::NeedsSecondPress { .. }
        ));
        assert!(!guard.is_armed(7.1));
        assert!(matches!(
            guard.check(
                RecordingAsker::GameController,
                RecordingAction::Stop,
                true,
                true,
                7.1
            ),
            RecordingDecision::NeedsSecondPress { .. }
        ));
        assert_eq!(
            guard.check(
                RecordingAsker::PersonUi,
                RecordingAction::Stop,
                true,
                true,
                7.2
            ),
            RecordingDecision::Allowed
        );
        assert_eq!(
            guard.check(
                RecordingAsker::MidiController,
                RecordingAction::Stop,
                true,
                false,
                8.0
            ),
            RecordingDecision::Allowed
        );
    }

    #[test]
    fn denied_caller_does_not_arm_or_clear_live_stop_guard() {
        let mut guard = LiveStopGuard::new();
        assert!(matches!(
            guard.check(
                RecordingAsker::Shortcut,
                RecordingAction::Stop,
                true,
                true,
                10.0
            ),
            RecordingDecision::NeedsSecondPress { .. }
        ));
        let refused = guard.check(
            RecordingAsker::Rule,
            RecordingAction::Stop,
            true,
            true,
            10.5,
        );
        assert_eq!(
            refused,
            RecordingDecision::Refused {
                message: REFUSE_RULE
            }
        );
        assert!(guard.is_armed(10.6));
        assert_eq!(
            guard.check(
                RecordingAsker::Shortcut,
                RecordingAction::Stop,
                true,
                true,
                11.0
            ),
            RecordingDecision::Allowed
        );
    }

    #[test]
    fn movement_notice_fires_once_and_matches_exact_copy() {
        let mut notice = LegacyMovementNotice::new();
        assert!(!notice.was_shown());
        assert_eq!(
            notice.take_once(),
            Some("Movement no longer starts a recording. Use R or the Recording card.")
        );
        assert!(notice.was_shown());
        assert_eq!(notice.take_once(), None);
    }

    #[test]
    fn recording_address_matching() {
        for addr in [
            "/record",
            "/record/start",
            "/record/stop",
            "/record/toggle",
            "/record/active",
            " /record/toggle ",
        ] {
            assert!(is_recording_address(addr), "expected match: {addr}");
        }
        for addr in ["/recording", "/show/record", "/cue/go", "/recorder/start"] {
            assert!(!is_recording_address(addr), "unexpected match: {addr}");
        }
    }

    #[test]
    fn pending_program_request_requires_local_human_and_respects_ttl() {
        assert!(
            PendingRecordingRequest::try_create(
                RecordingAsker::CameraMovement,
                RecordingAction::Start,
                1.0
            )
            .is_none()
        );
        assert!(
            PendingRecordingRequest::try_create(
                RecordingAsker::HandSign,
                RecordingAction::Start,
                1.0
            )
            .is_none()
        );
        let req =
            PendingRecordingRequest::try_create(RecordingAsker::Mcp, RecordingAction::Start, 10.0);
        assert!(req.is_some());
        if let Some(req) = req {
            assert!(!req.approve(RecordingAsker::Mcp, 11.0).is_allowed());
            assert!(!req.approve(RecordingAsker::PhoneFull, 11.0).is_allowed());
            assert!(req.approve(RecordingAsker::PersonUi, 12.0).is_allowed());
            assert!(!req.approve(RecordingAsker::PersonUi, 41.0).is_allowed());
            assert!(!req.approve(RecordingAsker::Shortcut, 9.0).is_allowed());
        }
    }

    #[test]
    fn external_notices_announce_controllers_and_full_phone_only() {
        assert_eq!(
            external_action_notice(RecordingAsker::MidiController, RecordingAction::Start),
            Some("Recording started from MIDI controller.")
        );
        assert_eq!(
            external_action_notice(RecordingAsker::PhoneFull, RecordingAction::Start),
            Some("Recording started from Full phone link.")
        );
        assert_eq!(
            external_action_notice(RecordingAsker::PersonUi, RecordingAction::Start),
            None
        );
        assert_eq!(
            external_action_notice(RecordingAsker::Shortcut, RecordingAction::Start),
            None
        );
    }
}
