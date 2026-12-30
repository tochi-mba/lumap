//! Multi-camera scan capture & persistence (`SecondView` and `AudienceView`).
//!
//! One projector Gray-code sequence feeds every participating camera simultaneously: Main keeps
//! its normal `<projector>/` scan directory untouched while each auxiliary view writes into
//! `<projector>/views/<camera_id>/` (`scan.toml`, `white.png`, `black.png`, `cam2proj.png`).

use super::data::ScanInfo;
use lumap_core::project::{CameraRole, CameraSlot};
use lumap_sources::Frame;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode, PatternFrame};
use lumap_vision::Gray;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Decoded correspondence & stats for one auxiliary (`SecondView` / `AudienceView`) camera.
#[derive(Debug, Clone)]
pub struct AuxScanView {
    /// Camera slot identifier (`"side"`, `"sofa"`, ...).
    pub camera_id: String,
    /// Display name of the camera.
    pub camera_name: String,
    /// Configured role (`SecondView` or `AudienceView`).
    pub role: CameraRole,
    /// Camera pixel -> projector pixel correspondence.
    pub corr: Correspondence,
    /// Projector pixel -> camera pixel map.
    pub map: ProjectorMap,
    /// White-lit room view from this camera.
    pub white: Gray,
    /// Dark room view from this camera.
    pub black: Gray,
    /// Decoded scan quality metadata (`stats.camera` records this camera's device name).
    pub stats: ScanInfo,
    /// Measured lag from black -> white brightness transition, in milliseconds.
    pub lag_ms: u64,
}

/// Every extra camera's view of one projector, by camera slot.
pub type AuxViews = HashMap<String, AuxScanView>;

/// Estimates per-camera step lag in milliseconds from a timeline of `(elapsed_ms, mean_luma)`
/// samples where the projector transitions from black (`black_ms`) to full white; 200 ms when
/// the timeline never shows the white arrive (see [`lag_from`]).
#[must_use]
pub fn measure_lag_ms(samples: &[(u64, f64)], black_ms: u64) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    lag_from(samples, black_ms).unwrap_or(200)
}

/// How long after the projector turned white (at `black_ms` on the timeline) a camera first
/// showed it 12 levels brighter than it showed the black, or `None` while it has not.
#[must_use]
pub fn lag_from(samples: &[(u64, f64)], black_ms: u64) -> Option<u64> {
    let first = samples.first()?;
    let baseline = samples
        .iter()
        .find(|(t, _)| *t <= black_ms)
        .map_or(first.1, |(_, l)| *l);
    let threshold = baseline + LAG_STEP;
    samples
        .iter()
        .find(|(t, luma)| *t > black_ms && *luma >= threshold)
        .map(|(t, _)| t.saturating_sub(black_ms))
}

/// How much brighter (in levels of mean brightness) a camera's picture must turn for the white
/// to count as arrived.
const LAG_STEP: f64 = 12.0;

/// The least share of an extra camera's pixels a decode must read for its view to be kept: a
/// camera that does not see a projector adds nothing to its scan.
const AUX_MIN_VALID: f64 = 0.02;

struct AuxDecoder {
    slot: CameraSlot,
    dec: Decoder,
    dims: (u32, u32),
    lag_ms: u64,
    /// The photos of white and black, kept for a scan that turns careful after them.
    white: Option<Gray>,
    black: Option<Gray>,
    white_noise: Option<Gray>,
    black_noise: Option<Gray>,
}

/// Coordinates one Gray-code pattern sequence across Main plus `SecondView` and `AudienceView`
/// cameras, pacing waits by the slowest active camera and filtering fine patterns below a
/// camera's resolvable stripe width (`min_stripe_width`).
pub struct MultiCamCapture {
    code: GrayCode,
    careful: bool,
    min_stripe_widths: HashMap<String, u32>,
    decoders: Vec<AuxDecoder>,
}

impl MultiCamCapture {
    /// Creates a synchronised capture session over `code` for every auxiliary view `slot`.
    #[must_use]
    pub fn new(code: GrayCode, slots: &[(CameraSlot, u64)]) -> Self {
        let decoders = slots
            .iter()
            .map(|(slot, lag_ms)| AuxDecoder {
                slot: slot.clone(),
                dec: Decoder::new(&code, 1, 1),
                dims: (1, 1),
                lag_ms: *lag_ms,
                white: None,
                black: None,
                white_noise: None,
                black_noise: None,
            })
            .collect();
        Self {
            code,
            careful: false,
            min_stripe_widths: HashMap::new(),
            decoders,
        }
    }

