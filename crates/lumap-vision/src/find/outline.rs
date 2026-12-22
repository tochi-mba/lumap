//! Outlines compared, cut and grown.

use crate::features::{point_in_polygon, polygon_area};
use lumap_core::geom::Vec2;

/// The upright box round an outline.
pub(super) fn bounds(outline: &[Vec2]) -> (Vec2, Vec2) {
    let none = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
    outline.iter().fold(none, |(lo, hi), p| {
        (
            Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
            Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    })
}

/// Its middle: the mean of its corners.
pub(super) fn middle(outline: &[Vec2]) -> Vec2 {
    let sum = outline.iter().fold(Vec2::ZERO, |a, &p| a + p);
    sum * (1.0 / outline.len().max(1) as f64)
}

/// The outline drawn larger (over 1) or smaller about its middle.
pub(super) fn grown(outline: &[Vec2], by: f64) -> Vec<Vec2> {
    let centre = middle(outline);
    outline
        .iter()
        .map(|&p| centre + (p - centre) * by)
        .collect()
}

/// Whether it turns the same way at every corner. A quad whose sides cross does not.
pub(super) fn is_convex(outline: &[Vec2]) -> bool {
    let n = outline.len();
    let turns = |sign: f64| {
        (0..n).all(|i| {
            let (a, b, c) = (outline[i], outline[(i + 1) % n], outline[(i + 2) % n]);
            sign * (b - a).cross(c - b) > -1e-9
        })
    };
    n >= 3 && (turns(1.0) || turns(-1.0))
}

/// The part of `outline` inside `window`, which must be convex.
pub(super) fn cut(outline: &[Vec2], window: &[Vec2]) -> Vec<Vec2> {
    let n = window.len();
    let mut turn = 0.0;
    for i in 0..n {
        turn += window[i].cross(window[(i + 1) % n]);
    }
    let sign = if turn >= 0.0 { 1.0 } else { -1.0 };
    let mut out = outline.to_vec();
    for i in 0..n {
        let (a, along) = (window[i], window[(i + 1) % n] - window[i]);
        let side = |p: Vec2| sign * along.cross(p - a);
        let from = std::mem::take(&mut out);
        for (k, &p) in from.iter().enumerate() {
            let q = from[(k + 1) % from.len()];
            let (s, t) = (side(p), side(q));
            if s >= 0.0 {
                out.push(p);
            }
            if (s >= 0.0) != (t >= 0.0) {
                out.push(p.lerp(q, s / (s - t)));
            }
        }
    }
    out
}

/// What two outlines have in common, over the ground they cover together.
pub(super) fn share(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.len() < 3 || b.len() < 3 {
        return 0.0;
    }
    let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
    if ahi.x <= blo.x || bhi.x <= alo.x || ahi.y <= blo.y || bhi.y <= alo.y {
        return 0.0;
    }
    let both = if is_convex(b) {
        polygon_area(&cut(a, b))
    } else if is_convex(a) {
        polygon_area(&cut(b, a))
    } else {
        return share_by_grid(a, b);
    };
    let together = polygon_area(a) + polygon_area(b) - both;
    if together > 0.0 {
        both / together
    } else {
        0.0
    }
}

/// [`share`] for two outlines that both turn inwards somewhere, by looking at 40 by 40 places.
fn share_by_grid(a: &[Vec2], b: &[Vec2]) -> f64 {
    let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
    let lo = Vec2::new(alo.x.min(blo.x), alo.y.min(blo.y));
    let hi = Vec2::new(ahi.x.max(bhi.x), ahi.y.max(bhi.y));
    let (mut both, mut either) = (0u32, 0u32);
    for k in 0..1600u32 {
        let p = Vec2::new(
            lo.x + (hi.x - lo.x) * (f64::from(k % 40) + 0.5) / 40.0,
            lo.y + (hi.y - lo.y) * (f64::from(k / 40) + 0.5) / 40.0,
        );
        let (one, two) = (point_in_polygon(p, a), point_in_polygon(p, b));
        both += u32::from(one && two);
        either += u32::from(one || two);
    }
    f64::from(both) / f64::from(either.max(1))
}

/// How much of `inner` lies in `outer`, 0 to 1. `outer` must be convex; if not, 0.
pub(super) fn part_inside(inner: &[Vec2], outer: &[Vec2]) -> f64 {
    let area = polygon_area(inner);
    if area <= 0.0 || !is_convex(outer) {
        return 0.0;
    }
    polygon_area(&cut(inner, outer)) / area
}
