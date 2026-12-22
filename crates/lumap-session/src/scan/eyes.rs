//! Which camera a scan knows: only a camera with a map of its own from the scan, made the way
//! its picture is turned now, may say where on the wall something is. Every other camera's
//! picture says nothing about the wall, whatever its size, so nothing live puts a dot, a pen or
//! a shadow there by it.

use super::data::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::expect::ScanView;
use lumap_vision::Gray;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// What one camera knows of one projector from the scan.
#[derive(Clone, Copy)]
pub struct Eye<'a> {
    /// Its pixels to the projector's.
    pub corr: &'a Correspondence,
    /// The projector's pixels to its own.
    pub map: &'a ProjectorMap,
    /// What it saw of the room with the projector white.
    pub white: &'a Gray,
    /// The same with the projector black.
    pub black: &'a Gray,
    /// True for the camera the scan itself is made through.
    pub main: bool,
}

impl Eye<'_> {
    /// Where on the projector the point `at` of this camera's picture (`size` pixels) is,
    /// across and down from 0 to 1. `None` where the scan read nothing, and in a picture of
    /// another shape than the scan's, which shows another part of the room.
    #[must_use]
    pub fn see(&self, at: Vec2, size: (u32, u32)) -> Option<Vec2> {
        let corr = self.corr;
        if size.0 == 0 || size.1 == 0 || corr.cam_w == 0 || corr.cam_h == 0 {
            return None;
        }
        let x = f64::from(corr.cam_w) / f64::from(size.0);
        let y = f64::from(corr.cam_h) / f64::from(size.1);
        if (x / y - 1.0).abs() > 0.02 {
            return None;
        }
        let lit = corr.sample(Vec2::new(at.x * x, at.y * y))?;
        Some(Vec2::new(
            lit.x / f64::from(corr.proj_w.max(1)),
            lit.y / f64::from(corr.proj_h.max(1)),
        ))
    }
}

/// The views of a scan that are out with somebody, by camera (see [`ScanData::share_eye`]).
/// It only remembers them: a view goes when the last one who holds it lets it go, so a scan
/// kept for an undo, or one no camera watches, takes no more memory than itself.
#[derive(Debug, Default)]
pub(super) struct SharedEyes(Mutex<HashMap<String, SharedEye>>);

#[derive(Debug)]
struct SharedEye {
    corr: Weak<Correspondence>,
    white: Weak<Gray>,
    black: Weak<Gray>,
}

/// Whether the camera a scan wrote down as `saved` is the one the hub opens by `key`. An
/// action camera's key also says which Wi-Fi adapter it is reached through, which an older
/// scan, and a second camera's, left out.
pub(super) fn is_camera(saved: &str, key: &str) -> bool {
    let plain = |name: &str| {
        let name = name.strip_prefix("actioncam://").unwrap_or(name);
        let name = name.split_once('?').map_or(name, |(address, _)| address);
        name.strip_suffix(":8080").unwrap_or(name).to_string()
    };
    if key.starts_with("actioncam://") {
        plain(saved) == plain(key)
    } else {
        saved == key
    }
}

