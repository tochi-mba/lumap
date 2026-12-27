//! Which shapes are one lit surface, and in what order a person should see them.

use super::outline::{bounds, share};
use super::{names, FindSettings, Found, Nothing, Source, Suggestion, SuggestionKind, Weighed};
use crate::correspondence::Correspondence;
use crate::features::{point_in_polygon, polygon_area};
use lumap_core::geom::Vec2;

/// Tunable worth and refusal thresholds for choosing up to ten surfaces worth lighting.
/// Kept in one table so the bench can tune them by measurement.
#[derive(Debug, Clone, Copy)]
pub struct WorthTable {
    /// Maximum surfaces offered up front in the main list.
    pub max_chosen: usize,
    /// Minimum shorter side in projector pixels.
    pub min_side_px: f64,
    /// Maximum projective stretch before a face is refused as too slanted.
    pub max_stretch: f64,
    /// Non-plain-wall shapes covering more than this share of the projector frame are refused.
    pub max_frame_share: f64,
    /// Most of an outline that may run along the border of the projector's light.
    pub max_border_share: f64,
    /// Minimum light share (of white) for a place to count as lit.
    pub min_light_share: f64,
    /// Minimum share of readings on one plane for a placed shape.
    pub min_on_plane: f64,
    /// Maximum fraction a corner may fall outside the projector frame.
    pub max_beyond: f64,
    /// Overlap threshold treating two shapes on one plane as near-duplicates.
    pub dup_overlap: f64,
    /// Overlap threshold for two four-sided shapes.
    pub quad_overlap: f64,
    /// Greedy stop: halt when the next pick adds less than this share of the first.
    pub min_marginal_share: f64,
    /// Outline edge share for sure shapes.
    pub min_edge_shown: f64,
    /// Weakest-side edge share for sure shapes.
    pub min_least_side: f64,
}

/// Starting worth and refusal thresholds.
pub const WORTH_TABLE: WorthTable = WorthTable {
    max_chosen: 10,
    min_side_px: 60.0,
    max_stretch: crate::square::SHALLOW,
    max_frame_share: 0.95,
    max_border_share: 0.50,
    min_light_share: 0.15,
    min_on_plane: 0.60,
    max_beyond: 0.05,
    dup_overlap: 0.80,
    quad_overlap: 0.75,
    min_marginal_share: 0.20,
    min_edge_shown: 0.65,
    min_least_side: 0.30,
};

/// Plain-English reason a candidate shape was left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOutReason {
    /// Shorter side is below `min_side_px`.
    TooSmall,
    /// Projective stretch exceeds `max_stretch`.
    TooSlanted,
    /// Covers almost the entire projector picture.
    WholeFrame,
    /// More than half of the outline lies along the projector's light border.
    MostlyEdge,
    /// Outside the projector's light.
    Dark,
    /// Readings do not fit one flat surface.
    NotFlat,
}

impl LeftOutReason {
    /// Short plain-English wording (no scores or percentages).
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::TooSmall => "Too small to light",
            Self::TooSlanted => "Too slanted",
            Self::WholeFrame => "Almost the whole picture",
            Self::MostlyEdge => "Mostly the edge of the projector's light",
            Self::Dark => "Outside the projector's light",
            Self::NotFlat => "Not one flat surface",
        }
    }

    fn into_nothing(self) -> Nothing {
        match self {
            Self::Dark | Self::MostlyEdge => Nothing::Dark,
            Self::TooSmall | Self::TooSlanted | Self::WholeFrame | Self::NotFlat => {
                Nothing::NotFlat
            }
        }
    }
}

/// Checks whether a measured projective `stretch` exceeds [`WORTH_TABLE`]'s `max_stretch`.
#[must_use]
pub fn refuse_stretch(stretch: f64) -> Option<LeftOutReason> {
    (stretch.is_finite() && stretch > WORTH_TABLE.max_stretch).then_some(LeftOutReason::TooSlanted)
}

