#![allow(clippy::unwrap_used)]

use super::super::{render, State};
use super::*;
use crate::vision::{Seen, Shared};
use lumap_core::cammap::Gesture;
use lumap_core::project::{Brush, PaintInput, SourceKind};
use lumap_vision::fake_hand::{hand, Held};
use lumap_vision::gestures::GestureReading;
use std::sync::Arc;

const SIZE: (u32, u32) = (640, 360);

/// A desk's camera and the pen of the hand it sees.
struct Desk {
    inputs: Inputs,
    pen: HandPen,
    canvas: Canvas,
}

impl Desk {
    fn new() -> Self {
        Self {
            inputs: Inputs {
                vision: Some(Arc::new(Shared::default())),
                own_camera: true,
                ..Inputs::default()
            },
            pen: HandPen::default(),
            canvas: Canvas::new(SIZE.0, SIZE.1),
        }
    }

    /// The picture taken at `t`: a hand held as `held` at `x`, and what its pinch reads.
    fn sees(&self, t: f64, held: Option<Held>, x: f64, pinch: f64) {
        let shared = self.inputs.vision.as_ref().unwrap();
        *shared.seen.lock().unwrap() = Seen {
            hands: held
                .map(|h| hand(h, Vec2::new(x, 180.0), 40.0, 1))
                .into_iter()
                .collect(),
            gestures: vec![GestureReading {
                gesture: Gesture::Pinch,
                value: pinch,
            }],
            size: SIZE,
            taken_secs: Some(t),
            ..Seen::default()
        };
    }

    fn draws(&mut self, t: f64) -> Option<Vec2> {
        self.pen.draw(&self.inputs, &mut self.canvas, SIZE, t)
    }
}

#[test]
fn a_missed_picture_does_not_break_the_line() {
    let mut desk = Desk::new();
    for i in 0..12 {
        let t = f64::from(i) / 30.0;
        let held = (i != 6).then_some(Held::Pinch);
        desk.sees(t, held, 300.0 + f64::from(i) * 4.0, 1.0);
        assert!(desk.draws(t).is_some(), "picture {i}");
    }
    assert_eq!(desk.canvas.strokes(), 1);
    // The fingers part.
    desk.sees(0.5, Some(Held::Open), 344.0, 0.0);
    assert_eq!(desk.draws(0.5), None);
    assert_eq!(desk.canvas.strokes(), 1, "and what is drawn stays");
}

#[test]
fn a_pinch_of_two_pictures_is_taken_back_and_a_quick_dot_stays() {
    let mut desk = Desk::new();
    for (pictures, strokes) in [(2, 0), (5, 1)] {
        for i in 0..pictures {
            let t = f64::from(pictures) + f64::from(i) / 30.0;
            desk.sees(t, Some(Held::Pinch), 300.0, 1.0);
            desk.draws(t);
            assert_eq!(desk.canvas.strokes(), 1, "it shows at once");
        }
        let t = f64::from(pictures) + 0.3;
        desk.sees(t, Some(Held::Open), 300.0, 0.0);
        desk.draws(t);
        assert_eq!(desk.canvas.strokes(), strokes, "{pictures} pictures");
    }
}

#[test]
fn a_carried_hand_starts_no_line() {
    let mut desk = Desk::new();
    desk.sees(1.0, Some(Held::Pinch), 300.0, 1.0);
    {
        let shared = desk.inputs.vision.as_ref().unwrap();
        shared.seen.lock().unwrap().hands[0].carried = true;
    }
    assert_eq!(desk.draws(1.0), None);
    assert_eq!(desk.canvas.strokes(), 0);
}

#[test]
fn undoing_a_wipe_brings_the_paint_back_unless_it_was_wiped_again() {
    let mut desk = Desk::new();
    let kind = SourceKind::Paint {
        projector: "left".into(),
        input: PaintInput::Hand,
        brush: Brush::Ink,
        color: [1.0; 4],
        size: 24.0,
        fade_seconds: 0.0,
    };
    let mut state = State::default();
    let lit = |frame: &lumap_sources::Frame| {
        let pixels = frame.rgba.chunks_exact(4);
        pixels.filter(|p| p[3] > 200).count()
    };
    for i in 0..10 {
        let t = f64::from(i) / 30.0;
        desk.sees(t, Some(Held::Pinch), 200.0 + f64::from(i) * 8.0, 1.0);
        render(&kind, &desk.inputs, &mut state, 0.03, t, 0);
    }
    desk.sees(0.5, None, 0.0, 0.0);
    let drawn = lit(&render(&kind, &desk.inputs, &mut state, 0.03, 0.5, 0));
    assert!(drawn > 100, "{drawn}");
    let wiped = lit(&render(&kind, &desk.inputs, &mut state, 0.03, 0.6, 1));
    assert_eq!(wiped, 0);
    desk.inputs.paint_back = 1;
    let back = lit(&render(&kind, &desk.inputs, &mut state, 0.03, 0.7, 1));
    assert_eq!(back, drawn);
    // The second wipe and the undo of the first are heard together: the wipe stands.
    let mut state = State::default();
    desk.inputs.paint_back = 0;
    for i in 0..10 {
        let t = 1.0 + f64::from(i) / 30.0;
        desk.sees(t, Some(Held::Pinch), 200.0 + f64::from(i) * 8.0, 1.0);
        render(&kind, &desk.inputs, &mut state, 0.03, t, 0);
    }
    desk.sees(1.5, None, 0.0, 0.0);
    desk.inputs.paint_back = 1;
    let gone = lit(&render(&kind, &desk.inputs, &mut state, 0.03, 1.5, 2));
    assert_eq!(gone, 0);
}
