//! How a scene painted on tall art sits in a place of another shape. The art is drawn at its
//! own shape and laid in pixel for pixel, never stretched: what is round in it stays round.
//!
//! Where the two shapes are near each other, the art covers the place and what hangs over is
//! cut off, with a soft end where it was cut. Where they are not, the art is whole in the
//! middle and the rest is filled with its own reflection, soft and dimmer, fading to black
//! before the edge.
//!
//! That is what happens by itself. Someone who chose how pictures sit on the surface
//! ([`FitMode`]) gets what they chose: see [`size`].

use super::canvas::{dither, smoothstep, Canvas};

use super::{native_size, scratch, GENERATOR_SIZE};
use crate::Frame;
use lumap_core::project::{FitMode, GeneratorKind};
use std::sync::Arc;

/// Shapes within this of each other are one shape: under three pixels of the art.
const SAME: f64 = 1.01;
/// Shapes within this of each other are cut to fit: about a quarter of the art is lost at the
/// most. Further apart, too much would be.
const CUT: f64 = 1.35;
/// How bright the reflection beside the art is, of the art itself.
const SIDES: f64 = 0.55;

/// How the art meets the place.
#[derive(Clone, Copy, PartialEq)]
enum Meets {
    Same,
    Cut,
    Whole,
}

/// How art of shape `art` meets a place of shape `place` (each its width over its height).
fn meets(art: f64, place: f64) -> Meets {
    let apart = (art / place).max(place / art);
    if apart <= SAME {
        Meets::Same
    } else if apart <= CUT {
        Meets::Cut
    } else {
        Meets::Whole
    }
}

fn pixels(v: f64) -> u32 {
    (v.round() as u32).max(2)
}

/// The size of the picture a scene whose art is `native` big gives for a place `aspect` times
/// as wide as it is tall: the place's shape, with the art in it at its own size. A place more
/// than four times as long as it is wide gets one four times as long, as from
/// [`crate::size_at_aspect`].
///
/// `chosen` is what a person picked for that place, `None` when nobody has. For Fill and
/// Stretch the art is given just as it is, and the surface cuts or pulls it, as it would a
/// photo. For Whole nothing is ever cut.
pub(super) fn size(native: (u32, u32), aspect: f64, chosen: Option<FitMode>) -> (u32, u32) {
    if !aspect.is_finite()
        || aspect <= 0.0
        || matches!(chosen, Some(FitMode::Fill | FitMode::Stretch))
    {
        return native;
    }
    let aspect = aspect.clamp(0.25, 4.0);
    let (w, h) = (f64::from(native.0), f64::from(native.1));
    let wider = aspect > w / h;
    let how = match meets(w / h, aspect) {
        Meets::Cut if chosen == Some(FitMode::Whole) => Meets::Whole,
        how => how,
    };
    match (how, wider) {
        (Meets::Same, _) => native,
        // The art's width is kept and the picture is as tall as the place makes it.
        (Meets::Cut, true) | (Meets::Whole, false) => (native.0, pixels(w / aspect)),
        (Meets::Cut, false) | (Meets::Whole, true) => (pixels(h * aspect), native.1),
    }
}

/// The size the art itself is drawn at for a picture of canvas `c`, and whether it is whole
/// there: the other way round from [`size`], and at a size that gave, `native` itself. A
/// picture with room for all of the art at its own size is never cut: [`size`] gives one that
/// near the art's shape only when all of it was asked for.
fn art_size(native: (u32, u32), c: &Canvas) -> ((u32, u32), Meets) {
    let shape = f64::from(native.0) / f64::from(native.1);
    let (w, h) = (f64::from(c.w), f64::from(c.h));
    let how = match meets(shape, w / h) {
        Meets::Cut if c.w >= native.0 && c.h >= native.1 => Meets::Whole,
        how => how,
    };
    let size = match (how, w / h > shape) {
        (Meets::Same, _) => (c.w, c.h),
        (Meets::Cut, true) | (Meets::Whole, false) => (c.w, pixels(w / shape)),
        (Meets::Cut, false) | (Meets::Whole, true) => (pixels(h * shape), c.h),
    };
    (size, how)
}

