//! Room content: effects drawn from a projector's scan and the live camera (Trace the room,
//! Letters, Shadow fill, Shadow monsters, Snow that settles, Bouncing light, Marble run), and
//! Paint, drawn on the wall with a torch, a laser or a pinching hand.
//!
//! The project names these as `room` and `paint` sources; `lumap-sources` cannot build them (they
//! need the scan and the camera), so the app attaches a live source for each one here. Each runs
//! on its own thread at a third of the projector's resolution and the GPU scales it up, so the
//! render loop only ever picks up the newest frame.

use super::scan::ScanData;
use super::vision::{PaintFloor, Shared as VisionShared, OFF_CANVAS};
use lumap_core::game::ControllerLocation;
use lumap_core::geom::Vec2;
use lumap_core::project::{Brush, PaintInput, RoomEffect, SourceKind};
use lumap_sources::{Frame, FrameSource};
use lumap_vision::room_fx::{Lamp, Lamps};
use lumap_vision::{letters, paint, physics, shadow, shadowplay, trace, Gray, Rgba};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

pub mod fields;
pub mod light_fx;
mod nature;
mod shadows;
pub mod signals;
mod solids;
#[cfg(test)]
mod tests;
pub mod whole;

pub use shadows::{brightest, expectation, Expectation};
pub use signals::LiveSignals;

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
    /// The luma of what the projector shows behind a shadow effect, while a camera is watching
    /// for shadows (see [`Runtime::set_backdrop`]): what the effect lays its backlight over.
    pub backdrop: Option<Arc<Gray>>,
    /// What is happening in the room this frame: the controller, the sound and the Simulated
    /// Wall's pointer (see [`LiveSignals`]).
    pub signals: LiveSignals,
}

