//! Straightened photo edge extraction over 40 px with sub-pixel endpoint uncertainty.

use crate::lens::LensDistortion;
use crate::Gray;
use lumap_core::geom::Vec2;
use std::f64::consts::SQRT_2;

/// Minimum straightened line length in camera pixels.
pub const MIN_LINE_LENGTH: f64 = 40.0;
/// Sub-pixel endpoint noise numerator (`0.3 / sqrt(points)`).
pub const ENDPOINT_NOISE_PX: f64 = 0.3;

const ALIGNED: f32 = 0.924;
const STRAY: f64 = 1.4;
const FEWEST: usize = 9;
const FAINT: f32 = 4.0;
const PEAK: f32 = 0.28;

/// Straightened edge segment extracted from the full-size camera photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoLine {
    /// First endpoint in undistorted camera pixels.
    pub a: Vec2,
    /// Second endpoint in undistorted camera pixels.
    pub b: Vec2,
    /// Supporting ridge point count.
    pub points: usize,
    /// Perpendicular 1-sigma uncertainty at each endpoint (`0.3 / sqrt(points)` px).
    pub endpoint_error: f64,
}

impl PhotoLine {
    /// Builds a `PhotoLine` with `endpoint_error = 0.3 / sqrt(points)`.
    #[must_use]
    pub fn new(a: Vec2, b: Vec2, points: usize) -> Self {
        let n = points.max(1) as f64;
        Self {
            a,
            b,
            points: points.max(1),
            endpoint_error: ENDPOINT_NOISE_PX / n.sqrt(),
        }
    }

    /// Length in undistorted camera pixels.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }

    /// Segment midpoint in undistorted camera pixels.
    #[must_use]
    pub fn midpoint(&self) -> Vec2 {
        self.a.lerp(self.b, 0.5)
    }

    /// Unit 2D direction vector from `a` to `b`.
    #[must_use]
    pub fn along(&self) -> Vec2 {
        let l = self.length().max(1e-9);
        (self.b - self.a).scale(1.0 / l)
    }

    /// 1-sigma angular uncertainty in radians (`sqrt(2) * endpoint_error / length`).
    #[must_use]
    pub fn angle_error_rad(&self) -> f64 {
        SQRT_2 * self.endpoint_error / self.length().max(1.0)
    }

    /// Unit normal to the 3D interpretation plane spanned by `K^-1 a` and `K^-1 b`.
    #[must_use]
    pub fn plane_normal(&self, k: &super::directions::CameraIntrinsics) -> Option<[f64; 3]> {
        let c = crate::depth::cross3(k.ray(self.a), k.ray(self.b));
        let l = crate::depth::len3(c);
        (l.is_finite() && l > 1e-12).then(|| crate::depth::scale3(c, 1.0 / l))
    }
}

#[derive(Clone, Copy)]
struct Ridge {
    at: Vec2,
    way: Vec2,
    height: f32,
}

#[derive(Clone, Copy, Default)]
struct LineFit {
    n: f64,
    sum: Vec2,
    xx: f64,
    xy: f64,
    yy: f64,
}

impl LineFit {
    fn push(&mut self, p: Vec2, weight: f64) {
        self.n += weight;
        self.sum = self.sum + p.scale(weight);
        self.xx += weight * p.x * p.x;
        self.xy += weight * p.x * p.y;
        self.yy += weight * p.y * p.y;
    }

    fn middle(&self) -> Vec2 {
        self.sum.scale(1.0 / self.n.max(1e-9))
    }

    fn along(&self) -> Vec2 {
        let m = self.middle();
        let (xx, xy, yy) = (
            self.xx / self.n - m.x * m.x,
            self.xy / self.n - m.x * m.y,
            self.yy / self.n - m.y * m.y,
        );
        let turn = 0.5 * (2.0 * xy).atan2(xx - yy);
        Vec2::new(turn.cos(), turn.sin())
    }
}

fn smooth_gray(g: &Gray) -> Vec<f32> {
    let (w, h) = (g.width as usize, g.height as usize);
    let taps = [
        1.0f32 / 16.0,
        4.0 / 16.0,
        6.0 / 16.0,
        4.0 / 16.0,
        1.0 / 16.0,
    ];
    let mut across = vec![0.0f32; w * h];
    for (row, out) in g.data.chunks_exact(w).zip(across.chunks_exact_mut(w)) {
        for (x, o) in out.iter_mut().enumerate() {
            *o = taps
                .iter()
                .enumerate()
                .map(|(k, t)| t * f32::from(row[(x + k).saturating_sub(2).min(w - 1)]))
                .sum();
        }
    }
    let mut down = vec![0.0f32; w * h];
    for (y, out) in down.chunks_exact_mut(w).enumerate() {
        for (k, t) in taps.iter().enumerate() {
            let yy = (y + k).saturating_sub(2).min(h - 1);
            for (o, v) in out.iter_mut().zip(&across[yy * w..yy * w + w]) {
                *o += t * v;
            }
        }
    }
    down
}

