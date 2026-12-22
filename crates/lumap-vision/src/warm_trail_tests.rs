//! A drawn wall with somebody walking in front of it, seen by a camera that is late.

use super::*;
use crate::shadow::{self, ShadowSettings};
use lumap_core::geom::Vec2;

const SIZE: (u32, u32) = (160, 90);
const DT: f32 = 1.0 / 30.0;
/// The tint of an ember.
const EMBER: [f32; 4] = [1.0, 0.45, 0.15, 1.0];

/// Where somebody is: the time, and the middle of their body across the picture. They walk
/// straight from one to the next, and are away before the first and after the last.
type Path<'a> = &'a [(f32, f32)];

fn place(path: Path<'_>, t: f32) -> Option<f32> {
    path.windows(2).find_map(|leg| {
        let ((t0, x0), (t1, x1)) = (leg[0], leg[1]);
        (t0..t1)
            .contains(&t)
            .then(|| x0 + (x1 - x0) * (t - t0) / (t1 - t0))
    })
}

/// Whether somebody at `x`, 16 pixels wide and 60 tall, stands in the light of `(px, py)`.
fn on_them(x: Option<f32>, (px, py): (f32, f32)) -> bool {
    x.is_some_and(|x| (px - x).abs() < 8.0 && py >= 30.0)
}

/// Their shadow the way it reaches an effect: found in a camera picture twice the size, and
/// carried to the projector's.
fn shadow_at(x: Option<f32>) -> Gray {
    let (w, h) = (SIZE.0 * 2, SIZE.1 * 2);
    let flat = |v: u8| Gray::from_fn(w, h, |_, _| v);
    let expected = shadow::expected(&flat(200), &flat(10), &flat(140));
    let seen = Gray::from_fn(w, h, |cx, cy| {
        let at = ((cx as f32 + 0.5) / 2.0, (cy as f32 + 0.5) / 2.0);
        if on_them(x, at) {
            20
        } else {
            expected.get(cx, cy)
        }
    });
    let mask = shadow::mask(&seen, &expected, &ShadowSettings::default());
    shadow::to_projector(&mask, SIZE.0, SIZE.1, &|p: Vec2| Some(p * 2.0))
}

/// What a walk in front of the wall gave.
#[derive(Default)]
struct Walk {
    /// The pictures in which light fell on them.
    lit_them: u32,
    /// The most pixels that glowed while they were there, and once they had gone.
    with_them: usize,
    after: usize,
}

/// Twenty seconds of `path` before a camera `late` seconds late that says it is `told` late.
fn walk(path: Path<'_>, late: f32, told: Option<f32>) -> Walk {
    let mut trail = WarmTrail::new(SIZE.0, SIZE.1);
    let mut out = Rgba::default();
    let mut got = Walk::default();
    for i in 1..=600_u16 {
        let t = f32::from(i) * DT;
        let people = shadow_at(place(path, t - late));
        let watch = Watch {
            people: &people,
            late: told,
        };
        trail.step(Some(watch), 20.0, DT);
        trail.render(&mut out, EMBER, 1.0);
        let here = place(path, t);
        let (mut glowing, mut on) = (0, false);
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                if out.get(x, y)[3] > 0 {
                    glowing += 1;
                    on |= on_them(here, (x as f32 + 0.5, y as f32 + 0.5));
                }
            }
        }
        got.lit_them += u32::from(on);
        if here.is_some() {
            got.with_them = got.with_them.max(glowing);
        } else {
            got.after = got.after.max(glowing);
        }
    }
    got
}

/// In at the left, across, a pause, back in a hurry (72 pixels a second is [`WALK`] here), a
/// pause, and out at the right.
const TURNS_BACK: [(f32, f32); 7] = [
    (0.0, -8.0),
    (4.0, 130.0),
    (6.0, 130.0),
    (7.6, 14.8),
    (9.6, 14.8),
    (11.4, 144.0),
    (12.0, 168.0),
];

