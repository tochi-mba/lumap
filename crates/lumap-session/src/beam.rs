//! Beam dimming: a side camera that scanned a projector watches its beam, and the
//! light is turned off where somebody stands in it.
//!
//! A worker thread per camera compares each new picture with what the camera should see of the
//! empty room under what the projector has been showing, and leaves a raster for the frame loop,
//! which only ever reads the newest one ([`BeamWatch::judge`] / [`BeamWatch::judge_verdict`]).
//! Nothing waits on the camera.
//!
//! All rules follow owner decision D1:
//! - Unsure counts as somebody there: places the camera cannot see, that are too dark for a
//!   shadow to show, or whose picture is changing fast are held at 30 % (`DIM_30`), never full.
//! - Before the first judgement ever and while a scan loads, the projector stays dark (`dark()`).
//! - When a camera that had already judged a scan is lost (stopped, frozen, held off, or turned
//!   since its scan), owner decision D1 dims the wall to 30 % (`DIM_30`) while keeping every
//!   place where somebody stood dark for `Hold`'s wait.
//! - One connected shape covering over 45 % of the watched picture (somebody right at the lens,
//!   or a room light switched on) takes the whole picture to 10 % (`DIM_10`) at once, with the
//!   detected shape kept dark.
//! - Dark comes at once; light rises from dark to full in no less than 0.5 s on the frame clock
//!   ([`ramp::RasterRamp`]).
//! - Blackout always wins.

#[path = "beam_judge.rs"]
pub mod judge;
#[path = "beam_ramp.rs"]
pub mod ramp;

pub use judge::{
    delay_mode, delay_note, grow_cells, grow_cells_for_lag, is_weak_projector,
    is_weak_projector_parts, patch_width_m, DelayMode, PersonHold,
};
pub use lumap_vision::beam_main_watch::{
    worst_measured_lag, WatchCameraRole, BESIDE_PROJECTOR_NOTE, BLACKOUT_WINS_NOTE,
    MAIN_CAMERA_HELD_NOTE, UNSURE_DIM_NOTE,
};
pub use ramp::{
    both, climb_rise_secs, dark, dim_10, dim_30, window_width_secs, CLEAR, DARK, DIM_10, DIM_30,
    MAX_FRAME_RISE_STEP_SECS, MAX_SWITCHES_PER_SEC, RECENT_PERSON_SECS, RISE_SECS,
};

use crate::scan::multicam::AuxScanView;
use crate::scan::ScanData;
use judge::{EmptyRoom, Seen};
use lumap_core::geom::Vec2;
use lumap_render::scene::BeamRaster;
use lumap_render::Scene;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use lumap_vision::{shadow, Gray};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Slot id used for the show's synthesized main camera slot when `views` has no `Main` entry.
pub const MAIN_SLOT_ID: &str = "main";

/// The raster's size across a projector's frame.
pub const RASTER: (u32, u32) = (160, 90);
/// A judgement older than this is treated as a lost camera.
pub const STALE: Duration = Duration::from_secs(1);
/// How often the worker is told what a projector shows.
pub const NOTE_EVERY: Duration = Duration::from_millis(100);
/// Seconds light stays off after somebody was last seen there.
pub const HOLD: f64 = 3.0;
/// The longest that wait grows to.
const HOLD_MAX: f64 = 30.0;
/// Seconds after light came back, on top of the camera's lag, in which somebody seen there
/// again was there all along.
const RELAPSE: f64 = 2.0;
/// How far, in seconds, the camera's measured lag may be out.
const LAG_SLACK: f64 = 0.35;
/// The lag allowed for when the scan did not measure one.
const LAG_UNKNOWN: f64 = 1.5;
/// The camera's picture is judged at most this many pixels across.
const ACROSS: u32 = 320;

/// Renders `scene` to a luma image at [`RASTER`] resolution for show-jump limiting.
#[must_use]
pub fn scene_luma(scene: &Scene) -> Gray {
    crate::room::shadows::luma(scene, RASTER)
}

