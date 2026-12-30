//! A scan seen through the camera's picture as it is set upright now: turned, mirrored or cut
//! to the room in another way than when it was scanned.
//!
//! Turning a picture moves its pixels and changes nothing else, so a scan follows exactly: what
//! is said of a camera pixel (the map, the photos, the light, the sharpness) goes where the
//! pixel goes, a point in the picture (the way back from the projector, the middle of the lens,
//! the guard spots) goes from `x` to `w - x`, which takes a pixel's middle to a pixel's middle,
//! and a rule or a plane that starts from camera pixels starts from the turned ones. What is
//! said of the projector's picture (the photo from its eye, the found areas and their names,
//! the corners to snap to) is the same thing, and stays. Pixels a wider picture brings in were
//! never scanned and stay unread.
//!
//! A turned scan is not written to its folder: the files stay as they were scanned, so turning
//! back gives the very scan, and trimming the bars off loses nothing.

#![allow(clippy::clone_on_copy)]
use super::data::{LensInfo, ScanData, ScanInfo};
use super::multicam::AuxScanView;
use super::store::{load_rgba, room_model_io::RoomState};
use lumap_core::camview::CameraView;
use lumap_core::geom::{Homography, Mat3, Vec2};
use lumap_vision::correspondence::{pixel_at, pixel_near, Correspondence, ProjectorMap};
use lumap_vision::lens::ReliefMap;
use lumap_vision::room_model::RoomModel;
use lumap_vision::screen::{Cell, Wall};
use lumap_vision::{Gray, Rgba};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Why a scan does not fit the camera's picture any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Misfit {
    /// It was scanned with the black bars cut off, by a lumap that did not note how large the
    /// whole picture was, and the whole picture is used now.
    BarsBack,
    /// The camera sends a picture of another size or shape than when it scanned.
    OtherPicture,
    /// The phone itself was upright at the scan and is on its side now, or the other way round.
    PhoneTurned,
}

impl Misfit {
    /// What is wrong and the one thing that puts it right, for the person.
    #[must_use]
    pub fn told(self) -> &'static str {
        match self {
            Self::BarsBack => {
                "The black bars were cut off when the room was scanned, and the whole picture is \
                 used now, so the scan does not fit. Cut the bars again to use it."
            }
            Self::OtherPicture => {
                "The camera sends a picture of another size than when the room was scanned, so \
                 the scan does not fit. Scan again, or set the camera back."
            }
            Self::PhoneTurned => {
                "The camera itself was turned on its side or upright since the room was scanned, \
                 so the scan does not fit. Turn it back, or scan again."
            }
        }
    }
}

/// How the show wants its cameras' pictures now.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Wanted {
    /// The main camera's.
    pub main: CameraView,
    /// The extra cameras', by slot.
    pub sides: HashMap<String, CameraView>,
    /// The size of the picture the main camera sends, when it is known.
    pub raw: Option<(u32, u32)>,
}

impl Wanted {
    /// How the show's `camera` settings want them, with the main camera's picture `raw` big.
    pub fn of(camera: &lumap_core::project::CameraSetup, raw: Option<(u32, u32)>) -> Self {
        Self {
            main: camera.view,
            sides: camera
                .views
                .iter()
                .map(|s| (s.id.clone(), s.view))
                .collect(),
            raw,
        }
    }

    /// Whether `scan` is seen this way already. An extra camera's view that cannot follow does
    /// not count: the rest of the scan is good without it.
    pub fn met_by(&self, scan: &ScanData) -> bool {
        scan.stats.view == self.main
            && scan.views.iter().all(|(id, side)| {
                self.sides
                    .get(id)
                    .is_none_or(|v| *v == side.stats.view || side_step(side, *v).is_err())
            })
    }
}

/// The way from a scan's picture to the same camera's picture set upright another way.
#[derive(Debug, Clone, Copy)]
pub(super) struct Step {
    /// The camera's own picture both are cut from.
    raw: (u32, u32),
    /// That size is the camera's, not only large enough for both.
    known: bool,
    /// How the scan's picture was made, as it really was: a cut that did not fit was not made.
    old: CameraView,
    new: CameraView,
    from: (u32, u32),
    to: (u32, u32),
}

