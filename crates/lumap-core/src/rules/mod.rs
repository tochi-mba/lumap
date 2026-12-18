//! Composable `When -> Then` IFTTT automation rules and notifications.
//!
//! Connects incoming notifications (webhook `/api/notify`, OSC `/notify/<topic>`, `/lab/act`),
//! room events (Cue GO, Ambient mode changes, time-of-day transitions), camera zones & hand
//! gestures, and `DS4Windows` controller buttons to controller vibrations, lightbar flashes,
//! Room Lamp mode switches, projector wall toasts, cues, ambient mode, or parameter patches.

use crate::haptics::LampMode;
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Default minimum seconds between consecutive firings of the same rule.
const DEFAULT_COOLDOWN_SECONDS: f64 = 1.5;
/// Hard anti-burst floor even if a rule sets cooldown near `0.0`.
const MIN_BURST_FLOOR_SECONDS: f64 = 0.15;
/// Default wall toast visibility duration in milliseconds.
const DEFAULT_TOAST_MS: u32 = 4000;
/// Default lightbar flash duration in milliseconds.
const DEFAULT_FLASH_MS: u32 = 2400;
/// Default notification lightbar colour (Electric Cyan).
const DEFAULT_FLASH_RGB: [u8; 3] = [56, 189, 248];

fn default_true() -> bool {
    true
}

fn default_cooldown() -> f64 {
    DEFAULT_COOLDOWN_SECONDS
}

fn default_rumble_spec() -> String {
    "heartbeat".to_string()
}

fn default_flash_rgb() -> [u8; 3] {
    DEFAULT_FLASH_RGB
}

fn default_flash_ms() -> u32 {
    DEFAULT_FLASH_MS
}

fn default_toast_ms() -> u32 {
    DEFAULT_TOAST_MS
}

/// An incoming notification payload from webhook `/api/notify`, OSC `/notify`, lab, or UI test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    /// Category / topic (e.g. `"alert"`, `"doorbell"`, `"timer"`, `"notice"`).
    pub topic: String,
    /// Short headline shown in the activity log and optional wall toast.
    pub title: String,
    /// Optional detail body text.
    #[serde(default)]
    pub body: String,
    /// Optional accent RGB override supplied by the notification sender.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl Notification {
    /// Builds a [`Notification`], normalising empty topics to `"notice"`.
    #[must_use]
    pub fn new(topic: &str, title: &str, body: &str) -> Self {
        let topic = topic.trim();
        Self {
            topic: if topic.is_empty() {
                "notice".to_string()
            } else {
                topic.to_string()
            },
            title: title.trim().to_string(),
            body: body.trim().to_string(),
            color: None,
        }
    }
}

