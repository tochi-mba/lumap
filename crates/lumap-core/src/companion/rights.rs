//! One table of rights for the AI Companion and outside assistants across every road in.
//!
//! Every [`Command`] belongs to exactly one [`CompanionRight`] group (enforced by an exhaustive
//! `match` with no wildcard arm so adding a command fails compilation until classified):
//! - [`CompanionRight::DoesIt`]: ambient pieces, brightness, itself (move, mood, look, quiet,
//!   card, page), timers, a sound level that goes down or stays where it is.
//! - [`CompanionRight::AsksFirst`]: says it and waits for a yes (typed, spoken, or tapped) --
//!   deleting, running or stopping cues and games, storing a cue, adding, renaming or restyling
//!   a surface, opening a projector window, any sound level louder than it is now, a light on a
//!   person, anything that costs over a cent. Every command here really runs after the yes; one
//!   of lumap's own controls (`AuthScope::LocalUi`) only after a yes given at the computer.
//! - [`CompanionRight::Never`]: the scan and camera settings, sharing or network settings, files
//!   (saving the show too), keys, its own rights, going live or leaving show mode, the owner's
//!   undo history, the editor's selection, and what only lumap's own window can do.

use super::understand::LocalIntent;
use super::CompanionCommand;
use crate::command::Command;
use crate::params::ParamValue;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many seconds a guest's phone must wait between companion room changes (kept for legacy callers).
pub const GUEST_CHANGE_COOLDOWN_SECS: f64 = 20.0;

/// Sliding window for guest companion questions (seconds).
pub const GUEST_QUESTION_WINDOW_SECS: f64 = 60.0;
/// Maximum questions one guest phone may ask the companion per minute.
pub const GUEST_QUESTIONS_PER_PHONE_PER_MIN: usize = 6;
/// Maximum questions all phones sharing one guest link/invite may ask per minute.
pub const GUEST_QUESTIONS_PER_LINK_PER_MIN: usize = 20;

/// An action whose estimated cost is above this many US cents asks first ("over a cent").
pub const COST_ASK_ABOVE_CENTS: u32 = 1;

/// The three permission groups used by every entry road into lumap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompanionRight {
    /// Runs right away without asking (ambient pieces, brightness, itself, timers, sound down).
    DoesIt,
    /// Explains what it is about to do and waits for a yes (typed, spoken, or tapped).
    AsksFirst,
    /// Refused everywhere (scan/camera settings, sharing/network, files, keys, its own rights).
    Never,
}

impl CompanionRight {
    /// All three right groups in display order.
    pub const ALL: [Self; 3] = [Self::DoesIt, Self::AsksFirst, Self::Never];

    /// Plain-English name for this right group.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DoesIt => "Does it",
            Self::AsksFirst => "Says it, waits for a yes",
            Self::Never => "Never",
        }
    }

    /// True when the companion may execute the command immediately without confirmation.
    #[must_use]
    pub const fn may_auto_run(self) -> bool {
        matches!(self, Self::DoesIt)
    }

    /// True when the companion must state the change and wait for confirmation.
    #[must_use]
    pub const fn needs_yes(self) -> bool {
        matches!(self, Self::AsksFirst)
    }

    /// True when the command is unconditionally forbidden to the companion and outside assistants.
    #[must_use]
    pub const fn is_forbidden(self) -> bool {
        matches!(self, Self::Never)
    }

    /// True when a guest phone is permitted to ask for this right group.
    ///
    /// A guest may ask read-only questions and read written answers, never execute a command that
    /// changes the room or makes sound.
    #[must_use]
    pub const fn guest_allowed(self) -> bool {
        false
    }
}

/// Who asked the companion to make a change, recorded on `Actor::Companion` and undo steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompanionAsker {
    /// Asked by the room owner inside lumap.
    #[default]
    Owner,
    /// Asked from an owner or room phone remote.
    Phone,
    /// Asked from a guest's phone (first group only, at most one change every 20 s).
    GuestPhone,
    /// Spoken aloud in the room.
    Voice,
    /// Requested by an outside AI / MCP client.
    OutsideAi,
    /// Requested by the in-app Co-Pilot.
    CoPilot,
}

