//! Draws a moment of the reveal for one projector.
//!
//! What every pixel shows depends only on when the pulse met it and on where it is in the room
//! ([`super::space`]), so all of it reads tables made once a frame, and only the pixels that
//! have something on them cost more than a few look-ups.

use super::ink;
use super::lock::Lock;
use super::space::{plane_at, DEEP, STEPS};
use super::{
    breath, cover, flash, hue_at, hue_round, ramp, time_of, woken_at, Part, Score, BREATH, FLASH,
    LENGTH, MELT, PULSE, SPREAD, TICKS,
};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom, Light};
use crate::room_fx::fx_kit::ease_out;
use lumap_core::geom::Vec2;

/// How wide the front is and how long its body and its afterglow last, in seconds.
const FRONT: f32 = 0.011;
const BODY: f32 = 0.085;
const AFTERGLOW: f32 = 0.5;
/// The echoes that follow the front: how far apart, how wide, how many.
const ECHO: f32 = 0.15;
const ECHO_WIDTH: f32 = 0.008;
const ECHOES: u8 = 4;
/// When the upright plane of light crosses the room, and when the level one comes down.
const ACROSS: [f32; 2] = [3.3, 4.45];
const DOWN: [f32; 2] = [4.25, 5.35];
/// How long a lamp's own ring runs, in seconds.
pub(super) const RING: f32 = 1.4;
/// The aurora on a face is worked out on a grid of this many squares each way.
const AURORA: usize = 24;

/// A colour of a table, premultiplied, 0 to 255.
type Cell = [u16; 4];

/// What a frame reads for every pixel.
#[derive(Debug, Clone, Default)]
struct Tables {
    /// By when the pulse met it: the pulse, and the net it leaves lit.
    wave: Vec<Cell>,
    net: Vec<Cell>,
    /// By where a plane of light meets it: the plane, and the net it lights.
    planes: [Vec<Cell>; 2],
    plane_nets: [Vec<Cell>; 2],
    /// By how far from the lamps it is: the finish, and the net it wakes.
    front: Vec<Cell>,
    front_net: Vec<Cell>,
    /// How much of what was lit before the finish shows.
    woken: Vec<f32>,
    /// Scratch for one kind of thing at a time.
    met: Vec<Light>,
    away: Vec<Light>,
    deep: Vec<Light>,
}

/// Draws a [`Score`]'s frames, keeping its buffers from one to the next.
#[derive(Debug, Clone, Default)]
pub struct Brush {
    light: Rgba,
    bloom: Bloom,
    tables: Tables,
    aurora: Vec<Light>,
}

/// `exp(-(x / width)^2)`.
pub(super) fn bell(x: f32, width: f32) -> f32 {
    let k = x / width;
    (-k * k).exp()
}

/// Lays `b` over `a`, the two adding up.
fn sum(a: Light, b: Light) -> Light {
    std::array::from_fn(|c| (a[c] + b[c]).min(1.0))
}

fn scaled(a: Light, k: f32) -> Light {
    a.map(|v| v * k)
}

fn cell(a: Light) -> Cell {
    a.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u16)
}

/// Adds `b` to what is in `a`.
fn pile(a: &mut Cell, b: Cell) {
    for (a, b) in a.iter_mut().zip(b) {
        *a += b;
    }
}

/// Fills a table: one entry for each of `n` steps.
fn fill<T>(table: &mut Vec<T>, n: usize, of: impl FnMut(usize) -> T) {
    table.clear();
    table.extend((0..n).map(of));
}

fn share(i: usize) -> f32 {
    i as f32 / (STEPS - 1) as f32
}

/// How far along the pulse's way a place met at `met` is, 0 to 1 and a little over.
fn way(met: f32) -> f32 {
    (met - PULSE) / (SPREAD - PULSE)
}