#[test]
fn somebody_who_turns_back_is_never_lit_however_late_the_camera_is() {
    for late in [0.2, 1.0, 2.0] {
        for told in [Some(late), None] {
            let got = walk(&TURNS_BACK, late, told);
            assert_eq!(got.lit_them, 0, "{late} s late, told {told:?}");
            assert!(got.after > 5000, "the trail shows after: {}", got.after);
        }
    }
    // A quick camera's trail glows behind them while they are still there.
    let quick = walk(&TURNS_BACK, 0.2, Some(0.2));
    assert!(quick.with_them > 1000, "{}", quick.with_them);
    // What the way they may have walked is for, and proof that this test sees light on them.
    assert!(walk(&TURNS_BACK, 1.0, Some(0.0)).lit_them > 0);
}

#[test]
fn somebody_who_comes_back_is_lit_only_until_the_camera_has_seen_them() {
    let back: [(f32, f32); 7] = [
        (0.0, -8.0),
        (3.0, 80.0),
        (4.5, 168.0),
        // Gone, and back six seconds later to stand in the middle.
        (4.6, 1000.0),
        (10.5, 1000.0),
        (10.6, 80.0),
        (20.0, 80.0),
    ];
    let got = walk(&back, 1.0, Some(1.0));
    assert!(got.lit_them > 0, "nothing can know they came back sooner");
    // The camera's second, a quarter to go out, and the way in.
    assert!(got.lit_them <= 40, "{} pictures", got.lit_them);
}

/// The most times in any one second that `light` went up and down by a tenth of `full`.
fn flashes(light: &[u8], full: f32) -> usize {
    let (mut low, mut high) = (f32::from(light[0]), f32::from(light[0]));
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, v) in light.iter().map(|&v| f32::from(v)).enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= 0.1 * full {
            (rising, high) = (Some(true), v);
            turns.push(i);
        } else if rising != Some(false) && high - v >= 0.1 * full {
            (rising, low) = (Some(false), v);
            turns.push(i);
        }
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + 30).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

#[test]
fn a_mask_or_a_camera_that_comes_and_goes_never_makes_a_flash() {
    let (w, h) = (32, 18);
    let body = Gray::from_fn(w, h, |x, y| {
        if (10..20).contains(&x) && y >= 4 {
            255
        } else {
            0
        }
    });
    let nobody = Gray::new(w, h);
    // About what an ember here gives, out of 255: not of full light, which none comes near.
    let full = 60.0;
    let mut brightest = 0;
    for camera_goes in [false, true] {
        for every in [1, 2, 3, 8, 15, 30, 45, 60, 90] {
            let mut trail = WarmTrail::new(w, h);
            let mut out = Rgba::default();
            let mut light = vec![Vec::new(); (w * h) as usize];
            for i in 0..720 {
                let there = i / every % 2 == 0;
                let watch = Watch {
                    people: if there { &body } else { &nobody },
                    late: Some(0.2),
                };
                let watch = (there || !camera_goes).then_some(watch);
                trail.step(watch, 20.0, DT);
                trail.render(&mut out, EMBER, 1.0);
                for (seen, px) in light.iter_mut().zip(out.data.chunks_exact(4)) {
                    seen.push(px[3]);
                }
            }
            for one in &light {
                brightest = brightest.max(one.iter().copied().max().unwrap_or(0));
                let n = flashes(one, full);
                assert!(n <= 1, "{n} a second, changing every {every} pictures");
            }
        }
    }
    assert!(brightest > 40, "it lit at all: {brightest}");
    // Proof that the count sees a flash.
    let blinks: Vec<u8> = (0..60).map(|i| if i % 6 < 3 { 60 } else { 0 }).collect();
    assert!(flashes(&blinks, full) >= 4);
}

/// A trail one second of somebody standing in the middle left, `secs` seconds after they went.
fn left_behind(secs: f32, cools: f32, dt: f32) -> WarmTrail {
    let mut trail = WarmTrail::new(SIZE.0, SIZE.1);
    let (there, nobody) = (shadow_at(Some(80.0)), shadow_at(None));
    let steps = |secs: f32| (secs / dt).round() as u32;
    for i in 0..steps(1.0 + secs) {
        let people = if i < steps(1.0) { &there } else { &nobody };
        let late = Some(0.2);
        trail.step(Some(Watch { people, late }), cools, dt);
    }
    trail
}

