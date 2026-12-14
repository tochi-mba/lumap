//! Room Breaker's geometry.
//!
//! Places are normalised stage coordinates: 0 to 1 across the stage and 0 to 1 down it. A stage
//! is rarely square (two projectors side by side make it 32:9), so a distance taken in those
//! numbers is wrong on the wall. Every distance here is taken in stage heights: across is
//! multiplied by the stage's width over its height first. A ball is then round, and bounces at
//! the angle it shows.

use crate::geom::{Homography, Vec2};

/// Where a round ball meets a shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Contact {
    /// The way out of the shape, a unit direction in stage heights.
    pub normal: [f32; 2],
    /// How far along `normal` the ball has to move to only touch.
    pub depth: f32,
}

/// A normalised stage point in stage heights.
fn tall(p: [f32; 2], aspect: f32) -> [f32; 2] {
    [p[0] * aspect, p[1]]
}

/// How far apart two normalised stage points are, in stage heights.
pub(super) fn apart(a: [f32; 2], b: [f32; 2], aspect: f32) -> f32 {
    ((a[0] - b[0]) * aspect).hypot(a[1] - b[1])
}

/// The upright box (`[x, y, w, h]`) around four points.
pub(super) fn bounds(quad: &[[f32; 2]; 4]) -> [f32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for c in quad {
        x0 = x0.min(c[0]);
        y0 = y0.min(c[1]);
        x1 = x1.max(c[0]);
        y1 = y1.max(c[1]);
    }
    [x0, y0, x1 - x0, y1 - y0]
}

/// The contact of a ball of `radius` stage heights at `centre` with the convex `quad`, both in
/// normalised stage coordinates, or `None` when they do not touch.
///
/// Outside the quad the way out is from its nearest point to the ball (so a corner turns the
/// ball as a corner should); inside it is through the nearest edge.
pub(super) fn circle_quad(
    centre: [f32; 2],
    radius: f32,
    quad: &[[f32; 2]; 4],
    aspect: f32,
) -> Option<Contact> {
    let p = tall(centre, aspect);
    let q = quad.map(|c| tall(c, aspect));
    // Twice the area, signed by which way round the corners go.
    let area: f32 = (0..4)
        .map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1])
        .sum();
    let turn = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut inside = true;
    let mut nearest: Option<(f32, [f32; 2], [f32; 2])> = None;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let edge = [b[0] - a[0], b[1] - a[1]];
        let len = edge[0].hypot(edge[1]);
        if len <= 1e-6 {
            continue;
        }
        let rel = [p[0] - a[0], p[1] - a[1]];
        if (edge[0] * rel[1] - edge[1] * rel[0]) * turn < 0.0 {
            inside = false;
        }
        let along = ((rel[0] * edge[0] + rel[1] * edge[1]) / (len * len)).clamp(0.0, 1.0);
        let close = [a[0] + edge[0] * along, a[1] + edge[1] * along];
        let gap = (p[0] - close[0]).hypot(p[1] - close[1]);
        if nearest.is_none_or(|(best, ..)| gap < best) {
            // The edge turned a quarter turn away from the inside.
            let out = [edge[1] * turn / len, -edge[0] * turn / len];
            nearest = Some((gap, close, out));
        }
    }
    let (gap, close, out) = nearest?;
    if inside {
        return Some(Contact {
            normal: out,
            depth: radius + gap,
        });
    }
    if gap > radius {
        return None;
    }
    let normal = if gap > 1e-6 {
        [(p[0] - close[0]) / gap, (p[1] - close[1]) / gap]
    } else {
        out
    };
    Some(Contact {
        normal,
        depth: radius - gap,
    })
}

/// The share of a grid's width left clear at each side, and of its height at top and bottom.
const MARGIN: (f64, f64) = (0.06, 0.08);
/// The share of each cell's pitch its brick fills, across and down: the rest is the gap.
const FILL: (f64, f64) = (0.92, 0.86);

