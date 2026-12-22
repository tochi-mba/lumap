//! The search by itself, on numbers.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_sources::live_input::camera::{ControlKind, FakeControls};

fn control(kind: ControlKind) -> Control {
    FakeControls::webcam().real(kind).unwrap()
}

fn shown(bright: f64) -> Shown {
    Shown {
        hand: Some(HandLook {
            bright,
            grain: 2.0,
            sharp: 0.5,
            sure: 0.9,
            speed: 1.0,
        }),
        kept: 1.0,
        level: bright / 2.0,
        bands: 0.0,
    }
}

fn walk(own: f64, speed: f64) -> Walk {
    let (exposure, gain) = (control(ControlKind::Exposure), control(ControlKind::Gain));
    let own = shown(own);
    Walk::new(
        (&exposure, Some(&gain)),
        None,
        (own, own.hand.unwrap()),
        speed,
    )
}

#[test]
fn the_exposure_follows_from_how_far_a_finger_may_smear() {
    // 30 palms a second for 1/128 s are 0.23 palms.
    assert_eq!(needed(0.0), -7);
    assert_eq!(needed(31.0), -7);
    assert_eq!(needed(40.0), -8);
    assert_eq!(needed(500.0), -8, "nothing is gained beyond");
}

#[test]
fn a_longer_exposure_is_no_way_out_of_bands_but_a_very_short_one_makes_them() {
    for mains in [Some(1), Some(2), None] {
        let left = |exposure| flicker_left(exposure, mains);
        assert!(left(-7) < FAINT && left(-6) < FAINT);
        assert!(left(-7) < left(-6) + 0.07, "{mains:?}");
        assert!(left(-8) > 0.6, "{mains:?}");
    }
    assert!((flicker_left(-7, Some(1)) - 0.26).abs() < 0.01);
    assert!((flicker_left(-7, Some(2)) - 0.07).abs() < 0.01);
}

#[test]
fn bands_send_only_the_shortest_exposure_back() {
    for (bands, exposure) in [(0.2, -7), (0.01, -8)] {
        let mut walk = walk(200.0, 60.0);
        assert_eq!(walk.setting().exposure, -8);
        let mut seen = shown(115.0);
        seen.bands = bands;
        let next = walk.saw(&seen);
        assert_eq!(walk.setting().exposure, exposure);
        assert_eq!(next == Next::Keep, bands < BANDED);
    }
}

#[test]
fn a_hand_lost_in_noise_gets_a_longer_exposure_and_no_more_gain() {
    let mut walk = walk(120.0, 0.0);
    let Next::Try(more) = walk.saw(&shown(50.0)) else {
        panic!("it is dim");
    };
    assert_eq!(more.exposure, -7);
    assert!(more.gain.unwrap() > 64);
    let mut noisy = shown(75.0);
    noisy.hand.as_mut().unwrap().grain = 30.0;
    let Next::Try(longer) = walk.saw(&noisy) else {
        panic!("it is noisy");
    };
    assert_eq!(longer.exposure, -6);
    assert!(longer.gain <= more.gain);
    // A hand that may have left is not taken for one the exposure lost.
    let gone = Shown {
        hand: None,
        kept: 0.0,
        ..shown(120.0)
    };
    assert_eq!(walk.saw(&gone), Next::Lost);
    assert_eq!(walk.known().unwrap().setting.exposure, -6);
}

#[test]
fn a_burnt_hand_gets_less_gain() {
    let mut walk = walk(255.0, 0.0);
    let Next::Try(less) = walk.saw(&shown(220.0)) else {
        panic!("it is burnt");
    };
    assert_eq!(less.exposure, -7);
    assert!(less.gain.unwrap() < 64);
}

#[test]
fn a_picture_that_does_not_follow_ends_it() {
    let mut walk = walk(120.0, 0.0);
    assert_eq!(walk.saw(&shown(118.0)), Next::Nothing(Nothing::Same));
}

#[test]
fn a_few_pictures_are_summed_up() {
    let look = |bright: Option<f64>, sharp: f64| Look {
        hand: bright.map(|bright| HandLook {
            bright,
            sharp,
            ..HandLook::default()
        }),
        level: 40.0,
        bands: 0.0,
    };
    let three = [
        look(Some(90.0), 0.2),
        look(Some(100.0), 0.6),
        look(Some(250.0), 0.3),
    ];
    let hand = Shown::of(&three).found().unwrap();
    assert_eq!((hand.bright, hand.sharp), (100.0, 0.6));
    let one = Shown::of(&[look(Some(90.0), 0.2), look(None, 0.0), look(None, 0.0)]);
    assert!(one.found().is_none() && one.hand.is_some());
    assert_eq!(Shown::of(&[]), Shown::default());
}