impl Step {
    /// The way for a scan with `stats` whose picture is `from` big; `live` is the size of the
    /// picture the camera sends now, when it is known.
    pub fn between(
        stats: &ScanInfo,
        from: (u32, u32),
        new: CameraView,
        live: Option<(u32, u32)>,
    ) -> Result<Self, Misfit> {
        let unturned = if stats.view.quarter_turns() % 2 == 1 {
            (from.1, from.0)
        } else {
            from
        };
        let cut = stats
            .view
            .crop
            .filter(|&[l, t, r, b]| l < r && t < b && (r - l, b - t) == unturned);
        let old = CameraView {
            crop: cut,
            ..stats.view
        };
        let (raw, known) = match cut {
            None => (unturned, true),
            Some(cut) => {
                if let Some(raw) = whole(cut, stats.raw_size, live) {
                    (raw, true)
                } else {
                    // Large enough for both cuts: neither says how far the picture goes on.
                    let [_, _, r, b] = new.crop.ok_or(Misfit::BarsBack)?;
                    ((r.max(cut[2]), b.max(cut[3])), false)
                }
            }
        };
        if from.0 == 0 || from.1 == 0 {
            return Err(Misfit::OtherPicture);
        }
        // A cut made in a larger picture than the scan's says the camera sends another now.
        if let (true, Some([_, _, r, b])) = (known, new.crop) {
            if (r > raw.0 || b > raw.1) && live.is_some_and(|l| l != raw) {
                return Err(Misfit::OtherPicture);
            }
        }
        Ok(Self {
            raw,
            known,
            old,
            new,
            from,
            to: new.size(raw),
        })
    }

    /// The scan's pixel shown at `(x, y)` of the new picture, as its place in a row of them all;
    /// `None` where the scan's picture had been cut.
    fn pixel(&self, x: u32, y: u32) -> Option<usize> {
        let (rx, ry) = self.new.to_raw(self.raw, x, y);
        let (ox, oy) = self.old.from_raw(self.raw, rx, ry)?;
        (ox < self.from.0 && oy < self.from.1)
            .then(|| oy as usize * self.from.0 as usize + ox as usize)
    }

    /// [`Step::pixel`] by its column and row.
    pub fn old_pixel(&self, x: u32, y: u32) -> Option<(u32, u32)> {
        if x >= self.to.0 || y >= self.to.1 {
            return None;
        }
        let i = self.pixel(x, y)?;
        let across = self.from.0 as usize;
        Some(((i % across) as u32, (i / across) as u32))
    }

    /// Where a point of the scan's picture is in the new one, which may be outside it.
    fn there(&self, p: Vec2) -> Vec2 {
        self.new
            .point_from_raw(self.raw, self.old.point_to_raw(self.raw, p))
    }

    /// Where a point of the new picture is in the scan's.
    pub fn back(&self, p: Vec2) -> Vec2 {
        self.old
            .point_from_raw(self.raw, self.new.point_to_raw(self.raw, p))
    }

    /// Whether the new picture has the point.
    fn shows(&self, p: Vec2) -> bool {
        let (w, h) = (f64::from(self.to.0), f64::from(self.to.1));
        p.x >= 0.0 && p.y >= 0.0 && p.x <= w && p.y <= h
    }

