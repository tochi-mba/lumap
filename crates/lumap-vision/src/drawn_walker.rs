//! Pure-Rust extraction of a hand-drawn creature from a photo of a sheet of paper
//! (`media-draw-it-and-it-walks`).
//!
//! Detects a bright rectangular page on a darker surface, warps it flat with
//! [`lumap_core::geom::Homography`], removes the paper background (handling warm indoor light),
//! and returns a tightly cropped straight-alpha sprite with its bounding box, foot baseline,
//! center of mass, and a simple legs-vs-hop hint. Low-contrast or blank photos are refused
//! honestly with plain-English errors.

use crate::{Gray, Rgba};
use lumap_core::geom::{Homography, Vec2};
use std::collections::VecDeque;
use std::fmt;

/// Minimum image dimension accepted for paper detection.
const MIN_PHOTO_DIM: u32 = 16;
/// Minimum global contrast (`p95 - p10`, 0..=255) before a photo is refused as flat.
const MIN_GLOBAL_CONTRAST: u8 = 35;
/// Minimum share of the photo covered by the detected bright sheet.
const MIN_PAPER_FRACTION: f64 = 0.10;
/// Maximum share of the page covered by ink before assuming background removal failed.
const MAX_INK_FRACTION: f64 = 0.85;
/// Minimum non-transparent pixels required to count as a drawing.
const MIN_INK_PIXELS: usize = 12;
/// Inset fraction applied inside the rectified page to ignore dark desk slivers along edges.
const PAGE_MARGIN_SHARE: f64 = 0.04;
/// Extra padding pixels around the tightly cropped drawing sprite.
const SPRITE_PAD_PX: u32 = 2;

/// Four corners of a detected sheet of paper in source-image pixels (TL, TR, BR, BL).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperQuad {
    /// Ordered corners: top-left, top-right, bottom-right, bottom-left.
    pub corners: [Vec2; 4],
}

impl PaperQuad {
    /// Signed shoelace area in square pixels.
    #[must_use]
    pub fn signed_area(&self) -> f64 {
        let mut sum = 0.0;
        for i in 0..4 {
            let a = self.corners[i];
            let b = self.corners[(i + 1) % 4];
            sum += a.x * b.y - b.x * a.y;
        }
        0.5 * sum
    }

    /// Positive area in square pixels.
    #[must_use]
    pub fn area(&self) -> f64 {
        self.signed_area().abs()
    }

    /// True when all corners are finite, non-degenerate, and form a convex quad.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        if !self.corners.iter().all(|p| p.is_finite()) || self.area() < 16.0 {
            return false;
        }
        let mut sign = 0.0_f64;
        for i in 0..4 {
            let a = self.corners[i];
            let b = self.corners[(i + 1) % 4];
            let c = self.corners[(i + 2) % 4];
            let cross = (b - a).cross(c - b);
            if cross.abs() < 1e-6 {
                return false;
            }
            if sign == 0.0 {
                sign = cross.signum();
            } else if cross.is_sign_negative() != sign.is_sign_negative() {
                return false;
            }
        }
        true
    }

    /// Natural straightened output size `(width, height)` clamped to `[32, 1024]`.
    #[must_use]
    pub fn output_size(&self) -> (u32, u32) {
        let [tl, tr, br, bl] = self.corners;
        let w = tl.distance(tr).max(bl.distance(br)).round() as i64;
        let h = tl.distance(bl).max(tr.distance(br)).round() as i64;
        (w.clamp(32, 1024) as u32, h.clamp(32, 1024) as u32)
    }
}

/// Plain-English refusal reasons for paper detection and walker extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkerError {
    /// Photo buffer was empty or too small to analyse.
    EmptyImage,
    /// Image had too little contrast between bright and dark regions.
    LowContrast,
    /// No bright rectangular sheet of paper stood out from its background.
    NoPaperFound,
    /// Paper was found, but no clear drawing appeared on it.
    NoDrawingFound,
    /// Quad corners could not form a valid perspective warp.
    DegenerateQuad,
}

impl fmt::Display for WalkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyImage => f.write_str("That picture is too small to read."),
            Self::LowContrast => {
                f.write_str("Not enough contrast to find a drawing on paper. Try brighter light.")
            }
            Self::NoPaperFound => {
                f.write_str("lumap could not find a sheet of paper in that photo.")
            }
            Self::NoDrawingFound => f.write_str(
                "lumap could not find a drawing on that page. Try a darker pen, or move the slider.",
            ),
            Self::DegenerateQuad => f.write_str("The page corners could not be straightened."),
        }
    }
}

