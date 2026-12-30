//! The domes of the running app: what each is told every frame, and the source that draws it.

use super::super::whole::surface_outline;
use super::super::LiveSignals;
use super::dome_trouble;
use crate::scan::ScanData;
use crate::vision::Shared as VisionShared;
use crate::Editor;
use lumap_core::project::Project;
use lumap_core::snow_dome::{read_snow_dome, DomeFalls, SnowDomeSettings};
use lumap_sources::{Frame, FrameSource};
use lumap_vision::physics::snow_dome::{DomeGeometry, SnowDomeSim};
use lumap_vision::room_fx::dome_guard::DomeGuard;
use lumap_vision::Rgba;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// The longer side of a dome's picture: half of a 1080p projector, enough for a thin rim.
const LONG_SIDE: u32 = 960;
/// How strongly the music stirs a dome on a bar: the snow in the air sways, little lifts.
const BAR_STIR: f64 = 0.22;
/// The least time between two bars that stir it, in seconds.
const BAR_REST: f64 = 1.8;
/// How strongly a dome is stirred when it first appears.
const FIRST_STIR: f64 = 0.55;
/// How long the flakes take to turn, one by one, when *What falls* is changed by hand, and
/// when the hour changes it.
const CHOSEN_TURNS: f64 = 3.0;
const HOUR_TURNS: f64 = 45.0;

/// The object a dome stands over, on its projector's picture (0 to 1 across and down).
#[derive(Clone, PartialEq)]
struct Object {
    outline: Vec<[f32; 2]>,
    pins: Vec<(String, [f32; 2])>,
}

/// What a dome is told every frame.
#[derive(Clone)]
struct DomeInputs {
    settings: SnowDomeSettings,
    /// `None` when the object is gone or on another projector: then nothing is drawn.
    object: Option<Object>,
    size: (u32, u32),
    hour_24: f64,
    pad_shakes: u32,
    beat_pulse: f32,
    bar_energy: f32,
    hand: Option<[f64; 2]>,
    shadow_hit: bool,
    calm: bool,
}

/// What the glass was worked out for.
type GlassKey = (Object, u32, bool, (u32, u32));

/// Draws one Dome over Your Mug.
pub struct SnowDomeSource {
    shared: Arc<Mutex<DomeInputs>>,
    seed: u64,
    sim: Option<(SnowDomeSim, GlassKey)>,
    seen_falls: DomeFalls,
    seen_pad_shakes: u32,
    seen_shake: u64,
    seen_hand: Option<[f64; 2]>,
    hand_inside: bool,
    seen_shadow: bool,
    last_bar: f64,
    last_t: Option<f64>,
    guard: DomeGuard,
    canvas: Rgba,
    frame: Arc<Frame>,
    dark: Arc<Frame>,
}