impl CompanionAsker {
    /// Short label for logs and badges.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Phone => "Phone",
            Self::GuestPhone => "Guest phone",
            Self::Voice => "Voice",
            Self::OutsideAi => "Outside AI",
            Self::CoPilot => "Co-Pilot",
        }
    }

    /// Plain-English attribution shown in the *Undo what it did tonight* list.
    #[must_use]
    pub const fn asked_in_words(self) -> &'static str {
        match self {
            Self::Owner => "asked in lumap",
            Self::Phone => "asked from a phone",
            Self::GuestPhone => "asked from a guest's phone",
            Self::Voice => "asked by voice",
            Self::OutsideAi => "asked by an outside AI",
            Self::CoPilot => "asked by the Co-Pilot",
        }
    }

    /// Machine-readable identifier for event feeds and logs.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Phone => "phone",
            Self::GuestPhone => "guest_phone",
            Self::Voice => "voice",
            Self::OutsideAi => "outside_ai",
            Self::CoPilot => "co_pilot",
        }
    }

    /// True when this request came from a guest's phone.
    #[must_use]
    pub const fn is_guest(self) -> bool {
        matches!(self, Self::GuestPhone)
    }
}

/// Contextual room signals that can escalate a `DoesIt` action to `AsksFirst`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RightContext {
    /// The value the command's own sound address holds now (`/music/volume` is judged against
    /// the music's volume, `/ambient/sound_level` against the ambient sound), when known. Unknown
    /// means any rise asks first.
    pub level_now: Option<f64>,
    /// True when the light or cue explicitly aims onto a person in the room.
    pub target_is_person: bool,
    /// Estimated external API / action cost in US cents (`> 1` escalates to `AsksFirst`).
    pub estimated_cost_cents: u32,
}

/// Exhaustive single-table classification of every [`Command`] into one [`CompanionRight`].
///
/// Uses default [`RightContext`] (`level_now: None`, `target_is_person: false`,
/// `estimated_cost_cents: 0`).
#[must_use]
pub fn command_right(cmd: &Command) -> CompanionRight {
    command_right_with(cmd, &RightContext::default())
}

/// Classifies `cmd` into one [`CompanionRight`] using live room context (current sound level,
/// whether a light points at a person, and estimated cost over 1 cent).
///
/// Note: every `Command` variant is listed explicitly with NO wildcard arm so adding a new
/// command fails compilation until assigned to one group.
#[must_use]
pub fn command_right_with(cmd: &Command, ctx: &RightContext) -> CompanionRight {
    let base = match cmd {
        // Does it: ambient pieces, brightness, itself (move, mood, look, quiet, card, page).
        Command::AmbientAddPiece { .. }
        | Command::AmbientRemovePiece { .. }
        | Command::AmbientReplacePiece { .. }
        | Command::AmbientMovePiece { .. }
        | Command::AmbientSetPiece { .. }
        | Command::SetAmbientEnabled { .. }
        | Command::ShowAmbient { .. }
        | Command::ToggleAmbient
        | Command::ApplyAtmosphere { .. }
        | Command::CompanionMove { .. }
        | Command::CompanionMood { .. }
        | Command::CompanionLookAt { .. }
        | Command::CompanionQuiet { .. }
        | Command::CompanionCard { .. } => CompanionRight::DoesIt,

        // Parameter sets depend on address and direction (e.g. sound down vs much louder).
        Command::SetParam { address, value } => set_param_right(address, value, ctx),

        // Says it, waits for a yes: saving, deleting, starting/stopping a show, surfaces, etc.
        Command::GoCue { .. }
        | Command::StopShow
        | Command::StoreCue { .. }
        | Command::ToggleBlackout
        | Command::Identify
        | Command::SetWallHeld { .. }
        | Command::PushToWall
        | Command::PlayRoomBreaker
        | Command::StopRoomBreaker
        | Command::PlayRoomGame { .. }
        | Command::ToggleGameMode { .. }
        | Command::SetCompanionEnabled { .. }
        | Command::DispatchNotification { .. }
        | Command::AddSurface { .. }
        | Command::MapRoom { .. }
        | Command::RenameSurface { .. }
        | Command::SetSurfaceNicknames { .. }
        | Command::ApplyLook { .. }
        | Command::SetOverlay { .. }
        | Command::OpenWindow { .. }
        | Command::CloseWindow { .. } => CompanionRight::AsksFirst,

        // Never: scan and camera settings, hardware/display configuration.
        Command::RescanDisplays
        | Command::ScanAll
        | Command::AlignCheck
        // Starting and leaving show mode, and the owner's own undo history: show mode is the
        // owner's alone, and undo or redo would take back the owner's own work (what the
        // companion did itself is taken back with *Undo what it did tonight* instead).
        | Command::GoLive
        | Command::LeaveLive
        | Command::Undo
        | Command::Redo
        // Saving writes the show's file (files are never the companion's). Showing or hiding
        // the projector windows and a room effect are done by lumap's own window, not by the
        // command (`deferred-to-shell`), so a yes would run nothing.
        | Command::Save
        | Command::ToggleProjectors
        | Command::ApplyRoomEffect { .. }
        // The editor's selection is the owner's: moving it would put the owner's next edit on a
        // surface they did not pick, and nothing the companion does needs it.
        | Command::SelectSurface { .. } => CompanionRight::Never,
    };

    if base == CompanionRight::Never {
        return CompanionRight::Never;
    }
    if spend_right(ctx.estimated_cost_cents) == CompanionRight::AsksFirst || ctx.target_is_person {
        return CompanionRight::AsksFirst;
    }
    base
}

