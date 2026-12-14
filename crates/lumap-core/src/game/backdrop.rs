//! Holes in the built-in game's backdrop.
//!
//! The backdrop shows the game unwarped across a whole projector, so the paddle, the ball and
//! the score are seen on the open wall. Where a mapped surface lies, the surface shows the
//! game itself, warped to fit. The backdrop is cut away there, so nothing of the unwarped
//! picture shows under a surface, through its masks or its blend mode, or beside a curved
//! edge.

use crate::geom::Vec2;
use crate::mask::Mask;
use crate::project::Surface;
use crate::warp::{BezierMesh, WarpKind};

/// How far inside a surface's outline the hole for it is cut, as a share of the output: a
/// texel and a half of the 256 texel raster a mask is drawn through. The hole's soft edge
/// then lies under the surface, and no dark seam shows round it.
const INSET: f64 = 1.5 / 256.0;
/// How many points stand for each curved edge of a surface.
const EDGE_STEPS: usize = 12;

/// The holes to cut in the backdrop of `output` for the game `surfaces` that lie on it.
///
/// A corner-pinned surface gets one, just inside its outline. A curved one gets that and the
/// straight quad between its corners as well: the game draws a surface's own art inside that
/// quad, and where a curved edge bows inside it the backdrop would show the art a second
/// time.
pub(super) fn holes(surfaces: &[Surface], output: &str) -> Vec<Mask> {
    let mut holes = Vec::new();
    for surface in surfaces.iter().filter(|s| s.output == output) {
        let (outline, straight) = match &surface.warp {
            WarpKind::Quad(quad) => (quad.corners.to_vec(), None),
            WarpKind::Bezier(mesh) => {
                let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                    .map(|(u, v)| mesh.evaluate(u, v));
                (curved_outline(mesh), Some(corners.to_vec()))
            }
        };
        holes.extend(
            [Some(inset(&outline, INSET)), straight]
                .into_iter()
                .flatten()
                .map(Mask::hole)
                .filter(Mask::is_valid),
        );
    }
    holes
}

/// Points round the edge of a curved surface, in order: along the top, down the right side,
/// back along the bottom and up the left.
fn curved_outline(mesh: &BezierMesh) -> Vec<Vec2> {
    let part = |i: usize| i as f64 / EDGE_STEPS as f64;
    let mut points = Vec::with_capacity(4 * EDGE_STEPS);
    points.extend((0..EDGE_STEPS).map(|i| mesh.evaluate(part(i), 0.0)));
    points.extend((0..EDGE_STEPS).map(|i| mesh.evaluate(1.0, part(i))));
    points.extend((0..EDGE_STEPS).map(|i| mesh.evaluate(1.0 - part(i), 1.0)));
    points.extend((0..EDGE_STEPS).map(|i| mesh.evaluate(0.0, 1.0 - part(i))));
    points
}

