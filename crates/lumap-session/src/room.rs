//! Room content: effects drawn from a projector's scan and the live camera (Trace the room,
//! Letters, Shadow fill, Shadow monsters, Snow that settles, Bouncing light, Marble run), and
//! Paint, drawn on the wall with a torch, a laser or a pinching hand.
//!
//! The project names these as `room` and `paint` sources; `lumap-sources` cannot build them (they
//! need the scan and the camera), so the app attaches a live source for each one here. Each runs
//! on its own thread at a third of the projector's resolution and the GPU scales it up, so the
//! render loop only ever picks up the newest frame.

use super::scan::ScanData;
use super::vision::Shared as VisionShared;
use lumap_core::geom::Vec2;
use lumap_core::project::{Brush, PaintInput, RoomEffect, SourceKind};
use lumap_sources::{Frame, FrameSource};
use lumap_vision::{features, letters, paint, physics, shadow, trace, Gray, Rgba};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Frame rate room content renders at.
const FPS: f64 = 30.0;
/// Fraction of the projector's resolution room content renders at.
const SCALE: u32 = 3;
/// What Letters spells when nothing else is set.
const POEM: &str = "THE WALL IS LISTENING TO YOU TONIGHT";

/// What a room or paint source reads every frame: the scan (once loaded) and the camera's
/// reports (once the camera runs).
#[derive(Default, Clone)]
pub struct Inputs {
    /// The projector's scan.
    pub scan: Option<Arc<ScanData>>,
    /// The camera's live reports.
    pub vision: Option<Arc<VisionShared>>,
    /// True when hand paint is driven by its own dedicated drawing camera (`draw_device`) rather
    /// than the wall camera that captured `scan`.
    pub own_camera: bool,
    /// Offline virtual pointer injected from the Simulated Wall Mini-Window (`(uv, is_light_spot)`).
    pub sim_pointer: Option<([f32; 2], bool)>,
}

/// Paint canvases cleared from OSC, MIDI, a gesture or a button, by source id.
fn clear_counters() -> &'static Mutex<HashMap<String, Arc<AtomicU64>>> {
    static COUNTERS: OnceLock<Mutex<HashMap<String, Arc<AtomicU64>>>> = OnceLock::new();
    COUNTERS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn counter(id: &str) -> Arc<AtomicU64> {
    let mut map = clear_counters()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Arc::clone(map.entry(id.to_string()).or_default())
}

