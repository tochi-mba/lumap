//! The four art faces: Word (a word clock), Split flap (a split-flap board), Sun horizon (the
//! day's arc of daylight) and Bauhaus (a Swiss poster).
//!
//! Unlike the stroke faces they are drawn on the light canvas the panels use
//! ([`crate::status::canvas`]): shapes by their signed distance and letters in the built-in
//! Inter, light adding up as it does on a wall and clear wherever nothing is drawn. Every face
//! takes the clock's colour, its glow, the room light's stroke weight, and leaves its faint
//! marks out in a bright room (`fine` false).
//!
//! This file holds what they share and the word clock; [`super::flap`] the split-flap board
//! and [`super::poster`] the horizon and the poster.

use super::{Look, DAY};
use crate::status::canvas::{Canvas, Ink, Rgb};
use crate::Frame;
use ab_glyph::FontRef;
use lumap_core::project::ClockFace;
use lumap_core::sun::SunTimes;
use std::fmt::Write as _;

/// How bright an unlit letter or minute dot of the word clock is: there to read the board by,
/// far below the lit words.
pub(super) const GHOST: f32 = 0.12;

/// What every art face is painted with.
pub(super) struct Paint {
    /// The picture's width and height in pixels.
    pub w: f32,
    pub h: f32,
    /// The clock's colour and how strong it is.
    color: Rgb,
    alpha: f32,
    /// The halo, 0 to 1.
    pub glow: f32,
    /// Stroke weight: thicker in a bright room.
    pub stroke: f32,
    /// The faint marks are drawn (false in a bright room).
    pub fine: bool,
    font: Option<FontRef<'static>>,
}

impl Paint {
    fn new(look: Look, (w, h): (u32, u32), fine: bool, stroke: f32) -> Self {
        let tame = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            w: w as f32,
            h: h as f32,
            color: [
                tame(look.color[0]),
                tame(look.color[1]),
                tame(look.color[2]),
            ],
            alpha: tame(look.color[3]),
            glow: tame(look.glow),
            stroke: if stroke.is_finite() {
                stroke.clamp(0.5, 3.0)
            } else {
                1.0
            },
            fine,
            font: crate::banner::layout::font(),
        }
    }

    /// The picture's shorter side.
    pub fn short(&self) -> f32 {
        self.w.min(self.h)
    }

    /// How far a halo reaches, in pixels (nothing without a glow).
    pub fn reach(&self) -> f32 {
        if self.glow > 0.0 {
            0.035 * self.short()
        } else {
            0.0
        }
    }

    /// The clock's light at `lum` of its brightness, with its halo.
    pub fn lit(&self, lum: f32) -> Ink {
        let ink = self.dim(lum);
        if self.glow > 0.0 {
            ink.glow(0.6 * self.glow, self.reach())
        } else {
            ink
        }
    }

    /// The clock's light at `lum`, without a halo: plates and ghosts.
    pub fn dim(&self, lum: f32) -> Ink {
        Ink::new(self.color, self.alpha * lum.clamp(0.0, 1.0))
    }

    /// Writes `text` with its capitals' middle at `at` (see [`Canvas::text`]); nothing if the
    /// built-in font did not load. Returns how wide it was.
    pub fn text(
        &self,
        canvas: &mut Canvas,
        text: &str,
        at: (f32, f32),
        size: f32,
        align: f32,
        ink: Ink,
    ) -> f32 {
        match &self.font {
            Some(f) => canvas.text(f, text, at, size, align, 0.0, ink),
            None => 0.0,
        }
    }

    /// How wide `text` is at `size` (a guess of 0.62 of the size a letter without the font).
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        match &self.font {
            Some(f) => Canvas::measure(f, text, size, 0.0),
            None => 0.62 * size * text.chars().count() as f32,
        }
    }
}

/// Hours, minutes and seconds of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hms {
    pub h: u32,
    pub m: u32,
    pub s: u32,
}

/// The time of day at `s` seconds since midnight.
pub(super) fn hms(s: f64) -> Hms {
    let whole = s.rem_euclid(DAY).floor() as u32;
    Hms {
        h: whole / 3600,
        m: whole / 60 % 60,
        s: whole % 60,
    }
}

/// The hour as written: `09` and `21` on a 24-hour clock, `9` (and 12 for midnight and noon)
/// on a 12-hour one.
pub(super) fn hour_text(h: u32, hours24: bool) -> String {
    if hours24 {
        format!("{:02}", h % 24)
    } else {
        match h % 12 {
            0 => "12".to_string(),
            v => v.to_string(),
        }
    }
}

