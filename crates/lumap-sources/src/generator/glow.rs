//! The one glow the line and spark looks share: what is bright in a finished picture, shrunk to
//! a quarter of its size, softened there, and laid back into the dark round it.
//!
//! It is bounded three ways, so it can neither wash a wall out nor flash. It only ever fills
//! in: a part of a pixel already brighter than the glow keeps its own value. It never passes
//! [`MOST`], which gives less light than the tenth that counts as a flash. And it reaches
//! only a few hundredths of the picture, so what is far from a light stays true black.
//!
//! Most of the work is on a sixteenth of the pixels: the full picture is read once, and only
//! the blocks the glow reaches are written.

use super::canvas::dither;
use crate::Frame;
use lumap_core::project::GeneratorKind;

/// A cell of the small picture is this many pixels across and down.
const CELL: usize = 4;
/// A pixel glows by how far its brightest part is over this, of 255.
const FROM: u8 = 96;
/// How strongly the softened light is laid on, before it is eased towards [`MOST`].
const GAIN: f32 = 6.0;
/// What the glow comes near and never reaches, of 255. A grey this bright gives 8 % of full
/// light, under the tenth a place must change by for it to count as a flash (`flash_tests`).
const MOST: f32 = 80.0;
/// The glow fades out over this many pixels at the picture's border, and the outermost ring
/// gets none, so a look that ends in black still does.
const LIP: f32 = 8.0;
/// Softened light under this is less than half a step of 255 once laid on: nothing to draw.
const NOTHING: f32 = 0.001;

/// Whether `kind` is drawn with the glow. Only lines and sparks on black that have none of
/// their own, and none of the kinds that can flash: those that must keep black gaps (windows,
/// bricks, the pulsing grid) or a clean rim (the radar, the moon) stay as they are.
pub(super) fn glows(kind: GeneratorKind) -> bool {
    matches!(
        kind,
        GeneratorKind::EdgeChase | GeneratorKind::LissajousLaser | GeneratorKind::HearthEmbers
    )
}

/// `frame`, a finished picture of `kind`, with the glow laid in if the kind has it.
pub(super) fn over(kind: GeneratorKind, mut frame: Frame) -> Frame {
    if glows(kind) {
        lay_in(&mut frame);
    }
    frame
}

/// The light a pixel gives to the glow: none up to [`FROM`], then easing in, in its own colour.
fn bright(p: [u8; 4]) -> [f32; 3] {
    let peak = p[0].max(p[1]).max(p[2]);
    if peak <= FROM {
        return [0.0; 3];
    }
    let share = f32::from(peak - FROM) / f32::from(255 - FROM);
    [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0 * share)
}

fn lay_in(f: &mut Frame) {
    let (w, h) = (f.width as usize, f.height as usize);
    let mut light = Quarter::of(f, bright);
    light.soften_for(w.min(h));
    // Block by block between the middles of four cells, so a dark block costs one look.
    for by in 0..=light.h {
        for bx in 0..=light.w {
            if light.is_dark(bx, by) {
                continue;
            }
            for y in (by * CELL).saturating_sub(CELL / 2)..(by * CELL + CELL / 2).min(h) {
                for x in (bx * CELL).saturating_sub(CELL / 2)..(bx * CELL + CELL / 2).min(w) {
                    let border = x.min(w - 1 - x).min(y).min(h - 1 - y);
                    let keep = GAIN * (border as f32 / LIP).min(1.0);
                    let step = dither(x as u32, y as u32) as f32;
                    let glow = light.at(x as f32 + 0.5, y as f32 + 0.5);
                    let at = (y * w + x) * 4;
                    for (part, g) in f.rgba[at..at + 3].iter_mut().zip(glow) {
                        let g = g * keep;
                        *part = (*part).max((MOST * g / (g + 1.0) + step).round() as u8);
                    }
                }
            }
        }
    }
}

/// A picture a quarter of the size each way, each cell the mean of its pixels (each part
/// `0..=1`): where light is softened cheaply.
pub(super) struct Quarter {
    w: usize,
    h: usize,
    rgb: Vec<[f32; 3]>,
}

