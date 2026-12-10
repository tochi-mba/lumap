//! The focus preview: a picture blurred the way the projector's focus will blur it in the room.
//!
//! The scan measures how far the projector's picture is smeared at each place
//! ([`lumap_vision::focus::BlurField`], projector pixels). This blurs a rendered picture by that
//! radius pixel by pixel, cheaply: a mip pyramid of the picture (each level the average of 2×2
//! of the one before), read at the level whose texels are as wide as the blur, with a few taps
//! around the pixel to round the boxes off. Where the blur is under half a pixel the picture
//! comes through untouched.
//!
//! It is a preview only, for the editor's canvas: never part of the scene, the oracle or a
//! projector's output. [`blur`] is the CPU reference; [`gpu::FocusBlur`] does the same on the
//! GPU, from `shaders/focus.wgsl`.

pub mod gpu;

use image::RgbaImage;
use lumap_vision::focus::{BlurField, RoomOptics};

/// The largest blur radius kept in the radius texture, projector pixels.
pub const MAX_RADIUS: f32 = 64.0;
/// The most mip levels made: level 7 averages 128 pixels a side.
pub const MAX_LEVELS: u32 = 8;

/// The mip level that blurs by `radius` picture pixels: one whose texels span the blur's
/// diameter. 0 (the picture itself) under half a pixel.
pub fn lod(radius: f32) -> f32 {
    if radius < 0.5 {
        0.0
    } else {
        (2.0 * radius).log2().max(0.0)
    }
}

/// How many mip levels a `width × height` picture gets.
pub fn levels(width: u32, height: u32) -> u32 {
    (32 - width.max(height).max(1).leading_zeros()).min(MAX_LEVELS)
}

/// The radius texture's bytes for `field`: one per cell, the blur over [`MAX_RADIUS`] (an
/// unread cell is not blurred).
pub fn radius_bytes(field: &BlurField) -> Vec<u8> {
    field
        .px
        .iter()
        .map(|p| (p.unwrap_or(0.0).clamp(0.0, MAX_RADIUS) / MAX_RADIUS * 255.0).round() as u8)
        .collect()
}

/// RGBA8 optics texture bytes: `R = radius / MAX_RADIUS`, `G = light transmission`, `B = ambient washout`.
#[must_use]
pub fn optics_bytes(optics: &RoomOptics) -> Vec<u8> {
    let len = optics.blur.px.len();
    let mut out = Vec::with_capacity(len * 4);
    for i in 0..len {
        let r = (optics.blur.px[i].unwrap_or(0.0).clamp(0.0, MAX_RADIUS) / MAX_RADIUS * 255.0)
            .round() as u8;
        let g = (optics.light.get(i).copied().unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (optics
            .ambient
            .get(i)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0)
            * 255.0)
            .round() as u8;
        out.extend_from_slice(&[r, g, b, 255]);
    }
    out
}

/// Bilinear `(blur_radius, light, ambient)` from `optics_bytes` at `(u, v)`.
#[must_use]
pub fn optics_at(optics: &RoomOptics, bytes: &[u8], u: f32, v: f32) -> (f32, f32, f32) {
    let w = optics.blur.width;
    let h = optics.blur.height;
    if w == 0 || h == 0 {
        return (0.0, 1.0, 0.0);
    }
    let at = |x: i64, y: i64| -> [f32; 3] {
        let x = x.clamp(0, i64::from(w) - 1) as usize;
        let y = y.clamp(0, i64::from(h) - 1) as usize;
        let off = (y * w as usize + x) * 4;
        [
            f32::from(bytes.get(off).copied().unwrap_or(0)) / 255.0,
            f32::from(bytes.get(off + 1).copied().unwrap_or(255)) / 255.0,
            f32::from(bytes.get(off + 2).copied().unwrap_or(0)) / 255.0,
        ]
    };
    let fx = u * w as f32 - 0.5;
    let fy = v * h as f32 - 0.5;
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let a = at(x0, y0);
    let b = at(x0 + 1, y0);
    let c = at(x0, y0 + 1);
    let d = at(x0 + 1, y0 + 1);
    let interp = |k: usize| {
        let top = a[k] * (1.0 - tx) + b[k] * tx;
        let bottom = c[k] * (1.0 - tx) + d[k] * tx;
        top * (1.0 - ty) + bottom * ty
    };
    (interp(0) * MAX_RADIUS, interp(1), interp(2))
}

