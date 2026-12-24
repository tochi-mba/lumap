//! The river at 640 by 360, where a pixel is a unit.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fields::Field;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};

const SIZE: (u32, u32) = (640, 360);
const DT: f32 = 1.0 / 30.0;
const RED: [f32; 3] = [1.0, 0.1, 0.1];
const BLUE: [f32; 3] = [0.2, 0.4, 1.0];

/// A shelf across the middle left and a box that stands off the wall on the right.
fn room() -> RoomFields {
    let relief = Field::from_fn(SIZE.0, SIZE.1, |x, y| {
        if (400..520).contains(&x) && (150..240).contains(&y) {
            0.8
        } else {
            0.0
        }
    });
    let shelf = feature(FeatureKind::Ledge, 0.2, 0.4, 0.5, 0.43);
    fields(SIZE, None, Some(&relief), None, &[shelf])
}

fn bare() -> RoomFields {
    fields(SIZE, None, None, None, &[])
}

fn nobody() -> Gray {
    Gray::new(SIZE.0, SIZE.1)
}

/// A hand at `at`, held down `held`.
fn hand(number: u8, at: [f32; 2], rgb: [f32; 3], held: f32) -> Lamp {
    Lamp {
        number,
        pos: at,
        rgb,
        trigger: held,
        held,
        shake: 0.0,
    }
}

/// Draws a bank along `path` with one hand, a few units a frame, and lets go.
fn draw(river: &mut River, fields: &RoomFields, number: u8, path: &[[f32; 2]]) {
    let people = nobody();
    let mut drive = Drive::quiet(fields, &people, 0.75);
    for ends in path.windows(2) {
        for k in 0..=12 {
            let t = k as f32 / 12.0;
            let at = std::array::from_fn(|i| ends[0][i] + (ends[1][i] - ends[0][i]) * t);
            drive.lamps = Lamps::from_iter([hand(number, at, RED, 1.0)]);
            river.step(&drive, DT);
        }
    }
    drive.lamps = Lamps::default();
    river.step(&drive, DT);
}

fn run(river: &mut River, fields: &RoomFields, seconds: f32) {
    let people = nobody();
    let drive = Drive::quiet(fields, &people, 0.75);
    for _ in 0..(seconds / DT).round() as usize {
        river.step(&drive, DT);
    }
}

#[test]
fn water_never_enters_a_thing_and_no_drop_is_lost_or_made() {
    let fields = room();
    let people = nobody();
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut river = River::new(&fields, 7);
    let mut most = 0;
    for _ in 0..300 {
        river.step(&drive, DT);
        let [on, waiting] = river.drops();
        assert_eq!(on + waiting, DROPS);
        most = most.max(on);
        for p in river.places() {
            let (far, _) = river.bed.at(p);
            assert!(far > 0.0, "a drop at {p:?} is {far} inside something");
        }
    }
    assert!(most > 100, "the river runs: {most}");
}

#[test]
fn a_hollow_of_banks_fills_and_then_spills() {
    let fields = bare();
    let mut river = River::new(&fields, 3);
    let x = river.spring;
    // A cup under the spring, wide enough for the water to lean on its way.
    let (l, r) = (x - 80.0, x + 80.0);
    draw(
        &mut river,
        &fields,
        0,
        &[[l, 150.0], [l, 210.0], [r, 210.0], [r, 150.0]],
    );
    let inside = |river: &River| {
        let cup = |p: &[f32; 2]| p[0] > l && p[0] < r && p[1] > 150.0 && p[1] < 206.0;
        river.places().filter(cup).count()
    };
    let first = inside(&river);
    run(&mut river, &fields, 3.0);
    let later = inside(&river);
    assert!(
        later > first && later > 60,
        "it fills: {first} then {later}"
    );
    run(&mut river, &fields, 9.0);
    let below = river.places().filter(|p| p[1] > 225.0).count();
    assert!(below > 0, "and spills over");
}

