//! Tests of the rain of letters.

#![allow(clippy::manual_midpoint)]
use super::super::face::dots;
use super::*;
use crate::room_fx::nature::fixture::{clear_is_black, fields, lit};
use crate::room_fx::Lamp;

const W: u32 = 320;
const H: u32 = 180;

/// A room with a long shelf at row 120.
fn shelf() -> Gray {
    Gray::from_fn(W, H, |x, y| {
        if y == 120 && (30..300).contains(&x) {
            255
        } else {
            0
        }
    })
}

fn rain(room: Option<&Gray>, text: &str) -> (RoomFields, LetterRain) {
    let fields = fields((W, H), room, None, None, &[]);
    let rain = LetterRain::new(&fields, room, text, &dots, 7);
    (fields, rain)
}

fn frame<'a>() -> Drive<'a> {
    Drive {
        dt: 1.0 / 30.0,
        ..Drive::default()
    }
}

#[test]
fn words_stand_whole_on_the_ledge_and_never_on_top_of_each_other() {
    let room = shelf();
    let (fields, mut rain) = rain(Some(&room), "the wall listens");
    assert!(!rain.floating());
    let mut out = Rgba::default();
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..12 * 30 {
        rain.render(&mut out, &fields, &frame());
        let words = rain.whole_words();
        for (i, (text, [x0, x1, foot])) in words.iter().enumerate() {
            assert!((foot - 120.0).abs() <= 1.0, "{text} stands at {foot}");
            assert!(*x0 >= 29.0 && *x1 <= 301.0, "{text}: {x0} to {x1}");
            for (other, [a, b, _]) in &words[i + 1..] {
                assert!(b < x0 || a > x1, "{text} and {other} overlap");
            }
            if !seen.contains(text) {
                seen.push(text.clone());
            }
        }
        assert!(clear_is_black(&out));
    }
    assert_eq!(seen, ["THE", "WALL", "LISTENS"], "in the order of the poem");
}

#[test]
fn letters_lie_on_a_shadow_side_by_side_ride_it_up_and_fall_when_it_leaves() {
    let (fields, mut rain) = rain(None, "RAIN");
    let block = |top: u32| {
        Gray::from_fn(W, H, |x, y| {
            if (40..280).contains(&x) && y >= top {
                255
            } else {
                0
            }
        })
    };
    let mut out = Rgba::default();
    let (low, high) = (block(120), block(90));
    let standing = |people| Drive {
        people: Some(people),
        ..frame()
    };
    for _ in 0..10 * 30 {
        rain.render(&mut out, &fields, &standing(&low));
    }
    let lying: Vec<[f32; 2]> = rain.caught().collect();
    assert!(lying.len() >= 4, "{lying:?}");
    assert!(
        lying.iter().all(|p| (p[1] - 120.0).abs() < 2.5),
        "{lying:?}"
    );
    for _ in 0..30 {
        rain.render(&mut out, &fields, &standing(&high));
    }
    assert!(rain.caught().all(|p| p[1] < 93.0));
    let nobody = Gray::new(W, H);
    for _ in 0..6 {
        rain.render(&mut out, &fields, &standing(&nobody));
    }
    assert_eq!(rain.caught().count(), 0, "they fall");
}

#[test]
fn the_letters_are_called_to_write_a_line_and_burst() {
    let room = shelf();
    let (fields, mut rain) = rain(Some(&room), "THE WALL IS LISTENING");
    let mut out = Rgba::default();
    let mut wrote = 0;
    let mut placed = false;
    for _ in 0..30 * 30 {
        rain.render(&mut out, &fields, &frame());
        if rain.writing() {
            wrote += 1;
            let called = rain.drops.iter().filter(|d| d.doing == Doing::Called);
            let home = called.clone().filter(|d| dist(d.p, d.home.0) < 2.0).count();
            placed |= home == 18 && called.count() == 18;
        } else if wrote > 0 {
            break;
        }
    }
    assert!((100..=140).contains(&wrote), "{wrote} frames");
    assert!(placed, "every letter found its place");
    assert!(rain.drops.iter().all(|d| d.doing != Doing::Called));
}

