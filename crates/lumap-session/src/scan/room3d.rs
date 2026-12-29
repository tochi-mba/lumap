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

    #[test]
    fn poll_trust_returns_flat_wall_immediately_and_caches_it() {
        let flat_scan = Arc::new(scan());
        let polled = flat_scan.poll_trust();
        assert_eq!(polled.map(|t| t.knows), Some(trust::Knows::OneFlatWall));
        assert_eq!(flat_scan.trust().knows, trust::Knows::OneFlatWall);
    }

    /// Small pinhole view used to synthesize a nudged two-scan room test.
    struct SynthCam {
        at: [f64; 3],
        axes: [[f64; 3]; 3],
        focal: f64,
        cx: f64,
        cy: f64,
        size: (u32, u32),
        lens: LensDistortion,
        reshaped: (f64, f64),
    }

    fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }
    fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
        [a[0] * s, a[1] * s, a[2] * s]
    }
    fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }
    fn norm3(a: [f64; 3]) -> [f64; 3] {
        let len = dot3(a, a).sqrt();
        if len > 1e-12 {
            scale3(a, 1.0 / len)
        } else {
            [0.0; 3]
        }
    }

    impl SynthCam {
        fn looking(
            at: [f64; 3],
            to: [f64; 3],
            focal: f64,
            size: (u32, u32),
            k1: f64,
            shift: f64,
        ) -> Self {
            let ahead = norm3(sub3(to, at));
            let right = norm3(cross3([0.0, 1.0, 0.0], ahead));
            Self {
                at,
                axes: [right, cross3(ahead, right), ahead],
                focal,
                cx: f64::from(size.0) * 0.5,
                cy: f64::from(size.1) * 0.5 + shift,
                size,
                lens: LensDistortion {
                    k1,
                    ..LensDistortion::identity(size.0, size.1)
                },
                reshaped: (1.0, 0.0),
            }
        }

        fn world_dir(&self, px: f64, py: f64) -> [f64; 3] {
            let mut q = [
                (px - self.cx) / self.focal,
                (py - self.cy) / self.focal / self.reshaped.0,
                1.0,
            ];
            q[0] -= self.reshaped.1 * q[1];
            [0, 1, 2]
                .map(|i| self.axes[0][i] * q[0] + self.axes[1][i] * q[1] + self.axes[2][i] * q[2])
        }

        fn sees(&self, x: [f64; 3]) -> Option<(f64, f64)> {
            let d = sub3(x, self.at);
            let v = [
                dot3(self.axes[0], d),
                dot3(self.axes[1], d),
                dot3(self.axes[2], d),
            ];
            if v[2] <= 0.0 {
                return None;
            }
            let p = self.lens.distort(lumap_core::geom::Vec2::new(
                self.focal * (v[0] + self.reshaped.1 * v[1]) / v[2] + self.cx,
                self.focal * self.reshaped.0 * v[1] / v[2] + self.cy,
            ));
            (p.x >= 0.0
                && p.y >= 0.0
                && p.x < f64::from(self.size.0)
                && p.y < f64::from(self.size.1))
            .then_some((p.x, p.y))
        }
    }

    fn room_hit(o: [f64; 3], d: [f64; 3]) -> Option<f64> {
        type BoundedPlane = ([f64; 3], [f64; 3], [f64; 3], [f64; 3]);
        let planes: &[BoundedPlane] = &[
            ([0.0, 0.0, 1.0], [0.0, 0.0, 3.0], [-100.0; 3], [100.0; 3]),
            (
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 2.4],
                [0.15, -0.1, -100.0],
                [0.8, 0.6, 100.0],
            ),
            (
                [1.0, 0.0, 0.0],
                [0.15, 0.0, 0.0],
                [-100.0, -0.1, 2.4],
                [100.0, 0.6, 3.0],
            ),
            (
                [0.0, 1.0, 0.0],
                [0.0, 0.75, 0.0],
                [-100.0; 3],
                [100.0, 100.0, 3.0],
            ),
            (
                [1.0, 0.0, 0.0],
                [-1.1, 0.0, 0.0],
                [-100.0; 3],
                [100.0, 100.0, 3.0],
            ),
        ];
        planes
            .iter()
            .filter_map(|(n, on, from, to)| {
                let t = dot3(*n, sub3(*on, o)) / dot3(*n, d);
                let x = add3(o, scale3(d, t));
                let inside = (0..3).all(|k| x[k] > from[k] - 1e-6 && x[k] < to[k] + 1e-6);
                (t.is_finite() && t > 1e-6 && inside).then_some(t)
            })
            .min_by(f64::total_cmp)
    }

    fn synth_corr(cam: &SynthCam, proj: &SynthCam) -> Correspondence {
        let (w, h) = cam.size;
        let out: Vec<[f32; 2]> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let pu = cam
                    .lens
                    .undistort(lumap_core::geom::Vec2::new(f64::from(x), f64::from(y)));
                let d = cam.world_dir(pu.x, pu.y);
                let seen = room_hit(cam.at, d).and_then(|t| {
                    let pt = add3(cam.at, scale3(d, t));
                    let clear = room_hit(proj.at, sub3(pt, proj.at)).is_some_and(|s| s > 0.999);
                    proj.sees(pt).filter(|_| clear)
                });
                seen.map_or([f32::NAN; 2], |(px, py)| [px as f32, py as f32])
            })
            .collect();
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: proj.size.0,
            proj_h: proj.size.1,
            confidence: vec![200; out.len()],
            proj: out,
            band: Vec::new(),
        }
    }

    fn synth_nudged_scan(size: (u32, u32), f_true: f64) -> (Arc<ScanData>, SynthCam) {
        synth_nudged_scan_with_proj(size, f_true, false)
    }

    fn synth_nudged_scan_with_proj(
        size: (u32, u32),
        f_true: f64,
        move_projector: bool,
    ) -> (Arc<ScanData>, SynthCam) {
        let turn = 5.0_f64.to_radians();
        let cam_a = SynthCam::looking([0.0, 0.0, 0.0], [0.0, 0.0, 3.0], f_true, size, -0.04, 0.0);
        let b_at = [0.02, 0.02, 0.01];
        let cam_b = SynthCam::looking(
            b_at,
            [
                b_at[0] + 3.0 * turn.sin(),
                b_at[1],
                b_at[2] + 3.0 * turn.cos(),
            ],
            f_true,
            size,
            -0.04,
            0.0,
        );
        let mut proj_a = SynthCam::looking(
            [0.1, 0.5, 0.3],
            [0.0, 0.1, 3.0],
            750.0,
            (640, 360),
            0.0,
            80.0,
        );
        proj_a.reshaped = (0.9, 2.5_f64.to_radians().tan());
        let mut moved_proj = SynthCam::looking(
            [0.25, 0.5, 0.3],
            [0.15, 0.2, 3.0],
            750.0,
            (640, 360),
            0.0,
            80.0,
        );
        moved_proj.reshaped = proj_a.reshaped;
        let corr_a = synth_corr(&cam_a, &proj_a);
        let corr_b = synth_corr(&cam_b, if move_projector { &moved_proj } else { &proj_a });
        let grey = |v| Gray::from_fn(size.0, size.1, |_, _| v);
        let mut scan = ScanData::build(
            "p1",
            std::env::temp_dir().join("lumap-room3d-lens-test"),
            "Phone",
            corr_a,
            grey(200),
            grey(20),
            &Rgba::new(size.0, size.1),
            &lumap_vision::graycode::ScanStats::default(),
        );
        let view = AuxScanView {
            camera_id: "phone-2".into(),
            camera_name: "Phone".into(),
            role: CameraRole::SecondView,
            map: corr_b.invert(),
            corr: corr_b,
            white: scan.white.clone(),
            black: scan.black.clone(),
            stats: scan.stats.clone(),
            lag_ms: 0,
        };
        scan.views.insert("phone-2".into(), view);
        (Arc::new(scan), proj_a)
    }

    #[test]
    fn a_moved_projector_refuses_lens_quietly_in_session() {
        let (scan, _) = synth_nudged_scan_with_proj((480, 270), 348.0, true);
        let _ = answer(&scan);

        let outcome = scan.lens_outcome();
        assert_eq!(outcome, LensOutcome::ProjectorMoved);
        assert_eq!(outcome.finish_sentence(), None);
        assert_eq!(outcome.detail_line(), focal::PROJECTOR_MOVED_DETAIL);
        assert_eq!(scan.lens_for(&scan.lens_key()), None);
    }

    #[test]
    fn a_nudged_camera_says_what_its_lens_is_and_another_size_is_another_camera() {
        let size = (480u32, 270u32);
        let f_true = 348.0;
        let (scan, proj) = synth_nudged_scan(size, f_true);
        let _ = answer(&scan);

        let outcome = scan.lens_outcome();
        assert_eq!(
            outcome.finish_sentence(),
            Some(focal::KNOWN_LENS_SENTENCE),
            "unexpected lens outcome: {outcome:?}"
        );
        let est = scan.lens_for(&scan.lens_key()).unwrap();
        assert!(
            (est.focal_px / f_true - 1.0).abs() < 0.02,
            "expected {f_true} within 2 %, got {:.1} px",
            est.focal_px
        );
        let detail = outcome.detail_line();
        assert!(detail.contains("from a turned phone"), "{detail}");
        assert!(
            !detail.to_ascii_lowercase().contains("focal length"),
            "{detail}"
        );

        // Zoom or another picture size is treated as another camera.
        assert_eq!(scan.lens_for(&LensKey::new("Phone", 320, 180)), None);
        assert_eq!(scan.lens_for(&LensKey::new("Other", size.0, size.1)), None);
        let small = synth_corr(
            &SynthCam::looking(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 3.0],
                232.0,
                (320, 180),
                -0.04,
                0.0,
            ),
            &proj,
        );
        let small_map = small.invert();
        assert_eq!(
            stereo_pose::focal_from_scans(
                &Seen {
                    corr: &scan.corr,
                    map: &scan.map,
                    lens: scan.lens(),
                },
                &Seen {
                    corr: &small,
                    map: &small_map,
                    lens: None,
                },
            ),
            Err(FocalRefused::DifferentSize)
        );
    }

    #[test]
    fn refused_edge_check_drops_room_and_reports_exact_plain_copy() {
        use lumap_vision::depth::{CameraPose, StereoRoomCloud};
        use lumap_vision::stereo_pose::StereoPose;

        let (w, h) = (320u32, 180u32);
        let k = CameraIntrinsics {
            focal: 260.0,
            cx: 160.0,
            cy: 90.0,
        };
        let mut proj = vec![[f32::NAN; 2]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                proj[(y * w + x) as usize] = [x as f32, y as f32];
            }
        }
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let white = Gray::from_fn(w, h, |x, y| {
            let inside = (40..280).contains(&x) && (20..160).contains(&y);
            if !inside {
                20
            } else if (60..80).contains(&y) || (110..130).contains(&y) {
                40
            } else {
                220
            }
        });
        let scan_data = ScanData::build(
            "p-edges",
            std::env::temp_dir().join("lumap-room3d-edge-check-test"),
            "Cam",
            corr,
            white,
            Gray::from_fn(w, h, |_, _| 20),
            &Rgba::new(w, h),
            &lumap_vision::graycode::ScanStats::default(),
        );
        let make_room = |yaw_deg: f64| {
            let yaw = yaw_deg.to_radians();
            let n = [yaw.sin(), 0.0, -yaw.cos()];
            let on = [0.0, 0.0, 3.0];
            let mut points = vec![None; (w * h) as usize];
            for y in 0..h {
                for x in 0..w {
                    let r = k.ray(lumap_core::geom::Vec2::new(
                        f64::from(x) + 0.5,
                        f64::from(y) + 0.5,
                    ));
                    let rw = [r[0], -r[1], r[2]];
                    let d = dot3(n, rw);
                    if d.abs() > 1e-6 {
                        let t = dot3(n, on) / d;
                        if t > 0.1 {
                            points[(y * w + x) as usize] = Some([rw[0] * t, rw[1] * t, rw[2] * t]);
                        }
                    }
                }
            }
            let pose = CameraPose {
                origin: [0.0; 3],
                right: [1.0, 0.0, 0.0],
                down: [0.0, -1.0, 0.0],
                forward: [0.0, 0.0, 1.0],
                fx: k.focal,
                fy: k.focal,
                cx: k.cx,
                cy: k.cy,
                lens: None,
            };
            StereoRoom {
                pose: StereoPose {
                    a: pose,
                    b: pose,
                    error_px: 0.1,
                },
                cloud: StereoRoomCloud {
                    width: w,
                    height: h,
                    points,
                },
                metres: None,
            }
        };

        assert!(scan_data.check_room_edges(make_room(0.0), None).is_ok());
        assert_eq!(
            scan_data.check_room_edges(make_room(5.0), None),
            Err(NotKnown::EdgesDisagree)
        );
        assert_eq!(
            Room3d::NotKnown(NotKnown::EdgesDisagree).says(),
            "Depth not sure: the walls did not line up with the edges in the photo. \
             Shapes are kept flat. Scan again from another spot for depth."
        );
    }
}