fn extract_ridges(g: &Gray, lens: Option<&LensDistortion>) -> Vec<Option<Ridge>> {
    let (w, h) = (g.width as usize, g.height as usize);
    let s = smooth_gray(g);
    let mut grad = vec![[0.0f32; 2]; w * h];
    let mut size = vec![0.0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let v = [(s[i + 1] - s[i - 1]) * 0.5, (s[i + w] - s[i - w]) * 0.5];
            grad[i] = v;
            size[i] = v[0].hypot(v[1]);
        }
    }
    let active_lens = lens.filter(|l| !l.is_identity());
    let least = FAINT * PEAK;
    let mut out = vec![None; w * h];
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let i = y * w + x;
            let m = size[i];
            if m < least {
                continue;
            }
            let way = [grad[i][0] / m, grad[i][1] / m];
            let beside = |k: f32| {
                let (fx, fy) = (x as f32 + way[0] * k, y as f32 + way[1] * k);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - x0, fy - y0);
                let j = y0 as usize * w + x0 as usize;
                (size[j] * (1.0 - tx) + size[j + 1] * tx) * (1.0 - ty)
                    + (size[j + w] * (1.0 - tx) + size[j + w + 1] * tx) * ty
            };
            let (before, after) = (beside(-1.0), beside(1.0));
            if m < before || m <= after {
                continue;
            }
            let bend = before - 2.0 * m + after;
            let shift = if bend < -1e-6 {
                (0.5 * (before - after) / bend).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let raw_at = Vec2::new(
                x as f64 + 0.5 + f64::from(way[0] * shift),
                y as f64 + 0.5 + f64::from(way[1] * shift),
            );
            let raw_way = Vec2::new(f64::from(way[0]), f64::from(way[1]));
            let (at, way_u) = if let Some(l) = active_lens {
                let u = l.undistort(raw_at);
                // Undistort tangent step to transform the gradient normal under radial bend.
                let tang = Vec2::new(-raw_way.y, raw_way.x);
                let ut =
                    l.undistort(raw_at + tang.scale(0.5)) - l.undistort(raw_at - tang.scale(0.5));
                let tl = ut.length();
                let u_way = if tl > 1e-6 && ut.is_finite() {
                    let n = Vec2::new(ut.y / tl, -ut.x / tl);
                    if n.dot(raw_way) >= 0.0 {
                        n
                    } else {
                        n.scale(-1.0)
                    }
                } else {
                    raw_way
                };
                (u, u_way)
            } else {
                (raw_at, raw_way)
            };
            if at.is_finite() && way_u.is_finite() {
                out[i] = Some(Ridge {
                    at,
                    way: way_u,
                    height: m,
                });
            }
        }
    }
    out
}

fn gather_ridge(
    ridge: &[Option<Ridge>],
    used: &mut [bool],
    (w, h): (usize, usize),
    seed: usize,
    members: &mut Vec<usize>,
) {
    members.clear();
    let Some(first) = ridge[seed] else { return };
    let mut way = first.way;
    let mut fit = LineFit::default();
    members.push(seed);
    used[seed] = true;
    fit.push(first.at, 1.0);
    let mut next = 0;
    while next < members.len() {
        let i = members[next];
        next += 1;
        let (x, y) = (i % w, i / w);
        for yy in y.saturating_sub(2)..=(y + 2).min(h - 1) {
            for xx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                let j = yy * w + xx;
                if used[j] {
                    continue;
                }
                let Some(r) = ridge[j] else { continue };
                if r.way.dot(way) < f64::from(ALIGNED) {
                    continue;
                }
                let from = r.at - fit.middle();
                let off = if members.len() < 12 {
                    from.dot(way).abs()
                } else {
                    fit.along().cross(from).abs()
                };
                if off > STRAY {
                    continue;
                }
                used[j] = true;
                members.push(j);
                fit.push(r.at, 1.0);
                let n = members.len() as f64;
                let mean = way + (r.way - way).scale(1.0 / n);
                let l = mean.length().max(1e-6);
                way = mean.scale(1.0 / l);
            }
        }
    }
}

