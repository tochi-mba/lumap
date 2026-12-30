//! A scan's direct light and its bounced-light glow, kept beside its other files so what the
//! projector reaches is decided by direct light after a reload too.
//!
//! The decoder (`lumap_vision::graycode`) measures, at every camera pixel, the light that came
//! straight from the projector (`direct`) and where light bounced off a bright wall switched
//! wide stripes (`glow`). `direct.png` and `glow.png` keep them as 8-bit grey pictures, exactly
//! as the decoder makes them. Both are optional: a scan saved without them decides "reached" by
//! brightness, as it always did. The bounced rest (`indirect`) is not kept: nothing reads it,
//! and it is the white-minus-black brightness less the direct light.
//!
//! How far off each reading may be (`lumap_vision::reading_error`) travels with them, kept as
//! `cam2proj-error.png` beside `cam2proj.png`: it is measured by the same decode, pixel for
//! pixel, and moves with the camera picture in the same ways. A scan saved without it takes
//! each reading's error from its band, as before.

use super::data::RELIEF_FAR;
use super::store::{load_gray, load_rgba, save_gray, save_rgba};
use super::ScanData;
use lumap_vision::correspondence::pixel_near;
use lumap_vision::reading_error::{self, ReadingError};
use lumap_vision::screen;
use lumap_vision::unreached::{self, UnreachedReport};
use lumap_vision::{Gray, Rgba};
use std::path::Path;

/// The direct light file, beside `sharp.png`.
pub const DIRECT_FILE: &str = "direct.png";
/// The glow file, beside `sharp.png`.
pub const GLOW_FILE: &str = "glow.png";
/// The error of every reading, beside `cam2proj.png`.
pub const ERROR_FILE: &str = "cam2proj-error.png";
/// Optional linear-light 16-bit RGB clean room photo, beside `camera.png`.
pub const CLEAN_FILE: &str = "clean.png";
/// Optional lossless 16-bit grayscale metric depth map in millimetres (`0` = no return).
pub const DEPTH_MM_FILE: &str = "depth_mm.png";

/// Optional metric depth metadata stored in `scan.toml`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MetricDepthInfo {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Sensor family that produced `depth_mm.png`.
    pub sensor: lumap_vision::depth_input::SensorKind,
    /// True when the depth grid is aligned to the RGB camera frame used by the scan.
    pub aligned_to_camera: bool,
}

/// Saves an optional lossless 16-bit grayscale `depth_mm.png`, removing any stale file when `None`.
pub(super) fn save_metric_depth(
    folder: &Path,
    depth: Option<&lumap_vision::metric_depth::MetricDepthMap>,
) -> Result<(), String> {
    let path = folder.join(DEPTH_MM_FILE);
    let Some(map) = depth.filter(|d| d.is_valid()) else {
        return remove(&path);
    };
    let buf: image::ImageBuffer<image::Luma<u16>, Vec<u16>> =
        image::ImageBuffer::from_raw(map.width, map.height, map.depth_mm.clone())
            .ok_or("depth map has the wrong size")?;
    buf.save(&path).map_err(|e| e.to_string())
}

/// Loads `depth_mm.png` when `info` is present and dimensions match; older scans return `None`.
pub(super) fn load_metric_depth(
    folder: &Path,
    info: Option<&MetricDepthInfo>,
) -> Option<lumap_vision::metric_depth::MetricDepthMap> {
    let meta = info?;
    let raw = image::open(folder.join(DEPTH_MM_FILE)).ok()?.into_luma16();
    if raw.width() != meta.width || raw.height() != meta.height {
        return None;
    }
    Some(lumap_vision::metric_depth::MetricDepthMap {
        width: raw.width(),
        height: raw.height(),
        depth_mm: raw.into_raw(),
        sensor: meta.sensor,
        aligned_to_camera: meta.aligned_to_camera,
    })
}

/// Linear-light 16-bit RGB clean photo accumulated from a scan's colour stripe pairs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CleanRgb16 {
    /// Image width in camera pixels.
    pub width: u32,
    /// Image height in camera pixels.
    pub height: u32,
    /// Row-major 16-bit RGB samples (`width * height * 3`).
    pub rgb16: Vec<u16>,
}

impl CleanRgb16 {
    /// Returns true when dimensions are non-zero and buffer length matches.
    #[must_use]
    pub fn is_known(&self) -> bool {
        let expected = (self.width as usize)
            .saturating_mul(self.height as usize)
            .saturating_mul(3);
        self.width > 0 && self.height > 0 && self.rgb16.len() == expected
    }
}

