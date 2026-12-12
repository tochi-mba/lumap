//! Built-in procedural room pet (**Mote**): pose, mood, normalised position along a room
//! feature path (ledge, doorframe, shelf), and parameter address support so Mote can walk, sit,
//! sleep, or greet live without pre-rendered video files.

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// Locomotion or expressive pose of the built-in Pet source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetPose {
    /// Upright tail sway.
    #[default]
    Idle,
    /// Walking stride along the configured path.
    Walk,
    /// Compact seated silhouette.
    Sit,
    /// Mid-air arch across gaps.
    Leap,
    /// Curled sleeping silhouette.
    Sleep,
    /// Alert perked ears & greeting wave.
    Greet,
}

impl PetPose {
    /// Every supported pose in UI order.
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::Walk,
        Self::Sit,
        Self::Leap,
        Self::Sleep,
        Self::Greet,
    ];

    /// Human label shown in the inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Walk => "Walk",
            Self::Sit => "Sit",
            Self::Leap => "Leap",
            Self::Sleep => "Sleep",
            Self::Greet => "Greet",
        }
    }

    /// Parses a pose name for OSC / parameter updates.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "idle" => Some(Self::Idle),
            "walk" => Some(Self::Walk),
            "sit" => Some(Self::Sit),
            "leap" | "jump" => Some(Self::Leap),
            "sleep" => Some(Self::Sleep),
            "greet" | "wave" => Some(Self::Greet),
            _ => None,
        }
    }
}

/// Emotional mood controlling Mote's ear perk, eye brightness, and bounce speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetMood {
    /// Gentle breathing.
    #[default]
    Calm,
    /// Bouncy cadence and bright wide eyes.
    Playful,
    /// Tilted head and inquisitive blinks.
    Curious,
    /// Slow drowsy half-lids.
    Sleepy,
}

impl PetMood {
    /// Every supported mood in UI order.
    pub const ALL: [Self; 4] = [Self::Calm, Self::Playful, Self::Curious, Self::Sleepy];

    /// Human label shown in the inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm",
            Self::Playful => "Playful",
            Self::Curious => "Curious",
            Self::Sleepy => "Sleepy",
        }
    }

    /// Parses a mood name for OSC / parameter updates.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "calm" => Some(Self::Calm),
            "playful" => Some(Self::Playful),
            "curious" => Some(Self::Curious),
            "sleepy" => Some(Self::Sleepy),
            _ => None,
        }
    }
}

/// Persisted configuration for [`crate::project::SourceKind::Pet`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetConfig {
    /// Current pose.
    pub pose: PetPose,
    /// Current emotional mood.
    pub mood: PetMood,
    /// Normalized progress along `path` (`0.0..=1.0`).
    pub position: f64,
    /// Relative body height as a share of the frame (`0.06..=0.5`).
    pub scale: f64,
    /// Primary fur/glow colour RGBA (`0.0..=1.0`).
    pub color: [f32; 4],
    /// Polyline waypoints in normalised source `[0, 1]^2` coords (empty uses default horizontal ledge).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<[f64; 2]>,
}

impl Default for PetConfig {
    fn default() -> Self {
        Self {
            pose: PetPose::Idle,
            mood: PetMood::Calm,
            position: 0.5,
            scale: 0.18,
            color: [1.0, 0.72, 0.34, 1.0],
            path: Vec::new(),
        }
    }
}

impl PetConfig {
    /// Evaluates normalised `(x, y)` coordinates along `path` at `self.position` (`0.0..=1.0`),
    /// falling back to a flat horizontal ledge `(0.12, 0.78) .. (0.88, 0.78)` when `path` is empty.
    #[must_use]
    pub fn point_along_path(&self) -> [f64; 2] {
        let t = if self.position.is_finite() {
            self.position.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let default_path = [[0.12, 0.78], [0.88, 0.78]];
        let pts: &[[f64; 2]] = if self.path.len() >= 2 {
            &self.path
        } else {
            &default_path
        };
        let segs = pts.len() - 1;
        let scaled = t * segs as f64;
        let idx = (scaled.floor() as usize).min(segs - 1);
        let frac = (scaled - idx as f64).clamp(0.0, 1.0);
        let a = pts[idx];
        let b = pts[idx + 1];
        [
            (a[0] + (b[0] - a[0]) * frac).clamp(0.0, 1.0),
            (a[1] + (b[1] - a[1]) * frac).clamp(0.0, 1.0),
        ]
    }

    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["position"] => Some(ParamValue::Number(self.position)),
            ["scale"] => Some(ParamValue::Number(self.scale)),
            ["pose"] => Some(ParamValue::Text(self.pose.label().to_ascii_lowercase())),
            ["mood"] => Some(ParamValue::Text(self.mood.label().to_ascii_lowercase())),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let num = || value.as_f64().filter(|v| v.is_finite());
        match rest {
            ["position"] => Some(num().map(|v| self.position = v.clamp(0.0, 1.0)).is_some()),
            ["scale"] => Some(num().map(|v| self.scale = v.clamp(0.06, 0.5)).is_some()),
            ["pose"] => match value {
                ParamValue::Text(t) => Some(PetPose::parse(t).map(|p| self.pose = p).is_some()),
                _ => Some(false),
            },
            ["mood"] => match value {
                ParamValue::Text(t) => Some(PetMood::parse(t).map(|m| self.mood = m).is_some()),
                _ => Some(false),
            },
            _ => None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn pet_path_interpolation_params_and_toml_round_trip() {
        let mut cfg = PetConfig {
            pose: PetPose::Walk,
            mood: PetMood::Playful,
            position: 0.25,
            scale: 0.22,
            color: [1.0, 0.8, 0.4, 1.0],
            path: vec![[0.1, 0.8], [0.5, 0.4], [0.9, 0.8]],
        };
        let mid = cfg.point_along_path();
        assert!((mid[0] - 0.3).abs() < 1e-9 && (mid[1] - 0.6).abs() < 1e-9);

        assert_eq!(
            cfg.apply(&["pose"], &ParamValue::Text("greet".into())),
            Some(true)
        );
        assert_eq!(cfg.pose, PetPose::Greet);
        assert_eq!(
            cfg.apply(&["position"], &ParamValue::Number(0.75)),
            Some(true)
        );
        assert_eq!(cfg.param(&["position"]), Some(ParamValue::Number(0.75)));

        let toml = toml::to_string(&cfg).unwrap();
        let back: PetConfig = toml::from_str(&toml).unwrap();
        assert_eq!(back, cfg);
    }
}
