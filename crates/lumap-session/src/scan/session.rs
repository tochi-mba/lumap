//! A scan as it runs. For each projector: show white, black and every Gray-code stripe pattern
//! (each with its inverse) full-screen while the other projectors stay black; for each pattern
//! wait until the camera has had time to see it, then take the median of a few fresh frames and
//! hand it to the decoder. A worker thread decodes, analyses and saves each projector's scan
//! while the next projector is photographed.
//!
//! Three kinds share the machinery: a full scan, a quick drift check (only the coarse stripes,
//! about two seconds a projector) and a re-align (a full scan whose result moves every surface
//! on the projector from where the old scan saw it to where the new one does). A full scan or
//! a re-align can be careful (see `careful`): slower, for a room the daylight washes out.

use super::data::ScanData;
use super::detail::Detail;
use super::sync::{self, thumbnail, Watch};
use crate::camera::{self, CameraHub};
use crate::state::Editor;
use careful::Care;
use lumap_core::camview::CameraView;
use lumap_sources::Frame;
use lumap_vision::graycode::{Decoder, GrayCode, PatternFrame};
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The least time a pattern stays up before frames count.
const SETTLE: Duration = Duration::from_millis(150);
/// The longest wait for the picture to hold still after it changed (auto-exposure settling: a
/// phone's camera takes a couple of seconds after a big change in light).
const STEADY_WAIT: Duration = Duration::from_secs(3);
/// After a change shows up, the least time before the picture can count as still: phones smooth
/// their video over time, so a new pattern fades in over several frames that each look nearly
/// like the last.
const AFTER_CHANGE: Duration = Duration::from_millis(450);
/// Frames in a row that must agree before the picture counts as still.
const STEADY_FRAMES: u32 = 2;
/// How long the camera must have been sending pictures before the first pattern: a phone used
/// as a webcam shows a loading spinner, then black, while its stream starts.
const WARM_UP: Duration = Duration::from_millis(2500);
/// Fresh frames whose median makes one photo.
const FRAMES_PER_PATTERN: usize = 3;
/// No new camera frame for this long ends the scan. A phone's stream can stop for several
/// seconds on a busy computer and pick up again, so this is not short.
const STALL: Duration = Duration::from_secs(15);
/// White up this long without the camera showing it is worth telling the user about.
const OVERDUE: Duration = Duration::from_secs(5);
/// How long a scan waits for a picture that went blank part-way (a phone that paused or lost
/// its connection) to come back.
const BLANK_DROP: Duration = Duration::from_secs(30);
/// How long the projector is black before the first white, once the camera shows a picture.
/// After it, white arriving is light coming on: a change no camera misses however late it
/// shows it, and one that nothing shown before the scan can pass for.
const LEAD_IN: Duration = Duration::from_millis(1500);
/// How long that white may take to show. A phone streamed to a computer busy with other work
/// has been seen 24 seconds behind. A camera that does not show it has missed the black before
/// it (frozen, or behind by more than the black lasted) or sees nothing: black then stays up
/// this long, or until the camera shows the light go out, and only a camera that shows
/// neither is called blind to the projector.
const WHITE_WAIT: Duration = Duration::from_secs(30);
/// The least black gets to show after white did: it is waited for twice the camera's lag, and
/// never less than this.
const BLIND_WAIT: Duration = Duration::from_secs(10);
/// How long a stripe pattern that is sure to show in the camera's picture is waited for before
/// it is photographed unseen. A phone's stream on a busy computer freezes for seconds at a
/// time; a photo taken while it is frozen shows the pattern before. A camera that runs further
/// behind than this gets two and a half times its lag.
const PATIENCE: Duration = Duration::from_secs(20);
/// How long a scan waits for a camera that has said why it will not start. It is tried again
/// after 2, 4 and 8 seconds: long enough to unlock a phone, short enough to say so while
/// someone is still there.
const CAMERA_START: Duration = Duration::from_secs(20);
/// How long it waits for one that is still starting. A phone streamed to a busy computer has
/// taken well over ten seconds, and a camera is given thirty to answer.
const CAMERA_SLOW: Duration = Duration::from_secs(45);
/// Stripes a drift check uses per axis.
const DRIFT_BITS: u32 = 4;
/// Progress line shown during the half-lit auto-exposure settle lead-in.
pub const SETTLING_LINE: &str = "Letting the camera settle";
/// Note attached to scan details when camera brightness never settled before white/black.
pub const BRIGHTNESS_UNSTABLE_NOTE: &str =
    "The camera kept changing its brightness. Edges may be less exact.";
