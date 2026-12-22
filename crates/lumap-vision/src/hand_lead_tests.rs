#![allow(clippy::unwrap_used)]

use super::*;
use crate::fake_hand::{hand, Held};
use lumap_core::cammap::Gesture;
use lumap_core::Vec2;

/// Ten pictures a second of the hands `held` says, each at its own place, numbered from 1.
fn watch(
    lead: &mut HandLead,
    (from, pictures): (u32, u32),
    held: &[Held],
) -> (u32, Vec<GestureReading>) {
    let mut last = (0, Vec::new());
    for i in from..from + pictures {
        let mut hands: Vec<HandPose> = (1u32..)
            .zip(held)
            .map(|(n, h)| hand(*h, Vec2::new(f64::from(n) * 300.0, 200.0), 40.0, n))
            .collect();
        let signs = lead.read(&mut hands, f64::from(i) / 10.0);
        last = (hands[0].track, signs);
    }
    last
}

fn on(signs: &[GestureReading], gesture: Gesture) -> bool {
    signs.iter().any(|s| s.gesture == gesture && s.value >= 0.5)
}

#[test]
fn a_hand_that_rests_gives_way_to_one_that_is_held_up() {
    let mut lead = HandLead::new();
    // Somebody holds a cup; somebody else raises an open hand.
    let (first, _) = watch(&mut lead, (0, 10), &[Held::Fist]);
    assert_eq!(first, 1);
    let (first, signs) = watch(&mut lead, (10, 10), &[Held::Fist, Held::Open]);
    assert_eq!(first, 2);
    assert!(on(&signs, Gesture::OpenPalm));
    let (first, signs) = watch(&mut lead, (20, 5), &[Held::Fist, Held::Fist]);
    assert!(first == 2 && on(&signs, Gesture::Fist));
}

#[test]
fn a_hand_that_means_something_is_not_taken_over_from() {
    let mut lead = HandLead::new();
    watch(&mut lead, (0, 5), &[Held::Open]);
    let (first, signs) = watch(&mut lead, (5, 40), &[Held::Pinch, Held::Open]);
    assert!(first == 1 && on(&signs, Gesture::Pinch));
    // It stops for a second and goes on.
    let (first, _) = watch(&mut lead, (45, 10), &[Held::Point, Held::Open]);
    assert_eq!(first, 1);
}

#[test]
fn when_the_leading_hand_goes_the_other_leads_with_signs_of_its_own() {
    let mut lead = HandLead::new();
    watch(&mut lead, (0, 5), &[Held::Open]);
    let (_, signs) = watch(&mut lead, (5, 5), &[Held::Fist, Held::Open]);
    assert!(on(&signs, Gesture::Fist));
    let mut other = [hand(Held::Open, Vec2::new(600.0, 200.0), 40.0, 2)];
    let signs = lead.read(&mut other, 1.0);
    assert!(!on(&signs, Gesture::Fist));
    // Nobody is left: what was held is over a moment later.
    assert!(lead
        .read(&mut [], 1.1)
        .iter()
        .all(|s| s.value < 0.5 || s.gesture == Gesture::OpenPalm));
    assert!(lead.read(&mut [], 1.4).iter().all(|s| s.value < 0.01));
}
