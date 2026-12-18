//! Lifecycle policies (`Until` / `CatchUpPolicy`) and rule-owned override snapshots.
//!
//! When a rule with an end policy (`While`, `ForMinutes`, or `UntilEvent`) runs, [`HeldRegistry`]
//! captures the prior value of each target it changes so ending the rule restores the older value
//! in LIFO order -- and never overwrites anything a person changed manually since.

use super::{Rule, RuleAction, RuleEvent, RuleTrigger};
use crate::haptics::{AmbientLampMode, LampMode};
use crate::params::ParamValue;
use crate::project::{Ambient, Project, Source, OWN_SOURCE};
use crate::style_pack::StylePack;
use serde::{Deserialize, Serialize};

/// Key under `Project::extra` storing active rule-owned holds (no `SCHEMA_VERSION` bump).
pub const RULES_HELD_EXTRA_KEY: &str = "rules_held";

/// How a rule's changes end and revert.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum RuleEnd {
    /// Keep changes permanently (default for legacy rules).
    #[default]
    Never,
    /// Revert automatically when the triggering state stops holding.
    While,
    /// Revert automatically after `minutes` minutes.
    ForMinutes {
        /// Hold duration in minutes (`1..=1440`).
        minutes: u32,
    },
    /// Revert automatically when `event` arrives.
    UntilEvent {
        /// Event that ends this rule's changes.
        event: RuleEndEvent,
    },
}

/// Specific room event that ends a rule's held changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleEndEvent {
    /// Someone comes back into a room that had been empty.
    RoomActive,
    /// Sunrise or sunset (`"sunrise"` or `"sunset"`).
    SunEvent {
        /// Sun event name.
        event: String,
    },
    /// Clock enters a named part of the day (`"morning"`, `"evening"`, ...).
    DayPart {
        /// Day part name.
        part: String,
    },
    /// Room presence changes to `state` (`"active"`, `"resting"`, ...).
    Presence {
        /// Presence state name.
        state: String,
    },
    /// System or show music stops playing.
    MusicStops,
    /// Battery recovers above threshold or begins charging.
    BatteryOk,
    /// Ambient scene turns on (`true`) or off (`false`).
    AmbientChanged {
        /// Target ambient state.
        on: bool,
    },
    /// A cue show begins running.
    ShowStarts,
}

impl RuleEndEvent {
    /// Plain-English summary of this end event.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::RoomActive => "when someone comes in".to_string(),
            Self::SunEvent { event } => format!("at {}", event.trim()),
            Self::DayPart { part } => format!("at {}", part.trim()),
            Self::Presence { state } => format!("when room turns {}", state.trim()),
            Self::MusicStops => "when music stops".to_string(),
            Self::BatteryOk => "when battery recovers".to_string(),
            Self::AmbientChanged { on: true } => "when ambient turns on".to_string(),
            Self::AmbientChanged { on: false } => "when ambient turns off".to_string(),
            Self::ShowStarts => "when a show starts".to_string(),
        }
    }

    /// True when `event` matches this end trigger.
    #[must_use]
    pub fn matches(&self, event: &RuleEvent) -> bool {
        match (self, event) {
            (Self::RoomActive, RuleEvent::RoomActive)
            | (Self::ShowStarts, RuleEvent::CueGo { .. })
            | (Self::MusicStops, RuleEvent::MusicChanged { playing: false, .. }) => true,
            (Self::SunEvent { event: want }, RuleEvent::SunEvent { event: hit })
            | (Self::DayPart { part: want }, RuleEvent::DayPart { part: hit })
            | (Self::Presence { state: want }, RuleEvent::Presence { state: hit }) => {
                want.trim().eq_ignore_ascii_case(hit.trim())
            }
            (
                Self::BatteryOk,
                RuleEvent::BatteryLow {
                    charging, percent, ..
                },
            ) => *charging || *percent > 20,
            (Self::AmbientChanged { on: want }, RuleEvent::AmbientChanged { on }) => want == on,
            _ => false,
        }
    }
}