/// A camera that moved more than this (see `realign::camera_moved`) needs a new scan.
pub const CAMERA_MOVED: f64 = 0.25;

/// What a scan is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A full scan: the projector's-eye photo, surfaces found, blends measured.
    Full,
    /// A quick check that projectors are still where they were scanned.
    Drift,
    /// A full scan that then moves every surface to follow its projector.
    Realign,
}

/// Where a scan has got to.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Photographing patterns.
    Showing,
    /// Every photo taken; workers decoding.
    Decoding,
    /// Finished; results ready to adopt.
    Done,
    /// Stopped by a problem, explained.
    Failed(String),
    /// Stopped by the user.
    Cancelled,
    /// Paused before the stripes: the camera's view needs fixing first (the advice, worst
    /// first). The projector stays white so the camera can be aimed.
    Adjust(Vec<String>),
}

/// Progress for the scan sheet and the lab.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// Projector being photographed.
    pub projector: String,
    /// Its position, from 0.
    pub index: usize,
    /// How many projectors.
    pub of: usize,
    /// Patterns photographed for this projector.
    pub frame: usize,
    /// Patterns in all for this projector.
    pub frames: usize,
    /// Where the scan is.
    pub phase: Phase,
    /// This projector is scanned carefully (slower, for daylight).
    pub careful: bool,
}

/// How far a projector drifted since its scan.
#[derive(Debug, Clone, PartialEq)]
pub struct DriftReport {
    /// The projector.
    pub projector: String,
    /// Mean movement in projector pixels.
    pub mean: f64,
    /// Largest movement in projector pixels.
    pub max: f64,
    /// 0 = the camera sees the same room, 1 = a different view.
    pub camera_moved: f64,
}

/// Whether a scan updates the show's room scan or only maps one walkaround photo spot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    /// Updates the room's scan folders, `ScanStore`, and surfaces.
    Room,
    /// Captures a map for one walkaround spot without touching the show's scan or store.
    Spot(String),
}

/// What to do with a fresh camera frame while a pattern is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ready {
    /// Not yet: the camera does not show the pattern, or is still settling.
    Wait,
    /// Photograph it.
    Collect,
    /// The camera does not see this projector at all.
    Blind,
}

type WorkerResult = Result<Finished, String>;

/// A worker's answer.
enum Finished {
    /// A new scan, and whether too little was read to say where the projector's light ends.
    Scan(Box<ScanData>, bool),
    /// A drift check, with what the extra cameras read of the projector (its coarse stripes).
    Drift(DriftReport, super::multicam::AuxViews),
}

