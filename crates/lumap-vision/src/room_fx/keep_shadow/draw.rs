//! One picture of [`super::KeepShadow`]: the paint, the shapes in it, the light that fills the
//! wall, the figures and the ring.
//!
//! The picture is made straight (colour and opacity apart), so a figure darkens a pixel by its
//! opacity alone. Most of a wall is one look into a table a pixel.

use super::crowd::Show;
use super::figures::MOST_SHAPES;
use super::paint::{screen, straight, Glow};
use super::{step, KeepShadow, Phase, CLOSES, RISES, STANDS};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fx::nature::{share, Drive};

/// The marks round the ring that go out one after another while it closes.
const MARKS: f32 = 72.0;

/// Where a column of the picture reads the grid.
#[derive(Debug, Clone, Copy)]
struct Column {
    first: usize,
    between: f32,
    cell: usize,
}

/// What a row of the picture is read from: made once, filled anew for each row.
#[derive(Debug, Clone, Default)]
pub(super) struct Rows {
    columns: Vec<Column>,
    /// The light the paint shows in each cell this frame.
    shown: Vec<f32>,
    /// The flood of light in each cell: how much of it, and how bright.
    flood: Vec<[f32; 2]>,
    line: Vec<f32>,
    colour: Vec<[f32; 3]>,
    pool: Vec<f32>,
    flooded: Vec<[f32; 2]>,
}

/// The two cells `i` lies between, and how far from the first to the second.
fn between(i: usize, cell: usize, n: usize) -> (usize, usize, f32) {
    let along = ((i as f32 + 0.5) / cell as f32 - 0.5).max(0.0);
    let first = (along as usize).min(n - 1);
    (
        first,
        (first + 1).min(n - 1),
        (along - first as f32).min(1.0),
    )
}

/// `a` to `b` by `k`.
#[inline]
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

impl Rows {
    pub fn new(w: u32, glow: &Glow) -> Self {
        let (cols, cells) = (glow.cols, glow.held.len());
        let columns = (0..w as usize).map(|x| {
            let (first, _, k) = between(x, glow.cell, cols);
            Column {
                first,
                between: k,
                cell: x / glow.cell,
            }
        });
        Self {
            columns: columns.collect(),
            shown: vec![0.0; cells],
            flood: vec![[0.0; 2]; cells],
            // One more than the cells, so that the last has a next.
            line: vec![0.0; cols + 1],
            colour: vec![[0.0; 3]; cols + 1],
            pool: vec![0.0; cols + 1],
            flooded: vec![[0.0; 2]; cols + 1],
        }
    }

    /// Reads row `y` of the grids into the lines. True when there is more on it than the
    /// paint's own light.
    fn read(&mut self, glow: &Glow, y: usize, lit: bool) -> bool {
        let cols = glow.cols;
        let (up, down, k) = between(y, glow.cell, glow.rows);
        let (up, down) = (up * cols, down * cols);
        let mut more = lit;
        for x in 0..cols {
            let (a, b) = (up + x, down + x);
            self.line[x] = mix(self.shown[a], self.shown[b], k);
            if glow.coloured {
                let (ca, cb) = (glow.colour[a], glow.colour[b]);
                self.colour[x] = std::array::from_fn(|i| mix(ca[i], cb[i], k));
                more |= self.colour[x].iter().any(|c| *c > 0.004);
            }
            if glow.pooled {
                self.pool[x] = mix(glow.pool[a], glow.pool[b], k);
                more |= self.pool[x] > 0.004;
            }
            if lit {
                let (fa, fb) = (self.flood[a], self.flood[b]);
                self.flooded[x] = std::array::from_fn(|i| mix(fa[i], fb[i], k));
            }
        }
        if !glow.coloured {
            self.colour.fill([0.0; 3]);
        }
        if !glow.pooled {
            self.pool.fill(0.0);
        }
        self.line[cols] = self.line[cols - 1];
        self.colour[cols] = self.colour[cols - 1];
        self.pool[cols] = self.pool[cols - 1];
        self.flooded[cols] = self.flooded[cols - 1];
        more
    }
}

