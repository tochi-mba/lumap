//! What a projector's scan knows, how it is kept on disk, and the store that loads scans in the
//! background when a show opens.
//!
//! On disk, beside the show, each projector gets a folder with `photo.png` (the projector's-eye
//! photo), `white.png` and `black.png` (the camera's view lit and dark), `cam2proj.png` (16-bit:
//! for each camera pixel, the projector pixel it sees), `direct.png` and `glow.png` (the light
//! straight from the projector and where bounced light switched stripes, see `scan::light`),
//! `cam2proj-error.png` (how far off each reading may be, also in `scan::light`) and
//! `scan.toml` (sizes, camera, quality).
//! Plain files, so a scan can be inspected and copied with the show.

use super::store::{
    load_gray, load_rgba, room_model_io, same_size, sane_projector, save_gray, save_rgba, stretches,
};
use lumap_core::camview::CameraView;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::graycode::ScanStats;
use lumap_vision::merge::MergedProjectorMap;
use lumap_vision::{find, photo, room_features, screen, snap, unreached, Gray, Rgba};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
    /// The room's edges in projector pixels (Trace the room, physics), without the border of
    /// the projector's reach: made again from the photo every time a scan is read.
    pub edges: Gray,
    /// Surfaces worth mapping, best first.
    pub found: Vec<find::Suggestion>,
    /// How many of [`Self::found`], from the first, to show at once; the rest are less sure.
    pub found_first: usize,
    /// Why nothing was found, when nothing was.
    pub found_nothing: Option<find::Nothing>,
    /// For each found surface, how much more the projector's pixels stretch on it than on the
    /// main wall (see [`lumap_vision::square::stretch`]); over
    /// [`lumap_vision::square::SHALLOW`] it is too shallow to map. `None` where it could not
    /// be told.
    pub stretch: Vec<Option<f64>>,
    /// Real corners and edges to snap to.
    pub snap: snap::SnapIndex,
    /// The main flat wall, and how far everything else stands off it.
    pub wall: Option<screen::Wall>,
    /// What stands off the main wall, by the fitted two-view room rule (`None` on flat rooms
    /// or older scans saved without a rule).
    pub relief: Option<lumap_vision::lens::ReliefMap>,
    /// Where the room steps back, in the camera's picture.
    pub steps: lumap_vision::depth::Steps,
    /// How good the scan is.
    pub stats: ScanInfo,
    /// How sharp the projector's picture is at each camera pixel (`sharp.png`, see
    /// [`lumap_vision::focus`]); empty for a scan made before it was kept.
    pub sharp: Rgba,
    /// The direct light and glow the decoder measured (`direct.png`, `glow.png`); what decides
    /// [`Self::unreached`] when known. Empty for a scan made before they were kept.
    pub light: super::light::ScanLight,
    /// The box the projector lights in the camera's picture (left, top, right, bottom, camera
    /// pixels), from the white and black photos; `None` when it lit nothing the camera saw.
    pub lit: Option<[u32; 4]>,
    /// The room's edges worth lighting, its corners and its clutter, in the projector's picture.
    pub features: Vec<room_features::RoomFeature>,
    /// Camera pixels inside the projector beam that received no direct light (no light at all
    /// for a scan without [`Self::light`]), plus occluding edges.
    pub unreached: unreached::UnreachedReport,
    /// Auxiliary (`SecondView` and `AudienceView`) decodes saved under `<projector>/views/`.
    pub views: HashMap<String, super::multicam::AuxScanView>,
    /// Compact 3x3 colour return measured at the end of the scan (`wall_return.bin`); `None` on older scans.
    pub gives_back: Option<lumap_vision::room_fields::wall_return::PackedWallReturn>,
    /// Shared plane creases and step seams extracted from `facets::Planes`.
    pub creases: Vec<lumap_vision::room_fields::Crease>,
    /// Three-crease corners solved from intersecting plane creases.
    pub plane_corners: Vec<[f32; 2]>,
    /// Optional lossless metric 3D depth map captured alongside the scan.
    pub metric_depth: Option<lumap_vision::metric_depth::MetricDepthMap>,
    /// Analysed metric depth derivatives (`step_mask`, `crease_mask`, `foreground_mask`, `relief`).
    pub metric_analysis: Option<lumap_vision::metric_depth::MetricDepthAnalysis>,
    /// Downscaled RGB camera photo (`<= 960 px` wide) captured during the scan, for real-wall simulation.
    pub camera_preview: Option<Arc<Rgba>>,
    /// Lazily cached 48-cell room optics used by AI Companion safe-map and vision simulation.
    pub(super) optics_cache: std::sync::OnceLock<Arc<lumap_vision::focus::RoomOptics>>,
    /// The views out with the cameras' workers (see [`ScanData::share_eye`]).
    pub(super) shared_eyes: super::eyes::SharedEyes,
    /// Every camera's view merged in projector pixels, made when first asked for, with the
    /// views it was made from (see [`ScanData::merged`]).
    pub(super) merged_cache: std::sync::Mutex<Option<MergedFrom>>,
    /// The room in three dimensions, worked out when first asked for (see `scan::room3d`).
    pub(super) room3d_job: super::room3d::RoomJob,
    pub(super) room: room_model_io::RoomSlot,
}

