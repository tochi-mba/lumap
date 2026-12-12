//! The time of day as a picture: a clock with hands, or digits.
//!
//! Everything is drawn from line segments with round ends (hands, ticks, the seven strokes of a
//! digit), so it needs no font and stays sharp at any size. The picture is clear where nothing
//! is drawn: on a wall that is no light. It is redrawn when the second changes and not before.
//!
//! The time comes through [`WallClock`], so tests and renders can hold it still
//! (`LUMAP_CLOCK_TIME=10:10:30`).

use crate::{Frame, FrameSource};
use lumap_core::project::{ClockFace, SourceKind};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Side of the square the clock is drawn in, in pixels.
pub const CLOCK_SIZE: u32 = 512;

/// The environment variable that holds every clock at one time of day (`HH:MM` or `HH:MM:SS`).
pub const FIXED_TIME_VAR: &str = "LUMAP_CLOCK_TIME";

const DAY: f64 = 86_400.0;

mod modern;

/// Where a clock reads the time of day.
pub trait WallClock: Send {
    /// Seconds since local midnight, `0..86400`.
    fn seconds_of_day(&mut self) -> f64;
}

/// The computer's clock, in the local time zone.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl WallClock for SystemClock {
    fn seconds_of_day(&mut self) -> f64 {
        let utc = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        (utc + f64::from(crate::live_input::localtime::utc_offset())).rem_euclid(DAY)
    }
}

/// A clock that stands still.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedClock(pub f64);

impl WallClock for FixedClock {
    fn seconds_of_day(&mut self) -> f64 {
        self.0.rem_euclid(DAY)
    }
}

/// Reads `HH:MM` or `HH:MM:SS` as seconds since midnight.
#[must_use]
pub fn parse_time(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let mut seconds = 0;
    for (part, (limit, worth)) in parts.iter().zip([(24, 3600), (60, 60), (60, 1)]) {
        if part.is_empty() || part.len() > 2 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let v: u32 = part.parse().ok()?;
        if v >= limit {
            return None;
        }
        seconds += v * worth;
    }
    Some(f64::from(seconds))
}

/// The clock every clock source reads: the computer's, or one held still by
/// [`FIXED_TIME_VAR`].
#[must_use]
pub fn wall_clock() -> Box<dyn WallClock> {
    match std::env::var(FIXED_TIME_VAR)
        .ok()
        .as_deref()
        .and_then(parse_time)
    {
        Some(t) => Box::new(FixedClock(t)),
        None => Box::new(SystemClock),
    }
}

/// How a clock is set up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Hands or digits.
    pub face: ClockFace,
    /// Whether seconds are shown.
    pub seconds: bool,
    /// Twenty-four hour digits; otherwise 1 to 12 with no leading zero.
    pub hours24: bool,
    /// Colour, RGBA in `[0,1]`.
    pub color: [f32; 4],
    /// A soft halo round every stroke, 0 to 1.
    pub glow: f32,
    /// Digits in a picture three times as wide as tall.
    pub wide: bool,
}

impl Look {
    /// The size a clock source draws at: [`CLOCK_SIZE`] on its shorter side.
    #[must_use]
    pub fn size(self) -> u32 {
        if self.picture(3).1 == 1 {
            CLOCK_SIZE * 3 / 2
        } else {
            CLOCK_SIZE
        }
    }

    /// The picture's size in pixels when its longer side is `size`: square, or three to one
    /// for wide digits.
    #[must_use]
    pub fn picture(self, size: u32) -> (u32, u32) {
        if self.wide && self.face == ClockFace::Digital {
            (size, (size / 3).max(1))
        } else {
            (size, size)
        }
    }

    /// The settings of a clock source; `None` for any other kind.
    #[must_use]
    pub fn of(kind: &SourceKind) -> Option<Self> {
        match kind {
            SourceKind::Clock {
                face,
                seconds,
                hours24,
                color,
                glow,
                wide,
            } => Some(Self {
                face: *face,
                seconds: *seconds,
                hours24: *hours24,
                color: *color,
                glow: *glow,
                wide: *wide,
            }),
            _ => None,
        }
    }
}

