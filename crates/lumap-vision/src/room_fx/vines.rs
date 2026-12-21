//! Bioluminescent overgrowth: glowing vines sprout from the rims of the patches the
//! projector's light never reached (the shadows the room's objects cast) and from its corners,
//! creep along the room's real edges, turn away from the clutter the show keeps dark, lean
//! toward the nearest lamp like a plant toward the sun, bloom on the beat, and shed
//! pollen where a hand or a shadow brushes them.
//!
//! The plant is a bounded graph: at most [`TIPS`] growing tips and [`SEGMENTS`] segments, the
//! oldest withering away as new ones grow (a ring), and at most [`SPORES`] spores of pollen.

use super::nature::{share, Drive};
use super::Lamp;
use crate::image::Rgba;
use crate::paint::light;
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;

/// The most growing tips.
pub const TIPS: usize = 280;
/// The most segments the plant keeps; past that the oldest wither as new ones grow.
pub const SEGMENTS: usize = 2200;
/// The most pollen spores in the air.
pub const SPORES: usize = 400;
/// The most places it sprouts from.
const SEEDS: usize = 64;
/// How long a segment is, in pixels.
const SEG_LEN: f32 = 4.0;
/// How many segments a vine grown from a seed has in it.
const ROOT_BUDGET: u16 = 36;
/// How many branchings deep a vine goes.
const MAX_GEN: u16 = 6;
/// How near an edge, in pixels, a tip starts to creep along it.
const EDGE_NEAR: f32 = 6.0;
/// How far ahead a tip looks for clutter, in pixels.
const LOOK_AHEAD: f32 = 6.0;
/// How long a segment glows before it withers, in seconds.
const SEG_LIFE: f32 = 45.0;
/// How long a spore drifts, in seconds.
const SPORE_LIFE: f32 = 2.5;

#[derive(Debug, Clone, Copy)]
struct Tip {
    p: [f32; 2],
    /// Where its current segment started.
    node: [f32; 2],
    dir: [f32; 2],
    travelled: f32,
    budget: u16,
    gen: u16,
}

#[derive(Debug, Clone, Copy)]
struct Seg {
    a: [f32; 2],
    b: [f32; 2],
    gen: u16,
    born: f32,
    bloom_at: f32,
}

#[derive(Debug, Clone, Copy)]
struct Spore {
    p: [f32; 2],
    v: [f32; 2],
    life: f32,
}

/// The Bioluminescent overgrowth simulation.
#[derive(Debug, Clone)]
pub struct ShadowVines {
    width: u32,
    height: u32,
    seeds: Vec<[f32; 2]>,
    tips: Vec<Tip>,
    segs: Vec<Seg>,
    /// Where the next segment goes once the ring is full.
    next: usize,
    spores: Vec<Spore>,
    rng: Rng,
    time: f32,
    sprout_owed: f32,
    cursor: usize,
    beat_was: f32,
    /// Spores shed so far.
    shed: u64,
}

/// `v` at unit length, or `fallback` when it has none.
fn unit(v: [f32; 2], fallback: [f32; 2]) -> [f32; 2] {
    let len = v[0].hypot(v[1]);
    if len.is_finite() && len > 1e-6 {
        [v[0] / len, v[1] / len]
    } else {
        fallback
    }
}

/// Pixel centres where `marked` holds, at most [`SEEDS`] of them spread evenly through the
/// frame's rows.
fn spread(fields: &RoomFields, marked: impl Fn(u32, u32) -> bool) -> Vec<[f32; 2]> {
    let (w, h) = (fields.width, fields.height);
    let count = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| marked(x, y))
        .count();
    let every = count.div_ceil(SEEDS).max(1);
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| marked(x, y))
        .step_by(every)
        .take(SEEDS)
        .map(|(x, y)| [x as f32 + 0.5, y as f32 + 0.5])
        .collect()
}

