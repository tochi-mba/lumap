//! Sprite-sheet cell extraction and layered avatar compositing (`base` + `eyes` + `mouth`)
//! for [`crate::companion::CompanionFrameSource`].

use lumap_core::companion::{AvatarRig, CompanionMood, LayeredRig, SpriteSheetRig};
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct LoadedBitmap {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Caches decoded avatar rig bitmaps on disk so per-frame blinking and lip-sync need zero I/O.
#[derive(Debug, Default)]
pub struct RigCache {
    bitmaps: HashMap<String, Option<LoadedBitmap>>,
    scratch: Vec<u8>,
}

impl RigCache {
    fn load_bitmap(&mut self, path: &str) -> Option<&LoadedBitmap> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return None;
        }
        if !self.bitmaps.contains_key(trimmed) {
            let decoded = match crate::local_path::open_image(trimmed) {
                Ok(img) => {
                    let rgba = img.into_rgba8();
                    let (w, h) = rgba.dimensions();
                    Some(LoadedBitmap {
                        width: w,
                        height: h,
                        rgba: rgba.into_raw(),
                    })
                }
                Err(e) => {
                    log::warn!("companion rig image {trimmed:?}: {e}");
                    None
                }
            };
            self.bitmaps.insert(trimmed.to_string(), decoded);
        }
        self.bitmaps.get(trimmed).and_then(Option::as_ref)
    }

    /// Resolves `(width, height, &rgba, bob_y_fraction)` for `rig` at `(mood, speaking, t)`.
    pub fn render_rig(
        &mut self,
        rig: &AvatarRig,
        mood: CompanionMood,
        speaking: bool,
        t: f64,
    ) -> Option<(u32, u32, &[u8], f32)> {
        match rig {
            AvatarRig::SpriteSheet(sheet) => self.render_sprite_sheet(sheet, mood, speaking, t),
            AvatarRig::Layered(layered) => self.render_layered(layered, speaking, t),
        }
    }

    fn render_sprite_sheet(
        &mut self,
        sheet: &SpriteSheetRig,
        mood: CompanionMood,
        speaking: bool,
        t: f64,
    ) -> Option<(u32, u32, &[u8], f32)> {
        let path = sheet.path.trim().to_string();
        let (sw, sh) = {
            let bmp = self.load_bitmap(&path)?;
            (bmp.width, bmp.height)
        };
        let cols = sheet.cols.max(1);
        let rows = sheet.rows.max(1);
        let cell_w = sw / cols;
        let cell_h = sh / rows;
        if cell_w == 0 || cell_h == 0 {
            return None;
        }
        let (col, row) = sheet.frame_cell(mood, speaking, t);
        let src_x = (col.min(cols - 1)) * cell_w;
        let src_y = (row.min(rows - 1)) * cell_h;

        let bmp = self.bitmaps.get(&path).and_then(Option::as_ref)?;
        self.scratch.clear();
        self.scratch.resize((cell_w * cell_h * 4) as usize, 0);
        for y in 0..cell_h {
            let sy = (src_y + y) as usize;
            let src_start = (sy * bmp.width as usize + src_x as usize) * 4;
            let src_end = src_start + (cell_w as usize * 4);
            let dst_start = (y * cell_w * 4) as usize;
            if src_end <= bmp.rgba.len() {
                self.scratch[dst_start..dst_start + cell_w as usize * 4]
                    .copy_from_slice(&bmp.rgba[src_start..src_end]);
            }
        }
        for px in self.scratch.chunks_exact_mut(4) {
            let a = f32::from(px[3]) / 255.0;
            px[0] = (f32::from(px[0]) * a).round() as u8;
            px[1] = (f32::from(px[1]) * a).round() as u8;
            px[2] = (f32::from(px[2]) * a).round() as u8;
        }
        Some((cell_w, cell_h, &self.scratch, sheet.bob_offset(speaking, t)))
    }

    fn render_layered(
        &mut self,
        layered: &LayeredRig,
        speaking: bool,
        t: f64,
    ) -> Option<(u32, u32, &[u8], f32)> {
        let base_path = layered.base_path.trim().to_string();
        let (w, h) = {
            let base = self.load_bitmap(&base_path)?;
            (base.width, base.height)
        };
        if w == 0 || h == 0 {
            return None;
        }
        let eye_path = if layered.blink_active(t) && !layered.eyes_closed_path.trim().is_empty() {
            layered.eyes_closed_path.trim().to_string()
        } else {
            layered.eyes_open_path.trim().to_string()
        };
        let mouth_path =
            if layered.mouth_open(speaking, t) && !layered.mouth_open_path.trim().is_empty() {
                layered.mouth_open_path.trim().to_string()
            } else {
                layered.mouth_closed_path.trim().to_string()
            };

        // Ensure cached before immutable borrows.
        let _ = self.load_bitmap(&eye_path);
        let _ = self.load_bitmap(&mouth_path);

        let base = self.bitmaps.get(&base_path).and_then(Option::as_ref)?;
        self.scratch.clear();
        self.scratch.resize((w * h * 4) as usize, 0);
        for (dst, src) in self
            .scratch
            .chunks_exact_mut(4)
            .zip(base.rgba.chunks_exact(4))
        {
            let a = f32::from(src[3]) / 255.0;
            dst[0] = (f32::from(src[0]) * a).round() as u8;
            dst[1] = (f32::from(src[1]) * a).round() as u8;
            dst[2] = (f32::from(src[2]) * a).round() as u8;
            dst[3] = src[3];
        }

        for overlay_path in [&eye_path, &mouth_path] {
            if let Some(ov) = self.bitmaps.get(overlay_path).and_then(Option::as_ref) {
                composite_overlay(&mut self.scratch, w, h, ov);
            }
        }

        Some((w, h, &self.scratch, layered.bob_offset(speaking, t)))
    }
}

