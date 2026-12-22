//! The arithmetic under [`crate::stereo_pose`]: what ties two views together (an eight-point
//! fit, outliers left out), which camera steps that can mean, and the refinement of three views
//! together with how sure it is of each number.

use crate::depth::{add3, cross3, dot3, len3, norm3, scale3, sub3};
use crate::homography::{self, RansacSettings};
use crate::lens::LensDistortion;
use crate::stereo_pose::{Eye, Match};
use lumap_core::geom::Vec2;

/// Pixels off its line a point may be and count as agreeing.
const INLIER: f64 = 2.0;
/// How far off a flat plane a point may be and count as on it, as a share of the picture's width.
const FLAT_WITHIN: f64 = 0.004;
/// Errors over this many sigmas pull no harder (Huber's weights).
const HUBER: f64 = 2.0;

pub(crate) type M3 = [[f64; 3]; 3];

/// Small repeatable dice: the same scans always give the same answer.
pub(crate) struct Dice(pub u32);

impl Dice {
    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.0 >> 8) as usize % n.max(1)
    }
}

pub(crate) fn median(v: &mut [f64]) -> Option<f64> {
    let mid = v.len() / 2;
    (!v.is_empty()).then(|| *v.select_nth_unstable_by(mid, f64::total_cmp).1)
}

pub(crate) fn mul_v(m: &M3, v: [f64; 3]) -> [f64; 3] {
    [dot3(m[0], v), dot3(m[1], v), dot3(m[2], v)]
}

pub(crate) fn transpose(m: &M3) -> M3 {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| m[j][i]))
}

pub(crate) fn mul(a: &M3, b: &M3) -> M3 {
    let b = transpose(b);
    a.map(|row| [0, 1, 2].map(|j| dot3(row, b[j])))
}

fn skew(t: [f64; 3]) -> M3 {
    [[0.0, -t[2], t[1]], [t[2], 0.0, -t[0]], [-t[1], t[0], 0.0]]
}

/// The turn by `w` (axis times angle).
pub(crate) fn turn(w: [f64; 3]) -> M3 {
    let angle = len3(w);
    let one = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if angle < 1e-12 {
        return one;
    }
    let k = skew(scale3(w, 1.0 / angle));
    let kk = mul(&k, &k);
    let (s, c) = angle.sin_cos();
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| one[i][j] + s * k[i][j] + (1.0 - c) * kk[i][j]))
}