/// The blur radius, projector pixels, the radius texture gives at normalised `(u, v)`, sampled
/// as the GPU's linear sampler does (texel centres, clamped at the edges).
pub fn radius_at(field: &BlurField, bytes: &[u8], u: f32, v: f32) -> f32 {
    let at = |x: i64, y: i64| {
        let x = x.clamp(0, i64::from(field.width) - 1) as usize;
        let y = y.clamp(0, i64::from(field.height) - 1) as usize;
        f32::from(
            bytes
                .get(y * field.width as usize + x)
                .copied()
                .unwrap_or(0),
        ) / 255.0
    };
    if field.width == 0 || field.height == 0 {
        return 0.0;
    }
    let fx = u * field.width as f32 - 0.5;
    let fy = v * field.height as f32 - 0.5;
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx;
    let bottom = at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx;
    (top * (1.0 - ty) + bottom * ty) * MAX_RADIUS
}

/// A picture and its mip levels, in linear 0..1 floats.
struct Pyramid {
    levels: Vec<(u32, u32, Vec<[f32; 4]>)>,
}

impl Pyramid {
    fn new(img: &RgbaImage) -> Self {
        let (w, h) = img.dimensions();
        let base: Vec<[f32; 4]> = img
            .pixels()
            .map(|p| p.0.map(|c| f32::from(c) / 255.0))
            .collect();
        let count = levels(w, h);
        let mut levels = vec![(w, h, base)];
        for _ in 1..count {
            let (pw, ph, prev) = &levels[levels.len() - 1];
            let (pw, ph) = (*pw, *ph);
            let (nw, nh) = ((pw / 2).max(1), (ph / 2).max(1));
            let mut next = Vec::with_capacity((nw * nh) as usize);
            for y in 0..nh {
                for x in 0..nw {
                    let mut sum = [0.0f32; 4];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (2 * x + dx).min(pw - 1);
                        let sy = (2 * y + dy).min(ph - 1);
                        let p = prev[(sy * pw + sx) as usize];
                        for k in 0..4 {
                            sum[k] += p[k] / 4.0;
                        }
                    }
                    next.push(sum);
                }
            }
            levels.push((nw, nh, next));
        }
        Self { levels }
    }

    /// Bilinear at one level, texel centres, clamped at the edges.
    fn bilinear(&self, level: usize, u: f32, v: f32) -> [f32; 4] {
        let (w, h, px) = &self.levels[level.min(self.levels.len() - 1)];
        let at = |x: i64, y: i64| {
            let x = x.clamp(0, i64::from(*w) - 1) as usize;
            let y = y.clamp(0, i64::from(*h) - 1) as usize;
            px[y * *w as usize + x]
        };
        let fx = u * *w as f32 - 0.5;
        let fy = v * *h as f32 - 0.5;
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let mut out = [0.0f32; 4];
        for (k, o) in out.iter_mut().enumerate() {
            let top = at(x0, y0)[k] * (1.0 - tx) + at(x0 + 1, y0)[k] * tx;
            let bottom = at(x0, y0 + 1)[k] * (1.0 - tx) + at(x0 + 1, y0 + 1)[k] * tx;
            *o = top * (1.0 - ty) + bottom * ty;
        }
        out
    }

    /// Trilinear: between the two levels either side of `lod`.
    fn sample(&self, u: f32, v: f32, lod: f32) -> [f32; 4] {
        let lod = lod.clamp(0.0, (self.levels.len() - 1) as f32);
        let lo = lod.floor();
        let t = lod - lo;
        let a = self.bilinear(lo as usize, u, v);
        if t <= 0.0 {
            return a;
        }
        let b = self.bilinear(lo as usize + 1, u, v);
        std::array::from_fn(|k| a[k] * (1.0 - t) + b[k] * t)
    }
}

/// Blurs `img` by `field`, the CPU reference for [`gpu::FocusBlur`]. `scale` is picture pixels
/// per projector pixel (a preview 960 wide of a 1920 projector: 0.5).
pub fn blur(img: &RgbaImage, field: &BlurField, scale: f32) -> RgbaImage {
    simulate(img, &RoomOptics::from_blur(field.clone()), scale)
}