/// Condition (`WHEN ...`) that activates an IFTTT [`Rule`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleTrigger {
    /// Incoming notification whose topic matches `topic` (`""` or `"*"` matches every topic).
    Notification {
        /// Topic filter (case-insensitive substring or `"*"` for all).
        #[serde(default)]
        topic: String,
    },
    /// A cue started on GO (`""` matches any cue).
    CueGo {
        /// Optional cue id or name filter.
        #[serde(default)]
        cue: String,
    },
    /// The room's Ambient scene turned on (`true`) or off (`false`).
    AmbientChanged {
        /// Desired ambient state.
        on: bool,
    },
    /// Motion entered a calibrated camera zone (`""` matches any zone).
    CameraZone {
        /// Camera zone id.
        #[serde(default)]
        zone: String,
    },
    /// Camera hand-tracking detected a gesture (`""` or `"*"` matches any gesture).
    HandGesture {
        /// Gesture name (e.g. `"pinch"`, `"open"`, `"fist"`).
        #[serde(default)]
        gesture: String,
    },
    /// Controller button pressed (`"south"`, `"east"`, `"west"`, `"north"`, `"l1"`, `"r1"`, `"options"`, `"share"`).
    GamepadButton {
        /// Normalised button name.
        #[serde(default = "default_button")]
        button: String,
    },
    /// Local clock entered a named part of the day (`"dawn"` .. `"night"`).
    DayPart {
        /// Day part name (`"evening"`, `"night"`, etc.).
        #[serde(default = "default_day_part")]
        part: String,
    },
    /// Sun event (`"sunset"` or `"sunrise"`).
    SunEvent {
        /// Sun event name (`"sunset"` or `"sunrise"`).
        #[serde(default = "default_sun_event")]
        event: String,
    },
    /// Scheduled wall-clock time and optional weekday (`"Monday"`..`"Sunday"`).
    Schedule {
        /// Optional day of week filter (`None` = every day).
        #[serde(default)]
        weekday: Option<String>,
        /// Hour of day (`0..=23`).
        hour: u8,
        /// Minute of hour (`0..=59`).
        #[serde(default)]
        minute: u8,
    },
    /// Laptop or phone battery dropped to or below `threshold_pct`.
    BatteryLow {
        /// Battery percentage threshold (`1..=100`).
        #[serde(default = "default_battery_pct")]
        threshold_pct: u8,
    },
    /// Wi-Fi connection dropped.
    WifiLost,
    /// Room has been empty (no camera motion) for `minutes`: fires once per empty spell, when
    /// it reaches that minute.
    RoomEmpty {
        /// Quiet duration in minutes.
        #[serde(default = "default_empty_minutes")]
        minutes: u32,
    },
    /// System music playback state or soundtrack song changed.
    MusicChanged {
        /// Optional play/pause filter (`Some(true)` = started, `Some(false)` = stopped).
        #[serde(default)]
        playing: Option<bool>,
        /// Optional song title/artist substring (`""` = any).
        #[serde(default)]
        song: String,
    },
    /// Projector moved significantly relative to its scan framing.
    ProjectorMoved,
    /// The room's presence state changed to `state` (`"active"`, `"greeting"`, `"resting"`,
    /// `"dark"`; `""` or `"*"` matches every change).
    Presence {
        /// Presence state name.
        #[serde(default)]
        state: String,
    },
    /// Someone came back into a room that had been empty for a minute or more.
    RoomActive,
    /// The show remote controller was shaken (three quick swings; see [`shake`]).
    GamepadShake,
    /// An inbound local webhook arrived on `/api/hook/<hook_id>`.
    InboundHook {
        /// Configured hook id (`""` or `"*"` matches any hook).
        #[serde(default)]
        hook_id: String,
    },
}

fn default_button() -> String {
    "north".to_string()
}

fn default_day_part() -> String {
    "evening".to_string()
}

fn default_sun_event() -> String {
    "sunset".to_string()
}

fn default_battery_pct() -> u8 {
    20
}

fn default_empty_minutes() -> u32 {
    60
}