impl RuleEnd {
    /// Plain-English summary for rule cards and editors.
    #[must_use]
    pub fn summary(&self, trigger: Option<&RuleTrigger>) -> String {
        match self {
            Self::Never => "Keep changes".to_string(),
            Self::While => while_summary(trigger),
            Self::ForMinutes { minutes } => format!("Ends after {minutes} min"),
            Self::UntilEvent { event } => format!("Ends {}", event.summary()),
        }
    }

    /// True when `event` ends a rule triggered by `trigger`.
    #[must_use]
    pub fn ends_on_event(&self, trigger: &RuleTrigger, event: &RuleEvent) -> bool {
        match self {
            Self::Never | Self::ForMinutes { .. } => false,
            Self::UntilEvent { event: end_ev } => end_ev.matches(event),
            Self::While => while_ends_on_event(trigger, event),
        }
    }
}

fn while_summary(trigger: Option<&RuleTrigger>) -> String {
    match trigger {
        Some(RuleTrigger::RoomEmpty { .. }) => "Ends when someone comes in".to_string(),
        Some(RuleTrigger::SunEvent { event }) => {
            if event.trim().eq_ignore_ascii_case("sunset") {
                "Ends at sunrise".to_string()
            } else {
                "Ends at sunset".to_string()
            }
        }
        Some(RuleTrigger::DayPart { part }) => format!("Ends when {} ends", part.trim()),
        Some(RuleTrigger::CameraZone { .. }) => "Ends when leaving zone".to_string(),
        Some(RuleTrigger::MusicChanged {
            playing: Some(false),
            ..
        }) => "Ends when music starts".to_string(),
        Some(RuleTrigger::MusicChanged { .. }) => "Ends when music stops".to_string(),
        Some(RuleTrigger::BatteryLow { .. }) => "Ends when battery recovers".to_string(),
        Some(RuleTrigger::AmbientChanged { on: true }) => "Ends when ambient turns off".to_string(),
        Some(RuleTrigger::AmbientChanged { on: false }) => "Ends when ambient turns on".to_string(),
        Some(RuleTrigger::Presence { state }) => format!("Ends when room leaves {}", state.trim()),
        _ => "Ends when condition clears".to_string(),
    }
}

fn while_ends_on_event(trigger: &RuleTrigger, event: &RuleEvent) -> bool {
    match (trigger, event) {
        (RuleTrigger::RoomEmpty { .. }, RuleEvent::RoomActive) => true,
        (RuleTrigger::SunEvent { event: start }, RuleEvent::SunEvent { event: hit })
        | (RuleTrigger::DayPart { part: start }, RuleEvent::DayPart { part: hit }) => {
            !start.trim().eq_ignore_ascii_case(hit.trim())
        }
        (RuleTrigger::AmbientChanged { on: want }, RuleEvent::AmbientChanged { on }) => want != on,
        (
            RuleTrigger::BatteryLow { threshold_pct },
            RuleEvent::BatteryLow {
                percent, charging, ..
            },
        ) => *charging || *percent > *threshold_pct,
        (
            RuleTrigger::MusicChanged { playing, song },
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
            !(play_ok && song_ok)
        }
        (RuleTrigger::Presence { state }, RuleEvent::Presence { state: hit }) => {
            let s = state.trim();
            !s.is_empty() && s != "*" && !s.eq_ignore_ascii_case(hit.trim())
        }
        _ => false,
    }
}

/// Whether a rule evaluates active state/time windows on startup and wake from sleep/blackout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatchUpPolicy {
    /// Evaluate once on startup or wake if the rule's window/state currently holds.
    #[default]
    OnStartAndWake,
    /// Only fire on live edge transitions.
    Never,
}

impl CatchUpPolicy {
    /// Plain-English summary for rule cards.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::OnStartAndWake => "Catch up on start/wake",
            Self::Never => "No catch-up on start/wake",
        }
    }
}

