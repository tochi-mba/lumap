//! Room content: effects drawn from a projector's scan and the live camera (Trace the room,
//! Letters, Shadow fill, Shadow monsters, Snow that settles, Bouncing light, Marble run), and
//! Paint, drawn on the wall with a torch, a laser or a pinching hand.
//!
//! The project names these as `room` and `paint` sources; `lumap-sources` cannot build them (they
//! need the scan and the camera), so the app attaches a live source for each one here. Each runs
//! on its own thread at a third of the projector's resolution and the GPU scales it up, so the
//! render loop only ever picks up the newest frame.

use super::scan::ScanData;
#[cfg(test)]
use super::vision::OFF_CANVAS;
use super::vision::{Seen, Shared as VisionShared};
#[cfg(test)]
use lumap_core::game::ControllerLocation;
use lumap_core::geom::Vec2;
use lumap_core::project::{Brush, PaintInput, RoomEffect, SourceKind};
use lumap_sources::{Frame, FrameSource};
use lumap_vision::reach::Reach;
use lumap_vision::{paint, Gray, Rgba};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[cfg(test)]
mod border_tests;
pub mod bring_to_life;
pub mod creatures;
pub mod fade;
pub mod fields;
pub mod glass_ball;
mod hand_pen;
mod keep_shadow;
pub mod light_fx;
mod listening;
pub mod moments;
mod nature;
mod play;
pub(crate) mod shadows;
pub mod signals;
pub mod snow_dome;
mod solids;
#[cfg(test)]
mod tests;
pub mod whole;
mod wipes;
mod wonders;

#[path = "room_runtime.rs"]
mod runtime;
#[cfg(test)]
use runtime::BACKDROP_KEEPS;
pub use runtime::{canvas_map, Runtime};

pub use shadows::{brightest, caught_shadow, expectation, Expectation};
pub use signals::LiveSignals;
#[cfg(test)]
use wipes::counter;
use wipes::Wipes;
pub use wipes::{bring_paint_back, clear_paint, has_paint, note_strokes};

/// Frame rate room content renders at.
const FPS: f64 = 30.0;
/// Fraction of the projector's resolution room content renders at.
const SCALE: u32 = 3;
/// Time-step multiplier applied to every room effect when [`Inputs::calm`] is on so motion
/// drifts slowly without rushing or shaking. Does not replace the three-flashes-per-second limit.
pub const CALM_TIME_SCALE: f64 = 0.2;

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
    /// Gyroscope controller spots for controller paint.
    pub pad_spots: Vec<lumap_core::pad_pointer::PadSpot>,
    /// The wipe whose paint was brought back last (see [`bring_paint_back`]).
    pub paint_back: u64,
    /// When the effect was last asked for its big moment, or is to have it.
    pub moment: Option<Instant>,
    /// When true, room effects advance at [`CALM_TIME_SCALE`] so motion drifts slowly without
    /// rushing or shaking. Does not replace the three-flashes-per-second limit.
    pub calm: bool,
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
        let wipes = Wipes::of(id);
        let asked = Asked::new();
        let (k, l, s) = (Arc::clone(&kind), Arc::clone(&latest), Arc::clone(&stop));
        let a = asked.clone();
        let thread = std::thread::Builder::new()
            .name(format!("lumap-room-{id}"))
            .spawn(move || render_loop(&k, &inputs, &l, &s, &wipes, &a))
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
pub(crate) struct State {
    scan_key: usize,
    size: (u32, u32),
    /// The projector's reach at the source size: every room effect fades to nothing before
    /// its border, so none shows the projector's rectangle.
    reach: Reach,
    /// The edges a particle treats as solid (see `solids::structure`), made when first asked for.
    solids: Option<Gray>,
    /// An effect to play with: its simulation.
    play: Option<play::Play>,
    canvas: Option<paint::Canvas>,
    pads: crate::state::pad_motion::PadPaintCanvases,
    hand: hand_pen::HandPen,
    cleared: u64,
    brought_back: u64,
    /// The effect's own time in seconds: real time scaled by its speed as it passes, so a
    /// change of speed changes the pace from here on and never where things are.
    clock: f64,
    /// The light and relief effects' fields and state.
    light: light_fx::LightFx,
    /// A physics and nature effect's simulation.
    nature: Option<nature::Nature>,
    /// The room wonder running, and what it reads.
    wonders: wonders::Wonders,
    out: Rgba,
}

