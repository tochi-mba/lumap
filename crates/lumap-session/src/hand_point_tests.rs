#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_vision::fake_hand::{hand, Held};
use std::time::Duration;

fn seen(picture: f64, held: Option<Held>, pinch: f64) -> Seen {
    Seen {
        hands: held
            .map(|h| hand(h, Vec2::new(320.0, 180.0), 40.0, 3))
            .into_iter()
            .collect(),
        gestures: vec![GestureReading {
            gesture: Gesture::Pinch,
            value: pinch,
        }],
        size: (640, 360),
        taken_secs: Some(picture),
        ..Seen::default()
    }
}

#[test]
fn a_pinch_draws_waits_over_a_missed_picture_and_ends() {
    let mut pointer = HandPointer::default();
    let now = Instant::now();
    let mut pen = |picture: f64, held: Option<Held>, pinch: f64| {
        pointer
            .read(&seen(picture, held, pinch), now)
            .map(|f| f.pen)
    };
    assert_eq!(pen(1.0, Some(Held::Pinch), 1.0), Some(Pen::Down));
    assert_eq!(pen(1.1, None, 1.0), Some(Pen::Held));
    // The reading goes on for a moment after the fingers part, and nothing is drawn then.
    assert_eq!(pen(1.2, Some(Held::Open), 1.0), Some(Pen::Held));
    assert_eq!(pen(1.3, Some(Held::Pinch), 1.0), Some(Pen::Down));
    assert_eq!(pen(1.4, Some(Held::Open), 0.0), Some(Pen::Up));
    assert_eq!(pen(1.5, None, 0.0), Some(Pen::Up));
    assert_eq!(pen(1.7, None, 0.0), None);
}

#[test]
fn a_carried_hand_holds_and_never_starts() {
    let mut pointer = HandPointer::default();
    let now = Instant::now();
    pointer.read(&seen(1.0, Some(Held::Pinch), 1.0), now);
    let mut carried = seen(1.1, Some(Held::Pinch), 1.0);
    carried.hands[0].carried = true;
    let held = pointer.read(&carried, now).unwrap();
    assert_eq!((held.pen, held.hand), (Pen::Held, 3));
    assert_eq!(HandPointer::default().read(&carried, now), None);
}

#[test]
fn the_delay_is_known_only_when_somebody_measured_it() {
    let taken = Instant::now();
    let mut report = Seen {
        at: Some(taken + Duration::from_millis(700)),
        taken: Some(taken),
        ..Seen::default()
    };
    assert_eq!(delay(&report), None);
    report.delay_known = true;
    assert!((delay(&report).unwrap() - 0.7).abs() < 1e-9);
}

#[test]
fn a_camera_that_faces_somebody_has_their_swipes_the_other_way_round() {
    let told = |gesture| GestureReading {
        gesture,
        value: 1.0,
    };
    let readings = [told(Gesture::SwipeLeft), told(Gesture::Fist)];
    let theirs = meant(&readings, true);
    assert_eq!(reading(&theirs, Gesture::SwipeRight), 1.0);
    assert_eq!(reading(&theirs, Gesture::SwipeLeft), 0.0);
    assert_eq!(reading(&theirs, Gesture::Fist), 1.0);
    let from_behind = meant(&readings, false);
    assert_eq!(reading(&from_behind, Gesture::SwipeLeft), 1.0);
}
