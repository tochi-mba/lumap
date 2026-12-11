//! The neon style: glowing tube outlines with a hot core, that flicker as they change state.

use super::canvas::{mix, Canvas, Ink, Rgb};
use super::motion::{phase, wave, Moment, Palette};
use super::orb::bolt_points;
use super::state::State;
use super::{Item, Thing};
use std::f32::consts::PI;

/// The tube's width, as a share of the side.
const TUBE: f32 = 0.032;

/// A tube's glass and its hot core.
fn tube(color: Rgb, alpha: f32, s: f32) -> (Ink, Ink) {
    (
        Ink::new(color, 0.75 * alpha).glow(0.55, s * 0.1),
        Ink::new(mix(color, [1.0; 3], 0.55), 0.55 * alpha),
    )
}

/// The colour an item's tubes take: their own, or the warning's.
fn tube_tone(p: &Palette, state: State) -> Rgb {
    match state {
        State::Low | State::Critical => p.tone(state),
        s if s.is_dark() => p.dim,
        _ => p.base,
    }
}

/// Draws `item`'s icon, side `s` centred on `(cx, cy)`.
pub fn icon(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, at: (f32, f32, f32)) {
    match item.thing {
        Thing::Laptop => battery(c, p, item, m, at),
        Thing::Wifi => wifi(c, p, m, at),
        Thing::Phone => phone(c, p, item, m, at),
    }
    let (cx, cy, s) = at;
    if matches!(m.state, State::Offline | State::NotLinked) {
        let col = if m.state == State::Offline {
            p.low
        } else {
            p.dim
        };
        let (glass, core) = tube(col, 0.8 * m.intensity(), s);
        let (a, b) = ((cx - s * 0.3, cy + s * 0.3), (cx + s * 0.3, cy - s * 0.3));
        c.line(a, b, s * TUBE, glass);
        c.line(a, b, s * TUBE * 0.35, core);
    }
}

/// The battery: a tube outline with four bars inside lit by the charge.
fn battery(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let k = m.intensity();
    let col = tube_tone(p, m.state);
    let (hw, hh, r) = (s * 0.36, s * 0.2, s * 0.06);
    let (glass, core) = tube(col, k.max(0.35), s);
    c.rounded_outline(cx, cy, hw, hh, r, s * TUBE, glass);
    c.rounded_outline(cx, cy, hw, hh, r, s * TUBE * 0.35, core);
    c.rounded(
        cx + hw + s * 0.045,
        cy,
        s * 0.022,
        s * 0.07,
        s * 0.018,
        glass,
    );
    if item.percent.is_none() || m.state.is_dark() {
        return;
    }
    let lit = (item.level() * 4.0).ceil().clamp(1.0, 4.0) as usize;
    // Charging, the bars above the charge light one after another, every third of a second.
    let running = if m.state == State::Charging {
        ((phase(m.t, 2.0) * 6.0).floor() as usize).min(4 - lit)
    } else {
        0
    };
    let fill = if m.state == State::Charging {
        p.accent
    } else {
        col
    };
    for i in 0..4 {
        let x = cx - s * 0.27 + (i as f32 + 0.5) * s * 0.54 / 4.0;
        let (a, b) = ((x, cy - s * 0.09), (x, cy + s * 0.09));
        let strength = if i < lit {
            k
        } else if i < lit + running {
            0.45
        } else {
            0.0
        };
        if strength > 0.0 {
            let (g, h) = tube(fill, strength * m.gain, s);
            c.line(a, b, s * 0.045, g);
            c.line(a, b, s * 0.016, h);
        } else {
            c.line(a, b, s * 0.045, Ink::new(p.dim, 0.15));
        }
    }
    if m.state == State::Charging {
        // A spark running round the tube.
        let (x, y) = round_box(cx, cy, hw, hh, phase(m.t, 2.0));
        c.disc(
            x,
            y,
            s * 0.022,
            Ink::new([1.0; 3], 0.85).glow(0.8, s * 0.07),
        );
    }
    if m.state == State::Full {
        let ink = Ink::new(p.full, 0.06 + 0.06 * wave(m.t, 6.0)).glow(0.8, s * 0.14);
        c.rounded_outline(cx, cy, hw + s * 0.05, hh + s * 0.05, r * 1.6, s * 0.01, ink);
    }
}