/// What the pulse itself puts on a place it meets at `met`, at `t`.
fn wave(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    let colour = hue_at(met);
    let mut out = [0.0; 4];
    if calm {
        if age > -0.3 {
            let level = 0.34 * ramp(-0.3, 0.1, age) * (-age.max(0.0) / 0.7).exp();
            out = light::tint(colour, level, 0.0);
        }
    } else if age > -4.0 * FRONT && age < 3.5 {
        out = light::tint([0.75, 1.0, 1.0], bell(age, FRONT), 0.9);
        if age > 0.0 {
            out = sum(out, light::tint(colour, 0.5 * (-age / BODY).exp(), 0.15));
            let violet = [0.42, 0.18, 1.0];
            let after = 0.15 * (-age / AFTERGLOW).exp();
            out = sum(out, light::tint(violet, after, 0.0));
            for k in 1..=ECHOES {
                let k = f32::from(k);
                let level = 0.5 * 0.62f32.powf(k - 1.0) * bell(age - k * ECHO, ECHO_WIDTH);
                out = sum(out, light::tint(colour, level, 0.15));
            }
        }
    }
    out = scaled(out, breath(met, t));
    if (BREATH..FLASH).contains(&t) && !calm {
        // The breath draws two thin lines of light back to where the pulse began.
        let front = 1.25 * (1.0 - (t - BREATH) / (FLASH - BREATH - 0.06));
        for (lag, level) in [(0.0, 0.85), (0.09, 0.4)] {
            let k = level * bell(way(met) - front - lag, 0.0045);
            out = sum(out, light::tint([0.5, 0.9, 1.0], k, 0.75));
        }
    }
    if t >= MELT && !calm {
        // The rim of what the show comes through.
        let c = cover(met, t);
        let rim = (4.0 * c * (1.0 - c)).powi(2);
        out = sum(out, light::tint([0.5, 0.95, 1.0], rim, 0.7));
    }
    out
}

/// What the pulse leaves on the net that hangs in the room.
fn net(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    if age < 0.0 {
        return [0.0; 4];
    }
    let settled = 0.42 * ramp(0.0, if calm { 0.6 } else { 0.05 }, age);
    let hot = if calm { 0.0 } else { (-age / 0.16).exp() };
    // Slow swells go on running out along the way the pulse took.
    let turn = std::f32::consts::TAU * (way(met) * 1.7 - t * 0.6);
    let swell = if calm {
        0.0
    } else {
        turn.sin().max(0.0).powi(4)
    };
    let level = settled + 0.4 * (-age / 0.5).exp() * settled + 0.34 * swell;
    let ends = if t >= FLASH { 0.55 } else { 1.0 };
    let lit = light::tint(hue_at(met), level.max(hot), 0.8 * hot);
    scaled(lit, breath(met, t) * ends)
}

/// How far a plane of light is on its way through the room, while it is.
fn passing([from, to]: [f32; 2], t: f32, calm: bool) -> Option<f32> {
    let on = !calm && (from..to + 0.5).contains(&t);
    // On past the end, so that what it lit goes out behind it.
    on.then(|| (t - from) / (to - from))
}

/// What a plane of light puts on a place `off` behind it (negative: ahead).
fn plane(off: f32) -> (Light, Light) {
    let core = light::tint([0.7, 1.0, 1.0], bell(off, 0.0032), 0.9);
    let side = light::tint([0.1, 0.75, 1.0], 0.36 * bell(off, 0.016), 0.0);
    let (tail, net) = if off > 0.0 {
        (0.13 * (-off / 0.10).exp(), (-off / 0.16).exp())
    } else {
        (0.0, 0.0)
    };
    let tail = light::tint([0.12, 0.45, 1.0], tail, 0.0);
    let lit = light::tint([0.2, 0.9, 1.0], net, 0.55 * net * net);
    (sum(core, sum(side, tail)), lit)
}

/// What the finish puts on a place the share `away` of the way from the lamps, and on the net
/// there.
fn finish(away: f32, t: f32, calm: bool) -> (Light, Light) {
    let since = t - FLASH;
    let colour = hue_round(away * 0.8 + 0.05 - since * 0.22);
    if calm {
        let level = 0.4 * ramp(0.0, 1.0, since);
        return ([0.0; 4], light::tint(colour, level, 0.0));
    }
    let age = t - woken_at(away);
    if age < -0.08 {
        return ([0.0; 4], [0.0; 4]);
    }
    let mut wall = light::tint([0.8, 1.0, 1.0], bell(age, 0.007), 0.95);
    let mut on_net = [0.0; 4];
    if age > 0.0 {
        let body = 0.36 * (-age / 0.13).exp();
        wall = sum(wall, light::tint(colour, body, 0.1));
        for (lag, level) in [(0.13, 0.55), (0.25, 0.32), (0.36, 0.18)] {
            let k = level * bell(age - lag, 0.012);
            wall = sum(wall, light::tint(colour, k, 0.3));
        }
        let hot = (-age / 0.26).exp();
        // A second, softer swell goes through the net a second later.
        let again = 0.5 * bell(age - 1.05, 0.13);
        let level = (0.55 + 0.45 * (-age / 0.9).exp() + again).min(1.0);
        on_net = light::tint(colour, level, 0.85 * hot);
    }
    (wall, on_net)
}

