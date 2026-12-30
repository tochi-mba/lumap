//! The time of day as a picture: a clock with hands, or digits, or one of the art faces
//! ([`ClockFace::Word`], [`ClockFace::SplitFlip`], [`ClockFace::SolarHorizon`],
//! [`ClockFace::Bauhaus`]) drawn on the light canvas in `art`.
//!
//! Everything is drawn from line segments with round ends (hands, ticks, the seven strokes of a
//! digit), so it needs no font and stays sharp at any size. The picture is clear where nothing
//! is drawn: on a wall that is no light. It is redrawn when the second changes and not before.
//!
//! The time comes through [`WallClock`], so tests and renders can hold it still
//! (`LUMAP_CLOCK_TIME=10:10:30`; a clock held still also holds its date at the March equinox,
//! so the sun horizon's arc stands still too).

use crate::widget::motion::drift;
use crate::widget::stage::Stage;
use crate::{Frame, FrameSource, ShownPlace};
use lumap_core::clock_hour_moment::{HourMomentSettings, HourMomentState};
use lumap_core::project::{ClockFace, Project, SourceKind};
use lumap_core::sun::{SunLocation, SunTimes};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Side of the square the clock is drawn in, in pixels.
pub const CLOCK_SIZE: u32 = 512;

/// The environment variable that holds every clock at one time of day (`HH:MM` or `HH:MM:SS`).
pub const FIXED_TIME_VAR: &str = "LUMAP_CLOCK_TIME";

const DAY: f64 = 86_400.0;

mod art;
mod flap;
pub mod hour_moment;
mod modern;
mod placed;
mod poster;

/// Sunrise and sunset for a clock that has not been told the show's place: six and six.
pub const DEFAULT_SUN: SunTimes = SunTimes {
    sunrise: 6.0,
    sunset: 18.0,
};

/// Noon UTC on the March equinox of 2026, the date a clock held still reads.
pub const FIXED_DATE_UNIX: i64 = 1_774_008_000;

/// Where a clock reads the time of day.
pub trait WallClock: Send {
    /// Fixed clocks have no dependency on the system time zone.
    fn ready(&self) -> bool {
        true
    }
    /// Seconds since local midnight, `0..86400`.
    fn seconds_of_day(&mut self) -> f64;
    /// Local time zone offset east of UTC in seconds.
    fn utc_offset(&mut self) -> i32 {
        0
    }
    /// Seconds since 1970 in UTC, for the date (the sun horizon's sunrise and sunset). The
    /// computer's clock unless the clock says otherwise.
    fn unix_secs(&mut self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    }
}

/// The computer's clock, in the local time zone.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl WallClock for SystemClock {
    fn ready(&self) -> bool {
        crate::live_input::localtime::ready()
    }
    fn seconds_of_day(&mut self) -> f64 {
        let utc = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        (utc + f64::from(crate::live_input::localtime::utc_offset())).rem_euclid(DAY)
    }
    fn utc_offset(&mut self) -> i32 {
        crate::live_input::localtime::utc_offset()
    }
}

/// A clock that stands still.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedClock(pub f64);

