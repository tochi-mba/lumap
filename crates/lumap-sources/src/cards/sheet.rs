//! The sheet a card is drawn on: boxes on whole pixels, circles and stars with one soft pixel at
//! their edge, and words in lumap's own font. A height given for words is the height of their
//! capitals, so a size asked for is the size read on the wall.

use crate::Frame;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use std::f64::consts::TAU;

/// Red, green and blue.
pub(super) type Rgb = [u8; 3];

/// Inter's capital height, as a share of an em.
const CAP: f64 = 0.727;
/// From one line of words to the next, in capital heights.
const STEP: f64 = 1.62;
/// From one line of a question to the next: it is large, so it needs less air.
const TITLE_STEP: f64 = 1.42;
/// The room under the last line for what hangs below it, in capital heights.
const TAIL: f64 = 1.3;
/// Between one thing said and the next, in capital heights of the words.
const APART: f64 = 0.9;
/// How far down the question goes to keep the words large, in tenths of its size.
const TITLE_LEAST: u32 = 6;
/// The words keep at least this share of the size asked for while the question can give way.
const WORDS_KEEP: f64 = 0.72;

/// A box: left, top, right, bottom, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Area {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Area {
    pub(super) const fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub(super) fn w(self) -> f64 {
        self.x1 - self.x0
    }

    pub(super) fn h(self) -> f64 {
        self.y1 - self.y0
    }
}

/// What a line of words is for: the largest is the question, and when there is no room the last
/// of these goes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Role {
    Question,
    Where,
    Good,
    IfNot,
}

impl Role {
    const fn colour(self) -> Rgb {
        match self {
            Self::Question | Self::Good => [255; 3],
            Self::IfNot => [200; 3],
            Self::Where => [140; 3],
        }
    }

    const fn step(self) -> f64 {
        match self {
            Self::Question => TITLE_STEP,
            _ => STEP,
        }
    }
}

/// How large words may be: the question, the most and the least for the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sizes {
    pub question: f64,
    pub most: f64,
    pub least: f64,
}

/// One thing said, laid out.
#[derive(Debug, Clone)]
struct Said {
    role: Role,
    lines: Vec<String>,
    cap: f64,
    top: f64,
}

/// Words laid out in a box.
#[derive(Debug, Clone, Default)]
pub(super) struct Block {
    said: Vec<Said>,
    /// The widest line.
    pub width: f64,
    /// Everything, top to bottom.
    pub height: f64,
}

impl Block {
    /// The size of the capitals of `role`, or `None` when it found no room.
    #[cfg(test)]
    pub(super) fn cap(&self, role: Role) -> Option<f64> {
        self.said.iter().find(|s| s.role == role).map(|s| s.cap)
    }

    /// True when nothing found room.
    pub(super) fn is_empty(&self) -> bool {
        self.said.is_empty()
    }
}

/// A picture being drawn, black to begin with.
pub(super) struct Sheet {
    pub w: u32,
    pub h: u32,
    rgb: Vec<Rgb>,
    font: Option<FontRef<'static>>,
    /// What was said on it, and how high its capitals are.
    #[cfg(test)]
    pub said: Vec<(Role, f64)>,
}

/// How much of a pixel something covers whose edge is `inside` pixels beyond its middle.
fn soft(inside: f64) -> f64 {
    (inside + 0.5).clamp(0.0, 1.0)
}

fn scale_for(font: &FontRef<'_>, cap: f64) -> PxScale {
    let em = font.units_per_em().unwrap_or(1000.0);
    PxScale::from((cap / CAP) as f32 * font.height_unscaled() / em)
}

/// How wide `text` is with capitals `cap` high.
fn width_of(font: &FontRef<'_>, text: &str, cap: f64) -> f64 {
    let scaled = font.as_scaled(scale_for(font, cap));
    let mut pen = 0.0;
    let mut last = None;
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        if let Some(before) = last {
            pen += scaled.kern(before, id);
        }
        pen += scaled.h_advance(id);
        last = Some(id);
    }
    f64::from(pen)
}