/// What an edge the pulse meets at `met` shows at `t`.
fn edge(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    if age < 0.0 {
        return [0.0; 4];
    }
    let ring = 0.56 + 0.42 * (-age / 0.9).exp();
    let (level, hot) = if calm {
        (ring * ramp(0.0, 0.5, age), 0.0)
    } else {
        let hot = (-age / 0.15).exp();
        (ring.max(hot), hot)
    };
    let lit = light::tint(hue_at(met), level, hot.max(0.12));
    scaled(lit, breath(met, t))
}

/// What a point of the cloud met at `met` shows at `t`.
fn dot(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    if age < 0.0 {
        return [0.0; 4];
    }
    let hot = if calm { 0.0 } else { (-age / 0.14).exp() };
    let rise = if calm { ramp(0.0, 0.5, age) } else { 1.0 };
    let settled = (0.5 + 0.4 * (-age / 1.0).exp()) * rise;
    let lit = light::tint(hue_at(met), settled.max(hot), hot.max(0.2));
    scaled(lit, breath(met, t))
}

/// The light in the depth of a thing, `deep` pixels inside its rim: contour lines that run
/// toward you on what stands off the wall, and away into what lies on it.
fn contour(deep: f32, deepest: f32, raised: bool, t: f32, calm: bool) -> (f32, f32) {
    let t = if calm { 0.0 } else { t };
    let (turn, shade) = if raised {
        (3.4 * (1.0 + deep / 30.0).ln() + t * 0.8, 0.85)
    } else {
        let k = (deep / deepest.max(1.0)).min(1.0);
        (deep / 13.0 - t * 1.1, 1.0 - 0.7 * k)
    };
    let off = turn.rem_euclid(1.0) - 0.5;
    (bell(off, 0.13), shade)
}

/// The light that runs along a strip, at the share `along` of it.
fn running(along: f32, t: f32, calm: bool) -> f32 {
    if calm {
        return 0.35;
    }
    let turn = (along * 2.0 - t * 0.95).rem_euclid(1.0);
    0.12 + 0.88 * turn.powi(5)
}

impl Tables {
    /// Works out what every pixel of a frame at `t` reads.
    fn ready(&mut self, t: f32, calm: bool) {
        fill(&mut self.wave, TICKS, |i| cell(wave(time_of(i), t, calm)));
        fill(&mut self.net, TICKS, |i| cell(net(time_of(i), t, calm)));
        for (n, when) in [ACROSS, DOWN].into_iter().enumerate() {
            let (table, nets) = (&mut self.planes[n], &mut self.plane_nets[n]);
            table.clear();
            nets.clear();
            let Some(k) = passing(when, t, calm) else {
                continue;
            };
            let at = plane_at(k);
            for i in 0..STEPS {
                let (wall, net) = plane((at - i as f32) / STEPS as f32);
                table.push(cell(wall));
                nets.push(cell(net));
            }
        }
        self.front.clear();
        self.front_net.clear();
        if t >= FLASH {
            for i in 0..STEPS {
                let (wall, net) = finish(share(i), t, calm);
                self.front.push(cell(wall));
                self.front_net.push(cell(net));
            }
        }
        fill(&mut self.woken, STEPS, |i| {
            if t < FLASH || calm || t >= woken_at(share(i)) {
                1.0
            } else {
                0.14
            }
        });
    }

    /// How hot the planes of light leave what lies at `across` and `down`.
    fn plane_heat(&self, part: &Part, i: usize) -> f32 {
        let on = |n: usize, at: &[u16]| {
            let table = &self.plane_nets[n];
            table.get(usize::from(at[i])).map_or(0, |c| c[3])
        };
        let most = on(0, &part.space.across).max(on(1, &part.space.down));
        f32::from(most) / 255.0
    }
}

