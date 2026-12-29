//! The camera's live eyes: a worker thread that watches the newest camera frame and reports a
//! torch or laser spot, motion in each zone, people's shadows and hands, for paint, room effects,
//! Camera learn and gestures. The editor never waits on it: it reads the last report.
//!
//! The worker only runs while something wants it (a paint or room source, a zone or gesture
//! mapping, the lab), so an ordinary show pays nothing for the camera.

#![allow(clippy::struct_excessive_bools)]
#[path = "vision_catch.rs"]
mod catch;
#[path = "vision_clock.rs"]
pub mod clock;
#[path = "vision_depth.rs"]
mod depth_poll;
#[path = "vision_hands.rs"]
mod hand_runner;

pub use clock::{
    DelaySource, FrameClock, Sight, TakenStamp, Track, TrackState, WorldClock, WorldConfig,
    CARRY_ON_MAX_SECS, GLIDE_SECS, HISTORY_SECS, STEER_LAG_MAX_SECS,
};

use crate::hand_look::{Look, Looker};
use hand_runner::{map_mark, mask_for_hands, HandRunner};
use lumap_core::cammap::{PRESS_AT, RELEASE_AT};
use lumap_core::geom::Vec2;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::live_input::depth_bridge::DepthBridgeReceiver;
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::depth_input::{DepthIngestState, DepthReport};
use lumap_vision::expect::{Expect, ExpectedRange, ScanView};
use lumap_vision::gestures::{AlmostSign, GestureReading, HandPose};
use lumap_vision::hand_lead::HandLead;
use lumap_vision::motion::{MotionDetector, Stay};
use lumap_vision::spots::{SpotSettings, SpotTracker};
use lumap_vision::what_is_it::{CellShares, FurnitureNotice};
use lumap_vision::{shadow, Gray, Rgba};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What the worker should look for.
#[derive(Debug, Clone, Default)]
pub struct Wants {
    /// Track the brightest moving spot (paint with a light).
    pub spot: bool,
    /// Zones to measure: id, polygon (normalised camera coordinates), sensitivity.
    pub zones: Vec<(String, Vec<Vec2>, f64)>,
    /// Find shadows: for each scanned projector its white and black camera views and what it
    /// is projecting now (low resolution luma in projector space, and its size).
    pub shadows: Vec<ShadowInput>,
    /// Track hands and gestures.
    pub hands: bool,
    /// What each projector somebody paints on shows now, brightest channel, as the camera
    /// should see it: light the spot tracker must not take for the torch. Without it the
    /// tracker follows the paint it has just drawn.
    pub lit: Vec<ShadowInput>,
    /// Measure motion over the whole picture for room presence.
    pub presence: bool,
}

/// How often the room is looked at while nothing but presence asks.
const PRESENCE_EVERY: Duration = Duration::from_millis(200);

impl Wants {
    /// Nothing is asked but whether anybody is there, which needs no hurry.
    fn only_presence(&self) -> bool {
        self.presence
            && !self.spot
            && !self.hands
            && self.zones.is_empty()
            && self.shadows.is_empty()
    }
}

/// Motion over the whole camera picture, for room presence.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RoomMotion {
    /// How much moves, `0..=1`.
    pub energy: f64,
    /// Where it moves, in normalised camera coordinates.
    pub centre: Option<Vec2>,
}

/// What shadow finding needs for one projector.
#[derive(Clone)]
pub struct ShadowInput {
    /// The projector.
    pub projector: String,
    /// Camera view, projector white.
    pub white: Arc<Gray>,
    /// Camera view, projector black.
    pub black: Arc<Gray>,
    /// What the projector shows now, as the camera should see it (camera space luma).
    pub projected: Arc<Gray>,
    /// The light-paint canvases the projector shows, read as they are at each camera frame
    /// (see [`PaintFloor`]): the spot tracker's floor where paint is, sharper and newer than
    /// `projected`, which leaves them out.
    pub paint: Vec<PaintFloor>,
}

impl std::fmt::Debug for ShadowInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShadowInput")
            .field("projector", &self.projector)
            .field("paint", &self.paint.len())
            .finish_non_exhaustive()
    }
}

/// Where a camera pixel sees no canvas pixel.
pub const OFF_CANVAS: u32 = u32::MAX;