/// Borrowed view of either an [`AuxScanView`] (second or audience camera) or a main camera's
/// [`ScanData`] itself, so any scanned camera can drive beam dimming identically.
#[derive(Clone, Copy)]
pub struct BeamScanView<'a> {
    /// Camera's white-lit room image.
    pub white: &'a Gray,
    /// Camera's black-lit room image.
    pub black: &'a Gray,
    /// Camera-to-projector correspondence.
    pub corr: &'a lumap_vision::correspondence::Correspondence,
    /// Projector-to-camera map.
    pub map: &'a lumap_vision::correspondence::ProjectorMap,
    /// Orientation of the camera image at scan time.
    pub view: lumap_core::camview::CameraView,
    /// Measured lag in milliseconds (`0` when unmeasured).
    pub lag_ms: u64,
}

impl<'a> BeamScanView<'a> {
    /// Wraps an auxiliary (`SecondView` or `AudienceView`) scan view.
    #[must_use]
    pub const fn from_aux(aux: &'a AuxScanView) -> Self {
        Self {
            white: &aux.white,
            black: &aux.black,
            corr: &aux.corr,
            map: &aux.map,
            view: aux.stats.view,
            lag_ms: aux.lag_ms,
        }
    }

    /// Wraps the main camera's own scan data, supplying its measured lag from `scan/times.rs`.
    #[must_use]
    pub const fn from_main(scan: &'a ScanData, lag_ms: u64) -> Self {
        Self {
            white: &scan.white,
            black: &scan.black,
            corr: &scan.corr,
            map: &scan.map,
            view: scan.stats.view,
            lag_ms,
        }
    }

    /// Looks up the scan view belonging to `camera_id` in `scan`, falling back to `scan` itself
    /// when `is_main` is true and the scan matches the main camera.
    #[must_use]
    pub fn for_slot(
        scan: &'a ScanData,
        camera_id: &str,
        is_main: bool,
        camera_key: &str,
        main_lag_ms: u64,
    ) -> Option<Self> {
        if let Some(aux) = scan.views.get(camera_id) {
            return Some(Self::from_aux(aux));
        }
        let matches_main = is_main
            && (camera_id == MAIN_SLOT_ID
                || scan.stats.camera.is_empty()
                || scan.stats.camera == camera_key);
        matches_main.then(|| Self::from_main(scan, main_lag_ms))
    }
}

/// A camera's view of one projector, made small and ready to judge pictures with.
struct SideView {
    /// How many camera pixels go into one judged pixel, each way.
    step: u32,
    camera: (u32, u32),
    white: Gray,
    black: Gray,
    /// The projector pixel each judged pixel sees, as a share of the frame.
    projector: Vec<Option<Vec2>>,
    /// The judged pixel that sees each raster pixel.
    cells: Vec<Option<(u32, u32)>>,
    /// Whether each raster pixel is watched by the camera.
    watched: Vec<bool>,
}

