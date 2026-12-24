#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn peekaboo_reads_the_room() {
    // Two and a half seconds: the first pair of eyes is all the way out.
    reads_the_room(Peekaboo::new, 25);
}

#[test]
fn they_hide_along_the_shelf_out_of_the_shadow_and_over_the_box() {
    let f = room(0);
    let peek = Peekaboo::new(&f, 1);
    let places = peek.places();
    let on_shelf = places
        .iter()
        .filter(|p| (p.at[1] - 30.0).abs() < 0.5 && p.out == [0.0, -1.0])
        .count();
    assert_eq!(on_shelf, 3, "three along a long shelf: {places:?}");
    assert!(
        places
            .iter()
            .any(|p| (p.at[1] - 40.0).abs() < 1.5 && (100.0..130.0).contains(&p.at[0])),
        "over the top of the box: {places:?}"
    );
    assert!(
        places
            .iter()
            .any(|p| (128.0..138.0).contains(&p.at[0]) && p.at[1] > 42.0),
        "out of the shadow beside the box: {places:?}"
    );
    assert!(Peekaboo::new(&bare(), 1).places().is_empty());
}

#[test]
fn a_trigger_brings_them_all_up_and_only_what_is_over_the_edge_shows() {
    let f = room(0);
    let mut peek = Peekaboo::new(&f, 1);
    let mut out = Rgba::default();
    let drive = |trigger: f32| Drive {
        trigger,
        dt: 0.1,
        ..Drive::default()
    };
    peek.render(&mut out, &f, &drive(0.0));
    peek.render(&mut out, &f, &drive(1.0));
    // The wave has crossed the room after a second.
    for _ in 0..18 {
        peek.render(&mut out, &f, &drive(0.0));
    }
    assert_eq!(peek.peeking(), peek.places().len(), "every hiding place");
    // Above the shelf (row 30, x 10 to 80) eyes show; under it, none.
    let above = (10..80).flat_map(|x| (20..30).map(move |y| (x, y)));
    assert!(above.filter(|(x, y)| out.get(*x, *y)[3] > 0).count() > 10);
    // Only their paws hang over it, and those not far (light a glow leaves there does not
    // count).
    let under = (10..80).flat_map(|x| (35..40).map(move |y| (x, y)));
    assert_eq!(under.filter(|(x, y)| out.get(*x, *y)[3] > 60).count(), 0);
    // After a while they all go back.
    for _ in 0..60 {
        peek.render(&mut out, &f, &drive(0.0));
    }
    assert!(peek.peeking() < peek.places().len());
}

#[test]
fn a_beat_or_someone_coming_near_sends_them_down() {
    let f = room(1);
    let step = |peek: &mut Peekaboo, out: &mut Rgba, audio: f32, people: Option<&Gray>| {
        peek.render(
            out,
            &f,
            &Drive {
                audio,
                people,
                dt: 0.1,
                ..Drive::default()
            },
        );
    };
    let mut peek = Peekaboo::new(&f, 4);
    let mut out = Rgba::default();
    // The first one is out after a second and a half.
    for _ in 0..15 {
        step(&mut peek, &mut out, 0.0, None);
    }
    assert_eq!(peek.peeking(), 1);
    assert!(lit(&out) > 0);
    step(&mut peek, &mut out, 1.0, None);
    for _ in 0..5 {
        step(&mut peek, &mut out, 0.0, None);
    }
    assert_eq!(peek.peeking(), 0, "startled away");
    assert_eq!(lit(&out), 0);
    // Someone standing everywhere: they come up and duck straight back.
    let crowd = Gray::from_fn(160, 90, |_, _| 255);
    let mut shy = Peekaboo::new(&f, 4);
    let mut most = 0;
    for _ in 0..40 {
        step(&mut shy, &mut out, 0.0, Some(&crowd));
        most = most.max(lit(&out));
    }
    let mut bold = Peekaboo::new(&f, 4);
    let mut bold_most = 0;
    for _ in 0..40 {
        step(&mut bold, &mut out, 0.0, None);
        bold_most = bold_most.max(lit(&out));
    }
    assert!(
        most < bold_most,
        "{most} with people near, {bold_most} without"
    );
}

/// Controllers at these places, numbered in order, one of them (if any) just pulled.
fn lamps(at: &[[f32; 2]], pulled: Option<usize>) -> Lamps {
    at.iter()
        .enumerate()
        .map(|(i, pos)| Lamp {
            number: i as u8,
            pos: *pos,
            rgb: [1.0, 0.0, 0.0],
            trigger: if pulled == Some(i) { 1.0 } else { 0.0 },
            ..Lamp::default()
        })
        .collect()
}

#[test]
fn the_eyes_share_their_looks_between_the_controllers() {
    let f = room(0);
    let peek = Peekaboo::new(&f, 1);
    let at = [[10.0, 80.0], [150.0, 10.0]];
    let looks = |pulled| {
        let drive = Drive {
            lamps: lamps(&at, pulled),
            ..Drive::default()
        };
        [0, 1].map(|who| peek.look_at(&drive, who, [80.0, 45.0], 0.0))
    };
    assert_eq!(looks(None), at, "each at another one");
    assert_eq!(looks(Some(1)), [at[1], at[1]], "all at a pulled trigger");
}

#[test]
fn the_whole_crowd_comes_by_itself_and_one_ducks_from_a_controller_held_close() {
    let f = room(0);
    let mut peek = Peekaboo::new(&f, 1);
    let mut out = Rgba::default();
    let all = peek.places().len();
    let at = peek.places()[1].at;
    let here = [at];
    let step = |near: bool| Drive {
        lamps: lamps(if near { &here[..] } else { &[] }, None),
        dt: 0.1,
        ..Drive::default()
    };
    let mut crowds = 0;
    let mut was = false;
    for _ in 0..600 {
        peek.render(&mut out, &f, &step(false));
        let crowd = peek.peeking() == all;
        crowds += u32::from(crowd && !was);
        was = crowd;
    }
    assert!((2..=5).contains(&crowds), "{crowds} in a minute");
    // Everyone up, then a controller held at one of them: it goes, the others stay.
    let mut peek = Peekaboo::new(&f, 1);
    let up = |peek: &mut Peekaboo, near: bool| {
        let mut out = Rgba::default();
        let pulled = Drive {
            trigger: 1.0,
            ..step(near)
        };
        peek.render(&mut out, &f, &pulled);
        for _ in 0..20 {
            peek.render(&mut out, &f, &step(near));
        }
        let (x, y) = (at[0] as u32, at[1] as u32);
        (x - 5..x + 5)
            .flat_map(|x| (y - 6..y).map(move |y| (x, y)))
            .map(|(x, y)| u32::from(out.get(x, y)[3]))
            .sum::<u32>()
    };
    let there = up(&mut peek, false);
    let mut peek = Peekaboo::new(&f, 1);
    let ducked = up(&mut peek, true);
    assert!(ducked * 3 < there, "{ducked} against {there}");
}