/// Something to say, measured once: how wide each of its words is with capitals one pixel high.
struct Phrase<'a> {
    role: Role,
    words: Vec<(&'a str, f64)>,
    space: f64,
}

impl<'a> Phrase<'a> {
    fn new(font: &FontRef<'_>, role: Role, text: &'a str) -> Self {
        // Measured large and scaled down: every width grows evenly with the size.
        const AT: f64 = 100.0;
        let one = |text: &str| width_of(font, text, AT) / AT;
        Self {
            role,
            words: text.split_whitespace().map(|w| (w, one(w))).collect(),
            space: one(" "),
        }
    }

    /// Broken between words into lines no wider than `most`, each with its width, or `None`
    /// when a word alone is wider.
    fn wrap(&self, cap: f64, most: f64) -> Option<Vec<(String, f64)>> {
        let mut lines: Vec<(String, f64)> = Vec::new();
        for (word, one) in &self.words {
            let wide = one * cap;
            if wide > most {
                return None;
            }
            if let Some((line, so_far)) = lines.last_mut() {
                let longer = *so_far + self.space * cap + wide;
                if longer <= most {
                    line.push(' ');
                    line.push_str(word);
                    *so_far = longer;
                    continue;
                }
            }
            lines.push(((*word).to_string(), wide));
        }
        Some(lines)
    }

    /// [`Phrase::wrap`] with lines of about the same length, so that no word is left alone at
    /// the end.
    fn wrap_even(&self, cap: f64, most: f64) -> Option<Vec<(String, f64)>> {
        let mut lines = self.wrap(cap, most)?;
        if lines.len() < 2 {
            return Some(lines);
        }
        for twentieths in (10..20).rev() {
            match self.wrap(cap, most * f64::from(twentieths) / 20.0) {
                Some(tighter) if tighter.len() == lines.len() => lines = tighter,
                _ => break,
            }
        }
        Some(lines)
    }

    /// The size of its capitals when the question's are `question` and the words' are `cap`.
    fn cap(&self, question: f64, cap: f64) -> f64 {
        match self.role {
            Role::Question => question,
            Role::Where => cap * 0.8,
            Role::Good | Role::IfNot => cap,
        }
    }
}