/// A paint canvas as the spot tracker reads it: the paint source's own newest frame, at the
/// size it draws, and which canvas pixel each camera pixel sees.
#[derive(Clone)]
pub struct PaintFloor {
    /// The paint source's newest frame, shared with the thread that draws it.
    pub frame: Arc<Mutex<Option<Arc<Frame>>>>,
    /// For each camera pixel, row by row, the index of the canvas pixel it sees, or
    /// [`OFF_CANVAS`].
    pub canvas_px: Arc<Vec<u32>>,
    /// The canvas size `canvas_px` indexes.
    pub canvas: (u32, u32),
}

/// Raises `floor` (camera space) to what the paint in `paint` lights each pixel to, through
/// the scan's `white` and `black` camera views: the brightest channel of the canvas pixel the
/// camera pixel sees and its neighbours, so a camera a pixel out of step still finds a thin
/// line where it is. A canvas that has not drawn yet, or is another size, adds nothing.
fn raise_to_paint(floor: &mut Gray, white: &Gray, black: &Gray, paint: &PaintFloor) {
    let frame = paint
        .frame
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let Some(frame) = frame else {
        return;
    };
    let (cw, ch) = paint.canvas;
    let n = floor.data.len();
    if (frame.width, frame.height) != (cw, ch)
        || frame.rgba.len() < cw as usize * ch as usize * 4
        || paint.canvas_px.len() != n
        || white.data.len() != n
        || black.data.len() != n
    {
        return;
    }
    let bright = |x: i64, y: i64| -> u8 {
        if x < 0 || y < 0 || x >= i64::from(cw) || y >= i64::from(ch) {
            return 0;
        }
        let i = (y as usize * cw as usize + x as usize) * 4;
        frame.rgba[i].max(frame.rgba[i + 1]).max(frame.rgba[i + 2])
    };
    for (i, out) in floor.data.iter_mut().enumerate() {
        let px = paint.canvas_px[i];
        if px == OFF_CANVAS {
            continue;
        }
        let (x, y) = (i64::from(px % cw), i64::from(px / cw));
        let mut p = 0u8;
        for dy in -1..=1 {
            for dx in -1..=1 {
                p = p.max(bright(x + dx, y + dy));
            }
        }
        if p == 0 {
            continue;
        }
        let b = black.data[i];
        let lit = b.saturating_add(
            ((u16::from(white.data[i].saturating_sub(b)) * u16::from(p)) / 255) as u8,
        );
        *out = (*out).max(lit);
    }
}

/// The worker's latest report.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// The camera it was seen by, as the hub opens it: which of a scan's maps the places below
    /// go through. Empty when it is not known.
    pub camera: String,
    /// The spot, in camera pixels, and how strong it is.
    pub spot: Option<(Vec2, f64)>,
    /// Each zone's motion or presence, `0..=1`.
    pub zones: Vec<(String, f64)>,
    /// Zones somebody came into and stands still in: they read as quiet, and are not empty.
    pub staying: Vec<String>,
    /// Motion over the whole picture, while room presence wants it.
    pub presence: Option<RoomMotion>,
    /// People's shadows in camera space (255 = shadow), per projector.
    pub shadows: HashMap<String, Arc<Gray>>,
    /// Shadows that have kept their shape for about a second, in camera space, per projector:
    /// what an effect that takes somebody's shadow takes. Nothing moving is ever in it.
    pub caught: HashMap<String, Arc<Gray>>,
    /// Hands, in camera pixels. The first is the main hand, which draws and makes signs (see
    /// [`HandLead`]). One that was missed is `carried` for a moment, where it was last seen.
    pub hands: Vec<HandPose>,
    /// Gesture readings for the first hand.
    pub gestures: Vec<GestureReading>,
    /// The shape the first hand holds without making a sign, and what it lacks.
    pub almost: Option<AlmostSign>,
    /// Its pinch draws and is no sign: the hand was not shown open before it.
    pub only_draws: bool,
    /// How long the palm is, in pixels, of a hand that is there and too small to read.
    pub glimpse: Option<f64>,
    /// How well the camera's settings suit the first hand, while hands are looked for.
    pub look: Look,
    /// Camera picture size.
    pub size: (u32, u32),
    /// Frames analysed per second.
    pub fps: f32,
    /// When the report was made (arrival time of the last distinct picture).
    pub at: Option<Instant>,
    /// When the camera last sent a picture unlike the one before. A frozen phone sends its
    /// last one again and again.
    pub changed: Option<Instant>,
    /// When the last distinct picture was taken (`arrived - delay`).
    pub taken: Option<Instant>,
    /// Relative worker seconds when the last distinct picture was taken (`arrived_secs - delay`).
    pub taken_secs: Option<f64>,
    /// Time spread around `taken`: half a picture interval plus measured arrival unevenness.
    pub taken_spread: Option<Duration>,
    /// True when the delay used to compute `taken` came from scan, proof, or live expectation.
    /// Cameras with unknown delay may count people, not place them on the wall.
    pub delay_known: bool,
    /// Where the delay used to compute `taken` came from.
    pub delay_source: DelaySource,
    /// Count of duplicate pictures skipped because they matched the previous frame exactly.
    pub skipped_duplicates: u64,
    /// True when the picture was too dark to judge whether anyone is in the room.
    pub cannot_see: bool,
    /// True when the picture is black and even all over (a covered lens, not a dark room).
    pub lens_covered: bool,
    /// True when the camera delay past the projector exceeded 6 seconds.
    pub expect_too_late: bool,
    /// External depth/body bridge snapshot (mask, 3D hands, wall touches, viewer pose, status).
    pub depth: DepthReport,
    /// Per-projector classification shares (`Empty`, `Shadow`, `Body`, `Unknown`, `OtherLight`).
    pub cell_shares: HashMap<String, CellShares>,
    /// Furniture notices emitted when static non-person shapes age in after 10 minutes.
    pub furniture_notices: Vec<(String, FurnitureNotice)>,
}