/// What the decoder measured of the projector's light at each camera pixel. Empty pictures
/// (`0 x 0`) for a scan made before they were kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanLight {
    /// The light straight from the projector, brightness levels (`graycode::Scan::direct`).
    pub direct: Gray,
    /// `255` where bounced light switched the sign of a wide stripe (`Scan::glow`).
    pub glow: Gray,
    /// How far off each reading may be, four bytes a camera pixel (`Scan::error`, see
    /// `lumap_vision::reading_error`); empty for a scan made before it was kept.
    pub error: Rgba,
    /// Optional 16-bit RGB linear-light clean room photo (`Scan::clean`); `None` on older scans.
    pub clean: Option<CleanRgb16>,
}

impl ScanLight {
    /// Whether the direct light is known.
    #[must_use]
    pub fn is_known(&self) -> bool {
        known(&self.direct)
    }

    /// The glow mask, when it was kept for a camera picture of `size`.
    #[must_use]
    pub fn glow_for(&self, size: (u32, u32)) -> Option<&Gray> {
        ((self.glow.width, self.glow.height) == size && known(&self.glow)).then_some(&self.glow)
    }

    /// The camera pixels inside `lit` the projector does not reach: by direct light when it is
    /// known, by brightness (`white - black`) otherwise.
    #[must_use]
    pub fn unreached(&self, white: &Gray, black: &Gray, lit: Option<[u32; 4]>) -> UnreachedReport {
        unreached::compute_with_direct(
            white,
            black,
            self.is_known().then_some(&self.direct),
            lit,
            unreached::DEFAULT_MIN_DIRECT,
        )
    }

    /// How far off camera pixel `i`'s reading in `corr` may be: from the kept errors, or from
    /// its band where they are not kept; `None` where there is no reading.
    #[must_use]
    pub fn error_at(
        &self,
        corr: &lumap_vision::correspondence::Correspondence,
        i: usize,
    ) -> Option<ReadingError> {
        reading_error::error_at(&self.error, corr, i)
    }

    /// True when this scan carries a saved error picture matching `size`.
    #[must_use]
    pub fn has_errors(&self, size: (u32, u32)) -> bool {
        self.error.width > 0
            && self.error.height > 0
            && (self.error.width, self.error.height) == size
    }

    /// Summary line for *Show where the scan is unsure*, or `None` without an error picture.
    #[must_use]
    pub fn unsure_summary(
        &self,
        corr: &lumap_vision::correspondence::Correspondence,
        white: &Gray,
        black: &Gray,
    ) -> Option<reading_error::UnsureSummary> {
        let glow = self.glow_for((corr.cam_w, corr.cam_h));
        reading_error::unsure_summary(&self.error, corr, white, black, glow)
    }

    /// Camera-sized hatched mask for unsure pixels, or `None` without an error picture.
    #[must_use]
    pub fn unsure_hatch(
        &self,
        corr: &lumap_vision::correspondence::Correspondence,
        white: &Gray,
        black: &Gray,
    ) -> Option<Gray> {
        let glow = self.glow_for((corr.cam_w, corr.cam_h));
        reading_error::unsure_hatch_mask(&self.error, corr, white, black, glow)
    }

    /// Plain-English reason and expert pixel error at camera pixel `(x, y)`, or `None` when the
    /// scan has no error picture or the reading looks solid.
    #[must_use]
    pub fn unsure_reason_at(
        &self,
        corr: &lumap_vision::correspondence::Correspondence,
        white: &Gray,
        black: &Gray,
        x: u32,
        y: u32,
    ) -> Option<(reading_error::UnsureWhy, String)> {
        if !self.has_errors((corr.cam_w, corr.cam_h)) || x >= corr.cam_w || y >= corr.cam_h {
            return None;
        }
        let i = (y * corr.cam_w + x) as usize;
        let err = ReadingError::decode([
            self.error.data[i * 4],
            self.error.data[i * 4 + 1],
            self.error.data[i * 4 + 2],
            self.error.data[i * 4 + 3],
        ])?;
        let glow = self
            .glow_for((corr.cam_w, corr.cam_h))
            .is_some_and(|g| g.get(x, y) > 0);
        let dark = white.width > x
            && white.height > y
            && black.width > x
            && black.height > y
            && white.get(x, y).saturating_sub(black.get(x, y)) < 16;
        let why = reading_error::unsure_reason(err, glow, dark)?;
        Some((why, reading_error::expert_error_words(err)))
    }

