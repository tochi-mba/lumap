//! The room wonders (Rising tide, Blueprint, Laser sweep, Creeping frost, Window light,
//! Hanging lanterns, Peekaboo, Corner cobwebs, Black hole, Thunderstorm) on a room source's
//! render thread: the scan's [`RoomFields`] (shared with the other room effects of the same
//! scan), the effect's own clock, and the one wonder running, made again when the effect
//! changes. Each is fed the light and relief effects' drive: the show's tint and tuning, the
//! room's sound, its controllers and, when the show asks, people's shadows.

use super::fields::fields_for;
use super::{source_size, Inputs, State};
use lumap_core::project::{RoomEffect, SourceKind};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::fx_kit::sure_only;
use lumap_vision::room_fx::{
    BlackHole, Blueprint, Cobwebs, Frost, Lanterns, LaserSweep, LightDrive, Peekaboo, Thunderstorm,
    Tide, WindowLight, Wonder,
};
use lumap_vision::{Gray, Rgba};
use std::sync::Arc;

/// The seed every wonder is made with: the same room shows the same show.
const SEED: u32 = 0x00c0_ffee;

/// Whether `effect` is one of the room wonders drawn here.
pub(super) fn draws(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Tide
            | RoomEffect::Blueprint
            | RoomEffect::LaserSweep
            | RoomEffect::Frost
            | RoomEffect::WindowLight
            | RoomEffect::Lanterns
            | RoomEffect::Peekaboo
            | RoomEffect::Cobwebs
            | RoomEffect::BlackHole
            | RoomEffect::Thunderstorm
    )
}

/// What a room source keeps of a wonder between frames.
#[derive(Default)]
pub(super) struct Wonders {
    fields: Option<Arc<RoomFields>>,
    /// The effect's own time in seconds, real time scaled by its speed.
    clock: f64,
    running: Option<(RoomEffect, Box<dyn Wonder>)>,
}

/// The wonder `effect` made from `fields`.
fn make(effect: RoomEffect, fields: &RoomFields) -> Option<Box<dyn Wonder>> {
    Some(match effect {
        RoomEffect::Tide => Box::new(Tide::new(fields, SEED)),
        RoomEffect::Blueprint => Box::new(Blueprint::new(fields, SEED)),
        RoomEffect::LaserSweep => Box::new(LaserSweep::new(fields, SEED)),
        RoomEffect::Frost => Box::new(Frost::new(fields, SEED)),
        RoomEffect::WindowLight => Box::new(WindowLight::new(fields, SEED)),
        RoomEffect::Lanterns => Box::new(Lanterns::new(fields, SEED)),
        RoomEffect::Peekaboo => Box::new(Peekaboo::new(fields, SEED)),
        RoomEffect::Cobwebs => Box::new(Cobwebs::new(fields, SEED)),
        RoomEffect::BlackHole => Box::new(BlackHole::new(fields, SEED)),
        RoomEffect::Thunderstorm => Box::new(Thunderstorm::new(fields, SEED)),
        _ => return None,
    })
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
        reach: Some(&lumap_vision::reach::Reach::whole(w, h)),
        projector_per_px: 1.0,
    })
}