impl Quarter {
    /// The small picture of `f`, of what `light` makes of each pixel.
    pub(super) fn of(f: &Frame, light: impl Fn([u8; 4]) -> [f32; 3]) -> Self {
        let (fw, fh) = (f.width as usize, f.height as usize);
        let (w, h) = (fw.div_ceil(CELL), fh.div_ceil(CELL));
        let mut rgb = vec![[0.0; 3]; w * h];
        for (y, row) in f.rgba.chunks_exact(fw * 4).enumerate() {
            let cells = &mut rgb[y / CELL * w..][..w];
            for (x, p) in row.chunks_exact(4).enumerate() {
                let lit = light([p[0], p[1], p[2], p[3]]);
                for (sum, part) in cells[x / CELL].iter_mut().zip(lit) {
                    *sum += part;
                }
            }
        }
        // The last cell of a row or a column may have fewer pixels in it.
        let pixels = |cell: usize, size: usize| (size - cell * CELL).min(CELL);
        for (i, cell) in rgb.iter_mut().enumerate() {
            let share = 1.0 / (pixels(i % w, fw) * pixels(i / w, fh)) as f32;
            *cell = cell.map(|sum| sum * share);
        }
        Self { w, h, rgb }
    }

    /// Softens it as suits a picture whose short side is `short` pixels: about a sixteenth of
    /// that side each way. Two box blurs, so the light falls off evenly and then ends.
    pub(super) fn soften_for(&mut self, short: usize) {
        let r = short.div_ceil(128);
        let mut turned = vec![[0.0; 3]; self.rgb.len()];
        for _ in 0..2 {
            blur_and_turn(&self.rgb, &mut turned, self.w, r);
            blur_and_turn(&turned, &mut self.rgb, self.h, r);
        }
    }

    /// The light at a point of the full picture, in its pixels (the middle of the first is
    /// 0.5), running evenly from the middle of one cell to the next.
    pub(super) fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let place = |p: f32, cells: usize| {
            let p = (p / CELL as f32 - 0.5).clamp(0.0, (cells - 1) as f32);
            let i = p as usize;
            (i, (i + 1).min(cells - 1), p - i as f32)
        };
        let (x0, x1, fx) = place(x, self.w);
        let (y0, y1, fy) = place(y, self.h);
        let cell = |x: usize, y: usize| self.rgb[y * self.w + x];
        let (a, b, c, d) = (cell(x0, y0), cell(x1, y0), cell(x0, y1), cell(x1, y1));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }

    /// Whether nothing is lit in block `(bx, by)`: the pixels between the middles of the cells
    /// before and after that corner of the cells.
    fn is_dark(&self, bx: usize, by: usize) -> bool {
        let (x0, x1) = (bx.saturating_sub(1), bx.min(self.w - 1));
        let (y0, y1) = (by.saturating_sub(1), by.min(self.h - 1));
        [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
            .iter()
            .all(|&(x, y)| self.rgb[y * self.w + x].iter().all(|v| *v < NOTHING / GAIN))
    }
}

