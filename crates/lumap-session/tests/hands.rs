//! The hand models lumap ships, run on a picture of a hand: the fingertips must come back where
//! they are in the picture.
//!
//! The hand is drawn (balls rolled along bones, lit from the upper left), so nobody's hand and
//! nobody's licence is in it, and where its fingertips are is known. The models are not in the
//! repository: `installer/fetch-models.ps1 -Destination models` gets them. Without them this
//! says so and passes, unless `LUMAP_REQUIRE_MODELS` is set, as it is on CI's Linux runner.
#![cfg(feature = "hands")]
// Without the models the tests say why they were skipped.
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use lumap_core::geom::Vec2;
use lumap_vision::gestures::HandPose;
use lumap_vision::hand_track::Follower;
use lumap_vision::hands::HandTracker;
use lumap_vision::Rgba;
use std::path::PathBuf;

/// The tips of the thumb, index, middle, ring and little finger in the drawn picture, and where
/// `MediaPipe` counts them among its 21 points.
const TIPS: [(usize, f64, f64); 5] = [
    (4, 214.2, 190.0),
    (8, 265.95, 104.9),
    (12, 308.5, 84.2),
    (16, 349.9, 100.3),
    (20, 389.0, 137.1),
];
/// How far off a fingertip may be, as a share of the picture's width.
const CLOSE: f64 = 0.02;

/// The models, or `None` with the reason printed.
fn tracker() -> Option<HandTracker> {
    let dir = std::env::var_os("LUMAP_TEST_MODELS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models"),
        PathBuf::from,
    );
    match HandTracker::load(&dir) {
        Ok(t) => Some(t),
        Err(e) => {
            assert!(
                std::env::var_os("LUMAP_REQUIRE_MODELS").is_none_or(|v| v.is_empty()),
                "LUMAP_REQUIRE_MODELS is set but the hand models do not load: {e}"
            );
            eprintln!("skipped: the hand models do not load ({e}); see installer/fetch-models.ps1");
            None
        }
    }
}

fn drawn() -> Rgba {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/assets/drawn-hand.png");
    let image = image::open(path).unwrap().into_rgba8();
    Rgba {
        width: image.width(),
        height: image.height(),
        data: image.into_raw(),
    }
}

/// Finds the one hand in `picture` and checks its fingertips, `place` saying where a point of
/// the drawn picture is in this one.
fn check(tracker: &mut HandTracker, picture: &Rgba, what: &str, place: impl Fn(Vec2) -> Vec2) {
    check_hands(&tracker.track(picture), picture, what, place);
}

/// The same for the `hands` found in `picture`.
fn check_hands(hands: &[HandPose], picture: &Rgba, what: &str, place: impl Fn(Vec2) -> Vec2) {
    assert_eq!(hands.len(), 1, "{what}: {hands:?}");
    assert!(hands[0].score > 0.8, "{what}: {}", hands[0].score);
    let wide = f64::from(picture.width.max(picture.height));
    for (i, x, y) in TIPS {
        let off = hands[0].landmarks[i] - place(Vec2::new(x, y));
        let off = off.x.hypot(off.y) / wide;
        assert!(
            off < CLOSE,
            "{what}: point {i} is {:.1} % of the picture off",
            off * 100.0
        );
    }
}

#[test]
fn the_fingertips_of_a_hand_are_where_they_are_in_the_picture() {
    let Some(mut tracker) = tracker() else {
        return;
    };
    let picture = drawn();
    let (w, h) = (picture.width, picture.height);
    check(&mut tracker, &picture, "upright", |p| p);

    // A quarter turn: a tall picture, the fingers pointing right.
    let turned = Rgba::from_fn(h, w, |x, y| picture.get(y, h - 1 - x));
    check(&mut tracker, &turned, "on its side", |p| {
        Vec2::new(f64::from(h) - p.y, p.x)
    });

    // Small and to one side, as a hand across a room is.
    let small = Rgba::from_fn(w, h, |x, y| {
        let (x, y) = ((i64::from(x) - 330) * 2, (i64::from(y) - 60) * 2);
        if (0..i64::from(w)).contains(&x) && (0..i64::from(h)).contains(&y) {
            picture.get(x as u32, y as u32)
        } else {
            [34, 36, 41, 255]
        }
    });
    check(&mut tracker, &small, "small", |p| {
        Vec2::new(p.x / 2.0 + 330.0, p.y / 2.0 + 60.0)
    });
}

#[test]
fn a_hand_is_followed_without_being_looked_for_again() {
    let Some(tracker) = tracker() else {
        return;
    };
    let mut follower = Follower::new();
    let picture = drawn();
    let first = tracker.follow(&mut follower, &picture, &picture, &[], 0.0);
    check_hands(&first, &picture, "found", |p| p);
    // It moves on, and the picture new hands are looked for in is black: the projector's own
    // light covers everything. The hand is read in the camera's picture all the same.
    let black = Rgba::from_fn(picture.width, picture.height, |_, _| [0, 0, 0, 255]);
    for k in 1..=3u32 {
        let by = 12 * k;
        let moved = Rgba::from_fn(picture.width, picture.height, |x, y| {
            if x < by {
                [34, 36, 41, 255]
            } else {
                picture.get(x - by, y)
            }
        });
        let seen = tracker.follow(&mut follower, &moved, &black, &[], f64::from(k) / 15.0);
        check_hands(&seen, &moved, "followed", |p| {
            Vec2::new(p.x + f64::from(by), p.y)
        });
        assert_eq!((seen[0].track, seen[0].carried), (first[0].track, false));
    }
}

#[test]
fn a_hand_across_the_room_is_found_within_a_few_pictures() {
    let Some(tracker) = tracker() else {
        return;
    };
    // A hand a hundred pixels tall in a large picture, about two metres from a webcam.
    let hand = drawn();
    let room = Rgba::from_fn(1280, 720, |x, y| {
        let (x, y) = ((i64::from(x) - 900) * 2, (i64::from(y) - 100) * 2);
        if (0..i64::from(hand.width)).contains(&x) && (0..i64::from(hand.height)).contains(&y) {
            hand.get(x as u32, y as u32)
        } else {
            [34, 36, 41, 255]
        }
    });
    let mut follower = Follower::new();
    let mut seen = Vec::new();
    for k in 0..4u32 {
        seen = tracker.follow(&mut follower, &room, &room, &[], f64::from(k) / 15.0);
    }
    check_hands(&seen, &room, "across the room", |p| {
        Vec2::new(p.x / 2.0 + 900.0, p.y / 2.0 + 100.0)
    });
}

#[test]
fn a_picture_without_a_hand_gives_none() {
    let Some(mut tracker) = tracker() else {
        return;
    };
    let wall = Rgba::from_fn(640, 360, |_, _| [38, 40, 46, 255]);
    assert!(tracker.track(&wall).is_empty());
    // A ball of the colour of skin.
    let ball = Rgba::from_fn(640, 360, |x, y| {
        let r = (f64::from(x) - 320.0).hypot(f64::from(y) - 180.0);
        if r < 80.0 {
            [
                (214.0 - r) as u8,
                (160.0 - r * 0.7) as u8,
                (128.0 - r * 0.6) as u8,
                255,
            ]
        } else {
            [40, 40, 46, 255]
        }
    });
    assert!(tracker.track(&ball).is_empty());
}