    /// [`Step::back`] as a matrix: put before anything that starts from the scan's pixels, it
    /// starts from the new picture's.
    pub fn back_matrix(&self) -> Mat3 {
        let at = |x: f64, y: f64| self.back(Vec2::new(x, y));
        let (o, x, y) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0));
        Mat3([
            x.x - o.x,
            y.x - o.x,
            o.x,
            x.y - o.y,
            y.y - o.y,
            o.y,
            0.0,
            0.0,
            1.0,
        ])
    }

    fn gray(&self, g: &Gray) -> Gray {
        Gray::from_fn(self.to.0, self.to.1, |x, y| {
            self.pixel(x, y)
                .and_then(|i| g.data.get(i))
                .copied()
                .unwrap_or(0)
        })
    }

    /// `img` turned, with `none` where the scan's picture had been cut; one that is not the
    /// scan's size is `None`.
    fn rgba(&self, img: &Rgba, none: [u8; 4]) -> Option<Rgba> {
        if (img.width, img.height) != self.from {
            return None;
        }
        Some(Rgba::from_fn(self.to.0, self.to.1, |x, y| {
            self.pixel(x, y)
                .and_then(|i| img.data.get(i * 4..i * 4 + 4))
                .map_or(none, |p| [p[0], p[1], p[2], p[3]])
        }))
    }

    /// A box of the scan's picture (left, top, right, bottom) in the new one; `None` when
    /// nothing of it is shown.
    fn bounds(&self, [l, t, r, b]: [u32; 4]) -> Option<[u32; 4]> {
        let corner = |x: u32, y: u32| self.there(Vec2::new(f64::from(x), f64::from(y)));
        let (p, q) = (corner(l, t), corner(r, b));
        let along = |a: f64, b: f64, side: u32| {
            let on = |v: f64| v.round().clamp(0.0, f64::from(side)) as u32;
            (on(a.min(b)), on(a.max(b)))
        };
        let ((l, r), (t, b)) = (along(p.x, q.x, self.to.0), along(p.y, q.y, self.to.1));
        (l < r && t < b).then_some([l, t, r, b])
    }

    fn corr(&self, corr: &Correspondence) -> Correspondence {
        let count = self.to.0 as usize * self.to.1 as usize;
        let mut out = Correspondence {
            cam_w: self.to.0,
            cam_h: self.to.1,
            proj_w: corr.proj_w,
            proj_h: corr.proj_h,
            proj: vec![[f32::NAN, f32::NAN]; count],
            confidence: vec![0; count],
            band: Vec::new(),
        };
        if !corr.band.is_empty() {
            out.band = vec![0; count];
        }
        for y in 0..self.to.1 {
            for x in 0..self.to.0 {
                let Some(from) = self.pixel(x, y).filter(|i| *i < corr.proj.len()) else {
                    continue;
                };
                let i = y as usize * self.to.0 as usize + x as usize;
                out.proj[i] = corr.proj[from];
                out.confidence[i] = corr.confidence.get(from).copied().unwrap_or(0);
                if let (Some(to), Some(band)) = (out.band.get_mut(i), corr.band.get(from)) {
                    *to = *band;
                }
            }
        }
        out
    }

    /// The way back from the projector: the same readings, each at its point of the new
    /// picture. Worked out again it would differ a little, for the neighbours it is smoothed
    /// with are taken in another order.
    fn map(&self, map: &ProjectorMap) -> ProjectorMap {
        let mut out = map.clone();
        for (i, cam) in out.cam.iter_mut().enumerate() {
            if !cam[0].is_finite() {
                continue;
            }
            let p = self.there(Vec2::new(f64::from(cam[0]), f64::from(cam[1])));
            if self.shows(p) {
                *cam = [p.x as f32, p.y as f32];
                continue;
            }
            *cam = [f32::NAN, f32::NAN];
            for flags in [&mut out.filled, &mut out.guessed] {
                if let Some(flag) = flags.get_mut(i) {
                    *flag = false;
                }
            }
        }
        out
    }

    /// The lens bends the picture round the same spot of the glass, wherever that is in the
    /// picture now, and the rule between the camera and the projector starts from its pixels.
    #[allow(clippy::large_types_passed_by_value)]
    fn lens(&self, lens: LensInfo) -> LensInfo {
        let middle = self.there(Vec2::new(lens.cx, lens.cy));
        let back = self.back_matrix();
        LensInfo {
            cx: middle.x,
            cy: middle.y,
            rule: lens.rule.map(|rule| lumap_vision::homography::TwoViewRule {
                f: Mat3(rule.f).mul(&back).0,
                s: Mat3(rule.s).mul(&back).0,
                ..rule
            }),
            ..lens
        }
    }

    fn stats(&self, old: &ScanInfo, map: &ProjectorMap) -> ScanInfo {
        let mut stats = old.clone();
        stats.view = self.new;
        stats.camera_size = self.to;
        if self.known {
            stats.raw_size = Some(self.raw);
        }
        stats.coverage = map.coverage();
        stats.lens = old.lens.map(|l| self.lens(l));
        stats.troubles.retain_mut(|t| {
            let [l, top, w, h] = t.area;
            if w == 0 || h == 0 {
                return true;
            }
            let area = self.bounds([l, top, l.saturating_add(w), top.saturating_add(h)]);
            if let Some([l, top, r, b]) = area {
                t.area = [l, top, r - l, b - top];
            }
            // Cut off: nothing of it is in the picture any more.
            area.is_some()
        });
        stats.guards.retain_mut(|g| {
            let p = self.there(Vec2::new(g.cam[0], g.cam[1]));
            g.cam = [p.x, p.y];
            self.shows(p)
        });
        stats
    }

    /// The same wall: each cell of the new picture is what the old one showed at its middle.
    fn wall(&self, wall: &Wall, lens: Option<lumap_vision::lens::LensDistortion>) -> Option<Wall> {
        let step = wall.step.max(1);
        let size = (
            self.to.0.div_ceil(step) as usize,
            self.to.1.div_ceil(step) as usize,
        );
        let middle = |i: usize| {
            let at = |k: usize, side: u32| {
                let (from, side) = (k as f64 * f64::from(step), f64::from(side));
                f64::midpoint(from, (from + f64::from(step)).min(side))
            };
            self.back(Vec2::new(
                at(i % size.0, self.to.0),
                at(i / size.0, self.to.1),
            ))
        };
        let was = |i: usize| {
            let (x, y) = pixel_at(middle(i), self.from.0, self.from.1)?;
            Some((y / step) as usize * wall.size.0 + (x / step) as usize)
        };
        let cells = 0..size.0 * size.1;
        Some(Wall {
            map: Homography::from_matrix(wall.map.matrix().mul(&self.back_matrix())).ok()?,
            lens,
            step,
            size,
            cells: cells
                .clone()
                .map(|i| {
                    was(i)
                        .and_then(|j| wall.cells.get(j).copied())
                        .unwrap_or(Cell::Unread)
                })
                .collect(),
            off: cells
                .map(|i| was(i).and_then(|j| wall.off.get(j).copied().flatten()))
                .collect(),
        })
    }

    /// A small picture of the scan's, turned at its own size.
    fn small(&self, img: &Rgba) -> Rgba {
        let scale = f64::from(img.width) / f64::from(self.from.0.max(1));
        let side = |s: u32| (f64::from(s) * scale).round().max(1.0) as u32;
        Rgba::from_fn(side(self.to.0), side(self.to.1), |x, y| {
            let at = |v: u32| (f64::from(v) + 0.5) / scale;
            let p = self.back(Vec2::new(at(x), at(y)));
            if pixel_at(p, self.from.0, self.from.1).is_none() {
                return [0, 0, 0, 255];
            }
            let (x, y) = pixel_near(p.scale(scale), img.width, img.height);
            img.get(x, y)
        })
    }

    /// The room's planes start from camera pixels; all else in it is the projector's. A plane
    /// never fitted says nothing of the camera.
    fn planes(&self, mut model: RoomModel) -> RoomModel {
        let back = self.back_matrix();
        for plane in &mut model.plane {
            if plane.readings > 0 {
                plane.map = Mat3(plane.map).mul(&back).normalised().0;
            }
        }
        model
    }

    /// `scan`, all of it, in the new picture.
    fn scan(&self, scan: &ScanData) -> ScanData {
        let corr = self.corr(&scan.corr);
        let map = self.map(&scan.map);
        let stats = self.stats(&scan.stats, &map);
        let lens = stats
            .lens
            .map(LensInfo::to_lens)
            .filter(|l| !l.is_identity());
        let relief = stats
            .lens
            .and_then(|l| l.rule)
            .map(|rule| ReliefMap::from_corr(&corr, lens.as_ref(), rule));
        let (white, black) = (self.gray(&scan.white), self.gray(&scan.black));
        // The box counts its last column and row in.
        let lit = scan
            .lit
            .and_then(|[l, t, r, b]| self.bounds([l, t, r + 1, b + 1]))
            .map(|[l, t, r, b]| [l, t, r - 1, b - 1]);
        let light = scan
            .light
            .remap(self.from, self.to, |x, y| self.pixel(x, y));
        let unreached = light.unreached(&white, &black, lit);
        let share = |p: Vec2, (w, h): (u32, u32)| Vec2::new(p.x / f64::from(w), p.y / f64::from(h));
        let mut features = scan.features.clone();
        for f in &mut features {
            for p in &mut f.seen {
                let (w, h) = (f64::from(self.from.0), f64::from(self.from.1));
                let q = share(self.there(Vec2::new(p.x * w, p.y * h)), self.to);
                *p = Vec2::new(q.x.clamp(0.0, 1.0), q.y.clamp(0.0, 1.0));
            }
        }
        let room = OnceLock::new();
        if let Some(lock) = scan.room.get() {
            let state = lock.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = room.set(Mutex::new(RoomState {
                model: self.planes(state.model.clone()),
                notice: state.notice.clone(),
            }));
        }
        ScanData {
            projector: scan.projector.clone(),
            folder: scan.folder.clone(),
            photo: scan.photo.clone(),
            edges: scan.edges.clone(),
            found: scan.found.clone(),
            found_first: scan.found_first,
            found_nothing: scan.found_nothing.clone(),
            stretch: scan.stretch.clone(),
            snap: scan.snap.clone(),
            wall: scan.wall.as_ref().and_then(|w| self.wall(w, lens)),
            relief,
            steps: lumap_vision::depth::steps(&corr),
            sharp: self
                .rgba(&scan.sharp, [lumap_vision::focus::UNKNOWN; 4])
                .unwrap_or_else(|| Rgba::new(0, 0)),
            light,
            lit,
            features,
            unreached,
            creases: Vec::new(),
            plane_corners: Vec::new(),
            metric_depth: scan.metric_depth.clone(),
            metric_analysis: scan.metric_analysis.clone(),
            views: scan.views.clone(),
            gives_back: scan.gives_back.clone(),
            camera_preview: scan
                .camera_preview
                .as_ref()
                .map(|img| Arc::new(self.small(img))),
            optics_cache: OnceLock::new(),
            shared_eyes: super::eyes::SharedEyes::default(),
            merged_cache: Mutex::new(None),
            room3d_job: super::room3d::RoomJob::default(),
            room,
            corr,
            map,
            white,
            black,
            stats,
        }
    }
}