/// How opaque the middle of the wall is under `trail`.
fn middle(trail: &WarmTrail) -> f32 {
    let mut out = Rgba::default();
    trail.render(&mut out, EMBER, 1.0);
    f32::from(out.get(80, 60)[3])
}

#[test]
fn a_trail_cools_over_the_time_it_is_set_to_at_any_frame_rate() {
    let at = |secs, cools| middle(&left_behind(secs, cools, DT));
    assert!(at(0.9, 20.0) < 1.0, "not in the first second");
    let (warm, half, cold) = (at(4.0, 20.0), at(11.0, 20.0), at(20.0, 20.0));
    assert!(warm > 30.0, "{warm}");
    assert!(half < 0.6 * warm && half > 5.0, "{half} of {warm}");
    assert!(cold < 0.2 * warm, "{cold} of {warm}");
    assert!(at(11.0, 5.0) < 1.0 && at(11.0, 60.0) > 1.5 * half);
    for fps in [15.0, 60.0] {
        let other = left_behind(8.0, 20.0, 1.0 / fps).shown[60 * 160 + 80];
        let same = left_behind(8.0, 20.0, DT).shown[60 * 160 + 80];
        assert!((other - same).abs() < 0.03, "{other} and {same}");
    }
}

#[test]
fn no_tint_is_brighter_than_the_backlight_of_a_shadow() {
    let trail = left_behind(4.0, 60.0, DT);
    let mut out = Rgba::default();
    for tint in [
        EMBER,
        [1.0; 4],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        [9.0; 4],
    ] {
        trail.render(&mut out, tint, 5.0);
        let mut most = 0.0_f32;
        for px in out.data.chunks_exact(4) {
            let a = f32::from(px[3]) / 255.0;
            assert!(a <= 0.51, "{tint:?}: {a}");
            let part = |c: usize| (f32::from(px[c]) / 255.0 * a).powf(2.2);
            most = most.max(0.2126 * part(0) + 0.7152 * part(1) + 0.0722 * part(2));
        }
        let limit = (WASH + 0.01).powf(2.2);
        assert!(most > 0.0 && most <= limit, "{tint:?}: {most} over {limit}");
    }
    // Not a number is no light.
    trail.render(&mut out, [f32::NAN; 4], 1.0);
    assert!(out.data.iter().all(|v| *v == 0));
    trail.render(&mut out, EMBER, f32::NAN);
    assert!(out.data.iter().all(|v| *v == 0));
}

#[test]
fn with_no_camera_a_warm_spot_wanders_and_a_camera_takes_over_from_the_dark() {
    let mut trail = WarmTrail::new(SIZE.0, SIZE.1);
    let mut out = Rgba::default();
    let mut across = |trail: &mut WarmTrail, secs: u32| {
        for _ in 0..secs * 30 {
            trail.step(None, 20.0, DT);
        }
        trail.render(&mut out, EMBER, 1.0);
        let lit = out.data.chunks_exact(4).enumerate();
        let lit: Vec<usize> = lit
            .filter(|(_, px)| px[3] >= 10)
            .map(|(i, _)| i % SIZE.0 as usize)
            .collect();
        assert!(lit.len() > 100, "{} pixels", lit.len());
        lit.iter().sum::<usize>() / lit.len()
    };
    let first = across(&mut trail, 4);
    let later = across(&mut trail, 16);
    assert!(later > first + 25, "from {first} to {later}");
    // The camera comes on: what glowed was nobody's, and somebody may stand in it.
    let nobody = shadow_at(None);
    for _ in 0..60 {
        let watch = Watch {
            people: &nobody,
            late: Some(0.2),
        };
        trail.step(Some(watch), 20.0, DT);
    }
    assert!(middle(&trail) < 1.0 && trail.shown.iter().all(|v| *v <= 0.0));
}

#[test]
fn a_mask_of_another_size_puts_the_trail_out() {
    let mut trail = left_behind(4.0, 60.0, DT);
    assert!(middle(&trail) > 30.0);
    let other = Gray::new(8, 8);
    for _ in 0..10 {
        let watch = Watch {
            people: &other,
            late: Some(0.2),
        };
        trail.step(Some(watch), 60.0, DT);
    }
    assert!(trail.shown.iter().all(|v| *v <= 0.0));
}