impl SideView {
    fn new_from(view: &BeamScanView<'_>) -> Option<Self> {
        let camera = (view.white.width, view.white.height);
        if camera.0 == 0
            || camera.1 == 0
            || (view.black.width, view.black.height) != camera
            || (view.corr.cam_w, view.corr.cam_h) != camera
            || view.corr.proj_w == 0
            || view.corr.proj_h == 0
        {
            return None;
        }
        let step = camera.0.div_ceil(ACROSS).max(1);
        let white = shrink(view.white, step);
        let (w, h) = (white.width, white.height);
        let (pw, ph) = (f64::from(view.corr.proj_w), f64::from(view.corr.proj_h));
        let projector = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let at = |v: u32, end: u32| (v * step + step / 2).min(end - 1);
                view.corr
                    .get(at(x, camera.0), at(y, camera.1))
                    .map(|p| Vec2::new(p.x / pw, p.y / ph))
            })
            .collect();
        let (mw, mh) = (f64::from(view.map.proj_w), f64::from(view.map.proj_h));
        let cells: Vec<Option<(u32, u32)>> = (0..RASTER.1)
            .flat_map(|y| (0..RASTER.0).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = Vec2::new(
                    (f64::from(x) + 0.5) / f64::from(RASTER.0) * mw,
                    (f64::from(y) + 0.5) / f64::from(RASTER.1) * mh,
                );
                let c = view.map.sample(p)?;
                let (cx, cy) = (c.x.max(0.0) as u32 / step, c.y.max(0.0) as u32 / step);
                (cx < w && cy < h).then_some((cx, cy))
            })
            .collect();
        let watched = cells.iter().map(Option::is_some).collect();
        Some(Self {
            step,
            camera,
            black: shrink(view.black, step),
            white,
            projector,
            cells,
            watched,
        })
    }

    #[cfg(test)]
    fn new(view: &AuxScanView) -> Option<Self> {
        Self::new_from(&BeamScanView::from_aux(view))
    }

    /// What the camera should see of the empty room while the projector shows `shown`.
    fn expected(&self, shown: &Gray) -> Gray {
        let projected = Gray::from_fn(self.white.width, self.white.height, |x, y| {
            self.projector[y as usize * self.white.width as usize + x as usize].map_or(0, |p| {
                shown
                    .sample(p.x * f64::from(shown.width), p.y * f64::from(shown.height))
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
        });
        shadow::expected(&self.white, &self.black, &projected)
    }

    /// Classifies every raster cell into [`Seen`].
    fn judge_cells(&self, observed: &Gray, empty: &EmptyRoom<'_>) -> Vec<Seen> {
        let usual = shadow::ShadowSettings::default();
        let settings = shadow::ShadowSettings {
            min_area: (usual.min_area / (self.step * self.step)).max(4),
            ..usual
        };
        judge::judge(observed, empty, &self.cells, &settings)
    }
}

/// `g` with each `step` by `step` square averaged into one pixel.
fn shrink(g: &Gray, step: u32) -> Gray {
    if step <= 1 {
        return g.clone();
    }
    Gray::from_fn(g.width.div_ceil(step), g.height.div_ceil(step), |x, y| {
        let (mut sum, mut n) = (0u32, 0u32);
        for yy in y * step..((y + 1) * step).min(g.height) {
            for xx in x * step..((x + 1) * step).min(g.width) {
                sum += u32::from(g.get(xx, yy));
                n += 1;
            }
        }
        (sum / n.max(1)) as u8
    })
}

/// How much of a projector's frame `view`'s camera can watch, `0..=1`.
#[must_use]
pub fn watched_share(view: &AuxScanView) -> f64 {
    watched_share_view(&BeamScanView::from_aux(view))
}

/// How much of a projector's frame any [`BeamScanView`] (main, second, or audience) can watch,
/// `0..=1`.
#[must_use]
pub fn watched_share_view(view: &BeamScanView<'_>) -> f64 {
    SideView::new_from(view).map_or(0.0, |v| {
        v.cells.iter().flatten().count() as f64 / v.cells.len().max(1) as f64
    })
}

/// True when `view`'s projector contrast is too weak to clear 30 % automatically.
#[must_use]
pub fn is_weak_projector_view(view: &BeamScanView<'_>) -> bool {
    is_weak_projector_parts(view.white, view.black, view.corr)
}

/// Keeps light off for a while where somebody was seen (see the module's words).
struct Hold {
    /// When light comes (or came) back to each raster pixel.
    until: Vec<f64>,
    wait: Vec<f64>,
    relapse: f64,
}

impl Hold {
    fn new(lag: f64) -> Self {
        let n = RASTER.0 as usize * RASTER.1 as usize;
        Self {
            until: vec![f64::NEG_INFINITY; n],
            wait: vec![HOLD; n],
            relapse: lag + RELAPSE,
        }
    }

    /// The pixels to keep dark at `t` seconds, when somebody is seen in `seen`.
    fn update(&mut self, seen: &[bool], t: f64) -> Vec<bool> {
        for (i, seen) in seen.iter().enumerate() {
            if !*seen {
                continue;
            }
            if t >= self.until[i] {
                self.wait[i] = if t - self.until[i] < self.relapse {
                    (self.wait[i] * 2.0).min(HOLD_MAX)
                } else {
                    HOLD
                };
            }
            self.until[i] = t + self.wait[i];
        }
        self.until.iter().map(|until| *until > t).collect()
    }

    /// Remaining hold duration per pixel, dilated by `grow` so the full dark patch stays
    /// protected if the camera is lost while somebody is still held.
    fn remaining_grown(&self, t: f64, grow: usize) -> Vec<f32> {
        let (w, h) = (RASTER.0 as usize, RASTER.1 as usize);
        let mut out = vec![0.0f32; w * h];
        for (i, &until) in self.until.iter().enumerate() {
            let rem = (until - t).max(0.0) as f32;
            if rem <= 0.0 {
                continue;
            }
            let (x, y) = (i % w, i / w);
            for yy in y.saturating_sub(grow)..=(y + grow).min(h - 1) {
                let row = yy * w;
                for dst in &mut out[row + x.saturating_sub(grow)..=row + (x + grow).min(w - 1)] {
                    *dst = dst.max(rem);
                }
            }
        }
        out
    }
}

/// Fills `data` with [`DARK`] everywhere within `grow` pixels of a `true` entry in `dark`.
fn grow_dark(data: &mut [u8], dark_mask: &[bool], grow: usize) {
    let (w, h) = (RASTER.0 as usize, RASTER.1 as usize);
    for (i, _) in dark_mask.iter().enumerate().filter(|(_, d)| **d) {
        let (x, y) = (i % w, i / w);
        for yy in y.saturating_sub(grow)..=(y + grow).min(h - 1) {
            let row = yy * w;
            data[row + x.saturating_sub(grow)..=row + (x + grow).min(w - 1)].fill(DARK);
        }
    }
}

/// Detail returned by [`Judge::look_detail`].
struct LookResult {
    raster: BeamRaster,
    self_rising: Vec<bool>,
    person_seen: bool,
    very_close: bool,
    remaining_secs: Vec<f32>,
}

/// Judges one projector's beam, picture by picture. Times are seconds on any one clock.
struct Judge {
    view: SideView,
    lag: Option<f64>,
    mode: DelayMode,
    grow: usize,
    /// What the camera should see of what was shown (dimming included), oldest first.
    shown: VecDeque<(f64, Gray)>,
    /// What the camera should see of the undimmed show, oldest first.
    show_only: VecDeque<(f64, Gray)>,
    hold: Hold,
    prev_seen: Vec<bool>,
    move_until: f64,
}

impl Judge {
    fn new_from(view: &BeamScanView<'_>) -> Option<Self> {
        let lag = (view.lag_ms > 0).then(|| view.lag_ms as f64 / 1000.0);
        let eff_lag = lag.unwrap_or(LAG_UNKNOWN);
        let n = RASTER.0 as usize * RASTER.1 as usize;
        Some(Self {
            view: SideView::new_from(view)?,
            lag,
            mode: delay_mode(view.lag_ms),
            grow: grow_cells_for_lag(eff_lag, RASTER.0),
            shown: VecDeque::new(),
            show_only: VecDeque::new(),
            hold: Hold::new(eff_lag),
            prev_seen: vec![false; n],
            move_until: f64::NEG_INFINITY,
        })
    }

    #[cfg(test)]
    fn new(view: &AuxScanView) -> Option<Self> {
        Self::new_from(&BeamScanView::from_aux(view))
    }

    /// The projector shows `picture` (luma, the whole frame) from `t` on.
    #[cfg(test)]
    fn note(&mut self, t: f64, picture: &Gray) {
        self.note_with_show(t, picture, picture);
    }

    /// The projector shows `dimmed` (actual output with dimming) while the undimmed show is
    /// `show`, from `t` on.
    fn note_with_show(&mut self, t: f64, dimmed: &Gray, show: &Gray) {
        self.shown.push_back((t, self.view.expected(dimmed)));
        self.show_only.push_back((t, self.view.expected(show)));
        let oldest = self.window(t).0;
        // The last picture from before the window is what its start showed.
        while self.shown.get(1).is_some_and(|(at, _)| *at <= oldest) {
            self.shown.pop_front();
        }
        while self.show_only.get(1).is_some_and(|(at, _)| *at <= oldest) {
            self.show_only.pop_front();
        }
    }

    /// Between which times what a picture that arrives at `t` shows was on the wall.
    fn window(&self, t: f64) -> (f64, f64) {
        match self.lag {
            Some(lag) => (t - lag - LAG_SLACK, (t - lag + LAG_SLACK).min(t)),
            None => (t - LAG_UNKNOWN, t),
        }
    }

    /// Where the light must be off or dimmed, by the camera's picture `observed` at `t`.
    #[cfg(test)]
    fn look(&mut self, t: f64, observed: &Gray) -> Option<BeamRaster> {
        self.look_detail(t, observed).map(|d| d.raster)
    }

    fn look_detail(&mut self, t: f64, observed: &Gray) -> Option<LookResult> {
        if (observed.width, observed.height) != self.view.camera {
            return None;
        }
        let (from, to) = self.window(t);
        let (dimmest, brightest) = envelope(&self.shown, from, to)?;
        let show_env = envelope(&self.show_only, from, to);
        let empty = EmptyRoom {
            dimmest: &dimmest,
            brightest: &brightest,
            black: &self.view.black,
            show_dimmest: show_env.as_ref().map(|(lo, _)| lo),
            show_brightest: show_env.as_ref().map(|(_, hi)| hi),
        };
        let small = shrink(observed, self.view.step);
        let verdicts = self.view.judge_cells(&small, &empty);
        let somebody: Vec<bool> = verdicts.iter().map(|v| *v == Seen::Somebody).collect();
        let cannot_tell: Vec<bool> = verdicts.iter().map(|v| *v == Seen::CannotTell).collect();
        let self_rising: Vec<bool> = verdicts.iter().map(|v| *v == Seen::SelfRising).collect();
        let person_seen = somebody.iter().any(|&v| v);
        let (w, h) = (RASTER.0 as usize, RASTER.1 as usize);
        let very_close = judge::very_close_component(&somebody, &self.view.watched, w, h);
        if self.mode == DelayMode::ShapeStandingDimMoving
            && judge::masks_show_motion(&self.prev_seen, &somebody)
        {
            self.move_until = t + judge::MOVE_HOLD_SECS;
        }
        self.prev_seen = somebody;
        let held = self.hold.update(&self.prev_seen, t);
        let any_held = held.iter().any(|&v| v);
        let remaining_secs = self.hold.remaining_grown(t, self.grow);

        let mut data = vec![CLEAR; w * h];
        if (self.mode == DelayMode::DimWhole && any_held)
            || (self.mode == DelayMode::ShapeStandingDimMoving && t < self.move_until)
        {
            data.fill(DIM_30);
        }
        for (dst, &unsure) in data.iter_mut().zip(&cannot_tell) {
            if unsure {
                *dst = (*dst).max(DIM_30);
            }
        }
        if very_close {
            data.fill(DIM_10);
        }
        // Hold's darkness always wins over 30 % and 10 %.
        grow_dark(&mut data, &held, self.grow);
        let raster = BeamRaster::new(RASTER.0, RASTER.1, data)?;
        Some(LookResult {
            raster,
            self_rising,
            person_seen,
            very_close,
            remaining_secs,
        })
    }
}

/// Dimmest and brightest frames in `history` covering `[from, to]`.
fn envelope(history: &VecDeque<(f64, Gray)>, from: f64, to: f64) -> Option<(Gray, Gray)> {
    let start = history.iter().rposition(|(at, _)| *at <= from)?;
    let (_, first) = history.get(start)?;
    let (mut dimmest, mut brightest) = (first.clone(), first.clone());
    for (_, g) in history
        .iter()
        .skip(start + 1)
        .take_while(|(at, _)| *at <= to)
    {
        for ((lo, hi), v) in dimmest
            .data
            .iter_mut()
            .zip(&mut brightest.data)
            .zip(&g.data)
        {
            *lo = (*lo).min(*v);
            *hi = (*hi).max(*v);
        }
    }
    Some((dimmest, brightest))
}

/// What the worker is to watch of one projector.
#[derive(Clone)]
pub struct Watched {
    /// The projector.
    pub projector: String,
    /// Its scan, with this camera's view in it.
    pub scan: Arc<ScanData>,
    /// What its window shows, the dimming included; `None` is black.
    pub scene: Option<Arc<Scene>>,
}

/// Outcome of reading a beam camera's latest judgement for a projector.
#[derive(Debug, Clone)]
pub enum BeamVerdict {
    /// Fresh judgement from the camera.
    Fresh {
        /// Target raster produced by the judge.
        raster: Arc<BeamRaster>,
        /// Pixels currently changing only because of lumap's own dimming ramp.
        self_rising: Arc<Vec<bool>>,
        /// Whether any person was seen in the latest camera picture.
        person_seen: bool,
        /// Whether one shape covered over 45 % of the watched picture (right at the lens).
        very_close: bool,
        /// Snapshot of Hold's dark wait so those places stay dark if the camera is lost.
        person_hold: Arc<PersonHold>,
    },
    /// Camera was lost after judging this scan at least once: 30 % overall by owner
    /// decision D1, keeping places where somebody stood dark for Hold's wait.
    Lost {
        /// Lost-camera raster (30 % overall, held person places dark).
        raster: Arc<BeamRaster>,
        /// Snapshot of Hold's dark wait.
        person_hold: Arc<PersonHold>,
    },
    /// No judgement has ever arrived for this scan: stay completely dark.
    Unjudged,
}

/// The newest judgement of one projector's beam, tied to the scan it was made from.
#[derive(Debug, Clone)]
struct Judged {
    at: Instant,
    scan: Arc<ScanData>,
    raster: Arc<BeamRaster>,
    self_rising: Arc<Vec<bool>>,
    person_seen: bool,
    very_close: bool,
    person_hold: Arc<PersonHold>,
}

#[derive(Default)]
struct Shared {
    watched: Mutex<Vec<Watched>>,
    shows: Mutex<HashMap<String, Option<Arc<Scene>>>>,
    judged: Mutex<HashMap<String, Judged>>,
    main_lag_ms: AtomicU64,
    stop: AtomicBool,
}

/// Source identity used by [`BeamWatch::start_with_source`] so main, second, and audience
/// cameras all resolve their scan view cleanly.
#[derive(Debug, Clone)]
pub struct WatchSource {
    /// Slot identifier (matches `scan.views` key, or [`MAIN_SLOT_ID`] for the main camera).
    pub camera_id: String,
    /// True when this camera owns the primary [`ScanData`] itself.
    pub is_main: bool,
    /// Hub device key matched against `scan.stats.camera` for main cameras.
    pub camera_key: String,
    /// Camera orientation at the moment this worker starts.
    pub view: lumap_core::camview::CameraView,
}

/// A camera's beam-dimming worker. Dropping it tells the thread to end and does not wait for it.
pub struct BeamWatch {
    shared: Arc<Shared>,
    stream: Arc<dyn CameraStream>,
    view: lumap_core::camview::CameraView,
    noted: Option<Instant>,
    last_watched: Vec<(String, Arc<ScanData>)>,
}

impl BeamWatch {
    /// Starts watching `stream`, the camera in slot `camera_id` oriented as `view`.
    #[must_use]
    pub fn start(
        camera_id: &str,
        view: lumap_core::camview::CameraView,
        stream: Arc<dyn CameraStream>,
    ) -> Self {
        Self::start_with_hold(camera_id, view, stream, Arc::new(AtomicBool::new(false)))
    }

    /// Starts watching `stream`, pausing the worker loop while `hold` is `true` (used by tests).
    #[must_use]
    pub fn start_with_hold(
        camera_id: &str,
        view: lumap_core::camview::CameraView,
        stream: Arc<dyn CameraStream>,
        hold: Arc<AtomicBool>,
    ) -> Self {
        Self::start_with_source(
            WatchSource {
                camera_id: camera_id.to_string(),
                is_main: camera_id == MAIN_SLOT_ID,
                camera_key: camera_id.to_string(),
                view,
            },
            stream,
            hold,
        )
    }

    /// Starts watching `stream` using full [`WatchSource`] identity (main, second, or audience).
    #[must_use]
    pub fn start_with_source(
        source: WatchSource,
        stream: Arc<dyn CameraStream>,
        hold: Arc<AtomicBool>,
    ) -> Self {
        let view = source.view;
        let shared = Arc::new(Shared::default());
        let (worker, watched) = (Arc::clone(&shared), Arc::clone(&stream));
        // A thread that cannot start never judges, and the projectors stay dark.
        if let Err(e) = std::thread::Builder::new()
            .name("lumap-beam".into())
            .spawn(move || run(&worker, &watched, &source, &hold))
        {
            log::warn!("beam dimming cannot watch: {e}");
        }
        Self {
            shared,
            stream,
            view,
            noted: None,
            last_watched: Vec::new(),
        }
    }

    /// Updates the measured lag (from `scan/times.rs`) used when judging a main camera's scan.
    pub fn set_main_lag_ms(&self, lag_ms: u64) {
        self.shared.main_lag_ms.store(lag_ms, Ordering::Relaxed);
    }

    /// The camera orientation this worker was started for.
    #[must_use]
    pub fn view(&self) -> lumap_core::camview::CameraView {
        self.view
    }

    /// True while `stream` is the one it watches: a camera started again is a new stream.
    #[must_use]
    pub fn watches(&self, stream: &Arc<dyn CameraStream>) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.stream), Arc::as_ptr(stream))
    }

    /// True when it is time to say again what the projectors show (see [`NOTE_EVERY`]).
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.noted
            .is_none_or(|at| now.saturating_duration_since(at) >= NOTE_EVERY)
    }

    /// True when `watched` (projector id + scan pointer) differs from what was last sent.
    #[must_use]
    pub fn watch_changed(&self, watched: &[(String, Arc<ScanData>)]) -> bool {
        if self.last_watched.len() != watched.len() {
            return true;
        }
        self.last_watched
            .iter()
            .zip(watched)
            .any(|((id_a, scan_a), (id_b, scan_b))| id_a != id_b || !Arc::ptr_eq(scan_a, scan_b))
    }

    /// Says what is to be watched and what each projector shows now. Any cached judgement for a
    /// projector that left or swapped its scan is dropped immediately.
    pub fn watch(&mut self, watched: Vec<Watched>, now: Instant) {
        self.watch_with_show(watched, HashMap::new(), now);
    }

    /// Like [`Self::watch`], also passing each projector's undimmed show scene so the judge can
    /// distinguish lumap's own dimming ramp from a real change in the show.
    pub fn watch_with_show(
        &mut self,
        watched: Vec<Watched>,
        shows: HashMap<String, Option<Arc<Scene>>>,
        now: Instant,
    ) {
        self.noted = Some(now);
        self.last_watched = watched
            .iter()
            .map(|w| (w.projector.clone(), Arc::clone(&w.scan)))
            .collect();
        self.shared
            .judged
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|id, j| {
                watched
                    .iter()
                    .any(|w| w.projector == *id && Arc::ptr_eq(&w.scan, &j.scan))
            });
        *self
            .shared
            .shows
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = shows;
        *self
            .shared
            .watched
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = watched;
    }

    /// Where `projector`'s light must be off now for `scan`, or `None` when nobody can say:
    /// no judgement yet, a judgement from another scan, an old one, or a camera that ended.
    #[must_use]
    pub fn judge(
        &self,
        projector: &str,
        scan: &Arc<ScanData>,
        now: Instant,
    ) -> Option<Arc<BeamRaster>> {
        match self.judge_verdict(projector, scan, now) {
            BeamVerdict::Fresh { raster, .. } => Some(raster),
            BeamVerdict::Lost { .. } | BeamVerdict::Unjudged => None,
        }
    }

    /// Full judgement state for `projector` and `scan`, distinguishing unjudged (stay dark)
    /// from a lost camera (30 % overall by owner decision D1, held person places dark).
    #[must_use]
    pub fn judge_verdict(
        &self,
        projector: &str,
        scan: &Arc<ScanData>,
        now: Instant,
    ) -> BeamVerdict {
        let judged = self
            .shared
            .judged
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(j) = judged.get(projector).filter(|j| Arc::ptr_eq(&j.scan, scan)) else {
            return BeamVerdict::Unjudged;
        };
        if self.stream.error().is_some() || now.saturating_duration_since(j.at) > STALE {
            return BeamVerdict::Lost {
                raster: Arc::new(j.person_hold.lost_raster_at(now)),
                person_hold: Arc::clone(&j.person_hold),
            };
        }
        BeamVerdict::Fresh {
            raster: Arc::clone(&j.raster),
            self_rising: Arc::clone(&j.self_rising),
            person_seen: j.person_seen,
            very_close: j.very_close,
            person_hold: Arc::clone(&j.person_hold),
        }
    }
}

