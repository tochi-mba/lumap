//! Dome over Your Mug: a virtual glass dome drawn around a mapped object on the wall behind,
//! filled with snow, gold dust, petals, or ash that swirls when the controller is shaken.
//!
//! Settings live in `Project::extra["snow_dome"]` keyed by source id so existing project files
//! and `SCHEMA_VERSION` stay unchanged.

use crate::params::ParamValue;
use crate::project::Project;
use serde::{Deserialize, Serialize};

/// Key under `Project::extra` holding snow-dome configurations keyed by source id.
pub const SNOW_DOME_EXTRA_KEY: &str = "snow_dome";
/// Smallest dome size multiplier relative to the target object.
pub const MIN_DOME_SCALE: f32 = 1.2;
/// Largest dome size multiplier relative to the target object.
pub const MAX_DOME_SCALE: f32 = 2.5;
/// Default dome size multiplier relative to the target object.
pub const DEFAULT_DOME_SCALE: f32 = 1.6;

/// Resolved particle kind currently falling inside the dome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DomeParticleKind {
    /// Crisp winter snow.
    #[default]
    Snow,
    /// Warm drifting gold dust (sunset).
    Gold,
    /// Soft fluttering petals (morning).
    Petals,
    /// Gentle ash and faint embers.
    Ash,
}

impl DomeParticleKind {
    /// Plain-English label for UI and diagnostics.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Snow => "Snow",
            Self::Gold => "Gold",
            Self::Petals => "Petals",
            Self::Ash => "Ash",
        }
    }

    /// Lowercase identifier for serialization and parameters.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Snow => "snow",
            Self::Gold => "gold",
            Self::Petals => "petals",
            Self::Ash => "ash",
        }
    }
}

/// What falls inside the dome: follows the local hour or locks to one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DomeFalls {
    /// Petals in the morning, gold dust at sunset, snow at night.
    #[default]
    ByTheHour,
    /// Always snow.
    Snow,
    /// Always gold dust.
    Gold,
    /// Always petals.
    Petals,
    /// Always ash.
    Ash,
}

impl DomeFalls {
    /// All choices in inspector order.
    pub const ALL: [Self; 5] = [
        Self::ByTheHour,
        Self::Snow,
        Self::Gold,
        Self::Petals,
        Self::Ash,
    ];

    /// Plain-English UI label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ByTheHour => "By the hour",
            Self::Snow => "Snow",
            Self::Gold => "Gold",
            Self::Petals => "Petals",
            Self::Ash => "Ash",
        }
    }

    /// Lowercase identifier for TOML and OSC parameters.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ByTheHour => "by_the_hour",
            Self::Snow => "snow",
            Self::Gold => "gold",
            Self::Petals => "petals",
            Self::Ash => "ash",
        }
    }

    /// Parses a choice from a text parameter (`"by_the_hour"`, `"by the hour"`, `"snow"`, etc.).
    #[must_use]
    pub fn from_name(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        match norm.as_str() {
            "by_the_hour" | "hour" | "auto" => Some(Self::ByTheHour),
            "snow" => Some(Self::Snow),
            "gold" | "gold_dust" => Some(Self::Gold),
            "petals" | "petal" => Some(Self::Petals),
            "ash" => Some(Self::Ash),
            _ => None,
        }
    }

    /// Resolves what actually falls at `hour_24` (`0.0..24.0` local clock hour).
    #[must_use]
    pub fn resolve(self, hour_24: f64) -> DomeParticleKind {
        match self {
            Self::Snow => DomeParticleKind::Snow,
            Self::Gold => DomeParticleKind::Gold,
            Self::Petals => DomeParticleKind::Petals,
            Self::Ash => DomeParticleKind::Ash,
            Self::ByTheHour => {
                let h = if hour_24.is_finite() {
                    hour_24.rem_euclid(24.0)
                } else {
                    21.0
                };
                if (5.0..16.5).contains(&h) {
                    DomeParticleKind::Petals
                } else if (16.5..20.5).contains(&h) {
                    DomeParticleKind::Gold
                } else {
                    DomeParticleKind::Snow
                }
            }
        }
    }
}

