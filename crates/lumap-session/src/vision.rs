//! The camera's live eyes: a worker thread that watches the newest camera frame and reports a
//! torch or laser spot, motion in each zone, people's shadows and hands, for paint, room effects,
//! Camera learn and gestures. The editor never waits on it: it reads the last report.
//!
//! The worker only runs while something wants it (a paint or room source, a zone or gesture
//! mapping, the lab), so an ordinary show pays nothing for the camera.

use lumap_core::geom::Vec2;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use lumap_vision::gestures::{GestureClassifier, GestureReading, HandPose};
use lumap_vision::motion::MotionDetector;
use lumap_vision::spots::{SpotSettings, SpotTracker};
use lumap_vision::{shadow, Gray, Rgba};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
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
}

/// Shared between the editor (writes wants, reads reports) and the worker.
#[derive(Default)]
pub struct Shared {
    /// What to look for.
    pub wants: Mutex<Wants>,
    /// The last report.
    pub seen: Mutex<Seen>,
    stop: AtomicBool,
}

/// The running worker.
pub struct Vision {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    camera: String,
    stream: Arc<dyn CameraStream>,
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
        let thread = std::thread::Builder::new()
            .name("lumap-vision".into())
            .spawn(move || run(&worker, &by, &watched, models))
            .ok();
        Self {
            shared,
            thread,
            camera: camera.to_string(),
            stream,
        }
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

    /// The shared state, for sources that read reports from their own threads.
    pub fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.shared)
    }
}

