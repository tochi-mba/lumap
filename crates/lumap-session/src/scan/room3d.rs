//! The room in three dimensions, from two scans of one projector made from different places:
//! two cameras that scanned together, or one camera carried to two walkaround spots.
//!
//! Finding where the cameras stood takes seconds, so it runs on a thread once and whoever asks
//! meanwhile is told it is being worked out. What it gives has no scale: a scan measures angles
//! only (see [`lumap_vision::stereo_pose`]), and lumap says so instead of making one up.

use super::ScanData;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::lens::{self, LensDistortion};
use lumap_vision::stereo_pose::{self, NotKnown, Seen, StereoRoom};
use std::sync::{Arc, OnceLock};

/// What is known of the room's depth.
#[derive(Debug, Clone, PartialEq)]
pub enum Room3d {
    /// Only one place saw the room so far.
    OneView,
    /// Being worked out.
    Working,
    /// Known, up to its scale.
    Known(Arc<StereoRoom>),
    /// Two places saw it, and their scans do not say.
    NotKnown(NotKnown),
}

impl Room3d {
    /// What to say about it, in a sentence or two.
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            Self::OneView => "Drawn flat: depth needs the wall scanned from two places.".into(),
            Self::Working => "Working out how far things stand off the wall...".into(),
            Self::Known(_) => "Depth comes from two scans. It is to scale with the picture's \
                               width; lumap cannot tell metres from a scan."
                .into(),
            Self::NotKnown(why) => {
                let said = format!("Drawn flat: {}.", why.says());
                match why {
                    // No per cent: a projector that moved a little can slip through, and then
                    // the lens is further off than its error says.
                    NotKnown::SameSpot(Some(_)) => format!(
                        "{said} The two scans also show how wide this camera sees, if it made \
                         both and the projector and the zoom did not change."
                    ),
                    _ => said,
                }
            }
        }
    }
}

/// A room being worked out on a thread, or done. Not started by default.
#[derive(Debug, Default)]
pub struct RoomJob(OnceLock<Arc<OnceLock<Result<Arc<StereoRoom>, NotKnown>>>>);

impl RoomJob {
    /// Starts `work` on a thread.
    pub fn start(work: impl FnOnce() -> Result<StereoRoom, NotKnown> + Send + 'static) -> Self {
        let job = Self::default();
        job.begin(work);
        job
    }

    /// Starts `work` unless something was started before.
    fn begin(&self, work: impl FnOnce() -> Result<StereoRoom, NotKnown> + Send + 'static) {
        self.0.get_or_init(|| {
            let done = Arc::new(OnceLock::new());
            let theirs = Arc::clone(&done);
            let started = std::thread::Builder::new()
                .name("lumap-room3d".into())
                .spawn(move || {
                    let _ = theirs.set(work().map(Arc::new));
                });
            if let Err(e) = started {
                log::warn!("the room's depth cannot be worked out: {e}");
                let _ = done.set(Err(NotKnown::Unsure));
            }
            done
        });
    }

    /// What is known by now; never waits.
    #[must_use]
    pub fn answer(&self) -> Room3d {
        match self.0.get().map(|done| done.get()) {
            None => Room3d::OneView,
            Some(None) => Room3d::Working,
            Some(Some(Ok(room))) => Room3d::Known(Arc::clone(room)),
            Some(Some(Err(why))) => Room3d::NotKnown(*why),
        }
    }
}

/// The room two maps of one projector show, both made by the one camera that was carried from
/// spot to spot: where it hardly moved, what they say of its lens instead. Takes seconds.
pub fn from_maps(a: &Correspondence, b: &Correspondence) -> Result<StereoRoom, NotKnown> {
    let bend = |c: &Correspondence| -> Option<LensDistortion> {
        lens::fit_from_scan(c)
            .map(|f| f.lens)
            .filter(|l| !l.is_identity())
    };
    let (map_a, map_b) = (a.invert(), b.invert());
    let (a, b) = (
        Seen {
            corr: a,
            map: &map_a,
            lens: bend(a),
        },
        Seen {
            corr: b,
            map: &map_b,
            lens: bend(b),
        },
    );
    match stereo_pose::room(&a, &b) {
        Err(NotKnown::SameSpot(_)) => {
            Err(NotKnown::SameSpot(stereo_pose::same_camera(&a, &b).ok()))
        }
        said => said,
    }
}

