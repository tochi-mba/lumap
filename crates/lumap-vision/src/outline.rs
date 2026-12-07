//! Outlines of any shape, measured against a photo.
//!
//! Two jobs share one way of looking: walk round an outline and, at each point, look along
//! the outward normal.
//!
//! [`snap_outline`] moves a rough outline onto the object's real edge. It can be told which
//! way the brightness steps there, because the nearest strong edge is often the wrong one: on
//! a test rig a white bowl's outline latched onto the food above its rim and the cloth beside
//! it until only edges that go from bright to dark, leaving the object, were accepted.
//!
//! [`line_offsets`] is the closed loop for curves. The outline is projected as a thin line,
//! photographed, and the photo without the line taken away from it; what is left is the line
//! alone, and where it sits along each normal says how far the projection is from the edge
//! it was meant for, all the way round.

use crate::features::prepared::{sample, Prepared};
use crate::features::shapes::edge_offset_step;
use crate::image::{Gray, Rgba};
use lumap_core::geom::Vec2;

pub use crate::features::shapes::Step;

/// Spacing of the points an outline is measured at, in pixels.
pub const SPACING: f64 = 4.0;
/// The furthest an edge is looked for, either way along a normal, in pixels.
pub const FARTHEST: f64 = 12.0;

/// An outline moved onto the edges of a photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapped {
    /// The outline, a point every [`SPACING`] pixels, each moved along its normal.
    pub points: Vec<Vec2>,
    /// How many of the points found an edge of their own (the rest follow their neighbours).
    pub found: usize,
    /// The median distance moved by the points that found one.
    pub moved: f64,
}

/// The outline with a point every `spacing` pixels along its sides, corners kept.
pub fn densify(outline: &[Vec2], spacing: f64) -> Vec<Vec2> {
    let n = outline.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let len = a.distance(b);
        if !len.is_finite() {
            continue;
        }
        let parts = (len / spacing.max(0.5)).ceil().max(1.0) as usize;
        for k in 0..parts {
            out.push(a.lerp(b, k as f64 / parts as f64));
        }
    }
    out
}

/// Twice the signed area: its sign says which way round the outline goes.
fn turning(outline: &[Vec2]) -> f64 {
    let n = outline.len();
    (0..n).map(|i| outline[i].cross(outline[(i + 1) % n])).sum()
}

/// The unit normals of a closed outline, pointing out of it. A zero vector where the outline
/// stands still.
pub fn outward_normals(outline: &[Vec2]) -> Vec<Vec2> {
    let n = outline.len();
    let side = if turning(outline) < 0.0 { -1.0 } else { 1.0 };
    (0..n)
        .map(|i| {
            let t = outline[(i + 1) % n] - outline[(i + n - 1) % n];
            let len = t.x.hypot(t.y);
            if len > 1e-9 && len.is_finite() {
                Vec2::new(t.y, -t.x) * (side / len)
            } else {
                Vec2::new(0.0, 0.0)
            }
        })
        .collect()
}

/// Fills the gaps of a ring of offsets from the nearest found neighbours, each way round, and
/// takes the median of every five so one stray reading does not dent the outline. All zero
/// when nothing was found.
fn fill_ring(found: &[Option<f64>]) -> Vec<f64> {
    let n = found.len();
    if n == 0 || found.iter().all(Option::is_none) {
        return vec![0.0; n];
    }
    let filled: Vec<f64> = (0..n)
        .map(|i| {
            if let Some(v) = found[i] {
                return v;
            }
            let near =
                |dir: usize| (1..n).find_map(|k| found[(i + k * dir) % n].map(|v| (k as f64, v)));
            // `n - 1` steps forward is one step back.
            match (near(1), near(n - 1)) {
                (Some((da, a)), Some((db, b))) => (a * db + b * da) / (da + db),
                (Some((_, v)), None) | (None, Some((_, v))) => v,
                (None, None) => 0.0,
            }
        })
        .collect();
    (0..n)
        .map(|i| {
            let mut around = [0.0; 5];
            for (k, v) in around.iter_mut().enumerate() {
                *v = filled[(i + n + k - 2) % n];
            }
            around.sort_by(f64::total_cmp);
            around[2]
        })
        .collect()
}

