#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::geom::Vec2;
use lumap_vision::fake_hand::{hand, Held as Shape};
use lumap_vision::gestures::GestureClassifier;

/// Tells `line` of `sight` at `ms` milliseconds after `start`.
fn at(line: &mut SteadyLine, start: Instant, ms: u64, sight: HandSight) -> HandSight {
    line.tell(sight, start + Duration::from_millis(ms))
}

#[test]
fn a_hand_is_told_of_at_once_and_is_not_gone_with_one_look_away() {
    let start = Instant::now();
    let mut line = SteadyLine::default();
    assert_eq!(
        at(&mut line, start, 0, HandSight::NoHand),
        HandSight::NoHand
    );
    assert_eq!(at(&mut line, start, 30, HandSight::Seen), HandSight::Seen);
    // Long seen, then missed for less than a second, twice.
    assert_eq!(at(&mut line, start, 5000, HandSight::Seen), HandSight::Seen);
    assert_eq!(
        at(&mut line, start, 5900, HandSight::NoHand),
        HandSight::Seen
    );
    assert_eq!(at(&mut line, start, 5950, HandSight::Seen), HandSight::Seen);
    assert_eq!(
        at(&mut line, start, 6900, HandSight::NoHand),
        HandSight::Seen
    );
    assert_eq!(
        at(&mut line, start, 6960, HandSight::NoHand),
        HandSight::NoHand
    );
}

#[test]
fn two_lines_that_change_places_do_not_flicker() {
    let start = Instant::now();
    let mut line = SteadyLine::default();
    let mut changes = 0;
    let mut before = at(&mut line, start, 0, HandSight::Dark);
    // Three seconds of a picture just at the edge of too dark, thirty times a second.
    for i in 1..90 {
        let sight = if i % 2 == 0 {
            HandSight::Dark
        } else {
            HandSight::NoHand
        };
        let told = at(&mut line, start, i * 33, sight);
        changes += usize::from(told != before);
        before = told;
    }
    assert!((1..=3).contains(&changes), "{changes}");
}

#[test]
fn the_switch_is_answered_at_once() {
    let start = Instant::now();
    let mut line = SteadyLine::default();
    at(&mut line, start, 0, HandSight::Seen);
    assert_eq!(at(&mut line, start, 10, HandSight::Off), HandSight::Off);
    assert_eq!(
        at(&mut line, start, 20, HandSight::Starting),
        HandSight::Starting
    );
}

#[test]
fn a_hand_keeps_its_number_when_the_other_one_goes() {
    let mut numbers = HandNumbers::default();
    numbers.keep(&[41, 57]);
    assert_eq!((numbers.of(41), numbers.of(57)), (Some(1), Some(2)));
    numbers.keep(&[57]);
    assert_eq!((numbers.of(41), numbers.of(57)), (None, Some(2)));
    numbers.keep(&[57, 60]);
    assert_eq!((numbers.of(57), numbers.of(60)), (Some(2), Some(1)));
    // A hand nobody follows has none.
    numbers.keep(&[0]);
    assert_eq!(numbers.of(0), None);
}

/// What the hands' own classifier makes of `shape` in the picture `i` of thirty a second.
fn see(
    signs: &mut GestureClassifier,
    watch: &mut SignWatch,
    i: u32,
    shape: Shape,
) -> Option<SignNow> {
    let t = f64::from(i) / 30.0;
    let mut hand = hand(shape, Vec2::new(300.0, 200.0), 40.0, 1);
    // Turning or closing the fingers keeps the middle of the palm in the same place.
    let middle = [0, 5, 9, 13, 17]
        .into_iter()
        .fold(Vec2::ZERO, |sum, k| sum + hand.landmarks[k])
        * 0.2;
    let by = Vec2::new(300.0, 230.0) - middle;
    hand.landmarks = hand.landmarks.map(|p| p + by);
    let readings = signs.update(Some(&hand), t);
    watch.take(&readings, true, t, Instant::now())
}

#[test]
fn each_drawn_sign_fills_up_and_is_ticked_when_it_counts() {
    for (shape, gesture) in [
        (Shape::Pinch, Gesture::Pinch),
        (Shape::Fist, Gesture::Fist),
        (Shape::ThumbsUp, Gesture::ThumbsUp),
        (Shape::Point, Gesture::Point),
    ] {
        let (mut signs, mut watch) = (GestureClassifier::new(), SignWatch::default());
        for i in 0..10 {
            let sign = see(&mut signs, &mut watch, i, Shape::Open);
            assert_eq!(sign, None, "a hand that is only open");
        }
        // Six pictures are a fifth of a second.
        let mut before = -1.0;
        for i in 10..16 {
            let sign = see(&mut signs, &mut watch, i, shape).unwrap();
            assert_eq!(sign.gesture, gesture);
            assert!(
                sign.hold > before && !sign.counts(),
                "{gesture:?}: {sign:?}"
            );
            before = sign.hold;
        }
        assert!(!watch.was_read(gesture));
        for i in 16..20 {
            see(&mut signs, &mut watch, i, shape);
        }
        assert!(watch.was_read(gesture), "{gesture:?}");
        assert_eq!(watch.how_many(), 1, "{gesture:?} and no other");
        watch.start_again();
        assert!(!watch.was_read(gesture));
    }
}

#[test]
fn a_closed_hand_that_opens_fills_up_too_and_takes_longer() {
    let (mut signs, mut watch) = (GestureClassifier::new(), SignWatch::default());
    let mut half = 0.0;
    for i in 0..25 {
        let shape = if i < 5 { Shape::Fist } else { Shape::Open };
        let sign = see(&mut signs, &mut watch, i, shape);
        if i == 11 {
            half = sign.unwrap().hold;
        }
    }
    assert!((0.3..0.7).contains(&half), "{half}");
    assert!(watch.was_read(Gesture::OpenPalm));
}

#[test]
fn a_swipe_is_shown_for_longer_than_its_one_picture() {
    let mut watch = SignWatch::default();
    let start = Instant::now();
    let swipe = [GestureReading {
        gesture: Gesture::SwipeLeft,
        value: 1.0,
    }];
    let told = watch.take(&swipe, true, 0.0, start).unwrap();
    assert!(told.counts() && watch.was_read(Gesture::SwipeLeft));
    let later = |ms| start + Duration::from_millis(ms);
    let still = watch.take(&[], true, 0.1, later(100)).unwrap();
    assert_eq!(still.gesture, Gesture::SwipeLeft);
    assert_eq!(watch.take(&[], true, 1.0, later(1000)), None);
    assert!(watch.was_read(Gesture::SwipeLeft));
}