/// Solves `m x = b`. `None` when `m` has no inverse.
fn solve(m: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    let mut m: Vec<Vec<f64>> = m.to_vec();
    let mut b = b.to_vec();
    for c in 0..n {
        let best = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[best][c].abs() < 1e-300 || !m[best][c].is_finite() {
            return None;
        }
        m.swap(c, best);
        b.swap(c, best);
        let (top, rest) = m.split_at_mut(c + 1);
        let pivot = &top[c];
        let of = b[c];
        for (row, value) in rest.iter_mut().zip(&mut b[c + 1..]) {
            let f = row[c] / pivot[c];
            for (v, p) in row.iter_mut().zip(pivot).skip(c) {
                *v -= f * p;
            }
            *value -= f * of;
        }
    }
    for c in (0..n).rev() {
        let sum: f64 = (c + 1..n).map(|k| m[c][k] * b[k]).sum();
        b[c] = (b[c] - sum) / m[c][c];
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

/// A straightened picture position as a direction: the picture's middle is straight ahead.
pub(crate) fn ray(p: Vec2, focal: f64, middle: Vec2) -> [f64; 3] {
    [(p.x - middle.x) / focal, (p.y - middle.y) / focal, 1.0]
}

/// The direction `rows` do least to, of length one, by least squares (inverse iteration).
fn least<const N: usize>(rows: &[[f64; N]]) -> Option<Vec<f64>> {
    let mut m = vec![vec![0.0f64; N]; N];
    for row in rows {
        for (line, x) in m.iter_mut().zip(row) {
            for (v, y) in line.iter_mut().zip(row) {
                *v += x * y;
            }
        }
    }
    let trace: f64 = (0..N).map(|i| m[i][i]).sum();
    for (i, row) in m.iter_mut().enumerate() {
        row[i] += trace * 1e-12;
    }
    let mut v: Vec<f64> = (0..N).map(|i| 1.0 + 0.1 * i as f64).collect();
    for _ in 0..8 {
        v = solve(&m, &v)?;
        let len = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        for x in &mut v {
            *x /= len;
        }
    }
    Some(v)
}

/// The matrix `f` with `b . f a = 0` for every pair of rays, by least squares.
fn eight_point(pairs: &[([f64; 3], [f64; 3])]) -> Option<M3> {
    let rows: Vec<[f64; 9]> = pairs
        .iter()
        .map(|(a, b)| std::array::from_fn(|i| b[i / 3] * a[i % 3]))
        .collect();
    let v = least(&rows)?;
    Some([0, 1, 2].map(|i| [0, 1, 2].map(|j| v[i * 3 + j])))
}

/// How far, in pixels, the pair of rays is from meeting (Sampson's distance).
pub(crate) fn off_line(e: &M3, ra: [f64; 3], rb: [f64; 3], fa: f64, fb: f64) -> f64 {
    let l = mul_v(e, ra);
    let m = mul_v(&transpose(e), rb);
    let slope =
        (l[0] * l[0] + l[1] * l[1]) / (fb * fb) + (m[0] * m[0] + m[1] * m[1]) / (fa * fa) + 1e-30;
    dot3(rb, l) / slope.sqrt()
}

/// A turn and a move from one view to another: `x2 = turn x1 + way`. A projector's `turn` is any
/// matrix: its turn and whatever its lens and settings do to the picture, in one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Step {
    pub turn: M3,
    pub way: [f64; 3],
}

impl Step {
    pub(crate) fn essential(&self) -> M3 {
        mul(&skew(self.way), &self.turn)
    }

    /// How far along each ray the point both see is.
    pub(crate) fn depths(&self, ra: [f64; 3], rb: [f64; 3]) -> Option<(f64, f64)> {
        let d = mul_v(&self.turn, ra);
        let c = cross3(d, rb);
        let n = dot3(c, c);
        if n < 1e-14 {
            return None;
        }
        let z = dot3(cross3(rb, self.way), c) / n;
        let at = add3(scale3(d, z), self.way);
        Some((z, dot3(at, rb) / dot3(rb, rb)))
    }

    pub(crate) fn in_front(&self, ra: [f64; 3], rb: [f64; 3]) -> bool {
        self.depths(ra, rb).is_some_and(|(a, b)| a > 0.0 && b > 0.0)
    }
}

/// The four steps an essential matrix can mean.
fn steps_of(e: &M3) -> Option<[Step; 4]> {
    let c = transpose(e);
    let way = [cross3(c[0], c[1]), cross3(c[1], c[2]), cross3(c[2], c[0])]
        .into_iter()
        .max_by(|a, b| len3(*a).total_cmp(&len3(*b)))?;
    let size = (e.iter().flatten().map(|v| v * v).sum::<f64>() / 2.0).sqrt();
    if len3(way) < 1e-12 || size < 1e-12 {
        return None;
    }
    let way = norm3(way);
    let e = e.map(|r| scale3(r, 1.0 / size));
    let cofactors = [cross3(e[1], e[2]), cross3(e[2], e[0]), cross3(e[0], e[1])];
    let turned = |sign: f64| {
        let t = mul(&skew(way), &e.map(|r| scale3(r, sign)));
        let x = norm3(sub3(cofactors[0], t[0]));
        let second = sub3(cofactors[1], t[1]);
        let y = norm3(sub3(second, scale3(x, dot3(x, second))));
        [x, y, cross3(x, y)]
    };
    let (r, s) = (turned(1.0), turned(-1.0));
    let step = |turn, sign| Step {
        turn,
        way: scale3(way, sign),
    };
    Some([step(r, 1.0), step(r, -1.0), step(s, 1.0), step(s, -1.0)])
}

/// What ties two views together before their focal lengths are known.
pub(crate) struct Tie {
    /// For positions measured in half picture widths from the middle.
    pub f: M3,
    /// Which points agree with it.
    pub agree: Vec<bool>,
}

/// A step that may be right: how far off it is, the two focal lengths it goes with, the step.
pub(crate) type Guess = (f64, (f64, f64), Step);

/// Two views' pictures: width and middle of each.
#[derive(Clone, Copy)]
pub(crate) struct Pair {
    pub a: (f64, Vec2),
    pub b: (f64, Vec2),
}

impl Pair {
    /// Finds what ties the matched, straightened positions together, outliers left out.
    pub(crate) fn tie(&self, points: &[(Vec2, Vec2)]) -> Option<Tie> {
        let (sa, sb) = (self.a.0 / 2.0, self.b.0 / 2.0);
        let rays: Vec<_> = points
            .iter()
            .map(|(a, b)| (ray(*a, sa, self.a.1), ray(*b, sb, self.b.1)))
            .collect();
        let agree = |f: &M3| -> Vec<bool> {
            rays.iter()
                .map(|(a, b)| off_line(f, *a, *b, sa, sb).abs() < INLIER)
                .collect()
        };
        let mut dice = Dice(12_345);
        let mut best: Option<(usize, M3)> = None;
        for _ in 0..200 {
            let few: [_; 8] = std::array::from_fn(|_| rays[dice.below(rays.len())]);
            let Some(f) = eight_point(&few) else { continue };
            let n = agree(&f).iter().filter(|x| **x).count();
            if best.as_ref().is_none_or(|b| n > b.0) {
                best = Some((n, f));
            }
        }
        let (_, mut f) = best?;
        for _ in 0..3 {
            let kept: Vec<_> = rays
                .iter()
                .zip(agree(&f))
                .filter_map(|(r, on)| on.then_some(*r))
                .collect();
            if kept.len() < 8 {
                return None;
            }
            f = eight_point(&kept)?;
        }
        Some(Tie {
            agree: agree(&f),
            f,
        })
    }

    /// The steps that fit `f` for the focal lengths tried, best first.
    pub(crate) fn guesses(
        &self,
        f: &M3,
        points: &[(Vec2, Vec2)],
        focal_a: &[f64],
        focal_b: &[f64],
    ) -> Vec<Guess> {
        let (sa, sb) = (self.a.0 / 2.0, self.b.0 / 2.0);
        let some: Vec<_> = points.iter().step_by((points.len() / 150).max(1)).collect();
        let mut out = Vec::new();
        let pairs = focal_a
            .iter()
            .flat_map(|a| focal_b.iter().map(move |b| (*a, *b)));
        for (fa, fb) in pairs {
            let (da, db) = ([fa / sa, fa / sa, 1.0], [fb / sb, fb / sb, 1.0]);
            let e: M3 = [0, 1, 2].map(|i| [0, 1, 2].map(|j| f[i][j] * db[i] * da[j]));
            for step in steps_of(&e).into_iter().flatten() {
                let e = step.essential();
                let mut front = 0usize;
                let mut errors: Vec<f64> = some
                    .iter()
                    .map(|(a, b)| {
                        let (ra, rb) = (ray(*a, fa, self.a.1), ray(*b, fb, self.b.1));
                        front += usize::from(step.in_front(ra, rb));
                        off_line(&e, ra, rb, fa, fb).abs()
                    })
                    .collect();
                if front as f64 > 0.9 * some.len() as f64 {
                    if let Some(error) = median(&mut errors) {
                        out.push((error, (fa, fb), step));
                    }
                }
            }
        }
        out.sort_by(|x: &Guess, y: &Guess| x.0.total_cmp(&y.0));
        out
    }

    /// The share of the points one flat plane explains.
    pub(crate) fn flat_share(&self, points: &[(Vec2, Vec2)]) -> f64 {
        let settings = RansacSettings {
            threshold: self.b.0 * FLAT_WITHIN,
            ..RansacSettings::default()
        };
        homography::ransac(points, &settings).map_or(0.0, |(_, on)| {
            on.iter().filter(|x| **x).count() as f64 / points.len().max(1) as f64
        })
    }
}

/// How many numbers are found for the two cameras, in this order: their focal lengths (as
/// logarithms), the second camera's turn (three) and way (two), and both lenses' bends.
pub(crate) const CAMERAS: usize = 9;

/// How many more a projector of any kind has: a three by four matrix, up to its size.
pub(crate) const PROJECTOR: usize = 11;

/// The views while they are refined together: the two cameras alone, then with the projector.
///
/// The projector is not taken for a plain lens. Keystone, "screen fit" and a 16:9 picture on a
/// 16:10 chip squash the picture and make it lean, and a fit that does not know of them agrees
/// with the scans to a pixel and puts walls tens of degrees off. Whatever they do is a flat
/// map of the picture, so a free matrix holds all of it.
pub(crate) struct Refine<'a> {
    eyes: (Eye, Eye),
    /// Half the projector's picture width, and its middle.
    projector: (f64, Vec2),
    points: &'a [Match],
    /// What the second camera's turn and way are measured from.
    first: Step,
    /// The projector they are refined with, and which entry of its matrix is held at one.
    first_p: Option<(Step, usize)>,
    /// The two directions the second camera's way can change in.
    across: ([f64; 3], [f64; 3]),
}

