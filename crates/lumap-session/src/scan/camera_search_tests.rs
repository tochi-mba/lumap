//! The searches on a drawn camera: a sensor with a tone curve, and a lens with one sharp place.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_sources::live_input::camera::{ControlKind, FakeControls};

/// What a camera with a tone curve makes of white: `light` at 1/64 s and no gain, twice as much
/// light a stop, up to five times with all the gain.
fn white(light: f64, exposure: i32, gain: i32) -> f64 {
    let caught = light * 2f64.powi(exposure + 6) * (1.0 + f64::from(gain) / 64.0);
    (255.0 * caught.min(1.0).powf(1.0 / 2.2)).round()
}

fn control(kind: ControlKind) -> Control {
    FakeControls::webcam().real(kind).unwrap()
}

/// Walks the exposure, then the gain when white is still dim. Gives both and how white came out.
fn search(light: f64) -> (i32, i32, f64) {
    let mut walk = ExposureWalk::new(&control(ControlKind::Exposure)).unwrap();
    let mut steps = 0;
    while walk.saw(white(light, walk.at(), 0)).is_some() {
        steps += 1;
        assert!(steps < 6, "the walk ends");
    }
    let exposure = walk.at();
    let dim = white(light, exposure, 0);
    if dim >= DIMMEST {
        return (exposure, 0, dim);
    }
    let mut walk = GainWalk::new(&control(ControlKind::Gain));
    let mut steps = 0;
    while walk.saw(white(light, exposure, walk.at())).is_some() {
        steps += 1;
        assert!(steps < 9, "the walk ends");
    }
    (exposure, walk.at(), white(light, exposure, walk.at()))
}

#[test]
fn white_lands_just_under_burnt_whatever_the_projector() {
    // Four times brighter from one to the next: each lands between 220 and 238.
    for (light, exposure) in [(0.8, -6), (0.2, -4), (0.05, -4)] {
        let (at, gain, bright) = search(light);
        assert_eq!(at, exposure, "light {light}");
        assert!((220.0..=238.0).contains(&bright), "light {light}: {bright}");
        assert_eq!(gain > 0, light < 0.1, "light {light}: gain {gain}");
    }
}

#[test]
fn a_wall_too_bright_for_the_shortest_exposure_stays_burnt_and_is_left_to_the_projector() {
    let (exposure, gain, bright) = search(3.0);
    assert_eq!((exposure, gain, bright), (-6, 0, 255.0));
}

#[test]
fn an_exposure_between_dim_and_burnt_is_the_dim_one_and_gain_makes_up_for_it() {
    // At 1/32 s it burns, at 1/64 s it is dim.
    let mut walk = ExposureWalk::new(&Control {
        value: -5,
        ..control(ControlKind::Exposure)
    })
    .unwrap();
    assert_eq!(walk.at(), -5);
    assert_eq!(walk.saw(255.0), Some(-6));
    assert_eq!(walk.saw(190.0), None, "one stop longer burns");
    assert_eq!(walk.at(), -6);
    let (exposure, gain, bright) = search(0.55);
    assert_eq!(exposure, -6);
    assert!(gain > 0 && (220.0..=238.0).contains(&bright), "{bright}");
}

#[test]
fn a_camera_without_a_fitting_exposure_keeps_its_own() {
    let from = |min, max, step| {
        let has = Control {
            min,
            max,
            step,
            value: min,
            ..control(ControlKind::Exposure)
        };
        ExposureWalk::new(&has).map(|walk| walk.at())
    };
    assert_eq!(from(-13, -8, 1), None, "1/256 s at the longest: bands");
    assert_eq!(from(-13, -7, 1), None);
    assert_eq!(from(-13, -6, 1), Some(-6));
    assert_eq!(from(-3, 0, 1), None, "1/8 s at the shortest: too slow");
    // In threes it has -7 and -4: only the second is long enough.
    assert_eq!(from(-13, -1, 3), Some(-4));
}

#[test]
fn lumaps_exposure_is_held_only_when_white_is_right_or_nearer_to_it() {
    let wall = |bright, burnt| Wall { bright, burnt };
    // Right: whatever the camera made by itself.
    assert!(wall(230.0, 0.0).beats(wall(236.0, 0.0)));
    // Burnt at the shortest exposure, or dim at the longest with all the gain.
    assert!(!wall(255.0, 0.6).beats(wall(230.0, 0.0)));
    assert!(!wall(90.0, 0.0).beats(wall(140.0, 0.0)));
    assert!(!wall(255.0, 0.6).beats(wall(255.0, 0.6)), "no better");
    // Nearer to right than the camera got.
    assert!(wall(255.0, 0.1).beats(wall(255.0, 0.6)));
    assert!(wall(200.0, 0.0).beats(wall(255.0, 0.5)));
}