    /// These measurements with the error of every reading that differs between `before` and
    /// `after` forgotten: a reading a filter replaced or a close-up put in falls back to its band.
    #[must_use]
    pub fn forget_moved(&self, before: &[[f32; 2]], after: &[[f32; 2]]) -> Self {
        Self {
            error: reading_error::forget_moved(&self.error, before, after),
            ..self.clone()
        }
    }

    /// Writes the pictures into `folder`; a picture not known removes the file a scan saved
    /// there before, so it is never read against another scan's photos.
    pub(super) fn save(&self, folder: &Path) -> Result<(), String> {
        for (name, img) in [(DIRECT_FILE, &self.direct), (GLOW_FILE, &self.glow)] {
            let path = folder.join(name);
            if known(img) {
                save_gray(&path, img)?;
            } else {
                remove(&path)?;
            }
        }
        let path = folder.join(ERROR_FILE);
        if self.error.width > 0 && self.error.height > 0 {
            save_rgba(&path, &self.error)?;
        } else {
            remove(&path)?;
        }
        let clean_path = folder.join(CLEAN_FILE);
        if crate::settings::Settings::keep_scan_photos_now() {
            if let Some(clean) = self.clean.as_ref().filter(|c| c.is_known()) {
                save_rgb16(&clean_path, clean)?;
                return Ok(());
            }
        }
        remove(&clean_path)
    }

    /// Reads the pictures from `folder`, each only when it fits a camera picture of `size`:
    /// a missing or misfitting file reads as not known.
    pub(super) fn load(folder: &Path, size: (u32, u32)) -> Self {
        let read = |name: &str| {
            load_gray(&folder.join(name))
                .ok()
                .filter(|g| (g.width, g.height) == size)
                .unwrap_or_default()
        };
        let error = load_rgba(&folder.join(ERROR_FILE))
            .ok()
            .filter(|g| (g.width, g.height) == size)
            .unwrap_or_default();
        let clean = load_rgb16(&folder.join(CLEAN_FILE), size);
        Self {
            direct: read(DIRECT_FILE),
            glow: read(GLOW_FILE),
            error,
            clean,
        }
    }

    /// Both pictures moved to a camera picture of `new` size: new pixel `(x, y)` takes old
    /// pixel `src(x, y)` (an index into a picture of `old` size), `0` where it has none. A
    /// picture not kept at `old` size stays not known.
    pub(super) fn remap(
        &self,
        old: (u32, u32),
        new: (u32, u32),
        src: impl Fn(u32, u32) -> Option<usize>,
    ) -> Self {
        let one = |g: &Gray| {
            if (g.width, g.height) == old && known(g) {
                Gray::from_fn(new.0, new.1, |x, y| {
                    src(x, y).and_then(|j| g.data.get(j)).copied().unwrap_or(0)
                })
            } else {
                Gray::default()
            }
        };
        let error = if (self.error.width, self.error.height) == old && old.0 > 0 && old.1 > 0 {
            Rgba::from_fn(new.0, new.1, |x, y| {
                src(x, y)
                    .and_then(|j| self.error.data.get(j * 4..j * 4 + 4))
                    .map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
            })
        } else {
            Rgba::default()
        };
        let clean = self
            .clean
            .as_ref()
            .filter(|c| (c.width, c.height) == old && c.is_known())
            .map(|c| {
                let mut rgb16 = vec![0u16; (new.0 as usize) * (new.1 as usize) * 3];
                for y in 0..new.1 {
                    for x in 0..new.0 {
                        let dst = ((y * new.0 + x) as usize) * 3;
                        if let Some(j) = src(x, y) {
                            if let Some(px) = c.rgb16.get(j * 3..j * 3 + 3) {
                                rgb16[dst..dst + 3].copy_from_slice(px);
                            }
                        }
                    }
                }
                CleanRgb16 {
                    width: new.0,
                    height: new.1,
                    rgb16,
                }
            });
        Self {
            direct: one(&self.direct),
            glow: one(&self.glow),
            error,
            clean,
        }
    }
}

fn save_rgb16(path: &Path, img: &CleanRgb16) -> Result<(), String> {
    let buf: image::ImageBuffer<image::Rgb<u16>, Vec<u16>> =
        image::ImageBuffer::from_raw(img.width, img.height, img.rgb16.clone())
            .ok_or("clean photo has the wrong size")?;
    buf.save(path).map_err(|e| e.to_string())
}

fn load_rgb16(path: &Path, size: (u32, u32)) -> Option<CleanRgb16> {
    let raw = image::open(path).ok()?.into_rgb16();
    ((raw.width(), raw.height()) == size).then(|| CleanRgb16 {
        width: raw.width(),
        height: raw.height(),
        rgb16: raw.into_raw(),
    })
}