/// Why a shape is not one lit surface, if it is not.
fn refused(w: &Weighed, size: (f64, f64), t: &WorthTable) -> Option<LeftOutReason> {
    if w.offer.points.len() < 3
        || w.offer
            .points
            .iter()
            .any(|p| !p.x.is_finite() || !p.y.is_finite())
        || !w.light.0.is_finite()
        || !w.light.1.is_finite()
        || !w.border.is_finite()
        || !w.beyond.is_finite()
        || !w.on_plane.is_finite()
        || !w.closed.is_finite()
        || !w.shown.is_finite()
        || !w.least.is_finite()
        || !w.across.is_finite()
        || !w.placed.is_finite()
    {
        return Some(LeftOutReason::NotFlat);
    }
    let whole = (size.0 * size.1).max(1.0);
    let area_share = polygon_area(&w.offer.points) / whole;
    let (lo, hi) = bounds(&w.offer.points);
    let short_side = (hi.x - lo.x).min(hi.y - lo.y);
    if !area_share.is_finite() || !short_side.is_finite() {
        return Some(LeftOutReason::NotFlat);
    }
    let own = w.placed > 0.0 && w.placed < 1.0;
    if w.light.1 < t.min_light_share {
        Some(LeftOutReason::Dark)
    } else if w.border > t.max_border_share {
        Some(LeftOutReason::MostlyEdge)
    } else if w.beyond > t.max_beyond || (own && w.on_plane < t.min_on_plane) {
        Some(LeftOutReason::NotFlat)
    } else if short_side < t.min_side_px {
        Some(LeftOutReason::TooSmall)
    } else if area_share > t.max_frame_share {
        Some(LeftOutReason::WholeFrame)
    } else {
        None
    }
}

/// Base worth score in `0..=1`: `sqrt(area) * light * focus * seen * kind`.
fn worth(w: &Weighed, whole: f64) -> f64 {
    let area = (polygon_area(&w.offer.points) / whole.max(1.0))
        .clamp(0.0, 1.0)
        .sqrt();
    let light = w.light.0.clamp(0.0, 1.0);
    let focus = (0.4 + 0.6 * w.closed).clamp(0.0, 1.0);
    let seen = w.shown.clamp(0.0, 1.0).powi(4);
    let kind = match w.source {
        Source::Patch => 0.15,
        Source::Lines | Source::Ground if w.backed => 1.0,
        Source::Lines | Source::Ground => 0.35,
    };
    let score = area * light * focus * seen * kind;
    if score.is_finite() {
        score
    } else {
        0.0
    }
}

