//! What a projector's scan knows, how it is kept on disk, and the store that loads scans in the
//! background when a show opens.
//!
//! On disk, beside the show, each projector gets a folder with `photo.png` (the projector's-eye
//! photo), `white.png` and `black.png` (the camera's view lit and dark), `cam2proj.png` (16-bit:
//! for each camera pixel, the projector pixel it sees) and `scan.toml` (sizes, camera, quality).
//! Plain files, so a scan can be inspected and copied with the show.

use lumap_core::camview::CameraView;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::graycode::ScanStats;
use lumap_vision::{features, find, photo, room_features, screen, snap, unreached, Gray, Rgba};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Everything one projector's scan gives.
#[derive(Debug)]
pub struct ScanData {
    /// The projector.
    pub projector: String,
    /// Folder the scan is kept in.
    pub folder: PathBuf,
    /// Camera pixel → projector pixel.
    pub corr: Correspondence,
    /// Projector pixel → camera pixel.
    pub map: ProjectorMap,
    /// The camera's view with this projector white.
    pub white: Gray,
    /// The camera's view with this projector black.
    pub black: Gray,
    /// What the projector "sees": the camera photo warped into its pixels.
    pub photo: Rgba,
    /// The room's edges in projector pixels (Trace the room, physics).
    pub edges: Gray,
    /// Surfaces worth mapping, best first.
    pub found: Vec<find::Suggestion>,
    /// For each found surface, how much more the projector's pixels stretch on it than on the
    /// main wall (see [`lumap_vision::square::stretch`]); over
    /// [`lumap_vision::square::SHALLOW`] it is too shallow to map. `None` where it could not
    /// be told.
    pub stretch: Vec<Option<f64>>,
    /// Real corners and edges to snap to.
    pub snap: snap::SnapIndex,
    /// The main flat wall, and how far everything else stands off it.
    pub wall: Option<screen::Wall>,
    /// Where the room steps back, in the camera's picture.
    pub steps: lumap_vision::depth::Steps,
    /// How good the scan is.
    pub stats: ScanInfo,
    /// How sharp the projector's picture is at each camera pixel (`sharp.png`, see
    /// [`lumap_vision::focus`]); empty for a scan made before it was kept.
    pub sharp: Rgba,
    /// The box the projector lights in the camera's picture (left, top, right, bottom, camera
    /// pixels), from the white and black photos; `None` when it lit nothing the camera saw.
    pub lit: Option<[u32; 4]>,
    /// Physical room features (ledges, lips, corners, clutter) extracted in projector space.
    pub features: Vec<room_features::RoomFeature>,
    /// Camera pixels inside the projector beam that received no light, plus occluding edges.
    pub unreached: unreached::UnreachedReport,
    /// Auxiliary (`SecondView` and `AudienceView`) decodes saved under `<projector>/views/`.
    pub views: HashMap<String, super::multicam::AuxScanView>,
    /// Lazily cached 48-cell room optics used by AI Companion safe-map and vision simulation.
    optics_cache: std::sync::OnceLock<Arc<lumap_vision::focus::RoomOptics>>,
}

/// How far off the wall, as a share of the projector's longer side, [`ScanData::relief`] shades
/// fully.
const RELIEF_FAR: f32 = 0.05;

/// The facts `scan.toml` keeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanInfo {
    /// Camera that took it.
    pub camera: String,
    /// Projector size scanned.
    pub projector_size: (u32, u32),
    /// Camera picture size.
    pub camera_size: (u32, u32),
    /// Share of camera pixels that decoded.
    pub valid_fraction: f64,
    /// Share of the projector's pixels the camera saw.
    pub coverage: f64,
    /// Average white-minus-black brightness the camera saw.
    pub mean_contrast: f64,
    /// When, in seconds since 1970.
    pub taken: u64,
    /// Areas of the camera's picture the scan could not read well, biggest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub troubles: Vec<Trouble>,
    /// Scanned carefully, for daylight (see `scan::session::careful`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub careful: bool,
    /// The careful scan was laid over the projector's earlier scan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merged: bool,
    /// How the camera's picture was set upright while it scanned: every camera pixel above is
    /// in that picture. A scan is only used while the camera is set upright the same way.
    #[serde(default, skip_serializing_if = "CameraView::is_plain")]
    pub view: CameraView,
    /// The places read again close up after the scan, and why (see `scan::closer`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closeups: Vec<CloseupNote>,
    /// Fitted radial lens distortion model (`k1`, `k2`, centre, scale) per camera scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<LensInfo>,
}

