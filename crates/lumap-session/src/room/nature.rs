//! The physics and nature room effects (Cascade and pool, Bioluminescent overgrowth, Room wave
//! tank, Perching fireflies, Snow that settles) on a room source's render thread: each keeps its simulation and
//! the scan's [`RoomFields`] it was made from, and is fed the room's live signals every frame.
//!
//! The simulations themselves are in `lumap_vision::room_fx`. They run from the scan alone; the
//! people's shadows join in when the show turns its camera reaction on, the controller when one
//! is located on this projector (or the Simulated Wall's light pointer stands in for it), and
//! the sound by as much as the show's `audio_react` says.

use super::{fields, Inputs};
use lumap_vision::room_fx::{river::River, stillness::Stillness, KeepShadow};
mod stillness;
use lumap_core::project::{RoomEffect, RoomTuning};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::{
    self, AcousticRipples, Drive, Fireflies, GlassLagoon, ShadowVines, Snowfall, Waterfall,
};
use lumap_vision::{Gray, Rgba};
use std::sync::Arc;

/// One of the simulations.
enum Sim {
    Waterfall(Waterfall),
    Vines(ShadowVines),
    Ripples(Box<AcousticRipples>),
    Fireflies(Box<Fireflies>),
    Snow(Snowfall),
    GlassLagoon(Box<GlassLagoon>),
    River(Box<River>),
    KeepShadow(Box<KeepShadow>),
    Stillness(Box<Stillness>),
}

/// A running physics and nature effect.
pub(super) struct Nature {
    effect: RoomEffect,
    fields: Arc<RoomFields>,
    last_dt: f32,
    sim: Sim,
}

/// How a room source asks for one: which, in what colour, how fast, and its tuning.
pub(super) struct Look {
    pub effect: RoomEffect,
    pub color: [f32; 4],
    pub speed: f32,
    pub tuning: RoomTuning,
}

/// Whether `effect` is one of the physics and nature effects drawn here.
pub(super) fn owns(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Waterfall
            | RoomEffect::ShadowVines
            | RoomEffect::AcousticRipples
            | RoomEffect::Fireflies
            | RoomEffect::Snow
            | RoomEffect::GlassLagoon
            | RoomEffect::River
            | RoomEffect::KeepShadow
            | RoomEffect::Stillness
    )
}

/// The fields of a wall with no scan: no edges, no relief, nothing kept dark.
fn blank(size: (u32, u32)) -> RoomFields {
    let empty = Gray::new(size.0, size.1);
    RoomFields::compute(&Layers {
        size,
        edges: &empty,
        off_wall: &Field::new(size.0, size.1),
        steps: &empty,
        unreached: &empty,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    })
}

impl Nature {
    fn new(effect: RoomEffect, fields: Arc<RoomFields>) -> Self {
        let sim = match effect {
            RoomEffect::Waterfall => Sim::Waterfall(Waterfall::new(&fields, 0x5eed_0001)),
            RoomEffect::ShadowVines => Sim::Vines(ShadowVines::new(&fields, 0x5eed_0002)),
            RoomEffect::AcousticRipples => {
                Sim::Ripples(Box::new(AcousticRipples::new(&fields, 0x5eed_0003)))
            }
            RoomEffect::Snow => Sim::Snow(Snowfall::new(&fields, 0x5eed_0005)),
            RoomEffect::GlassLagoon => {
                Sim::GlassLagoon(Box::new(GlassLagoon::new(&fields, 0x5eed_0006)))
            }
            RoomEffect::River => Sim::River(Box::new(River::new(&fields, 0x5eed_0007))),
            RoomEffect::KeepShadow => {
                Sim::KeepShadow(Box::new(KeepShadow::new(&fields, 0x5eed_0008)))
            }
            RoomEffect::Stillness => Sim::Stillness(Box::new(Stillness::new(&fields, 0x5eed_0009))),
            _ => Sim::Fireflies(Box::new(Fireflies::new(&fields, 0x5eed_0004))),
        };
        Self {
            effect,
            fields,
            last_dt: 0.0,
            sim,
        }
    }

    fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        self.last_dt = dt;
        match &mut self.sim {
            Sim::Waterfall(s) => s.step(drive, dt),
            Sim::Vines(s) => s.step(drive, dt),
            Sim::Ripples(s) => s.step(drive, dt),
            Sim::Fireflies(s) => s.step(drive, dt),
            Sim::Snow(s) => s.step(drive, dt),
            Sim::River(s) => s.step(drive, dt),
            Sim::KeepShadow(s) => s.step(drive, dt),
            Sim::Stillness(_) | Sim::GlassLagoon(_) => {}
        }
    }

    /// The lamps something happened to since the last frame, a bit each.
    fn touches(&mut self) -> u32 {
        match &mut self.sim {
            Sim::Waterfall(s) => s.take_touches(),
            Sim::Vines(s) => s.take_touches(),
            Sim::Ripples(s) => s.take_touches(),
            Sim::Snow(s) => s.take_touches(),
            Sim::River(s) => {
                crate::room_river::felt(s.take_push());
                0
            }
            Sim::Fireflies(_) | Sim::GlassLagoon(_) | Sim::KeepShadow(_) | Sim::Stillness(_) => 0,
        }
    }

    fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        match &mut self.sim {
            Sim::Waterfall(s) => s.render(out, color, drive),
            Sim::Vines(s) => s.render(out, color, drive),
            Sim::Ripples(s) => s.render(out, color, drive),
            Sim::Fireflies(s) => s.render(out, color, drive),
            Sim::Snow(s) => s.render(out, color, drive),
            Sim::GlassLagoon(s) => s.render(out, color, drive, self.last_dt),
            Sim::River(s) => s.render(out, color, drive),
            Sim::KeepShadow(s) => s.render(out, color, drive),
            Sim::Stillness(s) => s.render(out, color, drive),
        }
    }
}