/// Two directions across `way` and each other.
pub(crate) fn across(way: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let aside = if way[0].abs() < 0.7 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let one = norm3(cross3(way, aside));
    (one, cross3(way, one))
}

/// One set of unknowns, spelled out.
pub(crate) struct Views {
    pub fa: f64,
    pub fb: f64,
    pub lens: (LensDistortion, LensDistortion),
    /// From the first camera to the second.
    pub b: Step,
    p: Option<Step>,
}

impl<'a> Refine<'a> {
    pub(crate) fn new(
        eyes: (Eye, Eye),
        projector: (f64, Vec2),
        points: &'a [Match],
        first: Step,
    ) -> Self {
        Self {
            eyes,
            projector: (projector.0 / 2.0, projector.1),
            points,
            first,
            first_p: None,
            across: across(first.way),
        }
    }

    /// The same cameras over `points`, refined together with a projector near `p`.
    pub(crate) fn with_projector<'b>(&self, points: &'b [Match], p: &Step) -> Option<Refine<'b>> {
        let all = p.turn.concat();
        let held = (0..9).max_by(|&i, &j| all[i].abs().total_cmp(&all[j].abs()))?;
        let k = 1.0 / all[held];
        k.is_finite().then(|| Refine {
            eyes: self.eyes,
            projector: self.projector,
            points,
            first: self.first,
            first_p: Some((
                Step {
                    turn: p.turn.map(|row| scale3(row, k)),
                    way: scale3(p.way, k),
                },
                held,
            )),
            across: self.across,
        })
    }

    /// Both cameras' rays to a point.
    pub(crate) fn rays(&self, v: &Views, m: &Match) -> ([f64; 3], [f64; 3]) {
        (
            ray(v.lens.0.undistort(m.a), v.fa, self.eyes.0.middle()),
            ray(v.lens.1.undistort(m.b), v.fb, self.eyes.1.middle()),
        )
    }

    /// `None` for lenses no camera has.
    pub(crate) fn views(&self, x: &[f64]) -> Option<Views> {
        let (a, b) = &self.eyes;
        let (fa, fb) = (x[0].exp(), x[1].exp());
        let usual = |f: f64, w: f64| f > 0.35 * w && f < 3.5 * w;
        if !usual(fa, a.width()) || !usual(fb, b.width()) || x[7].abs() > 0.7 || x[8].abs() > 0.7 {
            return None;
        }
        let bend = add3(scale3(self.across.0, x[5]), scale3(self.across.1, x[6]));
        let p = self.first_p.map(|(mut p, held)| {
            let free = (0..9).filter(|i| *i != held);
            for (i, change) in free.zip(&x[CAMERAS..]) {
                p.turn[i / 3][i % 3] += change;
            }
            for (way, change) in p.way.iter_mut().zip(&x[CAMERAS + 8..]) {
                *way += change;
            }
            p
        });
        Some(Views {
            fa,
            fb,
            lens: (
                LensDistortion { k1: x[7], ..a.lens },
                LensDistortion { k1: x[8], ..b.lens },
            ),
            b: Step {
                turn: mul(&turn([x[2], x[3], x[4]]), &self.first.turn),
                way: norm3(add3(self.first.way, bend)),
            },
            p,
        })
    }

    /// How far every point is off, pair of views by pair of views, in pixels.
    pub(crate) fn errors(&self, x: &[f64]) -> Option<Vec<f64>> {
        let v = self.views(x)?;
        let ab = v.b.essential();
        let Some(p) = v.p else {
            let off = |m: &Match| {
                let (ra, rb) = self.rays(&v, m);
                off_line(&ab, ra, rb, v.fa, v.fb)
            };
            return Some(self.points.iter().map(off).collect());
        };
        let back = mul(&p.turn, &transpose(&v.b.turn));
        let from_b = Step {
            turn: back,
            way: sub3(p.way, mul_v(&back, v.b.way)),
        };
        let (ap, bp) = (p.essential(), from_b.essential());
        let (half, middle) = self.projector;
        let mut out = Vec::with_capacity(self.points.len() * 3);
        for m in self.points {
            let (ra, rb) = self.rays(&v, m);
            let rp = ray(m.p, half, middle);
            out.push(off_line(&ab, ra, rb, v.fa, v.fb));
            out.push(off_line(&ap, ra, rp, v.fa, half));
            out.push(off_line(&bp, rb, rp, v.fb, half));
        }
        Some(out)
    }

    /// The projector from where the two cameras see the points in the room: the matrix that
    /// takes them to their projector pixels, nothing assumed about it.
    pub(crate) fn projector_of(&self, v: &Views) -> Option<Step> {
        let (half, middle) = self.projector;
        let seen: Vec<([f64; 3], [f64; 3])> = self
            .points
            .iter()
            .filter_map(|m| {
                let (ra, rb) = self.rays(v, m);
                let (za, zb) = v.b.depths(ra, rb)?;
                (za > 0.0 && zb > 0.0).then(|| (scale3(ra, za), ray(m.p, half, middle)))
            })
            .collect();
        // Counted in the middle distance, so that all twelve numbers are of one size.
        let mut far: Vec<f64> = seen.iter().map(|(at, _)| len3(*at)).collect();
        let size = 1.0 / median(&mut far)?;
        let mut weights = vec![1.0; seen.len()];
        let mut found = None;
        for _ in 0..4 {
            let mut rows: Vec<[f64; 12]> = Vec::with_capacity(seen.len() * 2);
            for ((at, q), w) in seen.iter().zip(&weights) {
                let at = scale3(*at, size * w);
                let at = [at[0], at[1], at[2], *w];
                for (side, off) in q.iter().take(2).enumerate() {
                    rows.push(std::array::from_fn(|i| match i / 4 {
                        2 => -off * at[i % 4],
                        k if k == side => at[i % 4],
                        _ => 0.0,
                    }));
                }
            }
            let x = least(&rows)?;
            let p = Step {
                turn: [0, 1, 2].map(|i| [0, 1, 2].map(|j| x[i * 4 + j] * size)),
                way: [x[3], x[7], x[11]],
            };
            let off: Vec<(f64, f64)> = seen
                .iter()
                .map(|(at, q)| {
                    let y = add3(mul_v(&p.turn, *at), p.way);
                    let off = (y[0] / y[2] - q[0]).hypot(y[1] / y[2] - q[1]) * half;
                    (off, y[2].abs().max(1e-9))
                })
                .collect();
            let mut sizes: Vec<f64> = off.iter().map(|(off, _)| *off).collect();
            let usual = (1.5 * median(&mut sizes)?).max(0.05);
            for (w, (off, z)) in weights.iter_mut().zip(off) {
                *w = (usual / off.max(1e-9)).min(1.0) / z;
            }
            found = Some(p);
        }
        found
    }
}