impl Drop for Vision {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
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

/// Eye-safe beam dimming for a projector from a side camera that scanned it (a `SecondView`,
/// see `scan::multicam`): where the side camera's picture `observed` differs from what it
/// should see of the room with the projector showing `projected` (luma in the side camera's
/// pixels), somebody stands in the beam, and those projector pixels are turned off. The
/// raster is `size` pixels across the projector's whole frame, ready for the renderer
/// (`Scene::beam`). `None` when `observed` is not the side camera's size.
#[must_use]
pub fn beam_raster(
    view: &crate::scan::multicam::AuxScanView,
    observed: &Gray,
    projected: &Gray,
    size: (u32, u32),
) -> Option<lumap_render::scene::BeamRaster> {
    let (cw, ch) = (view.white.width, view.white.height);
    if (observed.width, observed.height) != (cw, ch) || cw == 0 || ch == 0 {
        return None;
    }
    let (w, h) = (size.0.max(1), size.1.max(1));
    let expected = shadow::expected(&view.white, &view.black, projected);
    let (sx, sy) = (
        f64::from(view.map.proj_w) / f64::from(w),
        f64::from(view.map.proj_h) / f64::from(h),
    );
    let mask = shadow::side_camera_beam_mask(
        &expected,
        observed,
        &shadow::ShadowSettings::default(),
        w,
        h,
        &|p: Vec2| view.map.sample(Vec2::new(p.x * sx, p.y * sy)),
    );
    lumap_render::scene::BeamRaster::new(mask.width, mask.height, mask.blocked)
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

fn run(
    shared: &Shared,
    camera: &str,
    stream: &Arc<dyn CameraStream>,
    models: Option<std::path::PathBuf>,
) {
    let mut handless = hands_missing(models.as_deref());
    let mut last = 0u64;
    let mut spots = SpotTracker::new(SpotSettings::default());
    let mut motion: Option<MotionDetector> = None;
    let mut classifier = GestureClassifier::new();
    let mut hands = HandRunner::new(models);
    let started = Instant::now();
    let mut count = 0u32;
    let mut window = Instant::now();
    let mut fps = 0.0f32;
    let mut rgba = Rgba::default();
    let mut grey = Gray::default();
    while !shared.stop.load(Ordering::Relaxed) {
        let seen = stream.frames_seen();
        let Some(frame) = (seen != last).then(|| stream.latest()).flatten() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        last = seen;
        let wants = shared
            .wants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let t = started.elapsed().as_secs_f64();
        rgba.width = frame.width;
        rgba.height = frame.height;
        rgba.data.clear();
        rgba.data.extend_from_slice(&frame.rgba);
        grey.fill_from_rgba_slice(frame.width, frame.height, &frame.rgba);
        let mut report = Seen {
            camera: camera.to_string(),
            size: (frame.width, frame.height),
            ..Seen::default()
        };
        if wants.spot {
            let floor = lit_floor(&wants.lit, (frame.width, frame.height));
            report.spot = spots
                .update(&rgba, floor.as_ref(), t)
                .map(|s| (s.pos, s.strength));
        }
        if !wants.zones.is_empty() || wants.presence {
            // One detector, updated once a frame, serves the zones and presence alike.
            let m = motion.get_or_insert_with(|| MotionDetector::new(frame.width, frame.height));
            m.update(&grey);
            report.zones = wants
                .zones
                .iter()
                .map(|(id, poly, sens)| (id.clone(), m.zone(poly, *sens)))
                .collect();
            if wants.presence {
                let (energy, centre) = m.presence();
                report.presence = Some(RoomMotion { energy, centre });
            }
        }
        for s in &wants.shadows {
            if s.white.width != grey.width || s.white.height != grey.height {
                continue;
            }
            let expected = shadow::expected(&s.white, &s.black, &s.projected);
            let mask = shadow::mask(&grey, &expected, &shadow::ShadowSettings::default());
            report.shadows.insert(s.projector.clone(), Arc::new(mask));
        }
        if wants.hands {
            if let Some(why) = handless.take() {
                // Said once: something asked for hands, and none will ever be seen.
                log::warn!("hands are wanted and cannot be followed: {why}");
            }
            report.hands = hands.track(&rgba);
            report.gestures = classifier.update(report.hands.first(), t);
        }
        count += 1;
        let dt = window.elapsed().as_secs_f32();
        if dt >= 1.0 {
            fps = count as f32 / dt;
            count = 0;
            window = Instant::now();
        }
        report.fps = fps;
        report.at = Some(Instant::now());
        *shared.seen.lock().unwrap_or_else(PoisonError::into_inner) = report;
    }
}

/// Hand tracking when this build has it and the models are installed; nothing otherwise.
struct HandRunner {
    #[cfg(feature = "hands")]
    tracker: Option<lumap_vision::hands::HandTracker>,
}

impl HandRunner {
    #[cfg_attr(not(feature = "hands"), allow(clippy::needless_pass_by_value))]
    fn new(models: Option<std::path::PathBuf>) -> Self {
        #[cfg(feature = "hands")]
        {
            let tracker = models.and_then(|dir| {
                lumap_vision::hands::HandTracker::load(&dir)
                    .map_err(|e| log::warn!("hand tracking off: {e}"))
                    .ok()
            });
            Self { tracker }
        }
        #[cfg(not(feature = "hands"))]
        {
            let _ = models;
            Self {}
        }
    }

    #[cfg_attr(not(feature = "hands"), allow(clippy::unused_self))]
    fn track(&mut self, frame: &Rgba) -> Vec<HandPose> {
        #[cfg(feature = "hands")]
        {
            if let Some(t) = &mut self.tracker {
                return t.track(frame);
            }
        }
        let _ = frame;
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
    fn somebody_a_side_camera_sees_in_the_beam_is_kept_out_of_the_light() {
        let scan = crate::scan::leaning_scan("wall");
        let (cw, ch) = (scan.corr.cam_w, scan.corr.cam_h);
        let side = crate::scan::multicam::AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: lumap_core::project::CameraRole::SecondView,
            corr: scan.corr.clone(),
            map: scan.map.clone(),
            white: Gray::from_fn(cw, ch, |_, _| 200),
            black: Gray::from_fn(cw, ch, |_, _| 20),
            stats: scan.stats.clone(),
            lag_ms: 0,
        };
        // The projector shows white; the side camera sees the room as it should, but for
        // somebody standing in the middle of the beam.
        let projected = Gray::from_fn(cw, ch, |_, _| 255);
        let person = |x: u32, y: u32| (70..90).contains(&x) && (25..65).contains(&y);
        let observed = Gray::from_fn(cw, ch, |x, y| if person(x, y) { 60 } else { 200 });
        let beam = beam_raster(&side, &observed, &projected, (64, 36)).unwrap();
        assert_eq!((beam.width, beam.height), (64, 36));
        // Where the side camera sees the person, the projector's light is turned off...
        let p = scan.corr.get(80, 45).unwrap();
        let (bx, by) = (
            p.x / f64::from(scan.corr.proj_w),
            p.y / f64::from(scan.corr.proj_h),
        );
        assert!(beam.pass(bx, by) < 0.5, "{}", beam.pass(bx, by));
        // ...and elsewhere it is not.
        let q = scan.corr.get(30, 20).unwrap();
        let (qx, qy) = (
            q.x / f64::from(scan.corr.proj_w),
            q.y / f64::from(scan.corr.proj_h),
        );
        assert!((beam.pass(qx, qy) - 1.0).abs() < 1e-12);
        // An empty room dims nothing; a picture of another size says nothing.
        let empty = Gray::from_fn(cw, ch, |_, _| 200);
        let clear = beam_raster(&side, &empty, &projected, (64, 36)).unwrap();
        assert!(clear.data.iter().all(|v| *v == 0));
        assert!(beam_raster(&side, &Gray::new(4, 4), &projected, (64, 36)).is_none());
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
}