/// How large the whole picture was that `cut` was cut from: as noted at the scan, or what the
/// camera sends now when the cut leaves as much on either side of it, as a phone's black bars
/// do.
fn whole(cut: [u32; 4], noted: Option<(u32, u32)>, live: Option<(u32, u32)>) -> Option<(u32, u32)> {
    let [l, t, r, b] = cut;
    let even = |before: u32, after: u32, side: u32| before.abs_diff(after) <= side / 50 + 4;
    noted.filter(|(w, h)| r <= *w && b <= *h).or_else(|| {
        live.filter(|(w, h)| r <= *w && b <= *h && even(l, w - r, *w) && even(t, h - b, *h))
    })
}

fn side_step(side: &AuxScanView, view: CameraView) -> Result<Step, Misfit> {
    Step::between(&side.stats, (side.corr.cam_w, side.corr.cam_h), view, None)
}

/// An extra camera's view of a scan with that camera's picture set upright as `view`.
fn turn_side(side: &AuxScanView, view: CameraView) -> Result<AuxScanView, Misfit> {
    let step = side_step(side, view)?;
    let map = step.map(&side.map);
    Ok(AuxScanView {
        camera_id: side.camera_id.clone(),
        camera_name: side.camera_name.clone(),
        role: side.role,
        corr: step.corr(&side.corr),
        white: step.gray(&side.white),
        black: step.gray(&side.black),
        stats: step.stats(&side.stats, &map),
        map,
        lag_ms: side.lag_ms,
    })
}

