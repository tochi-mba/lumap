//! Evening wind-down and projector-friendly sleep configuration.

use serde::{Deserialize, Serialize};

/// Default smooth transition ramp into and out of scheduled wind-down (minutes).
pub const DEFAULT_RAMP_MINUTES: u32 = 30;
/// Minimum allowed peak luminance ceiling (`0.05..=1.0`).
pub const MIN_LUMINANCE_CAP: f32 = 0.05;

/// Projector-friendly warm-amber shift, peak glare clamp, and stillness sleep settings.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NightModeConfig {
    /// Manual override enabling Evening Wind-Down immediately.
    #[serde(default)]
    pub enabled: bool,
    /// Enable automatic schedule between `start_hour` and `end_hour`.
    #[serde(default)]
    pub schedule_enabled: bool,
    /// Local hour (`0..=23`) when wind-down ramp begins.
    #[serde(default = "default_start_hour")]
    pub start_hour: u8,
    /// Local hour (`0..=23`) when sleep blackout ends/resets in morning.
    #[serde(default = "default_end_hour")]
    pub end_hour: u8,
    /// Warm amber tint strength (`0.0` = neutral, `1.0` = full deep amber).
    #[serde(default = "default_warmth")]
    pub warmth: f32,
    /// Hard peak luminance ceiling (`0.05..=1.0`), preventing `#FFFFFF` wall glare.
    #[serde(default = "default_max_luma")]
    pub max_luminance: f32,
    /// Auto-sleep blackout after sustained stillness in bedroom (`0` = disabled).
    #[serde(default)]
    pub sleep_after_minutes: u32,
    /// Keep a subtle low-glare orientation sliver when asleep instead of full 0% black.
    #[serde(default)]
    pub orientation_sliver: bool,
    /// Smooth interpolation ramp duration in minutes at schedule start and end.
    #[serde(
        default = "default_ramp_minutes",
        skip_serializing_if = "is_default_ramp_minutes"
    )]
    pub ramp_minutes: u32,
    /// When the room is kept quiet: nothing bright, nothing loud ([`crate::quiet`]).
    #[serde(default, skip_serializing_if = "crate::quiet::QuietHours::is_default")]
    pub quiet: crate::quiet::QuietHours,
    /// Allow movement at night to turn on a dim bedside path light (never the full Greeting).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub movement_wakes_at_night: bool,
    /// Camera zone IDs marked as bed zones (matched by configured kind, never English name).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bed_zones: Vec<String>,
}

fn default_start_hour() -> u8 {
    21
}
fn default_end_hour() -> u8 {
    7
}
fn default_warmth() -> f32 {
    0.75
}
fn default_max_luma() -> f32 {
    0.55
}
fn default_ramp_minutes() -> u32 {
    DEFAULT_RAMP_MINUTES
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_ramp_minutes(v: &u32) -> bool {
    *v == DEFAULT_RAMP_MINUTES
}

impl Default for NightModeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            schedule_enabled: false,
            start_hour: default_start_hour(),
            end_hour: default_end_hour(),
            warmth: default_warmth(),
            max_luminance: default_max_luma(),
            sleep_after_minutes: 0,
            orientation_sliver: false,
            ramp_minutes: default_ramp_minutes(),
            quiet: crate::quiet::QuietHours::default(),
            movement_wakes_at_night: false,
            bed_zones: Vec::new(),
        }
    }
}

/// Effective interpolated night rendering state at a moment in time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightAppearance {
    /// Interpolated wind-down strength (`0.0` = inactive, `1.0` = full).
    pub mix: f32,
    /// Effective warm-amber strength (`0.0..=1.0`, `0.0` when inactive).
    pub warmth: f32,
    /// Effective peak luminance ceiling (`1.0` when inactive, down to `max_luminance` at full mix).
    pub max_luminance: f32,
    /// Multiplier slowing crossfades when night wind-down is active to suppress jarring snaps.
    pub transition_slowdown: f32,
}

impl Default for NightAppearance {
    fn default() -> Self {
        Self::INACTIVE
    }
}

impl NightAppearance {
    /// Completely neutral daytime state (guarantees bit-identical golden rendering).
    pub const INACTIVE: Self = Self {
        mix: 0.0,
        warmth: 0.0,
        max_luminance: 1.0,
        transition_slowdown: 1.0,
    };