/// The time as written: `9:41`, `09:41`, or with `:20` seconds after.
pub(super) fn clock_text(t: Hms, seconds: bool, hours24: bool) -> String {
    let mut out = format!("{}:{:02}", hour_text(t.h, hours24), t.m);
    if seconds {
        let _ = write!(out, ":{:02}", t.s);
    }
    out
}

/// Whether `face` is one of the art faces drawn here.
pub(super) fn is_art(face: ClockFace) -> bool {
    matches!(
        face,
        ClockFace::Word | ClockFace::SplitFlip | ClockFace::SolarHorizon | ClockFace::Bauhaus
    )
}

/// Draws an art face at `s` seconds since midnight in a picture `w` by `h`.
pub(super) fn draw_art(
    look: Look,
    s: f64,
    size: (u32, u32),
    fine: bool,
    stroke: f32,
    sun: Option<SunTimes>,
) -> Frame {
    paint_art(look, s, size, fine, stroke, sun).into_frame(1.0)
}

/// The light of [`draw_art`]'s picture, before it becomes one.
pub(super) fn paint_art(
    look: Look,
    s: f64,
    (w, h): (u32, u32),
    fine: bool,
    stroke: f32,
    sun: Option<SunTimes>,
) -> Canvas {
    let p = Paint::new(look, (w, h), fine, stroke);
    let mut canvas = Canvas::new(w, h);
    match look.face {
        ClockFace::Word => word(&mut canvas, &p, s),
        ClockFace::SplitFlip => super::flap::split_flip(&mut canvas, &p, look, s),
        ClockFace::SolarHorizon => super::poster::solar_horizon(&mut canvas, &p, look, s, sun),
        ClockFace::Bauhaus => super::poster::bauhaus(&mut canvas, &p, look, s),
        _ => {}
    }
    canvas
}

/// Whether a face's picture changes only when the minute does (so a source redraws it once a
/// minute): the word clock always, the faces that write the time when seconds are off.
pub(super) fn minute_resolution(face: ClockFace, seconds: bool) -> bool {
    match face {
        ClockFace::Word => true,
        ClockFace::Analog | ClockFace::Orbit => false,
        _ => !seconds,
    }
}

/// Which picture a source shows at `s` seconds since midnight, and the moment to draw it at:
/// one a second, one a minute (see [`minute_resolution`]), and a few a second while a
/// split-flap tile turns over.
pub(super) fn frame_key(look: Look, s: f64) -> (u64, f64) {
    let s = s.rem_euclid(DAY);
    let whole = s.floor() as u64;
    if look.face == ClockFace::SplitFlip {
        if let Some(step) = super::flap::flip_step(look.seconds, s) {
            return (whole * 100 + step, super::flap::step_time(whole, step));
        }
    }
    let base = if minute_resolution(look.face, look.seconds) {
        whole / 60 * 60
    } else {
        whole
    };
    (base * 100, base as f64)
}

/// The word clock's letters: eleven across, ten down.
pub(super) const GRID: [&str; 10] = [
    "ITRISAHALFX",
    "QUARTERJTEN",
    "TWENTYXFIVE",
    "TOMPASTKONE",
    "TWOLTHREEUD",
    "FOURFIVESIX",
    "SEVENYEIGHT",
    "NINETWELVEX",
    "TENZELEVENS",
    "LEOCLOCKRNS",
];

/// One word on the board: its row, the column it starts at, and how many letters it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WordAt {
    pub row: usize,
    pub col: usize,
    pub len: usize,
}

impl WordAt {
    const fn at(row: usize, col: usize, len: usize) -> Self {
        Self { row, col, len }
    }

    /// The word's letters, as the board spells them.
    #[cfg(test)]
    pub fn text(self) -> &'static str {
        &GRID[self.row][self.col..self.col + self.len]
    }

    /// Whether the word covers the letter at `row`, `col`.
    pub fn has(self, row: usize, col: usize) -> bool {
        row == self.row && (self.col..self.col + self.len).contains(&col)
    }
}

const IT: WordAt = WordAt::at(0, 0, 2);
const IS: WordAt = WordAt::at(0, 3, 2);
const A: WordAt = WordAt::at(0, 5, 1);
const HALF: WordAt = WordAt::at(0, 6, 4);
const QUARTER: WordAt = WordAt::at(1, 0, 7);
const TEN: WordAt = WordAt::at(1, 8, 3);
const TWENTY: WordAt = WordAt::at(2, 0, 6);
const FIVE: WordAt = WordAt::at(2, 7, 4);
const TO: WordAt = WordAt::at(3, 0, 2);
const PAST: WordAt = WordAt::at(3, 3, 4);
const OCLOCK: WordAt = WordAt::at(9, 2, 6);
/// The hours, one to twelve.
const HOURS: [WordAt; 12] = [
    WordAt::at(3, 8, 3),
    WordAt::at(4, 0, 3),
    WordAt::at(4, 4, 5),
    WordAt::at(5, 0, 4),
    WordAt::at(5, 4, 4),
    WordAt::at(5, 8, 3),
    WordAt::at(6, 0, 5),
    WordAt::at(6, 6, 5),
    WordAt::at(7, 0, 4),
    WordAt::at(8, 0, 3),
    WordAt::at(8, 4, 6),
    WordAt::at(7, 4, 6),
];