impl RuleTrigger {
    /// Human-readable trigger category name for dropdowns and badges.
    #[must_use]
    pub const fn kind_label(&self) -> &'static str {
        match self {
            Self::Notification { .. } => "Notification",
            Self::CueGo { .. } => "Cue GO",
            Self::AmbientChanged { .. } => "Ambient changes",
            Self::CameraZone { .. } => "Camera zone",
            Self::HandGesture { .. } => "Hand gesture",
            Self::GamepadButton { .. } => "Controller button",
            Self::DayPart { .. } => "Time of day",
            Self::SunEvent { .. } => "Sun event",
            Self::Schedule { .. } => "Schedule",
            Self::BatteryLow { .. } => "Battery low",
            Self::WifiLost => "Wi-Fi lost",
            Self::RoomEmpty { .. } => "Room empty",
            Self::MusicChanged { .. } => "Music changes",
            Self::ProjectorMoved => "Projector moved",
            Self::Presence { .. } => "Presence",
            Self::RoomActive => "Someone comes in",
            Self::GamepadShake => "Controller shaken",
            Self::InboundHook { .. } => "Inbound webhook",
        }
    }

    /// Plain summary of this trigger.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Notification { topic } if topic.trim().is_empty() || topic.trim() == "*" => {
                "Any notification".to_string()
            }
            Self::Notification { topic } => format!("Notification ({topic})"),
            Self::CueGo { cue } if cue.trim().is_empty() => "Any cue GO".to_string(),
            Self::CueGo { cue } => format!("Cue {cue} GO"),
            Self::AmbientChanged { on: true } => "Ambient turns on".to_string(),
            Self::AmbientChanged { on: false } => "Ambient turns off".to_string(),
            Self::CameraZone { zone } if zone.trim().is_empty() => "Any camera zone".to_string(),
            Self::CameraZone { zone } => format!("Zone {zone} active"),
            Self::HandGesture { gesture } if gesture.trim().is_empty() || gesture.trim() == "*" => {
                "Any hand gesture".to_string()
            }
            Self::HandGesture { gesture } => format!("Gesture {gesture}"),
            Self::GamepadButton { button } => format!("Button {button}"),
            Self::DayPart { part } => format!("Clock hits {part}"),
            Self::SunEvent { event } => format!("At {event}"),
            Self::Schedule {
                weekday,
                hour,
                minute,
            } => weekday.as_ref().map_or_else(
                || format!("Daily {hour:02}:{minute:02}"),
                |d| format!("{d} {hour:02}:{minute:02}"),
            ),
            Self::BatteryLow { threshold_pct } => format!("Battery <= {threshold_pct}%"),
            Self::WifiLost => "Wi-Fi lost".to_string(),
            Self::RoomEmpty { minutes } => format!("Room empty {minutes} min"),
            Self::MusicChanged { playing, song } => {
                let state = match playing {
                    Some(true) => "starts",
                    Some(false) => "stops",
                    None => "changes",
                };
                if song.trim().is_empty() {
                    format!("Music {state}")
                } else {
                    format!("Music {state} ({song})")
                }
            }
            Self::ProjectorMoved => "Projector moved".to_string(),
            Self::Presence { state } if state.trim().is_empty() || state.trim() == "*" => {
                "Presence changes".to_string()
            }
            Self::Presence { state } => format!("Room turns {}", state.trim()),
            Self::RoomActive => "Someone comes in".to_string(),
            Self::GamepadShake => "Controller shaken".to_string(),
            Self::InboundHook { hook_id } if hook_id.trim().is_empty() || hook_id.trim() == "*" => {
                "Any inbound webhook".to_string()
            }
            Self::InboundHook { hook_id } => format!("Webhook {}", hook_id.trim()),
        }
    }

    /// Returns true when `event` satisfies this trigger.
    #[must_use]
    pub fn matches(&self, event: &RuleEvent) -> bool {
        match (self, event) {
            (Self::Notification { topic }, RuleEvent::Notification(n)) => {
                let needle = topic.trim();
                needle.is_empty()
                    || needle == "*"
                    || n.topic.eq_ignore_ascii_case(needle)
                    || n.topic
                        .to_ascii_lowercase()
                        .contains(&needle.to_ascii_lowercase())
            }
            (Self::CueGo { cue }, RuleEvent::CueGo { id, name }) => {
                let needle = cue.trim();
                needle.is_empty()
                    || id.eq_ignore_ascii_case(needle)
                    || name.eq_ignore_ascii_case(needle)
            }
            (Self::AmbientChanged { on: want }, RuleEvent::AmbientChanged { on }) => want == on,
            (Self::CameraZone { zone }, RuleEvent::CameraZone { zone: hit }) => {
                let needle = zone.trim();
                needle.is_empty() || needle == "*" || hit.eq_ignore_ascii_case(needle)
            }
            (Self::HandGesture { gesture }, RuleEvent::HandGesture { gesture: hit }) => {
                let needle = gesture.trim();
                needle.is_empty() || needle == "*" || hit.eq_ignore_ascii_case(needle)
            }
            (Self::GamepadButton { button }, RuleEvent::GamepadButton { button: hit }) => {
                button.trim().eq_ignore_ascii_case(hit.trim())
            }
            (Self::DayPart { part }, RuleEvent::DayPart { part: hit }) => {
                part.trim().eq_ignore_ascii_case(hit.trim())
            }
            (Self::SunEvent { event: want }, RuleEvent::SunEvent { event: hit }) => {
                want.trim().eq_ignore_ascii_case(hit.trim())
            }
            (
                Self::Schedule {
                    weekday,
                    hour,
                    minute,
                },
                RuleEvent::ClockTick {
                    weekday: hit_day,
                    hour: hit_h,
                    minute: hit_m,
                },
            ) => {
                let day_ok = weekday.as_deref().is_none_or(|w| {
                    let w = w.trim();
                    w.is_empty()
                        || hit_day
                            .to_ascii_lowercase()
                            .starts_with(&w.to_ascii_lowercase())
                });
                day_ok && *hour == *hit_h && *minute == *hit_m
            }
            (
                Self::BatteryLow { threshold_pct },
                RuleEvent::BatteryLow {
                    percent,
                    charging,
                    from,
                },
            ) => {
                // Only the crossing counts: a battery that stays low does not fire again with
                // every percent it loses.
                !*charging
                    && *percent <= *threshold_pct
                    && from.is_none_or(|was| was > *threshold_pct)
            }
            (Self::WifiLost, RuleEvent::WifiLost)
            | (Self::ProjectorMoved, RuleEvent::ProjectorMoved)
            | (Self::RoomActive, RuleEvent::RoomActive)
            | (Self::GamepadShake, RuleEvent::GamepadShake) => true,
            (Self::RoomEmpty { minutes: need }, RuleEvent::RoomEmpty { minutes, from }) => {
                // Fires once, when the quiet spell reaches `need`, however the minutes came.
                *from < *need && *minutes >= *need
            }
            (Self::Presence { state }, RuleEvent::Presence { state: hit }) => {
                let needle = state.trim();
                needle.is_empty() || needle == "*" || hit.eq_ignore_ascii_case(needle)
            }
            (
                Self::MusicChanged { playing, song },
                RuleEvent::MusicChanged {
                    playing: is_playing,
                    song: track,
                },
            ) => {
                let play_ok = playing.is_none_or(|want| want == *is_playing);
                let song_ok = song.trim().is_empty()
                    || track
                        .to_ascii_lowercase()
                        .contains(&song.trim().to_ascii_lowercase());
                play_ok && song_ok
            }
            (Self::InboundHook { hook_id }, RuleEvent::InboundHook { hook_id: hit, .. }) => {
                let needle = hook_id.trim();
                needle.is_empty() || needle == "*" || hit.trim().eq_ignore_ascii_case(needle)
            }
            _ => false,
        }
    }
}