/// Persisted configuration for one Dome over Your Mug source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnowDomeSettings {
    /// Mapped surface id of the object (e.g. a mug) the dome encloses.
    #[serde(default)]
    pub object: String,
    /// Glass dome radius multiplier relative to the object (`1.2..=2.5`, default `1.6`).
    #[serde(default = "default_dome_scale")]
    pub dome_scale: f32,
    /// Particle mode (`By the hour`, `Snow`, `Gold`, `Petals`, `Ash`).
    #[serde(default)]
    pub falls: DomeFalls,
    /// Whether shaking a motion-capable game controller throws the particles up.
    #[serde(default = "default_true")]
    pub shake_with_controller: bool,
    /// True when the supporting ledge/table is known to be matte; false keeps the wooden foot on
    /// the wall side of the ledge to avoid shiny-table glare.
    #[serde(default)]
    pub matte_surface: bool,
    /// Transient trigger counter incremented by `/source/<id>/shake` or UI button.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub shake_nonce: u64,
}

const fn default_dome_scale() -> f32 {
    DEFAULT_DOME_SCALE
}

const fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(v: &u64) -> bool {
    *v == 0
}

impl Default for SnowDomeSettings {
    fn default() -> Self {
        Self {
            object: String::new(),
            dome_scale: DEFAULT_DOME_SCALE,
            falls: DomeFalls::ByTheHour,
            shake_with_controller: true,
            matte_surface: false,
            shake_nonce: 0,
        }
    }
}

impl SnowDomeSettings {
    /// Clamps numeric fields to valid ranges.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.dome_scale = if self.dome_scale.is_finite() {
            self.dome_scale.clamp(MIN_DOME_SCALE, MAX_DOME_SCALE)
        } else {
            DEFAULT_DOME_SCALE
        };
        self
    }

    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["dome_scale"] => Some(ParamValue::Number(f64::from(self.dome_scale))),
            ["falls"] => Some(ParamValue::Text(self.falls.name().to_string())),
            ["shake_with_controller"] => Some(ParamValue::Bool(self.shake_with_controller)),
            ["matte_surface"] => Some(ParamValue::Bool(self.matte_surface)),
            ["object"] => Some(ParamValue::Text(self.object.clone())),
            ["shake"] => Some(ParamValue::Bool(false)),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        match rest {
            ["dome_scale"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| {
                        self.dome_scale =
                            v.clamp(f64::from(MIN_DOME_SCALE), f64::from(MAX_DOME_SCALE)) as f32;
                    })
                    .is_some(),
            ),
            ["falls"] => match value {
                ParamValue::Text(s) => {
                    Some(DomeFalls::from_name(s).map(|f| self.falls = f).is_some())
                }
                _ => Some(false),
            },
            ["shake_with_controller"] => Some(
                value
                    .as_bool()
                    .map(|b| self.shake_with_controller = b)
                    .is_some(),
            ),
            ["matte_surface"] => Some(value.as_bool().map(|b| self.matte_surface = b).is_some()),
            ["object"] => match value {
                ParamValue::Text(s) => {
                    self.object = s.trim().to_string();
                    Some(true)
                }
                _ => Some(false),
            },
            ["shake"] => {
                let trigger = value.as_bool() == Some(true)
                    || value.as_f64().is_some_and(|n| n.is_finite() && n > 0.0)
                    || matches!(value, ParamValue::Text(s) if s.trim().eq_ignore_ascii_case("shake"));
                if trigger {
                    self.shake_nonce = self.shake_nonce.wrapping_add(1);
                }
                Some(trigger)
            }
            _ => None,
        }
    }
}

/// Reads [`SnowDomeSettings`] for `source_id` from `project.extra`, if configured.
#[must_use]
pub fn read_snow_dome(project: &Project, source_id: &str) -> Option<SnowDomeSettings> {
    let table = project.extra.get(SNOW_DOME_EXTRA_KEY)?.as_table()?;
    let entry = table.get(source_id)?;
    let json = serde_json::to_value(entry).ok()?;
    serde_json::from_value::<SnowDomeSettings>(json)
        .ok()
        .map(SnowDomeSettings::sanitised)
}

