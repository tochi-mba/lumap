//! What a generator draws on: the picture's size, the two ways its pixels are measured, and the
//! one place where brightness becomes bytes (tinted, dithered, and black where it is black).

use crate::Frame;

/// Ordered-dither thresholds, a 4 by 4 Bayer matrix, each a share of one 8-bit step in
/// `-0.5..0.5`. Added before rounding they turn the bands of a slow gradient into a fine
/// pattern the eye averages. Every one is under half a step, so black stays black and a value
/// that is already a whole step stays itself.
const BAYER: [f64; 16] = [
    -0.468_75, 0.031_25, -0.343_75, 0.156_25, 0.281_25, -0.218_75, 0.406_25, -0.093_75, -0.281_25,
    0.218_75, -0.406_25, 0.093_75, 0.468_75, -0.031_25, 0.343_75, -0.156_25,
];

/// The dither threshold of a pixel.
#[inline]
pub(super) fn dither(x: u32, y: u32) -> f64 {
    BAYER[(((y & 3) << 2) | (x & 3)) as usize]
}

/// A smooth step from 0 at `e0` to 1 at `e1` (which may be the smaller of the two).
#[inline]
pub(super) fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let span = e1 - e0;
    if span == 0.0 {
        return f64::from(u8::from(x >= e0));
    }
    let t = ((x - e0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a pixel a shape covers: `inside` is how far the pixel's middle is inside the
/// shape's edge (negative outside) and `px` the size of one pixel, in the same measure. A smooth
/// step one pixel wide, so an edge is never a staircase.
#[inline]
pub(crate) fn cover(inside: f64, px: f64) -> f64 {
    if px <= 0.0 {
        return f64::from(u8::from(inside >= 0.0));
    }
    let t = (inside / px + 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the point `(x, y)` is from the line between `a` and `b`.
pub(super) fn off_line(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let along = if len2 > 0.0 {
        (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - a.0 - dx * along).hypot(y - a.1 - dy * along)
}

/// A tint ready to turn brightness into bytes.
#[derive(Clone, Copy)]
struct Ink {
    /// The tint's red, green and blue, each times 255.
    gain: [f64; 3],
    alpha: u8,
}

impl Ink {
    fn of(color: [f32; 4]) -> Self {
        let part = |c: f32| f64::from(c.clamp(0.0, 1.0)) * 255.0;
        Self {
            gain: [part(color[0]), part(color[1]), part(color[2])],
            alpha: part(color[3]).round() as u8,
        }
    }

    #[inline]
    fn pixel(&self, rgb: [f64; 3], x: u32, y: u32) -> [u8; 4] {
        let d = dither(x, y);
        let byte = |v: f64, gain: f64| (v.clamp(0.0, 1.0) * gain + d).round() as u8;
        [
            byte(rgb[0], self.gain[0]),
            byte(rgb[1], self.gain[1]),
            byte(rgb[2], self.gain[2]),
            self.alpha,
        ]
    }
}

/// The picture one frame of a generator is drawn on.
///
/// Its pixels are measured two ways. `uv` runs 0 to 1 across and down whatever the picture's
/// shape, for what should fill the surface (bricks, windows, a photograph). The square measure
/// is centred, with the picture's short side 1 long, for what must keep its shape on a surface
/// that is not square (a circle, a heart, a moon).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Canvas {
    /// Pixels across.
    pub(super) w: u32,
    /// Pixels down.
    pub(super) h: u32,
    fw: f64,
    fh: f64,
    /// How many times its short side the picture is wide: 1 for a square or a tall picture.
    pub(super) ax: f64,
    /// How many times its short side the picture is tall: 1 for a square or a wide picture.
    pub(super) ay: f64,
    /// One pixel across, as a share of the width.
    pub(super) du: f64,
    /// One pixel down, as a share of the height.
    pub(super) dv: f64,
    /// One pixel in the square measure.
    pub(super) px: f64,
}

impl Canvas {
    /// A canvas of this size; neither side is ever under two pixels.
    pub(super) fn new(width: u32, height: u32) -> Self {
        let (w, h) = (width.max(2), height.max(2));
        let (fw, fh) = (f64::from(w), f64::from(h));
        let short = fw.min(fh);
        Self {
            w,
            h,
            fw,
            fh,
            ax: fw / short,
            ay: fh / short,
            du: 1.0 / fw,
            dv: 1.0 / fh,
            px: 1.0 / short,
        }
    }

    /// Where the middle of a pixel is, 0 to 1 across and down.
    #[inline]
    pub(super) fn uv(&self, x: u32, y: u32) -> (f64, f64) {
        (
            (f64::from(x) + 0.5) / self.fw,
            (f64::from(y) + 0.5) / self.fh,
        )
    }

    /// The same point in the square measure: the middle of the picture is `(0, 0)` and its
    /// short side runs from -0.5 to 0.5.
    #[inline]
    pub(super) fn sq(&self, u: f64, v: f64) -> (f64, f64) {
        ((u - 0.5) * self.ax, (v - 0.5) * self.ay)
    }

    /// How far the point is from the nearest edge of the picture, in the square measure.
    #[inline]
    pub(super) fn border(&self, u: f64, v: f64) -> f64 {
        (u.min(1.0 - u) * self.ax).min(v.min(1.0 - v) * self.ay)
    }

    /// How much of a picture's light is kept at this point so that it ends softly, not at a
    /// hard edge: none on the outermost pixels, all of it 0.06 further in.
    #[inline]
    pub(super) fn vignette(&self, u: f64, v: f64) -> f64 {
        let lip = 0.5 * self.px;
        smoothstep(lip, lip + 0.06, self.border(u, v))
    }

    /// Calls `f` for every pixel whose middle may be within `reach` of the point `at`, and
    /// for no pixel far from it. `at` is `0..1` across and down; `reach` is how far the
    /// caller's shape goes across and down, in the square measure. `f` is given where the
    /// pixel is in a picture kept row by row, and how far its middle is from `at` across and
    /// down, in the square measure.
    ///
    /// A scene with a few dozen small lights draws each into the pixels around it once a
    /// frame with this. Asking every pixel about every light gives the same picture many
    /// times slower.
    pub(super) fn around(
        &self,
        at: (f64, f64),
        reach: (f64, f64),
        mut f: impl FnMut(usize, f64, f64),
    ) {
        let span = |middle: f64, reach: f64, size: f64| {
            let from = ((middle - reach) * size).floor().max(0.0) as u32;
            let to = ((middle + reach) * size).ceil().clamp(0.0, size) as u32;
            from..to
        };
        let wide = self.w as usize;
        for y in span(at.1, reach.1 / self.ay, self.fh) {
            let dy = ((f64::from(y) + 0.5) / self.fh - at.1) * self.ay;
            let row = y as usize * wide;
            for x in span(at.0, reach.0 / self.ax, self.fw) {
                let dx = ((f64::from(x) + 0.5) / self.fw - at.0) * self.ax;
                f(row + x as usize, dx, dy);
            }
        }
    }

    /// Adds the glow of a small round light at `at` to `layer`, a picture of this canvas's
    /// size kept row by row: `gain` in its middle, gone three times `r` out. `r` is in the
    /// square measure, so the light is round whatever the picture's shape.
    pub(super) fn light(&self, layer: &mut [f64], at: (f64, f64), r: f64, gain: f64) {
        self.around(at, (3.0 * r, 3.0 * r), |i, dx, dy| {
            let d2 = (dx * dx + dy * dy) / (r * r);
            if d2 < 9.0 {
                layer[i] += gain * (-d2).exp();
            }
        });
    }

    /// An empty layer for [`Canvas::light`] and [`Canvas::around`]: one value to a pixel.
    pub(super) fn layer(&self) -> Vec<f64> {
        super::scratch::layer(self.w as usize * self.h as usize)
    }

    /// An empty layer of one colour per pixel, black all over.
    pub(super) fn dots(&self) -> Vec<[f64; 3]> {
        super::scratch::dots(self.w as usize * self.h as usize)
    }

    /// Fills a frame of this canvas's size from `pixel`, in the thread's spare pixel bytes
    /// when it has some.
    fn fill(&self, pixel: impl Fn(u32, u32) -> [u8; 4] + Send + Sync + 'static) -> Frame {
        let mut rgba = super::scratch::rgba();
        Frame::from_fn_shared_into(&mut rgba, self.w, self.h, pixel);
        Frame {
            width: self.w,
            height: self.h,
            rgba,
        }
    }

    /// Draws a picture of one brightness per pixel, `0..=1`, tinted with `color`.
    pub(super) fn shade(
        &self,
        color: [f32; 4],
        f: impl Fn(u32, u32) -> f64 + Send + Sync + 'static,
    ) -> Frame {
        let ink = Ink::of(color);
        self.fill(move |x, y| {
            let v = f(x, y);
            ink.pixel([v, v, v], x, y)
        })
    }

    /// Draws a picture of one colour per pixel, each part `0..=1`, tinted with `color`.
    pub(super) fn paint(
        &self,
        color: [f32; 4],
        f: impl Fn(u32, u32) -> [f64; 3] + Send + Sync + 'static,
    ) -> Frame {
        let ink = Ink::of(color);
        self.fill(move |x, y| ink.pixel(f(x, y), x, y))
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_canvas_measures_a_square_a_wide_and_a_tall_picture() {
        let square = Canvas::new(64, 64);
        assert_eq!((square.ax, square.ay, square.px), (1.0, 1.0, 1.0 / 64.0));
        assert_eq!(square.uv(0, 63), (0.5 / 64.0, 63.5 / 64.0));
        assert_eq!(square.sq(0.5, 0.5), (0.0, 0.0));
        assert_eq!(square.sq(1.0, 0.0), (0.5, -0.5));
        let wide = Canvas::new(128, 64);
        assert_eq!((wide.ax, wide.ay, wide.px), (2.0, 1.0, 1.0 / 64.0));
        assert_eq!((wide.du, wide.dv), (1.0 / 128.0, 1.0 / 64.0));
        assert_eq!(wide.sq(1.0, 1.0), (1.0, 0.5), "twice as far across");
        assert_eq!(wide.border(0.5, 0.25), 0.25, "the top is the nearest edge");
        assert_eq!(
            wide.border(0.05, 0.5),
            0.1,
            "the left is, in the same measure"
        );
        let tall = Canvas::new(64, 128);
        assert_eq!((tall.ax, tall.ay), (1.0, 2.0));
        let tiny = Canvas::new(0, 1);
        assert_eq!((tiny.w, tiny.h), (2, 2), "never under two pixels");
    }

    #[test]
    fn edges_are_one_smooth_pixel_wide() {
        assert_eq!(cover(1.0, 1.0), 1.0, "a pixel inside is covered");
        assert_eq!(cover(-1.0, 1.0), 0.0, "a pixel outside is not");
        assert_eq!(cover(0.0, 1.0), 0.5, "the edge runs through its middle");
        assert!(cover(0.2, 1.0) > cover(0.1, 1.0));
        assert_eq!(
            cover(0.25, 0.5),
            1.0,
            "half a pixel in, in the pixel's own measure"
        );
        assert_eq!(smoothstep(0.0, 1.0, 0.5), 0.5);
        assert_eq!(smoothstep(1.0, 0.0, 0.25), smoothstep(0.0, 1.0, 0.75));
        assert_eq!(smoothstep(0.2, 0.4, 0.1), 0.0);
        assert_eq!(smoothstep(0.2, 0.4, 0.9), 1.0);
        assert_eq!(off_line(0.5, 1.0, (0.0, 0.0), (1.0, 0.0)), 1.0);
        assert_eq!(
            off_line(2.0, 0.0, (0.0, 0.0), (1.0, 0.0)),
            1.0,
            "past its end"
        );
        assert_eq!(
            off_line(3.0, 4.0, (0.0, 0.0), (0.0, 0.0)),
            5.0,
            "a line that is a point"
        );
    }

    #[test]
    fn a_picture_ends_softly_and_a_light_is_round() {
        for (w, h) in [(256, 256), (256, 456), (340, 192), (16, 16), (2, 2)] {
            let c = Canvas::new(w, h);
            for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w / 2, 0), (0, h / 2)] {
                let (u, v) = c.uv(x, y);
                assert!(
                    c.vignette(u, v) < 1e-9,
                    "{w}x{h}: the outermost pixels keep nothing"
                );
            }
        }
        let c = Canvas::new(256, 456);
        assert_eq!(c.vignette(0.5, 0.5), 1.0);
        assert_eq!(
            c.vignette(0.5, 0.06),
            1.0,
            "0.06 of the short side in, and further"
        );
        let part = c.vignette(0.03, 0.5);
        assert!(part > 0.0 && part < 1.0, "{part}");
        // A light in the middle of a pixel: as far across as down, in pixels, on a picture
        // that is not square, and gone three times its size out.
        let at = (100.5 / 256.0, 200.5 / 456.0);
        let mut layer = c.layer();
        assert_eq!(layer.len(), 256 * 456);
        c.light(&mut layer, at, 0.02, 0.5);
        let lit = |x: usize, y: usize| layer[y * 256 + x];
        assert_eq!(lit(100, 200), 0.5);
        let (across, down) = (lit(105, 200), lit(100, 205));
        assert!((across - down).abs() < 1e-12 && across > 0.0 && across < 0.5);
        assert_eq!(lit(95, 200), across);
        // 0.06 of the short side is 15.36 pixels.
        assert!(lit(115, 200) > 0.0 && lit(100, 215) > 0.0);
        assert_eq!(
            (lit(116, 200), lit(100, 216), lit(84, 200)),
            (0.0, 0.0, 0.0)
        );
        assert_eq!(layer.iter().filter(|v| **v > 0.0).count(), 749);
        // A second light adds to the first, and one off the picture is no trouble.
        c.light(&mut layer, at, 0.02, 0.25);
        assert_eq!(layer[200 * 256 + 100], 0.75);
        c.light(&mut layer, (-0.5, 0.5), 0.02, 1.0);
        c.light(&mut layer, (0.5, 7.0), 0.02, 1.0);
        c.light(&mut layer, (0.999, 0.999), 0.02, 1.0);
        assert!(layer[455 * 256 + 255] > 0.5);
    }

    #[test]
    fn around_a_point_is_every_pixel_within_reach_and_none_far_off() {
        for (w, h) in [(64, 64), (96, 54), (54, 96)] {
            let c = Canvas::new(w, h);
            for (at, reach) in [
                ((0.5, 0.5), (0.1, 0.1)),
                ((0.31, 0.77), (0.07, 0.2)),
                ((0.0, 1.0), (0.2, 0.05)),
                ((1.2, -0.3), (0.3, 0.5)),
                ((0.5, 0.5), (0.0, 0.0)),
            ] {
                let mut seen = vec![0u32; (w * h) as usize];
                c.around(at, reach, |i, dx, dy| {
                    seen[i] += 1;
                    let (x, y) = ((i as u32) % w, (i as u32) / w);
                    let (u, v) = c.uv(x, y);
                    assert_eq!((dx, dy), ((u - at.0) * c.ax, (v - at.1) * c.ay));
                    // Never more than a pixel past its reach.
                    assert!(dx.abs() <= reach.0 + c.px && dy.abs() <= reach.1 + c.px);
                });
                for y in 0..h {
                    for x in 0..w {
                        let (u, v) = c.uv(x, y);
                        let within = ((u - at.0) * c.ax).abs() <= reach.0
                            && ((v - at.1) * c.ay).abs() <= reach.1;
                        let times = seen[(y * w + x) as usize];
                        assert!(times <= 1 && (!within || times == 1), "{x},{y} of {w}x{h}");
                    }
                }
            }
        }
    }

    #[test]
    fn black_stays_black_and_a_gradient_is_dithered() {
        let c = Canvas::new(8, 8);
        let black = c.shade([1.0; 4], |_, _| 0.0);
        assert!(black.rgba.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        let white = c.shade([1.0; 4], |_, _| 1.0);
        assert!(white.rgba.chunks_exact(4).all(|p| p == [255; 4]));
        // A whole step is itself on every pixel; half a step between two is some of each.
        let step = c.shade([1.0; 4], |_, _| 100.0 / 255.0);
        assert!(step.rgba.chunks_exact(4).all(|p| p[0] == 100));
        let between = c.shade([1.0; 4], |_, _| 100.5 / 255.0);
        let low = between.rgba.chunks_exact(4).filter(|p| p[0] == 100).count();
        let high = between.rgba.chunks_exact(4).filter(|p| p[0] == 101).count();
        assert_eq!((low, high), (32, 32), "half the pixels each way");
        // The tint scales each part and never lifts a part it has at nought; alpha is not
        // dithered; a value out of range is held in it.
        let tinted = c.paint([0.0, 1.0, 0.5, 0.5], |_, _| [1.0, 2.0, -1.0]);
        assert!(tinted.rgba.chunks_exact(4).all(|p| p == [0, 255, 0, 128]));
        assert_eq!((tinted.width, tinted.height), (8, 8));
    }
}
