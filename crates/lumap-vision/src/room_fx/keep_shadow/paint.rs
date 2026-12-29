//! The glow-in-the-dark paint of [`super::KeepShadow`]: how thick it is on the wall, how much
//! light it still holds, where the room's own shadows kept light off it, and its colours.
//!
//! What it holds is kept on a coarse grid (about 135 rows) and read smoothly in between; how
//! thick the paint is, and every shape in it, is kept at the frame's own size.

use super::super::nature::share;
use crate::paint::light::smoothstep;
use crate::physics::rng::{hash01, Rng};
use crate::room_fields::RoomFields;

/// About how many rows the grid of light has.
const ROWS: u32 = 135;
/// The light the paint holds before anything has charged it, and never falls under: a wall
/// nobody has charged for an hour still glows.
pub(super) const REST: f32 = 0.36;
/// How fast the paint gives its light away. It halves in about 1 / `GIVES` seconds from full
/// and ever more slowly after, as real glow paint does.
const GIVES: f32 = 0.026;
/// How fast the colour of a lamp or a torch leaves it.
const COLOUR_GIVES: f32 = 0.06;
/// The steps a ray takes toward a lamp to see what stands in its way.
const STEPS: usize = 12;
/// Steps of brightness in the table of colours, and the brightness of the last one.
const SHADES: usize = 512;
const BRIGHTEST: f32 = 1.6;

/// A light over the wall: where, how wide, how strong, and its colour.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lit {
    pub at: [f32; 2],
    pub reach: f32,
    pub power: f32,
    pub rgb: [f32; 3],
}

/// The grid of light on the paint, and what stands in light's way.
#[derive(Debug, Clone)]
pub(super) struct Glow {
    /// The frame's pixels along one side of a cell.
    pub cell: usize,
    pub cols: usize,
    pub rows: usize,
    /// What the paint holds.
    pub held: Vec<f32>,
    /// The colour lamps and torches have put in it.
    pub colour: Vec<[f32; 3]>,
    /// Light falling on it now that is no part of the paint's own.
    pub pool: Vec<f32>,
    /// Whether any of `colour` or `pool` is worth drawing.
    pub coloured: bool,
    pub pooled: bool,
    /// How much of the light each cell's edges stop.
    stops: Vec<f32>,
    /// The way of the light from the ring's middle, from [`Self::shade`].
    pub open: Vec<f32>,
    spare: Vec<f32>,
}

impl Glow {
    pub fn new(fields: &RoomFields) -> Self {
        let (w, h) = (fields.width as usize, fields.height as usize);
        let cell = ((fields.height + ROWS / 2) / ROWS).max(1) as usize;
        let (cols, rows) = (w.div_ceil(cell).max(1), h.div_ceil(cell).max(1));
        let n = cols * rows;
        let mut stops = vec![0.0f32; n];
        if fields.edge_dt.data.len() == w * h && fields.steps_proj.data.len() == w * h {
            for (i, dt) in fields.edge_dt.data.iter().enumerate() {
                let step = 0.8 * share(fields.steps_proj.data[i]);
                let edge = (-dt.max(0.0) / 2.2).exp().max(step);
                let c = &mut stops[i / w / cell * cols + i % w / cell];
                *c = c.max(edge);
            }
        }
        let mut out = Self {
            cell,
            cols,
            rows,
            held: vec![REST; n],
            colour: vec![[0.0; 3]; n],
            pool: vec![0.0; n],
            coloured: false,
            pooled: false,
            stops,
            open: vec![1.0; n],
            spare: vec![0.0; n],
        };
        soften(&mut out.stops, &mut out.spare, cols);
        out
    }

    /// The middle of cell `(cx, cy)` in the frame's pixels.
    #[inline]
    pub fn middle(&self, cx: usize, cy: usize) -> [f32; 2] {
        let c = self.cell as f32;
        [(cx as f32 + 0.5) * c, (cy as f32 + 0.5) * c]
    }

    /// The paint gives some of its light away over `dt` seconds.
    pub fn give(&mut self, dt: f32) {
        for held in &mut self.held {
            *held = (*held / (1.0 + GIVES * *held * dt)).max(REST);
        }
        if self.coloured {
            self.coloured = false;
            for c in &mut self.colour {
                let most = c[0].max(c[1]).max(c[2]);
                if most > 0.004 {
                    let keep = 1.0 / (1.0 + COLOUR_GIVES * (most + 0.25) * dt);
                    *c = c.map(|v| v * keep);
                    self.coloured = true;
                } else {
                    *c = [0.0; 3];
                }
            }
        }
        if self.pooled {
            self.pool.fill(0.0);
            self.pooled = false;
        }
    }

