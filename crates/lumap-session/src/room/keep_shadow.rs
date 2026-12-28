//! What *Keep your shadow* is told of the room besides the shadows themselves: whether the
//! camera still looks, how late it is, and where a torch shines on the wall.
//!
//! The effect's whole picture stays in what the camera is told to expect (see [`steady`]):
//! the shapes it keeps are dark on a glowing wall, and left out they would be found again as
//! people.

use super::{pen_position, Inputs};
use lumap_core::project::{PaintInput, RoomEffect, SourceKind};
use lumap_vision::room_fx::ShadowWatch;
use std::sync::PoisonError;
use std::time::Instant;

/// Whether what `effect` draws never depends on where people stand this moment, though it
/// reads their shadows. Its picture is then part of what the camera should see.
pub(super) fn steady(effect: RoomEffect) -> bool {
    effect == RoomEffect::KeepShadow
}

/// The projector a torch may write on through `kind`: paint drawn with a light, and glow
/// paint, which any light charges.
pub(super) fn torch_projector(kind: &SourceKind) -> Option<&String> {
    match kind {
        SourceKind::Paint {
            projector,
            input: PaintInput::Light,
            ..
        }
        | SourceKind::Room {
            projector,
            effect: RoomEffect::KeepShadow,
            ..
        } => Some(projector),
        _ => None,
    }
}

/// What the effect is told this frame, `dt` real seconds after the last, on a wall `size` big.
/// `held` is a source whose speed is 0: its clocks stand still too.
pub(super) fn watch(inputs: &Inputs, size: (u32, u32), dt: f64, held: bool) -> ShadowWatch {
    let real = Some(if held { 0.0 } else { dt as f32 });
    if let Some((_, light)) = inputs.sim_pointer {
        // The Simulated Wall: its shadow is as good as a camera with no delay, and its light
        // is a lamp already.
        return ShadowWatch {
            camera: !light,
            real,
            ..ShadowWatch::default()
        };
    }
    let delay = inputs.scan.as_ref().zip(inputs.vision.as_ref());
    let delay = delay.and_then(|(scan, vision)| {
        let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let delay = vision.delay();
        let moves = seen.changed.is_some() && !seen.stale(Instant::now(), delay);
        (moves && seen.shadows.contains_key(&scan.projector)).then_some(delay.as_secs_f32())
    });
    ShadowWatch {
        camera: delay.is_some(),
        delay: delay.unwrap_or(0.0),
        torch: pen_position(inputs, PaintInput::Light, size).map(|p| [p.x as f32, p.y as f32]),
        real,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render, State};
    use super::*;
    use lumap_core::project::RoomTuning;
    use std::sync::Arc;

    const SIZE: (u32, u32) = (160, 90);

    #[test]
    fn with_no_camera_there_is_nobody_to_wait_for() {
        let none = watch(&Inputs::default(), SIZE, 0.04, false);
        assert!(!none.camera && none.torch.is_none() && none.delay <= 0.0);
        assert!(none.real.is_some_and(|r| (r - 0.04).abs() < 1e-6));
        let held = watch(&Inputs::default(), SIZE, 0.04, true);
        assert!(held.real.is_some_and(|r| r <= 0.0));
        // The Simulated Wall's shadow is as good as a camera; its light is a lamp, not a torch.
        let at = |light| Inputs {
            sim_pointer: Some(([0.5, 0.5], light)),
            ..Inputs::default()
        };
        assert!(watch(&at(false), SIZE, 0.04, false).camera);
        let light = watch(&at(true), SIZE, 0.04, false);
        assert!(!light.camera && light.torch.is_none());
    }

    #[test]
    fn a_shadow_on_the_simulated_wall_stays_when_it_has_gone() {
        let kind = SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::KeepShadow,
            color: RoomEffect::KeepShadow.default_color(),
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        let scan = Arc::new(crate::scan::leaning_scan("left"));
        let mut state = State::default();
        let dark_after = |state: &mut State, stands: bool| {
            let mut inputs = Inputs {
                scan: Some(Arc::clone(&scan)),
                ..Inputs::default()
            };
            let mut frame = None;
            for i in 0..12 * 10 {
                inputs.sim_pointer = (stands && i < 115).then_some(([0.3, 0.5], false));
                frame = Some(render(&kind, &inputs, state, 0.1, f64::from(i) * 0.1, 0));
            }
            let frame = frame.unwrap();
            let light = |x: u32, y: u32| {
                let i = ((y * frame.width + x) * 4) as usize;
                u32::from(frame.rgba[i + 1]) * u32::from(frame.rgba[i + 3]) / 255
            };
            light(frame.width * 3 / 10, frame.height / 2) * 4
                < light(frame.width * 7 / 10, frame.height / 2)
        };
        assert!(
            !dark_after(&mut State::default(), false),
            "nobody, no shape"
        );
        assert!(dark_after(&mut state, true), "it is still there");
    }
}
