//! A hand made of numbers: for the tests of everything that follows hands, and for the small
//! drawings that show how a sign is made.

use crate::gestures::HandPose;
use lumap_core::geom::Vec2;

/// How the hand is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Every finger straight.
    Open,
    /// Every finger closed.
    Fist,
    /// The tips of thumb and first finger together, the other fingers straight.
    Pinch,
    /// Every finger closed and pointing sideways, the thumb straight up.
    ThumbsUp,
    /// The first finger straight, the others closed.
    Point,
}

/// The knuckles of the first to the little finger, from the wrist, as parts of a palm; up is
/// negative.
const KNUCKLES: [Vec2; 4] = [
    Vec2::new(-0.3, -0.95),
    Vec2::new(-0.1, -1.0),
    Vec2::new(0.1, -0.97),
    Vec2::new(0.3, -0.9),
];

/// A hand that points at `at` (between the tips of thumb and first finger), whose palm is `palm`
/// pixels long, followed under the number `track`.
#[must_use]
pub fn hand(held: Held, at: Vec2, palm: f64, track: u32) -> HandPose {
    let mut points = [Vec2::ZERO; 21];
    let thumb = match held {
        Held::Fist | Held::Point => [(-0.25, -0.2), (-0.45, -0.4), (-0.4, -0.6), (-0.1, -0.65)],
        Held::ThumbsUp => [(0.2, -0.25), (0.4, -0.5), (0.45, -0.85), (0.48, -1.2)],
        Held::Open | Held::Pinch => [(-0.25, -0.2), (-0.5, -0.4), (-0.75, -0.6), (-0.95, -0.8)],
    };
    for (i, (x, y)) in thumb.into_iter().enumerate() {
        points[1 + i] = Vec2::new(x, y);
    }
    for (f, knuckle) in KNUCKLES.into_iter().enumerate() {
        let straight = match held {
            Held::Open | Held::Pinch => true,
            Held::Point => f == 0,
            Held::Fist | Held::ThumbsUp => false,
        };
        // How far each joint is from the wrist, for a knuckle at 1.
        let reach = if straight {
            [1.0, 1.4, 1.7, 1.9]
        } else {
            [1.0, 1.1, 0.9, 0.7]
        };
        let along = if held == Held::ThumbsUp {
            Vec2::new(-knuckle.y, knuckle.x)
        } else {
            knuckle
        };
        for (j, far) in reach.into_iter().enumerate() {
            points[5 + f * 4 + j] = along * far;
        }
    }
    if held == Held::Pinch {
        points[4] = Vec2::new(-0.55, -1.35);
        points[8] = points[4];
    }
    let long = KNUCKLES.iter().map(|k| k.length()).sum::<f64>() / 4.0;
    let tip = points[4].lerp(points[8], 0.5);
    HandPose {
        landmarks: points.map(|p| at + (p - tip) * (palm / long)),
        handedness: 1.0,
        score: 1.0,
        track,
        carried: false,
    }
}