/// A refined fit: the unknowns, how far off it is, and the normal equations at it.
pub(crate) struct Fit {
    pub x: Vec<f64>,
    pub sigma: f64,
    normal: Vec<Vec<f64>>,
}

impl Fit {
    /// One sigma of unknown `k`.
    pub(crate) fn unsure(&self, k: usize) -> f64 {
        let n = self.x.len();
        let d: Vec<f64> = (0..n).map(|i| self.normal[i][i].sqrt() + 1e-30).collect();
        let mut m = self.normal.clone();
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v /= d[i] * d[j];
            }
            row[i] += 1e-12;
        }
        let mut unit = vec![0.0; n];
        unit[k] = 1.0;
        solve(&m, &unit).map_or(f64::INFINITY, |v| self.sigma * v[k].max(0.0).sqrt() / d[k])
    }
}

/// How far off most errors are, outliers ignored.
fn spread(r: &[f64]) -> Option<f64> {
    let mut sizes: Vec<f64> = r.iter().map(|v| v.abs()).collect();
    median(&mut sizes).map(|m| (1.4826 * m).max(1e-3))
}

pub(crate) fn cost(r: &[f64], sigma: f64) -> f64 {
    r.iter()
        .map(|v| {
            let e = v.abs() / sigma;
            if e < HUBER {
                e * e
            } else {
                2.0 * HUBER * e - HUBER * HUBER
            }
        })
        .sum()
}

