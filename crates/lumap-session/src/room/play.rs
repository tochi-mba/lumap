//! The room effects to play with (Bouncing light, Marble run, Shadow fill, Shadow monsters)
//! on a room source's render thread: each keeps its simulation, made once per scan, and is
//! fed the people's shadows, the lamps and the sound every frame.
//!
//! What a ball knocks, or a lamp's own trigger sets off, is felt in that lamp
//! ([`super::light_fx::take_strikes`]).

use super::light_fx::{fields_of, strike, Frame};
use super::Inputs;
use lumap_core::project::RoomEffect;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::{Bounce, MarbleRun};
use lumap_vision::shadowplay::ShadowPlay;
use lumap_vision::{Gray, Rgba};
use std::sync::Arc;

/// One of the simulations.
enum Sim {
    Bounce(Box<Bounce>),
    Marbles(Box<MarbleRun>),
    Fill(Box<ShadowPlay>),
    Monsters(Box<ShadowPlay>),
}

/// A running one of these effects.
pub(super) struct Play {
    effect: RoomEffect,
    fields: Arc<RoomFields>,
    /// The effect's own time in seconds, real time scaled by its speed.
    clock: f64,
    sim: Sim,
}

/// Whether `effect` is one of those drawn here.
pub(super) fn owns(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Bounce
            | RoomEffect::MarbleRun
            | RoomEffect::ShadowFill
            | RoomEffect::ShadowMonsters
    )
}

impl Play {
    fn new(
        effect: RoomEffect,
        inputs: &Inputs,
        solids: Option<&Gray>,
        size: (u32, u32),
    ) -> Self {
        let fields = fields_of(inputs, size);
        let shadows = || Box::new(ShadowPlay::new(size.0, size.1).pooled());
        let sim = match effect {
            RoomEffect::Bounce => Sim::Bounce(Box::new(Bounce::new(&fields, solids, 11))),
            RoomEffect::MarbleRun => Sim::Marbles(Box::new(MarbleRun::new(&fields, solids, 11))),
            RoomEffect::ShadowFill => Sim::Fill(shadows()),
            _ => Sim::Monsters(shadows()),
        };
        Self {
            effect,
            fields,
            clock: 0.0,
            sim,
        }
    }
}

/// Moves the effect `frame` asks for on and draws it into `out` at `size`, against `solids`
/// (the edges the scan vouches for). A change of effect starts it afresh.
pub(super) fn render(
    slot: &mut Option<Play>,
    out: &mut Rgba,
    inputs: &Inputs,
    frame: &Frame<'_>,
    solids: Option<&Gray>,
    size: (u32, u32),
) {
    if slot.as_ref().is_none_or(|p| p.effect != frame.effect) {
        *slot = Some(Play::new(frame.effect, inputs, solids, size));
    }
    let Some(play) = slot.as_mut() else {
        return;
    };
    let drive = frame.drive(inputs, size, &mut play.clock);
    let backdrop = inputs.backdrop.as_deref();
    let struck = match &mut play.sim {
        Sim::Bounce(s) => {
            s.render(out, &play.fields, &drive);
            s.take_strikes()
        }
        Sim::Marbles(s) => {
            s.render(out, &play.fields, &drive);
            s.take_strikes()
        }
        Sim::Fill(s) => {
            s.fill(out, frame.shadow, backdrop, &drive);
            s.take_strikes()
        }
        Sim::Monsters(s) => {
            s.monsters(out, frame.shadow, backdrop, &drive);
            s.take_strikes()
        }
    };
    strike(struck);
}
