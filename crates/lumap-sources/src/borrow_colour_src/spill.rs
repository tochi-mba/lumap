//! How a spilled colour runs over a wall: when its front reaches each spot.
//!
//! The front goes out from the ring as light does from a stone in water, everywhere at once and
//! round, by the fast marching method (Sethian): the time at a spot is worked out from its two
//! earliest neighbours, which keeps a circle a circle where counting steps from cell to cell
//! makes an octagon of it. The wall is uneven to it. On a real edge of the room it hardly moves,
//! so it goes round a door frame before it is over it, and beside the edge it runs ahead.

use super::EdgeDistanceMap;
use lumap_core::borrow_colour::RING_RADIUS;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// The time field is worked out on cells this many picture pixels across: the front is a smooth
/// line, and a finer field looks the same.
const CELL: usize = 3;
/// How much slower the front is on an edge, and how wide that is, in short sides of the wall.
const ON_EDGE: f32 = 7.0;
const EDGE_WIDE: f32 = 0.010;
/// How much faster it is beside one, how far from it, and how wide that lane is.
const BESIDE: f32 = 0.42;
const LANE_AT: f32 = 0.045;
const LANE_WIDE: f32 = 0.022;

struct Reached {
    at: f32,
    cell: usize,
}

impl PartialEq for Reached {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Reached {}

impl Ord for Reached {
    /// The earliest is the greatest: a [`BinaryHeap`] gives its greatest first.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .at
            .total_cmp(&self.at)
            .then_with(|| other.cell.cmp(&self.cell))
    }
}

impl PartialOrd for Reached {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `x` eased from 0 to 1 with a flat start and end.
pub(super) fn ease(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// An even, fixed noise in `0..=1`: the same spot always gives the same value.
pub(super) fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let at = |a: i32, b: i32| {
        let mut h = (a as u32)
            .wrapping_mul(0x1656_67B1)
            .wrapping_add((b as u32).wrapping_mul(0x27D4_EB2D))
            .wrapping_add(seed.wrapping_mul(0x9E37_79B1));
        h = (h ^ (h >> 13)).wrapping_mul(0x4BF1_9F61);
        (h ^ (h >> 16)) as f32 / u32::MAX as f32
    };
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (ease(x - a), ease(y - b));
    let (a, b) = (a as i32, b as i32);
    let row = |b: i32| at(a, b) * (1.0 - u) + at(a + 1, b) * u;
    row(b) * (1.0 - v) + row(b + 1) * v
}

/// The value of a grid at `(x, y)`, in its cells with their middles on the halves, between the
/// four nearest.
fn between(data: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (
        (x - 0.5).clamp(0.0, (w - 1) as f32),
        (y - 0.5).clamp(0.0, (h - 1) as f32),
    );
    let (a, b) = (x as usize, y as usize);
    let (c, d) = ((a + 1).min(w - 1), (b + 1).min(h - 1));
    let (u, v) = (x - a as f32, y - b as f32);
    let row = |b: usize| data[b * w + a] * (1.0 - u) + data[b * w + c] * u;
    row(b) * (1.0 - v) + row(d) * v
}

/// How far each picture pixel is from the nearest real edge, in short sides of the wall; a long
/// way everywhere on a wall whose edges are not known.
pub(super) fn from_edges(w: usize, h: usize, map: Option<&EdgeDistanceMap>) -> Vec<f32> {
    let Some(map) = map.filter(|m| m.whole()) else {
        return vec![9.0; w * h];
    };
    let (mw, mh) = (map.width as usize, map.height as usize);
    let short = mw.min(mh) as f32;
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32 * mw as f32;
            let v = (y as f32 + 0.5) / h as f32 * mh as f32;
            let d = between(&map.edge_dt, mw, mh, u, v) / short;
            out.push(if d.is_finite() { d.max(0.0) } else { 9.0 });
        }
    }
    out
}

