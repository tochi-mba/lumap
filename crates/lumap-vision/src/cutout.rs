//! Pure-Rust subject cutout helper for turning user photos into room-ready layers.
//!
//! Transparent PNGs keep their existing alpha channel. Photos with a plain or studio backdrop
//! are separated with a border-seeded color-distance flood fill that respects enclosed interior
//! regions, feathers anti-aliased edges, and enforces minimum/maximum coverage guards so a
//! uniform or low-contrast photo never turns fully transparent. Busy photos fall back to a
//! smooth rounded-card mask.

use crate::image::{Gray, Rgba};
use std::collections::VecDeque;

/// How [`cutout_subject`] separated the subject from its background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CutoutKind {
    /// Kept the input image's own transparency (PNG alpha channel).
    TransparentPng,
    /// Removed a plain or studio backdrop via border-seeded flood fill.
    FlatBackdrop,
    /// Kept a busy or low-contrast photo inside a smooth rounded-card edge.
    RoundedCard,
}

/// Single-channel alpha mask paired with a cutout image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectMask {
    /// Mask width in pixels.
    pub width: u32,
    /// Mask height in pixels.
    pub height: u32,
    /// Straight alpha bytes (`0` background, `255` subject), row-major.
    pub alpha: Vec<u8>,
}

impl SubjectMask {
    /// Weighted share of pixels covered by the subject (`0.0..=1.0`).
    #[must_use]
    pub fn coverage(&self) -> f64 {
        if self.alpha.is_empty() {
            return 0.0;
        }
        let sum: u64 = self.alpha.iter().map(|&a| u64::from(a)).sum();
        sum as f64 / (self.alpha.len() as f64 * 255.0)
    }

    /// Converts the mask into an 8-bit [`Gray`] buffer.
    #[must_use]
    pub fn to_gray(&self) -> Gray {
        Gray {
            width: self.width,
            height: self.height,
            data: self.alpha.clone(),
        }
    }
}

/// Cropped, premultiplied-safe cutout ready to place on a room surface.
#[derive(Debug, Clone, PartialEq)]
pub struct CutoutResult {
    /// Cutout strategy chosen for this image.
    pub kind: CutoutKind,
    /// Tightly cropped RGBA image with RGB zeroed on fully transparent pixels.
    pub image: Rgba,
    /// Alpha mask matching [`Self::image`].
    pub mask: SubjectMask,
    /// Normalized crop rectangle `[x, y, w, h]` inside the original image.
    pub crop: [f64; 4],
    /// Share of the original image area kept by the subject (`0.0..=1.0`).
    pub coverage: f64,
}

/// Tuning parameters for [`cutout_subject`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutoutOptions {
    /// Euclidean RGB distance (`0..=441`) considered part of a flat backdrop.
    pub color_tolerance: f64,
    /// Soft edge feathering radius in pixels (`0.0` disables extra feathering).
    pub feather_px: f64,
    /// Minimum kept subject share; below this, fall back to a rounded card.
    pub min_coverage: f64,
    /// Maximum kept subject share; above this, backdrop removal achieved too little.
    pub max_coverage: f64,
    /// Corner radius as a fraction of `min(width, height)` for rounded-card fallbacks.
    pub card_radius_share: f64,
}

impl Default for CutoutOptions {
    fn default() -> Self {
        Self {
            color_tolerance: 34.0,
            feather_px: 1.5,
            min_coverage: 0.04,
            max_coverage: 0.98,
            card_radius_share: 0.08,
        }
    }
}

fn color_dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    (dr * dr + dg * dg + db * db).sqrt()
}

fn pixel_rgb(image: &Rgba, idx: usize) -> [f64; 3] {
    let o = idx * 4;
    [
        f64::from(image.data[o]),
        f64::from(image.data[o + 1]),
        f64::from(image.data[o + 2]),
    ]
}

