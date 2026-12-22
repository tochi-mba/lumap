//! The light and relief room effects (Relief contours, Tesla arcs, Kintsugi, Shadow portals):
//! what a room source keeps of them between frames, and one frame of each.
//!
//! Each reads its scan's [`RoomFields`] (worked out once per scan by [`fields_for`] and held
//! here; the render thread's state is rebuilt when the scan changes, so they are too), the
//! source's [`RoomTuning`] and what is happening in the room ([`super::LiveSignals`]). With
//! no scan they draw from empty fields: contours over a dome and arcs round a ring, and
//! nothing for the effects that need the scan's seams or shadows.

use super::fields::fields_for;
use super::Inputs;
use lumap_core::haptics::RumblePulse;
use lumap_core::project::{RoomEffect, RoomTuning};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::fx_kit::sure_only;
use lumap_vision::room_fx::{Kintsugi, LightDrive as Drive, RoomArcs, ShadowPortals, Topography};
use lumap_vision::{Gray, Rgba};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The lamps bolts struck since the app last asked, a bit each: what their rumble answers to.
static STRIKES: AtomicU32 = AtomicU32::new(0);

/// When the light of any Tesla arcs in the room last went up. Each source draws on a thread of
/// its own and a room may have several, on one wall: together they keep one gap.
static FLASHED: Mutex<Option<Instant>> = Mutex::new(None);

/// The least time between two flashes of the room's Tesla arcs.
const FLASH_GAP: Duration = Duration::from_millis(400);
/// A strike this soon after another's joins it: the two swell together and are one flash.
const JOINS: Duration = Duration::from_millis(50);

/// Whether a strike may light the room at `now`, noting it when it starts a flash of its own.
fn may_flash(flashed: &Mutex<Option<Instant>>, now: Instant) -> bool {
    let mut last = flashed.lock().unwrap_or_else(PoisonError::into_inner);
    // A thread that began its frame before the other's strike is 0 after it.
    match last.map(|at| now.saturating_duration_since(at)) {
        Some(since) if since < JOINS => true,
        Some(since) if since < FLASH_GAP => false,
        _ => {
            *last = Some(now);
            true
        }
    }
}

/// The tap a lamp feels when a Tesla arc strikes it: short and light, on the high motor.
pub const ARC_TAP: RumblePulse = RumblePulse {
    left: 0.0,
    right: 0.4,
    duration_ms: 45,
    rate_hz: 0.0,
};

/// The lamps a Tesla arc has struck since this was last asked: bit `n` is the lamp numbered
/// `n + 1`. The app taps each (it honours blackout and the show's vibration).
pub fn take_strikes() -> u32 {
    STRIKES.swap(0, Ordering::Relaxed)
}

/// Whether `effect` is one of the light and relief effects drawn here.
pub(super) fn draws(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Topography
            | RoomEffect::RoomArcs
            | RoomEffect::Kintsugi
            | RoomEffect::ShadowPortals
    )
}

/// What a room source keeps of the light and relief effects between frames.
#[derive(Default)]
pub(super) struct LightFx {
    fields: Option<Arc<RoomFields>>,
    /// The effect's own time in seconds, real time scaled by its speed.
    clock: f64,
    topography: Option<Topography>,
    arcs: Option<RoomArcs>,
    kintsugi: Option<Kintsugi>,
    portals: Option<ShadowPortals>,
}

/// Fields with nothing in them, for a source with no scan yet.
fn empty_fields(size: (u32, u32)) -> RoomFields {
    let (w, h) = size;
    RoomFields::compute(&Layers {
        size,
        edges: &Gray::new(w, h),
        off_wall: &Field::new(w, h),
        steps: &Gray::new(w, h),
        unreached: &Gray::new(w, h),
        features: &[],
        photo: &Rgba::default(),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    })
}

/// What one frame of a light or relief effect sees.
pub(super) struct Frame<'a> {
    pub(super) effect: RoomEffect,
    pub(super) color: [f32; 4],
    pub(super) speed: f32,
    pub(super) tuning: &'a RoomTuning,
    /// People's shadows at the source size (empty when nobody watches for them).
    pub(super) shadow: &'a Gray,
    /// Real seconds since the last frame.
    pub(super) dt: f64,
}

