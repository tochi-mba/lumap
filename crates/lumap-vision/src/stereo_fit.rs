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

fn mul(a: &M3, b: &M3) -> M3 {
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

/// The matrix `f` with `b . f a = 0` for every pair of rays, by least squares.
fn eight_point(pairs: &[([f64; 3], [f64; 3])]) -> Option<M3> {
    let mut m = vec![vec![0.0f64; 9]; 9];
    for (a, b) in pairs {
        let row: [f64; 9] = std::array::from_fn(|i| b[i / 3] * a[i % 3]);
        for (line, x) in m.iter_mut().zip(row) {
            for (v, y) in line.iter_mut().zip(row) {
                *v += x * y;
            }
        }
    }
    let trace: f64 = (0..9).map(|i| m[i][i]).sum();
    for (i, row) in m.iter_mut().enumerate() {
        row[i] += trace * 1e-12;
    }
    // The direction the matrix does least to, by inverse iteration.
    let mut v: Vec<f64> = (0..9).map(|i| 1.0 + 0.1 * f64::from(i)).collect();
    for _ in 0..8 {
        v = solve(&m, &v)?;
        let len = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        for x in &mut v {
            *x /= len;
        }
    }
    Some([0, 1, 2].map(|i| [0, 1, 2].map(|j| v[i * 3 + j])))
}

/// How far, in pixels, the pair of rays is from meeting (Sampson's distance).
fn off_line(e: &M3, ra: [f64; 3], rb: [f64; 3], fa: f64, fb: f64) -> f64 {
    let l = mul_v(e, ra);
    let m = mul_v(&transpose(e), rb);
    let slope =
        (l[0] * l[0] + l[1] * l[1]) / (fb * fb) + (m[0] * m[0] + m[1] * m[1]) / (fa * fa) + 1e-30;
    dot3(rb, l) / slope.sqrt()
}

/// A turn and a move from one view to another: `x2 = turn x1 + way`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Step {
    pub turn: M3,
    pub way: [f64; 3],
}

impl Step {
    fn essential(&self) -> M3 {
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

/// How many numbers the refinement finds, in this order: the cameras' focal lengths (as
/// logarithms), the second camera's turn (three) and way (two), both lenses' bends, and the
/// projector's focal length, the height of its axis, its turn (three) and its place (three).
pub(crate) const UNKNOWNS: usize = 17;

pub(crate) type Unknowns = [f64; UNKNOWNS];

/// The three views while they are refined together.
pub(crate) struct Refine<'a> {
    eyes: (Eye, Eye),
    projector: (f64, f64),
    points: &'a [Match],
    /// What the turns and ways are measured from: the second camera's and the projector's.
    first: Step,
    first_p: Step,
    /// The two directions the second camera's way can change in.
    across: ([f64; 3], [f64; 3]),
}

/// One set of unknowns, spelled out.
pub(crate) struct Views {
    pub fa: f64,
    pub fb: f64,
    pub lens: (LensDistortion, LensDistortion),
    /// From the first camera to the second.
    pub b: Step,
    fp: f64,
    middle_p: Vec2,
    p: Step,
}

impl<'a> Refine<'a> {
    pub(crate) fn new(
        eyes: (Eye, Eye),
        projector: (f64, f64),
        points: &'a [Match],
        first: Step,
        first_p: Step,
    ) -> Self {
        let aside = if first.way[0].abs() < 0.7 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let across = norm3(cross3(first.way, aside));
        Self {
            eyes,
            projector,
            points,
            first,
            first_p,
            across: (across, cross3(first.way, across)),
        }
    }

