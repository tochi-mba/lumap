//! What is drawn as lines and points over the room: the light that runs from one thing to the
//! next, the brackets and outlines of what locked on, the words, where the pulse starts, and
//! the lamps.

use super::lock::{self, Label, Lock};
use super::paint::{ring_of, RING};
use super::space::STEPS;
use super::{breath, flash, hue, hue_at, ramp, woken_at, Part, BREATH, FLASH, MELT, PULSE, WAKE};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fx::fx_kit::{ease_in, ease_out};
use lumap_core::geom::Vec2;

/// The colour things lock on in: lumap's own signal.
const SIGNAL: [f32; 3] = [0.84, 1.0, 0.25];
/// The colour of the light that runs between them.
const RUNNER: [f32; 3] = [0.3, 0.9, 1.0];
/// How far the light a lamp throws on the wall reaches, in pixels of a picture 540 high.
const POOL: f64 = 190.0;

/// A moment of a part: what everything here is drawn with.
struct Pen<'a> {
    part: &'a Part,
    t: f32,
    calm: bool,
    /// Pixels to one of a picture 540 high.
    scale: f64,
}

/// Lays all of it over `out`.
pub(super) fn lay(out: &mut Rgba, part: &Part, t: f32, calm: bool) {
    let pen = Pen {
        part,
        t,
        calm,
        scale: f64::from(part.size.1) / 540.0,
    };
    for lock in &part.locks {
        pen.way(out, lock);
    }
    for lock in &part.locks {
        pen.lock(out, lock);
    }
    pen.start(out);
    pen.lamps(out);
    for lock in &part.locks {
        if let Some(label) = &lock.label {
            pen.typed(out, label, t - lock.at - 0.35, pen.level(lock.middle));
        }
    }
    pen.count(out);
}