/// Fitted radial lens distortion model stored inside `scan.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LensInfo {
    /// Quadratic radial distortion coefficient.
    pub k1: f64,
    /// Quartic radial distortion coefficient.
    pub k2: f64,
    /// Optical center X in camera pixels.
    pub cx: f64,
    /// Optical center Y in camera pixels.
    pub cy: f64,
    /// Radius normalisation scale in camera pixels.
    pub scale: f64,
    /// RMS camera residual (px) before undistortion.
    pub rms_before: f64,
    /// RMS camera residual (px) after undistortion.
    pub rms_after: f64,
}

impl LensInfo {
    /// Converts into `lumap_vision::lens::LensDistortion`.
    #[must_use]
    pub const fn to_lens(self) -> lumap_vision::lens::LensDistortion {
        lumap_vision::lens::LensDistortion {
            k1: self.k1,
            k2: self.k2,
            cx: self.cx,
            cy: self.cy,
            scale: self.scale,
        }
    }
}

impl From<lumap_vision::lens::LensFit> for LensInfo {
    fn from(fit: lumap_vision::lens::LensFit) -> Self {
        Self {
            k1: fit.lens.k1,
            k2: fit.lens.k2,
            cx: fit.lens.cx,
            cy: fit.lens.cy,
            scale: fit.lens.scale,
            rms_before: fit.rms_before,
            rms_after: fit.rms_after,
        }
    }
}

/// One place of the picture read again close up, as `scan.toml` keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloseupNote {
    /// The box, projector pixels: left, top, width, height.
    pub area: [u32; 4],
    /// Why it was read again (`lumap_vision::doubt::Reason::code`), or `asked` for a
    /// close-up asked for by hand.
    pub reason: String,
    /// The surfaces whose outline runs through it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<String>,
    /// Bright stripes, of 255.
    pub level: u8,
    /// Dark stripes.
    pub low: u8,
    /// The level round the box.
    pub surround: u8,
    /// The finest stripe bit shown.
    pub finest: u32,
    /// Frames to a photo.
    pub frames: usize,
    /// The least difference between a stripe and its inverse read.
    pub min_diff: u8,
    /// Camera pixels the close-up read.
    pub read: usize,
    /// Readings finer than what the map had.
    pub improved: usize,
    /// Readings where the map had none.
    pub filled: usize,
    /// Readings that disagreed with the map round them, left out.
    pub flagged: usize,
    /// So many disagreed that nothing went in: the projector or the camera moved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moved: bool,
    /// When, in seconds since 1970.
    pub taken: u64,
}

/// An area the scan could not read well (see `lumap_vision::trouble`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trouble {
    /// `clipped` (the camera's picture is white there), `blurred` (fine stripes unread) or
    /// `washed` (the room's light swamps the projector's).
    pub kind: String,
    /// The area in camera pixels: left, top, width, height.
    pub area: [u32; 4],
    /// The share of it that is clipped, 0 to 1.
    pub clipped: f64,
    /// Finest stripe pairs unread there.
    pub unread: u32,
    /// What that means and what to do, in a sentence or two.
    pub text: String,
}

impl From<&lumap_vision::trouble::Trouble> for Trouble {
    fn from(t: &lumap_vision::trouble::Trouble) -> Self {
        Self {
            kind: match t.kind {
                lumap_vision::trouble::Kind::Clipped => "clipped",
                lumap_vision::trouble::Kind::Blurred => "blurred",
                lumap_vision::trouble::Kind::Washed => "washed",
            }
            .into(),
            area: t.area,
            clipped: t.clipped,
            unread: t.unread,
            text: t.say(),
        }
    }
}