impl WallClock for FixedClock {
    fn seconds_of_day(&mut self) -> f64 {
        self.0.rem_euclid(DAY)
    }
    fn unix_secs(&mut self) -> i64 {
        FIXED_DATE_UNIX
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
    /// A picture three times as wide as tall, for the faces that can go wide
    /// ([`ClockFace::can_go_wide`]).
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
    /// for a wide face that can go wide ([`ClockFace::can_go_wide`]).
    #[must_use]
    pub fn picture(self, size: u32) -> (u32, u32) {
        if self.wide && self.face.can_go_wide() {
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

/// How wide `glyphs` are in digit widths: a digit takes 1.3 with its gap, a colon 0.7, and
/// the last gap is not counted.
fn units(glyphs: &[Option<u8>]) -> f64 {
    glyphs
        .iter()
        .map(|g| if g.is_some() { 1.3 } else { 0.7 })
        .sum::<f64>()
        - 0.3
}

/// The glyphs drawn: a twelve-hour clock's blank leading digit takes no room, so `9:41` sits
/// in the middle rather than a digit's width to the right.
fn shown(glyphs: &[Option<u8>]) -> &[Option<u8>] {
    match glyphs.first() {
        Some(Some(d)) if *d > 9 => &glyphs[1..],
        _ => glyphs,
    }
}

/// The strokes of the digits.
fn digital(s: f64, seconds: bool, hours24: bool) -> Vec<Stroke> {
    let glyphs = glyphs(s, seconds, hours24);
    // A digit is `w` wide and `2w` tall. Its size is set by the widest the time can be, so
    // the digits do not grow when 12:59 turns to 1:00; what is shown is centred.
    let w = 0.88 / units(&glyphs);
    let glyphs = shown(&glyphs);
    let r = w * 0.085;
    let (mut x, y) = (0.5 - units(glyphs) * w / 2.0, 0.5 - w);
    let mut strokes = Vec::new();
    for &g in glyphs {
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
/// strokes and dropping minor ticks in bright rooms; dimming peak and warming at night). The
/// sun horizon takes [`DEFAULT_SUN`].
#[must_use]
pub fn draw_with_light(
    look: Look,
    s: f64,
    size: u32,
    light: Option<crate::room_light::LightAdaptation>,
) -> Frame {
    draw_with_sun(look, s, size, light, Some(DEFAULT_SUN))
}

/// Draws the clock as [`draw_with_light`] does, the sun horizon with today's `sun` (`None`: a
/// day with no sunrise or no sunset).
#[must_use]
pub fn draw_with_sun(
    look: Look,
    s: f64,
    size: u32,
    light: Option<crate::room_light::LightAdaptation>,
    sun: Option<SunTimes>,
) -> Frame {
    let adapt = light.unwrap_or_default();
    let (width, height) = look.picture(size);
    if art::is_art(look.face) {
        let mut frame = art::draw_art(
            look,
            s,
            (width, height),
            !adapt.drop_fine_detail,
            adapt.stroke_scale,
            sun,
        );
        if let Some(light) = light {
            light.apply_to_frame(&mut frame);
        }
        return frame;
    }
    draw_strokes(look, s, (width, height), light)
}

/// Draws a stroke face (hands, digits, Orbit, Pulse) in a picture `width` by `height`.
fn draw_strokes(
    look: Look,
    s: f64,
    (width, height): (u32, u32),
    light: Option<crate::room_light::LightAdaptation>,
) -> Frame {
    let adapt = light.unwrap_or_default();
    let full = |v: Vec<Stroke>| v.into_iter().map(|s| (s, 1.0)).collect::<Vec<_>>();
    let fine = !adapt.drop_fine_detail;
    let wide = height != width;
    let strokes = match look.face {
        ClockFace::Analog => full(analog(s, look.seconds, adapt.drop_fine_detail)),
        // In a bright room the seconds go, and the hours and minutes grow into their room.
        ClockFace::Digital => full(digital(s, look.seconds && fine, look.hours24)),
        ClockFace::Orbit => modern::orbit(s, look.seconds, fine),
        ClockFace::Pulse => modern::pulse(
            s,
            modern::PulseOpts {
                seconds: look.seconds,
                hours24: look.hours24,
                fine,
                wide,
            },
        ),
        // Drawn on the canvas above.
        ClockFace::Word | ClockFace::SplitFlip | ClockFace::SolarHorizon | ClockFace::Bauhaus => {
            Vec::new()
        }
    };
    // Everything is laid out in a unit square; a wide picture takes the square's middle
    // band, shrunk to fit, and puts it in its own middle.
    let (scale, lift) = if wide {
        (WIDE_FILL, 0.5 - f64::from(height) / f64::from(width) / 2.0)
    } else {
        (1.0, 0.0)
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
    drawn: Option<(u64, Arc<Frame>)>,
    /// Cached hour-moment frame derived from the resting `drawn` frame.
    moment_drawn: Option<(u64, Arc<Frame>)>,
    /// Hour-moment settings and state tracker.
    hour_moment_settings: HourMomentSettings,
    hour_moment: HourMomentState,
    /// Whether the room is currently in night hours (suppresses hour moment unless allowed).
    in_night_hours: bool,
    /// Whether a show cue is currently holding this clock (suppresses hour moment).
    cue_holding: bool,
    /// Set on the first frame of an hour moment when `hour_moment_settings.sound_enabled` is on.
    pending_hour_sound: bool,
    /// The show's place (the Ambient scene's location); `None` guesses from the time zone.
    place: Option<SunLocation>,
    /// Today's sunrise and sunset, and the local day, offset and place they were worked out for.
    sun: Option<SunTimes>,
    sun_for: Option<(i64, i32, Option<SunLocation>)>,
    /// Where the clock is shown; `None` while no surface shows it.
    shown: Option<ShownPlace>,
    stage: Stage,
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
            moment_drawn: None,
            hour_moment_settings: HourMomentSettings::default(),
            hour_moment: HourMomentState::new(),
            in_night_hours: false,
            cue_holding: false,
            pending_hour_sound: false,
            place: None,
            sun: Some(DEFAULT_SUN),
            sun_for: None,
            shown: None,
            stage: Stage::default(),
        }
    }

    /// Updates this clock's hour-moment settings.
    pub fn set_hour_moment_settings(&mut self, settings: HourMomentSettings) {
        if settings != self.hour_moment_settings {
            self.hour_moment_settings = settings;
            self.moment_drawn = None;
        }
    }

    /// Returns this clock's current hour-moment settings.
    #[must_use]
    pub const fn hour_moment_settings(&self) -> HourMomentSettings {
        self.hour_moment_settings
    }

    /// Marks whether the room is currently in night hours.
    pub fn set_night_hours(&mut self, in_night_hours: bool) {
        if in_night_hours != self.in_night_hours {
            self.in_night_hours = in_night_hours;
            self.moment_drawn = None;
        }
    }

    /// Marks whether a show cue is currently holding this clock.
    pub fn set_cue_holding(&mut self, cue_holding: bool) {
        if cue_holding != self.cue_holding {
            self.cue_holding = cue_holding;
            self.moment_drawn = None;
        }
    }

    /// Returns `true` while an hour moment is actively animating.
    #[must_use]
    pub const fn is_hour_moment_active(&self) -> bool {
        self.hour_moment.is_active()
    }

    /// Returns and clears whether the latest frame crossed the hour with clock sound enabled.
    pub fn take_hour_sound_trigger(&mut self) -> bool {
        let fire = self.pending_hour_sound;
        self.pending_hour_sound = false;
        fire
    }

    fn clear_cache(&mut self) {
        self.drawn = None;
        self.moment_drawn = None;
    }

    /// Effective pixel dimensions when placed on a surface, overriding to a wide 3:1 band
    /// when `wide` is enabled on a face that supports it.
    fn effective_size(&self) -> Option<(u32, u32)> {
        let place = self.shown?;
        let place = if self.look.wide && self.look.face.can_go_wide() && place.aspect < 3.0 {
            ShownPlace {
                aspect: 3.0,
                short: place.short.min(432.0),
            }
        } else {
            place
        };
        Some(place.picture())
    }

    /// The clock at `s` seconds since midnight: at the size and shape of its surface, or as the
    /// library shows it while it has none.
    fn draw(&mut self, s: f64, t: f64) -> Arc<Frame> {
        let Some(size) = self.effective_size() else {
            let size = self.look.size();
            return Arc::new(draw_with_sun(self.look, s, size, self.light, self.sun));
        };
        let shift = drift(t, f64::from(size.0.min(size.1)));
        let adapt = self.light.unwrap_or_default();
        let mut frame = if art::is_art(self.look.face) {
            let fine = !adapt.drop_fine_detail;
            let light = art::paint_art(self.look, s, size, fine, adapt.stroke_scale, self.sun);
            let mut rgba = vec![0; size.0 as usize * size.1 as usize * 4];
            light.write_tiles_into(1.0, light.touched(), shift, &mut rgba);
            Arc::new(Frame {
                width: size.0,
                height: size.1,
                rgba,
            })
        } else {
            let scene = placed::scene(self.look, s, size, self.light);
            self.stage.paint(scene, size, None, 1.0, shift)
        };
        if let Some(light) = self.light.filter(|l| !l.is_neutral()) {
            light.apply_to_frame(Arc::make_mut(&mut frame));
        }
        frame
    }

    /// Works out today's sunrise and sunset again when the day or the place has changed since
    /// they were last worked out (only the sun horizon asks).
    fn refresh_sun(&mut self) {
        let offset = self.clock.utc_offset();
        let unix = self.clock.unix_secs();
        let day = (unix + i64::from(offset)).div_euclid(86_400);
        if self.sun_for == Some((day, offset, self.place)) {
            return;
        }
        let place = self
            .place
            .unwrap_or_else(|| SunLocation::from_utc_offset(offset));
        let sun = lumap_core::sun::sun_times_unix(place, unix, offset);
        self.sun_for = Some((day, offset, self.place));
        if sun != self.sun {
            self.sun = sun;
            self.clear_cache();
        }
    }
}

impl FrameSource for ClockSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if !self.clock.ready() {
            return None;
        }
        let s = self.clock.seconds_of_day();
        if self.look.face == ClockFace::SolarHorizon {
            self.refresh_sun();
        }
        let moment = self.hour_moment.step(
            self.look.face,
            s,
            &self.hour_moment_settings,
            self.in_night_hours,
            self.cue_holding,
        );
        if moment.trigger_sound {
            self.pending_hour_sound = true;
        }
        let (key, at) = art::frame_key(self.look, s);
        let base = if let Some((_, frame)) = self.drawn.as_ref().filter(|(drawn, _)| *drawn == key)
        {
            Arc::clone(frame)
        } else {
            let frame = self.draw(at, t);
            self.drawn = Some((key, Arc::clone(&frame)));
            self.moment_drawn = None;
            frame
        };
        if !moment.active {
            self.moment_drawn = None;
            return Some(base);
        }
        let mkey = hour_moment::moment_cache_key(key, moment.progress);
        if let Some((_, frame)) = self
            .moment_drawn
            .as_ref()
            .filter(|(drawn, _)| *drawn == mkey)
        {
            return Some(Arc::clone(frame));
        }
        let mut working = (*base).clone();
        hour_moment::apply_hour_moment(
            &mut working,
            moment,
            self.hour_moment_settings.style,
            self.look.color,
        );
        let out = Arc::new(working);
        self.moment_drawn = Some((mkey, Arc::clone(&out)));
        Some(out)
    }
    fn set_shown_place(&mut self, place: Option<ShownPlace>) -> bool {
        let before = self.effective_size();
        self.shown = place;
        let changed = self.effective_size() != before;
        if changed {
            self.clear_cache();
        }
        changed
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
                self.clear_cache();
            }
        }
    }
    fn set_room_light(&mut self, adapt: Option<crate::room_light::LightAdaptation>) {
        if adapt != self.light {
            self.light = adapt;
            self.clear_cache();
        }
    }
    fn configure_project(&mut self, project: &Project) {
        // The next sun horizon frame works the sun out again for the new place.
        self.place = project.ambient.location;
    }
}

#[cfg(test)]
mod art_tests;
#[cfg(test)]
mod hour_moment_tests;
#[cfg(test)]
mod tests;
