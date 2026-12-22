//! Letters on the light canvas: laid out, turned into a mask of how lit each pixel is, and
//! added. A letter the font does not have is left out, never drawn as a box, and
//! [`missing_letters`] says which they are.

use super::{Canvas, Ink, TILE};
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};

/// How lit each pixel of a line of text is, halo and all, before its colour: what costs the
/// most to work out, so it can be kept while only the colour or strength changes.
#[derive(Debug, Clone, Default)]
pub struct TextMask {
    x: i64,
    y: i64,
    w: usize,
    h: usize,
    lit: Vec<f32>,
    /// How wide the text is.
    pub width: f32,
}

/// Where and how a line of text is written (see [`Canvas::text`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Writing {
    /// Its start, middle or end across (as `align` says) and its capitals' middle down.
    pub at: (f32, f32),
    /// The type size, in pixels.
    pub size: f32,
    /// 0, 0.5 or 1: whether `at` is the text's start, middle or end.
    pub align: f32,
    /// How many ems further apart than usual the letters are.
    pub track: f32,
}

thread_local! {
    /// The mask and the halo blur's buffers [`Canvas::text`] reuses, so writing a line does not
    /// allocate four buffers every time.
    static SCRATCH: std::cell::RefCell<(TextMask, [Vec<f32>; 3])> = std::cell::RefCell::default();
}

/// The glyph `c` is drawn with: a space for any kind of space, `None` for a letter the font
/// does not have.
fn glyph_of(font: &FontRef<'_>, c: char) -> Option<GlyphId> {
    let id = font.glyph_id(c);
    if id.0 != 0 {
        return Some(id);
    }
    (c.is_whitespace() && !c.is_control()).then(|| font.glyph_id(' '))
}

/// The letters of `text` that `font` does not have, each once, in the order they come. The
/// marks that only say how others are drawn (joiners, emoji variants) and line breaks are not
/// counted.
#[must_use]
pub fn missing_letters(font: &FontRef<'_>, text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in text.chars() {
        let silent = c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}');
        if !silent && glyph_of(font, c).is_none() && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Lays `text` out from 0: `put` is told each glyph and where it starts. Returns the width.
fn lay_out(
    font: &FontRef<'_>,
    text: &str,
    size: f32,
    track: f32,
    mut put: impl FnMut(GlyphId, f32),
) -> f32 {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut pen = 0.0;
    let mut prev = None;
    for id in text.chars().filter_map(|c| glyph_of(font, c)) {
        if let Some(p) = prev {
            pen += scaled.kern(p, id) + track * size;
        }
        put(id, pen);
        pen += scaled.h_advance(id);
        prev = Some(id);
    }
    pen
}

/// Fills `mask` with `text` written as `how` says, with the halo of `ink`.
fn rasterise(
    font: &FontRef<'_>,
    text: &str,
    how: &Writing,
    ink: Ink,
    mask: &mut TextMask,
    buffers: &mut [Vec<f32>; 3],
) {
    let size = how.size.max(1.0);
    let scale = PxScale::from(size);
    let mut placed = Vec::new();
    let width = lay_out(font, text, size, how.track, |id, at| placed.push((id, at)));
    let left = how.at.0 - width * how.align;
    // Inter's capitals stand 0.727 of an em tall.
    let baseline = how.at.1 + 0.727 * size / 2.0;
    let halo = ink.glow > 0.0;
    let pad = if halo { ink.reach.ceil() } else { 0.0 } + 2.0;
    let (mx, my) = ((left - pad).floor(), (baseline - size - pad).floor());
    let w = (width + 2.0 * pad).ceil() as usize + 2;
    let h = (size * 1.4 + 2.0 * pad).ceil() as usize;
    mask.x = mx as i64;
    mask.y = my as i64;
    mask.w = w;
    mask.h = h;
    mask.width = width;
    mask.lit.clear();
    mask.lit.resize(w * h, 0.0);
    for (id, at) in placed {
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(left + at, baseline));
        let Some(outline) = font.outline_glyph(glyph) else {
            continue;
        };
        let b = outline.px_bounds();
        outline.draw(|gx, gy, cover| {
            let px = (b.min.x - mx) as i64 + i64::from(gx);
            let py = (b.min.y - my) as i64 + i64::from(gy);
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                let i = py as usize * w + px as usize;
                mask.lit[i] = mask.lit[i].max(cover.clamp(0.0, 1.0));
            }
        });
    }
    if halo && ink.reach >= 1.0 {
        let r = (ink.reach / 2.5).ceil().max(1.0) as usize;
        let [scratch, once, twice] = buffers;
        blur_into(&mask.lit, w, h, r, scratch, once);
        blur_into(once, w, h, r, scratch, twice);
        for (k, around) in mask.lit.iter_mut().zip(&*twice) {
            *k += (1.0 - *k) * (around * ink.glow * 1.6).min(1.0);
        }
    }
}

impl TextMask {
    /// The mask of `text` written as `how` says, with the halo of `ink` (its colour and
    /// strength are left to [`Canvas::add_text`]).
    #[must_use]
    pub fn of(font: &FontRef<'_>, text: &str, how: &Writing, ink: Ink) -> Self {
        let mut mask = Self::default();
        SCRATCH.with(|s| rasterise(font, text, how, ink, &mut mask, &mut s.borrow_mut().1));
        mask
    }

    /// The pixels it covers of a picture `width` by `height`: left, top, right, bottom.
    #[must_use]
    pub fn pixels(&self, width: u32, height: u32) -> [u32; 4] {
        let clip = |v: i64, hi: u32| v.clamp(0, i64::from(hi)) as u32;
        [
            clip(self.x, width),
            clip(self.y, height),
            clip(self.x + self.w as i64, width),
            clip(self.y + self.h as i64, height),
        ]
    }
}

