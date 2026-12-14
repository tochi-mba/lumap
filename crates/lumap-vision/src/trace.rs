//! Trace the room: comets of light that run along the room's real edges.
//!
//! The scan's edge map is cut into chains that never branch. Each is walked pixel to pixel
//! from one end to the other, straight on past a junction, so the light never jumps a gap or
//! hops between the arms of a junction; the other arms are chains of their own, and so are the
//! two halves of a line another line has already crossed. Short chains (print, noise) are left
//! out. A chain is drawn as a faint anti-aliased line with
//! glowing comets running along it at a steady [`PACE`]: where a comet is depends only on the
//! time it is asked for, so a caller that wants it faster hands in time that runs faster.

use crate::features::simplify;
use crate::paint::light;
use crate::physics::rng::hash01;
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// Pixels a comet travels per second.
pub const PACE: f64 = 70.0;
/// Length of a comet's tail, in pixels.
const TAIL: f64 = 34.0;
/// A chain carries one comet for every this many pixels of its length.
const SPACING: f64 = 260.0;
/// How bright a chain is where no comet is, beside a comet's head.
const REST: f32 = 0.16;
/// How far from a chain's centre line a comet's glow reaches, in pixels.
const REACH: f64 = 5.0;

/// One run of edge without a branch.
#[derive(Debug, Clone)]
struct Chain {
    /// Its corners, in pixels.
    points: Vec<Vec2>,
    /// The distance along the chain to each corner.
    along: Vec<f64>,
    /// Whether its end meets its start.
    closed: bool,
}

impl Chain {
    /// The chain through the pixels of `path` (indices into an image `w` wide), straightened
    /// to within a pixel of them.
    fn through(path: &[usize], w: usize) -> Self {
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
        Self {
            points,
            along,
            closed,
        }
    }

    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// How far a comet travels before it is back where it began: round a loop, or along an
    /// open chain and on until its tail has run off the end.
    fn period(&self) -> f64 {
        if self.closed {
            self.length().max(1.0)
        } else {
            self.length() + TAIL
        }
    }

    /// How far along the chain each of its comets' heads is at time `t`.
    fn heads(&self, index: usize, t: f64) -> impl Iterator<Item = f64> {
        let period = self.period();
        let count = (self.length() / SPACING).ceil().max(1.0) as usize;
        let start = hash01(index as u64, 0x7ace) * period;
        (0..count)
            .map(move |k| (t * PACE + start + period * k as f64 / count as f64).rem_euclid(period))
    }

    /// The point `s` pixels along the chain (clamped to its ends).
    fn at(&self, s: f64) -> Vec2 {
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

    /// Runs `shade(distance, along)` over the part of the chain between `lo` and `hi` pixels
    /// along it, out to `reach` from its centre line.
    fn span(
        &self,
        out: &mut Rgba,
        (lo, hi): (f64, f64),
        reach: f64,
        mut shade: impl FnMut(f64, f64) -> light::Light,
    ) {
        let (lo, hi) = (lo.max(0.0), hi.min(self.length()));
        if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
            return;
        }
        let first = self.along.partition_point(|&a| a <= lo).saturating_sub(1);
        for i in first..self.points.len().saturating_sub(1) {
            let (a0, a1) = (self.along[i], self.along[i + 1]);
            if a0 >= hi {
                break;
            }
            if a1 <= a0 {
                continue;
            }
            let (s0, s1) = (lo.max(a0), hi.min(a1));
            let (pa, pb) = (self.points[i], self.points[i + 1]);
            let q0 = pa.lerp(pb, (s0 - a0) / (a1 - a0));
            let q1 = pa.lerp(pb, (s1 - a0) / (a1 - a0));
            light::segment(out, q0, q1, reach, true, |d, u| {
                shade(d, s0 + (s1 - s0) * u)
            });
        }
    }

