//! Draws a moment of the reveal for one projector.
//!
//! What every pixel shows depends only on when the pulse met it, so the wave, the cloud and the
//! edges each read a table made once a frame, and only the pixels that have something on them
//! cost more than a look-up.

use super::lock::{self, Lock};
use super::{
    breath, cover, flash, hue, hue_at, hue_round, ramp, time_of, Part, Score, BREATH, FLASH,
    LENGTH, LOCK, MELT, PULSE, SPREAD, TICKS, WAKE,
};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom, Light};
use crate::room_fx::fx_kit::{ease_in, ease_out};
use lumap_core::geom::Vec2;

/// The colour things lock on in: lumap's own signal.
const SIGNAL: [f32; 3] = [0.84, 1.0, 0.25];
/// How wide the front is and how long its body and its afterglow last, in seconds.
const FRONT: f32 = 0.011;
const BODY: f32 = 0.085;
const AFTERGLOW: f32 = 0.5;
/// The echoes that follow the front: how far apart, how wide, how many.
const ECHO: f32 = 0.15;
const ECHO_WIDTH: f32 = 0.008;
const ECHOES: u8 = 4;
/// How long a lamp's own ring runs, in seconds.
const RING: f32 = 1.4;
/// The aurora on a face is worked out on a grid of this many squares each way.
const AURORA: usize = 24;

/// Draws a [`Score`]'s frames, keeping its buffers from one to the next.
#[derive(Debug, Clone, Default)]
pub struct Brush {
    light: Rgba,
    bloom: Bloom,
    wave: Vec<[u8; 4]>,
    table: Vec<Light>,
    aurora: Vec<[f32; 4]>,
}

/// `exp(-(x / width)^2)`.
fn bell(x: f32, width: f32) -> f32 {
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

/// What the pulse itself puts on a place it meets at `met`, at `t`.
fn wave(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    let colour = hue_at(met);
    let mut out = [0.0; 4];
    // The pulse is met over the furthest place a little later than the clock says it is done.
    if calm {
        if age > -0.3 {
            let level = 0.34 * ramp(-0.3, 0.1, age) * (-age.max(0.0) / 0.7).exp();
            out = light::tint(colour, level, 0.0);
        }
    } else if age > -4.0 * FRONT && age < 3.5 {
        out = light::tint([0.75, 1.0, 1.0], bell(age, FRONT), 0.85);
        if age > 0.0 {
            out = sum(out, light::tint(colour, 0.42 * (-age / BODY).exp(), 0.12));
            let violet = [0.42, 0.18, 1.0];
            out = sum(
                out,
                light::tint(violet, 0.15 * (-age / AFTERGLOW).exp(), 0.0),
            );
            for k in 1..=ECHOES {
                let k = f32::from(k);
                let level = 0.42 * 0.62f32.powf(k - 1.0) * bell(age - k * ECHO, ECHO_WIDTH);
                out = sum(out, light::tint(colour, level, 0.1));
            }
        }
    }
    out = scaled(out, breath(met, t));
    let f = (met - PULSE) / (SPREAD - PULSE);
    if (BREATH..FLASH).contains(&t) && !calm {
        // The breath draws a thin line of light back to where the pulse began.
        let front = 1.25 * (1.0 - (t - BREATH) / (FLASH - BREATH - 0.06));
        out = sum(
            out,
            light::tint([0.6, 0.9, 1.0], 0.5 * bell(f - front, 0.012), 0.4),
        );
    }
    let since = t - FLASH;
    if since >= 0.0 {
        let wash = if calm {
            0.05 * flash(since, 0.7, 0.8)
        } else {
            0.13 * flash(since, 0.04, 0.22)
        };
        out = sum(out, light::tint([0.35, 0.3, 1.0], wash, 0.0));
        if !calm && since < 0.8 {
            let front = 1.3 * ease_out(since / 0.8);
            let level = 0.75 * (1.0 - since / 0.8) * bell(f - front, 0.014);
            out = sum(out, light::tint(hue_round(f * 0.8), level, 0.5));
        }
    }
    if t >= MELT && !calm {
        // The rim of what the show comes through.
        let c = cover(met, t);
        let rim = (4.0 * c * (1.0 - c)).powi(2);
        out = sum(out, light::tint([0.5, 0.95, 1.0], 0.35 * rim, 0.2));
    }
    out
}

/// What an edge the pulse meets at `met` shows at `t`, before its own colour sweep.
fn edge(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    if age < 0.0 {
        return [0.0; 4];
    }
    let colour = hue_at(met);
    let back = 1.0 - 0.45 * ramp(LOCK, LOCK + 0.8, t);
    let ring = (0.34 + 0.56 * (-age / 0.9).exp()) * back;
    if calm {
        return scaled(
            light::tint(colour, ring * ramp(0.0, 0.5, age), 0.0),
            breath(met, t),
        );
    }
    let hot = (-age / 0.13).exp();
    scaled(light::tint(colour, ring.max(hot), hot), breath(met, t))
}

/// What a point of the cloud met at `met` shows at `t`.
fn dot(met: f32, t: f32, calm: bool) -> Light {
    let age = t - met;
    if age < 0.0 {
        return [0.0; 4];
    }
    let hot = if calm { 0.0 } else { (-age / 0.12).exp() };
    let rise = if calm { ramp(0.0, 0.5, age) } else { 1.0 };
    let gone = 1.0 - 0.75 * ramp(LOCK + 0.2, LOCK + 1.4, t);
    let settled = (0.16 + 0.5 * (-age / 1.0).exp()) * rise * gone;
    scaled(
        light::tint(hue_at(met), settled.max(hot), hot),
        breath(met, t),
    )
}

/// Draws `line` with a core of `width` pixels and a soft side.
fn stroke(out: &mut Rgba, line: &[Vec2], width: f64, colour: [f32; 3], alpha: f32, white: f32) {
    if alpha <= 0.004 {
        return;
    }
    let reach = width + 3.0;
    for (n, pair) in line.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        // In short pieces, as the box round a long slanting line is mostly empty.
        let pieces = (a.distance(b) / 48.0).ceil().max(1.0) as u32;
        for k in 0..pieces {
            let at = |k: u32| a.lerp(b, f64::from(k) / f64::from(pieces));
            let last = n + 2 == line.len() && k + 1 == pieces;
            light::segment(out, at(k), at(k + 1), reach, last, |d, _| {
                let core = light::disc(d, width / 2.0);
                let side = 0.3 * light::glow(d, width);
                light::tint(colour, alpha * core.max(side), white * core)
            });
        }
    }
}