    /// Works out how much light from a lamp at `from` gets to each cell past the room's edges
    /// into `into`: the shadows of the shelves run away from the lamp, `long` pixels at most,
    /// taking up to `strength` of it.
    pub fn shade(
        &mut self,
        into: Option<usize>,
        others: &mut [Vec<f32>],
        from: [f32; 2],
        how: [f32; 2],
    ) {
        let [strength, long] = how;
        let c = self.cell as f32;
        let (cols, rows) = (self.cols, self.rows);
        let out = match into {
            Some(i) => match others.get_mut(i) {
                Some(o) => o,
                None => return,
            },
            None => &mut self.open,
        };
        let mut reach = [[0.0f32; 2]; STEPS];
        for (k, r) in reach.iter_mut().enumerate() {
            let along = ((k as f32 + 0.7) / STEPS as f32).powf(1.4);
            *r = [along * long / c, strength * (1.0 - 0.95 * along)];
        }
        let (lx, ly) = (from[0] / c - 0.5, from[1] / c - 0.5);
        for cy in 0..rows {
            for cx in 0..cols {
                let (dx, dy) = (lx - cx as f32, ly - cy as f32);
                let far = (dx * dx + dy * dy).sqrt().max(0.5);
                let (ux, uy) = (dx / far, dy / far);
                let mut left = 1.0f32;
                for [step, takes] in reach {
                    let s = step.min(far * 0.9);
                    let x = (cx as f32 + ux * s + 0.5).max(0.0) as usize;
                    let y = (cy as f32 + uy * s + 0.5).max(0.0) as usize;
                    left *= 1.0 - takes * self.stops[y.min(rows - 1) * cols + x.min(cols - 1)];
                }
                out[cy * cols + cx] = left;
            }
        }
        soften(out, &mut self.spare, cols);
    }

    /// Charges the paint with the plain light `lit` for `dt` seconds, through `open`, and
    /// shows the light itself where it falls.
    pub fn sweep(&mut self, lit: Lit, dt: f32) {
        self.pooled = true;
        let r2 = 1.0 / (lit.reach * lit.reach).max(1.0);
        for cy in 0..self.rows {
            for cx in 0..self.cols {
                let m = self.middle(cx, cy);
                let (dx, dy) = (m[0] - lit.at[0], (m[1] - lit.at[1]) * 1.1);
                let i = cy * self.cols + cx;
                let light = fall((dx * dx + dy * dy) * r2) * lit.power * self.open[i];
                let held = &mut self.held[i];
                *held = held.max((*held + light * dt * 1.4).min(light * 1.12));
                self.pool[i] = self.pool[i].max(light * 0.42);
            }
        }
    }

    /// Charges the paint with a lamp's colour for `dt` seconds, past the edges in `open`.
    pub fn lamp(&mut self, lit: Lit, open: Option<&[f32]>, dt: f32) {
        self.coloured = true;
        let (wide, near) = (
            1.0 / (lit.reach * lit.reach).max(1.0),
            1.0 / (lit.reach * lit.reach * 0.02).max(1.0),
        );
        for cy in 0..self.rows {
            for cx in 0..self.cols {
                let m = self.middle(cx, cy);
                let (dx, dy) = (m[0] - lit.at[0], m[1] - lit.at[1]);
                let d2 = dx * dx + dy * dy;
                let i = cy * self.cols + cx;
                let past = open.map_or(1.0, |o| o[i]);
                let light = (0.72 * fall(d2 * wide) * past + 0.3 * fall(d2 * near)) * lit.power;
                if light < 0.004 {
                    continue;
                }
                for (c, rgb) in self.colour[i].iter_mut().zip(lit.rgb) {
                    let full = light * rgb;
                    *c = c.max((*c + full * dt).min(full));
                }
            }
        }
    }

    /// Blurs a grid of this size by a cell.
    pub fn soften(&mut self, grid: &mut [f32]) {
        soften(grid, &mut self.spare, self.cols);
    }

