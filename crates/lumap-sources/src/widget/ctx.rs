//! What a widget draws with: where its picture and its words go on the shape it is shown at,
//! words that fit, and changes that glide.
//!
//! Everything is in units of [`SHORT`] to the short side of the surface, whatever the shape and
//! however many pixels: a type size of 100 is a third of the short side on a door and on a
//! shelf. A widget draws its whole picture every time; what is the same as before is not
//! painted again (see [`super::stage`]), and it is drawn again only while something moves or
//! once a second.

use super::layout::{self, Area, Arrangement, Fitted, LINE_HEIGHT};
use super::motion::{ease_out, mark_of, Motion, CHANGE};
use super::stage::{Scene, SHORT};
use super::{Boxes, Look, WidgetTime};
use crate::status::canvas::Ink;
use ab_glyph::FontRef;
use lumap_core::project::WidgetConfig;
use std::hash::Hash;

/// The type size of a widget's main figure: with room it fills a third of the short side.
pub(crate) const MAIN: f32 = 118.0;
/// The type size of its second words.
pub(crate) const SECOND: f32 = 32.0;
/// The type size of its third words.
pub(crate) const SMALL: f32 = 23.0;
/// The smallest type a widget draws, 6 % of the short side: under it words are cut short.
pub(crate) const LEAST: f32 = 17.3;
/// Between the parts of a widget.
pub(crate) const GAP: f32 = 18.0;

/// Everything a kind draws with.
pub(crate) struct Ctx<'a, 'f> {
    /// What it draws on.
    pub canvas: &'a mut Scene,
    pub cfg: &'a WidgetConfig,
    pub b: Boxes,
    pub look: Look,
    pub time: &'a WidgetTime,
    pub font: Option<&'a FontRef<'f>>,
    /// What the music, the media session and the machine are doing.
    pub live: &'a super::WidgetLive,
    pub(super) motion: &'a mut Motion,
}

/// Where the parts of a widget go.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Parts {
    /// The picture: a square.
    pub graphic: Area,
    /// The main figure.
    pub main: Area,
    /// The second words.
    pub second: Area,
    /// How words are set in `main` and `second`: 0 from their left, 0.5 in their middle.
    pub align: f32,
}

/// One figure of a [`Ctx::value`]: the letter and where it starts from the value's left.
type Figure = (char, f32);

impl Ctx<'_, '_> {
    /// The whole of the widget inside its margin, below its title.
    pub(crate) fn body(&self) -> Area {
        let [x, y, right, bottom] = self.b.body;
        Area {
            x,
            y,
            w: right - x,
            h: bottom - y,
        }
    }

    /// How the widget is laid out on its surface.
    pub(crate) fn arrangement(&self) -> Arrangement {
        Arrangement::of(self.b.w, self.b.h)
    }

    /// The body cut into a picture, a main figure and second words, for the surface's shape.
    pub(crate) fn parts(&self) -> Parts {
        let body = self.body();
        match self.arrangement() {
            Arrangement::Tall => {
                let side = body.w.min(body.h * 0.56);
                // On a long door the parts stay together in its middle.
                let words = (body.h - side - GAP).min(body.w * 0.9).max(2.0);
                let top = body.y + (body.h - side - GAP - words) * 0.5;
                let graphic = Area {
                    x: body.x + (body.w - side) * 0.5,
                    y: top,
                    w: side,
                    h: side,
                };
                let under = Area {
                    y: top + side + GAP,
                    h: words,
                    ..body
                };
                let (main, second) = under.split_down(0.54, 4.0);
                Parts {
                    graphic,
                    main,
                    second,
                    align: 0.5,
                }
            }
            Arrangement::Normal => {
                let side = body.h.min(body.w * 0.46);
                let (left, column) = body.split_across(side / (body.w - GAP).max(1.0), GAP);
                let (main, second) = column.split_down(0.52, 4.0);
                Parts {
                    graphic: left.square(),
                    main,
                    second,
                    align: 0.0,
                }
            }
            Arrangement::Strip => {
                let (left, rest) = body.split_across(body.h / (body.w - GAP).max(1.0), GAP * 1.5);
                let (main, second) = rest.split_across(0.5, GAP * 1.5);
                Parts {
                    graphic: left.square(),
                    main,
                    second,
                    align: 0.0,
                }
            }
        }
    }

