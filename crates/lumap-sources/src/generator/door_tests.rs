//! The light behind the door: black over the whole door, light only round it and strongest at
//! the floor, the feet that cross the gap, the dial, and the party.

use super::super::helpers::{render_tuned, Tuning};
use super::super::{render_live, size_for};
use super::*;

const LAMP: [f32; 4] = [1.0, 0.78, 0.46, 1.0];

/// The light's surface round a door 0.9 wide and 2 tall, as `behind_door` grows it, and a wide
/// cupboard 1.6 by 0.8: their pictures' sizes.
fn shapes() -> [(u32, u32); 3] {
    let grown = |w: f64, h: f64| {
        let b = REACH * w / h;
        (w * (1.0 + 2.0 * REACH)) / (h * (1.0 + 2.0 * b))
    };
    [
        size_for(GeneratorKind::SomebodysInThere, Some(grown(0.9, 2.0))),
        size_for(GeneratorKind::SomebodysInThere, Some(grown(1.6, 0.8))),
        (256, 256),
    ]
}

fn loud(hit: f32) -> AudioPulse {
    AudioPulse {
        env: 0.8,
        bass: 0.7,
        beat_phase: 0.1,
        beat_hit: hit,
    }
}

fn rgb(f: &Frame, x: u32, y: u32) -> [u8; 3] {
    let p = f.pixel(i64::from(x), i64::from(y));
    [p[0], p[1], p[2]]
}

/// The summed light of the pixels `keep` picks out, by where they are in the square measure.
fn sum(f: &Frame, c: &Canvas, keep: impl Fn(f64, f64) -> bool) -> u64 {
    let mut total = 0;
    for y in 0..c.h {
        for x in 0..c.w {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            if keep(px, py) {
                total += rgb(f, x, y).iter().map(|&b| u64::from(b)).sum::<u64>();
            }
        }
    }
    total
}

#[test]
fn the_whole_door_is_true_black_and_the_light_falls_only_round_it() {
    for (w, h) in shapes() {
        let c = Canvas::new(w, h);
        for dial in [Some(0.0), None, Some(1.0)] {
            let door = Door::on(&c, percent(dial)).unwrap();
            for t in [0.0, 3.3, 9.1, 40.7] {
                for pulse in [AudioPulse::QUIET, loud(1.0), loud(0.0)] {
                    let f = light(t, c, LAMP, pulse, dial);
                    assert_eq!((f.width, f.height), (w, h));
                    let mut lit = 0;
                    for y in 0..h {
                        for x in 0..w {
                            let (u, v) = c.uv(x, y);
                            let (px, py) = c.sq(u, v);
                            let near = DEAD * c.px;
                            let on_door = px.abs() <= door.hx + near && py.abs() <= door.hy + near;
                            let at_edge = c.border(u, v) <= c.px;
                            let p = rgb(&f, x, y);
                            if on_door || at_edge {
                                assert_eq!(p, [0, 0, 0], "{x},{y} of {w}x{h}, {dial:?}, {t}");
                            } else if p != [0, 0, 0] {
                                lit += 1;
                            }
                        }
                    }
                    assert!(lit > 50, "{w}x{h} {dial:?} at {t}: only {lit} lit");
                }
            }
        }
    }
}

#[test]
fn the_gap_along_the_floor_is_the_brightest_and_the_top_the_least() {
    let (w, h) = shapes()[0];
    let c = Canvas::new(w, h);
    let door = Door::on(&c, 10.0).unwrap();
    // A moment nobody walks past.
    let t = (0..200)
        .map(|i| f64::from(i) * 0.5)
        .find(|&t| walker(t, door).is_none())
        .unwrap();
    let f = light(t, c, [1.0; 4], AudioPulse::QUIET, None);
    let below = sum(&f, &c, |px, py| py > door.hy && px.abs() <= door.hx);
    let above = sum(&f, &c, |px, py| py < -door.hy && px.abs() <= door.hx);
    let side = sum(&f, &c, |px, py| px > door.hx && py.abs() <= door.hy) as f64;
    // Per length of edge: the floor gap and the top are as wide as the door, a side as tall.
    let per = |total: u64, long: f64| total as f64 / long;
    let (floor, top, side) = (per(below, door.hx), per(above, door.hx), side / door.hy);
    assert!(
        floor > side && side > top && top > 0.0,
        "{floor} {side} {top}"
    );
}

