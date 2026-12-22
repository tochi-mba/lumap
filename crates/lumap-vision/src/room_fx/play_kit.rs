//! What the playful room effects (Bouncing light, Marble run, Shadow fill, Shadow monsters,
//! Shadow portals) share: a family of colours round one tint, waves that run out along the
//! room's real edges, sparks, thin rings, and a coarse grid to work soft light out on.

use super::fx_kit::Canvas;
use super::light_kit::unit;
use crate::image::Rgba;
use crate::paint::light::{self, Light};
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;

/// Hue (in turns), saturation and value of `rgb`.
pub(crate) fn hsv_of(rgb: [f32; 3]) -> (f32, f32, f32) {
    let [r, g, b] = rgb.map(unit);
    let most = r.max(g).max(b);
    let span = most - r.min(g).min(b);
    if span < 1e-4 {
        return (0.0, 0.0, most);
    }
    let h = if most <= r {
        ((g - b) / span).rem_euclid(6.0)
    } else if most <= g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    (h / 6.0, span / most, most)
}

/// One of the colours that go with `rgb`: `k` from -1 to 1 walks its hue a fifth of the wheel
/// to either side, and makes it a richer one. White stays white: a show that chose no colour
/// is given none.
pub(crate) fn family(rgb: [f32; 3], k: f32) -> [f32; 3] {
    let (h, s, v) = hsv_of(rgb);
    let s = if s < 0.06 { s } else { (s * 1.45).min(0.95) };
    light::hsv(f64::from(h + 0.2 * k), s, v)
}

/// The colour of a lamp's light bar as light: a dark one still shines.
pub(crate) fn lamp_light(rgb: [f32; 3]) -> [f32; 3] {
    let most = rgb.iter().fold(0.0f32, |m, v| m.max(unit(*v)));
    if most < 0.05 {
        [0.7; 3]
    } else {
        rgb.map(|v| unit(v) / most)
    }
}

/// `a` to `b` by `k`.
#[inline]
pub(crate) fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k)
}

/// How far something following with time constant `tau` gets in `dt` seconds.
#[inline]
pub(crate) fn toward(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt.max(0.0) / tau.max(1e-3)).exp()
}

/// The most waves running at once.
const MOST_WAVES: usize = 24;

/// A front of light running out from a point.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wave {
    pub(crate) at: [f32; 2],
    pub(crate) rgb: [f32; 3],
    /// How bright it starts, 0 to 1.
    pub(crate) power: f32,
    /// How fast it runs and how far, in pixels.
    pub(crate) speed: f32,
    pub(crate) reach: f32,
    /// Seconds since it began; below 0 it waits.
    pub(crate) age: f32,
}

impl Wave {
    /// How far its front has run.
    fn front(&self) -> f32 {
        self.speed * self.age
    }
}

/// Waves of light that show only on the room's real edges as they pass: a landing runs along
/// the shelf it was on, a burst lights everything in turn. Fixed buffers.
#[derive(Debug, Clone)]
pub(crate) struct EdgeWaves {
    /// Every pixel on or beside an edge or depth step, and how much it is on one.
    edges: Vec<([u16; 2], f32)>,
    waves: Vec<Wave>,
    /// How thick a front is, in pixels.
    thick: f32,
}

impl EdgeWaves {
    /// Along the edges and depth steps of `fields`.
    pub(crate) fn new(fields: &RoomFields) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let steps = fields.steps_proj.data.len() == n;
        let mut edges = Vec::new();
        if fields.edge_dt.data.len() == n {
            for i in 0..n {
                let step = if steps {
                    fields.steps_proj.data[i]
                } else {
                    0.0
                };
                let on = unit(1.6 - fields.edge_dt.data[i]).max(unit(step));
                if on > 0.0 {
                    let (x, y) = (i % w as usize, i / w as usize);
                    edges.push(([x as u16, y as u16], on));
                }
            }
        }
        Self {
            edges,
            waves: Vec::with_capacity(MOST_WAVES),
            thick: (h as f32 * 0.03).max(3.0),
        }
    }

    /// Starts `wave`; with as many running as there may be, the oldest gives way.
    pub(crate) fn start(&mut self, wave: Wave) {
        if self.waves.len() >= MOST_WAVES {
            self.waves.remove(0);
        }
        self.waves.push(wave);
    }

    /// Moves every wave on by `dt` seconds.
    pub(crate) fn step(&mut self, dt: f32) {
        self.waves.retain_mut(|w| {
            w.age += dt;
            w.front() < w.reach
        });
    }

    /// The waves running.
    pub(crate) fn running(&self) -> impl Iterator<Item = &Wave> {
        self.waves.iter().filter(|w| w.age >= 0.0)
    }

    /// Lights the edges each front is on.
    pub(crate) fn shine(&self, onto: &mut impl Canvas) {
        for w in self.running() {
            let front = w.front();
            let (inner, outer) = ((front - self.thick).max(0.0), front + self.thick);
            let (near, far) = (inner * inner, outer * outer);
            let fade = w.power * (1.0 - front / w.reach.max(1.0)).max(0.0).sqrt();
            for &([x, y], on) in &self.edges {
                let dx = f32::from(x) + 0.5 - w.at[0];
                let dy = f32::from(y) + 0.5 - w.at[1];
                let d2 = dx * dx + dy * dy;
                if d2 < near || d2 > far {
                    continue;
                }
                let off = 1.0 - (d2.sqrt() - front).abs() / self.thick;
                if off > 0.0 {
                    let lit = light::tint(w.rgb, fade * on * off, 0.35 * off * off * fade);
                    onto.shine(i64::from(x), i64::from(y), lit);
                }
            }
        }
    }
}