/// Whether [`follow`] can turn `scan` as `wanted`.
pub(super) fn can_follow(scan: &ScanData, wanted: &Wanted) -> Result<(), Misfit> {
    let size = (scan.corr.cam_w, scan.corr.cam_h);
    Step::between(&scan.stats, size, wanted.main, wanted.raw).map(|_| ())
}

/// `scan` seen the way the show wants its cameras' pictures, or why it cannot be.
pub(super) fn follow(scan: &ScanData, wanted: &Wanted) -> Result<ScanData, Misfit> {
    let size = (scan.corr.cam_w, scan.corr.cam_h);
    let mut data = Step::between(&scan.stats, size, wanted.main, wanted.raw)?.scan(scan);
    for (id, side) in &mut data.views {
        let Some(view) = wanted.sides.get(id).filter(|v| **v != side.stats.view) else {
            continue;
        };
        if let Ok(turned) = turn_side(side, *view) {
            *side = turned;
        }
    }
    Ok(data)
}

/// `scan` with the main camera's picture set upright as `view`: moved there pixel for pixel,
/// with everything a person said of it. The extra cameras' views stay as they are.
///
/// # Errors
/// Says why the scan does not show all that `view` does.
pub fn reorient_scan(scan: &ScanData, view: CameraView) -> Result<ScanData, String> {
    let wanted = Wanted {
        main: view,
        ..Wanted::default()
    };
    follow(scan, &wanted).map_err(|why| why.told().to_string())
}