/// Optional condition (`IF ...`) or lifecycle rule attached to an automation [`Rule`].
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
    /// Lifecycle end behavior for reverting this rule's changes.
    Until {
        /// When the rule's changes end and revert.
        end: RuleEnd,
    },
    /// Startup/wake catch-up behavior override.
    CatchUp {
        /// Whether this rule evaluates active state windows on start/wake.
        policy: CatchUpPolicy,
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
            Self::Until { .. } | Self::CatchUp { .. } => true,
        }
    }

    /// True for gating `AND IF` conditions (false for lifecycle `Until` / `CatchUp` metadata).
    #[must_use]
    pub const fn is_gate(&self) -> bool {
        !matches!(self, Self::Until { .. } | Self::CatchUp { .. })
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
            Self::Until { end } => end.summary(None),
            Self::CatchUp { policy } => policy.summary().to_string(),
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

impl RuleAction {
    /// True when this action changes persistent room/show state that can be reverted or caught up.
    #[must_use]
    pub const fn changes_room_state(&self) -> bool {
        matches!(
            self,
            Self::Ambient { .. }
                | Self::AmbientPreset { .. }
                | Self::LampMode { .. }
                | Self::StylePack { .. }
                | Self::ShowSurface { .. }
                | Self::AmbientPieceVisible { .. }
                | Self::Blackout { .. }
                | Self::Param { .. }
        )
    }
}

impl Rule {
    /// Configured end/revert policy for this rule (`RuleEnd::Never` by default).
    #[must_use]
    pub fn end_policy(&self) -> RuleEnd {
        self.conditions
            .iter()
            .find_map(|c| match c {
                RuleCondition::Until { end } => Some(end.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Sets the end/revert policy (`RuleEnd::Never` removes any `Until` entry cleanly).
    pub fn set_end_policy(&mut self, end: RuleEnd) {
        self.conditions
            .retain(|c| !matches!(c, RuleCondition::Until { .. }));
        if end != RuleEnd::Never {
            self.conditions.push(RuleCondition::Until { end });
        }
    }

    /// Contextual plain-English end summary using this rule's trigger.
    #[must_use]
    pub fn end_summary(&self) -> String {
        self.end_policy().summary(Some(&self.trigger))
    }

    /// Configured catch-up policy override, or the default for this rule.
    #[must_use]
    pub fn catch_up_policy(&self) -> CatchUpPolicy {
        if let Some(p) = self.conditions.iter().find_map(|c| match c {
            RuleCondition::CatchUp { policy } => Some(*policy),
            _ => None,
        }) {
            return p;
        }
        if self.should_catch_up_by_default() {
            CatchUpPolicy::OnStartAndWake
        } else {
            CatchUpPolicy::Never
        }
    }

    fn should_catch_up_by_default(&self) -> bool {
        if !trigger_supports_catch_up(&self.trigger) {
            return false;
        }
        self.end_policy() != RuleEnd::Never
            || has_window_condition(&self.conditions)
            || self.actions.iter().any(RuleAction::changes_room_state)
    }

    /// Sets the catch-up policy override cleanly (omitting default entries when unchanged).
    pub fn set_catch_up_policy(&mut self, policy: CatchUpPolicy) {
        self.conditions
            .retain(|c| !matches!(c, RuleCondition::CatchUp { .. }));
        let default_on = self.should_catch_up_by_default();
        let want_on = policy == CatchUpPolicy::OnStartAndWake;
        if want_on != default_on {
            self.conditions.push(RuleCondition::CatchUp { policy });
        }
    }

    /// True when this rule should evaluate active state/time windows on startup and wake.
    #[must_use]
    pub fn should_catch_up(&self) -> bool {
        self.enabled
            && !self.actions.is_empty()
            && self.catch_up_policy() == CatchUpPolicy::OnStartAndWake
            && (trigger_supports_catch_up(&self.trigger) || has_window_condition(&self.conditions))
    }
}

/// Live room snapshot used to evaluate whether a catch-up rule's trigger state currently holds.
#[derive(Debug, Clone, Default)]
pub struct RuleStateSnapshot {
    /// Rule condition context (`hour`, `ambient_on`, `show_running`, `sun_up`).
    pub ctx: RuleContext,
    /// Current named day part (`"dawn"`..`"night"`).
    pub day_part: Option<String>,
    /// Current room quiet duration in whole minutes.
    pub quiet_minutes: u32,
    /// Latest `(percent, charging)` battery reading if known.
    pub battery: Option<(u8, bool)>,
    /// Whether music is playing and the current song label.
    pub music: (bool, String),
    /// Current presence state name (`"active"`, `"greeting"`, `"resting"`, `"dark"`).
    pub presence_state: Option<String>,
    /// Camera zones currently occupied.
    pub active_zones: Vec<String>,
}

/// True when `trigger` describes an ongoing state/window that currently holds in `snap`.
#[must_use]
pub fn trigger_holds_now(trigger: &RuleTrigger, snap: &RuleStateSnapshot) -> bool {
    match trigger {
        RuleTrigger::SunEvent { event } => match event.trim().to_ascii_lowercase().as_str() {
            "sunset" => !snap.ctx.sun_up,
            "sunrise" => snap.ctx.sun_up,
            _ => false,
        },
        RuleTrigger::DayPart { part } => snap
            .day_part
            .as_deref()
            .is_some_and(|cur| cur.eq_ignore_ascii_case(part.trim())),
        RuleTrigger::RoomEmpty { minutes } => snap.quiet_minutes >= *minutes,
        RuleTrigger::BatteryLow { threshold_pct } => snap
            .battery
            .is_some_and(|(pct, charging)| !charging && pct <= *threshold_pct),
        RuleTrigger::MusicChanged { playing, song } => {
            let play_ok = playing.is_some_and(|want| want == snap.music.0);
            let song_ok = song.trim().is_empty()
                || snap
                    .music
                    .1
                    .to_ascii_lowercase()
                    .contains(&song.trim().to_ascii_lowercase());
            play_ok && song_ok
        }
        RuleTrigger::AmbientChanged { on } => snap.ctx.ambient_on == *on,
        RuleTrigger::Presence { state } => {
            let needle = state.trim();
            !needle.is_empty()
                && needle != "*"
                && snap
                    .presence_state
                    .as_deref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(needle))
        }
        RuleTrigger::CameraZone { zone } => {
            let needle = zone.trim();
            if needle.is_empty() || needle == "*" {
                !snap.active_zones.is_empty()
            } else {
                snap.active_zones
                    .iter()
                    .any(|z| z.eq_ignore_ascii_case(needle))
            }
        }
        _ => false,
    }
}

/// True when `trigger` is a state/window trigger that supports catch-up on start/wake.
#[must_use]
pub fn trigger_supports_catch_up(trigger: &RuleTrigger) -> bool {
    matches!(
        trigger,
        RuleTrigger::SunEvent { .. }
            | RuleTrigger::DayPart { .. }
            | RuleTrigger::RoomEmpty { .. }
            | RuleTrigger::BatteryLow { .. }
            | RuleTrigger::MusicChanged {
                playing: Some(_),
                ..
            }
            | RuleTrigger::AmbientChanged { .. }
            | RuleTrigger::Presence { .. }
            | RuleTrigger::CameraZone { .. }
    )
}

/// Returns true when any condition in `conditions` is `TimeBetween` or `SunIs`.
#[must_use]
pub fn has_window_condition(conditions: &[RuleCondition]) -> bool {
    conditions.iter().any(|c| {
        matches!(
            c,
            RuleCondition::TimeBetween { .. } | RuleCondition::SunIs { .. }
        )
    })
}

/// A reversible state target controlled by a rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HeldTarget {
    /// Global `/show/blackout`.
    Blackout,
    /// Ambient visibility (`/ambient/on`).
    AmbientOn,
    /// Controller Room Lamp priority mode.
    LampMode,
    /// Scene-level ambient style pack (`/ambient/style_pack`).
    StylePack,
    /// Surface visibility (`/surface/<id>/visible`).
    SurfaceVisible {
        /// Surface id.
        surface: String,
    },
    /// Ambient piece visibility (`/ambient/piece/<id>/visible`).
    PieceVisible {
        /// Piece id.
        piece: String,
    },
    /// Arbitrary OSC parameter address.
    Param {
        /// Parameter address.
        address: String,
    },
    /// Full ambient preset snapshot (pieces + owned sources + lamp).
    AmbientSnapshot,
}

/// Captured ambient scene and lamp state for restoring `AmbientPreset`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmbientHoldSnapshot {
    /// Ambient scene state.
    pub ambient: Ambient,
    /// `OWN_SOURCE` entries referenced by `ambient.pieces`.
    #[serde(default)]
    pub owned_sources: Vec<Source>,
    /// Room lamp ambient mode.
    pub ambient_lamp: AmbientLampMode,
    /// Room lamp ambient RGB.
    pub ambient_rgb: [u8; 3],
    /// Controller lamp priority mode.
    pub lamp_mode: LampMode,
}

impl AmbientHoldSnapshot {
    /// Captures the current ambient scene and lamp state from `project`.
    #[must_use]
    pub fn capture(project: &Project) -> Self {
        Self {
            ambient: project.ambient.clone(),
            owned_sources: project
                .sources
                .iter()
                .filter(|s| s.id.starts_with(OWN_SOURCE))
                .cloned()
                .collect(),
            ambient_lamp: project.game.lightbar.ambient_lamp,
            ambient_rgb: project.game.lightbar.ambient_rgb,
            lamp_mode: project.game.lightbar.lamp_mode,
        }
    }
}

/// Snapshot value of a [`HeldTarget`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HeldValue {
    /// Boolean value (blackout, ambient on, surface/piece visible).
    Bool {
        /// Stored flag.
        value: bool,
    },
    /// Controller lamp mode.
    LampMode {
        /// Stored mode.
        mode: LampMode,
    },
    /// Optional scene style pack.
    StylePack {
        /// Stored style pack.
        pack: Option<StylePack>,
    },
    /// Parameter value.
    Param {
        /// Stored parameter value.
        value: ParamValue,
    },
    /// Full ambient scene snapshot.
    AmbientSnapshot {
        /// Stored snapshot.
        snapshot: Box<AmbientHoldSnapshot>,
    },
}

/// One target changed by an active rule, with the value before and the value applied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeldChange {
    /// Target changed.
    pub target: HeldTarget,
    /// Value before this rule started (or value of the underlying active rule).
    pub before: HeldValue,
    /// Value this rule applied.
    pub applied: HeldValue,
}

