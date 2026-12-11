//! The orb style: the laptop as a glass orb of liquid at its charge, the Wi-Fi as a beacon whose
//! rings follow the signal, the phone as a slim phone filling up.

use super::canvas::{circle, mix, rounded_box, Canvas, Ink};
use super::motion::{phase, scatter, wave, Moment, Palette};
use super::state::State;
use super::{Item, Thing};
use std::f32::consts::{PI, TAU};

/// Draws `item`'s icon, side `s` centred on `(cx, cy)`.
pub fn icon(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, at: (f32, f32, f32)) {
    match item.thing {
        Thing::Laptop => orb(c, p, item, m, at),
        Thing::Wifi => beacon(c, p, item, m, at),
        Thing::Phone => phone(c, p, item, m, at),
    }
}

/// How high the liquid's surface swings, as a share of the side.
fn slosh(state: State, m: &Moment) -> f32 {
    let settle = m.changing().map_or(0.0, |q| 1.0 - q);
    let base = match state {
        State::Full => 0.006,
        State::Charging => 0.022,
        State::Unplugged => 0.03,
        State::Critical | State::Low => 0.014,
        _ => 0.018,
    };
    base + 0.03 * settle
}

/// The glass orb.
fn orb(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let r = s * 0.44;
    let rim = s * 0.026;
    let inner = r - rim * 1.6;
    let k = m.intensity();
    let tone = p.tone(m.state);
    let t = m.t;
    // The glass: a faint body, so even an empty orb reads as a sphere.
    c.disc(cx, cy, r, Ink::new(p.base, 0.05 * m.gain));
    if item.percent.is_some() && !m.state.is_dark() {
        let level = item.level();
        let top = cy + inner - 2.0 * inner * level;
        let amp = s * slosh(m.state, m);
        let bounds = [cx - inner, top - amp * 2.0, cx + inner, cy + inner];
        let x0 = ((cx - inner - s * 0.08).floor().max(0.0)) as i32;
        let x1 = ((cx + inner + s * 0.08).ceil()) as i32;
        let cols = (x1 - x0).max(1) as usize;
        let surface_y: Vec<f32> = (0..cols)
            .map(|i| {
                let u = ((x0 + i as i32) as f32 + 0.5 - cx) / s;
                top + amp
                    * (0.6 * (u * 9.0 + TAU * t / 3.0).sin()
                        + 0.4 * (u * 17.0 - TAU * t / 2.0).sin())
            })
            .collect();
        let surface = |x: f32| -> f32 {
            let idx = ((x - x0 as f32 - 0.5).round() as isize).clamp(0, cols as isize - 1) as usize;
            surface_y[idx]
        };
        let liquid = |x: f32, y: f32| circle(x, y, cx, cy, inner).max(surface(x) - y);
        c.shape(bounds, Ink::new(tone, 0.3 * k), liquid);
        // The meniscus: a bright line on the surface.
        let line = Ink::new(mix(tone, [1.0; 3], 0.25), 0.85 * k).glow(0.45, s * 0.05);
        c.shape(bounds, line, |x, y| {
            circle(x, y, cx, cy, inner - s * 0.01).max((y - surface(x)).abs() - s * 0.007)
        });
        if m.state == State::Charging {
            // Bubbles rising, and a pulse of energy up through the liquid every second and a half.
            for i in 0..7 {
                let ph = phase(t / 4.0 + i as f32 / 7.0, 1.0);
                let bx = cx + (scatter(i) - 0.5) * inner * 1.1;
                let by = cy + inner * 0.92 - ph * (cy + inner * 0.92 - top);
                let ink = Ink::new(p.text, 0.7 * (PI * ph).sin() * k);
                if circle(bx, by, cx, cy, inner) < -s * 0.03 {
                    c.ring(bx, by, s * (0.014 + 0.008 * ph), s * 0.006, ink);
                }
            }
            let ph = phase(t, 1.5);
            let band = cy + inner - ph * (cy + inner - top);
            let ink = Ink::new(p.accent, 0.35 * (PI * ph).sin() * k).glow(0.5, s * 0.04);
            c.shape(bounds, ink, |x, y| {
                liquid(x, y).max((y - band).abs() - s * 0.012)
            });
        }
    }
    // The rim, and a glint high on the left.
    let rim_tone = if matches!(m.state, State::Low | State::Critical) {
        mix(p.base, tone, 0.6)
    } else if m.state.is_dark() {
        p.dim
    } else {
        p.base
    };
    let rim_k = if m.state.is_dark() {
        k
    } else {
        0.85 + 0.15 * k
    };
    c.ring(
        cx,
        cy,
        r,
        rim,
        Ink::new(rim_tone, 0.9 * rim_k * m.gain).glow(0.35, s * 0.07),
    );
    c.arc(
        cx,
        cy,
        r - s * 0.07,
        s * 0.018,
        -PI * 0.86,
        PI * 0.2,
        Ink::new([0.85, 0.9, 1.0], 0.3 * m.gain),
    );
    if m.state == State::Full {
        // A calm halo round the full orb.
        let ink = Ink::new(p.full, 0.1 + 0.08 * wave(t, 6.0)).glow(0.7, s * 0.12);
        c.ring(cx, cy, r + s * 0.05, s * 0.012, ink);
    }
    if m.state == State::Critical {
        let ink = Ink::new(p.critical, 0.25 * k).glow(0.8, s * 0.1);
        c.ring(cx, cy, r + s * 0.04, s * 0.01, ink);
    }
}

