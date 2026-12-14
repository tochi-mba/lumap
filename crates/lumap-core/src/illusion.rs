//! 3D illusion viewpoints and GPU/software live 3D object projection (`Globe`, `BoxHole`,
//! `Sprite3d`) warped cleanly into a viewer spot's perspective via scanned correspondences.

use crate::geom::{Homography, Mat3, Vec2};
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
    /// coords (`pairs[i].1`).
    ///
    /// Exactly four pairs give the one transform through them. More are fitted together by
    /// least squares (a direct linear transform over every pair), so one noisy or badly placed
    /// pair pulls the fit a little instead of deciding it. Returns `None` for fewer than four
    /// pairs, a coordinate that is not a number, or pairs that do not span a quadrilateral
    /// (all on one line, say).
    #[must_use]
    pub fn homography(&self) -> Option<Homography> {
        let pt = |p: [f64; 2]| Vec2::new(p[0], p[1]);
        if let [a, b, c, d] = self.pairs.as_slice() {
            let src = [pt(a.0), pt(b.0), pt(c.0), pt(d.0)];
            let dst = [pt(a.1), pt(b.1), pt(c.1), pt(d.1)];
            return Homography::from_points(src, dst).ok();
        }
        let pairs: Vec<(Vec2, Vec2)> = self.pairs.iter().map(|p| (pt(p.0), pt(p.1))).collect();
        fit_least_squares(&pairs)
    }
}

/// The homography that takes each pair's first point nearest to its second, in the
/// least-squares sense of the direct linear transform: with its last entry fixed at one, each
/// pair gives two equations that are linear in the other eight, and the normal equations of
/// them all are solved. `None` for fewer than four pairs, a coordinate that is not finite, or
/// pairs too alike to fix a transform.
fn fit_least_squares(pairs: &[(Vec2, Vec2)]) -> Option<Homography> {
    if pairs.len() < 4 || pairs.iter().any(|(s, d)| !s.is_finite() || !d.is_finite()) {
        return None;
    }
    let mut ata = [[0.0_f64; 8]; 8];
    let mut atb = [0.0_f64; 8];
    for &(s, d) in pairs {
        let rows = [
            ([s.x, s.y, 1.0, 0.0, 0.0, 0.0, -d.x * s.x, -d.x * s.y], d.x),
            ([0.0, 0.0, 0.0, s.x, s.y, 1.0, -d.y * s.x, -d.y * s.y], d.y),
        ];
        for (row, rhs) in rows {
            for i in 0..8 {
                atb[i] += row[i] * rhs;
                for j in 0..8 {
                    ata[i][j] += row[i] * row[j];
                }
            }
        }
    }
    let h = solve_8(ata, atb)?;
    let m = Mat3([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1.0]);
    Homography::from_matrix(m).ok()
}

/// The least pivot the fit believes. Coordinates are normalised, so a well-spread set of pairs
/// leaves pivots near one; pairs on one line leave only rounding error.
const LEAST_PIVOT: f64 = 1e-9;

