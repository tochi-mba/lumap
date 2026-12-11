//! The two modern faces: Orbit (a dial of dots and two hands, the minute counting down round
//! the rim) and Pulse (hours and minutes with a ticking colon, the minute counting down in a
//! row of dots). Neither shows seconds as numbers: the seconds are dots that go out, one a
//! second, and come back together when the minute turns.
//!
//! Every stroke carries a brightness from 0 to 1, so one colour still draws a bright dot, a
//! dim one and a faint trail.

use super::{at, digit_strokes, glyphs, Stroke, DAY};

/// The second of the minute at `s` seconds since midnight, 0 to 59.
fn second_of_minute(s: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = s.rem_euclid(DAY).floor() as u32;
    whole % 60
}

/// How far the ring of second dots is from the centre.
pub(super) const RING: f64 = 0.455;

/// The Orbit face at `s` seconds since midnight.
pub(super) fn orbit(s: f64, seconds: bool) -> Vec<(Stroke, f64)> {
    let s = s.rem_euclid(DAY).floor();
    let mut out = Vec::with_capacity(80);
    for hour in 0..12 {
        let turn = f64::from(hour) / 12.0;
        if hour == 0 {
            // twelve is a short bar, so the dial reads the right way up at a glance
            out.push((
                Stroke {
                    a: at(0.0, 0.345),
                    b: at(0.0, 0.405),
                    r: 0.013,
                },
                1.0,
            ));
        } else {
            let (x, y) = at(turn, 0.38);
            let quarter = hour % 3 == 0;
            let r = if quarter { 0.014 } else { 0.009 };
            out.push((Stroke::dot(x, y, r), if quarter { 1.0 } else { 0.7 }));
        }
    }
    let centre = (0.5, 0.5);
    out.push((
        Stroke {
            a: centre,
            b: at(s / 43_200.0, 0.22),
            r: 0.024,
        },
        1.0,
    ));
    out.push((
        Stroke {
            a: centre,
            b: at(s / 3_600.0, 0.33),
            r: 0.012,
        },
        1.0,
    ));
    out.push((Stroke::dot(0.5, 0.5, 0.03), 1.0));
    if seconds {
        let now = second_of_minute(s);
        for i in 0..60 {
            let (x, y) = at(f64::from(i) / 60.0, RING);
            let dot = if now == 0 {
                // the minute turns: the whole ring comes back at once
                Some((0.008, 1.0))
            } else if i == now {
                Some((0.016, 1.0))
            } else if i > now {
                // the seconds still to go; every fifth a little brighter to count by
                Some((0.0065, if i.is_multiple_of(5) { 0.8 } else { 0.45 }))
            } else {
                // a short fading trail behind the bright one, then nothing
                let behind = now - i;
                (behind <= 4).then(|| (0.005, 0.4 * (1.0 - f64::from(behind) / 5.0)))
            };
            if let Some((r, lum)) = dot {
                out.push((Stroke::dot(x, y, r), lum));
            }
        }
    }
    out
}

/// Where the row of second dots sits, from the top of the square.
pub(super) const ROW_Y: f64 = 0.72;
/// How many dots the row has: one for every five seconds.
pub(super) const ROW_DOTS: u32 = 12;
/// The row's first and last dot, across the square.
pub(super) const ROW_SPAN: (f64, f64) = (0.17, 0.83);

/// Across the square, where the row's dot `j` is.
pub(super) fn row_x(j: u32) -> f64 {
    ROW_SPAN.0 + (ROW_SPAN.1 - ROW_SPAN.0) * f64::from(j) / f64::from(ROW_DOTS - 1)
}

/// The colon's two dots, top and bottom, in the Pulse layout.
#[cfg(test)]
pub(super) fn colon_at(hours24: bool) -> ((f64, f64), (f64, f64)) {
    let layout = PulseLayout::new(hours24);
    (layout.colon.0, layout.colon.1)
}

