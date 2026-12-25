#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::geom::Vec2;
use lumap_vision::fake_hand::{hand, Held};

fn report(now: Instant, palm: Option<f64>) -> Seen {
    let at = Vec2::new(320.0, 180.0);
    Seen {
        hands: palm
            .map(|palm| hand(Held::Open, at, palm, 1))
            .into_iter()
            .collect(),
        size: (640, 360),
        at: Some(now),
        changed: Some(now),
        ..Seen::default()
    }
}

#[test]
fn every_state_of_the_camera_is_told_apart() {
    let now = Instant::now();
    let sight = |seen: &Seen| HandSight::of(seen, now, Duration::ZERO);
    assert_eq!(sight(&Seen::default()), HandSight::Starting);
    assert_eq!(sight(&report(now, None)), HandSight::NoHand);
    // A fortieth of the picture's 640 pixels is 16.
    let far = HandSight::Far {
        palm: 15,
        needs: 16,
    };
    assert_eq!(sight(&report(now, Some(15.5))), far);
    assert!(far.words().contains("15 pixels") && far.words().contains("needs 16"));
    assert_eq!(sight(&report(now, Some(17.0))), HandSight::Seen);
    // One that is there and cannot be read is told of as well.
    let mut glimpsed = report(now, None);
    glimpsed.glimpse = Some(9.5);
    let far = HandSight::Far { palm: 9, needs: 16 };
    assert_eq!(sight(&glimpsed), far);
    glimpsed.glimpse = Some(30.0);
    assert_eq!(sight(&glimpsed), HandSight::NoHand);
    // A dim room, where no hand is found.
    glimpsed.look.level = 15.0;
    assert_eq!(sight(&glimpsed), HandSight::Dark);
    glimpsed.look.level = 60.0;
    assert_eq!(sight(&glimpsed), HandSight::NoHand);
    let mut dark = report(now, None);
    dark.cannot_see = true;
    assert_eq!(sight(&dark), HandSight::Dark);
    let later = now + Duration::from_secs(2);
    let stopped = HandSight::of(&report(now, Some(40.0)), later, Duration::ZERO);
    assert_eq!(stopped, HandSight::Stopped);
    // A camera that is always a second late has not stopped.
    let late = HandSight::of(&report(now, Some(40.0)), later, Duration::from_secs(1));
    assert_eq!(late, HandSight::Seen);
}

#[test]
fn a_dark_room_is_told_of_only_when_nothing_else_is_in_the_way() {
    let slow = HandSight::Seen.in_light(true);
    assert_eq!(slow, HandSight::OnlySlow);
    assert_eq!(slow.good(), 1);
    assert!(slow.words().contains("move slowly"));
    assert_eq!(HandSight::Seen.in_light(false), HandSight::Seen);
    assert_eq!(HandSight::NoMap.in_light(true), HandSight::NoMap);
}

#[test]
fn a_camera_is_late_from_four_tenths_of_a_second() {
    let now = Instant::now();
    let behind = |ms: u64| {
        let mut seen = report(now, Some(40.0));
        seen.taken = Some(now);
        seen.at = Some(now + Duration::from_millis(ms));
        seen.delay_known = true;
        late(&seen)
    };
    assert_eq!(behind(300), None);
    assert!((behind(1500).unwrap() - 1.5).abs() < 1e-9);
    let told = HandSight::Seen.and(OnTheWall::Placed, behind(1540));
    assert_eq!(told, HandSight::Late(15));
    assert!(told.words().contains("the camera is 1.5 seconds late"));
}

#[test]
fn a_seen_hand_is_told_of_with_what_is_most_in_its_way() {
    let and = |wall| HandSight::Seen.and(wall, Some(0.8));
    assert_eq!(and(OnTheWall::NoMap), HandSight::NoMap);
    assert_eq!(and(OnTheWall::Moved), HandSight::Moved);
    assert_eq!(and(OnTheWall::Outside), HandSight::OffTheWall);
    assert_eq!(and(OnTheWall::Placed), HandSight::Late(8));
    assert_eq!(and(OnTheWall::NotAsked), HandSight::Late(8));
    assert_eq!(
        HandSight::Seen.and(OnTheWall::Placed, None),
        HandSight::Seen
    );
    // No hand is no hand, wherever it would be.
    let none = HandSight::NoHand.and(OnTheWall::NoMap, Some(0.8));
    assert_eq!(none, HandSight::NoHand);
}

#[test]
fn every_state_that_can_be_mended_says_how() {
    for (sight, what_to_do) in [
        (HandSight::Off, "Turn on Follow hands"),
        (HandSight::NoCamera, "Plug one in"),
        (HandSight::Stopped, "check the cable"),
        (HandSight::Dark, "Turn on a light"),
        (HandSight::NoHand, "Hold one hand up"),
        (HandSight::Far { palm: 9, needs: 16 }, "Come closer"),
        (HandSight::NoMap, "scan the room"),
        (HandSight::Moved, "scan again"),
        (HandSight::OffTheWall, "Move it there"),
        (HandSight::Late(12), "Move slowly"),
    ] {
        assert!(sight.words().contains(what_to_do), "{sight:?}");
        assert!(!sight.short().is_empty());
    }
    let missing = HandSight::Missing("The models are gone.".into());
    assert_eq!(
        missing.words(),
        "Hands cannot be followed here. The models are gone."
    );
}