    /// One line at `(x, y)` fitted to `max_w` (shrunk, then cut short); returns how wide it
    /// was drawn.
    pub(crate) fn line(
        &mut self,
        text: &str,
        (x, y): (f32, f32),
        size: f32,
        max_w: f32,
        align: f32,
        ink: Ink,
    ) -> f32 {
        let Some(font) = self.font else { return 0.0 };
        let measure = layout::measure_with(font, 0.02);
        let (size, text) = layout::fit_line(&measure, text, max_w, size, LEAST);
        self.canvas.text(&text, (x, y), size, align, 0.02, ink);
        measure(&text, size)
    }

    /// `text` as large as it fits `area`, from the first of `sizes` down to the second, its
    /// lines in the middle of its height; returns the fit.
    pub(crate) fn block(
        &mut self,
        text: &str,
        area: Area,
        sizes: (f32, f32),
        align: f32,
        ink: Ink,
    ) -> Option<Fitted> {
        let font = self.font?;
        let measure = layout::measure_with(font, 0.01);
        let fitted = layout::fit_text(&measure, text, (area.w, area.h), sizes);
        let step = fitted.size * LINE_HEIGHT;
        let top = area.y + ((area.h - fitted.lines.len() as f32 * step) * 0.5).max(0.0);
        let x = area.at(align, 0.0).0;
        for (i, line) in fitted.lines.iter().enumerate() {
            let y = top + step * (i as f32 + 0.5);
            self.canvas
                .text(line, (x, y), fitted.size, align, 0.01, ink);
        }
        Some(fitted)
    }

    /// [`Ctx::block`] for words that may change while they are shown: the old ones fade out as
    /// the new ones fade in.
    pub(crate) fn words(
        &mut self,
        key: impl Hash,
        text: &str,
        area: Area,
        sizes: (f32, f32),
        align: f32,
        ink: Ink,
    ) {
        let mut into = 1.0;
        if let Some((before, x)) = self.motion.swapped(mark_of(&(0, key)), text, CHANGE) {
            into = ease_out(x);
            self.block(&before, area, sizes, align, faded(ink, 1.0 - into));
        }
        self.block(text, area, sizes, align, faded(ink, into));
    }

    /// A number or a time as large as it fits `area`, up to `size`, in the middle of its height.
    /// Its figures are all as wide as each other, so nothing shifts as it counts, and when it
    /// changes only the figures that are different give way. Returns the size it was drawn at.
    pub(crate) fn value(
        &mut self,
        key: impl Hash,
        text: &str,
        area: Area,
        size: f32,
        align: f32,
        ink: Ink,
    ) -> f32 {
        let Some(font) = self.font else { return 0.0 };
        let full = figures(font, text, 1.0).1.max(1e-3);
        let size = size.min(area.w / full).min(area.h / 0.8).max(1.0);
        let (x, y) = area.at(align, 0.5);
        let (now, width) = figures(font, text, size);
        let now: Vec<Figure> = now
            .iter()
            .map(|(c, at)| (*c, x - width * align + at))
            .collect();
        let Some((before, part)) = self.motion.swapped(mark_of(&(1, key)), text, CHANGE) else {
            for (c, at) in now {
                self.figure(c, (at, y), size, ink);
            }
            return size;
        };
        let into = ease_out(part);
        let (was, width) = figures(font, &before, size);
        let was: Vec<Figure> = was
            .iter()
            .map(|(c, at)| (*c, x - width * align + at))
            .collect();
        let stays = |f: &Figure, all: &[Figure]| {
            all.iter()
                .any(|(c, at)| *c == f.0 && (at - f.1).abs() < 0.5)
        };
        for f in &now {
            let alpha = if stays(f, &was) { 1.0 } else { into };
            self.figure(f.0, (f.1, y), size, faded(ink, alpha));
        }
        for f in was.iter().filter(|f| !stays(f, &now)) {
            self.figure(f.0, (f.1, y), size, faded(ink, 1.0 - into));
        }
        size
    }