/// The most sparks in the air at once.
const MOST_SPARKS: usize = 420;

/// A hot speck thrown off something.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spark {
    pub(crate) p: [f32; 2],
    pub(crate) v: [f32; 2],
    pub(crate) rgb: [f32; 3],
    pub(crate) age: f32,
    pub(crate) life: f32,
}

/// Sparks that fly, fall and burn out. Fixed buffers.
#[derive(Debug, Clone)]
pub(crate) struct Sparks {
    list: Vec<Spark>,
    /// How hard they fall, in pixels a second squared.
    pub(crate) fall: f32,
    size: f64,
}

impl Sparks {
    /// None yet, for a frame `h` pixels tall.
    pub(crate) fn new(h: u32) -> Self {
        Self {
            list: Vec::with_capacity(MOST_SPARKS),
            fall: 0.9 * h as f32,
            size: (f64::from(h) / 260.0).max(1.0),
        }
    }

    /// Throws `n` of them from `at`, round the direction `way` (none: all round) at up to
    /// `speed` pixels a second.
    pub(crate) fn throw(
        &mut self,
        rng: &mut Rng,
        at: [f32; 2],
        way: [f32; 2],
        (n, speed): (usize, f32),
        rgb: [f32; 3],
    ) {
        for _ in 0..n.min(MOST_SPARKS - self.list.len()) {
            let turn = std::f32::consts::TAU * rng.unit() as f32;
            let go = speed * (0.25 + 0.75 * rng.unit() as f32);
            let life = 0.35 + 0.6 * rng.unit() as f32;
            self.list.push(Spark {
                p: at,
                v: [
                    (turn.cos() * 0.8 + way[0]) * go * 0.7,
                    (turn.sin() * 0.8 + way[1]) * go * 0.7,
                ],
                rgb,
                age: 0.0,
                life,
            });
        }
    }

    /// Puts one in the air.
    pub(crate) fn add(&mut self, spark: Spark) {
        if self.list.len() < MOST_SPARKS {
            self.list.push(spark);
        }
    }

    /// How many are in the air.
    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }

    /// Where each of them is.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Spark> {
        self.list.iter()
    }

    /// Moves them on by `dt` seconds.
    pub(crate) fn step(&mut self, dt: f32) {
        let fall = self.fall * dt;
        self.list.retain_mut(|s| {
            s.age += dt;
            s.v[1] += fall;
            s.p = [s.p[0] + s.v[0] * dt, s.p[1] + s.v[1] * dt];
            s.age < s.life
        });
    }

    /// Draws them into `out`, and a thread of light behind each onto `trail`.
    pub(crate) fn draw(&self, out: &mut Rgba, trail: &mut impl Canvas, alpha: f32) {
        for s in &self.list {
            let left = 1.0 - s.age / s.life;
            let a = alpha * left.sqrt();
            let faint = light::tint(s.rgb, a * 0.5, 0.0);
            trail.shine(s.p[0].floor() as i64, s.p[1].floor() as i64, faint);
            let at = Vec2::new(f64::from(s.p[0]), f64::from(s.p[1]));
            let r = self.size * (0.6 + 0.7 * f64::from(left));
            light::radial_add(out, at, r * 1.8, |d, _| {
                light::tint(s.rgb, a * light::glow(d, r), 0.75 * left)
            });
        }
    }
}