#[test]
fn a_camera_followed_when_its_picture_darkens_and_comes_back() {
    let gray = |v: u8| Gray::from_fn(40, 20, move |_, _| v);
    let (kept, stop) = (gray(230), gray(168));
    assert!(followed(&kept, &stop, &gray(228), true));
    assert!(followed(&stop, &kept, &gray(168), false), "a stop longer");
    assert!(!followed(&kept, &gray(230), &gray(230), true), "deaf");
    assert!(!followed(&kept, &gray(222), &gray(230), true), "a drift");
    // A camera on automatic still coming down from the black before white.
    assert!(!followed(&kept, &gray(190), &gray(165), true));
    assert!(!followed(&kept, &gray(250), &gray(230), true), "brighter");
    assert!(!followed(&gray(255), &gray(255), &gray(255), true));
    assert!(followed(&gray(255), &gray(200), &gray(255), true));
    assert!(!followed(&kept, &Gray::new(3, 3), &kept, true));
}

#[test]
fn the_brightest_hundredth_is_read_only_where_the_projector_shines() {
    let photo = Gray::from_fn(100, 2, |x, y| if y == 0 { 100 + x as u8 } else { 255 });
    let lit = Gray::from_fn(100, 2, |_, y| if y == 0 { 255 } else { 0 });
    assert_eq!(brightness(&photo, &lit), 199.0);
    assert_eq!(brightness(&photo, &Gray::new(100, 2)), 0.0);
}

/// Walks a lens whose stripes are sharpest at `best`, from autofocus's place with the picture
/// as sharp as that place gives. Gives the verdict and how many places were looked at.
fn focus_from(here: i32, best: i32) -> (Focused, usize) {
    let sharp = |place: i32| 0.1 + 0.8 * (-(f64::from(place - best) / 40.0).powi(2)).exp();
    let lens = Control {
        value: here,
        ..control(ControlKind::Focus)
    };
    let mut walk = FocusWalk::new(&lens, sharp(here));
    let mut looks = 0;
    while let Some(place) = walk.next() {
        walk.saw(place, sharp(place));
        looks += 1;
        assert!(looks < 20, "the walk ends");
    }
    (walk.verdict(), looks)
}

#[test]
fn the_focus_walk_finds_the_sharpest_place() {
    for best in [0, 35, 120, 235] {
        let (verdict, looks) = focus_from(if best < 100 { 200 } else { 20 }, best);
        let Focused::At(place) = verdict else {
            panic!("held somewhere");
        };
        assert!((place - best).abs() <= 10, "{place} for {best}");
        assert!(looks <= 13, "{looks} looks");
    }
}

#[test]
fn autofocus_is_kept_when_it_was_as_good() {
    // Five away from the best: 98 % as sharp, which is not clearly worse.
    assert_eq!(focus_from(125, 120).0, Focused::At(125));
    assert_eq!(focus_from(120, 120).0, Focused::At(120));
}

#[test]
fn a_lens_that_does_not_move_or_is_worse_held_still_is_left_to_the_camera() {
    let lens = control(ControlKind::Focus);
    let mut stuck = FocusWalk::new(&lens, 0.6);
    while let Some(place) = stuck.next() {
        stuck.saw(place, 0.6);
    }
    assert_eq!(stuck.verdict(), Focused::Itself);
    // The camera says a place it was not really at, and nothing is as sharp as before.
    let mut worse = FocusWalk::new(&lens, 0.9);
    while let Some(place) = worse.next() {
        worse.saw(place, 0.2 + f64::from(place) / 1000.0);
    }
    assert_eq!(worse.verdict(), Focused::Itself);
    // A twentieth less sharp held still is worse too.
    let mut nearly = FocusWalk::new(&lens, 0.8);
    while let Some(place) = nearly.next() {
        nearly.saw(place, if place == 60 { 0.76 } else { 0.3 });
    }
    assert_eq!(nearly.verdict(), Focused::Itself);
    assert!(nearly.as_sharp(0.79) && !nearly.as_sharp(0.76));
}

#[test]
fn stripes_are_as_fine_as_the_camera_can_see() {
    assert_eq!(stripe_for(1920, 1920), 8);
    assert_eq!(stripe_for(1920, 700), 16);
    assert_eq!(stripe_for(3840, 700), 32);
    assert_eq!(stripe_for(64, 100), 8);
}

#[test]
fn sharp_stripes_keep_their_contrast_and_soft_ones_do_not() {
    let (w, h) = (160, 40);
    let lit = Gray::from_fn(w, h, |x, _| if x < 128 { 255 } else { 0 });
    let white = Gray::from_fn(w, h, |_, _| 210);
    let black = Gray::from_fn(w, h, |_, _| 10);
    let on = Lit {
        white: &white,
        black: &black,
        footprint: &lit,
        wide: (128, 128),
    };
    let stripes = |light: u8, dark: u8| {
        Gray::from_fn(w, h, move |x, _| if x / 8 % 2 == 0 { light } else { dark })
    };
    let sharp = sharpness(&stripes(210, 10), &on, 8).unwrap();
    let soft = sharpness(&stripes(130, 90), &on, 8).unwrap();
    assert!((sharp - 1.0).abs() < 0.02, "{sharp}");
    assert!((soft - 0.2).abs() < 0.02, "{soft}");
    assert!(sharpness(&stripes(210, 10), &on, 5).is_none());
    assert!(sharpness(&Gray::new(3, 3), &on, 8).is_none());
}