/// One scan in progress.
#[allow(clippy::struct_excessive_bools)]
pub struct ScanSession {
    /// What it is for.
    pub kind: Kind,
    pub(super) camera: String,
    /// How the camera's picture was set upright when the projector being photographed began,
    /// and the size of the picture the camera itself sends: every photo of it is taken so, also
    /// when the show turns the camera meanwhile. The scan is turned once it is taken.
    upright: (CameraView, Option<(u32, u32)>),
    pub(super) projectors: Vec<(String, u32, u32)>,
    pub(super) current: usize,
    code: Option<GrayCode>,
    decoder: Option<Decoder>,
    frame: usize,
    pub(super) shown: bool,
    shown_at: Instant,
    seen_at_show: u64,
    collected: Vec<Arc<Frame>>,
    collected_seen: u64,
    last_seen: u64,
    last_new_frame: Instant,
    white_color: Option<Rgba>,
    /// What the camera saw when the pattern went up (a small grey thumbnail).
    reference: Option<Vec<u8>>,
    /// The previous fresh frame's thumbnail, for the holding-still test.
    previous: Option<Vec<u8>>,
    /// When the camera started showing the new pattern.
    changed_at: Option<Instant>,
    /// The camera's lag behind the projector: the median of every clear change measured.
    lag: Option<Duration>,
    /// Each lag measured so far.
    lags: Vec<Duration>,
    /// Frames in a row the picture has held still.
    still: u32,
    /// When the black before this projector's white went up.
    pub(super) led: Option<Instant>,
    /// When the half-lit settle pattern went up after the black lead-in.
    pub(super) half_settle_started: Option<Instant>,
    /// Brightness anchor (0..=255) for the half-lit settle stability check.
    pub(super) half_settle_anchor: Option<f64>,
    /// Since when the half-lit picture has stayed within 2% of `half_settle_anchor`.
    pub(super) half_settle_stable_since: Option<Instant>,
    /// True once the half-lit settle phase finished (settled or timed out) for this projector.
    pub(super) half_settle_done: bool,
    /// True if the camera kept changing brightness through the whole settle window.
    pub(super) half_settle_unstable: bool,
    /// The camera did not show the last white: black stays up until it shows the light go out.
    lead_sure: bool,
    /// Fresh white→black visibility proofs attempted for the current projector.
    visibility_retries: u8,
    /// When the camera was first seen sending pictures in this scan.
    live_since: Option<Instant>,
    /// Since when the scan has waited for its camera to start.
    camera_wait: Option<Instant>,
    /// Why it has not started, when the camera said why.
    camera_problem: Option<String>,
    /// The camera's photos of the projector white and black.
    white_gray: Option<Gray>,
    black_gray: Option<Gray>,
    /// The framing check of those photos.
    framing: Option<lumap_vision::framing::Framing>,
    /// Scan even though the framing check found problems.
    pub(super) accept_framing: bool,
    /// Where the projector's light lands in the camera's picture: all that is watched for
    /// stripes arriving and holding still.
    watch: Option<Watch>,
    /// The same place pixel by pixel: sees the stripes too fine for a thumbnail arrive.
    detail: Option<Detail>,
    /// Since when the camera has sent a blank picture instead of the room.
    blank_since: Option<Instant>,
    /// True while holding black on the projector waiting for a sleeping camera's first real frame.
    waiting_real: bool,
    /// When the camera last showed a sign in place of the room (see `sign_up`).
    sign_at: Option<Instant>,
    /// This pattern's wait began again after a blank picture: the camera may have changed to
    /// it unseen, so there may be no change left to wait for.
    after_blank: bool,
    /// The white photo showed enough of the room for a blank picture to mean a lost camera.
    white_lively: bool,
    /// The contrast of the last stripe pair photographed on each axis (X, Y).
    pair_contrast: [Option<f64>; 2],
    /// The pair being photographed is a second attempt.
    reshot: bool,
    /// When this projector's first pattern went up, and what happened along the way.
    began: Instant,
    /// Whether to scan carefully: when asked, or when the room turns out bright.
    care: Care,
    /// The projector being photographed is scanned carefully.
    careful: bool,
    /// What the white and black photos said of the room's light, once they did.
    light: Option<lumap_vision::careful::Light>,
    /// The projectors scanned carefully so far.
    carefully: Vec<String>,
    /// The pattern from which, and when, the time left is paced: a projector that turns
    /// careful part-way is paced by its careful photos alone.
    pace: Option<(usize, Instant)>,
    tally: sync::Tally,
    /// The photo of the last stripe pattern, waiting for its inverse.
    last_pattern: Option<Gray>,
    /// The picture the scan sheet fills in.
    preview: Option<super::preview::Preview>,
    /// What the sheet tells of this projector's scan.
    story: story::Story,
    /// The projector's light, turned down when it burns the camera's picture.
    dimming: dimming::Dimming,
    /// The camera's focus and exposure, held for the scan.
    camera_set: camera_set::CameraSet,
    /// The photos, when they are kept.
    taping: taping::Taping,
    workers: Vec<Receiver<WorkerResult>>,
    /// Keeps `Phase::Decoding` active during headless UI tests with no worker thread spawned.
    hold_decoding_for_test: bool,
    purpose: Purpose,
    scans: Vec<ScanData>,
    kept_on_stop: Vec<String>,
    left_on_stop: Vec<String>,
    rematches: Option<Vec<super::rematch::RematchPlan>>,
    /// Whether the new scans are being compared with the show's (see `compare`).
    comparing: compare::Comparing,
    reviewed: bool,
    /// What taking the scans in did to the surfaces, in words.
    told: String,
    drifts: Vec<DriftReport>,
    /// Projectors that could not be scanned, and why.
    problems: Vec<String>,
    restore_open: Vec<String>,
    pub(super) phase: Phase,
    root: PathBuf,
    /// The folders beside the projectors' own where this scan's new scans are written until
    /// they are taken into the show (`adopt`). Whatever is left of them goes with the session.
    staged: Vec<PathBuf>,
    /// The extra cameras watching with the main one (none on a one-camera rig).
    extras: super::extra_cams::ExtraCams,
    /// What the extra cameras have photographed of the projector being scanned.
    multicam: Option<super::multicam::MultiCamCapture>,
    /// The main camera's photo of the pattern up, held while an extra camera that runs further
    /// behind still waits for its own.
    held: Option<(PatternFrame, Gray)>,
    /// Three-state colour-tag learner/tracker for the main camera (`patterns-that-say-their-number`).
    tag_tracker: super::tag::TagTracker,
    /// Measured steady beat for this projector (`scan-at-a-steady-beat`), once 5 patterns finish.
    steady_beat: Option<Duration>,
    /// True when the camera's video was too uneven for steady-beat mode.
    stream_fallback: bool,
    /// Six plain colour photos captured at the end of a full room scan (`what-the-wall-gives-back`).
    colour_probe: super::wall_return_io::ColourProbe,
    /// Tag tracking while carrying the camera into place (`tags-while-you-carry-the-camera`).
    pub(super) walk: super::walk_views::WalkTracker,
    /// Single-door second pass replacing up to six separate close-ups (`one-second-pass`).
    second_pass: second_pass_run::SecondPassState,
    metric_depth: Option<lumap_vision::metric_depth::MetricDepthMap>,
}