/// The words lit at `h:m`, to the five minutes below: `IT IS TEN PAST NINE` at 9:10 to 9:14,
/// `IT IS TWENTY TO TEN` at 9:40, `IT IS TWELVE OCLOCK` at midnight and noon.
pub(super) fn phrase(h: u32, m: u32) -> Vec<WordAt> {
    let bucket = (m % 60) / 5;
    let mut out = vec![IT, IS];
    match bucket {
        0 => {}
        1 | 11 => out.push(FIVE),
        2 | 10 => out.push(TEN),
        3 | 9 => out.extend([A, QUARTER]),
        4 | 8 => out.push(TWENTY),
        5 | 7 => out.extend([TWENTY, FIVE]),
        _ => out.push(HALF),
    }
    match bucket {
        0 => {}
        1..=6 => out.push(PAST),
        _ => out.push(TO),
    }
    let hour = (h + u32::from(bucket >= 7)) % 12;
    out.push(HOURS[((hour + 11) % 12) as usize]);
    if bucket == 0 {
        out.push(OCLOCK);
    }
    out
}

/// Where the word clock's board sits in a square of side `u`: its left, its top and the side
/// of one letter's cell.
pub(super) fn word_board(u: f32) -> (f32, f32, f32) {
    let cell = u * 0.76 / 11.0;
    ((u - 11.0 * cell) / 2.0, (u - 10.0 * cell) / 2.0, cell)
}

/// The corner where minute dot `i` (0 to 3, clockwise from the top left) sits in a square of
/// side `u`.
pub(super) fn minute_dot(u: f32, i: usize) -> (f32, f32) {
    let inset = u * 0.06;
    [
        (inset, inset),
        (u - inset, inset),
        (u - inset, u - inset),
        (inset, u - inset),
    ][i % 4]
}

/// The words of the time in one line, as on a shelf too low for the board.
fn word_line(c: &mut Canvas, p: &Paint, t: Hms) {
    let words: Vec<&str> = phrase(t.h, t.m)
        .into_iter()
        .map(|w| &GRID[w.row][w.col..w.col + w.len])
        .collect();
    let line = words.join(" ");
    let size = (p.h * 0.62).min(p.w * 0.92 / p.measure(&line, 1000.0).max(1.0) * 1000.0);
    p.text(c, &line, (p.w / 2.0, p.h * 0.46), size, 0.5, p.lit(1.0));
    let r = p.h * 0.022 * p.stroke;
    for i in 0..4 {
        let x = p.w / 2.0 + (i as f32 - 1.5) * p.h * 0.16;
        let ink = if i < t.m % 5 {
            p.lit(1.0)
        } else {
            p.dim(GHOST)
        };
        if i < t.m % 5 || p.fine {
            c.disc(x, p.h * 0.9, r, ink);
        }
    }
}

/// The word clock: the words of the time lit, the other letters faint (gone in a bright room),
/// and a dot in a corner for each minute past the five.
fn word(c: &mut Canvas, p: &Paint, s: f64) {
    let t = hms(s);
    if p.w > p.h * 2.5 {
        word_line(c, p, t);
        return;
    }
    let lit = phrase(t.h, t.m);
    let u = p.short();
    let (ox, oy) = ((p.w - u) / 2.0, (p.h - u) / 2.0);
    let (left, top, cell) = word_board(u);
    let size = cell * 0.62;
    let (on, off) = (p.lit(1.0), p.dim(GHOST));
    let mut letter = [0u8; 4];
    for (row, line) in GRID.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let is_lit = lit.iter().any(|w| w.has(row, col));
            if !is_lit && !p.fine {
                continue;
            }
            let at = (
                ox + left + (col as f32 + 0.5) * cell,
                oy + top + (row as f32 + 0.5) * cell,
            );
            let ink = if is_lit { on } else { off };
            p.text(c, ch.encode_utf8(&mut letter), at, size, 0.5, ink);
        }
    }
    let r = u * 0.012 * p.stroke;
    for i in 0..4 {
        let (x, y) = minute_dot(u, i);
        if (i as u32) < t.m % 5 {
            c.disc(ox + x, oy + y, r, on);
        } else if p.fine {
            c.disc(ox + x, oy + y, r, off);
        }
    }
}