/// A merged map with the camera views it was made from.
type MergedFrom = (Vec<String>, Arc<MergedProjectorMap>);

/// A trouble counts as seen past when another camera saw all but this share of it clean.
const RESCUED_UNDER: f64 = 0.25;
/// Side of the projector-pixel squares unsure readings are gathered in.
const UNSURE_CELL: u32 = 32;
/// The share of a square's reached pixels the cameras must disagree on for it to be read
/// again closer.
const UNSURE_SHARE: f64 = 0.05;

/// How far off the wall, as a share of the projector's longer side, [`ScanData::relief`] shades
/// fully.
pub(crate) const RELIEF_FAR: f32 = 0.05;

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
    /// The size of the picture the camera itself sent, before it was cut, turned and flipped as
    /// [`Self::view`] says. Scans made before it was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_size: Option<(u32, u32)>,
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
    /// in that picture. Set upright another way since, the scan is turned (`scan::reorient`).
    #[serde(default, skip_serializing_if = "CameraView::is_plain")]
    pub view: CameraView,
    /// The places read again close up after the scan, and why (see `scan::closer`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closeups: Vec<CloseupNote>,
    /// Fitted radial lens distortion model (`k1`, `k2`, centre, scale) per camera scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<LensInfo>,
    /// Fitted relative exposure gains per scan photo (`[white, black, ...]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gains: Vec<f64>,
    /// The guard spots chosen at the end of the scan, for putting the picture back after a
    /// bump (see `scan::guard_spots`). Scans made before they were kept have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<super::guard_spots::GuardNote>,
    /// Learned camera brightness response curve and remaining edge pull.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ResponseInfo>,
    /// Summary of per-pair camera slide correction performed during decode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steady: Option<SteadyInfo>,
    /// Honest proven-score summary from the last alignment check (see `lumap_vision::proven_score`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proven: Option<lumap_vision::proven_score::ProvenRecord>,
    /// Optional metadata for a Kinect metric depth snapshot stored in `depth_mm.png`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric_depth: Option<super::light::MetricDepthInfo>,
}

#[path = "data_steady.rs"]
mod data_steady;
pub use data_steady::SteadyInfo;

/// Camera brightness response summary stored inside `scan.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseInfo {
    /// Knot values at evenly spaced encoded levels `0, 255/8, ..., 255`.
    pub knots: [f64; 9],
    /// Remaining median edge pull from the swap test (camera pixels).
    pub edge_pull_px: f64,
    /// Number of usable edges seen by the swap test.
    pub usable_edges: usize,
    /// True when lumap fell back to gamma `2.2` because too few clear edges existed.
    pub used_fallback: bool,
}