/// True when `grey` is black and even all over, matching a covered lens rather than a dark
/// room that still contains dim silhouettes, light leaks, or gain noise.
#[must_use]
pub fn is_lens_covered(grey: &Gray) -> bool {
    const MAX_MEAN: f64 = 10.0;
    const MAX_P95: u8 = 14;
    const MAX_SPREAD: u8 = 6;
    const MAX_STD: f64 = 2.5;
    let total = (grey.width as usize).saturating_mul(grey.height as usize);
    if total == 0 || grey.data.len() < total {
        return false;
    }
    let step = (total / 1024).max(1);
    let mut hist = [0usize; 256];
    let (mut n, mut sum, mut sum_sq) = (0usize, 0.0_f64, 0.0_f64);
    for &v in grey.data[..total].iter().step_by(step) {
        hist[usize::from(v)] += 1;
        let f = f64::from(v);
        sum += f;
        sum_sq += f * f;
        n += 1;
    }
    if n == 0 {
        return false;
    }
    let mean = sum / n as f64;
    let std_dev = (sum_sq / n as f64 - mean * mean).max(0.0).sqrt();
    let pct = |q: f64| -> u8 {
        let mut seen = 0usize;
        let need = (n as f64 * q).ceil() as usize;
        for (v, &c) in hist.iter().enumerate() {
            seen += c;
            if seen >= need {
                return v as u8;
            }
        }
        255
    };
    let (p5, p95) = (pct(0.05), pct(0.95));
    mean <= MAX_MEAN && p95 <= MAX_P95 && p95.saturating_sub(p5) <= MAX_SPREAD && std_dev <= MAX_STD
}

/// How long the camera may say nothing new before what it held is let go, beside the delay it
/// always has.
pub const QUIET: Duration = Duration::from_millis(1500);

impl Seen {
    /// True when the camera, `delay` behind as it always is, has sent nothing new for too long
    /// for a hand or a zone to go on holding anything.
    #[must_use]
    pub fn stale(&self, now: Instant, delay: Duration) -> bool {
        self.changed
            .is_some_and(|at| now.saturating_duration_since(at) > QUIET + delay)
    }

    /// Nobody in any zone, no hand, no gesture and no light: what a camera that stopped says.
    pub fn let_go(&mut self) {
        for (_, value) in &mut self.zones {
            *value = 0.0;
        }
        for g in &mut self.gestures {
            g.value = 0.0;
        }
        self.hands.clear();
        (self.almost, self.only_draws, self.glimpse) = (None, false, None);
        self.spot = None;
    }
}

