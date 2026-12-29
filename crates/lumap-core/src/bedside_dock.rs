//! Bedside Nightstand Dock configuration, 60-second Path Light ramp state machine, and the
//! automatic "Night stand-up path light" rule preset.

use crate::project::Project;
use crate::rules::{Rule, RuleAction, RuleCondition, RuleEnd, RuleTrigger};
use serde::{Deserialize, Serialize};

/// Key under [`Project::extra`] storing [`NightstandDockConfig`] without bumping `SCHEMA_VERSION`.
pub const BEDSIDE_DOCK_EXTRA_KEY: &str = "bedside_dock";
/// Default Path Light duration in seconds.
pub const DEFAULT_PATH_LIGHT_DURATION_SECS: f64 = 60.0;
/// Hard maximum luminance ceiling for Path Light so night vision stays protected.
pub const MAX_PATH_LIGHT_LUMINANCE: f32 = 0.12;
/// Default Path Light luminance (`<= MAX_PATH_LIGHT_LUMINANCE`).
pub const DEFAULT_PATH_LIGHT_LUMINANCE: f32 = 0.10;
/// Default warm amber warmth (`0.0..=1.0`).
pub const DEFAULT_PATH_LIGHT_WARMTH: f32 = 0.92;
/// Smooth fade-in duration in seconds.
pub const PATH_LIGHT_FADE_IN_SECS: f64 = 1.5;
/// Smooth fade-out duration in seconds back to sleep darkness.
pub const PATH_LIGHT_FADE_OUT_SECS: f64 = 8.0;
/// Stable id for the 1-click "Night stand-up path light" rule preset.
pub const NIGHT_STANDUP_PRESET_ID: &str = "night_standup_path_light";
/// Honest guidance surfaced alongside the 1-click stand-up preset.
pub const NIGHT_STANDUP_HONEST_NOTE: &str = "In total darkness lumap cannot see you stand up without an infrared camera or a little light. The big button on the bedside phone always works.";

fn default_duration_secs() -> f64 {
    DEFAULT_PATH_LIGHT_DURATION_SECS
}

fn default_max_luminance() -> f32 {
    DEFAULT_PATH_LIGHT_LUMINANCE
}

fn default_warmth() -> f32 {
    DEFAULT_PATH_LIGHT_WARMTH
}

fn default_fade_in_secs() -> f64 {
    PATH_LIGHT_FADE_IN_SECS
}

fn default_fade_out_secs() -> f64 {
    PATH_LIGHT_FADE_OUT_SECS
}

fn default_dimmer() -> f32 {
    0.35
}

fn default_true() -> bool {
    true
}

/// Configuration for the calm 60-second floor / doorframe Path Light action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PathLightConfig {
    /// Target floor/doorframe surface ids (empty applies gentle low-glare floor/room surfaces).
    pub surfaces: Vec<String>,
    /// Total active duration in seconds (default `60.0`).
    #[serde(default = "default_duration_secs")]
    pub duration_secs: f64,
    /// Hard luminance cap (`0.01..=0.12`, default `0.10`).
    #[serde(default = "default_max_luminance")]
    pub max_luminance: f32,
    /// Warm amber strength (`0.0..=1.0`, default `0.92`).
    #[serde(default = "default_warmth")]
    pub warmth: f32,
    /// Smooth ramp-up duration in seconds (default `1.5`).
    #[serde(default = "default_fade_in_secs")]
    pub fade_in_secs: f64,
    /// Smooth ramp-down duration in seconds (default `8.0`).
    #[serde(default = "default_fade_out_secs")]
    pub fade_out_secs: f64,
}

impl Default for PathLightConfig {
    fn default() -> Self {
        Self {
            surfaces: Vec::new(),
            duration_secs: DEFAULT_PATH_LIGHT_DURATION_SECS,
            max_luminance: DEFAULT_PATH_LIGHT_LUMINANCE,
            warmth: DEFAULT_PATH_LIGHT_WARMTH,
            fade_in_secs: PATH_LIGHT_FADE_IN_SECS,
            fade_out_secs: PATH_LIGHT_FADE_OUT_SECS,
        }
    }
}

