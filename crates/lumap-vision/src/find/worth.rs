//! Which shapes are one lit surface, and in what order a person should see them.

use super::outline::{bounds, share};
use super::{names, FindSettings, Found, Nothing, Source, Suggestion, SuggestionKind, Weighed};
use crate::correspondence::Correspondence;
use lumap_core::geom::Vec2;

/// The most shown at once.
const FIRST: usize = 6;
/// Two outlines that share this much are one place: four-sided ones, and any others.
const ONE: f64 = 0.75;
const SAME: f64 = 0.8;

/// Why a shape is not one lit surface, if it is not.
fn refused(w: &Weighed) -> Option<Nothing> {
    if w.light.1 < 0.15 || w.border > 0.99 {
        Some(Nothing::Dark)
    } else if w.beyond > 0.05 || (w.placed > 0.0 && w.placed < 1.0 && w.on_plane < 0.6) {
        Some(Nothing::NotFlat)
    } else {
        None
    }
}

/// How much a shape is worth showing.
fn worth(w: &Weighed, whole: f64) -> f64 {
    let area = crate::features::polygon_area(&w.offer.points) / whole.max(1.0);
    let sure = w.shown.powi(12) * area.sqrt().sqrt().sqrt() * (0.4 + 0.6 * w.closed);
    match w.source {
        Source::Lines | Source::Ground if w.backed => 2.0 * sure,
        Source::Lines | Source::Ground => sure,
        Source::Patch => 0.3 * sure,
    }
}

/// Whether it is so narrow that it comes after everything else.
fn is_strip(points: &[Vec2], width: f64) -> bool {
    let (lo, hi) = bounds(points);
    (hi.x - lo.x).min(hi.y - lo.y) < 0.06 * width
}

/// Throws out what is not one surface, takes each place once and puts the rest in order.
pub(super) fn choose(shapes: &[Weighed], map: &Correspondence, s: &FindSettings) -> Found {
    let size = (f64::from(map.proj_w), f64::from(map.proj_h));
    let mut why = Nothing::NotFlat;
    let mut order: Vec<(bool, f64, &Weighed)> = Vec::new();
    for w in shapes {
        match refused(w) {
            Some(reason) => why = reason,
            None => order.push((
                is_strip(&w.offer.points, size.0),
                worth(w, size.0 * size.1),
                w,
            )),
        }
    }
    order.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut offers: Vec<Suggestion> = Vec::new();
    let mut first = 0;
    for (strip, _, w) in order {
        if offers.len() == s.max {
            break;
        }
        let quad = w.offer.kind == SuggestionKind::Quad;
        let known = offers.iter().any(|o| {
            let both = quad && o.kind == SuggestionKind::Quad;
            share(&o.points, &w.offer.points) > if both { ONE } else { SAME }
        });
        if !known {
            offers.push(w.offer.clone());
            first += usize::from(!strip && first < FIRST);
        }
    }
    names::by_shape(&mut offers, size.0, size.1);
    Found {
        first,
        nothing: offers.is_empty().then_some(why),
        offers,
    }
}