/// Moves the effect `look` asks for on by `dt` seconds (times its speed) and draws it into
/// `out` at `size`, over the scan in `inputs` (worked out once, shared with every room source
/// on the projector) and the people in `people`. A change of effect starts it afresh.
pub(super) fn render(
    slot: &mut Option<Nature>,
    out: &mut Rgba,
    inputs: &Inputs,
    people: &Gray,
    size: (u32, u32),
    look: &Look,
    dt: f64,
) {
    if slot.as_ref().is_none_or(|n| n.effect != look.effect) {
        let fields = inputs.scan.as_ref().map_or_else(
            || Arc::new(blank(size)),
            |scan| fields::fields_for(scan, size),
        );
        *slot = Some(Nature::new(look.effect, fields));
    }
    let Some(nature) = slot.as_mut() else {
        return;
    };
    let signals = &inputs.signals;
    let react = if look.tuning.audio_react.is_finite() {
        look.tuning.audio_react.clamp(0.0, 1.0)
    } else {
        0.0
    };
    // A trigger held down goes on counting here, for each lamp its own.
    let lamps = signals.lamps_px(size);
    let lamps = lamps.iter().map(|l| room_fx::Lamp {
        trigger: l.trigger.max(l.held),
        ..*l
    });
    let fields = Arc::clone(&nature.fields);
    let drive = Drive {
        fields: &fields,
        people,
        lamps: lamps.collect(),
        trigger: signals.trigger_pulse.max(signals.trigger_held),
        audio: signals.audio_drive(react),
        // The wave tank's drop is as big as the beat that brings it. A press brings one as big
        // as the biggest, in silence too.
        beat: if signals.called && look.effect == RoomEffect::AcousticRipples {
            1.0
        } else {
            signals.beat_pulse * react
        },
        raw_beat: signals.raw_beat(react),
        intensity: look.tuning.intensity,
        respect_clutter: look.tuning.respect_clutter,
        real_dt: Some(dt as f32),
    };
    let pace = if look.speed.is_finite() {
        f64::from(look.speed.max(0.0))
    } else {
        0.0
    };
    if let Sim::KeepShadow(shadow) = &mut nature.sim {
        shadow.watch(super::keep_shadow::watch(inputs, size, dt, pace == 0.0));
    }
    if let Sim::Stillness(effect) = &mut nature.sim {
        effect.step(
            &drive,
            stillness::sight(inputs, look.tuning.camera_react),
            dt as f32,
            (dt * pace) as f32,
        );
    }
    nature.step(&drive, (dt * pace) as f32);
    // A splash or a gust from a lamp taps that lamp, as a Tesla arc does.
    super::light_fx::strike(nature.touches());
    nature.render(out, look.color, &drive);
    room_fx::apply_clutter_mask(out, &fields, look.tuning.respect_clutter);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render as render_source, State};
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::project::SourceKind;
    use lumap_vision::room_features::{FeatureKind, RoomFeature};

    const NATURE: [RoomEffect; 6] = [
        RoomEffect::Waterfall,
        RoomEffect::ShadowVines,
        RoomEffect::AcousticRipples,
        RoomEffect::Fireflies,
        RoomEffect::Snow,
        RoomEffect::GlassLagoon,
    ];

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

    /// A second of frames; the last one.
    fn second(kind: &SourceKind, inputs: &Inputs, state: &mut State) -> lumap_sources::Frame {
        let mut frame = render_source(kind, inputs, state, 1.0 / 30.0, 0.0, 0);
        for i in 1..30 {
            frame = render_source(kind, inputs, state, 1.0 / 30.0, f64::from(i) / 30.0, 0);
        }
        frame
    }

    #[test]
    fn every_physics_and_nature_effect_draws_with_no_scan_and_no_camera() {
        for effect in NATURE {
            assert!(owns(effect));
            let mut state = State::default();
            let frame = second(
                &kind(effect, RoomTuning::default()),
                &Inputs::default(),
                &mut state,
            );
            assert_eq!((frame.width, frame.height), (640, 360), "{effect:?}");
            let lit = frame.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
            assert!(lit > 0, "{effect:?}");
            assert!(
                frame
                    .rgba
                    .chunks_exact(4)
                    .all(|p| p[3] > 0 || p[..3] == [0, 0, 0]),
                "{effect:?}: clear is true black"
            );
            assert!(state.nature.as_ref().is_some_and(|n| n.effect == effect));
        }
        assert!(!owns(RoomEffect::Bounce) && !owns(RoomEffect::Trace));
    }

    #[test]
    fn they_keep_off_the_scan_s_clutter_and_follow_its_ledges() {
        let mut scan = crate::scan::leaning_scan("left");
        scan.features = vec![
            RoomFeature {
                normal: [0.0, 0.0],
                score: 1.0,
                ..RoomFeature::from_outline(
                    "clutter-1",
                    FeatureKind::Clutter,
                    vec![
                        Vec2::new(0.75, 0.0),
                        Vec2::new(1.0, 0.0),
                        Vec2::new(1.0, 1.0),
                        Vec2::new(0.75, 1.0),
                    ],
                )
            },
            RoomFeature {
                normal: [0.0, -1.0],
                score: 1.0,
                ..RoomFeature::from_outline(
                    "ledge-1",
                    FeatureKind::Ledge,
                    vec![
                        Vec2::new(0.1, 0.5),
                        Vec2::new(0.6, 0.5),
                        Vec2::new(0.6, 0.52),
                        Vec2::new(0.1, 0.52),
                    ],
                )
            },
        ];
        let inputs = Inputs {
            scan: Some(Arc::new(scan)),
            ..Inputs::default()
        };
        for effect in NATURE {
            let tuning = RoomTuning {
                intensity: 1.0,
                ..RoomTuning::default()
            };
            let mut state = State::default();
            let frame = second(&kind(effect, tuning), &inputs, &mut state);
            // A third of the 320 by 180 projector; clutter from source x 79.5 on.
            assert_eq!((frame.width, frame.height), (106, 60), "{effect:?}");
            for y in 0..60 {
                for x in 80..106 {
                    let i = (y * 106 + x) * 4;
                    assert_eq!(frame.rgba[i..i + 4], [0; 4], "{effect:?} at {x}, {y}");
                }
            }
            let nature = state.nature.as_ref().unwrap();
            assert_eq!(nature.fields.anchors.ledges.len(), 1, "{effect:?}");
            if let Sim::Waterfall(fall) = &nature.sim {
                assert_eq!(fall.pools(), 1);
                assert!(fall.pooled() > 0.0);
            }
        }
    }

    #[test]
    fn the_room_s_signals_reach_the_simulation() {
        let mut inputs = Inputs::default();
        let lamp = room_fx::Lamp {
            pos: [0.5, 0.8],
            held: 1.0,
            ..room_fx::Lamp::default()
        };
        inputs.signals.lamps = [lamp].into_iter().collect();
        inputs.signals.beat_pulse = 1.0;
        let loud = RoomTuning {
            audio_react: 1.0,
            ..RoomTuning::default()
        };
        let mut state = State::default();
        second(&kind(RoomEffect::Waterfall, loud), &inputs, &mut state);
        let Some(Nature {
            sim: Sim::Waterfall(fall),
            ..
        }) = &state.nature
        else {
            panic!("a waterfall");
        };
        assert!(fall
            .drops()
            .any(|(_, k)| k == room_fx::waterfall::DropKind::Fountain));
        // The Simulated Wall's light stands in for the controller.
        let mut pointed = Inputs::default();
        pointed.signals.sim_pointer = Some(([0.5, 0.5], true));
        let mut state = State::default();
        second(
            &kind(RoomEffect::Waterfall, RoomTuning::default()),
            &pointed,
            &mut state,
        );
        let Some(Nature {
            sim: Sim::Waterfall(fall),
            ..
        }) = &state.nature
        else {
            panic!("a waterfall");
        };
        assert!(fall
            .drops()
            .any(|(_, k)| k == room_fx::waterfall::DropKind::Fountain));
        // A change of effect starts the new one afresh; a speed that is not a number holds it.
        let frozen = SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Fireflies,
            color: [1.0; 4],
            speed: f32::NAN,
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        render_source(&frozen, &Inputs::default(), &mut state, 1.0 / 30.0, 0.0, 0);
        assert!(matches!(
            state.nature,
            Some(Nature {
                sim: Sim::Fireflies(_),
                ..
            })
        ));
    }
}