/// Puts `shade(off)` on every pixel within `half` of a circle of radius `r` round `c`, `off`
/// from -1 (inside) to 1 (outside), adding to what is there. Only the ring is visited.
pub(crate) fn ring(out: &mut Rgba, c: [f32; 2], r: f32, half: f32, shade: impl Fn(f32) -> Light) {
    if !(c[0].is_finite() && c[1].is_finite() && r > 0.0 && half > 0.0 && r.is_finite()) {
        return;
    }
    let (outer, inner) = (r + half, (r - half).max(0.0));
    let top = (c[1] - outer).floor().max(0.0) as i64;
    let bottom = ((c[1] + outer).ceil() as i64).min(i64::from(out.height) - 1);
    for y in top..=bottom {
        let dy = y as f32 + 0.5 - c[1];
        let wide = outer * outer - dy * dy;
        if wide <= 0.0 {
            continue;
        }
        let (far, near) = (wide.sqrt(), (inner * inner - dy * dy).max(0.0).sqrt());
        let mut span = |from: f32, to: f32| {
            let x0 = from.floor().max(0.0) as i64;
            let x1 = (to.ceil() as i64).min(i64::from(out.width) - 1);
            for x in x0..=x1 {
                let d = (x as f32 + 0.5 - c[0]).hypot(dy);
                let off = (d - r) / half;
                if off.abs() < 1.0 {
                    light::add(out, x, y, shade(off));
                }
            }
        };
        if near > 1.5 {
            span(c[0] - far, c[0] - near);
            span(c[0] + near, c[0] + far);
        } else {
            span(c[0] - far, c[0] + far);
        }
    }
}

/// A smooth hump: 1 at 0, nothing at 1 to either side.
#[inline]
pub(crate) fn hump(off: f32) -> f32 {
    let k = 1.0 - off * off;
    if k > 0.0 {
        k * k
    } else {
        0.0
    }
}

/// A slow flow of light: a number from 0 to 1 that drifts, folds and never repeats, `u` and
/// `v` in frame heights.
#[inline]
pub(crate) fn flow(u: f32, v: f32, t: f32) -> f32 {
    let a = (u * 5.1 + t * 0.31).sin() + (v * 6.3 - t * 0.23).sin();
    let b = ((u + v) * 4.3 + a * 0.9 + t * 0.17).sin();
    let c = ((u - v) * 7.7 - a * 1.3 - t * 0.41).sin();
    0.5 + 0.25 * (b + c)
}

/// A frame cut into square cells a few pixels wide: where soft light is worked out, at a
/// fraction of the cost, before it is blended back up over the pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cells {
    /// The side of a cell, in pixels.
    pub(crate) side: usize,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
}

impl Cells {
    /// Cells of a frame `w` by `h`: about 120 along its shorter side, a pixel each in a frame
    /// smaller than that.
    pub(crate) fn of(w: u32, h: u32) -> Self {
        let side = (w.min(h) as usize / 120).max(1);
        Self {
            side,
            cols: (w as usize).div_ceil(side),
            rows: (h as usize).div_ceil(side),
        }
    }

    /// How many there are.
    pub(crate) fn len(self) -> usize {
        self.cols * self.rows
    }

    /// The middle of cell `i`, in pixels.
    #[inline]
    pub(crate) fn middle(self, i: usize) -> [f32; 2] {
        let s = self.side as f32;
        [
            ((i % self.cols) as f32 + 0.5) * s,
            ((i / self.cols) as f32 + 0.5) * s,
        ]
    }

    /// The two of `n` cells pixel `i` lies between, and how far it is toward the second.
    #[inline]
    pub(crate) fn between(self, i: usize, n: usize) -> (usize, usize, f32) {
        let along = ((i as f32 + 0.5) / self.side as f32 - 0.5).max(0.0);
        let first = (along as usize).min(n - 1);
        (first, (first + 1).min(n - 1), along - first as f32)
    }
}

/// Blends `field` between cells along pixel row `y`, one value for every column, into `row`.
#[inline]
pub(crate) fn blend_row<const N: usize>(
    cells: Cells,
    field: &[[f32; N]],
    y: usize,
    row: &mut Vec<[f32; N]>,
) {
    let (a, b, k) = cells.between(y, cells.rows);
    let top = &field[a * cells.cols..(a + 1) * cells.cols];
    let bottom = &field[b * cells.cols..(b + 1) * cells.cols];
    row.clear();
    row.extend(
        top.iter()
            .zip(bottom)
            .map(|(t, u)| std::array::from_fn(|c| t[c] + (u[c] - t[c]) * k)),
    );
}

#[cfg(test)]
#[path = "play_kit_tests.rs"]
mod tests;