/// Applies focus blur, cast-shadow attenuation, and ambient washout from `optics` to `img`.
#[must_use]
pub fn simulate(img: &RgbaImage, optics: &RoomOptics, scale: f32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let bytes = optics_bytes(optics);
    let pyramid = Pyramid::new(img);
    let top = (pyramid.levels.len() - 1) as f32;
    RgbaImage::from_fn(w, h, |x, y| {
        let u = (x as f32 + 0.5) / w as f32;
        let v = (y as f32 + 0.5) / h as f32;
        let (rad, light, ambient) = optics_at(optics, &bytes, u, v);
        let r = rad * scale;
        let rgb = if r < 0.5 {
            let p = img.get_pixel(x, y).0;
            [
                f32::from(p[0]) / 255.0,
                f32::from(p[1]) / 255.0,
                f32::from(p[2]) / 255.0,
            ]
        } else {
            let l = lod(r).min(top);
            let (du, dv) = (0.5 * r / w as f32, 0.5 * r / h as f32);
            let mut sum = [0.0f32; 3];
            for (ox, oy) in [(0.0, 0.0), (du, dv), (-du, dv), (du, -dv), (-du, -dv)] {
                let s = pyramid.sample(u + ox, v + oy, l);
                for k in 0..3 {
                    sum[k] += s[k] / 5.0;
                }
            }
            sum
        };
        image::Rgba([
            ((rgb[0] * light + ambient).clamp(0.0, 1.0) * 255.0).round() as u8,
            ((rgb[1] * light + ambient).clamp(0.0, 1.0) * 255.0).round() as u8,
            ((rgb[2] * light + ambient).clamp(0.0, 1.0) * 255.0).round() as u8,
            255,
        ])
    })
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A checkerboard of 1 px squares: all fine detail.
    pub(crate) fn checker(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let c = if (x + y) % 2 == 0 { 255 } else { 0 };
            image::Rgba([c, c, c, 255])
        })
    }

    /// Left half sharp, right half blurred by `px`.
    pub(crate) fn half(px: f32) -> BlurField {
        BlurField {
            width: 8,
            height: 4,
            px: (0..32)
                .map(|i| if i % 8 < 4 { Some(0.0) } else { Some(px) })
                .collect(),
        }
    }

    /// Spread of the luma over a region: how much detail is left.
    pub(crate) fn spread(img: &RgbaImage, xs: std::ops::Range<u32>) -> f64 {
        let v: Vec<f64> = xs
            .flat_map(|x| (4..img.height() - 4).map(move |y| (x, y)))
            .map(|(x, y)| f64::from(img.get_pixel(x, y).0[0]))
            .collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        (v.iter().map(|a| (a - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
    }

    #[test]
    fn the_blur_reads_the_level_as_wide_as_it() {
        assert_eq!(lod(0.0), 0.0);
        assert_eq!(lod(0.4), 0.0);
        assert_eq!(lod(1.0), 1.0);
        assert_eq!(lod(8.0), 4.0);
        assert_eq!(levels(1, 1), 1);
        assert_eq!(levels(64, 36), 7);
        assert_eq!(levels(1920, 1080), MAX_LEVELS);
        let f = half(MAX_RADIUS * 2.0);
        let bytes = radius_bytes(&f);
        assert_eq!((bytes[0], bytes[7]), (0, 255), "capped at the most kept");
        let unread = BlurField {
            width: 1,
            height: 1,
            px: vec![None],
        };
        assert_eq!(radius_bytes(&unread), vec![0], "unread is not blurred");
        assert_eq!(radius_at(&unread, &[0], 0.5, 0.5), 0.0);
        assert!((radius_at(&f, &bytes, 0.95, 0.5) - MAX_RADIUS).abs() < 1e-3);
    }

    #[test]
    fn a_sharp_place_stays_the_same_and_a_soft_one_loses_its_detail() {
        let img = checker(128, 64);
        let out = blur(&img, &half(12.0), 1.0);
        // The left quarter is well inside the sharp half: untouched.
        for y in 0..64 {
            for x in 0..32 {
                assert_eq!(out.get_pixel(x, y), img.get_pixel(x, y), "({x}, {y})");
            }
        }
        // The right quarter has lost its 1 px checks, and kept its mean grey.
        let before = spread(&img, 96..124);
        let after = spread(&out, 96..124);
        assert!(after < before * 0.1, "{after} vs {before}");
        let mean = (96..124)
            .map(|x| f64::from(out.get_pixel(x, 32).0[0]))
            .sum::<f64>()
            / 28.0;
        assert!((mean - 127.5).abs() < 12.0, "{mean}");
        // No blur anywhere: the picture itself.
        assert_eq!(blur(&img, &half(0.0), 1.0), img);
        // A smaller preview of the same projector blurs by fewer of its own pixels.
        let small = blur(&img, &half(12.0), 0.01);
        assert_eq!(small, img);
    }

    #[test]
    fn optics_simulation_dims_shadows_and_lifts_ambient() {
        let white = RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
        let black = RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 255]));
        let optics = RoomOptics {
            blur: BlurField {
                width: 1,
                height: 1,
                px: vec![Some(0.0)],
            },
            light: vec![0.1],
            ambient: vec![0.2],
        };
        let shadowed = simulate(&white, &optics, 1.0);
        // 1.0 * 0.1 + 0.2 = 0.30 (~77)
        assert!(shadowed.get_pixel(1, 1).0[0] < 90);
        let washed = simulate(&black, &optics, 1.0);
        // 0.0 * 0.1 + 0.2 = 0.20 (~51)
        assert!(washed.get_pixel(1, 1).0[0] > 40);
    }
}
