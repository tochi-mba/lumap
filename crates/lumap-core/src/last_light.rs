//! Last Light: a light for falling asleep. By day a soft wash; in the evening a sunset that goes
//! down over the time chosen, whose last light rests on the ledges of the scan; at night black
//! but for a small amber glow; in the morning the same backwards.
//!
//! One number says where the light is, its darkness: 0 by day, 1 at night. [`plan`] works it
//! out for an hour, [`settle`] keeps it from ever moving at a jump, and [`draw`] paints it.

use crate::project::Project;
use crate::sun::SunLocation;
use serde::{Deserialize, Serialize};

pub(crate) mod address;
pub mod draw;
pub mod plan;
pub mod settle;

pub use draw::{LastLightScan, LedgeSpan, NightOver};
pub use plan::{LastLightMoment, LastLightPhase, NightPlan};
pub use settle::Settle;

/// Key under [`Project::extra`] storing [`LastLightConfig`] without bumping `SCHEMA_VERSION`.
pub const LAST_LIGHT_EXTRA_KEY: &str = "last_light";
/// Minimum sunset/sunrise transition length in minutes.
pub const MIN_TAKES_MINUTES: u32 = 5;
/// Maximum sunset/sunrise transition length in minutes.
pub const MAX_TAKES_MINUTES: u32 = 90;
/// Default sunset/sunrise transition length in minutes.
pub const DEFAULT_TAKES_MINUTES: u32 = 30;
/// Maximum night glow percentage (`0..=15`).
pub const MAX_NIGHT_GLOW_PCT: f32 = 15.0;
/// Default night glow percentage: enough to be seen above the black of a projector.
pub const DEFAULT_NIGHT_GLOW_PCT: f32 = 12.0;
/// Default room-empty minutes before sunset starts early via `presence.rs`.
pub const DEFAULT_EARLY_EMPTY_MINUTES: u32 = 30;

/// Local wall-clock time (`HH:MM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockTime {
    /// Hour (`0..=23`).
    pub hour: u8,
    /// Minute (`0..=59`).
    pub minute: u8,
}

impl Default for ClockTime {
    fn default() -> Self {
        Self {
            hour: 23,
            minute: 0,
        }
    }
}

impl ClockTime {
    /// Constructs a clamped [`ClockTime`].
    #[must_use]
    pub fn new(hour: u8, minute: u8) -> Self {
        Self {
            hour: hour.min(23),
            minute: minute.min(59),
        }
    }

    /// Returns decimal hours in `0.0..24.0`.
    #[must_use]
    pub fn decimal_hour(self) -> f64 {
        let c = self.sanitised();
        f64::from(c.hour) + f64::from(c.minute) / 60.0
    }

    /// Clamps `hour` and `minute` to valid clock bounds.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self::new(self.hour, self.minute)
    }

    /// Formats as `HH:MM`.
    #[must_use]
    pub fn format_hhmm(self) -> String {
        let c = self.sanitised();
        format!("{:02}:{:02}", c.hour, c.minute)
    }
}

/// How Last Light determines when bedtime arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Bedtime {
    /// Fixed local clock time (default `23:00`).
    Clock(ClockTime),
    /// Today's real local sunset from [`crate::sun`]: when the light starts to go down.
    RealSunset,
}

impl Default for Bedtime {
    fn default() -> Self {
        Self::Clock(ClockTime::default())
    }
}

fn default_takes_minutes() -> u32 {
    DEFAULT_TAKES_MINUTES
}

fn default_night_glow_pct() -> f32 {
    DEFAULT_NIGHT_GLOW_PCT
}

fn default_early_empty_minutes() -> u32 {
    DEFAULT_EARLY_EMPTY_MINUTES
}

fn default_night_glow_pos() -> [f32; 2] {
    [0.5, 0.90]
}

/// Settings for the Last Light scenery effect (`Bedtime`, `Takes`, `Wake me`, `Night glow`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastLightConfig {
    /// When it is dark (`23:00` by default), or the real local sunset, when it starts to go down.
    pub bedtime: Bedtime,
    /// How long it takes to go down, and to come up in the morning, in minutes (`5..=90`, default `30`).
    #[serde(default = "default_takes_minutes")]
    pub takes_minutes: u32,
    /// When the light is all the way up in the morning. `None`: it comes up slowly once the
    /// morning is well under way ([`plan`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_me: Option<ClockTime>,
    /// Residual low amber night glow percentage (`0..=15`, default `12`).
    #[serde(default = "default_night_glow_pct")]
    pub night_glow_pct: f32,
    /// Minutes of empty room from `presence.rs` that start the sunset early (default `30`).
    #[serde(default = "default_early_empty_minutes")]
    pub early_empty_minutes: u32,
    /// Normalised `[x, y]` position for the small low amber night glow (or mapped light switch).
    #[serde(default = "default_night_glow_pos")]
    pub night_glow_pos: [f32; 2],
    /// Optional geographic location for real-sunset calculations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<SunLocation>,
}

impl Default for LastLightConfig {
    fn default() -> Self {
        Self {
            bedtime: Bedtime::default(),
            takes_minutes: DEFAULT_TAKES_MINUTES,
            wake_me: None,
            night_glow_pct: DEFAULT_NIGHT_GLOW_PCT,
            early_empty_minutes: DEFAULT_EARLY_EMPTY_MINUTES,
            night_glow_pos: default_night_glow_pos(),
            location: None,
        }
    }
}

impl LastLightConfig {
    /// Clamps every setting to its documented safe bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let bedtime = match self.bedtime {
            Bedtime::Clock(t) => Bedtime::Clock(t.sanitised()),
            Bedtime::RealSunset => Bedtime::RealSunset,
        };
        let night_glow_pct = if self.night_glow_pct.is_finite() {
            self.night_glow_pct.clamp(0.0, MAX_NIGHT_GLOW_PCT)
        } else {
            DEFAULT_NIGHT_GLOW_PCT
        };
        let px = if self.night_glow_pos[0].is_finite() {
            self.night_glow_pos[0].clamp(0.05, 0.95)
        } else {
            0.5
        };
        let py = if self.night_glow_pos[1].is_finite() {
            self.night_glow_pos[1].clamp(0.05, 0.95)
        } else {
            0.90
        };
        Self {
            bedtime,
            takes_minutes: self
                .takes_minutes
                .clamp(MIN_TAKES_MINUTES, MAX_TAKES_MINUTES),
            wake_me: self.wake_me.map(ClockTime::sanitised),
            night_glow_pct,
            early_empty_minutes: self.early_empty_minutes.clamp(5, 180),
            night_glow_pos: [px, py],
            location: self.location,
        }
    }

    /// Reads [`LastLightConfig`] from `project.extra`, falling back to defaults.
    #[must_use]
    pub fn from_project_extra(project: &Project) -> Self {
        let Some(val) = project.extra.get(LAST_LIGHT_EXTRA_KEY) else {
            return Self::default();
        };
        val.clone()
            .try_into::<Self>()
            .map(|c| c.sanitised())
            .unwrap_or_default()
    }

    /// Persists [`LastLightConfig`] into `project.extra` without touching `SCHEMA_VERSION`.
    pub fn save_to_project_extra(&self, project: &mut Project) {
        let clean = self.sanitised();
        if let Ok(toml::Value::Table(tbl)) = toml::Value::try_from(clean) {
            project
                .extra
                .insert(LAST_LIGHT_EXTRA_KEY.to_string(), toml::Value::Table(tbl));
        }
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
#[path = "last_light_tests.rs"]
mod tests;