fn render_loop(
    kind: &Mutex<SourceKind>,
    inputs: &Mutex<Inputs>,
    latest: &Mutex<Option<Arc<Frame>>>,
    stop: &AtomicBool,
    wipes: &Wipes,
    asked: &Asked,
) {
    let started = Instant::now();
    let mut last = started;
    let mut state = State::default();
    let mut calls = moments::Calls::default();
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
        let mut inputs = inputs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let (wipe, back) = wipes.now();
        inputs.paint_back = back;
        calls.hand(&mut inputs, now);
        let frame = render(&kind, &inputs, &mut state, dt, t, wipe);
        if matches!(kind, SourceKind::Paint { .. }) {
            wipes.drawn(state.strokes());
        }
        *latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(frame));
        let spent = now.elapsed();
        let budget = Duration::from_secs_f64(1.0 / FPS);
        if let Some(rest) = budget.checked_sub(spent) {
            std::thread::sleep(rest);
        }
    }
}

impl State {
    /// How many strokes are painted here.
    fn strokes(&self) -> usize {
        self.canvas.as_ref().map_or(0, paint::Canvas::strokes) + self.pads.strokes()
    }

    /// What a render thread starts from for `scan` at `size`: its reach (the whole picture
    /// with no scan), nothing drawn yet.
    fn fresh(scan: Option<&ScanData>, scan_key: usize, size: (u32, u32)) -> Self {
        let reach = scan.map_or_else(|| Reach::whole(size.0, size.1), |s| s.reach_at(size));
        Self {
            scan_key,
            size,
            reach,
            out: Rgba::new(size.0, size.1),
            ..Self::default()
        }
    }
}