#[test]
fn somebody_walks_past_pauses_and_goes_and_their_feet_darken_the_gap() {
    let (w, h) = shapes()[0];
    let c = Canvas::new(w, h);
    let door = Door::on(&c, 10.0).unwrap();
    // In every stretch of WALK_EVERY seconds somebody walks past once, for WALK_TAKES.
    for slot in 0..6 {
        let from = f64::from(slot) * WALK_EVERY;
        let seen = (0..1400)
            .map(|i| from + f64::from(i) * 0.01)
            .filter(|&t| walker(t, door).is_some())
            .count();
        let want = (WALK_TAKES / 0.01) as usize;
        assert!(seen.abs_diff(want) <= 2, "slot {slot}: {seen}");
    }
    // While they stand still, a foot's shadow darkens the floor gap where it is.
    let (t, feet) = (0..20_000)
        .map(|i| f64::from(i) * 0.01)
        .find_map(|t| {
            walker(t, door)
                .filter(|f| f.dark == [1.0, 1.0] && f.x.abs() < 0.3 * door.hx)
                .map(|f| (t, f))
        })
        .unwrap();
    let nobody = (0..2000)
        .map(|i| t + f64::from(i) * 0.05)
        .find(|&t| walker(t, door).is_none())
        .unwrap();
    let foot = feet.x - 0.5 * feet.apart;
    let under = |f: &Frame| {
        sum(f, &c, |px, py| {
            py > door.hy && py < door.hy + door.spill && (px - foot).abs() < 0.03 * door.hx
        })
    };
    let with = under(&light(t, c, [1.0; 4], AudioPulse::QUIET, None));
    let without = under(&light(nobody, c, [1.0; 4], AudioPulse::QUIET, None));
    assert!(
        (with as f64) < 0.5 * without as f64,
        "{with} under a foot, {without} without"
    );
}

#[test]
fn the_dial_spills_the_light_further() {
    let (w, h) = shapes()[0];
    let c = Canvas::new(w, h);
    let count = |dial| {
        let f = light(0.25, c, [1.0; 4], AudioPulse::QUIET, Some(dial));
        f.rgba
            .chunks_exact(4)
            .filter(|p| p[..3] != [0, 0, 0])
            .count()
    };
    let (near, mid, far) = (count(0.0), count(0.35), count(1.0));
    assert!(near < mid && mid < far, "{near} {mid} {far}");
    assert_eq!(percent(Some(0.0)), 2.0);
    assert_eq!(percent(Some(1.0)), 25.0);
    assert_eq!(percent(None), 10.0);
}

#[test]
fn told_its_default_or_nothing_it_draws_as_a_render_does() {
    let (w, h) = shapes()[1];
    let kind = GeneratorKind::SomebodysInThere;
    let default = kind.dial().unwrap().default;
    for t in [0.0, 5.5] {
        let plain = render_live(kind, t, LAMP, w, h, AudioPulse::QUIET);
        let told = render_tuned(
            kind,
            t,
            LAMP,
            w,
            h,
            AudioPulse::QUIET,
            Tuning {
                dial: Some(default),
                hour: None,
            },
        );
        assert_eq!(plain.rgba, told.rgba, "{t}");
        let nothing = render_tuned(kind, t, LAMP, w, h, AudioPulse::QUIET, Tuning::default());
        assert_eq!(plain.rgba, nothing.rgba, "{t}");
    }
}