/// How many of the beacon's four rings are lit.
fn rings_lit(state: State) -> usize {
    match state {
        State::Strong => 4,
        State::Fine => 3,
        State::Weak => 2,
        _ => 0,
    }
}

/// The Wi-Fi beacon.
fn beacon(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let (bx, by) = (cx, cy + s * 0.3);
    let lit = rings_lit(m.state);
    let k = m.intensity();
    let t = m.t;
    let from = -PI * 0.75;
    let sweep = PI * 0.5;
    for i in 0..4 {
        let rr = s * (0.17 + 0.13 * i as f32);
        if i < lit {
            let breathe = 0.75 + 0.25 * (TAU * (t / 2.0 - i as f32 * 0.15)).cos();
            // A weak link stutters on its outer lit ring the most.
            let shake = if m.state == State::Weak && i + 1 == lit {
                k * k
            } else {
                1.0
            };
            let ink = Ink::new(p.base, 0.9 * breathe * shake * m.gain).glow(0.4, s * 0.06);
            c.arc(bx, by, rr, s * 0.04, from, sweep, ink);
        } else {
            let a = if m.state.is_dark() { 0.22 * k } else { 0.12 };
            c.arc(bx, by, rr, s * 0.04, from, sweep, Ink::new(p.dim, a));
        }
    }
    let dot = if m.state.is_dark() { p.dim } else { p.accent };
    c.disc(
        bx,
        by,
        s * 0.045,
        Ink::new(dot, 0.95 * m.gain.max(0.4)).glow(0.5, s * 0.05),
    );
    if matches!(m.state, State::Strong | State::Fine) {
        // Packets falling into the beacon, faster on a stronger link (whole numbers of trips
        // every two seconds, so the loop stays seamless).
        let signal = item.percent.unwrap_or(0);
        let speed = if signal >= 85 {
            3.0
        } else if signal >= 60 {
            2.0
        } else {
            1.0
        };
        for i in 0..6 {
            let ph = phase(t * speed / 2.0 + i as f32 / 6.0, 1.0);
            let ang = -PI * 0.5 + (scatter(i + 11) - 0.5) * PI * 0.4;
            let rr = s * 0.56 * (1.0 - ph);
            let (px, py) = (bx + rr * ang.cos(), by + rr * ang.sin());
            let ink = Ink::new(p.text, 0.8 * (ph * 3.0).min(1.0) * (1.0 - ph * ph));
            c.disc(px, py, s * 0.013, ink);
        }
    }
    if matches!(m.state, State::Offline | State::Unknown) {
        // Crossed through, dim.
        let ink = Ink::new(
            if m.state == State::Offline {
                p.low
            } else {
                p.dim
            },
            0.55 * k,
        );
        c.line(
            (cx - s * 0.32, cy + s * 0.32),
            (cx + s * 0.32, cy - s * 0.28),
            s * 0.03,
            ink,
        );
    }
}