/// When a shape's turn comes: 0 for sure ones, 1 for less sure, 2 for narrow strips.
fn turn(w: &Weighed, width: f64, t: &WorthTable) -> u8 {
    let (lo, hi) = bounds(&w.offer.points);
    if (hi.x - lo.x).min(hi.y - lo.y) < 0.06 * width {
        2
    } else {
        let sure = w.shown >= t.min_edge_shown
            && w.least >= t.min_least_side
            && w.offer.kind != SuggestionKind::Polygon;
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

/// Whether two four-sided outlines have three sides on the same lines.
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

/// Whether `w` is a near-duplicate of a shape already kept, or a chimera of accepted lines.
fn is_known(w: &Weighed, offers: &[Suggestion], width: f64, t: &WorthTable) -> bool {
    let new = &w.offer;
    let near = 0.008 * width;
    if offers.iter().any(|o| {
        let quads = new.kind == SuggestionKind::Quad && o.kind == SuggestionKind::Quad;
        let both = share(&o.points, &new.points);
        if quads {
            both > t.quad_overlap || (both > 0.3 && three_sides(&new.points, &o.points, near))
        } else {
            both >= t.dup_overlap
        }
    }) {
        return true;
    }
    w.source == Source::Lines
        && (w.closed < 0.75 || (!w.backed && w.across > 0.9 && w.least < 0.95))
        && borrowed_sides(&new.points, offers, near)
}

/// Overlap share of `cand` covered by `picked`, or `0.0` when `picked` strictly encloses `cand`
/// (so a panel inside a door keeps its own worth).
fn non_parent_overlap(cand: &[Vec2], picked: &[Vec2]) -> f64 {
    if polygon_area(picked) > polygon_area(cand) * 1.15
        && !cand.is_empty()
        && cand.iter().all(|p| point_in_polygon(*p, picked))
    {
        return 0.0;
    }
    share(cand, picked)
}

/// Throws out what is not one surface, removes near-duplicates, greedily picks up to
/// `t.max_chosen` surfaces by marginal worth, and keeps extras afterwards for `More found`.
pub(super) fn choose_with_table(
    shapes: &[Weighed],
    map: &Correspondence,
    s: &FindSettings,
    t: &WorthTable,
) -> Found {
    let size = (f64::from(map.proj_w), f64::from(map.proj_h));
    let whole = size.0 * size.1;
    let mut why = Nothing::NotFlat;
    let mut order: Vec<(u8, f64, &Weighed)> = Vec::new();
    for w in shapes {
        match refused(w, size, t) {
            Some(reason) => why = reason.into_nothing(),
            None => order.push((turn(w, size.0, t), worth(w, whole), w)),
        }
    }
    order.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));

    let mut unique: Vec<(f64, Suggestion)> = Vec::new();
    for (_, score, w) in order {
        let kept: Vec<Suggestion> = unique.iter().map(|(_, o)| o.clone()).collect();
        if !is_known(w, &kept, size.0, t) {
            let mut offer = w.offer.clone();
            offer.score = score.clamp(0.0, 1.0);
            unique.push((score, offer));
        }
    }

    let limit = t.max_chosen.min(s.max);
    let mut picked: Vec<Suggestion> = Vec::new();
    let mut first_worth: Option<f64> = None;
    let mut remaining: Vec<(f64, Suggestion)> = unique;
    while picked.len() < limit && !remaining.is_empty() {
        let best = remaining
            .iter()
            .enumerate()
            .map(|(idx, (base, cand))| {
                let covered = picked
                    .iter()
                    .map(|p| non_parent_overlap(&cand.points, &p.points))
                    .fold(0.0_f64, f64::max);
                (idx, base * (1.0 - covered.clamp(0.0, 1.0)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((idx, marginal)) = best else {
            break;
        };
        let threshold = first_worth.map_or(0.0, |fw| fw * t.min_marginal_share);
        if !marginal.is_finite() || (first_worth.is_some() && marginal < threshold) {
            break;
        }
        let (_, chosen) = remaining.remove(idx);
        if first_worth.is_none() {
            first_worth = Some(marginal);
        }
        picked.push(chosen);
    }

    let first = picked.len();
    let mut offers = picked;
    for (_, extra) in remaining {
        if offers.len() >= s.max {
            break;
        }
        offers.push(extra);
    }
    names::give(&mut offers, size.0, size.1);
    Found {
        first,
        nothing: offers.is_empty().then_some(why),
        offers,
    }
}

/// Chooses surfaces using [`WORTH_TABLE`].
pub(super) fn choose(shapes: &[Weighed], map: &Correspondence, s: &FindSettings) -> Found {
    choose_with_table(shapes, map, s, &WORTH_TABLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ]
    }

    #[test]
    fn non_finite_metrics_and_points_are_refused_and_never_ranked_first() {
        let mut bad = Weighed {
            offer: Suggestion {
                points: quad(100.0, 100.0, 300.0, 300.0),
                kind: SuggestionKind::Quad,
                score: 0.9,
                label: String::new(),
            },
            camera: quad(100.0, 100.0, 300.0, 300.0),
            source: Source::Lines,
            shown: 0.9,
            least: 0.8,
            closed: 0.9,
            backed: true,
            step: (40.0, 60.0),
            across: 0.9,
            read: 0.9,
            light: (0.8, f64::NAN),
            on_plane: 0.9,
            placed: 0.5,
            beyond: 0.0,
            lean: (0.0, 0.0),
            border: 0.0,
        };
        assert_eq!(
            refused(&bad, (1280.0, 720.0), &WORTH_TABLE),
            Some(LeftOutReason::NotFlat)
        );
        bad.light.1 = 0.8;
        bad.offer.points[0].x = f64::NAN;
        assert_eq!(
            refused(&bad, (1280.0, 720.0), &WORTH_TABLE),
            Some(LeftOutReason::NotFlat)
        );
        bad.offer.points.clear();
        assert_eq!(
            refused(&bad, (1280.0, 720.0), &WORTH_TABLE),
            Some(LeftOutReason::NotFlat)
        );
    }
}
