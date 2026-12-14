//! Two poster faces.
//!
//! Sun horizon: the whole day laid along a horizon, midnight at either end. Today's daylight is
//! an arc from sunrise to sunset, taller and wider in summer; the night is a faint dip below.
//! Ticks mark sunrise and sunset (and half an hour either side, the twilight), the sun is a
//! bead on the arc where it is now, or the moon a ring on the dip at night, and the time is
//! written under. Sunrise and sunset come from the show's place
//! ([`lumap_core::sun::sun_times_unix`]), worked out offline.
//!
//! Bauhaus: an oversized hour, a hairline cross through a dial, a quarter-circle wedge whose
//! leading edge is the hour hand, a solid bar for the minute and a thin sweep for the seconds.

use super::art::{clock_text, hms, hour_text, Paint};
use super::{Look, DAY};
use crate::status::canvas::{Canvas, Ink};
use lumap_core::sun::SunTimes;
use std::f32::consts::{PI, TAU};

/// The horizon in a square of side `u`: its left end, its right end and its height.
pub(super) fn horizon(u: f32) -> (f32, f32, f32) {
    (0.08 * u, 0.92 * u, 0.6 * u)
}

/// Across the horizon, where `hour` of the day falls.
fn x_of(hour: f64, u: f32) -> f32 {
    let (x0, x1, _) = horizon(u);
    x0 + (x1 - x0) * (hour.rem_euclid(24.0) / 24.0) as f32
}

/// Today's arc of daylight in a square of side `u`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DayArc {
    /// Where the arc leaves and meets the horizon.
    pub rise_x: f32,
    pub set_x: f32,
    /// How high it stands above the horizon at noon.
    pub height: f32,
}

impl DayArc {
    /// The arc for `sun`: a longer day is a taller arc.
    pub fn of(sun: SunTimes, u: f32) -> Self {
        let day = (sun.daylight_hours() / 24.0).clamp(0.0, 1.0) as f32;
        Self {
            rise_x: x_of(sun.sunrise, u),
            set_x: x_of(sun.sunset, u),
            height: u * (0.16 + 0.26 * day),
        }
    }
}

/// Where the sun (true) or moon (false) is at `hour` of the day, in a square of side `u`.
pub(super) fn bead(sun: SunTimes, hour: f64, u: f32) -> ((f32, f32), bool) {
    let (_, _, y) = horizon(u);
    let arc = DayArc::of(sun, u);
    let day = sun.daylight_hours().max(1e-3);
    let into = (hour - sun.sunrise).rem_euclid(24.0);
    if into <= day {
        let t = (into / day) as f32;
        ((x_of(hour, u), y - arc.height * (PI * t).sin()), true)
    } else {
        let night = (24.0 - day).max(1e-3);
        let t = (((hour - sun.sunset).rem_euclid(24.0)) / night) as f32;
        (
            (x_of(hour, u), y + 0.35 * arc.height * (PI * t).sin()),
            false,
        )
    }
}

/// Draws the path from `from` hours through `span` hours, `lift(t)` above the horizon at `t` of
/// the way, as short segments (`dashed`: every other one), skipping the jump where it passes
/// midnight at the ends of the horizon.
#[allow(clippy::too_many_arguments)]
fn path(
    c: &mut Canvas,
    u: f32,
    (from, span): (f64, f64),
    lift: impl Fn(f32) -> f32,
    width: f32,
    ink: Ink,
    dashed: bool,
) {
    let (x0, x1, y) = horizon(u);
    let at = |i: u32| {
        let t = i as f32 / 64.0;
        (x_of(from + span * f64::from(t), u), y - lift(t))
    };
    for i in 0..64 {
        if dashed && i % 2 == 1 {
            continue;
        }
        let (a, b) = (at(i), at(i + 1));
        if (b.0 - a.0).abs() < (x1 - x0) / 2.0 {
            c.line(a, b, width, ink);
        }
    }
}

