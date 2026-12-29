#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::fake_hand::{hand, Held};
use crate::fake_people::{draws, means, passes, Doing};

const HERE: Vec2 = Vec2::new(300.0, 200.0);

/// The hand held as `held` with its wrist at `at`: closing the fingers does not move it.
fn at(held: Held, wrist: Vec2, palm: f64) -> HandPose {
    let mut made = hand(held, HERE, palm, 1);
    let by = wrist - made.landmarks[0];
    made.landmarks = made.landmarks.map(|p| p + by);
    made
}

/// The same hand with its fingers pointing the other way in the picture.
fn upside_down(mut made: HandPose) -> HandPose {
    let wrist = made.landmarks[0];
    made.landmarks = made.landmarks.map(|p| wrist - (p - wrist));
    made
}

/// Reads the picture `i` of thirty a second.
fn see(c: &mut GestureClassifier, i: u32, pose: Option<Held>) -> Vec<GestureReading> {
    let pose = pose.map(|held| at(held, HERE, 40.0));
    c.update(pose.as_ref(), f64::from(i) / 30.0)
}

fn value(readings: &[GestureReading], gesture: Gesture) -> f64 {
    readings
        .iter()
        .find(|r| r.gesture == gesture)
        .unwrap()
        .value
}

/// A classifier that has seen an open hand in pictures 0 to 9, and `held` in 10 to 29.
fn holding(held: Held) -> GestureClassifier {
    let mut c = GestureClassifier::new();
    for i in 0..30 {
        see(&mut c, i, Some(if i < 10 { Held::Open } else { held }));
    }
    c
}