/// A newly rendered projector picture pushed into the shared expectation history.
#[derive(Clone)]
pub struct ShownUpdate {
    /// Projector identifier.
    pub projector: String,
    /// Low-resolution (`160x90`) steady luma shown by the projector.
    pub luma: Gray,
    /// Scan camera white view for this camera.
    pub white: Arc<Gray>,
    /// Scan camera black view for this camera.
    pub black: Arc<Gray>,
    /// Scan camera-to-projector correspondence for this camera.
    pub corr: Arc<Correspondence>,
    /// Optional initial delay in seconds from the last scan/check.
    pub initial_delay: Option<f64>,
    /// Explicit timestamp in worker seconds (`None` stamps from the worker clock).
    pub t: Option<f64>,
}

/// Shared between the editor (writes wants, reads reports) and the worker.
#[derive(Default)]
pub struct Shared {
    /// What to look for.
    pub wants: Mutex<Wants>,
    /// The last report.
    pub seen: Mutex<Seen>,
    stop: AtomicBool,
    /// How far behind the camera's picture always is, milliseconds.
    delay_ms: AtomicU64,
    /// Where `delay_ms` came from ([`DelaySource`] encoded as `u8`).
    delay_source: AtomicU8,
    /// Night vision mode override (`0` = Auto, `1` = On, `2` = Off).
    night_vision_mode: AtomicU8,
    shown_queue: Mutex<Vec<ShownUpdate>>,
    active_projectors: Mutex<Option<Vec<String>>>,
    /// Optional external depth/body bridge receiver polled each frame.
    pub depth_bridge: Mutex<Option<Arc<DepthBridgeReceiver>>>,
}

impl Shared {
    /// How far behind the camera's picture always is.
    pub fn delay(&self) -> Duration {
        Duration::from_millis(self.delay_ms.load(Ordering::Relaxed))
    }

    /// Explicit camera delay and where it came from.
    pub fn delay_and_source(&self) -> (Duration, DelaySource) {
        (
            self.delay(),
            DelaySource::from_u8(self.delay_source.load(Ordering::Relaxed)),
        )
    }
}

/// The running worker.
pub struct Vision {
    shared: Arc<Shared>,
    camera: String,
    stream: Arc<dyn CameraStream>,
    started: Instant,
}

impl Vision {
    /// Starts watching `stream` (the camera named `camera`); `models` is where hand models live.
    pub fn start(
        camera: &str,
        stream: Arc<dyn CameraStream>,
        models: Option<std::path::PathBuf>,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let by = camera.to_string();
        let watched = Arc::clone(&stream);
        let started_at = Instant::now();
        let started = std::thread::Builder::new()
            .name("lumap-vision".into())
            .spawn(move || run(&worker, &by, &watched, models.as_deref(), started_at));
        if let Err(e) = started {
            log::error!("nothing can watch the camera: {e}");
        }
        Self {
            shared,
            camera: camera.to_string(),
            stream,
            started: started_at,
        }
    }

    /// Sets the camera's Night vision detection mode (`Auto` / `On` / `Off`) on the worker.
    pub fn set_night_vision_mode(&self, mode: lumap_core::project::NightVisionMode) {
        let code = match mode {
            lumap_core::project::NightVisionMode::Auto => 0,
            lumap_core::project::NightVisionMode::On => 1,
            lumap_core::project::NightVisionMode::Off => 2,
        };
        self.shared.night_vision_mode.store(code, Ordering::Relaxed);
    }

    /// Records a newly shown projector luma frame for the shared expectation store.
    pub fn push_shown(&self, mut update: ShownUpdate) {
        if update.t.is_none() {
            update.t = Some(self.started.elapsed().as_secs_f64());
        }
        self.shared
            .shown_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(update);
    }

    /// Restricts stored projector expectations to `projectors`.
    pub fn retain_expect_projectors(&self, projectors: Vec<String>) {
        *self
            .shared
            .active_projectors
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(projectors);
    }

    /// Pushes steady 160x90 projector luma expectations for every ready scan seen by `camera`.
    pub fn feed_expect_from(
        &self,
        editor: &mut crate::Editor,
        watchers_of: impl Fn(&str) -> Vec<(String, bool)>,
        camera: &str,
        initial_delay: Option<f64>,
    ) {
        let ready = editor.scans.ready();
        let mut active = Vec::with_capacity(ready.len());
        for scan in &ready {
            let Some(view) = scan.share_eye(camera) else {
                continue;
            };
            active.push(scan.projector.clone());
            let watchers = watchers_of(&scan.projector);
            let luma = crate::helpers::scene_for(editor, &scan.projector).map_or_else(
                || Gray::new(160, 90),
                |scene| crate::room::expectation(&scene, &watchers, (160, 90)).steady,
            );
            self.push_shown(ShownUpdate {
                projector: scan.projector.clone(),
                luma,
                white: view.white,
                black: view.black,
                corr: view.corr,
                initial_delay,
                t: None,
            });
        }
        self.retain_expect_projectors(active);
    }