/// The sun horizon face at `s` seconds since midnight; `sun` is today's sunrise and sunset, or
/// `None` on a day with neither (polar day or night), when only the horizon and time show.
pub(super) fn solar_horizon(c: &mut Canvas, p: &Paint, look: Look, s: f64, sun: Option<SunTimes>) {
    let u = p.short();
    let (x0, x1, y) = horizon(u);
    let hair = (0.004 * u * p.stroke).max(1.0);
    c.line((x0, y), (x1, y), hair, p.dim(0.45));
    if let Some(sun) = sun {
        let arc = DayArc::of(sun, u);
        let day = sun.daylight_hours();
        path(
            c,
            u,
            (sun.sunrise, day),
            |t| arc.height * (PI * t).sin(),
            0.007 * u * p.stroke,
            p.lit(0.55),
            false,
        );
        if p.fine {
            path(
                c,
                u,
                (sun.sunset, 24.0 - day),
                |t| -0.35 * arc.height * (PI * t).sin(),
                0.005 * u * p.stroke,
                p.dim(0.22),
                true,
            );
        }
        // Sunrise and sunset, and the half hour of twilight either side.
        let tick = 0.025 * u;
        for (hour, big) in [
            (sun.sunrise, true),
            (sun.sunset, true),
            (sun.sunrise - 0.5, false),
            (sun.sunset + 0.5, false),
        ] {
            if !big && !p.fine {
                continue;
            }
            let x = x_of(hour, u);
            let (reach, lum) = if big { (tick, 0.8) } else { (tick * 0.5, 0.4) };
            c.line((x, y - reach), (x, y + reach), hair * 1.5, p.dim(lum));
        }
        if p.fine {
            let size = 0.034 * u;
            let label = |h: f64| {
                let m = (h.rem_euclid(24.0) * 60.0).round() as u32 % 1440;
                clock_text(
                    super::art::Hms {
                        h: m / 60,
                        m: m % 60,
                        s: 0,
                    },
                    false,
                    look.hours24,
                )
            };
            let (rise, set) = (label(sun.sunrise), label(sun.sunset));
            let gap = 0.015 * u;
            if arc.rise_x - gap - p.measure(&rise, size) > 0.02 * u {
                p.text(
                    c,
                    &rise,
                    (arc.rise_x - gap, y - 0.03 * u),
                    size,
                    1.0,
                    p.dim(0.5),
                );
            }
            if arc.set_x + gap + p.measure(&set, size) < u - 0.02 * u {
                p.text(
                    c,
                    &set,
                    (arc.set_x + gap, y - 0.03 * u),
                    size,
                    0.0,
                    p.dim(0.5),
                );
            }
        }
        let ((bx, by), is_sun) = bead(sun, s.rem_euclid(DAY) / 3600.0, u);
        if is_sun {
            let ink = p.lit(1.0).glow(0.55, 0.06 * u);
            c.disc(bx, by, 0.03 * u * p.stroke.min(1.4), ink);
        } else {
            c.ring(bx, by, 0.022 * u, 0.007 * u * p.stroke, p.lit(0.85));
        }
    }
    let text = clock_text(hms(s), look.seconds, look.hours24);
    p.text(c, &text, (u / 2.0, 0.85 * u), 0.11 * u, 0.5, p.lit(1.0));
}

/// Where the Bauhaus dial is in a picture `w` by `h`: its centre and radius.
pub(super) fn bauhaus_dial(w: f32, h: f32) -> (f32, f32, f32) {
    if w > h * 1.5 {
        (w - 0.62 * h, 0.5 * h, 0.4 * h)
    } else {
        let u = w.min(h);
        (0.6 * u, 0.6 * u, 0.33 * u)
    }
}

/// The point `r` from `(cx, cy)` at `turn` of a circle clockwise from twelve.
fn on_dial((cx, cy): (f32, f32), turn: f32, r: f32) -> (f32, f32) {
    let a = turn * TAU - PI / 2.0;
    (cx + r * a.cos(), cy + r * a.sin())
}

/// The Bauhaus face at `s` seconds since midnight.
pub(super) fn bauhaus(c: &mut Canvas, p: &Paint, look: Look, s: f64) {
    let t = hms(s);
    let (w, h) = (p.w, p.h);
    let (cx, cy, r) = bauhaus_dial(w, h);
    let wide = w > h * 1.5;
    let hair = (0.004 * h.min(w) * p.stroke).max(1.0);
    // The numbers: the hour oversized, the minutes small beside or under it.
    let hour = hour_text(t.h, look.hours24);
    let minutes = format!("{:02}", t.m);
    let cross_from = if wide {
        let size = 0.78 * h;
        let x = 0.08 * h;
        let hour_w = p.text(c, &hour, (x, 0.5 * h), size, 0.0, p.lit(1.0));
        let small = 0.3 * h;
        // On the hour's baseline.
        let my = 0.5 * h + 0.727 * (size - small) / 2.0;
        let mx = x + hour_w + 0.08 * h;
        let min_w = p.text(c, &minutes, (mx, my), small, 0.0, p.lit(0.65));
        (mx + min_w + 0.1 * h).min(cx - 1.15 * r)
    } else {
        let u = w.min(h);
        p.text(c, &hour, (0.07 * u, 0.19 * u), 0.3 * u, 0.0, p.lit(1.0));
        p.text(
            c,
            &minutes,
            (0.075 * u, 0.4 * u),
            0.09 * u,
            0.0,
            p.lit(0.65),
        );
        cx - 1.15 * r
    };
    // The hairline cross, and a faint rim.
    c.line((cross_from, cy), (cx + 1.15 * r, cy), hair, p.dim(0.5));
    c.line((cx, cy - 1.15 * r), (cx, cy + 1.15 * r), hair, p.dim(0.5));
    if p.fine {
        c.ring(cx, cy, r, hair, p.dim(0.25));
    }
    // The hour wedge: a quarter of the dial whose leading edge is where the hour hand would be.
    let hour_turn = ((t.h % 12) as f32 + t.m as f32 / 60.0) / 12.0;
    let mut wedge = vec![(cx, cy)];
    for i in 0..=24 {
        let turn = hour_turn - 0.25 + 0.25 * i as f32 / 24.0;
        wedge.push(on_dial((cx, cy), turn, r));
    }
    c.polygon(&wedge, p.dim(0.32));
    // The minute bar.
    let minute_turn = t.m as f32 / 60.0;
    c.line(
        (cx, cy),
        on_dial((cx, cy), minute_turn, 0.95 * r),
        0.07 * r * p.stroke,
        p.lit(1.0),
    );
    // The seconds sweep: thin, a little past the rim, gone in a bright room.
    if look.seconds && p.fine {
        let turn = t.s as f32 / 60.0;
        c.line(
            on_dial((cx, cy), turn + 0.5, 0.15 * r),
            on_dial((cx, cy), turn, 1.08 * r),
            0.012 * r * p.stroke,
            p.lit(0.9),
        );
    }
    c.disc(cx, cy, 0.05 * r * p.stroke.min(1.4), p.lit(1.0));
}