/// The gestures that counted, each once, in the pictures of one hand.
fn read(pictures: &[(f64, HandPose)]) -> Vec<Gesture> {
    let mut c = GestureClassifier::new();
    let mut counted = Vec::new();
    for (t, pose) in pictures {
        for r in c.update(Some(pose), *t) {
            // A pinch that only draws is no sign.
            let pen = r.gesture == Gesture::Pinch && c.only_a_pen();
            if r.value >= 0.5 && !pen && !counted.contains(&r.gesture) {
                counted.push(r.gesture);
            }
        }
    }
    counted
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

/// How many of `people` made each gesture, in the order of [`Gesture::ALL`], and last for how
/// many the pen drew.
fn made(doing: Doing, people: u64) -> [u32; 8] {
    let mut count = [0; 8];
    for person in 0..people {
        let pictures = passes(doing, person);
        let signs = read(&pictures);
        for (n, gesture) in count.iter_mut().zip(Gesture::ALL) {
            *n += u32::from(signs.contains(&gesture));
        }
        let mut c = GestureClassifier::new();
        let drew = pictures
            .iter()
            .any(|(t, pose)| value(&c.update(Some(pose), *t), Gesture::Pinch) >= 0.5);
        count[7] += u32::from(drew);
    }
    count
}

#[test]
fn people_who_mean_nothing_make_no_sign_and_draw_nothing() {
    // Two in a hundred at most, for each sign and for the pen.
    for doing in Doing::NOTHING {
        let count = made(doing, 300);
        assert!(count.iter().all(|n| *n <= 6), "{doing:?}: {count:?} of 300");
    }
}

#[test]
fn a_hand_that_rests_at_the_head_or_in_a_lap_is_never_an_open_hand() {
    for doing in [Doing::Sits, Doing::HoldsHead, Doing::Stands] {
        assert_eq!(made(doing, 300)[1], 0, "{doing:?}");
    }
}

#[test]
fn a_sign_that_is_meant_is_read_whoever_makes_it() {
    const PEOPLE: u64 = 200;
    // A grown-up's hand and a small child's.
    for size in [1.0, 0.6] {
        for gesture in Gesture::ALL {
            let right = (0..PEOPLE)
                .filter(|person| read(&means(gesture, *person, size)).contains(&gesture))
                .count();
            // A mapped pinch is held for a quarter of a second after it, by hands that shiver.
            let least = if gesture == Gesture::Pinch { 184 } else { 190 };
            assert!(right >= least, "{gesture:?}, {size}: {right} of {PEOPLE}");
        }
    }
}

#[test]
fn drawing_does_not_stutter() {
    let (mut together, mut drawn, mut broken) = (0, 0, 0);
    for person in 0..100 {
        let mut c = GestureClassifier::new();
        let mut line = false;
        for (t, pose, on) in draws(person) {
            let down = value(&c.update(Some(&pose), t), Gesture::Pinch) >= 0.5;
            together += usize::from(on);
            drawn += usize::from(on && down);
            broken += usize::from(on && line && !down);
            line = on && down;
        }
    }
    assert!(drawn * 100 >= together * 88, "{drawn} of {together}");
    assert!(broken <= 2, "{broken} lines broke");
}

#[test]
fn a_sign_counts_once_it_is_held_for_a_quarter_of_a_second() {
    let mut c = GestureClassifier::new();
    for i in 0..10 {
        see(&mut c, i, Some(Held::Open));
    }
    let mut before = 0.0;
    // Picture 16 is 0.233 s after the last open hand, and picture 17 is 0.267 s after it.
    for i in 10..17 {
        let v = value(&see(&mut c, i, Some(Held::Fist)), Gesture::Fist);
        assert!(v > before && v < 0.5, "picture {i}: {v}");
        before = v;
    }
    let v = value(&see(&mut c, 17, Some(Held::Fist)), Gesture::Fist);
    assert!(v >= 0.5, "{v}");
}

#[test]
fn an_open_hand_is_a_sign_when_it_was_closed_first_and_stays() {
    let mut c = GestureClassifier::new();
    for i in 0..40 {
        let v = value(&see(&mut c, i, Some(Held::Open)), Gesture::OpenPalm);
        assert_eq!(v, 0.0, "it was only ever open, picture {i}");
    }
    let lacks = Lacks::CloseFirst;
    let gesture = Gesture::OpenPalm;
    assert_eq!(c.almost(), Some(AlmostSign { gesture, lacks }));
    // Raised closed, and opened in picture 5: half a second later it counts.
    let mut c = GestureClassifier::new();
    for i in 0..30 {
        let held = if i < 5 { Held::Fist } else { Held::Open };
        let v = value(&see(&mut c, i, Some(held)), Gesture::OpenPalm);
        assert_eq!(v >= 0.5, i >= 19, "picture {i}: {v}");
    }
}

#[test]
fn a_fist_or_a_line_that_ends_is_no_open_hand() {
    for held in [Held::Fist, Held::Pinch] {
        let mut c = holding(held);
        for i in 30..70 {
            let told = see(&mut c, i, Some(Held::Open));
            assert!(value(&told, Gesture::OpenPalm) < 0.5, "{held:?} {i}");
        }
    }
}

#[test]
fn a_closed_hand_that_was_never_open_is_no_sign_and_says_so() {
    for (held, gesture) in [
        (Held::Fist, Gesture::Fist),
        (Held::Point, Gesture::Point),
        (Held::ThumbsUp, Gesture::ThumbsUp),
        (Held::Pinch, Gesture::Pinch),
    ] {
        let mut c = GestureClassifier::new();
        for i in 0..60 {
            let told = see(&mut c, i, Some(held));
            assert!(told.iter().all(|r| r.value == 0.0), "{held:?}: {told:?}");
        }
        let lacks = Lacks::OpenFirst;
        assert_eq!(c.almost(), Some(AlmostSign { gesture, lacks }));
        // It opens for a moment, and then it is one.
        for i in 60..90 {
            see(&mut c, i, Some(if i < 70 { Held::Open } else { held }));
        }
        assert_eq!(c.almost(), None);
        assert!(value(&see(&mut c, 90, Some(held)), gesture) >= 0.5);
    }
}

#[test]
fn a_hand_that_hangs_or_moves_or_shows_its_edge_makes_no_sign() {
    type Seen = fn(u32, HandPose) -> HandPose;
    let hanging: Seen = |_, pose| upside_down(pose);
    let moving: Seen = |i, mut pose| {
        let by = Vec2::new(0.0, f64::from(i) * 4.0);
        pose.landmarks = pose.landmarks.map(|p| p + by);
        pose
    };
    let edge: Seen = |i, mut pose| {
        // It turns as it closes.
        let thin = if i < 10 { 1.0 } else { 0.4 };
        pose.landmarks = pose
            .landmarks
            .map(|p| Vec2::new(HERE.x + (p.x - HERE.x) * thin, p.y));
        pose
    };
    for (seen, lacks) in [
        (hanging, Lacks::Raised),
        (moving, Lacks::Still),
        (edge, Lacks::Turned),
    ] {
        let mut c = GestureClassifier::new();
        for i in 0..30_u32 {
            let held = if i < 10 { Held::Open } else { Held::Fist };
            // The moving hand sets off once it has closed.
            let gone = if lacks == Lacks::Still {
                i.saturating_sub(9)
            } else {
                i
            };
            let pose = seen(gone, at(held, HERE, 40.0));
            let told = c.update(Some(&pose), f64::from(i) / 30.0);
            assert!(value(&told, Gesture::Fist) < 0.5, "{lacks:?} {i}");
        }
        assert_eq!(c.almost().unwrap().lacks, lacks);
    }
}

#[test]
fn a_false_fist_in_one_picture_is_none_and_ends_nothing() {
    let mut c = GestureClassifier::new();
    for i in 0..30 {
        see(&mut c, i, Some(if i < 5 { Held::Fist } else { Held::Open }));
    }
    let told = see(&mut c, 30, Some(Held::Fist));
    assert!(value(&told, Gesture::Fist) < 0.5);
    assert!(value(&told, Gesture::OpenPalm) >= 0.5);
    let told = see(&mut c, 31, Some(Held::Open));
    assert!(value(&told, Gesture::OpenPalm) >= 0.5);
    // The fist begins from the start again: 0.2 s of it are not enough.
    for i in 32..38 {
        let told = see(&mut c, i, Some(Held::Fist));
        assert!(value(&told, Gesture::Fist) < 0.5, "picture {i}");
    }
}

#[test]
fn one_missed_picture_ends_no_sign_however_slow_the_camera() {
    let mut c = GestureClassifier::new();
    let (open, fist) = (at(Held::Open, HERE, 40.0), at(Held::Fist, HERE, 40.0));
    for i in 0..5 {
        c.update(Some(&open), f64::from(i) * 0.2);
    }
    for i in 5..8 {
        c.update(Some(&fist), f64::from(i) * 0.2);
    }
    // Five pictures a second, and the one at 1.6 s misses the hand.
    let told = c.update(None, 1.6);
    assert!(value(&told, Gesture::Fist) >= 0.5);
    let told = c.update(Some(&fist), 1.8);
    assert!(value(&told, Gesture::Fist) >= 0.5);
    // Two in a row: the hand is gone.
    c.update(None, 2.0);
    let told = c.update(None, 2.2);
    assert!(told.iter().all(|r| r.value == 0.0), "{told:?}");
}

#[test]
fn a_pinch_draws_at_once_and_outlives_one_picture_without_it() {
    let mut c = GestureClassifier::new();
    for i in 0..10 {
        see(&mut c, i, Some(Held::Open));
    }
    let told = see(&mut c, 10, Some(Held::Pinch));
    assert!(value(&told, Gesture::Pinch) >= 0.5);
    assert!(!c.only_a_pen());
    for (i, held) in [(11, None), (12, Some(Held::Pinch)), (13, Some(Held::Open))] {
        let told = see(&mut c, i, held);
        assert!(value(&told, Gesture::Pinch) >= 0.5, "picture {i}");
    }
    // Open for 0.167 s: let go.
    for i in 14..19 {
        see(&mut c, i, Some(Held::Open));
    }
    let told = see(&mut c, 19, Some(Held::Open));
    assert!(value(&told, Gesture::Pinch) < 0.5);
}

#[test]
fn a_hand_that_never_stops_draws_from_its_second_pinch_and_makes_no_sign() {
    let mut c = GestureClassifier::new();
    // Three palms a second: a hand that reaches for something, or one in a hurry to draw.
    let mut at_picture = |i: u32| {
        let pinches = (12..18).contains(&i) || i >= 24;
        let held = if pinches { Held::Pinch } else { Held::Open };
        let pose = at(held, HERE + Vec2::new(0.0, f64::from(i) * 4.0), 40.0);
        let told = c.update(Some(&pose), f64::from(i) / 30.0);
        (value(&told, Gesture::Pinch) >= 0.5, c.only_a_pen())
    };
    for i in 0..24 {
        assert_eq!(at_picture(i), (false, false), "picture {i}");
    }
    for i in 24..30 {
        assert_eq!(at_picture(i), (true, true), "picture {i}");
    }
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

/// The swipes told, left and right, of an open hand whose wrist is at `x(t)` palms.
fn swiped(x: impl Fn(f64) -> f64) -> (u32, u32) {
    let mut c = GestureClassifier::new();
    let (mut left, mut right) = (0, 0);
    for i in 0..45 {
        let t = f64::from(i) / 30.0;
        let pose = at(Held::Open, Vec2::new(300.0 + 40.0 * x(t), 200.0), 40.0);
        let told = c.update(Some(&pose), t);
        left += u32::from(value(&told, Gesture::SwipeLeft) >= 0.5);
        right += u32::from(value(&told, Gesture::SwipeRight) >= 0.5);
    }
    (left, right)
}

#[test]
fn a_swipe_has_a_beginning_a_way_and_an_end() {
    let going = |from: f64, long: f64| move |t: f64| ((t - from) / long).clamp(0.0, 1.0);
    // Three palms in a fifth of a second, after half a second of rest.
    assert_eq!(swiped(|t| 3.0 * going(0.5, 0.2)(t)), (0, 1));
    assert_eq!(swiped(|t| -3.0 * going(0.5, 0.2)(t)), (1, 0));
    // The hand comes back as quickly: still one.
    let back = |t: f64| 3.0 * (going(0.5, 0.2)(t) - going(0.9, 0.2)(t));
    assert_eq!(swiped(back), (0, 1));
    // It comes in moving, it never stops, it is slow, or it is short.
    assert_eq!(swiped(|t| 3.0 * going(-0.1, 0.3)(t)), (0, 0));
    assert_eq!(swiped(|t| 15.0 * (t - 0.5).max(0.0)), (0, 0));
    assert_eq!(swiped(|t| 3.0 * going(0.5, 0.8)(t)), (0, 0));
    assert_eq!(swiped(going(0.5, 0.1)), (0, 0));
}

#[test]
fn a_noisy_full_room_with_swaps_drops_and_non_finite_times_stays_quiet() {
    // Regression test for a crowded room: non-signing people with dropped frames (every 10th
    // picture missing), occasional tracker ID swaps across gaps, and injected non-finite times.
    for doing in Doing::NOTHING {
        let mut false_counts = [0u32; 7];
        for person in 0..300u64 {
            let pictures = passes(doing, person);
            let mut c = GestureClassifier::new();
            let mut counted = Vec::new();
            for (idx, (t, mut pose)) in pictures.into_iter().enumerate() {
                if idx % 10 == 5 {
                    let _ = c.update(None, t);
                    continue;
                }
                if idx % 23 == 0 {
                    pose.track = pose.track.wrapping_add(1);
                }
                let time = if idx % 31 == 0 { f64::NAN } else { t };
                for r in c.update(Some(&pose), time) {
                    let pen = r.gesture == Gesture::Pinch && c.only_a_pen();
                    if r.value >= 0.5 && !pen && !counted.contains(&r.gesture) {
                        counted.push(r.gesture);
                    }
                }
            }
            for (n, gesture) in false_counts.iter_mut().zip(Gesture::ALL) {
                *n += u32::from(counted.contains(&gesture));
            }
        }
        assert!(
            false_counts.iter().all(|n| *n <= 6),
            "{doing:?} noisy full-room false signs: {false_counts:?} of 300"
        );
    }
}

#[test]
fn low_confidence_and_non_finite_times_never_start_or_poison_a_sign() {
    let mut c = GestureClassifier::new();
    for i in 0..30 {
        let mut pose = at(if i < 10 { Held::Open } else { Held::Fist }, HERE, 40.0);
        pose.score = MIN_HAND_SCORE - 0.05;
        let told = c.update(Some(&pose), f64::from(i) / 30.0);
        assert!(
            told.iter().all(|r| r.value == 0.0),
            "low score fired at {i}: {told:?}"
        );
    }
    // A sustained low-score hand after a valid sign eventually releases it.
    let mut c = holding(Held::Fist);
    let mut low = at(Held::Fist, HERE, 40.0);
    low.score = 0.4;
    let first_low = c.update(Some(&low), 1.0);
    assert!(value(&first_low, Gesture::Fist) >= 0.5);
    let later_low = c.update(Some(&low), 1.2);
    assert!(later_low.iter().all(|r| r.value == 0.0), "{later_low:?}");

    // A non-finite timestamp neither triggers a sign nor poisons subsequent frames.
    let mut c = GestureClassifier::new();
    for i in 0..10 {
        see(&mut c, i, Some(Held::Open));
    }
    let nan_out = c.update(Some(&at(Held::Fist, HERE, 40.0)), f64::NAN);
    assert!(nan_out.iter().all(|r| r.value == 0.0));
    let mut saw_fist = false;
    for i in 10..24 {
        let told = see(&mut c, i, Some(Held::Fist));
        saw_fist |= value(&told, Gesture::Fist) >= 0.5;
    }
    assert!(saw_fist, "NaN timestamp must not poison GestureClassifier");
}
