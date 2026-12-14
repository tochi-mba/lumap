//! Small egui textures of source frames for the tree and the inspectors.

use eframe::egui;
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::Arc;

/// Longest side of a thumbnail texture.
pub const THUMB_SIZE: u32 = 160;

/// Minimum interval between re-downscaling live changing frames for the same source thumbnail.
const LIVE_THUMB_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

/// One source's thumbnail.
struct Entry {
    /// The frame it was made from: its address, size and fingerprint.
    key: (usize, u32, u32, u64),
    texture: egui::TextureHandle,
    size: (u32, u32),
    updated_at: std::time::Instant,
    /// The source changes by itself (a film, a camera, a generator). Only such a source is
    /// held to [`LIVE_THUMB_INTERVAL`]: a still picture that is changed (a test pattern
    /// switched twice in quick succession) shows each change at once.
    live: bool,
}

/// Caches one texture per source, re-uploaded only when the frame changes (throttled to <= 4 Hz
/// for large live frames so 1080p thumbnails never stall the UI thread).
#[derive(Default)]
pub struct Thumbnails {
    textures: HashMap<String, Entry>,
}

/// Lightweight content fingerprint so a freed-and-reused [`Arc<Frame>`] pointer at the same
/// address still misses when dimensions or pixel samples differ: sixteen samples, one in the
/// middle of each cell of a 4 by 4 grid over the picture.
fn frame_fingerprint(frame: &Frame) -> u64 {
    let w = u64::from(frame.width);
    let h = u64::from(frame.height);
    let mut hash = (w << 32) | h;
    for j in 0..4u64 {
        for i in 0..4u64 {
            let (x, y) = ((2 * i + 1) * w / 8, (2 * j + 1) * h / 8);
            let p = frame.pixel(x as i64, y as i64);
            let px = u64::from(u32::from_le_bytes(p));
            hash = hash.rotate_left(13) ^ px.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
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
        if let Some(e) = self.textures.get(id) {
            let large_live = e.live && frame.width.saturating_mul(frame.height) > 320 * 240;
            if e.key == key
                || (large_live && now.saturating_duration_since(e.updated_at) < LIVE_THUMB_INTERVAL)
            {
                return (e.texture.id(), e.size);
            }
        }
        let image = downscale_box(&frame.rgba, frame.width, frame.height, THUMB_SIZE);
        let size = (image.width() as u32, image.height() as u32);
        if let Some(e) = self.textures.get_mut(id) {
            e.texture.set(image, egui::TextureOptions::LINEAR);
            e.key = key;
            e.size = size;
            e.updated_at = now;
            return (e.texture.id(), e.size);
        }
        let texture = ctx.load_texture(format!("thumb:{id}"), image, egui::TextureOptions::LINEAR);
        let tid = texture.id();
        self.textures.insert(
            id.to_string(),
            Entry {
                key,
                texture,
                size,
                updated_at: now,
                // Until told otherwise a source is taken to change by itself.
                live: true,
            },
        );
        (tid, size)
    }

    /// Drops textures for sources that no longer exist.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.textures.retain(|id, _| keep(id));
    }

    /// Notes which sources change by themselves; the others are never held back.
    pub fn mark_live(&mut self, live: impl Fn(&str) -> bool) {
        for (id, e) in &mut self.textures {
            e.live = live(id);
        }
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

/// Aspect-preserving box-filtered downscale of raw RGBA so the longest side is at most
/// `max_side`: every source pixel counts towards the one it falls in, so a one-pixel grid line
/// or a clock's thin hand greys out evenly instead of vanishing or strobing as
/// [`downscale_rgba`]'s strided pick would have it. One pass over the rows; thumbnails are
/// made at most four times a second, so a 1080p frame stays cheap enough.
#[must_use]
pub fn downscale_box(rgba: &[u8], width: u32, height: u32, max_side: u32) -> egui::ColorImage {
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
    // Which output column each source column falls in, and how many fall in each. Shrinking,
    // so every output column and row gets at least one.
    let col_of: Vec<usize> = (0..width)
        .map(|sx| (u64::from(sx) * u64::from(w) / u64::from(width)) as usize)
        .collect();
    let mut col_count = vec![0u64; w as usize];
    for &c in &col_of {
        col_count[c] += 1;
    }
    let mut pixels = Vec::with_capacity((w * h) as usize);
    let mut sums = vec![[0u64; 4]; w as usize];
    let flush = |pixels: &mut Vec<egui::Color32>, sums: &mut [[u64; 4]], rows: u64| {
        for (s, &cols) in sums.iter_mut().zip(&col_count) {
            let n = (cols * rows).max(1);
            pixels.push(egui::Color32::from_rgba_unmultiplied(
                (s[0] / n) as u8,
                (s[1] / n) as u8,
                (s[2] / n) as u8,
                (s[3] / n) as u8,
            ));
            *s = [0; 4];
        }
    };
    let (mut band, mut rows) = (0u64, 0u64);
    for (sy, line) in (0..u64::from(height)).zip(rgba.chunks_exact(width as usize * 4)) {
        let y = sy * u64::from(h) / u64::from(height);
        if y != band {
            flush(&mut pixels, &mut sums, rows);
            (band, rows) = (y, 0);
        }
        for (px, &c) in line.chunks_exact(4).zip(&col_of) {
            let s = &mut sums[c];
            for (part, &v) in s.iter_mut().zip(px) {
                *part += u64::from(v);
            }
        }
        rows += 1;
    }
    flush(&mut pixels, &mut sums, rows);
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
    fn a_thin_grid_greys_out_evenly_instead_of_aliasing() {
        assert_eq!(downscale_box(&[], 0, 0, 160).size, [1, 1]);
        let small = downscale_box(&[7; 4 * 6], 3, 2, 160);
        assert_eq!(small.size, [3, 2], "small enough already");
        // Every fourth column lit: a strided pick lands on every lit one or none of them.
        let f = Frame::from_fn(640, 480, |x, _| {
            if x % 4 == 0 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let img = downscale_box(&f.rgba, 640, 480, 160);
        assert_eq!(img.size, [160, 120]);
        assert!(img
            .pixels
            .iter()
            .all(|p| *p == egui::Color32::from_rgba_unmultiplied(63, 63, 63, 255)));
        // Sizes that do not divide evenly still cover every output pixel.
        let odd = downscale_box(&vec![90u8; 333 * 201 * 4], 333, 201, 160);
        assert_eq!(odd.size, [160, 97]);
        assert_eq!(odd.pixels.len(), 160 * 97);
        assert!(odd
            .pixels
            .iter()
            .all(|p| *p == egui::Color32::from_rgba_unmultiplied(90, 90, 90, 90)));
    }

    #[test]
    fn the_fingerprint_sees_a_change_off_the_old_sample_points() {
        let a = Frame::solid(8, 8, [0, 0, 0, 255]);
        let mut b = a.clone();
        b.rgba[(8 + 1) * 4] = 200;
        assert_ne!(frame_fingerprint(&a), frame_fingerprint(&b));
    }

    #[test]
    fn a_still_source_shows_every_change_at_once() {
        let ctx = egui::Context::default();
        let mut t = Thumbnails::default();
        let first = Arc::new(Frame::solid(400, 300, [1; 4]));
        assert_eq!(t.get(&ctx, "pattern", &first).1, (160, 120));
        t.mark_live(|id| id != "pattern");
        // Switched again straight away: shown at once, however soon after the last.
        let second = Arc::new(Frame::solid(640, 320, [2; 4]));
        assert_eq!(t.get(&ctx, "pattern", &second).1, (160, 80));
        let third = Arc::new(Frame::solid(480, 480, [3; 4]));
        assert_eq!(t.get(&ctx, "pattern", &third).1, (160, 160));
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