/// Active hold record for one rule whose changes should revert when it ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveHold {
    /// Owning rule id.
    pub rule_id: String,
    /// Monotonic start sequence (higher = started later, wins overlaps).
    pub seq: u64,
    /// Session clock seconds when the rule started holding.
    pub started_at: f64,
    /// Optional session clock deadline (`ForMinutes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<f64>,
    /// Optional UTC epoch seconds deadline for surviving sleep/restart (`ForMinutes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_utc: Option<f64>,
    /// End policy copied from the rule.
    pub end_policy: RuleEnd,
    /// Trigger copied from the rule.
    pub trigger: RuleTrigger,
    /// Captured before/applied pairs for each target modified.
    #[serde(default)]
    pub changes: Vec<HeldChange>,
}

/// Registry of active rule holds with LIFO overlap resolution and manual-change safety.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeldRegistry {
    next_seq: u64,
    /// Currently active rule holds, in ascending `seq` order.
    pub holds: Vec<ActiveHold>,
    /// True when the current blackout was turned on by a rule (and not overridden by hand).
    pub rule_blackout: bool,
}

impl HeldRegistry {
    /// True when nothing is held and `rule_blackout` is false.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.holds.is_empty() && !self.rule_blackout
    }

    /// True when `rule_id` currently holds one or more changes.
    #[must_use]
    pub fn is_holding(&self, rule_id: &str) -> bool {
        self.holds.iter().any(|h| h.rule_id == rule_id)
    }

    /// Records or refreshes an active hold for `rule_id`.
    ///
    /// If `rule_id` is already holding a target, its original `before` value is preserved while
    /// `applied` and deadlines are updated.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_or_refresh(
        &mut self,
        rule_id: &str,
        started_at: f64,
        expires_at: Option<f64>,
        expires_utc: Option<f64>,
        end_policy: RuleEnd,
        trigger: RuleTrigger,
        new_changes: Vec<HeldChange>,
    ) {
        if let Some(existing) = self.holds.iter_mut().find(|h| h.rule_id == rule_id) {
            existing.expires_at = expires_at;
            existing.expires_utc = expires_utc;
            existing.end_policy = end_policy;
            existing.trigger = trigger;
            for ch in new_changes {
                if let Some(slot) = existing.changes.iter_mut().find(|c| c.target == ch.target) {
                    slot.applied = ch.applied;
                } else {
                    existing.changes.push(ch);
                }
            }
            return;
        }
        self.next_seq = self.next_seq.saturating_add(1);
        self.holds.push(ActiveHold {
            rule_id: rule_id.to_string(),
            seq: self.next_seq,
            started_at,
            expires_at,
            expires_utc,
            end_policy,
            trigger,
            changes: new_changes,
        });
    }

    /// Ends `rule_id` and returns `(target, before_value, expected_applied_value)` for every
    /// target where `rule_id` is currently the topmost holder.
    ///
    /// If a newer rule sits above `rule_id` on the same target, `rule_id`'s `before` value is
    /// handed up to that newer rule so the older value still returns when the newer rule ends.
    pub fn end_rule(&mut self, rule_id: &str) -> Vec<(HeldTarget, HeldValue, HeldValue)> {
        let Some(pos) = self.holds.iter().position(|h| h.rule_id == rule_id) else {
            return Vec::new();
        };
        let ended = self.holds.remove(pos);
        let mut to_restore = Vec::new();
        for ch in ended.changes {
            let above = self
                .holds
                .iter_mut()
                .skip(pos)
                .find_map(|h| h.changes.iter_mut().find(|c| c.target == ch.target));
            if let Some(next_holder) = above {
                next_holder.before = ch.before;
            } else {
                to_restore.push((ch.target, ch.before, ch.applied));
            }
        }
        to_restore
    }

    /// Drops held ownership for `target` across all rules (called when a person changes `target`
    /// manually so ending rules never overwrite the user's change).
    pub fn invalidate_target(&mut self, target: &HeldTarget) {
        if *target == HeldTarget::Blackout {
            self.rule_blackout = false;
        }
        for hold in &mut self.holds {
            hold.changes.retain(|c| &c.target != target);
        }
        self.holds.retain(|h| !h.changes.is_empty());
    }

    /// Ids of rules whose duration (`expires_at` / `expires_utc`) has elapsed.
    #[must_use]
    pub fn expired_rules(&self, now_s: f64, utc_s: Option<f64>) -> Vec<String> {
        self.holds
            .iter()
            .filter(|h| {
                h.expires_at.is_some_and(|t| now_s >= t)
                    || utc_s.is_some_and(|u| h.expires_utc.is_some_and(|d| u >= d))
            })
            .map(|h| h.rule_id.clone())
            .collect()
    }

    /// Ids of rules whose end policy is triggered by `event`.
    #[must_use]
    pub fn rules_ending_on_event(&self, event: &RuleEvent) -> Vec<String> {
        self.holds
            .iter()
            .filter(|h| h.end_policy.ends_on_event(&h.trigger, event))
            .map(|h| h.rule_id.clone())
            .collect()
    }
}

