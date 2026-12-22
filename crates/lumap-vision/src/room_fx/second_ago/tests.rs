#![allow(clippy::unwrap_used)]

use super::figures::STEP;
use super::*;
use crate::room_features::FeatureKind;
use crate::room_fx::fx_kit::CALLED;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};

const W: u32 = 320;
const H: u32 = 180;
const DT: f64 = 1.0 / 30.0;

/// A wall with a door on the left and a wardrobe on the right.
fn room() -> RoomFields {
    let edges = Gray::from_fn(W, H, |x, y| {
        let door = (x == 20 || x == 80) && y > 30 || y == 30 && (20..=80).contains(&x);
        let wardrobe =
            [220, 260, 300].contains(&x) && y > 24 || y == 24 && (220..=300).contains(&x);
        u8::from(door || wardrobe) * 255
    });
    fields((W, H), Some(&edges), None, None, &[])
}

/// Somebody 40 wide in front of the wall with their middle at `x`, their hand up or not.
fn person(x: u32, hand_up: bool) -> Gray {
    let mut out = Gray::new(W, H);
    stand_in(&mut out, x, hand_up);
    out
}

fn stand_in(mask: &mut Gray, x: u32, hand_up: bool) {
    let mut fill = |left: u32, right: u32, top: u32, low: u32| {
        for y in top..low {
            for px in left..right {
                mask.set(px, y, 255);
            }
        }
    };
    fill(x - 8, x + 8, 64, 88);
    fill(x - 20, x + 20, 88, H);
    if hand_up {
        fill(x - 10, x, 40, 88);
    }
}

fn drive(people: Option<&Gray>) -> Drive<'_> {
    Drive {
        color: [1.0, 0.4, 0.15, 1.0],
        people,
        dt: DT,
        ..Drive::default()
    }
}

/// Runs `effect` for `seconds` with the same thing in front of it.
fn run(effect: &mut SecondAgo, fields: &RoomFields, seconds: f64, d: &Drive<'_>) -> Rgba {
    let mut out = Rgba::default();
    for _ in 0..(seconds / DT).round() as u32 {
        effect.render(&mut out, fields, d, None);
    }
    out
}