/// Draws one frame of a light or relief effect into `out`, at `size`.
pub(super) fn render(
    fx: &mut LightFx,
    out: &mut Rgba,
    inputs: &Inputs,
    frame: &Frame<'_>,
    size: (u32, u32),
) {
    let fields = Arc::clone(fx.fields.get_or_insert_with(|| match &inputs.scan {
        Some(scan) => sure_only(&fields_for(scan, size), &scan.features),
        None => Arc::new(empty_fields(size)),
    }));
    let pace = if frame.speed.is_finite() {
        f64::from(frame.speed.max(0.0))
    } else {
        0.0
    };
    let dt = frame.dt.max(0.0) * pace;
    fx.clock += dt;
    let signals = &inputs.signals;
    let tuning = frame.tuning.sane();
    let drive = Drive {
        color: frame.color,
        intensity: tuning.intensity,
        audio: signals.audio_drive(tuning.audio_react),
        raw_beat: signals.raw_beat(tuning.audio_react),
        respect_clutter: tuning.respect_clutter,
        lamps: signals.lamps_px(size),
        trigger: signals.trigger_pulse,
        people: tuning.camera_react.then_some(frame.shadow),
        t: fx.clock,
        dt,
        real_dt: Some(frame.dt),
    };
    match frame.effect {
        RoomEffect::Topography => fx
            .topography
            .get_or_insert_with(|| Topography::new(&fields))
            .render(out, &fields, &drive),
        RoomEffect::RoomArcs => {
            let arcs = fx.arcs.get_or_insert_with(|| RoomArcs::new(&fields, 17));
            // On the wall's own clock every Tesla arcs of the room shares one gap; a frame drawn
            // for a file or a test has no such clock, and its own gap holds.
            let may = || signals.at.is_none_or(|now| may_flash(&FLASHED, now));
            arcs.render_when(out, &fields, &drive, may);
            STRIKES.fetch_or(arcs.take_strikes(), Ordering::Relaxed);
        }
        RoomEffect::Kintsugi => fx
            .kintsugi
            .get_or_insert_with(|| Kintsugi::new(&fields, 23))
            .render(out, &fields, &drive),
        RoomEffect::ShadowPortals => fx
            .portals
            .get_or_insert_with(|| ShadowPortals::new(&fields, 29))
            .render(out, &fields, &drive),
        _ => {}
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render as render_room, State};
    use super::*;
    use crate::room::LiveSignals;
    use lumap_core::project::SourceKind;
    use lumap_sources::Frame as Picture;
    use lumap_vision::room_fx::Lamp;

    fn kind(effect: RoomEffect, tuning: RoomTuning) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning,
        }
    }

    fn lit(frame: &Picture) -> usize {
        frame.rgba.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    /// The leaning scan with an edge along the middle of its picture and a cast shadow.
    fn scan() -> Arc<crate::scan::ScanData> {
        let mut scan = crate::scan::leaning_scan("left");
        let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
        for x in 30..290 {
            edges.set(x, 90, 255);
        }
        scan.edges = edges;
        Arc::new(scan)
    }

    #[test]
    fn each_light_effect_draws_from_the_scan_at_the_source_size() {
        let inputs = Inputs {
            scan: Some(scan()),
            ..Inputs::default()
        };
        for effect in [
            RoomEffect::Topography,
            RoomEffect::RoomArcs,
            RoomEffect::Kintsugi,
            RoomEffect::ShadowPortals,
        ] {
            assert!(draws(effect));
            let mut state = State::default();
            let k = kind(effect, RoomTuning::default());
            let mut drew = 0;
            for i in 0..30 {
                let t = f64::from(i) / 30.0;
                let frame = render_room(&k, &inputs, &mut state, 1.0 / 30.0, t, 0);
                // A third of the 320 by 180 projector.
                assert_eq!((frame.width, frame.height), (106, 60), "{effect:?}");
                assert_eq!(frame.rgba.len(), 106 * 60 * 4);
                // What it does not light is true black.
                assert!(frame
                    .rgba
                    .chunks_exact(4)
                    .all(|p| p[3] > 0 || p == [0, 0, 0, 0]));
                drew = drew.max(lit(&frame));
            }
            assert!(drew > 0, "{effect:?} draws on the scan's edge");
            let fields = state.light.fields.as_ref().unwrap();
            assert_eq!((fields.width, fields.height), (106, 60));
        }
        assert!(!draws(RoomEffect::Snow));
    }

    #[test]
    fn with_no_scan_contours_and_arcs_still_draw_and_the_rest_wait_for_one() {
        let inputs = Inputs::default();
        for (effect, drawn) in [
            (RoomEffect::Topography, true),
            (RoomEffect::RoomArcs, true),
            (RoomEffect::Kintsugi, false),
            (RoomEffect::ShadowPortals, false),
        ] {
            let mut state = State::default();
            let k = kind(effect, RoomTuning::default());
            let mut drew = 0;
            for _ in 0..4 {
                let frame = render_room(&k, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
                assert_eq!((frame.width, frame.height), (640, 360));
                drew = drew.max(lit(&frame));
            }
            assert_eq!(drew > 0, drawn, "{effect:?}");
        }
    }

    #[test]
    fn the_camera_joins_in_only_when_the_show_asks() {
        let inputs = Inputs {
            sim_pointer: Some(([0.5, 0.5], false)),
            ..Inputs::default()
        };
        let off = kind(RoomEffect::Kintsugi, RoomTuning::default());
        let mask = super::super::shadow_mask(&inputs, &off, (120, 80));
        assert_eq!(mask.get(60, 40), 0, "no camera unless asked");
        let asked = RoomTuning {
            camera_react: true,
            ..RoomTuning::default()
        };
        let on = kind(RoomEffect::Kintsugi, asked);
        let mask = super::super::shadow_mask(&inputs, &on, (120, 80));
        assert!(mask.get(60, 40) > 0, "the Simulated Wall's shadow joins in");
    }

    #[test]
    fn two_tesla_arcs_on_one_wall_flash_no_oftener_than_one() {
        let mut inputs = Inputs {
            scan: Some(scan()),
            ..Inputs::default()
        };
        inputs.signals.trigger_pulse = 1.0;
        let tuning = RoomTuning {
            intensity: 1.0,
            ..RoomTuning::default()
        };
        let k = kind(RoomEffect::RoomArcs, tuning);
        // Far from the clock any other test's threads go by.
        let start = Instant::now() + Duration::from_secs(3600);
        let mut states = [State::default(), State::default()];
        let (mut glow, mut rising) = ([0.0f32; 2], [false; 2]);
        // The pictures on which either's light turns up, and how often each one's did.
        let (mut ups, mut each) = (Vec::new(), [0; 2]);
        for i in 0..300usize {
            let t = i as f64 / 30.0;
            inputs.signals.at = Some(start + Duration::from_secs_f64(t));
            for (n, state) in states.iter_mut().enumerate() {
                // The second began a fifth of a second later: left to themselves they would
                // strike by turns, five times a second.
                if i < 6 * n {
                    continue;
                }
                render_room(&k, &inputs, state, 1.0 / 30.0, t, 0);
                let now = state.light.arcs.as_ref().unwrap().glow();
                if now > glow[n] && !rising[n] {
                    ups.push(i);
                    each[n] += 1;
                }
                rising[n] = now > glow[n];
                glow[n] = now;
            }
        }
        // Two that turn up within a frame of each other are one flash.
        ups.dedup_by(|b, a| *b - *a <= 1);
        let worst = ups
            .iter()
            .map(|from| {
                ups.iter()
                    .filter(|i| (*from..from + 30).contains(i))
                    .count()
            })
            .max();
        assert!(worst <= Some(3), "{worst:?} flashes in a second: {ups:?}");
        assert!(each.iter().all(|n| *n >= 6), "both strike: {each:?}");
    }

    #[test]
    fn a_strike_joins_the_flash_there_is_or_waits_for_the_gap() {
        let flashed = Mutex::new(None);
        let start = Instant::now();
        let at = |ms: u64| may_flash(&flashed, start + Duration::from_millis(ms));
        assert!(at(100), "the first");
        assert!(
            at(140) && at(90),
            "with it, from a thread a little ahead or behind"
        );
        assert!(!at(160) && !at(300) && !at(499));
        assert!(
            at(500),
            "the gap is counted from the first, not from who joined"
        );
        assert!(!at(899) && at(900));
    }

    #[test]
    fn an_arc_on_a_lamp_asks_for_its_tap_and_a_paused_effect_holds_still() {
        let _ = take_strikes();
        let inputs = Inputs {
            scan: Some(scan()),
            signals: LiveSignals {
                lamps: [
                    Lamp {
                        number: 1,
                        pos: [0.5, 0.5],
                        ..Lamp::default()
                    },
                    Lamp {
                        number: 4,
                        pos: [0.2, 0.5],
                        ..Lamp::default()
                    },
                ]
                .into_iter()
                .collect(),
                ..LiveSignals::default()
            },
            ..Inputs::default()
        };
        let tuning = RoomTuning {
            intensity: 1.0,
            ..RoomTuning::default()
        };
        let k = kind(RoomEffect::RoomArcs, tuning);
        let mut state = State::default();
        let mut struck = 0;
        for _ in 0..180 {
            render_room(&k, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
            struck |= take_strikes();
        }
        assert_eq!(struck, 0b1_0010, "a bolt struck each lamp");
        assert_eq!(take_strikes(), 0, "taken");
        assert!(!ARC_TAP.is_stop());
        // At speed 0 the contours' clock stands still.
        let still = SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Topography,
            color: [1.0; 4],
            speed: 0.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        let mut state = State::default();
        let a = render_room(&still, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        let b = render_room(&still, &inputs, &mut state, 1.0, 1.0, 0);
        assert_eq!(a.rgba, b.rgba);
    }
}