/// Optional condition (`IF ...`) checked before an automation rule fires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleCondition {
    /// Local hour lies inside `[start_hour, end_hour)` (wraps past midnight when `start_hour > end_hour`).
    TimeBetween {
        /// Inclusive start hour (`0..=23`).
        start_hour: u8,
        /// Exclusive end hour (`0..=23`).
        end_hour: u8,
    },
    /// Ambient scene visibility matches `on`.
    AmbientIs {
        /// Required ambient state.
        on: bool,
    },
    /// A show is running (`true`) or idle (`false`).
    ShowRunning {
        /// Required show running state.
        running: bool,
    },
    /// The sun is up (`true`) or it is after sunset (`false`), by the room's schedule.
    SunIs {
        /// Required sun state.
        up: bool,
    },
}

impl RuleCondition {
    /// True when `ctx` satisfies this condition.
    #[must_use]
    pub fn holds(&self, ctx: &RuleContext) -> bool {
        match self {
            Self::TimeBetween {
                start_hour,
                end_hour,
            } => {
                let h = ctx.hour % 24;
                let s = *start_hour % 24;
                let e = *end_hour % 24;
                if s <= e {
                    (s..e).contains(&h)
                } else {
                    h >= s || h < e
                }
            }
            Self::AmbientIs { on } => ctx.ambient_on == *on,
            Self::ShowRunning { running } => ctx.show_running == *running,
            Self::SunIs { up } => ctx.sun_up == *up,
        }
    }

    /// Plain summary for rule cards.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::TimeBetween {
                start_hour,
                end_hour,
            } => format!("Between {start_hour:02}:00 and {end_hour:02}:00"),
            Self::AmbientIs { on: true } => "Ambient is on".to_string(),
            Self::AmbientIs { on: false } => "Ambient is off".to_string(),
            Self::ShowRunning { running: true } => "Show is running".to_string(),
            Self::ShowRunning { running: false } => "No show running".to_string(),
            Self::SunIs { up: true } => "Sun is up".to_string(),
            Self::SunIs { up: false } => "After sunset".to_string(),
        }
    }
}

/// Room state snapshot evaluated against `RuleCondition` and `run_during_show`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleContext {
    /// Current local hour (`0..=23`).
    pub hour: u8,
    /// True when the Ambient scene is visible.
    pub ambient_on: bool,
    /// True when a cue show is actively running.
    pub show_running: bool,
    /// True between sunrise and sunset (today's real sun, or the fixed day parts).
    pub sun_up: bool,
}