/// The group of spending `estimated_cost_cents` US cents (rounded up) on the companion's behalf,
/// such as a Claude run: over [`COST_ASK_ABOVE_CENTS`] asks first, anything less it just does.
#[must_use]
pub const fn spend_right(estimated_cost_cents: u32) -> CompanionRight {
    if estimated_cost_cents > COST_ASK_ABOVE_CENTS {
        CompanionRight::AsksFirst
    } else {
        CompanionRight::DoesIt
    }
}

/// Rounds a cost in US dollars up to whole cents, the unit [`RightContext::estimated_cost_cents`]
/// and [`spend_right`] use, so 1.2 cents counts as 2 ("over a cent") and exactly 1 stays 1.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn cents_rounded_up(usd: f64) -> u32 {
    if !usd.is_finite() || usd <= 0.0 {
        return 0;
    }
    // Non-negative and clamped below u32::MAX, so the cast is exact.
    (usd * 100.0 - 1e-9).ceil().clamp(0.0, f64::from(u32::MAX)) as u32
}

fn address_matches_prefix(address: &str, prefix: &str) -> bool {
    let trimmed = address.trim().to_ascii_lowercase();
    let p = prefix.trim_end_matches('/');
    trimmed == p || trimmed.starts_with(&format!("{p}/"))
}

fn set_param_right(address: &str, value: &ParamValue, ctx: &RightContext) -> CompanionRight {
    let addr = address.trim().to_ascii_lowercase();

    // Never: scan/camera settings, sharing/network settings, files, keys, its own rights.
    for forbidden in [
        "/cam",
        "/camera",
        "/scan",
        "/record",
        "/network",
        "/remote",
        "/share",
        "/sharing",
        "/web",
        "/tls",
        "/auth",
        "/key",
        "/keys",
        "/file",
        "/files",
        "/rights",
        "/companion/rights",
        "/companion/vision",
        "/companion/allow_camera_view",
        "/companion/allow_ambient_edits",
        "/companion/allow_ai_vision_override",
        "/companion/allowed_surfaces",
        "/companion/blocked_surfaces",
    ] {
        if address_matches_prefix(&addr, forbidden) {
            return CompanionRight::Never;
        }
    }
    if addr.starts_with("/companion/allow_") || addr.contains("/rights") || addr.contains("/secret")
    {
        return CompanionRight::Never;
    }

    // Light on a person asks first.
    if addr.contains("/person") || addr.contains("on_person") {
        return CompanionRight::AsksFirst;
    }

    // Sound level down or unchanged -> DoesIt. Any rise above the address's own value now (or a
    // value we cannot compare) -> AsksFirst: small steps repeat, so a "small rise runs" rule
    // would let the companion turn a room up step by step without anyone saying yes.
    if matches!(
        addr.as_str(),
        "/ambient/sound" | "/ambient/sound_level" | "/audio/volume" | "/show/volume"
    ) || addr.ends_with("/sound_level")
        || addr.ends_with("/volume")
    {
        if value.as_bool() == Some(false) || value.as_f64() == Some(0.0) {
            return CompanionRight::DoesIt;
        }
        if let (Some(now), Some(next)) = (ctx.level_now, value.as_f64()) {
            if now.is_finite() && next.is_finite() && next <= now {
                return CompanionRight::DoesIt;
            }
        }
        return CompanionRight::AsksFirst;
    }

    // Does it: companion itself (move, mood, look, quiet, card, page), ambient pieces &
    // brightness, room lamp brightness/colour, timers/pins.
    for auto_prefix in [
        "/companion/x",
        "/companion/y",
        "/companion/surface",
        "/companion/mood",
        "/companion/say",
        "/companion/card",
        "/companion/quiet",
        "/companion/look",
        "/companion/page",
        "/ambient/level",
        "/ambient/on",
        "/ambient/toggle",
        "/ambient/style_pack",
        "/ambient/piece",
        "/ambient/night",
        "/ambient/quiet",
        "/lightbar",
        "/timer",
        "/pins",
    ] {
        if address_matches_prefix(&addr, auto_prefix) {
            return CompanionRight::DoesIt;
        }
    }

    CompanionRight::AsksFirst
}

