//! The camera's live eyes: a worker thread that watches the newest camera frame and reports a
//! torch or laser spot, motion in each zone, people's shadows and hands, for paint, room effects,
//! Camera learn and gestures. The editor never waits on it: it reads the last report.
//!
//! The worker only runs while something wants it (a paint or room source, a zone or gesture
//! mapping, the lab), so an ordinary show pays nothing for the camera.

use lumap_core::cammap::{PRESS_AT, RELEASE_AT};
use lumap_core::geom::Vec2;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::live_input::depth_bridge::DepthBridgeReceiver;
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::depth_input::{DepthIngestState, DepthReport};
use lumap_vision::expect::{Expect, ExpectedRange, ScanView};
use lumap_vision::gestures::{GestureClassifier, GestureReading, HandPose};
use lumap_vision::motion::{MotionDetector, Stay};
use lumap_vision::spots::{SpotSettings, SpotTracker};
use lumap_vision::{shadow, Gray, Rgba};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    /// Hands, in camera pixels.
    pub hands: Vec<HandPose>,
    /// Gesture readings for the first hand.
    pub gestures: Vec<GestureReading>,
    /// Camera picture size.
    pub size: (u32, u32),
    /// Frames analysed per second.
    pub fps: f32,
    /// When the report was made.
    pub at: Option<Instant>,
    /// When the camera last sent a picture unlike the one before. A frozen phone sends its
    /// last one again and again.
    pub changed: Option<Instant>,
    /// True when the picture was too dark to judge whether anyone is in the room.
    pub cannot_see: bool,
    /// True when the camera delay past the projector exceeded 6 seconds.
    pub expect_too_late: bool,
    /// External depth/body bridge snapshot (mask, 3D hands, wall touches, viewer pose, status).
    pub depth: DepthReport,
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
            let Some(eye) = scan.eye(camera) else {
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
                white: Arc::new(eye.white.clone()),
                black: Arc::new(eye.black.clone()),
                corr: Arc::new(eye.corr.clone()),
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
    pub fn set_delay(&self, delay: Duration) {
        let ms = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        self.shared.delay_ms.store(ms, Ordering::Relaxed);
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

/// Why this lumap cannot follow hands, in words for the person at the screen, or `None` when
/// it can: it was built without hand tracking, or the models are not in `models` (the folder
/// [`models_dir`] finds).
pub fn hands_missing(models: Option<&std::path::Path>) -> Option<String> {
    if !cfg!(feature = "hands") {
        return Some("This build of lumap has no hand tracking.".into());
    }
    let Some(dir) = models else {
        return Some(
            "The hand tracking models are not installed. lumap looks for a models folder \
             beside itself, or where LUMAP_MODELS points."
                .into(),
        );
    };
    HAND_MODELS
        .iter()
        .find(|name| !dir.join(name).is_file())
        .map(|name| {
            format!(
                "The hand tracking model {name} is missing from {}.",
                dir.display()
            )
        })
}

struct VisionDetectors<'a> {
    shared: &'a Shared,
    camera: &'a str,
    models: Option<&'a std::path::Path>,
    started: Instant,
    spots: SpotTracker,
    motion: Option<MotionDetector>,
    stays: HashMap<String, Stay>,
    expect: Expect,
    changed: Instant,
    classifier: GestureClassifier,
    hands: HandRunner,
    handless: Option<String>,
    rgba: Rgba,
    grey: Gray,
    hand_rgba: Rgba,
    fps: f32,
    depth: DepthIngestState,
}

fn sync_expect_queue(shared: &Shared, expect: &mut Expect, started: Instant) {
    let queued = std::mem::take(
        &mut *shared
            .shown_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    );
    for u in queued {
        let t_u = u.t.unwrap_or_else(|| started.elapsed().as_secs_f64());
        expect.set_scan(
            &u.projector,
            ScanView {
                corr: u.corr,
                white: u.white,
                black: u.black,
            },
            u.initial_delay,
        );
        expect.push_shown(&u.projector, &u.luma, t_u);
    }
    if let Some(active) = shared
        .active_projectors
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    {
        let refs: Vec<&str> = active.iter().map(String::as_str).collect();
        expect.retain_projectors(&refs);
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
        spots: SpotTracker::new(SpotSettings::default()),
        motion: None,
        stays: HashMap::new(),
        expect: Expect::new(),
        changed: Instant::now(),
        classifier: GestureClassifier::new(),
        hands: HandRunner::default(),
        handless: hands_missing(models),
        rgba: Rgba::default(),
        grey: Gray::default(),
        hand_rgba: Rgba::default(),
        fps: 0.0,
        depth: DepthIngestState::default(),
    };
    let mut last = 0u64;
    let mut count = 0u32;
    let mut window = Instant::now();
    let mut rested = Instant::now();
    while !shared.stop.load(Ordering::Relaxed) {
        sync_expect_queue(shared, &mut det.expect, started);

        let seen = stream.frames_seen();
        let Some(frame) = (seen != last).then(|| stream.latest()).flatten() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        let wants = shared
            .wants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if wants.only_presence() && rested.elapsed() < PRESENCE_EVERY {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        rested = Instant::now();
        last = seen;
        count += 1;
        let dt = window.elapsed().as_secs_f32();
        if dt >= 1.0 {
            det.fps = count as f32 / dt;
            count = 0;
            window = Instant::now();
        }
        process_vision_frame(&mut det, &frame, &wants);
    }
}

fn poll_depth_bridge(det: &mut VisionDetectors<'_>, t: f64) {
    let poll = det
        .shared
        .depth_bridge
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_deref()
        .map(DepthBridgeReceiver::poll)
        .unwrap_or_default();
    if det
        .depth
        .poll_raw(poll.latest_frame.as_deref(), &poll.osc_packets, t)
    {
        log::info!("{}", det.depth.status_text());
    }
}

fn process_vision_frame(det: &mut VisionDetectors<'_>, frame: &Frame, wants: &Wants) {
    let t = det.started.elapsed().as_secs_f64();
    if det.rgba.data != frame.rgba {
        det.changed = Instant::now();
    }
    det.rgba.width = frame.width;
    det.rgba.height = frame.height;
    det.rgba.data.clear();
    det.rgba.data.extend_from_slice(&frame.rgba);
    det.grey
        .fill_from_rgba_slice(frame.width, frame.height, &frame.rgba);
    let expected_range = det.expect.observe(&det.grey, t);
    poll_depth_bridge(det, t);
    let mut report = Seen {
        camera: det.camera.to_string(),
        size: (frame.width, frame.height),
        changed: Some(det.changed),
        cannot_see: lumap_vision::expect::too_dark_to_judge(&det.grey),
        expect_too_late: det.expect.any_too_late(),
        depth: det.depth.report(),
        ..Seen::default()
    };
    if wants.spot {
        let floor = lit_floor(&wants.lit, (frame.width, frame.height));
        report.spot = det
            .spots
            .update_expected(&det.rgba, expected_range.as_ref(), floor.as_ref(), t)
            .map(|s| (s.pos, s.strength));
    }
    if !wants.zones.is_empty() || wants.presence {
        // One detector, updated once a frame, serves the zones and presence alike.
        let m = det
            .motion
            .get_or_insert_with(|| MotionDetector::new(frame.width, frame.height));
        m.update_expected(&det.grey, expected_range.as_ref(), t);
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
            if stay.update(m, (poly, *sens), *value, (PRESS_AT, RELEASE_AT), t) {
                report.staying.push(id.clone());
            }
        }
        if wants.presence {
            let (energy, centre) = m.presence();
            report.presence = Some(RoomMotion { energy, centre });
        }
    }
    for s in &wants.shadows {
        if s.white.width != det.grey.width || s.white.height != det.grey.height {
            continue;
        }
        let mask = match expected_range.as_ref() {
            Some(exp) if det.expect.has_projector(&s.projector) => {
                shadow::mask_expected(&det.grey, exp, &shadow::ShadowSettings::default())
            }
            _ => {
                let expected = shadow::expected(&s.white, &s.black, &s.projected);
                shadow::mask(&det.grey, &expected, &shadow::ShadowSettings::default())
            }
        };
        report.shadows.insert(s.projector.clone(), Arc::new(mask));
    }
    if wants.hands {
        if let Some(why) = det.handless.take() {
            // Said once: something asked for hands, and none will ever be seen.
            log::warn!("hands are wanted and cannot be followed: {why}");
        }
        let hand_input = if let Some(exp) = expected_range.as_ref() {
            mask_for_hands(&det.rgba, &det.grey, exp, &mut det.hand_rgba);
            &det.hand_rgba
        } else {
            &det.rgba
        };
        report.hands = det.hands.track(hand_input, det.models);
        report.gestures = det.classifier.update(report.hands.first(), t);
    }
    report.fps = det.fps;
    if let Some((energy, centre)) = det.depth.fallback_presence() {
        report.cannot_see = false;
        if wants.presence {
            report.presence = Some(RoomMotion { energy, centre });
        }
    }
    report.at = Some(Instant::now());
    *det.shared
        .seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = report;
}

/// Keeps `rgba` intact outside projector reach and around pixels differing from `exp`, while
/// muting pure projected background far from any foreground change so projected graphics never
/// confuse hand tracking.
fn mask_for_hands(rgba: &Rgba, grey: &Gray, exp: &ExpectedRange, out: &mut Rgba) {
    out.width = rgba.width;
    out.height = rgba.height;
    out.data.clone_from(&rgba.data);
    let (w, h) = (grey.width as usize, grey.height as usize);
    if w == 0 || h == 0 || exp.width != grey.width || exp.height != grey.height {
        return;
    }
    let n = w * h;
    let mut active = vec![false; n];
    for (i, slot) in active.iter_mut().enumerate() {
        let (x, y) = ((i % w) as u32, (i / w) as u32);
        if !exp.reach[i] || exp.outside(x, y, grey.data[i]) > 10 {
            *slot = true;
        }
    }
    // Dilate active regions by 12 px on a coarse 4x4 grid so hand palms stay completely intact.
    let (cw, ch) = (w.div_ceil(4), h.div_ceil(4));
    let mut coarse = vec![false; cw * ch];
    for y in 0..h {
        for x in 0..w {
            if active[y * w + x] {
                let (cx, cy) = (x / 4, y / 4);
                for dy in -3isize..=3 {
                    for dx in -3isize..=3 {
                        let (nx, ny) = (cx as isize + dx, cy as isize + dy);
                        if nx >= 0 && ny >= 0 && nx < cw as isize && ny < ch as isize {
                            coarse[ny as usize * cw + nx as usize] = true;
                        }
                    }
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            if !coarse[(y / 4) * cw + (x / 4)] {
                let k = (y * w + x) * 4;
                out.data[k] = 0;
                out.data[k + 1] = 0;
                out.data[k + 2] = 0;
            }
        }
    }
}

/// Hand tracking when this build has it and the models are installed; nothing otherwise. The
/// models are loaded when the first hand is asked for, and go to the next worker afterwards: a
/// phone that drops out and comes back starts a new one each time.
#[derive(Default)]
struct HandRunner {
    #[cfg(feature = "hands")]
    tracker: Option<lumap_vision::hands::HandTracker>,
    #[cfg(feature = "hands")]
    tried: bool,
}

/// The models a worker that ended has left.
#[cfg(feature = "hands")]
static SPARE: Mutex<Option<lumap_vision::hands::HandTracker>> = Mutex::new(None);

#[cfg(feature = "hands")]
impl Drop for HandRunner {
    fn drop(&mut self) {
        if let Some(tracker) = self.tracker.take() {
            *SPARE.lock().unwrap_or_else(PoisonError::into_inner) = Some(tracker);
        }
    }
}

impl HandRunner {
    #[cfg(feature = "hands")]
    fn track(&mut self, frame: &Rgba, models: Option<&std::path::Path>) -> Vec<HandPose> {
        if !std::mem::replace(&mut self.tried, true) {
            let spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner).take();
            self.tracker = spare.or_else(|| {
                lumap_vision::hands::HandTracker::load(models?)
                    .map_err(|e| log::warn!("hand tracking off: {e}"))
                    .ok()
            });
        }
        let tracker = self.tracker.as_mut();
        tracker.map(|t| t.track(frame)).unwrap_or_default()
    }

    #[cfg(not(feature = "hands"))]
    #[allow(clippy::unused_self)]
    fn track(&mut self, _frame: &Rgba, _models: Option<&std::path::Path>) -> Vec<HandPose> {
        Vec::new()
    }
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_sources::live_input::camera::{CameraBackend, CaptureSettings, FakeCamera};

    #[test]
    fn the_worker_reports_zones_and_stops_when_dropped() {
        let fake = FakeCamera::solid("cam", 32, 24, [40, 40, 40, 255]);
        let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
        let v = Vision::start("cam", stream, None);
        assert_eq!(v.camera(), "cam");
        v.want(Wants {
            zones: vec![(
                "door".into(),
                vec![
                    Vec2::new(0.0, 0.0),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(0.0, 1.0),
                ],
                1.0,
            )],
            spot: true,
            presence: true,
            ..Wants::default()
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut seen = v.seen();
        while seen.zones.is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            seen = v.seen();
        }
        assert_eq!(seen.zones.len(), 1);
        assert!(seen.zones[0].1 < 0.2, "a still picture has no motion");
        let room = seen.presence.unwrap();
        assert!(room.energy < 0.2 && room.centre.is_none(), "{room:?}");
        assert_eq!(seen.size, (32, 24));
        drop(v);
    }

    #[test]
    fn the_spot_floor_is_the_brightest_any_projector_lights_each_pixel() {
        let flat = |v: u8| Arc::new(Gray::from_fn(4, 2, |_, _| v));
        let input = |projected: Gray| ShadowInput {
            projector: "p".into(),
            white: flat(200),
            black: flat(20),
            projected: Arc::new(projected),
            paint: Vec::new(),
        };
        // One projector lights the left half in full, the other the right at half.
        let left = input(Gray::from_fn(4, 2, |x, _| if x < 2 { 255 } else { 0 }));
        let right = input(Gray::from_fn(4, 2, |x, _| if x < 2 { 0 } else { 127 }));
        let floor = lit_floor(&[left.clone(), right], (4, 2)).unwrap();
        assert_eq!(floor.get(0, 0), 200);
        assert_eq!(floor.get(3, 1), 109);
        // A scan through a camera of another size says nothing about this one.
        assert!(lit_floor(&[left], (8, 4)).is_none());
        assert!(lit_floor(&[], (4, 2)).is_none());
    }

    /// A 128 by 64 camera looking square at a 128 by 64 paint canvas, a white band of paint
    /// down columns 24 to 39 that saturates the camera there, and a torch, a 4 pixel square,
    /// crossing it from left to right 3 pixels a frame.
    fn painted_wall(n: u64) -> Frame {
        let x0 = 3 + 3 * n as u32;
        let mut f = Frame::solid(128, 64, [30, 30, 30, 255]);
        for y in 0..64u32 {
            for x in 0..128u32 {
                let band = (24..40).contains(&x);
                let torch = n > 0 && (x0..x0 + 4).contains(&x) && (30..34).contains(&y);
                if band || torch {
                    let i = (y as usize * 128 + x as usize) * 4;
                    f.rgba[i..i + 3].copy_from_slice(&[255, 255, 255]);
                }
            }
        }
        f
    }

    #[test]
    fn a_torch_crossing_bright_paint_draws_one_unbroken_stroke() {
        let fake = FakeCamera::stepped(
            vec![lumap_sources::live_input::camera::CameraInfo::new(
                "cam", "cam",
            )],
            Arc::new(painted_wall),
        );
        let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
        let v = Vision::start("cam", stream, None);
        // The paint source's canvas: the white band, nothing else.
        let mut canvas = Frame::solid(128, 64, [0, 0, 0, 0]);
        for y in 0..64usize {
            for x in 24..40usize {
                let i = (y * 128 + x) * 4;
                canvas.rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let paint = PaintFloor {
            frame: Arc::new(Mutex::new(Some(Arc::new(canvas)))),
            canvas_px: Arc::new((0..128 * 64).collect()),
            canvas: (128, 64),
        };
        v.want(Wants {
            spot: true,
            lit: vec![ShadowInput {
                projector: "p".into(),
                white: Arc::new(Gray::from_fn(128, 64, |_, _| 255)),
                black: Arc::new(Gray::from_fn(128, 64, |_, _| 20)),
                // The coarse picture leaves the paint out: the canvas speaks for it.
                projected: Arc::new(Gray::new(128, 64)),
                paint: vec![paint],
            }],
            ..Wants::default()
        });
        let mut strokes = lumap_vision::paint::Canvas::new(128, 64);
        let mut at = None;
        let mut found = 0;
        for n in 0..19u64 {
            fake.advance();
            let deadline = Instant::now() + Duration::from_secs(5);
            let seen = loop {
                let seen = v.seen();
                if seen.at.is_some() && seen.at != at {
                    break seen;
                }
                assert!(Instant::now() < deadline, "no report for frame {n}");
                std::thread::sleep(Duration::from_millis(2));
            };
            at = seen.at;
            if n == 0 {
                // The room before the torch comes on.
                continue;
            }
            assert!(seen.spot.is_some(), "the pen lifted at frame {n}");
            found += 1;
            strokes.pen(seen.spot.map(|(p, _)| p), n as f64 / 30.0);
        }
        assert_eq!(found, 18);
        assert_eq!(strokes.strokes(), 1, "one stroke across the paint");
        drop(v);
    }

    #[test]
    fn missing_hand_tracking_is_said_in_words() {
        // No folder at all: a build without hand tracking says that, one with it asks for
        // the models.
        let none = hands_missing(None).unwrap();
        assert_eq!(none.contains("models"), cfg!(feature = "hands"), "{none}");
        // A folder without the models names the first one it misses.
        let dir = tempfile::tempdir().unwrap();
        let empty = hands_missing(Some(dir.path())).unwrap();
        assert_eq!(empty.contains(HAND_MODELS[0]), cfg!(feature = "hands"));
        // With both in place only a build without hand tracking still has something to say.
        for name in HAND_MODELS {
            std::fs::write(dir.path().join(name), b"model").unwrap();
        }
        let full = hands_missing(Some(dir.path()));
        assert_eq!(full.is_none(), cfg!(feature = "hands"), "{full:?}");
    }

    #[test]
    fn hand_models_come_from_the_environment_first() {
        std::env::set_var("LUMAP_MODELS", "/somewhere/models");
        assert_eq!(
            models_dir(),
            Some(std::path::PathBuf::from("/somewhere/models"))
        );
        std::env::remove_var("LUMAP_MODELS");
    }

    /// A camera whose picture takes a second to be handed over.
    struct Slow(Arc<dyn CameraStream>);

    impl CameraStream for Slow {
        fn latest(&self) -> Option<Arc<Frame>> {
            std::thread::sleep(Duration::from_secs(1));
            self.0.latest()
        }
        fn frames_seen(&self) -> u64 {
            1
        }
        fn size(&self) -> (u32, u32) {
            self.0.size()
        }
        fn name(&self) -> &str {
            self.0.name()
        }
        fn error(&self) -> Option<String> {
            None
        }
        fn stop(&self, why: &str) {
            self.0.stop(why);
        }
    }

    #[test]
    fn letting_a_worker_go_waits_for_nothing() {
        let camera = FakeCamera::solid("slow", 16, 9, [9, 9, 9, 255]);
        let stream = camera.open("slow", &CaptureSettings::default()).unwrap();
        let v = Vision::start("slow", Arc::new(Slow(stream)), None);
        std::thread::sleep(Duration::from_millis(50));
        let before = Instant::now();
        drop(v);
        let took = before.elapsed();
        assert!(took < Duration::from_millis(200), "{took:?}");
    }
}