/// `outline` with every edge moved in by `by` and its corners kept sharp. A shape too small
/// to be moved in that far is moved in by a fifth of its lesser size instead. One with a
/// point that is not a number is handed back as it is (and makes no mask); one with fewer
/// than three different points has no inside and comes back as those points.
fn inset(outline: &[Vec2], by: f64) -> Vec<Vec2> {
    if !outline.iter().all(|p| p.is_finite()) {
        return outline.to_vec();
    }
    // Each point once: a corner given twice has no edge between its two selves to move.
    let mut points: Vec<Vec2> = Vec::with_capacity(outline.len());
    for &p in outline {
        if points.last().is_none_or(|last| last.distance(p) > 1e-9) {
            points.push(p);
        }
    }
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 1e-9 {
        points.pop();
    }
    let n = points.len();
    if n < 3 {
        return points;
    }
    let twice_area: f64 = (0..n).map(|i| points[i].cross(points[(i + 1) % n])).sum();
    let turn = if twice_area >= 0.0 { 1.0 } else { -1.0 };
    let span = |of: fn(&Vec2) -> f64| {
        let (lo, hi) = points
            .iter()
            .map(of)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
        hi - lo
    };
    let by = by.min(0.2 * span(|p| p.x).min(span(|p| p.y)));
    // The way into the shape from the edge that runs `from` one point `to` the next.
    let inward = |from: Vec2, to: Vec2| {
        let along = to - from;
        Vec2::new(-along.y, along.x).scale(turn / along.length())
    };
    (0..n)
        .map(|i| {
            let here = points[i];
            let a = inward(points[(i + n - 1) % n], here);
            let b = inward(here, points[(i + 1) % n]);
            // Along the corner's bisector, far enough that both edges move in by `by`.
            here + (a + b).scale(by / (1.0 + a.dot(b)).max(0.25))
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::demo_project;
    use crate::warp::Quad;

    fn square(x: f64, y: f64, side: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x, y),
            Vec2::new(x + side, y),
            Vec2::new(x + side, y + side),
            Vec2::new(x, y + side),
        ]
    }

    /// The demo's first surface, on the left projector, warped as given.
    fn surface(warp: WarpKind) -> Surface {
        Surface {
            warp,
            ..demo_project().surfaces.remove(0)
        }
    }

    #[test]
    fn a_shape_is_moved_in_evenly_whichever_way_round_it_is_given() {
        let mut shape = square(0.1, 0.1, 0.25);
        for _ in 0..2 {
            let smaller = Mask::hole(inset(&shape, 0.01));
            // Every edge has moved in by a hundredth, no more and no less.
            for (x, y, within) in [
                (0.115, 0.225, true),
                (0.105, 0.225, false),
                (0.225, 0.115, true),
                (0.225, 0.105, false),
                (0.335, 0.225, true),
                (0.345, 0.225, false),
                (0.225, 0.335, true),
                (0.225, 0.345, false),
            ] {
                assert_eq!(smaller.contains(Vec2::new(x, y)), within, "{x} {y}");
            }
            shape.reverse();
        }
    }

    #[test]
    fn a_small_or_broken_shape_is_still_a_shape() {
        // Too small to move in by a tenth: a fifth of its size is taken off each side.
        let tiny = inset(&square(0.5, 0.5, 0.01), 0.1);
        assert!((tiny[0].x - 0.502).abs() < 1e-9 && (tiny[2].y - 0.508).abs() < 1e-9);
        // A corner given twice, or the first given again at the end, is one corner.
        let plain = inset(&square(0.1, 0.1, 0.25), 0.01);
        assert!((plain[1].x - 0.34).abs() < 1e-9 && (plain[1].y - 0.11).abs() < 1e-9);
        let mut doubled = square(0.1, 0.1, 0.25);
        doubled.insert(1, doubled[0]);
        doubled.push(doubled[0]);
        assert_eq!(inset(&doubled, 0.01), plain);
        // No size at all, or no inside: nothing to move, and no mask to make of it.
        assert_eq!(inset(&[Vec2::new(0.3, 0.3); 4], 0.01).len(), 1);
        let line = [Vec2::new(0.1, 0.1), Vec2::new(0.5, 0.1)];
        assert_eq!(inset(&line, 0.01), line);
        // A point that is not a number: handed back untouched.
        let broken = [Vec2::new(f64::NAN, 0.1), Vec2::new(0.5, 0.1), Vec2::ZERO];
        assert!(inset(&broken, 0.01)[0].x.is_nan());
    }

    #[test]
    fn only_the_surfaces_of_the_output_are_cut_out_just_inside_their_edges() {
        let quad = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.1, 0.1),
                Vec2::new(0.35, 0.1),
                Vec2::new(0.35, 0.35),
                Vec2::new(0.1, 0.35),
            ],
        });
        let surfaces = [surface(quad)];
        assert!(holes(&surfaces, "right").is_empty());
        let cut = holes(&surfaces, "left");
        assert_eq!(cut.len(), 1);
        let hole = &cut[0];
        assert!(hole.subtract && hole.feather == 0.0);
        // Gone under the surface, there beside it, and still there under its very edge.
        assert!(hole.coverage(Vec2::new(0.225, 0.225)) < 1e-9);
        assert!(hole.coverage(Vec2::new(0.115, 0.225)) < 1e-9);
        assert!((hole.coverage(Vec2::new(0.103, 0.225)) - 1.0).abs() < 1e-9);
        assert!((hole.coverage(Vec2::new(0.6, 0.6)) - 1.0).abs() < 1e-9);

        // A surface with a corner that is not a number cuts nothing.
        let mut broken = surface(WarpKind::default());
        if let WarpKind::Quad(q) = &mut broken.warp {
            q.corners[0] = Vec2::new(f64::NAN, 0.0);
        }
        assert!(holes(&[broken], "left").is_empty());
    }

    #[test]
    fn a_curved_surface_is_cut_out_along_its_curve_and_between_its_corners() {
        // A flat patch over the middle of the output with its top edge pulled down into it.
        let mut mesh = BezierMesh::flat(1, 1).unwrap();
        for j in 0..mesh.height() {
            for i in 0..mesh.width() {
                let p = mesh.point(i, j).unwrap();
                mesh.set_point(i, j, Vec2::new(0.2 + p.x * 0.6, 0.2 + p.y * 0.6));
            }
        }
        for i in [1, 2] {
            let p = mesh.point(i, 0).unwrap();
            mesh.set_point(i, 0, Vec2::new(p.x, 0.5));
        }
        let dip = mesh.evaluate(0.5, 0.0);
        assert!(dip.y > 0.35, "the top edge dips to {dip:?}");
        let cut = holes(&[surface(WarpKind::Bezier(mesh))], "left");
        assert_eq!(cut.len(), 2, "the curve and the straight quad");
        let shown = |x: f64, y: f64| {
            cut.iter()
                .map(|hole| hole.coverage(Vec2::new(x, y)))
                .product::<f64>()
        };
        // Under the surface, and in the dip above its curved edge, which lies between its
        // corners: both gone. Outside both: there.
        assert!(shown(0.5, 0.6) < 1e-9);
        assert!(shown(0.5, 0.25) < 1e-9);
        assert!((shown(0.5, 0.1) - 1.0).abs() < 1e-9);
        // The curve alone leaves the dip open.
        assert!((cut[0].coverage(Vec2::new(0.5, 0.25)) - 1.0).abs() < 1e-9);
    }
}
