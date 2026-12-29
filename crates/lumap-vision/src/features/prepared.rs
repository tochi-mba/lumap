//! The smoothed photo, its gradient and its Canny edges, computed once and shared by the facets,
//! the surface finder, the wand and snapping.

use super::filters::{blur, blur_f32, canny_from_gradient, magnitude, sobel, sobel_f32};
use crate::exposure::response::CameraResponse;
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
        Self::build(photo, true, false)
    }

    /// Luma and gradient only.
    pub(crate) fn grey(photo: &Rgba) -> Self {
        Self::build(photo, false, false)
    }

    /// Gradient choosing the strongest blurred channel among luma, R, G, and B at each pixel.
    /// Finds colour boundaries whose brightness barely changes (for example a brown door on
    /// equally bright plaster).
    pub(crate) fn colour_max(photo: &Rgba) -> Self {
        Self::build(photo, false, true)
    }

    /// Canny edges from this prepared gradient field using the given hysteresis thresholds.
    pub(crate) fn edges_with(&self, low: f64, high: f64) -> Gray {
        #[cfg(test)]
        let mag = &self.mag;
        #[cfg(not(test))]
        let mag_owned = magnitude(&self.gx, &self.gy);
        #[cfg(not(test))]
        let mag = &mag_owned;
        canny_from_gradient(self.w, self.h, &self.gx, &self.gy, mag, low, high)
    }

    #[cfg(not(test))]
    fn build(photo: &Rgba, _colour: bool, colour_max: bool) -> Self {
        if !photo.is_consistent() || photo.width == 0 || photo.height == 0 {
            return Self {
                w: 0,
                h: 0,
                gx: Vec::new(),
                gy: Vec::new(),
            };
        }
        let luma = blur(&Gray::from_rgba(photo), SIGMA);
        let (mut gx, mut gy) = sobel(&luma);
        if colour_max {
            merge_strongest_channels(photo, &mut gx, &mut gy);
        }
        Self {
            w: photo.width as usize,
            h: photo.height as usize,
            gx,
            gy,
        }
    }

    #[cfg(test)]
    fn build(photo: &Rgba, colour: bool, colour_max: bool) -> Self {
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
            [0, 1, 2].map(|c| blur(&channel_gray(photo, c), SIGMA).data)
        } else {
            [Vec::new(), Vec::new(), Vec::new()]
        };
        let (mut gx, mut gy) = sobel(&luma);
        if colour_max {
            merge_strongest_channels(photo, &mut gx, &mut gy);
        }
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

    /// Builds a gradient field from linear `f32` luma (`0..=255` scale) without 8-bit rounding,
    /// zeroing gradients at any pixel where `clipped[i] > 0`.
    pub(crate) fn from_linear_f32(w: usize, h: usize, luma: &[f32], clipped: &[u16]) -> Self {
        let n = w.saturating_mul(h);
        if w == 0 || h == 0 || luma.len() != n {
            return Self::empty();
        }
        let smoothed = blur_f32(luma, w, h, SIGMA);
        let (mut gx, mut gy) = sobel_f32(&smoothed, w, h);
        for i in 0..n {
            if clipped.get(i).copied().unwrap_or(0) > 0 {
                gx[i] = 0.0;
                gy[i] = 0.0;
            }
        }
        Self::from_gradients(w, h, gx, gy)
    }

    /// Builds a gradient field from linear 16-bit RGB triples (`0..=65_535`), scaled onto
    /// `0..=255` so existing Sobel/Canny thresholds apply directly, zeroing clipped pixels.
    #[allow(dead_code)]
    pub(crate) fn from_rgb16(w: usize, h: usize, rgb16: &[u16], clipped: &[u16]) -> Self {
        let n = w.saturating_mul(h);
        if w == 0 || h == 0 || rgb16.len() != n.saturating_mul(3) {
            return Self::empty();
        }
        let scale = 255.0_f32 / 65_535.0_f32;
        let luma: Vec<f32> = rgb16
            .chunks_exact(3)
            .map(|px| {
                (0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2]))
                    * scale
            })
            .collect();
        Self::from_linear_f32(w, h, &luma, clipped)
    }

    /// Builds a linear-light `f32` gradient field from an RGBA photo via `response`, never
    /// rounding back to 8-bit and zeroing gradients at clipped pixels (`> 245`).
    pub(crate) fn linear_grey(photo: &Rgba, response: &CameraResponse) -> Self {
        if !photo.is_consistent() || photo.width == 0 || photo.height == 0 {
            return Self::empty();
        }
        let (luma, clipped) = response.linearize_luma_f32(photo);
        Self::from_linear_f32(photo.width as usize, photo.height as usize, &luma, &clipped)
    }

    /// Builds a linear-light `f32` gradient field from a grayscale photo via `response`, never
    /// rounding back to 8-bit and zeroing gradients at clipped pixels (`> 245`).
    #[allow(dead_code)]
    pub(crate) fn linear_gray(gray: &Gray, response: &CameraResponse) -> Self {
        if !gray.is_consistent() || gray.width == 0 || gray.height == 0 {
            return Self::empty();
        }
        let (luma, clipped) = response.linearize_gray_f32(gray);
        Self::from_linear_f32(gray.width as usize, gray.height as usize, &luma, &clipped)
    }

    #[cfg(not(test))]
    fn empty() -> Self {
        Self {
            w: 0,
            h: 0,
            gx: Vec::new(),
            gy: Vec::new(),
        }
    }

    #[cfg(test)]
    fn empty() -> Self {
        Self {
            w: 0,
            h: 0,
            rgb: [Vec::new(), Vec::new(), Vec::new()],
            gx: Vec::new(),
            gy: Vec::new(),
            mag: Vec::new(),
            edges: Gray::default(),
        }
    }

    #[cfg(not(test))]
    fn from_gradients(w: usize, h: usize, gx: Vec<f32>, gy: Vec<f32>) -> Self {
        Self { w, h, gx, gy }
    }

    #[cfg(test)]
    fn from_gradients(w: usize, h: usize, gx: Vec<f32>, gy: Vec<f32>) -> Self {
        let mag = magnitude(&gx, &gy);
        let edges = canny_from_gradient(w, h, &gx, &gy, &mag, CANNY_LOW, CANNY_HIGH);
        Self {
            w,
            h,
            rgb: [Vec::new(), Vec::new(), Vec::new()],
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

fn channel_gray(photo: &Rgba, channel: usize) -> Gray {
    let mut g = Gray::new(photo.width, photo.height);
    for (dst, px) in g.data.iter_mut().zip(photo.data.chunks_exact(4)) {
        *dst = px[channel];
    }
    g
}

fn merge_strongest_channels(photo: &Rgba, gx: &mut [f32], gy: &mut [f32]) {
    for c in 0..3 {
        let blurred = blur(&channel_gray(photo, c), SIGMA);
        let (cgx, cgy) = sobel(&blurred);
        for i in 0..gx.len() {
            let cur = gx[i] * gx[i] + gy[i] * gy[i];
            let cand = cgx[i] * cgx[i] + cgy[i] * cgy[i];
            if cand > cur {
                gx[i] = cgx[i];
                gy[i] = cgy[i];
            }
        }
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