/// Resolves target projector tuples `(id, width, height)` and the initial session phase.
fn extra_cams_of(editor: &Editor) -> super::extra_cams::ExtraCams {
    super::extra_cams::ExtraCams::new(
        editor
            .project
            .camera
            .view_cameras()
            .into_iter()
            .cloned()
            .collect(),
    )
}

fn target_projectors(editor: &Editor, ids: &[String]) -> (Vec<(String, u32, u32)>, Phase) {
    let list: Vec<(String, u32, u32)> = ids
        .iter()
        .filter_map(|id| {
            editor
                .project
                .output(id)
                .map(|o| (o.id.clone(), o.width, o.height))
        })
        .collect();
    let phase = if list.is_empty() {
        Phase::Failed("There is no projector to scan.".into())
    } else {
        Phase::Showing
    };
    (list, phase)
}

impl ScanSession {
    /// Starts scanning `projectors` (ids) with `camera`, keeping the results under `root`.
    pub fn start(
        kind: Kind,
        editor: &Editor,
        projectors: &[String],
        camera: &str,
        root: PathBuf,
        now: Instant,
    ) -> Self {
        let (projectors, phase) = target_projectors(editor, projectors);
        Self {
            kind,
            camera: camera.to_string(),
            upright: (lumap_sources::live_input::camera::view_of(camera), None),
            projectors,
            current: 0,
            code: None,
            decoder: None,
            frame: 0,
            shown: false,
            shown_at: now,
            seen_at_show: 0,
            collected: Vec::new(),
            collected_seen: 0,
            last_seen: 0,
            last_new_frame: now,
            white_color: None,
            reference: None,
            previous: None,
            changed_at: None,
            lag: None,
            lags: Vec::new(),
            still: 0,
            led: None,
            half_settle_started: None,
            half_settle_anchor: None,
            half_settle_stable_since: None,
            half_settle_done: false,
            half_settle_unstable: false,
            lead_sure: false,
            visibility_retries: 0,
            live_since: None,
            camera_wait: None,
            camera_problem: None,
            white_gray: None,
            black_gray: None,
            framing: None,
            accept_framing: false,
            watch: None,
            detail: None,
            blank_since: None,
            waiting_real: false,
            sign_at: None,
            after_blank: false,
            white_lively: false,
            pair_contrast: [None; 2],
            reshot: false,
            began: now,
            care: Care::Auto,
            careful: false,
            light: None,
            carefully: Vec::new(),
            pace: None,
            tally: sync::Tally::default(),
            last_pattern: None,
            preview: None,
            story: story::Story::default(),
            dimming: dimming::Dimming::default(),
            camera_set: camera_set::CameraSet::default(),
            taping: taping::Taping::default(),
            workers: Vec::new(),
            hold_decoding_for_test: false,
            purpose: Purpose::Room,
            scans: Vec::new(),
            kept_on_stop: Vec::new(),
            left_on_stop: Vec::new(),
            rematches: None,
            comparing: compare::Comparing::No,
            reviewed: false,
            told: String::new(),
            drifts: Vec::new(),
            problems: Vec::new(),
            restore_open: editor.open_outputs.clone(),
            phase,
            root,
            staged: Vec::new(),
            extras: extra_cams_of(editor),
            multicam: None,
            held: None,
            tag_tracker: super::tag::TagTracker::new(camera),
            steady_beat: None,
            stream_fallback: false,
            colour_probe: super::wall_return_io::ColourProbe::default(),
            walk: super::walk_views::WalkTracker::default(),
            second_pass: second_pass_run::SecondPassState::default(),
            metric_depth: None,
        }
    }