/// The point `f` (0 to 1) of the way round a box, clockwise from its top left.
fn round_box(cx: f32, cy: f32, hw: f32, hh: f32, f: f32) -> (f32, f32) {
    let (w, h) = (2.0 * hw, 2.0 * hh);
    let mut d = f.rem_euclid(1.0) * 2.0 * (w + h);
    let (x0, y0) = (cx - hw, cy - hh);
    if d < w {
        return (x0 + d, y0);
    }
    d -= w;
    if d < h {
        return (x0 + w, y0 + d);
    }
    d -= h;
    if d < w {
        return (x0 + w - d, y0 + h);
    }
    (x0, y0 + h - (d - w))
}

/// The Wi-Fi: three tube arcs and a dot.
fn wifi(c: &mut Canvas, p: &Palette, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let k = m.intensity();
    let (bx, by) = (cx, cy + s * 0.26);
    let lit = match m.state {
        State::Strong => 3,
        State::Fine => 2,
        State::Weak => 1,
        _ => 0,
    };
    for i in 0..3 {
        let rr = s * (0.2 + 0.16 * i as f32);
        if i < lit {
            let hum = 0.92 + 0.08 * wave(m.t - i as f32 * 0.2, 2.0);
            let (g, h) = tube(p.base, k * hum * m.gain, s);
            c.arc(bx, by, rr, s * TUBE, -PI * 0.75, PI * 0.5, g);
            c.arc(bx, by, rr, s * TUBE * 0.35, -PI * 0.75, PI * 0.5, h);
        } else {
            let a = if m.state.is_dark() { 0.3 * k } else { 0.14 };
            c.arc(
                bx,
                by,
                rr,
                s * TUBE,
                -PI * 0.75,
                PI * 0.5,
                Ink::new(p.dim, a),
            );
        }
    }
    let col = if m.state.is_dark() { p.dim } else { p.accent };
    let (g, _) = tube(col, k.max(0.4) * m.gain, s);
    c.disc(bx, by, s * 0.04, g);
}

/// The phone: a tube outline with a line of light at its charge.
fn phone(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let k = m.intensity();
    let col = tube_tone(p, m.state);
    let (hw, hh, r) = (s * 0.22, s * 0.4, s * 0.08);
    let (glass, core) = tube(col, k.max(0.35), s);
    c.rounded_outline(cx, cy, hw, hh, r, s * TUBE, glass);
    c.rounded_outline(cx, cy, hw, hh, r, s * TUBE * 0.35, core);
    if item.percent.is_none() || m.state.is_dark() {
        return;
    }
    let (bottom, room) = (cy + hh - s * 0.06, 2.0 * hh - s * 0.14);
    let top = bottom - room * item.level();
    let fill = if m.state == State::Charging {
        p.accent
    } else {
        col
    };
    c.rounded(
        cx,
        f32::midpoint(top, bottom),
        hw - s * 0.05,
        (bottom - top) / 2.0,
        s * 0.03,
        Ink::new(fill, 0.12 * k),
    );
    let (g, h) = tube(fill, k * m.gain, s);
    let line = ((cx - hw + s * 0.06, top), (cx + hw - s * 0.06, top));
    c.line(line.0, line.1, s * TUBE, g);
    c.line(line.0, line.1, s * TUBE * 0.35, h);
    if m.state == State::Charging {
        let pts = bolt_points((cx, cy), s * 0.36);
        let (g, h) = tube(p.accent, 0.5 + 0.45 * wave(m.t, 1.5), s);
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            c.line(a, b, s * 0.02, g);
            c.line(a, b, s * 0.007, h);
        }
    }
}
