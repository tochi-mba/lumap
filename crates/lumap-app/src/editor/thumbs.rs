//! Small egui textures of source frames for the tree and the inspectors.

use eframe::egui;
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::Arc;

/// Longest side of a thumbnail texture.
pub const THUMB_SIZE: u32 = 160;

/// Minimum interval between re-downscaling live changing frames for the same source thumbnail.
const LIVE_THUMB_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

/// Caches one texture per source, re-uploaded only when the frame changes (throttled to <= 4 Hz
/// for large live frames so 1080p thumbnails never stall the UI thread).
#[derive(Default)]
pub struct Thumbnails {
    textures: HashMap<
        String,
        (
            (usize, u32, u32, u64),
            egui::TextureHandle,
            (u32, u32),
            std::time::Instant,
        ),
    >,
}

/// Lightweight content fingerprint so a freed-and-reused [`Arc<Frame>`] pointer at the same
/// address still misses when dimensions or pixel samples differ.
fn frame_fingerprint(frame: &Frame) -> u64 {
    let w = frame.width;
    let h = frame.height;
    let mut hash = u64::from(w) << 32 | u64::from(h);
    let samples = [
        (0, 0),
        (w / 2, h / 2),
        (w.saturating_sub(1), 0),
        (0, h.saturating_sub(1)),
        (w.saturating_sub(1), h.saturating_sub(1)),
        (w / 4, h / 4),
        (w * 3 / 4, h * 3 / 4),
    ];
    for (x, y) in samples {
        let p = frame.pixel(i64::from(x), i64::from(y));
        let px = u64::from(u32::from_le_bytes(p));
        hash = hash.rotate_left(13) ^ px.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    hash
}

impl Thumbnails {
    /// Returns the texture for `frame`, uploading when it is new for this source.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        frame: &Arc<Frame>,
    ) -> (egui::TextureId, (u32, u32)) {
        let key = (
            Arc::as_ptr(frame) as usize,
            frame.width,
            frame.height,
            frame_fingerprint(frame),
        );
        let now = std::time::Instant::now();
        if let Some((k, tex, size, updated_at)) = self.textures.get(id) {
            let large_live = frame.width.saturating_mul(frame.height) > 320 * 240;
            if *k == key
                || (large_live && now.saturating_duration_since(*updated_at) < LIVE_THUMB_INTERVAL)
            {
                return (tex.id(), *size);
            }
        }
        let image = if frame.width.saturating_mul(frame.height) > 320 * 240 {
            downscale_rgba(&frame.rgba, frame.width, frame.height, THUMB_SIZE)
        } else {
            downscale(frame, THUMB_SIZE)
        };
        let size = (image.width() as u32, image.height() as u32);
        if let Some((k, tex, sz, updated_at)) = self.textures.get_mut(id) {
            tex.set(image, egui::TextureOptions::LINEAR);
            *k = key;
            *sz = size;
            *updated_at = now;
            return (tex.id(), *sz);
        }
        let tex = ctx.load_texture(format!("thumb:{id}"), image, egui::TextureOptions::LINEAR);
        let tid = tex.id();
        self.textures.insert(id.to_string(), (key, tex, size, now));
        (tid, size)
    }

    /// Drops textures for sources that no longer exist.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.textures.retain(|id, _| keep(id));
    }

    /// Number of cached textures.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// True when nothing is cached.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

/// Fits a `(src_w, src_h)` preview inside `bounds` while preserving aspect ratio.
#[must_use]
pub fn fit_rect(bounds: egui::Rect, src_w: u32, src_h: u32) -> egui::Rect {
    if src_w == 0 || src_h == 0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return bounds;
    }
    let src_aspect = src_w as f32 / src_h as f32;
    let dst_aspect = bounds.width() / bounds.height();
    let size = if src_aspect > dst_aspect {
        egui::vec2(bounds.width(), bounds.width() / src_aspect)
    } else {
        egui::vec2(bounds.height() * src_aspect, bounds.height())
    };
    egui::Rect::from_center_size(bounds.center(), size)
}

