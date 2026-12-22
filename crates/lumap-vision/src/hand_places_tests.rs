#![allow(clippy::unwrap_used)]

use super::*;

const HD: (u32, u32) = (1280, 720);

/// A bare wall with something bright, 40 pixels wide and tall, at each of `places`.
fn wall(places: &[(u32, u32)]) -> Rgba {
    Rgba::from_fn(HD.0, HD.1, |x, y| {
        let on = |(px, py): &(u32, u32)| x.abs_diff(*px) < 20 && y.abs_diff(*py) < 20;
        let v = if places.iter().any(on) { 200 } else { 60 };
        [v, v, v, 255]
    })
}

#[test]
fn a_small_picture_has_no_pieces_and_a_wide_one_is_covered() {
    assert!(cuts((160, 90)).is_empty());
    assert_eq!(Places::new((160, 90)).len(), 1, "the whole of it");
    let hd = cuts(HD);
    assert_eq!(hd.len(), 8);
    for p in [[1.0, 1.0], [1279.0, 719.0], [640.0, 360.0], [430.0, 300.0]] {
        assert!(hd.iter().any(|cut| cut.holds(p)), "{p:?}");
    }
    // A hand of 60 pixels, three metres from a webcam, is found when it is a tenth of a piece
    // long.
    assert!(hd.iter().all(|cut| cut.side < 600.0));
}

#[test]
fn every_piece_has_its_turn_whatever_moves() {
    let mut places = Places::new(HD);
    let mut cells = Cells::default();
    let mut left: Vec<Cut> = cuts(HD);
    left.push(Cut::whole(HD));
    // Somebody waves in one corner all the time.
    for k in 0..60u32 {
        cells.notice(&wall(&[(1100 + 40 * (k % 3), 170)]));
        let next = places.next(&cells, &[]).unwrap();
        left.retain(|cut| *cut != next);
    }
    assert!(
        left.is_empty(),
        "two seconds, and never looked at: {left:?}"
    );
}

#[test]
fn the_piece_with_something_in_it_comes_before_the_bare_wall() {
    let mut places = Places::new(HD);
    let mut cells = Cells::default();
    cells.notice(&wall(&[(200, 600)]));
    assert_eq!(places.next(&cells, &[]), Some(Cut::whole(HD)));
    assert!(places.next(&cells, &[]).unwrap().holds([200.0, 600.0]));
}

#[test]
fn hands_are_looked_for_where_people_stand_still() {
    let mut places = Places::new(HD);
    let mut cells = Cells::default();
    let body = Gray::from_fn(HD.0, HD.1, |x, y| {
        if (1000..1150).contains(&x) && y > 420 {
            255
        } else {
            0
        }
    });
    let mut near = 0;
    for _ in 0..12 {
        cells.notice(&wall(&[]));
        cells.see_people(&body);
        let next = places.next(&cells, &[]).unwrap();
        near += u32::from(next.side < 500.0 && next.holds([1075.0, 600.0]));
    }
    assert!(near >= 6, "{near} of 12 looks");
    // A mask of another size says nothing.
    cells.notice(&wall(&[]));
    cells.see_people(&Gray::from_fn(64, 36, |_, _| 255));
    assert!(cells.cells.iter().all(|c| c.people <= 0.0));
}

#[test]
fn what_a_followed_hand_moves_is_no_news() {
    let mut cells = Cells::default();
    cells.notice(&wall(&[]));
    cells.notice(&wall(&[(200, 200)]));
    let there = Cut::square([200.0, 200.0], 300.0);
    assert!(cells.stirs() && cells.moved(&there, &[]) > 0.0);
    assert!(cells.moved(&there, &[Cut::square([200.0, 200.0], 120.0)]) <= 0.0);
}

#[test]
fn the_projectors_own_picture_taken_out_is_not_looked_at() {
    let mut places = Places::new(HD);
    let mut cells = Cells::default();
    cells.notice(&Rgba::from_fn(HD.0, HD.1, |_, _| [0, 0, 0, 255]));
    assert_eq!(places.next(&cells, &[]), None);
    // Only what is left of the picture, at the right.
    cells.notice(&Rgba::from_fn(HD.0, HD.1, |x, _| {
        let v = if x > 1100 { 90 } else { 0 };
        [v, v, v, 255]
    }));
    for _ in 0..12 {
        let next = places.next(&cells, &[]).unwrap();
        assert!(next.holds([1190.0, 300.0]) || next.holds([1190.0, 500.0]));
    }
}
