#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::fake_hand::{hand, Held};

/// A palm of 40 pixels, followed by a camera that sends thirty pictures a second.
const PALM: f64 = 40.0;

fn moment(picture: f64, delay: Option<f64>) -> Moment {
    Moment {
        picture,
        delay,
        age: delay.unwrap_or(0.0),
    }
}

/// Where the pointer is after each picture of a hand that goes through `xs`.
fn follow(xs: &[f64], delay: Option<f64>) -> Vec<f64> {
    let mut pointer = Pointer::new();
    xs.iter()
        .enumerate()
        .map(|(i, x)| {
            let pose = hand(Held::Pinch, Vec2::new(*x, 100.0), PALM, 1);
            let place = pointer.read(&[pose], moment(i as f64 / 30.0, delay));
            place.unwrap().at.x
        })
        .collect()
}

/// A hand that rests at 100, goes to 260 in 0.3 s the way an arm does, and rests there.
fn stroke() -> Vec<f64> {
    let mut xs = vec![100.0; 10];
    xs.extend((1..=9).map(|k| {
        let s = f64::from(k) / 9.0;
        100.0 + 160.0 * s * s * s * (10.0 - 15.0 * s + 6.0 * s * s)
    }));
    xs.extend([260.0; 5]);
    xs
}

#[test]
fn a_shaking_hand_that_is_held_still_gives_a_still_pen() {
    // Four pixels from side to side in the picture, a tenth of the palm.
    let xs: Vec<f64> = (0..60)
        .map(|i| if i % 2 == 0 { 318.0 } else { 322.0 })
        .collect();
    let seen = follow(&xs, Some(0.1));
    for x in &seen[10..] {
        assert!((319.4..320.6).contains(x), "{x}");
    }
}

#[test]
fn a_quick_stroke_reaches_its_end_and_hardly_passes_it() {
    let seen = follow(&stroke(), Some(0.1));
    let stopped = seen[18];
    assert!((257.0..262.0).contains(&stopped), "{stopped}");
    let furthest = seen.iter().copied().fold(0.0, f64::max);
    assert!(furthest < 266.0, "{furthest}");
    // A camera whose delay nobody knows is not looked ahead for, and gets there all the same.
    let seen = follow(&stroke(), None);
    assert!((257.0..=260.0).contains(&seen[18]), "{}", seen[18]);
    assert!(seen.iter().all(|x| *x <= 260.0));
}

#[test]
fn it_looks_ahead_a_tenth_of_a_second_and_not_for_a_late_camera() {
    // 320 pixels a second: at 260 in the last picture, and at 292 now.
    let xs: Vec<f64> = (0..16)
        .map(|i| 100.0 + f64::from(i) * 320.0 / 30.0)
        .collect();
    let quick = *follow(&xs, Some(0.1)).last().unwrap();
    assert!((270.0..292.0).contains(&quick), "{quick}");
    for delay in [Some(0.41), Some(1.5), None] {
        let late = *follow(&xs, delay).last().unwrap();
        assert!((250.0..260.0).contains(&late), "{delay:?}: {late}");
    }
}

#[test]
fn a_missed_picture_leaves_it_where_it_was_and_two_tenths_of_a_second_end_it() {
    let mut pointer = Pointer::new();
    let pose = hand(Held::Pinch, Vec2::new(200.0, 100.0), PALM, 1);
    let first = pointer.read(&[pose], moment(1.0, None)).unwrap();
    assert!(first.seen);
    let missed = pointer.read(&[], moment(1.1, None)).unwrap();
    assert_eq!(missed.at, first.at);
    assert!(!missed.seen);
    let again = pointer.read(&[pose], moment(1.2, None)).unwrap();
    assert!(again.seen && again.at.distance(first.at) < 1e-9);
    assert!(pointer.read(&[], moment(1.3, None)).is_some());
    assert!(pointer.read(&[], moment(1.5, None)).is_none());
}

#[test]
fn a_carried_hand_stays_where_it_was_seen_and_then_goes_at_once() {
    let mut pointer = Pointer::new();
    let mut pose = hand(Held::Pinch, Vec2::new(200.0, 100.0), PALM, 7);
    pose.carried = true;
    assert!(pointer.read(&[pose], moment(0.9, None)).is_none(), "new");
    pose.carried = false;
    pointer.read(&[pose], moment(1.0, None));
    pose.carried = true;
    for picture in [1.1, 1.2, 1.3] {
        let place = pointer.read(&[pose], moment(picture, None)).unwrap();
        assert!(!place.seen && place.at.distance(Vec2::new(200.0, 100.0)) < 1e-9);
    }
    assert!(pointer.read(&[], moment(1.36, None)).is_none());
}

#[test]
fn another_hand_starts_where_it_is() {
    let mut pointer = Pointer::new();
    let first = hand(Held::Pinch, Vec2::new(200.0, 100.0), PALM, 1);
    pointer.read(&[first], moment(1.0, None));
    let other = hand(Held::Pinch, Vec2::new(240.0, 100.0), PALM, 2);
    let place = pointer.read(&[other], moment(1.03, None)).unwrap();
    assert!(place.at.distance(Vec2::new(240.0, 100.0)) < 1e-9);
}