/// Aspect-preserving box-filtered downscale so the longest side is at most `max`.
pub fn downscale(frame: &Frame, max: u32) -> egui::ColorImage {
    let scale = f64::from(max) / f64::from(frame.width.max(frame.height).max(1));
    let (w, h) = if scale >= 1.0 {
        (frame.width, frame.height)
    } else {
        (
            (f64::from(frame.width) * scale).round().max(1.0) as u32,
            (f64::from(frame.height) * scale).round().max(1.0) as u32,
        )
    };
    let mut pixels = Vec::with_capacity((w * h) as usize);
    if w == frame.width && h == frame.height {
        for y in 0..h {
            for x in 0..w {
                let p = frame.pixel(i64::from(x), i64::from(y));
                pixels.push(egui::Color32::from_rgba_unmultiplied(
                    p[0], p[1], p[2], p[3],
                ));
            }
        }
    } else {
        for y in 0..h {
            let sy0 = (i64::from(y) * i64::from(frame.height)) / i64::from(h);
            let sy1 = (((i64::from(y) + 1) * i64::from(frame.height)) / i64::from(h))
                .max(sy0 + 1)
                .min(i64::from(frame.height));
            for x in 0..w {
                let sx0 = (i64::from(x) * i64::from(frame.width)) / i64::from(w);
                let sx1 = (((i64::from(x) + 1) * i64::from(frame.width)) / i64::from(w))
                    .max(sx0 + 1)
                    .min(i64::from(frame.width));
                let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let p = frame.pixel(sx, sy);
                        r += u32::from(p[0]);
                        g += u32::from(p[1]);
                        b += u32::from(p[2]);
                        a += u32::from(p[3]);
                        n += 1;
                    }
                }
                let n = n.max(1);
                pixels.push(egui::Color32::from_rgba_unmultiplied(
                    (r / n) as u8,
                    (g / n) as u8,
                    (b / n) as u8,
                    (a / n) as u8,
                ));
            }
        }
    }
    egui::ColorImage {
        size: [w as usize, h as usize],
        source_size: egui::Vec2::new(w as f32, h as f32),
        pixels,
    }
}

/// Fast aspect-preserving nearest-stride downscale for live RGBA camera previews so the UI
/// thread never uploads 1080p textures every 80-100 ms.
#[must_use]
pub fn downscale_rgba(rgba: &[u8], width: u32, height: u32, max_side: u32) -> egui::ColorImage {
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if width == 0 || height == 0 || rgba.len() < expected {
        return egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0; 4]);
    }
    let longest = width.max(height);
    if max_side == 0 || longest <= max_side {
        return egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            &rgba[..expected],
        );
    }
    let scale = f64::from(max_side) / f64::from(longest);
    let w = (f64::from(width) * scale).round().max(1.0) as u32;
    let h = (f64::from(height) * scale).round().max(1.0) as u32;
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let sy = ((u64::from(y) * u64::from(height)) / u64::from(h)) as usize;
        let row_base = sy * width as usize;
        for x in 0..w {
            let sx = ((u64::from(x) * u64::from(width)) / u64::from(w)) as usize;
            let idx = (row_base + sx) * 4;
            pixels.push(egui::Color32::from_rgba_unmultiplied(
                rgba[idx],
                rgba[idx + 1],
                rgba[idx + 2],
                rgba[idx + 3],
            ));
        }
    }
    egui::ColorImage {
        size: [w as usize, h as usize],
        source_size: egui::Vec2::new(w as f32, h as f32),
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscale_rgba_limits_longest_side_and_handles_empty() {
        assert_eq!(downscale_rgba(&[], 0, 0, 480).size, [1, 1]);
        let src = vec![200u8; 1920 * 1080 * 4];
        let small = downscale_rgba(&src, 1920, 1080, 480);
        assert_eq!(small.size, [480, 270]);
        assert_eq!(
            small.pixels[0],
            egui::Color32::from_rgba_unmultiplied(200, 200, 200, 200)
        );
    }

    #[test]
    fn downscale_limits_the_longest_side() {
        let f = Frame::from_fn(400, 100, |x, _| [(x / 2) as u8, 0, 0, 255]);
        let img = downscale(&f, 100);
        assert_eq!(img.size, [100, 25]);
        let small = Frame::solid(10, 5, [1, 2, 3, 4]);
        let img = downscale(&small, 100);
        assert_eq!(img.size, [10, 5]);
        assert_eq!(
            img.pixels[0],
            egui::Color32::from_rgba_unmultiplied(1, 2, 3, 4)
        );
        let tall = Frame::solid(1, 1000, [0; 4]);
        assert_eq!(downscale(&tall, 50).size, [1, 50]);
    }

    #[test]
    fn box_filter_averages_checker_instead_of_dropping_rows() {
        let f = Frame::from_fn(4, 4, |x, _| {
            if x % 2 == 0 {
                [200, 200, 200, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let img = downscale(&f, 2);
        assert_eq!(img.size, [2, 2]);
        assert_eq!(img.pixels[0].r(), 100);
    }

    #[test]
    fn cache_uploads_once_per_frame() {
        let ctx = egui::Context::default();
        let mut t = Thumbnails::default();
        assert!(t.is_empty());
        let a = Arc::new(Frame::solid(4, 4, [9; 4]));
        let (id1, size) = t.get(&ctx, "s", &a);
        assert_eq!(size, (4, 4));
        let (id2, _) = t.get(&ctx, "s", &a);
        assert_eq!(id1, id2, "same frame, same texture");
        let b = Arc::new(Frame::solid(8, 4, [1; 4]));
        let (id3, size3) = t.get(&ctx, "s", &b);
        assert_eq!(id1, id3, "reuses texture handle in place");
        assert_eq!(size3, (8, 4));
        assert_eq!(t.len(), 1);
        t.get(&ctx, "other", &a);
        t.retain(|id| id == "s");
        assert_eq!(t.len(), 1);
    }
}
