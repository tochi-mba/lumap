//! The shapes of letters as light: how much of each pixel a letter covers, at the few sizes
//! Letters draws, and a letter laid on a frame anywhere, at any size near those, turned or not.

use super::glyph;
use crate::paint::light::Light;
use crate::room_fx::fx_kit::Canvas;

/// One letter at one size: how much of each pixel it covers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    /// The picture's size in pixels.
    pub wide: u32,
    /// The picture's height in pixels.
    pub tall: u32,
    /// How much of each pixel it covers, row by row, 0 to 255.
    pub cover: Vec<u8>,
    /// Where the picture's left edge is from where the letter starts, in pixels.
    pub left: f32,
    /// Where the picture's top is from the top of a capital, in pixels (negative above it).
    pub top: f32,
    /// How far on the next letter starts, in pixels.
    pub advance: f32,
}

/// Draws a letter whose capitals are so many pixels tall; `None` for one it has no shape for.
pub type Draw<'a> = &'a dyn Fn(char, f32) -> Option<Shape>;

/// The letters of a text at every size it is drawn at.
#[derive(Debug, Clone, Default)]
pub struct Face {
    /// How tall a capital is at each size, smallest first.
    caps: Vec<f32>,
    /// Each letter with its shape at each size.
    letters: Vec<(char, Vec<Shape>)>,
}

/// The dot font as a [`Draw`]: whole dots, as near the asked size as they come.
#[must_use]
pub fn dots(c: char, cap: f32) -> Option<Shape> {
    let rows = glyph(c)?;
    let dot = ((cap / 7.0).round() as u32).max(1);
    let (wide, tall) = (5 * dot, 7 * dot);
    let cover = (0..tall)
        .flat_map(|y| (0..wide).map(move |x| (x / dot, y / dot)))
        .map(|(col, row)| {
            if rows[row as usize] >> (4 - col) & 1 == 1 {
                255
            } else {
                0
            }
        })
        .collect();
    Some(Shape {
        wide,
        tall,
        cover,
        left: 0.0,
        top: 0.0,
        advance: (6 * dot) as f32,
    })
}

impl Face {
    /// The letters of `text`, each drawn by `draw` with capitals `caps` pixels tall. What has no
    /// shape (a space, a mark the font lacks) is left out.
    #[must_use]
    pub fn new(text: &str, caps: &[f32], draw: Draw<'_>) -> Self {
        let mut out = Self {
            caps: caps.iter().map(|c| c.clamp(4.0, 400.0)).collect(),
            letters: Vec::new(),
        };
        for c in text.chars() {
            if c.is_whitespace() || out.find(c).is_some() {
                continue;
            }
            let shapes: Vec<Shape> = out.caps.iter().filter_map(|cap| draw(c, *cap)).collect();
            let whole = |s: &Shape| {
                s.cover.len() == s.wide as usize * s.tall as usize && s.cover.iter().any(|v| *v > 0)
            };
            if shapes.len() == out.caps.len() && shapes.iter().all(whole) {
                out.letters.push((c, shapes));
            }
        }
        out
    }

    /// Which letter `c` is.
    #[must_use]
    pub fn find(&self, c: char) -> Option<usize> {
        self.letters.iter().position(|(l, _)| *l == c)
    }

    /// The character letter `i` draws.
    #[must_use]
    pub fn char_of(&self, i: usize) -> Option<char> {
        self.letters.get(i).map(|(c, _)| *c)
    }

    /// How far on the letter after letter `i` starts, with capitals `cap` pixels tall.
    #[must_use]
    pub fn advance(&self, i: usize, cap: f32) -> f32 {
        let last = self.caps.len().saturating_sub(1);
        let shape = self.letters.get(i).and_then(|(_, s)| s.get(last));
        shape.map_or(0.0, |s| s.advance * cap / self.caps[last])
    }