    fn figure(&mut self, c: char, at: (f32, f32), size: f32, ink: Ink) {
        let mut one = [0; 4];
        self.canvas
            .text(c.encode_utf8(&mut one), at, size, 0.0, 0.0, ink);
    }

    /// `target`, reached smoothly each time it changes. `key` names the value in this widget.
    pub(crate) fn eased(&mut self, key: impl Hash, target: f32) -> f32 {
        self.motion.eased(mark_of(&(2, key)), target, CHANGE)
    }

    /// How far into its change `value` is, 0 to 1, for `secs` seconds after it became something
    /// else; `None` at rest.
    #[allow(dead_code)]
    pub(crate) fn changing(&mut self, key: impl Hash, value: &impl Hash, secs: f64) -> Option<f32> {
        self.motion
            .changing(mark_of(&(3, key)), mark_of(value), secs)
    }

    /// How far into its ending the widget is, 0 to 1, for `secs` seconds after `done` came
    /// true; `None` otherwise, and for something already done when it is first shown.
    pub(crate) fn ending(&mut self, key: impl Hash, done: bool, secs: f64) -> Option<f32> {
        self.motion.ending(mark_of(&(4, key)), done, secs)
    }

    /// Something moves until `t` on [`WidgetTime::elapsed`]'s clock: the widget is drawn thirty
    /// times a second until then.
    pub(crate) fn moving_until(&mut self, t: f64) {
        self.motion.moving_until(t);
    }

    /// Draws the widget again at `t` on the same clock, whatever else happens.
    pub(crate) fn wake_at(&mut self, t: f64) {
        self.motion.wake_at(t);
    }

    /// The ring of light that ends something: it leaves `(cx, cy)` and is gone at `reach`, `x`
    /// (0 to 1) of the way through its ending. It swells once and never flashes.
    pub(crate) fn bloom(&mut self, (cx, cy): (f32, f32), reach: f32, x: f32) {
        let out = ease_out(x);
        let fade = (x * 8.0).min(1.0) * (1.0 - x);
        let ink = self.accent_ink(0.75 * fade).glow(0.5, 14.0);
        self.canvas
            .ring(cx, cy, reach * (0.25 + 0.75 * out), 5.0 - 3.0 * x, ink);
        let soft = self.accent_ink(0.35 * fade);
        self.canvas
            .ring(cx, cy, reach * (0.15 + 0.6 * out), 2.5, soft);
    }

    /// A stroke `width` units wide, wider in a bright room.
    pub(crate) fn stroke(&self, width: f32) -> f32 {
        width * self.look.stroke
    }

    pub(crate) fn text_ink(&self, alpha: f32) -> Ink {
        Ink::new(self.look.text, alpha)
    }

    pub(crate) fn soft_ink(&self, alpha: f32) -> Ink {
        Ink::new(self.look.soft, alpha)
    }

    pub(crate) fn accent_ink(&self, alpha: f32) -> Ink {
        Ink::new(self.look.accent, alpha)
    }
}

/// `ink` at `share` of its strength.
pub(crate) fn faded(ink: Ink, share: f32) -> Ink {
    Ink {
        alpha: ink.alpha * share.clamp(0.0, 1.0),
        ..ink
    }
}

/// Lays `text` out with every figure as wide as the widest: each letter and where it starts, and
/// the width of them all.
fn figures(font: &FontRef<'_>, text: &str, size: f32) -> (Vec<Figure>, f32) {
    // Measured large and scaled, since type is never measured under a pixel.
    let scale = size / 100.0;
    let wide = |c: char| layout::measure_with(font, 0.0)(c.encode_utf8(&mut [0; 4]), 100.0) * scale;
    let figure = ('0'..='9').map(wide).fold(0.0, f32::max);
    let mut pen = 0.0;
    let mut out = Vec::new();
    for c in text.chars() {
        let own = wide(c);
        let (step, inset) = if c.is_ascii_digit() {
            (figure, (figure - own) * 0.5)
        } else {
            (own, 0.0)
        };
        out.push((c, pen + inset));
        pen += step;
    }
    (out, pen)
}

const _: () = assert!(LEAST >= SHORT * 0.06, "words are read across a room");
