//! The room effects of light on the room's lines and relief (Trace the room, Letters, Relief
//! contours, Tesla arcs, Kintsugi, Shadow portals): what a room source keeps of them between
//! frames, and one frame of each.
//!
//! Each reads its scan's [`RoomFields`] (worked out once per scan by [`fields_for`] and held
//! here; the render thread's state is rebuilt when the scan changes, so they are too), the
//! source's [`RoomTuning`] and what is happening in the room ([`super::LiveSignals`]). With
//! no scan they draw from empty fields: each has a figure or a land of its own for that, and
//! only the portals, which need the scan's shadows, draw nothing.

use super::fields::fields_for;
use super::{solids, Inputs};
use lumap_core::haptics::RumblePulse;
use lumap_core::project::{RoomEffect, RoomTuning};
use lumap_sources::glyphs;
use lumap_vision::letters::{LetterRain, Shape};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::{Kintsugi, LightDrive as Drive, RoomArcs, ShadowPortals, Topography};
use lumap_vision::trace::Trace;
use lumap_vision::{Gray, Rgba};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// The lamps an effect touched since the app last asked, a bit each (a bolt struck it, its
/// trigger let something go, a splash or a gust reached it): what their rumble answers to.
static STRIKES: AtomicU32 = AtomicU32::new(0);

/// What Letters spells when nothing else is set.
const POEM: &str = "THE WALL IS LISTENING TO YOU TONIGHT";

/// The tap a lamp feels when an effect touches it (a Tesla arc, a splash, a gust, its own trigger): short and light, on the high motor.
pub const ARC_TAP: RumblePulse = RumblePulse {
    left: 0.0,
    right: 0.4,
    duration_ms: 45,
    rate_hz: 0.0,
};

/// The lamps an effect has touched since this was last asked: bit `n` is the lamp numbered
/// `n + 1`. The app taps each (it honours blackout and the show's vibration).
pub fn take_strikes() -> u32 {
    STRIKES.swap(0, Ordering::Relaxed)
}

/// Notes that an effect touched the lamps in `bits` (see [`take_strikes`]).
pub(super) fn strike(bits: u32) {
    if bits != 0 {
        STRIKES.fetch_or(bits, Ordering::Relaxed);
    }
}

/// Whether `effect` is one of the light and relief effects drawn here.
pub(super) fn draws(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Trace
            | RoomEffect::Letters
            | RoomEffect::Topography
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
    pub(super) clock: f64,
    pub(super) trace: Option<Trace>,
    pub(super) letters: Option<LetterRain>,
    /// The text `letters` rains.
    letters_text: String,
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
    /// What Letters spells; empty for the words it comes with.
    pub(super) text: &'a str,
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
        Some(scan) => fields_for(scan, size),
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
        // Letters always land on people: that is what its camera is for.
        people: (tuning.camera_react || frame.effect == RoomEffect::Letters)
            .then_some(frame.shadow),
        t: fx.clock,
        dt,
        real_dt: Some(frame.dt),
    };
    // Each says which lamps it answered, for their rumble.
    let struck = match frame.effect {
        RoomEffect::Trace => {
            let trace = fx.trace.get_or_insert_with(|| Trace::new(&fields, 13));
            trace.render(out, &fields, &drive);
            trace.take_strikes()
        }
        RoomEffect::Letters => {
            let text = if frame.text.trim().is_empty() {
                POEM
            } else {
                frame.text
            };
            if fx.letters.is_none() || fx.letters_text != text {
                fx.letters = Some(rain(inputs, &fields, text, size));
                text.clone_into(&mut fx.letters_text);
            }
            fx.letters.as_mut().map_or(0, |rain| {
                rain.render(out, &fields, &drive);
                rain.take_strikes()
            })
        }
        RoomEffect::Topography => {
            let land = fx
                .topography
                .get_or_insert_with(|| Topography::new(&fields, 19));
            land.render(out, &fields, &drive);
            land.take_strikes()
        }
        RoomEffect::RoomArcs => {
            let arcs = fx.arcs.get_or_insert_with(|| RoomArcs::new(&fields, 17));
            arcs.render(out, &fields, &drive);
            arcs.take_strikes()
        }
        RoomEffect::Kintsugi => {
            let gold = fx
                .kintsugi
                .get_or_insert_with(|| Kintsugi::new(&fields, 23));
            gold.render(out, &fields, &drive);
            gold.take_strikes()
        }
        RoomEffect::ShadowPortals => {
            fx.portals
                .get_or_insert_with(|| ShadowPortals::new(&fields, 29))
                .render(out, &fields, &drive);
            0
        }
        _ => 0,
    };
    STRIKES.fetch_or(struck, Ordering::Relaxed);
}

/// The rain of `text` in the app's own font, over the ledges of the scan.
fn rain(inputs: &Inputs, fields: &RoomFields, text: &str, size: (u32, u32)) -> LetterRain {
    let ledges = inputs
        .scan
        .as_deref()
        .map(|scan| solids::seal(&solids::structure(scan, size)));
    let draw = |c: char, cap: f32| {
        glyphs::bold(c, cap).map(|g| Shape {
            wide: g.wide,
            tall: g.tall,
            cover: g.cover,
            left: g.left,
            top: g.top,
            advance: g.advance,
        })
    };
    LetterRain::new(fields, ledges.as_ref(), text, &draw, 7)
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
            RoomEffect::Trace,
            RoomEffect::Letters,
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
    fn with_no_scan_every_one_but_the_portals_still_draws() {
        let inputs = Inputs::default();
        for (effect, drawn) in [
            (RoomEffect::Trace, true),
            (RoomEffect::Letters, true),
            (RoomEffect::Topography, true),
            (RoomEffect::RoomArcs, true),
            (RoomEffect::Kintsugi, true),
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