impl SnowDomeSource {
    /// A dome of the source `id`; its snow falls as the id says, the same every time.
    fn new(id: &str, shared: Arc<Mutex<DomeInputs>>) -> Self {
        let first = shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let dark = Arc::new(Frame::solid(16, 16, [0; 4]));
        Self {
            shared,
            seed: id.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            }),
            sim: None,
            seen_falls: first.settings.falls,
            seen_pad_shakes: first.pad_shakes,
            seen_shake: first.settings.shake_nonce,
            seen_hand: None,
            hand_inside: false,
            seen_shadow: false,
            last_bar: f64::NEG_INFINITY,
            last_t: None,
            guard: DomeGuard::new(),
            canvas: Rgba::default(),
            frame: Arc::clone(&dark),
            dark,
        }
    }

    /// Makes the dome, or moves it to where its object is now. Without an object it goes.
    fn stand(&mut self, now: &DomeInputs) {
        let Some(object) = &now.object else {
            self.sim = None;
            return;
        };
        let scale = (now.settings.dome_scale * 1000.0).round() as u32;
        let matte = now.settings.matte_surface;
        if self.sim.as_ref().is_some_and(|(_, (o, s, m, size))| {
            o == object && *s == scale && *m == matte && *size == now.size
        }) {
            return;
        }
        let pins: Vec<(&str, [f32; 2])> =
            object.pins.iter().map(|(n, p)| (n.as_str(), *p)).collect();
        let Some(geom) = DomeGeometry::build(
            now.size.0,
            now.size.1,
            &object.outline,
            now.settings.dome_scale,
            &pins,
            matte,
        ) else {
            self.sim = None;
            return;
        };
        let key = (object.clone(), scale, matte, now.size);
        if let Some((sim, was)) = &mut self.sim {
            sim.set_geometry(geom);
            *was = key;
        } else {
            let kind = now.settings.falls.resolve(now.hour_24);
            let mut sim = SnowDomeSim::new(geom, kind, self.seed);
            sim.set_calm(now.calm);
            sim.stir(FIRST_STIR);
            self.sim = Some((sim, key));
        }
    }

    /// Shakes and stirs the dome for what happened since the last frame.
    fn stir(&mut self, now: &DomeInputs, t: f64) {
        let shaken = now.settings.shake_with_controller && now.pad_shakes != self.seen_pad_shakes;
        self.seen_pad_shakes = now.pad_shakes;
        // An undo brings back an older count: that is no shake.
        let asked = now.settings.shake_nonce > self.seen_shake;
        self.seen_shake = now.settings.shake_nonce;
        let shadow = now.shadow_hit && !self.seen_shadow;
        self.seen_shadow = now.shadow_hit;
        let was = std::mem::replace(&mut self.seen_hand, now.hand);
        let Some((sim, _)) = &mut self.sim else {
            return;
        };
        if shaken || asked || shadow {
            sim.shake();
        }
        // A hand stirs it as it comes in and as it moves, not by staying there.
        let inside = now.hand.is_some_and(|[u, v]| {
            let speed = was.map_or(0.0, |[a, b]| (u - a).hypot(v - b) / 0.025);
            let (x, y) = (u * f64::from(now.size.0), v * f64::from(now.size.1));
            let least = if self.hand_inside { 0.0 } else { 0.5 };
            let strength = if speed > 0.15 {
                speed.max(least)
            } else {
                least
            };
            sim.touch(x, y, strength.min(1.0))
        });
        self.hand_inside = inside;
        if now.beat_pulse >= 0.75 && now.bar_energy >= 0.25 && t - self.last_bar >= BAR_REST {
            sim.stir(BAR_STIR);
            self.last_bar = t;
        }
    }

    fn draw(&mut self, t: f64) {
        let now = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        self.stand(&now);
        if let Some((sim, _)) = &mut self.sim {
            let chosen = now.settings.falls != self.seen_falls;
            let over = if chosen { CHOSEN_TURNS } else { HOUR_TURNS };
            sim.set_kind(now.settings.falls.resolve(now.hour_24), over);
            sim.set_calm(now.calm);
        }
        self.seen_falls = now.settings.falls;
        self.stir(&now, t);
        let dt = self
            .last_t
            .map_or(1.0 / 30.0, |was| (t - was).clamp(0.0, 0.2));
        self.last_t = Some(t);
        let Some((sim, _)) = &mut self.sim else {
            self.guard.cut_black();
            self.frame = Arc::clone(&self.dark);
            return;
        };
        self.guard.release_blackout();
        sim.step(dt);
        sim.render(&mut self.canvas);
        self.guard
            .apply_straight_alpha_rise_limit(dt as f32, &mut self.canvas);
        self.frame = Arc::new(Frame {
            width: self.canvas.width,
            height: self.canvas.height,
            rgba: self.canvas.data.clone(),
        });
    }
}

impl FrameSource for SnowDomeSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.draw(t);
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

/// The domes of the show, kept up to date by [`super::super::Runtime`].
#[derive(Default)]
pub struct SnowDomes {
    epoch: Option<u64>,
    /// What each dome is told, by source id, shared with the source that draws it.
    active: HashMap<String, Arc<Mutex<DomeInputs>>>,
}