    /// Decodes with the careful thresholds (a careful scan, asked for or for a bright room).
    #[must_use]
    pub fn carefully(mut self, careful: bool) -> Self {
        self.careful = careful;
        self
    }

    /// The scan turned careful after its white and black (`Care::Auto` in a bright room): the
    /// stripes from here on follow `code`, and every camera keeps the white and black it took.
    pub fn recode(&mut self, code: GrayCode, careful: bool) {
        self.careful = careful;
        for d in &mut self.decoders {
            d.dec = Decoder::new(&code, d.dims.0, d.dims.1);
            if let Some(w) = &d.white {
                match &d.white_noise {
                    Some(n) => d.dec.add_with_noise(0, w, n),
                    None => d.dec.add(0, w),
                }
            }
            if let Some(b) = &d.black {
                match &d.black_noise {
                    Some(n) => d.dec.add_with_noise(1, b, n),
                    None => d.dec.add(1, b),
                }
            }
        }
        self.code = code;
    }

    /// Whether the cameras are decoded carefully.
    #[must_use]
    pub fn is_careful(&self) -> bool {
        self.careful
    }

    /// The patterns the cameras photograph.
    #[must_use]
    pub fn code(&self) -> &GrayCode {
        &self.code
    }

    /// Records `camera_id`'s measured lag.
    pub fn set_lag(&mut self, camera_id: &str, lag_ms: u64) {
        if let Some(d) = self.decoders.iter_mut().find(|d| d.slot.id == camera_id) {
            d.lag_ms = lag_ms;
        }
    }

    /// Leaves `camera_id` out: it stopped, froze or fell behind, and the scan goes on without it.
    pub fn drop_camera(&mut self, camera_id: &str) {
        self.decoders.retain(|d| d.slot.id != camera_id);
    }

    /// The cameras still taking part.
    #[must_use]
    pub fn cameras(&self) -> Vec<&str> {
        self.decoders.iter().map(|d| d.slot.id.as_str()).collect()
    }

    /// Sets the minimum resolvable stripe width (in projector pixels) for `camera_id`.
    pub fn set_min_stripe_width(&mut self, camera_id: &str, width_px: u32) {
        self.min_stripe_widths
            .insert(camera_id.to_string(), width_px.max(1));
    }

    /// Maximum lag across all participating cameras, used to pace pattern settle intervals.
    #[must_use]
    pub fn pacing_delay(&self, main_lag: Duration) -> Duration {
        let aux_max = self
            .decoders
            .iter()
            .map(|d| Duration::from_millis(d.lag_ms))
            .max()
            .unwrap_or(Duration::ZERO);
        main_lag.max(aux_max)
    }

    /// Records pattern index `pattern_idx` for a given `camera_id`, respecting resolution size
    /// updates and omitting patterns finer than `min_stripe_width` if configured.
    pub fn add_frame(&mut self, camera_id: &str, pattern_idx: usize, gray: &Gray) {
        self.add_frame_with_noise(camera_id, pattern_idx, gray, None);
    }

    /// Same as [`Self::add_frame`], additionally forwarding a per-pixel noise map to the
    /// decoder when available.
    pub fn add_frame_with_noise(
        &mut self,
        camera_id: &str,
        pattern_idx: usize,
        gray: &Gray,
        noise: Option<&Gray>,
    ) {
        let min_w = self.min_stripe_widths.get(camera_id).copied().unwrap_or(1);
        if let Some(PatternFrame::Bit { bit, .. }) = self.code.frames().get(pattern_idx) {
            let width = 1u32.checked_shl(*bit).unwrap_or(u32::MAX);
            if width < min_w {
                return;
            }
        }
        let kind = self.code.frames().get(pattern_idx).copied();
        if let Some(entry) = self.decoders.iter_mut().find(|d| d.slot.id == camera_id) {
            if entry.dims != (gray.width, gray.height) {
                entry.dec = Decoder::new(&self.code, gray.width, gray.height);
                entry.dims = (gray.width, gray.height);
            }
            match kind {
                Some(PatternFrame::White) => {
                    entry.white = Some(gray.clone());
                    entry.white_noise = noise.cloned();
                }
                Some(PatternFrame::Black) => {
                    entry.black = Some(gray.clone());
                    entry.black_noise = noise.cloned();
                }
                _ => {}
            }
            if let Some(n) = noise {
                entry.dec.add_with_noise(pattern_idx, gray, n);
            } else {
                entry.dec.add(pattern_idx, gray);
            }
        }
    }