fn fit_ridge_line(ridge: &[Option<Ridge>], members: &[usize]) -> Option<PhotoLine> {
    let mut fit = LineFit::default();
    let mut pts = Vec::with_capacity(members.len());
    for &idx in members {
        if let Some(r) = ridge[idx] {
            fit.push(r.at, f64::from(r.height));
            pts.push(r.at);
        }
    }
    if pts.len() < FEWEST {
        return None;
    }
    let (middle, along) = (fit.middle(), fit.along());
    let (lo, hi) = pts
        .iter()
        .map(|p| (*p - middle).dot(along))
        .fold((f64::MAX, f64::MIN), |(l, h), t| (l.min(t), h.max(t)));
    if hi - lo <= (FEWEST as f64 - 2.0) {
        return None;
    }
    Some(PhotoLine::new(
        middle + along.scale(lo),
        middle + along.scale(hi),
        pts.len(),
    ))
}

fn join_photo_lines(a: &PhotoLine, b: &PhotoLine, gap: f64) -> Option<PhotoLine> {
    let (long, short) = if a.length() >= b.length() {
        (a, b)
    } else {
        (b, a)
    };
    let (d, l) = (long.along(), long.length());
    let leans = d.cross(short.along()).abs();
    if leans > (2.0 / short.length().max(1.0)).clamp(0.03, 0.16) {
        return None;
    }
    let off = |p: Vec2| d.cross(p - long.a).abs();
    let (s, t) = ((short.a - long.a).dot(d), (short.b - long.a).dot(d));
    let (lo, hi) = (s.min(t), s.max(t));
    let between = (lo - l).max(-hi).max(0.0);
    let beside = (hi.min(l) - lo.max(0.0)).max(0.0);
    if beside > 0.5 * short.length() && off(short.a).max(off(short.b)) > 1.0 {
        return None;
    }
    if between > gap || between > 0.5 * (hi.max(l) - lo.min(0.0)) {
        return None;
    }
    let slack = 1.2 + between * 0.012;
    if off(short.a) > slack || off(short.b) > slack {
        return None;
    }
    let mut fit = LineFit::default();
    for seg in [long, short] {
        for k in 0..=8 {
            fit.push(seg.a.lerp(seg.b, f64::from(k) / 8.0), seg.length());
        }
    }
    let (middle, along) = (fit.middle(), fit.along());
    let (lo, hi) = [long.a, long.b, short.a, short.b]
        .iter()
        .map(|p| (*p - middle).dot(along))
        .fold((f64::MAX, f64::MIN), |(l, h), t| (l.min(t), h.max(t)));
    Some(PhotoLine::new(
        middle + along.scale(lo),
        middle + along.scale(hi),
        long.points + short.points,
    ))
}

fn merge_photo_lines(mut pieces: Vec<PhotoLine>, gap: f64) -> Vec<PhotoLine> {
    pieces.sort_by(|a, b| b.length().total_cmp(&a.length()));
    let mut out = Vec::new();
    let mut taken = vec![false; pieces.len()];
    for i in 0..pieces.len() {
        if taken[i] {
            continue;
        }
        taken[i] = true;
        let mut line = pieces[i];
        loop {
            let mut grown = false;
            for j in i + 1..pieces.len() {
                if !taken[j] {
                    if let Some(joined) = join_photo_lines(&line, &pieces[j], gap) {
                        line = joined;
                        taken[j] = true;
                        grown = true;
                    }
                }
            }
            if !grown {
                break;
            }
        }
        out.push(line);
    }
    out.sort_by(|a, b| b.length().total_cmp(&a.length()));
    out
}

/// Extracts straight lines longer than [`MIN_LINE_LENGTH`] (40 px) from the full-size `photo`,
/// straightened through `lens` when provided, with endpoint uncertainty `0.3 / sqrt(points)`.
#[must_use]
pub fn extract_straight_lines(photo: &Gray, lens: Option<&LensDistortion>) -> Vec<PhotoLine> {
    let (w, h) = (photo.width as usize, photo.height as usize);
    if w < 16 || h < 16 || !photo.is_consistent() {
        return Vec::new();
    }
    let ridge = extract_ridges(photo, lens);
    let mut order: Vec<usize> = (0..w * h).filter(|i| ridge[*i].is_some()).collect();
    let height = |i: usize| ridge[i].map_or(0.0, |r| r.height);
    order.sort_by(|a, b| height(*b).total_cmp(&height(*a)).then(a.cmp(b)));
    let mut used = vec![false; w * h];
    let mut pieces = Vec::new();
    let mut members = Vec::new();
    for seed in order {
        if used[seed] {
            continue;
        }
        gather_ridge(&ridge, &mut used, (w, h), seed, &mut members);
        if let Some(line) = fit_ridge_line(&ridge, &members) {
            pieces.push(line);
        }
    }
    let gap = (f64::from(photo.width) * 0.03).clamp(12.0, 48.0);
    merge_photo_lines(pieces, gap)
        .into_iter()
        .filter(|l| l.length() > MIN_LINE_LENGTH)
        .collect()
}
