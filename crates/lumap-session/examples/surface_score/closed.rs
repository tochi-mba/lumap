//! A second experiment, not the finder: the ground inside closed edges. The finder traces the
//! outside of every connected edge, so a panel whose edge touches another's is never seen by
//! itself. Here the ground between the edges is traced instead, by the same edges and sizes.

use super::lines::{carry, distinct, lit, Order, Shape};
use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::features::{self, convex_hull, order_quad, polygon_area};
use lumap_vision::find::Suggestion;
use lumap_vision::Gray;

/// The four corners of an outline's hull that enclose the most, and the outline's share of them.
fn quad(outline: &[Vec2]) -> Option<([Vec2; 4], f64)> {
    let hull = convex_hull(outline);
    let round: f64 = (0..hull.len())
        .map(|i| hull[i].distance(hull[(i + 1) % hull.len()]))
        .sum();
    let mut slack = (0.015 * round).max(1.0);
    let mut few = features::simplify(&hull, slack, true);
    while few.len() > 10 {
        slack *= 1.5;
        few = features::simplify(&hull, slack, true);
    }
    let n = few.len();
    let mut best: Option<([Vec2; 4], f64)> = None;
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                for l in k + 1..n {
                    let c = [few[i], few[j], few[k], few[l]];
                    let area = polygon_area(&c);
                    if best.is_none_or(|b| area > b.1) {
                        best = Some((c, area));
                    }
                }
            }
        }
    }
    best.filter(|b| b.1 > 1.0)
        .map(|(c, area)| (order_quad(c), polygon_area(outline) / area))
}

/// Four-cornered ground between edges, the best first, in projector pixels: `most` of them.
pub fn offered(
    photos: &[&Gray],
    corr: &Correspondence,
    most: usize,
    bridged: &dyn Fn(Vec2) -> Option<Vec2>,
) -> Vec<Suggestion> {
    let Some((_, least)) = lit(corr) else {
        return Vec::new();
    };
    let found = distinct(shapes(photos, least), Order::Large, 100);
    carry(&found, corr, most, bridged)
}

/// Four-cornered ground between edges in the camera's picture, each place perhaps twice.
pub fn shapes(photos: &[&Gray], least: f64) -> Vec<Shape> {
    let mut found = Vec::new();
    for photo in photos {
        // A soft and a hard setting: a faint side closes only in the first.
        for (low, high) in [(25.0, 65.0), (10.0, 30.0)] {
            let edges = features::canny(&features::blur(photo, 1.0), low, high);
            let (w, h) = (edges.width as usize, edges.height as usize);
            let mut ground = edges.clone();
            for (i, out) in ground.data.iter_mut().enumerate() {
                // Edges run corner to corner, so ground must not slip through them.
                let (x, y) = (i % w, i / w);
                let near = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .any(|(a, b)| x + a < w && y + b < h && edges.data[(y + b) * w + x + a] != 0);
                *out = if near { 0 } else { 255 };
            }
            for outline in features::contours(&ground) {
                if polygon_area(&outline) < least {
                    continue;
                }
                if let Some((corners, fill)) = quad(&outline).filter(|q| q.1 > 0.85) {
                    // The outline runs through the middles of ground pixels beside the edge's.
                    let middle = corners.iter().fold(Vec2::ZERO, |a, &c| a + c) * 0.25;
                    let corners = corners.map(|c| {
                        let out = c - middle;
                        c + Vec2::new(out.x.signum(), out.y.signum()) * 1.2
                    });
                    found.push(Shape {
                        corners,
                        shown: fill.min(1.0),
                        area: polygon_area(&corners),
                    });
                }
            }
        }
    }
    found
}
