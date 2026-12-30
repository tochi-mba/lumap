//! Glass Ball: a solid glass sphere rolling along a real shelf with your room inverted inside.
//!
//! Settings live in `Project::extra["glass_ball"]` keyed by source id so existing project files
//! and `SCHEMA_VERSION` stay unchanged (mirrors [`crate::snow_dome`]).

use crate::params::ParamValue;
use crate::project::Project;
use serde::{Deserialize, Serialize};

/// Key under `Project::extra` holding Glass Ball configurations keyed by source id.
pub const GLASS_BALL_EXTRA_KEY: &str = "glass_ball";
/// Smallest allowed ball radius in pixels.
pub const MIN_RADIUS_PX: f32 = 40.0;
/// Largest allowed ball radius in pixels.
pub const MAX_RADIUS_PX: f32 = 140.0;
/// Default ball radius in pixels.
pub const DEFAULT_RADIUS_PX: f32 = 85.0;
/// Default gentle room-lean share (`0.0..=1.0`).
pub const DEFAULT_LEAN: f32 = 0.4;
/// Plain-English message shown when no room scan is available.
pub const NO_SCAN_MESSAGE: &str = "Scan the room to let it use your shelf";
/// Plain-English privacy notice about the room scan photo used inside the ball.
pub const PHOTO_PRIVACY_NOTE: &str = "The ball shows the scan photo of your own room. It stays on this computer; if you share the show, the photo goes with it.";

/// Glass tint choice for a Glass Ball source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassBallTint {
    /// Neutral crystal-clear glass.
    #[default]
    Clear,
    /// Warm honey-amber glass.
    Amber,
    /// Muted cool smoke glass.
    Smoke,
}

impl GlassBallTint {
    /// All choices in settings-card order.
    pub const ALL: [Self; 3] = [Self::Clear, Self::Amber, Self::Smoke];

    /// Plain-English label shown on the card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Amber => "Amber",
            Self::Smoke => "Smoke",
        }
    }

    /// Lowercase identifier for TOML and OSC parameters.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Amber => "amber",
            Self::Smoke => "smoke",
        }
    }

    /// Parses a tint from a text parameter (`"clear"`, `"amber"`, `"smoke"`).
    #[must_use]
    pub fn from_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clear" => Some(Self::Clear),
            "amber" => Some(Self::Amber),
            "smoke" => Some(Self::Smoke),
            _ => None,
        }
    }
}

/// Persisted configuration for one Glass Ball source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlassBallConfig {
    /// Target surface id whose lower edge provides the fallback ledge without a scan.
    #[serde(default)]
    pub surface: String,
    /// Sphere radius in pixels (`40.0..=140.0`, default `85.0`).
    #[serde(default = "default_radius")]
    pub radius: f32,
    /// How far the room gently leans side to side (`0.0..=1.0`, default `0.4`).
    #[serde(default = "default_lean")]
    pub lean: f32,
    /// Glass colour tint (`Clear`, `Amber`, or `Smoke`).
    #[serde(default)]
    pub glass: GlassBallTint,
    /// Whether tilting a motion-capable game controller rolls the ball.
    #[serde(default = "default_true")]
    pub tilt_with_controller: bool,
}

const fn default_radius() -> f32 {
    DEFAULT_RADIUS_PX
}

const fn default_lean() -> f32 {
    DEFAULT_LEAN
}

const fn default_true() -> bool {
    true
}

impl Default for GlassBallConfig {
    fn default() -> Self {
        Self {
            surface: String::new(),
            radius: DEFAULT_RADIUS_PX,
            lean: DEFAULT_LEAN,
            glass: GlassBallTint::Clear,
            tilt_with_controller: true,
        }
    }
}