impl ResponseInfo {
    /// Plain-English notice shown in scan details when the fallback gamma curve was used.
    #[must_use]
    pub const fn notice(&self) -> Option<&'static str> {
        if self.used_fallback {
            Some(lumap_vision::exposure::response::FALLBACK_NOTICE)
        } else {
            None
        }
    }

    /// Reconstructs the [`lumap_vision::exposure::response::CameraResponse`] curve from disk.
    #[must_use]
    pub fn to_camera_response(&self) -> lumap_vision::exposure::response::CameraResponse {
        lumap_vision::exposure::response::CameraResponse::from_persisted(
            self.knots,
            self.edge_pull_px,
            self.usable_edges,
            self.used_fallback,
            None,
        )
    }

    /// Adds the remaining swap-test edge pull to a measured side error (camera pixels).
    #[must_use]
    pub fn error_with_pull(&self, measured_error_px: f64) -> f64 {
        measured_error_px.max(0.0) + self.edge_pull_px.max(0.0)
    }
}

impl From<&lumap_vision::exposure::response::CameraResponse> for ResponseInfo {
    fn from(r: &lumap_vision::exposure::response::CameraResponse) -> Self {
        Self {
            knots: r.knots,
            edge_pull_px: r.edge_pull_px,
            usable_edges: r.usable_edges,
            used_fallback: matches!(
                r.source,
                lumap_vision::exposure::response::ResponseSource::FallbackGamma
            ),
        }
    }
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
    /// Estimated 1-sigma uncertainty of `k1` (`0.0` when identity or legacy scan).
    #[serde(default)]
    pub error: f64,
    /// Source of the distortion estimate.
    #[serde(default)]
    pub from: lumap_vision::lens::LensSource,
    /// Unified two-view camera-projector epipolar rule when fitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<lumap_vision::homography::TwoViewRule>,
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
            error: fit.error,
            from: fit.from,
            rule: fit.rule,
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
                lumap_vision::trouble::Kind::Glow => "glow",
                lumap_vision::trouble::Kind::ExposureSwing => "exposure_swing",
                lumap_vision::trouble::Kind::AmbientFloor => "ambient_floor",
                lumap_vision::trouble::Kind::CollapsedDecode => "collapsed_decode",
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
    pub(super) error: Option<&'a Rgba>,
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
        let cam_gray = (color.width > 0 && color.height > 0).then(|| Gray::from_rgba(color));
        let taken = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let lens = lumap_vision::lens::fit_from_scan_with_photo(&corr, cam_gray.as_ref())
            .filter(|fit| !fit.lens.is_identity() || fit.rule.is_some())
            .map(LensInfo::from);
        let info = ScanInfo {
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
        Self::derive(RawScan {
            projector,
            folder,
            corr,
            map,
            white,
            black,
            color,
            stats: info,
            error: None,
        })
    }

    pub(super) fn derive(raw: RawScan<'_>) -> Self {
        let RawScan {
            projector,
            folder,
            corr,
            map,
            white,
            black,
            color,
            stats,
            error,
        } = raw;
        let photo = photo::projector_eye(&map, color);
        let grey = Gray::from_rgba(&photo);
        // Edges, surfaces and snaps never follow the border of the light (see `room_edges`).
        let reach = lumap_vision::reach::Reach::of_scan(&corr, &map);
        let edges = reach.room_edges(&grey);
        // A wide-angle camera bends the wall: its pixels are straightened before any plane is
        // fitted to them, or the far parts of a flat wall read as standing off it.
        let lens = stats
            .lens
            .map(LensInfo::to_lens)
            .filter(|l| !l.is_identity());
        let rule = stats.lens.and_then(|l| l.rule);
        let planes = lumap_vision::facets::Planes::find(&corr, lens.as_ref(), rule)
            .filter(|p| p.share >= super::planes_job::FALLBACK_SHARE);
        let (creases, plane_corners) =
            super::room_edges::extract_plane_creases(planes.as_ref(), &corr);
        let scene = find::Scene {
            photo: color,
            black: Some(&black),
            map: &corr,
            reach: Some(&reach),
        };
        let find::Found {
            offers: found,
            first: found_first,
            nothing: found_nothing,
        } = find::in_scan_with_planes(
            &scene,
            &find::FindSettings::default(),
            error,
            planes.as_ref(),
        );
        let snap = snap::SnapIndex::build(&photo, Some(&reach));
        let wall = screen::wall_with_errors(&corr, lens.as_ref(), error);
        let relief = rule.map(|r| {
            lumap_vision::lens::ReliefMap::from_corr_with_errors(&corr, lens.as_ref(), r, error)
        });
        let steps = lumap_vision::depth::steps_with_errors(&corr, error);
        let stretch = stretches(&map, &found, wall.as_ref(), &corr, lens.as_ref());
        let lit = lumap_vision::framing::check(&white, &black).bounds;
        let unreached = unreached::compute(&white, &black, lit);
        let camera_preview = (color.width > 0 && color.height > 0)
            .then(|| Arc::new(super::light::downscale_rgba(color, 960)));
        let mut data = Self {
            projector: projector.to_string(),
            folder,
            corr,
            map,
            white,
            black,
            photo,
            edges,
            found,
            found_first,
            found_nothing,
            stretch,
            snap,
            wall,
            relief,
            steps,
            stats,
            sharp: Rgba::new(0, 0),
            light: super::light::ScanLight::default(),
            lit,
            features: Vec::new(),
            unreached,
            views: HashMap::new(),
            gives_back: None,
            creases,
            plane_corners,
            metric_depth: None,
            metric_analysis: None,
            camera_preview,
            optics_cache: std::sync::OnceLock::new(),
            shared_eyes: super::eyes::SharedEyes::default(),
            merged_cache: std::sync::Mutex::new(None),
            room3d_job: super::room3d::RoomJob::default(),
            room: std::sync::OnceLock::default(),
        };
        data.find_room_edges();
        data
    }

