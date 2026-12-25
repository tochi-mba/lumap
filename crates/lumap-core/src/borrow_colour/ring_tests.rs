//! A thing held in the ring, as a camera would give it: the wall's paint, the room's light, the
//! camera's white balance and exposure, and a hand.

#![allow(clippy::unwrap_used)]

use super::super::colour::{as_light, name_colour, through_hue, to_linear};
use super::*;

const LEMON: [f32; 3] = [0.95, 0.88, 0.12];
const HAND: [f32; 3] = [0.76, 0.56, 0.42];
/// Hands from the lightest to the deepest.
const HANDS: [[f32; 3]; 5] = [
    [0.92, 0.74, 0.62],
    HAND,
    [0.54, 0.36, 0.25],
    [0.35, 0.22, 0.15],
    [0.24, 0.15, 0.11],
];
/// The light in the room as the camera records it: neutral, a warm lamp, a cold screen.
const LIGHTS: [[f32; 3]; 3] = [[0.7, 0.7, 0.7], [0.85, 0.55, 0.27], [0.5, 0.64, 0.8]];

/// The ring on an off-white wall under `light`, with `thing(x, y)` (sRGB paint) in front of it.
fn seen(light: [f32; 3], thing: impl Fn(f32, f32) -> Option<[f32; 3]>) -> RingView {
    let wall = [0.80, 0.79, 0.76];
    RingView::from_fn(|x, y| {
        let paint = thing(x, y).map_or(wall, |p| p.map(to_linear));
        Some([0, 1, 2].map(|c| (paint[c] * light[c]).min(1.0)))
    })
}

fn bare(light: [f32; 3]) -> BareWall {
    BareWall::from_views(&[seen(light, |_, _| None)]).unwrap()
}

/// A thing of `paint` as large as a fist, held from below by `hand`.
fn held(paint: [f32; 3], hand: [f32; 3]) -> impl Fn(f32, f32) -> Option<[f32; 3]> {
    move |x, y| {
        if x.hypot(y) < 0.45 {
            Some(paint)
        } else if x.abs() < 0.4 && y > 0.3 {
            Some(hand)
        } else {
            None
        }
    }
}

#[test]
fn things_keep_their_colour_in_every_light_and_every_hand() {
    let things = [
        ("lemon", LEMON, &["yellow"][..]),
        ("leaf", [0.22, 0.74, 0.24], &["green"][..]),
        ("berry", [0.82, 0.14, 0.20], &["red", "crimson"][..]),
        ("denim", [0.18, 0.42, 0.85], &["blue"][..]),
        ("tangerine", [0.95, 0.48, 0.10], &["orange"][..]),
        ("plum", [0.58, 0.32, 0.76], &["purple"][..]),
    ];
    for light in LIGHTS {
        let wall = bare(light);
        assert_eq!(look(&seen(light, |_, _| None), &wall), Seen::Wall);
        for (what, paint, names) in things {
            for hand in HANDS {
                let got = look(&seen(light, held(paint, hand)), &wall);
                let Seen::Colour { rgb, at, area } = got else {
                    panic!("{what} in {light:?}: {got:?}");
                };
                let name = name_colour(rgb);
                assert!(names.contains(&name), "{what} in {light:?} is {name}");
                assert!(at[0].hypot(at[1]) < 0.2 && area > 0.1, "{at:?} {area}");
            }
        }
    }
    // The same thing reads the same in all three, to the eye.
    let of = |light| match look(&seen(light, held(LEMON, HAND)), &bare(light)) {
        Seen::Colour { rgb, .. } => linear_to_oklab(rgb.map(to_linear)),
        other => panic!("{other:?}"),
    };
    assert!(oklab_dist(of(LIGHTS[1]), of(LIGHTS[2])) < 0.03);
}

#[test]
fn a_hand_a_shadow_and_grey_white_or_black_things_are_never_taken_by_themselves() {
    for light in LIGHTS {
        let wall = bare(light);
        for hand in HANDS {
            let got = look(&seen(light, held(hand, hand)), &wall);
            assert!(matches!(got, Seen::Skin { .. }), "{hand:?}: {got:?}");
            assert!(got.taken_by_hand().is_some());
        }
        let grey = look(&seen(light, held([0.5, 0.5, 0.5], [0.5; 3])), &wall);
        assert!(matches!(grey, Seen::Grey { .. }), "{grey:?}");
        let rgb = grey.taken_by_hand().unwrap();
        assert_eq!(name_colour(rgb), "grey");
        let black = look(&seen(light, held([0.05; 3], [0.05; 3])), &wall);
        assert_eq!(black, Seen::Dark);
        assert_eq!(black.taken_by_hand(), None);
    }
    // A hand's shadow is the wall with a third of the light: not a colour.
    let light = LIGHTS[1];
    let shade = RingView::from_fn(|x, y| {
        let k = if x.hypot(y) < 0.5 { 0.33 } else { 1.0 };
        Some([
            0.80 * light[0] * k,
            0.79 * light[1] * k,
            0.76 * light[2] * k,
        ])
    });
    assert!(matches!(look(&shade, &bare(light)), Seen::Grey { .. }));
}