    /// True when wind-down is visibly shifting colour or brightness.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.mix > 1e-6 && (self.warmth > 1e-6 || self.max_luminance < 1.0 - 1e-6)
    }
}

fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl NightModeConfig {
    /// True when at default inactive settings so project TOML stays concise.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Returns a copy with hours, warmth, luminance cap, and ramp duration clamped to valid bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let warmth = if self.warmth.is_finite() {
            self.warmth.clamp(0.0, 1.0)
        } else {
            default_warmth()
        };
        let max_luminance = if self.max_luminance.is_finite() {
            self.max_luminance.clamp(MIN_LUMINANCE_CAP, 1.0)
        } else {
            default_max_luma()
        };
        Self {
            enabled: self.enabled,
            schedule_enabled: self.schedule_enabled,
            start_hour: self.start_hour.min(23),
            end_hour: self.end_hour.min(23),
            warmth,
            max_luminance,
            sleep_after_minutes: self.sleep_after_minutes.min(1440),
            orientation_sliver: self.orientation_sliver,
            ramp_minutes: self.ramp_minutes.min(180),
            quiet: self.quiet.sanitised(),
            movement_wakes_at_night: self.movement_wakes_at_night,
            bed_zones: self
                .bed_zones
                .iter()
                .map(|z| z.trim().to_string())
                .filter(|z| !z.is_empty())
                .collect(),
        }
    }

    /// True when `zone_id` is explicitly configured as a bed zone (by kind list, not name).
    #[must_use]
    pub fn is_bed_zone(&self, zone_id: &str) -> bool {
        let needle = zone_id.trim();
        !needle.is_empty() && self.bed_zones.iter().any(|z| z.trim() == needle)
    }

    /// True when local `hour` falls inside `[start_hour, end_hour)` (wrapping midnight).
    #[must_use]
    pub fn hour_in_sleep_window(&self, hour: f64) -> bool {
        if !hour.is_finite() {
            return false;
        }
        let s = self.sanitised();
        let h = hour.rem_euclid(24.0);
        let start = f64::from(s.start_hour);
        let end = f64::from(s.end_hour);
        let span = (end - start).rem_euclid(24.0);
        if span <= 1e-9 {
            return false;
        }
        (h - start).rem_euclid(24.0) < span
    }

    /// Smoothly interpolated wind-down strength (`0.0..=1.0`) at local `hour` (`0.0..24.0`).
    ///
    /// Manual `enabled` returns `1.0`. Otherwise, when `schedule_enabled` is true, ramps smoothly
    /// in over `ramp_minutes` starting at `start_hour` and smoothly out ending at `end_hour`.
    #[must_use]
    pub fn schedule_mix(&self, hour: Option<f64>) -> f32 {
        if self.enabled {
            return 1.0;
        }
        if !self.schedule_enabled {
            return 0.0;
        }
        let Some(raw_hour) = hour.filter(|h| h.is_finite()) else {
            return 0.0;
        };
        let s = self.sanitised();
        let h = raw_hour.rem_euclid(24.0);
        let start = f64::from(s.start_hour);
        let end = f64::from(s.end_hour);
        let span = (end - start).rem_euclid(24.0);
        if span <= 1e-9 {
            return 0.0;
        }
        let elapsed = (h - start).rem_euclid(24.0);
        if elapsed >= span {
            return 0.0;
        }
        let ramp = (f64::from(s.ramp_minutes) / 60.0).min(span * 0.5);
        if ramp <= 1e-9 {
            return 1.0;
        }
        if elapsed < ramp {
            smoothstep(elapsed / ramp) as f32
        } else if elapsed > span - ramp {
            smoothstep((span - elapsed) / ramp) as f32
        } else {
            1.0
        }
    }

    /// Effective rendering appearance at local `hour` (`None` if wall clock is unavailable).
    #[must_use]
    pub fn appearance(&self, hour: Option<f64>) -> NightAppearance {
        let mix = self.schedule_mix(hour).clamp(0.0, 1.0);
        if mix <= 1e-6 {
            return NightAppearance::INACTIVE;
        }
        let s = self.sanitised();
        NightAppearance {
            mix,
            warmth: s.warmth * mix,
            max_luminance: 1.0 - (1.0 - s.max_luminance) * mix,
            transition_slowdown: 1.0 + 1.5 * mix,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::{demo_project, Project};

    #[test]
    fn default_night_mode_is_inactive_and_omitted_from_toml() {
        let p = demo_project();
        let text = toml::to_string_pretty(&p).unwrap();
        assert!(!text.contains("[night_mode]"));
        assert!(!p.night_mode.appearance(Some(23.0)).is_active());
    }

    #[test]
    fn schedule_interpolates_smoothly_across_midnight_and_ramps() {
        let cfg = NightModeConfig {
            schedule_enabled: true,
            start_hour: 21,
            end_hour: 7,
            ramp_minutes: 60,
            warmth: 0.8,
            max_luminance: 0.4,
            ..Default::default()
        };
        assert!((cfg.schedule_mix(Some(20.5)) - 0.0).abs() < 1e-6);
        assert!((cfg.schedule_mix(Some(21.0)) - 0.0).abs() < 1e-6);
        let mid_ramp_in = cfg.schedule_mix(Some(21.5));
        assert!((mid_ramp_in - 0.5).abs() < 1e-5, "got {mid_ramp_in}");
        assert!((cfg.schedule_mix(Some(22.0)) - 1.0).abs() < 1e-6);
        assert!((cfg.schedule_mix(Some(2.0)) - 1.0).abs() < 1e-6);
        let mid_ramp_out = cfg.schedule_mix(Some(6.5));
        assert!((mid_ramp_out - 0.5).abs() < 1e-5, "got {mid_ramp_out}");
        assert!((cfg.schedule_mix(Some(7.0)) - 0.0).abs() < 1e-6);
        assert!((cfg.schedule_mix(Some(14.0)) - 0.0).abs() < 1e-6);

        let app = cfg.appearance(Some(21.5));
        assert!((app.warmth - 0.4).abs() < 1e-5);
        assert!((app.max_luminance - 0.7).abs() < 1e-5);
        assert!(app.transition_slowdown > 1.5);
    }

    #[test]
    fn night_mode_round_trips_in_project_toml() {
        let mut p = demo_project();
        p.night_mode = NightModeConfig {
            enabled: true,
            schedule_enabled: true,
            start_hour: 22,
            end_hour: 6,
            warmth: 0.85,
            max_luminance: 0.35,
            sleep_after_minutes: 20,
            orientation_sliver: true,
            ramp_minutes: 45,
            quiet: crate::quiet::QuietHours::default(),
            movement_wakes_at_night: true,
            bed_zones: vec!["lit".into(), "cama".into()],
        };
        let toml_text = toml::to_string_pretty(&p).unwrap();
        let parsed: Project = toml::from_str(&toml_text).unwrap();
        assert_eq!(parsed.night_mode, p.night_mode);
    }

    #[test]
    fn defaults_unchanged_and_old_toml_loads_cleanly() {
        let old = "enabled = false\nschedule_enabled = true\nstart_hour = 22\nend_hour = 7\n";
        let cfg: NightModeConfig = toml::from_str(old).unwrap();
        assert!(!cfg.movement_wakes_at_night);
        assert!(cfg.bed_zones.is_empty());
        let def = NightModeConfig::default();
        assert!(!def.schedule_enabled);
        assert_eq!(def.sleep_after_minutes, 0);
        assert!(!def.movement_wakes_at_night);
        assert!(def.bed_zones.is_empty());
        assert!(!toml::to_string(&def)
            .unwrap()
            .contains("movement_wakes_at_night"));
        assert!(!toml::to_string(&def).unwrap().contains("bed_zones"));
    }

    #[test]
    fn bed_zone_matches_configured_kind_not_english_name() {
        let cfg = NightModeConfig {
            bed_zones: vec!["lit".into(), "cama".into()],
            ..Default::default()
        };
        assert!(cfg.is_bed_zone("lit"));
        assert!(cfg.is_bed_zone(" cama "));
        assert!(!cfg.is_bed_zone("bed"));
        assert!(!cfg.is_bed_zone("sleep"));
        assert!(!cfg.is_bed_zone(""));
        assert!(cfg.hour_in_sleep_window(3.0));
        assert!(cfg.hour_in_sleep_window(21.0));
        assert!(!cfg.hour_in_sleep_window(7.0));
        assert!(!cfg.hour_in_sleep_window(12.0));
    }
}