    /// Every camera that scanned this projector, merged in its pixels: what the second view
    /// saw that the wall camera could not, where it saw clean light through the wall camera's
    /// glare, and where the cameras disagree (light bouncing off something). `None` with only
    /// the wall camera. Made when first asked for, and again when the views change.
    pub fn merged(&self) -> Option<Arc<MergedProjectorMap>> {
        if self.views.is_empty() {
            return None;
        }
        let mut ids: Vec<String> = self.views.keys().cloned().collect();
        ids.sort();
        let mut cache = self
            .merged_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((made_from, merged)) = cache.as_ref() {
            if *made_from == ids {
                return Some(Arc::clone(merged));
            }
        }
        let merged = Arc::new(super::multicam::merge_views(self)?);
        *cache = Some((ids, Arc::clone(&merged)));
        Some(merged)
    }

    /// The share of the projector's pixels some camera saw: the wall camera's, and the pixels
    /// only another camera reached on top, once there is more than one.
    #[must_use]
    pub fn coverage(&self) -> f64 {
        let Some(m) = self.merged() else {
            return self.stats.coverage;
        };
        // Blind spots of the wall camera that another camera saw.
        let filled: usize = m
            .contributions
            .iter()
            .skip(1)
            .map(|c| c.blind_spots_filled)
            .sum();
        (self.stats.coverage + filled as f64 / m.reached.len().max(1) as f64).min(1.0)
    }

    /// The projector pixels the camera pixels of `area` (left, top, width, height) see, as a
    /// box: left, top, width, height. `None` where they see none.
    fn projector_box(&self, area: [u32; 4]) -> Option<[u32; 4]> {
        let [ax, ay, aw, ah] = area;
        let (mut lo, mut hi) = ((u32::MAX, u32::MAX), (0u32, 0u32));
        let step = (aw.max(ah) / 24).max(1);
        for y in (ay..ay.saturating_add(ah).min(self.corr.cam_h)).step_by(step as usize) {
            for x in (ax..ax.saturating_add(aw).min(self.corr.cam_w)).step_by(step as usize) {
                if let Some(p) = self.corr.get(x, y) {
                    let (px, py) = (p.x.max(0.0) as u32, p.y.max(0.0) as u32);
                    lo = (lo.0.min(px), lo.1.min(py));
                    hi = (hi.0.max(px), hi.1.max(py));
                }
            }
        }
        (lo.0 <= hi.0).then(|| [lo.0, lo.1, hi.0 - lo.0 + 1, hi.1 - lo.1 + 1])
    }

    /// The areas the scan could not read well that no camera saw past: a glare spot the
    /// second view saw clean is not a trouble any more. All of them with one camera.
    #[must_use]
    pub fn open_troubles(&self) -> Vec<&Trouble> {
        let Some(merged) = self.merged() else {
            return self.stats.troubles.iter().collect();
        };
        self.stats
            .troubles
            .iter()
            .filter(|t| {
                self.projector_box(t.area)
                    .is_none_or(|b| merged.unresolved_trouble_fraction(b) >= RESCUED_UNDER)
            })
            .collect()
    }

