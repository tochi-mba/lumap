//! Tests for *Hand in the door*: even flat door before and after each press, fingertips emerging
//! before the palm across a five-moment strip, distinct poses, safe brightness cap, and
//! deterministic rendering.

#![allow(clippy::float_cmp)]

use super::*;
use crate::generator::canvas::Canvas;
use crate::AudioPulse;

const WARM: [f32; 4] = [0.88, 0.80, 0.68, 1.0];

fn is_even_within_dither(frame: &Frame) -> bool {
    let first = &frame.rgba[..4];
    frame.rgba.chunks_exact(4).all(|px| {
        px[0].abs_diff(first[0]) <= 1
            && px[1].abs_diff(first[1]) <= 1
            && px[2].abs_diff(first[2]) <= 1
            && px[3] == first[3]
    })
}

fn changed_pixels(frame: &Frame, base: &Frame) -> usize {
    frame
        .rgba
        .chunks_exact(4)
        .zip(base.rgba.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count()
}

fn max_channel(frame: &Frame) -> u8 {
    frame
        .rgba
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .max()
        .unwrap_or(0)
}

#[test]
fn door_is_perfectly_even_before_and_after_press() {
    let c = Canvas::new(160, 240);
    let before = draw(0.0, c, WARM, AudioPulse::QUIET, Some(0.0));
    let after = draw(10.0, c, WARM, AudioPulse::QUIET, Some(0.0));
    let resting = draw(29.5, c, WARM, AudioPulse::QUIET, Some(0.0));
    assert!(is_even_within_dither(&before));
    assert!(is_even_within_dither(&after));
    assert!(is_even_within_dither(&resting));
    assert_eq!(before.rgba, after.rgba);
    assert_eq!(before.rgba, resting.rgba);
    assert!(max_channel(&before) < 200);
}

#[test]
fn press_shows_fingertips_then_palm_then_retreats() {
    let c = Canvas::new(160, 240);
    let flat = draw(0.0, c, WARM, AudioPulse::QUIET, Some(0.0));
    // Five-moment strip: flat -> fingertips emerging -> half out -> full palm -> back to flat.
    let strip = [
        changed_pixels(&draw(0.5, c, WARM, AudioPulse::QUIET, Some(0.0)), &flat),
        changed_pixels(&draw(1.4, c, WARM, AudioPulse::QUIET, Some(0.0)), &flat),
        changed_pixels(&draw(2.4, c, WARM, AudioPulse::QUIET, Some(0.0)), &flat),
        changed_pixels(&draw(3.8, c, WARM, AudioPulse::QUIET, Some(0.0)), &flat),
        changed_pixels(&draw(8.0, c, WARM, AudioPulse::QUIET, Some(0.0)), &flat),
    ];
    assert_eq!(strip[0], 0, "flat before press");
    assert!(
        strip[1] > 0 && strip[1] < strip[2],
        "fingertips emerge first: {strip:?}"
    );
    assert!(
        strip[2] < strip[3],
        "palm fills after fingertips: {strip:?}"
    );
    assert_eq!(strip[4], 0, "flat again after retreat");
}

#[test]
fn all_three_poses_render_distinctly_and_never_full_white() {
    let c = Canvas::new(128, 192);
    let one = draw(3.8, c, WARM, AudioPulse::QUIET, Some(0.0));
    let two = draw(3.8, c, WARM, AudioPulse::QUIET, Some(0.5));
    let paws = draw(3.8, c, WARM, AudioPulse::QUIET, Some(1.0));
    assert_ne!(one.rgba, two.rgba);
    assert_ne!(one.rgba, paws.rgba);
    assert_ne!(two.rgba, paws.rgba);
    for frame in [&one, &two, &paws] {
        assert!(
            max_channel(frame) <= 220,
            "max too bright: {}",
            max_channel(frame)
        );
    }
}

#[test]
fn beat_and_repeat_calls_are_deterministic_and_bounded() {
    let c = Canvas::new(96, 144);
    let beat = AudioPulse {
        env: 0.9,
        bass: 0.9,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    let a = draw(3.8, c, WARM, beat, Some(0.0));
    let b = draw(3.8, c, WARM, beat, Some(0.0));
    assert_eq!(a.rgba, b.rgba);
    assert!(max_channel(&a) <= 220);
}
