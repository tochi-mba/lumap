//! Two things that touch are both kept: a shelf and the wall under it, a door and its frame.
//!
//! Outlines are found to a pixel or two, so neighbours nearly always lie a sliver over each
//! other. The sliver is taken off the smaller one by moving one of its own sides in, which
//! keeps its shape. Only a face that lies mostly on another is the same thing found twice.

use super::build::{CandidateFace, EdgeHint};
use super::validate::{
    polygon_intersection_area, segments_intersect, self_intersects, OVERLAP_PX2,
};
use crate::features::{point_in_polygon, polygon_area};
use lumap_core::geom::Vec2;

/// The most of the smaller of two faces that may lie on the other for them to be two things.
const TOUCHING: f64 = 0.25;
/// The least of a face that must be left once it is moved off its neighbours.
const LEFT: f64 = 0.5;
/// The most sides moved in to clear one neighbour: a thing in the bend of an L needs two.
const SIDES: usize = 4;
/// How much worse a pixel still shared is than a pixel given up.
const SHARED_COSTS: f64 = 10.0;

/// `face` moved off `others`, or `None` when it is mostly the same thing as one of them.
pub(super) fn beside<'a>(
    mut face: CandidateFace,
    others: impl Iterator<Item = &'a CandidateFace>,
) -> Option<CandidateFace> {
    let whole = polygon_area(&face.outline);
    if !whole.is_finite() || whole <= 1.0 {
        return None;
    }
    let mut checked: Vec<&'a [Vec2]> = Vec::new();
    for other in others {
        let other_area = polygon_area(&other.outline);
        let shared = polygon_intersection_area(&face.outline, &other.outline);
        if !shared.is_finite() || !other_area.is_finite() || other_area <= 1.0 {
            continue;
        }
        if shared <= OVERLAP_PX2 {
            checked.push(&other.outline);
            continue;
        }
        let smaller = polygon_area(&face.outline).min(other_area);
        if !smaller.is_finite() || smaller <= 1.0 || shared > TOUCHING * smaller {
            return None;
        }
        face = moved_off(face, &other.outline)?;
        checked.push(&other.outline);
    }
    let left = polygon_area(&face.outline);
    if !left.is_finite() || left < LEFT * whole {
        return None;
    }
    // Confirm no residual overlap remains against any previously checked neighbour on noisy scans.
    let clean = checked.into_iter().all(|other| {
        let shared = polygon_intersection_area(&face.outline, other);
        shared.is_finite() && shared <= OVERLAP_PX2
    });
    clean.then_some(face)
}

/// `face` with as few and as small moves of its sides as take it off `other`.
fn moved_off(mut face: CandidateFace, other: &[Vec2]) -> Option<CandidateFace> {
    for _ in 0..SIDES {
        let shared = polygon_intersection_area(&face.outline, other);
        let mut best: Option<(f64, f64, CandidateFace)> = None;
        let corners = shared_corners(&face.outline, other);
        for side in 0..face.outline.len() {
            for at in &corners {
                let Some(cut) = side_moved_to(&face, side, *at) else {
                    continue;
                };
                let still = polygon_intersection_area(&cut.outline, other);
                let worth = polygon_area(&cut.outline) - SHARED_COSTS * still;
                if still < shared && best.as_ref().is_none_or(|(w, _, _)| worth > *w) {
                    best = Some((worth, still, cut));
                }
            }
        }
        let (_, still, cut) = best?;
        face = cut;
        if still <= OVERLAP_PX2 {
            return Some(face);
        }
    }
    None
}

/// The corners of what two outlines share.
fn shared_corners(a: &[Vec2], b: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = a
        .iter()
        .filter(|p| point_in_polygon(**p, b))
        .chain(b.iter().filter(|p| point_in_polygon(**p, a)))
        .copied()
        .collect();
    for i in 0..a.len() {
        for j in 0..b.len() {
            let (a1, b1) = (a[(i + 1) % a.len()], b[(j + 1) % b.len()]);
            out.extend(segments_intersect(a[i], a1, b[j], b1));
        }
    }
    out
}

/// `face` with its side from corner `side` moved in, without turning, until it runs through
/// `at`. `None` when `at` is not inside that side, or no face is left.
fn side_moved_to(face: &CandidateFace, side: usize, at: Vec2) -> Option<CandidateFace> {
    let outline = &face.outline;
    let n = outline.len();
    let (from, along) = (outline[side], outline[(side + 1) % n] - outline[side]);
    let along_len = along.length();
    let turning: f64 = (0..n).map(|i| outline[i].cross(outline[(i + 1) % n])).sum();
    if !along_len.is_finite() || along_len < 1e-6 || !turning.is_finite() || turning.abs() < 1e-9 {
        return None;
    }
    let inward = Vec2::new(-along.y, along.x).scale(turning.signum() / along_len);
    let depth = (at - from).dot(inward);
    if depth <= 1e-9 {
        return None;
    }
    let hint = |i: usize| face.edge_hints.get(i).cloned().unwrap_or_default();
    let mut kept: Vec<(Vec2, EdgeHint)> = Vec::with_capacity(n + 1);
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let (da, db) = (
            (a - from).dot(inward) - depth,
            (b - from).dot(inward) - depth,
        );
        if da >= 0.0 {
            kept.push((a, hint(i)));
        }
        if (da >= 0.0) != (db >= 0.0) {
            // Leaving, the next side is the one that moved; coming back, it is this one.
            let next = if da >= 0.0 { hint(side) } else { hint(i) };
            kept.push((a.lerp(b, da / (da - db)), next));
        }
    }
    // A corner the cut all but touches would leave a side too short to have a direction.
    kept.dedup_by(|next, last| {
        let same = next.0.distance(last.0) < 1.0;
        if same {
            last.1 = next.1.clone();
        }
        same
    });
    if kept.len() > 3 && kept[0].0.distance(kept[kept.len() - 1].0) < 1.0 {
        kept.pop();
    }
    let (outline, edge_hints): (Vec<Vec2>, Vec<EdgeHint>) = kept.into_iter().unzip();
    let whole = outline.len() >= 3 && polygon_area(&outline) > 1.0 && !self_intersects(&outline);
    whole.then(|| CandidateFace {
        outline,
        edge_hints,
        ..face.clone()
    })
}
