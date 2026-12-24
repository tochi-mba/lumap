//! Edge pixels cut into chains that never branch: what light runs along.
//!
//! Each is walked pixel to pixel from one end to the other, straight on past a junction, so
//! light never jumps a gap or hops between the arms of a junction by itself; the other arms are
//! chains of their own, and so are the two halves of a line another line has already crossed.
//! Short chains (print, noise) are left out.

#![allow(clippy::wrong_self_convention)]
use crate::features::simplify;
use crate::Gray;
use lumap_core::geom::Vec2;

/// A bend this sharp, in radians, is a corner.
const SHARP: f64 = 0.6;

/// One run of edge without a branch.
#[derive(Debug, Clone)]
pub(super) struct Chain {
    /// Its points, in pixels.
    pub(super) points: Vec<Vec2>,
    /// The distance along the chain to each point.
    along: Vec<f64>,
    /// Whether its end meets its start.
    pub(super) closed: bool,
    /// The distance along the chain to each sharp corner.
    pub(super) corners: Vec<f64>,
}

impl Chain {
    /// The chain through the pixels of `path` (indices into an image `w` wide), straightened
    /// to within a pixel of them.
    pub(super) fn through(path: &[usize], w: usize) -> Self {
        let centre = |i: usize| Vec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
        let pixels: Vec<Vec2> = path.iter().map(|&i| centre(i)).collect();
        let closed = match (pixels.first(), pixels.last()) {
            (Some(a), Some(b)) => pixels.len() > 8 && a.distance(*b) < 1.5,
            _ => false,
        };
        let mut points = simplify(&pixels, 0.7, false);
        if closed {
            if let Some(&first) = points.first() {
                points.push(first);
            }
        }
        let mut along = Vec::with_capacity(points.len());
        let mut sum = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                sum += points[i - 1].distance(*p);
            }
            along.push(sum);
        }
        let mut out = Self {
            points,
            along,
            closed,
            corners: Vec::new(),
        };
        out.corners = out.sharp();
        out
    }

    /// Its length in pixels.
    pub(super) fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The distance along it to each place it turns sharply, told from the way it runs a few
    /// pixels either side, so the stairs of a slanted line are no corners.
    fn sharp(&self) -> Vec<f64> {
        const LOOK: f64 = 6.0;
        let mut out: Vec<f64> = Vec::new();
        for &s in &self.along {
            if s < LOOK || s > self.length() - LOOK {
                continue;
            }
            let (a, p, b) = (self.at(s - LOOK), self.at(s), self.at(s + LOOK));
            let (u, v) = (p - a, b - p);
            let bend = u.cross(v).atan2(u.dot(v)).abs();
            if bend > SHARP && out.last().is_none_or(|l| s - l > LOOK * 1.5) {
                out.push(s);
            }
        }
        out
    }

    /// The point `s` pixels along the chain (clamped to its ends).
    pub(super) fn at(&self, s: f64) -> Vec2 {
        let Some(&last) = self.points.last() else {
            return Vec2::ZERO;
        };
        let i = self.along.partition_point(|&a| a <= s);
        if i == 0 {
            return self.points[0];
        }
        if i >= self.points.len() {
            return last;
        }
        let (a0, a1) = (self.along[i - 1], self.along[i]);
        let u = if a1 > a0 { (s - a0) / (a1 - a0) } else { 0.0 };
        self.points[i - 1].lerp(self.points[i], u)
    }

    /// The place on it nearest `p`: how far along, and how far from `p`.
    pub(super) fn nearest(&self, p: Vec2) -> (f64, f64) {
        let mut best = (0.0, f64::MAX);
        for (i, pair) in self.points.windows(2).enumerate() {
            let (a, ab) = (pair[0], pair[1] - pair[0]);
            let u = ((p - a).dot(ab) / ab.dot(ab).max(1e-9)).clamp(0.0, 1.0);
            let d = p.distance(a + ab * u);
            if d < best.1 {
                best = (self.along[i] + (self.along[i + 1] - self.along[i]) * u, d);
            }
        }
        best
    }

    /// How far `s` is from the nearest corner or end of it, in pixels.
    pub(super) fn from_corner(&self, s: f64) -> f64 {
        let ends = [0.0, self.length()];
        let ends = if self.closed { &[][..] } else { &ends[..] };
        let far = |c: &f64| (c - s).abs();
        self.corners.iter().chain(ends).map(far).fold(1e9, f64::min)
    }

    /// Calls `f(pixel, distance, along)` for every pixel of a frame `w` by `h` within `reach` of
    /// it, once for each of its straight pieces.
    pub(super) fn cover(&self, (w, h): (u32, u32), reach: f64, mut f: impl FnMut(usize, f64, f64)) {
        for (i, pair) in self.points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let ab = b - a;
            let clip = |v: f64, n: u32| v.clamp(0.0, f64::from(n)) as u32;
            let (x0, x1) = (
                clip(a.x.min(b.x) - reach, w),
                clip(a.x.max(b.x) + reach + 1.0, w),
            );
            let (y0, y1) = (
                clip(a.y.min(b.y) - reach, h),
                clip(a.y.max(b.y) + reach + 1.0, h),
            );
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                    let u = ((p - a).dot(ab) / ab.dot(ab).max(1e-9)).clamp(0.0, 1.0);
                    let d = p.distance(a + ab * u);
                    if d < reach {
                        let s = self.along[i] + (self.along[i + 1] - self.along[i]) * u;
                        f((y * w + x) as usize, d, s);
                    }
                }
            }
        }
    }
}

