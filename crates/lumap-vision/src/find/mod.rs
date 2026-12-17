//! Find ranked quads, polygons and circles in a wall or camera photograph.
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
    ((3..=12).contains(&simplified.len())).then(|| Suggestion {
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
    .filter(|f| f.area <= max && (corr.is_none() || f.seen > 0.1))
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
    let prep = features::prepared::Prepared::grey(photo);
    out.retain_mut(|item| {
        item.points = shapes::refine_polygon(&prep, &item.points, 4.0);
        if item.kind == SuggestionKind::Polygon && item.points.len() > 12 {
            let simplified = features::simplify(&item.points, 2.0, true);
            if !(3..=12).contains(&simplified.len()) {
                return false;
            }
            item.points = simplified;
        }
        item.score = item.score * 0.8 + 0.2 * shapes::edge_support(&prep, &item.points);
        item.points.len() <= 12
    });
    let max_r = f64::from(photo.width.min(photo.height)) * 0.35;
    for (c, r, score) in features::hough_circles(&edges, 6.0, max_r, 0.55) {
        let (c, r, support, _) =
            shapes::refine_circle(&prep, c, r, 4.0).unwrap_or((c, r, score, 0.0));
        let points = (0..12)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / 12.0;
                Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        out.push(Suggestion {
            kind: SuggestionKind::Circle,
            points,
            score: (score * 0.7 + support * 0.3).clamp(0.0, 1.0),
            label: "Round".into(),
        });
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<Suggestion> = Vec::new();
    for item in out {
        if kept.len() >= s.max {
            break;
        }
        if !kept
            .iter()
            .any(|prev| same_outline(&prev.points, &item.points))
        {
            kept.push(item);
        }
    }
    let mut out = kept;
    name_suggestions(&mut out, f64::from(photo.width), f64::from(photo.height));
    out
}

/// Compare occupied area on a common grid so nested frames remain distinct.
fn same_outline(a: &[Vec2], b: &[Vec2]) -> bool {
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    let bounds = |pts: &[Vec2]| -> (Vec2, Vec2) {
        let (mut lo, mut hi) = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
        for p in pts {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y);
        }
        (lo, hi)
    };
    let (alo, ahi) = bounds(a);
    let (blo, bhi) = bounds(b);
    if ahi.x < blo.x || bhi.x < alo.x || ahi.y < blo.y || bhi.y < alo.y {
        return false;
    }
    let lo = Vec2::new(alo.x.min(blo.x), alo.y.min(blo.y));
    let hi = Vec2::new(ahi.x.max(bhi.x), ahi.y.max(bhi.y));
    let step = (hi - lo) * (1.0 / 20.0);
    if step.x <= 0.0 || step.y <= 0.0 {
        return false;
    }
    let mut union = 0;
    let mut both = 0;
    for y in 0..20 {
        for x in 0..20 {
            let p = lo + Vec2::new((f64::from(x) + 0.5) * step.x, (f64::from(y) + 0.5) * step.y);
            let inside = |poly| features::point_in_polygon(p, poly);
            let (one, two) = (inside(a), inside(b));
            union += usize::from(one || two);
            both += usize::from(one && two);
        }
    }
    union > 0 && both * 5 >= union * 4
}

fn sample_inward(
    map: &crate::correspondence::Correspondence,
    p: Vec2,
    centre: Vec2,
) -> Option<Vec2> {
    if let Some(hit) = map.sample(p) {
        return Some(hit);
    }
    let to_centre = centre - p;
    let len = to_centre.length();
    if len <= 1e-6 {
        return None;
    }
    let dir = to_centre * (1.0 / len);
    for step in [1.0, 2.0, 3.0] {
        if step >= len {
            break;
        }
        if let Some(hit) = map.sample(p + dir * step) {
            return Some(hit);
        }
    }
    None
}

/// Trace on the camera image, rejecting outlines extending outside measured light.
#[must_use]
pub fn from_camera(
    photo: &Rgba,
    map: &crate::correspondence::Correspondence,
    s: &FindSettings,
) -> Vec<Suggestion> {
    if !photo.is_consistent() || photo.width != map.cam_w || photo.height != map.cam_h {
        return Vec::new();
    }
    let proj_total = f64::from(map.proj_w) * f64::from(map.proj_h);
    let min_proj = s.min_area_fraction * proj_total;
    let max_proj = s.max_area_fraction * proj_total;
    let mut out: Vec<Suggestion> = Vec::new();
    for mut item in find_surfaces(
        photo,
        Some(&map.proj),
        &FindSettings {
            max: s.max.saturating_mul(3),
            ..*s
        },
    ) {
        if item.points.is_empty() {
            continue;
        }
        let centre = item.points.iter().fold(Vec2::ZERO, |acc, &p| acc + p)
            * (1.0 / item.points.len() as f64);
        let Some(points) = item
            .points
            .iter()
            .map(|&p| sample_inward(map, p, centre))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let area = features::polygon_area(&points);
        if area < min_proj || area > max_proj || points.len() > 12 {
            continue;
        }
        if out.iter().any(|prev| same_outline(&prev.points, &points)) {
            continue;
        }
        item.points = points;
        out.push(item);
        if out.len() == s.max {
            break;
        }
    }
    name_suggestions(&mut out, f64::from(map.proj_w), f64::from(map.proj_h));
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

    #[test]
    fn from_camera_on_box_room_keeps_clean_non_overlapping_faces() {
        use crate::correspondence::Correspondence;
        use crate::studio::{photograph, truth, CameraModel, Room};
        let (pw, ph, cw, ch) = (640, 360, 640, 360);
        let room = Room::box_on_wall(pw, ph, cw, ch);
        let cam = CameraModel {
            width: cw,
            height: ch,
            blur: 0.3,
            noise: 0.0,
            ..Default::default()
        };
        let white = Gray::from_fn(pw, ph, |_, _| 255);
        let photo = photograph(&room, &white, &cam);
        let mut proj = Vec::with_capacity((cw * ch) as usize);
        let mut conf = Vec::with_capacity((cw * ch) as usize);
        for y in 0..ch {
            for x in 0..cw {
                if let Some(p) = truth(&room, &cam, x, y) {
                    proj.push([p.x as f32, p.y as f32]);
                    conf.push(255);
                } else {
                    proj.push([f32::NAN; 2]);
                    conf.push(0);
                }
            }
        }
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            proj,
            confidence: conf,
            band: Vec::new(),
        };
        let found = from_camera(&photo, &corr, &FindSettings::default());
        assert!(!found.is_empty());
        for s in &found {
            assert!(s.points.len() <= 12, "too many corners: {}", s.points.len());
        }
        for i in 0..found.len() {
            for j in i + 1..found.len() {
                assert!(
                    !same_outline(&found[i].points, &found[j].points),
                    "duplicate suggestions {i} and {j}"
                );
            }
        }
        let Some(top_face) = room.faces.last() else {
            panic!("box room missing top face");
        };
        assert!(
            found
                .iter()
                .any(|s| same_outline(&s.points, &top_face.outline)),
            "missed top box face {:?} in {:?}",
            top_face.outline,
            found.iter().map(|s| &s.points).collect::<Vec<_>>()
        );
    }
}