/// Side effect (`THEN ...`) performed when an IFTTT [`Rule`] fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleAction {
    /// Vibrate the controller using a named preset (`"heartbeat"`, `"door"`, `"max"`, …) or `"l,r,ms,hz"`.
    Rumble {
        /// Haptic specification parsed by [`crate::haptics::RumblePulse::parse_spec`].
        #[serde(default = "default_rumble_spec")]
        spec: String,
    },
    /// Temporarily flash / glow the `DualShock` 4 lightbar with `Notification` priority.
    LightbarFlash {
        /// Flash colour when the notification didn't specify one.
        #[serde(default = "default_flash_rgb")]
        rgb: [u8; 3],
        /// Hold/blink duration in milliseconds (`200..=15000`).
        #[serde(default = "default_flash_ms")]
        duration_ms: u32,
        /// Hardware LED blink (`true`) or steady bright glow (`false`).
        #[serde(default = "default_true")]
        blink: bool,
    },
    /// Switch the controller's Room Lamp priority owner.
    LampMode {
        /// Target mode (`FollowShow`, `Ambient`, `Manual`, `Off`).
        mode: LampMode,
    },
    /// Advance to the next cue (`""`) or a specific cue id.
    CueGo {
        /// Empty = next cue; otherwise target cue id.
        #[serde(default)]
        cue: String,
    },
    /// Show (`true`) or send away (`false`) the room's Ambient scene.
    Ambient {
        /// Target state.
        on: bool,
    },
    /// Set any OSC parameter address (e.g. `/show/master`, `/lightbar/brightness`).
    Param {
        /// Parameter address.
        address: String,
        /// Parameter value.
        value: ParamValue,
    },
    /// Display a compact dark-glass notification banner on open projector outputs.
    WallToast {
        /// Custom text (`""` uses the notification's title/body or rule name).
        #[serde(default)]
        text: String,
        /// Visible duration in milliseconds (`500..=15000`).
        #[serde(default = "default_toast_ms")]
        duration_ms: u32,
    },
    /// Black out (`true`) or un-blackout (`false`) every projector output.
    Blackout {
        /// Target blackout state.
        on: bool,
    },
    /// Show or hide a surface, or an ambient piece (by its id, or every piece on that surface).
    ShowSurface {
        /// Surface or ambient piece id (e.g. `"status"`, `"hallway"`).
        surface: String,
        /// Visible (`true`) or hidden (`false`).
        #[serde(default = "default_true")]
        visible: bool,
    },
    /// Pulse a bright timed glow over a mapped surface on the projector.
    FlashSurface {
        /// Surface id or substring to match.
        surface: String,
        /// Highlight RGB colour.
        #[serde(default = "default_flash_rgb")]
        rgb: [u8; 3],
        /// Duration in milliseconds.
        #[serde(default = "default_flash_ms")]
        duration_ms: u32,
    },
    /// Put up an Atmosphere (a whole ambient scene) by its name (`"Warm room"`, `"calm_night"`).
    AmbientPreset {
        /// Atmosphere name.
        preset: String,
    },
    /// Give every ambient widget one style pack (`/ambient/style_pack`).
    StylePack {
        /// The pack.
        pack: crate::style_pack::StylePack,
    },
    /// Show or hide one ambient piece (`/ambient/piece/<id>/visible`).
    AmbientPieceVisible {
        /// Piece id.
        piece: String,
        /// Visible (`true`) or hidden (`false`).
        #[serde(default = "default_true")]
        visible: bool,
    },
    /// Make the room pet act: a pose such as `"greet"`, `"sit"`, `"sleep"` (`/source/<id>/pose`).
    CreatureAct {
        /// Pet source id (`""` = every pet in the show).
        #[serde(default)]
        creature: String,
        /// Pose name.
        #[serde(default = "default_pose")]
        pose: String,
    },
    /// Call a configured Home Assistant service or local JSON webhook target.
    CallWebhook {
        /// Id of the smart home target.
        #[serde(default)]
        target_id: String,
        /// Home Assistant `domain.service` (e.g. `"light.turn_off"`), optional for generic webhooks.
        #[serde(default)]
        service: String,
        /// JSON object body sent in the POST request.
        #[serde(default)]
        payload_json: String,
    },
}