/// The median of some numbers; zero for none.
fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// Moves a closed `outline` (photo pixels) onto the edge of the object it goes round: at a
/// point every [`SPACING`] pixels, the strongest edge within `reach` pixels along the normal
/// whose brightness steps the way `step` says, going outward. Points with no such edge follow
/// their neighbours.
pub fn snap_outline(photo: &Rgba, outline: &[Vec2], reach: f64, step: Step) -> Snapped {
    let points = densify(outline, SPACING);
    if points.len() < 3 {
        return Snapped {
            points,
            found: 0,
            moved: 0.0,
        };
    }
    let prep = Prepared::grey(photo);
    let normals = outward_normals(&points);
    let reach = reach.clamp(1.0, FARTHEST);
    let offsets: Vec<Option<f64>> = points
        .iter()
        .zip(&normals)
        .map(|(p, n)| edge_offset_step(&prep, *p, *n, reach, step))
        .collect();
    let found = offsets.iter().flatten().count();
    let moved = median(offsets.iter().flatten().map(|o| o.abs()).collect());
    let ring = fill_ring(&offsets);
    let points = points
        .iter()
        .zip(&normals)
        .zip(&ring)
        .map(|((p, n), o)| *p + *n * *o)
        .collect();
    Snapped {
        points,
        found,
        moved,
    }
}

/// The picture of a projected line alone: `lit` (the line on the wall) less `plain` (the same
/// wall without it), never below zero. Empty when the two are not the same size.
pub fn line_alone(lit: &Rgba, plain: &Rgba) -> Gray {
    if lit.width != plain.width || lit.height != plain.height {
        return Gray::default();
    }
    let (a, b) = (Gray::from_rgba(lit), Gray::from_rgba(plain));
    let mut out = Gray::new(lit.width, lit.height);
    for (o, (x, y)) in out.data.iter_mut().zip(a.data.iter().zip(&b.data)) {
        *o = x.saturating_sub(*y);
    }
    out
}

/// How far a projected line is from the outline it was meant for.
#[derive(Debug, Clone, PartialEq)]
pub struct Offsets {
    /// Where the outline was measured: a point every [`SPACING`] pixels.
    pub points: Vec<Vec2>,
    /// At each point, the line's distance along the outward normal (negative: inside the
    /// outline). `None` where the line was not seen.
    pub offsets: Vec<Option<f64>>,
    /// The median distance, without its sign, where the line was seen.
    pub median: f64,
    /// The largest.
    pub worst: f64,
    /// The share of the points that saw the line, 0 to 1.
    pub seen: f64,
}

/// Measures a projected line against the `outline` it should lie on (both in the pixels of
/// `line`, a picture from [`line_alone`]): at each point, the centre of the line's light within
/// `reach` pixels along the normal. The line counts as seen where its light is at least
/// `least` grey levels.
pub fn line_offsets(line: &Gray, outline: &[Vec2], reach: f64, least: f64) -> Offsets {
    let points = densify(outline, SPACING);
    let normals = outward_normals(&points);
    let (w, h) = (line.width as usize, line.height as usize);
    let light: Vec<f32> = line.data.iter().map(|v| f32::from(*v)).collect();
    let reach = reach.clamp(1.0, 2.0 * FARTHEST);
    let steps = (reach * 2.0).round() as i64;
    let offsets: Vec<Option<f64>> = points
        .iter()
        .zip(&normals)
        .map(|(p, n)| {
            if w == 0 || h == 0 || (n.x == 0.0 && n.y == 0.0) {
                return None;
            }
            let (mut sum, mut moment, mut peak) = (0.0, 0.0, 0.0f64);
            for k in -steps..=steps {
                let o = k as f64 * 0.5;
                let v = sample(&light, w, h, *p + *n * o);
                peak = peak.max(v);
                sum += v;
                moment += v * o;
            }
            (peak >= least && sum > 0.0).then(|| moment / sum)
        })
        .collect();
    let sizes: Vec<f64> = offsets.iter().flatten().map(|o| o.abs()).collect();
    let seen = if points.is_empty() {
        0.0
    } else {
        sizes.len() as f64 / points.len() as f64
    };
    let worst = sizes.iter().copied().fold(0.0, f64::max);
    Offsets {
        points,
        median: median(sizes),
        worst,
        seen,
        offsets,
    }
}

