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
    /// Room has been empty (no camera motion) for at least `minutes`.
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
            (Self::BatteryLow { threshold_pct }, RuleEvent::BatteryLow { percent, charging }) => {
                !*charging && *percent <= *threshold_pct
            }
            (Self::WifiLost, RuleEvent::WifiLost)
            | (Self::ProjectorMoved, RuleEvent::ProjectorMoved) => true,
            (Self::RoomEmpty { minutes: need }, RuleEvent::RoomEmpty { minutes }) => {
                *minutes >= *need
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
    /// Show or hide a named surface or widget piece.
    ShowSurface {
        /// Surface id (e.g. `"status"`, `"hallway"`).
        surface: String,
        /// Visible (`true`) or hidden (`false`).
        #[serde(default = "default_true")]
        visible: bool,
    },
    /// Flash a glow or toast/lightbar colour aimed at a surface (e.g. hallway).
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

#[allow(clippy::too_many_arguments)]
fn notify_preset(
    id: &str,
    name: &str,
    topic: &str,
    spec: &str,
    rgb: [u8; 3],
    flash_ms: u32,
    toast_ms: u32,
    cooldown_seconds: f64,
) -> Rule {
    Rule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        trigger: RuleTrigger::Notification {
            topic: topic.into(),
        },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![
            RuleAction::Rumble { spec: spec.into() },
            RuleAction::LightbarFlash {
                rgb,
                duration_ms: flash_ms,
                blink: true,
            },
            RuleAction::WallToast {
                text: String::new(),
                duration_ms: toast_ms,
            },
        ],
        cooldown_seconds,
    }
}

fn starter(
    id: &str,
    name: &str,
    trigger: RuleTrigger,
    actions: Vec<RuleAction>,
    cooldown: f64,
) -> Rule {
    Rule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        trigger,
        conditions: Vec::new(),
        run_during_show: false,
        actions,
        cooldown_seconds: cooldown,
    }
}

fn room_starters() -> Vec<Rule> {
    vec![
        starter(
            "sunset_evening",
            "Sunset -> Evening scene",
            RuleTrigger::SunEvent {
                event: "sunset".into(),
            },
            vec![
                RuleAction::Ambient { on: true },
                RuleAction::LampMode {
                    mode: LampMode::Ambient,
                },
            ],
            60.0,
        ),
        starter(
            "messages_hallway",
            "Messages -> Flash hallway",
            RuleTrigger::Notification {
                topic: "messages".into(),
            },
            vec![
                RuleAction::FlashSurface {
                    surface: "hallway".into(),
                    rgb: DEFAULT_FLASH_RGB,
                    duration_ms: DEFAULT_FLASH_MS,
                },
                RuleAction::Rumble { spec: "tap".into() },
            ],
            2.0,
        ),
        starter(
            "battery_low_status",
            "Battery low -> Status panel",
            RuleTrigger::BatteryLow { threshold_pct: 20 },
            vec![RuleAction::ShowSurface {
                surface: "status".into(),
                visible: true,
            }],
            60.0,
        ),
        starter(
            "nobody_home_blackout",
            "Nobody home 1h -> Blackout",
            RuleTrigger::RoomEmpty { minutes: 60 },
            vec![RuleAction::Blackout { on: true }],
            60.0,
        ),
        starter(
            "friday_night_mix",
            "Friday 9 pm -> Start mix",
            RuleTrigger::Schedule {
                weekday: Some("Friday".into()),
                hour: 21,
                minute: 0,
            },
            vec![RuleAction::CueGo { cue: "mix".into() }],
            60.0,
        ),
    ]
}