/// Blurs every row of `from`, `wide` cells long, by a box `r` cells each way, and lays the rows
/// down as the columns of `to`: done twice, it has blurred both ways. Beyond the picture is
/// dark.
fn blur_and_turn(from: &[[f32; 3]], to: &mut [[f32; 3]], wide: usize, r: usize) {
    let high = from.len() / wide;
    let share = 1.0 / (2 * r + 1) as f32;
    for (y, row) in from.chunks_exact(wide).enumerate() {
        let mut sum = [0.0_f32; 3];
        for cell in row.iter().take(r) {
            for (s, v) in sum.iter_mut().zip(cell) {
                *s += v;
            }
        }
        for x in 0..wide {
            if let Some(cell) = row.get(x + r) {
                for (s, v) in sum.iter_mut().zip(cell) {
                    *s += v;
                }
            }
            if x > r {
                for (s, v) in sum.iter_mut().zip(&row[x - r - 1]) {
                    *s -= v;
                }
            }
            to[x * high + y] = sum.map(|s| (s * share).max(0.0));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{architectural, hearth, looks, render_live, render_sized, Canvas};
    use super::*;
    use crate::AudioPulse;

    const WHITE: [f32; 4] = [1.0; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// The glowing kinds as they are drawn before the glow is laid in.
    fn without(kind: GeneratorKind, t: f64, w: u32, h: u32, pulse: AudioPulse) -> Frame {
        let c = Canvas::new(w, h);
        architectural::render(kind, t, c, WHITE, pulse)
            .or_else(|| hearth::render(kind, t, c, WHITE, pulse))
            .or_else(|| looks::render(kind, t, c, WHITE))
            .unwrap()
    }

    #[test]
    fn the_glow_lights_the_dark_beside_a_light_and_leaves_black_black() {
        // A white square, eight pixels a side, in the middle of the dark.
        let square = Frame::from_fn(128, 128, |x, y| {
            if (60..68).contains(&x) && (60..68).contains(&y) {
                [255; 4]
            } else {
                BLACK
            }
        });
        let mut lit = square.clone();
        lay_in(&mut lit);
        let near = lit.pixel(57, 64)[0];
        assert!((10..=80).contains(&near), "{near} three pixels away");
        let further = lit.pixel(53, 64)[0];
        assert!(
            further > 0 && further < near,
            "{further} is fainter than {near}"
        );
        assert_eq!(lit.pixel(45, 64), BLACK, "and it ends");
        assert_eq!(lit.pixel(5, 5), BLACK);
        assert_eq!(lit.pixel(64, 64), [255; 4], "the light itself is as it was");
        // As far to the right, above and below as to the left.
        for (x, y) in [(70, 64), (64, 57), (64, 70)] {
            assert!(lit.pixel(x, y)[0].abs_diff(near) <= 1, "{x},{y}");
        }

        // A picture with nothing bright in it is left alone, and so is one all bright.
        for level in [0, 60, FROM, 255] {
            let flat = Frame::solid(40, 30, [level, level, level, 128]);
            let mut after = flat.clone();
            lay_in(&mut after);
            assert_eq!(after, flat, "{level}");
        }
    }

    #[test]
    fn a_glowing_look_is_itself_with_a_faint_light_in_its_dark_and_no_more() {
        let beat = AudioPulse {
            env: 0.7,
            bass: 0.5,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        for kind in GeneratorKind::ALL.into_iter().filter(|k| glows(*k)) {
            for (w, h) in [(256, 256), (341, 192), (192, 341)] {
                let still = (
                    without(kind, 2.0, w, h, AudioPulse::QUIET),
                    render_sized(kind, 2.0, WHITE, w, h),
                );
                let mut pairs = vec![still];
                // The edge chase breathes with the song by its tint, not by its drawing.
                if kind != GeneratorKind::EdgeChase {
                    pairs.push((
                        without(kind, 2.0, w, h, beat),
                        render_live(kind, 2.0, WHITE, w, h, beat),
                    ));
                }
                for (plain, glowing) in pairs {
                    let mut lifted = 0;
                    for (p, q) in plain.rgba.chunks_exact(4).zip(glowing.rgba.chunks_exact(4)) {
                        for i in 0..3 {
                            assert!(
                                q[i] == p[i] || (q[i] > p[i] && q[i] <= 80),
                                "{kind:?} at {w}x{h}: {p:?} became {q:?}"
                            );
                        }
                        lifted += usize::from(q[..3] != p[..3]);
                        assert_eq!(p[3], q[3]);
                    }
                    assert!(lifted > 200, "{kind:?} at {w}x{h}: {lifted} pixels");
                    let (w, h) = (i64::from(w), i64::from(h));
                    for x in 0..w {
                        assert_eq!(glowing.pixel(x, 0), plain.pixel(x, 0));
                        assert_eq!(glowing.pixel(x, h - 1), plain.pixel(x, h - 1));
                    }
                    for y in 0..h {
                        assert_eq!(glowing.pixel(0, y), plain.pixel(0, y));
                        assert_eq!(glowing.pixel(w - 1, y), plain.pixel(w - 1, y));
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_that_can_flash_glows_and_the_glow_is_too_faint_to_be_a_flash() {
        for kind in GeneratorKind::ALL {
            assert!(
                !glows(kind) || kind.flashes_per_second(1.0).is_none(),
                "{kind:?}"
            );
        }
        // The light of a grey at the glow's limit (WCAG), against the tenth of full light a
        // place must change by to flash.
        let light = ((f64::from(MOST) / 255.0 + 0.055) / 1.055).powf(2.4);
        assert!(light < 0.1, "{light}");
    }

    #[test]
    fn a_small_picture_is_the_mean_of_its_pixels_to_the_last_row() {
        // Six pixels a side: the second cell each way has only two pixels in it.
        let f = Frame::solid(6, 6, [255, 0, 51, 255]);
        let small = Quarter::of(&f, |p| [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0));
        assert_eq!((small.w, small.h), (2, 2));
        for (x, y) in [(0.5, 0.5), (3.0, 4.0), (5.5, 5.5)] {
            let v = small.at(x, y);
            assert!(
                (v[0] - 1.0).abs() < 1e-5 && v[1].abs() < 1e-5 && (v[2] - 0.2).abs() < 1e-5,
                "{v:?} at {x},{y}"
            );
        }
    }
}