impl Canvas {
    /// Writes `text` in `font` at `size` pixels, its capitals' middle at `y`, starting at, centred
    /// on or ending at `x` as `align` is 0, 0.5 or 1, with letters `track` ems further apart
    /// than usual. Returns how wide it was. A letter the font does not have is left out.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        font: &FontRef<'_>,
        text: &str,
        at: (f32, f32),
        size: f32,
        align: f32,
        track: f32,
        ink: Ink,
    ) -> f32 {
        let how = Writing {
            at,
            size,
            align,
            track,
        };
        SCRATCH.with(|s| {
            let (mask, buffers) = &mut *s.borrow_mut();
            rasterise(font, text, &how, ink, mask, buffers);
            self.add_text(mask, ink);
            mask.width
        })
    }

    /// Adds a line of text made before (see [`TextMask::of`]) in the colour and strength of
    /// `ink`.
    pub fn add_text(&mut self, mask: &TextMask, ink: Ink) {
        let [x0, y0, x1, y1] = mask.pixels(self.width, self.height);
        let color = ink.color.map(|c| c * ink.alpha);
        for y in y0..y1 {
            let from = (i64::from(y) - mask.y) as usize * mask.w;
            let mut x = x0;
            while x < x1 {
                let end = ((x / TILE + 1) * TILE).min(x1);
                if self.open(x / TILE, y / TILE) {
                    let at = from + (i64::from(x) - mask.x) as usize;
                    let row = (y * self.width) as usize;
                    let light = &mut self.light[row + x as usize..row + end as usize];
                    for (p, k) in light.iter_mut().zip(&mask.lit[at..]) {
                        if *k > 0.0 {
                            for (v, c) in p.iter_mut().zip(color) {
                                *v += c * k;
                            }
                        }
                    }
                }
                x = end;
            }
        }
        self.touched.mark([x0, y0, x1, y1]);
    }

    /// How wide `text` would be (see [`Canvas::text`]).
    #[must_use]
    pub fn measure(font: &FontRef<'_>, text: &str, size: f32, track: f32) -> f32 {
        lay_out(font, text, size.max(1.0), track, |_, _| {})
    }
}

/// Separable `O(w * h)` box blur of `r` pixels each way with row-major sliding-window passes.
fn blur_into(
    src: &[f32],
    w: usize,
    h: usize,
    r: usize,
    scratch: &mut Vec<f32>,
    out: &mut Vec<f32>,
) {
    let n = (2 * r + 1) as f64;
    let inv_n = 1.0 / n;
    scratch.resize(src.len(), 0.0);
    out.resize(src.len(), 0.0);
    for y in 0..h {
        let base = y * w;
        let row = &src[base..base + w];
        let dst = &mut scratch[base..base + w];
        let mut sum: f64 = row[..w.min(r + 1)].iter().map(|&v| f64::from(v)).sum();
        for x in 0..w {
            dst[x] = (sum * inv_n).max(0.0) as f32;
            if x + r + 1 < w {
                sum += f64::from(row[x + r + 1]);
            }
            if x >= r {
                sum -= f64::from(row[x - r]);
            }
        }
    }
    let mut col_sum = vec![0.0_f64; w];
    for yy in 0..h.min(r + 1) {
        let row = &scratch[yy * w..(yy + 1) * w];
        for x in 0..w {
            col_sum[x] += f64::from(row[x]);
        }
    }
    for y in 0..h {
        let dst = &mut out[y * w..(y + 1) * w];
        for x in 0..w {
            dst[x] = (col_sum[x] * inv_n).max(0.0) as f32;
        }
        if y + r + 1 < h {
            let add_row = &scratch[(y + r + 1) * w..(y + r + 2) * w];
            for x in 0..w {
                col_sum[x] += f64::from(add_row[x]);
            }
        }
        if y >= r {
            let sub_row = &scratch[(y - r) * w..(y - r + 1) * w];
            for x in 0..w {
                col_sum[x] -= f64::from(sub_row[x]);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_the_font_lacks_is_left_out_and_named() {
        let font = crate::banner::font().unwrap();
        assert_eq!(
            missing_letters(&font, "Caf\u{e9} \u{65e5}\u{672c} \u{65e5}\n\u{fe0f}"),
            vec!['\u{65e5}', '\u{672c}']
        );
        let draw = |text: &str| {
            let mut c = Canvas::new(200, 60);
            let w = c.text(
                &font,
                text,
                (4.0, 30.0),
                30.0,
                0.0,
                0.02,
                Ink::new([1.0; 3], 1.0),
            );
            (w, c.into_frame(1.0))
        };
        assert_eq!(draw("Hi\u{65e5}!"), draw("Hi!"), "no box and no gap");
        let (w, dark) = draw("\u{65e5}\u{672c}");
        assert_eq!(w, 0.0);
        assert!(dark.rgba.iter().all(|v| *v == 0));
    }

    #[test]
    fn a_kept_mask_draws_what_writing_it_draws() {
        let font = crate::banner::font().unwrap();
        let ink = Ink::new([1.0, 0.6, 0.2], 0.7).glow(0.4, 5.0);
        let how = Writing {
            at: (60.0, 30.0),
            size: 24.0,
            align: 0.5,
            track: 0.02,
        };
        let mut a = Canvas::new(120, 60);
        a.text(&font, "12:30", how.at, how.size, how.align, how.track, ink);
        let mut b = Canvas::new(120, 60);
        b.add_text(&TextMask::of(&font, "12:30", &how, ink), ink);
        assert_eq!(a.into_frame(1.0), b.into_frame(1.0));
    }
}