    /// Decodes every auxiliary view into [`AuxScanView`] entries ready to save under `<projector>/views/`.
    #[must_use]
    pub fn finish(self) -> HashMap<String, AuxScanView> {
        let settings = if self.careful {
            lumap_vision::careful::settings()
        } else {
            DecodeSettings::default()
        };
        let mut out = HashMap::new();
        for entry in self.decoders {
            let scan = entry.dec.finish(&settings);
            if scan.stats.valid_fraction < AUX_MIN_VALID {
                log::info!(
                    target: "lumap::scan",
                    "{}: read too little of this projector to keep ({:.1} %)",
                    entry.slot.name,
                    scan.stats.valid_fraction * 100.0
                );
                continue;
            }
            let mut corr = scan.correspondence;
            corr.median_filter();
            let map = corr.invert();
            let dev = entry.slot.kind.device_name().to_string();
            let info = ScanInfo {
                camera: dev.clone(),
                projector_size: (corr.proj_w, corr.proj_h),
                camera_size: (corr.cam_w, corr.cam_h),
                valid_fraction: scan.stats.valid_fraction,
                coverage: map.coverage(),
                mean_contrast: scan.stats.mean_contrast,
                taken: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs()),
                troubles: Vec::new(),
                careful: self.careful,
                merged: false,
                // As its pictures were set upright from the first one (`extra_cams`), whatever
                // the show has done with it since.
                view: entry.slot.view,
                raw_size: None,
                closeups: Vec::new(),
                lens: lumap_vision::lens::fit_from_scan_with_photo(&corr, Some(&scan.white))
                    .filter(|f| !f.lens.is_identity())
                    .map(super::data::LensInfo::from),
                gains: scan.exposure.gains,
                metric_depth: None,
                // An extra camera's view keeps no guard spots: the wall camera's do the check.
                guards: Vec::new(),
                response: None,
                steady: None,
                proven: None,
            };
            out.insert(
                entry.slot.id.clone(),
                AuxScanView {
                    camera_id: entry.slot.id,
                    camera_name: entry.slot.name,
                    role: entry.slot.role,
                    corr,
                    map,
                    white: scan.white,
                    black: scan.black,
                    stats: info,
                    lag_ms: entry.lag_ms,
                },
            );
        }
        out
    }
}

/// Converts a camera [`Frame`] into a grayscale buffer.
#[must_use]
pub fn frame_to_gray(frame: &Frame) -> Gray {
    let mut data = Vec::with_capacity(frame.rgba.len() / 4);
    for px in frame.rgba.chunks_exact(4) {
        let l = (u16::from(px[0]) * 54 + u16::from(px[1]) * 183 + u16::from(px[2]) * 19) >> 8;
        data.push(l as u8);
    }
    Gray {
        width: frame.width,
        height: frame.height,
        data,
    }
}