fn default_pose() -> String {
    "greet".to_string()
}

impl RuleAction {
    /// Short summary string shown on rule cards.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Rumble { spec } => format!("Rumble ({spec})"),
            Self::LightbarFlash {
                rgb,
                duration_ms,
                blink,
            } => {
                let kind = if *blink { "Blink" } else { "Glow" };
                format!(
                    "{kind} LED #{:02X}{:02X}{:02X} ({duration_ms}ms)",
                    rgb[0], rgb[1], rgb[2]
                )
            }
            Self::LampMode { mode } => format!("Lamp -> {}", mode.label()),
            Self::CueGo { cue } if cue.trim().is_empty() => "Next cue GO".to_string(),
            Self::CueGo { cue } => format!("Cue {cue} GO"),
            Self::Ambient { on: true } => "Show ambient".to_string(),
            Self::Ambient { on: false } => "Send ambient away".to_string(),
            Self::Param { address, value } => match value {
                ParamValue::Number(v) => format!("{address} = {v}"),
                ParamValue::Bool(b) => format!("{address} = {b}"),
                ParamValue::Text(t) => format!("{address} = {t}"),
            },
            Self::WallToast { text, .. } if text.trim().is_empty() => {
                "Wall toast (message)".to_string()
            }
            Self::WallToast { text, .. } => format!("Wall toast \"{text}\""),
            Self::Blackout { on: true } => "Blackout show".to_string(),
            Self::Blackout { on: false } => "Clear blackout".to_string(),
            Self::ShowSurface {
                surface,
                visible: true,
            } => format!("Show {surface}"),
            Self::ShowSurface {
                surface,
                visible: false,
            } => format!("Hide {surface}"),
            Self::FlashSurface {
                surface,
                duration_ms,
                ..
            } => format!("Flash {surface} ({duration_ms}ms)"),
            Self::AmbientPreset { preset } => format!("Atmosphere {preset}"),
            Self::StylePack { pack } => format!("Style pack {}", pack.label()),
            Self::AmbientPieceVisible {
                piece,
                visible: true,
            } => format!("Show piece {piece}"),
            Self::AmbientPieceVisible {
                piece,
                visible: false,
            } => format!("Hide piece {piece}"),
            Self::CreatureAct { creature, pose } if creature.trim().is_empty() => {
                format!("Pet {pose}")
            }
            Self::CreatureAct { creature, pose } => format!("Pet {creature} {pose}"),
            Self::CallWebhook {
                target_id, service, ..
            } => {
                let tgt = target_id.trim();
                let svc = service.trim();
                match (tgt.is_empty(), svc.is_empty()) {
                    (true, _) => "Call smart home webhook".to_string(),
                    (false, true) => format!("Webhook {tgt}"),
                    (false, false) => format!("{tgt}: {svc}"),
                }
            }
        }
    }
}

/// One composable `When -> Then` automation rule saved inside `.lumap.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Stable rule id (letters, digits, `-`, `_`).
    pub id: String,
    /// Human-readable title displayed in the Automations card.
    pub name: String,
    /// Active toggle (`false` mutes the rule without deleting it).
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Trigger condition (`WHEN`).
    pub trigger: RuleTrigger,
    /// Optional conditions (`IF`) that must all hold before firing.
    #[serde(default)]
    pub conditions: Vec<RuleCondition>,
    /// When `false` (default), the rule never runs while a show is playing.
    #[serde(default)]
    pub run_during_show: bool,
    /// Ordered actions (`THEN`) run when triggered.
    #[serde(default)]
    pub actions: Vec<RuleAction>,
    /// Minimum seconds between consecutive firings of this rule (`0..=3600`).
    #[serde(default = "default_cooldown")]
    pub cooldown_seconds: f64,
}

