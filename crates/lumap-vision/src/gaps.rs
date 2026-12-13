//! Filling the gaps in a scan's map.
//!
//! Where the camera could not read the stripes (a glossy patch, a blurred or clipped one, a
//! shadow) the scan's map of camera pixels to projector pixels has holes, and anything drawn
//! through it came out black there: a room view dropped the cells over a hole, and the scan's
//! photo in projector pixels was black in them. A gap inside what the camera read is filled from
//! the readings around it: each gap pixel looks out in eight directions for the nearest
//! readings, fits the plane they lie on (camera position to projector position, the nearest
//! weighing most) and reads its own value off it.
//!
//! The fill never smears across a depth break. Where the readings round a gap do not lie on one
//! plane (the edge of something standing in front of the wall, where neighbouring readings jump
//! by many projector pixels), the directions are split into the two runs that each do, and the
//! gap pixel takes the side of its nearest reading. A pixel is filled only between readings:
//! it needs one on two opposite sides within [`REACH`] camera pixels, so the dark round the
//! projection, and gaps wider than twice the reach, stay empty.
//!
//! Filled values are kept apart from the readings ([`Filled`]): the scan's own map keeps only
//! what the camera read, and fits that must stand on real readings (surfaces, snapping) never
//! see a filled one.

use crate::correspondence::Correspondence;
use lumap_core::geom::Vec2;

/// How far, in camera pixels, a gap pixel looks for readings in each direction: gaps up to
/// twice this wide are filled.
pub const REACH: u32 = 40;

/// How many readings in a row each direction takes, from the first it meets.
const DEPTH: usize = 3;

/// How far, in camera pixels' worth of projector pixels, a reading may sit off the plane fitted
/// to the readings round a gap before they count as two surfaces.
const BREAK: f64 = 3.0;

/// The eight directions, in order round the circle.
const DIRS: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// The gaps of a scan's map, filled.
#[derive(Debug, Clone)]
pub struct Filled {
    /// Camera width in pixels.
    pub cam_w: u32,
    /// Camera height in pixels.
    pub cam_h: u32,
    /// For every camera pixel, its filled projector position: NaN where the camera read it, or
    /// where it is left empty.
    pub proj: Vec<[f32; 2]>,
    /// How many camera pixels were filled.
    pub count: usize,
}

impl Filled {
    /// The filled value of camera pixel `(x, y)`; `None` where it was read or left empty.
    pub fn get(&self, x: u32, y: u32) -> Option<Vec2> {
        if x >= self.cam_w || y >= self.cam_h {
            return None;
        }
        let p = self.proj[y as usize * self.cam_w as usize + x as usize];
        (p[0].is_finite() && p[1].is_finite()).then(|| Vec2::new(f64::from(p[0]), f64::from(p[1])))
    }

    /// Whether camera pixel `i` was filled.
    pub fn is_filled(&self, i: usize) -> bool {
        self.proj.get(i).is_some_and(|p| p[0].is_finite())
    }
}

/// A reading round a gap pixel.
#[derive(Debug, Clone, Copy)]
struct Sample {
    /// Where it is, in camera pixels from the gap pixel.
    at: Vec2,
    /// Its projector position.
    p: Vec2,
    /// How much it counts in a fit.
    w: f64,
    /// How far it may sit off a fit.
    tol: f64,
}

/// A fit through some samples, read at the gap pixel.
#[derive(Debug, Clone, Copy)]
struct Fit {
    value: Vec2,
    /// Whether every sample lies on it.
    ok: bool,
    /// 0 for a plane, 1 for a line, 2 for a single point: the lower, the more it says.
    rank: u8,
    /// Sum of squared misses, weighted.
    miss: f64,
}

