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
    let (first, _) = watch(&mut lead, (10, 10), &[Held::Fist, Held::Open]);
    assert_eq!(first, 2);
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

#[test]
fn hand_lead_suppresses_signs_inside_head_zone_and_allows_them_outside() {
    let wrist_at = |held: Held, wrist: Vec2| {
        let mut made = hand(held, wrist, 45.0, 1);
        let shift = wrist - made.landmarks[0];
        made.landmarks = made.landmarks.map(|p| p + shift);
        made
    };
    let head = HeadZone {
        center: Vec2::new(300.0, 200.0),
        radius_px: 60.0,
    };
    let mut lead = HandLead::new();
    for i in 0..24 {
        let held = if i < 8 { Held::Open } else { Held::Fist };
        let mut hands = [wrist_at(held, head.center)];
        let signs = lead.read_with_heads(&mut hands, &[head], f64::from(i) / 30.0);
        assert!(!on(&signs, Gesture::Fist), "frame {i} inside head zone");
    }
    assert_eq!(lead.last_reject(), RejectReason::NearHead);

    let mut outside = HandLead::new();
    let mut saw_fist = false;
    for i in 0..24 {
        let held = if i < 8 { Held::Open } else { Held::Fist };
        let mut hands = [wrist_at(held, Vec2::new(620.0, 340.0))];
        let signs = outside.read_with_heads(&mut hands, &[head], f64::from(i) / 30.0);
        saw_fist |= on(&signs, Gesture::Fist);
    }
    assert!(saw_fist);
    assert_eq!(outside.last_reject(), RejectReason::None);
}

#[test]
fn two_hundred_non_signing_people_through_hand_lead_stay_under_two_percent() {
    use crate::fake_people::{passes, Doing};
    const PEOPLE: u64 = 200;
    for doing in [
        Doing::Sits,
        Doing::HoldsHead,
        Doing::Talks,
        Doing::TakesSomething,
        Doing::Phones,
        Doing::WalksPast,
    ] {
        let mut counts = [0usize; 7];
        for person in 0..PEOPLE {
            let mut lead = HandLead::new();
            let mut seen = [false; 7];
            for (t, pose) in passes(doing, person) {
                let mut frame = [pose];
                for (i, r) in lead.read(&mut frame, t).into_iter().enumerate() {
                    let pen = r.gesture == Gesture::Pinch && lead.only_a_pen();
                    if r.value >= 0.5 && !pen {
                        seen[i] = true;
                    }
                }
            }
            for (c, hit) in counts.iter_mut().zip(seen) {
                *c += usize::from(hit);
            }
        }
        assert!(
            counts.iter().all(|&n| n <= 4),
            "{doing:?} through HandLead: {counts:?} of {PEOPLE}"
        );
    }
}

#[test]
fn two_hundred_meant_signs_through_hand_lead_read_ninety_five_percent() {
    use crate::fake_people::means;
    const PEOPLE: u64 = 200;
    for gesture in [
        Gesture::OpenPalm,
        Gesture::Fist,
        Gesture::ThumbsUp,
        Gesture::Point,
        Gesture::SwipeLeft,
        Gesture::SwipeRight,
    ] {
        let mut read = 0usize;
        for person in 0..PEOPLE {
            let mut lead = HandLead::new();
            let mut hit = false;
            for (t, pose) in means(gesture, person, 1.0) {
                let mut frame = [pose];
                if lead
                    .read(&mut frame, t)
                    .iter()
                    .any(|r| r.gesture == gesture && r.value >= 0.5)
                {
                    hit = true;
                }
            }
            read += usize::from(hit);
        }
        assert!(read >= 190, "{gesture:?} through HandLead: {read}/{PEOPLE}");
    }
}
