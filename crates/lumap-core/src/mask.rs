//! Feathered polygon masks that hide parts of a surface (windows, pillars, the audience).

use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

/// Default maximum light fraction allowed inside a *People walk here* area (40 %).
pub const WALK_AREA_CAP: f64 = 0.40;
/// Hover copy for *People walk here* controls.
pub const WALK_AREA_HOVER: &str = "Never brighter than 40 % here.";

fn default_walk_area_cap() -> f64 {
    WALK_AREA_CAP
}

/// An output-space *People walk here* polygon that caps projector light at 40 % (or lower),
/// working with no camera at all.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WalkArea {
    /// Stable unique id within the show.
    pub id: String,
    /// Human-readable label (for example `"Path to the sofa"`).
    #[serde(default)]
    pub name: String,
    /// Projector output id this area applies to.
    pub output: String,
    /// Closed polygon vertices in normalised output space `[0, 1]^2`.
    pub points: Vec<Vec2>,
    /// Soft edge width in normalised output units (`0` = hard edge).
    #[serde(default)]
    pub feather: f64,
    /// Maximum light fraction allowed inside the area (clamped to `0.0..=WALK_AREA_CAP`).
    #[serde(default = "default_walk_area_cap")]
    pub cap: f64,
}

impl WalkArea {
    /// Builds a new *People walk here* area with the default 40 % cap and a hard edge.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        output: impl Into<String>,
        points: Vec<Vec2>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            output: output.into(),
            points,
            feather: 0.0,
            cap: WALK_AREA_CAP,
        }
    }

    /// True when the area has at least three finite vertices, finite feather, and finite cap.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.points.len() >= 3
            && self.points.iter().all(|p| p.is_finite())
            && self.feather.is_finite()
            && self.cap.is_finite()
    }

    /// Effective light ceiling strictly clamped to `0.0..=WALK_AREA_CAP` (non-finite fails safe
    /// to `0.0` per owner decision D1).
    #[must_use]
    pub fn effective_cap(&self) -> f64 {
        if self.cap.is_finite() {
            self.cap.clamp(0.0, WALK_AREA_CAP)
        } else {
            0.0
        }
    }

    /// Reuses [`Mask`] polygon containment and feathering for this area.
    #[must_use]
    pub fn as_mask(&self) -> Mask {
        Mask {
            points: self.points.clone(),
            feather: self.feather.max(0.0),
            subtract: false,
        }
    }

    /// Light ceiling at normalised output coordinate `p`: `1.0` outside, `effective_cap()`
    /// inside, smoothly blended across `feather`.
    #[must_use]
    pub fn ceiling_at(&self, p: Vec2) -> f64 {
        if !self.is_valid() {
            return 1.0;
        }
        let cov = self.as_mask().coverage(p).clamp(0.0, 1.0);
        1.0 - cov * (1.0 - self.effective_cap())
    }

    /// Translates all vertices by `(dx, dy)` in normalised output space, clamped to `[0, 1]^2`.
    pub fn nudge(&mut self, dx: f64, dy: f64) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        for p in &mut self.points {
            p.x = (p.x + dx).clamp(0.0, 1.0);
            p.y = (p.y + dy).clamp(0.0, 1.0);
        }
    }
}

/// A closed polygon in normalised surface space with a soft edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mask {
    /// Polygon vertices in order; the polygon is closed implicitly.
    pub points: Vec<Vec2>,
    /// Feather width in normalised units. `0` is a hard edge.
    #[serde(default)]
    pub feather: f64,
    /// When true the polygon is a hole (content hidden inside); when false the polygon is a
    /// window (content hidden outside).
    #[serde(default = "default_true")]
    pub subtract: bool,
}

fn default_true() -> bool {
    true
}

impl Mask {
    /// Builds a hard-edged hole mask.
    pub fn hole(points: Vec<Vec2>) -> Self {
        Self {
            points,
            feather: 0.0,
            subtract: true,
        }
    }

    /// Builds a hard-edged window mask.
    pub fn window(points: Vec<Vec2>) -> Self {
        Self {
            points,
            feather: 0.0,
            subtract: false,
        }
    }

    /// True when the polygon has at least three finite vertices.
    pub fn is_valid(&self) -> bool {
        self.points.len() >= 3
            && self.points.iter().all(|p| p.is_finite())
            && self.feather.is_finite()
    }