    /// Writes on the paint with a light that went from `a` to `b`.
    pub fn write(&mut self, a: [f32; 2], b: [f32; 2], wide: f32, rgb: [f32; 3]) {
        if !a.iter().chain(&b).all(|v| v.is_finite()) {
            return;
        }
        self.coloured = true;
        let c = self.cell as f32;
        let reach = wide * 2.5;
        let span = |p: f32, q: f32, n: usize| {
            let from = ((p.min(q) - reach) / c).floor().max(0.0) as usize;
            let to = ((p.max(q) + reach) / c).ceil().max(0.0) as usize;
            from.min(n)..to.min(n)
        };
        let ab = [b[0] - a[0], b[1] - a[1]];
        let long = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6);
        for cy in span(a[1], b[1], self.rows) {
            for cx in span(a[0], b[0], self.cols) {
                let m = self.middle(cx, cy);
                let t = ((m[0] - a[0]) * ab[0] + (m[1] - a[1]) * ab[1]) / long;
                let t = t.clamp(0.0, 1.0);
                let d = (m[0] - a[0] - ab[0] * t).hypot(m[1] - a[1] - ab[1] * t);
                let light = (1.0 - d / reach).max(0.0).powi(2) * 1.25;
                let i = cy * self.cols + cx;
                for (c, rgb) in self.colour[i].iter_mut().zip(rgb) {
                    *c = c.max((light * rgb).min(1.0));
                }
            }
        }
    }
}

/// How light falls with the square of the distance, as a share of its reach squared: 1 in the
/// middle, a quarter at its reach, soft all the way out.
#[inline]
fn fall(d2: f32) -> f32 {
    let q = 1.0 / (1.0 + d2);
    q * q
}

/// Blurs a grid by a cell, through `spare`.
fn soften(grid: &mut [f32], spare: &mut [f32], cols: usize) {
    if cols < 3 || grid.len() != spare.len() || grid.len() < cols * 3 {
        return;
    }
    for (from, to) in grid.chunks_exact(cols).zip(spare.chunks_exact_mut(cols)) {
        to[0] = 0.75 * from[0] + 0.25 * from[1];
        to[cols - 1] = 0.75 * from[cols - 1] + 0.25 * from[cols - 2];
        for (t, f) in to[1..].iter_mut().zip(from.windows(3)) {
            *t = 0.25 * f[0] + 0.5 * f[1] + 0.25 * f[2];
        }
    }
    let rows = grid.len() / cols;
    for y in 0..rows {
        let (up, down) = (y.saturating_sub(1), (y + 1).min(rows - 1));
        for x in 0..cols {
            grid[y * cols + x] = 0.25 * spare[up * cols + x]
                + 0.5 * spare[y * cols + x]
                + 0.25 * spare[down * cols + x];
        }
    }
}

/// Smooth noise: a lattice of random numbers read softly in between.
struct Noise {
    seed: u64,
}

impl Noise {
    fn at(&self, x: f32, y: f32) -> f32 {
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let v = |dx: i64, dy: i64| {
            let (a, b) = (x0 as i64 + dx, y0 as i64 + dy);
            hash01(a as u64 ^ self.seed, b as u64) as f32
        };
        let top = v(0, 0) + (v(1, 0) - v(0, 0)) * tx;
        let bottom = v(0, 1) + (v(1, 1) - v(0, 1)) * tx;
        top + (bottom - top) * ty
    }
}