fn median_u8(values: &mut [u8]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (f64::from(values[mid - 1]) + f64::from(values[mid])) * 0.5
    } else {
        f64::from(values[mid])
    }
}

fn image_valid(image: &Rgba) -> bool {
    let expected = (image.width as usize)
        .saturating_mul(image.height as usize)
        .saturating_mul(4);
    image.width > 0 && image.height > 0 && image.data.len() >= expected
}

/// Detects a uniform or studio backdrop by sampling the outer border ring.
///
/// Returns the robust median backdrop RGB `[r, g, b]` when at least 75% of opaque border pixels
/// lie within `tolerance` Euclidean RGB units of it, or `None` for busy edges.
#[must_use]
pub fn detect_flat_backdrop(image: &Rgba, tolerance: f64) -> Option<[f64; 3]> {
    if !image_valid(image) || !tolerance.is_finite() || tolerance < 0.0 {
        return None;
    }
    let w = image.width as usize;
    let h = image.height as usize;
    let mut rs = Vec::new();
    let mut gs = Vec::new();
    let mut bs = Vec::new();
    let mut samples = Vec::new();
    let mut push = |x: usize, y: usize| {
        let idx = y * w + x;
        let o = idx * 4;
        if image.data[o + 3] < 16 {
            return;
        }
        rs.push(image.data[o]);
        gs.push(image.data[o + 1]);
        bs.push(image.data[o + 2]);
        samples.push([
            f64::from(image.data[o]),
            f64::from(image.data[o + 1]),
            f64::from(image.data[o + 2]),
        ]);
    };
    for x in 0..w {
        push(x, 0);
        if h > 1 {
            push(x, h - 1);
        }
    }
    for y in 1..h.saturating_sub(1) {
        push(0, y);
        if w > 1 {
            push(w - 1, y);
        }
    }
    if samples.len() < 4 {
        return None;
    }
    let backdrop = [median_u8(&mut rs), median_u8(&mut gs), median_u8(&mut bs)];
    let close = samples
        .iter()
        .filter(|&&c| color_dist(c, backdrop) <= tolerance)
        .count();
    (close * 4 >= samples.len() * 3).then_some(backdrop)
}

/// Checks whether the input PNG already carries meaningful transparency.
fn existing_alpha_mask(image: &Rgba) -> Option<SubjectMask> {
    let total = image.width as usize * image.height as usize;
    let mut alpha = Vec::with_capacity(total);
    let mut transparent = 0usize;
    let mut visible = 0usize;
    for i in 0..total {
        let a = image.data[i * 4 + 3];
        if a < 250 {
            transparent += 1;
        }
        if a > 16 {
            visible += 1;
        }
        alpha.push(a);
    }
    if transparent * 100 >= total && visible * 100 >= total {
        Some(SubjectMask {
            width: image.width,
            height: image.height,
            alpha,
        })
    } else {
        None
    }
}