/// For every pixel, how many steps (in any of eight directions) to the nearest one that is set;
/// `u32::MAX` when none is.
pub(crate) fn steps_to(set: &[bool], w: usize, h: usize) -> Vec<u32> {
    let far = u32::MAX;
    let mut d: Vec<u32> = set.iter().map(|&s| if s { 0 } else { far }).collect();
    let near = |d: &[u32], x: i64, y: i64| -> u32 {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
            far
        } else {
            d[y as usize * w + x as usize]
        }
    };
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let best = [(-1, -1), (0, -1), (1, -1), (-1, 0)]
                .into_iter()
                .map(|(dx, dy)| near(&d, x + dx, y + dy))
                .min()
                .unwrap_or(far);
            let i = y as usize * w + x as usize;
            d[i] = d[i].min(best.saturating_add(1));
        }
    }
    for y in (0..h as i64).rev() {
        for x in (0..w as i64).rev() {
            let best = [(1, 1), (0, 1), (-1, 1), (1, 0)]
                .into_iter()
                .map(|(dx, dy)| near(&d, x + dx, y + dy))
                .min()
                .unwrap_or(far);
            let i = y as usize * w + x as usize;
            d[i] = d[i].min(best.saturating_add(1));
        }
    }
    d
}

fn det3(m: &[[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// The weighted least-squares fit of `p = b + a · at` through `samples`, read at the gap pixel:
/// a plane where they spread round it, a line where they lie on one (the directions all start
/// at the gap pixel, so such a line runs through it), their mean for a single point.
fn fit(samples: &[Sample]) -> Option<Fit> {
    if samples.is_empty() {
        return None;
    }
    let value = plane(samples)
        .map(|f| (f, 0))
        .or_else(|| line(samples).map(|f| (f, 1)))
        .unwrap_or_else(|| (mean(samples), 2));
    let ((b, a), rank) = value;
    let mut ok = true;
    let mut miss = 0.0;
    for s in samples {
        let model = b + Vec2::new(a[0].dot(s.at), a[1].dot(s.at));
        let off = model.distance(s.p);
        ok &= off <= s.tol;
        miss += s.w * off * off;
    }
    Some(Fit {
        value: b,
        ok,
        rank,
        miss,
    })
}

/// A fit's value at the gap pixel and its gradient (one row per projector coordinate).
type Affine = (Vec2, [Vec2; 2]);

fn plane(samples: &[Sample]) -> Option<Affine> {
    let mut m = [[0.0f64; 3]; 3];
    let mut rhs = [[0.0f64; 3]; 2];
    for s in samples {
        let row = [1.0, s.at.x, s.at.y];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += s.w * row[i] * row[j];
            }
            rhs[0][i] += s.w * row[i] * s.p.x;
            rhs[1][i] += s.w * row[i] * s.p.y;
        }
    }
    let d = det3(&m);
    let size = m[0][0] * m[1][1] * m[2][2];
    if size.is_nan() || size <= 0.0 || !d.is_finite() || d.abs() <= 1e-6 * size {
        return None;
    }
    // Cramer's rule, a column at a time.
    let solve = |b: [f64; 3]| -> [f64; 3] {
        let mut out = [0.0; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let mut c = m;
            for (row, v) in c.iter_mut().zip(b) {
                row[k] = v;
            }
            *o = det3(&c) / d;
        }
        out
    };
    let (x, y) = (solve(rhs[0]), solve(rhs[1]));
    Some((
        Vec2::new(x[0], y[0]),
        [Vec2::new(x[1], x[2]), Vec2::new(y[1], y[2])],
    ))
}

fn line(samples: &[Sample]) -> Option<Affine> {
    // The line every sample lies on runs through the gap pixel: along the first sample.
    let first = samples.iter().find(|s| s.at.length() > 1e-9)?.at;
    let u = first.scale(1.0 / first.length());
    // Two lone readings in different directions lie on a line that misses the gap pixel.
    if samples
        .iter()
        .any(|s| u.cross(s.at).abs() > 1e-6 * s.at.length())
    {
        return None;
    }
    let (mut sw, mut st, mut stt) = (0.0, 0.0, 0.0);
    let (mut sp, mut stp) = (Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0));
    for s in samples {
        let t = s.at.dot(u);
        sw += s.w;
        st += s.w * t;
        stt += s.w * t * t;
        sp = sp + s.p.scale(s.w);
        stp = stp + s.p.scale(s.w * t);
    }
    let d = sw * stt - st * st;
    if d.is_nan() || d <= 1e-9 * sw * stt.max(1e-9) {
        return None;
    }
    let slope = (stp.scale(sw) - sp.scale(st)).scale(1.0 / d);
    let b = (sp - slope.scale(st)).scale(1.0 / sw);
    Some((b, [u.scale(slope.x), u.scale(slope.y)]))
}