    /// Attaches an optional metric 3D depth snapshot captured at scan start.
    #[must_use]
    pub fn with_metric_depth(
        mut self,
        depth: Option<lumap_vision::metric_depth::MetricDepthMap>,
    ) -> Self {
        self.metric_depth = depth;
        self
    }

    /// Patterns taken on the clock after colour-tag fallback for the main camera.
    #[must_use]
    pub const fn tag_on_clock_count(&self) -> u32 {
        self.tag_tracker.on_clock_count()
    }

    /// True when the main camera fell back from colour marks to `Detail` and the clock.
    #[must_use]
    pub const fn tag_is_fallback(&self) -> bool {
        self.tag_tracker.is_fallback()
    }

    /// True while taking the six plain colour photos at the end of a full scan.
    #[must_use]
    pub fn measuring_colour(&self) -> bool {
        self.colour_probe.is_active()
    }

    /// True while running the single shared second pass (`one-second-pass`).
    #[must_use]
    pub fn second_pass_active(&self) -> bool {
        self.second_pass.is_active()
    }

    /// Plain-English progress line shown while the second pass runs.
    #[must_use]
    pub fn second_pass_line(&self) -> Option<&'static str> {
        self.second_pass.progress_line()
    }

    /// Shown once if motion forces a second-pass pair to be repeated.
    #[must_use]
    pub fn second_pass_moved_line(&self) -> Option<&'static str> {
        self.second_pass.moved_line()
    }

    /// Estimated remaining time for the active second-pass round.
    #[must_use]
    pub fn second_pass_eta(&self) -> Option<Duration> {
        self.second_pass.eta(self.lag.unwrap_or_default())
    }

    /// Current one-based round of the second pass (`0` if not yet started).
    #[must_use]
    pub const fn second_pass_round(&self) -> u8 {
        self.second_pass.round()
    }

    /// `(captured, total)` photo counts for the active second-pass round.
    #[must_use]
    pub fn second_pass_photos(&self) -> (usize, usize) {
        self.second_pass.photos_progress()
    }

    /// Cells deferred to the single-box close-up fallback.
    #[must_use]
    pub fn second_pass_fallback_boxes(&self) -> &[(u32, u32)] {
        self.second_pass.fallback_boxes()
    }

    /// Enables or disables automatic second-pass capture on this session.
    pub fn set_second_pass_enabled(&mut self, enabled: bool) {
        self.second_pass.set_enabled(enabled);
    }

    /// Measured steady-beat interval for this projector, if the camera is steady enough.
    #[must_use]
    pub const fn steady_beat(&self) -> Option<Duration> {
        self.steady_beat
    }

    /// True when this camera fell back from steady-beat mode to waiting per pattern.
    #[must_use]
    pub const fn stream_fallback(&self) -> bool {
        self.stream_fallback
    }

    /// Evaluates steady-beat eligibility from the lag spread measured over the first 5 patterns.
    pub(super) fn evaluate_steady_beat(&mut self, frame_rate_hz: f64) {
        if self.steady_beat.is_some() || self.stream_fallback || self.lags.len() < 3 {
            return;
        }
        let min_lag = self.lags.iter().copied().min().unwrap_or(Duration::ZERO);
        let max_lag = self.lags.iter().copied().max().unwrap_or(Duration::ZERO);
        let spread = max_lag.saturating_sub(min_lag);
        if let Some(beat) = super::stream::choose_beat(frame_rate_hz, spread) {
            self.steady_beat = Some(beat);
        } else {
            self.stream_fallback = true;
            log::info!(target: "lumap::scan", "{}: {}", self.camera, super::stream::FALLBACK_NOTE);
        }
    }

    /// Where it is.
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// Whether this scan updates the show or only a single walkaround spot.
    pub fn purpose(&self) -> &Purpose {
        &self.purpose
    }

    /// True once it stopped, for whatever reason.
    pub fn finished(&self) -> bool {
        matches!(
            self.phase,
            Phase::Done | Phase::Failed(_) | Phase::Cancelled
        )
    }

    /// Progress for the sheet.
    pub fn progress(&self) -> Progress {
        let (projector, frames) = self
            .projectors
            .get(self.current.min(self.projectors.len().saturating_sub(1)))
            .map_or((String::new(), 0), |(id, w, h)| {
                (id.clone(), self.code_for(*w, *h).frames().len())
            });
        Progress {
            projector,
            index: self.current.min(self.projectors.len()),
            of: self.projectors.len(),
            frame: self.frame,
            frames,
            phase: self.phase.clone(),
            careful: self.careful,
        }
    }

    /// Drift reports of a finished drift check.
    pub fn drifts(&self) -> &[DriftReport] {
        &self.drifts
    }

    /// What the framing check found for the projector being scanned.
    pub fn framing(&self) -> Option<&lumap_vision::framing::Framing> {
        self.framing.as_ref()
    }

    /// The picture filling in as stripes are read.
    pub fn preview(&self) -> Option<&super::preview::Preview> {
        self.preview.as_ref()
    }

    /// After fixing the camera: photographs white and black again and checks again.
    pub fn retry(&mut self) {
        if matches!(self.phase, Phase::Adjust(_)) {
            self.phase = Phase::Showing;
            self.code = None;
            self.decoder = None;
            self.shown = false;
            self.framing = None;
            self.preview = None;
            self.dimming.again();
            self.set_camera_again();
        }
    }

    /// Forces the scan into `Phase::Adjust` for headless UI layout regression tests.
    #[doc(hidden)]
    pub fn set_adjust_for_test(&mut self, advice: Vec<String>) {
        self.phase = Phase::Adjust(advice);
    }

    /// Forces the scan into `Phase::Adjust` as it stands when the camera sees nothing of the
    /// projector, for headless tests of who may answer it.
    #[doc(hidden)]
    pub fn set_blind_for_test(&mut self) {
        let dark = Gray::new(8, 8);
        let framing = lumap_vision::framing::check(&dark, &dark);
        let advice = framing
            .problems
            .iter()
            .map(lumap_vision::framing::Problem::advice)
            .collect();
        self.framing = Some(framing);
        self.phase = Phase::Adjust(advice);
    }

    /// Forces the scan into `Phase::Adjust` with a specific [`Framing`], for headless UI tests.
    #[doc(hidden)]
    pub fn set_framing_for_test(&mut self, framing: lumap_vision::framing::Framing) {
        let advice = framing
            .problems
            .iter()
            .filter(|p| p.pauses())
            .map(lumap_vision::framing::Problem::advice)
            .collect();
        self.framing = Some(framing);
        self.phase = Phase::Adjust(advice);
    }

    /// Forces the scan into `Phase::Done` for headless UI tests of the results.
    #[doc(hidden)]
    pub fn set_done_for_test(&mut self) {
        self.phase = Phase::Done;
    }

    /// Forces the scan into `Phase::Decoding` for headless UI tests of stopping while decoding.
    #[doc(hidden)]
    pub fn set_decoding_for_test(&mut self) {
        self.phase = Phase::Decoding;
        self.hold_decoding_for_test = true;
    }

    /// Forces the scan into `Phase::Failed(why)` for headless UI tests of failure recovery.
    #[doc(hidden)]
    pub fn set_failed_for_test(&mut self, why: impl Into<String>) {
        self.phase = Phase::Failed(why.into());
    }

    /// Stages one finished projector scan while the session keeps running, for headless tests
    /// of stopping a multi-projector scan mid-way.
    #[doc(hidden)]
    pub fn add_finished_for_test(&mut self, mut scan: ScanData) -> Result<(), String> {
        scan.folder = super::folders::staging(&self.root.join(&scan.projector));
        scan.save(&scan.camera_photo())?;
        self.staged.push(scan.folder.clone());
        self.scans.push(scan);
        Ok(())
    }

    /// Lands `scan` as this session's finished new scan, written beside the show's own as a
    /// real one is and not taken in yet, for headless tests of what taking it in does.
    #[doc(hidden)]
    pub fn land_for_test(&mut self, mut scan: ScanData) -> Result<(), String> {
        scan.folder = super::folders::staging(&self.root.join(&scan.projector));
        scan.save(&scan.camera_photo())?;
        self.staged.push(scan.folder.clone());
        self.scans.push(scan);
        self.phase = Phase::Done;
        Ok(())
    }

    /// Sets finished drift reports for headless UI tests of the drift results sheet.
    #[doc(hidden)]
    pub fn set_drifts_for_test(&mut self, drifts: Vec<DriftReport>) {
        self.drifts = drifts;
        self.phase = Phase::Done;
    }

    /// Scans with the camera as it is, problems and all. Refuses when the camera sees none of
    /// the projector's light (`Problem::Blind`) so it cannot silently loop back to aiming.
    pub fn accept(&mut self) {
        if !matches!(self.phase, Phase::Adjust(_)) {
            return;
        }
        if self.walk.is_active() {
            self.accept_from_walk();
            return;
        }
        let blind = self.framing.as_ref().is_some_and(|f| {
            f.problems
                .iter()
                .any(lumap_vision::framing::Problem::is_blocking)
        });
        if blind {
            self.accept_framing = false;
            return;
        }
        self.accept_framing = true;
        self.phase = Phase::Showing;
        self.shown = false;
        self.led = None;
        self.half_settle_started = None;
        self.half_settle_anchor = None;
        self.half_settle_stable_since = None;
        self.half_settle_done = false;
        self.half_settle_unstable = false;
    }

    /// True while the half-lit settle pattern is up letting camera auto-exposure settle.
    #[must_use]
    pub fn settling_camera(&self) -> bool {
        self.phase == Phase::Showing && self.half_settle_started.is_some() && !self.half_settle_done
    }

    /// Progress line while waiting for camera auto-exposure to settle before stripes start.
    #[must_use]
    pub fn settle_line(&self) -> Option<&'static str> {
        self.settling_camera().then_some(SETTLING_LINE)
    }

    /// True if camera brightness failed to hold within 2% during the half-lit settle lead-in.
    #[must_use]
    pub fn brightness_unstable(&self) -> bool {
        self.half_settle_unstable
    }

    /// Plain-English note when camera brightness kept shifting during settle lead-in.
    #[must_use]
    pub fn settle_note(&self) -> Option<&'static str> {
        self.half_settle_unstable
            .then_some(BRIGHTNESS_UNSTABLE_NOTE)
    }

    /// Projectors that could not be scanned, and why (the others still were).
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// The camera's measured lag behind the projectors.
    pub fn lag(&self) -> Option<Duration> {
        self.lag
    }

    /// How each extra camera stands: its lag, and why it was left out if it was. Empty on a
    /// one-camera rig.
    pub fn extra_cameras(&self) -> Vec<super::extra_cams::ExtraCam> {
        self.extras.status()
    }

    /// The extra cameras the scan lost on the way, and why, in words. The scan finished without
    /// them.
    pub fn lost_cameras(&self) -> Vec<String> {
        self.extras.lost()
    }

    /// How unevenly the camera lags (see `sync::jitter`).
    pub fn jitter(&self) -> Duration {
        sync::jitter(&self.lags)
    }

    /// True while the camera sends a blank picture instead of the room and the scan waits.
    pub fn camera_blank(&self) -> bool {
        self.blank_since.is_some() && self.phase == Phase::Showing
    }

    /// True while the scan waits for its camera to start.
    pub fn camera_starting(&self) -> bool {
        self.camera_wait.is_some() && self.phase == Phase::Showing
    }

    /// True while waiting for a camera's first real room picture (starting, black, or sign).
    pub fn waiting_for_camera(&self) -> bool {
        self.phase == Phase::Showing
            && (self.camera_blank()
                || self.camera_starting()
                || self.live_since.is_none()
                || self.waiting_real)
    }

    /// Why the camera has not started, while the scan waits for it and the camera said why.
    pub fn camera_problem(&self) -> Option<&str> {
        self.camera_problem.as_deref()
    }

    /// Projectors whose finished scans were kept when a multi-projector scan was stopped.
    #[must_use]
    pub fn kept_on_stop(&self) -> &[String] {
        &self.kept_on_stop
    }

    /// Projectors still unscanned when a multi-projector scan was stopped.
    #[must_use]
    pub fn left_on_stop(&self) -> &[String] {
        &self.left_on_stop
    }

    /// Stops it, putting the projectors back the way they were. A full room scan with finished
    /// projectors keeps those finished scans instead of deleting them.
    pub fn cancel(&mut self, editor: &mut Editor) {
        self.hold_decoding_for_test = false;
        self.second_pass.reset();
        if self.comparing() {
            self.reject();
            return;
        }
        if !self.finished() {
            if self.purpose == Purpose::Room
                && self.kind == Kind::Full
                && !self.scans.is_empty()
                && self.not_for(editor).is_none()
            {
                self.keep_finished_on_stop(editor);
            } else {
                self.discard_staged();
            }
            self.phase = Phase::Cancelled;
        } else if self.phase == Phase::Cancelled {
            self.discard_staged();
        }
        self.restore(editor);
    }

    /// Puts the new scan away without taking it into the show: every projector keeps the scan
    /// it had, on disk and in the show. Only a finished room scan not taken in yet.
    pub fn reject(&mut self) {
        let nothing = self.scans.is_empty() && !self.comparing();
        if self.phase != Phase::Done || self.purpose != Purpose::Room || nothing {
            return;
        }
        self.scans.clear();
        self.comparing = compare::Comparing::No;
        self.rematches = None;
        self.discard_staged();
        self.phase = Phase::Cancelled;
    }

    /// Removes the folders this scan's new scans were written in that were not put in place
    /// of a projector's own (a scan put in place is no longer there), and the photos being
    /// kept.
    fn discard_staged(&mut self) {
        self.tape_gone();
        for staged in &self.staged {
            if let Err(e) = super::folders::remove_inside(staged, &self.root) {
                log::warn!(
                    "a scan that was not kept stays at {}: {e}",
                    staged.display()
                );
            }
        }
    }

    fn code_for(&self, w: u32, h: u32) -> GrayCode {
        match self.kind {
            Kind::Drift => GrayCode::coarse(w, h, DRIFT_BITS),
            Kind::Full | Kind::Realign if self.careful => lumap_vision::careful::code(w, h),
            Kind::Full | Kind::Realign => GrayCode::new(w, h),
        }
    }

    fn fail(&mut self, editor: &mut Editor, why: &str) {
        self.walk.reset_all();
        self.phase = Phase::Failed(why.to_string());
        self.discard_staged();
        self.restore(editor);
    }

    fn restore(&mut self, editor: &mut Editor) {
        self.walk.stop();
        self.camera_set.give_back();
        if self.rereading() {
            // It lit no wall and opened no window: whatever is up is somebody else's.
            return;
        }
        editor.scan_pattern = None;
        editor.open_outputs.clone_from(&self.restore_open);
    }
}