#[test]
fn with_music_it_is_a_party_and_when_it_stops_one_lamp_again() {
    let (w, h) = shapes()[0];
    let c = Canvas::new(w, h);
    let lamp = light(1.0, c, LAMP, AudioPulse::QUIET, None);
    // A quiet lamp is its tint: never bluer than the tint lets it be.
    let blue_of = |f: &Frame| {
        f.rgba
            .chunks_exact(4)
            .filter(|p| p[0] > 40)
            .map(|p| f64::from(p[2]) / f64::from(p[0]))
            .fold(0.0, f64::max)
    };
    assert!(blue_of(&lamp) < 0.5, "{}", blue_of(&lamp));
    // A party turns colours over time (one of them is blue) and flares on the beat.
    let party: Vec<Frame> = (0..10)
        .map(|i| light(f64::from(i) * 2.0, c, LAMP, loud(0.0), None))
        .collect();
    assert!(party.iter().any(|f| blue_of(f) > 0.9));
    let total = |f: &Frame| f.rgba.iter().map(|&b| u64::from(b)).sum::<u64>();
    let hit = light(1.0, c, LAMP, loud(1.0), None);
    let between = light(1.0, c, LAMP, loud(0.0), None);
    assert!(total(&hit) > total(&between));
    // Many feet shuffle: at a party there are always people in there.
    let door = Door::on(&c, 10.0).unwrap();
    assert!(dancers(3.0, door, 1.0).iter().all(Option::is_some));
    assert!(dancers(3.0, door, 0.0).iter().all(Option::is_none));
    // The song stops: the same lamp as before it started.
    assert_eq!(light(1.0, c, LAMP, AudioPulse::QUIET, None).rgba, lamp.rgba);
}

#[test]
fn every_look_frame_is_the_same_for_the_same_moment() {
    let (w, h) = shapes()[2];
    let c = Canvas::new(w, h);
    let a = light(12.34, c, LAMP, loud(0.5), Some(0.6));
    let b = light(12.34, c, LAMP, loud(0.5), Some(0.6));
    assert_eq!(a.rgba, b.rgba);
}

#[test]
fn somebody_passing_dims_the_sides_and_the_top_where_they_are() {
    let (w, h) = shapes()[0];
    let c = Canvas::new(w, h);
    let door = Door::on(&c, 10.0).unwrap();
    // Standing just inside the right-hand side: its gap dims, low down most, and the top above.
    let body = Some(Body {
        x: door.hx,
        there: 1.0,
    });
    let side = (door.hx + 0.25 * door.spill, 0.5 * door.hy);
    let top = (door.hx * 0.9, -door.hy - 0.3 * door.spill);
    for (px, py) in [side, top] {
        let alone = lit(px, py, door, c.px, &[], None);
        let passed = lit(px, py, door, c.px, &[], body);
        assert!(alone > 0.05, "{px},{py}");
        assert!(passed < 0.6 * alone, "{passed} with, {alone} without");
    }
    // The far side and the far end of the top are as bright as ever.
    let far = (-door.hx - 0.25 * door.spill, 0.5 * door.hy);
    assert!(
        (lit(far.0, far.1, door, c.px, &[], body) - lit(far.0, far.1, door, c.px, &[], None)).abs()
            < 0.02
    );
    // Somebody who has not come in front of the door yet casts nothing: they appear softly.
    let outside = Feet {
        x: door.off(),
        apart: 0.0,
        dark: [1.0; 2],
    };
    assert_eq!(Body::of(outside, door).there, 0.0);
    let middle = Feet { x: 0.0, ..outside };
    assert_eq!(Body::of(middle, door).there, 1.0);
}

#[test]
fn whoever_walks_past_comes_in_and_goes_out_beyond_the_door_where_nothing_shows() {
    let (w, h) = shapes()[0];
    let door = Door::on(&Canvas::new(w, h), 10.0).unwrap();
    for slot in 0..8 {
        let from = f64::from(slot) * WALK_EVERY;
        let times: Vec<f64> = (0..1400)
            .map(|i| from + f64::from(i) * 0.01)
            .filter(|&t| walker(t, door).is_some())
            .collect();
        let first = walker(times[0], door).unwrap();
        let last = walker(*times.last().unwrap(), door).unwrap();
        for f in [first, last] {
            assert!(f.x.abs() > 0.99 * door.off() - 0.05 * door.hx, "{f:?}");
            assert!(Body::of(f, door).there < 0.01);
        }
    }
}