/// Draws `kind` on canvas `c` with `draw`, which draws it on any canvas. A kind painted on
/// tall art is drawn at that art's shape and fitted; any other goes straight through.
pub(super) fn scene(
    kind: GeneratorKind,
    c: Canvas,
    draw: impl Fn(Canvas) -> Option<Frame>,
) -> Option<Frame> {
    let native = native_size(kind);
    if native == (GENERATOR_SIZE, GENERATOR_SIZE) {
        return draw(c);
    }
    let (size, how) = art_size(native, &c);
    if size == (c.w, c.h) {
        return draw(c);
    }
    let art = draw(Canvas::new(size.0, size.1))?;
    let fitted = Arc::new(Fitted::new(art, &c, how));
    let mut rgba = scratch::rgba();
    let shared = Arc::clone(&fitted);
    Frame::from_fn_shared_into(&mut rgba, c.w, c.h, move |x, y| shared.pixel(x, y));
    // The art's bytes are drawn into again next frame, unless a worker has not let go yet.
    if let Ok(done) = Arc::try_unwrap(fitted) {
        scratch::give_rgba(done.art.rgba);
    }
    Some(Frame {
        width: c.w,
        height: c.h,
        rgba,
    })
}

/// Drawn art and the place it goes in. They differ in one direction only: across or down.
struct Fitted {
    art: Frame,
    /// The art, small and soft, for the reflection beside it; `None` when it is cut to fit.
    soft: Option<Quarter>,
    /// Whether it is across that they differ.
    across: bool,
    /// The place's length in that direction.
    room: i64,
    /// Where in the place the art starts, in that direction: under nought when it is cut.
    from: i64,
    /// How far in from its border the art has faded up from black (`Canvas::vignette`). The
    /// reflection starts there, not at the border, or a dark line would stand between them.
    lip: i64,
    /// How far from that line the reflection has faded out.
    reach: i64,
}

impl Fitted {
    fn new(art: Frame, c: &Canvas, how: Meets) -> Self {
        let across = art.width != c.w;
        let (len, room) = if across {
            (i64::from(art.width), i64::from(c.w))
        } else {
            (i64::from(art.height), i64::from(c.h))
        };
        let short = art.width.min(art.height);
        let lip = (0.06 * f64::from(short)).round() as i64 + 1;
        let from = (room - len) / 2;
        let soft = (how == Meets::Whole).then(|| {
            let mut soft = Quarter::of(&art, |p| [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0));
            soft.soften_for(short as usize);
            soft
        });
        Self {
            soft,
            across,
            room,
            from,
            lip,
            // Out before the place's edge, and before the reflection runs out of art.
            reach: (from + lip).min(len - 1 - 2 * lip).max(1),
            art,
        }
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let (x_in, y_in) = (i64::from(x), i64::from(y));
        let (wide, high) = (i64::from(self.art.width), i64::from(self.art.height));
        // Along the direction they differ in: where in the place, where in the art, and how
        // long the art is; then where in the other, and how long both are there.
        let (at, len, side, sides) = if self.across {
            (x_in, wide, y_in, high)
        } else {
            (y_in, high, x_in, wide)
        };
        let i = at - self.from;
        let art = |i: i64| if self.across { (i, side) } else { (side, i) };
        let (ax, ay) = art(i);
        let mut p = self.art.pixel(ax, ay);
        if !(0..len).contains(&i) {
            p[..3].fill(0);
        }
        let step = dither(x, y);
        let lip = self.lip as f64;
        let Some(soft) = &self.soft else {
            // Cut: it ends softly where it was cut, as it does on its other sides.
            let keep = smoothstep(0.0, lip, at.min(self.room - 1 - at) as f64);
            if keep < 1.0 {
                for v in &mut p[..3] {
                    *v = (f64::from(*v) * keep + step).round() as u8;
                }
            }
            return p;
        };
        // How far past the nearer mirror line, and the point of the art reflected here.
        let far = len - 1 - self.lip;
        let (past, back) = if i < self.lip {
            (self.lip - i, 2 * self.lip - i)
        } else {
            (i - far, 2 * far - i)
        };
        if past <= 0 || past >= self.reach {
            return p;
        }
        let keep = SIDES
            * (1.0 - smoothstep(0.0, self.reach as f64, past as f64))
            * smoothstep(0.0, lip, side.min(sides - 1 - side) as f64);
        let (sx, sy) = art(back);
        let light = soft.at(sx as f32 + 0.5, sy as f32 + 0.5);
        for (v, l) in p[..3].iter_mut().zip(light) {
            *v = (*v).max((f64::from(l) * 255.0 * keep + step).round() as u8);
        }
        p
    }
}