    /// Where the cameras disagree about which projector pixel they see (light bounced off
    /// something on its way, most often): projector-pixel boxes (left, top, width, height) to
    /// read again closer. Empty with one camera.
    #[must_use]
    pub fn unsure_areas(&self) -> Vec<[u32; 4]> {
        let Some(m) = self.merged() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for cy in (0..m.proj_h).step_by(UNSURE_CELL as usize) {
            for cx in (0..m.proj_w).step_by(UNSURE_CELL as usize) {
                let (w, h) = (
                    UNSURE_CELL.min(m.proj_w - cx),
                    UNSURE_CELL.min(m.proj_h - cy),
                );
                let (mut reached, mut unsure) = (0usize, 0usize);
                for y in cy..cy + h {
                    for x in cx..cx + w {
                        let i = (y * m.proj_w + x) as usize;
                        reached += usize::from(m.reached[i] > 0);
                        unsure += usize::from(m.reached[i] > 0 && m.unsure[i]);
                    }
                }
                if reached > 0 && unsure as f64 >= reached as f64 * UNSURE_SHARE {
                    out.push([cx, cy, w, h]);
                }
            }
        }
        out
    }

    /// The camera's lens as the scan fitted it, when it bends the picture enough to matter:
    /// what plane fits straighten camera pixels with (see [`lumap_vision::lens`]).
    #[must_use]
    pub fn lens(&self) -> Option<lumap_vision::lens::LensDistortion> {
        self.stats
            .lens
            .map(LensInfo::to_lens)
            .filter(|l| !l.is_identity())
    }

    /// Unified two-view camera-projector epipolar rule when fitted for a multi-plane room.
    #[must_use]
    pub fn rule(&self) -> Option<lumap_vision::homography::TwoViewRule> {
        self.stats.lens.and_then(|l| l.rule)
    }

    /// Current room-depth state without spawning a new background solve.
    #[must_use]
    pub fn room3d_now(&self) -> super::room3d::Room3d {
        self.room3d_job.answer()
    }

