//! What a scan measured, asked point by point: the light and focus the text places are judged by.

use crate::scan::ScanData;
use lumap_core::companion::{CellState, CompanionConfig, SafeMap};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::mask::Mask;
use lumap_vision::correspondence::pixel_at;
use lumap_vision::focus::RoomOptics;
use lumap_vision::homography::{self, RansacSettings};
use lumap_vision::lens::LensDistortion;
use std::sync::Arc;

/// How far, as a share of the projector's longer side, a reading may sit off a plane and still
/// be on it: scan noise is a few pixels, a thing in front is many.
const ON_PLANE: f64 = 0.006;
/// Nor may the camera's own coarseness count as a thing in front: this many of its pixels.
const CAMERA_PIXELS: f64 = 3.0;
/// A plane is fitted to readings on a grid of this many across and down.
const SAMPLES: u32 = 24;
/// The fewest readings a plane is fitted to.
const LEAST_READINGS: usize = 12;
/// A thing with less than this share of its readings on one plane is no place for anything flat.
const LEAST_FLAT: f64 = 0.3;

/// The plane one thing lies in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plane {
    /// Camera pixels, straightened when the lens bends them, to projector pixels.
    pub map: Homography,
    /// The share of the thing's readings that lie on it, 0 to 1.
    pub flat: f64,
}

/// What the scan says of one point of the projector's picture.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reading {
    /// Whether text may go there at all.
    pub state: CellState,
    /// How well it reads there, 0 to 1.
    pub value: f64,
    /// The blur there in projector pixels, where the scan measured it.
    pub blur: Option<f32>,
    /// How much of the projector's light arrives, 0 to 1.
    pub light: f64,
}

/// One scan with everything the search asks of it worked out once.
pub(super) struct Room<'a> {
    pub scan: &'a ScanData,
    lens: Option<LensDistortion>,
    safe: SafeMap,
    optics: Arc<RoomOptics>,
    /// What light should stay off, in shares of the picture.
    clutter: Vec<Mask>,
}

impl<'a> Room<'a> {
    pub fn new(scan: &'a ScanData) -> Self {
        let optics = scan.room_optics();
        let base = CompanionConfig {
            stay_on_mapped_surfaces: false,
            far_away: true,
            ..CompanionConfig::default()
        };
        let config = CompanionConfig {
            max_blur_px: SafeMap::blur_limit_for_output(&base, scan.map.proj_h.max(1)),
            ..base
        };
        let (w, h) = (optics.blur.width, optics.blur.height);
        let safe = SafeMap::build_shapes(
            &config,
            &[],
            Some((w, h, &optics.blur.px)),
            Some((w, h, &optics.light)),
            &[],
        );
        let clutter = scan
            .features
            .iter()
            .filter(|f| f.keep_dark && f.outline.len() >= 3)
            .map(|f| Mask::window(f.outline.clone()))
            .collect();
        Self {
            scan,
            lens: scan.lens(),
            safe,
            optics,
            clutter,
        }
    }

    /// The projector's picture in pixels.
    pub fn size(&self) -> Vec2 {
        Vec2::new(
            f64::from(self.scan.map.proj_w),
            f64::from(self.scan.map.proj_h),
        )
    }

    /// Where the camera read the projector pixel that `at` lies in: `None` outside the picture
    /// and in the holes of the scan.
    pub fn read(&self, at: Vec2) -> Option<Vec2> {
        let map = &self.scan.map;
        let (x, y) = pixel_at(at, map.proj_w, map.proj_h)?;
        map.reading(x, y)
    }

    /// How far a reading may sit off a plane, in projector pixels.
    fn tolerance(&self) -> f64 {
        let size = self.size();
        let corr = &self.scan.corr;
        let pixel =
            (size.x / f64::from(corr.cam_w.max(1))).max(size.y / f64::from(corr.cam_h.max(1)));
        (size.x.max(size.y) * ON_PLANE).max(CAMERA_PIXELS * pixel)
    }

    fn straight(&self, camera: Vec2) -> Vec2 {
        self.lens.map_or(camera, |l| l.undistort(camera))
    }

