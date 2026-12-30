//! The room in three dimensions, from two scans of one projector made from different places:
//! two cameras that scanned together, or one camera carried to two walkaround spots.
//!
//! Finding where the cameras stood takes seconds, so it runs on a thread once and whoever asks
//! meanwhile is told it is being worked out. What it gives has no scale: a scan measures angles
//! only (see [`lumap_vision::stereo_pose`]), and lumap says so instead of making one up.

use super::ScanData;
use lumap_vision::calib::directions::CameraIntrinsics;
use lumap_vision::calib::focal::{self, FocalEstimate, FocalRefused, LensKey};
use lumap_vision::calib::trust::{self, Trust};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::lens::{self, LensDistortion};
use lumap_vision::stereo_pose::{self, MultiPose, NotKnown, Seen, StereoRoom};
use std::sync::{Arc, OnceLock};

/// What is known about the main camera's lens from this scan (keyed by camera name and size).
#[derive(Debug, Clone, PartialEq)]
pub enum LensOutcome {
    /// Only the default phone guess is known.
    Guess(FocalEstimate),
    /// Measured from a second scan with the same camera turned while the projector stood still.
    Known {
        /// Camera and picture size this estimate belongs to.
        key: LensKey,
        /// The measured focal estimate.
        estimate: FocalEstimate,
    },
    /// Refused because the projector moved between the two scans.
    ProjectorMoved,
}

impl LensOutcome {
    /// Plain-English finish-sheet sentence when the camera's lens was measured.
    #[must_use]
    pub const fn finish_sentence(&self) -> Option<&'static str> {
        match self {
            Self::Known { .. } => Some(focal::KNOWN_LENS_SENTENCE),
            Self::Guess(_) | Self::ProjectorMoved => None,
        }
    }

    /// Plain-English scan-details line for experts (never uses the phrase "focal length").
    #[must_use]
    pub fn detail_line(&self) -> String {
        match self {
            Self::Known { estimate, .. } | Self::Guess(estimate) => estimate.detail_line(),
            Self::ProjectorMoved => focal::PROJECTOR_MOVED_DETAIL.to_string(),
        }
    }

    /// Plain-English scan-detail line noting when lumap learned the camera's lens from two scans.
    #[must_use]
    pub const fn learned_sentence(&self) -> Option<&'static str> {
        match self {
            Self::Known { .. } => Some(focal::LEARNED_LENS_DETAIL),
            Self::Guess(_) | Self::ProjectorMoved => None,
        }
    }

    /// Returns the measured estimate only when `key` matches both camera and picture size.
    #[must_use]
    pub fn estimate_for(&self, key: &LensKey) -> Option<FocalEstimate> {
        match self {
            Self::Known { key: k, estimate } if k == key => Some(*estimate),
            Self::Known { .. } | Self::Guess(_) | Self::ProjectorMoved => None,
        }
    }
}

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
            Self::NotKnown(NotKnown::EdgesDisagree) => {
                stereo_pose::edge_check::EDGES_DISAGREE_COPY.into()
            }
            Self::NotKnown(why) => format!("Drawn flat: {}.", why.says()),
        }
    }
}