/// Returns `true` when `source_id` is configured as a Dome over Your Mug source.
#[must_use]
pub fn is_snow_dome_source(project: &Project, source_id: &str) -> bool {
    read_snow_dome(project, source_id).is_some()
}

/// Writes [`SnowDomeSettings`] for `source_id` into `project.extra`.
pub fn write_snow_dome(project: &mut Project, source_id: &str, settings: SnowDomeSettings) {
    let clean = settings.sanitised();
    let mut map = project
        .extra
        .get(SNOW_DOME_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if let Ok(entry) = serde_json::to_value(clean) {
        map.insert(source_id.to_string(), entry);
    }
    if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
        project.extra.insert(SNOW_DOME_EXTRA_KEY.to_string(), val);
    }
}

/// Removes `source_id` from `project.extra["snow_dome"]`.
pub fn remove_snow_dome(project: &mut Project, source_id: &str) {
    let Some(mut map) = project
        .extra
        .get(SNOW_DOME_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
    else {
        return;
    };
    map.remove(source_id);
    if map.is_empty() {
        project.extra.remove(SNOW_DOME_EXTRA_KEY);
    } else if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
        project.extra.insert(SNOW_DOME_EXTRA_KEY.to_string(), val);
    }
}

/// True when any configured dome source in `project` listens for controller shakes.
#[must_use]
pub fn has_controller_shake_dome(project: &Project) -> bool {
    project.sources.iter().any(|s| {
        read_snow_dome(project, &s.id)
            .is_some_and(|cfg| cfg.shake_with_controller && project.surface(&cfg.object).is_some())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::{demo_project, Source, SourceKind};

    #[test]
    fn hour_resolves_seasonal_particles_and_manual_overrides_hold() {
        assert_eq!(DomeFalls::ByTheHour.resolve(8.5), DomeParticleKind::Petals);
        assert_eq!(DomeFalls::ByTheHour.resolve(18.0), DomeParticleKind::Gold);
        assert_eq!(DomeFalls::ByTheHour.resolve(23.0), DomeParticleKind::Snow);
        assert_eq!(DomeFalls::ByTheHour.resolve(2.0), DomeParticleKind::Snow);
        assert_eq!(DomeFalls::Ash.resolve(9.0), DomeParticleKind::Ash);
        assert_eq!(DomeFalls::Gold.resolve(23.0), DomeParticleKind::Gold);
    }

    #[test]
    fn snow_dome_round_trips_toml_and_patches_parameters() {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "mug-dome".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        write_snow_dome(
            &mut p,
            "mug-dome",
            SnowDomeSettings {
                object: "logo".into(),
                dome_scale: 1.9,
                falls: DomeFalls::Gold,
                shake_with_controller: false,
                matte_surface: true,
                shake_nonce: 0,
            },
        );
        assert!(!has_controller_shake_dome(&p));
        let toml_text = p.to_toml().unwrap();
        let back = Project::from_toml(&toml_text).unwrap();
        let loaded = read_snow_dome(&back, "mug-dome").unwrap();
        assert_eq!(loaded.object, "logo");
        assert_eq!(loaded.dome_scale, 1.9);
        assert_eq!(loaded.falls, DomeFalls::Gold);
        assert!(!loaded.shake_with_controller);
        assert!(loaded.matte_surface);

        let mut patched = back;
        patched
            .apply_patch(&ParamPatch {
                address: ParamAddress::parse("/source/mug-dome/dome_scale").unwrap(),
                value: ParamValue::Number(5.0),
            })
            .unwrap();
        assert_eq!(
            read_snow_dome(&patched, "mug-dome").unwrap().dome_scale,
            MAX_DOME_SCALE
        );
        patched
            .apply_patch(&ParamPatch {
                address: ParamAddress::parse("/source/mug-dome/shake").unwrap(),
                value: ParamValue::Bool(true),
            })
            .unwrap();
        assert_eq!(read_snow_dome(&patched, "mug-dome").unwrap().shake_nonce, 1);
    }
}