fn control_starters() -> Vec<Rule> {
    vec![
        notify_preset(
            "notification_rumble",
            "Notification -> Rumble & Glow",
            "*",
            "heartbeat",
            DEFAULT_FLASH_RGB,
            DEFAULT_FLASH_MS,
            DEFAULT_TOAST_MS,
            1.5,
        ),
        notify_preset(
            "urgent_alert",
            "Urgent Alert -> Loud Buzz",
            "alert",
            "1.0,1.0,900,12",
            [239, 68, 68],
            3500,
            5000,
            1.0,
        ),
        notify_preset(
            "doorbell",
            "Doorbell -> Double Tap & Gold",
            "doorbell",
            "door",
            [250, 204, 21],
            3000,
            4500,
            2.0,
        ),
        starter(
            "evening_lamp",
            "Evening -> Ambient Lamp",
            RuleTrigger::DayPart {
                part: "evening".into(),
            },
            vec![
                RuleAction::LampMode {
                    mode: LampMode::Ambient,
                },
                RuleAction::Ambient { on: true },
            ],
            5.0,
        ),
        starter(
            "pad_ambient",
            "Triangle -> Ambient + Tap",
            RuleTrigger::GamepadButton {
                button: "north".into(),
            },
            vec![
                RuleAction::Ambient { on: true },
                RuleAction::Rumble { spec: "tap".into() },
            ],
            0.5,
        ),
        starter(
            "zone_cue",
            "Camera Zone -> Cue GO + Tap",
            RuleTrigger::CameraZone {
                zone: "zone-1".into(),
            },
            vec![
                RuleAction::CueGo { cue: String::new() },
                RuleAction::Rumble { spec: "tap".into() },
            ],
            3.0,
        ),
    ]
}

impl Rule {
    /// Built-in starter recipes covering the five room automations plus notifications, pad, and camera.
    #[must_use]
    pub fn presets() -> Vec<Self> {
        let mut out = room_starters();
        out.extend(control_starters());
        out
    }

