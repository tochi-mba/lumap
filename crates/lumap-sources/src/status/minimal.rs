//! The minimal style: a thick ring gauge round a clean line icon, one stroke width throughout.

use super::canvas::{Canvas, Ink};
use super::motion::{phase, wave, Moment, Palette};
use super::orb::bolt;
use super::state::State;
use super::{Item, Thing};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The gauge's radius and width, and the icons' stroke, as shares of the side.
const RADIUS: f32 = 0.4;
const GAUGE: f32 = 0.07;
const STROKE: f32 = 0.026;

/// Draws `item`'s icon, side `s` centred on `(cx, cy)`.
pub fn icon(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let k = m.intensity();
    let tone = p.tone(m.state);
    let (r, w) = (s * RADIUS, s * GAUGE);
    let top = -FRAC_PI_2;
    // The track: whole, or dashed when nothing is known.
    if m.state.is_dark() {
        let dashes = 30;
        let step = TAU / dashes as f32;
        for i in 0..dashes {
            let ink = Ink::new(p.dim, 0.35 * k);
            c.arc(cx, cy, r, w * 0.45, top + i as f32 * step, step * 0.35, ink);
        }
    } else {
        c.ring(cx, cy, r, w, Ink::new(p.dim, 0.45));
    }
    if item.percent.is_some() && !m.state.is_dark() {
        let level = item.level().max(0.02);
        let sweep = level * TAU;
        let ink = Ink::new(tone, 0.92 * k).glow(0.25, s * 0.05);
        c.arc(cx, cy, r, w, top, sweep, ink);
        if m.state == State::Charging {
            // A comet runs up the gauge to the charge, over and over.
            let ph = phase(m.t, 1.5);
            let a = top + ph * sweep;
            let ink = Ink::new([1.0; 3], 0.85 * (PI * ph).sin()).glow(0.7, s * 0.07);
            c.disc(cx + r * a.cos(), cy + r * a.sin(), w * 0.42, ink);
        }
        if m.state == State::Full {
            let ink = Ink::new(p.full, 0.08 + 0.07 * wave(m.t, 6.0)).glow(0.8, s * 0.1);
            c.ring(cx, cy, r, w * 1.3, ink);
        }
    }
    let line = if m.state.is_dark() { p.dim } else { p.base };
    let ink = Ink::new(
        line,
        (if m.state.is_dark() { 0.8 * k } else { 0.92 }) * m.gain,
    );
    let st = s * STROKE;
    match item.thing {
        Thing::Laptop => {
            c.rounded_outline(cx, cy - s * 0.03, s * 0.13, s * 0.085, s * 0.018, st, ink);
            c.line(
                (cx - s * 0.175, cy + s * 0.095),
                (cx + s * 0.175, cy + s * 0.095),
                st,
                ink,
            );
            if m.state == State::Charging {
                let glow = Ink::new(p.accent, 0.6 + 0.35 * wave(m.t, 1.5)).glow(0.4, s * 0.04);
                bolt(c, (cx, cy - s * 0.03), s * 0.12, glow);
            }
        }
        Thing::Wifi => {
            let (bx, by) = (cx, cy + s * 0.1);
            let lit = match m.state {
                State::Strong => 3,
                State::Fine => 2,
                State::Weak => 1,
                _ => 0,
            };
            for i in 0..3 {
                let rr = s * (0.075 + 0.065 * i as f32);
                let on = i < lit;
                let shake = if m.state == State::Weak { k } else { 1.0 };
                let a = if on {
                    ink.alpha * shake
                } else {
                    0.25 * ink.alpha
                };
                let col = if on { line } else { p.dim };
                c.arc(bx, by, rr, st, -PI * 0.75, PI * 0.5, Ink::new(col, a));
            }
            c.disc(bx, by, st * 0.9, ink);
        }
        Thing::Phone => {
            c.rounded_outline(cx, cy, s * 0.085, s * 0.15, s * 0.03, st, ink);
            c.disc(cx, cy + s * 0.105, st * 0.55, ink);
            if m.state == State::Charging {
                let glow = Ink::new(p.accent, 0.6 + 0.35 * wave(m.t, 1.5)).glow(0.4, s * 0.04);
                bolt(c, (cx, cy - s * 0.015), s * 0.12, glow);
            }
        }
    }
    marks(c, p, m, (cx, cy, s));
}

/// The slash across a dark item and the red ring round a critical one.
fn marks(c: &mut Canvas, p: &Palette, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let k = m.intensity();
    let (r, w, st) = (s * RADIUS, s * GAUGE, s * STROKE);
    if matches!(m.state, State::Offline | State::NotLinked) {
        let slash = Ink::new(
            if m.state == State::Offline {
                p.low
            } else {
                p.dim
            },
            0.7 * k,
        );
        c.line(
            (cx - s * 0.17, cy + s * 0.17),
            (cx + s * 0.17, cy - s * 0.17),
            st,
            slash,
        );
    }
    if m.state == State::Critical {
        let ink = Ink::new(p.critical, 0.3 * k).glow(0.8, s * 0.08);
        c.ring(cx, cy, r + w, s * 0.008, ink);
    }
}