/// Draws one frame of the room wonder `kind` asks for into the state's frame, `dt` real
/// seconds after the last; `shadow` is people's shadows at the source size.
pub(super) fn render(
    state: &mut State,
    inputs: &Inputs,
    kind: &SourceKind,
    shadow: &Gray,
    dt: f64,
) {
    let SourceKind::Room {
        effect,
        color,
        speed,
        tuning,
        ..
    } = kind
    else {
        return;
    };
    let size = source_size(inputs.scan.as_ref());
    let fx = &mut state.wonders;
    let fields = Arc::clone(fx.fields.get_or_insert_with(|| match &inputs.scan {
        Some(scan) => sure_only(&fields_for(scan, size), &scan.features),
        None => Arc::new(empty_fields(size)),
    }));
    if fx.running.as_ref().is_none_or(|(e, _)| e != effect) {
        fx.running = make(*effect, &fields).map(|w| (*effect, w));
        fx.clock = 0.0;
    }
    let pace = if speed.is_finite() {
        f64::from(speed.max(0.0))
    } else {
        0.0
    };
    let step = dt.max(0.0) * pace;
    fx.clock += step;
    let signals = &inputs.signals;
    let tuning = tuning.sane();
    let drive = LightDrive {
        color: *color,
        intensity: tuning.intensity,
        audio: signals.audio_drive(tuning.audio_react),
        raw_beat: signals.raw_beat(tuning.audio_react),
        respect_clutter: tuning.respect_clutter,
        lamps: signals.lamps_px(size),
        trigger: signals.trigger_pulse,
        people: tuning.camera_react.then_some(shadow),
        t: fx.clock,
        dt: step,
        real_dt: Some(dt.max(0.0)),
    };
    if let Some((_, wonder)) = &mut fx.running {
        // A show at speed 0 holds everything still, the real clock too.
        wonder.real_time(if pace > 0.0 { dt.max(0.0) as f32 } else { 0.0 });
        wonder.render(&mut state.out, &fields, &drive);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render as render_room, State};
    use super::*;
    use lumap_core::project::RoomTuning;
    use lumap_sources::Frame as Picture;

    fn kind(effect: RoomEffect, speed: f32) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect,
            color: [1.0; 4],
            speed,
            text: String::new(),
            tuning: RoomTuning::default(),
        }
    }

    fn lit(frame: &Picture) -> usize {
        frame.rgba.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    /// The leaning scan with a shelf-like edge across the middle and an upright one.
    fn scan() -> Arc<crate::scan::ScanData> {
        let mut scan = crate::scan::leaning_scan("left");
        let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
        for x in 30..290 {
            edges.set(x, 90, 255);
        }
        for y in 20..90 {
            edges.set(30, y, 255);
        }
        scan.edges = edges;
        Arc::new(scan)
    }

    #[test]
    fn every_wonder_is_drawn_from_the_scan_at_the_source_size() {
        let inputs = Inputs {
            scan: Some(scan()),
            ..Inputs::default()
        };
        let wonders: Vec<RoomEffect> = RoomEffect::ALL.into_iter().filter(|e| draws(*e)).collect();
        assert_eq!(wonders.len(), 10);
        for effect in wonders {
            let mut state = State::default();
            let k = kind(effect, 1.0);
            let mut drew = 0;
            // Twelve seconds so slow-growing frost reaches the scan's edges too.
            for i in 0..120 {
                let frame = render_room(&k, &inputs, &mut state, 0.1, f64::from(i) * 0.1, 0);
                // A third of the 320 by 180 projector.
                assert_eq!((frame.width, frame.height), (106, 60), "{effect:?}");
                assert!(frame
                    .rgba
                    .chunks_exact(4)
                    .all(|p| p[3] > 0 || p == [0, 0, 0, 0]));
                drew = drew.max(lit(&frame));
            }
            // Peekaboo, the cobwebs and the lanterns need a shelf or a corner the scan named;
            // the rest draw on its edges alone.
            let named = matches!(
                effect,
                RoomEffect::Peekaboo | RoomEffect::Cobwebs | RoomEffect::Lanterns
            );
            assert!(named || drew > 0, "{effect:?} draws on the scan's edges");
            let (running, _) = state.wonders.running.as_ref().unwrap();
            assert_eq!(*running, effect);
        }
        assert!(!draws(RoomEffect::Kintsugi) && !draws(RoomEffect::Snow));
    }

    #[test]
    fn a_new_effect_starts_its_own_wonder_and_speed_zero_holds_it_still() {
        let inputs = Inputs {
            scan: Some(scan()),
            ..Inputs::default()
        };
        let mut state = State::default();
        render_room(
            &kind(RoomEffect::Tide, 1.0),
            &inputs,
            &mut state,
            0.1,
            0.0,
            0,
        );
        render_room(
            &kind(RoomEffect::Frost, 1.0),
            &inputs,
            &mut state,
            0.1,
            0.1,
            0,
        );
        assert_eq!(state.wonders.running.as_ref().unwrap().0, RoomEffect::Frost);
        let still = kind(RoomEffect::Blueprint, 0.0);
        let a = render_room(&still, &inputs, &mut state, 0.1, 0.2, 0);
        let b = render_room(&still, &inputs, &mut state, 1.0, 1.2, 0);
        assert_eq!(a.rgba, b.rgba);
        assert!(state.wonders.clock.abs() < 1e-9);
    }
}
