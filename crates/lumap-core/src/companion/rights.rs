//! One table of rights for the AI Companion and outside assistants across every road in.
//!
//! Every [`Command`] belongs to exactly one [`CompanionRight`] group (enforced by an exhaustive
//! `match` with no wildcard arm so adding a command fails compilation until classified):
//! - [`CompanionRight::DoesIt`]: ambient pieces, brightness, itself (move, mood, look, quiet,
//!   card, page), timers, sound level down.
//! - [`CompanionRight::AsksFirst`]: says it and waits for a yes (typed, spoken, or tapped) --
//!   saving, deleting, starting or stopping a show, moving a surface, sound much louder, a light on
//!   a person, anything that costs over a cent.
//! - [`CompanionRight::Never`]: the scan and camera settings, sharing or network settings, files,
//!   keys, its own rights.

use super::understand::LocalIntent;
use super::CompanionCommand;
use crate::command::Command;
use crate::params::ParamValue;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many seconds a guest's phone must wait between companion room changes.
pub const GUEST_CHANGE_COOLDOWN_SECS: f64 = 20.0;

/// Sound-level upward step above which a companion change counts as "much louder" and asks first.
const LOUDER_ASK_THRESHOLD: f64 = 0.15;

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

    /// True when a guest phone is permitted to ask for this right group (`DoesIt` only).
    #[must_use]
    pub const fn guest_allowed(self) -> bool {
        matches!(self, Self::DoesIt)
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

    /// True when this request came from a guest's phone.
    #[must_use]
    pub const fn is_guest(self) -> bool {
        matches!(self, Self::GuestPhone)
    }
}

/// Contextual room signals that can escalate a `DoesIt` action to `AsksFirst`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RightContext {
    /// Current normalized ambient/room sound level (`0.0..=1.0`), when known.
    pub current_sound_level: Option<f64>,
    /// True when the light or cue explicitly aims onto a person in the room.
    pub target_is_person: bool,
    /// Estimated external API / action cost in US cents (`> 1` escalates to `AsksFirst`).
    pub estimated_cost_cents: u32,
}

/// Exhaustive single-table classification of every [`Command`] into one [`CompanionRight`].
///
/// Uses default [`RightContext`] (`current_sound_level: None`, `target_is_person: false`,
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
        | Command::GoLive
        | Command::LeaveLive
        | Command::PlayRoomBreaker
        | Command::StopRoomBreaker
        | Command::PlayRoomGame { .. }
        | Command::ToggleGameMode { .. }
        | Command::ApplyRoomEffect { .. }
        | Command::SetCompanionEnabled { .. }
        | Command::DispatchNotification { .. }
        | Command::SelectSurface { .. }
        | Command::AddSurface { .. }
        | Command::RenameSurface { .. }
        | Command::SetSurfaceNicknames { .. }
        | Command::ApplyLook { .. }
        | Command::SetOverlay { .. }
        | Command::OpenWindow { .. }
        | Command::CloseWindow { .. }
        | Command::ToggleProjectors
        | Command::Undo
        | Command::Redo
        | Command::Save => CompanionRight::AsksFirst,

        // Never: scan and camera settings, hardware/display configuration.
        Command::RescanDisplays | Command::ScanAll | Command::AlignCheck => CompanionRight::Never,
    };

    if base == CompanionRight::Never {
        return CompanionRight::Never;
    }
    if ctx.estimated_cost_cents > 1 || ctx.target_is_person {
        return CompanionRight::AsksFirst;
    }
    base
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

    // Sound level down -> DoesIt; sound much louder (or unknown increase) -> AsksFirst.
    if matches!(
        addr.as_str(),
        "/ambient/sound" | "/ambient/sound_level" | "/audio/volume" | "/show/volume"
    ) || addr.ends_with("/sound_level")
        || addr.ends_with("/volume")
    {
        if value.as_bool() == Some(false) || value.as_f64() == Some(0.0) {
            return CompanionRight::DoesIt;
        }
        if let (Some(cur), Some(next)) = (ctx.current_sound_level, value.as_f64()) {
            if next.is_finite() && next <= cur + LOUDER_ASK_THRESHOLD {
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
        CompanionCommand::Move { .. }
        | CompanionCommand::Say { .. }
        | CompanionCommand::Card { .. }
        | CompanionCommand::SetMood(_) => CompanionRight::DoesIt,

        CompanionCommand::SetEnabled(_)
        | CompanionCommand::SetAvatar(_)
        | CompanionCommand::SetAvatarRig(_)
        | CompanionCommand::AddDeadZone { .. }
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
        | LocalIntent::LookAtMe { .. }
        | LocalIntent::SayLiteral { .. }
        | LocalIntent::WhatTimeIsIt
        | LocalIntent::WhatCanYouDo
        | LocalIntent::Stop => CompanionRight::DoesIt,

        LocalIntent::AvoidPin { .. } | LocalIntent::PinHere { .. } | LocalIntent::Undo { .. } => {
            CompanionRight::AsksFirst
        }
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

    /// Records a completed change for `guest_id` at `now_secs`.
    pub fn record(&mut self, guest_id: &str, now_secs: f64) {
        self.last_change_by_guest
            .insert(guest_id.to_string(), now_secs);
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

        // Sound level down vs much louder.
        let sound_cmd = |v: f64| Command::SetParam {
            address: "/ambient/sound_level".into(),
            value: ParamValue::Number(v),
        };
        let ctx_mid = RightContext {
            current_sound_level: Some(0.5),
            ..RightContext::default()
        };
        assert_eq!(
            command_right_with(&sound_cmd(0.25), &ctx_mid),
            CompanionRight::DoesIt
        );
        assert_eq!(
            command_right_with(&sound_cmd(0.95), &ctx_mid),
            CompanionRight::AsksFirst
        );

        // Says it, waits for a yes: saving, deleting, show start/stop, moving surface, light on person, >1 cent.
        for cmd in [
            Command::Save,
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

        // Never: scan/camera, sharing/network, files, keys, its own rights.
        for cmd in [
            Command::ScanAll,
            Command::AlignCheck,
            Command::RescanDisplays,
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
    fn guest_cooldown_enforces_twenty_seconds_per_guest() {
        let mut cd = GuestCooldown::default();
        assert!(cd.check_and_record("guest-1", 10.0).is_ok());
        assert!(cd.check_and_record("guest-2", 12.0).is_ok());
        let wait = cd.check_and_record("guest-1", 25.0).unwrap_err();
        assert!((wait - 5.0).abs() < 1e-6);
        assert!(cd.check_and_record("guest-1", 30.0).is_ok());
    }
}