/// Persists auxiliary camera views under `<projector_folder>/views/<camera_id>/`, leaving Main's
/// root files unchanged.
pub fn save_aux_views<S: std::hash::BuildHasher>(
    projector_folder: &Path,
    views: &HashMap<String, AuxScanView, S>,
) -> Result<(), String> {
    for (id, view) in views {
        let dir = projector_folder.join("views").join(id);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        save_gray_file(&dir.join("white.png"), &view.white)?;
        save_gray_file(&dir.join("black.png"), &view.black)?;
        let raw = view.corr.to_rgba16();
        let img: image::ImageBuffer<image::Rgba<u16>, Vec<u16>> =
            image::ImageBuffer::from_raw(view.corr.cam_w, view.corr.cam_h, raw)
                .ok_or("aux scan map has wrong size")?;
        img.save(dir.join("cam2proj.png"))
            .map_err(|e| e.to_string())?;
        let meta = StoredAuxMeta {
            camera_name: view.camera_name.clone(),
            role: view.role,
            lag_ms: view.lag_ms,
            stats: view.stats.clone(),
        };
        std::fs::write(
            dir.join("scan.toml"),
            toml::to_string(&meta).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Loads saved auxiliary camera views from `<projector_folder>/views/*/`.
#[must_use]
pub fn load_aux_views(projector_folder: &Path) -> HashMap<String, AuxScanView> {
    let mut out = HashMap::new();
    let root = projector_folder.join("views");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(camera_id) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        let Ok(raw_toml) = std::fs::read_to_string(dir.join("scan.toml")) else {
            continue;
        };
        let Ok(meta) = toml::from_str::<StoredAuxMeta>(&raw_toml) else {
            continue;
        };
        let Ok(map_img) =
            image::open(dir.join("cam2proj.png")).map(image::DynamicImage::into_rgba16)
        else {
            continue;
        };
        let Ok((pw, ph)) = super::store::sane_projector(meta.stats.projector_size) else {
            log::warn!("{camera_id}'s view of a scan is left out: its projector size is wrong");
            continue;
        };
        let Some(corr) = Correspondence::from_rgba16(
            map_img.width(),
            map_img.height(),
            pw,
            ph,
            map_img.as_raw(),
        ) else {
            continue;
        };
        let Ok(white_luma) =
            image::open(dir.join("white.png")).map(image::DynamicImage::into_luma8)
        else {
            continue;
        };
        let Ok(black_luma) =
            image::open(dir.join("black.png")).map(image::DynamicImage::into_luma8)
        else {
            continue;
        };
        let size = (corr.cam_w, corr.cam_h);
        let sized = super::store::same_size("white.png", white_luma.dimensions(), size)
            .and_then(|()| super::store::same_size("black.png", black_luma.dimensions(), size));
        if let Err(e) = sized {
            log::warn!("{camera_id}'s view of a scan is left out: {e}");
            continue;
        }
        let map = corr.invert();
        out.insert(
            camera_id.clone(),
            AuxScanView {
                camera_id,
                camera_name: meta.camera_name,
                role: meta.role,
                corr,
                map,
                white: Gray {
                    width: white_luma.width(),
                    height: white_luma.height(),
                    data: white_luma.into_raw(),
                },
                black: Gray {
                    width: black_luma.width(),
                    height: black_luma.height(),
                    data: black_luma.into_raw(),
                },
                stats: meta.stats,
                lag_ms: meta.lag_ms,
            },
        );
    }
    out
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredAuxMeta {
    camera_name: String,
    role: CameraRole,
    lag_ms: u64,
    stats: ScanInfo,
}

fn save_gray_file(path: &Path, g: &Gray) -> Result<(), String> {
    let img: image::ImageBuffer<image::Luma<u8>, Vec<u8>> =
        image::ImageBuffer::from_raw(g.width, g.height, g.data.clone())
            .ok_or("aux gray image size mismatch")?;
    img.save(path).map_err(|e| e.to_string())
}

/// Merges `scan` (Main view) together with every secondary view in `scan.views` into
/// projector space so blind spots, glare recovery, and surface focus take all cameras into account.
#[must_use]
pub fn merge_views(scan: &super::ScanData) -> Option<lumap_vision::merge::MergedProjectorMap> {
    let mut views = vec![lumap_vision::merge::CameraViewInput {
        camera_id: "main",
        corr: &scan.corr,
        white: &scan.white,
        black: &scan.black,
        unread: None,
    }];
    let mut aux: Vec<(&String, &AuxScanView)> = scan.views.iter().collect();
    aux.sort_by(|a, b| a.0.cmp(b.0));
    for (id, v) in aux {
        views.push(lumap_vision::merge::CameraViewInput {
            camera_id: id.as_str(),
            corr: &v.corr,
            white: &v.white,
            black: &v.black,
            unread: None,
        });
    }
    Some(lumap_vision::merge::merge_projector_views(&views))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::scan::ScanData;
    use lumap_core::geom::Vec2;
    use lumap_core::project::CameraKind;
    use lumap_vision::lens::{fit_from_scan, LensDistortion, LensSource};

    fn fake_camera_from_patterns(
        code: &GrayCode,
        cw: u32,
        ch: u32,
        x_offset: u32,
        y_offset: u32,
    ) -> Vec<Gray> {
        let (pw, ph) = code.size();
        code.frames()
            .iter()
            .map(|p| {
                let pf = code.render(p);
                Gray::from_fn(cw, ch, |cx, cy| {
                    let px = (cx + x_offset).min(pw - 1);
                    let py = (cy + y_offset).min(ph - 1);
                    pf.get(px, py)
                })
            })
            .collect()
    }

    fn side_slot() -> CameraSlot {
        CameraSlot {
            id: "side".into(),
            name: "Side View".into(),
            kind: CameraKind::Device {
                device: "Side Cam".into(),
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        }
    }

    /// A side camera whose lens bends by k1 = 0.03 sees a flat wall with a big dark board on it.
    /// The projector lights only a small square in the middle of the picture, where that bend
    /// moves nothing by half a pixel: the stripes alone cannot tell of it, the board's edges can.
    #[test]
    fn an_extra_cameras_lens_is_found_from_the_straight_edges_in_its_white_photo() {
        const BEND: f64 = 0.03;
        let (cw, ch) = (640, 360);
        let truth = LensDistortion {
            k1: BEND,
            ..LensDistortion::identity(cw, ch)
        };
        let code = GrayCode::new(128, 128);
        let slot = side_slot();
        let mut multi = MultiCamCapture::new(code.clone(), &[(slot.clone(), 0)]);
        for (i, pattern) in code.frames().iter().enumerate() {
            let shown = code.render(pattern);
            let photo = Gray::from_fn(cw, ch, |x, y| {
                let p = truth.undistort(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                let board = p.x > 60.0 && p.x < 580.0 && p.y > 40.0 && p.y < 320.0;
                let lit = (256.0..384.0).contains(&p.x)
                    && (116.0..244.0).contains(&p.y)
                    && shown.get((p.x - 256.0) as u32, (p.y - 116.0) as u32) > 0;
                if lit || !board {
                    200
                } else {
                    40
                }
            });
            multi.add_frame(&slot.id, i, &photo);
        }

        let views = multi.finish();
        let side = views.get("side").unwrap();
        let light_only = fit_from_scan(&side.corr).unwrap().lens.k1;
        let kept = side.stats.lens.unwrap();
        assert_eq!(kept.from, LensSource::Edges);
        assert!((kept.k1 - BEND).abs() <= 0.005, "{}", kept.k1);
        assert!(
            (kept.k1 - BEND).abs() < (light_only - BEND).abs(),
            "{} with the photo, {light_only} without",
            kept.k1
        );
    }

    #[test]
    fn two_camera_single_projection_decodes_saves_and_reloads_aux_views() {
        let code = GrayCode::new(16, 16);
        let main_frames = fake_camera_from_patterns(&code, 16, 16, 0, 0);
        let aux_frames = fake_camera_from_patterns(&code, 16, 16, 1, 0);

        let slot = side_slot();
        let lag = measure_lag_ms(&[(0, 20.0), (150, 22.0), (420, 210.0)], 150);
        assert_eq!(lag, 270);

        let mut main_dec = Decoder::new(&code, 16, 16);
        let mut multi = MultiCamCapture::new(code.clone(), &[(slot.clone(), lag)]);
        assert_eq!(
            multi.pacing_delay(Duration::from_millis(120)),
            Duration::from_millis(270)
        );

        for (i, (mf, af)) in main_frames.iter().zip(aux_frames.iter()).enumerate() {
            main_dec.add(i, mf);
            multi.add_frame(&slot.id, i, af);
        }

        let valid_count = |c: &Correspondence| {
            c.proj
                .iter()
                .filter(|p| p[0].is_finite() && p[1].is_finite())
                .count()
        };

        let main_scan = main_dec.finish(&DecodeSettings::default());
        assert!(valid_count(&main_scan.correspondence) > 100);

        let views = multi.finish();
        let aux = views.get("side").unwrap();
        assert_eq!(aux.role, CameraRole::SecondView);
        assert_eq!(aux.lag_ms, 270);
        let aux_valid = valid_count(&aux.corr);
        assert!(aux_valid > 100);

        let tmp = tempfile::tempdir().unwrap();
        let proj_dir = tmp.path().join("left");
        let mut main_data = ScanData::build(
            "left",
            proj_dir.clone(),
            "Main Cam",
            main_scan.correspondence,
            main_scan.white,
            main_scan.black,
            &lumap_vision::Rgba::new(16, 16),
            &main_scan.stats,
        );
        main_data.views = views;
        main_data.save(&lumap_vision::Rgba::new(16, 16)).unwrap();

        let reloaded = load_aux_views(&proj_dir);
        let reloaded_side = reloaded.get("side").unwrap();
        assert_eq!(reloaded_side.stats.camera, "Side Cam");
        assert_eq!(reloaded_side.lag_ms, 270);
        assert_eq!(valid_count(&reloaded_side.corr), aux_valid);
        assert!(
            proj_dir.join("scan.toml").is_file(),
            "Main folder stays intact"
        );
        assert!(proj_dir
            .join("views")
            .join("side")
            .join("scan.toml")
            .is_file());
    }
}