/// The size room content draws at for `scan`: a third of its projector, at least 16 pixels
/// each way, or 640 by 360 with no scan.
#[must_use]
pub fn source_size(scan: Option<&Arc<ScanData>>) -> (u32, u32) {
    scan.map_or((640, 360), |s| {
        (
            (s.corr.proj_w / SCALE).max(16),
            (s.corr.proj_h / SCALE).max(16),
        )
    })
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
    /// Every edge the scan found, at the source size: what Trace runs along.
    edges: Option<Gray>,
    /// The edges a particle treats as solid (see `solids::structure`), made when first asked for.
    solids: Option<Gray>,
    trace: Option<trace::Trace>,
    world: Option<(physics::Kind, physics::World)>,
    letters: Option<letters::LetterRain>,
    letters_text: String,
    /// The shadows settled over time, for the effects that draw in them.
    shadows: Option<shadowplay::ShadowPlay>,
    canvas: Option<paint::Canvas>,
    cleared: u64,
    /// The effect's own time in seconds: real time scaled by its speed as it passes, so a
    /// change of speed changes the pace from here on and never where things are.
    clock: f64,
    /// The light and relief effects' fields and state.
    light: light_fx::LightFx,
    /// A physics and nature effect's simulation.
    nature: Option<nature::Nature>,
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
    let size = source_size(inputs.scan.as_ref());
    let key = inputs.scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize);
    if key != state.scan_key || size != state.size {
        *state = State {
            scan_key: key,
            size,
            edges: inputs
                .scan
                .as_ref()
                .map(|s| solids::shrink_edges(&s.edges, size)),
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
            tuning,
            ..
        } if light_fx::draws(*effect) => {
            let frame = light_fx::Frame {
                effect: *effect,
                color: *color,
                speed: *speed,
                tuning,
                shadow: &shadow,
                dt,
            };
            light_fx::render(&mut state.light, &mut state.out, inputs, &frame, size);
        }
        SourceKind::Room {
            effect,
            color,
            speed,
            tuning,
            ..
        } if nature::owns(*effect) => {
            let look = nature::Look {
                effect: *effect,
                color: *color,
                speed: *speed,
                tuning: *tuning,
            };
            nature::render(
                &mut state.nature,
                &mut state.out,
                inputs,
                &shadow,
                size,
                &look,
                dt,
            );
        }
        SourceKind::Room {
            effect,
            color,
            speed,
            text,
            ..
        } => {
            render_room_effect(state, inputs, &shadow, *effect, *color, *speed, text, dt);
        }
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
            // The pen draws the way the source is set now; what is already on the wall stays
            // the way it was drawn.
            canvas.set_style(paint::Style {
                brush: *brush,
                color: *color,
                size: *stroke / SCALE as f32,
            });
            let pen = pen_position(inputs, *input, size);
            canvas.pen(pen, t);
            canvas.render(&mut state.out, *fade_seconds, t);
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
    inputs: &Inputs,
    shadow: &Gray,
    effect: RoomEffect,
    color: [f32; 4],
    speed: f32,
    text: &str,
    dt: f64,
) {
    let (w, h) = state.size;
    let scan = inputs.scan.as_deref();
    let pace = if speed.is_finite() {
        f64::from(speed)
    } else {
        0.0
    };
    state.clock += dt * pace;
    let t = state.clock;
    match effect {
        RoomEffect::Trace => {
            if state.trace.is_none() {
                // Cut into chains once per scan; the edge map itself is only ever borrowed.
                state.trace = Some(match &state.edges {
                    Some(edges) => trace::Trace::new(edges),
                    None => trace::Trace::new(&Gray::new(w, h)),
                });
            }
            if let Some(tr) = &state.trace {
                tr.render(&mut state.out, color, t);
            }
        }
        RoomEffect::Letters => {
            let active = if text.trim().is_empty() { POEM } else { text };
            if state.letters.is_none() || state.letters_text != active {
                let scale = (h as f32 / 120.0).max(1.0);
                state.letters = Some(letters::LetterRain::new(w, h, active, scale, 7));
                state.letters_text = active.to_string();
            }
            // Letters land on the room's ledges as well as on people's shadows.
            room_solids(state, scan);
            let ledges = state.solids.as_ref();
            if let Some(rain) = &mut state.letters {
                rain.step(dt * pace, ledges, shadow);
                rain.render(&mut state.out, color);
            }
        }
        RoomEffect::ShadowFill | RoomEffect::ShadowMonsters => {
            let play = state
                .shadows
                .get_or_insert_with(|| shadowplay::ShadowPlay::new(w, h));
            let look = shadowplay::Look {
                color,
                backdrop: inputs.backdrop.as_deref(),
            };
            if effect == RoomEffect::ShadowFill {
                play.fill(&mut state.out, shadow, &look, dt, t);
            } else {
                play.monsters(&mut state.out, shadow, &look, dt, t);
            }
        }
        RoomEffect::Snow | RoomEffect::Bounce | RoomEffect::MarbleRun => {
            let pk = match effect {
                RoomEffect::Snow => physics::Kind::Snow,
                RoomEffect::Bounce => physics::Kind::Bounce,
                _ => physics::Kind::Marble,
            };
            if state.world.as_ref().is_none_or(|(k, _)| *k != pk) {
                let mut world = physics::World::new(w, h, pk, 11);
                if let Some(solid) = room_solids(state, scan) {
                    world.set_static(solid);
                }
                state.world = Some((pk, world));
            }
            if let Some((_, world)) = &mut state.world {
                world.set_dynamic(shadow);
                world.step(dt * pace);
                world.render(&mut state.out, color, t);
            }
        }
        // Drawn before this is reached: by `light_fx`, and by `nature::render` from `render`.
        RoomEffect::Topography
        | RoomEffect::RoomArcs
        | RoomEffect::Kintsugi
        | RoomEffect::ShadowPortals
        | RoomEffect::Waterfall
        | RoomEffect::ShadowVines
        | RoomEffect::AcousticRipples
        | RoomEffect::Fireflies => {}
    }
}

/// The room's solids at the source size, made from the scan the first time they are asked for.
fn room_solids<'a>(state: &'a mut State, scan: Option<&ScanData>) -> Option<&'a Gray> {
    if state.solids.is_none() {
        let size = state.size;
        state.solids = scan.map(|s| solids::seal(&solids::structure(s, size)));
    }
    state.solids.as_ref()
}

/// Camera pixel → source pixel, through the scan.
fn to_source(scan: &ScanData, cam: Vec2, size: (u32, u32)) -> Option<Vec2> {
    let p = scan.corr.sample(cam)?;
    Some(Vec2::new(
        p.x * f64::from(size.0) / f64::from(scan.corr.proj_w),
        p.y * f64::from(size.1) / f64::from(scan.corr.proj_h),
    ))
}