/// A stroke with round ends: from `a` to `b`, `r` thick either side. All in units of the
/// picture's side.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stroke {
    a: (f64, f64),
    b: (f64, f64),
    r: f64,
}

impl Stroke {
    fn dot(x: f64, y: f64, r: f64) -> Self {
        Self {
            a: (x, y),
            b: (x, y),
            r,
        }
    }

    /// Distance from `p` to the stroke's edge; negative inside.
    fn distance(&self, p: (f64, f64)) -> f64 {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((p.0 - self.a.0) * dx + (p.1 - self.a.1) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (cx, cy) = (self.a.0 + dx * t, self.a.1 + dy * t);
        (p.0 - cx).hypot(p.1 - cy) - self.r
    }
}

/// A point `length` from the centre at `turn` of a full circle clockwise from twelve.
fn at(turn: f64, length: f64) -> (f64, f64) {
    let a = turn * std::f64::consts::TAU;
    (0.5 + length * a.sin(), 0.5 - length * a.cos())
}

/// The strokes of the clock with hands at `s` seconds since midnight, and its rim.
fn analog(s: f64, seconds: bool, drop_minor_ticks: bool) -> Vec<Stroke> {
    let mut strokes = Vec::with_capacity(16);
    for hour in 0..12 {
        if drop_minor_ticks && hour % 3 != 0 {
            continue;
        }
        let turn = f64::from(hour) / 12.0;
        let (from, r) = if hour % 3 == 0 {
            (0.36, 0.012)
        } else {
            (0.40, 0.007)
        };
        strokes.push(Stroke {
            a: at(turn, from),
            b: at(turn, 0.43),
            r,
        });
    }
    let centre = (0.5, 0.5);
    strokes.push(Stroke {
        a: centre,
        b: at(s / 43_200.0, 0.23),
        r: 0.022,
    });
    strokes.push(Stroke {
        a: centre,
        b: at(s / 3_600.0, 0.35),
        r: 0.014,
    });
    if seconds && !drop_minor_ticks {
        strokes.push(Stroke {
            a: at(s.floor() / 60.0 + 0.5, 0.06),
            b: at(s.floor() / 60.0, 0.39),
            r: 0.005,
        });
    }
    strokes.push(Stroke::dot(0.5, 0.5, 0.03));
    strokes
}

/// The rim of the clock with hands: a ring this far from the centre, this thick either side.
const RIM: (f64, f64) = (0.47, 0.008);

/// Which of a digit's seven strokes are lit, as bits `a b c d e f g` from the low bit: top,
/// top right, bottom right, bottom, bottom left, top left, middle.
const SEGMENTS: [u8; 10] = [
    0b011_1111, // 0
    0b000_0110, // 1
    0b101_1011, // 2
    0b100_1111, // 3
    0b110_0110, // 4
    0b110_1101, // 5
    0b111_1101, // 6
    0b000_0111, // 7
    0b111_1111, // 8
    0b110_1111, // 9
];

/// What the digits show at `s` seconds since midnight: `Some(digit)`, or `None` for a colon.
/// A twelve-hour clock shows 12 for midnight and noon and drops the leading zero (a blank,
/// digit 10).
fn glyphs(s: f64, seconds: bool, hours24: bool) -> Vec<Option<u8>> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = s.rem_euclid(DAY).floor() as u32;
    let (mut h, m, sec) = (whole / 3600, whole / 60 % 60, whole % 60);
    let mut out = Vec::with_capacity(8);
    if hours24 {
        out.push(Some((h / 10) as u8));
    } else {
        h %= 12;
        if h == 0 {
            h = 12;
        }
        out.push(Some(if h >= 10 { 1 } else { 10 }));
    }
    out.push(Some((h % 10) as u8));
    out.push(None);
    out.push(Some((m / 10) as u8));
    out.push(Some((m % 10) as u8));
    if seconds {
        out.push(None);
        out.push(Some((sec / 10) as u8));
        out.push(Some((sec % 10) as u8));
    }
    out
}