/// Classifies a [`CompanionCommand`] (from HTTP/API routes) into one [`CompanionRight`].
#[must_use]
pub const fn companion_command_right(cmd: &CompanionCommand) -> CompanionRight {
    match cmd {
        // Itself: where it goes, what it says and shows, its face, and a place it keeps clear of.
        CompanionCommand::Move { .. }
        | CompanionCommand::Say { .. }
        | CompanionCommand::Card { .. }
        | CompanionCommand::SetMood(_)
        | CompanionCommand::AddDeadZone { .. } => CompanionRight::DoesIt,

        // Turning it off or on, changing what it looks like, and deleting keep-out places.
        CompanionCommand::SetEnabled(_)
        | CompanionCommand::SetAvatar(_)
        | CompanionCommand::SetAvatarRig(_)
        | CompanionCommand::RemoveDeadZone(_)
        | CompanionCommand::ClearDeadZones => CompanionRight::AsksFirst,

        CompanionCommand::SetVision(_) | CompanionCommand::SetSurfacePolicy { .. } => {
            CompanionRight::Never
        }
    }
}

/// Classifies an offline [`LocalIntent`] into one [`CompanionRight`].
#[must_use]
pub const fn local_intent_right(intent: &LocalIntent) -> CompanionRight {
    match intent {
        LocalIntent::Ambient { .. }
        | LocalIntent::SwapPieces { .. }
        | LocalIntent::AddMemoryPin { .. }
        | LocalIntent::RemoveMemoryPin { .. }
        | LocalIntent::StartTimer { .. }
        | LocalIntent::Brightness(_)
        | LocalIntent::Quiet { .. }
        | LocalIntent::WakeUp
        | LocalIntent::Focus { .. }
        | LocalIntent::Evening { .. }
        | LocalIntent::CompanionMove(_)
        | LocalIntent::PinHere { .. }
        | LocalIntent::AvoidPin { .. }
        | LocalIntent::LookAtMe { .. }
        | LocalIntent::SayLiteral { .. }
        | LocalIntent::WhatTimeIsIt
        | LocalIntent::WhatCanYouDo
        | LocalIntent::Stop => CompanionRight::DoesIt,

        // Undo takes back history, which can hold the owner's own work too.
        LocalIntent::Undo { .. } => CompanionRight::AsksFirst,
    }
}

/// True when `intent` is a read-only question a guest may ask and receive a written answer for
/// (never changes the room, never ends quiet/focus, and never makes sound).
#[must_use]
pub const fn local_intent_guest_answer_only(intent: &LocalIntent) -> bool {
    matches!(
        intent,
        LocalIntent::WhatTimeIsIt | LocalIntent::WhatCanYouDo
    )
}

/// True when `intent` changes nothing in the room (a question, or "stop").
#[must_use]
pub const fn local_intent_changes_room(intent: &LocalIntent) -> bool {
    !matches!(
        intent,
        LocalIntent::WhatTimeIsIt | LocalIntent::WhatCanYouDo | LocalIntent::Stop
    )
}

/// Sliding-window limiter for guest companion questions: 6/min per phone and 20/min per link.
///
/// The link bucket (`link_key`) is shared across re-joins of the same guest link/invitation so
/// joining again with a fresh phone id cannot reset the link limit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuestQuestionLimiter {
    by_phone: BTreeMap<String, Vec<f64>>,
    by_link: BTreeMap<String, Vec<f64>>,
}

impl GuestQuestionLimiter {
    fn prune(list: &mut Vec<f64>, now_secs: f64) {
        list.retain(|&t| t <= now_secs && now_secs - t < GUEST_QUESTION_WINDOW_SECS);
    }