/// Where Pulse puts its digits and colon.
struct PulseLayout {
    /// A digit's width.
    w: f64,
    /// Stroke half thickness.
    r: f64,
    /// The digits' top.
    y: f64,
    /// Each glyph's left edge.
    xs: Vec<f64>,
    /// The colon's top and bottom dot.
    colon: ((f64, f64), (f64, f64)),
}

impl PulseLayout {
    fn new(hours24: bool) -> Self {
        // Four digits and a colon, as the Digits face lays them out, centred a little above
        // the middle so the row of dots fits below.
        let units = 4.0 * 1.3 + 0.7 - 0.3;
        let w = 0.86 / units;
        let r = w * 0.085;
        let y = 0.44 - w;
        let mut x = 0.5 - units * w / 2.0;
        let mut xs = Vec::with_capacity(5);
        let mut colon = ((0.0, 0.0), (0.0, 0.0));
        for (i, _) in glyphs(0.0, false, hours24).iter().enumerate() {
            xs.push(x);
            if i == 2 {
                colon = ((x + 0.2 * w, y + 0.62 * w), (x + 0.2 * w, y + 1.38 * w));
                x += 0.7 * w;
            } else {
                x += 1.3 * w;
            }
        }
        Self { w, r, y, xs, colon }
    }
}

