//! What is measured in drawn pictures: a bright palm on a darker wall.

#![allow(clippy::unwrap_used)]

use super::*;
use lumap_vision::fake_hand::{hand, Held};

const W: u32 = 320;
const H: u32 = 180;
const PALM: f64 = 30.0;

/// A palm at 160 on a wall at 60, `soft` pixels from the one to the other, with `noise` levels
/// of noise each way. Gives the hand the tracker finds too.
fn drawn(x: f64, soft: f64, noise: u32) -> (Gray, HandPose) {
    let mut pose = hand(Held::Open, Vec2::new(x, 60.0), PALM, 7);
    pose.score = 0.9;
    let at = middle(&pose);
    let picture = Gray::from_fn(W, H, |px, py| {
        let off = Vec2::new(f64::from(px), f64::from(py)).distance(at) - PALM * 0.7;
        let inside = (0.5 - off / soft.max(0.01)).clamp(0.0, 1.0);
        // Even and odd by a hash of the place, so that neighbours do not go together.
        let hash = (px.wrapping_mul(73_856_093) ^ py.wrapping_mul(19_349_663)) >> 3;
        let grain = f64::from(hash % (2 * noise + 1)) - f64::from(noise);
        (60.0 + 100.0 * inside + grain) as u8
    });
    (picture, pose)
}

fn look(x: f64, soft: f64, noise: u32) -> HandLook {
    let (picture, pose) = drawn(x, soft, noise);
    let seen = Looker::default().look(&picture, &[pose], 1.0);
    assert!((58.0..=62.0 + f64::from(noise)).contains(&seen.level));
    seen.hand.unwrap()
}

#[test]
fn a_hand_is_as_bright_grainy_and_sharp_as_it_is_drawn() {
    let clear = look(160.0, 1.0, 0);
    assert!((clear.bright - 160.0).abs() < 2.0, "{clear:?}");
    assert!(clear.grain < 1.5, "{clear:?}");
    let soft = look(160.0, 24.0, 0);
    assert!(clear.sharp > soft.sharp * 2.0, "{clear:?} {soft:?}");
    let noisy = look(160.0, 1.0, 20);
    assert!(noisy.grain > 6.0, "{noisy:?}");
    assert!((noisy.bright - 160.0).abs() < 8.0, "{noisy:?}");
}

#[test]
fn its_speed_is_in_palms_a_second_from_one_picture_to_the_next() {
    let mut looker = Looker::default();
    let mut at = |x: f64, t: f64, carried: bool| {
        let (picture, mut pose) = drawn(x, 1.0, 0);
        pose.carried = carried;
        looker.look(&picture, &[pose], t).hand
    };
    assert!(at(100.0, 1.0, false).unwrap().speed.abs() < 1e-9);
    // One palm in a tenth of a second.
    let quick = at(100.0 + PALM, 1.1, false).unwrap().speed;
    assert!((quick - 10.0).abs() < 0.5, "{quick}");
    // A picture that did not show it says nothing, and neither does the next one of its speed.
    assert_eq!(at(130.0, 1.2, true), None);
    assert!(at(190.0, 1.3, false).unwrap().speed.abs() < 1e-9);
}

#[test]
fn bands_are_told_from_somebody_who_moves_and_from_the_room_s_light() {
    let wall = |of: &dyn Fn(u32, u32) -> f64| Gray::from_fn(W, H, |x, y| of(x, y) as u8);
    let bands = |now: &Gray| {
        let mut looker = Looker::default();
        looker.look(&wall(&|_, _| 100.0), &[], 1.0);
        looker.look(now, &[], 1.03).bands
    };
    let lamp = |y: u32| (f64::from(y) / f64::from(H) * 3.0 * std::f64::consts::TAU).sin();
    assert!(bands(&wall(&|_, y| 100.0 * (1.0 + 0.25 * lamp(y)))) > 0.12);
    assert!(bands(&wall(&|_, _| 60.0)) < 0.01, "it is darker everywhere");
    let somebody = wall(&|x, y| if x < 90 && y > 60 { 30.0 } else { 100.0 });
    assert!(bands(&somebody) < 0.01);
}

#[test]
fn nothing_is_measured_where_there_is_nothing() {
    let mut looker = Looker::default();
    assert_eq!(looker.look(&Gray::default(), &[], 1.0), Look::default());
    let off = hand(Held::Open, Vec2::new(-400.0, -400.0), PALM, 1);
    let seen = looker.look(&Gray::new(W, H), &[off], 1.0);
    assert_eq!(seen.hand, None);
}