fn composite_overlay(dst: &mut [u8], dst_w: u32, dst_h: u32, ov: &LoadedBitmap) {
    if ov.width == 0 || ov.height == 0 {
        return;
    }
    for y in 0..dst_h {
        let oy = (y * ov.height) / dst_h;
        for x in 0..dst_w {
            let ox = (x * ov.width) / dst_w;
            let oi = ((oy * ov.width + ox) * 4) as usize;
            let di = ((y * dst_w + x) * 4) as usize;
            let oa = f32::from(ov.rgba[oi + 3]) / 255.0;
            if oa <= 0.001 {
                continue;
            }
            for c in 0..3 {
                let d = f32::from(dst[di + c]);
                let o = f32::from(ov.rgba[oi + c]);
                dst[di + c] = (o * oa + d * (1.0 - oa)).round().clamp(0.0, 255.0) as u8;
            }
            dst[di + 3] = dst[di + 3].max(ov.rgba[oi + 3]);
        }
    }
}

/// Convenience helper for standalone `render()` without a persistent [`RigCache`].
#[must_use]
pub fn render_rig_once(
    rig: &AvatarRig,
    mood: CompanionMood,
    speaking: bool,
    t: f64,
) -> Option<(u32, u32, Vec<u8>, f32)> {
    let mut cache = RigCache::default();
    let (w, h, rgba, bob) = cache.render_rig(rig, mood, speaking, t)?;
    Some((w, h, rgba.to_vec(), bob))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
fn write_solid_png(path: &std::path::Path, w: u32, h: u32, color: [u8; 4]) {
    let mut img = image::RgbaImage::new(w, h);
    for p in img.pixels_mut() {
        *p = image::Rgba(color);
    }
    img.save(path).unwrap();
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::companion::{CompanionFrameSource, CompanionRenderState};
    use crate::FrameSource;
    use image::RgbaImage;
    use std::sync::{Arc, Mutex};

    fn center_pixel(f: &crate::Frame) -> [u8; 4] {
        let x = f.width / 2;
        let y = f.height / 2;
        let i = ((y * f.width + x) * 4) as usize;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
    }

    #[test]
    fn sprite_sheet_switches_frames_for_mood_blink_and_lip_sync() {
        let dir = tempfile::tempdir().unwrap();
        let sheet_path = dir.path().join("rig_sheet.png");
        let (cols, rows, cw, ch) = (4u32, 7u32, 16u32, 16u32);
        let mut sheet = RgbaImage::new(cols * cw, rows * ch);
        for r in 0..rows {
            for c in 0..cols {
                let px = [
                    (40 + c * 60).min(255) as u8,
                    (30 + r * 30).min(255) as u8,
                    if c == 1 { 230 } else { 40 },
                    255,
                ];
                for y in 0..ch {
                    for x in 0..cw {
                        sheet.put_pixel(c * cw + x, r * ch + y, image::Rgba(px));
                    }
                }
            }
        }
        sheet.save(&sheet_path).unwrap();

        let shared = Arc::new(Mutex::new(CompanionRenderState {
            avatar_rig: Some(AvatarRig::SpriteSheet(SpriteSheetRig {
                path: sheet_path.display().to_string(),
                cols,
                rows,
                blink_interval: 4.0,
                talk_fps: 8.0,
                head_bob: 0.0,
                ..Default::default()
            })),
            ..Default::default()
        }));
        let mut src = CompanionFrameSource::new(Arc::clone(&shared));

        // Idle Neutral (col 0, row 0).
        let idle = src.frame(1.0).unwrap();
        let c_idle = center_pixel(&idle);
        // Blink Neutral (col 1, row 0 has high blue=230).
        let blink = src.frame(3.92).unwrap();
        let c_blink = center_pixel(&blink);
        assert_ne!(c_idle, c_blink);
        assert!(c_blink[2] > c_idle[2] + 80);

        // Mood switch to Happy (row 1).
        shared.lock().unwrap().mood = CompanionMood::Happy;
        let happy = src.frame(1.05).unwrap();
        let c_happy = center_pixel(&happy);
        assert_ne!(c_idle, c_happy);

        // Speaking lip-sync (col 2 then col 3).
        shared.lock().unwrap().speaking = true;
        let talk_a = src.frame(0.0).unwrap();
        let talk_b = src.frame(0.125).unwrap();
        assert_ne!(center_pixel(&talk_a), center_pixel(&talk_b));
    }

    #[test]
    fn layered_rig_composites_eyes_and_mouth_layers() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base.png");
        let eyes_open = dir.path().join("eyes_open.png");
        let eyes_closed = dir.path().join("eyes_closed.png");
        let mouth_closed = dir.path().join("mouth_closed.png");
        let mouth_open = dir.path().join("mouth_open.png");

        write_solid_png(&base, 32, 32, [100, 100, 100, 255]);
        write_solid_png(&eyes_open, 32, 32, [20, 220, 40, 255]);
        write_solid_png(&eyes_closed, 32, 32, [220, 30, 30, 255]);
        write_solid_png(&mouth_closed, 32, 32, [0, 0, 0, 0]);
        write_solid_png(&mouth_open, 32, 32, [250, 240, 30, 255]);

        let shared = Arc::new(Mutex::new(CompanionRenderState {
            avatar_rig: Some(AvatarRig::Layered(LayeredRig {
                base_path: base.display().to_string(),
                eyes_open_path: eyes_open.display().to_string(),
                eyes_closed_path: eyes_closed.display().to_string(),
                mouth_closed_path: mouth_closed.display().to_string(),
                mouth_open_path: mouth_open.display().to_string(),
                blink_interval: 4.0,
                talk_fps: 8.0,
                head_bob: 0.0,
            })),
            ..Default::default()
        }));
        let mut src = CompanionFrameSource::new(Arc::clone(&shared));

        let open_eyes = src.frame(1.0).unwrap();
        let blink_eyes = src.frame(3.92).unwrap();
        assert_ne!(center_pixel(&open_eyes), center_pixel(&blink_eyes));
        assert!(center_pixel(&open_eyes)[1] > center_pixel(&blink_eyes)[1]);
        assert!(center_pixel(&blink_eyes)[0] > center_pixel(&open_eyes)[0]);

        shared.lock().unwrap().speaking = true;
        let speaking_open = src.frame(0.0).unwrap();
        let speaking_closed = src.frame(0.13).unwrap();
        assert_ne!(center_pixel(&speaking_open), center_pixel(&speaking_closed));
    }

    /// The same local file spelled the way a network share or device path is spelled: `//` and
    /// the absolute path on Linux and macOS (which open it as the local file), and
    /// `\\?\GLOBALROOT\??\` and the drive path on Windows (which does too).
    fn share_spelling(file: &std::path::Path) -> String {
        let abs = std::path::absolute(file).unwrap().display().to_string();
        if abs.starts_with('/') {
            format!("/{abs}")
        } else {
            format!("\\\\?\\GLOBALROOT\\??\\{abs}")
        }
    }

    #[test]
    fn an_avatar_or_rig_picture_named_as_a_share_is_never_opened() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("avatar.png");
        write_solid_png(&png, 32, 32, [250, 20, 200, 255]);
        let share = share_spelling(&png);
        assert!(!crate::local_path::is_local(&share), "{share}");

        let frame_with = |avatar_path: String| {
            let shared = Arc::new(Mutex::new(CompanionRenderState {
                avatar_path,
                ..Default::default()
            }));
            CompanionFrameSource::new(shared).frame(1.0).unwrap()
        };
        let none = frame_with(String::new());
        let local = frame_with(png.display().to_string());
        assert_ne!(
            none.rgba, local.rgba,
            "the avatar is drawn from a local path"
        );
        let refused = frame_with(share.clone());
        assert_eq!(none.rgba, refused.rgba, "{share} was opened");

        let mut cache = RigCache::default();
        assert!(cache.load_bitmap(&png.display().to_string()).is_some());
        assert!(cache.load_bitmap(&share).is_none(), "{share} was opened");
        assert!(crate::local_path::open_image("\\\\203.0.113.9\\x\\a.png")
            .unwrap_err()
            .contains("a network share, not a file on this computer"));
    }
}