    /// Checks and records one question for `phone_id` under `link_key` at `now_secs`.
    /// Returns `Err(reason)` in plain words when either limit is reached.
    pub fn check_and_record(
        &mut self,
        phone_id: &str,
        link_key: &str,
        now_secs: f64,
    ) -> Result<(), String> {
        self.by_phone.retain(|_, v| {
            Self::prune(v, now_secs);
            !v.is_empty()
        });
        self.by_link.retain(|_, v| {
            Self::prune(v, now_secs);
            !v.is_empty()
        });
        let phone_count = self.by_phone.get(phone_id).map_or(0, Vec::len);
        if phone_count >= GUEST_QUESTIONS_PER_PHONE_PER_MIN {
            return Err("Too many questions from this phone. Try again in a minute.".into());
        }
        let link_count = self.by_link.get(link_key).map_or(0, Vec::len);
        if link_count >= GUEST_QUESTIONS_PER_LINK_PER_MIN {
            return Err("Too many guest questions right now. Try again in a minute.".into());
        }
        self.by_phone
            .entry(phone_id.to_string())
            .or_default()
            .push(now_secs);
        self.by_link
            .entry(link_key.to_string())
            .or_default()
            .push(now_secs);
        Ok(())
    }
}

/// Plain-English reply when a spoken yes arrives for an ask raised by a guest's phone, an outside
/// AI, a phone, or the Co-Pilot: a tap is required instead.
pub const SPOKEN_YES_NEEDS_TAP: &str =
    "I heard yes. This one needs a tap: open lumap or your phone and press Allow.";

/// Whether `answerer` may say yes to an ask raised by `raiser`.
///
/// The owner in lumap and an owner or room phone may answer any waiting ask. A spoken yes
/// (`CompanionAsker::Voice`) may answer only an ask raised by voice or in lumap (`Owner` or
/// `Voice`), never one raised by a guest's phone, an outside AI, another phone, or the Co-Pilot.
/// A guest's phone, an outside AI, and the Co-Pilot may not approve anything.
#[must_use]
pub const fn may_say_yes(answerer: CompanionAsker, raiser: CompanionAsker) -> bool {
    match answerer {
        CompanionAsker::Owner | CompanionAsker::Phone => true,
        CompanionAsker::Voice => matches!(raiser, CompanionAsker::Owner | CompanionAsker::Voice),
        CompanionAsker::GuestPhone | CompanionAsker::OutsideAi | CompanionAsker::CoPilot => false,
    }
}

/// Checks whether a natural-language phone message from a guest asks for restricted controls
/// (`AsksFirst` / `Never`) at the web boundary before room resolution.
#[must_use]
pub fn guest_phrase_permitted(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    let blocked_words = [
        "save",
        "delete",
        "erase",
        "scan",
        "camera",
        "network",
        "password",
        "token",
        "api key",
        "key",
        "file",
        "rights",
        "permission",
        "blackout",
        "go live",
        "start show",
        "stop show",
        "store cue",
        "undo",
        "redo",
        "sharing",
        "share ",
        "move surface",
        "delete surface",
    ];
    !blocked_words.iter().any(|w| lower.contains(w))
}

/// Per-guest-phone 20-second rate limiter ("at most one change in 20 s each").
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuestCooldown {
    last_change_by_guest: BTreeMap<String, f64>,
}

impl GuestCooldown {
    /// Returns `Ok(())` if `guest_id` may make a change at `now_secs`, or `Err(wait_secs)` if
    /// fewer than [`GUEST_CHANGE_COOLDOWN_SECS`] have passed since that guest's last change.
    pub fn check(&self, guest_id: &str, now_secs: f64) -> Result<(), f64> {
        let Some(&prev) = self.last_change_by_guest.get(guest_id) else {
            return Ok(());
        };
        let elapsed = now_secs - prev;
        if elapsed >= GUEST_CHANGE_COOLDOWN_SECS {
            Ok(())
        } else {
            Err((GUEST_CHANGE_COOLDOWN_SECS - elapsed).max(0.0))
        }
    }

    /// Records a completed change for `guest_id` at `now_secs`. Guests whose 20 seconds are
    /// over are forgotten first, so the list only ever holds the guests still waiting.
    pub fn record(&mut self, guest_id: &str, now_secs: f64) {
        self.last_change_by_guest
            .retain(|_, prev| now_secs - *prev < GUEST_CHANGE_COOLDOWN_SECS);
        self.last_change_by_guest
            .insert(guest_id.to_string(), now_secs);
    }