/// The cells of a `cols` by `rows` grid of bricks laid inside the quad `corners` (top-left,
/// top-right, bottom-right, bottom-left), row by row from its top-left: each cell's own four
/// corners in the same order.
///
/// The grid follows the quad's perspective, the way a picture mapped onto that surface does,
/// with a margin all round and gaps between, so every cell lies strictly inside the quad
/// however it leans.
pub(super) fn grid_in_quad(
    corners: &[[f32; 2]; 4],
    cols: usize,
    rows: usize,
) -> Vec<[[f32; 2]; 4]> {
    let wide = |c: [f32; 2]| [f64::from(c[0]), f64::from(c[1])];
    let to_stage =
        Homography::unit_square_to(corners.map(|c| Vec2::new(f64::from(c[0]), f64::from(c[1]))))
            .ok();
    let place = |u: f64, v: f64| -> [f32; 2] {
        if let Some(p) = to_stage.as_ref().and_then(|h| h.map(Vec2::new(u, v))) {
            return [p.x as f32, p.y as f32];
        }
        // A quad too flat to carry a perspective: lay the grid between its edges instead.
        let mix =
            |a: [f64; 2], b: [f64; 2], t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let top = mix(wide(corners[0]), wide(corners[1]), u);
        let bottom = mix(wide(corners[3]), wide(corners[2]), u);
        let at = mix(top, bottom, v);
        [at[0] as f32, at[1] as f32]
    };
    let (cols, rows) = (cols.max(1), rows.max(1));
    let pitch = (
        (1.0 - 2.0 * MARGIN.0) / cols as f64,
        (1.0 - 2.0 * MARGIN.1) / rows as f64,
    );
    let mut cells = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            let u0 = MARGIN.0 + pitch.0 * (col as f64 + (1.0 - FILL.0) * 0.5);
            let v0 = MARGIN.1 + pitch.1 * (row as f64 + (1.0 - FILL.1) * 0.5);
            let (u1, v1) = (u0 + pitch.0 * FILL.0, v0 + pitch.1 * FILL.1);
            cells.push([place(u0, v0), place(u1, v0), place(u1, v1), place(u0, v1)]);
        }
    }
    cells
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SQUARE: [[f32; 2]; 4] = [[0.4, 0.4], [0.6, 0.4], [0.6, 0.6], [0.4, 0.6]];

    #[test]
    fn distances_are_taken_on_the_wall_not_in_stage_numbers() {
        assert!((apart([0.2, 0.5], [0.3, 0.5], 2.0) - 0.2).abs() < 1e-6);
        assert!((apart([0.5, 0.2], [0.5, 0.3], 2.0) - 0.1).abs() < 1e-6);
        assert!((apart([0.0, 0.0], [0.15, 0.4], 2.0) - 0.5).abs() < 1e-6);
        let around = bounds(&[[0.3, 0.2], [0.7, 0.1], [0.8, 0.6], [0.2, 0.5]]);
        for (got, want) in around.into_iter().zip([0.2, 0.1, 0.6, 0.5]) {
            assert!((got - want).abs() < 1e-6, "{around:?}");
        }
    }

    #[test]
    fn a_ball_touches_an_edge_a_corner_or_nothing() {
        // Above the top edge and a little into it: the way out is straight up.
        let top = circle_quad([0.5, 0.39], 0.02, &SQUARE, 1.0).unwrap();
        assert!(top.normal[0].abs() < 1e-5 && (top.normal[1] + 1.0).abs() < 1e-5);
        assert!((top.depth - 0.01).abs() < 1e-5);
        // Off the top-left corner the way out is away from the corner.
        let corner = circle_quad([0.39, 0.39], 0.02, &SQUARE, 1.0).unwrap();
        assert!((corner.normal[0] - corner.normal[1]).abs() < 1e-4 && corner.normal[0] < -0.7);
        assert!((corner.depth - (0.02 - 0.01 * 2.0_f32.sqrt())).abs() < 1e-5);
        // Too far to touch: past an edge, and past a corner though inside the box round it.
        assert!(circle_quad([0.5, 0.37], 0.02, &SQUARE, 1.0).is_none());
        assert!(circle_quad([0.385, 0.385], 0.02, &SQUARE, 1.0).is_none());
    }

    #[test]
    fn a_ball_inside_is_sent_out_through_the_nearest_edge() {
        let mut other_way = SQUARE;
        other_way.reverse();
        // The same whichever way round the corners are given.
        for quad in [SQUARE, other_way] {
            let low = circle_quad([0.5, 0.58], 0.02, &quad, 1.0).unwrap();
            assert!(low.normal[0].abs() < 1e-5 && (low.normal[1] - 1.0).abs() < 1e-5);
            assert!((low.depth - 0.04).abs() < 1e-5);
            let left = circle_quad([0.41, 0.5], 0.02, &quad, 1.0).unwrap();
            assert!((left.normal[0] + 1.0).abs() < 1e-5 && left.normal[1].abs() < 1e-5);
            assert!((left.depth - 0.03).abs() < 1e-5);
        }
    }

    #[test]
    fn a_ball_is_round_on_a_wide_stage() {
        // Twice as wide as tall: the same square on the wall is half as wide in stage numbers.
        let wide = SQUARE.map(|[x, y]| [0.5 + (x - 0.5) / 2.0, y]);
        let side = circle_quad([0.5 - 0.115 / 2.0, 0.5], 0.02, &wide, 2.0).unwrap();
        let above = circle_quad([0.5, 0.4 - 0.015], 0.02, &wide, 2.0).unwrap();
        assert!((side.depth - above.depth).abs() < 1e-5 && (side.depth - 0.005).abs() < 1e-5);
        assert!((side.normal[0] + 1.0).abs() < 1e-5 && (above.normal[1] + 1.0).abs() < 1e-5);
        // A ball 0.03 from the side on the wall does not touch, though in stage numbers it is
        // only 0.015 away.
        let off = [0.5 - 0.13 / 2.0, 0.5];
        assert!(circle_quad(off, 0.02, &wide, 2.0).is_none());
        assert!(circle_quad(off, 0.02, &wide, 1.0).is_some());
    }

    #[test]
    fn a_shape_with_no_edges_and_a_ball_on_the_very_edge_are_still_answered() {
        // Four corners in one place: nothing to touch.
        assert!(circle_quad([0.5, 0.5], 0.02, &[[0.5, 0.5]; 4], 1.0).is_none());
        // Two corners in one place leave a triangle, which has its three edges.
        let triangle = [[0.4, 0.4], [0.6, 0.4], [0.6, 0.4], [0.5, 0.6]];
        assert!(circle_quad([0.5, 0.39], 0.02, &triangle, 1.0).is_some());
        // A hair outside the top edge: the way out is the edge's own.
        let hair = circle_quad([0.5, 0.4 - 1e-7], 0.02, &SQUARE, 1.0).unwrap();
        assert!((hair.normal[1] + 1.0).abs() < 1e-5 && (hair.depth - 0.02).abs() < 1e-5);
    }

    #[test]
    fn a_grid_follows_its_quads_perspective_and_keeps_inside_it() {
        // Upright: plain rows and columns with a margin round them and gaps between.
        let cells = grid_in_quad(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], 4, 2);
        assert_eq!(cells.len(), 8);
        let first = cells[0];
        assert!(first[0][0] > 0.06 && first[0][1] > 0.08, "a margin");
        assert!((first[0][1] - first[1][1]).abs() < 1e-5, "a level top");
        assert!((first[0][0] - first[3][0]).abs() < 1e-5, "an upright side");
        assert!(cells[1][0][0] > first[1][0], "a gap between columns");
        assert!(cells[4][0][1] > first[3][1], "a gap between rows");
        assert!(
            cells[7][2][0] < 0.94 && cells[7][2][1] < 0.92,
            "a margin at the far corner"
        );

        // Leaning away to the right: the far cells are narrower, as they look on the wall.
        let leaning = [[0.0, 0.0], [1.0, 0.25], [1.0, 0.75], [0.0, 1.0]];
        let cells = grid_in_quad(&leaning, 4, 1);
        let width = |c: &[[f32; 2]; 4]| c[1][0] - c[0][0];
        assert!(width(&cells[3]) < width(&cells[0]) * 0.8);
        // A grid of nothing is asked for as one cell.
        assert_eq!(grid_in_quad(&leaning, 0, 0).len(), 1);
    }

    #[test]
    fn a_quad_too_flat_for_a_perspective_is_filled_from_edge_to_edge() {
        // All four corners on one line: no perspective fits it, the cells lie along the line.
        let flat = [[0.2, 0.5], [0.8, 0.5], [0.8, 0.5], [0.2, 0.5]];
        let cells = grid_in_quad(&flat, 2, 1);
        assert_eq!(cells.len(), 2);
        for corner in cells.iter().flatten() {
            assert!((corner[1] - 0.5).abs() < 1e-6 && corner[0] > 0.2 && corner[0] < 0.8);
        }
        assert!(cells[0][1][0] < cells[1][0][0]);
    }
}