/// Levenberg and Marquardt's descent from `x` on what `errors` says of it (`None` where it may
/// not go), outliers weighed down.
pub(crate) fn refine(errors: impl Fn(&[f64]) -> Option<Vec<f64>>, mut x: Vec<f64>) -> Option<Fit> {
    let mut r = errors(&x)?;
    let mut damping = 1e-3_f64;
    let mut fit = None;
    for _ in 0..40 {
        let sigma = spread(&r)?;
        let was = cost(&r, sigma);
        let slopes: Vec<Vec<f64>> = (0..x.len())
            .map(|k| {
                let nudged = |h: f64| {
                    let mut y = x.clone();
                    y[k] += h;
                    errors(&y).unwrap_or_else(|| r.clone())
                };
                let (up, down) = (nudged(1e-6), nudged(-1e-6));
                up.iter().zip(&down).map(|(u, d)| (u - d) / 2e-6).collect()
            })
            .collect();
        let weights: Vec<f64> = r
            .iter()
            .map(|v| (HUBER * sigma / v.abs().max(1e-300)).min(1.0))
            .collect();
        let dot = |a: &[f64], b: &[f64]| -> f64 {
            let pairs = a.iter().zip(b);
            weights.iter().zip(pairs).map(|(w, (a, b))| w * a * b).sum()
        };
        let normal: Vec<Vec<f64>> = slopes
            .iter()
            .map(|a| slopes.iter().map(|b| dot(a, b)).collect())
            .collect();
        let pull: Vec<f64> = slopes.iter().map(|a| dot(a, &r)).collect();
        let mut gained = 0.0;
        for _ in 0..8 {
            let mut damped = normal.clone();
            for (i, row) in damped.iter_mut().enumerate() {
                row[i] += damping * row[i] + 1e-9;
            }
            let next = solve(&damped, &pull).and_then(|d| {
                let y: Vec<f64> = x.iter().zip(&d).map(|(x, d)| x - d).collect();
                let off = errors(&y)?;
                Some((y, off))
            });
            if let Some((y, off)) = next {
                let now = cost(&off, sigma);
                if now < was {
                    gained = (was - now) / was;
                    (x, r) = (y, off);
                    damping = (damping * 0.2).max(1e-9);
                    break;
                }
            }
            damping *= 6.0;
        }
        fit = Some(Fit {
            x: x.clone(),
            sigma,
            normal,
        });
        if gained < 1e-6 {
            break;
        }
    }
    fit
}