/// The light in a part of the picture, each channel by itself.
fn light_in(out: &Rgba, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> [f32; 3] {
    let mut sum = [0.0; 3];
    for y in y {
        for x in x.clone() {
            let i = ((y * out.width + x) * 4) as usize;
            let px = &out.data[i..i + 4];
            for (s, v) in sum.iter_mut().zip(px) {
                *s += f32::from(*v) * f32::from(px[3]) / 65025.0;
            }
        }
    }
    sum
}

fn all_light(out: &Rgba) -> f32 {
    light_in(out, 0..out.width, 0..out.height).iter().sum()
}

/// How many pixels of a part of the picture are clearly another colour in `b`.
fn changed(a: &Rgba, b: &Rgba, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> usize {
    let at = |out: &Rgba, x: u32, y: u32, c: usize| {
        let i = ((y * W + x) * 4) as usize;
        i32::from(out.data[i + c]) * i32::from(out.data[i + 3]) / 255
    };
    y.flat_map(|y| x.clone().map(move |x| (x, y)))
        .filter(|(x, y)| (0..3).any(|c| (at(a, *x, *y, c) - at(b, *x, *y, c)).abs() > 60))
        .count()
}

#[test]
fn a_raised_hand_reaches_each_figure_a_step_later_than_the_one_before() {
    let blank = fields((W, H), None, None, None, &[]);
    let (down, up) = (person(160, false), person(160, true));
    let mut a = SecondAgo::new(&blank, 1);
    run(&mut a, &blank, 3.0, &drive(Some(&down)));
    let mut b = a.clone();
    // When each place first shows the hand: round the person, and one and two figures along.
    let places = [130..190, 194..212, 242..260];
    let mut first: [Option<f64>; 3] = [None; 3];
    let (mut still, mut moved) = (Rgba::default(), Rgba::default());
    for frame in 1..=60 {
        a.render(&mut still, &blank, &drive(Some(&down)), None);
        b.render(&mut moved, &blank, &drive(Some(&up)), None);
        for (first, x) in first.iter_mut().zip(&places) {
            if first.is_none() && changed(&still, &moved, x.clone(), 34..62) >= 10 {
                *first = Some(f64::from(frame) * DT);
            }
        }
    }
    let [now, one, two] = first.map(Option::unwrap);
    let step = f64::from(STEP);
    assert!(now < 0.3, "round the person it is there at once: {now}");
    assert!(
        one > now + step * 0.4 && one < now + step * 1.6,
        "{first:?}"
    );
    assert!(
        two > one + step * 0.5 && two < one + step * 1.6,
        "{first:?}"
    );
}

#[test]
fn the_slices_end_at_the_real_edges() {
    let effect = SecondAgo::new(&room(), 1);
    // The door, both sides of the wardrobe, and the wall round them.
    assert!((4..=8).contains(&effect.pieces()), "{}", effect.pieces());
    let at = |x: usize| effect.panes.at(x, 100);
    assert_eq!(at(30), at(70), "the door is one piece");
    for (a, b) in [(50, 150), (240, 280), (150, 240)] {
        assert_ne!(at(a), at(b), "{a} and {b} have an edge between them");
    }
    // The runs of a column cover it from top to bottom.
    for x in [0, 50, 240, W as usize - 1] {
        let runs = effect.panes.runs(x);
        assert_eq!(runs.first().unwrap().from, 0);
        assert_eq!(u32::from(runs.last().unwrap().to), H);
        assert!(runs.windows(2).all(|r| r[0].to == r[1].from));
    }
    let blank = fields((W, H), None, None, None, &[]);
    assert_eq!(SecondAgo::new(&blank, 1).pieces(), 1);
}

#[test]
fn with_nobody_there_the_ribbon_drifts_and_there_is_no_figure() {
    let room = room();
    let nobody = Gray::new(W, H);
    let (mut watched, mut blind) = (SecondAgo::new(&room, 1), SecondAgo::new(&room, 1));
    let a = run(&mut watched, &room, 4.0, &drive(Some(&nobody)));
    let b = run(&mut blind, &room, 4.0, &drive(None));
    assert_eq!(a, b, "no camera and nobody are the same picture");
    assert!(!watched.anybody());
    assert!(lit(&a) > 1000 && clear_is_black(&a));
    // It moves by itself, and stays below the light of a picture with somebody in it.
    let later = run(&mut watched, &room, 2.0, &drive(Some(&nobody)));
    assert_ne!(a, later);
    let somebody = run(&mut watched, &room, 3.0, &drive(Some(&person(150, false))));
    assert!(all_light(&somebody) > all_light(&later) * 1.3);
}

#[test]
fn whoever_leaves_or_a_camera_that_stops_runs_out_through_the_slices_and_is_forgotten() {
    let room = room();
    let mut effect = SecondAgo::new(&room, 1);
    let there = person(150, false);
    run(&mut effect, &room, 3.0, &drive(Some(&there)));
    // One picture without them is a picture the camera dropped.
    run(&mut effect, &room, DT, &drive(Some(&Gray::new(W, H))));
    assert!(effect.past.company());
    run(&mut effect, &room, DT, &drive(Some(&there)));
    // Now it says nothing more: they are gone at once, the past still shows them.
    run(&mut effect, &room, 0.6, &drive(None));
    assert!(!effect.past.company() && effect.anybody());
    run(&mut effect, &room, 4.0, &drive(None));
    assert!(!effect.anybody(), "nothing of them is kept");
}

#[test]
fn lamps_light_up_where_they_stand_in_their_own_colours() {
    let room = room();
    let places = [
        ([50.0, 60.0], [1.0, 0.1, 0.1]),
        ([150.0, 120.0], [0.1, 1.0, 0.1]),
        ([280.0, 50.0], [0.1, 0.2, 1.0]),
    ];
    for count in [1, 3] {
        let lamps: Lamps = (0u8..)
            .zip(places)
            .take(count)
            .map(|(number, (pos, rgb))| Lamp {
                number,
                pos,
                rgb,
                ..Lamp::default()
            })
            .collect();
        let with = Drive {
            lamps,
            ..drive(None)
        };
        let out = run(&mut SecondAgo::new(&room, 1), &room, 3.0, &with);
        for (own, (pos, _)) in places.iter().take(count).enumerate() {
            let (x, y) = (pos[0] as u32, pos[1] as u32);
            let there = light_in(&out, x - 5..x + 5, y - 5..y + 5);
            for (c, v) in there.iter().enumerate().filter(|(c, _)| *c != own) {
                assert!(
                    there[own] > v * 1.2,
                    "lamp {own} of {count}, {c}: {there:?}"
                );
            }
        }
        assert!(clear_is_black(&out));
    }
}

#[test]
fn a_pulled_trigger_sends_light_out_over_the_edges() {
    let room = room();
    let lamp = |trigger| Drive {
        lamps: Lamps::from_iter([Lamp {
            pos: [150.0, 100.0],
            rgb: [0.1, 0.2, 1.0],
            trigger,
            ..Lamp::default()
        }]),
        ..drive(None)
    };
    let mut effect = SecondAgo::new(&room, 1);
    run(&mut effect, &room, 3.0, &lamp(0.0));
    let mut quiet = effect.clone();
    run(&mut effect, &room, DT, &lamp(1.0));
    run(&mut quiet, &room, DT, &lamp(0.0));
    // At the wardrobe's near side, a fifth of the wall away, half a second later.
    let near = |out: &Rgba| light_in(out, 218..223, 100..170)[2];
    let mut most = 0.0_f32;
    for _ in 0..24 {
        let a = run(&mut effect, &room, DT, &lamp(0.0));
        let b = run(&mut quiet, &room, DT, &lamp(0.0));
        most = most.max(near(&a) - near(&b));
    }
    assert!(most > 20.0, "{most}");
}

#[test]
fn a_beat_runs_out_through_the_slices_and_never_flashes_the_wall() {
    let room = room();
    let there = person(150, false);
    let mut effect = SecondAgo::new(&room, 1);
    run(&mut effect, &room, 3.0, &drive(Some(&there)));
    let mut quiet = effect.clone();
    let mut answered = false;
    for frame in 0..15 {
        let pulse = (-frame as f32 / 5.0).exp();
        let beat = Drive {
            audio: pulse,
            raw_beat: pulse,
            ..drive(Some(&there))
        };
        let a = run(&mut effect, &room, DT, &beat);
        let b = run(&mut quiet, &room, DT, &drive(Some(&there)));
        answered |= a != b;
        assert!(all_light(&a) < all_light(&b) * 1.35, "frame {frame}");
    }
    assert!(answered);
}

#[test]
fn the_big_moment_brings_every_slice_to_now_and_none_runs_backwards_after() {
    let room = room();
    let there = person(150, false);
    let mut effect = SecondAgo::new(&room, 1);
    run(&mut effect, &room, 3.0, &drive(Some(&there)));
    assert!((effect.apart() - 1.0).abs() < 1e-6);
    let call = Drive {
        raw_beat: CALLED,
        ..drive(Some(&there))
    };
    run(&mut effect, &room, DT, &call);
    run(&mut effect, &room, 0.6, &drive(Some(&there)));
    assert!(effect.apart() < 1e-6, "all of them show now");
    let oldest = STEP * 6.0 + 0.24;
    let mut last = effect.apart();
    for _ in 0..200 {
        run(&mut effect, &room, DT, &drive(Some(&there)));
        let grown = (effect.apart() - last) * oldest;
        assert!(grown <= DT as f32 + 1e-4, "a slice ran backwards: {grown}");
        last = effect.apart();
    }
    assert!((effect.apart() - 1.0).abs() < 1e-6, "and apart again");
}

#[test]
fn two_people_each_have_their_side_of_the_wall_and_a_colour_of_their_own() {
    let blank = fields((W, H), None, None, None, &[]);
    let mut both = person(80, false);
    stand_in(&mut both, 240, false);
    let mut effect = SecondAgo::new(&blank, 1);
    let out = run(&mut effect, &blank, 4.0, &drive(Some(&both)));
    let now = effect.past.when(0.0);
    let here = (0..MOST_PEOPLE).filter(|w| effect.past.stand(now, *w).here);
    assert_eq!(here.count(), 2);
    let (a, b) = (
        light_in(&out, 100..150, 100..170),
        light_in(&out, 170..220, 100..170),
    );
    // Warm on the left, its opposite on the right.
    assert!(a[0] > a[2] * 1.2 || b[0] > b[2] * 1.2, "{a:?} {b:?}");
    let (warm, cold) = (a[0] / (a[2] + 1.0), b[0] / (b[2] + 1.0));
    assert!(warm.max(cold) > warm.min(cold) * 1.5, "{a:?} {b:?}");
}

#[test]
fn no_light_falls_on_the_person() {
    let room = room();
    let there = person(150, false);
    let out = run(
        &mut SecondAgo::new(&room, 1),
        &room,
        3.0,
        &drive(Some(&there)),
    );
    let on: f32 = light_in(&out, 138..162, 100..170).iter().sum();
    let beside: f32 = light_in(&out, 172..196, 100..170).iter().sum();
    assert!(on * 10.0 < beside, "{on} on them, {beside} beside them");
}

#[test]
fn the_backlight_is_never_darker_than_the_camera_counts_on() {
    let room = room();
    let dark = Gray::new(32, 18);
    let there = person(150, true);
    let mut effect = SecondAgo::new(&room, 1);
    let mut out = Rgba::default();
    for _ in 0..90 {
        effect.render(&mut out, &room, &drive(Some(&there)), Some(&dark));
    }
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            let px = &out.data[i..i + 4];
            let light = |c: usize| f32::from(px[c]) * f32::from(px[3]) / 65025.0;
            let luma = 0.2126 * light(0) + 0.7152 * light(1) + 0.0722 * light(2);
            let wall = WASH * pool_falloff(x, y, W, H);
            // The pool is laid cell by cell, so its slope may be a little off.
            assert!(luma > wall - 0.03, "({x}, {y}): {luma} under {wall}");
        }
    }
    assert_eq!(&out.data[..4], &[0; 4], "and the corners stay black");
    // Where nobody watches there is none.
    effect.render(&mut out, &room, &drive(Some(&there)), None);
    assert!(clear_is_black(&out));
    assert!(lit(&out) < (W * H) as usize);
}