pub(super) struct RawScan<'a> {
    pub(super) projector: &'a str,
    pub(super) folder: PathBuf,
    pub(super) corr: Correspondence,
    pub(super) map: ProjectorMap,
    pub(super) white: Gray,
    pub(super) black: Gray,
    pub(super) color: &'a Rgba,
    pub(super) stats: ScanInfo,
}

impl ScanData {
    /// Builds everything from a decoded scan and the camera's colour photo with the projector
    /// white. Heavy (seconds at 1080p): call it on a worker thread.
    pub fn build(
        projector: &str,
        folder: PathBuf,
        camera: &str,
        mut corr: Correspondence,
        white: Gray,
        black: Gray,
        color: &Rgba,
        stats: &ScanStats,
    ) -> Self {
        corr.median_filter();
        let map = corr.invert();
        let info = ScanInfo {
            camera: camera.to_string(),
            projector_size: (corr.proj_w, corr.proj_h),
            camera_size: (corr.cam_w, corr.cam_h),
            valid_fraction: stats.valid_fraction,
            coverage: map.coverage(),
            mean_contrast: stats.mean_contrast,
            taken: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            troubles: Vec::new(),
            careful: false,
            merged: false,
            view: lumap_sources::live_input::camera::view_of(camera),
            closeups: Vec::new(),
            lens: lumap_vision::lens::fit_from_scan(&corr)
                .filter(|fit| !fit.lens.is_identity())
                .map(LensInfo::from),
        };
        Self::derive(RawScan {
            projector,
            folder,
            corr,
            map,
            white,
            black,
            color,
            stats: info,
        })
    }

    fn derive(raw: RawScan<'_>) -> Self {
        let RawScan {
            projector,
            folder,
            corr,
            map,
            white,
            black,
            color,
            stats,
        } = raw;
        let photo = photo::projector_eye(&map, color);
        let grey = Gray::from_rgba(&photo);
        let edges = features::canny(&features::blur(&grey, 1.2), 25.0, 70.0);
        let found = find::find_surfaces(&photo, Some(&map.cam), &find::FindSettings::default());
        let snap = snap::SnapIndex::build(&photo);
        let wall = screen::wall(&corr);
        let steps = lumap_vision::depth::steps(&corr);
        let stretch = stretches(&map, &found, wall.as_ref(), &corr);
        let lit = lumap_vision::framing::check(&white, &black).bounds;
        let features = room_features::extract(&white, &black, &edges, &map);
        let unreached = unreached::compute(&white, &black, lit);
        Self {
            projector: projector.to_string(),
            folder,
            corr,
            map,
            white,
            black,
            photo,
            edges,
            found,
            stretch,
            snap,
            wall,
            steps,
            stats,
            sharp: Rgba::new(0, 0),
            lit,
            features,
            unreached,
            views: HashMap::new(),
            optics_cache: std::sync::OnceLock::new(),
        }
    }

