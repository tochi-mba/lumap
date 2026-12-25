#![allow(clippy::unwrap_used)]

use super::super::Paper;
use super::*;
use crate::vision::{Seen, Shared};
use lumap_core::cammap::Gesture;
use lumap_vision::fake_hand::{hand, Held as Shape};
use lumap_vision::gestures::{GestureReading, HandPose};
use lumap_vision::image::Rgba;
use std::sync::Arc;

const SIZE: (u32, u32) = (640, 360);

/// A drawing, and the camera on a desk that sees the hands over it: 30 pictures a second, each
/// the mirror image of the drawing.
struct Desk {
    inputs: Inputs,
    hands: EndlessHands,
    drawing: Endless,
    t: f64,
}

/// An open hand whose palm is over the pixel `(x, 200)` of the drawing.
fn open(x: f64, track: u32) -> HandPose {
    let mut open = hand(Shape::Open, Vec2::ZERO, 40.0, track);
    let palm = open.landmarks[PALM[0]].lerp(open.landmarks[PALM[1]], 0.5);
    let to = Vec2::new(f64::from(SIZE.0) - x, 200.0);
    open.landmarks = open.landmarks.map(|p| p - palm + to);
    open
}

impl Desk {
    fn new() -> Self {
        Self {
            inputs: Inputs {
                vision: Some(Arc::new(Shared::default())),
                own_camera: true,
                ..Inputs::default()
            },
            hands: EndlessHands::default(),
            drawing: Endless::new(SIZE.0, SIZE.1),
            t: 0.0,
        }
    }

    /// The next picture shows `hands`; the first one pinches or does not.
    fn sees(&mut self, hands: Vec<HandPose>, pinch: bool) -> Option<Vec2> {
        self.t += 1.0 / 30.0;
        let shared = self.inputs.vision.as_ref().unwrap();
        *shared.seen.lock().unwrap() = Seen {
            hands,
            gestures: vec![GestureReading {
                gesture: Gesture::Pinch,
                value: f64::from(u8::from(pinch)),
            }],
            size: SIZE,
            taken_secs: Some(self.t),
            ..Seen::default()
        };
        let at = self
            .hands
            .read(&self.inputs, &mut self.drawing, SIZE, self.t);
        self.drawing.step(self.t);
        at
    }

    fn dot(&mut self, x: f64, y: f64) {
        self.drawing.pen(Some(Vec2::new(x, y)), self.t);
        self.drawing.pen(None, self.t);
    }

    /// How much light the pixel at `(x, y)` gives.
    fn light(&self, x: u32, y: u32) -> u8 {
        let mut out = Rgba::default();
        self.drawing.render(&mut out);
        out.data[((y * SIZE.0 + x) * 4 + 3) as usize]
    }
}

/// Two hands `apart` pixels from each other round the pixel `(320, 200)`.
fn pair(apart: f64) -> Vec<HandPose> {
    vec![open(320.0 - apart / 2.0, 1), open(320.0 + apart / 2.0, 2)]
}

#[test]
fn two_open_hands_moved_apart_zoom_about_the_point_between_them() {
    let mut desk = Desk::new();
    desk.dot(320.0, 200.0);
    desk.dot(360.0, 200.0);
    for _ in 0..20 {
        desk.sees(pair(100.0), false);
    }
    assert!(
        desk.drawing.depth().abs() < 1e-6,
        "still hands zoom nothing"
    );
    for i in 1..=15 {
        desk.sees(pair(100.0 + f64::from(i) * 100.0 / 15.0), false);
    }
    for _ in 0..90 {
        desk.sees(pair(200.0), false);
    }
    let depth = desk.drawing.depth();
    assert!((depth - 1.0).abs() < 0.001, "{depth}");
    assert!(desk.light(320, 200) > 100);
    assert!(desk.light(400, 200) > 100, "40 pixels away is now 80");
    assert_eq!(desk.light(360, 200), 0);
    // One hand goes down: the other, held still, moves nothing.
    for _ in 0..30 {
        desk.sees(vec![open(220.0, 1)], false);
    }
    assert!((desk.drawing.depth() - depth).abs() < 0.001);
    assert!(desk.light(400, 200) > 100);
    // And together again, it zooms back out.
    for _ in 0..20 {
        desk.sees(pair(200.0), false);
    }
    for _ in 0..90 {
        desk.sees(pair(100.0), false);
    }
    assert!(desk.drawing.depth().abs() < 0.01);
}

#[test]
fn hands_seen_for_less_than_the_time_that_means_it_do_nothing() {
    for pictures in [1, 9] {
        let mut desk = Desk::new();
        desk.dot(360.0, 200.0);
        for i in 0..pictures {
            desk.sees(pair(100.0 + f64::from(i) * 30.0), false);
        }
        for _ in 0..30 {
            desk.sees(Vec::new(), false);
        }
        assert!(desk.drawing.depth().abs() < 1e-9, "{pictures} pictures");
        assert!(desk.light(360, 200) > 100);
    }
}

#[test]
fn one_open_hand_drags_the_drawing() {
    let mut desk = Desk::new();
    desk.dot(200.0, 100.0);
    for _ in 0..20 {
        desk.sees(vec![open(300.0, 1)], false);
    }
    for i in 1..=20 {
        desk.sees(vec![open(300.0 + f64::from(i) * 5.0, 1)], false);
    }
    for _ in 0..60 {
        desk.sees(vec![open(400.0, 1)], false);
    }
    assert!(desk.light(300, 100) > 100, "it went along with the hand");
    assert_eq!(desk.light(200, 100), 0);
    assert!(desk.drawing.depth().abs() < 1e-9);
}

#[test]
fn a_line_under_way_is_not_moved_by_another_open_hand() {
    let mut desk = Desk::new();
    desk.dot(100.0, 50.0);
    for i in 0..60 {
        let along = f64::from(i);
        let pen = hand(Shape::Pinch, Vec2::new(400.0 - along, 250.0), 40.0, 1);
        let at = desk.sees(vec![pen, open(200.0 + along * 5.0, 2)], true);
        assert!(at.is_some(), "picture {i} draws");
    }
    assert!(desk.drawing.depth().abs() < 1e-9);
    assert!(desk.light(100, 50) > 100, "the drawing stayed where it was");
    assert!(desk.light(270, 250) > 100, "and the line is on it");
}

#[test]
fn a_camera_that_loses_a_hand_for_a_moment_moves_nothing() {
    let mut desk = Desk::new();
    for _ in 0..20 {
        desk.sees(pair(100.0), false);
    }
    for _ in 0..5 {
        let mut hands = pair(100.0);
        hands[1].carried = true;
        desk.sees(hands, false);
    }
    assert!(desk.drawing.depth().abs() < 1e-6);
    // The zoom that was held is still held when the hand is back.
    for _ in 0..60 {
        desk.sees(pair(200.0), false);
    }
    let depth = desk.drawing.depth();
    assert!((depth - 1.0).abs() < 0.01, "{depth}");
}
