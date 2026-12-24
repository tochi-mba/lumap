#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::balls::{feel, roll, slope};
use super::*;
use std::f64::consts::PI;

const W: u32 = 320;
const H: u32 = 180;

/// Runs `world` for `seconds` at thirty frames a second, calling `each` after every frame.
fn run(world: &mut World, seconds: f64, mut each: impl FnMut(&mut World)) {
    for _ in 0..(seconds * 30.0).round() as usize {
        each(world);
        world.step(1.0 / 30.0);
    }
}

/// Bars and a band across the part of the frame balls are launched into.
fn barred_room() -> Gray {
    Gray::from_fn(W, H, |x, y| {
        if x % 40 < 12 || (60..80).contains(&y) {
            255
        } else {
            0
        }
    })
}

#[test]
fn balls_take_to_the_air_once_the_room_is_set_and_never_inside_an_edge() {
    let mut placed = World::new(W, H, Kind::Bounce, 11);
    assert!(placed.is_empty(), "nothing launches before the room is set");
    placed.set_static(&barred_room());
    placed.launch_balls();
    assert_eq!(placed.len(), 14);
    for b in &placed.balls {
        let (cx, cy) = (placed.grid.col(b.p.x), placed.grid.row(b.p.y));
        assert_eq!(placed.grid.solid_at(cx, cy), 0, "inside an edge: {:?}", b.p);
    }
    // Through the door everyone uses: the first step launches them, and nothing is thrown
    // out of an edge at full speed (a launch is at most half the height a second).
    let mut world = World::new(W, H, Kind::Bounce, 11);
    world.set_static(&barred_room());
    world.step(STEP);
    assert_eq!(world.len(), 14);
    assert_eq!(world.kind(), Kind::Bounce);
    for b in &world.balls {
        assert!(b.v.length() < 0.55 * f64::from(H), "thrown: {:?}", b.v);
    }
    // A second step launches nobody else.
    world.step(STEP);
    assert_eq!(world.len(), 14);
}

#[test]
fn the_same_seed_and_inputs_give_the_same_run() {
    for kind in [Kind::Snow, Kind::Bounce, Kind::Marble] {
        let (mut a, mut b) = (World::new(W, H, kind, 4), World::new(W, H, kind, 4));
        a.set_static(&barred_room());
        b.set_static(&barred_room());
        run(&mut a, 2.0, |_| {});
        run(&mut b, 2.0, |_| {});
        assert!(!a.is_empty(), "{kind:?}");
        let (pa, pb): (Vec<Vec2>, Vec<Vec2>) = (a.positions().collect(), b.positions().collect());
        assert_eq!(pa, pb, "{kind:?}");
        let mut out = Rgba::default();
        a.render(&mut out, [1.0, 0.8, 0.6, 1.0], 0.5);
        assert_eq!((out.width, out.height), (W, H));
        // Balls and marbles are drawn by the effects that own them.
        let lit = out.data.chunks_exact(4).any(|p| p[3] > 0);
        assert_eq!(lit, kind == Kind::Snow, "{kind:?}");
    }
}

#[test]
fn snow_settles_on_a_shadow_and_falls_again_when_it_leaves() {
    let (w, h) = (160u32, 90u32);
    let mut world = World::new(w, h, Kind::Snow, 3);
    // Somebody's shoulders: a block across the middle of the frame.
    let shadow = Gray::from_fn(w, h, |x, y| {
        if (40..120).contains(&x) && (50..60).contains(&y) {
            255
        } else {
            0
        }
    });
    run(&mut world, 10.0, |world| world.set_dynamic(&shadow));
    let resting: Vec<Vec2> = world
        .snow
        .iter()
        .filter(|f| f.rest.is_some())
        .map(|f| Vec2::new(f.x, f.y))
        .collect();
    assert!(resting.len() >= 10, "only {} settled", resting.len());
    for p in &resting {
        assert!(p.y < 50.0, "settled inside the shadow: {p:?}");
        assert!((38.0..122.0).contains(&p.x), "settled on nothing: {p:?}");
    }
    // The shadow walks away: nothing holds the snow, and every flake falls again.
    let clear = Gray::new(w, h);
    run(&mut world, 2.0, |world| world.set_dynamic(&clear));
    assert_eq!(world.snow.iter().filter(|f| f.rest.is_some()).count(), 0);
    assert!(world.grid.rest.iter().all(|&r| r == 0));
}

#[test]
fn flakes_come_in_sizes_and_settle_off_the_grid() {
    let mut world = World::new(W, H, Kind::Snow, 9);
    run(&mut world, 1.0, |_| {});
    assert!(world.len() > 50);
    let sizes: Vec<f64> = world.snow.iter().map(|f| f.size).collect();
    let (small, big) = sizes
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)));
    assert!((0.6..=1.5).contains(&small) && (0.6..=1.5).contains(&big));
    assert!(big - small > 0.3, "all one size: {small}..{big}");
    assert!(world.snow.iter().any(|f| f.off.0.abs() > 0.05));
    assert!(world
        .snow
        .iter()
        .all(|f| f.off.0.abs() <= 0.45 && f.off.1.abs() <= 0.3));
}