impl ScanData {
    /// What the camera the hub opens by `camera` knows of this projector, or `None` when this
    /// scan holds no map of its own for it. A scan that never wrote its camera down, or a
    /// picture whose camera is not known (`camera` empty), is taken to be the scan's.
    #[must_use]
    pub fn eye(&self, camera: &str) -> Option<Eye<'_>> {
        let own = &self.stats.camera;
        if own.is_empty() || camera.is_empty() || is_camera(own, camera) {
            return Some(Eye {
                corr: &self.corr,
                map: &self.map,
                white: &self.white,
                black: &self.black,
                main: true,
            });
        }
        // The store takes care of the scan's own camera being turned; a second camera turned
        // since the scan has no map any more until the next one.
        let now = lumap_sources::live_input::camera::view_of(camera);
        self.views
            .values()
            .find(|v| is_camera(&v.stats.camera, camera) && v.stats.view == now)
            .map(|v| Eye {
                corr: &v.corr,
                map: &v.map,
                white: &v.white,
                black: &v.black,
                main: false,
            })
    }

    /// What [`Self::eye`] gives, to hold on to: for the camera's worker, which reads it on a
    /// thread of its own. The pictures and the map are copied when nobody holds them yet, and
    /// everybody who asks while somebody does gets those same ones, so asking many times a
    /// second costs nothing. Whoever compares them by address sees one scan as one scan.
    #[must_use]
    pub fn share_eye(&self, camera: &str) -> Option<ScanView> {
        let eye = self.eye(camera)?;
        let mut out = self
            .shared_eyes
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let held = out.get(camera).and_then(|e| {
            Some(ScanView {
                corr: e.corr.upgrade()?,
                white: e.white.upgrade()?,
                black: e.black.upgrade()?,
            })
        });
        if held.is_some() {
            return held;
        }
        let view = ScanView {
            corr: Arc::new(eye.corr.clone()),
            white: Arc::new(eye.white.clone()),
            black: Arc::new(eye.black.clone()),
        };
        out.insert(
            camera.to_string(),
            SharedEye {
                corr: Arc::downgrade(&view.corr),
                white: Arc::downgrade(&view.white),
                black: Arc::downgrade(&view.black),
            },
        );
        Some(view)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::scan::leaning_scan;
    use crate::scan::multicam::AuxScanView;
    use lumap_core::camview::CameraView;
    use lumap_core::project::CameraRole;

    const SIDE: &str = "Side camera (eyes test)";

    fn scan() -> ScanData {
        let mut scan = leaning_scan("wall");
        let side = leaning_scan("wall");
        let mut stats = side.stats.clone();
        stats.camera = SIDE.into();
        scan.views.insert(
            "side".into(),
            AuxScanView {
                camera_id: "side".into(),
                camera_name: "Side".into(),
                role: CameraRole::SecondView,
                corr: side.corr.clone(),
                map: side.map.clone(),
                white: side.white.clone(),
                black: side.black.clone(),
                stats,
                lag_ms: 0,
            },
        );
        scan
    }

    #[test]
    fn only_a_camera_with_its_own_map_knows_the_wall() {
        let scan = scan();
        assert!(scan.eye("cam").unwrap().main);
        assert!(scan.eye("").unwrap().main, "not known which camera it is");
        assert!(!scan.eye(SIDE).unwrap().main);
        assert!(scan.eye("Another webcam").is_none());
        // Turned after the scan: its map is of the picture as it was.
        lumap_sources::live_input::camera::set_view(
            SIDE,
            CameraView {
                turn: 180,
                ..CameraView::default()
            },
        );
        assert!(scan.eye(SIDE).is_none());
        lumap_sources::live_input::camera::set_view(SIDE, CameraView::default());
        assert!(scan.eye(SIDE).is_some());
    }

    #[test]
    fn a_shared_eye_is_copied_once_while_somebody_holds_it() {
        // A name of its own: the test above turns the other one's picture for a moment.
        let side_camera = "Side camera (share test)";
        let mut scan = scan();
        scan.views.get_mut("side").unwrap().stats.camera = side_camera.into();
        let first = scan.share_eye("cam").unwrap();
        let again = scan.share_eye("cam").unwrap();
        assert!(Arc::ptr_eq(&first.corr, &again.corr));
        assert!(Arc::ptr_eq(&first.white, &again.white));
        assert!(Arc::ptr_eq(&first.black, &again.black));
        assert_eq!(first.white.data, scan.white.data);
        assert_eq!(first.black.data, scan.black.data);
        assert_eq!(first.corr.confidence, scan.corr.confidence);
        // Another camera has pictures of its own, and one the scan does not know has none.
        let side = scan.share_eye(side_camera).unwrap();
        assert!(!Arc::ptr_eq(&first.white, &side.white));
        assert!(scan.share_eye("Another webcam").is_none());
        // Nobody holds them any more: the scan keeps no second copy alive.
        let gone = Arc::downgrade(&first.white);
        drop((first, again));
        assert!(gone.upgrade().is_none());
        assert_eq!(scan.share_eye("cam").unwrap().white.data, scan.white.data);
    }

    #[test]
    fn an_action_camera_is_known_with_and_without_its_adapter() {
        let key = "actioncam://192.168.100.1:8080?adapter=Wi-Fi 2";
        for saved in ["192.168.100.1", "actioncam://192.168.100.1:8080", key] {
            assert!(is_camera(saved, key), "{saved}");
        }
        assert!(!is_camera("192.168.100.7", key));
        assert!(!is_camera("Phone", key));
        assert!(!is_camera("Phone", "Phone 2"));
    }

    #[test]
    fn a_picture_of_another_shape_places_nothing() {
        let scan = scan();
        let eye = scan.eye("cam").unwrap();
        let middle = eye.see(Vec2::new(80.0, 45.0), (160, 90)).unwrap();
        let twice = eye.see(Vec2::new(160.0, 90.0), (320, 180)).unwrap();
        assert!((middle.x - twice.x).abs() < 1e-9 && (middle.y - twice.y).abs() < 1e-9);
        assert_eq!(eye.see(Vec2::new(45.0, 80.0), (90, 160)), None);
        assert_eq!(eye.see(Vec2::new(1.0, 1.0), (0, 0)), None);
    }
}
