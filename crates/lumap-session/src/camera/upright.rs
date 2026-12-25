//! Setting the camera's picture upright: turning it a quarter at a time, cutting off the black
//! bars a phone on its side sends, and telling from a scan which way is up.
//!
//! The view itself is kept in the show (`project.camera.view`) and applied where camera
//! pictures enter lumap ([`lumap_sources::live_input::camera::set_view`]). A scan is made in the
//! upright picture and turned along when the view changes (see `scan::reorient`).

use super::CameraHub;
use crate::scan::Misfit;
pub use lumap_core::camview::CameraView;
use lumap_core::game::ControllerLocation;
use lumap_core::geom::Vec2;
use lumap_sources::live_input::camera::{bars, Bars};
use lumap_vision::correspondence::ProjectorMap;
use std::time::Instant;

/// `view` with its crop measured again: the room between the bars `found`, all of the picture
/// when there are none, and the crop it had when the picture was too dark to tell.
pub fn measured(view: CameraView, found: Bars) -> CameraView {
    match found {
        Bars::Unknown => view,
        Bars::None => CameraView { crop: None, ..view },
        Bars::Room(room) => CameraView {
            crop: Some(room),
            ..view
        },
    }
}

/// `view` turned `degrees` further clockwise, with its bars measured again on `device`'s
/// newest picture as the camera sent it.
pub fn turned(
    hub: &mut CameraHub,
    device: &str,
    now: Instant,
    view: CameraView,
    degrees: i32,
) -> CameraView {
    measured(view.turned(degrees), raw_bars(hub, device, now))
}

/// The black bars around the room in `device`'s newest picture.
pub fn raw_bars(hub: &mut CameraHub, device: &str, now: Instant) -> Bars {
    hub.ensure(device, now)
        .and_then(|s| s.raw())
        .map_or(Bars::Unknown, |f| bars(&f))
}

/// Which way a projector's "down" points in the camera's picture: the camera step from each
/// projector pixel to the one below it, added up over a grid across the projector.
pub fn down(map: &ProjectorMap) -> Vec2 {
    let (w, h) = (map.proj_w, map.proj_h);
    let step = (h / 8).max(1);
    let across = (w / 8).max(1);
    let mut sum = Vec2::default();
    for y in (0..h.saturating_sub(step)).step_by(step as usize) {
        for x in (across / 2..w).step_by(across as usize) {
            if let (Some(a), Some(b)) = (map.get(x, y), map.get(x, y + step)) {
                sum = sum + (b - a);
            }
        }
    }
    sum
}

/// The view that would set the room upright, judged from the projectors' scans (each made in
/// the picture `view` makes): `None` when the room already is, there is no scan, or the scans
/// do not clearly say. Projectors hang upright, so their "down" is the room's.
pub fn suggestion<'a>(
    maps: impl IntoIterator<Item = &'a ProjectorMap>,
    view: CameraView,
) -> Option<CameraView> {
    let total = maps
        .into_iter()
        .map(down)
        .fold(Vec2::default(), |a, d| a + d);
    view.upright(total)
}

impl crate::state::Editor {
    /// Sets `project.camera.view` to `view` in one undo step, with everything the show keeps in
    /// the camera's picture moved along: its zones and where its controllers were seen. The
    /// scans follow by themselves. `raw_size` is the size of the picture the camera sends.
    pub fn set_camera_view(&mut self, view: CameraView, raw_size: Option<(u32, u32)>) {
        if view == self.project.camera.view {
            return;
        }
        if let Some(raw) = raw_size {
            self.scans.note_raw_size(raw);
        }
        self.edit(move |p| {
            let prev = p.camera.view;
            for zone in &mut p.camera.zones {
                for pt in &mut zone.points {
                    *pt = prev.remap_norm(view, *pt, raw_size);
                }
            }
            for place in p.game.places_mut() {
                turn_place(place, |pt| prev.remap_norm(view, pt, raw_size));
            }
            p.camera.view = view;
        });
    }
}

impl crate::state::Editor {
    /// Cuts the camera's black bars as they were when the room was scanned, in one undo step,
    /// so that a scan that waits for them is used again. Returns whether there was one.
    pub fn cut_bars_again(&mut self) -> bool {
        let cut = self.project.outputs.iter().find_map(|o| {
            (self.scans.unfit(&o.id) == Some(Misfit::BarsBack))
                .then(|| self.scans.as_taken(&o.id)?.stats.view.crop)?
        });
        let Some(cut) = cut else {
            return false;
        };
        let view = CameraView {
            crop: Some(cut),
            ..self.project.camera.view
        };
        self.set_camera_view(view, self.scans.raw_size());
        self.status = "The black bars are cut again, and the scan fits.".into();
        true
    }
}

/// Moves where the camera saw a controller. One put by hand with no scan has the projector's
/// place copied there, which no camera saw; one no projector reaches stands on the stage where
/// the camera saw it.
#[allow(clippy::float_cmp)] // Copied or not: the very same numbers.
fn turn_place(place: &mut ControllerLocation, turned: impl Fn(Vec2) -> Vec2) {
    let was = place.camera_pos;
    if place.by_hand && place.projector_pos == Some(was) {
        return;
    }
    let now = turned(Vec2::new(was[0], was[1]));
    place.camera_pos = [now.x, now.y];
    if place.projector.is_none() && place.stage_pos == was {
        place.stage_pos = place.camera_pos;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::correspondence::Correspondence;

    /// A scan by a phone on its side: the room's top is the picture's left edge. A 16 by 8
    /// projector seen by an 8 by 16 camera.
    fn sideways() -> ProjectorMap {
        let (cw, ch) = (8u32, 16u32);
        let mut proj = Vec::new();
        for cy in 0..ch {
            for cx in 0..cw {
                // Up the room is left in the picture; right in the room is up in the picture.
                proj.push([(15 - cy) as f32 + 0.5, cx as f32 + 0.5]);
            }
        }
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 16,
            proj_h: 8,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        }
        .invert()
    }

    #[test]
    fn a_scan_by_a_phone_on_its_side_says_turn_it_a_quarter_clockwise() {
        let map = sideways();
        let d = down(&map);
        assert!(
            d.x > 0.0 && d.x > d.y.abs() * 3.0,
            "down is the picture's right: {d:?}"
        );
        let plain = CameraView::default();
        let next = suggestion([&map], plain).unwrap();
        assert_eq!(next.degrees(), 90);
        // Mirrored, the same scan asks for the opposite turn underneath the flip.
        let mirrored = CameraView {
            mirror: true,
            ..plain
        };
        assert_eq!(suggestion([&map], mirrored).unwrap().degrees(), 270);
        // No scans: nothing to say.
        assert_eq!(suggestion([], plain), None);
    }

    #[test]
    fn an_upright_scan_suggests_nothing() {
        let (w, h) = (16u32, 8u32);
        let mut proj = Vec::new();
        for y in 0..h {
            for x in 0..w {
                proj.push([x as f32 + 0.5, y as f32 + 0.5]);
            }
        }
        let map = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        }
        .invert();
        assert_eq!(suggestion([&map], CameraView::default()), None);
    }

    #[test]
    fn measuring_keeps_the_crop_when_it_cannot_tell() {
        let v = CameraView {
            turn: 90,
            mirror: false,
            crop: Some([1, 0, 5, 4]),
        };
        assert_eq!(measured(v, Bars::Unknown), v);
        assert_eq!(measured(v, Bars::None).crop, None);
        assert_eq!(
            measured(v, Bars::Room([2, 0, 6, 4])).crop,
            Some([2, 0, 6, 4])
        );
    }
}
