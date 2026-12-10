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
}

fn default_button() -> String {
    "north".to_string()
}

fn default_day_part() -> String {
    "evening".to_string()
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
            _ => false,
        }
    }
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

impl Rule {
    /// Built-in starter recipes covering notification haptics, alerts, time-of-day, pad, and camera.
    #[must_use]
    pub fn presets() -> Vec<Self> {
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
            Self {
                id: "evening_lamp".into(),
                name: "Evening -> Ambient Lamp".into(),
                enabled: true,
                trigger: RuleTrigger::DayPart {
                    part: "evening".into(),
                },
                actions: vec![
                    RuleAction::LampMode {
                        mode: LampMode::Ambient,
                    },
                    RuleAction::Ambient { on: true },
                ],
                cooldown_seconds: 5.0,
            },
            Self {
                id: "pad_ambient".into(),
                name: "Triangle -> Ambient + Tap".into(),
                enabled: true,
                trigger: RuleTrigger::GamepadButton {
                    button: "north".into(),
                },
                actions: vec![
                    RuleAction::Ambient { on: true },
                    RuleAction::Rumble { spec: "tap".into() },
                ],
                cooldown_seconds: 0.5,
            },
            Self {
                id: "zone_cue".into(),
                name: "Camera Zone -> Cue GO + Tap".into(),
                enabled: true,
                trigger: RuleTrigger::CameraZone {
                    zone: "zone-1".into(),
                },
                actions: vec![
                    RuleAction::CueGo { cue: String::new() },
                    RuleAction::Rumble { spec: "tap".into() },
                ],
                cooldown_seconds: 3.0,
            },
        ]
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
    /// Evaluates `event` against `rules` at `now_s`, respecting enabled state and cooldowns.
    pub fn evaluate(&mut self, rules: &[Rule], event: &RuleEvent, now_s: f64) -> Vec<FiredRule> {
        let safe_t = if now_s.is_finite() { now_s } else { 0.0 };
        let notice = match event {
            RuleEvent::Notification(n) => Some(n.clone()),
            _ => None,
        };
        let mut fired = Vec::new();
        for rule in rules {
            if !rule.enabled || rule.actions.is_empty() || !rule.trigger.matches(event) {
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
        assert_eq!(p.rules.len(), 6);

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
    }
}
