//! *Steer the river* in the app: whose hands reach into its water, and what they feel.
//!
//! The effect itself is `lumap_vision::room_fx::River`. It is played by whoever points at the
//! wall: a controller while its trigger is held (it reaches an effect as a lamp that moves), and
//! a phone that aims with **Point and draw**, which only this effect takes for a hand. The water
//! that runs against a bank pushes back in the hand that drew it: the effect's own thread leaves
//! the push here, and the app hands it to the controller once a frame.

use crate::Editor;
use lumap_core::haptics::RumblePulse;
use lumap_core::project::{RoomEffect, SourceKind};
use lumap_vision::room_fx::{Lamp, Lamps};
use std::sync::atomic::{AtomicU32, Ordering};

/// The controllers water pushed against since the app last asked, a bit each.
static PUSHED: AtomicU32 = AtomicU32::new(0);
/// The hardest of those pushes, in thousandths.
static HARDEST: AtomicU32 = AtomicU32::new(0);

/// Phones are numbered from here, past every controller's bit, so a push on a phone's bank
/// never shakes somebody's controller.
const PHONES_FROM: u8 = 16;

/// Leaves a push of water for the app: which lamps' banks it ran against (bit `n` is lamp
/// `n`), and how hard, 0 to 1.
pub(crate) fn felt((lamps, hard): (u32, f32)) {
    if lamps != 0 && hard > 0.0 {
        HARDEST.fetch_max((hard.min(1.0) * 1000.0) as u32, Ordering::Relaxed);
        PUSHED.fetch_or(lamps, Ordering::Relaxed);
    }
}

/// The lamps the river pushed against since this was last asked, a bit each as
/// [`crate::room::light_fx::take_strikes`] gives them, and what that feels like: slow and heavy,
/// harder with more water. The app honours blackout and the show's vibration.
pub fn take_push() -> (u32, RumblePulse) {
    let lamps = PUSHED.swap(0, Ordering::Relaxed);
    let hard = HARDEST.swap(0, Ordering::Relaxed) as f32 / 1000.0;
    let pulse = RumblePulse {
        left: 0.1 + 0.35 * hard,
        right: 0.0,
        duration_ms: 140,
        rate_hz: 0.0,
    };
    (lamps, pulse)
}

/// The lamps a source of `kind` answers to: `lamps`, and for the river also every phone that
/// aims at its projector now, as a hand of its own colour.
pub(crate) fn hands(lamps: &Lamps, editor: &Editor, kind: &SourceKind) -> Lamps {
    let SourceKind::Room {
        projector,
        effect: RoomEffect::River,
        ..
    } = kind
    else {
        return *lamps;
    };
    let outputs = &editor.project.outputs;
    let Some(place) = outputs.iter().position(|o| o.id == *projector) else {
        return *lamps;
    };
    // A phone aims at a map of every projector's picture side by side.
    let across = |x: f64| x * outputs.len() as f64 - place as f64;
    let phones = editor
        .remote_phone_pointers()
        .into_iter()
        .filter(|p| p.active && p.grabbing_id.is_none())
        .filter(|p| (0.0..=1.0).contains(&across(p.x)))
        .map(|p| Lamp {
            number: PHONES_FROM.saturating_add(p.slot),
            pos: [across(p.x) as f32, p.y as f32],
            rgb: p.rgb.map(|c| f32::from(c) / 255.0),
            trigger: 0.0,
            held: 1.0,
            shake: 0.0,
        });
    lamps.iter().copied().chain(phones).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_control::web::wire::{PhonePointerInput, PhonePointerMode};
    use lumap_core::project::{demo_project, RoomTuning};

    fn kind(effect: RoomEffect, projector: &str) -> SourceKind {
        SourceKind::Room {
            projector: projector.into(),
            effect,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        }
    }

    fn aim(seq: u64, active: bool) -> PhonePointerInput {
        PhonePointerInput {
            owner: "phone:ana".into(),
            client_id: "ana".into(),
            seq,
            mode: PhonePointerMode::Touchpad,
            dx: None,
            dy: None,
            abs_x: Some(0.75),
            abs_y: Some(0.4),
            active,
            locked_beam: false,
            grab: None,
            recenter: false,
            sleep: false,
            action: None,
        }
    }

    #[test]
    fn a_finger_on_a_phone_is_a_hand_in_the_river_and_in_no_other_effect() {
        // Two projectors side by side: three quarters across is the middle of the second.
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.project.outputs.len(), 2);
        let (left, right) = (
            e.project.outputs[0].id.clone(),
            e.project.outputs[1].id.clone(),
        );
        let on = |e: &Editor, effect, p: &str| hands(&Lamps::default(), e, &kind(effect, p));
        assert!(on(&e, RoomEffect::River, &right).is_empty());
        e.apply_phone_pointer(&aim(1, true), 1.0).unwrap();
        let there = on(&e, RoomEffect::River, &right);
        assert_eq!(there.len(), 1);
        assert!((there[0].pos[0] - 0.5).abs() < 1e-3 && (there[0].pos[1] - 0.4).abs() < 1e-3);
        assert!(there[0].held > 0.9 && there[0].number >= PHONES_FROM);
        assert!(on(&e, RoomEffect::River, &left).is_empty());
        assert!(on(&e, RoomEffect::Fireflies, &right).is_empty());
        // Lifted, it is gone; the controllers stay.
        e.apply_phone_pointer(&aim(2, false), 1.1).unwrap();
        let pad = Lamps::one([0.2, 0.2], [1.0; 3]);
        assert_eq!(hands(&pad, &e, &kind(RoomEffect::River, &right)), pad);
    }

    #[test]
    fn a_push_of_water_is_handed_on_once_and_harder_water_is_felt_more() {
        let _ = take_push();
        felt((0, 1.0));
        assert_eq!(take_push().0, 0, "nobody's bank, nothing to feel");
        felt((0b1, 0.2));
        let (lamps, soft) = take_push();
        assert_eq!(lamps, 0b1);
        felt((0b1, 0.2));
        felt((0b100, 0.9));
        let (lamps, hard) = take_push();
        assert_eq!(lamps, 0b101);
        assert!(hard.left > soft.left && hard.left <= 0.5 && !hard.is_stop());
        assert_eq!(take_push().0, 0, "taken");
    }
}