/// Incoming runtime event checked against every enabled [`Rule`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleEvent {
    /// A notification arrived on any channel.
    Notification(Notification),
    /// A cue began playing.
    CueGo {
        /// Cue id.
        id: String,
        /// Cue display name.
        name: String,
    },
    /// Ambient visibility transitioned.
    AmbientChanged {
        /// True when Ambient became visible.
        on: bool,
    },
    /// Motion triggered a camera zone.
    CameraZone {
        /// Zone id.
        zone: String,
    },
    /// Hand tracking detected a gesture.
    HandGesture {
        /// Gesture name.
        gesture: String,
    },
    /// Controller face/shoulder button edge pressed.
    GamepadButton {
        /// Button identifier (`"south"`, `"north"`, …).
        button: String,
    },
    /// Local clock entered a named day part.
    DayPart {
        /// Day part identifier (`"evening"`, etc.).
        part: String,
    },
    /// Sun event arrived (`"sunset"`, `"sunrise"`).
    SunEvent {
        /// Sun event name.
        event: String,
    },
    /// Clock reached a weekday/hour/minute tick.
    ClockTick {
        /// Day of week (`"Monday"`..`"Sunday"`).
        weekday: String,
        /// Hour (`0..=23`).
        hour: u8,
        /// Minute (`0..=59`).
        minute: u8,
    },
    /// Laptop or phone battery reported a new charge.
    BatteryLow {
        /// Remaining percentage (`0..=100`).
        percent: u8,
        /// True while plugged in / charging.
        charging: bool,
        /// The percentage before, while it was on its battery (`None` when it was charging or
        /// not known): a rule fires when the charge crosses its threshold.
        from: Option<u8>,
    },
    /// Wi-Fi dropped.
    WifiLost,
    /// Camera has seen no motion for `minutes`.
    RoomEmpty {
        /// Continuous empty duration in minutes.
        minutes: u32,
        /// The minutes said last time in this quiet spell (`0` at its start).
        from: u32,
    },
    /// Music playback state or track changed.
    MusicChanged {
        /// True when playing.
        playing: bool,
        /// Current track title/artist.
        song: String,
    },
    /// Camera drift noticed the projector moved.
    ProjectorMoved,
    /// The room's presence state changed.
    Presence {
        /// New state name (`"active"`, `"greeting"`, `"resting"`, `"dark"`).
        state: String,
    },
    /// Someone came back into a room that had been empty.
    RoomActive,
    /// The show remote controller was shaken.
    GamepadShake,
    /// An inbound local webhook arrived on `/api/hook/<hook_id>`.
    InboundHook {
        /// Hook id that received the request.
        hook_id: String,
        /// Raw JSON payload supplied by the caller.
        payload_json: String,
    },
}

/// Output produced by [`RuleEngine::evaluate`] for one rule firing.
#[derive(Debug, Clone, PartialEq)]
pub struct FiredRule {
    /// Id of the rule that fired.
    pub rule_id: String,
    /// Human title of the rule.
    pub rule_name: String,
    /// Actions to apply.
    pub actions: Vec<RuleAction>,
    /// Triggering notification, when fired by [`RuleEvent::Notification`].
    pub notification: Option<Notification>,
}

/// Stateful evaluator enforcing per-rule cooldowns to prevent burst loops.
#[derive(Debug, Default)]
pub struct RuleEngine {
    last_fired: HashMap<String, f64>,
    traces: HashMap<String, RuleTrace>,
}

mod presets;
pub mod remap;
pub mod shake;
pub mod trace;
pub mod watch;

pub use trace::{Outcome, RuleTrace};

impl RuleEngine {
    /// Time `now_s` (session seconds) when `rule_id` last fired, if ever.
    #[must_use]
    pub fn last_fired(&self, rule_id: &str) -> Option<f64> {
        self.last_fired.get(rule_id).copied()
    }

    /// What `rule_id` did the last time its trigger came, if it ever came.
    #[must_use]
    pub fn trace(&self, rule_id: &str) -> Option<&RuleTrace> {
        self.traces.get(rule_id)
    }

    /// Notes that a rule that fired at `at` could not do all it asked (`note` says why).
    pub fn note_action(&mut self, rule_id: &str, at: f64, note: impl Into<String>) {
        self.traces.insert(
            rule_id.to_string(),
            RuleTrace {
                at,
                outcome: Outcome::FiredWithNote(note.into()),
            },
        );
    }

    fn note(&mut self, rule_id: &str, at: f64, outcome: Outcome) {
        self.traces
            .insert(rule_id.to_string(), RuleTrace { at, outcome });
    }