    /// Looks up one built-in recipe by id (case-insensitive).
    #[must_use]
    pub fn preset(id: &str) -> Option<Self> {
        let key = id.trim();
        Self::presets()
            .into_iter()
            .find(|r| r.id.eq_ignore_ascii_case(key))
    }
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
    /// Laptop or phone battery reported low charge.
    BatteryLow {
        /// Remaining percentage (`0..=100`).
        percent: u8,
        /// True while plugged in / charging.
        charging: bool,
    },
    /// Wi-Fi dropped.
    WifiLost,
    /// Camera has seen no motion for `minutes`.
    RoomEmpty {
        /// Continuous empty duration in minutes.
        minutes: u32,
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
}

impl RuleEngine {
    /// Time `now_s` (session seconds) when `rule_id` last fired, if ever.
    #[must_use]
    pub fn last_fired(&self, rule_id: &str) -> Option<f64> {
        self.last_fired.get(rule_id).copied()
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
            if !rule.enabled
                || rule.actions.is_empty()
                || (ctx.show_running && !rule.run_during_show)
                || !rule.trigger.matches(event)
                || !rule.conditions.iter().all(|c| c.holds(ctx))
            {
                continue;
            }
            let wait = if rule.cooldown_seconds.is_finite() {
                rule.cooldown_seconds.clamp(0.0, 3600.0)
            } else {
                DEFAULT_COOLDOWN_SECONDS
            }
            .max(MIN_BURST_FLOOR_SECONDS);
            if let Some(prev) = self.last_fired.get(&rule.id) {
                if (safe_t - prev).abs() < wait && safe_t >= *prev {
                    continue;
                }
            }
            self.last_fired.insert(rule.id.clone(), safe_t);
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
        FiredRule {
            rule_id: rule.id.clone(),
            rule_name: rule.name.clone(),
            actions: rule.actions.clone(),
            notification,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::Project;

    #[test]
    fn wildcard_and_topic_rules_match_and_rate_limit_cleanly() {
        let rules = vec![
            Rule::preset("notification_rumble").unwrap(),
            Rule::preset("doorbell").unwrap(),
        ];
        let mut engine = RuleEngine::default();
        let event = RuleEvent::Notification(Notification::new(
            "doorbell",
            "Front Door",
            "Package delivered",
        ));

        let hit1 = engine.evaluate(&rules, &event, 10.0);
        assert_eq!(hit1.len(), 2, "both wildcard and doorbell rules fire");
        assert!(hit1[0].notification.is_some());

        // Inside cooldown (10.2 s): neither fires again.
        assert!(engine.evaluate(&rules, &event, 10.2).is_empty());

        // After 1.5 s (11.6 s): notification_rumble fires again while doorbell (2.0 s) still cools down.
        let hit2 = engine.evaluate(&rules, &event, 11.6);
        assert_eq!(hit2.len(), 1);
        assert_eq!(hit2[0].rule_id, "notification_rumble");
    }

    #[test]
    fn all_presets_round_trip_through_project_toml() {
        let p = Project {
            rules: Rule::presets(),
            ..Project::default()
        };
        assert_eq!(p.rules.len(), 11);
        for id in [
            "sunset_evening",
            "messages_hallway",
            "battery_low_status",
            "nobody_home_blackout",
            "friday_night_mix",
        ] {
            assert!(Rule::preset(id).is_some(), "missing preset {id}");
        }

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rules.lumap.toml");
        p.save(&path).unwrap();
        let loaded = Project::load(&path).unwrap();
        assert_eq!(loaded.rules, p.rules);
    }

    #[test]
    fn disabled_rule_never_fires_on_event_but_can_be_manual_tested() {
        let mut rule = Rule::preset("urgent_alert").unwrap();
        rule.enabled = false;
        let mut engine = RuleEngine::default();
        let ev = RuleEvent::Notification(Notification::new("alert", "Smoke", ""));
        assert!(engine.evaluate(&[rule.clone()], &ev, 1.0).is_empty());

        let tested = engine.trigger_one(&rule, Some(Notification::new("alert", "Test", "")), 2.0);
        assert_eq!(tested.rule_id, "urgent_alert");
        assert_eq!(tested.actions.len(), 3);
        assert_eq!(engine.last_fired("urgent_alert"), Some(2.0));
    }

    #[test]
    fn fake_triggers_and_clock_events_fire_matching_presets() {
        let presets = [
            Rule::preset("sunset_evening").unwrap(),
            Rule::preset("messages_hallway").unwrap(),
            Rule::preset("battery_low_status").unwrap(),
            Rule::preset("nobody_home_blackout").unwrap(),
            Rule::preset("friday_night_mix").unwrap(),
        ];
        let mut engine = RuleEngine::default();
        let idle = RuleContext {
            hour: 21,
            ambient_on: true,
            show_running: false,
        };
        assert_eq!(
            engine
                .evaluate_with_context(
                    &presets,
                    &RuleEvent::SunEvent {
                        event: "sunset".into()
                    },
                    &idle,
                    10.0,
                )
                .len(),
            1
        );
        assert_eq!(
            engine
                .evaluate_with_context(
                    &presets,
                    &RuleEvent::BatteryLow {
                        percent: 15,
                        charging: false,
                    },
                    &idle,
                    20.0,
                )
                .len(),
            1
        );
        // Charging suppresses battery-low rule.
        assert!(engine
            .evaluate_with_context(
                &presets,
                &RuleEvent::BatteryLow {
                    percent: 10,
                    charging: true,
                },
                &idle,
                90.0,
            )
            .is_empty());
        // Friday 21:00 fires Friday mix; Saturday 21:00 does not.
        assert_eq!(
            engine
                .evaluate_with_context(
                    &presets,
                    &RuleEvent::ClockTick {
                        weekday: "Friday".into(),
                        hour: 21,
                        minute: 0,
                    },
                    &idle,
                    100.0,
                )
                .len(),
            1
        );
        assert!(engine
            .evaluate_with_context(
                &presets,
                &RuleEvent::ClockTick {
                    weekday: "Saturday".into(),
                    hour: 21,
                    minute: 0,
                },
                &idle,
                200.0,
            )
            .is_empty());
    }

    #[test]
    fn conditions_and_show_guard_control_rule_firing() {
        let mut rule = Rule::preset("nobody_home_blackout").unwrap();
        let mut engine = RuleEngine::default();
        let running = RuleContext {
            hour: 21,
            ambient_on: false,
            show_running: true,
        };
        assert!(engine
            .evaluate_with_context(
                &[rule.clone()],
                &RuleEvent::RoomEmpty { minutes: 60 },
                &running,
                300.0,
            )
            .is_empty());

        rule.run_during_show = true;
        rule.conditions = vec![RuleCondition::TimeBetween {
            start_hour: 20,
            end_hour: 6,
        }];
        assert_eq!(
            engine
                .evaluate_with_context(
                    &[rule],
                    &RuleEvent::RoomEmpty { minutes: 60 },
                    &running,
                    400.0
                )
                .len(),
            1
        );
    }
}