    /// `None` for lenses no camera or projector has.
    pub(crate) fn views(&self, x: &Unknowns) -> Option<Views> {
        let (a, b) = &self.eyes;
        let (fa, fb, fp) = (x[0].exp(), x[1].exp(), x[9].exp());
        let usual = |f: f64, w: f64| f > 0.35 * w && f < 3.5 * w;
        if !usual(fa, a.width())
            || !usual(fb, b.width())
            || !usual(fp, self.projector.0)
            || x[7].abs() > 0.7
            || x[8].abs() > 0.7
        {
            return None;
        }
        let bend = add3(scale3(self.across.0, x[5]), scale3(self.across.1, x[6]));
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
            fp,
            middle_p: Vec2::new(self.projector.0 / 2.0, self.projector.1 * (0.5 + x[10])),
            p: Step {
                turn: mul(&turn([x[11], x[12], x[13]]), &self.first_p.turn),
                way: add3(self.first_p.way, [x[14], x[15], x[16]]),
            },
        })
    }

    /// How far every point is off, pair of views by pair of views, in pixels.
    fn errors(&self, x: &Unknowns) -> Option<Vec<f64>> {
        let v = self.views(x)?;
        let back = mul(&v.p.turn, &transpose(&v.b.turn));
        let from_b = Step {
            turn: back,
            way: sub3(v.p.way, mul_v(&back, v.b.way)),
        };
        let (ab, ap, bp) = (v.b.essential(), v.p.essential(), from_b.essential());
        let (ma, mb) = (self.eyes.0.middle(), self.eyes.1.middle());
        let mut out = Vec::with_capacity(self.points.len() * 3 + 1);
        for m in self.points {
            let ra = ray(v.lens.0.undistort(m.a), v.fa, ma);
            let rb = ray(v.lens.1.undistort(m.b), v.fb, mb);
            let rp = ray(m.p, v.fp, v.middle_p);
            out.push(off_line(&ab, ra, rb, v.fa, v.fb));
            out.push(off_line(&ap, ra, rp, v.fa, v.fp));
            out.push(off_line(&bp, rb, rp, v.fb, v.fp));
        }
        // A projector's axis is somewhere near its picture unless the points say otherwise.
        out.push(x[10]);
        Some(out)
    }
}

/// A refined fit: the unknowns, how far off it is, and the normal equations at it.
pub(crate) struct Fit {
    pub x: Unknowns,
    pub sigma: f64,
    normal: Vec<Vec<f64>>,
}

impl Fit {
    /// One sigma of unknown `k`.
    pub(crate) fn unsure(&self, k: usize) -> f64 {
        let d: Vec<f64> = (0..UNKNOWNS)
            .map(|i| self.normal[i][i].sqrt() + 1e-30)
            .collect();
        let mut m = self.normal.clone();
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v /= d[i] * d[j];
            }
            row[i] += 1e-12;
        }
        let mut unit = vec![0.0; UNKNOWNS];
        unit[k] = 1.0;
        solve(&m, &unit).map_or(f64::INFINITY, |v| self.sigma * v[k].max(0.0).sqrt() / d[k])
    }
}

/// How far off most errors are, outliers ignored.
fn spread(r: &[f64]) -> Option<f64> {
    let mut sizes: Vec<f64> = r.iter().map(|v| v.abs()).collect();
    median(&mut sizes).map(|m| (1.4826 * m).max(1e-3))
}

fn cost(r: &[f64], sigma: f64) -> f64 {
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

/// Levenberg and Marquardt's descent from `x`, outliers weighed down.
pub(crate) fn refine(of: &Refine<'_>, mut x: Unknowns) -> Option<Fit> {
    let mut r = of.errors(&x)?;
    let mut damping = 1e-3_f64;
    let mut fit = None;
    for _ in 0..40 {
        let sigma = spread(&r)?;
        let was = cost(&r, sigma);
        let slopes: Vec<Vec<f64>> = (0..UNKNOWNS)
            .map(|k| {
                let nudged = |h: f64| {
                    let mut y = x;
                    y[k] += h;
                    of.errors(&y).unwrap_or_else(|| r.clone())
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
                let y: Unknowns = std::array::from_fn(|i| x[i] - d[i]);
                Some((y, of.errors(&y)?))
            });
            if let Some((y, errors)) = next {
                let now = cost(&errors, sigma);
                if now < was {
                    gained = (was - now) / was;
                    (x, r) = (y, errors);
                    damping = (damping * 0.2).max(1e-9);
                    break;
                }
            }
            damping *= 6.0;
        }
        fit = Some(Fit { x, sigma, normal });
        if gained < 1e-6 {
            break;
        }
    }
    fit
}