    /// True while `stream` is the one it watches. A camera that stopped and started again is
    /// a new stream, and the old one will never send another picture.
    pub fn watches(&self, stream: &Arc<dyn CameraStream>) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.stream), Arc::as_ptr(stream))
    }

    /// The camera it watches.
    pub fn camera(&self) -> &str {
        &self.camera
    }

    /// Sets what to look for.
    pub fn want(&self, wants: Wants) {
        *self
            .shared
            .wants
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = wants;
    }

    /// The last report.
    pub fn seen(&self) -> Seen {
        self.shared
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Sets how far behind the camera's picture always is (see [`Seen::stale`]).
    /// A positive duration is treated as a known scan delay; zero clears the explicit delay so
    /// live expectation fitting can supply one instead.
    pub fn set_delay(&self, delay: Duration) {
        let source = if delay.is_zero() {
            DelaySource::Unknown
        } else {
            DelaySource::Scan
        };
        self.set_delay_with_source(delay, source);
    }

    /// Sets the camera's delay together with the [`DelaySource`] that measured it.
    pub fn set_delay_with_source(&self, delay: Duration, source: DelaySource) {
        let ms = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        self.shared.delay_ms.store(ms, Ordering::Relaxed);
        self.shared
            .delay_source
            .store(source as u8, Ordering::Relaxed);
    }

    /// Clears any explicit camera delay so live expectation fitting or [`DelaySource::Unknown`]
    /// applies.
    pub fn clear_delay(&self) {
        self.shared.delay_ms.store(0, Ordering::Relaxed);
        self.shared
            .delay_source
            .store(DelaySource::Unknown as u8, Ordering::Relaxed);
    }

    /// The shared state, for sources that read reports from their own threads.
    pub fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.shared)
    }
}