/// The strokes of the digits.
fn digital(s: f64, seconds: bool, hours24: bool) -> Vec<Stroke> {
    let glyphs = glyphs(s, seconds, hours24);
    // A digit is `w` wide and `2w` tall and takes 1.3 w with its gap; a colon takes 0.7 w.
    let units: f64 = glyphs
        .iter()
        .map(|g| if g.is_some() { 1.3 } else { 0.7 })
        .sum::<f64>()
        - 0.3;
    let w = 0.88 / units;
    let r = w * 0.085;
    let (mut x, y) = (0.5 - units * w / 2.0, 0.5 - w);
    let mut strokes = Vec::new();
    for g in glyphs {
        let Some(digit) = g else {
            strokes.push(Stroke::dot(x + 0.2 * w, y + 0.62 * w, r * 1.15));
            strokes.push(Stroke::dot(x + 0.2 * w, y + 1.38 * w, r * 1.15));
            x += 0.7 * w;
            continue;
        };
        strokes.extend(digit_strokes(digit, x, y, w, r));
        x += 1.3 * w;
    }
    strokes
}

/// The lit strokes of one seven-stroke digit in a box `w` wide and `2w` tall whose top left
/// is `(x, y)`, the strokes `r` thick either side. Digit 10 (and anything past 9) is blank.
fn digit_strokes(digit: u8, x: f64, y: f64, w: f64, r: f64) -> Vec<Stroke> {
    let lit = SEGMENTS.get(usize::from(digit)).copied().unwrap_or(0);
    // The corners of the digit's box, pulled in by the stroke's half width, and a small
    // gap at each end so neighbouring strokes read as separate.
    let (l, rt, t, mid, b) = (x + r, x + w - r, y + r, y + w, y + 2.0 * w - r);
    let gap = r * 1.3;
    let lines = [
        ((l + gap, t), (rt - gap, t)),
        ((rt, t + gap), (rt, mid - gap)),
        ((rt, mid + gap), (rt, b - gap)),
        ((l + gap, b), (rt - gap, b)),
        ((l, mid + gap), (l, b - gap)),
        ((l, t + gap), (l, mid - gap)),
        ((l + gap, mid), (rt - gap, mid)),
    ];
    lines
        .into_iter()
        .enumerate()
        .filter(|(bit, _)| lit >> bit & 1 == 1)
        .map(|(_, (a, b))| Stroke { a, b, r })
        .collect()
}

/// How much of the wide picture's width the digits take: they are 0.88 by 0.31 of a square,
/// and a third of the width is all the height there is.
const WIDE_FILL: f64 = 0.86;

/// How far the halo reaches, in units of the picture's width.
const GLOW_REACH: f64 = 0.04;

/// Draws the clock at `s` seconds since local midnight, its longer side `size` pixels
/// (see [`Look::picture`]).
#[must_use]
pub fn draw(look: Look, s: f64, size: u32) -> Frame {
    draw_with_light(look, s, size, None)
}