    /// Evaluates `event` against `rules` at `now_s` under default room state.
    pub fn evaluate(&mut self, rules: &[Rule], event: &RuleEvent, now_s: f64) -> Vec<FiredRule> {
        self.evaluate_with_context(rules, event, &RuleContext::default(), now_s)
    }

    /// Evaluates `event` against `rules` at `now_s`, checking enabled state, `run_during_show`,
    /// optional `IF` conditions against `ctx`, and per-rule cooldowns.
    pub fn evaluate_with_context(
        &mut self,
        rules: &[Rule],
        event: &RuleEvent,
        ctx: &RuleContext,
        now_s: f64,
    ) -> Vec<FiredRule> {
        let safe_t = if now_s.is_finite() { now_s } else { 0.0 };
        let notice = match event {
            RuleEvent::Notification(n) => Some(n.clone()),
            _ => None,
        };
        let mut fired = Vec::new();
        for rule in rules {
            if !rule.trigger.matches(event) {
                continue;
            }
            let blocked = if !rule.enabled {
                Some(Outcome::Off)
            } else if rule.actions.is_empty() {
                Some(Outcome::NoActions)
            } else if ctx.show_running && !rule.run_during_show {
                Some(Outcome::PausedForShow)
            } else {
                rule.conditions
                    .iter()
                    .find(|c| !c.holds(ctx))
                    .map(|c| Outcome::Blocked(c.summary()))
            };
            if let Some(outcome) = blocked {
                self.note(&rule.id, safe_t, outcome);
                continue;
            }
            let wait = if rule.cooldown_seconds.is_finite() {
                rule.cooldown_seconds.clamp(0.0, 3600.0)
            } else {
                DEFAULT_COOLDOWN_SECONDS
            }
            .max(MIN_BURST_FLOOR_SECONDS);
            if let Some(prev) = self.last_fired.get(&rule.id).copied() {
                if (safe_t - prev).abs() < wait && safe_t >= prev {
                    self.note(&rule.id, safe_t, Outcome::Cooling(wait - (safe_t - prev)));
                    continue;
                }
            }
            self.last_fired.insert(rule.id.clone(), safe_t);
            self.note(&rule.id, safe_t, Outcome::Fired);
            fired.push(FiredRule {
                rule_id: rule.id.clone(),
                rule_name: rule.name.clone(),
                actions: rule.actions.clone(),
                notification: notice.clone(),
            });
        }
        fired
    }

    /// Fires a single rule directly for manual UI / lab testing, updating `last_fired`.
    pub fn trigger_one(
        &mut self,
        rule: &Rule,
        notification: Option<Notification>,
        now_s: f64,
    ) -> FiredRule {
        let safe_t = if now_s.is_finite() { now_s } else { 0.0 };
        self.last_fired.insert(rule.id.clone(), safe_t);
        self.note(&rule.id, safe_t, Outcome::Fired);
        FiredRule {
            rule_id: rule.id.clone(),
            rule_name: rule.name.clone(),
            actions: rule.actions.clone(),
            notification,
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod smart_home_tests {
    use super::*;

    #[test]
    fn inbound_hook_and_call_webhook_roundtrip() {
        let trig = RuleTrigger::InboundHook {
            hook_id: "doorbell".into(),
        };
        assert_eq!(
            (trig.kind_label(), trig.summary().as_str()),
            ("Inbound webhook", "Webhook doorbell")
        );
        let ev = |h: &str| RuleEvent::InboundHook {
            hook_id: h.into(),
            payload_json: "{}".into(),
        };
        assert!(trig.matches(&ev("DOORBELL")) && !trig.matches(&ev("other")));
        assert!(RuleTrigger::InboundHook {
            hook_id: "*".into()
        }
        .matches(&ev("any")));
        let act = RuleAction::CallWebhook {
            target_id: "ha_living".into(),
            service: "light.turn_off".into(),
            payload_json: r#"{"entity_id":"light.lamp"}"#.into(),
        };
        assert_eq!(act.summary(), "ha_living: light.turn_off");
        let rule = Rule {
            id: "r1".into(),
            name: "Doorbell off".into(),
            enabled: true,
            trigger: trig,
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![act],
            cooldown_seconds: 1.0,
        };
        let back: Rule = toml::from_str(&toml::to_string(&rule).unwrap()).unwrap();
        assert_eq!(back, rule);
    }
}