/// A room being worked out on a thread, or done, plus the cached [`Trust`], [`LensOutcome`],
/// and single-scan upgrade verdict.
#[derive(Debug, Default)]
pub struct RoomJob {
    room: OnceLock<Arc<OnceLock<Result<Arc<StereoRoom>, NotKnown>>>>,
    trust: OnceLock<Trust>,
    trust_started: OnceLock<()>,
    lens: OnceLock<LensOutcome>,
    single_scan: OnceLock<super::calib::SingleScanOutcome>,
    walk_pose: OnceLock<MultiPose>,
    walk_one_place: OnceLock<bool>,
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
/// Uses the scan's two-view rule, flat face outlines, photo edge directions, and honest focal
/// error; flat walls and sparse scans return [`trust::Knows::OneFlatWall`] or
/// [`trust::Knows::Nothing`] immediately without running plane fitting.
#[must_use]
pub fn judge_trust(scan: &ScanData) -> Trust {
    let known = scan.lens_for(&scan.lens_key());
    judge_trust_with_lens(scan, known)
}

fn judge_trust_with_lens(scan: &ScanData, known: Option<FocalEstimate>) -> Trust {
    super::calib::judge_scan_trust(scan, known)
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

/// Same as [`from_maps`], then checks each solved face against straight edges in `white_a`.
pub fn from_maps_with_photo(
    a: &Correspondence,
    b: &Correspondence,
    white_a: &lumap_vision::Gray,
) -> Result<StereoRoom, NotKnown> {
    let room = from_maps(a, b)?;
    let lens_a = lens::fit_from_scan(a)
        .map(|f| f.lens)
        .filter(|l| !l.is_identity());
    let map_a = a.invert();
    check_edges_with_photo(
        room,
        &map_a,
        white_a,
        lens_a.as_ref(),
        None,
        a.cam_w,
        a.cam_h,
    )
}

/// Checks a solved [`StereoRoom`] against straight edges in `white`, refusing faces over 3 deg.
fn check_edges_with_photo(
    room: StereoRoom,
    map: &lumap_vision::correspondence::ProjectorMap,
    white: &lumap_vision::Gray,
    lens: Option<&LensDistortion>,
    known: Option<FocalEstimate>,
    cam_w: u32,
    cam_h: u32,
) -> Result<StereoRoom, NotKnown> {
    let focal_px = known
        .map(|e| e.focal_px)
        .or_else(|| (room.pose.a.fx.is_finite() && room.pose.a.fx > 1.0).then_some(room.pose.a.fx));
    let k = CameraIntrinsics::with_lens(cam_w, cam_h, focal_px, lens);
    let check = stereo_pose::edge_check::check_stereo_room(&room, map, white, lens, &k);
    if check.refused() {
        Err(NotKnown::EdgesDisagree)
    } else {
        Ok(room)
    }
}

impl ScanData {
    /// Key identifying this scan's camera and picture size.
    #[must_use]
    pub fn lens_key(&self) -> LensKey {
        LensKey::new(&self.stats.camera, self.corr.cam_w, self.corr.cam_h)
    }

    /// Records the solved multi-view pose captured while carrying the camera into place.
    pub(crate) fn set_walk_pose(&self, pose: MultiPose) {
        let _ = self.room3d_job.walk_pose.set(pose);
    }

    /// Records whether the carry-the-camera walk saw the room from one place only.
    pub(crate) fn set_walk_one_place(&self, one_place: bool) {
        let _ = self.room3d_job.walk_one_place.set(one_place);
    }

    /// Solved multi-view pose from carrying the camera into place, if available.
    #[must_use]
    pub fn walk_pose(&self) -> Option<&MultiPose> {
        self.room3d_job.walk_pose.get()
    }

    /// True when a carry-the-camera walk ran and retained zero or one viewpoint.
    #[must_use]
    pub fn walk_one_place_only(&self) -> bool {
        self.room3d_job.walk_one_place.get().copied() == Some(true)
    }

    /// Honest finish-sheet note when the camera only saw the room from one place.
    #[must_use]
    pub fn walk_finish_note(&self) -> Option<&'static str> {
        self.walk_one_place_only()
            .then_some(lumap_vision::carry_tags::ONE_PLACE_ONLY_LINE)
    }

    /// Installs a pre-solved [`StereoRoom`] synchronously for headless export/UI tests.
    #[doc(hidden)]
    pub fn set_room3d_for_test(&self, room: StereoRoom) {
        let done = self
            .room3d_job
            .room
            .get_or_init(|| Arc::new(OnceLock::new()));
        let _ = done.set(Ok(Arc::new(room)));
    }

    /// What is known about this camera's lens from the scan job, or the default guess.
    #[must_use]
    pub fn lens_outcome(&self) -> LensOutcome {
        self.room3d_job
            .lens
            .get()
            .cloned()
            .unwrap_or_else(|| LensOutcome::Guess(focal::guess(self.corr.cam_w, self.corr.cam_h)))
    }

    /// Measured focal estimate for `key`, or `None` when unmeasured or `key` is another camera/size.
    #[must_use]
    pub fn lens_for(&self, key: &LensKey) -> Option<FocalEstimate> {
        self.room3d_job.lens.get()?.estimate_for(key)
    }

    /// What this scan can know of the room, computed once and kept beside `room3d`.
    #[must_use]
    pub fn trust(&self) -> Trust {
        *self.room3d_job.trust.get_or_init(|| judge_trust(self))
    }

    /// Non-blocking trust lookup for UI frames: returns flat-wall and sparse answers immediately,
    /// waits for a running stereo lens solve before judging multi-view scans, and runs full
    /// face-and-edge classification on a background thread once.
    #[must_use]
    pub fn poll_trust(self: &Arc<Self>) -> Option<Trust> {
        if let Some(trust) = self.room3d_job.trust.get() {
            return Some(*trust);
        }
        if !self.views.is_empty()
            && self.room3d_job.lens.get().is_none()
            && matches!(self.room3d(), Room3d::Working)
        {
            return self.room3d_job.trust.get().copied();
        }
        let known = self.lens_for(&self.lens_key());
        let quick = super::calib::quick_trust(self, known);
        if quick.knows == trust::Knows::OneFlatWall
            || quick.tested.readings < stereo_pose::MIN_POINTS
        {
            return Some(*self.room3d_job.trust.get_or_init(|| quick));
        }
        let scan = Arc::clone(self);
        self.room3d_job.trust_started.get_or_init(|| {
            let started = std::thread::Builder::new()
                .name("lumap-trust".into())
                .spawn(move || {
                    let verdict = judge_trust(&scan);
                    let _ = scan.room3d_job.trust.set(verdict);
                });
            if let Err(e) = started {
                log::warn!("room trust cannot be worked out on a thread: {e}");
                let _ = self.room3d_job.trust.set(judge_trust(self));
            }
        });
        self.room3d_job.trust.get().copied()
    }

    /// Runs and caches the single-scan depth upgrade and joint Cauchy refinement.
    ///
    /// This can take a good part of a second on a large photo; call it off the render thread.
    #[must_use]
    pub fn single_scan_depth(&self) -> super::calib::SingleScanOutcome {
        self.room3d_job
            .single_scan
            .get_or_init(|| {
                let known = self.lens_for(&self.lens_key());
                let (outcome, verdict) = super::calib::try_single_scan_depth_with_lens(self, known);
                let _ = self.room3d_job.trust.set(verdict);
                outcome
            })
            .clone()
    }

    /// Non-blocking read of the current two-scan room answer without starting a background job.
    #[must_use]
    pub fn room3d_answer(&self) -> Room3d {
        self.room3d_job.answer()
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
        let mut ids: Vec<&String> = self.views.keys().collect();
        ids.sort();
        let main_key = self.lens_key();
        let main = Seen {
            corr: &self.corr,
            map: &self.map,
            lens: self.lens(),
        };
        let mut lens_outcome = LensOutcome::Guess(focal::guess(self.corr.cam_w, self.corr.cam_h));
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
            if view.stats.camera == self.stats.camera
                && view.corr.cam_w == self.corr.cam_w
                && view.corr.cam_h == self.corr.cam_h
                && !matches!(lens_outcome, LensOutcome::Known { .. })
            {
                match stereo_pose::focal_from_scans(&main, &other) {
                    Ok(estimate) => {
                        lens_outcome = LensOutcome::Known {
                            key: main_key.clone(),
                            estimate,
                        };
                    }
                    Err(FocalRefused::ProjectorMoved) => {
                        lens_outcome = LensOutcome::ProjectorMoved;
                    }
                    Err(
                        FocalRefused::TooFew | FocalRefused::DifferentSize | FocalRefused::Unsure,
                    ) => {}
                }
            }
            if said.is_err() {
                said = stereo_pose::room(&main, &other);
            }
            if said.is_ok() && matches!(lens_outcome, LensOutcome::Known { .. }) {
                break;
            }
        }
        let known = lens_outcome.estimate_for(&main_key);
        if let Ok(room) = said {
            said = self.check_room_edges(room, known);
        }
        let _ = self.room3d_job.lens.set(lens_outcome);
        if said.is_err() {
            // Fall back to the single-scan projective upgrade path on the background thread,
            // always keeping the real face-and-edge trust verdict beside the room.
            let _ = self.room3d_job.single_scan.get_or_init(|| {
                let (outcome, verdict) = super::calib::try_single_scan_depth_with_lens(self, known);
                let _ = self.room3d_job.trust.set(verdict);
                outcome
            });
        }
        let _ = self
            .room3d_job
            .trust
            .get_or_init(|| judge_trust_with_lens(self, known));
        said
    }

    /// Checks a solved stereo room against straight edges in `self.white`, refusing it when any
    /// checked face disagrees by more than 3 degrees.
    fn check_room_edges(
        &self,
        room: StereoRoom,
        known: Option<FocalEstimate>,
    ) -> Result<StereoRoom, NotKnown> {
        let lens = self.lens();
        check_edges_with_photo(
            room,
            &self.map,
            &self.white,
            lens.as_ref(),
            known,
            self.corr.cam_w,
            self.corr.cam_h,
        )
    }
}

#[cfg(test)]
#[path = "room3d_unit_tests.rs"]
mod tests;