/// Draws the clock with optional [`crate::room_light::LightAdaptation`] applied (thickening
/// strokes and dropping minor ticks in bright rooms; dimming peak and warming at night).
#[must_use]
pub fn draw_with_light(
    look: Look,
    s: f64,
    size: u32,
    light: Option<crate::room_light::LightAdaptation>,
) -> Frame {
    let adapt = light.unwrap_or_default();
    let (width, height) = look.picture(size);
    let full = |v: Vec<Stroke>| v.into_iter().map(|s| (s, 1.0)).collect::<Vec<_>>();
    let strokes = match look.face {
        ClockFace::Analog => full(analog(s, look.seconds, adapt.drop_fine_detail)),
        ClockFace::Digital => full(digital(s, look.seconds, look.hours24)),
        ClockFace::Orbit => modern::orbit(s, look.seconds),
        ClockFace::Pulse => modern::pulse(s, look.seconds, look.hours24),
    };
    // Everything is laid out in a unit square; a wide picture takes the square's middle
    // band, shrunk to fit, and puts it in its own middle.
    let (scale, lift) = if height == width {
        (1.0, 0.0)
    } else {
        (WIDE_FILL, 0.5 - f64::from(height) / f64::from(width) / 2.0)
    };
    let stroke_scale = f64::from(adapt.stroke_scale);
    let glow = f64::from(if look.glow.is_finite() {
        look.glow
    } else {
        0.0
    })
    .clamp(0.0, 1.0);
    let reach = GLOW_REACH * scale;
    let px = 1.0 / f64::from(width.max(1));
    let margin = if glow > 0.0 { reach } else { 0.5 * px };
    let strokes: Vec<(Stroke, f64, [f64; 4])> = strokes
        .into_iter()
        .map(|(s, lum)| {
            let place =
                |p: (f64, f64)| (0.5 + (p.0 - 0.5) * scale, 0.5 + (p.1 - 0.5) * scale - lift);
            let s = Stroke {
                a: place(s.a),
                b: place(s.b),
                r: s.r * scale * stroke_scale,
            };
            let pad = s.r + margin;
            let bounds = [
                s.a.0.min(s.b.0) - pad,
                s.a.0.max(s.b.0) + pad,
                s.a.1.min(s.b.1) - pad,
                s.a.1.max(s.b.1) + pad,
            ];
            (s, lum.clamp(0.0, 1.0), bounds)
        })
        .collect();
    let rim = (look.face == ClockFace::Analog).then_some((RIM.0, RIM.1 * stroke_scale));
    let channel = |v: f32| (f64::from(v.clamp(0.0, 1.0)) * 255.0).round();
    let (r, g, b) = (
        channel(look.color[0]),
        channel(look.color[1]),
        channel(look.color[2]),
    );
    let alpha = f64::from(look.color[3].clamp(0.0, 1.0)) * 255.0;
    let mut frame = Frame::from_fn_shared(width, height, move |x, y| {
        let p = ((f64::from(x) + 0.5) * px, (f64::from(y) + 0.5) * px);
        let shade = |d: f64| {
            // One pixel of soft edge: fully lit half a pixel inside, clear half a pixel
            // outside.
            let mut cover = (0.5 - d / px).clamp(0.0, 1.0);
            if glow > 0.0 && d > 0.0 {
                // A halo that is strongest at the stroke and gone at `reach`, never as bright
                // as the stroke itself so the digits keep their shape.
                let fall = (1.0 - d / reach).clamp(0.0, 1.0);
                cover = cover.max(0.6 * glow * fall * fall);
            }
            cover
        };
        let mut cover = 0.0_f64;
        for (s, lum, bounds) in &strokes {
            if p.0 < bounds[0] || p.0 > bounds[1] || p.1 < bounds[2] || p.1 > bounds[3] {
                continue;
            }
            let contribution = lum * shade(s.distance(p));
            if contribution > cover {
                cover = contribution;
            }
        }
        if let Some((radius, half)) = rim {
            cover = cover.max(shade(((p.0 - 0.5).hypot(p.1 - 0.5) - radius).abs() - half));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let a = (alpha * cover).round() as u8;
        if a == 0 {
            return [0, 0, 0, 0];
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        [r as u8, g as u8, b as u8, a]
    });
    if let Some(light) = light {
        light.apply_to_frame(&mut frame);
    }
    frame
}

/// A clock as a frame source.
pub struct ClockSource {
    look: Look,
    clock: Box<dyn WallClock>,
    light: Option<crate::room_light::LightAdaptation>,
    drawn: Option<(u32, Arc<Frame>)>,
}

impl ClockSource {
    /// A clock that reads the time from `clock`.
    #[must_use]
    pub fn new(look: Look, clock: Box<dyn WallClock>) -> Self {
        Self {
            look,
            clock,
            light: None,
            drawn: None,
        }
    }
}

impl FrameSource for ClockSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        let s = self.clock.seconds_of_day();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let second = s.floor() as u32;
        let key = if !self.look.seconds
            && matches!(self.look.face, ClockFace::Digital | ClockFace::Pulse)
        {
            (second / 60) * 60
        } else {
            second
        };
        match &self.drawn {
            Some((at, frame)) if *at == key => Some(frame.clone()),
            _ => {
                let frame = Arc::new(draw_with_light(
                    self.look,
                    f64::from(key),
                    self.look.size(),
                    self.light,
                ));
                self.drawn = Some((key, frame.clone()));
                Some(frame)
            }
        }
    }
    fn is_live(&self) -> bool {
        true
    }
    fn rests(&self) -> bool {
        true
    }
    fn configure(&mut self, kind: &SourceKind) {
        if let Some(look) = Look::of(kind) {
            if look != self.look {
                self.look = look;
                self.drawn = None;
            }
        }
    }
    fn set_room_light(&mut self, adapt: Option<crate::room_light::LightAdaptation>) {
        if adapt != self.light {
            self.light = adapt;
            self.drawn = None;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];

    fn look(face: ClockFace, seconds: bool, hours24: bool) -> Look {
        Look {
            face,
            seconds,
            hours24,
            color: WHITE,
            glow: 0.0,
            wide: false,
        }
    }

    #[test]
    fn wide_digits_fill_a_wide_picture_and_are_not_squashed() {
        // 20:08: every digit as wide as a digit gets (a 1 lights only its right side).
        let mut l = look(ClockFace::Digital, false, true);
        l.wide = true;
        assert_eq!(l.picture(768), (768, 256));
        assert_eq!(look(ClockFace::Analog, true, true).picture(512), (512, 512));
        let hands = Look {
            wide: true,
            ..look(ClockFace::Analog, true, true)
        };
        assert_eq!(hands.picture(512), (512, 512), "hands stay round");
        let f = draw(l, time(20, 8, 0), 768);
        assert_eq!((f.width, f.height), (768, 256));
        // The lit pixels: their bounding box.
        let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
        for (i, p) in f.rgba.chunks(4).enumerate() {
            if p[3] > 0 {
                #[allow(clippy::cast_possible_truncation)]
                let (x, y) = (i as u32 % f.width, i as u32 / f.width);
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
        let (w, h) = (f64::from(x1 - x0), f64::from(y1 - y0));
        assert!(w > 0.7 * 768.0 && h > 0.8 * 256.0, "fills it: {w} by {h}");
        assert!(y0 > 4 && y1 < 252 && x0 > 30 && x1 < 738, "inside it");
        assert!((y0 + y1).abs_diff(256) < 6, "in the middle");
        // A digit is twice as tall as wide, as in the square picture: four digits and a
        // colon are about 2.8 times as wide as tall.
        assert!((w / h - 2.8).abs() < 0.25, "{}", w / h);
        // The source draws at the size its look asks for.
        let mut src = ClockSource::new(l, Box::new(FixedClock(time(20, 8, 0))));
        let frame = src.frame(0.0).unwrap();
        assert_eq!(
            (frame.width, frame.height),
            (CLOCK_SIZE * 3 / 2, CLOCK_SIZE / 2)
        );
    }

    #[test]
    fn a_glow_surrounds_the_strokes_and_never_outshines_them() {
        let plain = look(ClockFace::Digital, false, true);
        let glowing = Look { glow: 1.0, ..plain };
        let (a, b) = (
            draw(plain, time(8, 8, 0), 256),
            draw(glowing, time(8, 8, 0), 256),
        );
        let lit_in = |f: &Frame| f.rgba.chunks(4).filter(|p| p[3] > 0).count();
        assert!(lit_in(&b) > lit_in(&a) * 2, "a halo adds lit pixels");
        for (p, q) in a.rgba.chunks(4).zip(b.rgba.chunks(4)) {
            assert!(q[3] >= p[3], "it only adds light");
            if p[3] == 0 {
                assert!(q[3] <= 154, "the halo is dimmer than a stroke: {}", q[3]);
            }
        }
        // Far from any stroke it is still clear, and nonsense is no glow at all.
        assert_eq!(lit(&b, 0.02, 0.05), 0);
        let odd = Look {
            glow: f32::NAN,
            ..plain
        };
        assert_eq!(draw(odd, time(8, 8, 0), 256), a);
    }

    /// Alpha at a point given in units of the picture's side.
    fn lit(f: &Frame, x: f64, y: f64) -> u8 {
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
    fn times_are_read_from_text() {
        assert_eq!(parse_time("10:10:30"), Some(time(10, 10, 30)));
        assert_eq!(parse_time(" 7:05 "), Some(time(7, 5, 0)));
        assert_eq!(parse_time("00:00:00"), Some(0.0));
        assert_eq!(parse_time("23:59:59"), Some(86_399.0));
        for bad in [
            "",
            "10",
            "24:00",
            "10:60",
            "10:10:60",
            "10:10:10:10",
            "a:b",
            "10:",
            "100:10",
            "10:010",
            "-1:00",
            "10:10:",
        ] {
            assert_eq!(parse_time(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn clocks_stay_within_the_day() {
        assert_eq!(FixedClock(time(25, 0, 0)).seconds_of_day(), 3600.0);
        assert_eq!(FixedClock(-60.0).seconds_of_day(), 86_340.0);
        let now = SystemClock.seconds_of_day();
        assert!((0.0..DAY).contains(&now), "{now}");
    }

    #[test]
    fn the_hands_point_at_the_time() {
        // three o'clock: the hour hand to the right, the minute hand up, the second hand up
        let f = draw(look(ClockFace::Analog, true, true), time(3, 0, 0), 256);
        assert_eq!(lit(&f, 0.5 + 0.15, 0.5), 255, "hour hand");
        assert_eq!(lit(&f, 0.5, 0.5 - 0.30), 255, "minute hand");
        assert_eq!(lit(&f, 0.5 - 0.15, 0.5 + 0.15), 0, "nothing lower left");
        assert_eq!(lit(&f, 0.5, 0.5 + 0.30), 0, "nothing straight down");
        assert_eq!(lit(&f, 0.5, 0.5), 255, "the hub");
        assert_eq!(lit(&f, 0.5 + 0.47, 0.5), 255, "the rim");
        assert_eq!(lit(&f, 0.5, 0.5 - 0.41), 255, "the tick at twelve");
        assert_eq!(lit(&f, 0.02, 0.02), 0, "clear outside the rim");

        // half past six: the hour hand between six and seven, the minute hand down
        let f = draw(look(ClockFace::Analog, false, true), time(6, 30, 0), 256);
        assert_eq!(lit(&f, 0.5, 0.5 + 0.30), 255, "minute hand down");
        let (hx, hy) = at(6.5 / 12.0, 0.18);
        assert_eq!(lit(&f, hx, hy), 255, "hour hand half way to seven");
        assert_eq!(lit(&f, 0.5, 0.5 - 0.30), 0);
    }

    #[test]
    fn the_second_hand_is_there_only_when_asked_for_and_ticks() {
        let with = draw(look(ClockFace::Analog, true, true), time(12, 0, 15), 256);
        let without = draw(look(ClockFace::Analog, false, true), time(12, 0, 15), 256);
        assert_eq!(
            lit(&with, 0.5 + 0.30, 0.5),
            255,
            "fifteen seconds: to the right"
        );
        assert_eq!(lit(&without, 0.5 + 0.30, 0.5), 0);
        // it stands on the whole second
        let a = draw(look(ClockFace::Analog, true, true), 15.0, 128);
        let b = draw(look(ClockFace::Analog, true, true), 15.9, 128);
        let (x, y) = at(15.0 / 60.0, 0.37);
        assert_eq!(lit(&a, x, y), lit(&b, x, y));
    }

    #[test]
    fn digits_show_the_time_in_both_styles() {
        let d = |v: &[i8]| -> Vec<Option<u8>> {
            v.iter().map(|&x| u8::try_from(x).ok()).collect::<Vec<_>>()
        };
        assert_eq!(
            glyphs(time(10, 10, 30), true, true),
            d(&[1, 0, -1, 1, 0, -1, 3, 0])
        );
        assert_eq!(glyphs(time(7, 5, 9), false, true), d(&[0, 7, -1, 0, 5]));
        assert_eq!(glyphs(time(0, 0, 0), false, true), d(&[0, 0, -1, 0, 0]));
        assert_eq!(
            glyphs(time(23, 59, 59), true, true),
            d(&[2, 3, -1, 5, 9, -1, 5, 9])
        );
        // twelve hours: midnight and noon are 12, no leading zero
        assert_eq!(glyphs(time(0, 5, 0), false, false), d(&[1, 2, -1, 0, 5]));
        assert_eq!(glyphs(time(12, 0, 0), false, false), d(&[1, 2, -1, 0, 0]));
        assert_eq!(glyphs(time(13, 30, 0), false, false), d(&[10, 1, -1, 3, 0]));
        assert_eq!(glyphs(time(22, 0, 0), false, false), d(&[1, 0, -1, 0, 0]));
        assert_eq!(glyphs(time(9, 0, 0), false, false), d(&[10, 9, -1, 0, 0]));
        assert_eq!(
            glyphs(DAY + 60.0, false, true),
            d(&[0, 0, -1, 0, 1]),
            "wraps"
        );
    }

    #[test]
    fn every_digit_lights_its_own_strokes() {
        let count = |n: usize| SEGMENTS[n].count_ones();
        assert_eq!(
            (0..10).map(count).collect::<Vec<_>>(),
            [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]
        );
        let all: std::collections::HashSet<u8> = SEGMENTS.into_iter().collect();
        assert_eq!(all.len(), 10, "no two digits look the same");
        // 08:08:08 is three zeros and three eights, two dots a colon; 11:11 two a digit
        assert_eq!(digital(time(8, 8, 8), true, true).len(), 3 * (6 + 7) + 4);
        assert_eq!(digital(time(11, 11, 0), false, true).len(), 4 * 2 + 2);
        assert_eq!(
            digital(time(1, 11, 0), false, false).len(),
            3 * 2 + 2,
            "blank lead"
        );
    }

    #[test]
    fn digits_fit_the_picture_and_sit_in_the_middle() {
        for (seconds, hours24, t) in [
            (true, true, time(8, 8, 8)),
            (false, true, time(8, 8, 0)),
            (true, true, time(20, 8, 8)),
        ] {
            let strokes = digital(t, seconds, hours24);
            let xs = strokes.iter().flat_map(|s| [s.a.0 - s.r, s.b.0 + s.r]);
            let (lo, hi) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
            assert!(lo > 0.04 && hi < 0.96, "{lo} {hi}");
            assert!((lo + hi - 1.0).abs() < 0.02, "centred: {lo} {hi}");
            let ys = strokes.iter().flat_map(|s| [s.a.1 - s.r, s.b.1 + s.r]);
            let (lo, hi) = ys.fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
            assert!(
                lo > 0.1 && hi < 0.9 && (lo + hi - 1.0).abs() < 0.02,
                "{lo} {hi}"
            );
        }
        let f = draw(look(ClockFace::Digital, false, true), time(11, 11, 0), 256);
        assert_eq!(lit(&f, 0.02, 0.5), 0);
        assert!(f.rgba.chunks(4).any(|p| p[3] == 255));
        assert!(f.rgba.chunks(4).filter(|p| p[3] > 0).count() < 256 * 256 / 4);
    }

    #[test]
    fn the_colour_is_honoured_and_the_rest_is_clear() {
        let mut l = look(ClockFace::Analog, true, true);
        l.color = [0.0, 1.0, 0.0, 0.5];
        let f = draw(l, time(3, 0, 0), 128);
        for p in f.rgba.chunks(4) {
            if p[3] > 0 {
                assert_eq!((p[0], p[1], p[2]), (0, 255, 0));
                assert!(p[3] <= 128);
            } else {
                assert_eq!(p, [0, 0, 0, 0]);
            }
        }
        assert!(f.rgba.chunks(4).any(|p| p[3] == 128));
        // out-of-range colours are tamed
        l.color = [7.0, -1.0, f32::NAN, 2.0];
        let f = draw(l, 0.0, 64);
        assert!(f
            .rgba
            .chunks(4)
            .any(|p| p[3] == 255 && p[0] == 255 && p[1] == 0));
    }

    struct Steps(Vec<f64>);

    impl WallClock for Steps {
        fn seconds_of_day(&mut self) -> f64 {
            if self.0.len() > 1 {
                self.0.remove(0)
            } else {
                self.0[0]
            }
        }
    }

    #[test]
    fn it_redraws_when_the_second_changes_and_not_before() {
        let clock = Steps(vec![10.1, 10.6, 10.99, 11.0, 11.5]);
        let mut src = ClockSource::new(look(ClockFace::Analog, true, true), Box::new(clock));
        let a = src.frame(0.0).unwrap();
        assert_eq!((a.width, a.height), (CLOCK_SIZE, CLOCK_SIZE));
        let b = src.frame(1.0).unwrap();
        let c = src.frame(2.0).unwrap();
        assert!(
            Arc::ptr_eq(&a, &b) && Arc::ptr_eq(&b, &c),
            "the same second"
        );
        let d = src.frame(3.0).unwrap();
        assert!(!Arc::ptr_eq(&c, &d), "the next second");
        assert_ne!(*c, *d, "the second hand moved");
        assert!(Arc::ptr_eq(&d, &src.frame(4.0).unwrap()));
        assert!(src.is_live() && src.rests());
    }

    #[test]
    fn new_settings_redraw_it_and_other_kinds_are_ignored() {
        let mut src = ClockSource::new(
            look(ClockFace::Analog, true, true),
            Box::new(FixedClock(time(10, 10, 30))),
        );
        let a = src.frame(0.0).unwrap();
        let kind = |face| SourceKind::Clock {
            face,
            seconds: true,
            hours24: true,
            color: WHITE,
            glow: 0.0,
            wide: false,
        };
        src.configure(&kind(ClockFace::Analog));
        assert!(Arc::ptr_eq(&a, &src.frame(0.0).unwrap()), "nothing changed");
        src.configure(&SourceKind::Solid { color: WHITE });
        assert!(Arc::ptr_eq(&a, &src.frame(0.0).unwrap()), "not a clock");
        src.configure(&kind(ClockFace::Digital));
        let b = src.frame(0.0).unwrap();
        assert_ne!(*a, *b);
        assert_eq!(
            Look::of(&kind(ClockFace::Digital)).unwrap().face,
            ClockFace::Digital
        );
        assert_eq!(Look::of(&SourceKind::Solid { color: WHITE }), None);
    }

    #[test]
    fn the_wall_clock_can_be_held_still() {
        // The variable is read when a clock is made; this test is the only one that sets it.
        std::env::set_var(FIXED_TIME_VAR, "10:10:30");
        assert_eq!(wall_clock().seconds_of_day(), time(10, 10, 30));
        std::env::set_var(FIXED_TIME_VAR, "nonsense");
        assert!((0.0..DAY).contains(&wall_clock().seconds_of_day()));
        std::env::remove_var(FIXED_TIME_VAR);
        assert!((0.0..DAY).contains(&wall_clock().seconds_of_day()));
    }

    #[test]
    fn room_light_adaptation_thickens_bright_clock_and_dims_dark_clock() {
        let mut dark_look = look(ClockFace::Digital, false, true);
        dark_look.color = [0.25, 0.25, 0.25, 1.0];
        let base_bright = draw(dark_look, time(12, 34, 0), 128);
        let bright = draw_with_light(
            dark_look,
            time(12, 34, 0),
            128,
            Some(crate::room_light::LightAdaptation::for_luma(0.9)),
        );
        let lit = |f: &Frame| f.rgba.chunks(4).filter(|p| p[3] > 0).count();
        let max_red = |f: &Frame| {
            f.rgba
                .chunks(4)
                .filter(|p| p[3] > 0)
                .map(|p| p[0])
                .max()
                .unwrap_or(0)
        };
        assert!(
            lit(&bright) > lit(&base_bright),
            "bright room adaptation must thicken strokes"
        );
        assert!(
            max_red(&bright) > max_red(&base_bright),
            "bright room floor must raise dark stroke level"
        );

        let night_look = look(ClockFace::Digital, false, true);
        let base_night = draw(night_look, time(12, 34, 0), 128);
        let night = draw_with_light(
            night_look,
            time(12, 34, 0),
            128,
            Some(crate::room_light::LightAdaptation::for_luma(0.02)),
        );
        assert!(
            max_red(&night) < max_red(&base_night),
            "dark room peak must fall"
        );
        let max_blue = night
            .rgba
            .chunks(4)
            .filter(|p| p[3] > 0)
            .map(|p| p[2])
            .max()
            .unwrap_or(0);
        assert!(max_red(&night) > max_blue, "dark room should warm white");
    }
}
