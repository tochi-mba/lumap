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
    assert_eq!(sight(&report(now, Some(15.0))), HandSight::Far);
    assert_eq!(sight(&report(now, Some(17.0))), HandSight::Seen);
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
    assert!(late_words(1.5).starts_with("The camera is 1.5 seconds late"));
}

#[test]
fn every_state_that_can_be_mended_says_how() {
    for (sight, what_to_do) in [
        (HandSight::Off, "Turn on Follow hands"),
        (HandSight::NoCamera, "Plug one in"),
        (HandSight::Stopped, "check the cable"),
        (HandSight::Dark, "Turn on a light"),
        (HandSight::NoHand, "Hold one hand up"),
        (HandSight::Far, "Come closer"),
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