impl ScanData {
    /// The room as this scan's cameras saw it together, kept beside the scan once worked out.
    #[must_use]
    pub fn room3d(self: &Arc<Self>) -> Room3d {
        if self.views.is_empty() {
            return Room3d::OneView;
        }
        let scan = Arc::clone(self);
        self.room3d_job.begin(move || scan.work_out_room());
        self.room3d_job.answer()
    }

    /// The first pair of cameras that says, or why the last one tried does not.
    fn work_out_room(&self) -> Result<StereoRoom, NotKnown> {
        let mut ids: Vec<&String> = self.views.keys().collect();
        ids.sort();
        let main = Seen {
            corr: &self.corr,
            map: &self.map,
            lens: self.lens(),
        };
        let mut said = Err(NotKnown::TooFew);
        for id in ids {
            let view = &self.views[id];
            let other = Seen {
                corr: &view.corr,
                map: &view.map,
                lens: view
                    .stats
                    .lens
                    .map(super::data::LensInfo::to_lens)
                    .filter(|l| !l.is_identity()),
            };
            said = stereo_pose::room(&main, &other);
            if said.is_ok() {
                break;
            }
        }
        said
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::scan::multicam::AuxScanView;
    use lumap_core::project::CameraRole;
    use lumap_vision::{Gray, Rgba};
    use std::time::{Duration, Instant};

    /// A camera that sees a flat wall square on, `shift` projector pixels to the side.
    fn flat(shift: f32) -> Correspondence {
        let (w, h) = (96u32, 54u32);
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let p = x as f32 + shift;
                    if p < w as f32 {
                        [p, y as f32]
                    } else {
                        [f32::NAN; 2]
                    }
                })
                .collect(),
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        }
    }

    fn scan() -> ScanData {
        let grey = |v| Gray::from_fn(96, 54, |_, _| v);
        ScanData::build(
            "p1",
            std::env::temp_dir().join("lumap-room3d-test"),
            "Cam",
            flat(0.0),
            grey(200),
            grey(20),
            &Rgba::new(96, 54),
            &lumap_vision::graycode::ScanStats::default(),
        )
    }

    fn answer(scan: &Arc<ScanData>) -> Room3d {
        let until = Instant::now() + Duration::from_mins(1);
        loop {
            match scan.room3d() {
                Room3d::Working => assert!(Instant::now() < until, "never done"),
                said => return said,
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn one_camera_gives_no_depth_and_says_so() {
        let said = Arc::new(scan()).room3d();
        assert_eq!(said, Room3d::OneView);
        assert!(said.says().contains("flat"));
    }

    #[test]
    fn two_cameras_on_a_flat_wall_say_why_there_is_no_depth() {
        let mut scan = scan();
        let corr = flat(4.0);
        let view = AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: CameraRole::SecondView,
            map: corr.invert(),
            corr,
            white: scan.white.clone(),
            black: scan.black.clone(),
            stats: scan.stats.clone(),
            lag_ms: 0,
        };
        scan.views.insert("side".into(), view);
        let scan = Arc::new(scan);
        let said = answer(&scan);
        assert_eq!(said, Room3d::NotKnown(NotKnown::Flat));
        assert!(said.says().contains("one flat wall"), "{}", said.says());
    }

    /// What a camera sees of a wall 3 m off with a box 60 cm deep before it, lit by a projector
    /// that stands still: 1280 by 720, whole pixels. The camera is turned `side` radians to the
    /// side and stands `moved` metres from where it first stood; its focal length is 0.727 of
    /// its picture's width.
    fn beside_a_box(side: f64, moved: [f64; 2], (w, h): (u32, u32)) -> Correspondence {
        // Right, down and into the room, in metres: how many times `d` from `o` the box's
        // front, its left side or the wall is.
        let hit = |o: [f64; 3], d: [f64; 3]| {
            let at = |t: f64| [0, 1, 2].map(|k| o[k] + d[k] * t);
            let (front, left) = ((2.4 - o[2]) / d[2], (-0.2 - o[0]) / d[0]);
            let (f, l) = (at(front), at(left));
            let high = |p: [f64; 3]| p[1] > -0.2 && p[1] < 0.6;
            if high(f) && f[0] > -0.2 && f[0] < 0.8 {
                front
            } else if left > 0.0 && high(l) && l[2] > 2.4 && l[2] < 3.0 {
                left
            } else {
                (3.0 - o[2]) / d[2]
            }
        };
        let eye = [0.3 + moved[0], -0.3 + moved[1], 0.2];
        let beam = [0.1, 0.5, 0.3];
        let focal = 0.727 * f64::from(w);
        let (sin, cos) = side.sin_cos();
        let one = |x: u32, y: u32| {
            let across = (f64::from(x) - f64::from(w) / 2.0) / focal;
            let down = (f64::from(y) - f64::from(h) / 2.0) / focal;
            let d = [across * cos - sin, down, across * sin + cos];
            let t = hit(eye, d);
            let from_beam = [0, 1, 2].map(|k| eye[k] + d[k] * t - beam[k]);
            // Straight on, its picture thrown upwards.
            let p = [
                1500.0 * from_beam[0] / from_beam[2] + 640.0,
                1500.0 * from_beam[1] / from_beam[2] + 740.0,
            ];
            let lit = hit(beam, from_beam) > 0.999;
            let inside = p[0] >= 0.0 && p[0] < 1279.5 && p[1] >= 0.0 && p[1] < 719.5;
            if lit && inside {
                p.map(|v| v.round() as f32)
            } else {
                [f32::NAN; 2]
            }
        };
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: 1280,
            proj_h: 720,
            proj: (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| one(x, y))
                .collect(),
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        }
    }

    #[test]
    fn a_nudged_camera_says_what_its_lens_is_and_another_size_is_another_camera() {
        let first = beside_a_box(0.0, [0.0, 0.0], (640, 360));
        let side = 5.0_f64.to_radians();
        let nudged = beside_a_box(side, [0.01, 0.028], (640, 360));
        let Err(NotKnown::SameSpot(Some(lens))) = from_maps(&first, &nudged) else {
            panic!("no lens from a nudged camera");
        };
        let truth = 0.727 * 640.0;
        assert!((lens.px / truth - 1.0).abs() < 0.02, "{lens:?}");
        let said = Room3d::NotKnown(NotKnown::SameSpot(Some(lens))).says();
        assert!(said.contains("Drawn flat"), "{said}");
        assert!(said.contains("how wide this camera sees"), "{said}");
        assert!(!said.contains('%'), "{said}");

        let smaller = beside_a_box(side, [0.01, 0.028], (320, 180));
        let other = from_maps(&first, &smaller).err();
        assert_eq!(other, Some(NotKnown::SameSpot(None)));
        let said = Room3d::NotKnown(NotKnown::SameSpot(None)).says();
        assert!(!said.contains("how wide"), "{said}");
    }

    #[test]
    fn a_job_runs_once_and_keeps_its_answer() {
        assert_eq!(RoomJob::default().answer(), Room3d::OneView);
        let job = RoomJob::start(|| Err(NotKnown::TooFew));
        job.begin(|| unreachable!("something was started"));
        let until = Instant::now() + Duration::from_secs(30);
        while job.answer() == Room3d::Working {
            assert!(Instant::now() < until, "never done");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(job.answer(), Room3d::NotKnown(NotKnown::TooFew));
        assert_eq!(
            from_maps(&flat(0.0), &flat(4.0)).err(),
            Some(NotKnown::Flat)
        );
    }
}