#[test]
fn clutter_kept_dark_gets_no_light() {
    let clutter = [feature(FeatureKind::Clutter, 0.4, 0.2, 0.6, 0.8)];
    let room = fields((W, H), None, None, None, &clutter);
    let there = person(60, false);
    let mut d = drive(Some(&there));
    let middle = |out: &Rgba| -> f32 { light_in(out, 150..170, 70..110).iter().sum() };
    let kept = run(&mut SecondAgo::new(&room, 1), &room, 3.0, &d);
    d.respect_clutter = false;
    let lit = run(&mut SecondAgo::new(&room, 1), &room, 3.0, &d);
    assert!(middle(&lit) > 1.0);
    assert!(middle(&kept) < middle(&lit) * 0.05);
}

#[test]
fn the_same_film_is_the_same_picture_and_nothing_grows() {
    let room = room();
    let film = |effect: &mut SecondAgo| {
        let mut out = Rgba::default();
        for i in 0..240u32 {
            let there = person(100 + i / 3, i / 10 % 2 == 0);
            effect.render(&mut out, &room, &drive(Some(&there)), None);
        }
        out
    };
    let (mut a, mut b) = (SecondAgo::new(&room, 5), SecondAgo::new(&room, 5));
    a.render(&mut Rgba::default(), &room, &drive(None), None);
    b.render(&mut Rgba::default(), &room, &drive(None), None);
    let holds = a.capacity();
    assert_eq!(film(&mut a), film(&mut b));
    assert_eq!(a.capacity(), holds);
}

#[test]
fn a_room_of_another_size_or_none_draws_nothing_and_does_not_fall_over() {
    let none = RoomFields::default();
    let mut out = Rgba::default();
    let mut effect = SecondAgo::new(&none, 1);
    effect.render(&mut out, &none, &drive(None), None);
    assert_eq!((out.width, out.height), (0, 0));
    let mut effect = SecondAgo::new(&room(), 1);
    effect.render(&mut out, &none, &drive(None), None);
    assert_eq!(lit(&out), 0);
    // A mask of another size is no mask.
    let small = Gray::from_fn(8, 8, |_, _| 255);
    effect.render(&mut out, &room(), &drive(Some(&small)), None);
    assert!(!effect.anybody());
}
