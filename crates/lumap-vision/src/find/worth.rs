//! Which shapes are one lit surface, and in what order a person should see them.

use super::outline::{bounds, share};
use super::{names, FindSettings, Found, Nothing, Source, Suggestion, SuggestionKind, Weighed};
use crate::correspondence::Correspondence;
use crate::features::polygon_area;
use lumap_core::geom::Vec2;

/// The most shown at once.
const FIRST: usize = 6;
/// Two outlines that share this much are one place: four-sided ones, and any others.
const ONE: f64 = 0.75;
const SAME: f64 = 0.8;
/// The most of an outline that may run along the border of the light. More is the projector's
/// own rectangle with a side of the room in it; a real thing cut off by the picture has less.
const BORDER: f64 = 0.45;
/// The least of an outline that must show an edge for a shape to be among the first.
const SHOWS: f64 = 0.65;
const LEAST_SIDE: f64 = 0.3;

/// Why a shape is not one lit surface, if it is not.
fn refused(w: &Weighed) -> Option<Nothing> {
    let own = w.placed > 0.0 && w.placed < 1.0;
    if w.light.1 < 0.15 || w.border > BORDER {
        Some(Nothing::Dark)
    } else if w.beyond > 0.05 || (own && w.on_plane < 0.6) {
        Some(Nothing::NotFlat)
    } else {
        None
    }
}

/// How much a shape is worth showing.
fn worth(w: &Weighed, whole: f64) -> f64 {
    let area = polygon_area(&w.offer.points) / whole.max(1.0);
    let sure = w.shown.powi(12) * area.powf(0.4) * (0.4 + 0.6 * w.closed);
    match w.source {
        Source::Patch => 0.3 * sure,
        Source::Lines | Source::Ground if w.backed => 3.0 * sure,
        Source::Lines | Source::Ground => sure,
    }
}

/// When a shape's turn comes: 0 for the sure ones, 1 for the less sure, 2 for the narrow strips.
fn turn(w: &Weighed, width: f64) -> u8 {
    let (lo, hi) = bounds(&w.offer.points);
    if (hi.x - lo.x).min(hi.y - lo.y) < 0.06 * width {
        2
    } else {
        let sure =
            w.shown >= SHOWS && w.least >= LEAST_SIDE && w.offer.kind != SuggestionKind::Polygon;
        u8::from(!sure)
    }
}

/// Whether two sides lie on the same line and overlap.
fn same_side(p: Vec2, q: Vec2, u: Vec2, v: Vec2, near: f64) -> bool {
    let long = u.distance(v).max(1e-9);
    let along = (v - u) * (1.0 / long);
    let (s, t) = ((p - u).dot(along), (q - u).dot(along));
    along.cross(p - u).abs() < near
        && along.cross(q - u).abs() < near
        && s.max(t).min(long) - s.min(t).max(0.0) > 0.3 * long.min(p.distance(q))
}

fn outline_sides(o: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    (0..o.len()).map(move |i| (o[i], o[(i + 1) % o.len()]))
}

/// Whether two four-sided outlines have three sides on the same lines: the same place with one
/// side taken from another edge.
fn three_sides(a: &[Vec2], b: &[Vec2], near: f64) -> bool {
    let same = outline_sides(a)
        .filter(|&(p, q)| outline_sides(b).any(|(u, v)| same_side(p, q, u, v, near)))
        .count();
    a.len() == 4 && b.len() == 4 && same >= 3
}

/// Whether every side of four-sided `a` already lies on a side of some accepted quad in `offers`.
fn borrowed_sides(a: &[Vec2], offers: &[Suggestion], near: f64) -> bool {
    a.len() == 4
        && outline_sides(a).all(|(p, q)| {
            offers
                .iter()
                .filter(|o| o.kind == SuggestionKind::Quad && o.points.len() == 4)
                .any(|o| outline_sides(&o.points).any(|(u, v)| same_side(p, q, u, v, near)))
        })
}

/// Whether `w` is a place already in the list, or a chimera built purely from lines of accepted
/// quads.
fn is_known(w: &Weighed, offers: &[Suggestion], width: f64) -> bool {
    let new = &w.offer;
    let near = 0.008 * width;
    if offers.iter().any(|o| {
        let quads = new.kind == SuggestionKind::Quad && o.kind == SuggestionKind::Quad;
        let both = share(&o.points, &new.points);
        if quads {
            both > ONE || (both > 0.3 && three_sides(&new.points, &o.points, near))
        } else {
            both > SAME
        }
    }) {
        return true;
    }
    w.source == Source::Lines
        && (w.closed < 0.75 || (!w.backed && w.across > 0.9 && w.least < 0.95))
        && borrowed_sides(&new.points, offers, near)
}

/// Throws out what is not one surface, takes each place once and puts the rest in order.
pub(super) fn choose(shapes: &[Weighed], map: &Correspondence, s: &FindSettings) -> Found {
    let size = (f64::from(map.proj_w), f64::from(map.proj_h));
    let mut why = Nothing::NotFlat;
    let mut order: Vec<(u8, f64, &Weighed)> = Vec::new();
    for w in shapes {
        match refused(w) {
            Some(reason) => why = reason,
            None => order.push((turn(w, size.0), worth(w, size.0 * size.1), w)),
        }
    }
    order.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut offers: Vec<Suggestion> = Vec::new();
    let mut first = 0;
    for (turn, _, w) in order {
        if offers.len() == s.max {
            break;
        }
        if !is_known(w, &offers, size.0) {
            offers.push(w.offer.clone());
            first += usize::from(turn == 0 && first < FIRST);
        }
    }
    names::give(&mut offers, size.0, size.1);
    Found {
        first,
        nothing: offers.is_empty().then_some(why),
        offers,
    }
}
