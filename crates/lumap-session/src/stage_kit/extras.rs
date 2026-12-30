//! Optional privacy-gated room scan pictures exported with the Complete Game Kit:
//! `depth.png` (16-bit greyscale, white = nearest to camera / farthest out from the wall,
//! black = wall or unknown) and `room.jpg` (opt-in room photo, asked about every time).

use crate::scan::room3d::Room3d;
use crate::scan::ScanData;
use anyhow::Context;
use lumap_vision::Rgba;
use std::path::Path;

/// Filename of the optional 16-bit greyscale depth map inside a Complete Game Kit folder.
pub const DEPTH_FILE: &str = "depth.png";
/// Filename of the optional opt-in room photograph inside a Complete Game Kit folder.
pub const ROOM_PHOTO_FILE: &str = "room.jpg";
/// JPEG quality for `room.jpg`.
const ROOM_PHOTO_QUALITY: u8 = 88;

/// A 16-bit greyscale depth image ready to write as `depth.png`.
///
/// Values run from `0` (wall background or unknown) to `65535` (nearest to the camera / standing
/// farthest out from the wall).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepthPicture {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Row-major 16-bit greyscale samples.
    pub pixels: Vec<u16>,
}

/// Builds a [`DepthPicture`] from a scan's solved 3D room relief, or `None` when the scan has
/// no multi-view depth.
#[must_use]
pub fn depth_from_scan(scan: &ScanData) -> Option<DepthPicture> {
    let Room3d::Known(room) = scan.room3d_now() else {
        return None;
    };
    let relief = room.relief()?;
    let (w, h) = (room.cloud.width, room.cloud.height);
    if w == 0 || h == 0 || relief.len() != (w as usize).saturating_mul(h as usize) {
        return None;
    }
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for val in relief.iter().flatten().copied() {
        if val.is_finite() {
            lo = lo.min(val);
            hi = hi.max(val);
        }
    }
    if !lo.is_finite() || !hi.is_finite() || hi - lo <= 1e-6 {
        return None;
    }
    let span = hi - lo;
    let pixels: Vec<u16> = relief
        .into_iter()
        .map(|opt| match opt {
            Some(v) if v.is_finite() => {
                (((v - lo) / span).clamp(0.0, 1.0) * 65_535.0).round() as u16
            }
            _ => 0,
        })
        .collect();
    Some(DepthPicture {
        width: w,
        height: h,
        pixels,
    })
}

/// Writes `depth` as a 16-bit greyscale PNG at `path`.
pub fn write_depth_png(depth: &DepthPicture, path: &Path) -> anyhow::Result<()> {
    let img: image::ImageBuffer<image::Luma<u16>, Vec<u16>> =
        image::ImageBuffer::from_raw(depth.width, depth.height, depth.pixels.clone())
            .context("building 16-bit depth.png image buffer")?;
    img.save(path)
        .with_context(|| format!("writing {}", path.display()))
}

/// Encodes `photo` as a JPEG at `path` (`RGB`, quality 88).
pub fn write_room_photo_jpg(photo: &Rgba, path: &Path) -> anyhow::Result<()> {
    if photo.width == 0 || photo.height == 0 {
        anyhow::bail!("room photo is empty");
    }
    let expected = (photo.width as usize)
        .saturating_mul(photo.height as usize)
        .saturating_mul(4);
    if photo.data.len() < expected {
        anyhow::bail!("room photo buffer is shorter than its dimensions");
    }
    let mut rgb = Vec::with_capacity(
        (photo.width as usize)
            .saturating_mul(photo.height as usize)
            .saturating_mul(3),
    );
    for px in photo.data[..expected].chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    let mut file =
        std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;
    let mut encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, ROOM_PHOTO_QUALITY);
    encoder
        .encode(
            &rgb,
            photo.width,
            photo.height,
            image::ExtendedColorType::Rgb8,
        )
        .with_context(|| format!("encoding {}", path.display()))
}

/// Short suffix describing which optional room scan pictures went into the exported kit.
#[must_use]
pub fn export_note(wrote_depth: bool, wrote_room_photo: bool) -> String {
    match (wrote_depth, wrote_room_photo) {
        (false, false) => String::new(),
        (true, false) => " with the depth picture".to_string(),
        (false, true) => " with the room's photo".to_string(),
        (true, true) => " with the depth picture and with the room's photo".to_string(),
    }
}

/// Extra README lines describing optional scan pictures actually written into the kit.
pub(super) fn readme_lines(wrote_depth: bool, wrote_room_photo: bool) -> String {
    let mut lines = Vec::new();
    if wrote_depth {
        lines.push(
            "- `depth.png`: 16-bit greyscale depth picture (white = nearest to camera / farthest \
             out from the wall, black = wall or unknown; size recorded as `depth_size` in \
             `stage.json`).",
        );
    }
    if wrote_room_photo {
        lines.push(
            "- `room.jpg`: opt-in camera photograph of the room. Anyone you share this kit with \
             can see it.",
        );
    }
    if lines.is_empty() {
        String::new()
    } else {
        format!("\n## Optional scan pictures\n\n{}\n", lines.join("\n"))
    }
}