impl Drop for Vision {
    fn drop(&mut self) {
        // It ends after the picture it is at. Nobody waits for that: this runs on the thread
        // that draws.
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// The worker loop: analyse each new frame, publish a report.
/// The brightest the projectors in `lit` should make each pixel of a camera frame of `size`,
/// or `None` when none of them was scanned through a camera that size.
fn lit_floor(lit: &[ShadowInput], size: (u32, u32)) -> Option<Gray> {
    let mut floor: Option<Gray> = None;
    for s in lit {
        if (s.white.width, s.white.height) != size {
            continue;
        }
        let mut expected = shadow::expected(&s.white, &s.black, &s.projected);
        for paint in &s.paint {
            raise_to_paint(&mut expected, &s.white, &s.black, paint);
        }
        match &mut floor {
            None => floor = Some(expected),
            Some(f) => {
                for (a, b) in f.data.iter_mut().zip(&expected.data) {
                    *a = (*a).max(*b);
                }
            }
        }
    }
    floor
}

/// The two files hand tracking reads from the models folder.
const HAND_MODELS: [&str; 2] = [
    "palm_detection_mediapipe_2023feb.onnx",
    "handpose_estimation_mediapipe_2023feb.onnx",
];

/// Why this lumap cannot follow hands and how to get what it lacks, in words for the person at
/// the screen, or `None` when it can: it was built without hand tracking, or the models are not
/// in `models` (the folder [`models_dir`] finds).
pub fn hands_missing(models: Option<&std::path::Path>) -> Option<String> {
    if !cfg!(feature = "hands") {
        return Some(
            "This build of lumap has no hand tracking. The lumap that its installer puts on a \
             computer has it."
                .into(),
        );
    }
    let Some(dir) = models else {
        return Some(
            "The hand tracking models are not installed. Install lumap again to get them. It \
             looks for a models folder beside itself, or where LUMAP_MODELS points."
                .into(),
        );
    };
    HAND_MODELS
        .iter()
        .find(|name| !dir.join(name).is_file())
        .map(|name| {
            format!(
                "The hand tracking model {name} is missing from {}. Install lumap again to get it.",
                dir.display()
            )
        })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct WantsKey {
    spot: bool,
    hands: bool,
    presence: bool,
    zones: Vec<String>,
    shadows: Vec<String>,
}

impl WantsKey {
    fn from_wants(w: &Wants) -> Self {
        Self {
            spot: w.spot,
            hands: w.hands,
            presence: w.presence,
            zones: w.zones.iter().map(|(id, _, _)| id.clone()).collect(),
            shadows: w.shadows.iter().map(|s| s.projector.clone()).collect(),
        }
    }
}

struct VisionDetectors<'a> {
    shared: &'a Shared,
    camera: &'a str,
    models: Option<&'a std::path::Path>,
    started: Instant,
    clock: FrameClock,
    spots: SpotTracker,
    motion: Option<MotionDetector>,
    stays: HashMap<String, Stay>,
    expect: Expect,
    expect_projectors: Vec<String>,
    catch: catch::Shadows,
    changed: Instant,
    has_frame: bool,
    last_wants_key: WantsKey,
    last_taken: Option<Instant>,
    last_taken_secs: Option<f64>,
    last_taken_spread: Option<Duration>,
    last_delay_known: bool,
    last_delay_source: DelaySource,
    skipped_duplicates: u64,
    lead: HandLead,
    hands: HandRunner,
    looker: Looker,
    /// Each projector's [`map_mark`]: another one means that the camera or the room moved.
    maps: HashMap<String, u64>,
    handless: Option<String>,
    rgba: Rgba,
    grey: Gray,
    hand_rgba: Rgba,
    fps: f32,
    depth: DepthIngestState,
    webcam_presence: Option<RoomMotion>,
    webcam_cannot_see: bool,
    ir_detector: lumap_vision::ir_detect::NightVisionDetector,
}

fn expect_delay(det: &VisionDetectors<'_>) -> Option<f64> {
    let mut best: Option<f64> = None;
    for proj in &det.expect_projectors {
        if let Some(d) = det.expect.delay(proj) {
            best = Some(best.map_or(d, |cur| cur.min(d)));
        }
    }
    best
}

fn sync_expect_queue(det: &mut VisionDetectors<'_>) {
    let queued = std::mem::take(
        &mut *det
            .shared
            .shown_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    );
    for u in queued {
        let t_u = u.t.unwrap_or_else(|| det.started.elapsed().as_secs_f64());
        if !det.expect_projectors.iter().any(|p| p == &u.projector) {
            det.expect_projectors.push(u.projector.clone());
        }
        let mark = map_mark(&u.corr);
        let before = det.maps.insert(u.projector.clone(), mark);
        if before.is_some_and(|before| before != mark) {
            det.hands.reset();
        }
        det.expect.set_scan(
            &u.projector,
            ScanView {
                corr: u.corr,
                white: u.white,
                black: u.black,
            },
            u.initial_delay,
        );
        det.expect.push_shown(&u.projector, &u.luma, t_u);
    }
    if let Some(active) = det
        .shared
        .active_projectors
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    {
        let refs: Vec<&str> = active.iter().map(String::as_str).collect();
        det.expect.retain_projectors(&refs);
        det.expect_projectors.retain(|id| active.contains(id));
    }
}

fn run(
    shared: &Shared,
    camera: &str,
    stream: &Arc<dyn CameraStream>,
    models: Option<&std::path::Path>,
    started: Instant,
) {
    let mut det = VisionDetectors {
        shared,
        camera,
        models,
        started,
        clock: FrameClock::new(),
        spots: SpotTracker::new(SpotSettings::default()),
        motion: None,
        stays: HashMap::new(),
        expect: Expect::new(),
        expect_projectors: Vec::new(),
        catch: catch::Shadows::default(),
        changed: Instant::now(),
        has_frame: false,
        last_wants_key: WantsKey::default(),
        last_taken: None,
        last_taken_secs: None,
        last_taken_spread: None,
        last_delay_known: false,
        last_delay_source: DelaySource::Unknown,
        skipped_duplicates: 0,
        lead: HandLead::new(),
        hands: HandRunner::default(),
        looker: Looker::default(),
        maps: HashMap::new(),
        handless: hands_missing(models),
        rgba: Rgba::default(),
        grey: Gray::default(),
        hand_rgba: Rgba::default(),
        fps: 0.0,
        depth: DepthIngestState::default(),
        webcam_presence: None,
        webcam_cannot_see: false,
        ir_detector: lumap_vision::ir_detect::NightVisionDetector::default(),
    };
    // A person walking past a repeating look can make the pictures fit best a whole round of
    // the look late, and the clock of hands and shadows would stop for as long: see
    // `todo/camera-delay-from-the-show-itself.md` before this goes.
    det.expect.only_told = true;
    let mut last = 0u64;
    let mut count = 0u32;
    let mut window = Instant::now();
    let mut rested = Instant::now();
    let mut depth_polled = Instant::now();
    while !shared.stop.load(Ordering::Relaxed) {
        sync_expect_queue(&mut det);

        let wants = shared
            .wants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let seen = stream.frames_seen();
        let waiting = seen == last || (wants.only_presence() && rested.elapsed() < PRESENCE_EVERY);
        let frame = (!waiting).then(|| stream.latest()).flatten();
        let Some(frame) = frame else {
            // Poll depth and advance its 1.5 s watchdog on its own clock even with no webcam frame.
            if depth_polled.elapsed() >= depth_poll::DEPTH_POLL_EVERY {
                depth_polled = Instant::now();
                depth_poll::poll_depth_at(
                    &mut det,
                    wants.presence,
                    started.elapsed().as_secs_f64(),
                );
            }
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        rested = Instant::now();
        depth_polled = rested;
        last = seen;
        if process_vision_frame(&mut det, &frame, &wants) {
            count += 1;
            let dt = window.elapsed().as_secs_f32();
            if dt >= 1.0 {
                det.fps = count as f32 / dt;
                count = 0;
                window = Instant::now();
            }
        }
    }
}

fn ingest_fresh_frame(
    det: &mut VisionDetectors<'_>,
    frame: &Frame,
    arrived: Instant,
    t_arrived: f64,
) -> (Option<ExpectedRange>, TakenStamp) {
    det.has_frame = true;
    det.changed = arrived;
    det.clock.record_arrival(t_arrived);
    det.rgba.width = frame.width;
    det.rgba.height = frame.height;
    det.rgba.data.clear();
    det.rgba.data.extend_from_slice(&frame.rgba);
    det.grey
        .fill_from_rgba_slice(frame.width, frame.height, &frame.rgba);
    let expected_range = det.expect.observe(&det.grey, t_arrived);
    let explicit = det.shared.delay_and_source();
    let (delay, source) = clock::resolve_delay(explicit, expect_delay(det));
    let stamp = det.clock.stamp(arrived, t_arrived, delay, source);
    det.last_taken = Some(stamp.taken);
    det.last_taken_secs = Some(stamp.taken_secs);
    det.last_taken_spread = Some(stamp.spread);
    det.last_delay_known = stamp.delay_known;
    det.last_delay_source = stamp.source;
    depth_poll::poll_depth_bridge(det, t_arrived);
    match det.shared.night_vision_mode.load(Ordering::Relaxed) {
        1 => lumap_sources::camera_hub::health::set_ir_night_vision(det.camera, true),
        2 => lumap_sources::camera_hub::health::set_ir_night_vision(det.camera, false),
        _ => {
            let active = det
                .ir_detector
                .observe(t_arrived, &frame.rgba, frame.width, frame.height);
            lumap_sources::camera_hub::health::set_ir_night_vision(det.camera, active);
        }
    }
    (expected_range, stamp)
}

#[allow(clippy::too_many_lines)]
fn process_vision_frame(det: &mut VisionDetectors<'_>, frame: &Frame, wants: &Wants) -> bool {
    let wants_key = WantsKey::from_wants(wants);
    let same_picture = det.has_frame
        && det.rgba.width == frame.width
        && det.rgba.height == frame.height
        && det.rgba.data == frame.rgba;
    if same_picture {
        det.skipped_duplicates = det.skipped_duplicates.saturating_add(1);
        if wants_key == det.last_wants_key {
            det.shared
                .seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .skipped_duplicates = det.skipped_duplicates;
            return false;
        }
    }
    det.last_wants_key = wants_key;

    let arrived = Instant::now();
    let t_arrived = det.started.elapsed().as_secs_f64();
    let (expected_range, stamp) = if same_picture {
        (None, None)
    } else {
        let (exp, s) = ingest_fresh_frame(det, frame, arrived, t_arrived);
        (exp, Some(s))
    };
    let t_det = match stamp {
        Some(s) => det.clock.next_detector_secs(s.taken_secs),
        None => det.clock.detector_secs(),
    };
    let report_at = if same_picture {
        det.shared
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .at
    } else {
        Some(arrived)
    };
    let mut report = Seen {
        camera: det.camera.to_string(),
        size: (frame.width, frame.height),
        at: report_at,
        changed: Some(det.changed),
        taken: det.last_taken,
        taken_secs: det.last_taken_secs,
        taken_spread: det.last_taken_spread,
        delay_known: det.last_delay_known,
        delay_source: det.last_delay_source,
        skipped_duplicates: det.skipped_duplicates,
        cannot_see: lumap_vision::expect::too_dark_to_judge(&det.grey),
        lens_covered: is_lens_covered(&det.grey),
        expect_too_late: det.expect.any_too_late(),
        depth: det.depth.report(),
        ..Seen::default()
    };
    if wants.spot {
        let floor = lit_floor(&wants.lit, (frame.width, frame.height));
        report.spot = det
            .spots
            .update_expected(&det.rgba, expected_range.as_ref(), floor.as_ref(), t_det)
            .map(|s| (s.pos, s.strength));
    }
    if !wants.zones.is_empty() || wants.presence {
        // One detector, updated once a frame, serves the zones and presence alike.
        let m = det
            .motion
            .get_or_insert_with(|| MotionDetector::new(frame.width, frame.height));
        m.update_expected(&det.grey, expected_range.as_ref(), t_det);
        report.cannot_see = m.cannot_see();
        report.zones = wants
            .zones
            .iter()
            .map(|(id, poly, sens)| (id.clone(), m.zone(poly, *sens)))
            .collect();
        det.stays
            .retain(|id, _| wants.zones.iter().any(|z| z.0 == *id));
        for ((id, poly, sens), (_, value)) in wants.zones.iter().zip(&report.zones) {
            let stay = det.stays.entry(id.clone()).or_default();
            if stay.update(m, (poly, *sens), *value, (PRESS_AT, RELEASE_AT), t_det) {
                report.staying.push(id.clone());
            }
        }
        if wants.presence {
            let (energy, centre) = m.presence();
            report.presence = Some(RoomMotion { energy, centre });
        }
    }
    let judged = (&det.expect, expected_range.as_ref());
    det.catch
        .judge(&det.grey, judged, &wants.shadows, t_det, &mut report);
    if wants.hands {
        if let Some(why) = det.handless.take() {
            // Said once: something asked for hands, and none will ever be seen.
            log::warn!("hands are wanted and cannot be followed: {why}");
        }
        // Only new hands are looked for in the masked picture. A hand that is followed is read
        // in the camera's own, so what it shares with the projector's picture stays in it.
        let shown = expected_range.as_ref();
        let search = match shown.filter(|_| !det.hands.full()) {
            Some(exp) => {
                mask_for_hands(&det.rgba, &det.grey, exp, &mut det.hand_rgba);
                &det.hand_rgba
            }
            None => &det.rgba,
        };
        let people: Vec<&Gray> = report.shadows.values().map(AsRef::as_ref).collect();
        report.hands = det
            .hands
            .follow(&det.rgba, search, &people, t_det, det.models);
        report.gestures = det.lead.read(&mut report.hands, t_det);
        report.almost = det.lead.almost();
        report.only_draws = det.lead.only_a_pen();
        report.glimpse = det.hands.glimpse().map(f64::from);
        report.look = det.looker.look(&det.grey, &report.hands, t_det);
    }
    report.fps = det.fps;
    det.webcam_presence = report.presence;
    det.webcam_cannot_see = report.cannot_see;
    let (joined_presence, joined_cannot_see) = depth_poll::join_presence(
        wants.presence,
        det.webcam_presence,
        det.webcam_cannot_see,
        det.depth.fallback_presence(),
    );
    report.presence = joined_presence;
    report.cannot_see = joined_cannot_see;
    *det.shared
        .seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = report;
    !same_picture
}

/// Where lumap keeps hand models: beside the executable (`models/`), or `LUMAP_MODELS`.
pub fn models_dir() -> Option<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("LUMAP_MODELS") {
        return Some(dir.into());
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join("models");
    dir.is_dir().then_some(dir)
}

#[cfg(test)]
#[path = "vision_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "vision_share_tests.rs"]
mod share_tests;