/// Where a fingertip a drawing camera sees is, across and down a `0..=1` square. A drawing
/// camera faces the person who draws, so its picture is their mirror image: x is flipped, and
/// a hand moving to their right draws to the right, as it does in the mirrored preview.
fn mirrored(tip: Vec2, cam: (u32, u32)) -> Option<Vec2> {
    if cam.0 == 0 || cam.1 == 0 {
        return None;
    }
    Some(Vec2::new(
        (1.0 - tip.x / f64::from(cam.0)).clamp(0.0, 1.0),
        (tip.y / f64::from(cam.1)).clamp(0.0, 1.0),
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
                let n = mirrored(tip, seen.size)?;
                return Some(Vec2::new(
                    (n.x * f64::from(size.0)).min(f64::from(size.0.saturating_sub(1))),
                    (n.y * f64::from(size.1)).min(f64::from(size.1.saturating_sub(1))),
                ));
            }
            let scan = inputs.scan.as_ref()?;
            to_source(scan, tip, size)
        }
    }
}

/// Maps a pinching fingertip `tip` in `vision_cam` coordinates (`cam_size`) onto normalised
/// projector coordinates (`[0..1]^2`) for `scan`, avoiding cross-camera `scan.corr` warping when
/// `vision_cam` is a dedicated drawing camera different from `scan.stats.camera`. A drawing
/// camera's picture is mirrored, as it is for paint.
#[must_use]
pub fn map_hand_to_projector(
    scan: &ScanData,
    tip: Vec2,
    cam_size: (u32, u32),
    vision_cam: Option<&str>,
) -> Option<Vec2> {
    let separate_draw_cam =
        vision_cam.is_some_and(|c| !scan.stats.camera.is_empty() && c != scan.stats.camera);
    if separate_draw_cam {
        if let Some(n) = mirrored(tip, cam_size) {
            return Some(n);
        }
    }
    scan.corr.sample(tip).map(|p| {
        Vec2::new(
            p.x / f64::from(scan.corr.proj_w),
            p.y / f64::from(scan.corr.proj_h),
        )
    })
}

/// Whether a source watches the camera for people's shadows: a room effect that needs them,
/// or one the camera only adds to, in a show that set it to react to the camera.
fn watches_shadows(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Room { effect, tuning, .. } if effect.watches_camera(tuning.camera_react)
    )
}

