#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::fake_hand::{hand, Held};

const HERE: Vec2 = Vec2::new(300.0, 200.0);

/// Reads the picture `i` of thirty a second.
fn see(c: &mut GestureClassifier, i: u32, pose: Option<Held>) -> Vec<GestureReading> {
    let pose = pose.map(|held| hand(held, HERE, 40.0, 1));
    c.update(pose.as_ref(), f64::from(i) / 30.0)
}

fn value(readings: &[GestureReading], gesture: Gesture) -> f64 {
    readings
        .iter()
        .find(|r| r.gesture == gesture)
        .unwrap()
        .value
}

/// A classifier that has seen `held` in pictures 0 to 29.
fn holding(held: Held) -> GestureClassifier {
    let mut c = GestureClassifier::new();
    for i in 0..30 {
        see(&mut c, i, Some(held));
    }
    c
}

#[test]
fn the_fake_hand_is_as_large_as_it_says() {
    for held in [
        Held::Open,
        Held::Fist,
        Held::Pinch,
        Held::ThumbsUp,
        Held::Point,
    ] {
        let made = hand(held, HERE, 40.0, 1);
        assert!((palm_size(&made).unwrap() - 40.0).abs() < 1e-9);
        assert!(pinch_point(&made).distance(HERE) < 1e-9);
        assert_eq!(still_pinching(&made), held == Held::Pinch);
    }
}

#[test]
fn a_sign_counts_once_it_is_held_for_a_moment() {
    let mut c = GestureClassifier::new();
    // Picture 5 is 0.167 s after the first and picture 6 is 0.2 s after it.
    for i in 0..6 {
        let v = value(&see(&mut c, i, Some(Held::Fist)), Gesture::Fist);
        assert!(v < 0.5, "picture {i}: {v}");
    }
    let v = value(&see(&mut c, 6, Some(Held::Fist)), Gesture::Fist);
    assert!(v >= 0.5, "{v}");
}

#[test]
fn a_false_fist_in_one_picture_is_none_and_ends_nothing() {
    let mut c = holding(Held::Open);
    let told = see(&mut c, 30, Some(Held::Fist));
    assert!(value(&told, Gesture::Fist) < 0.5);
    assert!(value(&told, Gesture::OpenPalm) >= 0.5);
    let told = see(&mut c, 31, Some(Held::Open));
    assert!(value(&told, Gesture::OpenPalm) >= 0.5);
    // The fist begins from the start again: 0.167 s of it are not enough.
    for i in 32..38 {
        let told = see(&mut c, i, Some(Held::Fist));
        assert!(value(&told, Gesture::Fist) < 0.5, "picture {i}");
    }
}

#[test]
fn one_missed_picture_ends_no_sign_however_slow_the_camera() {
    let mut c = GestureClassifier::new();
    let fist = hand(Held::Fist, HERE, 40.0, 1);
    for i in 0..5 {
        c.update(Some(&fist), f64::from(i) * 0.2);
    }
    // Five pictures a second, and the one at 1.0 s misses the hand.
    let told = c.update(None, 1.0);
    assert!(value(&told, Gesture::Fist) >= 0.5);
    let told = c.update(Some(&fist), 1.2);
    assert!(value(&told, Gesture::Fist) >= 0.5);
    // Two in a row: the hand is gone.
    c.update(None, 1.4);
    let told = c.update(None, 1.6);
    assert!(told.iter().all(|r| r.value == 0.0), "{told:?}");
}

#[test]
fn a_pinch_counts_at_once_and_outlives_one_picture_without_it() {
    let mut c = GestureClassifier::new();
    let told = see(&mut c, 0, Some(Held::Pinch));
    assert!(value(&told, Gesture::Pinch) >= 0.5);
    for (i, held) in [(1, None), (2, Some(Held::Pinch)), (3, Some(Held::Open))] {
        let told = see(&mut c, i, held);
        assert!(value(&told, Gesture::Pinch) >= 0.5, "picture {i}");
    }
    // Open for 0.167 s: let go.
    for i in 4..9 {
        see(&mut c, i, Some(Held::Open));
    }
    let told = see(&mut c, 9, Some(Held::Open));
    assert!(value(&told, Gesture::Pinch) < 0.5);
}

#[test]
fn a_carried_hand_keeps_its_sign_and_starts_none() {
    let mut c = holding(Held::Fist);
    let mut carried = hand(Held::Pinch, HERE, 40.0, 1);
    carried.carried = true;
    for i in 30..40 {
        let told = c.update(Some(&carried), f64::from(i) / 30.0);
        assert!(value(&told, Gesture::Fist) >= 0.5, "picture {i}");
        assert!(value(&told, Gesture::Pinch) < 0.5, "picture {i}");
    }
    // Given up by the tracker: it was waited for long enough already.
    let told = see(&mut c, 40, None);
    assert!(told.iter().all(|r| r.value == 0.0), "{told:?}");

    let mut fresh = GestureClassifier::new();
    let told = fresh.update(Some(&carried), 0.0);
    assert!(told.iter().all(|r| r.value == 0.0), "{told:?}");
}

#[test]
fn another_hand_does_not_go_on_with_the_sign_of_the_first() {
    let mut c = holding(Held::Fist);
    let other = hand(Held::Fist, HERE, 40.0, 2);
    let told = c.update(Some(&other), 1.0);
    assert!(value(&told, Gesture::Fist) < 0.5);
}

#[test]
fn a_swipe_is_told_once_the_way_the_picture_has_it() {
    let mut c = GestureClassifier::new();
    let (mut left, mut right) = (0, 0);
    // Two palms to the right in a fifth of a second.
    for i in 0..12 {
        let x = 300.0 + 80.0 * (f64::from(i.min(6)) / 6.0);
        let pose = hand(Held::Open, Vec2::new(x, 200.0), 40.0, 1);
        let told = c.update(Some(&pose), f64::from(i) / 30.0);
        left += u32::from(value(&told, Gesture::SwipeLeft) >= 0.5);
        right += u32::from(value(&told, Gesture::SwipeRight) >= 0.5);
    }
    assert_eq!((left, right), (0, 1));
}