fn mean(samples: &[Sample]) -> Affine {
    let w: f64 = samples.iter().map(|s| s.w).sum();
    let p = samples
        .iter()
        .fold(Vec2::new(0.0, 0.0), |acc, s| acc + s.p.scale(s.w));
    (p.scale(1.0 / w.max(1e-12)), [Vec2::new(0.0, 0.0); 2])
}

/// Stack-allocated fixed-capacity samples along one ray (`DEPTH = 3`).
#[derive(Clone, Copy)]
struct RaySamples {
    items: [Sample; DEPTH],
    len: usize,
}

impl Default for RaySamples {
    fn default() -> Self {
        let zero = Sample {
            at: Vec2::ZERO,
            p: Vec2::ZERO,
            w: 0.0,
            tol: 0.0,
        };
        Self {
            items: [zero; DEPTH],
            len: 0,
        }
    }
}

impl RaySamples {
    fn push(&mut self, s: Sample) {
        if self.len < DEPTH {
            self.items[self.len] = s;
            self.len += 1;
        }
    }

    fn as_slice(&self) -> &[Sample] {
        &self.items[..self.len]
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn first(&self) -> Option<&Sample> {
        (self.len > 0).then(|| &self.items[0])
    }

    #[cfg(test)]
    fn clear(&mut self) {
        self.len = 0;
    }
}

/// The readings camera pixel `(x, y)` sees in each of the eight directions: the first met
/// within [`REACH`] and up to [`DEPTH`] in a row from it, while they run on smoothly.
fn look(corr: &Correspondence, x: u32, y: u32, tol: f64) -> [RaySamples; 8] {
    let mut rays = [RaySamples::default(); 8];
    for (ray, (dx, dy)) in rays.iter_mut().zip(DIRS) {
        let at = |k: i64| -> Option<(Vec2, usize)> {
            let (cx, cy) = (i64::from(x) + dx * k, i64::from(y) + dy * k);
            if cx < 0 || cy < 0 {
                return None;
            }
            let p = corr.get(cx as u32, cy as u32)?;
            Some((p, cy as usize * corr.cam_w as usize + cx as usize))
        };
        let inside = |k: i64| {
            let (cx, cy) = (i64::from(x) + dx * k, i64::from(y) + dy * k);
            cx >= 0 && cy >= 0 && cx < i64::from(corr.cam_w) && cy < i64::from(corr.cam_h)
        };
        let Some(first) = (1..=i64::from(REACH))
            .take_while(|&k| inside(k))
            .find(|&k| at(k).is_some())
        else {
            continue;
        };
        let mut last: Option<Vec2> = None;
        for k in first..first + DEPTH as i64 {
            let Some((p, i)) = at(k) else { break };
            // A run that jumps is crossing a break of its own: stop before it.
            if last.is_some_and(|q| q.distance(p) > tol) {
                break;
            }
            last = Some(p);
            let off = Vec2::new((dx * k) as f64, (dy * k) as f64);
            let band = corr.band(i);
            let half = if band == 0 {
                0.0
            } else {
                f64::from(1u32 << u32::from(band.min(16))) / 2.0
            };
            ray.push(Sample {
                at: off,
                p,
                w: 1.0 / (off.dot(off) * (1.0 + f64::from(band))),
                tol: tol + half,
            });
        }
    }
    rays
}

/// The directions round a gap pixel split into two surfaces, with the fit of each.
#[derive(Clone, Copy)]
struct Split {
    /// How plain the split is (the fits' ranks) and how well they fit: lower is better.
    score: (u8, f64),
    side: [usize; 8],
    side_len: usize,
    a: Fit,
    rest: [usize; 8],
    rest_len: usize,
    b: Fit,
}

fn gather_into<'a>(
    dirs: &[usize],
    rays: &[RaySamples; 8],
    buf: &'a mut [Sample; 8 * DEPTH],
) -> &'a [Sample] {
    let mut len = 0usize;
    for &d in dirs {
        for &s in rays[d].as_slice() {
            buf[len] = s;
            len += 1;
        }
    }
    &buf[..len]
}