/// `said` in a box `w` by `h` with the question `question` high and the rest `cap`, or `None`
/// when it does not fit.
fn lay_out(said: &[&Phrase<'_>], (w, h): (f64, f64), question: f64, cap: f64) -> Option<Block> {
    let mut tops = Vec::with_capacity(said.len());
    let mut height = 0.0;
    for phrase in said {
        let own = phrase.cap(question, cap);
        let lines = phrase.wrap(own, w)?.len();
        if !tops.is_empty() {
            height += cap * APART;
        }
        tops.push(height);
        height += own * (phrase.role.step() * lines.saturating_sub(1) as f64 + TAIL);
    }
    if height > h {
        return None;
    }
    let mut block = Block {
        height,
        ..Block::default()
    };
    for (phrase, top) in said.iter().zip(tops) {
        let own = phrase.cap(question, cap);
        let lines = phrase.wrap_even(own, w)?;
        block.width = lines.iter().fold(block.width, |most, l| most.max(l.1));
        block.said.push(Said {
            role: phrase.role,
            lines: lines.into_iter().map(|l| l.0).collect(),
            cap: own,
            top,
        });
    }
    Some(block)
}

/// The largest layout of `said` in a box. What cannot be read is left out, not drawn tiny or cut
/// short: first what to do, then what is good, then where it is.
fn fit(font: &FontRef<'_>, said: &[(Role, &str)], room: (f64, f64), sizes: Sizes) -> Block {
    let said: Vec<Phrase<'_>> = said
        .iter()
        .map(|&(role, text)| Phrase::new(font, role, text))
        .collect();
    for last in [Role::IfNot, Role::Good, Role::Where, Role::Question] {
        let kept: Vec<&Phrase<'_>> = said.iter().filter(|s| s.role <= last).collect();
        if kept.is_empty() {
            continue;
        }
        let keep = (sizes.most * WORDS_KEEP).max(sizes.least);
        // Large words first, and the question gives way for them; then smaller words; then a
        // question as small as the words.
        for (floor, tenths) in [
            (keep, TITLE_LEAST),
            (sizes.least, TITLE_LEAST),
            (sizes.least, 1),
        ] {
            for tenth in (tenths..=10).rev() {
                let question = sizes.question * f64::from(tenth) / 10.0;
                if question < sizes.least {
                    break;
                }
                let mut cap = sizes.most.min(question);
                while cap >= floor {
                    if let Some(block) = lay_out(&kept, room, question, cap) {
                        return block;
                    }
                    cap *= 0.94;
                }
            }
        }
    }
    Block::default()
}

impl Sheet {
    pub(super) fn new(w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        Self {
            w,
            h,
            rgb: vec![[0; 3]; w as usize * h as usize],
            font: crate::banner::layout::font(),
            #[cfg(test)]
            said: Vec::new(),
        }
    }

    pub(super) fn into_frame(self) -> Frame {
        let mut rgba = Vec::with_capacity(self.rgb.len() * 4);
        for [r, g, b] in self.rgb {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        Frame {
            width: self.w,
            height: self.h,
            rgba,
        }
    }

    /// A box of one colour. Its edges are on whole pixels: a line is as wide everywhere.
    pub(super) fn rect(&mut self, area: Area, colour: Rgb) {
        let clip = |v: f64, most: u32| (v.round().max(0.0) as usize).min(most as usize);
        let (x0, x1) = (clip(area.x0, self.w), clip(area.x1, self.w));
        let (y0, y1) = (clip(area.y0, self.h), clip(area.y1, self.h));
        if x0 >= x1 {
            return;
        }
        for y in y0..y1 {
            let row = y * self.w as usize;
            self.rgb[row + x0..row + x1].fill(colour);
        }
    }

    /// The outline of a box, `line` pixels wide and inside it.
    pub(super) fn frame(&mut self, a: Area, line: f64, colour: Rgb) {
        self.rect(
            Area {
                y1: a.y0 + line,
                ..a
            },
            colour,
        );
        self.rect(
            Area {
                y0: a.y1 - line,
                ..a
            },
            colour,
        );
        self.rect(
            Area {
                x1: a.x0 + line,
                ..a
            },
            colour,
        );
        self.rect(
            Area {
                x0: a.x1 - line,
                ..a
            },
            colour,
        );
    }

    fn lay(&mut self, x: usize, y: usize, colour: Rgb, share: f64) {
        if share <= 0.0 || x >= self.w as usize || y >= self.h as usize {
            return;
        }
        let pixel = &mut self.rgb[y * self.w as usize + x];
        for (part, over) in pixel.iter_mut().zip(colour) {
            let was = f64::from(*part);
            *part = (was + (f64::from(over) - was) * share).round() as u8;
        }
    }

    /// Lays `colour` over every pixel within `reach` of `(cx, cy)` as `share` says, given how far
    /// the pixel's middle is from there across and down.
    fn around(
        &mut self,
        (cx, cy): (f64, f64),
        reach: f64,
        colour: Rgb,
        share: impl Fn(f64, f64) -> f64,
    ) {
        let from = |c: f64| (c - reach).floor().max(0.0) as usize;
        let to = |c: f64, most: u32| ((c + reach).ceil().max(0.0) as usize).min(most as usize);
        for y in from(cy)..to(cy, self.h) {
            for x in from(cx)..to(cx, self.w) {
                let part = share(x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                self.lay(x, y, colour, part);
            }
        }
    }

    /// A circle `line` pixels wide, its middle `radius` from `at`.
    pub(super) fn ring(&mut self, at: (f64, f64), radius: f64, line: f64, colour: Rgb) {
        self.around(at, radius + line, colour, |dx, dy| {
            soft(line / 2.0 - (dx.hypot(dy) - radius).abs())
        });
    }

    /// A star of `spokes` white spokes. They come together in the middle, where they are too
    /// fine to tell apart: the grey spot there grows as the picture goes out of focus.
    pub(super) fn star(&mut self, at: (f64, f64), radius: f64, spokes: f64) {
        self.around(at, radius + 1.0, [255; 3], |dx, dy| {
            let from = dx.hypot(dy);
            let turn = (dy.atan2(dx) / TAU * spokes).rem_euclid(1.0);
            // How far inside a spoke, which is half of each turn, along the circle it is on.
            let inside = (0.25 - (turn - 0.5).abs()) * TAU / spokes * from;
            soft(inside) * soft(radius - from)
        });
    }

    /// One line of words with capitals `cap` high, their top at `y`; `align` is 0 for words that
    /// begin at `x`, 0.5 for words about it.
    pub(super) fn line(&mut self, text: &str, (x, y): (f64, f64), cap: f64, align: f64, ink: Rgb) {
        // Letters under a few pixels are dirt, not words.
        let Some(font) = self.font.clone().filter(|_| cap >= 4.0) else {
            return;
        };
        let scaled = font.as_scaled(scale_for(&font, cap));
        let mut pen = (x - width_of(&font, text, cap) * align).round() as f32;
        let base = (y + cap).round() as f32;
        let mut last = None;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(before) = last {
                pen += scaled.kern(before, id);
            }
            let glyph = id.with_scale_and_position(scaled.scale(), point(pen, base));
            if let Some(outline) = font.outline_glyph(glyph) {
                let corner = outline.px_bounds().min;
                outline.draw(|gx, gy, part| {
                    let (px, py) = (corner.x + gx as f32, corner.y + gy as f32);
                    if px >= 0.0 && py >= 0.0 {
                        self.lay(px as usize, py as usize, ink, f64::from(part));
                    }
                });
            }
            pen += scaled.h_advance(id);
            last = Some(id);
        }
    }

    /// How wide `text` is with capitals `cap` high.
    pub(super) fn width(&self, text: &str, cap: f64) -> f64 {
        self.font.as_ref().map_or(0.0, |f| width_of(f, text, cap))
    }

    /// `said` as large as a box takes it.
    pub(super) fn fit(&self, said: &[(Role, &str)], area: Area, sizes: Sizes) -> Block {
        self.font.as_ref().map_or_else(Block::default, |font| {
            fit(font, said, (area.w(), area.h()), sizes)
        })
    }

    /// Draws a block from `top`: from `x` on (`align` 0) or about it (0.5).
    pub(super) fn say(&mut self, block: &Block, (x, top): (f64, f64), align: f64) {
        #[cfg(test)]
        self.said.extend(block.said.iter().map(|s| (s.role, s.cap)));
        for said in &block.said {
            for (i, line) in said.lines.iter().enumerate() {
                let y = top + said.top + said.cap * said.role.step() * i as f64;
                self.line(line, (x, y), said.cap, align, said.role.colour());
            }
        }
    }

    /// Fits `said` to a box and draws it there: `across` is where the lines begin (0) or their
    /// middle (0.5), `down` how much of the room left over goes above.
    pub(super) fn words(
        &mut self,
        said: &[(Role, &str)],
        area: Area,
        sizes: Sizes,
        (across, down): (f64, f64),
    ) {
        let block = self.fit(said, area, sizes);
        let top = area.y0 + (area.h() - block.height) * down;
        self.say(&block, (area.x0 + area.w() * across, top), across);
    }
}