impl PathLightConfig {
    /// Clamps luminance strictly `<= 0.12` and sanitises durations and warmth.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let duration_secs = if self.duration_secs.is_finite() {
            self.duration_secs.clamp(5.0, 600.0)
        } else {
            DEFAULT_PATH_LIGHT_DURATION_SECS
        };
        let max_luminance = if self.max_luminance.is_finite() {
            self.max_luminance.clamp(0.01, MAX_PATH_LIGHT_LUMINANCE)
        } else {
            DEFAULT_PATH_LIGHT_LUMINANCE
        };
        let warmth = if self.warmth.is_finite() {
            self.warmth.clamp(0.0, 1.0)
        } else {
            DEFAULT_PATH_LIGHT_WARMTH
        };
        let fade_in_secs = if self.fade_in_secs.is_finite() {
            self.fade_in_secs.clamp(0.1, 10.0)
        } else {
            PATH_LIGHT_FADE_IN_SECS
        };
        let fade_out_secs = if self.fade_out_secs.is_finite() {
            self.fade_out_secs.clamp(0.5, 30.0)
        } else {
            PATH_LIGHT_FADE_OUT_SECS
        };
        Self {
            surfaces: self.surfaces.clone(),
            duration_secs,
            max_luminance,
            warmth,
            fade_in_secs,
            fade_out_secs,
        }
    }

    /// Warm zero-blue amber RGB scaled to `max_luminance` (`<= 0.12`).
    #[must_use]
    pub fn amber_rgb(&self) -> [f32; 3] {
        let c = self.sanitised();
        let g = 0.42 + (1.0 - c.warmth) * 0.28;
        let b = (1.0 - c.warmth) * 0.08;
        [c.max_luminance, c.max_luminance * g, c.max_luminance * b]
    }
}

/// Pure time-driven ramp, extend, and smooth fade-out state for the 60-second Path Light.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PathLightState {
    started_at: Option<f64>,
    ends_at: Option<f64>,
    config: PathLightConfig,
}

impl PathLightState {
    /// Starts or cleanly extends the Path Light at timestamp `now` without jarring snaps.
    pub fn trigger(&mut self, now: f64, cfg: &PathLightConfig) {
        let clean = cfg.sanitised();
        let current = self.level_at(now);
        self.config = clean.clone();
        if current > 1e-4 {
            // Re-triggered while already lit: preserve current ramp and extend end time smoothly.
            let frac = (current / clean.max_luminance.max(1e-4)).clamp(0.0, 1.0);
            self.started_at = Some(now - f64::from(frac) * clean.fade_in_secs);
        } else {
            self.started_at = Some(now);
        }
        self.ends_at = Some(now + clean.duration_secs);
    }

    /// Begins a smooth fade-out from `now` back to sleep darkness.
    pub fn cancel(&mut self, now: f64) {
        if self.is_active(now) {
            let fade_out = self.config.sanitised().fade_out_secs;
            self.ends_at = Some(now + fade_out);
        }
    }