#[test]
fn a_camera_that_changes_its_exposure_and_white_changes_nothing() {
    let light = LIGHTS[0];
    let wall = bare(light);
    // It opened up by a quarter, and warmed: the empty ring is still the wall.
    let after = [light[0] * 1.3, light[1] * 1.22, light[2] * 1.12];
    assert_eq!(look(&seen(after, |_, _| None), &wall), Seen::Wall);
    let rgb = |v| match look(&v, &wall) {
        Seen::Colour { rgb, .. } => linear_to_oklab(rgb.map(to_linear)),
        other => panic!("{other:?}"),
    };
    let plum = held([0.58, 0.32, 0.76], HAND);
    let same = oklab_dist(rgb(seen(light, &plum)), rgb(seen(after, &plum)));
    assert!(same < 0.02, "{same}");
}

#[test]
fn of_two_things_the_one_in_the_middle_is_taken() {
    let light = LIGHTS[0];
    let two = |x: f32, y: f32| {
        if x.hypot(y) < 0.4 {
            Some([0.18, 0.42, 0.85])
        } else if x > 0.55 {
            Some([0.82, 0.14, 0.20])
        } else {
            None
        }
    };
    let Seen::Colour { rgb, .. } = look(&seen(light, two), &bare(light)) else {
        panic!("nothing seen");
    };
    assert_eq!(name_colour(rgb), "blue");
}

#[test]
fn an_empty_ring_that_cannot_be_measured_from_says_why() {
    let flat = |v: f32| RingView::from_fn(|_, _| Some([v; 3]));
    let why = |v: RingView| BareWall::from_views(&[v]).unwrap_err();
    assert_eq!(why(flat(1.0)), BareTrouble::TooBright);
    assert_eq!(why(flat(0.0005)), BareTrouble::TooDark);
    assert_eq!(why(RingView::from_fn(|_, _| None)), BareTrouble::NotSeen);
    assert_eq!(BareWall::from_views(&[]).unwrap_err(), BareTrouble::NotSeen);
    assert!(bare(LIGHTS[1]).plain());
    let busy = BareWall::from_views(&[seen(LIGHTS[1], held(LEMON, HAND))]).unwrap();
    assert!(!busy.plain(), "somebody holds something in it already");
}

#[test]
fn the_ring_fills_while_one_thing_is_held_still_and_only_then() {
    let colour = |rgb, x| Seen::Colour {
        rgb,
        at: [x, 0.0],
        area: 0.3,
    };
    let blue = [0.18, 0.42, 0.85];
    let mut hold = RingHold::default();
    let mut taken = None;
    let mut last = 0.0;
    let mut pictures = 0;
    while taken.is_none() && pictures < 60 {
        taken = hold.step(0.1, &colour(LEMON, 0.0));
        assert!(taken.is_some() || hold.filled() >= last);
        last = hold.filled();
        pictures += 1;
    }
    assert_eq!(name_colour(taken.unwrap()), "yellow");
    assert!(
        (12..=14).contains(&pictures),
        "{pictures} pictures of 0.1 s"
    );
    assert!(hold.colour().is_none(), "empty again");

    // A hand, a bad picture: it runs back, and does not start over.
    for _ in 0..8 {
        assert!(hold.step(0.1, &colour(LEMON, 0.0)).is_none());
    }
    let full = hold.filled();
    assert!(hold.step(0.1, &Seen::Skin { rgb: HAND }).is_none());
    assert!(hold.filled() < full && hold.filled() > 0.0);
    // Another thing, or the same thing carried across the ring, starts again.
    assert!(hold.step(0.1, &colour(blue, 0.0)).is_none());
    assert!(hold.filled() < 0.1);
    for _ in 0..8 {
        hold.step(0.1, &colour(blue, 0.0));
    }
    assert!(hold.step(0.1, &colour(blue, 0.9)).is_none() && hold.filled() < 0.1);

    // One picture every two seconds still needs three of them, and a frozen one never counts.
    let mut slow = RingHold::default();
    assert!(slow.step(2.0, &colour(LEMON, 0.0)).is_none());
    assert!(slow.step(2.0, &colour(LEMON, 0.0)).is_none());
    assert!(slow.step(f64::NAN, &colour(LEMON, 0.0)).is_none());
    let after = (0..4).find_map(|_| slow.step(2.0, &colour(LEMON, 0.0)));
    assert!(after.is_some());
}

#[test]
fn light_made_from_a_thing_is_bright_keeps_its_hue_and_goes_through_hue() {
    let plum = [0.35, 0.12, 0.40];
    let as_it_is = as_light(plum, 0.0);
    let full = as_light(plum, 100.0);
    assert!(as_it_is[2] < 0.2 && (full[2] - 1.0).abs() < 1e-4);
    let hue = |c| {
        let [_, a, b] = linear_to_oklab(c);
        b.atan2(a)
    };
    assert!(turn_between(hue(as_it_is), hue(full)) < 0.12);
    assert!(as_light([0.0; 3], 100.0).iter().all(|v| v.abs() < 1e-6));
    let grey = as_light([0.5; 3], 100.0);
    assert!((grey[0] - grey[2]).abs() < 1e-5 && grey[0] > 0.99);

    // Yellow to blue: always a colour on the way, never the grey of a straight blend.
    let (yellow, blue) = (as_light(LEMON, 50.0), as_light([0.18, 0.42, 0.85], 50.0));
    for i in 0..=20 {
        let c = through_hue(yellow, blue, i as f32 / 20.0);
        let [_, a, b] = linear_to_oklab(c);
        assert!(a.hypot(b) > 0.09, "grey at {i}: {c:?}");
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