fn known(g: &Gray) -> bool {
    g.width > 0 && g.height > 0
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

impl ScanData {
    /// Projective depth relief `(k, error, misread)` at camera pixel `(x, y)` under [`Self::rule`].
    #[must_use]
    pub fn relief_at(&self, x: u32, y: u32) -> Option<lumap_vision::homography::ReadingRelief> {
        self.relief.as_ref()?.get(x, y)
    }

    /// Wall-flattened grayscale picture of every reading's relief (`0` where unread or misread).
    #[must_use]
    pub fn relief_picture(&self) -> Option<Gray> {
        self.relief
            .as_ref()
            .map(lumap_vision::lens::ReliefMap::picture)
    }

    /// How far what projector pixel `(x, y)` lands on stands off the wall's plane, in projector
    /// pixels, and whether that counts as off the wall. `None` where the camera did not see
    /// the pixel, or when the scan found no wall.
    pub fn off_wall(&self, x: u32, y: u32) -> Option<(f32, bool)> {
        let wall = self.wall.as_ref()?;
        let cam = self.map.get(x, y)?;
        let step = f64::from(wall.step.max(1));
        let (cx, cy) = ((cam.x / step) as usize, (cam.y / step) as usize);
        if cx >= wall.size.0 || cy >= wall.size.1 {
            return None;
        }
        let i = cy * wall.size.0 + cx;
        Some((wall.off[i]?, wall.cells[i] == screen::Cell::Off))
    }

    fn overlay_dims(&self, across: u32) -> (u32, u32, u32, u32) {
        let (pw, ph) = (self.map.proj_w.max(1), self.map.proj_h.max(1));
        let w = across.clamp(1, pw);
        let h = (u64::from(w) * u64::from(ph) / u64::from(pw)).max(1) as u32;
        (pw, ph, w, h)
    }

    /// What stands off the wall, as a white picture `across` pixels wide in the projector's
    /// shape: the further off, the more opaque. `None` when everything is on the wall, or the
    /// scan found none.
    pub fn relief(&self, across: u32) -> Option<Rgba> {
        self.wall.as_ref()?;
        let (pw, ph, width, height) = self.overlay_dims(across);
        // Something a twentieth of the projector's longer side off the wall is fully shaded.
        let far = pw.max(ph) as f32 * RELIEF_FAR;
        let (mut any, mut out) = (false, Rgba::new(width, height));
        for y in 0..height {
            for x in 0..width {
                let px = (u64::from(x) * u64::from(pw) / u64::from(width)) as u32;
                let py = (u64::from(y) * u64::from(ph) / u64::from(height)) as u32;
                if let Some((off, true)) = self.off_wall(px, py) {
                    let alpha = ((off / far).clamp(0.0, 1.0) * 200.0) as u8 + 55;
                    out.set(x, y, [255, 255, 255, alpha]);
                    any = true;
                }
            }
        }
        any.then_some(out)
    }

    /// Unreached shadows & occluder boundaries projected into projector coordinates as an RGBA
    /// overlay tinted with `tint` (`[r, g, b]`). Returns `None` when the scan has no unreached
    /// shadow map.
    pub fn unreached_heat(&self, across: u32, tint: [u8; 3]) -> Option<Rgba> {
        let (cw, ch) = (self.unreached.mask.width, self.unreached.mask.height);
        if cw == 0 || ch == 0 {
            return None;
        }
        let (pw, ph, width, height) = self.overlay_dims(across);
        let has_shadows = self.unreached.unreached_fraction > 0.0;
        let (mut out, mut any) = (Rgba::new(width, height), false);
        let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0u32, u32::MAX, 0u32);
        let px_at = |v: u32, p: u32, d: u32| (u64::from(v) * u64::from(p) / u64::from(d)) as u32;
        if has_shadows {
            for y in (0..height).step_by(2) {
                for x in (0..width).step_by(2) {
                    if self
                        .map
                        .get(px_at(x, pw, width), px_at(y, ph, height))
                        .is_some()
                    {
                        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                    }
                }
            }
        }
        let clip = |c: i64, limit: u32| c.clamp(0, i64::from(limit) - 1) as u32;
        for y in 0..height {
            for x in 0..width {
                let (px, py) = (px_at(x, pw, width), px_at(y, ph, height));
                let alpha = if let Some(cam) = self.map.get(px, py) {
                    let (cx, cy) = pixel_near(cam, cw, ch);
                    let (mut edge, mut mask) = (false, false);
                    for dy in -1..=1i64 {
                        for dx in -1..=1i64 {
                            let (sx, sy) =
                                (clip(i64::from(cx) + dx, cw), clip(i64::from(cy) + dy, ch));
                            edge |= self.unreached.occluder_edges.get(sx, sy) > 0;
                            mask |= self.unreached.mask.get(sx, sy) > 0;
                        }
                    }
                    if edge {
                        185
                    } else if mask {
                        105
                    } else {
                        0
                    }
                } else if has_shadows && (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                    72
                } else {
                    0
                };
                if alpha > 0 {
                    out.set(x, y, [tint[0], tint[1], tint[2], alpha]);
                    any = true;
                }
            }
        }
        any.then_some(out)
    }

    /// Keeps the decoder's direct light and glow, and decides again which camera pixels the
    /// projector reaches: a shadow that only glows with bounced light is not reached, dark wood
    /// the projector lights is.
    pub fn set_light(&mut self, light: ScanLight) {
        self.light = light;
        self.unreached = self.light.unreached(&self.white, &self.black, self.lit);
    }

    /// Attaches an optional metric 3D depth map, runs metric analysis, updates `scan.toml`
    /// metadata, and re-runs `find_room_edges` with the depth evidence fused in.
    pub fn set_metric_depth(&mut self, depth: Option<lumap_vision::metric_depth::MetricDepthMap>) {
        self.metric_analysis = depth.as_ref().and_then(lumap_vision::metric_depth::analyze);
        self.stats.metric_depth = depth.as_ref().map(|d| MetricDepthInfo {
            width: d.width,
            height: d.height,
            sensor: d.sensor,
            aligned_to_camera: d.aligned_to_camera,
        });
        self.metric_depth = depth;
        self.find_room_edges();
    }

    /// Builds a scan while weighing its wall fit by `light.error` (after forgetting any readings
    /// the median filter replaced against `decoded`).
    #[allow(clippy::too_many_arguments)]
    pub fn build_with_light(
        projector: &str,
        folder: std::path::PathBuf,
        camera: &str,
        mut corr: lumap_vision::correspondence::Correspondence,
        white: Gray,
        black: Gray,
        color: &Rgba,
        stats: &lumap_vision::graycode::ScanStats,
        light: &ScanLight,
        decoded: &[[f32; 2]],
    ) -> Self {
        corr.median_filter();
        let light = light.forget_moved(decoded, &corr.proj);
        let map = corr.invert();
        let cam_gray = (color.width > 0 && color.height > 0).then(|| Gray::from_rgba(color));
        let taken = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let lens = lumap_vision::lens::fit_from_scan_with_photo(&corr, cam_gray.as_ref())
            .filter(|fit| !fit.lens.is_identity() || fit.rule.is_some())
            .map(super::data::LensInfo::from);
        let info = super::ScanInfo {
            camera: camera.to_string(),
            projector_size: (corr.proj_w, corr.proj_h),
            camera_size: (corr.cam_w, corr.cam_h),
            valid_fraction: stats.valid_fraction,
            coverage: map.coverage(),
            mean_contrast: stats.mean_contrast,
            taken,
            raw_size: None,
            troubles: Vec::new(),
            careful: false,
            merged: false,
            view: lumap_sources::live_input::camera::view_of(camera),
            closeups: Vec::new(),
            lens,
            gains: Vec::new(),
            guards: super::guard_spots::choose(&corr, &white, &black),
            response: None,
            steady: None,
            proven: None,
            metric_depth: None,
        };
        let mut data = Self::derive(super::data::RawScan {
            projector,
            folder,
            corr,
            map,
            white,
            black,
            color,
            stats: info,
            error: Some(&light.error),
        });
        data.set_light(light);
        data
    }
}

pub(super) fn downscale_rgba(src: &Rgba, max_w: u32) -> Rgba {
    let sw = src.width.max(1);
    let sh = src.height.max(1);
    if sw <= max_w {
        return src.clone();
    }
    let dw = max_w.max(1);
    let dh = ((u64::from(dw) * u64::from(sh)) / u64::from(sw)).max(1) as u32;
    Rgba::from_fn(dw, dh, |x, y| {
        let sx = ((u64::from(x) * u64::from(sw)) / u64::from(dw)) as u32;
        let sy = ((u64::from(y) * u64::from(sh)) / u64::from(dh)) as u32;
        src.get(sx.min(sw - 1), sy.min(sh - 1))
    })
}

#[cfg(test)]
#[path = "light_tests.rs"]
mod tests;