#[test]
fn a_lamp_pushes_and_colours_letters_and_a_pull_blows_them_away() {
    let room = shelf();
    let (fields, mut rain) = rain(Some(&room), "WALL");
    let mut out = Rgba::default();
    for _ in 0..6 * 30 {
        rain.render(&mut out, &fields, &frame());
    }
    let (_, [x0, x1, foot]) = rain.whole_words()[0].clone();
    let mut plain = rain.clone();
    let lamp = |trigger: f32| Lamp {
        number: 1,
        pos: [(x0 + x1) / 2.0, foot + 10.0],
        rgb: [0.0, 0.0, 1.0],
        trigger,
        ..Lamp::default()
    };
    let with = |trigger: f32| Drive {
        lamps: [lamp(trigger)].into_iter().collect(),
        trigger,
        ..frame()
    };
    for _ in 0..10 {
        rain.render(&mut out, &fields, &with(0.0));
        plain.render(&mut Rgba::default(), &fields, &frame());
    }
    let off = |r: &LetterRain| -> f32 {
        let home = r.drops.iter().filter(|d| d.doing == Doing::Home);
        home.map(|d| dist(d.p, d.home.0)).sum()
    };
    assert!(
        off(&rain) > off(&plain) + 1.0,
        "{} {}",
        off(&rain),
        off(&plain)
    );
    assert!(rain.drops.iter().any(|d| d.tinted > 0.5 && d.tone[2] > 0.9));
    assert_eq!(rain.take_strikes(), 0);
    rain.render(&mut out, &fields, &with(1.0));
    assert_eq!(rain.take_strikes(), 1 << 1);
    for _ in 0..5 {
        rain.render(&mut out, &fields, &with(1.0));
    }
    let fled = |d: &Drop| d.word > 0 && dist(d.p, d.home.0) > 10.0;
    assert!(rain.drops.iter().any(fled), "blown off the ledge");
    for d in &rain.drops {
        assert!(d.p.iter().chain(&d.v).all(|v| v.is_finite()));
    }
}

#[test]
fn a_beat_makes_them_hop_and_clutter_stays_dark() {
    let room = shelf();
    let (mut fields, mut rain) = rain(Some(&room), "WALL");
    let mut out = Rgba::default();
    for _ in 0..6 * 30 {
        rain.render(&mut out, &fields, &frame());
    }
    let beat = Drive {
        raw_beat: 1.0,
        audio: 0.5,
        ..frame()
    };
    for _ in 0..2 {
        rain.render(&mut out, &fields, &beat);
    }
    let up = |d: &Drop| d.doing == Doing::Home && d.p[1] < d.home.0[1] - 1.0;
    assert!(rain.drops.iter().any(up));
    fields.clutter_keep.data.fill(0.0);
    rain.render(&mut out, &fields, &beat);
    assert_eq!(lit(&out), 0);
}

#[test]
fn no_ledge_and_no_text_are_both_fine() {
    let (bare, mut rain) = rain(None, "A long poem of words");
    assert!(rain.floating());
    let mut out = Rgba::default();
    for _ in 0..5 * 30 {
        rain.render(&mut out, &bare, &frame());
    }
    assert!(!rain.whole_words().is_empty() && lit(&out) > 200);
    assert!(rain.len() <= MOST);
    for text in ["", "   ", " ~ ~ "] {
        let mut none = LetterRain::new(&bare, None, text, &dots, 7);
        for _ in 0..30 {
            none.render(&mut out, &bare, &frame());
        }
        assert!(none.is_empty() && lit(&out) == 0, "{text:?}");
    }
    let nothing = RoomFields::default();
    let mut none = LetterRain::new(&nothing, None, "A", &dots, 7);
    none.render(&mut out, &nothing, &frame());
    assert!(out.data.is_empty());
}
