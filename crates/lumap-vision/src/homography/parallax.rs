//! A two-view rule made from one plane and what stands off it, and the map of a flat face under
//! a rule.
//!
//! [`crate::lens`] fits the rule from the whole scan and refuses it when under a tenth of the
//! room stands off the main plane. The main plane is then known very well, and so is the rest:
//! whatever stands off it is moved along lines that all meet in one point, the camera as the
//! projector would see it. That point is all the rule needs besides the plane.
use super::{cross3, dot3, jacobi_smallest_n, mul3v, next_rng, norm3, TwoViewRule};
use crate::correspondence::Correspondence;
use lumap_core::geom::{Homography, Mat3, Vec2};

/// Projector pixels are counted in thousands here, so that all three numbers of a point are of
/// one size.
const UNIT: f64 = 1000.0;
/// The least readings off the plane that can say where the lines meet.
const LEAST: usize = 12;

/// A reading off the plane: where the plane would have put it, where it is, and how far off a
/// line through both may be, in projector pixels.
type Moved = ([f64; 3], [f64; 3], f64);

fn miss(e: [f64; 3], m: &Moved) -> f64 {
    let l = cross3(e, m.0);
    let n = l[0].hypot(l[1]);
    if n < 1e-12 {
        return f64::INFINITY;
    }
    dot3(l, m.1).abs() / n * UNIT
}

/// The readings off `plane`, at most 1500 of them.
fn moved(plane: &Homography, off: &[(Vec2, Vec2, u8)]) -> Vec<Moved> {
    off.iter()
        .step_by(off.len().div_ceil(1500).max(1))
        .filter_map(|&(cam, proj, band)| {
            let q = plane.map(cam).filter(|q| q.is_finite())?;
            Some((
                [q.x / UNIT, q.y / UNIT, 1.0],
                [proj.x / UNIT, proj.y / UNIT, 1.0],
                2.0 * Correspondence::band_sigma(band),
            ))
        })
        .collect()
}