impl Brush {
    /// Draws the frame `t` seconds into `score` for its view `view` into `out`.
    ///
    /// The frame is premultiplied: its alpha is how much of the show it covers, its colour the
    /// light the reveal adds. Before the start and after the end it is clear.
    pub fn paint(&mut self, score: &Score, view: usize, t: f32, out: &mut Rgba) {
        let Some(part) = score.parts.get(view) else {
            out.clear_resize(0, 0);
            return;
        };
        out.clear_resize(part.size.0, part.size.1);
        if !(0.0..LENGTH).contains(&t) || part.met.is_empty() {
            return;
        }
        let calm = score.calm;
        light::begin(&mut self.light, part.size.0, part.size.1);
        self.tables.ready(t, calm);
        self.lay_room(part);
        self.lay_bodies(part, t, calm);
        for lock in &part.locks {
            self.lay_face(part, lock, t, calm);
        }
        self.lay_dots(part, t, calm);
        self.lay_edges(part, t, calm);
        ink::lay(&mut self.light, part, t, calm);
        self.bloom.finish(&mut self.light, 1.25);
        compose(part, &self.light, t, out);
    }

    /// Fills the frame with the pulse, the planes, the finish and the net they light.
    fn lay_room(&mut self, part: &Part) {
        let Tables {
            wave,
            net,
            planes,
            plane_nets,
            front,
            front_net,
            woken,
            ..
        } = &self.tables;
        let space = &part.space;
        // Most of the time neither a plane nor the finish is on its way.
        let quiet = front.is_empty() && planes.iter().all(Vec::is_empty);
        for (i, px) in self.light.data.chunks_exact_mut(4).enumerate() {
            let met = usize::from(part.met[i]);
            let mut lit = wave[met];
            let mut on_net: Cell = [0; 4];
            let knot = space.net[i];
            if knot > 0 {
                on_net = net[met];
            }
            if quiet && on_net[3] == 0 {
                if lit[3] > 0 {
                    for (px, lit) in px.iter_mut().zip(lit) {
                        *px = lit.min(255) as u8;
                    }
                }
                continue;
            }
            for (n, at) in [&space.across, &space.down].into_iter().enumerate() {
                if let Some(plane) = planes[n].get(usize::from(at[i])) {
                    let nets = plane_nets[n][usize::from(at[i])];
                    pile(&mut lit, *plane);
                    pile(&mut on_net, nets);
                }
            }
            let away = usize::from(space.away[i]);
            if let Some(front) = front.get(away) {
                let k = (woken[away] * 256.0) as u32;
                pile(&mut lit, *front);
                on_net = on_net.map(|v| (u32::from(v) * k / 256) as u16);
                pile(&mut on_net, front_net[away]);
            }
            for (px, (lit, net)) in px.iter_mut().zip(lit.into_iter().zip(on_net)) {
                let v = u32::from(lit) + u32::from(net.min(255)) * u32::from(knot) / 255;
                *px = v.min(255) as u8;
            }
        }
    }

    /// Everything off the wall that no found surface covers: a depth that breathes.
    fn lay_bodies(&mut self, part: &Part, t: f32, calm: bool) {
        if part.bodies.is_empty() {
            return;
        }
        fill(&mut self.tables.met, TICKS, |i| {
            let age = t - time_of(i);
            let level = 0.55 * ramp(0.05, 0.6, age) * breath(time_of(i), t);
            light::tint(hue_at(time_of(i)), level, 0.1)
        });
        fill(&mut self.tables.deep, STEPS, |i| {
            let (line, shade) = contour(i as f32 / DEEP, 1.0, true, t, calm);
            [(0.16 + 0.84 * line) * shade; 4]
        });
        let width = part.size.0 as usize;
        for (i, deep) in &part.bodies {
            let i = *i as usize;
            let lit = self.tables.met[usize::from(part.met[i])];
            if lit[3] <= 0.01 {
                continue;
            }
            let k = self.tables.deep[usize::from(*deep)][0]
                * self.tables.woken[usize::from(part.space.away[i])];
            let (x, y) = ((i % width) as i64, (i / width) as i64);
            light::add(&mut self.light, x, y, scaled(lit, k));
        }
    }

