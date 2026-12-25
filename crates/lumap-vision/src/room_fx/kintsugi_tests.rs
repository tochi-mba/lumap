//! Tests of Kintsugi.

#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::super::nature::fixture::{clear_is_black, fields, lit};
use super::super::{Lamp, Lamps};
use super::*;
use crate::image::Gray;
use crate::room_fields::Field;

/// One edge along row 20 from x 10 to 109 of a 120 by 40 frame.
fn line() -> RoomFields {
    let edges = Gray::from_fn(120, 40, |x, y| {
        if y == 20 && (10..110).contains(&x) {
            255
        } else {
            0
        }
    });
    fields((120, 40), Some(&edges), None, None, &[])
}

fn frame<'a>(dt: f64) -> Drive<'a> {
    Drive {
        dt,
        ..Drive::default()
    }
}

#[test]
fn a_pour_runs_along_the_seam_not_through_the_air() {
    let fields = line();
    let mut k = Kintsugi::new(&fields, 1);
    // Row 20 (on the edge) and the rows either side are seam, and so is everything within a
    // pixel and a half of its ends: one beyond each end and the two diagonals there.
    assert_eq!(k.seam_count(), 300 + 6);
    assert!(!k.on_its_own());
    assert!(k.arrival_at(60, 20).is_none(), "nothing poured yet");
    assert!(k.pour([10.5, 20.5], None, false));
    assert_eq!(k.arrival_at(10, 20), Some(0.0));
    let along = k.arrival_at(60, 20).unwrap();
    assert!((along - 50.0).abs() < 0.01, "50 px of seam, not {along}");
    let row: Vec<f32> = (10..110).map(|x| k.arrival_at(x, 20).unwrap()).collect();
    assert!(row.windows(2).all(|p| p[1] > p[0]));
    assert!(k.arrival_at(60, 5).is_none(), "off the seam");
    assert!(k.arrival_at(999, 5).is_none());
}

#[test]
fn the_front_is_hottest_and_the_seam_cools_behind_it() {
    let fields = line();
    let mut k = Kintsugi::new(&fields, 1);
    let mut out = Rgba::default();
    k.pour([10.5, 20.5], None, false);
    k.wait = 100.0;
    assert!((k.speed() - 12.0).abs() < 1e-3);
    for _ in 0..90 {
        k.render(&mut out, &fields, &frame(1.0 / 30.0));
    }
    // Three seconds: the front has run 36 px, to x 46.
    let heat = |x: u32| k.heat_at(x, 20).unwrap();
    assert!(heat(45) > 0.9, "{}", heat(45));
    assert!(heat(45) > heat(30) && heat(30) > heat(15), "cooling behind");
    assert_eq!(heat(80), 0.0, "cold ahead");
    // Hot gold is brighter and swells past the seam; the leaf ahead is thin and dim.
    assert!(out.get(44, 20)[3] > out.get(90, 20)[3]);
    assert!(out.get(44, 20)[2] > out.get(90, 20)[2], "white-hot");
    assert!(out.get(44, 22)[3] > out.get(90, 22)[3]);
    assert!(clear_is_black(&out));
    assert!(out.get(60, 3)[3] < 10, "{:?}", out.get(60, 3));
}

#[test]
fn a_pull_never_puts_out_what_was_poured_before() {
    let fields = line();
    let mut k = Kintsugi::new(&fields, 1);
    let mut out = Rgba::default();
    k.pour([10.5, 20.5], None, false);
    for _ in 0..90 {
        k.render(&mut out, &fields, &frame(1.0 / 30.0));
    }
    let before = k.heat_at(40, 20).unwrap();
    let lamp = |x: f32, rgb: [f32; 3]| Lamp {
        number: 2,
        pos: [x, 20.5],
        rgb,
        trigger: 1.0,
        ..Lamp::default()
    };
    // Pull after pull, more than can run at once.
    for i in 0..2 * MOST_POURS {
        let trigger = if i % 2 == 0 { 1.0 } else { 0.0 };
        let lamps: Lamps = [Lamp {
            trigger,
            ..lamp(105.0, [0.0, 0.2, 1.0])
        }]
        .into_iter()
        .collect();
        let pulled = Drive {
            lamps,
            trigger,
            ..frame(1.0 / 30.0)
        };
        k.render(&mut out, &fields, &pulled);
        assert!(k.pours() <= MOST_POURS);
    }
    let after = k.heat_at(40, 20).unwrap();
    let cooled = before * (-(2.0 * MOST_POURS as f32 / 30.0) / COOL).exp();
    assert!(after >= cooled * 0.98, "{before} to {after}, not {cooled}");
    assert_eq!(k.take_strikes(), 1 << 2);
    assert_eq!(k.take_strikes(), 0, "taken");
    // What the lamp poured is its own blue near it.
    let at = out.get(105, 20);
    assert!(at[2] > at[0], "{at:?}");
}

#[test]
fn pours_from_two_ends_meet_in_a_flash() {
    let fields = line();
    let mut k = Kintsugi::new(&fields, 1);
    let mut out = Rgba::default();
    k.pour([10.5, 20.5], None, false);
    k.pour([109.5, 20.5], Some([1.0, 0.0, 0.0]), false);
    k.wait = 100.0;
    let mut met = None;
    for _ in 0..30 * 6 {
        k.render(&mut out, &fields, &frame(1.0 / 30.0));
        met = met.or_else(|| k.flashes.first().map(|f| f.p));
    }
    let p = met.unwrap();
    assert!((p[0] - 60.0).abs() < 8.0, "half way: {p:?}");
}

#[test]
fn a_hand_melts_gold_clutter_stays_dark_and_a_bare_wall_is_mended() {
    let fields = line();
    let mut k = Kintsugi::new(&fields, 2);
    let mut out = Rgba::default();
    let mut people = Gray::new(120, 40);
    people.set(100, 20, 255);
    let hand = Drive {
        people: Some(&people),
        ..frame(1.0 / 30.0)
    };
    k.render(&mut out, &fields, &hand);
    assert!(k.heat_at(100, 20).unwrap() >= 0.85);
    let mut kept = fields.clone();
    kept.clutter_keep = Field::new(120, 40);
    k.render(&mut out, &kept, &hand);
    assert_eq!(lit(&out), 0);
    let blank = super::super::nature::fixture::fields((320, 180), None, None, None, &[]);
    let mut own = Kintsugi::new(&blank, 1);
    assert!(own.on_its_own() && own.seam_count() > 500);
    own.render(&mut out, &blank, &frame(1.0 / 30.0));
    assert!(lit(&out) > 500);
    // An empty frame draws nothing.
    let mut none = Kintsugi::new(&RoomFields::default(), 1);
    none.render(&mut out, &RoomFields::default(), &frame(1.0));
    assert!(none.seam_count() == 0 && out.data.is_empty());
}
