//! What the river runs round: the room's things as one map of how far each place is from the
//! nearest of them and which way out of it is.
//!
//! A thing is a level edge the scan named (a shelf a few units thick under it), an upright one,
//! whatever stands off the wall, and what the show keeps dark: water goes round clutter as it
//! goes round a door, so it never runs into the dark and vanishes there.

use super::{CELL, HIGH};
use crate::image::Gray;
use crate::room_fields::{distance, Distance, RoomFields};

/// How thick a shelf is under its edge, and an upright to each side of its line, in units.
const SHELF: f32 = 5.0;
const POST: f32 = 2.5;
/// How far off the wall something stands to be a thing, least first: with a wall that leans the
/// lowest of these would make a thing of half of it, and the next is tried.
const STANDS: [f32; 4] = [0.12, 0.25, 0.4, 0.6];
/// The most of the wall that relief may take from the water.
const MOST: f32 = 0.45;
/// How much room under it, in units, a place needs for a spring to come out there.
const FALL: f32 = 24.0;

/// The room's things, as the water meets them.
#[derive(Debug, Clone)]
pub(super) struct Bed {
    pub(super) cols: usize,
    pub(super) rows: usize,
    /// How far each cell is from the nearest thing, in units: negative inside one.
    away: Vec<f32>,
    /// The way out of the nearest thing.
    out: Vec<[f32; 2]>,
    /// For each column of cells, how far down its water starts: 0, or under a thing that
    /// stands at the top of the picture.
    pub(super) top: Vec<f32>,
}

/// Marks the cells round the line from `a` to `b` (units): `up` to `down` across it for a level
/// one, that far left and right of it for an upright one.
fn mark(mask: &mut Gray, a: [f32; 2], b: [f32; 2], level: bool) {
    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
    let steps = (long / CELL * 2.0).ceil().clamp(1.0, 4000.0) as usize;
    let (lo, hi) = if level { (0.0, SHELF) } else { (-POST, POST) };
    let across = ((hi - lo) / CELL * 2.0).ceil() as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        for k in 0..=across {
            let off = lo + (hi - lo) * k as f32 / across as f32;
            let q = if level {
                [p[0], p[1] + off]
            } else {
                [p[0] + off, p[1]]
            };
            let (x, y) = ((q[0] / CELL).floor(), (q[1] / CELL).floor());
            if x >= 0.0 && y >= 0.0 && x < mask.width as f32 && y < mask.height as f32 {
                mask.set(x as u32, y as u32, 255);
            }
        }
    }
}

/// Which cells are in a thing. `unit` is how many pixels a unit is.
fn things(fields: &RoomFields, size: (usize, usize), unit: f32, clutter: bool) -> Gray {
    let (cols, rows) = (size.0 as u32, size.1 as u32);
    let at = |x: u32, y: u32| {
        [
            (x as f32 + 0.5) * CELL * unit,
            (y as f32 + 0.5) * CELL * unit,
        ]
    };
    let cells = (size.0 * size.1).max(1) as f32;
    let relief = |least: f32| {
        Gray::from_fn(cols, rows, |x, y| {
            let p = at(x, y);
            if fields.relief.sample(p[0], p[1]) >= least {
                255
            } else {
                0
            }
        })
    };
    let has_relief = !fields.relief.data.is_empty();
    let mut mask = STANDS
        .iter()
        .filter(|_| has_relief)
        .map(|least| relief(*least))
        .find(|m| m.data.iter().filter(|v| **v > 0).count() as f32 <= cells * MOST)
        .unwrap_or_else(|| Gray::new(cols, rows));
    for rail in fields.anchors.rails() {
        let [a, b] = [rail.a, rail.b].map(|p| [p[0] / unit, p[1] / unit]);
        mark(&mut mask, a, b, rail.is_level());
    }
    if clutter && !fields.clutter_keep.data.is_empty() {
        for y in 0..rows {
            for x in 0..cols {
                let p = at(x, y);
                if fields.clutter_keep.sample(p[0], p[1]) < 0.5 {
                    mask.set(x, y, 255);
                }
            }
        }
    }
    mask
}

impl Bed {
    /// The bed of `fields`, on `cols` by `rows` cells; `unit` is how many pixels a unit is, and
    /// `clutter` whether what is to be kept dark is a thing too.
    pub(super) fn new(fields: &RoomFields, size: (usize, usize), unit: f32, clutter: bool) -> Self {
        let mask = things(fields, size, unit, clutter);
        let inverse = Gray::from_fn(mask.width, mask.height, |x, y| {
            if mask.get(x, y) > 0 {
                0
            } else {
                255
            }
        });
        let (outside, inside) = (distance(&mask), distance(&inverse));
        let way = |d: &Distance, i: usize| d.grad.data[i];
        let n = mask.data.len();
        let mut away = Vec::with_capacity(n);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            if mask.data[i] > 0 {
                away.push((0.5 - inside.dt.data[i]) * CELL);
                let g = way(&inside, i);
                out.push([-g[0], -g[1]]);
            } else {
                away.push((outside.dt.data[i] - 0.5) * CELL);
                out.push(way(&outside, i));
            }
        }
        let mut bed = Self {
            cols: size.0,
            rows: size.1,
            away,
            out,
            top: Vec::new(),
        };
        bed.top = (0..size.0).map(|c| bed.starts(c)).collect();
        bed
    }

    /// How far down the water of column `c` may start: the first place with nothing in it and
    /// room to fall, 0 for an open top. Infinite for a column with no such place.
    fn starts(&self, c: usize) -> f32 {
        let need = (FALL / CELL) as usize;
        let free = |r: usize| self.away[r * self.cols + c] > 3.0;
        let mut open = 0;
        for r in 0..self.rows / 2 {
            open = if free(r) { open + 1 } else { 0 };
            if open >= need {
                return (r + 1 - need) as f32 * CELL;
            }
        }
        f32::INFINITY
    }

    /// How far `p` (units) is from the nearest thing, negative inside one, and the way out of
    /// it (unit length, or zero where there is no telling).
    pub(super) fn at(&self, p: [f32; 2]) -> (f32, [f32; 2]) {
        let place = |v: f32, n: usize| {
            let g = (v / CELL - 0.5).clamp(0.0, n.saturating_sub(1) as f32);
            let i = (g as usize).min(n.saturating_sub(2));
            (i, g - i as f32)
        };
        let ((x, fx), (y, fy)) = (place(p[0], self.cols), place(p[1], self.rows));
        let i = y * self.cols + x;
        let corners = [
            (i, (1.0 - fx) * (1.0 - fy)),
            (i + 1, fx * (1.0 - fy)),
            (i + self.cols, (1.0 - fx) * fy),
            (i + self.cols + 1, fx * fy),
        ];
        let (mut far, mut way) = (0.0, [0.0f32; 2]);
        for (k, share) in corners {
            far += self.away[k] * share;
            way[0] += self.out[k][0] * share;
            way[1] += self.out[k][1] * share;
        }
        let long = way[0].hypot(way[1]);
        if long > 1e-3 {
            (far, [way[0] / long, way[1] / long])
        } else {
            (far, [0.0; 2])
        }
    }

    /// Whether `p` (units) is on the wall and clear of every thing by `gap`.
    pub(super) fn clear(&self, p: [f32; 2], gap: f32) -> bool {
        p[0] >= 0.0
            && p[1] >= 0.0
            && p[0] <= self.cols as f32 * CELL
            && p[1] <= HIGH
            && self.at(p).0 > gap
    }
}