/// The way most of them were moved, as a point very far off: all that a few readings can say.
fn way(moved: &[Moved]) -> [f64; 3] {
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (from, to, allowed) in moved {
        let (x, y) = ((to[0] - from[0]) / allowed, (to[1] - from[1]) / allowed);
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let most = f64::midpoint(xx, yy) + f64::midpoint(xx, -yy).hypot(xy);
    // Two ways to write the same direction; the longer one is the safer.
    let (one, two) = ([most - yy, xy, 0.0], [xy, most - xx, 0.0]);
    let longer = if dot3(one, one) > dot3(two, two) {
        one
    } else {
        two
    };
    norm3(longer.map(|v| v / most.max(1e-300))).unwrap_or([1.0, 0.0, 0.0])
}

/// Where the lines meet along which the readings off the plane were moved.
fn meeting_point(moved: &[Moved]) -> Option<[f64; 3]> {
    if moved.len() < LEAST {
        return None;
    }
    let count = |e: [f64; 3]| moved.iter().filter(|m| miss(e, m) <= m.2).count();
    let mut rng = 7_u64;
    let mut best: Option<(usize, [f64; 3])> = None;
    for _ in 0..300 {
        let mut line = || {
            let m = &moved[(next_rng(&mut rng) as usize) % moved.len()];
            cross3(m.0, m.1)
        };
        let (a, b) = (line(), line());
        let Some(e) = norm3(cross3(a, b).map(|v| v * UNIT * UNIT)) else {
            continue;
        };
        let n = count(e);
        if best.is_none_or(|b| n > b.0) {
            best = Some((n, e));
        }
    }
    let (n, mut e) = best?;
    // Stray readings are off their lines; when most are, the lines do not meet.
    if n * 2 < moved.len() {
        return None;
    }
    for _ in 0..4 {
        let mut sum = [[0.0_f64; 3]; 3];
        for m in moved.iter().filter(|m| miss(e, m) <= m.2) {
            let (n, l) = (cross3(m.0, m.1), cross3(e, m.0));
            let w = 1.0 / ((l[0] * l[0] + l[1] * l[1]) * m.2 * m.2).max(1e-18);
            for (row, a) in sum.iter_mut().zip(n) {
                for (v, b) in row.iter_mut().zip(n) {
                    *v += w * a * b;
                }
            }
        }
        let next = jacobi_smallest_n(sum, 30).3;
        if count(next) * 10 < count(e) * 9 {
            break;
        }
        e = next;
    }
    norm3([e[0] * UNIT, e[1] * UNIT, e[2]])
}

impl TwoViewRule {
    /// The rule of a room whose main plane is `plane` (straightened camera pixels to projector
    /// pixels), from the readings `off` it: straightened camera pixel, projector pixel, band.
    /// Its relief is 0 on that plane. With too few readings off the plane, or readings whose
    /// lines meet nowhere, what is off it is taken to be moved the way most of them were.
    #[must_use]
    pub fn from_plane(plane: &Homography, off: &[(Vec2, Vec2, u8)]) -> Self {
        let moved = moved(plane, off);
        let e = meeting_point(&moved).unwrap_or_else(|| way(&moved));
        let s = plane.matrix().0;
        let f = Mat3([0.0, -e[2], e[1], e[2], 0.0, -e[0], -e[1], e[0], 0.0]).mul(&Mat3(s));
        Self {
            f: f.0,
            e,
            s,
            median_err_px: 0.0,
            median_sigma: 0.0,
            off_plane_fraction: 0.0,
            misread_fraction: 0.0,
            samples: off.len(),
        }
    }

    /// The map from straightened camera pixels to projector pixels on the flat face whose relief
    /// is `relief[0] * x + relief[1] * y + relief[2]`.
    #[must_use]
    pub fn plane_map(&self, relief: [f64; 3]) -> Option<Homography> {
        let mut m = self.s;
        for (r, e) in self.e.iter().enumerate() {
            for (c, v) in relief.iter().enumerate() {
                m[r * 3 + c] += e * v;
            }
        }
        // The rule leaves the size of the numbers open; the inverse wants them near 1.
        let most = m.iter().fold(0.0_f64, |a, v| a.max(v.abs()));
        if !most.is_finite() || most < 1e-300 {
            return None;
        }
        Homography::from_matrix(Mat3(m.map(|v| v / most))).ok()
    }

    /// Where the projector lights the straightened camera pixel `cam` when its relief is `k`,
    /// and by how much `k` grows for each projector pixel further along.
    #[must_use]
    pub fn at_relief(&self, cam: Vec2, k: f64) -> Option<(Vec2, f64)> {
        let x = [cam.x, cam.y, 1.0];
        let s = mul3v(&self.s, x);
        let y: [f64; 3] = std::array::from_fn(|i| s[i] + k * self.e[i]);
        if y[2].abs() < 1e-300 {
            return None;
        }
        let place = [y[0] / y[2], y[1] / y[2], 1.0];
        let l = mul3v(&self.f, x);
        let n = l[0].hypot(l[1]);
        let w = cross3(self.e, place);
        let across = dot3(w, w).sqrt();
        if n < 1e-300 || across < 1e-12 {
            return None;
        }
        let u = cross3([-l[1] / n, l[0] / n, 0.0], place);
        let g = y[2].abs() * dot3(u, u).sqrt() / across;
        let p = Vec2::new(place[0], place[1]);
        (p.is_finite() && g.is_finite() && g > 0.0).then_some((p, g))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::homography;

    /// A wall, and a box front whose map is the wall's moved along lines through one point.
    fn maps() -> (Homography, Homography, [f64; 3]) {
        let wall =
            Homography::from_matrix(Mat3([1.4, 0.03, 60.0, -0.02, 1.45, 40.0, 1e-5, -2e-5, 1.0]))
                .expect("a wall");
        let e = [2600.0, 300.0, 1.0];
        let m = [2e-6, -1e-6, 0.012];
        let mut b = wall.matrix().0;
        for (row, e) in b.chunks_exact_mut(3).zip(e) {
            for (v, m) in row.iter_mut().zip(m) {
                *v += e * m;
            }
        }
        (wall, Homography::from_matrix(Mat3(b)).expect("a box"), e)
    }

    fn readings(map: &Homography, x0: u32, y0: u32) -> Vec<(Vec2, Vec2, u8)> {
        (0..400u32)
            .map(|i| {
                let c = Vec2::new(
                    f64::from(x0 + i % 20 * 6) + 0.5,
                    f64::from(y0 + i / 20 * 6) + 0.5,
                );
                (c, map.map(c).expect("in front"), 0)
            })
            .collect()
    }

    #[test]
    fn a_wall_and_a_small_box_give_the_rule_of_the_room() {
        let (wall, front, e) = maps();
        let mut off = readings(&front, 500, 200);
        // One in ten is a stray.
        for (i, r) in off.iter_mut().enumerate().filter(|(i, _)| i % 10 == 0) {
            r.1 = r.1 + Vec2::new(40.0, if i % 20 == 0 { 90.0 } else { -70.0 });
        }
        let rule = TwoViewRule::from_plane(&wall, &off);
        let found = [rule.e[0] / rule.e[2], rule.e[1] / rule.e[2]];
        assert!(
            (found[0] - e[0]).abs() < 30.0 && (found[1] - e[1]).abs() < 30.0,
            "{found:?}"
        );
        // The box front is one plane under it, and its map comes back.
        let pts: Vec<(Vec2, f64)> = off
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 10 != 0)
            .filter_map(|(_, r)| Some((r.0, rule.relief(r.0, r.1, 0)?.k)))
            .collect();
        let relief = homography::fit_relief_plane(&pts).expect("a plane");
        let map = rule.plane_map(relief).expect("a map");
        for c in [Vec2::new(480.0, 180.0), Vec2::new(640.0, 340.0)] {
            let (a, b) = (map.map(c).expect("a"), front.map(c).expect("b"));
            assert!(a.distance(b) < 0.1, "{a:?} {b:?}");
            let k = relief[0] * c.x + relief[1] * c.y + relief[2];
            let (p, g) = rule.at_relief(c, k).expect("lit");
            assert!(p.distance(a) < 1e-6);
            let (q, _) = rule.at_relief(c, k + g).expect("lit");
            assert!((q.distance(p) - 1.0).abs() < 0.02, "{}", q.distance(p));
        }
    }

    #[test]
    fn readings_that_agree_on_nothing_leave_the_plane_alone() {
        let (wall, _, _) = maps();
        let rule = TwoViewRule::from_plane(&wall, &[]);
        let c = Vec2::new(320.0, 200.0);
        let p = wall.map(c).expect("lit");
        assert!(rule.relief(c, p, 0).expect("read").k.abs() < 1e-9);
        let map = rule.plane_map([0.0; 3]).expect("a map");
        assert!(map.map(c).expect("lit").distance(p) < 1e-9);
    }
}