/// Clears a paint source's strokes (`/paint/<id>/clear`). False when no such paint is running.
pub fn clear_paint(id: &str) -> bool {
    let map = clear_counters()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    match map.get(id) {
        Some(c) => {
            c.fetch_add(1, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

/// A room source nobody has asked for a frame for this long stops drawing until it is asked
/// again: a show keeps several of them dark for minutes at a time.
const REST_AFTER: Duration = Duration::from_millis(1500);

/// When a room source was last asked for a frame, shared with its render thread.
#[derive(Clone)]
struct Asked {
    born: Instant,
    at_ms: Arc<AtomicU64>,
}

impl Asked {
    fn new() -> Self {
        Self {
            born: Instant::now(),
            at_ms: Arc::new(AtomicU64::new(0)),
        }
    }

    fn now(&self) {
        self.at_ms
            .store(self.born.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    /// True once nobody has asked for longer than [`REST_AFTER`].
    fn resting(&self) -> bool {
        let since = (self.born.elapsed().as_millis() as u64)
            .saturating_sub(self.at_ms.load(Ordering::Relaxed));
        since > REST_AFTER.as_millis() as u64
    }
}

/// A live room or paint source: a render thread and its newest frame.
pub struct RoomSource {
    kind: Arc<Mutex<SourceKind>>,
    latest: Arc<Mutex<Option<Arc<Frame>>>>,
    stop: Arc<AtomicBool>,
    asked: Asked,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl RoomSource {
    /// Starts rendering `kind` (a `Room` or `Paint` source) for source `id`.
    pub fn start(id: &str, kind: SourceKind, inputs: Arc<Mutex<Inputs>>) -> Self {
        let kind = Arc::new(Mutex::new(kind));
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let clears = counter(id);
        let asked = Asked::new();
        let (k, l, s) = (Arc::clone(&kind), Arc::clone(&latest), Arc::clone(&stop));
        let a = asked.clone();
        let thread = std::thread::Builder::new()
            .name(format!("lumap-room-{id}"))
            .spawn(move || render_loop(&k, &inputs, &l, &s, &clears, &a))
            .ok();
        Self {
            kind,
            latest,
            stop,
            asked,
            thread,
        }
    }
}

impl Drop for RoomSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl FrameSource for RoomSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.asked.now();
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        *self.kind.lock().unwrap_or_else(PoisonError::into_inner) = kind.clone();
    }
}

/// What a render thread keeps between frames.
#[derive(Default)]
struct State {
    scan_key: usize,
    size: (u32, u32),
    edges: Option<Gray>,
    trace: Option<trace::Trace>,
    world: Option<(physics::Kind, physics::World)>,
    letters: Option<letters::LetterRain>,
    letters_text: String,
    canvas: Option<paint::Canvas>,
    cleared: u64,
    out: Rgba,
}

fn render_loop(
    kind: &Mutex<SourceKind>,
    inputs: &Mutex<Inputs>,
    latest: &Mutex<Option<Arc<Frame>>>,
    stop: &AtomicBool,
    clears: &AtomicU64,
    asked: &Asked,
) {
    let started = Instant::now();
    let mut last = started;
    let mut state = State::default();
    while !stop.load(Ordering::Relaxed) {
        let drawn = latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        if drawn && asked.resting() {
            // Dark and unasked for: wait, and carry on from here when asked again.
            std::thread::sleep(Duration::from_millis(40));
            last = Instant::now();
            continue;
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f64().min(0.1);
        last = now;
        let t = now.duration_since(started).as_secs_f64();
        let kind = kind.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let inputs = inputs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let wipe = clears.load(Ordering::Relaxed);
        let frame = render(&kind, &inputs, &mut state, dt, t, wipe);
        *latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(frame));
        let spent = now.elapsed();
        let budget = Duration::from_secs_f64(1.0 / FPS);
        if let Some(rest) = budget.checked_sub(spent) {
            std::thread::sleep(rest);
        }
    }
}

/// One frame of a room or paint source.
fn render(
    kind: &SourceKind,
    inputs: &Inputs,
    state: &mut State,
    dt: f64,
    t: f64,
    wipe: u64,
) -> Frame {
    let size = inputs.scan.as_ref().map_or((640, 360), |s| {
        (
            (s.corr.proj_w / SCALE).max(16),
            (s.corr.proj_h / SCALE).max(16),
        )
    });
    let key = inputs.scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize);
    if key != state.scan_key || size != state.size {
        *state = State {
            scan_key: key,
            size,
            edges: inputs.scan.as_ref().map(|s| shrink_edges(&s.edges, size)),
            out: Rgba::new(size.0, size.1),
            ..State::default()
        };
    }
    let (w, h) = size;
    let shadow = shadow_mask(inputs, kind, size);
    match kind {
        SourceKind::Room {
            effect,
            color,
            speed,
            text,
            ..
        } => render_room_effect(state, &shadow, *effect, *color, *speed, text, dt, t),
        SourceKind::Paint {
            input,
            brush,
            color,
            size: stroke,
            fade_seconds,
            ..
        } => {
            let canvas = state.canvas.get_or_insert_with(|| paint::Canvas::new(w, h));
            if wipe != state.cleared {
                canvas.clear();
                state.cleared = wipe;
            }
            let pen = pen_position(inputs, *input, size);
            canvas.pen(pen, t);
            canvas.render(
                &mut state.out,
                *brush,
                *color,
                *stroke / SCALE as f32,
                *fade_seconds,
                t,
            );
        }
        _ => {}
    }
    Frame {
        width: w,
        height: h,
        rgba: state.out.data.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_room_effect(
    state: &mut State,
    shadow: &Gray,
    effect: RoomEffect,
    color: [f32; 4],
    speed: f32,
    text: &str,
    dt: f64,
    t: f64,
) {
    let (w, h) = state.size;
    let t = t * f64::from(speed);
    match effect {
        RoomEffect::Trace => {
            let edges = state.edges.clone().unwrap_or_else(|| Gray::new(w, h));
            let tr = state.trace.get_or_insert_with(|| trace::Trace::new(&edges));
            tr.render(&mut state.out, color, speed, t);
        }
        RoomEffect::Letters => {
            let active = if text.trim().is_empty() { POEM } else { text };
            if state.letters.is_none() || state.letters_text != active {
                state.letters = Some(letters::LetterRain::new(w, h, active, 7));
                state.letters_text = active.to_string();
            }
            if let Some(rain) = &mut state.letters {
                rain.step(dt * f64::from(speed), shadow);
                rain.render(&mut state.out, color, (h as f32 / 120.0).max(1.0));
            }
        }
        RoomEffect::ShadowFill => fill_shadow(&mut state.out, shadow, color, t),
        RoomEffect::ShadowMonsters => monsters(&mut state.out, shadow, color, t),
        RoomEffect::Snow | RoomEffect::Bounce | RoomEffect::MarbleRun => {
            let pk = match effect {
                RoomEffect::Snow => physics::Kind::Snow,
                RoomEffect::Bounce => physics::Kind::Bounce,
                _ => physics::Kind::Marble,
            };
            if state.world.as_ref().is_none_or(|(k, _)| *k != pk) {
                let mut world = physics::World::new(w, h, pk, 11);
                if let Some(e) = &state.edges {
                    world.set_static(&dilate(e));
                }
                state.world = Some((pk, world));
            }
            if let Some((_, world)) = &mut state.world {
                world.set_dynamic(shadow);
                world.step(dt * f64::from(speed));
                world.render(&mut state.out, color, t);
            }
        }
    }
}

/// Camera pixel → source pixel, through the scan.
fn to_source(scan: &ScanData, cam: Vec2, size: (u32, u32)) -> Option<Vec2> {
    let p = scan.corr.sample(cam)?;
    Some(Vec2::new(
        p.x * f64::from(size.0) / f64::from(scan.corr.proj_w),
        p.y * f64::from(size.1) / f64::from(scan.corr.proj_h),
    ))
}

/// Where the pen is: the tracked light, a pinching hand's fingertips, or an offline simulated
/// light pointer from the Simulated Wall Mini-Window.
fn pen_position(inputs: &Inputs, input: PaintInput, size: (u32, u32)) -> Option<Vec2> {
    if let Some(([u, v], true)) = inputs.sim_pointer {
        return Some(Vec2::new(
            (f64::from(u) * f64::from(size.0)).clamp(0.0, f64::from(size.0.saturating_sub(1))),
            (f64::from(v) * f64::from(size.1)).clamp(0.0, f64::from(size.1.saturating_sub(1))),
        ));
    }
    let vision = inputs.vision.as_ref()?;
    let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
    match input {
        PaintInput::Light => {
            let scan = inputs.scan.as_ref()?;
            seen.spot.and_then(|(p, _)| to_source(scan, p, size))
        }
        PaintInput::Hand => {
            let pinching = seen
                .gestures
                .iter()
                .any(|g| g.gesture == lumap_core::cammap::Gesture::Pinch && g.value >= 0.5);
            let hand = seen.hands.first()?;
            if !pinching {
                return None;
            }
            let tip = lumap_vision::gestures::pinch_point(hand);
            if inputs.own_camera {
                let (cw, ch) = (f64::from(seen.size.0), f64::from(seen.size.1));
                if cw <= 0.0 || ch <= 0.0 {
                    return None;
                }
                return Some(Vec2::new(
                    (tip.x / cw * f64::from(size.0))
                        .clamp(0.0, f64::from(size.0.saturating_sub(1))),
                    (tip.y / ch * f64::from(size.1))
                        .clamp(0.0, f64::from(size.1.saturating_sub(1))),
                ));
            }
            let scan = inputs.scan.as_ref()?;
            to_source(scan, tip, size)
        }
    }
}

/// Maps a pinching fingertip `tip` in `vision_cam` coordinates (`cam_size`) onto normalised
/// projector coordinates (`[0..1]^2`) for `scan`, avoiding cross-camera `scan.corr` warping when
/// `vision_cam` is a dedicated drawing camera different from `scan.stats.camera`.
#[must_use]
pub fn map_hand_to_projector(
    scan: &ScanData,
    tip: Vec2,
    cam_size: (u32, u32),
    vision_cam: Option<&str>,
) -> Option<Vec2> {
    let separate_draw_cam =
        vision_cam.is_some_and(|c| !scan.stats.camera.is_empty() && c != scan.stats.camera);
    if separate_draw_cam && cam_size.0 > 0 && cam_size.1 > 0 {
        return Some(Vec2::new(
            (tip.x / f64::from(cam_size.0)).clamp(0.0, 1.0),
            (tip.y / f64::from(cam_size.1)).clamp(0.0, 1.0),
        ));
    }
    scan.corr.sample(tip).map(|p| {
        Vec2::new(
            p.x / f64::from(scan.corr.proj_w),
            p.y / f64::from(scan.corr.proj_h),
        )
    })
}

/// People's shadows (or offline Simulated Wall shadow brush) in source pixels.
fn shadow_mask(inputs: &Inputs, kind: &SourceKind, size: (u32, u32)) -> Gray {
    let (w, h) = size;
    let wants = matches!(kind, SourceKind::Room { effect, .. } if effect.needs_camera());
    if !wants {
        return Gray::new(w, h);
    }
    if let Some(([u, v], false)) = inputs.sim_pointer {
        let has_live = inputs.vision.as_ref().is_some_and(|vis| {
            inputs.scan.as_ref().is_some_and(|s| {
                vis.seen
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .shadows
                    .contains_key(&s.projector)
            })
        });
        if !has_live {
            return sim_shadow_blob(w, h, u, v);
        }
    }
    let (Some(scan), Some(vision)) = (&inputs.scan, &inputs.vision) else {
        return Gray::new(w, h);
    };
    let mask = vision
        .seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .shadows
        .get(&scan.projector)
        .cloned();
    let Some(mask) = mask else {
        return Gray::new(w, h);
    };
    let (sx, sy) = (
        f64::from(scan.corr.proj_w) / f64::from(w),
        f64::from(scan.corr.proj_h) / f64::from(h),
    );
    shadow::to_projector(&mask, w, h, &|p: Vec2| {
        scan.map.sample(Vec2::new(p.x * sx, p.y * sy))
    })
}

fn sim_shadow_blob(w: u32, h: u32, u: f32, v: f32) -> Gray {
    let mut out = Gray::new(w, h);
    let cx = f64::from(u.clamp(0.0, 1.0)) * f64::from(w.max(1));
    let cy = f64::from(v.clamp(0.0, 1.0)) * f64::from(h.max(1));
    let r = f64::from(w.max(h).max(1)) * 0.048;
    let r2 = r * r;
    let x0 = (cx - r).floor().max(0.0) as u32;
    let y0 = (cy - r).floor().max(0.0) as u32;
    let x1 = ((cx + r).ceil() as u32).min(w);
    let y1 = ((cy + r).ceil() as u32).min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = f64::from(x) + 0.5 - cx;
            let dy = f64::from(y) + 0.5 - cy;
            if dx * dx + dy * dy <= r2 {
                out.set(x, y, 255);
            }
        }
    }
    out
}

/// Projector-resolution edges shrunk to the source size, keeping thin lines.
fn shrink_edges(edges: &Gray, size: (u32, u32)) -> Gray {
    let (w, h) = size;
    let mut out = Gray::new(w, h);
    if edges.width == 0 || edges.height == 0 {
        return out;
    }
    for y in 0..edges.height {
        for x in 0..edges.width {
            if edges.get(x, y) > 0 {
                let tx = (u64::from(x) * u64::from(w) / u64::from(edges.width)) as u32;
                let ty = (u64::from(y) * u64::from(h) / u64::from(edges.height)) as u32;
                out.set(tx.min(w - 1), ty.min(h - 1), 255);
            }
        }
    }
    out
}

/// Edges thickened by a pixel, so particles cannot slip through diagonal gaps.
fn dilate(g: &Gray) -> Gray {
    Gray::from_fn(g.width, g.height, |x, y| {
        let (x, y) = (i64::from(x), i64::from(y));
        let hit = (-1..=1).any(|dy| (-1..=1).any(|dx| g.at(x + dx, y + dy) > 0));
        if hit {
            255
        } else {
            0
        }
    })
}

/// Shadows filled with slowly moving colour; everything else clear.
fn fill_shadow(out: &mut Rgba, mask: &Gray, color: [f32; 4], t: f64) {
    for y in 0..out.height {
        for x in 0..out.width {
            let inside = mask.width == out.width && mask.get(x, y) > 0;
            let v = if inside {
                let wave = 0.65
                    + 0.35
                        * ((f64::from(x) * 0.045 + t * 1.7).sin()
                            * (f64::from(y) * 0.05 - t * 1.3).cos());
                [
                    (f64::from(color[0]) * wave * 255.0) as u8,
                    (f64::from(color[1]) * wave * 255.0) as u8,
                    (f64::from(color[2]) * wave * 255.0) as u8,
                    255,
                ]
            } else {
                [0, 0, 0, 0]
            };
            out.set(x, y, v);
        }
    }
}

/// Every big enough shadow grows two blinking eyes and a row of teeth near its top.
fn monsters(out: &mut Rgba, mask: &Gray, color: [f32; 4], t: f64) {
    out.data.fill(0);
    if mask.width != out.width || mask.height != out.height {
        return;
    }
    let min_area = f64::from(out.width * out.height) * 0.004;
    for blob in features::contours(mask) {
        if features::polygon_area(&blob).abs() < min_area {
            continue;
        }
        let (mut lo, mut hi) = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
        for p in &blob {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let (bw, bh) = (hi.x - lo.x, hi.y - lo.y);
        let r = (bw.min(bh) * 0.09).max(2.0);
        let eye_y = lo.y + bh * 0.22;
        let blink = (t * 0.9).fract() < 0.06;
        for ex in [lo.x + bw * 0.36, lo.x + bw * 0.64] {
            if blink {
                disc(out, Vec2::new(ex, eye_y), r, 0.25, [255, 255, 255, 255]);
            } else {
                disc(out, Vec2::new(ex, eye_y), r, 1.0, [255, 255, 255, 255]);
                let look = Vec2::new((t * 0.7).sin() * r * 0.4, 0.0);
                disc(
                    out,
                    Vec2::new(ex, eye_y) + look,
                    r * 0.45,
                    1.0,
                    [10, 10, 10, 255],
                );
            }
        }
        let tooth = [
            (f64::from(color[0]) * 255.0) as u8,
            (f64::from(color[1]) * 255.0) as u8,
            (f64::from(color[2]) * 255.0) as u8,
            255,
        ];
        let mouth_y = lo.y + bh * 0.4;
        let n = 6;
        for i in 0..n {
            let cx = lo.x + bw * (0.3 + 0.4 * f64::from(i) / f64::from(n - 1));
            triangle(out, Vec2::new(cx, mouth_y), r * 0.6, r * 1.1, tooth);
        }
    }
}

/// A filled ellipse (`squash` < 1 flattens it, for a blink).
fn disc(out: &mut Rgba, c: Vec2, r: f64, squash: f64, v: [u8; 4]) {
    let ry = (r * squash).max(0.5);
    let (x0, x1) = ((c.x - r).floor() as i64, (c.x + r).ceil() as i64);
    let (y0, y1) = ((c.y - ry).floor() as i64, (c.y + ry).ceil() as i64);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = ((x as f64 + 0.5 - c.x) / r, (y as f64 + 0.5 - c.y) / ry);
            if dx * dx + dy * dy <= 1.0 {
                put(out, x, y, v);
            }
        }
    }
}

/// A downward-pointing tooth.
fn triangle(out: &mut Rgba, top: Vec2, half: f64, height: f64, v: [u8; 4]) {
    let (y0, y1) = (top.y.floor() as i64, (top.y + height).ceil() as i64);
    for y in y0..=y1 {
        let k = 1.0 - ((y as f64 - top.y) / height).clamp(0.0, 1.0);
        let span = half * k;
        for x in (top.x - span).floor() as i64..=(top.x + span).ceil() as i64 {
            put(out, x, y, v);
        }
    }
}

fn put(out: &mut Rgba, x: i64, y: i64, v: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as u32) < out.width && (y as u32) < out.height {
        out.set(x as u32, y as u32, v);
    }
}

/// The live room and paint sources the app has attached, by source id.
#[derive(Default)]
pub struct Runtime {
    attached: HashMap<String, (SourceKind, Arc<Mutex<Inputs>>)>,
    epoch: Option<u64>,
    sim_pointer: Option<(String, [f32; 2], bool)>,
}

impl Runtime {
    /// Sets an offline virtual shadow/light pointer from the Simulated Wall Mini-Window
    /// (`(projector_id, normalized_uv, is_light_spot)`).
    pub fn set_sim_pointer(&mut self, pointer: Option<(String, [f32; 2], bool)>) {
        self.sim_pointer = pointer;
    }
    /// Attaches a live source for every room and paint source of the show (again after the
    /// sources were reopened), and keeps each one's inputs current.
    pub fn sync(&mut self, editor: &mut super::Editor, vision: Option<&Arc<VisionShared>>) {
        if self.epoch != Some(editor.sources_epoch) {
            self.attached.clear();
            self.epoch = Some(editor.sources_epoch);
        }
        // Room views and the room's edges draw from the scans too.
        let mut views = std::mem::take(&mut editor.room_views);
        views.sync(editor);
        editor.room_views = views;
        let wanted: Vec<(String, SourceKind)> = editor
            .project
            .sources
            .iter()
            .filter(|s| matches!(s.kind, SourceKind::Room { .. } | SourceKind::Paint { .. }))
            .map(|s| (s.id.clone(), s.kind.clone()))
            .collect();
        self.attached
            .retain(|id, _| wanted.iter().any(|(w, _)| w == id));
        for (id, kind) in wanted {
            let projector = match &kind {
                SourceKind::Room { projector, .. } | SourceKind::Paint { projector, .. } => {
                    projector.clone()
                }
                _ => continue,
            };
            let scan = editor.scans.get(&projector);
            let draw_dev = editor.project.camera.draw_device.as_str();
            let own_camera = matches!(
                &kind,
                SourceKind::Paint {
                    input: PaintInput::Hand,
                    ..
                }
            ) && !draw_dev.is_empty()
                && scan.as_ref().is_none_or(|s| s.stats.camera != draw_dev);
            let sim_pointer = self
                .sim_pointer
                .as_ref()
                .filter(|(p, _, _)| *p == projector)
                .map(|(_, uv, spot)| (*uv, *spot));
            let inputs = Inputs {
                scan,
                vision: vision.cloned(),
                own_camera,
                sim_pointer,
            };
            let same_kind = self
                .attached
                .get(&id)
                .is_some_and(|(k, _)| std::mem::discriminant(k) == std::mem::discriminant(&kind));
            if same_kind {
                if let Some((k, shared)) = self.attached.get_mut(&id) {
                    *shared.lock().unwrap_or_else(PoisonError::into_inner) = inputs;
                    k.clone_from(&kind);
                }
                continue;
            }
            let shared = Arc::new(Mutex::new(inputs));
            let source = RoomSource::start(&id, kind.clone(), Arc::clone(&shared));
            editor.sources.insert(id.clone(), Box::new(source));
            self.attached.insert(id, (kind, shared));
        }
    }

    /// True when some attached source watches the camera (paint, or a shadow effect).
    pub fn needs_camera(&self) -> (bool, bool, bool) {
        let mut spot = false;
        let mut hands = false;
        let mut shadows = false;
        for (k, _) in self.attached.values() {
            match k {
                SourceKind::Paint {
                    input: PaintInput::Light,
                    ..
                } => spot = true,
                SourceKind::Paint {
                    input: PaintInput::Hand,
                    ..
                } => hands = true,
                SourceKind::Room { effect, .. } if effect.needs_camera() => shadows = true,
                _ => {}
            }
        }
        (spot, hands, shadows)
    }

    /// Projectors whose room effects need shadows.
    pub fn shadow_projectors(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .attached
            .values()
            .filter_map(|(k, _)| match k {
                SourceKind::Room {
                    projector, effect, ..
                } if effect.needs_camera() => Some(projector.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// The brushes and inputs offered for paint, for the inspector.
pub fn brushes() -> [Brush; 4] {
    Brush::ALL
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_room_source_nobody_asks_for_rests_until_it_is_asked_again() {
        let fresh = Asked::new();
        assert!(!fresh.resting(), "new: it draws its first pictures unasked");
        let Some(born) = Instant::now().checked_sub(REST_AFTER * 4) else {
            return;
        };
        let old = Asked {
            born,
            at_ms: Arc::new(AtomicU64::new(0)),
        };
        assert!(old.resting(), "nobody asked for a long time");
        old.now();
        assert!(!old.resting(), "asked: it draws again");
    }

    #[test]
    fn edges_shrink_and_thicken_and_clearing_reaches_running_paint() {
        let mut e = Gray::new(9, 9);
        e.set(4, 4, 255);
        let small = shrink_edges(&e, (3, 3));
        assert_eq!(small.get(1, 1), 255);
        let thick = dilate(&small);
        assert_eq!(thick.get(0, 0), 255);
        assert!(!clear_paint("nobody"));
        let c = counter("paint-a");
        assert!(clear_paint("paint-a"));
        assert_eq!(c.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn shadows_fill_and_monsters_draw_inside_the_shadow_only() {
        let mut mask = Gray::new(60, 60);
        for y in 10..50 {
            for x in 15..45 {
                mask.set(x, y, 255);
            }
        }
        let mut out = Rgba::new(60, 60);
        fill_shadow(&mut out, &mask, [1.0, 0.5, 0.0, 1.0], 0.3);
        assert_eq!(out.get(0, 0)[3], 0);
        assert_eq!(out.get(30, 30)[3], 255);
        monsters(&mut out, &mask, [1.0, 1.0, 1.0, 1.0], 0.3);
        assert!(out.data.chunks_exact(4).any(|p| p == [255, 255, 255, 255]));
        assert_eq!(out.get(0, 0)[3], 0);
    }

    #[test]
    fn a_room_source_renders_without_a_scan_and_stops_on_drop() {
        let kind = SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
        };
        let mut src = RoomSource::start(
            "snow",
            kind.clone(),
            Arc::new(Mutex::new(Inputs::default())),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut frame = src.frame(0.0);
        while frame.is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            frame = src.frame(0.0);
        }
        let frame = frame.unwrap();
        assert_eq!((frame.width, frame.height), (640, 360));
        assert!(src.is_live());
        src.configure(&kind);
        drop(src);
    }

    #[test]
    fn hand_paint_with_own_draw_device_maps_through_drawing_camera_directly() {
        let mut seen = crate::vision::Seen {
            size: (200, 100),
            ..Default::default()
        };
        seen.gestures.push(lumap_vision::gestures::GestureReading {
            gesture: lumap_core::cammap::Gesture::Pinch,
            value: 1.0,
        });
        let mut lm = [Vec2::new(0.0, 0.0); 21];
        lm[4] = Vec2::new(100.0, 50.0);
        lm[8] = Vec2::new(100.0, 50.0);
        seen.hands.push(lumap_vision::gestures::HandPose {
            landmarks: lm,
            handedness: 1.0,
            score: 0.99,
        });
        let shared = Arc::new(VisionShared::default());
        *shared.seen.lock().unwrap() = seen;
        let inputs = Inputs {
            scan: None,
            vision: Some(shared),
            own_camera: true,
            sim_pointer: None,
        };
        let pt = pen_position(&inputs, PaintInput::Hand, (600, 300)).unwrap();
        assert!(
            (pt.x - 300.0).abs() < 2.0 && (pt.y - 150.0).abs() < 2.0,
            "{pt:?}"
        );
    }
}