    /// Draws one comet whose head is `head` pixels along the chain.
    fn comet(&self, out: &mut Rgba, head: f64, rgb: [f32; 3], alpha: f32) {
        if !head.is_finite() {
            return;
        }
        let length = self.length();
        let tail = |out: &mut Rgba, head: f64| {
            self.span(out, (head - TAIL, head), REACH, |d, s| {
                let k = (1.0 - (head - s) / TAIL).clamp(0.0, 1.0);
                let k = (k * k) as f32;
                let core = light::disc(d, 0.9);
                let halo = light::glow(d, 2.2) * 0.6;
                light::tint(rgb, core.max(halo) * alpha * k, core * k * 0.8)
            });
        };
        tail(out, head);
        if self.closed && head < TAIL {
            // The tail of a comet that has just come round is still on the end of the loop.
            tail(out, head + length);
        }
        if head <= length {
            light::radial(out, self.at(head), REACH, |d, _| {
                let core = light::disc(d, 1.3);
                let halo = light::glow(d, 2.4) * 0.8;
                light::tint(rgb, core.max(halo) * alpha, core)
            });
        }
    }
}

/// The room's edges as chains, and the light that runs along them.
#[derive(Debug, Clone)]
pub struct Trace {
    w: u32,
    h: u32,
    chains: Vec<Chain>,
    /// Every pixel a chain's resting line covers, and how much of it (1 to 255).
    rest: Vec<(u32, u8)>,
}