    /// Sorted `x` coordinates where the polygon boundary crosses the horizontal line `y`,
    /// using the half-open edge rule `(a.y > y) != (b.y > y)` so vertices on `y` are counted
    /// cleanly without doubling or dropping crossings.
    pub fn row_crossings(&self, y: f64, out: &mut Vec<f64>) {
        out.clear();
        let n = self.points.len();
        if n < 3 {
            return;
        }
        let mut j = n - 1;
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[j]);
            if (a.y > y) != (b.y > y) {
                let x = (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x;
                out.push(x);
            }
            j = i;
        }
        out.sort_by(f64::total_cmp);
    }

    /// Even-odd point-in-polygon test.
    pub fn contains(&self, p: Vec2) -> bool {
        let n = self.points.len();
        if n < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[j]);
            if (a.y > p.y) != (b.y > p.y) {
                let x = (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
                if p.x < x {
                    inside = !inside;
                }
            }
            j = i;
        }
        inside
    }

    /// Distance from `p` to the nearest polygon edge.
    pub fn edge_distance(&self, p: Vec2) -> f64 {
        let n = self.points.len();
        if n == 0 {
            return f64::INFINITY;
        }
        let mut best = f64::INFINITY;
        for i in 0..n {
            let a = self.points[i];
            let b = self.points[(i + 1) % n];
            best = best.min(segment_distance(p, a, b));
        }
        best
    }

    /// Visibility multiplier at `p`: `1` fully visible, `0` fully hidden, feathered between.
    pub fn coverage(&self, p: Vec2) -> f64 {
        if !self.is_valid() {
            return 1.0;
        }
        let inside = self.contains(p);
        let feather = self.feather.max(0.0);
        let inside_amount = if feather <= 0.0 {
            if inside {
                1.0
            } else {
                0.0
            }
        } else {
            // Signed distance: positive inside, negative outside.
            let signed = if inside {
                self.edge_distance(p)
            } else {
                -self.edge_distance(p)
            };
            // Feather straddles the edge: fully "inside" at +feather/2, fully outside at -feather/2.
            ((signed / feather) + 0.5).clamp(0.0, 1.0)
        };
        if self.subtract {
            1.0 - inside_amount
        } else {
            inside_amount
        }
    }
}

/// Squared distance from `p` to segment `ab`.
#[must_use]
pub fn segment_distance_sq(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if len2 < 1e-18 {
        let d = p - a;
        return d.dot(d);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    let d = p - (a + ab.scale(t));
    d.dot(d)
}

/// Distance from `p` to segment `ab`.
pub fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    segment_distance_sq(p, a, b).sqrt()
}

