//! Evening wind-down and projector-friendly sleep configuration.

use serde::{Deserialize, Serialize};

/// Default smooth transition ramp into and out of scheduled wind-down (minutes).
pub const DEFAULT_RAMP_MINUTES: u32 = 30;
/// Minimum allowed peak luminance ceiling (`0.05..=1.0`).
pub const MIN_LUMINANCE_CAP: f32 = 0.05;

/// Projector-friendly warm-amber shift, peak glare clamp, and stillness sleep settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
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
    /// *Movement wakes the room at night*: somebody moving in a room that sleeps in its night
    /// hours gets a dim Path Light. Off, the room stays dark. Never the whole wall.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub movement_wakes: bool,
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
            movement_wakes: false,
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
            movement_wakes: self.movement_wakes,
        }
    }

    /// True at local `hour` inside the night's hours, from `start_hour` to `end_hour`, whether
    /// or not the schedule dims the room then: when a room that fell asleep stays asleep.
    #[must_use]
    pub fn in_night_hours(&self, hour: f64) -> bool {
        self.hours_to_morning(hour).is_some()
    }

    /// Hours from local `hour` to the morning (`end_hour`), `None` outside the night's hours.
    #[must_use]
    pub fn hours_to_morning(&self, hour: f64) -> Option<f64> {
        if !hour.is_finite() {
            return None;
        }
        let s = self.sanitised();
        let (start, end) = (f64::from(s.start_hour), f64::from(s.end_hour));
        let span = (end - start).rem_euclid(24.0);
        let elapsed = (hour.rem_euclid(24.0) - start).rem_euclid(24.0);
        (elapsed < span).then_some(span - elapsed)
    }

    /// Hours from local `hour` until a room asleep in the night gets up: the morning
    /// ([`Self::hours_to_morning`]) or `wake`, the hour somebody set to be woken at, whichever
    /// comes first. `None` outside the night's hours, and once `wake` has passed in this night:
    /// for whoever set it the night is over.
    #[must_use]
    pub fn hours_to_waking(&self, hour: f64, wake: Option<f64>) -> Option<f64> {
        let left = self.hours_to_morning(hour)?;
        let Some(wake) = wake.filter(|w| w.is_finite()) else {
            return Some(left);
        };
        let s = self.sanitised();
        let night = (f64::from(s.end_hour) - f64::from(s.start_hour)).rem_euclid(24.0);
        let since = (hour - wake).rem_euclid(24.0);
        (since > night - left).then_some(left.min(24.0 - since))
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
            movement_wakes: true,
        };
        let toml_text = toml::to_string_pretty(&p).unwrap();
        let parsed: Project = toml::from_str(&toml_text).unwrap();
        assert_eq!(parsed.night_mode, p.night_mode);
        assert!(toml_text.contains("movement_wakes = true"));
    }

    #[test]
    fn the_night_has_hours_and_a_morning_whether_or_not_it_dims() {
        let cfg = NightModeConfig::default();
        assert!(!cfg.movement_wakes, "movement leaves a sleeping room dark");
        assert!(!toml::to_string(&cfg).unwrap().contains("movement_wakes"));
        assert!(cfg.in_night_hours(23.0) && cfg.in_night_hours(3.0));
        assert!(cfg.in_night_hours(21.0) && !cfg.in_night_hours(7.0));
        assert!(!cfg.in_night_hours(14.0) && !cfg.in_night_hours(f64::NAN));
        assert_eq!(cfg.hours_to_morning(3.0), Some(4.0));
        assert_eq!(cfg.hours_to_morning(23.5), Some(7.5));
        assert_eq!(cfg.hours_to_morning(12.0), None);
        let never = NightModeConfig {
            start_hour: 7,
            ..Default::default()
        };
        assert!(!never.in_night_hours(3.0), "no hours, no night");
    }

    #[test]
    fn a_room_asleep_gets_up_in_the_morning_or_at_the_wake_time_if_that_is_sooner() {
        let cfg = NightModeConfig::default();
        assert_eq!(cfg.hours_to_waking(3.0, None), Some(4.0));
        assert_eq!(cfg.hours_to_waking(3.0, Some(5.5)), Some(2.5));
        assert_eq!(cfg.hours_to_waking(23.0, Some(5.5)), Some(6.5));
        assert_eq!(cfg.hours_to_waking(3.0, Some(8.0)), Some(4.0), "later");
        assert_eq!(cfg.hours_to_waking(5.5, Some(5.5)), None, "it is time");
        assert_eq!(cfg.hours_to_waking(6.5, Some(5.5)), None, "and has been");
        assert_eq!(cfg.hours_to_waking(12.0, Some(5.5)), None, "by day");
        assert_eq!(cfg.hours_to_waking(3.0, Some(f64::NAN)), Some(4.0));
    }
}