impl KeepShadow {
    /// Draws the frame into `out`, tinted `color`. What it does not light is true black.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.w, self.h);
        if self.w == 0 || self.h == 0 {
            return;
        }
        let (rgb, alpha) = light::split(color);
        // It comes up from the dark when it starts.
        let strength = alpha * (0.42 + 0.58 * drive.strength()) * step(0.0, 1.2, self.age);
        if strength <= 0.0 {
            return;
        }
        self.shades.mix(rgb, strength);
        let sound = share(drive.audio);
        let lit = self.lit() > 0.0;
        self.fill_grid(sound);
        if lit {
            self.fill_flood();
        }
        self.wall(out, strength, lit);
        let hot = self.shades.hot.map(|c| c * strength);
        let show = Show {
            dark: 1.0 - self.lit(),
            hot,
            beat: self.beat,
            hop: 0.35 + 0.65 * sound,
        };
        self.crowd.draw(out, &show);
        if self.phase == Phase::Ring || self.phase == Phase::Rise {
            self.draw_ring(out, hot, rgb.map(|c| c * strength));
        }
    }

    /// What the paint shows in each cell: what it holds, more round a fresh shape, and the
    /// light behind the line.
    fn fill_grid(&mut self, sound: f32) {
        let beat = (-self.beat / 0.18).exp() * sound;
        let swell = 1.0 + 0.05 * sound + 0.09 * beat;
        // The halo goes when the shapes do.
        let fresh = 1.0 - step(STANDS + 1.0, STANDS + 9.0, self.posed);
        let halo = 0.55 * fresh * (1.0 + 0.8 * beat);
        let stage = self.crowd.lit;
        let glow = &self.glow;
        for (i, shown) in self.draw.shown.iter_mut().enumerate() {
            let mut held = glow.held[i] * (1.0 + halo * self.halo[i]);
            let behind = 0.86 * (1.0 + 0.10 * beat);
            if stage > 0.0 && behind > held {
                held += (behind - held) * self.crowd.stage[i] * stage;
            }
            *shown = held * swell;
        }
    }

    /// The light that charges the wall: out from the ring until it is everywhere, a little
    /// less bright far from its middle.
    fn fill_flood(&mut self) {
        let w = self.w as f32;
        let q = (self.at / RISES).min(1.0);
        let rises = self.phase == Phase::Rise;
        let front = self.ring.r + (w * 1.05 + 0.22 * w - self.ring.r) * step(0.0, 1.0, q);
        let all = if rises {
            step(0.0, 0.35, q)
        } else {
            self.lit()
        };
        let [cx, cy] = self.ring.at;
        for (i, f) in self.draw.flood.iter_mut().enumerate() {
            let m = self.glow.middle(i % self.glow.cols, i / self.glow.cols);
            let far = (m[0] - cx).hypot(m[1] - cy);
            let much = if rises {
                all * (1.0 - step(front - 0.22 * w, front, far))
            } else {
                all
            };
            *f = [much, 1.02 - 0.20 * (far / (0.8 * w)).min(1.0)];
        }
    }

    /// The paint with everything in it, row by row.
    fn wall(&mut self, out: &mut Rgba, strength: f32, lit: bool) {
        let w = self.w as usize;
        let mut rows = std::mem::take(&mut self.draw);
        let level = self.level.map(|l| l / 255.0);
        let old_left = self.old_left / 255.0;
        for (y, row) in out.data.chunks_exact_mut(w * 4).enumerate() {
            let more = rows.read(&self.glow, y, lit);
            let from = y * w..(y + 1) * w;
            let names = &self.who.of[y / self.glow.cell * self.glow.cols..][..self.glow.cols];
            let paint = self.paint[from.clone()].iter();
            let shapes = self.stand[from.clone()].iter().zip(&self.old[from]);
            let pixels = row.chunks_exact_mut(4).zip(&rows.columns);
            for (((px, c), paint), (stand, old)) in pixels.zip(paint).zip(shapes) {
                let who = usize::from(names[c.cell]).min(MOST_SHAPES - 1);
                let dark = (f32::from(*stand) * level[who]).max(f32::from(*old) * old_left);
                let thick = f32::from(*paint) * (1.0 / 255.0) * (1.0 - dark);
                let held = mix(rows.line[c.first], rows.line[c.first + 1], c.between);
                let own = self.shades.at(held * thick);
                if !more {
                    px.copy_from_slice(&own);
                    continue;
                }
                let k = c.between;
                let (ca, cb) = (rows.colour[c.first], rows.colour[c.first + 1]);
                let pool = mix(rows.pool[c.first], rows.pool[c.first + 1], k)
                    * (0.7 + 0.3 * thick)
                    * (1.0 - dark);
                let a = f32::from(own[3]) / (255.0 * 255.0);
                let mut rgb: [f32; 3] = std::array::from_fn(|i| {
                    let lamp = (mix(ca[i], cb[i], k) * thick).min(1.0);
                    let falls = 1.0 - (1.0 - lamp) * (1.0 - pool * self.shades.hot[i]);
                    1.0 - (1.0 - f32::from(own[i]) * a) * (1.0 - falls * strength)
                });
                if lit {
                    let (fa, fb) = (rows.flooded[c.first], rows.flooded[c.first + 1]);
                    let much = mix(fa[0], fb[0], k);
                    let bright = mix(fa[1], fb[1], k) * strength;
                    let grain = 0.90 + 0.10 * f32::from(*paint) / 255.0;
                    for (c, f) in rgb.iter_mut().zip(self.shades.flood) {
                        *c += (f * bright * grain - *c) * much;
                    }
                }
                for c in &mut rgb {
                    *c = c.min(0.94);
                }
                px.copy_from_slice(&straight(rgb, 1.0));
            }
        }
        self.draw = rows;
    }

    /// The ring that closes, with a mark for every moment left; it goes out in the light it
    /// opens into.
    fn draw_ring(&self, out: &mut Rgba, hot: [f32; 3], rgb: [f32; 3]) {
        let closing = self.phase == Phase::Ring;
        let q = if closing {
            (self.at / CLOSES).min(1.0)
        } else {
            1.0
        };
        let there = if closing {
            step(0.0, 0.4, self.at)
        } else {
            1.0 - step(0.0, 0.5, self.at / RISES)
        };
        if there <= 0.0 {
            return;
        }
        let k = self.h as f32 / 360.0;
        let r = if closing {
            self.ring_radius()
        } else {
            self.ring.r
        };
        // It swells once a second: three, two, one.
        let tick = if closing {
            (-self.at.fract() / 0.16).exp()
        } else {
            1.0
        };
        let thick = (2.2 + 1.8 * tick + 2.0 * q) * k;
        let soft = (16.0 + 10.0 * q) * k;
        let reach = soft * 3.2;
        let [cx, cy] = self.ring.at;
        let stride = out.width as usize * 4;
        for (y, row) in out.data.chunks_exact_mut(stride).enumerate() {
            let dy = y as f32 + 0.5 - cy;
            let wide = (r + reach).powi(2) - dy * dy;
            if wide <= 0.0 {
                continue;
            }
            let half = wide.sqrt();
            // Nothing of it is in the middle of the ring.
            let hole = ((r - reach).max(0.0).powi(2) - dy * dy).max(0.0).sqrt();
            let clip = |x: f32| x.clamp(0.0, out.width as f32) as usize;
            let (left, right) = (
                clip(cx - half)..clip(cx - hole),
                clip(cx + hole)..clip(cx + half),
            );
            for x in left.chain(right) {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt() - r;
                let near = (1.0 - d.abs() / reach).max(0.0);
                let core = (1.0 - (d / (thick * 1.8)).powi(2)).max(0.0).powi(2);
                let glow = near.powi(3) * (0.34 + 0.22 * tick);
                let mut a = [core * there; 3];
                for ((a, hot), rgb) in a.iter_mut().zip(hot).zip(rgb) {
                    *a = (*a * hot + glow * there * (0.45 * hot + 0.55 * rgb)).min(0.92);
                }
                if closing && d > 9.0 * k && d < 17.0 * k {
                    let round = dy.atan2(dx) / std::f32::consts::TAU;
                    let mark = ((round * MARKS).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    if mark > 0.8 && (round + 0.25).rem_euclid(1.0) > q {
                        for (a, hot) in a.iter_mut().zip(hot) {
                            *a = a.max(hot * 0.75 * there);
                        }
                    }
                }
                screen(&mut row[x * 4..x * 4 + 4], a);
            }
        }
    }
}