/// The value of one gap pixel from the readings round it, or `None` to leave it empty.
fn fill_one(rays: &[RaySamples; 8]) -> Option<Vec2> {
    let opposite = (0..4).any(|i| !rays[i].is_empty() && !rays[i + 4].is_empty());
    if !opposite {
        return None;
    }
    let zero = Sample {
        at: Vec2::ZERO,
        p: Vec2::ZERO,
        w: 0.0,
        tol: 0.0,
    };
    let mut all_buf = [zero; 8 * DEPTH];
    let mut all_len = 0usize;
    for ray in rays {
        for &s in ray.as_slice() {
            all_buf[all_len] = s;
            all_len += 1;
        }
    }
    let whole = fit(&all_buf[..all_len])?;
    if whole.ok {
        return Some(whole.value);
    }
    // Two surfaces: split the directions into the two runs round the circle that each lie on
    // one, the plainest such split first.
    let mut present = [0usize; 8];
    let mut n = 0usize;
    for (i, r) in rays.iter().enumerate() {
        if !r.is_empty() {
            present[n] = i;
            n += 1;
        }
    }
    let mut scratch_a = [zero; 8 * DEPTH];
    let mut scratch_b = [zero; 8 * DEPTH];
    let mut best: Option<Split> = None;
    for start in 0..n {
        for len in 1..n {
            let mut side = [0usize; 8];
            let mut rest = [0usize; 8];
            for k in 0..len {
                side[k] = present[(start + k) % n];
            }
            for k in len..n {
                rest[k - len] = present[(start + k) % n];
            }
            let side_len = len;
            let rest_len = n - len;
            let (Some(a), Some(b)) = (
                fit(gather_into(&side[..side_len], rays, &mut scratch_a)),
                fit(gather_into(&rest[..rest_len], rays, &mut scratch_b)),
            ) else {
                continue;
            };
            if !(a.ok && b.ok) {
                continue;
            }
            let score = (a.rank + b.rank, a.miss + b.miss);
            if best.as_ref().is_none_or(|s| {
                score.0 < s.score.0 || (score.0 == s.score.0 && score.1 < s.score.1)
            }) {
                best = Some(Split {
                    score,
                    side,
                    side_len,
                    a,
                    rest,
                    rest_len,
                    b,
                });
            }
        }
    }
    let Split {
        side,
        side_len,
        a,
        rest,
        rest_len,
        b,
        ..
    } = best?;
    // The side of the nearest reading.
    let nearest = |dirs: &[usize]| {
        dirs.iter()
            .filter_map(|&d| rays[d].first())
            .map(|s| s.at.length())
            .fold(f64::INFINITY, f64::min)
    };
    let (dirs, f) = if nearest(&side[..side_len]) <= nearest(&rest[..rest_len]) {
        (&side[..side_len], a)
    } else {
        (&rest[..rest_len], b)
    };
    // One direction alone is too little to say which surface the pixel is on.
    (dirs.len() >= 2).then_some(f.value)
}

/// Fills the gaps inside what the camera read. The map itself is left as it was.
pub fn fill(corr: &Correspondence) -> Filled {
    let (w, h) = (corr.cam_w as usize, corr.cam_h as usize);
    let mut out = Filled {
        cam_w: corr.cam_w,
        cam_h: corr.cam_h,
        proj: vec![[f32::NAN; 2]; w * h],
        count: 0,
    };
    if w == 0 || h == 0 || corr.proj.len() != w * h {
        return out;
    }
    let read: Vec<bool> = corr
        .proj
        .iter()
        .map(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    if !read.iter().any(|&r| r) {
        return out;
    }
    let near = steps_to(&read, w, h);
    let scale = (f64::from(corr.proj_w) / f64::from(corr.cam_w))
        .max(f64::from(corr.proj_h) / f64::from(corr.cam_h))
        .max(1.0);
    let tol = BREAK * scale;
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            let i = y as usize * w + x as usize;
            // Read already, or too far from any reading to have one on two sides.
            if read[i] || near[i] > REACH {
                continue;
            }
            if let Some(v) = fill_one(&look(corr, x, y, tol)).filter(|v| v.is_finite()) {
                out.proj[i] = [v.x as f32, v.y as f32];
                out.count += 1;
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "gaps_tests.rs"]
mod tests;