/// Draws `line` with a core of `width` pixels and a soft side.
fn stroke(out: &mut Rgba, line: &[Vec2], width: f64, colour: [f32; 3], alpha: f32, white: f32) {
    if alpha <= 0.004 {
        return;
    }
    let reach = 2.2 * width + 3.0;
    for (n, pair) in line.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        // In short pieces, as the box round a long slanting line is mostly empty.
        let pieces = (a.distance(b) / 48.0).ceil().max(1.0) as u32;
        for k in 0..pieces {
            let at = |k: u32| a.lerp(b, f64::from(k) / f64::from(pieces));
            let last = n + 2 == line.len() && k + 1 == pieces;
            light::segment(out, at(k), at(k + 1), reach, last, |d, _| {
                let core = light::disc(d, width / 2.0);
                let side = 0.42 * light::glow(d, 1.4 * width);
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
        light::tint(colour, alpha * k, 0.4 * k)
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

/// From 0 to 1 at an even pace.
fn even(from: f32, to: f32, t: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

impl Pen<'_> {
    /// Which pixel `p` is on, kept inside the picture.
    fn pixel(&self, p: Vec2) -> usize {
        let (w, h) = self.part.size;
        let on = |v: f64, n: u32| (v.max(0.0) as u32).min(n.saturating_sub(1)) as usize;
        on(p.y, h) * w as usize + on(p.x, w)
    }

    /// When the finish reaches `p`.
    fn wakes(&self, p: Vec2) -> f32 {
        let away = self.part.space.away.get(self.pixel(p)).copied();
        woken_at(f32::from(away.unwrap_or(0)) / (STEPS - 1) as f32)
    }

    /// How much light what lies at `p` has: less while the room holds its breath.
    fn level(&self, p: Vec2) -> f32 {
        if self.t >= FLASH && !self.calm && self.t < self.wakes(p) {
            return 0.14;
        }
        breath(self.part.met_near(p), self.t)
    }

    /// The flash of the finish at `p`.
    fn finish(&self, p: Vec2) -> f32 {
        if self.calm || self.t < FLASH {
            0.0
        } else {
            flash(self.t - self.wakes(p), 0.02, 0.26)
        }
    }

    /// A light that runs along `line`: its head at `head` pixels along, its tail behind.
    fn comet(&self, out: &mut Rgba, line: &[Vec2], closed: bool, head: f64, tail: f64, k: f32) {
        const PIECES: u8 = 6;
        for n in 0..PIECES {
            let bit = |n: u8| head - tail + tail * f64::from(n) / f64::from(PIECES);
            let (from, to) = (bit(n), bit(n + 1));
            let from = if closed { from } else { from.max(0.0) };
            let piece = lock::part(line, closed, from, to);
            let level = (f32::from(n) + 1.0) / f32::from(PIECES);
            let width = (1.4 + 1.8 * f64::from(level)) * self.scale;
            stroke(out, &piece, width, RUNNER, level * level * k, level);
        }
        let tip = lock::part(line, closed, head - 0.5, head);
        if let Some(at) = tip.last() {
            light::radial_add(out, *at, 16.0 * self.scale, |d, _| {
                let core = light::glow(d, 3.2 * self.scale);
                let halo = 0.4 * light::glow(d, 8.0 * self.scale);
                light::tint(RUNNER, k * core.max(halo), core)
            });
        }
    }

    /// The way the light takes to `lock`: a light that runs along it and arrives as it locks,
    /// and then a line that joins the two.
    fn way(&self, out: &mut Rgba, lock: &Lock) {
        let total = lock::length(&lock.path, false);
        if total < 4.0 || self.t < lock.sets_off {
            return;
        }
        let k = self.level(lock.middle);
        let gone = even(lock.sets_off, lock.at, self.t);
        let head = total
            * f64::from(if self.calm {
                1.0
            } else {
                ease_in(gone).max(gone * 0.6)
            });
        let there = if self.calm {
            ramp(0.0, 0.8, self.t - lock.at)
        } else {
            1.0
        };
        let behind = lock::part(&lock.path, false, 0.0, head);
        let finish = self.finish(lock.middle);
        let level = (0.34 * k + 0.6 * finish).min(1.0) * there;
        stroke(out, &behind, 1.2 * self.scale, RUNNER, level, 0.8 * finish);
        if self.calm {
            return;
        }
        if gone < 1.0 {
            let tail = (total * 0.5).min(170.0 * self.scale);
            self.comet(out, &lock.path, false, head, tail, 1.0);
        } else {
            let turn = f64::from(((self.t - lock.at) / 1.3).fract());
            self.comet(
                out,
                &lock.path,
                false,
                turn * total,
                34.0 * self.scale,
                0.8 * k,
            );
        }
    }

    /// A surface locking on: its brackets, its outline drawing from where the light arrived,
    /// and a light that goes on round it.
    fn lock(&self, out: &mut Rgba, lock: &Lock) {
        let age = self.t - lock.at;
        if age < 0.0 || lock.line.len() < 2 {
            return;
        }
        let k = self.level(lock.middle);
        let finish = self.finish(lock.middle);
        let (flown, there, snap) = if self.calm {
            (1.0, ramp(0.0, 0.6, age), 0.0)
        } else {
            let snap = flash(age - 0.2, 0.02, 0.2);
            (ease_out(even(0.0, 0.22, age)), ramp(0.0, 0.1, age), snap)
        };
        let away = 46.0 * self.scale * f64::from(1.0 - flown);
        for bracket in &lock.brackets {
            // Each comes in from outside, the same way for a small thing and a long one.
            let out_by = bracket.get(bracket.len() / 2).map_or(Vec2::ZERO, |p| {
                let way = *p - lock.middle;
                way * (away / way.length().max(1.0))
            });
            let at: Vec<Vec2> = bracket.iter().map(|p| *p + out_by).collect();
            let hot = snap.max(finish).max(0.25);
            stroke(
                out,
                &at,
                (3.2 * self.scale).max(1.8),
                SIGNAL,
                there * k.max(finish),
                hot,
            );
        }
        let total = lock::length(&lock.line, lock.closed);
        let half = f64::from(ramp(0.05, 0.6, age)) * total / 2.0;
        let (from, to) = if lock.closed {
            (lock.entry - half, lock.entry + half)
        } else {
            (lock.entry - 2.0 * half, lock.entry + 2.0 * half)
        };
        let done = lock::part(&lock.line, lock.closed, from, to);
        let level = (0.62 * k + 0.5 * finish).min(1.0);
        let white = finish.max(0.7 * snap);
        stroke(out, &done, 1.7 * self.scale, SIGNAL, level, white);
        if self.calm || !lock.closed {
            return;
        }
        let tail = (total * 0.14).min(110.0 * self.scale);
        if age < 0.6 {
            self.comet(out, &lock.line, true, to, tail, 1.0);
        } else {
            let on = lock.entry + total * f64::from((age - 0.6) / 1.9 + 0.5);
            self.comet(out, &lock.line, true, on, tail, 0.8 * k);
        }
    }

    /// Words, typed out from `age` 0 on.
    fn typed(&self, out: &mut Rgba, (text, at): &Label, age: f32, level: f32) {
        let share = if self.calm { 1.0 } else { even(0.0, 0.4, age) };
        let typed = (share * text.width as f32) as u32;
        if age <= 0.0 || typed == 0 {
            return;
        }
        let level = level * if self.calm { ramp(0.0, 0.6, age) } else { 1.0 };
        let mut put = |x: u32, y: u32, k: f32| {
            let lit = light::tint(SIGNAL, k * level, 0.55);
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

    /// How many things have locked on so far.
    fn count(&self, out: &mut Rgba) {
        let locked = self.part.locks.iter().filter(|l| l.at <= self.t);
        let Some(last) = locked.clone().map(|l| l.at).reduce(f32::max) else {
            return;
        };
        let Some(label) = self.part.count.get(locked.count() - 1) else {
            return;
        };
        let held = if (BREATH..FLASH).contains(&self.t) {
            0.4
        } else {
            1.0
        };
        // It brightens with every step up.
        let step = flash(self.t - last, 0.0, 0.2);
        self.typed(out, label, 1.0, (0.78 + 0.22 * step) * held);
    }

    /// The point of light the pulse starts from: light gathers into it, and it bursts.
    fn start(&self, out: &mut Rgba) {
        let Some(at) = self.part.from else {
            return;
        };
        let (t, scale) = (self.t, self.scale);
        let wakes = even(WAKE, PULSE, t);
        if t < PULSE && wakes > 0.0 {
            let level = ease_in(wakes) * 0.7 + 0.3 * wakes;
            light::radial_add(out, at, 60.0 * scale, |d, _| {
                let core = light::glow(d, (2.0 + 5.0 * f64::from(level)) * scale);
                let halo = 0.4 * light::glow(d, 22.0 * scale);
                light::tint(hue(0.0), level * core.max(halo), core)
            });
            if !self.calm {
                for lag in [0.0, 0.22, 0.44] {
                    let k = even(lag, 1.0, wakes);
                    let radius = f64::from(1.0 - ease_in(k)) * 150.0 * scale;
                    let level = 0.7 * k * (1.0 - k) * 4.0;
                    circle(out, at, radius, 1.4 * scale, hue(0.1), level);
                }
            }
        } else if !self.calm {
            let first = flash(t - PULSE, 0.0, 0.22);
            burst(out, at, scale * 2.4, hue(0.0), first);
            burst(out, at, scale * 2.6, hue(0.3), flash(t - FLASH, 0.03, 0.24));
        }
    }

    /// The light a lamp throws on the wall round it and on the net that hangs there.
    fn pool(&self, out: &mut Rgba, at: Vec2, colour: [f32; 3], level: f32) {
        if level <= 0.01 {
            return;
        }
        let net = &self.part.space.net;
        let reach = POOL * self.scale;
        light::radial_add(out, at, reach, |d, off| {
            let k = light::glow(d, reach * 0.42);
            let knot = net
                .get(self.pixel(at + off))
                .map_or(0.0, |n| f32::from(*n) / 255.0);
            let near = light::glow(d, reach * 0.16);
            light::tint(
                colour,
                level * k * (0.34 + 0.66 * knot),
                0.5 * near + 0.3 * knot,
            )
        });
    }

    /// The lamps in the picture: each floods the wall round it as the pulse meets it, sends
    /// its own rings back, keeps a pool of its colour, and goes off with the finish.
    fn lamps(&self, out: &mut Rgba) {
        let (t, scale) = (self.t, self.scale);
        for (at, met) in &self.part.lamps {
            let age = t - met;
            if age < 0.0 {
                continue;
            }
            let colour = hue_at(*met);
            let held = if self.calm { ramp(0.0, 0.6, age) } else { 1.0 };
            let level = held * breath(*met, t);
            let slow = 0.85 + 0.15 * (t * 2.2 + met * 5.0).sin();
            self.pool(
                out,
                *at,
                colour,
                0.4 * level * if self.calm { 1.0 } else { slow },
            );
            circle(out, *at, 13.0 * scale, 1.5 * scale, colour, 0.7 * level);
            if self.calm || t >= MELT {
                continue;
            }
            let wakes = flash(age, 0.0, 0.34);
            let ends = flash(t - FLASH, 0.03, 0.3);
            self.pool(out, *at, colour, wakes.max(ends));
            burst(out, *at, 2.3 * scale, colour, wakes);
            burst(out, *at, 2.3 * scale, colour, ends);
            if *met < PULSE + 0.05 {
                // The pulse is its ring.
                continue;
            }
            for lag in [0.0, 0.16] {
                if (lag..RING).contains(&age) {
                    let (radius, level) = ring_of(age - lag, self.part);
                    let level = level * (1.0 - 1.8 * lag);
                    circle(out, *at, radius, 2.2 * scale, colour, level);
                }
            }
        }
    }
}