/// The fewest pixels a chain may have in an image of this size.
fn shortest(w: u32, h: u32) -> usize {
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
fn paths(edges: &Gray) -> Vec<Vec<usize>> {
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

impl Trace {
    /// Cuts the edge pixels of `edges` (anything above zero) into chains, leaving out the ones
    /// too short to be part of the room.
    pub fn new(edges: &Gray) -> Self {
        let min = shortest(edges.width, edges.height);
        let chains: Vec<Chain> = paths(edges)
            .iter()
            .filter(|p| p.len() >= min)
            .map(|p| Chain::through(p, edges.width as usize))
            .filter(|c| c.points.len() >= 2 && c.length() > 0.0)
            .collect();
        // The resting lines never change: draw them once and keep what they cover.
        let mut scratch = Rgba::default();
        light::begin(&mut scratch, edges.width, edges.height);
        for chain in &chains {
            chain.span(&mut scratch, (0.0, chain.length()), 1.2, |d, _| {
                [0.0, 0.0, 0.0, light::smoothstep(1.2, 0.2, d) as f32]
            });
        }
        let rest = scratch
            .data
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, px)| px[3] > 0)
            .map(|(i, px)| (i as u32, px[3]))
            .collect();
        Self {
            w: edges.width,
            h: edges.height,
            chains,
            rest,
        }
    }

    /// Draws the chains into `out` (resized to the edge map and cleared, its buffer reused) at
    /// time `t` in seconds: each as a faint line tinted by `color` (straight RGBA in `0..=1`)
    /// with comets running along it at [`PACE`] pixels a second. Time that runs twice as fast
    /// moves them twice as fast.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4], t: f64) {
        light::begin(out, self.w, self.h);
        let (rgb, alpha) = light::split(color);
        let w = self.w.max(1);
        for &(i, cover) in &self.rest {
            let a = alpha * REST * f32::from(cover) / 255.0;
            light::blend(
                out,
                i64::from(i % w),
                i64::from(i / w),
                light::tint(rgb, a, 0.0),
            );
        }
        for (index, chain) in self.chains.iter().enumerate() {
            for head in chain.heads(index, t) {
                chain.comet(out, head, rgb, alpha);
            }
        }
        light::finish(out);
    }

    /// Number of chains.
    pub fn chains(&self) -> usize {
        self.chains.len()
    }

    /// The length of chain `chain` in pixels.
    pub fn length(&self, chain: usize) -> Option<f64> {
        self.chains.get(chain).map(Chain::length)
    }

    /// Where the head of chain `chain`'s first comet is at time `t`, in pixels; `None` for a
    /// chain there is not, and while the comet's tail is still running off an open chain's end.
    pub fn head(&self, chain: usize, t: f64) -> Option<Vec2> {
        let c = self.chains.get(chain)?;
        let head = c.heads(chain, t).next().filter(|h| h.is_finite())?;
        (head <= c.length()).then(|| c.at(head))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn hline(g: &mut Gray, y: u32, x0: u32, x1: u32) {
        for x in x0..x1 {
            g.set(x, y, 255);
        }
    }

    fn vline(g: &mut Gray, x: u32, y0: u32, y1: u32) {
        for y in y0..y1 {
            g.set(x, y, 255);
        }
    }

    /// A circle of edge pixels, one pixel wide.
    fn ring(g: &mut Gray, cx: f64, cy: f64, r: f64) {
        for k in 0..2000 {
            let a = f64::from(k) / 2000.0 * std::f64::consts::TAU;
            g.set(
                (cx + r * a.cos()).round() as u32,
                (cy + r * a.sin()).round() as u32,
                255,
            );
        }
    }

    /// How far along chain 0 its comet's head is at `t`.
    fn along(trace: &Trace, t: f64) -> f64 {
        trace.chains[0].heads(0, t).next().unwrap()
    }

    #[test]
    fn a_comet_keeps_a_steady_pace_that_time_alone_sets() {
        let mut edges = Gray::new(240, 60);
        hline(&mut edges, 20, 10, 210);
        let trace = Trace::new(&edges);
        assert_eq!(trace.chains(), 1);
        let length = trace.length(0).unwrap();
        assert!((length - 199.0).abs() < 1e-9, "{length}");
        let period = length + TAIL;
        // Every tenth of a second it is seven pixels further on, wherever it is.
        for k in 0..60 {
            let t = f64::from(k) * 0.1;
            let moved = (along(&trace, t + 0.1) - along(&trace, t)).rem_euclid(period);
            assert!((moved - PACE * 0.1).abs() < 1e-6, "t={t}: {moved}");
        }
        // Twice the time is twice the way, not four times.
        let from = along(&trace, 0.0);
        let one = (along(&trace, 1.0) - from).rem_euclid(period);
        let two = (along(&trace, 2.0) - from).rem_euclid(period);
        assert!((one - PACE).abs() < 1e-6 && (two - 2.0 * PACE).abs() < 1e-6);
        // The head is on the line, as far from its start as it has run.
        let t = (period - from + 50.0) / PACE;
        let head = trace.head(0, t).unwrap();
        assert!(
            (head.x - 60.5).abs() < 1e-6 && (head.y - 20.5).abs() < 1e-6,
            "{head:?}"
        );
        // While its tail runs off the end there is no head, and no chain 1 at all.
        assert!(trace
            .head(0, (period - from + length + 5.0) / PACE)
            .is_none());
        assert!(trace.head(1, 0.0).is_none() && trace.length(1).is_none());
        assert!(trace.head(0, f64::NAN).is_none());
    }

    #[test]
    fn chains_step_from_pixel_to_pixel_and_never_share_one() {
        // Lines that cross and meet, a loop, and stairs: everything a room's edges do.
        let mut edges = Gray::new(160, 120);
        hline(&mut edges, 30, 10, 110);
        vline(&mut edges, 60, 31, 80);
        vline(&mut edges, 90, 10, 100);
        ring(&mut edges, 120.0, 80.0, 22.0);
        for k in 0..30u32 {
            edges.set(10 + k, 90 + k / 2, 255);
        }
        let found = paths(&edges);
        let mut used = vec![0u32; edges.data.len()];
        for path in &found {
            for pair in path.windows(2) {
                let (a, b) = (pair[0] as i64, pair[1] as i64);
                let (dx, dy) = ((a % 160 - b % 160).abs(), (a / 160 - b / 160).abs());
                assert!(dx <= 1 && dy <= 1, "a jump from {a} to {b}");
            }
            for &i in path {
                used[i] += 1;
            }
        }
        for (i, &v) in edges.data.iter().enumerate() {
            assert_eq!(used[i], u32::from(v > 0), "pixel {i}");
        }
        // The post is one chain from end to end: straight on over the crossing.
        let post = found.iter().find(|p| p.contains(&(10 * 160 + 90))).unwrap();
        assert_eq!(post.len(), 90);
        assert!(post.iter().all(|&i| i % 160 == 90));
        // The bar runs straight past the line that meets it from below, from its end to the
        // post that crossed it first, and never turns down either.
        let bar = found.iter().find(|p| p.contains(&(30 * 160 + 10))).unwrap();
        assert_eq!((bar[0], bar.len()), (30 * 160 + 10, 80));
        assert!(bar.iter().all(|&i| i / 160 == 30));
        // The post, the bar's two halves, the line from below, the stairs and the ring.
        let trace = Trace::new(&edges);
        assert_eq!(trace.chains(), 6);
    }

    #[test]
    fn a_loop_is_one_chain_the_comet_goes_round_and_round() {
        let mut edges = Gray::new(100, 100);
        ring(&mut edges, 50.0, 50.0, 30.0);
        let trace = Trace::new(&edges);
        assert_eq!(trace.chains(), 1);
        assert!(trace.chains[0].closed);
        let length = trace.length(0).unwrap();
        // About the circumference.
        assert!((length - 188.5).abs() < 12.0, "{length}");
        let lap = length / PACE;
        let (a, b) = (
            trace.head(0, 0.3).unwrap(),
            trace.head(0, 0.3 + lap).unwrap(),
        );
        assert!(a.distance(b) < 1e-6);
        // Always on the ring.
        for k in 0..40 {
            let p = trace.head(0, f64::from(k) * 0.07).unwrap();
            let r = p.distance(Vec2::new(50.5, 50.5));
            assert!((r - 30.0).abs() < 1.6, "{p:?} is {r} from the centre");
        }
    }

    #[test]
    fn the_line_rests_faint_and_soft_and_the_comet_glows() {
        let mut edges = Gray::new(240, 60);
        hline(&mut edges, 20, 10, 210);
        let trace = Trace::new(&edges);
        let from = along(&trace, 0.0);
        // The head 150 px along: at x = 160.5.
        let t = (199.0 + TAIL - from + 150.0) / PACE;
        let mut out = Rgba::default();
        trace.render(&mut out, [0.2, 0.6, 1.0, 1.0], t);
        assert_eq!((out.width, out.height), (240, 60));
        // The head is white-hot and wider than the line.
        assert_eq!(out.get(160, 20)[3], 255);
        assert!(out.get(160, 20)[0] > 200, "{:?}", out.get(160, 20));
        assert!(out.get(160, 23)[3] > 30, "no glow: {:?}", out.get(160, 23));
        // The tail fades behind it...
        let (near, far) = (out.get(154, 20)[3], out.get(145, 20)[3]);
        assert!(near > far && far > out.get(60, 20)[3], "{near} {far}");
        // ...down to the resting line: faint, in the tint, and soft at its sides.
        let rest = out.get(60, 20);
        assert!((25..=60).contains(&rest[3]), "{rest:?}");
        assert!(rest[2] > rest[0], "{rest:?}");
        let side = out.get(60, 21)[3];
        assert!(side > 0 && side < rest[3], "{side}");
        assert_eq!(out.get(60, 26)[3], 0);
        assert_eq!(out.get(160, 40)[3], 0);
        // Nothing is drawn ahead of the head but the resting line.
        assert_eq!(out.get(180, 20)[3], rest[3]);
        // The tint's opacity scales everything; a clear tint draws nothing.
        let mut half = Rgba::default();
        trace.render(&mut half, [0.2, 0.6, 1.0, 0.5], t);
        assert!((120..=135).contains(&half.get(160, 20)[3]));
        trace.render(&mut half, [0.2, 0.6, 1.0, 0.0], t);
        assert!(half.data.iter().all(|&v| v == 0));
    }

    #[test]
    fn scraps_and_empty_maps_give_no_chains() {
        let mut edges = Gray::new(200, 200);
        hline(&mut edges, 50, 20, 28);
        edges.set(100, 100, 255);
        let trace = Trace::new(&edges);
        assert_eq!(trace.chains(), 0);
        let mut out = Rgba::default();
        trace.render(&mut out, [1.0; 4], 1.0);
        assert_eq!(out.data.len(), 200 * 200 * 4);
        assert!(out.data.iter().all(|&v| v == 0));
        let none = Trace::new(&Gray::new(0, 0));
        assert_eq!(none.chains(), 0);
        none.render(&mut out, [1.0; 4], 1.0);
        assert!(out.data.is_empty());
        let broken = Gray {
            width: 4,
            height: 4,
            data: vec![255; 3],
        };
        assert_eq!(Trace::new(&broken).chains(), 0);
    }
}