    /// Current Path Light luminance in `0.0..=0.12` at timestamp `now`.
    #[must_use]
    pub fn level_at(&self, now: f64) -> f32 {
        let (Some(start), Some(end)) = (self.started_at, self.ends_at) else {
            return 0.0;
        };
        if !now.is_finite() || now < start || now >= end {
            return 0.0;
        }
        let c = self.config.sanitised();
        let elapsed = now - start;
        let remaining = end - now;
        let fade_in = if c.fade_in_secs > 1e-6 {
            (elapsed / c.fade_in_secs).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let fade_out = if c.fade_out_secs > 1e-6 {
            (remaining / c.fade_out_secs).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let env = smoothstep(fade_in).min(smoothstep(fade_out)) as f32;
        (c.max_luminance * env).clamp(0.0, MAX_PATH_LIGHT_LUMINANCE)
    }

    /// True while Path Light is visibly lit at `now`.
    #[must_use]
    pub fn is_active(&self, now: f64) -> bool {
        self.level_at(now) > 1e-4
    }

    /// Remaining seconds until Path Light returns to full sleep darkness.
    #[must_use]
    pub fn remaining_secs(&self, now: f64) -> f64 {
        match self.ends_at {
            Some(end) if now.is_finite() && end > now && self.is_active(now) => end - now,
            _ => 0.0,
        }
    }

    /// Active config.
    #[must_use]
    pub fn config(&self) -> &PathLightConfig {
        &self.config
    }
}

/// Persistent preferences for the Bedside Nightstand Dock stored in `Project::extra`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NightstandDockConfig {
    /// OLED display dimmer level (`0.05..=1.0`).
    #[serde(default = "default_dimmer")]
    pub oled_dimmer: f32,
    /// Require hold or double-tap on Blackout to prevent half-asleep accidental taps.
    #[serde(default = "default_true")]
    pub accidental_tap_guard: bool,
    /// Path Light settings triggered from the dock or stand-up automation.
    pub path_light: PathLightConfig,
}

impl Default for NightstandDockConfig {
    fn default() -> Self {
        Self {
            oled_dimmer: default_dimmer(),
            accidental_tap_guard: true,
            path_light: PathLightConfig::default(),
        }
    }
}

impl NightstandDockConfig {
    /// Clamps dock settings to valid bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let oled_dimmer = if self.oled_dimmer.is_finite() {
            self.oled_dimmer.clamp(0.05, 1.0)
        } else {
            default_dimmer()
        };
        Self {
            oled_dimmer,
            accidental_tap_guard: self.accidental_tap_guard,
            path_light: self.path_light.sanitised(),
        }
    }

    /// Loads [`NightstandDockConfig`] from `project.extra`, falling back to defaults.
    #[must_use]
    pub fn from_project_extra(project: &Project) -> Self {
        let Some(val) = project.extra.get(BEDSIDE_DOCK_EXTRA_KEY) else {
            return Self::default();
        };
        val.clone()
            .try_into::<Self>()
            .map(|c| c.sanitised())
            .unwrap_or_default()
    }

    /// Saves [`NightstandDockConfig`] into `project.extra` without bumping `SCHEMA_VERSION`.
    pub fn save_to_project_extra(&self, project: &mut Project) {
        let clean = self.sanitised();
        if let Ok(toml::Value::Table(tbl)) = toml::Value::try_from(clean) {
            project
                .extra
                .insert(BEDSIDE_DOCK_EXTRA_KEY.to_string(), toml::Value::Table(tbl));
        }
    }
}

/// 1-click "Night stand-up path light" preset bundle with honest dark-room tracking guidance.
#[derive(Debug, Clone, PartialEq)]
pub struct NightStandupPreset {
    /// Automation rule built on `CameraZone` or `Presence` with night-only conditions.
    pub rule: Rule,
    /// Honest note explaining pitch-black IR / Kinect depth vs the bedside phone button.
    pub note: &'static str,
}