impl ShadowVines {
    /// Bare ground: the places it will sprout from in `fields` (the rims of the unreached
    /// patches and the corners; failing those the room's edges; failing those the floor).
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut seeds = Vec::with_capacity(SEEDS);
        seeds.extend(fields.anchors.corners.iter().map(|c| c.at).take(SEEDS / 4));
        let room = SEEDS - seeds.len();
        let rims = spread(fields, |x, y| fields.unreached_edges.get(x, y) > 0.5);
        seeds.extend(rims.into_iter().take(room));
        if seeds.is_empty() {
            seeds = spread(fields, |x, y| fields.edge_dt.get(x, y) < 0.5);
        }
        if seeds.is_empty() && w > 0 && h > 0 {
            seeds = (0..8)
                .map(|i| [(i as f32 + 0.5) * w as f32 / 8.0, h as f32 - 0.5])
                .collect();
        }
        Self {
            width: w,
            height: h,
            seeds,
            tips: Vec::with_capacity(TIPS),
            segs: Vec::with_capacity(SEGMENTS),
            next: 0,
            spores: Vec::with_capacity(SPORES),
            rng: Rng::new(seed),
            time: 0.0,
            sprout_owed: 1.0,
            cursor: 0,
            beat_was: 0.0,
            shed: 0,
        }
    }

    /// Grows the plant on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.time += dt;
        let beat = share(drive.beat);
        if drive.hit() > 0.6 && self.beat_was <= 0.6 {
            self.bloom();
        }
        self.beat_was = drive.hit();
        self.sprout(drive, dt);
        let speed = (10.0 + 20.0 * drive.strength()) * (1.0 + 1.5 * beat);
        let branch = 0.08 + 0.12 * beat;
        let mut i = 0;
        while i < self.tips.len() {
            if self.grow(i, drive, speed * dt, branch) {
                i += 1;
            } else {
                self.tips.swap_remove(i);
            }
        }
        self.brush(drive, dt);
    }

    /// New vines from the seeds, a few a second, while there are fewer than the intensity
    /// asks for.
    fn sprout(&mut self, drive: &Drive<'_>, dt: f32) {
        let wanted = ((24.0 + 120.0 * drive.strength()) as usize).min(TIPS);
        self.sprout_owed = (self.sprout_owed + 6.0 * dt).min(4.0);
        while self.sprout_owed >= 1.0 && self.tips.len() < wanted && !self.seeds.is_empty() {
            self.sprout_owed -= 1.0;
            let at = self.seeds[self.cursor % self.seeds.len()];
            self.cursor = self.cursor.wrapping_add(7);
            if !drive.open(at) {
                continue;
            }
            let tilt = (self.rng.unit() as f32 - 0.5) * 1.2;
            self.tips.push(Tip {
                p: at,
                node: at,
                dir: unit([tilt, -1.0], [0.0, -1.0]),
                travelled: 0.0,
                budget: ROOT_BUDGET,
                gen: 0,
            });
        }
    }

    /// Which way tip `t` turns: along a nearby edge, toward the nearest lamp, a little at
    /// random, and away from clutter ahead.
    fn steer(&mut self, t: &Tip, drive: &Drive<'_>) -> [f32; 2] {
        let f = drive.fields;
        let wander = (self.rng.unit() as f32 - 0.5) * 0.5;
        let mut d = [t.dir[0] - t.dir[1] * wander, t.dir[1] + t.dir[0] * wander];
        let near = f.edge_dt.sample(t.p[0], t.p[1]);
        if near < EDGE_NEAR {
            let g = f.edge_grad.sample(t.p[0], t.p[1]);
            let mut along = [-g[1], g[0]];
            if along[0] * d[0] + along[1] * d[1] < 0.0 {
                along = [-along[0], -along[1]];
            }
            let pull = 0.15 * near / EDGE_NEAR;
            d = [
                d[0] + along[0] * 0.6 - g[0] * pull,
                d[1] + along[1] * 0.6 - g[1] * pull,
            ];
        }
        if let Some(Lamp { pos: c, .. }) = drive.lamps.nearest(t.p) {
            let to = unit([c[0] - t.p[0], c[1] - t.p[1]], [0.0; 2]);
            d = [d[0] + to[0] * 0.4, d[1] + to[1] * 0.4];
        }
        d = unit(d, t.dir);
        let ahead = [t.p[0] + d[0] * LOOK_AHEAD, t.p[1] + d[1] * LOOK_AHEAD];
        if !drive.open(ahead) {
            // Turn up the slope of what may be lit: away from the clutter.
            let k = &f.clutter_keep;
            let g = [
                k.sample(ahead[0] + 2.0, ahead[1]) - k.sample(ahead[0] - 2.0, ahead[1]),
                k.sample(ahead[0], ahead[1] + 2.0) - k.sample(ahead[0], ahead[1] - 2.0),
            ];
            let away = unit(g, [-d[1], d[0]]);
            d = unit([away[0] + d[0] * 0.2, away[1] + d[1] * 0.2], away);
        }
        d
    }

    /// Grows tip `i` by `dist` pixels; false when it is done (spent, out of the frame, or
    /// about to grow into clutter).
    fn grow(&mut self, i: usize, drive: &Drive<'_>, dist: f32, branch: f32) -> bool {
        let mut t = self.tips[i];
        t.dir = self.steer(&t, drive);
        let p = [t.p[0] + t.dir[0] * dist, t.p[1] + t.dir[1] * dist];
        let inside =
            p[0] >= 0.0 && p[1] >= 0.0 && p[0] < self.width as f32 && p[1] < self.height as f32;
        if !inside || !drive.open(p) {
            return false;
        }
        t.p = p;
        t.travelled += dist;
        if t.travelled >= SEG_LEN {
            self.add(Seg {
                a: t.node,
                b: p,
                gen: t.gen,
                born: self.time,
                bloom_at: f32::NEG_INFINITY,
            });
            t.node = p;
            t.travelled = 0.0;
            t.budget = t.budget.saturating_sub(1);
            if t.gen < MAX_GEN && self.tips.len() < TIPS && (self.rng.unit() as f32) < branch {
                let turn: f32 = if self.rng.unit() < 0.5 { 0.7 } else { -0.7 };
                let (s, c) = turn.sin_cos();
                self.tips.push(Tip {
                    dir: [t.dir[0] * c - t.dir[1] * s, t.dir[0] * s + t.dir[1] * c],
                    budget: ((f32::from(t.budget) * 0.6) as u16).max(6),
                    gen: t.gen + 1,
                    ..t
                });
            }
        }
        self.tips[i] = t;
        t.budget > 0
    }

    /// Keeps a segment, over the oldest once the ring is full.
    fn add(&mut self, seg: Seg) {
        if self.segs.len() < SEGMENTS {
            self.segs.push(seg);
        } else {
            self.segs[self.next] = seg;
            self.next = (self.next + 1) % SEGMENTS;
        }
    }

    /// A beat: a scatter of segments and every tip bloom.
    fn bloom(&mut self) {
        if self.segs.is_empty() {
            return;
        }
        for _ in 0..32 {
            let k = (self.rng.next_u64() % self.segs.len() as u64) as usize;
            self.segs[k].bloom_at = self.time;
        }
    }

    /// Sheds pollen where people brush the vines, and lets the pollen drift.
    fn brush(&mut self, drive: &Drive<'_>, dt: f32) {
        let chance = 1.5 * dt;
        for k in 0..self.segs.len() {
            if self.spores.len() >= SPORES {
                break;
            }
            let s = self.segs[k];
            if drive.person_at(s.b) && (self.rng.unit() as f32) < chance {
                let side = (self.rng.unit() as f32 - 0.5) * 30.0;
                self.spores.push(Spore {
                    p: s.b,
                    v: [side, -12.0 - 10.0 * self.rng.unit() as f32],
                    life: SPORE_LIFE,
                });
                self.shed += 1;
            }
        }
        let mut i = 0;
        while i < self.spores.len() {
            let s = &mut self.spores[i];
            s.life -= dt;
            s.v[1] -= 4.0 * dt;
            s.p = [s.p[0] + s.v[0] * dt, s.p[1] + s.v[1] * dt];
            if s.life <= 0.0 {
                self.spores.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Draws the plant in `color` onto true black.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.4 + 0.6 * drive.strength());
        let now = self.time;
        for s in &self.segs {
            let age = now - s.born;
            let grown = (age / 0.4).clamp(0.0, 1.0);
            let wither = (1.0 - (age - SEG_LIFE * 0.7) / (SEG_LIFE * 0.3)).clamp(0.0, 1.0);
            let wave = 0.5 + 0.5 * (f32::from(s.gen) * 0.8 + s.born * 2.0 - now * 3.0).sin();
            let glow = alpha * grown * wither * (0.55 + 0.45 * wave);
            if glow <= 0.004 {
                continue;
            }
            let (a, b) = (to_vec(s.a), to_vec(s.b));
            light::segment(out, a, b, 1.6, false, |d, _| {
                light::tint(rgb, glow * light::glow(d, 0.9), 0.1)
            });
            let bloom = (-(now - s.bloom_at) * 1.5).exp();
            if bloom > 0.02 {
                let r = 1.5 + 3.0 * f64::from(bloom);
                light::radial(out, b, r + 1.0, |d, _| {
                    light::tint(rgb, alpha * bloom * light::disc(d, r), 0.5)
                });
            }
        }
        for t in &self.tips {
            light::radial(out, to_vec(t.p), 2.0, |d, _| {
                light::tint(rgb, alpha * light::disc(d, 1.2), 0.6)
            });
        }
        for s in &self.spores {
            let fade = (s.life / SPORE_LIFE).clamp(0.0, 1.0);
            light::radial(out, to_vec(s.p), 1.5, |d, _| {
                light::tint(rgb, alpha * fade * light::disc(d, 0.8), 0.8)
            });
        }
        light::finish(out);
    }

    /// The places it sprouts from.
    #[must_use]
    pub fn seeds(&self) -> &[[f32; 2]] {
        &self.seeds
    }

    /// Every segment's two ends.
    pub fn segments(&self) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
        self.segs.iter().map(|s| (s.a, s.b))
    }

    /// How many tips are growing.
    #[must_use]
    pub fn tip_count(&self) -> usize {
        self.tips.len()
    }

    /// How many spores are in the air, and how many have been shed in all.
    #[must_use]
    pub fn spores(&self) -> (usize, u64) {
        (self.spores.len(), self.shed)
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 4] {
        [
            self.seeds.capacity(),
            self.tips.capacity(),
            self.segs.capacity(),
            self.spores.capacity(),
        ]
    }
}

fn to_vec(p: [f32; 2]) -> Vec2 {
    Vec2::new(f64::from(p[0]), f64::from(p[1]))
}

#[cfg(test)]
#[path = "vines_tests.rs"]
mod tests;