/// `scan` as it is when its picture is set upright as `view` already, else turned to it. `None`
/// when it cannot be.
pub(crate) fn seen_as(scan: &Arc<ScanData>, view: CameraView) -> Option<Arc<ScanData>> {
    if scan.stats.view == view {
        return Some(Arc::clone(scan));
    }
    reorient_scan(scan, view).ok().map(Arc::new)
}

/// Whether [`reorient_scan`] can turn `scan` to `view`.
pub(crate) fn can_be_seen_as(scan: &ScanData, view: CameraView) -> bool {
    let wanted = Wanted {
        main: view,
        ..Wanted::default()
    };
    can_follow(scan, &wanted).is_ok()
}

impl ScanData {
    /// The way from the files in the scan's folder to this scan: `None` when they are set
    /// upright the same way, or do not say.
    fn way_from_files(&self) -> Option<Step> {
        let text = std::fs::read_to_string(self.folder.join("scan.toml")).ok()?;
        let kept: ScanInfo = toml::from_str(&text).ok()?;
        if kept.view == self.stats.view {
            return None;
        }
        Step::between(
            &kept,
            kept.camera_size,
            self.stats.view,
            self.stats.raw_size,
        )
        .ok()
    }

    /// The scan's colour photo (`camera.png`), set upright as the scan is.
    pub(crate) fn camera_rgba(&self) -> Result<Rgba, String> {
        let kept = load_rgba(&self.folder.join("camera.png"))?;
        let turned = self
            .way_from_files()
            .and_then(|step| step.rgba(&kept, [0, 0, 0, 255]));
        Ok(turned.unwrap_or(kept))
    }

    /// `model`, this scan's room, as the scan's folder keeps it: its planes start from the
    /// camera pixels of the files beside it.
    pub(super) fn room_as_kept(&self, model: RoomModel) -> RoomModel {
        let Some(step) = self.way_from_files() else {
            return model;
        };
        let back = Step {
            old: step.new,
            new: step.old,
            from: step.to,
            to: step.from,
            ..step
        };
        back.planes(model)
    }

    /// Notes how the camera's picture was set upright while the scan was taken, and how large
    /// the camera's own picture was. A scan built after the camera was turned was still taken
    /// before.
    pub(crate) fn taken_through(&mut self, view: CameraView, raw_size: Option<(u32, u32)>) {
        self.stats.view = view;
        self.stats.raw_size = raw_size;
    }
}

#[cfg(test)]
#[path = "reorient_tests.rs"]
mod tests;