    /// How many guests are still inside their 20 seconds (or were, at the last change).
    #[must_use]
    pub fn waiting_guests(&self) -> usize {
        self.last_change_by_guest.len()
    }

    /// Atomically checks the 20 s cooldown for `guest_id` and records `now_secs` if allowed.
    pub fn check_and_record(&mut self, guest_id: &str, now_secs: f64) -> Result<(), f64> {
        self.check(guest_id, now_secs)?;
        self.record(guest_id, now_secs);
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::command::command_examples;

    #[test]
    fn every_command_is_in_exactly_one_right_group() {
        let examples = command_examples();
        assert!(!examples.is_empty());
        for cmd in &examples {
            let right = command_right(cmd);
            let flags = [
                right.may_auto_run(),
                right.needs_yes(),
                right.is_forbidden(),
            ];
            assert_eq!(
                flags.into_iter().filter(|b| *b).count(),
                1,
                "command {cmd:?} must belong to exactly one group"
            );
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn rights_table_groups_match_spec() {
        // Does it: ambient pieces, brightness, itself (move, mood, look, quiet, card), timers, sound down.
        assert_eq!(
            command_right(&Command::CompanionMove {
                x: Some(0.5),
                y: Some(0.5),
                surface: None,
                size: None,
                instant: false,
            }),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right(&Command::CompanionMood {
                mood: crate::companion::CompanionMood::Happy,
            }),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right(&Command::CompanionLookAt { target: None }),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right(&Command::CompanionQuiet {
                minutes: Some(60),
                quiet: None,
            }),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right(&Command::CompanionCard {
                title: "Hi".into(),
                body: String::new(),
                bullets: Vec::new(),
                progress: None,
                clear: false,
            }),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right(&Command::SetParam {
                address: "/ambient/level".into(),
                value: ParamValue::Number(0.4),
            }),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right(&Command::SetParam {
                address: "/companion/page".into(),
                value: ParamValue::Number(2.0),
            }),
            CompanionRight::DoesIt
        );

        // Sound level down or unchanged runs; any rise, however small, asks first.
        let sound_cmd = |v: f64| Command::SetParam {
            address: "/ambient/sound_level".into(),
            value: ParamValue::Number(v),
        };
        let ctx_mid = RightContext {
            level_now: Some(0.5),
            ..RightContext::default()
        };
        for (to, right) in [
            (0.25, CompanionRight::DoesIt),
            (0.5, CompanionRight::DoesIt),
            (0.0, CompanionRight::DoesIt),
            (0.55, CompanionRight::AsksFirst),
            (0.65, CompanionRight::AsksFirst),
            (0.95, CompanionRight::AsksFirst),
            (f64::NAN, CompanionRight::AsksFirst),
        ] {
            assert_eq!(command_right_with(&sound_cmd(to), &ctx_mid), right, "{to}");
        }
        // A level we cannot read only allows going silent.
        assert_eq!(
            command_right_with(&sound_cmd(0.1), &RightContext::default()),
            CompanionRight::AsksFirst
        );
        assert_eq!(
            command_right_with(
                &sound_cmd(0.1),
                &RightContext {
                    level_now: Some(f64::NAN),
                    ..RightContext::default()
                }
            ),
            CompanionRight::AsksFirst
        );

        // Says it, waits for a yes: cues, stopping a show, surfaces, light on person, >1 cent.
        for cmd in [
            Command::GoCue { id: None },
            Command::StopShow,
            Command::StoreCue {
                name: "x".into(),
                fade_seconds: 1.0,
            },
            Command::RenameSurface {
                old: "a".into(),
                new: "b".into(),
            },
            Command::SetParam {
                address: "/surface/logo/opacity".into(),
                value: ParamValue::Number(0.5),
            },
        ] {
            assert_eq!(command_right(&cmd), CompanionRight::AsksFirst, "{cmd:?}");
        }
        assert_eq!(
            command_right_with(
                &Command::SetParam {
                    address: "/lightbar/rgb".into(),
                    value: ParamValue::Text("#ffffff".into()),
                },
                &RightContext {
                    target_is_person: true,
                    ..RightContext::default()
                }
            ),
            CompanionRight::AsksFirst
        );
        assert_eq!(
            command_right_with(
                &Command::CompanionMood {
                    mood: crate::companion::CompanionMood::Happy,
                },
                &RightContext {
                    estimated_cost_cents: 5,
                    ..RightContext::default()
                }
            ),
            CompanionRight::AsksFirst
        );

        // Never: scan/camera, sharing/network, files (saving too), keys, its own rights, show
        // mode, the owner's undo history, and what only lumap's own window does.
        for cmd in [
            Command::ScanAll,
            Command::AlignCheck,
            Command::RescanDisplays,
            Command::GoLive,
            Command::LeaveLive,
            Command::Undo,
            Command::Redo,
            Command::Save,
            Command::ToggleProjectors,
            Command::ApplyRoomEffect {
                effect: crate::project::RoomEffect::Trace,
            },
            Command::SelectSurface { id: "logo".into() },
            Command::SetParam {
                address: "/cam/exposure".into(),
                value: ParamValue::Number(0.5),
            },
            Command::SetParam {
                address: "/network/port".into(),
                value: ParamValue::Number(8080.0),
            },
            Command::SetParam {
                address: "/keys/anthropic".into(),
                value: ParamValue::Text("x".into()),
            },
            Command::SetParam {
                address: "/files/root".into(),
                value: ParamValue::Text("/".into()),
            },
            Command::SetParam {
                address: "/companion/rights".into(),
                value: ParamValue::Text("all".into()),
            },
            Command::SetParam {
                address: "/companion/allow_camera_view".into(),
                value: ParamValue::Bool(true),
            },
        ] {
            assert_eq!(command_right(&cmd), CompanionRight::Never, "{cmd:?}");
        }
    }

    #[test]
    fn spending_over_a_cent_asks_first_and_cents_round_up() {
        assert_eq!(spend_right(0), CompanionRight::DoesIt);
        assert_eq!(spend_right(1), CompanionRight::DoesIt);
        assert_eq!(spend_right(2), CompanionRight::AsksFirst);
        assert_eq!(cents_rounded_up(0.0), 0);
        assert_eq!(cents_rounded_up(-1.0), 0);
        assert_eq!(cents_rounded_up(f64::NAN), 0);
        assert_eq!(cents_rounded_up(0.0013), 1);
        assert_eq!(
            cents_rounded_up(0.01),
            1,
            "exactly a cent is not over a cent"
        );
        assert_eq!(cents_rounded_up(0.012), 2);
        assert_eq!(cents_rounded_up(1e30), u32::MAX);
        let ctx = |cents| RightContext {
            estimated_cost_cents: cents,
            ..RightContext::default()
        };
        let mood = Command::CompanionMood {
            mood: crate::companion::CompanionMood::Happy,
        };
        assert_eq!(command_right_with(&mood, &ctx(1)), CompanionRight::DoesIt);
        assert_eq!(
            command_right_with(&mood, &ctx(2)),
            CompanionRight::AsksFirst
        );
        assert_eq!(
            command_right_with(&Command::ScanAll, &ctx(9)),
            CompanionRight::Never
        );
    }

    #[test]
    fn offline_phrases_and_the_http_api_use_the_same_groups() {
        use crate::companion::understand::{BrightnessChange, CompanionMoveTarget};
        use crate::companion::DeadZoneReason;
        for intent in [
            LocalIntent::Brightness(BrightnessChange::Dimmer),
            LocalIntent::Quiet { minutes: Some(5) },
            LocalIntent::CompanionMove(CompanionMoveTarget::Home),
            LocalIntent::PinHere {
                pinned: true,
                surface: None,
            },
            LocalIntent::AvoidPin {
                pin_phrase: "light switch".into(),
            },
            LocalIntent::LookAtMe { target: None },
            LocalIntent::WhatTimeIsIt,
        ] {
            assert_eq!(
                local_intent_right(&intent),
                CompanionRight::DoesIt,
                "{intent:?}"
            );
        }
        assert_eq!(
            local_intent_right(&LocalIntent::Undo { all: true }),
            CompanionRight::AsksFirst
        );
        assert!(local_intent_changes_room(&LocalIntent::WakeUp));
        assert!(!local_intent_changes_room(&LocalIntent::WhatTimeIsIt));
        assert!(!local_intent_changes_room(&LocalIntent::WhatCanYouDo));
        assert!(!local_intent_changes_room(&LocalIntent::Stop));

        assert_eq!(
            companion_command_right(&CompanionCommand::SetMood(
                crate::companion::CompanionMood::Happy
            )),
            CompanionRight::DoesIt
        );
        assert_eq!(
            companion_command_right(&CompanionCommand::AddDeadZone {
                label: "Window".into(),
                rect: [0.1, 0.1, 0.2, 0.2],
                reason: DeadZoneReason::Window,
            }),
            CompanionRight::DoesIt
        );
        for cmd in [
            CompanionCommand::SetEnabled(false),
            CompanionCommand::SetAvatar(String::new()),
            CompanionCommand::RemoveDeadZone("dz".into()),
            CompanionCommand::ClearDeadZones,
        ] {
            assert_eq!(
                companion_command_right(&cmd),
                CompanionRight::AsksFirst,
                "{cmd:?}"
            );
        }
        assert_eq!(
            companion_command_right(&CompanionCommand::SetSurfacePolicy {
                allow: None,
                block: None,
                clear: true,
            }),
            CompanionRight::Never
        );
    }

    #[test]
    fn only_people_in_charge_of_the_room_may_say_yes() {
        for raiser in [
            CompanionAsker::Owner,
            CompanionAsker::Phone,
            CompanionAsker::Voice,
            CompanionAsker::GuestPhone,
            CompanionAsker::OutsideAi,
            CompanionAsker::CoPilot,
        ] {
            assert!(may_say_yes(CompanionAsker::Owner, raiser));
            assert!(may_say_yes(CompanionAsker::Phone, raiser));
            assert!(!may_say_yes(CompanionAsker::GuestPhone, raiser));
            assert!(!may_say_yes(CompanionAsker::OutsideAi, raiser));
            assert!(!may_say_yes(CompanionAsker::CoPilot, raiser));
        }
        assert!(may_say_yes(CompanionAsker::Voice, CompanionAsker::Owner));
        assert!(may_say_yes(CompanionAsker::Voice, CompanionAsker::Voice));
        assert!(!may_say_yes(CompanionAsker::Voice, CompanionAsker::Phone));
        assert!(!may_say_yes(
            CompanionAsker::Voice,
            CompanionAsker::GuestPhone
        ));
        assert!(!may_say_yes(
            CompanionAsker::Voice,
            CompanionAsker::OutsideAi
        ));
        assert!(!may_say_yes(CompanionAsker::Voice, CompanionAsker::CoPilot));
    }

    #[test]
    fn guest_cooldown_enforces_twenty_seconds_per_guest() {
        let mut cd = GuestCooldown::default();
        assert!(cd.check_and_record("guest-1", 10.0).is_ok());
        assert!(cd.check_and_record("guest-2", 12.0).is_ok());
        let wait = cd.check_and_record("guest-1", 25.0).unwrap_err();
        assert!((wait - 5.0).abs() < 1e-6);
        assert!(cd.check_and_record("guest-1", 30.0).is_ok());
    }

    #[test]
    fn guest_question_limiter_caps_per_phone_and_per_link_across_rejoins() {
        let mut lim = GuestQuestionLimiter::default();
        for i in 0..GUEST_QUESTIONS_PER_PHONE_PER_MIN {
            assert!(lim.check_and_record("p1", "link", 10.0 + i as f64).is_ok());
        }
        assert!(lim.check_and_record("p1", "link", 20.0).is_err());
        for i in 0..GUEST_QUESTIONS_PER_PHONE_PER_MIN {
            assert!(lim.check_and_record("p2", "link", 21.0).is_ok(), "{i}");
        }
        for i in 0..GUEST_QUESTIONS_PER_PHONE_PER_MIN {
            assert!(lim.check_and_record("p3", "link", 22.0).is_ok(), "{i}");
        }
        assert!(lim.check_and_record("p4", "link", 23.0).is_ok());
        assert!(lim.check_and_record("p5", "link", 24.0).is_ok());
        assert!(lim.check_and_record("p6-rejoined", "link", 25.0).is_err());
        assert!(lim.check_and_record("p1", "link", 75.0).is_ok());
    }

    #[test]
    fn guest_cooldown_forgets_guests_whose_twenty_seconds_are_over() {
        let mut cd = GuestCooldown::default();
        for i in 0..500 {
            assert!(cd.check_and_record(&format!("seat-{i}"), 1.0).is_ok());
        }
        assert_eq!(cd.waiting_guests(), 500);
        assert!(cd.check_and_record("guest", 21.0).is_ok());
        assert_eq!(
            cd.waiting_guests(),
            1,
            "only the guest still waiting is kept"
        );
        assert!(cd.check("guest", 30.0).is_err());
    }
}