impl GlassBallConfig {
    /// Clamps numeric fields to valid finite ranges.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.radius = if self.radius.is_finite() {
            self.radius.clamp(MIN_RADIUS_PX, MAX_RADIUS_PX)
        } else {
            DEFAULT_RADIUS_PX
        };
        self.lean = if self.lean.is_finite() {
            self.lean.clamp(0.0, 1.0)
        } else {
            DEFAULT_LEAN
        };
        self
    }

    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["radius"] => Some(ParamValue::Number(f64::from(self.radius))),
            ["lean"] => Some(ParamValue::Number(f64::from(self.lean))),
            ["glass"] => Some(ParamValue::Text(self.glass.name().to_string())),
            ["tilt_with_controller"] => Some(ParamValue::Bool(self.tilt_with_controller)),
            ["surface"] => Some(ParamValue::Text(self.surface.clone())),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`. Returns `None` for unrecognised parameter names.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        match rest {
            ["radius"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| {
                        self.radius =
                            v.clamp(f64::from(MIN_RADIUS_PX), f64::from(MAX_RADIUS_PX)) as f32;
                    })
                    .is_some(),
            ),
            ["lean"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| self.lean = v.clamp(0.0, 1.0) as f32)
                    .is_some(),
            ),
            ["glass"] => match value {
                ParamValue::Text(s) => Some(
                    GlassBallTint::from_name(s)
                        .map(|g| self.glass = g)
                        .is_some(),
                ),
                _ => Some(false),
            },
            ["tilt_with_controller"] => Some(
                value
                    .as_bool()
                    .map(|b| self.tilt_with_controller = b)
                    .is_some(),
            ),
            ["surface"] => match value {
                ParamValue::Text(s) => {
                    self.surface = s.trim().to_string();
                    Some(true)
                }
                _ => Some(false),
            },
            _ => None,
        }
    }
}

/// Reads [`GlassBallConfig`] for `source_id` from `project.extra`, if configured.
#[must_use]
pub fn read_glass_ball(project: &Project, source_id: &str) -> Option<GlassBallConfig> {
    let table = project.extra.get(GLASS_BALL_EXTRA_KEY)?.as_table()?;
    let entry = table.get(source_id)?;
    let json = serde_json::to_value(entry).ok()?;
    serde_json::from_value::<GlassBallConfig>(json)
        .ok()
        .map(GlassBallConfig::sanitised)
}

/// Returns `true` when `source_id` is configured as a Glass Ball source.
#[must_use]
pub fn is_glass_ball_source(project: &Project, source_id: &str) -> bool {
    read_glass_ball(project, source_id).is_some()
}

/// Writes [`GlassBallConfig`] for `source_id` into `project.extra`.
pub fn write_glass_ball(project: &mut Project, source_id: &str, config: GlassBallConfig) {
    let clean = config.sanitised();
    let mut map = project
        .extra
        .get(GLASS_BALL_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if let Ok(entry) = serde_json::to_value(clean) {
        map.insert(source_id.to_string(), entry);
    }
    if let Ok(val) = toml::Value::try_from(map) {
        project.extra.insert(GLASS_BALL_EXTRA_KEY.to_string(), val);
    }
}

/// Removes any Glass Ball configuration stored for `source_id`.
pub fn remove_glass_ball(project: &mut Project, source_id: &str) {
    let Some(table) = project
        .extra
        .get_mut(GLASS_BALL_EXTRA_KEY)
        .and_then(toml::Value::as_table_mut)
    else {
        return;
    };
    table.remove(source_id);
    if table.is_empty() {
        project.extra.remove(GLASS_BALL_EXTRA_KEY);
    }
}

/// Returns `true` if any active Glass Ball in `project` listens to controller tilt.
#[must_use]
pub fn has_controller_tilt_ball(project: &Project) -> bool {
    project
        .sources
        .iter()
        .any(|s| read_glass_ball(project, &s.id).is_some_and(|cfg| cfg.tilt_with_controller))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    #[test]
    fn round_trips_glass_ball_config_and_sanitises_bounds() {
        let mut p = demo_project();
        let cfg = GlassBallConfig {
            surface: "logo".to_string(),
            radius: 999.0,
            lean: f32::NAN,
            glass: GlassBallTint::Amber,
            tilt_with_controller: false,
        };
        write_glass_ball(&mut p, "ball-1", cfg);
        assert!(is_glass_ball_source(&p, "ball-1"));
        assert!(!has_controller_tilt_ball(&p));
        let back =
            read_glass_ball(&p, "ball-1").unwrap_or_else(|| panic!("expected glass ball config"));
        assert_eq!(back.surface, "logo");
        assert!((back.radius - MAX_RADIUS_PX).abs() < 1e-6);
        assert!((back.lean - DEFAULT_LEAN).abs() < 1e-6);
        assert_eq!(back.glass, GlassBallTint::Amber);
        assert!(!back.tilt_with_controller);

        remove_glass_ball(&mut p, "ball-1");
        assert!(!is_glass_ball_source(&p, "ball-1"));
    }

    #[test]
    fn params_read_and_write_all_settings() {
        let mut cfg = GlassBallConfig::default();
        assert_eq!(
            cfg.apply(&["radius"], &ParamValue::Number(110.0)),
            Some(true)
        );
        assert_eq!(cfg.apply(&["lean"], &ParamValue::Number(0.75)), Some(true));
        assert_eq!(
            cfg.apply(&["glass"], &ParamValue::Text("smoke".to_string())),
            Some(true)
        );
        assert_eq!(
            cfg.apply(&["tilt_with_controller"], &ParamValue::Bool(false)),
            Some(true)
        );
        assert_eq!(
            cfg.apply(&["surface"], &ParamValue::Text("shelf".to_string())),
            Some(true)
        );
        assert_eq!(
            cfg.apply(&["glass"], &ParamValue::Text("purple".to_string())),
            Some(false)
        );
        assert_eq!(cfg.apply(&["unknown"], &ParamValue::Bool(true)), None);

        assert_eq!(
            cfg.param(&["glass"]),
            Some(ParamValue::Text("smoke".into()))
        );
        assert_eq!(
            cfg.param(&["tilt_with_controller"]),
            Some(ParamValue::Bool(false))
        );
        assert_eq!(
            cfg.param(&["surface"]),
            Some(ParamValue::Text("shelf".into()))
        );
        assert!((cfg.radius - 110.0).abs() < 1e-6);
        assert!((cfg.lean - 0.75).abs() < 1e-6);
        assert!(!NO_SCAN_MESSAGE.contains('\u{2014}'));
        assert!(!PHOTO_PRIVACY_NOTE.contains('\u{2014}'));
    }
}