/// Border-seeded 4-connected flood fill removing pixels close to `backdrop`.
/// Enclosed regions of the same color as the backdrop stay untouched inside the subject.
fn flood_fill_backdrop(image: &Rgba, backdrop: [f64; 3], tolerance: f64) -> SubjectMask {
    let w = image.width as usize;
    let h = image.height as usize;
    let total = w * h;
    let mut removed = vec![false; total];
    let mut queue = VecDeque::new();
    let mut seed = |x: usize, y: usize| {
        let idx = y * w + x;
        if !removed[idx] && color_dist(pixel_rgb(image, idx), backdrop) <= tolerance {
            removed[idx] = true;
            queue.push_back((x, y));
        }
    };
    for x in 0..w {
        seed(x, 0);
        if h > 1 {
            seed(x, h - 1);
        }
    }
    for y in 1..h.saturating_sub(1) {
        seed(0, y);
        if w > 1 {
            seed(w - 1, y);
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let neighbors = [
            (x > 0).then(|| (x - 1, y)),
            (x + 1 < w).then(|| (x + 1, y)),
            (y > 0).then(|| (x, y - 1)),
            (y + 1 < h).then(|| (x, y + 1)),
        ];
        for next in neighbors.into_iter().flatten() {
            let idx = next.1 * w + next.0;
            if !removed[idx] && color_dist(pixel_rgb(image, idx), backdrop) <= tolerance {
                removed[idx] = true;
                queue.push_back(next);
            }
        }
    }

    let mut alpha = vec![255u8; total];
    for (idx, &is_bg) in removed.iter().enumerate() {
        if is_bg {
            alpha[idx] = 0;
            continue;
        }
        let x = idx % w;
        let y = idx / w;
        let touches_bg = (x > 0 && removed[idx - 1])
            || (x + 1 < w && removed[idx + 1])
            || (y > 0 && removed[idx - w])
            || (y + 1 < h && removed[idx + w]);
        if touches_bg && tolerance > 0.0 {
            let d = color_dist(pixel_rgb(image, idx), backdrop);
            let ramp = ((d - tolerance * 0.5) / tolerance).clamp(0.25, 1.0);
            alpha[idx] = (ramp * 255.0).round() as u8;
        }
    }
    SubjectMask {
        width: image.width,
        height: image.height,
        alpha,
    }
}

/// Anti-aliased rounded-rectangle card mask for busy or uniform photos.
fn rounded_card_mask(width: u32, height: u32, radius_share: f64) -> SubjectMask {
    let w = width as usize;
    let h = height as usize;
    let r = (radius_share.clamp(0.0, 0.45) * f64::from(width.min(height))).max(1.0);
    let half_w = f64::from(width) * 0.5;
    let half_h = f64::from(height) * 0.5;
    let bx = (half_w - r).max(0.0);
    let by = (half_h - r).max(0.0);
    let mut alpha = Vec::with_capacity(w * h);
    for y in 0..h {
        let py = (y as f64 + 0.5 - half_h).abs();
        for x in 0..w {
            let px = (x as f64 + 0.5 - half_w).abs();
            let qx = px - bx;
            let qy = py - by;
            let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            alpha.push((cov * 255.0).round() as u8);
        }
    }
    SubjectMask {
        width,
        height,
        alpha,
    }
}

/// Softens edge alpha transitions, trims tightly to non-zero alpha, and zeroes RGB where alpha is `0`.
///
/// Returns `(cropped_image, cropped_mask, [x, y, w, h])` with normalized crop coordinates.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "This pass shares intermediate image data."
)]
pub fn trim_and_feather_alpha(
    image: &Rgba,
    mask: &SubjectMask,
    feather_px: f64,
) -> (Rgba, SubjectMask, [f64; 4]) {
    if !image_valid(image)
        || mask.width != image.width
        || mask.height != image.height
        || mask.alpha.len() != (image.width as usize * image.height as usize)
    {
        return (
            Rgba::default(),
            SubjectMask {
                width: 0,
                height: 0,
                alpha: Vec::new(),
            },
            [0.0; 4],
        );
    }
    let w = image.width as usize;
    let h = image.height as usize;
    let mut alpha = mask.alpha.clone();
    if feather_px.is_finite() && feather_px > 0.25 {
        let rad = feather_px.round().clamp(1.0, 4.0) as isize;
        let orig = alpha.clone();
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if orig[idx] == 0 {
                    continue;
                }
                let mut near_zero = false;
                let mut sum = 0u32;
                let mut count = 0u32;
                for dy in -rad..=rad {
                    let sy = y as isize + dy;
                    if sy < 0 || sy >= h as isize {
                        continue;
                    }
                    for dx in -rad..=rad {
                        let sx = x as isize + dx;
                        if sx < 0 || sx >= w as isize {
                            continue;
                        }
                        let v = orig[sy as usize * w + sx as usize];
                        if v == 0 {
                            near_zero = true;
                        }
                        sum += u32::from(v);
                        count += 1;
                    }
                }
                if near_zero && count > 0 {
                    alpha[idx] = (sum / count) as u8;
                }
            }
        }
    }

    let (mut min_x, mut max_x, mut min_y, mut max_y) = (w, 0usize, h, 0usize);
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if alpha[y * w + x] > 0 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                found = true;
            }
        }
    }
    if !found {
        (min_x, max_x, min_y, max_y) = (0, w - 1, 0, h - 1);
    }
    let cw = max_x - min_x + 1;
    let ch = max_y - min_y + 1;
    let mut out_rgba = vec![0u8; cw * ch * 4];
    let mut out_alpha = vec![0u8; cw * ch];
    for y in 0..ch {
        for x in 0..cw {
            let src_idx = (min_y + y) * w + (min_x + x);
            let dst_idx = y * cw + x;
            let a = alpha[src_idx];
            out_alpha[dst_idx] = a;
            if a > 0 {
                let s = src_idx * 4;
                let d = dst_idx * 4;
                out_rgba[d] = image.data[s];
                out_rgba[d + 1] = image.data[s + 1];
                out_rgba[d + 2] = image.data[s + 2];
                out_rgba[d + 3] = a;
            }
        }
    }
    let crop = [
        min_x as f64 / w as f64,
        min_y as f64 / h as f64,
        cw as f64 / w as f64,
        ch as f64 / h as f64,
    ];
    (
        Rgba {
            width: cw as u32,
            height: ch as u32,
            data: out_rgba,
        },
        SubjectMask {
            width: cw as u32,
            height: ch as u32,
            alpha: out_alpha,
        },
        crop,
    )
}