/// People's shadows (or offline Simulated Wall shadow brush) in source pixels.
fn shadow_mask(inputs: &Inputs, kind: &SourceKind, size: (u32, u32)) -> Gray {
    let (w, h) = size;
    if !watches_shadows(kind) {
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

/// How long a backdrop stands after the app last gave one. While a camera watches for
/// shadows one comes several times a second; when it stops, the backlight goes with it.
const BACKDROP_KEEPS: Duration = Duration::from_secs(1);

/// Whether `effect` lays a backlight under what it draws, so that a wall the rest of the show
/// leaves dark has light for a shadow to stand in.
fn backlit(effect: RoomEffect) -> bool {
    matches!(effect, RoomEffect::ShadowFill | RoomEffect::ShadowMonsters)
}

/// The beat of the song the jukebox is heard playing, at clock time `now` of the room's
/// ear, when the show maker listened to it; `None` while no listened song is heard, so the
/// ear guesses from the level. The jukebox says where a song is only once its sound has been
/// heard and the cues put in step with it, so a song that starts late never beats early.
fn song_beat(editor: &super::Editor, now: f64) -> Option<signals::KnownBeat> {
    let (track, into) = editor.jukebox.heard_place()?;
    let path = &editor.project.soundtrack.tracks.get(track)?.path;
    let song = editor.project.beatmap.song(path)?;
    signals::known_beat(song, into, now)
}

/// The live room and paint sources the app has attached, by source id.
#[derive(Default)]
pub struct Runtime {
    attached: HashMap<String, (SourceKind, Arc<Mutex<Inputs>>)>,
    epoch: Option<u64>,
    sim_pointer: Option<(String, [f32; 2], bool)>,
    /// What each projector shows behind its shadow effects, and when the app said so.
    backdrops: HashMap<String, (Instant, Arc<Gray>)>,
    /// When the runtime first synced: the clock its ear and trigger follow.
    born: Option<Instant>,
    /// Follows the room's sound for the effects.
    ear: signals::Ear,
    /// Follows each lamp's triggers for the effects, by the controller's id.
    triggers: HashMap<String, signals::Trigger>,
    /// The lamps located when the room was last listened to, with where each stands.
    lamps: Vec<(Lamp, ControllerLocation)>,
    /// Each paint source's newest frame, by source id, shared with the thread that draws it.
    paint_frames: HashMap<String, Arc<Mutex<Option<Arc<Frame>>>>>,
    /// Which canvas pixel each camera pixel sees, by projector: for the scan (by address) and
    /// canvas size it was worked out for.
    canvas_maps: HashMap<String, CanvasMap>,
}

/// A camera-to-canvas map (see [`canvas_map`]) with the scan's address and the canvas size it
/// was made for.
type CanvasMap = (usize, (u32, u32), Arc<Vec<u32>>);

/// For each pixel of `scan`'s camera, row by row, the pixel of a paint canvas `size` big that
/// it sees (the canvas covers the projector's whole frame, as the pen draws on it), or
/// [`OFF_CANVAS`] where the scan read nothing.
#[must_use]
pub fn canvas_map(scan: &ScanData, size: (u32, u32)) -> Vec<u32> {
    let corr = &scan.corr;
    let (w, h) = size;
    let sx = f64::from(w) / f64::from(corr.proj_w.max(1));
    let sy = f64::from(h) / f64::from(corr.proj_h.max(1));
    (0..corr.cam_h)
        .flat_map(|y| (0..corr.cam_w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let Some(p) = corr.get(x, y) else {
                return OFF_CANVAS;
            };
            let (u, v) = ((p.x * sx).floor(), (p.y * sy).floor());
            if u < 0.0 || v < 0.0 || u >= f64::from(w) || v >= f64::from(h) {
                OFF_CANVAS
            } else {
                v as u32 * w + u as u32
            }
        })
        .collect()
}

impl Runtime {
    /// Tells the shadow effects on `projector` what it shows behind them: the luma of that
    /// picture at any size, as [`expectation`] works it out. They lay their backlight over
    /// its dark parts and draw nothing darker than it. A backdrop is forgotten a second
    /// after it was given.
    pub fn set_backdrop(&mut self, projector: &str, backdrop: Arc<Gray>, now: Instant) {
        self.backdrops
            .insert(projector.to_string(), (now, backdrop));
    }

    /// The attached sources whose picture follows the shadows on `projector`, in id order,
    /// each with whether it lays a backlight: what [`expectation`] leaves out of the picture
    /// the camera is told to expect.
    pub fn shadow_watchers(&self, projector: &str) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = self
            .attached
            .iter()
            .filter_map(|(id, (kind, _))| match kind {
                SourceKind::Room {
                    projector: p,
                    effect,
                    ..
                } if p == projector && watches_shadows(kind) => {
                    Some((id.clone(), backlit(*effect)))
                }
                _ => None,
            })
            .collect();
        out.sort();
        out
    }

    /// What is happening in the room at `now` for every room source, all but which lamps stand
    /// on each one's projector ([`Self::lamps_on`]) and the Simulated Wall's pointer: the sound
    /// (the louder of the songs and the ambient sound), the triggers and the room's colour.
    fn listen(&mut self, editor: &super::Editor, now: Instant) -> LiveSignals {
        let secs = now
            .saturating_duration_since(*self.born.get_or_insert(now))
            .as_secs_f64();
        let level = [editor.jukebox.levels(), editor.ambient_sound.levels()]
            .into_iter()
            .flatten()
            .map(|[l, r]| l.max(r))
            .fold(0.0, f32::max);
        self.ear.hear(level, secs);
        self.ear.know(song_beat(editor, secs));
        let mut out = LiveSignals {
            room_rgb: editor.game.active_lightbar.map(|c| f32::from(c) / 255.0),
            ..LiveSignals::default()
        };
        self.ear.fill(&mut out, secs);
        // Each lamp has its own trigger (with none chosen, Player 1's: see `state::lamps`).
        let lamps = editor.room_lamps();
        self.triggers
            .retain(|id, _| lamps.iter().any(|l| l.id == *id));
        self.lamps.clear();
        for lamp in lamps {
            let trigger = self.triggers.entry(lamp.id.clone()).or_default();
            trigger.feel(editor.lamp_trigger(&lamp.id, now), secs);
            let (pulse, held) = trigger.now(secs);
            out.trigger_pulse = out.trigger_pulse.max(pulse);
            out.trigger_held = out.trigger_held.max(held);
            let Some(place) = lamp.place else {
                continue;
            };
            let standing = Lamp {
                number: u8::try_from(lamp.number.saturating_sub(1)).unwrap_or(u8::MAX),
                rgb: lamp.rgb.map(|c| f32::from(c) / 255.0),
                trigger: pulse,
                held,
                ..Lamp::default()
            };
            self.lamps.push((standing, place));
        }
        out
    }

    /// The lamps standing on `projector`'s picture, as they were when the room was last
    /// listened to.
    fn lamps_on(&self, projector: &str) -> Lamps {
        let on = |(lamp, place): &(Lamp, ControllerLocation)| {
            let at =
                signals::controller_on(place.projector.as_deref(), place.projector_pos, projector);
            at.map(|pos| Lamp { pos, ..*lamp })
        };
        self.lamps.iter().filter_map(on).collect()
    }

    /// Sets an offline virtual shadow/light pointer from the Simulated Wall Mini-Window
    /// (`(projector_id, normalized_uv, is_light_spot)`).
    pub fn set_sim_pointer(&mut self, pointer: Option<(String, [f32; 2], bool)>) {
        self.sim_pointer = pointer;
    }
    /// Attaches a live source for every room and paint source of the show (again after the
    /// sources were reopened), and keeps each one's inputs current.
    pub fn sync(&mut self, editor: &mut super::Editor, vision: Option<&Arc<VisionShared>>) {
        if self.epoch != Some(editor.sources_epoch) {
            // The show's sources were gone through again. A room or paint source that came
            // through untouched is still drawing (its thread holds its inputs) and carries
            // on with its paint, its snow and its place in time; one that was opened again
            // has stopped, and is attached anew below.
            self.attached
                .retain(|_, (_, shared)| Arc::strong_count(shared) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let now = Instant::now();
        self.backdrops
            .retain(|_, (at, _)| now.saturating_duration_since(*at) < BACKDROP_KEEPS);
        let heard = self.listen(editor, now);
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
            let backdrop = match &kind {
                SourceKind::Room { effect, .. } if backlit(*effect) => {
                    self.backdrops.get(&projector).map(|(_, b)| Arc::clone(b))
                }
                _ => None,
            };
            let signals = LiveSignals {
                lamps: self.lamps_on(&projector),
                sim_pointer,
                ..heard
            };
            let inputs = Inputs {
                scan,
                vision: vision.cloned(),
                own_camera,
                sim_pointer,
                backdrop,
                signals,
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
            if matches!(kind, SourceKind::Paint { .. }) {
                self.paint_frames
                    .insert(id.clone(), Arc::clone(&source.latest));
            }
            editor.sources.insert(id.clone(), Box::new(source));
            self.attached.insert(id, (kind, shared));
        }
        self.paint_frames
            .retain(|id, _| self.attached.contains_key(id));
    }

    /// The canvases painted with a light on `projector`, in id order, each as the spot tracker
    /// reads it (see [`PaintFloor`]): its newest frame, current to the camera's frame, and
    /// which canvas pixel each camera pixel sees through the scan. A paint source with no
    /// scan yet has none.
    pub fn paint_floors(&mut self, projector: &str) -> Vec<(String, PaintFloor)> {
        let mut ids: Vec<&String> = self
            .attached
            .iter()
            .filter(|(_, (k, _))| {
                matches!(k, SourceKind::Paint {
                    projector: p,
                    input: PaintInput::Light,
                    ..
                } if p == projector)
            })
            .map(|(id, _)| id)
            .collect();
        ids.sort();
        let mut out = Vec::new();
        for id in ids {
            let Some(frame) = self.paint_frames.get(id) else {
                continue;
            };
            let scan = self.attached[id]
                .1
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .scan
                .clone();
            let Some(scan) = scan else {
                continue;
            };
            let size = source_size(Some(&scan));
            let key = Arc::as_ptr(&scan) as usize;
            let map = match self.canvas_maps.get(projector) {
                Some((k, s, map)) if *k == key && *s == size => Arc::clone(map),
                _ => {
                    let map = Arc::new(canvas_map(&scan, size));
                    self.canvas_maps
                        .insert(projector.to_string(), (key, size, Arc::clone(&map)));
                    map
                }
            };
            out.push((
                id.clone(),
                PaintFloor {
                    frame: Arc::clone(frame),
                    canvas_px: map,
                    canvas: size,
                },
            ));
        }
        out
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
                room if watches_shadows(room) => shadows = true,
                _ => {}
            }
        }
        (spot, hands, shadows)
    }

    /// Projectors somebody paints on with a light: the ones whose picture the spot tracker is
    /// told about (see [`brightest`]), so that it never follows the paint.
    pub fn spot_projectors(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .attached
            .values()
            .filter_map(|(k, _)| match k {
                SourceKind::Paint {
                    projector,
                    input: PaintInput::Light,
                    ..
                } => Some(projector.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Projectors whose room effects need shadows.
    pub fn shadow_projectors(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .attached
            .values()
            .filter_map(|(k, _)| match k {
                SourceKind::Room { projector, .. } if watches_shadows(k) => Some(projector.clone()),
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
