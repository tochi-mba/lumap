//! How the river is drawn: a thin skin of water with a lit edge, a net of light where it stands
//! still, threads of light where it runs, foam and spray where it knocks, and the real edges it
//! touches glowing. Never a filled band: between its threads running water is nearly black.

use super::banks::{Boulder, Piece, THICK};
use super::flowers::{self, soft};
use super::water::Drop;
use super::{wetness, River, CELL, WET};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom, Light};
use crate::room_fx::fx_kit::light_edges_near;
use crate::room_fx::nature::Drive;
use lumap_core::geom::Vec2;

/// How far a drop's water spreads on the film, in cells, and the cells it can touch each way.
const SPREAD: f32 = 3.3;
const TOUCHES: i64 = 3;
/// The gold of the big moment.
const GOLD: [f32; 3] = [1.0, 0.7, 0.22];
/// Drops with a number of their own over this draw a thread.
const THREADS: f32 = 0.45;
/// How many knocks a frame light the room's edges.
const KNOCKS: usize = 5;

/// The colour of flower tone `i`: warm, so it stands out against the water.
pub(super) fn tone(i: usize) -> [f32; 3] {
    [
        [1.0, 0.38, 0.52],
        [1.0, 0.68, 0.2],
        [0.78, 0.42, 1.0],
        [1.0, 0.5, 0.22],
        [1.0, 0.36, 0.8],
    ][i % 5]
}

/// What the film holds of the water over one cell, each a sum over its drops: how much, how
/// fast, its light, its foam, its gold, its drops' own numbers, and the slope of how much.
#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    much: f32,
    sums: [f32; 6],
    slope: [f32; 2],
}

/// The water's skin on the bed's cells, and what drawing it needs from frame to frame.
#[derive(Debug, Clone)]
pub(super) struct Film {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    /// Whether anything is on each row of cells.
    lit: Vec<bool>,
    /// Each column of the frame: the cell to its left and how far past that one's middle.
    across: Vec<(usize, f32)>,
    down: Vec<(usize, f32)>,
    bloom: Bloom,
}

impl Film {
    pub(super) fn new((w, h): (u32, u32), (cols, rows): (usize, usize)) -> Self {
        let unit = h as f32 / super::HIGH;
        let place = |n: u32, cells: usize| {
            (0..n)
                .map(|i| {
                    let g = ((i as f32 + 0.5) / unit / CELL - 0.5).max(0.0);
                    let k = (g as usize).min(cells.saturating_sub(2));
                    (k, (g - k as f32).clamp(0.0, 1.0))
                })
                .collect()
        };
        Self {
            cols,
            rows,
            cells: vec![Cell::default(); cols * rows],
            lit: vec![false; rows],
            across: place(w, cols),
            down: place(h, rows),
            bloom: Bloom::default(),
        }
    }

    pub(super) fn capacity(&self) -> usize {
        self.cells.capacity() + self.bloom.capacity()
    }

    /// Lays every drop on the film.
    fn lay(&mut self, drops: &[Drop]) {
        self.cells.fill(Cell::default());
        self.lit.fill(false);
        let (cols, rows) = (self.cols as i64, self.rows as i64);
        for d in drops {
            let f = [d.p[0] / CELL - 0.5, d.p[1] / CELL - 0.5];
            let (cx, cy) = (f[0].round() as i64, f[1].round() as i64);
            let has = [d.v[0], d.v[1], d.glow, d.foam, d.gold, d.own];
            for y in (cy - TOUCHES).max(0)..=(cy + TOUCHES).min(rows - 1) {
                self.lit[y as usize] = true;
                let dy = (y as f32 - f[1]) / SPREAD;
                for x in (cx - TOUCHES).max(0)..=(cx + TOUCHES).min(cols - 1) {
                    let dx = (x as f32 - f[0]) / SPREAD;
                    let near = (1.0 - dx * dx - dy * dy).max(0.0);
                    if near <= 0.0 {
                        continue;
                    }
                    let k = near * near * d.there;
                    let cell = &mut self.cells[(y * cols + x) as usize];
                    cell.much += k;
                    for (sum, v) in cell.sums.iter_mut().zip(has) {
                        *sum += v * k;
                    }
                }
            }
        }
        for y in 1..self.rows - 1 {
            if !(self.lit[y - 1] || self.lit[y] || self.lit[y + 1]) {
                continue;
            }
            for i in y * self.cols + 1..(y + 1) * self.cols - 1 {
                let much = |j: usize| self.cells[j].much;
                let slope = [
                    0.5 * (much(i + 1) - much(i - 1)),
                    0.5 * (much(i + self.cols) - much(i - self.cols)),
                ];
                self.cells[i].slope = slope;
            }
        }
    }