/// Combined coverage of several masks (product of individual coverages).
pub fn combined_coverage(masks: &[Mask], p: Vec2) -> f64 {
    let mut total = 1.0;
    for m in masks {
        total *= m.coverage(p);
        if total <= 0.0 {
            return 0.0;
        }
    }
    total
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    fn square() -> Vec<Vec2> {
        vec![
            Vec2::new(0.25, 0.25),
            Vec2::new(0.75, 0.25),
            Vec2::new(0.75, 0.75),
            Vec2::new(0.25, 0.75),
        ]
    }

    #[test]
    fn hard_hole_and_window() {
        let hole = Mask::hole(square());
        assert!(hole.is_valid());
        assert_eq!(hole.coverage(Vec2::new(0.5, 0.5)), 0.0);
        assert_eq!(hole.coverage(Vec2::new(0.1, 0.1)), 1.0);
        let window = Mask::window(square());
        assert_eq!(window.coverage(Vec2::new(0.5, 0.5)), 1.0);
        assert_eq!(window.coverage(Vec2::new(0.1, 0.1)), 0.0);
    }

    #[test]
    fn contains_handles_concave_polygons() {
        // A "C" shape.
        let c = Mask::hole(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 0.3),
            Vec2::new(0.3, 0.3),
            Vec2::new(0.3, 0.7),
            Vec2::new(1.0, 0.7),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        assert!(c.contains(Vec2::new(0.1, 0.5)));
        assert!(!c.contains(Vec2::new(0.6, 0.5)));
        assert!(c.contains(Vec2::new(0.6, 0.1)));
    }

    #[test]
    fn feather_ramps_across_the_edge() {
        let mut m = Mask::hole(square());
        m.feather = 0.1;
        // 0.05 inside the left edge: signed = +0.05 -> inside_amount 1.0 -> coverage 0
        assert!((m.coverage(Vec2::new(0.30, 0.5)) - 0.0).abs() < 1e-9);
        // exactly on the edge: 0.5
        assert!((m.coverage(Vec2::new(0.25, 0.5)) - 0.5).abs() < 1e-9);
        // 0.05 outside: 1.0
        assert!((m.coverage(Vec2::new(0.20, 0.5)) - 1.0).abs() < 1e-9);
        // 0.025 outside: 0.75
        assert!((m.coverage(Vec2::new(0.225, 0.5)) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn invalid_masks_are_transparent() {
        let two = Mask::hole(vec![Vec2::ZERO, Vec2::new(1.0, 1.0)]);
        assert!(!two.is_valid());
        assert_eq!(two.coverage(Vec2::new(0.5, 0.5)), 1.0);
        assert!(!two.contains(Vec2::new(0.5, 0.5)));
        let empty = Mask::hole(vec![]);
        assert_eq!(empty.edge_distance(Vec2::ZERO), f64::INFINITY);
        let mut nan = Mask::hole(square());
        nan.feather = f64::NAN;
        assert!(!nan.is_valid());
    }

    #[test]
    fn segment_distance_cases() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(1.0, 0.0);
        assert!((segment_distance(Vec2::new(0.5, 1.0), a, b) - 1.0).abs() < 1e-12);
        assert!((segment_distance(Vec2::new(2.0, 0.0), a, b) - 1.0).abs() < 1e-12);
        assert!((segment_distance(Vec2::new(-1.0, 0.0), a, b) - 1.0).abs() < 1e-12);
        assert!((segment_distance(Vec2::new(3.0, 4.0), a, a) - 5.0).abs() < 1e-12);
        let m = Mask::hole(square());
        assert!((m.edge_distance(Vec2::new(0.5, 0.5)) - 0.25).abs() < 1e-12);
    }

    #[test]
    fn combined_masks_multiply() {
        let hole = Mask::hole(square());
        let window = Mask::window(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let masks = [hole, window];
        assert_eq!(combined_coverage(&masks, Vec2::new(0.5, 0.5)), 0.0);
        assert_eq!(combined_coverage(&masks, Vec2::new(0.1, 0.1)), 1.0);
        assert_eq!(combined_coverage(&masks, Vec2::new(1.5, 0.1)), 0.0);
        assert_eq!(combined_coverage(&[], Vec2::ZERO), 1.0);
    }

    #[test]
    fn serde_defaults() {
        let m: Mask =
            toml::from_str("points = [{x = 0.0, y = 0.0}, {x = 1.0, y = 0.0}, {x = 1.0, y = 1.0}]")
                .unwrap();
        assert!(m.subtract);
        assert_eq!(m.feather, 0.0);
    }

    #[test]
    fn row_crossings_handles_concave_and_vertices_on_scanline() {
        let c = Mask::hole(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 0.3),
            Vec2::new(0.3, 0.3),
            Vec2::new(0.3, 0.7),
            Vec2::new(1.0, 0.7),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let mut xs = Vec::new();
        c.row_crossings(0.15, &mut xs);
        assert_eq!(xs, vec![0.0, 1.0]);
        c.row_crossings(0.5, &mut xs);
        assert_eq!(xs, vec![0.0, 0.3]);
        // Horizontal edge at y = 0.3: crossings still pair cleanly with even count.
        c.row_crossings(0.3, &mut xs);
        assert_eq!(xs.len() % 2, 0);
        // Outside polygon vertically.
        c.row_crossings(1.5, &mut xs);
        assert!(xs.is_empty());
        // Diamond vertex exactly on y = 0.5: two edges cross y = 0.5 at x = 0.5, leaving empty [0.5, 0.5].
        let diamond = Mask::hole(vec![
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 0.5),
            Vec2::new(0.5, 1.0),
            Vec2::new(0.0, 0.5),
        ]);
        diamond.row_crossings(0.5, &mut xs);
        assert_eq!(xs, vec![0.0, 1.0]);
        diamond.row_crossings(0.0, &mut xs);
        assert_eq!(xs, vec![0.5, 0.5]);
        diamond.row_crossings(1.0, &mut xs);
        assert!(xs.is_empty());
    }
    #[test]
    fn walk_area_clamps_cap_nudges_and_roundtrips() {
        let mut area = WalkArea::new(
            "sofa-path",
            "Path to the sofa",
            "out-1",
            vec![
                Vec2::new(0.2, 0.2),
                Vec2::new(0.6, 0.2),
                Vec2::new(0.6, 0.8),
                Vec2::new(0.2, 0.8),
            ],
        );
        assert!(area.is_valid());
        assert!((area.ceiling_at(Vec2::new(0.4, 0.5)) - WALK_AREA_CAP).abs() < 1e-12);
        assert!((area.ceiling_at(Vec2::new(0.9, 0.9)) - 1.0).abs() < 1e-12);
        // Never allowed brighter than 40 %, even if a file asks for 0.9 or NaN.
        area.cap = 0.9;
        assert!((area.effective_cap() - WALK_AREA_CAP).abs() < 1e-12);
        area.cap = f64::NAN;
        assert!(area.effective_cap().abs() < 1e-12);
        area.cap = WALK_AREA_CAP;
        area.nudge(0.1, -0.05);
        assert!((area.points[0].x - 0.3).abs() < 1e-12);
        assert!((area.points[0].y - 0.15).abs() < 1e-12);
        let toml_text = toml::to_string(&area).unwrap();
        let back: WalkArea = toml::from_str(&toml_text).unwrap();
        assert_eq!(back, area);
    }
}