/// Draws a circle of `radius` with a line `width` wide.
fn circle(out: &mut Rgba, at: Vec2, radius: f64, width: f64, colour: [f32; 3], alpha: f32) {
    if alpha <= 0.004 || radius <= 0.5 {
        return;
    }
    let inner = (radius - 2.5 * width).max(0.0);
    light::radial_add(out, at, radius + 2.5 * width, |d, _| {
        if d < inner {
            return [0.0; 4];
        }
        let k = light::glow(d - radius, width);
        light::tint(colour, alpha * k, 0.3 * k)
    });
}

/// A burst of light at a point: a hot core, a soft halo and a thin streak across.
fn burst(out: &mut Rgba, at: Vec2, scale: f64, colour: [f32; 3], level: f32) {
    if level <= 0.004 {
        return;
    }
    light::radial_add(out, at, 44.0 * scale, |d, _| {
        let core = light::glow(d, 6.0 * scale);
        let halo = 0.45 * light::glow(d, 20.0 * scale);
        light::tint(colour, level * core.max(halo), core)
    });
    let reach = 130.0 * scale * f64::from(level);
    let ends = [Vec2::new(-reach, 0.0), Vec2::new(reach, 0.0)].map(|o| at + o);
    light::segment(out, ends[0], ends[1], 2.5 * scale, true, |d, u| {
        let along = (1.0 - (2.0 * u - 1.0).abs()) as f32;
        let k = light::glow(d, 1.1 * scale) * along * along;
        light::tint(colour, level * 0.8 * k, 0.6)
    });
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
        light::begin(&mut self.light, part.size.0, part.size.1);
        self.lay_wave(part, t, score.calm);
        self.lay_dots(part, t, score.calm);
        self.lay_edges(part, t, score.calm);
        for lock in &part.locks {
            self.lay_face(part, lock, t, score.calm);
        }
        for lock in &part.locks {
            lay_lock(&mut self.light, part, lock, t, score.calm);
        }
        lay_start(&mut self.light, part, t, score.calm);
        lay_lamps(&mut self.light, part, t, score.calm);
        self.bloom.finish(&mut self.light, 0.9);
        compose(part, &self.light, t, out);
    }

    /// Fills the frame with the pulse.
    fn lay_wave(&mut self, part: &Part, t: f32, calm: bool) {
        self.wave.clear();
        self.wave.extend(
            (0..TICKS).map(|i| {
                wave(time_of(i), t, calm).map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            }),
        );
        for (px, met) in self.light.data.chunks_exact_mut(4).zip(&part.met) {
            px.copy_from_slice(&self.wave[usize::from(*met)]);
        }
    }

    fn lay_dots(&mut self, part: &Part, t: f32, calm: bool) {
        self.table.clear();
        self.table
            .extend((0..TICKS).map(|i| dot(time_of(i), t, calm)));
        for d in &part.dots {
            let lit = self.table[usize::from(d.met)];
            if lit[3] <= 0.01 {
                continue;
            }
            let turn = std::f32::consts::TAU * (d.phase + t * (0.25 + 0.35 * d.phase));
            let twinkle = if calm { 0.8 } else { 0.72 + 0.28 * turn.sin() };
            // What stands off the wall is nearer: its points are brighter and bigger.
            let level = twinkle * (0.6 + 0.8 * d.relief.min(0.8)) * (0.55 + 0.45 * d.phase);
            let (x, y) = (i64::from(d.x), i64::from(d.y));
            light::add(&mut self.light, x, y, scaled(lit, level.min(1.0)));
            if d.relief > 0.2 || d.phase > 0.8 {
                let side = scaled(lit, 0.38 * level.min(1.0));
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    light::add(&mut self.light, x + dx, y + dy, side);
                }
            }
        }
    }

    fn lay_edges(&mut self, part: &Part, t: f32, calm: bool) {
        self.table.clear();
        self.table
            .extend((0..TICKS).map(|i| edge(time_of(i), t, calm)));
        let since = t - FLASH;
        let hot = if calm {
            0.25 * flash(since, 0.6, 0.6)
        } else {
            flash(since, 0.03, 0.17)
        };
        let across = 1.0 / part.size.0.max(1) as f32;
        let rings: Vec<(Vec2, f32, f32)> = part
            .lamps
            .iter()
            .filter(|(_, met)| !calm && (0.0..RING).contains(&(t - met)))
            .map(|(at, met)| {
                let (radius, level) = ring_of(t - met, part);
                (*at, radius as f32, level)
            })
            .collect();
        for px in &part.edges {
            let mut lit = self.table[usize::from(px.met)];
            let (x, y) = (f32::from(px.x), f32::from(px.y));
            if since >= 0.0 {
                let place = x * across;
                let colour = hue_round(place * 0.7 + y * across * 0.3 + since * 0.55);
                let level = 0.42 + 0.25 * (-since / 0.7).exp();
                lit = light::tint(colour, level.max(hot), hot);
            } else if !calm && lit[3] > 0.0 {
                // Light keeps running along the edge that rings.
                let run = ((x + y * 1.3) * 0.045 - t * 5.0).sin();
                lit = scaled(lit, 0.84 + 0.16 * run);
            }
            for (at, radius, level) in &rings {
                let off = (x - at.x as f32).hypot(y - at.y as f32) - radius;
                if off.abs() < 24.0 {
                    lit = sum(
                        lit,
                        light::tint([0.8, 1.0, 1.0], level * bell(off, 9.0), 0.7),
                    );
                }
            }
            if lit[3] > 0.004 {
                let lit = scaled(lit, px.level);
                light::add(&mut self.light, i64::from(px.x), i64::from(px.y), lit);
            }
        }
    }

    /// The grid that lies on a locked face, and the slow light that fills it at the finish.
    fn lay_face(&mut self, part: &Part, lock: &Lock, t: f32, calm: bool) {
        let age = t - lock.at;
        if age < 0.2 || lock.face.is_empty() {
            return;
        }
        let wall = lock.line.is_empty();
        let swept = ramp(0.2, if wall { 1.5 } else { 0.95 }, age) * 1.15;
        let filled = ramp(FLASH + 0.05, FLASH + 0.6, t) * if wall { 0.6 } else { 1.0 };
        if filled > 0.0 {
            self.make_aurora(lock, t);
        }
        let settle = 1.0 - 0.35 * ramp(1.2, 2.2, age);
        let width = part.size.0 as usize;
        for px in &lock.face {
            let i = px.i as usize;
            let met = time_of(usize::from(part.met[i]));
            let (u, v) = (f32::from(px.u) / 255.0, f32::from(px.v) / 255.0);
            // Over a surface the grid runs from its top down, over the wall out from the pulse.
            let along = if wall {
                ((met - PULSE) / (SPREAD - PULSE)).clamp(0.0, 1.1)
            } else {
                v
            };
            if along > swept {
                continue;
            }
            let k = breath(met, t);
            let edge = if calm {
                0.0
            } else {
                bell(along - swept, 0.035)
            };
            let colour = hue_at(met);
            let line = f32::from(px.line) / 255.0;
            let level = (0.045 + 0.36 * line) * settle + 0.5 * edge;
            let mut lit = light::tint(colour, level * k * (1.0 - 0.5 * filled), 0.25 * edge);
            if filled > 0.0 {
                lit = sum(lit, scaled(self.aurora_at(u, v), filled));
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
                let level = 0.10 + 0.42 * curtain * curtain;
                self.aurora
                    .push(light::tint(hue_round(tone + t * 0.05), level, 0.0));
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
fn ring_of(age: f32, part: &Part) -> (f64, f32) {
    let k = age / RING;
    let scale = f64::from(part.size.1) / 540.0;
    let radius = (12.0 + 230.0 * f64::from(ease_out(k))) * scale;
    (radius, 0.85 * (1.0 - k).max(0.0).powf(1.4))
}

/// A surface locking on: its brackets, the run round its outline and its name.
fn lay_lock(out: &mut Rgba, part: &Part, lock: &Lock, t: f32, calm: bool) {
    let age = t - lock.at;
    if age < 0.0 || lock.line.len() < 2 {
        return;
    }
    let scale = f64::from(part.size.1) / 540.0;
    let k = breath(part.met_near(lock.middle), t);
    let finish = if calm {
        0.0
    } else {
        flash(t - FLASH, 0.03, 0.22)
    };
    let snap = if calm {
        0.0
    } else {
        flash(age - 0.24, 0.02, 0.16)
    };
    let flown = if calm { 1.0 } else { ease_out(age / 0.26) };
    let there = ramp(0.0, if calm { 0.6 } else { 0.14 }, age);
    let away = 1.0 + 0.9 * f64::from(1.0 - flown);
    for bracket in &lock.brackets {
        let at: Vec<Vec2> = bracket
            .iter()
            .map(|p| lock.middle + (*p - lock.middle) * away)
            .collect();
        let hot = snap.max(finish);
        stroke(out, &at, 2.4 * scale, SIGNAL, there * k, hot);
    }
    let total = lock::length(&lock.line, lock.closed);
    let run = f64::from(ramp(0.24, 0.86, age)) * total;
    let done = lock::part(&lock.line, lock.closed, 0.0, run);
    let level = (0.42 * k + 0.5 * finish).min(1.0);
    stroke(out, &done, 1.3 * scale, SIGNAL, level, finish);
    if !calm && run > 0.0 && run < total {
        let tail = (total * 0.16).min(120.0 * scale);
        for n in 0..5u8 {
            let bit = |n: u8| run - tail + tail * f64::from(n) / 5.0;
            let from = bit(n).max(0.0);
            let piece = lock::part(&lock.line, lock.closed, from, bit(n + 1).max(from + 0.1));
            let level = (f32::from(n) + 1.0) / 5.0;
            stroke(out, &piece, 2.2 * scale, SIGNAL, level * level, level);
        }
    }
    lay_label(out, lock, age, k);
}

/// The name of a locked surface, typed out.
fn lay_label(out: &mut Rgba, lock: &Lock, age: f32, level: f32) {
    let Some((text, at)) = &lock.label else {
        return;
    };
    let typed = (ramp_even(0.5, 1.0, age) * text.width as f32) as u32;
    if typed == 0 {
        return;
    }
    let mut put = |x: u32, y: u32, k: f32| {
        let lit = light::tint(SIGNAL, 0.85 * k * level, 0.35);
        light::blend(out, at.0 + i64::from(x), at.1 + i64::from(y), lit);
    };
    for y in 0..text.height {
        for x in 0..typed.min(text.width) {
            let k = f32::from(text.get(x, y)) / 255.0;
            if k > 0.0 {
                put(x, y, k);
            }
        }
        if typed < text.width && y > 0 && y + 1 < text.height {
            put(typed, y, 1.0);
            put(typed + 1, y, 1.0);
        }
    }
}

/// From 0 to 1 at an even pace.
fn ramp_even(from: f32, to: f32, t: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// The point of light the pulse starts from: light gathers into it, and it bursts.
fn lay_start(out: &mut Rgba, part: &Part, t: f32, calm: bool) {
    let Some(at) = part.from else {
        return;
    };
    let scale = f64::from(part.size.1) / 540.0;
    let wakes = ramp_even(WAKE, PULSE, t);
    if t < PULSE && wakes > 0.0 {
        let level = ease_in(wakes) * 0.7 + 0.3 * wakes;
        light::radial_add(out, at, 40.0 * scale, |d, _| {
            let core = light::glow(d, (1.5 + 3.0 * f64::from(level)) * scale);
            let halo = 0.3 * light::glow(d, 14.0 * scale);
            light::tint(hue(0.0), level * core.max(halo), core)
        });
        if !calm {
            for lag in [0.0, 0.22] {
                let k = ramp_even(lag, 1.0, wakes);
                let radius = f64::from(1.0 - ease_in(k)) * 85.0 * scale;
                circle(
                    out,
                    at,
                    radius,
                    1.2 * scale,
                    hue(0.1),
                    0.55 * k * (1.0 - k) * 4.0,
                );
            }
        }
    } else if !calm {
        burst(out, at, scale * 1.3, hue(0.0), flash(t - PULSE, 0.0, 0.18));
        burst(out, at, scale * 1.3, hue(0.3), flash(t - FLASH, 0.03, 0.2));
    }
}

/// The lamps in the picture: a flare as the pulse meets each and the ring each sends back.
fn lay_lamps(out: &mut Rgba, part: &Part, t: f32, calm: bool) {
    let scale = f64::from(part.size.1) / 540.0;
    for (at, met) in &part.lamps {
        let age = t - met;
        if age < 0.0 {
            continue;
        }
        let colour = hue_at(*met);
        let ends = 1.0 - ramp(MELT, MELT + 0.5, t);
        let held = if calm { ramp(0.0, 0.6, age) } else { 1.0 };
        circle(
            out,
            *at,
            13.0 * scale,
            1.3 * scale,
            colour,
            0.6 * held * ends * breath(*met, t),
        );
        if calm {
            continue;
        }
        burst(out, *at, scale, colour, flash(age, 0.0, 0.24));
        burst(out, *at, scale, colour, 0.9 * flash(t - FLASH, 0.03, 0.22));
        for lag in [0.0, 0.16] {
            if (lag..RING).contains(&age) {
                let (radius, level) = ring_of(age - lag, part);
                let level = level * (1.0 - 1.8 * lag);
                circle(out, *at, radius, 1.8 * scale, colour, level);
            }
        }
    }
}

/// Puts the light over the dark that covers the show, with none near the border of the reach.
fn compose(part: &Part, lit: &Rgba, t: f32, out: &mut Rgba) {
    let covers: Vec<u32> = (0..TICKS)
        .map(|i| (cover(time_of(i), t) * 255.0 + 0.5) as u32)
        .collect();
    let dims = if t < MELT { 0 } else { 1 };
    let pixels = out.data.chunks_exact_mut(4).zip(lit.data.chunks_exact(4));
    for ((dst, src), (met, keep)) in pixels.zip(part.met.iter().zip(&part.keep)) {
        let covered = covers[usize::from(*met)];
        let mut a = u32::from(src[3]) * u32::from(*keep) / 255;
        if dims == 1 {
            // The light goes with the dark it stood on; its rim goes last.
            a = a * covered.max(1) / 255;
        }
        if a > 0 {
            for c in 0..3 {
                dst[c] = (u32::from(src[c]) * a / 255) as u8;
            }
        }
        dst[3] = covered.max(a) as u8;
    }
}