    /// The points that hang in the room. They sway by how near they are, as if you moved.
    fn lay_dots(&mut self, part: &Part, t: f32, calm: bool) {
        fill(&mut self.tables.met, TICKS, |i| dot(time_of(i), t, calm));
        let scale = part.size.1 as f32 / 540.0;
        let sway = if calm { 0.0 } else { (t * 1.15).sin() * scale };
        let width = part.size.0 as usize;
        for d in &part.dots {
            let lit = self.tables.met[usize::from(d.met)];
            if lit[3] <= 0.01 {
                continue;
            }
            let i = usize::from(d.y) * width + usize::from(d.x);
            let turn = std::f32::consts::TAU * (d.phase + t * (0.25 + 0.35 * d.phase));
            let twinkle = if calm { 0.8 } else { 0.7 + 0.3 * turn.sin() };
            let near = d.relief.min(0.8);
            let level = twinkle * (0.5 + 0.7 * near) * (0.35 + 0.65 * d.phase);
            let heat = self.tables.plane_heat(part, i);
            let level = level.max(heat) * self.tables.woken[usize::from(part.space.away[i])];
            let x = i64::from(d.x) + (sway * (11.0 * near - 3.5)).round() as i64;
            let y = i64::from(d.y);
            light::add(&mut self.light, x, y, scaled(lit, level.min(1.0)));
            let side = scaled(lit, 0.5 * level.min(1.0));
            light::add(&mut self.light, x + 1, y, side);
            light::add(&mut self.light, x, y + 1, side);
            if near > 0.15 || d.phase > 0.8 {
                light::add(&mut self.light, x - 1, y, side);
                light::add(&mut self.light, x, y - 1, side);
            }
        }
    }

    fn lay_edges(&mut self, part: &Part, t: f32, calm: bool) {
        fill(&mut self.tables.met, TICKS, |i| edge(time_of(i), t, calm));
        fill(&mut self.tables.away, STEPS, |i| {
            if t < FLASH {
                return [0.0; 4];
            }
            let away = share(i);
            let colour = hue_round(away * 0.8 - (t - FLASH) * 0.45);
            if calm {
                return light::tint(colour, 0.6 * ramp(0.0, 1.0, t - FLASH), 0.0);
            }
            let hot = flash(t - woken_at(away), 0.02, 0.24);
            light::tint(colour, if hot > 0.0 { hot.max(0.72) } else { 0.0 }, hot)
        });
        let width = part.size.0 as usize;
        let rings: Vec<(Vec2, f32, f32)> = part
            .lamps
            .iter()
            .filter(|(_, met)| !calm && *met > PULSE + 0.05)
            .filter(|(_, met)| (0.0..RING).contains(&(t - met)))
            .map(|(at, met)| {
                let (radius, level) = ring_of(t - met, part);
                (*at, radius as f32, level)
            })
            .collect();
        for px in &part.edges {
            let i = usize::from(px.y) * width + usize::from(px.x);
            let away = usize::from(part.space.away[i]);
            let mut lit = scaled(
                self.tables.met[usize::from(px.met)],
                self.tables.woken[away],
            );
            let (x, y) = (f32::from(px.x), f32::from(px.y));
            if t >= FLASH {
                let woken = self.tables.away[away];
                lit = if woken[3] > lit[3] { woken } else { lit };
            }
            if !calm && lit[3] > 0.0 {
                // Light keeps running along every edge, and flares where a plane crosses it.
                let run = ((x + y * 1.3) * 0.045 - t * 6.0).sin().max(0.0).powi(6);
                lit = sum(
                    scaled(lit, 0.82),
                    light::tint([1.0; 3], 0.5 * run * lit[3], 1.0),
                );
                let heat = self.tables.plane_heat(part, i).powi(2);
                lit = sum(lit, light::tint([0.6, 1.0, 1.0], heat, heat));
            }
            for (at, radius, level) in &rings {
                let off = (x - at.x as f32).hypot(y - at.y as f32) - radius;
                if off.abs() < 24.0 {
                    let k = level * bell(off, 9.0);
                    lit = sum(lit, light::tint([0.8, 1.0, 1.0], k, 0.7));
                }
            }
            if lit[3] > 0.004 {
                let lit = scaled(lit, px.level);
                light::add(&mut self.light, i64::from(px.x), i64::from(px.y), lit);
            }
        }
    }

