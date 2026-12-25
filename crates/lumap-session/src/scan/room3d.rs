//! The room in three dimensions, from two scans of one projector made from different places:
//! two cameras that scanned together, or one camera carried to two walkaround spots.
//!
//! Finding where the cameras stood takes seconds, so it runs on a thread once and whoever asks
//! meanwhile is told it is being worked out. What it gives has no scale: a scan measures angles
//! only (see [`lumap_vision::stereo_pose`]), and lumap says so instead of making one up.

use super::ScanData;
use lumap_vision::calib::directions::CameraIntrinsics;
use lumap_vision::calib::trust::{self, Trust};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::lens::{self, LensDistortion};
use lumap_vision::stereo_pose::{self, NotKnown, Seen, StereoRoom};
use std::sync::{Arc, OnceLock};

/// Default one-sigma uncertainty for a guessed phone focal length (as a share of focal length).
const GUESSED_FOCAL_ERROR: f64 = 0.15;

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
            Self::NotKnown(why) => format!("Drawn flat: {}.", why.says()),
        }
    }
}

/// A room being worked out on a thread, or done, plus the cached [`Trust`] verdict.
#[derive(Debug, Default)]
pub struct RoomJob {
    room: OnceLock<Arc<OnceLock<Result<Arc<StereoRoom>, NotKnown>>>>,
    trust: OnceLock<Trust>,
}

impl RoomJob {
    /// Starts `work` on a thread.
    pub fn start(work: impl FnOnce() -> Result<StereoRoom, NotKnown> + Send + 'static) -> Self {
        let job = Self::default();
        job.begin(work);
        job
    }

    /// Starts `work` unless something was started before.
    fn begin(&self, work: impl FnOnce() -> Result<StereoRoom, NotKnown> + Send + 'static) {
        self.room.get_or_init(|| {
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
        match self.room.get().map(|done| done.get()) {
            None => Room3d::OneView,
            Some(None) => Room3d::Working,
            Some(Some(Ok(room))) => Room3d::Known(Arc::clone(room)),
            Some(Some(Err(why))) => Room3d::NotKnown(*why),
        }
    }
}

/// Judges how much `scan` can know of the room before any size from it is trusted.
///
/// With no face outlines or directions supplied yet, this honestly reports
/// [`trust::Knows::OneFlatWall`] or [`trust::Knows::Nothing`] for single-view or flat scans.
#[must_use]
pub fn judge_trust(scan: &ScanData) -> Trust {
    let lens = scan.lens();
    let camera = CameraIntrinsics::with_lens(scan.corr.cam_w, scan.corr.cam_h, None, lens.as_ref());
    trust::judge(&trust::Scan {
        corr: &scan.corr,
        lens: lens.as_ref(),
        rule: None,
        camera,
        focal_error: GUESSED_FOCAL_ERROR,
        up: None,
        faces: &[],
        last_time: None,
    })
}

/// The room two maps of one projector show. Takes seconds.
pub fn from_maps(a: &Correspondence, b: &Correspondence) -> Result<StereoRoom, NotKnown> {
    let bend = |c: &Correspondence| -> Option<LensDistortion> {
        lens::fit_from_scan(c)
            .map(|f| f.lens)
            .filter(|l| !l.is_identity())
    };
    let (map_a, map_b) = (a.invert(), b.invert());
    stereo_pose::room(
        &Seen {
            corr: a,
            map: &map_a,
            lens: bend(a),
        },
        &Seen {
            corr: b,
            map: &map_b,
            lens: bend(b),
        },
    )
}

impl ScanData {
    /// What this scan can know of the room, computed once and kept beside `room3d`.
    #[must_use]
    pub fn trust(&self) -> Trust {
        *self.room3d_job.trust.get_or_init(|| judge_trust(self))
    }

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
        let _ = self.room3d_job.trust.get_or_init(|| judge_trust(self));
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

    #[test]
    fn judge_trust_calls_a_flat_wall_one_flat_wall_and_few_points_nothing() {
        let flat_scan = scan();
        let flat_trust = judge_trust(&flat_scan);
        assert_eq!(flat_trust.knows, trust::Knows::OneFlatWall);
        assert_eq!(flat_scan.trust(), flat_trust);
        assert_eq!(flat_trust.knows.says(), "One flat wall: no depth here.");

        let mut sparse = scan();
        for (i, p) in sparse.corr.proj.iter_mut().enumerate() {
            if i >= 20 {
                *p = [f32::NAN; 2];
            }
        }
        let sparse_trust = judge_trust(&sparse);
        assert_eq!(sparse_trust.knows, trust::Knows::Nothing);
        assert_eq!(sparse.trust(), sparse_trust);
        assert_eq!(sparse_trust.infinity, None);
    }
}