/// The outline moved to where the line should have been: each point back along its normal by
/// what [`line_offsets`] measured there (gaps follow their neighbours). One round of this took
/// a 4 pixel miss to under half a pixel on a test rig.
pub fn nudged(measured: &Offsets) -> Vec<Vec2> {
    let normals = outward_normals(&measured.points);
    let ring = fill_ring(&measured.offsets);
    measured
        .points
        .iter()
        .zip(&normals)
        .zip(&ring)
        .map(|((p, n), o)| *p - *n * *o)
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A photo where `shade(x, y)` gives each pixel's grey level.
    fn photo(w: u32, h: u32, shade: impl Fn(f64, f64) -> f64) -> Rgba {
        let mut p = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = shade(f64::from(x) + 0.5, f64::from(y) + 0.5).clamp(0.0, 255.0) as u8;
                let i = ((y * w + x) * 4) as usize;
                p.data[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        p
    }

    /// A soft-edged disc: `inside` within `r` of the centre, `outside` beyond, one pixel of
    /// ramp between.
    fn disc(c: Vec2, r: f64, inside: f64, outside: f64) -> impl Fn(f64, f64) -> f64 {
        move |x, y| {
            let d = Vec2::new(x, y).distance(c) - r;
            let t = (d + 0.5).clamp(0.0, 1.0);
            inside + (outside - inside) * t
        }
    }

    fn ring(c: Vec2, r: f64, count: usize) -> Vec<Vec2> {
        (0..count)
            .map(|i| {
                let a = i as f64 / count as f64 * std::f64::consts::TAU;
                c + Vec2::new(a.cos(), a.sin()) * r
            })
            .collect()
    }

    fn worst_radius_error(points: &[Vec2], c: Vec2, r: f64) -> f64 {
        points
            .iter()
            .map(|p| (p.distance(c) - r).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_rough_outline_lands_on_the_objects_edge() {
        let c = Vec2::new(100.0, 80.0);
        let p = photo(200, 160, disc(c, 40.0, 200.0, 30.0));
        let snapped = snap_outline(&p, &ring(c, 45.0, 24), 9.0, Step::Either);
        assert!(
            snapped.found * 10 >= snapped.points.len() * 9,
            "{snapped:?}"
        );
        assert!((snapped.moved - 5.0).abs() < 1.0, "{}", snapped.moved);
        assert!(worst_radius_error(&snapped.points, c, 40.0) < 0.8);
        // Going the other way round changes nothing.
        let mut back = ring(c, 45.0, 24);
        back.reverse();
        let snapped = snap_outline(&p, &back, 9.0, Step::Either);
        assert!(worst_radius_error(&snapped.points, c, 40.0) < 0.8);
    }

    #[test]
    fn the_step_asked_for_picks_the_objects_edge_over_a_stronger_one_beside_it() {
        // A bright bowl (r 40) on mid grey, and a brighter cloth round it from r 46: the
        // cloth's edge is the stronger and as near to a rough outline at r 43.
        let c = Vec2::new(100.0, 80.0);
        let bowl = disc(c, 40.0, 170.0, 60.0);
        let cloth = disc(c, 46.0, 0.0, 190.0);
        let p = photo(200, 160, |x, y| bowl(x, y) + cloth(x, y));
        let rough = ring(c, 43.0, 24);
        let darker = snap_outline(&p, &rough, 8.0, Step::Darker);
        assert!(
            worst_radius_error(&darker.points, c, 40.0) < 0.8,
            "{darker:?}"
        );
        let brighter = snap_outline(&p, &rough, 8.0, Step::Brighter);
        assert!(worst_radius_error(&brighter.points, c, 46.0) < 0.8);
        let either = snap_outline(&p, &rough, 8.0, Step::Either);
        assert!(
            worst_radius_error(&either.points, c, 46.0) < 0.8,
            "the stronger edge"
        );
    }

    #[test]
    fn points_with_no_edge_follow_their_neighbours_and_nothing_found_moves_nothing() {
        assert_eq!(
            fill_ring(&[Some(2.0), None, None, Some(5.0), None, None]),
            [3.0, 3.0, 4.0, 4.0, 4.0, 3.0]
        );
        assert_eq!(fill_ring(&[None, None]), [0.0, 0.0]);
        // One stray reading among agreeing ones is taken out.
        let stray = [
            Some(1.0),
            Some(1.0),
            Some(9.0),
            Some(1.0),
            Some(1.0),
            Some(1.0),
        ];
        assert_eq!(fill_ring(&stray), [1.0; 6]);
        let flat = photo(64, 64, |_, _| 90.0);
        let square = [
            Vec2::new(16.0, 16.0),
            Vec2::new(48.0, 16.0),
            Vec2::new(48.0, 48.0),
            Vec2::new(16.0, 48.0),
        ];
        let snapped = snap_outline(&flat, &square, 6.0, Step::Either);
        assert_eq!(snapped.found, 0);
        assert_eq!(snapped.points, densify(&square, SPACING));
        assert_eq!(
            snap_outline(&flat, &square[..2], 6.0, Step::Either).found,
            0
        );
    }

    #[test]
    fn a_projected_ring_is_measured_all_the_way_round_and_one_nudge_puts_it_right() {
        // The outline is a circle of r 40. The projection puts things a tenth too far from
        // the centre and 3 px to the right, so the line lands 4 px wide of it on average.
        let c = Vec2::new(100.0, 80.0);
        let throw = |q: Vec2| c + Vec2::new(3.0, 0.0) + (q - c) * 1.1;
        let miss = |q: Vec2| (throw(q).distance(c) - 40.0).abs();
        let wall = |x: f64, y: f64| 40.0 + (x + y) * 0.05;
        let plain = photo(200, 160, wall);
        let lit = photo(200, 160, |x, y| {
            let d = (Vec2::new(x, y).distance(throw(c)) - 44.0).abs();
            wall(x, y) + 150.0 * (1.5 - d).clamp(0.0, 1.0)
        });
        let line = line_alone(&lit, &plain);
        let outline = ring(c, 40.0, 64);
        let measured = line_offsets(&line, &outline, 10.0, 40.0);
        assert!(measured.seen > 0.95, "{}", measured.seen);
        assert!((measured.median - 4.0).abs() < 1.5, "{}", measured.median);
        assert!((measured.worst - 7.0).abs() < 1.0, "{}", measured.worst);
        // Thrown again from where the nudge says, it lands on the outline.
        let before = measured.points.iter().map(|p| miss(*p)).fold(0.0, f64::max);
        let after = nudged(&measured)
            .iter()
            .map(|p| miss(*p))
            .fold(0.0, f64::max);
        assert!(before > 6.5 && after < 1.0, "{before} -> {after}");
        // A wall with no line on it sees nothing, and unlike sizes are refused.
        let none = line_offsets(&line_alone(&plain, &plain), &outline, 10.0, 40.0);
        assert_eq!((none.seen, none.median, none.worst), (0.0, 0.0, 0.0));
        assert_eq!(line_alone(&lit, &photo(8, 8, wall)).width, 0);
    }
}