/// Reads persisted [`HeldRegistry`] from `project.extra`, returning empty when absent.
#[must_use]
pub fn read_held(project: &Project) -> HeldRegistry {
    project
        .extra
        .get(RULES_HELD_EXTRA_KEY)
        .and_then(|v| v.clone().try_into().ok())
        .unwrap_or_default()
}

/// Writes `held` into `project.extra` (removing the key cleanly when empty).
pub fn write_held(project: &mut Project, held: &HeldRegistry) {
    if held.is_empty() {
        project.extra.remove(RULES_HELD_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(held) {
        project.extra.insert(RULES_HELD_EXTRA_KEY.into(), v);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    fn change(target: HeldTarget, before: bool, applied: bool) -> HeldChange {
        HeldChange {
            target,
            before: HeldValue::Bool { value: before },
            applied: HeldValue::Bool { value: applied },
        }
    }

    #[test]
    fn overlapping_rules_restore_lifo_and_out_of_order_cleanly() {
        let mut reg = HeldRegistry::default();
        // Rule A sets blackout true (was false), then Rule B sets blackout true (was true).
        reg.begin_or_refresh(
            "a",
            1.0,
            None,
            None,
            RuleEnd::While,
            RuleTrigger::RoomEmpty { minutes: 60 },
            vec![change(HeldTarget::Blackout, false, true)],
        );
        reg.begin_or_refresh(
            "b",
            2.0,
            Some(62.0),
            None,
            RuleEnd::ForMinutes { minutes: 1 },
            RuleTrigger::WifiLost,
            vec![change(HeldTarget::Blackout, true, true)],
        );
        // Ending B first returns A's value (true), then ending A returns false.
        let rest_b = reg.end_rule("b");
        assert_eq!(rest_b.len(), 1);
        assert_eq!(rest_b[0].1, HeldValue::Bool { value: true });
        let rest_a = reg.end_rule("a");
        assert_eq!(rest_a.len(), 1);
        assert_eq!(rest_a[0].1, HeldValue::Bool { value: false });

        // Out-of-order: A ends while B is still active -> nothing restored yet, B inherits false.
        reg.begin_or_refresh(
            "a",
            10.0,
            None,
            None,
            RuleEnd::While,
            RuleTrigger::RoomEmpty { minutes: 60 },
            vec![change(HeldTarget::Blackout, false, true)],
        );
        reg.begin_or_refresh(
            "b",
            11.0,
            Some(71.0),
            None,
            RuleEnd::ForMinutes { minutes: 1 },
            RuleTrigger::WifiLost,
            vec![change(HeldTarget::Blackout, true, true)],
        );
        assert!(reg.end_rule("a").is_empty());
        let rest_b2 = reg.end_rule("b");
        assert_eq!(rest_b2.len(), 1);
        assert_eq!(rest_b2[0].1, HeldValue::Bool { value: false });
    }

    #[test]
    fn manual_override_invalidates_hold_and_held_round_trips_in_project_extra() {
        let mut reg = HeldRegistry {
            rule_blackout: true,
            ..Default::default()
        };
        reg.begin_or_refresh(
            "a",
            1.0,
            None,
            None,
            RuleEnd::While,
            RuleTrigger::RoomEmpty { minutes: 60 },
            vec![change(HeldTarget::Blackout, false, true)],
        );
        let mut p = demo_project();
        write_held(&mut p, &reg);
        let loaded = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(read_held(&loaded), reg);

        reg.invalidate_target(&HeldTarget::Blackout);
        assert!(!reg.rule_blackout);
        assert!(reg.end_rule("a").is_empty());
        write_held(&mut p, &reg);
        assert!(read_held(&p).is_empty());
    }
}
