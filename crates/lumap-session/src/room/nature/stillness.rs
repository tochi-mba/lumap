//! What the camera is worth to *Hold still*, which is about people who do not move: a camera
//! whose picture has stopped must not pass for a room full of them.

use super::super::Inputs;
use lumap_vision::room_fx::stillness::Sight;
use std::sync::PoisonError;
use std::time::Instant;

/// What the camera shows of the people in the room: nothing while the show does not let it
/// react (`reacts`), while it has not looked at this projector yet, or while the picture is
/// too dark to tell.
pub(super) fn sight(inputs: &Inputs, reacts: bool) -> Sight {
    if !reacts {
        return Sight::Blind;
    }
    let seen = inputs
        .vision
        .as_ref()
        .zip(inputs.scan.as_ref())
        .and_then(|(vision, scan)| {
            let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
            let looked = seen.shadows.contains_key(&scan.projector) && !seen.cannot_see;
            looked.then(|| seen.stale(Instant::now(), vision.delay()))
        });
    match seen {
        Some(true) => Sight::Frozen,
        Some(false) => Sight::Live,
        // The Practice wall's shadow brush stands in for a camera that shows nobody.
        None if matches!(inputs.sim_pointer, Some((_, false))) => Sight::Live,
        None => Sight::Blind,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::{render, State};
    use super::super::Sim;
    use super::*;
    use crate::vision::Shared;
    use lumap_core::project::{RoomEffect, RoomTuning, SourceKind};
    use lumap_vision::Gray;
    use std::sync::Arc;
    use std::time::Duration;

    fn hold_still(tuning: RoomTuning) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Stillness,
            color: RoomEffect::Stillness.default_color(),
            speed: 1.0,
            text: String::new(),
            tuning,
        }
    }

    /// The flowers there are after `seconds` of frames.
    fn after(kind: &SourceKind, inputs: &Inputs, state: &mut State, seconds: u32) -> usize {
        for _ in 0..seconds * 30 {
            render(kind, inputs, state, 1.0 / 30.0, 0.0, 0);
        }
        match &state.nature.as_ref().unwrap().sim {
            Sim::Stillness(s) => s.flowers(),
            _ => panic!("another effect"),
        }
    }

    #[test]
    fn it_starts_with_the_camera_on_and_no_other_effect_does() {
        for e in RoomEffect::ALL {
            let on = e.start_tuning().camera_react;
            assert_eq!(
                on,
                matches!(e, RoomEffect::Stillness | RoomEffect::FadeTheRoom),
                "{e:?}"
            );
        }
    }

    #[test]
    fn a_brush_held_still_on_the_practice_wall_grows_flowers() {
        let kind = hold_still(RoomEffect::Stillness.start_tuning());
        let dir = tempfile::tempdir().unwrap();
        let scan = crate::scan::beam_wall(dir.path().to_path_buf(), 2, None);
        let mut inputs = Inputs {
            scan: Some(Arc::new(scan)),
            sim_pointer: Some(([0.5, 0.6], false)),
            ..Inputs::default()
        };
        assert_eq!(sight(&inputs, true), Sight::Live);
        assert_eq!(sight(&inputs, false), Sight::Blind);
        let mut state = State::default();
        let (early, late) = (
            after(&kind, &inputs, &mut state, 3),
            after(&kind, &inputs, &mut state, 3),
        );
        assert!(early >= 4 && late > early + 4, "{early}, then {late}");
        // Swept across, it takes them along.
        for i in 0..45u8 {
            inputs.sim_pointer = Some(([0.5 + 0.25 * (f32::from(i) * 0.4).sin(), 0.6], false));
            render(&kind, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        }
        let left = after(&kind, &inputs, &mut state, 0);
        assert!(left * 2 < late, "{left} of {late}");
    }

    #[test]
    fn a_camera_that_stopped_is_frozen_and_one_that_never_looked_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let scan = Arc::new(crate::scan::beam_wall(dir.path().to_path_buf(), 2, None));
        let vision = Arc::new(Shared::default());
        let inputs = Inputs {
            scan: Some(Arc::clone(&scan)),
            vision: Some(Arc::clone(&vision)),
            ..Inputs::default()
        };
        assert_eq!(sight(&inputs, true), Sight::Blind);
        {
            let mut seen = vision.seen.lock().unwrap();
            let mask = Arc::new(Gray::new(16, 9));
            seen.shadows.insert(scan.projector.clone(), mask);
            seen.changed = Some(Instant::now());
        }
        assert_eq!(sight(&inputs, true), Sight::Live);
        let old = Instant::now().checked_sub(Duration::from_mins(1)).unwrap();
        vision.seen.lock().unwrap().changed = Some(old);
        assert_eq!(sight(&inputs, true), Sight::Frozen);
        vision.seen.lock().unwrap().cannot_see = true;
        assert_eq!(sight(&inputs, true), Sight::Blind);
    }
}