/// The Pulse face at `s` seconds since midnight.
pub(super) fn pulse(s: f64, seconds: bool, hours24: bool) -> Vec<(Stroke, f64)> {
    let layout = PulseLayout::new(hours24);
    let mut out = Vec::with_capacity(60);
    for (g, x) in glyphs(s, false, hours24).into_iter().zip(&layout.xs) {
        if let Some(digit) = g {
            for stroke in digit_strokes(digit, *x, layout.y, layout.w, layout.r) {
                out.push((stroke, 1.0));
            }
        }
    }
    let (top, bottom) = layout.colon;
    let dot = layout.r * 1.15;
    if seconds {
        let now = second_of_minute(s);
        // Tick, tock: the bright dot swaps every second; every ten seconds both swell.
        let (t, b, size) = if now.is_multiple_of(10) {
            (1.0, 1.0, 1.5)
        } else if now.is_multiple_of(2) {
            (1.0, 0.2, 1.2)
        } else {
            (0.2, 1.0, 1.2)
        };
        out.push((Stroke::dot(top.0, top.1, dot * size), t));
        out.push((Stroke::dot(bottom.0, bottom.1, dot * size), b));
        // The row: each dot is five seconds, going out from the left as the minute runs
        // down; a spent dot stays as a faint point so the row keeps its length.
        for j in 0..ROW_DOTS {
            let fill = (f64::from(5 * j + 5) - f64::from(now)) / 5.0;
            let fill = fill.clamp(0.0, 1.0);
            let (r, lum) = if fill > 0.0 {
                (0.013, 0.3 + 0.7 * fill)
            } else {
                (0.005, 0.15)
            };
            out.push((Stroke::dot(row_x(j), ROW_Y, r), lum));
        }
    } else {
        out.push((Stroke::dot(top.0, top.1, dot), 1.0));
        out.push((Stroke::dot(bottom.0, bottom.1, dot), 1.0));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::{draw, Look};
    use super::*;
    use crate::Frame;
    use lumap_core::project::ClockFace;

    fn look(face: ClockFace, seconds: bool) -> Look {
        Look {
            face,
            seconds,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        }
    }

    fn lit(f: &Frame, (x, y): (f64, f64)) -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (px, py) = (
            (x * f64::from(f.width)) as u32,
            (y * f64::from(f.height)) as u32,
        );
        f.rgba[((py * f.width + px) * 4 + 3) as usize]
    }

    fn time(h: u32, m: u32, s: u32) -> f64 {
        f64::from(h * 3600 + m * 60 + s)
    }

    #[test]
    fn orbit_hands_point_at_the_time() {
        let f = draw(look(ClockFace::Orbit, false), time(3, 0, 0), 256);
        assert_eq!(lit(&f, (0.5 + 0.15, 0.5)), 255, "hour hand to the right");
        assert_eq!(lit(&f, (0.5, 0.5 - 0.28)), 255, "minute hand up");
        assert_eq!(lit(&f, (0.5, 0.5 + 0.28)), 0, "nothing straight down");
        assert_eq!(lit(&f, at(0.0, 0.375)), 255, "the bar at twelve");
        assert_eq!(lit(&f, (0.02, 0.02)), 0, "clear in the corner");
        // no ring without seconds
        assert_eq!(lit(&f, at(0.5, RING)), 0);
    }

    #[test]
    fn orbit_counts_the_minute_down_round_the_rim() {
        let f = draw(look(ClockFace::Orbit, true), time(9, 41, 20), 512);
        let now = lit(&f, at(20.0 / 60.0, RING));
        let ahead = lit(&f, at(40.0 / 60.0, RING));
        let trail = lit(&f, at(18.0 / 60.0, RING));
        let gone = lit(&f, at(5.0 / 60.0, RING));
        assert_eq!(now, 255, "the bright one stands on the second");
        assert!(
            ahead > 60 && ahead < now,
            "seconds to go are dimmer: {ahead}"
        );
        assert!(trail > 0 && trail < ahead, "a fading trail: {trail}");
        assert_eq!(gone, 0, "spent seconds are gone");
        // the minute turns: the whole ring is back
        let f = draw(look(ClockFace::Orbit, true), time(9, 42, 0), 512);
        for i in [0, 5, 17, 30, 59] {
            assert_eq!(lit(&f, at(f64::from(i) / 60.0, RING)), 255, "dot {i}");
        }
    }

    #[test]
    fn pulse_shows_hours_and_minutes_and_no_seconds_digits() {
        let lit_count = |f: &Frame| f.rgba.chunks(4).filter(|p| p[3] > 0).count();
        // the digits are the same through the minute; only the dots move
        let a = draw(look(ClockFace::Pulse, false), time(10, 10, 5), 256);
        let b = draw(look(ClockFace::Pulse, false), time(10, 10, 45), 256);
        assert_eq!(a.rgba, b.rgba);
        let c = draw(look(ClockFace::Pulse, false), time(10, 11, 5), 256);
        assert_ne!(a.rgba, c.rgba, "the minute changes the digits");
        assert!(lit_count(&a) > 1000);
        // nothing where the row would be without seconds
        assert_eq!(lit(&a, (row_x(0), ROW_Y)), 0);
    }

    #[test]
    fn pulse_colon_ticks_and_tocks_and_swells_every_ten() {
        let (top, bottom) = colon_at(true);
        let at = |sec| draw(look(ClockFace::Pulse, true), time(8, 0, sec), 512);
        let even = at(12);
        let odd = at(13);
        assert!(lit(&even, top) > lit(&even, bottom));
        assert!(lit(&odd, bottom) > lit(&odd, top));
        let ten = at(20);
        assert_eq!(lit(&ten, top), 255);
        assert_eq!(lit(&ten, bottom), 255);
    }

    #[test]
    fn pulse_row_runs_down_with_the_minute() {
        let at = |sec| draw(look(ClockFace::Pulse, true), time(8, 0, sec), 512);
        let start = at(0);
        for j in 0..ROW_DOTS {
            assert_eq!(lit(&start, (row_x(j), ROW_Y)), 255, "dot {j} full at :00");
        }
        let later = at(32);
        assert!(lit(&later, (row_x(0), ROW_Y)) < 80, "spent dot is faint");
        assert!(
            lit(&later, (row_x(5), ROW_Y)) < 80,
            "dot 5 (25 to 30 s) spent"
        );
        let part = lit(&later, (row_x(6), ROW_Y));
        assert!(part > 80 && part < 255, "dot 6 half way out: {part}");
        assert_eq!(
            lit(&later, (row_x(11), ROW_Y)),
            255,
            "the last dot still full"
        );
    }

    #[test]
    fn modern_faces_are_square_even_when_asked_wide() {
        let mut l = look(ClockFace::Pulse, true);
        l.wide = true;
        assert_eq!(l.picture(300), (300, 300));
        l.face = ClockFace::Orbit;
        assert_eq!(l.picture(300), (300, 300));
    }
}