/// When the front reaches each pixel of a `w` by `h` picture from the ring at `ring` (short sides
/// from the middle of the wall), 0 at the ring and 1 when the wall is all but covered. `edge` is
/// [`from_edges`].
pub(super) fn arrival(w: usize, h: usize, ring: [f32; 2], edge: &[f32]) -> Vec<f32> {
    let (cw, ch) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let short = w.min(h) as f32;
    let step = CELL as f32 / short;
    let mut slow = Vec::with_capacity(cw * ch);
    let mut time = vec![f32::INFINITY; cw * ch];
    let mut next = BinaryHeap::new();
    for cy in 0..ch {
        for cx in 0..cw {
            let (px, py) = (
                (cx * CELL + CELL / 2).min(w - 1),
                (cy * CELL + CELL / 2).min(h - 1),
            );
            let x = (px as f32 + 0.5 - 0.5 * w as f32) / short;
            let y = (py as f32 + 0.5 - 0.5 * h as f32) / short;
            let rough = 0.65 * noise(x * 3.1 + 9.0, y * 3.1 + 4.0, 1)
                + 0.35 * noise(x * 7.0 + 1.0, y * 7.0 + 2.0, 2);
            let d = edge[py * w + px];
            let on = ON_EDGE * (-(d / EDGE_WIDE).powi(2)).exp();
            let beside = BESIDE * (-((d - LANE_AT) / LANE_WIDE).powi(2)).exp();
            slow.push((1.0 + 0.5 * (rough - 0.5)) * (1.0 + on - beside));
            if (x - ring[0]).hypot(y - ring[1]) < 0.87 * RING_RADIUS {
                time[cy * cw + cx] = 0.0;
                next.push(Reached {
                    at: 0.0,
                    cell: cy * cw + cx,
                });
            }
        }
    }
    march(&mut time, &slow, cw, step, next);
    let mut sorted = time.clone();
    sorted.sort_by(f32::total_cmp);
    // The last hundredth is the inside of a thing the front creeps over: the rest sets the pace.
    let full = sorted[(sorted.len() * 985 / 1000).min(sorted.len() - 1)];
    let full = if full.is_finite() && full > 0.0 {
        full
    } else {
        1.0
    };
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (
                (x as f32 + 0.5) / CELL as f32,
                (y as f32 + 0.5) / CELL as f32,
            );
            out.push((between(&time, cw, ch, u, v) / full).min(1.1));
        }
    }
    out
}

/// Fast marching from the cells in `next` over `slow`, the time each cell of `step` takes.
fn march(time: &mut [f32], slow: &[f32], cw: usize, step: f32, mut next: BinaryHeap<Reached>) {
    let ch = time.len() / cw;
    let mut done = vec![false; time.len()];
    while let Some(Reached { cell, .. }) = next.pop() {
        if std::mem::replace(&mut done[cell], true) {
            continue;
        }
        let (x, y) = (cell % cw, cell / cw);
        let around = [
            (x > 0).then(|| cell - 1),
            (x + 1 < cw).then(|| cell + 1),
            (y > 0).then(|| cell - cw),
            (y + 1 < ch).then(|| cell + cw),
        ];
        for n in around.into_iter().flatten() {
            if done[n] {
                continue;
            }
            let at = reached(time, slow[n] * step, cw, ch, n);
            if at < time[n] {
                time[n] = at;
                next.push(Reached { at, cell: n });
            }
        }
    }
}

/// The time at cell `n`, which takes `cost` to cross, from its earliest neighbour on each axis.
fn reached(time: &[f32], cost: f32, cw: usize, ch: usize, n: usize) -> f32 {
    let (x, y) = (n % cw, n / cw);
    let get = |ok: bool, i: usize| if ok { time[i] } else { f32::INFINITY };
    let across = get(x > 0, n.saturating_sub(1)).min(get(x + 1 < cw, n + 1));
    let down = get(y > 0, n.saturating_sub(cw)).min(get(y + 1 < ch, n + cw));
    let apart = across - down;
    // Two that have not been reached are infinitely far apart, or no number at all.
    if apart.is_finite() && apart.abs() < cost {
        0.5 * (across + down + (2.0 * cost * cost - apart * apart).sqrt())
    } else {
        across.min(down) + cost
    }
}
