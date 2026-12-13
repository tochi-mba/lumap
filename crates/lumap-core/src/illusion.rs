//! 3D illusion viewpoints and GPU/software live 3D object projection (`Globe`, `BoxHole`,
//! `Sprite3d`) warped cleanly into a viewer spot's perspective via scanned correspondences.

use crate::geom::{Homography, Vec2};
use serde::{Deserialize, Serialize};

/// Named audience / room viewpoint storing camera<->projector calibration pairs for 3D illusions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IllusionViewpoint {
    /// Unique viewpoint id (for example `"doorway"` or `"sofa"`).
    pub id: String,
    /// Human display label.
    pub name: String,
    /// Matched `(view_norm, projector_norm)` pairs (`[0, 1]^2`) defining the viewer perspective.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<([f64; 2], [f64; 2])>,
    /// Optional close-up white photo filename inside the scan folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub white_ref: Option<String>,
    /// Optional close-up black photo filename inside the scan folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub black_ref: Option<String>,
    /// Linked auxiliary `AudienceView` camera id when backed by a live camera slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_id: Option<String>,
    /// Azimuth angle (degrees) when captured from a 1-camera Walkaround seat spot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub azimuth_deg: Option<f32>,
}

impl IllusionViewpoint {
    /// Fits the homography mapping normalised viewpoint coords (`pairs[i].0`) into projector
    /// coords (`pairs[i].1`) using 4 well-spread correspondence pairs. Returns `None` when fewer
    /// than 4 non-degenerate pairs are stored.
    #[must_use]
    pub fn homography(&self) -> Option<Homography> {
        if self.pairs.len() < 4 {
            return None;
        }
        let n = self.pairs.len();
        let picks = [0, n / 3, (2 * n) / 3, n - 1];
        let src = picks.map(|i| Vec2::new(self.pairs[i].0[0], self.pairs[i].0[1]));
        let dst = picks.map(|i| Vec2::new(self.pairs[i].1[0], self.pairs[i].1[1]));
        Homography::from_points(src, dst).ok()
    }
}

/// Built-in 3D illusion object rendered for a viewpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IllusionShape {
    /// Rotating illuminated 3D sphere with latitude/longitude bands.
    #[default]
    Globe,
    /// Perspective recessed 3D cavity / box hole into the wall.
    BoxHole,
    /// Floating 3D sprite billboard with soft radial glow.
    Sprite3d,
}

impl IllusionShape {
    /// Every built-in 3D illusion shape in UI order.
    pub const ALL: [Self; 3] = [Self::Globe, Self::BoxHole, Self::Sprite3d];

    /// Human-readable label shown in the inspector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Globe => "3D Globe",
            Self::BoxHole => "Recessed Box Hole",
            Self::Sprite3d => "Floating 3D Sprite",
        }
    }
}

/// Persisted configuration for [`crate::project::SourceKind::Illusion`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IllusionConfig {
    /// Target [`IllusionViewpoint::id`] inside `Project::viewpoints`.
    pub viewpoint: String,
    /// Object rendered inside that viewpoint.
    pub shape: IllusionShape,
    /// Normalised `[x, y, depth]` anchor in viewpoint space (`depth` in `0.2..=2.0`).
    pub position: [f32; 3],
    /// Object radius in normalised viewpoint space (`0.04..=0.45`).
    pub radius: f32,
    /// Tint/emission RGBA (`0..=1`).
    pub color: [f32; 4],
    /// Rotation speed (radians/sec for `Globe`).
    pub spin_speed: f32,
}

impl IllusionConfig {
    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<crate::params::ParamValue> {
        use crate::params::ParamValue;
        match rest {
            ["radius"] => Some(ParamValue::Number(f64::from(self.radius))),
            ["spin_speed"] => Some(ParamValue::Number(f64::from(self.spin_speed))),
            ["position", "x"] => Some(ParamValue::Number(f64::from(self.position[0]))),
            ["position", "y"] => Some(ParamValue::Number(f64::from(self.position[1]))),
            ["position", "depth"] => Some(ParamValue::Number(f64::from(self.position[2]))),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`.
    pub fn apply(&mut self, rest: &[&str], value: &crate::params::ParamValue) -> Option<bool> {
        let num = || value.as_f64().filter(|v| v.is_finite());
        match rest {
            ["radius"] => Some(
                num()
                    .map(|v| self.radius = v.clamp(0.04, 0.45) as f32)
                    .is_some(),
            ),
            ["spin_speed"] => Some(
                num()
                    .map(|v| self.spin_speed = v.clamp(-4.0, 4.0) as f32)
                    .is_some(),
            ),
            ["position", "x"] => Some(
                num()
                    .map(|v| self.position[0] = v.clamp(0.0, 1.0) as f32)
                    .is_some(),
            ),
            ["position", "y"] => Some(
                num()
                    .map(|v| self.position[1] = v.clamp(0.0, 1.0) as f32)
                    .is_some(),
            ),
            ["position", "depth"] => Some(
                num()
                    .map(|v| self.position[2] = v.clamp(0.2, 2.0) as f32)
                    .is_some(),
            ),
            _ => None,
        }
    }
}

impl Default for IllusionConfig {
    fn default() -> Self {
        Self {
            viewpoint: String::new(),
            shape: IllusionShape::Globe,
            position: [0.5, 0.5, 1.0],
            radius: 0.22,
            color: [0.32, 0.78, 1.0, 1.0],
            spin_speed: 0.65,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn viewpoint_homography_shifts_projected_center_and_round_trips() {
        let vp_a = IllusionViewpoint {
            id: "doorway".into(),
            name: "Doorway".into(),
            pairs: vec![
                ([0.0, 0.0], [0.1, 0.1]),
                ([1.0, 0.0], [0.5, 0.1]),
                ([1.0, 1.0], [0.5, 0.6]),
                ([0.0, 1.0], [0.1, 0.6]),
            ],
            white_ref: Some("doorway_white.png".into()),
            black_ref: None,
            camera_id: None,
            azimuth_deg: None,
        };
        let vp_b = IllusionViewpoint {
            id: "sofa".into(),
            name: "Sofa".into(),
            pairs: vec![
                ([0.0, 0.0], [0.4, 0.2]),
                ([1.0, 0.0], [0.9, 0.2]),
                ([1.0, 1.0], [0.9, 0.8]),
                ([0.0, 1.0], [0.4, 0.8]),
            ],
            white_ref: None,
            black_ref: None,
            camera_id: Some("audience-1".into()),
            azimuth_deg: Some(15.0),
        };
        let ca = vp_a.homography().unwrap().map(Vec2::new(0.5, 0.5)).unwrap();
        let cb = vp_b.homography().unwrap().map(Vec2::new(0.5, 0.5)).unwrap();
        assert!((ca.x - 0.3).abs() < 1e-6 && (ca.y - 0.35).abs() < 1e-6);
        assert!((cb.x - 0.65).abs() < 1e-6 && (cb.y - 0.5).abs() < 1e-6);

        let text = toml::to_string(&vp_a).unwrap();
        let back: IllusionViewpoint = toml::from_str(&text).unwrap();
        assert_eq!(back, vp_a);
    }
}