/// Solves the 8 by 8 system `a x = b` by elimination with the largest pivot of each column, or
/// `None` when the system does not fix `x`.
fn solve_8(mut a: [[f64; 8]; 8], mut b: [f64; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let pivot = (col..8)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .unwrap_or(col);
        if a[pivot][col].abs() < LEAST_PIVOT {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let lead = a[col][col];
        for value in &mut a[col] {
            *value /= lead;
        }
        b[col] /= lead;
        let pivot_row = a[col];
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            for (value, lead_value) in a[row].iter_mut().zip(pivot_row) {
                *value -= factor * lead_value;
            }
            b[row] -= factor * b[col];
        }
    }
    Some(b)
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

    fn viewpoint(pairs: Vec<([f64; 2], [f64; 2])>) -> IllusionViewpoint {
        IllusionViewpoint {
            id: "seat".into(),
            name: "Seat".into(),
            pairs,
            white_ref: None,
            black_ref: None,
            camera_id: None,
            azimuth_deg: None,
        }
    }

    /// Nine view points on a three by three grid, row by row.
    fn grid() -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        for row in 0..3 {
            for col in 0..3 {
                out.push([f64::from(col) * 0.5, f64::from(row) * 0.5]);
            }
        }
        out
    }

    #[test]
    fn many_pairs_are_fitted_together_and_recover_the_transform_they_came_from() {
        // A real perspective: the view lands on a leaning quad of the projector's picture.
        let truth = Homography::unit_square_to([
            Vec2::new(0.12, 0.08),
            Vec2::new(0.86, 0.16),
            Vec2::new(0.78, 0.9),
            Vec2::new(0.2, 0.74),
        ])
        .unwrap();
        let pairs: Vec<_> = grid()
            .into_iter()
            .map(|s| {
                let d = truth.map(Vec2::new(s[0], s[1])).unwrap();
                (s, [d.x, d.y])
            })
            .collect();
        // The first, fourth, seventh and last of these are the left edge and one corner:
        // three on a line, which no four-point fit can use. All nine together fit.
        let fitted = viewpoint(pairs).homography().unwrap();
        for probe in [[0.5, 0.5], [0.1, 0.9], [0.83, 0.27], [1.0, 1.0]] {
            let want = truth.map(Vec2::new(probe[0], probe[1])).unwrap();
            let got = fitted.map(Vec2::new(probe[0], probe[1])).unwrap();
            assert!(got.distance(want) < 1e-6, "{probe:?}: {got:?} vs {want:?}");
        }
    }

    #[test]
    fn one_bad_pair_pulls_the_fit_a_little_and_does_not_decide_it() {
        // The view is the projector's picture, but one corner was read 0.02 too far right.
        let mut pairs: Vec<_> = grid().into_iter().map(|s| (s, s)).collect();
        pairs[8].1[0] += 0.02;
        let fitted = viewpoint(pairs.clone()).homography().unwrap();
        // Every honest pair stays close to where it belongs.
        for (s, d) in &pairs[..8] {
            let got = fitted.map(Vec2::new(s[0], s[1])).unwrap();
            assert!(got.distance(Vec2::new(d[0], d[1])) < 0.02, "{s:?}: {got:?}");
        }
        // And the fit does not run through the bad one: the other eight hold it back.
        let bad = fitted.map(Vec2::new(1.0, 1.0)).unwrap();
        assert!(bad.x > 1.0 && bad.x < 1.02 - 1e-4, "{bad:?}");
    }

    #[test]
    fn too_few_broken_or_flat_pairs_give_no_transform() {
        let three = grid().into_iter().take(3).map(|s| (s, s)).collect();
        assert!(viewpoint(three).homography().is_none());
        assert!(viewpoint(Vec::new()).homography().is_none());

        let mut broken: Vec<_> = grid().into_iter().map(|s| (s, s)).collect();
        broken[4].1[1] = f64::NAN;
        assert!(viewpoint(broken).homography().is_none());

        // Five points on one diagonal fix no perspective.
        let line = (0..5)
            .map(|i| {
                let t = f64::from(i) * 0.25;
                ([t, t], [t, t])
            })
            .collect();
        assert!(viewpoint(line).homography().is_none());

        // Four pairs with three on a line are refused by the exact fit as well.
        let flat = vec![
            ([0.0, 0.0], [0.0, 0.0]),
            ([0.5, 0.0], [0.5, 0.0]),
            ([1.0, 0.0], [1.0, 0.0]),
            ([1.0, 1.0], [1.0, 1.0]),
        ];
        assert!(viewpoint(flat).homography().is_none());
    }

    #[test]
    fn the_solver_refuses_a_system_with_no_single_answer() {
        assert!(solve_8([[0.0; 8]; 8], [1.0; 8]).is_none());
        let mut identity = [[0.0; 8]; 8];
        for (i, row) in identity.iter_mut().enumerate() {
            row[i] = 2.0;
        }
        let x = solve_8(identity, [4.0; 8]).unwrap();
        assert!(x.iter().all(|v| (v - 2.0).abs() < 1e-12));
    }
}