    /// The depth inside a locked face, and the slow light that fills it at the finish.
    fn lay_face(&mut self, part: &Part, lock: &Lock, t: f32, calm: bool) {
        let age = t - lock.at;
        if age < 0.1 || lock.face.is_empty() {
            return;
        }
        let deepest = f32::from(lock.deepest) / DEEP;
        fill(&mut self.tables.deep, STEPS, |i| {
            let level = if lock.strip {
                running(share(i), t, calm)
            } else {
                let deep = i as f32 / DEEP;
                let (line, shade) = contour(deep, deepest, lock.raised, t, calm);
                (0.14 + 0.72 * line) * shade
            };
            [level; 4]
        });
        let swept = ramp(0.1, 0.75, age) * 1.15;
        let filled = ramp(FLASH + 0.05, FLASH + 0.7, t);
        if filled > 0.0 {
            self.make_aurora(lock, t);
        }
        let width = part.size.0 as usize;
        for px in &lock.face {
            let i = px.i as usize;
            let (u, v) = (f32::from(px.u) / 255.0, f32::from(px.v) / 255.0);
            if v > swept {
                continue;
            }
            let met = time_of(usize::from(part.met[i]));
            let away = usize::from(part.space.away[i]);
            let k = breath(met, t) * self.tables.woken[away];
            let line = if calm { 0.0 } else { bell(v - swept, 0.035) };
            let level = self.tables.deep[usize::from(px.deep)][0];
            let mut lit = light::tint(hue_at(met), (level + 0.8 * line) * k, 0.12 + 0.6 * line);
            if filled > 0.0 {
                let glow = scaled(self.aurora_at(u, v), filled * k);
                lit = sum(scaled(lit, 1.0 - 0.45 * filled), glow);
            }
            if lit[3] > 0.004 {
                let (x, y) = ((i % width) as i64, (i / width) as i64);
                light::add(&mut self.light, x, y, lit);
            }
        }
    }

    /// The light on `lock`'s face at the corners of a grid: curtains that drift across it.
    fn make_aurora(&mut self, lock: &Lock, t: f32) {
        self.aurora.clear();
        let own = lock.at * 2.3;
        for y in 0..=AURORA {
            for x in 0..=AURORA {
                let (u, v) = (x as f32 / AURORA as f32, y as f32 / AURORA as f32);
                let fold = (v * 3.4 + t * 0.7 + own).sin();
                let curtain = 0.5 + 0.5 * (u * 7.0 + 1.5 * fold - t * 0.9 + own).sin();
                let tone = 0.35 + 0.22 * (u * 2.6 - t * 0.5 + own).sin() + 0.25 * v;
                let level = 0.12 + 0.6 * curtain * curtain;
                self.aurora
                    .push(light::tint(hue_round(tone + t * 0.05), level, 0.1));
            }
        }
    }

    fn aurora_at(&self, u: f32, v: f32) -> Light {
        let place = |k: f32| {
            let at = k * AURORA as f32;
            let i = (at as usize).min(AURORA - 1);
            (i, at - i as f32)
        };
        let ((x, kx), (y, ky)) = (place(u), place(v));
        let i = y * (AURORA + 1) + x;
        let (a, b) = (&self.aurora[i], &self.aurora[i + 1]);
        let (c, d) = (&self.aurora[i + AURORA + 1], &self.aurora[i + AURORA + 2]);
        std::array::from_fn(|n| {
            let top = a[n] + (b[n] - a[n]) * kx;
            let bottom = c[n] + (d[n] - c[n]) * kx;
            top + (bottom - top) * ky
        })
    }
}

/// How wide a lamp's own ring is `age` seconds after it was met, in pixels, and how bright.
pub(super) fn ring_of(age: f32, part: &Part) -> (f64, f32) {
    let k = age / RING;
    let scale = f64::from(part.size.1) / 540.0;
    let radius = (12.0 + 230.0 * f64::from(ease_out(k))) * scale;
    (radius, 0.9 * (1.0 - k).max(0.0).powf(1.4))
}

/// Puts the light over the dark that covers the show, with none near the border of the reach.
fn compose(part: &Part, lit: &Rgba, t: f32, out: &mut Rgba) {
    let covers: Vec<u32> = (0..TICKS)
        .map(|i| (cover(time_of(i), t) * 255.0 + 0.5) as u32)
        .collect();
    let melts = t >= MELT;
    let pixels = out.data.chunks_exact_mut(4).zip(lit.data.chunks_exact(4));
    for ((dst, src), (met, keep)) in pixels.zip(part.met.iter().zip(&part.keep)) {
        let covered = covers[usize::from(*met)];
        let mut a = u32::from(src[3]) * u32::from(*keep) / 255;
        if melts {
            // The light goes with the dark it stood on, its bright rim last.
            a = a * (2 * covered).min(255) / 255;
        }
        if a > 0 {
            for (dst, src) in dst.iter_mut().zip(&src[..3]) {
                *dst = (u32::from(*src) * a / 255) as u8;
            }
        }
        dst[3] = covered.max(a) as u8;
    }
}
