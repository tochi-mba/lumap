//! The smoothed photo, its gradient and its Canny edges, computed once and shared by the facets,
//! the surface finder, the wand and snapping.

use super::filters::{blur, sobel};
#[cfg(test)]
use super::filters::{canny_from_gradient, magnitude};
use crate::image::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// Gaussian blur applied before anything is measured, in pixels.
pub(crate) const SIGMA: f64 = 1.0;
/// Canny thresholds on the Sobel magnitude of the smoothed luma. A blurred step of `h` grey
/// levels peaks near `3h`, so edges need roughly 15 levels of contrast to start and continue
/// through 7; webcam noise and the projector's fall-off stay far below.
pub(crate) const CANNY_LOW: f64 = 20.0;
/// See [`CANNY_LOW`].
#[cfg(test)]
pub(crate) const CANNY_HIGH: f64 = 45.0;

/// A photo analysed for edges. Every buffer is `w * h`, row-major.
pub(crate) struct Prepared {
    pub w: usize,
    pub h: usize,
    #[cfg(test)]
    pub rgb: [Vec<u8>; 3],
    pub gx: Vec<f32>,
    pub gy: Vec<f32>,
    #[cfg(test)]
    pub mag: Vec<f32>,
    /// Canny edges of the smoothed luma (255 on edges).
    #[cfg(test)]
    pub edges: Gray,
}

impl Prepared {
    /// Full analysis: colour, luma, gradient and edges (for tests).
    #[cfg(test)]
    pub(crate) fn new(photo: &Rgba) -> Self {
        Self::build(photo, true)
    }

    /// Luma and gradient only.
    pub(crate) fn grey(photo: &Rgba) -> Self {
        Self::build(photo, false)
    }

    #[cfg(not(test))]
    fn build(photo: &Rgba, _colour: bool) -> Self {
        if !photo.is_consistent() || photo.width == 0 || photo.height == 0 {
            return Self {
                w: 0,
                h: 0,
                gx: Vec::new(),
                gy: Vec::new(),
            };
        }
        let luma = blur(&Gray::from_rgba(photo), SIGMA);
        let (gx, gy) = sobel(&luma);
        Self {
            w: photo.width as usize,
            h: photo.height as usize,
            gx,
            gy,
        }
    }

    #[cfg(test)]
    fn build(photo: &Rgba, colour: bool) -> Self {
        if !photo.is_consistent() || photo.width == 0 || photo.height == 0 {
            return Self {
                w: 0,
                h: 0,
                rgb: [Vec::new(), Vec::new(), Vec::new()],
                gx: Vec::new(),
                gy: Vec::new(),
                mag: Vec::new(),
                edges: Gray::default(),
            };
        }
        let (w, h) = (photo.width as usize, photo.height as usize);
        let luma = blur(&Gray::from_rgba(photo), SIGMA);
        let rgb = if colour {
            let mut channels = [
                Gray::new(photo.width, photo.height),
                Gray::new(photo.width, photo.height),
                Gray::new(photo.width, photo.height),
            ];
            for (i, px) in photo.data.chunks_exact(4).enumerate() {
                for (c, ch) in channels.iter_mut().enumerate() {
                    ch.data[i] = px[c];
                }
            }
            channels.map(|c| blur(&c, SIGMA).data)
        } else {
            [Vec::new(), Vec::new(), Vec::new()]
        };
        let (gx, gy) = sobel(&luma);
        let mag = magnitude(&gx, &gy);
        let edges = canny_from_gradient(w, h, &gx, &gy, &mag, CANNY_LOW, CANNY_HIGH);
        Self {
            w,
            h,
            rgb,
            gx,
            gy,
            mag,
            edges,
        }
    }

    /// Bilinear gradient at a continuous position.
    pub(crate) fn gradient_at(&self, p: Vec2) -> (f64, f64) {
        (
            sample(&self.gx, self.w, self.h, p),
            sample(&self.gy, self.w, self.h, p),
        )
    }
}

/// Bilinear sample of a `w * h` buffer at a continuous position (pixel centres at `+0.5`),
/// edges clamped; zero for an empty buffer.
pub(crate) fn sample(buf: &[f32], w: usize, h: usize, p: Vec2) -> f64 {
    if w == 0 || h == 0 || !p.is_finite() {
        return 0.0;
    }
    let fx = (p.x - 0.5).clamp(0.0, (w - 1) as f64);
    let fy = (p.y - 0.5).clamp(0.0, (h - 1) as f64);
    let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
    let v = |x: usize, y: usize| f64::from(buf[y * w + x]);
    let top = v(x0, y0) * (1.0 - tx) + v(x1, y0) * tx;
    let bottom = v(x0, y1) * (1.0 - tx) + v(x1, y1) * tx;
    top * (1.0 - ty) + bottom * ty
}