impl Drop for ScanSession {
    /// A scan put away, or replaced by the next, takes the new scans nobody took in with it.
    fn drop(&mut self) {
        self.discard_staged();
    }
}

#[path = "adopt.rs"]
mod adopt;
pub use adopt::viewpoints_left;
#[path = "camera_set.rs"]
mod camera_set;
pub use camera_set::longest_to_set_camera;
#[path = "careful.rs"]
pub mod careful;
#[path = "checks.rs"]
mod checks;
#[path = "compare.rs"]
mod compare;
#[path = "dimming.rs"]
mod dimming;
#[path = "how_long.rs"]
pub mod how_long;
#[path = "second_pass_run.rs"]
mod second_pass_run;
#[path = "session_tick.rs"]
mod session_tick;
#[path = "story.rs"]
pub mod story;
#[path = "taping.rs"]
mod taping;
pub use taping::{Keeping, SHOW_RUNNING as REREAD_IN_SHOW};
#[path = "verify.rs"]
mod verify;
#[path = "workers.rs"]
mod workers;

#[cfg(test)]
#[path = "again_tests.rs"]
mod again_tests;
#[cfg(test)]
#[path = "keep_tests.rs"]
mod keep_tests;
#[cfg(test)]
#[path = "session_more_tests.rs"]
mod more_tests;
#[cfg(test)]
#[path = "session_multicam_tests.rs"]
mod multicam_tests;
#[cfg(test)]
#[path = "save_as_tests.rs"]
mod save_as_tests;
#[cfg(test)]
#[path = "session_second_pass_tests.rs"]
mod second_pass_tests;
#[cfg(test)]
#[path = "takes_tests.rs"]
mod takes_tests;
#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "turn_run_tests.rs"]
mod turn_run_tests;
#[cfg(test)]
#[path = "unused_back_tests.rs"]
mod unused_back_tests;
#[cfg(test)]
#[path = "unused_tests.rs"]
pub(crate) mod unused_tests;
