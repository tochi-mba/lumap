//! Find ranked quads, polygons and circles in a projector-eye photograph.
use crate::{
    facets,
    features::{self, shapes},
    Gray, Rgba,
};
use lumap_core::geom::Vec2;
/// Shape of a suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionKind {
    /// Four-corner perspective quad.
    Quad,
    /// General simplified polygon.
    Polygon,
    /// Fitted circle.
    Circle,
}
/// A ranked mapping suggestion.
#[derive(Debug, Clone)]
pub struct Suggestion {
    /// Detected shape family.
    pub kind: SuggestionKind,
    /// Outline control points in projector pixels.
    pub points: Vec<Vec2>,
    /// Confidence/ranking score in `0..=1`.
    pub score: f64,
    /// Short human-readable description.
    pub label: String,
}
/// Surface-finder limits.
#[derive(Debug, Clone, Copy)]
pub struct FindSettings {
    /// Maximum number of suggestions to return.
    pub max: usize,
    /// Minimum surface area as a fraction of the projector frame.
    pub min_area_fraction: f64,
    /// Maximum surface area as a fraction of the projector frame.
    pub max_area_fraction: f64,
}
impl Default for FindSettings {
    fn default() -> Self {
        Self {
            max: 12,
            min_area_fraction: 0.002,
            max_area_fraction: 0.85,
        }
    }
}
fn candidate(points: &[Vec2], area: f64, total: f64, flatness: f64) -> Option<Suggestion> {
    let fit = shapes::quad_from_outline(points);
    if let Some(q) = fit.filter(shapes::is_quad_like) {
        return Some(Suggestion {
            kind: SuggestionKind::Quad,
            points: q.quad.to_vec(),
            score: (0.55 + 0.25 * flatness + 0.2 * (area / total).sqrt()).min(1.0),
            label: "Flat face".into(),
        });
    }
    let simplified = features::simplify(points, 2.0, true);
    (simplified.len() >= 3).then(|| Suggestion {
        kind: SuggestionKind::Polygon,
        points: simplified,
        score: (0.35 + 0.35 * flatness + 0.2 * (area / total).sqrt()).min(1.0),
        label: "Object".into(),
    })
}
/// Finds useful surfaces from flat colour regions, closed edges and circles.
pub fn find_surfaces(photo: &Rgba, corr: Option<&[[f32; 2]]>, s: &FindSettings) -> Vec<Suggestion> {
    if !photo.is_consistent() {
        return Vec::new();
    }
    let total = f64::from(photo.width) * f64::from(photo.height);
    let min = total * s.min_area_fraction;
    let max = total * s.max_area_fraction;
    let mut out: Vec<_> = facets::segment(
        photo,
        corr,
        &facets::FacetSettings {
            min_area: min,
            ..Default::default()
        },
    )
    .into_iter()
    .filter(|f| f.area <= max)
    .filter_map(|f| candidate(&f.outline, f.area, total, f.flatness))
    .collect();
    let grey = Gray::from_rgba(photo);
    let edges = features::canny(&features::blur(&grey, 1.0), 25.0, 65.0);
    for outline in features::contours(&edges) {
        let area = features::polygon_area(&outline);
        if area >= min && area <= max {
            if let Some(c) = candidate(&outline, area, total, 0.7) {
                out.push(c);
            }
        }
    }
    let max_r = f64::from(photo.width.min(photo.height)) * 0.35;
    for (c, r, score) in features::hough_circles(&edges, 6.0, max_r, 0.55) {
        let points = (0..32)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / 32.0;
                Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        out.push(Suggestion {
            kind: SuggestionKind::Circle,
            points,
            score,
            label: "Round".into(),
        });
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(s.max);
    name_suggestions(&mut out, f64::from(photo.width), f64::from(photo.height));
    out
}

/// Gives each suggestion a name a person can find on the wall: its shape and where it sits
/// (`"Tall panel, left"`, `"Round, top right"`). Repeated names get a number (`"... 2"`).
fn name_suggestions(out: &mut [Suggestion], w: f64, h: f64) {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for s in out.iter_mut() {
        let base = describe(s, w, h);
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        s.label = if *n == 1 { base } else { format!("{base} {n}") };
    }
}

/// Shape and position of one suggestion in plain words.
fn describe(s: &Suggestion, w: f64, h: f64) -> String {
    if s.points.is_empty() || w <= 0.0 || h <= 0.0 {
        return s.label.clone();
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &s.points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let share = (bw * bh) / (w * h);
    let aspect = bw / bh;
    let shape = match s.kind {
        SuggestionKind::Circle => "Round",
        SuggestionKind::Quad if share > 0.25 => "Large panel",
        SuggestionKind::Quad if aspect < 0.6 => "Tall panel",
        SuggestionKind::Quad if aspect > 1.8 => "Wide panel",
        SuggestionKind::Quad => "Panel",
        SuggestionKind::Polygon if aspect < 0.6 => "Tall shape",
        SuggestionKind::Polygon if aspect > 1.8 => "Wide shape",
        SuggestionKind::Polygon => "Shape",
    };
    let (cx, cy) = ((x0 + x1) / (2.0 * w), (y0 + y1) / (2.0 * h));
    let col = if cx < 0.36 {
        "left"
    } else if cx > 0.64 {
        "right"
    } else {
        ""
    };
    let row = if cy < 0.36 {
        "top"
    } else if cy > 0.64 {
        "bottom"
    } else {
        ""
    };
    let place = match (row, col) {
        ("", "") => "middle".to_string(),
        ("", c) => c.to_string(),
        (r, "") => r.to_string(),
        (r, c) => format!("{r} {c}"),
    };
    format!("{shape}, {place}")
}

#[cfg(test)]
mod naming_tests {
    use super::*;

    fn quad(x0: f64, y0: f64, x1: f64, y1: f64) -> Suggestion {
        Suggestion {
            kind: SuggestionKind::Quad,
            points: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            score: 1.0,
            label: "Flat face".into(),
        }
    }

    #[test]
    fn suggestions_are_named_by_shape_and_place_and_numbered_when_repeated() {
        let mut v = vec![
            quad(10.0, 100.0, 60.0, 400.0),
            quad(20.0, 110.0, 70.0, 410.0),
            quad(700.0, 20.0, 900.0, 80.0),
            quad(380.0, 200.0, 520.0, 300.0),
        ];
        name_suggestions(&mut v, 1000.0, 500.0);
        assert_eq!(v[0].label, "Tall panel, left");
        assert_eq!(v[1].label, "Tall panel, left 2");
        assert_eq!(v[2].label, "Wide panel, top right");
        assert_eq!(v[3].label, "Panel, middle");
    }
}
