//! Surfaces from patches of one colour, closed edges and circles.
//!
//! This sees what four straight sides cannot say: round things, and outlines with a corner cut
//! out. On a drawn or evenly lit photo it is enough by itself; on a real one most patches fray.

use super::{names, outline, FindSettings, Suggestion, SuggestionKind};
use crate::{
    facets,
    features::{self, shapes},
    Gray, Rgba,
};
use lumap_core::geom::Vec2;

/// Two outlines that share this much are one.
const SAME: f64 = 0.8;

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
    for closed in features::contours(&edges) {
        let area = features::polygon_area(&closed);
        if area >= min && area <= max {
            if let Some(c) = candidate(&closed, area, total, 0.7) {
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
            .any(|prev| outline::share(&prev.points, &item.points) >= SAME)
        {
            kept.push(item);
        }
    }
    let mut out = kept;
    names::by_shape(&mut out, f64::from(photo.width), f64::from(photo.height));
    out
}
