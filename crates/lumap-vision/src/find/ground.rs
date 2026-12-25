//! The ground inside closed edges.
//!
//! Following the outside of joined edges sees one net for a whole room: a panel touches its
//! frame and the frame the wall. What lies between the edges is each thing by itself. It misses
//! whatever has a gap in its sides, but what it does find is nearly always a thing.

use super::outline::middle;
use crate::features::{self, polygon_area, shapes};
use crate::Gray;
use lumap_core::geom::Vec2;

/// Weak and strong edges, soft and hard: a faint side closes only in the first.
const EDGES: [(f64, f64); 2] = [(10.0, 30.0), (25.0, 65.0)];
/// The least of its four corners' ground that it fills.
const FILLS: f64 = 0.85;

/// Four-cornered ground of at least `least_area` between the edges of `photo`.
pub(super) fn shapes(photo: &Gray, least_area: f64) -> Vec<[Vec2; 4]> {
    let soft = features::blur(photo, 1.0);
    let whole = f64::from(photo.width) * f64::from(photo.height);
    let mut out = Vec::new();
    for (low, high) in EDGES {
        let edges = features::canny(&soft, low, high);
        if edges.data.iter().all(|&v| v == 0) {
            continue;
        }
        let ground = between(&edges);
        for outline in features::contours(&ground) {
            let area = polygon_area(&outline);
            if area < least_area || area > 0.95 * whole {
                continue;
            }
            let Some(fit) = shapes::quad_from_outline(&outline) else {
                continue;
            };
            if (FILLS..=1.08).contains(&fit.ratio) {
                // The outline runs through the middles of the pixels beside the edge's.
                let centre = middle(&fit.quad);
                out.push(fit.quad.map(|c| {
                    let way = c - centre;
                    c + Vec2::new(way.x.signum(), way.y.signum()) * 1.2
                }));
            }
        }
    }
    out
}

/// White where there is no edge. Edges run corner to corner, so each is made a pixel thicker:
/// ground must not slip through them.
fn between(edges: &Gray) -> Gray {
    let (w, h) = (edges.width as usize, edges.height as usize);
    let mut out = edges.clone();
    for (i, o) in out.data.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        let edge = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .any(|(a, b)| x + a < w && y + b < h && edges.data[(y + b) * w + x + a] != 0);
        *o = if edge { 0 } else { 255 };
    }
    out
}