impl SnowDomes {
    /// Tells every dome of the show where its object is and what happens in the room, and
    /// gives each new one its source.
    pub fn sync(
        &mut self,
        editor: &mut Editor,
        vision: Option<&Arc<VisionShared>>,
        signals: &LiveSignals,
        _now: Instant,
    ) {
        if self.epoch != Some(editor.sources_epoch) {
            // A source that was opened again let go of what it was told, and is made anew.
            self.active
                .retain(|_, shared| Arc::strong_count(shared) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let domes: Vec<(String, SnowDomeSettings)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| read_snow_dome(&editor.project, &s.id).map(|cfg| (s.id.clone(), cfg)))
            .collect();
        self.active
            .retain(|id, _| domes.iter().any(|(dome, _)| dome == id));
        if domes.is_empty() {
            return;
        }
        let calm = editor.night_status().active || editor.spatial_menu_config().reduced_motion;
        for (id, settings) in domes {
            let inputs = inputs(editor, vision, signals, &id, settings, calm);
            if let Some(shared) = self.active.get(&id) {
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = inputs;
                continue;
            }
            let shared = Arc::new(Mutex::new(inputs));
            let source = SnowDomeSource::new(&id, Arc::clone(&shared));
            editor.sources.insert(id.clone(), Box::new(source));
            self.active.insert(id, shared);
        }
    }
}

/// What the dome `id` is told this frame.
fn inputs(
    editor: &Editor,
    vision: Option<&Arc<VisionShared>>,
    signals: &LiveSignals,
    id: &str,
    settings: SnowDomeSettings,
    calm: bool,
) -> DomeInputs {
    let target = editor
        .project
        .surface(&settings.object)
        .filter(|_| dome_trouble(&editor.project, id).is_none());
    let output = target.map_or("", |s| s.output.as_str());
    let object = target.map(|s| Object {
        outline: surface_outline(&s.warp),
        pins: s
            .pins
            .iter()
            .map(|p| (p.name.clone(), [p.at.x as f32, p.at.y as f32]))
            .collect(),
    });
    let hand = editor
        .hand_cursor
        .get(output)
        .map(|(p, _)| [p.x, p.y])
        .or_else(|| {
            signals
                .sim_pointer
                .filter(|(_, light)| !*light)
                .map(|([u, v], _)| [f64::from(u), f64::from(v)])
        });
    let scan = editor.scans.get(output);
    let shadow_hit = object
        .as_ref()
        .is_some_and(|o| shadow_on(vision, scan.as_ref(), &o.outline));
    DomeInputs {
        settings,
        object,
        size: picture_size(&editor.project, output),
        hour_24: editor.preview_hour.unwrap_or_else(|| editor.local_hour()),
        pad_shakes: editor.game.pads.motion.shakes,
        beat_pulse: signals.beat_pulse,
        bar_energy: signals.bar_energy,
        hand,
        shadow_hit,
        calm,
    }
}

/// The size a dome is drawn at on `output`: its shape, at most [`LONG_SIDE`] on its longer
/// side.
fn picture_size(project: &Project, output: &str) -> (u32, u32) {
    let (w, h) = project
        .output(output)
        .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
    let long = w.max(h);
    let to = long.min(LONG_SIDE);
    let side = |v: u32| (u64::from(v) * u64::from(to) / u64::from(long)).max(16) as u32;
    (side(w), side(h))
}

/// True when somebody's shadow lies on the object, as the camera sees it.
fn shadow_on(
    vision: Option<&Arc<VisionShared>>,
    scan: Option<&Arc<ScanData>>,
    outline: &[[f32; 2]],
) -> bool {
    let (Some(vision), Some(scan)) = (vision, scan) else {
        return false;
    };
    let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(mask) = seen.shadows.get(&scan.projector) else {
        return false;
    };
    if mask.width == 0 || mask.height == 0 || outline.is_empty() {
        return false;
    }
    let span = |axis: usize, size: u32| {
        let least = outline.iter().map(|p| p[axis]).fold(1.0f32, f32::min);
        let most = outline.iter().map(|p| p[axis]).fold(0.0f32, f32::max);
        let at = |v: f32| (v * size as f32).clamp(0.0, size as f32 - 1.0) as u32;
        at(least)..=at(most)
    };
    let across = span(0, mask.width).step_by(3);
    span(1, mask.height)
        .step_by(3)
        .any(|y| across.clone().any(|x| mask.get(x, y) >= 128))
}
