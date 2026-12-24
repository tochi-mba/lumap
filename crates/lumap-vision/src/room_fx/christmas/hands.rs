//! What the people in the room do: a controller is a light of its own colour where it stands,
//! and a pull of its trigger hangs a bauble there that stays all evening.

use super::super::fx_kit::overshoot;
use super::super::{Lamp, Lamps, MAX_LAMPS};
use super::canvas::{scaled, Canvas, Rgb};
use super::decor::{bauble, bulb, glint, stroke, Shine, SHINES};
use super::plan::{Bulb, P2};
use super::tree::nearest;
use std::f32::consts::TAU;
use std::f64::consts::TAU as TAU_64;

/// The most baubles people have hung: the next takes the place of the first.
pub(super) const MOST_HUNG: usize = 24;
/// Bulbs in the wreath round a controller.
const RING: u32 = 10;
/// The colour of a controller whose light bar is dark.
const GOLD: Rgb = [1.0, 0.70, 0.28];

/// A bauble somebody hung.
#[derive(Debug, Clone, Copy)]
struct Hung {
    at: P2,
    c: Rgb,
    since: f32,
    sees: [usize; SHINES],
}

/// The baubles people have hung, and whose trigger is down.
#[derive(Debug, Clone)]
pub(super) struct Hands {
    hung: Vec<Hung>,
    next: usize,
    down: [bool; MAX_LAMPS],
}

/// The colour a controller gives.
fn colour(l: &Lamp) -> Rgb {
    let c = l
        .rgb
        .map(|v| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) });
    if c[0].max(c[1]).max(c[2]) < 0.1 {
        GOLD
    } else {
        c
    }
}

impl Hands {
    pub(super) fn new() -> Self {
        Self {
            hung: Vec::with_capacity(MOST_HUNG),
            next: 0,
            down: [false; MAX_LAMPS],
        }
    }

    /// Moves it on by `dt` seconds and hangs a bauble for each trigger pulled just now, among
    /// the lights `bulbs`. Calls `pulled` with where each was.
    pub(super) fn step(
        &mut self,
        dt: f32,
        lamps: &Lamps,
        bulbs: &[Bulb],
        u: f32,
        mut pulled: impl FnMut(P2),
    ) {
        for h in &mut self.hung {
            h.since += dt;
        }
        for l in lamps.iter() {
            let who = usize::from(l.number) % MAX_LAMPS;
            let now = l.trigger > if self.down[who] { 0.3 } else { 0.8 };
            if now && !self.down[who] {
                self.hang(l.pos, colour(l), bulbs, u);
                pulled(l.pos);
            }
            self.down[who] = now;
        }
    }

    /// Hangs one at `at`; on top of another it takes its place.
    fn hang(&mut self, at: P2, c: Rgb, bulbs: &[Bulb], u: f32) {
        let new = Hung {
            at,
            c,
            since: 0.0,
            sees: nearest(bulbs.iter().map(|b| b.at), at),
        };
        let near = |h: &Hung| (h.at[0] - at[0]).hypot(h.at[1] - at[1]) < 13.0 * u;
        if let Some(h) = self.hung.iter_mut().find(|h| near(h)) {
            *h = new;
        } else if self.hung.len() < MOST_HUNG {
            self.hung.push(new);
        } else {
            self.hung[self.next] = new;
            self.next = (self.next + 1) % MOST_HUNG;
        }
    }

    /// Lights the wall round the controllers and what they hung.
    pub(super) fn glow(&self, on: &mut Canvas, lamps: &Lamps, own: f32) {
        let u = on.u;
        for l in lamps.iter() {
            let c = colour(l);
            on.glow(l.pos, c, 0.26, 24.0 * u);
            on.glow(l.pos, c, 0.018, 52.0 * u);
        }
        for h in &self.hung {
            let fresh = 0.5 * (-h.since / 0.6).exp();
            on.glow(h.at, h.c, (0.13 + fresh) * own, 18.0 * u);
        }
    }

    /// Draws the baubles, each on a thread, by the light of the bulbs round it; `light` gives
    /// a bulb's.
    pub(super) fn baubles(
        &self,
        on: &mut Canvas,
        bulbs: &[Bulb],
        light: impl Fn(usize) -> Rgb,
        own: f32,
    ) {
        let u = on.u;
        for h in &self.hung {
            let swing = 0.24 * (-h.since / 1.8).exp() * (h.since * 5.0).sin();
            // It hangs under where the controller was, so it shows beside one that stays.
            let thread = 26.0 * u;
            let top = h.at;
            let at = [top[0] + thread * swing.sin(), top[1] + thread * swing.cos()];
            let r = 6.2 * u * overshoot(h.since / 0.45).max(0.05);
            stroke(on, (top, at), 0.3 * u, scaled(h.c, 0.16 * own), &|_| true);
            let mut shines = [Shine::default(); SHINES];
            for (s, i) in shines.iter_mut().zip(h.sees) {
                if let Some(b) = bulbs.get(i) {
                    s.at = [b.at[0], b.at[1], 4.0 * u];
                    s.light = light(i);
                }
            }
            // Whoever hung it left a light with it: it shows far from any string.
            shines[SHINES - 1] = Shine {
                at: [at[0] - 9.0 * u, at[1] + 7.0 * u, 12.0 * u],
                light: scaled([1.0, 0.86, 0.66], 1.1 * own),
            };
            bauble(on, [at[0], at[1], 0.0], r, h.c, &shines, own);
        }
    }

    /// Draws the controllers: a small bright light in a wreath of little bulbs, of its colour
    /// and gold in turn, that turns slowly and opens when the trigger is pulled.
    pub(super) fn lamps(on: &mut Canvas, lamps: &Lamps, t: f64) {
        let u = on.u;
        for l in lamps.iter() {
            let c = colour(l);
            let pull = l.trigger.clamp(0.0, 1.0);
            bulb(on, l.pos, c, 0.9, 1.15);
            glint(on, l.pos, c, 0.4 + 0.3 * pull, (11.0 + 12.0 * pull) * u);
            let r = (13.0 + 9.0 * pull) * u;
            for k in 0..RING {
                let turn = TAU * k as f32 / RING as f32 + (t * 0.35).rem_euclid(TAU_64) as f32;
                let at = [l.pos[0] + r * turn.cos(), l.pos[1] + r * turn.sin()];
                let twinkles = (t * 1.7 + f64::from(k) * 2.1).sin() as f32;
                let much = 0.62 + 0.22 * twinkles + 0.4 * pull;
                bulb(on, at, if k % 2 == 0 { c } else { GOLD }, much, 0.72);
            }
        }
    }

    /// How many hang there.
    #[cfg(test)]
    pub(super) fn hung(&self) -> usize {
        self.hung.len()
    }

    pub(super) fn capacity(&self) -> usize {
        self.hung.capacity()
    }
}