    /// The film under pixel `(x, y)` of the frame; `None` where there is hardly any.
    fn at(&self, x: usize, y: usize) -> Option<Cell> {
        let ((cx, fx), (cy, fy)) = (self.across[x], self.down[y]);
        let i = cy * self.cols + cx;
        let four = [
            (&self.cells[i], (1.0 - fx) * (1.0 - fy)),
            (&self.cells[i + 1], fx * (1.0 - fy)),
            (&self.cells[i + self.cols], (1.0 - fx) * fy),
            (&self.cells[i + self.cols + 1], fx * fy),
        ];
        let much: f32 = four.iter().map(|(c, k)| c.much * k).sum();
        if much < 0.36 {
            return None;
        }
        let mut out = Cell {
            much,
            ..Cell::default()
        };
        for (c, k) in four {
            for (sum, v) in out.sums.iter_mut().zip(c.sums) {
                *sum += v * k / much;
            }
            out.slope[0] += c.slope[0] * k;
            out.slope[1] += c.slope[1] * k;
        }
        Some(out)
    }
}

fn v2(p: [f32; 2], unit: f32) -> Vec2 {
    Vec2::new(f64::from(p[0] * unit), f64::from(p[1] * unit))
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// Adds `more` to what light a pixel already gets here.
fn plus(sum: &mut Light, more: Light) {
    for (s, m) in sum.iter_mut().zip(more) {
        *s += m;
    }
}

/// The light of the water's skin over one pixel at `p` (units).
fn skin(c: &Cell, p: [f32; 2], t: f32, rgb: [f32; 3], alpha: f32) -> Light {
    let [vx, vy, glow, foam, gold, own] = c.sums;
    let much = c.much;
    let body = soft(0.4, 0.85, much);
    let edge = soft(0.38, 0.6, much) * (1.0 - soft(0.7, 1.25, much));
    let calm = 1.0 - soft(35.0, 150.0, vx.hypot(vy));
    let lit = ((-0.55 * c.slope[0] - 0.83 * c.slope[1]) * 2.0 / (1.0 + 0.4 * much)).clamp(0.0, 1.0);
    let live = soft(
        0.36,
        0.62,
        own + 0.1 * (p[1] * 0.13 - t * 6.0 + p[0] * 0.05).sin(),
    );
    let base = mix(rgb, GOLD, gold.clamp(0.0, 1.0));
    let deep = base.map(|v| v * 0.6);
    let mut sum = light::tint(deep, alpha * body * (0.05 + 0.13 * calm + 0.16 * glow), 0.0);
    if calm > 0.02 {
        let net = net(p, t);
        plus(
            &mut sum,
            light::tint(base, alpha * body * calm * net * 0.5, 0.35),
        );
    }
    let rim = 0.1 + 0.3 * live + 0.45 * lit * (0.4 + 0.6 * calm) + 0.3 * glow;
    let white = 0.15 + 0.45 * lit + 0.3 * glow;
    plus(&mut sum, light::tint(base, alpha * edge * rim, white));
    let froth = foam.clamp(0.0, 1.0).powf(1.3) * body * 0.38;
    plus(&mut sum, light::tint(base, alpha * froth, 0.7));
    sum
}

/// The net of light on the floor of still water at `p` (units): thin bright lines that wander.
fn net(p: [f32; 2], t: f32) -> f32 {
    let [x, y] = p;
    let q = (x * 0.21 + 1.7 * (y * 0.17 + t * 1.3).sin() + t * 1.9).sin()
        + (y * 0.29 - x * 0.11 + 1.4 * (x * 0.13 - t * 1.1).sin() - t * 2.3).sin()
        + ((x + y) * 0.17 + 1.9 * (x * 0.09 - y * 0.12 + t * 0.9).sin()).sin();
    let k = q / 0.42;
    (-k * k).exp()
}

/// Draws the whole river into `out`.
pub(super) fn draw(river: &mut River, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
    light::begin(out, river.width, river.height);
    let (rgb, alpha) = light::split(color);
    let alpha = alpha * (0.45 + 0.55 * drive.strength());
    if alpha <= 0.0 {
        light::finish(out);
        return;
    }
    let t = (river.clock % 1.0e5) as f32;
    river.film.lay(&river.water.drops);
    ground(river, out, rgb, alpha);
    surface(river, out, t, rgb, alpha);
    let unit = river.unit;
    for d in &river.water.drops {
        thread(out, d, unit, rgb, alpha);
    }
    knocks(river, drive, rgb, alpha);
    for p in &river.banks.pieces {
        piece(out, p, unit, alpha);
    }
    for b in &river.banks.boulders {
        boulder(out, b, unit, alpha, t);
    }
    for lamp in drive.lamps.iter().filter(|l| l.held > 0.3) {
        // Where the hand is, before it has drawn anything.
        let at = Vec2::new(f64::from(lamp.pos[0]), f64::from(lamp.pos[1]));
        let wide = 5.0 * f64::from(unit);
        light::radial_add(out, at, wide * 2.4, |d, _| {
            let k = light::glow(d, wide);
            light::tint(lamp.rgb, alpha * 0.6 * k, 0.6 * k)
        });
    }
    for s in &river.garden.seeds {
        flowers::draw(out, s, unit, alpha, t, river.moment);
    }
    motes(river, out, rgb, alpha);
    river.glow.draw(out);
    river.film.bloom.finish(out, 1.0);
    crate::room_fx::wonder_kit::cap_out_rgb(out);
}

/// The wall where water has been: hardly lit, and the things it runs along glow at their edge.
fn ground(river: &River, out: &mut Rgba, rgb: [f32; 3], alpha: f32) {
    let unit = river.unit;
    let cols = river.damp.0;
    for (i, wet) in river.wet.iter().enumerate().filter(|(_, w)| **w > 0.02) {
        let (cx, cy) = (i % cols, i / cols);
        let (x0, y0) = (
            (cx as f32 * WET * unit) as usize,
            (cy as f32 * WET * unit) as usize,
        );
        let ends = |n: usize, k: usize| ((k + 1) as f32 * WET * unit).ceil().min(n as f32) as usize;
        let (x1, y1) = (ends(out.width as usize, cx), ends(out.height as usize, cy));
        for y in y0..y1 {
            for x in x0..x1 {
                let p = [(x as f32 + 0.5) / unit, (y as f32 + 0.5) / unit];
                // Each pixel belongs to one cell.
                if (p[0] / WET) as usize != cx || (p[1] / WET) as usize != cy {
                    continue;
                }
                let (far, _) = river.bed.at(p);
                let k = far / 1.3;
                let rim = (-k * k).exp() * (wet * 2.2).min(1.0) * 0.6;
                let film = if far > 0.0 {
                    0.03 * smooth_wet(river, p)
                } else {
                    0.0
                };
                let light = light::tint(rgb, alpha * rim.max(film), 0.35 * rim);
                light::blend(out, x as i64, y as i64, light);
            }
        }
    }
}

/// How wet `p` (units) is, blended between cells so no square shows.
fn smooth_wet(river: &River, p: [f32; 2]) -> f32 {
    let g = [p[0] / WET - 0.5, p[1] / WET - 0.5];
    let f = [g[0] - g[0].floor(), g[1] - g[1].floor()];
    let at = |dx: f32, dy: f32| {
        let q = [
            (g[0].floor() + dx + 0.5) * WET,
            (g[1].floor() + dy + 0.5) * WET,
        ];
        wetness(&river.wet, river.damp, q)
    };
    let top = at(0.0, 0.0) * (1.0 - f[0]) + at(1.0, 0.0) * f[0];
    let low = at(0.0, 1.0) * (1.0 - f[0]) + at(1.0, 1.0) * f[0];
    top * (1.0 - f[1]) + low * f[1]
}

/// The water's skin.
fn surface(river: &River, out: &mut Rgba, t: f32, rgb: [f32; 3], alpha: f32) {
    let (film, unit) = (&river.film, river.unit);
    for y in 0..out.height as usize {
        let row = film.down[y].0;
        if !(film.lit[row] || film.lit[row + 1]) {
            continue;
        }
        for x in 0..out.width as usize {
            if let Some(cell) = film.at(x, y) {
                let p = [(x as f32 + 0.5) / unit, (y as f32 + 0.5) / unit];
                let light = skin(&cell, p, t, rgb, alpha);
                light::add(out, x as i64, y as i64, light);
            }
        }
    }
}

/// The thread of light a drop draws where it has just been, or the bubble it is while it foams.
fn thread(out: &mut Rgba, d: &Drop, unit: f32, rgb: [f32; 3], alpha: f32) {
    if d.own < THREADS {
        if d.foam > 0.3 {
            let r = f64::from((0.6 + 2.0 * d.own) * unit);
            light::radial_add(out, v2(d.p, unit), r + 1.0, |far, _| {
                light::tint(rgb, alpha * d.foam * 0.7 * light::disc(far, r), 0.85)
            });
        }
        return;
    }
    let own = (d.own - THREADS) / (1.0 - THREADS);
    let goes = (d.v[0].hypot(d.v[1]) / 110.0).min(1.0);
    let much = alpha * (0.1 + 0.62 * own.powf(2.2) + 0.45 * d.glow) * d.there * goes;
    if much < 0.03 {
        return;
    }
    let base = mix(rgb, GOLD, d.gold);
    let wide = ((0.5 + 0.45 * own) * unit).max(0.42);
    let ends = d.trail.len() as f32;
    let mut from = d.p;
    for (k, to) in d.trail.iter().enumerate() {
        let (a, b) = (1.0 - k as f32 / ends, 1.0 - (k + 1) as f32 / ends);
        line_add(out, [from, *to], unit, wide, |near, u| {
            let left = a + (b - a) * u;
            light::tint(base, much * near * left, 0.15 + 0.7 * own * left)
        });
        from = *to;
    }
}

/// Adds the light of a thin line between two places (units), `wide` pixels to its bell's third:
/// `shade` is given that bell and how far along the line a pixel lies.
fn line_add(
    out: &mut Rgba,
    [a, b]: [[f32; 2]; 2],
    unit: f32,
    wide: f32,
    shade: impl Fn(f32, f32) -> Light,
) {
    let (a, b) = (a.map(|v| v * unit), b.map(|v| v * unit));
    let along = [b[0] - a[0], b[1] - a[1]];
    let long2 = along[0] * along[0] + along[1] * along[1];
    if !long2.is_finite() || long2 < 1e-6 {
        return;
    }
    let reach = wide * 1.9 + 0.3;
    let span = |p: f32, q: f32, n: u32| {
        let lo = (p.min(q) - reach).floor().max(0.0) as i64;
        let hi = (p.max(q) + reach).ceil().min(n as f32) as i64;
        lo..hi
    };
    for y in span(a[1], b[1], out.height) {
        for x in span(a[0], b[0], out.width) {
            let d = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
            let u = (d[0] * along[0] + d[1] * along[1]) / long2;
            // The next line takes over where this one ends, so no joint is lit twice.
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let far = (d[0] * along[1] - d[1] * along[0]).powi(2) / long2;
            if far < reach * reach {
                let near = (-far / (wide * wide)).exp();
                light::add(out, x, y, shade(near, u));
            }
        }
    }
}

/// Lights the room's real edges where the water knocks hardest, to cool down after.
fn knocks(river: &mut River, drive: &Drive<'_>, rgb: [f32; 3], alpha: f32) {
    let unit = river.unit;
    river.glow.fade(1.0 / 30.0, 0.9);
    let mut last = [f32::MIN; 2];
    let mut left = KNOCKS;
    for d in river.water.drops.iter().filter(|d| d.foam > 0.6) {
        let apart = (d.p[0] - last[0]).hypot(d.p[1] - last[1]);
        if left == 0 || apart < 22.0 || river.bed.at(d.p).0 > 6.0 {
            continue;
        }
        (last, left) = (d.p, left - 1);
        let base = mix(rgb, GOLD, d.gold);
        let colour = [base[0], base[1], base[2], alpha * 0.55 * d.foam];
        let at = d.p.map(|v| v * unit);
        light_edges_near(
            &mut river.glow,
            &crate::room_fx::fx_kit::RoomEdges::new(drive.fields),
            at,
            colour,
            34.0 * unit,
            11.0 * unit,
        );
    }
}

/// One piece of a bank: a tube of its owner's light, brighter where the water leans on it and
/// white where two people's banks hold each other.
fn piece(out: &mut Rgba, p: &Piece, unit: f32, alpha: f32) {
    let whole = p.whole();
    let r = f64::from(THICK * unit * (0.4 + 0.6 * whole));
    let rim = f64::from(1.1 * unit.max(0.6));
    let alpha = alpha * whole;
    let white = if p.shared { 0.45 } else { 0.0 };
    let lean = 0.35 * p.pressed;
    light::segment(
        out,
        v2(p.from, unit),
        v2(p.to, unit),
        r + 2.0 * rim,
        true,
        |d, _| {
            let edge = light::glow(d - r + rim * 0.8, rim);
            let inside = light::disc(d, r);
            let lit = (0.26 + lean) * inside + (0.62 + lean) * edge;
            light::tint(p.rgb, alpha * lit, white + 0.3 * edge + lean)
        },
    );
}

/// The stone a standing lamp is in the water.
fn boulder(out: &mut Rgba, b: &Boulder, unit: f32, alpha: f32, t: f32) {
    let r = f64::from(b.wide * unit);
    let rim = f64::from(1.3 * unit.max(0.6));
    light::radial(out, v2(b.at, unit), r + 3.0 * rim, |d, off| {
        let edge = light::glow(d - r + rim, rim);
        let turn = off.y.atan2(off.x) as f32;
        let shine = 0.7 + 0.3 * (turn * 3.0 + t * 0.9).sin();
        let inside = light::disc(d, r) * (0.06 + 0.16 * (d / r) as f32);
        light::tint(b.rgb, alpha * (0.7 * edge * shine + inside), 0.25 * edge)
    });
}

/// Spray, and the petals of the big moment.
fn motes(river: &River, out: &mut Rgba, rgb: [f32; 3], alpha: f32) {
    let unit = river.unit;
    for m in &river.motes {
        let left = 1.0 - m.age / m.life;
        let (colour, wide, light, white) = match m.petal {
            Some(i) => (tone(i), 2.0, (left * 2.0).min(1.0) * 0.85, 0.35),
            None => (rgb, 0.9, left, 0.7),
        };
        let wide = f64::from((wide * unit).max(0.55));
        light::radial_add(out, v2(m.p, unit), wide * 2.2, |d, _| {
            light::tint(colour, alpha * light * light::glow(d, wide), white)
        });
    }
}