impl Drop for BeamWatch {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// One projector as the worker keeps it.
struct Kept {
    scan: Arc<ScanData>,
    judge: Option<Judge>,
    /// The judge has been told what the projector shows, which is `scene` / `show_scene`.
    noted: bool,
    scene: Option<Arc<Scene>>,
    show_scene: Option<Arc<Scene>>,
}

fn same_scene(a: Option<&Arc<Scene>>, b: Option<&Arc<Scene>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

#[allow(clippy::too_many_lines)]
fn run(shared: &Shared, stream: &Arc<dyn CameraStream>, source: &WatchSource, hold: &AtomicBool) {
    let started = Instant::now();
    let mut kept: HashMap<String, Kept> = HashMap::new();
    let mut last_frame: Option<Arc<Frame>> = None;
    // Start after any frame taken before this worker (or before a camera turn/mirror).
    let mut seen = stream.frames_seen();
    let mut grey = Gray::default();
    while !shared.stop.load(Ordering::Relaxed) {
        if hold.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let watched = shared
            .watched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let shows = shared
            .shows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let main_lag_ms = shared.main_lag_ms.load(Ordering::Relaxed);
        kept.retain(|id, _| watched.iter().any(|w| w.projector == *id));
        for w in watched {
            let same = |k: &Kept| Arc::ptr_eq(&k.scan, &w.scan);
            if !kept.get(&w.projector).is_some_and(same) {
                let judge = BeamScanView::for_slot(
                    &w.scan,
                    &source.camera_id,
                    source.is_main,
                    &source.camera_key,
                    main_lag_ms,
                )
                .and_then(|v| Judge::new_from(&v));
                kept.insert(
                    w.projector.clone(),
                    Kept {
                        scan: Arc::clone(&w.scan),
                        judge,
                        noted: false,
                        scene: None,
                        show_scene: None,
                    },
                );
            }
            let Some(k) = kept.get_mut(&w.projector) else {
                continue;
            };
            let show_scene = shows
                .get(&w.projector)
                .cloned()
                .unwrap_or_else(|| w.scene.clone());
            if k.noted
                && same_scene(k.scene.as_ref(), w.scene.as_ref())
                && same_scene(k.show_scene.as_ref(), show_scene.as_ref())
            {
                continue;
            }
            if let Some(judge) = &mut k.judge {
                let t = started.elapsed().as_secs_f64();
                let picture = w
                    .scene
                    .as_ref()
                    .map_or_else(|| Gray::new(RASTER.0, RASTER.1), |s| scene_luma(s));
                let show_pic = match (&show_scene, &w.scene) {
                    (Some(a), Some(b)) if Arc::ptr_eq(a, b) => picture.clone(),
                    (None, None) => picture.clone(),
                    (Some(s), _) => scene_luma(s),
                    (None, _) => Gray::new(RASTER.0, RASTER.1),
                };
                judge.note_with_show(t, &picture, &show_pic);
            }
            k.noted = true;
            k.scene = w.scene;
            k.show_scene = show_scene;
        }
        let count = stream.frames_seen();
        let Some(frame) = (count != seen).then(|| stream.latest()).flatten() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        seen = count;
        // A phone that froze sends its last picture again and again: that says nothing.
        if last_frame.as_ref().is_some_and(|f| f.rgba == frame.rgba) {
            continue;
        }
        let at = Instant::now();
        let t = started.elapsed().as_secs_f64();
        grey.fill_from_rgba_slice(frame.width, frame.height, &frame.rgba);
        last_frame = Some(frame);
        let mut judged = shared.judged.lock().unwrap_or_else(PoisonError::into_inner);
        judged.retain(|id, _| kept.contains_key(id));
        for (id, k) in &mut kept {
            let Some(detail) = k.judge.as_mut().and_then(|j| j.look_detail(t, &grey)) else {
                continue;
            };
            let person_hold = Arc::new(PersonHold {
                width: RASTER.0,
                height: RASTER.1,
                at,
                remaining_secs: detail.remaining_secs,
            });
            judged.insert(
                id.clone(),
                Judged {
                    at,
                    scan: Arc::clone(&k.scan),
                    raster: Arc::new(detail.raster),
                    self_rising: Arc::new(detail.self_rising),
                    person_seen: detail.person_seen,
                    very_close: detail.very_close,
                    person_hold,
                },
            );
        }
    }
}

#[cfg(test)]
#[path = "beam_tests.rs"]
mod tests;