/// One frame of a room or paint source.
pub(crate) fn render(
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
        *state = State::fresh(inputs.scan.as_deref(), key, size);
    }
    let (w, h) = size;
    let dt = if inputs.calm {
        dt * CALM_TIME_SCALE
    } else {
        dt
    };
    let shadow = shadow_mask(inputs, kind, size);
    render_source(kind, inputs, state, &shadow, size, (dt, t, wipe));
    let mut rgba = state.out.data.clone();
    if matches!(kind, SourceKind::Room { .. }) {
        // One falloff for every room effect, those to come included: nothing lights the border.
        state.reach.fade_rgba(&mut rgba);
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

fn render_source(
    kind: &SourceKind,
    inputs: &Inputs,
    state: &mut State,
    shadow: &Gray,
    size: (u32, u32),
    (dt, t, wipe): (f64, f64, u64),
) {
    match kind {
        SourceKind::Room {
            effect,
            color,
            speed,
            tuning,
            text,
            ..
        } if light_fx::draws(*effect) || play::owns(*effect) => {
            let frame = light_fx::Frame {
                effect: *effect,
                color: *color,
                speed: *speed,
                tuning,
                text,
                shadow,
                dt,
            };
            if light_fx::draws(*effect) {
                light_fx::render(&mut state.light, &mut state.out, inputs, &frame, size);
            } else {
                room_solids(state, inputs.scan.as_deref());
                let (out, solids) = (&mut state.out, state.solids.as_ref());
                play::render(&mut state.play, out, inputs, &frame, solids, size);
            }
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
                shadow,
                size,
                &look,
                dt,
            );
        }
        SourceKind::Room { effect, .. } if wonders::draws(*effect) => {
            wonders::render(state, inputs, kind, shadow, dt);
        }
        SourceKind::Room {
            effect,
            color,
            speed,
            text,
            ..
        } => {
            render_room_effect(state, inputs, shadow, *effect, *color, *speed, text, dt);
        }
        SourceKind::Paint {
            input,
            brush,
            color,
            size: stroke,
            fade_seconds,
            ..
        } => {
            render_paint(
                state,
                inputs,
                size,
                *input,
                *brush,
                *color,
                *stroke,
                *fade_seconds,
                t,
                wipe,
            );
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn render_paint(
    state: &mut State,
    inputs: &Inputs,
    size: (u32, u32),
    input: PaintInput,
    brush: Brush,
    color: [f32; 4],
    stroke: f32,
    fade_seconds: f32,
    t: f64,
    wipe: u64,
) {
    let (w, h) = size;
    let canvas = state.canvas.get_or_insert_with(|| paint::Canvas::new(w, h));
    if wipe != state.cleared {
        canvas.wipe(t);
        state.cleared = wipe;
    }
    if inputs.paint_back != state.brought_back {
        state.brought_back = inputs.paint_back;
        // Wiped once more since: that wipe stands.
        if inputs.paint_back == wipe {
            canvas.bring_back(t);
        }
    }
    // The pen draws the way the source is set now; what is already on the wall stays
    // the way it was drawn.
    canvas.set_style(paint::Style {
        brush,
        color,
        size: stroke / SCALE as f32,
    });
    if input == PaintInput::Controller {
        let s = (brush, stroke, fade_seconds);
        return state.pads.run(&mut state.out, inputs, s, t, wipe);
    }
    let pointing = inputs.sim_pointer.is_some_and(|(_, light)| light);
    let pen = if input == PaintInput::Hand && !pointing {
        state.hand.draw(inputs, canvas, size, t)
    } else {
        let pen = pen_position(inputs, input, size);
        canvas.pen(pen, t);
        pen
    };
    canvas.render(&mut state.out, fade_seconds, t);
    if input == PaintInput::Hand {
        if let Some(pos) = pen {
            lumap_vision::expect::lift_hand_light(
                &mut state.out,
                pos,
                (w.min(h) as f32 * 0.14).max(16.0),
                lumap_vision::expect::MIN_HAND_LIGHT,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_room_effect(
    state: &mut State,
    _inputs: &Inputs,
    _shadow: &Gray,
    effect: RoomEffect,
    _color: [f32; 4],
    speed: f32,
    _text: &str,
    dt: f64,
) {
    let pace = if speed.is_finite() {
        f64::from(speed.max(0.0))
    } else {
        0.0
    };
    state.clock += dt.max(0.0) * pace;
    match effect {
        // Drawn before this is reached: by `light_fx`, `play`, `nature` and `wonders`, from
        // `render`.
        RoomEffect::Trace
        | RoomEffect::Letters
        | RoomEffect::Bounce
        | RoomEffect::MarbleRun
        | RoomEffect::ShadowFill
        | RoomEffect::ShadowMonsters
        | RoomEffect::Topography
        | RoomEffect::RoomArcs
        | RoomEffect::Kintsugi
        | RoomEffect::ShadowPortals
        | RoomEffect::Waterfall
        | RoomEffect::ShadowVines
        | RoomEffect::AcousticRipples
        | RoomEffect::Fireflies
        | RoomEffect::Snow
        | RoomEffect::Tide
        | RoomEffect::Blueprint
        | RoomEffect::LaserSweep
        | RoomEffect::Frost
        | RoomEffect::WindowLight
        | RoomEffect::Lanterns
        | RoomEffect::Peekaboo
        | RoomEffect::Cobwebs
        | RoomEffect::BlackHole
        | RoomEffect::Thunderstorm
        | RoomEffect::ChristmasRoom
        | RoomEffect::GlassLagoon
        | RoomEffect::RoomApart
        | RoomEffect::SecondAgo
        | RoomEffect::KeepShadow
        | RoomEffect::Stillness
        | RoomEffect::River
        | RoomEffect::FadeTheRoom => {}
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

/// Where `at` in the picture `seen` was read from is on the source, through the map the scan
/// holds for that camera. `None` for a camera the scan does not know.
fn to_source(scan: &ScanData, seen: &Seen, at: Vec2, size: (u32, u32)) -> Option<Vec2> {
    let n = scan.eye(&seen.camera)?.see(at, seen.size)?;
    Some(Vec2::new(n.x * f64::from(size.0), n.y * f64::from(size.1)))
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

/// Where a hand's fingertips at `tip` in the picture `seen` are on the source: the drawing
/// camera's picture is the whole of it, mirrored; any other camera goes through the scan's map.
fn hand_on_source(inputs: &Inputs, seen: &Seen, tip: Vec2, size: (u32, u32)) -> Option<Vec2> {
    if !inputs.own_camera {
        return to_source(inputs.scan.as_ref()?, seen, tip, size);
    }
    let n = mirrored(tip, seen.size)?;
    Some(Vec2::new(
        (n.x * f64::from(size.0)).min(f64::from(size.0.saturating_sub(1))),
        (n.y * f64::from(size.1)).min(f64::from(size.1.saturating_sub(1))),
    ))
}

/// Where the pen is: the tracked light, a pinching hand's fingertips, or an offline simulated
/// light pointer from the Simulated Wall Mini-Window.
pub(crate) fn pen_position(inputs: &Inputs, input: PaintInput, size: (u32, u32)) -> Option<Vec2> {
    if let Some(([u, v], true)) = inputs.sim_pointer {
        return Some(Vec2::new(
            (f64::from(u) * f64::from(size.0)).clamp(0.0, f64::from(size.0.saturating_sub(1))),
            (f64::from(v) * f64::from(size.1)).clamp(0.0, f64::from(size.1.saturating_sub(1))),
        ));
    }
    if input == PaintInput::Controller {
        return crate::state::pad_motion::first_pen(&inputs.pad_spots, size);
    }
    let vision = inputs.vision.as_ref()?;
    let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.stale(Instant::now(), vision.delay()) {
        // The camera stopped: the pen is lifted, wherever it was last seen.
        return None;
    }
    match input {
        PaintInput::Light | PaintInput::Controller => {
            let scan = inputs.scan.as_ref()?;
            seen.spot.and_then(|(p, _)| to_source(scan, &seen, p, size))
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
            hand_on_source(inputs, &seen, tip, size)
        }
    }
}

/// Where a fingertip `tip` in the picture `seen` was read from is on the projector of `scan`,
/// across and down from 0 to 1: through the map the scan holds for that camera. A camera it
/// does not know places nothing on the wall, unless the show says it `draws`: that one's
/// picture is the whole wall, mirrored, as it is for paint.
#[must_use]
pub fn map_hand_to_projector(scan: &ScanData, seen: &Seen, tip: Vec2, draws: bool) -> Option<Vec2> {
    match scan.eye(&seen.camera) {
        Some(eye) => eye.see(tip, seen.size),
        None if draws => mirrored(tip, seen.size),
        None => None,
    }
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
            return shadows::sim_shadow_blob(w, h, u, v);
        }
    }
    shadows::from_camera(inputs, size, |seen| &seen.shadows).unwrap_or_else(|| Gray::new(w, h))
}

/// The brushes and inputs offered for paint, for the inspector.
pub fn brushes() -> [Brush; 4] {
    Brush::ALL
}

#[cfg(test)]
mod first_seven_drive_tests {
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::project::RoomTuning;
    use lumap_vision::room_features::{FeatureKind, RoomFeature};
    use lumap_vision::room_fx::Lamp;

    const FIRST_SEVEN: [RoomEffect; 7] = [
        RoomEffect::Trace,
        RoomEffect::Letters,
        RoomEffect::ShadowFill,
        RoomEffect::ShadowMonsters,
        RoomEffect::Snow,
        RoomEffect::Bounce,
        RoomEffect::MarbleRun,
    ];

    fn room_kind(effect: RoomEffect, speed: f32, tuning: RoomTuning) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect,
            color: [1.0; 4],
            speed,
            text: "TEST".into(),
            tuning,
        }
    }

    fn scan_with_ledge_and_clutter() -> Arc<ScanData> {
        let mut scan = crate::scan::leaning_scan("left");
        let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
        for x in 20..300 {
            edges.set(x, 100, 255);
        }
        scan.edges = edges;
        scan.features = vec![
            RoomFeature {
                normal: [0.0, -1.0],
                score: 1.0,
                ..RoomFeature::from_outline(
                    "ledge-1",
                    FeatureKind::Ledge,
                    vec![
                        Vec2::new(0.1, 0.55),
                        Vec2::new(0.9, 0.55),
                        Vec2::new(0.9, 0.58),
                        Vec2::new(0.1, 0.58),
                    ],
                )
            },
            RoomFeature {
                normal: [0.0, 0.0],
                score: 1.0,
                ..RoomFeature::from_outline(
                    "clutter-1",
                    FeatureKind::Clutter,
                    vec![
                        Vec2::new(0.0, 0.0),
                        Vec2::new(1.0, 0.0),
                        Vec2::new(1.0, 1.0),
                        Vec2::new(0.0, 1.0),
                    ],
                )
            },
        ];
        Arc::new(scan)
    }

    fn run_frames(kind: &SourceKind, inputs: &Inputs, count: u32) -> (State, Frame) {
        let mut state = State::default();
        let mut frame = render(kind, inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        for i in 1..count {
            frame = render(kind, inputs, &mut state, 1.0 / 30.0, f64::from(i) / 30.0, 0);
        }
        (state, frame)
    }

    fn any_frame_differs_pulsed(
        no_kind: &SourceKind,
        yes_kind: &SourceKind,
        inputs: &Inputs,
        count: u32,
    ) -> bool {
        let mut s_no = State::default();
        let mut s_yes = State::default();
        let mut pulsed = inputs.clone();
        for i in 0..count {
            pulsed.signals.beat_pulse = if i >= 12 && i % 12 < 3 { 1.0 } else { 0.0 };
            let t = f64::from(i) / 30.0;
            let f_no = render(no_kind, &pulsed, &mut s_no, 1.0 / 30.0, t, 0);
            let f_yes = render(yes_kind, &pulsed, &mut s_yes, 1.0 / 30.0, t, 0);
            if f_no.rgba != f_yes.rgba {
                return true;
            }
        }
        false
    }

    #[test]
    fn speed_is_clamped_for_every_first_seven_effect_and_fallback() {
        let inputs = Inputs {
            scan: Some(scan_with_ledge_and_clutter()),
            sim_pointer: Some(([0.5, 0.5], false)),
            ..Inputs::default()
        };
        for effect in FIRST_SEVEN {
            for speed in [-1.0_f32, 0.0, f32::NAN] {
                let mut state = State::default();
                let k = room_kind(effect, speed, RoomTuning::default());
                let a = render(&k, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
                let _ = render(&k, &inputs, &mut state, 1.0 / 30.0, 0.1, 0);
                assert!(
                    state.light.clock >= 0.0 && state.light.clock.is_finite(),
                    "{effect:?} speed={speed} rewound light clock"
                );
                assert!(
                    state.clock >= 0.0 && state.clock.is_finite(),
                    "{effect:?} speed={speed} rewound fallback clock"
                );
                assert_eq!(a.rgba.len(), (a.width * a.height * 4) as usize);
            }
        }
        // Fallback branch clamps negative and NaN speed directly.
        let mut state = State::default();
        render_room_effect(
            &mut state,
            &inputs,
            &Gray::new(16, 16),
            RoomEffect::Trace,
            [1.0; 4],
            -1.0,
            "",
            0.5,
        );
        assert!(state.clock.abs() < f64::EPSILON);
        render_room_effect(
            &mut state,
            &inputs,
            &Gray::new(16, 16),
            RoomEffect::Trace,
            [1.0; 4],
            f32::NAN,
            "",
            0.5,
        );
        assert!(state.clock.abs() < f64::EPSILON);
    }

    #[test]
    fn first_seven_react_to_intensity_audio_lamps_and_clutter() {
        let scan = scan_with_ledge_and_clutter();
        let base_inputs = Inputs {
            scan: Some(Arc::clone(&scan)),
            sim_pointer: Some(([0.5, 0.5], false)),
            ..Inputs::default()
        };
        let quiet_tuning = RoomTuning {
            intensity: 0.0,
            audio_react: 0.0,
            respect_clutter: false,
            camera_react: false,
            ..RoomTuning::default()
        };
        let strong_tuning = RoomTuning {
            intensity: 1.0,
            audio_react: 0.0,
            respect_clutter: false,
            camera_react: false,
            ..RoomTuning::default()
        };
        let loud_tuning = RoomTuning {
            intensity: 0.75,
            audio_react: 1.0,
            respect_clutter: false,
            camera_react: true,
            ..RoomTuning::default()
        };
        let mut loud_inputs = base_inputs.clone();
        loud_inputs.signals.beat_pulse = 1.0;
        loud_inputs.signals.bar_energy = 1.0;
        loud_inputs.signals.audio_peak = 1.0;

        let mut lamp_inputs = base_inputs.clone();
        lamp_inputs.signals.lamps = [Lamp {
            number: 0,
            pos: [0.35, 0.5],
            rgb: [1.0, 0.2, 0.8],
            trigger: 1.0,
            held: 1.0,
            ..Lamp::default()
        }]
        .into_iter()
        .collect();
        lamp_inputs.signals.trigger_pulse = 1.0;
        lamp_inputs.signals.trigger_held = 1.0;

        for effect in FIRST_SEVEN {
            // Default tuning renders cleanly and deterministically.
            let (_, d1) = run_frames(
                &room_kind(effect, 1.0, RoomTuning::default()),
                &base_inputs,
                30,
            );
            let (_, d2) = run_frames(
                &room_kind(effect, 1.0, RoomTuning::default()),
                &base_inputs,
                30,
            );
            assert_eq!(d1.rgba, d2.rgba, "{effect:?} default determinism");

            // Intensity 0 vs 1 changes pixels.
            let (_, low_i) = run_frames(&room_kind(effect, 1.0, quiet_tuning), &base_inputs, 35);
            let (_, high_i) = run_frames(&room_kind(effect, 1.0, strong_tuning), &base_inputs, 35);
            assert_ne!(low_i.rgba, high_i.rgba, "{effect:?} intensity 0 -> 1");

            // Audio reactivity 0 vs 1 on a beat changes pixels on at least one frame
            // (pulsed so beat-edge effects kick and checked each frame before decay).
            let no_audio_kind = room_kind(
                effect,
                1.0,
                RoomTuning {
                    audio_react: 0.0,
                    ..loud_tuning
                },
            );
            let with_audio_kind = room_kind(effect, 1.0, loud_tuning);
            assert!(
                any_frame_differs_pulsed(&no_audio_kind, &with_audio_kind, &loud_inputs, 45),
                "{effect:?} audio_react 0 -> 1"
            );

            // Adding a located lamp with trigger changes pixels.
            let (_, no_lamp) = run_frames(&room_kind(effect, 1.0, strong_tuning), &base_inputs, 35);
            let (_, with_lamp) =
                run_frames(&room_kind(effect, 1.0, strong_tuning), &lamp_inputs, 35);
            assert_ne!(no_lamp.rgba, with_lamp.rgba, "{effect:?} lamp drive");

            // Clutter mask clears clutter-covered wall for effects that read Clutter.
            if effect
                .scan_tags()
                .contains(&lumap_core::project::ScanLayer::Clutter)
            {
                let clutter_on = RoomTuning {
                    respect_clutter: true,
                    ..strong_tuning
                };
                let (_, masked) = run_frames(&room_kind(effect, 1.0, clutter_on), &base_inputs, 35);
                assert!(
                    masked.rgba.chunks_exact(4).all(|p| p == [0, 0, 0, 0]),
                    "{effect:?} respect_clutter=true must mask clutter"
                );
                assert_ne!(
                    high_i.rgba, masked.rgba,
                    "{effect:?} respect_clutter true vs false"
                );
            }
        }
    }
}