    /// Full-color camera-space photo (`<= 960 px` wide), falling back to `self.white` grayscale.
    #[must_use]
    pub fn camera_photo(&self) -> Arc<Rgba> {
        if let Some(p) = &self.camera_preview {
            return Arc::clone(p);
        }
        let mut out = Rgba::new(self.white.width.max(1), self.white.height.max(1));
        for y in 0..self.white.height {
            for x in 0..self.white.width {
                let v = self.white.get(x, y);
                out.set(x, y, [v, v, v, 255]);
            }
        }
        Arc::new(out)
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
                crate::state::companion_view::OPTICS_CELLS,
            ))
        }))
    }

    /// Writes the scan's files into its folder.
    pub fn save(&self, color: &Rgba) -> Result<(), String> {
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        save_rgba(&self.folder.join("photo.png"), &self.photo)?;
        let keep = crate::settings::Settings::keep_scan_photos_now();
        let mut truth = lumap_core::camera_recording_truth::CameraTruthTracker::new(keep);
        truth.start_scan();
        if truth.may_write_scan_photo() {
            save_rgba(&self.folder.join("camera.png"), color)?;
        }
        truth.finish_scan();
        save_gray(&self.folder.join("white.png"), &self.white)?;
        save_gray(&self.folder.join("black.png"), &self.black)?;
        if self.sharp.width > 0 {
            save_rgba(&self.folder.join("sharp.png"), &self.sharp)?;
        }
        self.light.save(&self.folder)?;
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
        if let Some(gb) = &self.gives_back {
            super::wall_return_io::save(&self.folder, gb)?;
        }
        super::light::save_metric_depth(&self.folder, self.metric_depth.as_ref())?;
        room_model_io::save_for_scan(self, keep.then_some(color))?;
        Ok(())
    }

    /// Reads a scan folder back. Heavy: call it on a worker thread.
    pub fn load(projector: &str, folder: &Path) -> Result<Self, String> {
        // A swap stopped part-way may have left this scan set aside beside its folder.
        super::folders::mend_swap(folder);
        let text = std::fs::read_to_string(folder.join("scan.toml")).map_err(|e| e.to_string())?;
        let stats: ScanInfo = toml::from_str(&text).map_err(|e| e.to_string())?;
        let raw = image::open(folder.join("cam2proj.png"))
            .map_err(|e| e.to_string())?
            .into_rgba16();
        let (pw, ph) = sane_projector(stats.projector_size)?;
        let corr = Correspondence::from_rgba16(raw.width(), raw.height(), pw, ph, raw.as_raw())
            .ok_or("the scan map does not match its sizes")?;
        let white = load_gray(&folder.join("white.png"))?;
        let black = load_gray(&folder.join("black.png"))?;
        // White and black are read at the map's camera pixels: one of another size is refused
        // here, not found out by a read past its end.
        let size = (corr.cam_w, corr.cam_h);
        same_size("white.png", (white.width, white.height), size)?;
        same_size("black.png", (black.width, black.height), size)?;
        // The colour photo is only looked at (and every reader checks its size), and a camera
        // that moved may keep the one from before: one of another size is set aside, not the scan.
        let (color, no_photo) = match load_rgba(&folder.join("camera.png")) {
            Ok(c) if (c.width, c.height) == size => (c, false),
            Ok(c) => {
                log::warn!(target: "lumap::scan", "{projector}: camera.png is {}x{}, unlike the map's {}x{}; the scan loads without it", c.width, c.height, size.0, size.1);
                (Rgba::from_gray(&white), true)
            }
            Err(_) => {
                log::info!(
                    target: "lumap::scan",
                    "{projector}: {}",
                    lumap_core::camera_recording_truth::MISSING_PHOTO_LATER_MSG
                );
                (Rgba::from_gray(&white), true)
            }
        };
        let map = corr.invert();
        // Older scans have no light/error files: empty pictures keep today's wall and brightness.
        let light = super::light::ScanLight::load(folder, (corr.cam_w, corr.cam_h));
        let mut data = Self::derive(RawScan {
            projector,
            folder: folder.to_path_buf(),
            corr,
            map,
            white,
            black,
            color: &color,
            stats,
            error: Some(&light.error),
        });
        if no_photo {
            // Shown as the white photo instead of a black one.
            data.camera_preview = None;
        }
        // Older scans have none: their surfaces' focus is not known.
        if let Some(sharp) = load_rgba(&folder.join("sharp.png"))
            .ok()
            .filter(|s| (s.width, s.height) == (data.corr.cam_w, data.corr.cam_h))
        {
            data.set_sharp(sharp);
        }
        data.set_light(light);
        data.views = super::multicam::load_aux_views(folder);
        data.gives_back = super::wall_return_io::load(folder);
        if let Some(d) = super::light::load_metric_depth(folder, data.stats.metric_depth.as_ref()) {
            data.set_metric_depth(Some(d));
        }
        room_model_io::load_into_scan(&data, Some(&color));
        Ok(data)
    }

    fn rebuild_with_corr(
        &self,
        corr: Correspondence,
        map: ProjectorMap,
        mut stats: ScanInfo,
        sharp: Rgba,
    ) -> Result<Self, String> {
        let color = self.camera_rgba()?;
        stats.coverage = map.coverage();
        // Readings a close-up put in were not measured with the kept errors.
        let light = self.light.forget_moved(&self.corr.proj, &corr.proj);
        let raw = RawScan {
            projector: &self.projector,
            folder: self.folder.clone(),
            corr,
            map,
            white: self.white.clone(),
            black: self.black.clone(),
            color: &color,
            stats,
            error: None,
        };
        self.save_derived(raw, sharp, light)
    }

    fn save_derived(
        &self,
        raw: RawScan<'_>,
        sharp: Rgba,
        light: super::light::ScanLight,
    ) -> Result<Self, String> {
        let color = raw.color;
        let mut data = Self::derive(RawScan {
            error: Some(&light.error),
            ..raw
        });
        data.views.clone_from(&self.views);
        data.gives_back.clone_from(&self.gives_back);
        data.set_sharp(sharp);
        data.set_light(light);
        data.set_metric_depth(self.metric_depth.clone());
        // What a person named keeps its name, whatever order it is found in now.
        super::names::carry(self, &data, color, |p| p);
        data.save(color)?;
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
        Ok((
            self.rebuild_with_corr(corr, map, self.stats.clone(), self.sharp.clone())?,
            put,
        ))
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
        let m = lumap_vision::closeup::merge_checked(&mut corr, readings);
        note.read = readings.len();
        note.improved = m.improved;
        note.filled = m.filled;
        note.flagged = m.flagged;
        note.moved = m.moved;
        let mut stats = self.stats.clone();
        stats.closeups.push(note.clone());
        let (corr, map) = if m.merged() > 0 {
            let map = corr.invert();
            (corr, map)
        } else {
            (self.corr.clone(), self.map.clone())
        };
        let mut seen = self.sharp.clone();
        let (w, h) = (seen.width, seen.height);
        if !m.moved && (w, h) == (corr.cam_w, corr.cam_h) {
            for ((x, y), px) in sharp {
                if *x < w && *y < h {
                    seen.set(*x, *y, *px);
                }
            }
        }
        Ok((self.rebuild_with_corr(corr, map, stats, seen)?, note))
    }

    /// This scan moved with its camera: what the camera saw at `(x, y)` it now sees at
    /// `(x + dx, y + dy)` (rounded to whole pixels), so the map, the photos and everything
    /// derived from them are moved to match, and its files saved. Heavy (seconds at 1080p).
    pub fn shifted(&self, dx: f64, dy: f64) -> Result<Self, String> {
        let ((sx, sy), (w, h)) = (
            (dx.round() as i64, dy.round() as i64),
            (self.corr.cam_w, self.corr.cam_h),
        );
        let from = |x: u32, y: u32| {
            let (fx, fy) = (i64::from(x) - sx, i64::from(y) - sy);
            (fx >= 0 && fy >= 0 && fx < i64::from(w) && fy < i64::from(h))
                .then(|| fy as usize * w as usize + fx as usize)
        };
        let mut corr = self.corr.clone();
        for i in 0..w as usize * h as usize {
            if let Some(j) = from((i % w as usize) as u32, (i / w as usize) as u32) {
                (corr.proj[i], corr.confidence[i]) = (self.corr.proj[j], self.corr.confidence[j]);
                corr.set_band(i, self.corr.band(j));
            } else {
                (corr.proj[i], corr.confidence[i]) = ([f32::NAN, f32::NAN], 0);
            }
        }
        let gray = |g: &Gray| {
            Gray::from_fn(g.width, g.height, |x, y| {
                from(x, y).map_or(0, |j| g.data[j])
            })
        };
        let shift_rgba = |src: &Rgba, bg: [u8; 4]| {
            Rgba::from_fn(src.width, src.height, |x, y| {
                if (src.width, src.height) != (w, h) {
                    return bg;
                }
                from(x, y).map_or(bg, |j| {
                    [
                        src.data[j * 4],
                        src.data[j * 4 + 1],
                        src.data[j * 4 + 2],
                        src.data[j * 4 + 3],
                    ]
                })
            })
        };
        let old = self.camera_rgba()?;
        let color = shift_rgba(&old, [0, 0, 0, 255]);
        let sharp = if (self.sharp.width, self.sharp.height) == (w, h) {
            shift_rgba(&self.sharp, [lumap_vision::focus::UNKNOWN; 4])
        } else {
            self.sharp.clone()
        };
        let light = self.light.remap((w, h), (w, h), from);
        let (map, mut stats) = (corr.invert(), self.stats.clone());
        stats.coverage = map.coverage();
        // The other cameras did not move with this one: their views stay as they were.
        let (folder, white, black) = (self.folder.clone(), gray(&self.white), gray(&self.black));
        let raw = RawScan {
            projector: &self.projector,
            folder,
            corr,
            map,
            white,
            black,
            color: &color,
            stats,
            error: None,
        };
        self.save_derived(raw, sharp, light)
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

pub use super::store::{Coarse, ScanStore};

#[cfg(test)]
mod data_tests;
