//! The light and relief room effects (Relief contours, Tesla arcs, Kintsugi, Shadow portals,
//! The room comes apart):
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
use crate::scan::ScanData;
use lumap_core::project::{RoomEffect, RoomTuning};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::apart::{room_seed, ApartLook, RoomApart};
use lumap_vision::room_fx::fx_kit::sure_only;
use lumap_vision::room_fx::{Kintsugi, LightDrive as Drive, RoomArcs, ShadowPortals, Topography};
use lumap_vision::{Gray, Rgba};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// The lamps a crowd of points landed round since the app last asked, a bit each.
static LANDINGS: AtomicU32 = AtomicU32::new(0);

/// The thud a lamp feels when a crowd of points lands round it: soft and low.
pub const LANDING_THUD: RumblePulse = RumblePulse {
    left: 0.55,
    right: 0.1,
    duration_ms: 110,
    rate_hz: 0.0,
};

/// The lamps the points of The room comes apart have landed round since this was last asked:
/// bit `n` is the lamp numbered `n + 1`, as in [`take_strikes`].
pub fn take_landings() -> u32 {
    LANDINGS.swap(0, Ordering::Relaxed)
}

/// The lamps bolts struck since the app last asked, a bit each: what their rumble answers to.
static STRIKES: AtomicU32 = AtomicU32::new(0);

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
            | RoomEffect::RoomApart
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
    apart: Option<RoomApart>,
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

/// The room of `scan` as points of light that can come apart, for the fields made from it; a
/// drawn room with no scan.
#[must_use]
pub fn come_apart(scan: Option<&ScanData>, fields: &RoomFields) -> RoomApart {
    let Some(scan) = scan else {
        return RoomApart::new(fields, &Rgba::default(), &[], room_seed("drawn"));
    };
    let (kx, ky) = (
        fields.width as f32 / scan.map.proj_w.max(1) as f32,
        fields.height as f32 / scan.map.proj_h.max(1) as f32,
    );
    // The doorways and frames among what the scan found, each as the box round it.
    let boxed = scan.found.iter().filter(|f| f.points.len() == 4).map(|f| {
        let start = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        f.points.iter().fold(start, |[l, t, r, b], p| {
            let (x, y) = (p.x as f32 * kx, p.y as f32 * ky);
            [l.min(x), t.min(y), r.max(x), b.max(y)]
        })
    });
    let openings: Vec<[f32; 4]> = boxed.collect();
    RoomApart::new(fields, &scan.photo, &openings, room_seed(&scan.projector))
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
            arcs.render(out, &fields, &drive);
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
        RoomEffect::RoomApart => {
            let t = tuning.apart;
            let look = ApartLook {
                wild: t.wildness,
                amount: t.points,
                own_colours: t.room_colors,
                second: t.second_color,
                apart: t.apart_seconds,
            };
            let scan = inputs.scan.as_deref();
            let apart = fx.apart.get_or_insert_with(|| come_apart(scan, &fields));
            apart.render(out, &fields, &drive, &look);
            LANDINGS.fetch_or(apart.take_landings(), Ordering::Relaxed);
        }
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