impl std::error::Error for WalkerError {}

/// A hand-drawn creature cut out from a straightened sheet of paper.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedWalker {
    /// Tightly cropped straight-alpha RGBA sprite over transparent black.
    pub image: Rgba,
    /// Bounding box `[x0, y0, x1, y1]` (inclusive-exclusive) in straightened paper pixels.
    pub bbox: [u32; 4],
    /// Vertical foot line in sprite-local pixels (bottom edge of the drawing ink).
    pub foot_baseline_y: f32,
    /// Alpha-weighted center of mass `[cx, cy]` in sprite-local pixels.
    pub center_of_mass: [f32; 2],
    /// Count of non-transparent ink pixels kept in the cut-out.
    pub ink_pixels: usize,
    /// True when the lower part splits into two or more separated legs.
    pub has_legs: bool,
}

fn histogram_percentile(hist: &[usize; 256], total: usize, share: f64) -> u8 {
    let want = ((total as f64) * share).round().clamp(0.0, total as f64) as usize;
    let mut seen = 0usize;
    for (level, &count) in hist.iter().enumerate() {
        seen += count;
        if seen >= want {
            return level as u8;
        }
    }
    255
}

fn largest_bright_component(gray: &Gray, threshold: u8) -> (usize, Option<[Vec2; 4]>) {
    let (w, h) = (gray.width as usize, gray.height as usize);
    let mut visited = vec![false; w * h];
    let mut best_count = 0usize;
    let mut best_corners = None;
    let mut queue = VecDeque::new();

    for sy in 0..h {
        for sx in 0..w {
            let start = sy * w + sx;
            if visited[start] || gray.data[start] < threshold {
                continue;
            }
            visited[start] = true;
            queue.push_back((sx, sy));
            let mut count = 0usize;
            let (mut tl, mut tr, mut br, mut bl) = ((sx, sy), (sx, sy), (sx, sy), (sx, sy));
            let (mut min_sum, mut max_sum) = (sx + sy, sx + sy);
            let (mut max_diff, mut min_diff) =
                (sx as isize - sy as isize, sx as isize - sy as isize);

            while let Some((x, y)) = queue.pop_front() {
                count += 1;
                let sum = x + y;
                let diff = x as isize - y as isize;
                if sum < min_sum {
                    (min_sum, tl) = (sum, (x, y));
                }
                if sum > max_sum {
                    (max_sum, br) = (sum, (x, y));
                }
                if diff > max_diff {
                    (max_diff, tr) = (diff, (x, y));
                }
                if diff < min_diff {
                    (min_diff, bl) = (diff, (x, y));
                }
                for (nx, ny) in [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ] {
                    if nx < w && ny < h {
                        let idx = ny * w + nx;
                        if !visited[idx] && gray.data[idx] >= threshold {
                            visited[idx] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }
            if count > best_count {
                best_count = count;
                best_corners = Some([
                    Vec2::new(tl.0 as f64 + 0.5, tl.1 as f64 + 0.5),
                    Vec2::new(tr.0 as f64 + 0.5, tr.1 as f64 + 0.5),
                    Vec2::new(br.0 as f64 + 0.5, br.1 as f64 + 0.5),
                    Vec2::new(bl.0 as f64 + 0.5, bl.1 as f64 + 0.5),
                ]);
            }
        }
    }
    (best_count, best_corners)
}

/// Detects the brightest rectangular sheet of paper sitting on a darker surface.
pub fn detect_paper_quad(photo: &Rgba) -> Result<PaperQuad, WalkerError> {
    if photo.width < MIN_PHOTO_DIM || photo.height < MIN_PHOTO_DIM {
        return Err(WalkerError::EmptyImage);
    }
    let expected = photo.width as usize * photo.height as usize * 4;
    if photo.data.len() < expected {
        return Err(WalkerError::EmptyImage);
    }
    let gray = Gray::from_rgba(photo);
    let mut hist = [0usize; 256];
    for &v in &gray.data {
        hist[usize::from(v)] += 1;
    }
    let total = gray.data.len();
    let p10 = histogram_percentile(&hist, total, 0.10);
    let p50 = histogram_percentile(&hist, total, 0.50);
    let p95 = histogram_percentile(&hist, total, 0.95);
    if p95.saturating_sub(p10) < MIN_GLOBAL_CONTRAST {
        return Err(WalkerError::LowContrast);
    }

    let threshold = (i32::from(p95) - 35)
        .max(i32::from(p50) + 18)
        .clamp(80, 240) as u8;
    let (count, maybe_corners) = largest_bright_component(&gray, threshold);
    if (count as f64) < (total as f64) * MIN_PAPER_FRACTION {
        return Err(WalkerError::NoPaperFound);
    }
    let corners = maybe_corners.ok_or(WalkerError::NoPaperFound)?;
    let quad = PaperQuad { corners };
    if !quad.is_valid() || quad.area() < (total as f64) * MIN_PAPER_FRACTION {
        return Err(WalkerError::NoPaperFound);
    }
    Ok(quad)
}

fn sample_rgba_bilinear(photo: &Rgba, x: f64, y: f64) -> [u8; 4] {
    let w = i64::from(photo.width);
    let h = i64::from(photo.height);
    let fx = (x - 0.5).clamp(0.0, (w - 1) as f64);
    let fy = (y - 0.5).clamp(0.0, (h - 1) as f64);
    let x0 = fx.floor() as i64;
    let y0 = fy.floor() as i64;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f64;
    let ty = fy - y0 as f64;
    let px = |ix: i64, iy: i64| -> [f64; 4] {
        let off = (iy * w + ix) as usize * 4;
        [
            f64::from(photo.data[off]),
            f64::from(photo.data[off + 1]),
            f64::from(photo.data[off + 2]),
            f64::from(photo.data[off + 3]),
        ]
    };
    let (p00, p10, p01, p11) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    let mut out = [0u8; 4];
    for c in 0..4 {
        let top = p00[c] * (1.0 - tx) + p10[c] * tx;
        let bot = p01[c] * (1.0 - tx) + p11[c] * tx;
        out[c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Warps `quad` from `photo` into a flat upright rectangle of `out_size` via `Homography`.
pub fn straighten_paper(
    photo: &Rgba,
    quad: &PaperQuad,
    out_size: (u32, u32),
) -> Result<Rgba, WalkerError> {
    let (ow, oh) = out_size;
    if ow == 0 || oh == 0 || photo.width == 0 || photo.height == 0 || !quad.is_valid() {
        return Err(WalkerError::DegenerateQuad);
    }
    let dst = [
        Vec2::new(0.0, 0.0),
        Vec2::new(f64::from(ow), 0.0),
        Vec2::new(f64::from(ow), f64::from(oh)),
        Vec2::new(0.0, f64::from(oh)),
    ];
    let h = Homography::from_points(dst, quad.corners).map_err(|_| WalkerError::DegenerateQuad)?;
    let mut data = vec![0u8; ow as usize * oh as usize * 4];
    for y in 0..oh {
        for x in 0..ow {
            let p = h
                .map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
                .ok_or(WalkerError::DegenerateQuad)?;
            let rgba = sample_rgba_bilinear(photo, p.x, p.y);
            let off = (y as usize * ow as usize + x as usize) * 4;
            data[off..off + 4].copy_from_slice(&rgba);
        }
    }
    Ok(Rgba {
        width: ow,
        height: oh,
        data,
    })
}

fn estimate_paper_rgb(page: &Rgba, x0: u32, y0: u32, x1: u32, y1: u32) -> [f64; 3] {
    let mut hists = [[0usize; 256]; 3];
    let mut count = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let off = (y as usize * page.width as usize + x as usize) * 4;
            hists[0][usize::from(page.data[off])] += 1;
            hists[1][usize::from(page.data[off + 1])] += 1;
            hists[2][usize::from(page.data[off + 2])] += 1;
            count += 1;
        }
    }
    if count == 0 {
        return [255.0, 255.0, 255.0];
    }
    [
        f64::from(histogram_percentile(&hists[0], count, 0.75)),
        f64::from(histogram_percentile(&hists[1], count, 0.75)),
        f64::from(histogram_percentile(&hists[2], count, 0.75)),
    ]
}

fn detect_legs(sprite: &Rgba) -> bool {
    if sprite.width < 6 || sprite.height < 6 {
        return false;
    }
    let y = (sprite.height * 4) / 5;
    let mut runs = 0usize;
    let mut in_run = false;
    for x in 0..sprite.width {
        let a = sprite.data[(y as usize * sprite.width as usize + x as usize) * 4 + 3];
        if a > 32 {
            if !in_run {
                runs += 1;
                in_run = true;
            }
        } else {
            in_run = false;
        }
    }
    runs >= 2
}

/// Detects the page in `photo`, straightens it, removes the paper background using
/// `paper_left_in` (`0.0` removes aggressively, `1.0` keeps faint pencil), and returns the
/// tightly cropped walker sprite.
pub fn extract_drawn_walker(
    photo: &Rgba,
    paper_left_in: f32,
) -> Result<ExtractedWalker, WalkerError> {
    let quad = detect_paper_quad(photo)?;
    let page = straighten_paper(photo, &quad, quad.output_size())?;
    let (pw, ph) = (page.width, page.height);
    let mx = (f64::from(pw) * PAGE_MARGIN_SHARE).round() as u32;
    let my = (f64::from(ph) * PAGE_MARGIN_SHARE).round() as u32;
    let (ix0, iy0, ix1, iy1) = (mx, my, pw.saturating_sub(mx), ph.saturating_sub(my));
    if ix1 <= ix0 || iy1 <= iy0 {
        return Err(WalkerError::NoDrawingFound);
    }

    let [pr, pg, pb] = estimate_paper_rgb(&page, ix0, iy0, ix1, iy1);
    let paper_luma = 0.2126 * pr + 0.7152 * pg + 0.0722 * pb;
    let keep = if paper_left_in.is_finite() {
        f64::from(paper_left_in.clamp(0.0, 1.0))
    } else {
        0.5
    };
    let thresh = 72.0 - 46.0 * keep;
    let ramp = 16.0;

    let mut mask = vec![0u8; pw as usize * ph as usize];
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (pw, ph, 0u32, 0u32);
    let mut ink_pixels = 0usize;
    for y in iy0..iy1 {
        for x in ix0..ix1 {
            let idx = y as usize * pw as usize + x as usize;
            let off = idx * 4;
            let (r, g, b) = (
                f64::from(page.data[off]),
                f64::from(page.data[off + 1]),
                f64::from(page.data[off + 2]),
            );
            let dist = ((r - pr).powi(2) + (g - pg).powi(2) + (b - pb).powi(2)).sqrt();
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let score = dist.max((paper_luma - luma).max(0.0) * 1.2);
            if score > thresh {
                let alpha = (((score - thresh) / ramp).clamp(0.0, 1.0) * 255.0).round() as u8;
                if alpha > 0 {
                    mask[idx] = alpha;
                    ink_pixels += 1;
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x + 1);
                    max_y = max_y.max(y + 1);
                }
            }
        }
    }

    let area = (ix1 - ix0) as usize * (iy1 - iy0) as usize;
    if ink_pixels < MIN_INK_PIXELS || (ink_pixels as f64) > (area as f64) * MAX_INK_FRACTION {
        return Err(WalkerError::NoDrawingFound);
    }
    let sx0 = min_x.saturating_sub(SPRITE_PAD_PX);
    let sy0 = min_y.saturating_sub(SPRITE_PAD_PX);
    let sx1 = (max_x + SPRITE_PAD_PX).min(pw);
    let sy1 = (max_y + SPRITE_PAD_PX).min(ph);
    let (sw, sh) = (sx1 - sx0, sy1 - sy0);
    let mut sprite_data = vec![0u8; sw as usize * sh as usize * 4];
    let (mut mass_x, mut mass_y, mut mass_w) = (0.0_f64, 0.0_f64, 0.0_f64);
    for dy in 0..sh {
        for dx in 0..sw {
            let src_idx = (sy0 + dy) as usize * pw as usize + (sx0 + dx) as usize;
            let a = mask[src_idx];
            if a == 0 {
                continue;
            }
            let src_off = src_idx * 4;
            let dst_off = (dy as usize * sw as usize + dx as usize) * 4;
            sprite_data[dst_off..dst_off + 3].copy_from_slice(&page.data[src_off..src_off + 3]);
            sprite_data[dst_off + 3] = a;
            let w = f64::from(a);
            mass_x += (f64::from(dx) + 0.5) * w;
            mass_y += (f64::from(dy) + 0.5) * w;
            mass_w += w;
        }
    }
    let image = Rgba {
        width: sw,
        height: sh,
        data: sprite_data,
    };
    let has_legs = detect_legs(&image);
    let com = if mass_w > 0.0 {
        [(mass_x / mass_w) as f32, (mass_y / mass_w) as f32]
    } else {
        [sw as f32 * 0.5, sh as f32 * 0.5]
    };
    Ok(ExtractedWalker {
        image,
        bbox: [min_x, min_y, max_x, max_y],
        foot_baseline_y: (max_y - sy0) as f32,
        center_of_mass: com,
        ink_pixels,
        has_legs,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn paint_photo(w: u32, h: u32, bg: [u8; 4], f: impl Fn(f64, f64) -> Option<[u8; 4]>) -> Rgba {
        let mut data = vec![0u8; w as usize * h as usize * 4];
        for y in 0..h {
            for x in 0..w {
                let px = f(f64::from(x) + 0.5, f64::from(y) + 0.5).unwrap_or(bg);
                let off = (y as usize * w as usize + x as usize) * 4;
                data[off..off + 4].copy_from_slice(&px);
            }
        }
        Rgba {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn white_page_with_dark_blob_extracts_clean_walker() {
        let photo = paint_photo(200, 150, [25, 25, 30, 255], |x, y| {
            let on_page = (30.0..170.0).contains(&x) && (20.0..130.0).contains(&y);
            if !on_page {
                return None;
            }
            let in_blob = (85.0..115.0).contains(&x) && (55.0..95.0).contains(&y);
            Some(if in_blob {
                [20, 30, 40, 255]
            } else {
                [245, 242, 236, 255]
            })
        });
        let walker = extract_drawn_walker(&photo, 0.5).unwrap();
        assert!(walker.ink_pixels > 900);
        assert!(!walker.has_legs);
        assert!(walker.foot_baseline_y > 35.0);
        let [cx, cy] = walker.center_of_mass;
        assert!((cx - walker.image.width as f32 * 0.5).abs() < 2.0);
        assert!((cy - walker.image.height as f32 * 0.5).abs() < 2.0);
        // Corner padding pixel remains transparent (paper removed).
        assert_eq!(walker.image.data[3], 0);
    }

    #[test]
    fn tilted_trapezoid_page_rectifies_flat_and_extracts_walker() {
        let quad = PaperQuad {
            corners: [
                Vec2::new(45.0, 20.0),
                Vec2::new(155.0, 24.0),
                Vec2::new(178.0, 130.0),
                Vec2::new(22.0, 126.0),
            ],
        };
        let to_page = Homography::from_points(
            quad.corners,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        )
        .unwrap();
        let photo = paint_photo(200, 150, [20, 20, 20, 255], |x, y| {
            let uv = to_page.map(Vec2::new(x, y))?;
            if !(0.0..=1.0).contains(&uv.x) || !(0.0..=1.0).contains(&uv.y) {
                return None;
            }
            let drawn = (0.35..0.65).contains(&uv.x) && (0.30..0.70).contains(&uv.y);
            Some(if drawn {
                [15, 15, 25, 255]
            } else {
                [240, 240, 235, 255]
            })
        });
        let detected = detect_paper_quad(&photo).unwrap();
        assert!(detected.is_valid());
        let walker = extract_drawn_walker(&photo, 0.5).unwrap();
        assert!(walker.ink_pixels > 800);
        assert!(walker.bbox[2] > walker.bbox[0] && walker.bbox[3] > walker.bbox[1]);
    }

    #[test]
    fn uniform_and_blank_photos_are_refused_honestly() {
        for shade in [0u8, 128, 250] {
            let flat = paint_photo(80, 60, [shade, shade, shade, 255], |_, _| None);
            assert_eq!(detect_paper_quad(&flat), Err(WalkerError::LowContrast));
            assert_eq!(
                extract_drawn_walker(&flat, 0.5),
                Err(WalkerError::LowContrast)
            );
        }
        let blank_page = paint_photo(160, 120, [20, 20, 20, 255], |x, y| {
            ((25.0..135.0).contains(&x) && (20.0..100.0).contains(&y))
                .then_some([245, 245, 245, 255])
        });
        assert_eq!(
            extract_drawn_walker(&blank_page, 0.5),
            Err(WalkerError::NoDrawingFound)
        );
    }

    #[test]
    fn two_leg_shape_sets_has_legs_true() {
        let photo = paint_photo(200, 150, [20, 20, 20, 255], |x, y| {
            let on_page = (25.0..175.0).contains(&x) && (15.0..135.0).contains(&y);
            if !on_page {
                return None;
            }
            let body = (75.0..125.0).contains(&x) && (45.0..85.0).contains(&y);
            let leg_l = (78.0..92.0).contains(&x) && (85.0..115.0).contains(&y);
            let leg_r = (108.0..122.0).contains(&x) && (85.0..115.0).contains(&y);
            Some(if body || leg_l || leg_r {
                [25, 25, 25, 255]
            } else {
                [245, 245, 245, 255]
            })
        });
        let walker = extract_drawn_walker(&photo, 0.5).unwrap();
        assert!(walker.has_legs);
    }
}