#[test]
fn a_resting_marble_is_kept_rolling_downhill_or_the_way_it_was_heading() {
    let mut world = World::new(W, H, Kind::Marble, 5);
    let h = f64::from(H);
    let up = Vec2::new(0.0, -1.0);
    let mut b = world.new_ball(Vec2::new(100.0, 50.0), Vec2::ZERO);
    // Level and still: its phase picks a side, and it keeps to it.
    roll(&mut b, up, h);
    let first = b.v.x;
    assert!(first != 0.0 && b.v.y.abs() < 1e-12, "{:?}", b.v);
    assert_eq!(first < 0.0, b.phase < PI);
    roll(&mut b, up, h);
    assert!(b.v.x.abs() > first.abs() && (b.v.x < 0.0) == (first < 0.0));
    // Never pushed past a walking pace.
    b.v = Vec2::new(0.5 * h, 0.0);
    roll(&mut b, up, h);
    assert_eq!(b.v, Vec2::new(0.5 * h, 0.0));
    // A slope falling to the right pushes it right and down, whatever it was doing.
    b.v = Vec2::new(-1.0, 0.0);
    roll(&mut b, Vec2::new(0.6, -0.8), h);
    assert!(b.v.x > -1.0 && b.v.y > 0.0, "{:?}", b.v);
    // A wall holds nothing up.
    b.v = Vec2::ZERO;
    roll(&mut b, Vec2::new(1.0, 0.0), h);
    assert_eq!(b.v, Vec2::ZERO);
}

/// A one-pixel line falling three pixels in every eight to the right, as an edge map draws it:
/// in steps.
fn stairs(from: u32, to: u32) -> Gray {
    Gray::from_fn(W, H, |x, y| {
        if (from..to).contains(&x) && y == 40 + (x - 20) * 3 / 8 {
            255
        } else {
            0
        }
    })
}

#[test]
fn a_staircase_of_pixels_reads_as_one_ramp() {
    let mut world = World::new(W, H, Kind::Marble, 5);
    world.set_static(&stairs(20, 300));
    // The ramp's own normal: up and a little to the right.
    let want = Vec2::new(3.0, -8.0) * (1.0 / 73.0_f64.sqrt());
    for x in 100..116u32 {
        let on_line = f64::from(40 + (x - 20) * 3 / 8) + 0.5;
        let p = Vec2::new(f64::from(x) + 0.5, on_line - 2.7);
        let n = slope(&world.grid, p, 2.7 * 2.5).unwrap();
        assert!(n.distance(want) < 0.08, "x={x}: {n:?}");
    }
    assert!(slope(&world.grid, Vec2::new(160.0, 10.0), 6.0).is_none());
}

#[test]
fn marbles_roll_down_a_staircase_and_fly_off_its_end() {
    let mut world = World::new(W, H, Kind::Marble, 5);
    // Every marble is dropped over the ramp; it ends at x = 240.
    world.set_static(&stairs(20, 240));
    let mut flew = false;
    run(&mut world, 30.0, |world| {
        flew |= world
            .balls
            .iter()
            .any(|b| b.p.x > 245.0 && b.v.x > 0.2 * f64::from(H));
    });
    assert!(flew, "no marble rolled off the end of the ramp");
    assert!(world.len() <= MAX_MARBLES);
}

#[test]
fn marbles_roll_off_the_end_of_a_level_ledge() {
    let mut world = World::new(W, H, Kind::Marble, 5);
    // A level shelf under every spot a marble is dropped at, with room to fall past its ends.
    let shelf = Gray::from_fn(W, H, |x, y| {
        if (16..304).contains(&x) && (90..92).contains(&y) {
            255
        } else {
            0
        }
    });
    world.set_static(&shelf);
    let mut deepest = 0.0_f64;
    run(&mut world, 40.0, |world| {
        for b in &world.balls {
            deepest = deepest.max(b.p.y);
        }
    });
    assert!(
        deepest > 100.0,
        "every marble stayed on the shelf: {deepest}"
    );
}

#[test]
fn a_shadow_that_covers_a_marble_shoves_it_out_and_an_edge_only_lets_it_go() {
    let block = Gray::from_fn(W, H, |x, y| {
        if (100..200).contains(&x) && (60..140).contains(&y) {
            255
        } else {
            0
        }
    });
    let mut world = World::new(W, H, Kind::Marble, 5);
    world.set_dynamic(&block);
    let mut b = world.new_ball(Vec2::new(105.5, 100.5), Vec2::ZERO);
    assert!(world.move_ball(&mut b, feel(Kind::Marble)));
    assert!(b.p.x < 100.0, "still inside the shadow: {:?}", b.p);
    assert!(b.v.x < -10.0, "not shoved away: {:?}", b.v);
    // The same block as part of the room: let go of, without the kick.
    let mut room = World::new(W, H, Kind::Marble, 5);
    room.set_static(&block);
    let mut b = room.new_ball(Vec2::new(105.5, 100.5), Vec2::ZERO);
    assert!(room.move_ball(&mut b, feel(Kind::Marble)));
    assert!(b.p.x < 100.0);
    assert!(b.v.length() < 2.0, "kicked out of an edge: {:?}", b.v);
    // Snow piles on the same shadow instead (the grid marks it for both).
    assert!(world.grid.blocked(150, 100) && !world.grid.blocked(50, 100));
}

#[test]
fn stepping_ignores_bad_time_and_caps_a_long_gap() {
    let mut world = World::new(W, H, Kind::Snow, 1);
    world.step(f64::NAN);
    world.step(-1.0);
    world.step(0.0);
    assert!(world.is_empty());
    // A ten second gap runs half a second and drops the rest.
    world.step(10.0);
    assert!((world.time - 0.5).abs() < 1e-9, "{}", world.time);
    assert!(world.pending <= STEP);
}