/// Builds the 1-click **"Night stand-up path light"** IFTTT rule preset.
///
/// Uses `RuleTrigger::CameraZone` when `camera_zone` is non-empty, otherwise
/// `RuleTrigger::Presence { state: "greeting" }`, guarded by `SunIs { up: false }` and
/// `ShowRunning { running: false }` so standing up during daytime never triggers it.
#[must_use]
pub fn night_standup_path_light_preset(camera_zone: Option<&str>) -> NightStandupPreset {
    let trigger = match camera_zone.map(str::trim).filter(|z| !z.is_empty()) {
        Some(zone) => RuleTrigger::CameraZone {
            zone: zone.to_string(),
        },
        None => RuleTrigger::Presence {
            state: "greeting".to_string(),
        },
    };
    let rule = Rule {
        id: NIGHT_STANDUP_PRESET_ID.to_string(),
        name: "Night stand-up path light".to_string(),
        enabled: true,
        trigger,
        conditions: vec![
            RuleCondition::SunIs { up: false },
            RuleCondition::ShowRunning { running: false },
            RuleCondition::Until {
                end: RuleEnd::ForMinutes { minutes: 1 },
            },
        ],
        run_during_show: false,
        actions: vec![RuleAction::PathLight {
            duration_secs: DEFAULT_PATH_LIGHT_DURATION_SECS as f32,
            max_luminance: DEFAULT_PATH_LIGHT_LUMINANCE,
            warmth: DEFAULT_PATH_LIGHT_WARMTH,
            surfaces: Vec::new(),
        }],
        cooldown_seconds: 15.0,
    };
    NightStandupPreset {
        rule,
        note: NIGHT_STANDUP_HONEST_NOTE,
    }
}

fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn path_light_clamps_luminance_ramps_smoothly_and_extends_cleanly() {
        let cfg = PathLightConfig {
            max_luminance: 0.95,
            duration_secs: 60.0,
            ..Default::default()
        };
        let clean = cfg.sanitised();
        assert_eq!(clean.max_luminance, MAX_PATH_LIGHT_LUMINANCE);
        let rgb = clean.amber_rgb();
        assert!(rgb[0] <= MAX_PATH_LIGHT_LUMINANCE + 1e-6);
        assert!(rgb[2] < 0.01, "warm amber keeps blue ultra-low");

        let mut st = PathLightState::default();
        assert_eq!(st.level_at(10.0), 0.0);
        st.trigger(10.0, &cfg);
        // Midway through 1.5s fade-in.
        let mid_in = st.level_at(10.75);
        assert!(mid_in > 0.02 && mid_in < MAX_PATH_LIGHT_LUMINANCE);
        // Full hold at 20s.
        assert!((st.level_at(20.0) - MAX_PATH_LIGHT_LUMINANCE).abs() < 1e-5);
        // Re-trigger at 55s extends smoothly to 115s without dropping to zero.
        st.trigger(55.0, &cfg);
        assert!((st.level_at(55.0) - MAX_PATH_LIGHT_LUMINANCE).abs() < 1e-4);
        assert!(st.level_at(90.0) > 0.1);
        // Smooth 8s fade-out near end (115s).
        let mid_out = st.level_at(111.0);
        assert!(mid_out > 0.01 && mid_out < MAX_PATH_LIGHT_LUMINANCE);
        assert_eq!(st.level_at(115.0), 0.0);
    }

    #[test]
    fn standup_preset_builds_asleep_guarded_rule_with_honest_note() {
        let preset = night_standup_path_light_preset(Some("bedside"));
        assert_eq!(preset.rule.id, NIGHT_STANDUP_PRESET_ID);
        assert_eq!(preset.rule.name, "Night stand-up path light");
        assert!(matches!(
            preset.rule.trigger,
            RuleTrigger::CameraZone { ref zone } if zone == "bedside"
        ));
        assert!(preset
            .rule
            .conditions
            .contains(&RuleCondition::SunIs { up: false }));
        assert!(preset.note.contains("infrared camera"));
        assert!(preset.note.contains("bedside phone always works"));
        assert!(!preset.note.to_ascii_lowercase().contains("kinect"));
    }

    #[test]
    fn dock_config_roundtrips_in_project_extra() {
        let mut p = Project::default();
        let cfg = NightstandDockConfig {
            oled_dimmer: 0.25,
            accidental_tap_guard: false,
            path_light: PathLightConfig {
                surfaces: vec!["floor".into(), "doorframe".into()],
                max_luminance: 0.08,
                ..Default::default()
            },
        };
        cfg.save_to_project_extra(&mut p);
        assert_eq!(NightstandDockConfig::from_project_extra(&p), cfg);
    }
}