/// Cuts out the subject of `image` using the safest matching strategy.
///
/// Order: preserve transparent PNG alpha, else remove a flat border-seeded backdrop when
/// coverage stays within `[options.min_coverage, options.max_coverage]`, else return a
/// smooth rounded-card crop so uniform or busy photos are never wiped blank.
#[must_use]
pub fn cutout_subject(image: &Rgba, options: &CutoutOptions) -> CutoutResult {
    if !image_valid(image) {
        return CutoutResult {
            kind: CutoutKind::RoundedCard,
            image: Rgba::default(),
            mask: SubjectMask {
                width: 0,
                height: 0,
                alpha: Vec::new(),
            },
            crop: [0.0; 4],
            coverage: 0.0,
        };
    }
    let (kind, raw_mask, feather) = if let Some(png_mask) = existing_alpha_mask(image) {
        (CutoutKind::TransparentPng, png_mask, 0.0)
    } else if let Some(backdrop) = detect_flat_backdrop(image, options.color_tolerance) {
        let mask = flood_fill_backdrop(image, backdrop, options.color_tolerance);
        let share = mask.coverage();
        if share >= options.min_coverage && share <= options.max_coverage {
            (CutoutKind::FlatBackdrop, mask, options.feather_px)
        } else {
            (
                CutoutKind::RoundedCard,
                rounded_card_mask(image.width, image.height, options.card_radius_share),
                0.0,
            )
        }
    } else {
        (
            CutoutKind::RoundedCard,
            rounded_card_mask(image.width, image.height, options.card_radius_share),
            0.0,
        )
    };
    let coverage = raw_mask.coverage();
    let (cropped, mask, crop) = trim_and_feather_alpha(image, &raw_mask, feather);
    CutoutResult {
        kind,
        image: cropped,
        mask,
        crop,
        coverage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_from_fn(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Rgba {
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                data.extend_from_slice(&f(x, y));
            }
        }
        Rgba {
            width: w,
            height: h,
            data,
        }
    }

    fn alpha_at(res: &CutoutResult, x: u32, y: u32) -> u8 {
        res.mask.alpha[y as usize * res.mask.width as usize + x as usize]
    }

    fn px_at(res: &CutoutResult, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * res.image.width as usize + x as usize) * 4;
        [
            res.image.data[i],
            res.image.data[i + 1],
            res.image.data[i + 2],
            res.image.data[i + 3],
        ]
    }

    #[test]
    fn removes_flat_backdrop_crops_tight_and_zeroes_hidden_rgb() {
        let img = rgba_from_fn(64, 48, |x, y| {
            if (18..46).contains(&x) && (12..36).contains(&y) {
                [220, 80, 40, 255]
            } else {
                [20, 40, 200, 255]
            }
        });
        let res = cutout_subject(&img, &CutoutOptions::default());
        assert_eq!(res.kind, CutoutKind::FlatBackdrop);
        assert_eq!((res.image.width, res.image.height), (28, 24));
        assert!((res.crop[0] - 18.0 / 64.0).abs() < 1e-9);
        assert!((res.crop[1] - 12.0 / 48.0).abs() < 1e-9);
        assert!(res.coverage > 0.15 && res.coverage < 0.30);
        assert_eq!(alpha_at(&res, 14, 12), 255);
        assert_eq!(px_at(&res, 14, 12)[0], 220);
    }

    #[test]
    fn border_flood_fill_respects_enclosed_interior_region() {
        let bg = [18, 175, 45, 255];
        let ring = [245, 240, 235, 255];
        let img = rgba_from_fn(64, 64, |x, y| {
            let outer = (16..48).contains(&x) && (16..48).contains(&y);
            let inner_hole = (26..38).contains(&x) && (26..38).contains(&y);
            if outer && !inner_hole {
                ring
            } else {
                bg
            }
        });
        let res = cutout_subject(&img, &CutoutOptions::default());
        assert_eq!(res.kind, CutoutKind::FlatBackdrop);
        assert_eq!((res.image.width, res.image.height), (32, 32));
        // Enclosed hole pixel at center of cropped 32x32 ring stays opaque.
        assert_eq!(alpha_at(&res, 16, 16), 255);
        // Ring body stays opaque.
        assert_eq!(alpha_at(&res, 6, 6), 255);
    }

    #[test]
    fn uniform_low_contrast_photo_falls_back_to_rounded_card() {
        let img = rgba_from_fn(48, 48, |_, _| [128, 128, 128, 255]);
        let res = cutout_subject(&img, &CutoutOptions::default());
        assert_eq!(res.kind, CutoutKind::RoundedCard);
        assert!(res.coverage > 0.90, "must never turn 100% transparent");
        assert_eq!(alpha_at(&res, 0, 0), 0);
        assert_eq!(px_at(&res, 0, 0), [0, 0, 0, 0]);
        assert_eq!(alpha_at(&res, 24, 24), 255);
    }

    #[test]
    fn transparent_png_preserves_existing_alpha_and_trims() {
        let img = rgba_from_fn(40, 40, |x, y| {
            if (10..30).contains(&x) && (12..28).contains(&y) {
                [210, 120, 60, 255]
            } else {
                [99, 88, 77, 0]
            }
        });
        let res = cutout_subject(&img, &CutoutOptions::default());
        assert_eq!(res.kind, CutoutKind::TransparentPng);
        assert_eq!((res.image.width, res.image.height), (20, 16));
        assert_eq!(alpha_at(&res, 10, 8), 255);
    }

    #[test]
    fn busy_border_skips_flat_backdrop_and_uses_rounded_card() {
        let img = rgba_from_fn(48, 48, |x, y| {
            [
                ((x * 37) % 255) as u8,
                ((y * 53) % 255) as u8,
                (((x + y) * 29) % 255) as u8,
                255,
            ]
        });
        assert_eq!(detect_flat_backdrop(&img, 34.0), None);
        let res = cutout_subject(&img, &CutoutOptions::default());
        assert_eq!(res.kind, CutoutKind::RoundedCard);
        assert_eq!(alpha_at(&res, 0, 0), 0);
        assert_eq!(alpha_at(&res, 24, 24), 255);
    }
}