    /// Lays letter `i` on `onto` with the top left of its box at `at`, its capitals `cap` pixels
    /// tall, turned by `tilt` radians about its middle. `light(cover)` is the light where it
    /// covers a pixel by `cover`.
    pub(crate) fn lay(
        &self,
        onto: &mut impl Canvas,
        i: usize,
        at: [f32; 2],
        (cap, tilt): (f32, f32),
        light: impl Fn(f32) -> Light,
    ) {
        // From the smallest picture that is large enough, so nothing is ever blown up soft.
        let size = self.caps.iter().position(|c| *c >= cap * 0.98);
        let size = size.unwrap_or(self.caps.len().saturating_sub(1));
        let Some((shape, own)) = self
            .letters
            .get(i)
            .and_then(|(_, s)| s.get(size))
            .zip(self.caps.get(size))
        else {
            return;
        };
        let k = cap / own;
        let whole = at.iter().chain([&k, &tilt]).all(|v| v.is_finite()) && k > 0.0;
        if !whole {
            return;
        }
        let (wide, tall) = (shape.wide as f32, shape.tall as f32);
        // The middle of the picture on the frame.
        let mid = [
            at[0] + (shape.left + wide / 2.0) * k,
            at[1] + (shape.top + tall / 2.0) * k,
        ];
        let (sin, cos) = tilt.sin_cos();
        let reach = [
            (wide * cos.abs() + tall * sin.abs()) * k / 2.0 + 1.0,
            (wide * sin.abs() + tall * cos.abs()) * k / 2.0 + 1.0,
        ];
        let span = |c: f32, r: f32| ((c - r).floor() as i64, (c + r).ceil() as i64);
        let ((x0, x1), (y0, y1)) = (span(mid[0], reach[0]), span(mid[1], reach[1]));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = [x as f32 + 0.5 - mid[0], y as f32 + 0.5 - mid[1]];
                let u = (d[0] * cos + d[1] * sin) / k + wide / 2.0;
                let v = (d[1] * cos - d[0] * sin) / k + tall / 2.0;
                let cover = shape.sample(u, v);
                if cover > 0.004 {
                    onto.shine(x, y, light(cover));
                }
            }
        }
    }
}

impl Shape {
    /// How much of it is at `(u, v)` in its picture's pixels, blended between them; 0 outside.
    fn sample(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (u - 0.5, v - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |dx: i64, dy: i64| {
            let (px, py) = (x0 as i64 + dx, y0 as i64 + dy);
            if px < 0 || py < 0 || px >= i64::from(self.wide) || py >= i64::from(self.tall) {
                0.0
            } else {
                f32::from(self.cover[py as usize * self.wide as usize + px as usize]) / 255.0
            }
        };
        let top = at(0, 0) * (1.0 - fx) + at(1, 0) * fx;
        let bottom = at(0, 1) * (1.0 - fx) + at(1, 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::Rgba;

    #[test]
    fn a_face_keeps_what_has_a_shape_and_lays_it_where_it_is_asked() {
        let face = Face::new("I ~I", &[14.0, 28.0], &dots);
        assert_eq!(face.char_of(0), Some('I'));
        assert_eq!(face.char_of(1), None, "one I, no space, no tilde");
        assert!((face.advance(0, 14.0) - 12.0).abs() < 1e-3);
        let mut out = Rgba::new(40, 40);
        let white = |k: f32| [k; 4];
        face.lay(&mut out, 0, [10.0, 10.0], (14.0, 0.0), white);
        // The top bar of the I is five dots of two pixels; its stem is the middle one.
        assert_eq!(out.get(10, 10)[3], 255);
        assert_eq!(out.get(19, 11)[3], 255);
        assert_eq!(out.get(20, 10)[3], 0);
        assert_eq!(out.get(10, 16)[3], 0);
        assert_eq!(out.get(14, 16)[3], 255);
        assert_eq!(out.get(10, 24)[3], 0);
        // A quarter turn lays its stem along the row; off the frame, and odd numbers, are fine.
        let mut side = Rgba::new(40, 40);
        let quarter = std::f32::consts::FRAC_PI_2;
        face.lay(&mut side, 0, [10.0, 10.0], (14.0, quarter), white);
        assert!(side.get(11, 17)[3] > 0 && side.get(18, 17)[3] > 0);
        face.lay(&mut side, 0, [-20.0, 38.0], (28.0, 0.3), white);
        face.lay(&mut side, 0, [f32::NAN, 0.0], (14.0, 0.0), white);
        face.lay(&mut side, 7, [0.0, 0.0], (14.0, 0.0), white);
        Face::default().lay(&mut side, 0, [0.0, 0.0], (14.0, 0.0), white);
    }
}