/// The fewest pixels a chain may have in an image of this size.
pub(super) fn shortest(w: u32, h: u32) -> usize {
    ((w.min(h) / 20) as usize).max(12)
}

/// How many of pixel `i`'s eight neighbours are edge pixels.
fn neighbours(edges: &Gray, i: usize) -> usize {
    let (w, h) = (i64::from(edges.width), i64::from(edges.height));
    let (x, y) = (i as i64 % w, i as i64 / w);
    let mut n = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (xx, yy) = (x + dx, y + dy);
            if (dx != 0 || dy != 0)
                && xx >= 0
                && yy >= 0
                && xx < w
                && yy < h
                && edges.data[(yy * w + xx) as usize] > 0
            {
                n += 1;
            }
        }
    }
    n
}

/// Walks on from the end of `path` over edge pixels nobody has walked, one neighbour at a
/// time: straight on before turning, side by side before corner to corner.
fn extend(edges: &Gray, seen: &mut [bool], path: &mut Vec<usize>) {
    let (w, h) = (i64::from(edges.width), i64::from(edges.height));
    while let Some(&at) = path.last() {
        let (x, y) = (at as i64 % w, at as i64 / w);
        let (hx, hy) = match path.len().checked_sub(2).and_then(|k| path.get(k)) {
            Some(&prev) => (x - prev as i64 % w, y - prev as i64 / w),
            None => (0, 0),
        };
        let mut best: Option<(i64, usize)> = None;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (xx, yy) = (x + dx, y + dy);
                if (dx == 0 && dy == 0) || xx < 0 || yy < 0 || xx >= w || yy >= h {
                    continue;
                }
                let j = (yy * w + xx) as usize;
                if edges.data[j] == 0 || seen[j] {
                    continue;
                }
                let score = (dx * hx + dy * hy) * 4 + i64::from(dx == 0 || dy == 0);
                if best.is_none_or(|(s, _)| score > s) {
                    best = Some((score, j));
                }
            }
        }
        let Some((_, next)) = best else {
            break;
        };
        seen[next] = true;
        path.push(next);
    }
}

/// The edge pixels of `edges` as paths that never branch and never jump: every step is to a
/// neighbouring pixel, and no pixel is on two paths. Lines are walked from their ends first;
/// what is left (loops, and the pieces crossings cut off) is walked both ways from wherever it
/// is met.
pub(super) fn paths(edges: &Gray) -> Vec<Vec<usize>> {
    let n = edges.data.len();
    let mut out = Vec::new();
    if !edges.is_consistent() || n == 0 {
        return out;
    }
    let mut seen = vec![false; n];
    for ends_only in [true, false] {
        for start in 0..n {
            if edges.data[start] == 0 || seen[start] {
                continue;
            }
            if ends_only && neighbours(edges, start) != 1 {
                continue;
            }
            seen[start] = true;
            let mut path = vec![start];
            extend(edges, &mut seen, &mut path);
            // And back the other way from where it began, when that was not an end.
            path.reverse();
            extend(edges, &mut seen, &mut path);
            path.reverse();
            out.push(path);
        }
    }
    out
}

/// The chains of `edges` (anything above zero is an edge), leaving out the ones too short to be
/// part of the room.
pub(super) fn chains(edges: &Gray) -> Vec<Chain> {
    let min = shortest(edges.width, edges.height);
    paths(edges)
        .iter()
        .filter(|p| p.len() >= min)
        .map(|p| Chain::through(p, edges.width as usize))
        .filter(|c| c.points.len() >= 2 && c.length() > 0.0)
        .collect()
}
