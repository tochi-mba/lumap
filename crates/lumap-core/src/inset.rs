//! Moving some sides of an outline inwards.
//!
//! Light meant for an object that falls past its front edge lands on whatever is behind it,
//! often far away; the scan's map cannot be exact right at such an edge. Pulling just those
//! sides in by a few pixels keeps the light on the object, at the cost of a thin unlit rim.

use crate::geom::Vec2;

/// The outline with side `i` (from point `i` to point `i + 1`, the last closing back to the
/// first) moved inwards by `by[i]`, in the outline's own units; sides with 0 stay put. Each
/// corner goes to where its two moved sides meet, so straight sides stay straight. Sides
/// missing from `by` stay put; an outline of fewer than three distinct points, or with no
/// area, is returned as it is.
pub fn inset(points: &[Vec2], by: &[f64]) -> Vec<Vec2> {
    let n = points.len();
    if n < 3 || by.iter().all(|d| *d == 0.0 || !d.is_finite()) {
        return points.to_vec();
    }
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    if area.abs() < 1e-12 {
        return points.to_vec();
    }
    let side = area.signum();
    let far = by
        .iter()
        .copied()
        .filter(|d| d.is_finite())
        .fold(0.0, f64::max)
        * 4.0;
    // Each side as a moved line: a point on it, its direction and its inward normal.
    let lines: Vec<Option<(Vec2, Vec2, Vec2)>> = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            let d = b - a;
            let len = d.x.hypot(d.y);
            if len < 1e-12 {
                return None;
            }
            let d = d * (1.0 / len);
            let inward = Vec2::new(-d.y, d.x) * side;
            let by = by.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
            Some((a + inward * by, d, inward * by))
        })
        .collect();
    // The nearest real side before or after `i`, skipping sides of no length.
    let before = |i: usize| (1..=n).find_map(|k| lines[(i + n - k) % n]);
    (0..n)
        .map(|i| {
            let p = points[i];
            let (Some(prev), Some(next)) = (before(i), lines[i].or_else(|| before(i + 1))) else {
                return p;
            };
            let (pa, pd, pm) = prev;
            let (na, nd, nm) = next;
            let cross = pd.x * nd.y - pd.y * nd.x;
            // Sides that run on in the same line: the corner moves with the farther one.
            let along = || {
                if pm.x.hypot(pm.y) >= nm.x.hypot(nm.y) {
                    p + pm
                } else {
                    p + nm
                }
            };
            if cross.abs() < 1e-6 {
                return along();
            }
            let w = na - pa;
            let t = (w.x * nd.y - w.y * nd.x) / cross;
            let q = pa + pd * t;
            // A needle-sharp corner would shoot far out: move it as its sides do instead.
            if (q - p).x.hypot((q - p).y) > far.max(1e-9) {
                return along();
            }
            q
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
    }

    #[test]
    fn only_the_sides_asked_move_in_and_their_corners_follow() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        // The right side (1 → 2) in by 2.
        let out = inset(&square, &[0.0, 2.0, 0.0, 0.0]);
        let want = [
            Vec2::new(0.0, 0.0),
            Vec2::new(8.0, 0.0),
            Vec2::new(8.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        assert!(out.iter().zip(&want).all(|(a, b)| close(*a, *b)), "{out:?}");
        // The same the other way round: inwards is still inwards.
        let mut back = square;
        back.reverse();
        let out = inset(&back, &[0.0, 2.0, 0.0, 0.0]);
        assert!(
            out.iter().any(|p| close(*p, Vec2::new(8.0, 0.0))),
            "{out:?}"
        );
        assert!(
            out.iter().any(|p| close(*p, Vec2::new(8.0, 10.0))),
            "{out:?}"
        );
        // All four in by 1.
        let out = inset(&square, &[1.0; 4]);
        assert!(close(out[0], Vec2::new(1.0, 1.0)) && close(out[2], Vec2::new(9.0, 9.0)));
        // Nothing asked, or nothing to move, gives the outline back.
        assert_eq!(inset(&square, &[]), square.to_vec());
        assert_eq!(inset(&square[..2], &[1.0, 1.0]), square[..2].to_vec());
        let flat = [
            Vec2::new(0.0, 0.0),
            Vec2::new(5.0, 0.0),
            Vec2::new(9.0, 0.0),
        ];
        assert_eq!(inset(&flat, &[1.0; 3]), flat.to_vec());
    }

    #[test]
    fn a_point_on_a_straight_run_and_a_needle_corner_stay_sensible() {
        // A point in the middle of the bottom side, and a repeated point.
        let shape = [
            Vec2::new(0.0, 0.0),
            Vec2::new(5.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        let out = inset(&shape, &[1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(close(out[1], Vec2::new(5.0, 1.0)), "{out:?}");
        assert!(close(out[0], Vec2::new(0.0, 1.0)), "{out:?}");
        // A long thin spike: its tip does not fly off.
        let spike = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.5),
            Vec2::new(0.0, 1.0),
        ];
        let out = inset(&spike, &[1.0; 3]);
        assert!(
            out.iter().all(|p| p.x.abs() < 120.0 && p.y.abs() < 10.0),
            "{out:?}"
        );
    }
}