#[test]
fn a_press_on_a_bank_takes_it_away_and_one_at_its_end_goes_on() {
    let fields = bare();
    let mut river = River::new(&fields, 1);
    draw(&mut river, &fields, 0, &[[300.0, 300.0], [420.0, 300.0]]);
    let whole = river.banks();
    assert!(whole > 8, "a bank stands: {whole}");
    let strokes = river.banks.strokes;
    draw(&mut river, &fields, 0, &[[421.0, 300.0], [460.0, 300.0]]);
    assert_eq!(river.banks.strokes, strokes, "the same stroke goes on");
    assert!(river.banks() > whole);
    draw(&mut river, &fields, 1, &[[360.0, 300.0], [340.0, 300.0]]);
    let before = river.banks();
    run(&mut river, &fields, 1.5);
    assert!(river.banks() < before, "what was pressed is gone");
}

#[test]
fn banks_crumble_and_two_people_s_together_stand_longer() {
    let fields = bare();
    let mut alone = River::new(&fields, 1);
    draw(&mut alone, &fields, 0, &[[300.0, 300.0], [360.0, 300.0]]);
    let mut both = alone.clone();
    draw(&mut both, &fields, 1, &[[361.0, 330.0], [361.0, 306.0]]);
    assert!(both.banks.pieces.iter().any(|p| p.shared));
    let longest = |r: &River| r.banks.pieces.iter().map(|p| p.left).fold(0.0, f32::max);
    assert!(longest(&both) > longest(&alone) + 15.0);
    run(&mut alone, &fields, 27.0);
    assert_eq!(alone.banks(), 0, "a bank left alone crumbles");
    assert!(!alone.banks.played());
}

#[test]
fn the_pools_never_overflow_however_much_is_drawn() {
    let fields = room();
    let people = nobody();
    let mut drive = Drive::quiet(&fields, &people, 1.0);
    let mut river = River::new(&fields, 5);
    let mut out = Rgba::new(SIZE.0, SIZE.1);
    river.step(&drive, DT);
    river.render(&mut out, [0.1, 0.8, 1.0, 1.0], &drive);
    let size = river.capacity();
    for i in 0..240 {
        let t = i as f32 * 0.21;
        drive.lamps = (0..16u8)
            .map(|n| {
                let turn = t + f32::from(n);
                let at = [
                    320.0 + 280.0 * turn.cos(),
                    180.0 + 150.0 * (turn * 1.3).sin(),
                ];
                hand(n, at, BLUE, 1.0)
            })
            .collect();
        drive.beat = if i % 15 == 0 { 1.0 } else { 0.0 };
        drive.raw_beat = drive.beat;
        river.step(&drive, DT);
        if i % 60 == 0 {
            river.render(&mut out, [0.1, 0.8, 1.0, 1.0], &drive);
        }
        assert!(river.banks() <= banks::PIECES && river.motes.len() <= MOTES);
    }
    assert_eq!(river.capacity(), size, "no buffer grew");
}

#[test]
fn a_hand_that_holds_a_bank_feels_the_water_and_one_that_let_go_does_not() {
    let fields = bare();
    let people = nobody();
    let mut river = River::new(&fields, 3);
    run(&mut river, &fields, 2.0);
    let x = river.spring;
    let mut drive = Drive::quiet(&fields, &people, 0.75);
    let mut felt = (0, 0.0f32);
    for i in 0..60 {
        let at = [(x - 70.0 + 3.0 * i as f32).min(x + 70.0), 120.0];
        drive.lamps = Lamps::from_iter([hand(2, at, RED, 1.0)]);
        river.step(&drive, DT);
        let (who, hard) = river.take_push();
        felt = (felt.0 | who, felt.1.max(hard));
    }
    assert_eq!(felt.0, 1 << 2, "only the hand that draws feels it");
    assert!(felt.1 > 0.08 && felt.1 <= 1.0, "{}", felt.1);
    drive.lamps = Lamps::default();
    let mut after = 0;
    for _ in 0..30 {
        river.step(&drive, DT);
        after |= river.take_push().0;
    }
    assert_eq!(after, 0);
}