// Quarter-resolution reflection used by the fitted-scene renderer.
const CELL: usize = 4;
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
}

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
    use super::*;

    const TALL: GeneratorKind = GeneratorKind::NeonSubway;
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// A tall photograph, as a scene samples one: a white disc in its middle and a white bar
    /// down its left, both the art's own, so a canvas of another shape would stretch them.
    fn photograph(c: Canvas) -> Frame {
        c.shade([1.0; 4], move |x, y| {
            let (u, v) = c.uv(x, y);
            let disc = ((u - 0.5) * 256.0).hypot((v - 0.5) * 456.0) < 40.0;
            let bar = (0.2..0.3).contains(&u);
            if disc || bar {
                c.vignette(u, v)
            } else {
                0.0
            }
        })
    }

    fn ends_in_black(f: &Frame) -> bool {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        (0..w).all(|x| f.pixel(x, 0) == BLACK && f.pixel(x, h - 1) == BLACK)
            && (0..h).all(|y| f.pixel(0, y) == BLACK && f.pixel(w - 1, y) == BLACK)
    }

    #[test]
    fn a_picture_takes_the_shape_of_its_place_with_the_art_at_its_own_size() {
        let native = native_size(TALL);
        assert_eq!(native, (256, 456));
        for (aspect, picture) in [
            (256.0 / 456.0, (256, 456)),
            (0.563, (256, 456)),
            // A door a little narrower and a panel a little wider: cut to fit.
            (0.5, (228, 456)),
            (0.7, (256, 366)),
            // A wall, a square, and a slot far narrower than the art: whole.
            (16.0 / 9.0, (811, 456)),
            (1.0, (456, 456)),
            (0.3, (256, 853)),
            // Never more than four times as long as it is wide.
            (9.0, (1824, 456)),
            (f64::NAN, native),
            (0.0, native),
        ] {
            assert_eq!(size(native, aspect, None), picture, "{aspect}");
            let c = Canvas::new(picture.0, picture.1);
            assert_eq!(art_size(native, &c).0, native, "the art for {aspect}");
        }
    }

    #[test]
    fn on_a_wide_wall_the_art_is_whole_and_round_with_soft_sides_that_mirror_it() {
        let f = scene(TALL, Canvas::new(811, 456), |c| Some(photograph(c))).unwrap();
        assert_eq!((f.width, f.height), (811, 456));
        assert!(ends_in_black(&f));
        // The disc, 40 pixels round, is as wide as it is tall, in the middle of the wall.
        let across = (365..=445).filter(|x| f.pixel(*x, 228)[0] > 200).count();
        let down = (0..456).filter(|y| f.pixel(405, *y)[0] > 200).count();
        assert!(across.abs_diff(down) <= 1, "{across} across, {down} down");
        assert!((78..=81).contains(&across), "{across}");
        // The bar's middle is 64 pixels into the art, which starts 277 into the wall. Its
        // reflection is as far the other side of the line 16 pixels in from the art's edge.
        assert_eq!(f.pixel(277 + 64, 100)[0], 255);
        let mirrored = f.pixel(277 + 32 - 64, 100)[0];
        assert!((30..=150).contains(&mirrored), "{mirrored}");
        // Soft: it fades out over many pixels, where the bar itself stops within one.
        let soft = f.pixel(277 + 32 - 64 - 20, 100)[0];
        assert!(soft > 3 && soft < mirrored, "{soft} beside {mirrored}");
        // The art's right side is dark just inside its border, and so is its reflection.
        assert!(f.pixel(277 + 256 + 5, 100)[0] < 10);
    }

    #[test]
    fn a_tall_slot_shows_the_art_whole_with_its_reflection_above_and_below() {
        let f = scene(TALL, Canvas::new(256, 853), |c| Some(photograph(c))).unwrap();
        assert!(ends_in_black(&f));
        let from = (853 - 456) / 2;
        let art = photograph(Canvas::new(256, 456));
        for (x, y) in [(64, 100), (128, 228), (128, 180), (200, 300)] {
            assert_eq!(f.pixel(x, from + y), art.pixel(x, y), "{x},{y}");
        }
        assert!(f.pixel(64, from - 30)[0] > 30, "the bar runs on above");
        assert!(f.pixel(64, from + 456 + 30)[0] > 30, "and below");
    }

    #[test]
    fn a_place_near_the_arts_shape_cuts_it_and_ends_softly() {
        let art = photograph(Canvas::new(256, 456));
        for (w, h) in [(256, 366), (228, 456)] {
            let f = scene(TALL, Canvas::new(w, h), |c| Some(photograph(c))).unwrap();
            assert_eq!((f.width, f.height), (w, h));
            assert!(ends_in_black(&f), "{w}x{h}");
            let (dx, dy) = ((256 - i64::from(w)) / 2, (456 - i64::from(h)) / 2);
            for y in 20..i64::from(h) - 20 {
                for x in 20..i64::from(w) - 20 {
                    assert_eq!(f.pixel(x, y), art.pixel(x + dx, y + dy), "{x},{y}");
                }
            }
        }
    }

    #[test]
    fn what_a_person_chose_for_the_place_is_what_they_get() {
        let native = native_size(TALL);
        for aspect in [16.0 / 9.0, 0.7, 0.5, 0.3] {
            // The surface itself cuts or pulls the art, and needs it as it is.
            for chosen in [FitMode::Fill, FitMode::Stretch] {
                assert_eq!(size(native, aspect, Some(chosen)), native, "{aspect}");
            }
        }
        // Whole where it would have been cut: all of it, with soft sides.
        assert_eq!(size(native, 0.7, Some(FitMode::Whole)), (319, 456));
        assert_eq!(size(native, 0.5, Some(FitMode::Whole)), (256, 512));
        assert_eq!(size(native, 16.0 / 9.0, Some(FitMode::Whole)), (811, 456));
        let art = photograph(Canvas::new(256, 456));
        for (w, h) in [(319, 456), (256, 512)] {
            let f = scene(TALL, Canvas::new(w, h), |c| Some(photograph(c))).unwrap();
            assert!(ends_in_black(&f), "{w}x{h}");
            let (dx, dy) = ((i64::from(w) - 256) / 2, (i64::from(h) - 456) / 2);
            for y in 20..436 {
                for x in 20..236 {
                    assert_eq!(f.pixel(x + dx, y + dy), art.pixel(x, y), "{x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_kind_that_takes_any_shape_is_drawn_straight_on_its_canvas() {
        let c = Canvas::new(80, 45);
        let f = scene(GeneratorKind::Plasma, c, |c| Some(photograph(c))).unwrap();
        assert_eq!(f, photograph(c));
    }

    #[test]
    fn a_fitted_scene_draws_into_the_same_bytes_again() {
        // Small enough to be drawn on this thread alone, so nothing else holds the art.
        let draw = || scene(TALL, Canvas::new(96, 54), |c| Some(photograph(c))).unwrap();
        let first = draw();
        let expected = first.clone();
        scratch::give_rgba(first.rgba);
        let made = scratch::made();
        for _ in 0..4 {
            let again = draw();
            assert_eq!(again, expected);
            scratch::give_rgba(again.rgba);
        }
        assert_eq!(scratch::made(), made, "no new buffers");
    }
}