/// The phone filling up.
fn phone(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let (hw, hh, r) = (s * 0.24, s * 0.43, s * 0.07);
    let k = m.intensity();
    let tone = p.tone(m.state);
    let outline = if m.state.is_dark() { p.dim } else { p.base };
    let lift = if m.state.is_dark() { k } else { 1.0 };
    c.rounded_outline(
        cx,
        cy,
        hw,
        hh,
        r,
        s * 0.024,
        Ink::new(outline, 0.9 * lift * m.gain).glow(0.35, s * 0.06),
    );
    let slit = cy - hh + s * 0.07;
    c.line(
        (cx - s * 0.05, slit),
        (cx + s * 0.05, slit),
        s * 0.016,
        Ink::new(outline, 0.6 * lift),
    );
    if item.percent.is_some() && !m.state.is_dark() {
        let (iw, bottom, room) = (hw - s * 0.045, cy + hh - s * 0.045, 2.0 * hh - s * 0.16);
        let top = bottom - room * item.level();
        let fill = move |x: f32, y: f32| {
            rounded_box(x, y, cx, cy, iw, hh - s * 0.045, s * 0.035).max(top - y)
        };
        let bounds = [cx - iw, top, cx + iw, bottom];
        c.shape(bounds, Ink::new(tone, 0.3 * k), fill);
        let edge = Ink::new(mix(tone, [1.0; 3], 0.2), 0.8 * k).glow(0.4, s * 0.04);
        c.line(
            (cx - iw + s * 0.01, top),
            (cx + iw - s * 0.01, top),
            s * 0.012,
            edge,
        );
        if m.state == State::Charging {
            let ph = phase(m.t, 1.5);
            let band = bottom - ph * (bottom - top);
            let ink = Ink::new(p.accent, 0.35 * (PI * ph).sin()).glow(0.5, s * 0.04);
            c.shape(bounds, ink, move |x, y| {
                fill(x, y).max((y - band).abs() - s * 0.012)
            });
            bolt(
                c,
                (cx, cy),
                s * 0.3,
                Ink::new(p.text, 0.55 + 0.4 * wave(m.t, 1.5)).glow(0.5, s * 0.06),
            );
        }
    }
    if m.state == State::NotLinked {
        let ink = Ink::new(p.dim, 0.7 * k);
        c.line(
            (cx - hw - s * 0.06, cy + hh * 0.6),
            (cx + hw + s * 0.06, cy - hh * 0.6),
            s * 0.026,
            ink,
        );
    }
}

/// A lightning bolt `h` tall centred on `(cx, cy)`.
pub fn bolt(c: &mut Canvas, (cx, cy): (f32, f32), h: f32, ink: Ink) {
    let pts = bolt_points((cx, cy), h);
    c.polygon(&pts, ink);
}

/// A lightning bolt's corners.
pub fn bolt_points((cx, cy): (f32, f32), h: f32) -> [(f32, f32); 6] {
    [
        (0.12, -0.5),
        (-0.26, 0.06),
        (-0.02, 0.06),
        (-0.12, 0.5),
        (0.26, -0.06),
        (0.02, -0.06),
    ]
    .map(|(x, y)| (cx + x * h, cy + y * h))
}