/// How thick the paint is at each pixel, 0 to 255: long strokes of a broad brush that swing
/// with the wall, thicker where it caught on the room's edges, with grains that shine.
pub(super) fn thickness(fields: &RoomFields, seed: u64) -> Vec<u8> {
    let (w, h) = (fields.width as usize, fields.height as usize);
    let mut out = vec![0u8; w * h];
    let short = (w.min(h) as f32).max(1.0);
    // The study was drawn 360 pixels high.
    let k = 360.0 / short;
    let noise = |n: u64| Noise {
        seed: seed.wrapping_mul(977).wrapping_add(n * 0x1_0001),
    };
    let (bend, slip, broad, patch) = (noise(1), noise(2), noise(3), noise(4));
    let strokes = [noise(5), noise(6), noise(7)];
    let mut rng = Rng::new(seed ^ 0xD0);
    let edges = fields.edge_dt.data.len() == w * h;
    for (i, o) in out.iter_mut().enumerate() {
        let (x, y) = ((i % w) as f32 * k, (i / w) as f32 * k);
        let up = y + 90.0 * (bend.at(x / 150.0, y / 150.0) - 0.5) + 0.1 * x;
        let along = x + 70.0 * (slip.at(x / 110.0, y / 110.0) - 0.5);
        let brush = 0.45 * strokes[0].at(along / 66.0, up / 6.0)
            + 0.35 * strokes[1].at(along / 66.0, up / 11.0)
            + 0.20 * strokes[2].at(along / 64.0, up / 4.0);
        let brush = smoothstep(0.25, 0.75, f64::from(brush)) as f32 - 0.5;
        let wide = 0.6 * broad.at(x / 130.0, y / 130.0) + 0.4 * patch.at(x / 50.0, y / 50.0);
        let grain = rng.unit() as f32;
        let mut v = 0.76 + 0.34 * brush + 0.22 * (wide - 0.5) + 0.05 * (grain - 0.5);
        if edges {
            v += 0.16 * (-fields.edge_dt.data[i].max(0.0) / 1.6).exp();
        }
        if grain > 0.9965 {
            v += 0.2;
        }
        *o = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// The colours the paint glows in, from the show's tint: a deep one when it is nearly spent,
/// the tint itself, and a pale hot one when it is fresh.
#[derive(Debug, Clone)]
pub(super) struct Shades {
    made: [f32; 5],
    /// Straight colour and opacity for each brightness.
    table: Vec<[u8; 4]>,
    /// What bright light on the paint looks like.
    pub hot: [f32; 3],
    /// The flood of light that charges it: pale, never white.
    pub flood: [f32; 3],
}

impl Default for Shades {
    fn default() -> Self {
        Self {
            made: [-1.0; 5],
            table: vec![[0; 4]; SHADES],
            hot: [1.0; 3],
            flood: [0.8; 3],
        }
    }
}

impl Shades {
    /// Makes the table for a tint `rgb` shown `strength` strong, unless it holds it already.
    pub fn mix(&mut self, rgb: [f32; 3], strength: f32) {
        let want = [rgb[0], rgb[1], rgb[2], strength, 0.0];
        if self
            .made
            .iter()
            .zip(want)
            .all(|(a, b)| (a - b).abs() < 1e-4)
        {
            return;
        }
        self.made = want;
        self.hot = rgb.map(|c| (c * 0.35 + 0.65).min(0.92));
        self.flood = rgb.map(|c| (c * 0.20 + 0.72).min(0.92));
        for (i, px) in self.table.iter_mut().enumerate() {
            *px = straight(
                shade(rgb, i as f32 / (SHADES - 1) as f32 * BRIGHTEST),
                strength,
            );
        }
    }

    /// The straight colour for `b` of light.
    #[inline]
    pub fn at(&self, b: f32) -> [u8; 4] {
        let i = (b * ((SHADES - 1) as f32 / BRIGHTEST)) as usize;
        self.table[i.min(SHADES - 1)]
    }

    pub fn capacity(&self) -> usize {
        self.table.capacity()
    }
}

/// The light of paint that glows `b` bright in the tint `rgb`.
fn shade(rgb: [f32; 3], b: f32) -> [f32; 3] {
    let ramp = |a: f64, z: f64| smoothstep(a, z, f64::from(b)) as f32;
    let dim = (b / 0.30).clamp(0.0, 1.0).powf(1.3);
    let (up, hot) = (ramp(0.30, 0.90), ramp(0.88, 1.40));
    let low = [rgb[0] * 0.062, rgb[1] * 0.347, rgb[2] * 0.496 + 0.03];
    let mid = [rgb[0] * 0.55, rgb[1] * 0.92, rgb[2] * 0.85];
    std::array::from_fn(|i| {
        let top = rgb[i] * 0.35 + 0.65;
        low[i] * dim + (mid[i] - low[i]) * up + (top - mid[i]) * hot
    })
}

/// The light `rgb` on black, `strength` of it, as straight colour and opacity.
#[inline]
pub(super) fn straight(rgb: [f32; 3], strength: f32) -> [u8; 4] {
    let most = rgb[0].max(rgb[1]).max(rgb[2]);
    let a = (most.min(1.0) * strength * 255.0 + 0.5) as u8;
    if a == 0 {
        return [0; 4];
    }
    let k = 255.0 / most;
    let c = |v: f32| (v * k + 0.5) as u8;
    [c(rgb[0]), c(rgb[1]), c(rgb[2]), a]
}

/// Lays `light` over the straight pixel `px` as light over light, capped below full white.
#[inline]
pub(super) fn screen(px: &mut [u8], light: [f32; 3]) {
    let a = f32::from(px[3]) / (255.0 * 255.0);
    let mixed: [f32; 3] = std::array::from_fn(|i| {
        let was = f32::from(px[i]) * a;
        (1.0 - (1.0 - was) * (1.0 - light[i].clamp(0.0, 1.0))).min(0.94)
    });
    px.copy_from_slice(&straight(mixed, 1.0));
}

/// Makes the straight pixel `px` at least as bright as `light`, which adds up with nothing,
/// capped below full white.
#[inline]
pub(super) fn brighten(px: &mut [u8], light: [f32; 3]) {
    let a = f32::from(px[3]) / (255.0 * 255.0);
    let most: [f32; 3] = std::array::from_fn(|i| (f32::from(px[i]) * a).max(light[i].min(0.94)));
    px.copy_from_slice(&straight(most, 1.0));
}