#[test]
fn a_seed_the_water_comes_to_opens_and_all_of_them_are_the_big_moment() {
    let fields = room();
    let mut river = River::new(&fields, 11);
    let bed = &river.bed;
    assert!(river.seeds().count() >= 3, "there are places to lead it to");
    assert!(river
        .seeds()
        .all(|(p, grown)| bed.at(p).0 > -6.0 && grown <= 0.0));
    let mut rng = Rng::new(1);
    let mut called = 0;
    for _ in 0..(8.0 / DT) as usize {
        // Water stands at every seed.
        river.water.drops.clear();
        for s in &river.garden.seeds {
            for _ in 0..6 {
                let p = [s.at[0], s.at[1] - 4.0];
                river.water.pour(Drop {
                    p,
                    ..Drop::default()
                });
            }
        }
        let all = river.garden.step(&river.water, &mut rng, |_| 0.0, DT);
        called += usize::from(all);
    }
    assert!(river.seeds().all(|(_, grown)| grown >= 1.0));
    assert_eq!(called, 1, "one big moment, once");
}

#[test]
fn black_stays_black_and_the_same_input_gives_the_same_picture() {
    let fields = room();
    let people = nobody();
    let mut drive = Drive::quiet(&fields, &people, 0.75);
    drive.lamps = Lamps::from_iter([
        hand(0, [200.0, 100.0], RED, 1.0),
        hand(1, [500.0, 100.0], BLUE, 0.0),
    ]);
    let picture = || {
        let mut river = River::new(&fields, 9);
        for _ in 0..60 {
            river.step(&drive, DT);
        }
        let mut out = Rgba::new(SIZE.0, SIZE.1);
        river.render(&mut out, [0.1, 0.8, 1.0, 1.0], &drive);
        out
    };
    let out = picture();
    let share = lit(&out) as f32 / (SIZE.0 * SIZE.1) as f32;
    assert!(clear_is_black(&out));
    assert!(
        (0.01..0.6).contains(&share),
        "most of the wall is dark: {share}"
    );
    assert_eq!(out.data, picture().data);
}

#[test]
fn odd_rooms_and_odd_times_do_no_harm() {
    let people = nobody();
    // Nothing at all, one pixel, and a room the show wants all dark.
    let mut dark = bare();
    dark.clutter_keep = Field::new(SIZE.0, SIZE.1);
    let tiny = fields((1, 1), None, None, None, &[]);
    for fields in [RoomFields::default(), tiny, dark, room()] {
        let mut river = River::new(&fields, 2);
        let mut drive = Drive::quiet(&fields, &people, 1.0);
        for dt in [DT, f32::NAN, -1.0, 0.0, 50.0, f32::INFINITY, DT] {
            river.step(&drive, dt);
        }
        drive.respect_clutter = !drive.respect_clutter;
        for _ in 0..30 {
            river.step(&drive, DT);
        }
        let mut out = Rgba::new(0, 0);
        river.render(&mut out, [0.1, 0.8, 1.0, 1.0], &drive);
        assert!(clear_is_black(&out));
        assert!(river.drops()[0] > 0, "it finds a way in every room");
        assert!(river.places().all(|p| p.iter().all(|v| v.is_finite())));
    }
}

#[test]
fn a_long_evening_never_runs_dry() {
    // A tray that holds more than the river has: standing water seeps away and comes back.
    let fields = bare();
    let people = nobody();
    let mut river = River::new(&fields, 3);
    let drive = Drive::quiet(&fields, &people, 1.0);
    let mut dry = 0;
    for i in 0..1500 {
        // A bank right across the foot of the wall that never crumbles.
        if i == 0 {
            draw(&mut river, &fields, 0, &[[4.0, 300.0], [636.0, 300.0]]);
        }
        for p in &mut river.banks.pieces {
            p.left = 20.0;
        }
        river.step(&drive, DT);
        dry = if river.drops()[1] == 0 { dry + 1 } else { 0 };
        assert!(dry < 600, "the spring stands dry for 20 seconds");
    }
}