    /// Whether the thing at projector point `at`, seen at `camera`, lies on `plane` with no step
    /// of the room running through it.
    pub fn on_plane(&self, plane: &Plane, at: Vec2, camera: Vec2) -> bool {
        plane
            .map
            .map(self.straight(camera))
            .is_some_and(|p| p.distance(at) <= self.tolerance())
            && !self.scan.steps.is_step(camera)
    }

    /// The plane most of what lies inside `outline` (projector pixels) is on.
    pub fn plane(&self, outline: &Mask) -> Option<Plane> {
        let size = self.size();
        let (lo, hi) = bounds(&outline.points)?;
        let lo = Vec2::new(lo.x.max(0.0), lo.y.max(0.0));
        let hi = Vec2::new(hi.x.min(size.x), hi.y.min(size.y));
        if hi.x <= lo.x || hi.y <= lo.y {
            return None;
        }
        let share = |i: u32| (f64::from(i) + 0.5) / f64::from(SAMPLES);
        let mut pairs = Vec::new();
        for j in 0..SAMPLES {
            for i in 0..SAMPLES {
                let at = Vec2::new(
                    lo.x + (hi.x - lo.x) * share(i),
                    lo.y + (hi.y - lo.y) * share(j),
                );
                // The middle of the pixel: what the map holds a camera position for.
                let at = Vec2::new(at.x.floor() + 0.5, at.y.floor() + 0.5);
                if !outline.contains(at) {
                    continue;
                }
                if let Some(camera) = self.read(at) {
                    pairs.push((self.straight(camera), at));
                }
            }
        }
        if pairs.len() < LEAST_READINGS {
            return None;
        }
        let settings = RansacSettings {
            threshold: self.tolerance(),
            iterations: 200,
            seed: 11,
        };
        let (map, on) = homography::ransac(&pairs, &settings)?;
        let flat = on.iter().filter(|o| **o).count() as f64 / pairs.len() as f64;
        (flat >= LEAST_FLAT).then_some(Plane { map, flat })
    }

    /// Whether light should stay off projector point `at`: a shelf full of things, say.
    pub fn cluttered(&self, at: Vec2) -> bool {
        let size = self.size();
        let share = Vec2::new(at.x / size.x, at.y / size.y);
        self.clutter.iter().any(|c| c.contains(share))
    }

    /// The measured light and focus at projector point `at`.
    pub fn at(&self, at: Vec2) -> Reading {
        let size = self.size();
        let (u, v) = (at.x / size.x, at.y / size.y);
        let cell = cell_of(u, v, self.safe.width, self.safe.height);
        let (w, h) = (self.optics.blur.width, self.optics.blur.height);
        let wash = self
            .optics
            .ambient
            .get(cell_of(u, v, w as usize, h as usize))
            .copied()
            .unwrap_or(0.0);
        Reading {
            state: self.safe.cell_at(u as f32, v as f32),
            value: f64::from(self.safe.legibility.get(cell).copied().unwrap_or(0.0))
                * (1.0 - f64::from(wash)),
            blur: self.safe.blur_px.get(cell).copied().flatten(),
            light: f64::from(self.safe.light.get(cell).copied().unwrap_or(0.0)),
        }
    }

    /// The least height, in projector pixels, at which text reads from across the room where the
    /// picture is `blur` pixels soft: a line is about twice as tall as its small letters.
    pub fn least_height(&self, blur: f32) -> f64 {
        2.0 * f64::from(SafeMap::adaptive_x_height_px(
            self.scan.map.proj_h.max(1),
            blur,
            true,
        ))
    }
}

/// The cell of a grid of `width` by `height` that `(u, v)`, shares of the picture, falls in.
fn cell_of(u: f64, v: f64, width: usize, height: usize) -> usize {
    let index = |t: f64, n: usize| ((t.clamp(0.0, 1.0) * n as f64) as usize).min(n.max(1) - 1);
    index(v, height) * width + index(u, width)
}

/// The least box around `points`: its top left and bottom right, `None` for no finite box.
pub(super) fn bounds(points: &[Vec2]) -> Option<(Vec2, Vec2)> {
    if points.is_empty() || !points.iter().all(|p| p.is_finite()) {
        return None;
    }
    let first = (points[0], points[0]);
    Some(points.iter().fold(first, |(lo, hi), p| {
        (
            Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
            Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    }))
}