    /// Cached 48-cell measured room optics for companion placement and vision simulation.
    #[must_use]
    pub fn room_optics(&self) -> Arc<lumap_vision::focus::RoomOptics> {
        Arc::clone(self.optics_cache.get_or_init(|| {
            Arc::new(lumap_vision::focus::room_optics(
                &self.sharp,
                &self.map,
                &self.white,
                &self.black,
                crate::editor::state::companion_view::OPTICS_CELLS,
            ))
        }))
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

    /// What stands off the wall, as a white picture `across` pixels wide in the projector's
    /// shape: the further off, the more opaque. `None` when everything is on the wall, or the
    /// scan found none.
    pub fn relief(&self, across: u32) -> Option<Rgba> {
        self.wall.as_ref()?;
        let (pw, ph) = (self.map.proj_w.max(1), self.map.proj_h.max(1));
        let width = across.clamp(1, pw);
        let height = (u64::from(width) * u64::from(ph) / u64::from(pw)).max(1) as u32;
        // Something a twentieth of the projector's longer side off the wall is fully shaded.
        let far = pw.max(ph) as f32 * RELIEF_FAR;
        let mut any = false;
        let mut out = Rgba::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let (px, py) = (
                    (u64::from(x) * u64::from(pw) / u64::from(width)) as u32,
                    (u64::from(y) * u64::from(ph) / u64::from(height)) as u32,
                );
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
        let (pw, ph) = (self.map.proj_w.max(1), self.map.proj_h.max(1));
        let width = across.clamp(1, pw);
        let height = (u64::from(width) * u64::from(ph) / u64::from(pw)).max(1) as u32;
        let has_shadows = self.unreached.unreached_fraction > 0.0;
        let mut out = Rgba::new(width, height);
        let mut any = false;
        let mut min_x = u32::MAX;
        let mut max_x = 0u32;
        let mut min_y = u32::MAX;
        let mut max_y = 0u32;
        if has_shadows {
            for y in (0..height).step_by(2) {
                for x in (0..width).step_by(2) {
                    let px = (u64::from(x) * u64::from(pw) / u64::from(width)) as u32;
                    let py = (u64::from(y) * u64::from(ph) / u64::from(height)) as u32;
                    if self.map.get(px, py).is_some() {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
        }
        for y in 0..height {
            for x in 0..width {
                let px = (u64::from(x) * u64::from(pw) / u64::from(width)) as u32;
                let py = (u64::from(y) * u64::from(ph) / u64::from(height)) as u32;
                let alpha = if let Some(cam) = self.map.get(px, py) {
                    let cx = (cam.x.round() as i64).clamp(0, i64::from(cw) - 1);
                    let cy = (cam.y.round() as i64).clamp(0, i64::from(ch) - 1);
                    let mut edge = false;
                    let mut mask = false;
                    for dy in -1..=1i64 {
                        for dx in -1..=1i64 {
                            let sx = (cx + dx).clamp(0, i64::from(cw) - 1) as u32;
                            let sy = (cy + dy).clamp(0, i64::from(ch) - 1) as u32;
                            if self.unreached.occluder_edges.get(sx, sy) > 0 {
                                edge = true;
                            } else if self.unreached.mask.get(sx, sy) > 0 {
                                mask = true;
                            }
                        }
                    }
                    if edge {
                        185
                    } else if mask {
                        105
                    } else {
                        0
                    }
                } else if has_shadows
                    && min_x < max_x
                    && min_y < max_y
                    && (min_x..=max_x).contains(&x)
                    && (min_y..=max_y).contains(&y)
                {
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

    /// Writes the scan's files into its folder.
    pub fn save(&self, color: &Rgba) -> Result<(), String> {
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        save_rgba(&self.folder.join("photo.png"), &self.photo)?;
        save_rgba(&self.folder.join("camera.png"), color)?;
        save_gray(&self.folder.join("white.png"), &self.white)?;
        save_gray(&self.folder.join("black.png"), &self.black)?;
        if self.sharp.width > 0 {
            save_rgba(&self.folder.join("sharp.png"), &self.sharp)?;
        }
        let (w, h) = (self.corr.cam_w, self.corr.cam_h);
        let data = self.corr.to_rgba16();
        let img: image::ImageBuffer<image::Rgba<u16>, Vec<u16>> =
            image::ImageBuffer::from_raw(w, h, data).ok_or("scan map has the wrong size")?;
        img.save(self.folder.join("cam2proj.png"))
            .map_err(|e| e.to_string())?;
        let text = toml::to_string(&self.stats).map_err(|e| e.to_string())?;
        std::fs::write(self.folder.join("scan.toml"), text).map_err(|e| e.to_string())?;
        if !self.views.is_empty() {
            super::multicam::save_aux_views(&self.folder, &self.views)?;
        }
        Ok(())
    }

    /// Reads a scan folder back. Heavy: call it on a worker thread.
    pub fn load(projector: &str, folder: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(folder.join("scan.toml")).map_err(|e| e.to_string())?;
        let stats: ScanInfo = toml::from_str(&text).map_err(|e| e.to_string())?;
        let raw = image::open(folder.join("cam2proj.png"))
            .map_err(|e| e.to_string())?
            .into_rgba16();
        let (pw, ph) = stats.projector_size;
        let corr = Correspondence::from_rgba16(raw.width(), raw.height(), pw, ph, raw.as_raw())
            .ok_or("the scan map does not match its sizes")?;
        let map = corr.invert();
        let white = load_gray(&folder.join("white.png"))?;
        let black = load_gray(&folder.join("black.png"))?;
        let color = load_rgba(&folder.join("camera.png"))?;
        let mut data = Self::derive(RawScan {
            projector,
            folder: folder.to_path_buf(),
            corr,
            map,
            white,
            black,
            color: &color,
            stats,
        });
        // Older scans have none: their surfaces' focus is not known.
        data.sharp = load_rgba(&folder.join("sharp.png"))
            .ok()
            .filter(|s| (s.width, s.height) == (data.corr.cam_w, data.corr.cam_h))
            .unwrap_or_else(|| Rgba::new(0, 0));
        data.views = super::multicam::load_aux_views(folder);
        Ok(data)
    }

    /// This scan with a close-up scan's readings put into its map, everything derived from the
    /// map made again, and its files saved. Returns it with how many readings went in. Heavy
    /// (seconds at 1080p).
    pub fn with_readings(
        &self,
        readings: &[lumap_vision::closeup::Reading],
    ) -> Result<(Self, usize), String> {
        let mut corr = self.corr.clone();
        let put = lumap_vision::closeup::merge(&mut corr, readings);
        let map = corr.invert();
        let color = load_rgba(&self.folder.join("camera.png"))?;
        let mut stats = self.stats.clone();
        stats.coverage = map.coverage();
        let mut data = Self::derive(RawScan {
            projector: &self.projector,
            folder: self.folder.clone(),
            corr,
            map,
            white: self.white.clone(),
            black: self.black.clone(),
            color: &color,
            stats,
        });
        data.sharp = self.sharp.clone();
        data.save(&color)?;
        Ok((data, put))
    }

    /// This scan with a close-up's readings merged into its map by the checked rules
    /// (`lumap_vision::closeup::merge_checked`), the sharpness it measured put in where it
    /// read, the note added to `scan.toml` (its counts filled in), everything derived from the
    /// map made again (gap filling included), and its files saved. Heavy (seconds at 1080p).
    pub fn with_closeup(
        &self,
        readings: &[lumap_vision::closeup::Reading],
        sharp: &[((u32, u32), [u8; 4])],
        mut note: CloseupNote,
    ) -> Result<(Self, CloseupNote), String> {
        let mut corr = self.corr.clone();
        let merged = lumap_vision::closeup::merge_checked(&mut corr, readings);
        note.read = readings.len();
        note.improved = merged.improved;
        note.filled = merged.filled;
        note.flagged = merged.flagged;
        note.moved = merged.moved;
        let color = load_rgba(&self.folder.join("camera.png"))?;
        let mut stats = self.stats.clone();
        stats.closeups.push(note.clone());
        let (corr, map) = if merged.merged() > 0 {
            let map = corr.invert();
            stats.coverage = map.coverage();
            (corr, map)
        } else {
            (self.corr.clone(), self.map.clone())
        };
        let mut data = Self::derive(RawScan {
            projector: &self.projector,
            folder: self.folder.clone(),
            corr,
            map,
            white: self.white.clone(),
            black: self.black.clone(),
            color: &color,
            stats,
        });
        data.sharp = self.sharp.clone();
        let (w, h) = (data.sharp.width, data.sharp.height);
        if !merged.moved && (w, h) == (data.corr.cam_w, data.corr.cam_h) {
            for ((x, y), px) in sharp {
                if *x < w && *y < h {
                    data.sharp.set(*x, *y, *px);
                }
            }
        }
        data.save(&color)?;
        Ok((data, note))
    }

    /// This scan moved with its camera: what the camera saw at `(x, y)` it now sees at
    /// `(x + dx, y + dy)` (rounded to whole pixels), so the map, the photos and everything
    /// derived from them are moved to match, and its files saved. Heavy (seconds at 1080p).
    pub fn shifted(&self, dx: f64, dy: f64) -> Result<Self, String> {
        let (sx, sy) = (dx.round() as i64, dy.round() as i64);
        let (w, h) = (self.corr.cam_w, self.corr.cam_h);
        let from = |x: u32, y: u32| {
            let (fx, fy) = (i64::from(x) - sx, i64::from(y) - sy);
            (fx >= 0 && fy >= 0 && fx < i64::from(w) && fy < i64::from(h))
                .then(|| fy as usize * w as usize + fx as usize)
        };
        let mut corr = self.corr.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y as usize * w as usize + x as usize;
                match from(x, y) {
                    Some(j) => {
                        corr.proj[i] = self.corr.proj[j];
                        corr.confidence[i] = self.corr.confidence[j];
                        corr.set_band(i, self.corr.band(j));
                    }
                    None => {
                        corr.proj[i] = [f32::NAN, f32::NAN];
                        corr.confidence[i] = 0;
                    }
                }
            }
        }
        let gray = |g: &Gray| {
            Gray::from_fn(g.width, g.height, |x, y| {
                from(x, y).map_or(0, |j| g.data.get(j).copied().unwrap_or(0))
            })
        };
        let old = load_rgba(&self.folder.join("camera.png"))?;
        let color = Rgba::from_fn(old.width, old.height, |x, y| match from(x, y) {
            Some(j) if old.width == w => {
                let k = j * 4;
                [
                    old.data[k],
                    old.data[k + 1],
                    old.data[k + 2],
                    old.data[k + 3],
                ]
            }
            _ => [0, 0, 0, 255],
        });
        let map = corr.invert();
        let mut stats = self.stats.clone();
        stats.coverage = map.coverage();
        let mut data = Self::derive(RawScan {
            projector: &self.projector,
            folder: self.folder.clone(),
            corr,
            map,
            white: gray(&self.white),
            black: gray(&self.black),
            color: &color,
            stats,
        });
        if self.sharp.width == w && self.sharp.height == h {
            data.sharp = Rgba::from_fn(w, h, |x, y| {
                from(x, y).map_or([lumap_vision::focus::UNKNOWN; 4], |j| {
                    let k = j * 4;
                    [
                        self.sharp.data[k],
                        self.sharp.data[k + 1],
                        self.sharp.data[k + 2],
                        self.sharp.data[k + 3],
                    ]
                })
            });
        }
        data.save(&color)?;
        Ok(data)
    }

    pub(super) fn load_or_blank_camera_rgba(&self, w: u32, h: u32) -> Rgba {
        load_rgba(&self.folder.join("camera.png"))
            .unwrap_or_else(|_| Rgba::from_fn(w, h, |_, _| [0, 0, 0, 255]))
    }

    pub(super) fn rederive_after_transform(
        raw: RawScan<'_>,
        sharp: Rgba,
        color: &Rgba,
    ) -> Result<Self, String> {
        let mut data = Self::derive(raw);
        data.sharp = sharp;
        if !data.folder.as_os_str().is_empty() && data.folder.exists() {
            data.save(color)?;
        }
        Ok(data)
    }

    /// The projector's-eye photo as a frame for textures.
    pub fn photo_frame(&self) -> lumap_sources::Frame {
        lumap_sources::Frame {
            width: self.photo.width,
            height: self.photo.height,
            rgba: self.photo.data.clone(),
        }
    }
}

/// Each found surface's stretch over the main wall's.
fn stretches(
    map: &ProjectorMap,
    found: &[find::Suggestion],
    wall: Option<&screen::Wall>,
    corr: &Correspondence,
) -> Vec<Option<f64>> {
    use lumap_vision::square;
    let middle =
        lumap_core::geom::Vec2::new(f64::from(corr.proj_w) / 2.0, f64::from(corr.proj_h) / 2.0);
    let Some(base) = wall.and_then(|w| square::stretch(&w.map, middle)) else {
        return vec![None; found.len()];
    };
    found
        .iter()
        .map(|s| {
            let (plane, _) = square::face(map, &s.points)?;
            let n = s.points.len().max(1) as f64;
            let centre = s
                .points
                .iter()
                .fold(lumap_core::geom::Vec2::default(), |a, p| a + *p)
                .scale(1.0 / n);
            square::stretch(&plane, centre).map(|v| ((v / base) * 100.0).round() / 100.0)
        })
        .collect()
}

fn save_rgba(path: &Path, img: &Rgba) -> Result<(), String> {
    let expected = (img.width as usize)
        .saturating_mul(img.height as usize)
        .saturating_mul(4);
    if img.data.len() != expected {
        return Err("image has the wrong size".to_string());
    }
    image::save_buffer(
        path,
        &img.data,
        img.width,
        img.height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}

fn save_gray(path: &Path, img: &Gray) -> Result<(), String> {
    let expected = (img.width as usize).saturating_mul(img.height as usize);
    if img.data.len() != expected {
        return Err("image has the wrong size".to_string());
    }
    image::save_buffer(
        path,
        &img.data,
        img.width,
        img.height,
        image::ExtendedColorType::L8,
    )
    .map_err(|e| e.to_string())
}

fn load_gray(path: &Path) -> Result<Gray, String> {
    let g = image::open(path).map_err(|e| e.to_string())?.into_luma8();
    Ok(Gray {
        width: g.width(),
        height: g.height(),
        data: g.into_raw(),
    })
}

fn load_rgba(path: &Path) -> Result<Rgba, String> {
    let g = image::open(path).map_err(|e| e.to_string())?.into_rgba8();
    Ok(Rgba {
        width: g.width(),
        height: g.height(),
        data: g.into_raw(),
    })
}

/// A scan being loaded or ready.
enum Slot {
    Loading(PathBuf),
    Ready(Arc<ScanData>),
    Failed(String),
    /// Taken with the camera set upright another way: kept on disk, not used, until the camera
    /// is turned back or the projector scanned again.
    Turned(PathBuf, CameraView),
}

/// Why a scan taken with the camera turned another way is not used.
pub const TURNED: &str = "The camera has been turned since this projector was scanned: scan again.";

/// The scans of a show's projectors, loaded in the background from their folders.
#[derive(Default)]
pub struct ScanStore {
    slots: HashMap<String, Slot>,
    inbox: Option<(
        Sender<(String, PathBuf, Result<ScanData, String>)>,
        Receiver<(String, PathBuf, Result<ScanData, String>)>,
    )>,
    /// How the show's camera is set upright now.
    view: CameraView,
}

impl ScanStore {
    /// Makes the store match the show: starts loading scans it names and has not got, and
    /// forgets scans of projectors that are gone or point elsewhere.
    pub fn sync(&mut self, project: &lumap_core::Project, base: &Path) {
        let view = project.camera.view;
        let expected_slots = project.outputs.iter().filter(|o| o.scan.is_some()).count();
        if self.view == view && expected_slots == 0 && self.slots.is_empty() {
            return;
        }
        let wanted: HashMap<String, PathBuf> = project
            .outputs
            .iter()
            .filter_map(|o| {
                o.scan
                    .as_deref()
                    .map(|s| (o.id.clone(), lumap_sources::resolve(s, base)))
            })
            .collect();
        self.view = view;
        self.slots.retain(|id, slot| match (wanted.get(id), slot) {
            (Some(path), Slot::Ready(d)) => &d.folder == path && d.stats.view == view,
            (Some(path), Slot::Turned(p, v)) => p == path && *v != view,
            (Some(path), Slot::Loading(p)) => p == path,
            (Some(_), Slot::Failed(_)) => true,
            (None, _) => false,
        });
        for (id, path) in wanted {
            if self.slots.contains_key(&id) {
                continue;
            }
            let (tx, _) = self.inbox.get_or_insert_with(channel);
            let tx = tx.clone();
            self.slots.insert(id.clone(), Slot::Loading(path.clone()));
            std::thread::spawn(move || {
                let result = ScanData::load(&id, &path);
                let _ = tx.send((id, path, result));
            });
        }
        self.receive();
    }

    /// Takes in scans that finished loading.
    pub fn receive(&mut self) {
        let Some((_, rx)) = &self.inbox else { return };
        while let Ok((id, path, result)) = rx.try_recv() {
            let current = matches!(self.slots.get(&id), Some(Slot::Loading(p)) if *p == path);
            if current {
                self.slots.insert(
                    id,
                    match result {
                        Ok(d) if d.stats.view != self.view => {
                            log::warn!("{}: {TURNED}", path.display());
                            Slot::Turned(path, d.stats.view)
                        }
                        Ok(d) => Slot::Ready(Arc::new(d)),
                        Err(e) => {
                            log::warn!("the scan in {} did not load: {e}", path.display());
                            Slot::Failed(e)
                        }
                    },
                );
            }
        }
    }

    /// Adopts a scan just taken.
    pub fn put(&mut self, data: ScanData) {
        self.slots
            .insert(data.projector.clone(), Slot::Ready(Arc::new(data)));
    }

    /// Shifts every ready scan by a camera move (see [`ScanData::shifted`]) on threads of
    /// their own; each is loading until it is done. Returns how many.
    pub fn shift_all(&mut self, dx: f64, dy: f64) -> usize {
        let ready: Vec<Arc<ScanData>> = self.ready();
        let (tx, _) = self.inbox.get_or_insert_with(channel);
        for scan in &ready {
            let tx = tx.clone();
            let scan = Arc::clone(scan);
            self.slots
                .insert(scan.projector.clone(), Slot::Loading(scan.folder.clone()));
            std::thread::spawn(move || {
                let result = scan.shifted(dx, dy);
                let _ = tx.send((scan.projector.clone(), scan.folder.clone(), result));
            });
        }
        ready.len()
    }

    /// Reorients ready scans in-place on worker threads when the camera view is rotated or
    /// mirrored without changing its crop, so scans stay in use across turns. Returns how many.
    pub fn reorient_all(&mut self, new_view: CameraView) -> usize {
        self.view = new_view;
        let targets: Vec<(String, PathBuf, Arc<ScanData>)> = self
            .slots
            .iter()
            .filter_map(|(id, slot)| match slot {
                Slot::Ready(scan)
                    if scan.stats.view.crop == new_view.crop && scan.stats.view != new_view =>
                {
                    Some((id.clone(), scan.folder.clone(), Arc::clone(scan)))
                }
                _ => None,
            })
            .collect();
        if targets.is_empty() {
            return 0;
        }
        let (tx, _) = self.inbox.get_or_insert_with(channel);
        let count = targets.len();
        for (id, folder, scan) in targets {
            let tx = tx.clone();
            self.slots.insert(id.clone(), Slot::Loading(folder.clone()));
            std::thread::spawn(move || {
                let result = super::reorient::reorient_scan(&scan, new_view);
                let _ = tx.send((id, folder, result));
            });
        }
        count
    }

    /// True while any scan is loading (or being shifted).
    pub fn any_loading(&self) -> bool {
        self.slots.values().any(|s| matches!(s, Slot::Loading(_)))
    }

    /// A projector's scan, when ready.
    pub fn get(&self, projector: &str) -> Option<Arc<ScanData>> {
        match self.slots.get(projector) {
            Some(Slot::Ready(d)) => Some(Arc::clone(d)),
            _ => None,
        }
    }

    /// Why a projector's scan could not load.
    pub fn error(&self, projector: &str) -> Option<&str> {
        match self.slots.get(projector) {
            Some(Slot::Failed(e)) => Some(e),
            Some(Slot::Turned(..)) => Some(TURNED),
            _ => None,
        }
    }

    /// True while a scan is still loading.
    pub fn loading(&self, projector: &str) -> bool {
        matches!(self.slots.get(projector), Some(Slot::Loading(_)))
    }

    /// Every ready scan.
    pub fn ready(&self) -> Vec<Arc<ScanData>> {
        self.slots
            .values()
            .filter_map(|s| match s {
                Slot::Ready(d) => Some(Arc::clone(d)),
                _ => None,
            })
            .collect()
    }
}
