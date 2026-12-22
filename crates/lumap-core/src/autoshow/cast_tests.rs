//! Tests of the parts surfaces play, and of a made show that goes by them.

use super::super::{build, build_party, looks::HIGH, opacity, Score, Song};
use super::*;
use crate::cues::Cue;
use crate::params::ParamValue;
use crate::project::demo_project;
use crate::warp::{Quad, WarpKind};

const WALL: (&str, [f64; 4]) = ("wall", [0.05, 0.05, 0.95, 0.9]);
const DOOR: (&str, [f64; 4]) = ("door", [0.42, 0.25, 0.56, 0.9]);
const FRAME_1: (&str, [f64; 4]) = ("frame-1", [0.1, 0.2, 0.25, 0.45]);
const FRAME_2: (&str, [f64; 4]) = ("frame-2", [0.7, 0.22, 0.84, 0.46]);
const BOX: (&str, [f64; 4]) = ("box", [0.66, 0.72, 0.98, 0.96]);
const SHELF: (&str, [f64; 4]) = ("shelf", [0.1, 0.5, 0.4, 0.6]);
const CABLES: (&str, [f64; 4]) = ("cables", [0.1, 0.7, 0.3, 0.9]);
const PANEL: (&str, [f64; 4]) = ("panel", [0.8, 0.1, 0.86, 0.2]);

/// A room of upright boxes (left, top, right, bottom in shares of the picture) on one projector.
fn room(things: &[(&str, [f64; 4])]) -> Project {
    let mut p = demo_project();
    let like = p.surfaces[0].clone();
    p.surfaces = things
        .iter()
        .map(|(id, [l, t, r, b])| crate::project::Surface {
            id: (*id).into(),
            warp: WarpKind::Quad(Quad {
                corners: [
                    Vec2::new(*l, *t),
                    Vec2::new(*r, *t),
                    Vec2::new(*r, *b),
                    Vec2::new(*l, *b),
                ],
            }),
            ..like.clone()
        })
        .collect();
    p
}

fn parts(p: &Project) -> BTreeMap<String, SurfacePart> {
    cast_surfaces(&surface_cards(p))
}

fn part(p: &Project, id: &str) -> SurfacePart {
    parts(p)[id]
}

#[test]
fn a_door_two_frames_and_a_box_get_the_same_parts_in_any_order() {
    let mut things = vec![DOOR, FRAME_1, FRAME_2, BOX];
    for turn in 0..8 {
        things.rotate_left(1);
        if turn == 4 {
            things.reverse();
        }
        let p = room(&things);
        assert_eq!(part(&p, "door"), SurfacePart::Star, "{things:?}");
        assert_eq!(part(&p, "frame-1"), SurfacePart::Chorus, "{things:?}");
        assert_eq!(part(&p, "frame-2"), SurfacePart::Chorus, "{things:?}");
        assert_eq!(part(&p, "box"), SurfacePart::ReadingPlace, "{things:?}");
    }
}

#[test]
fn one_room_has_all_seven_parts() {
    let p = room(&[WALL, DOOR, FRAME_1, FRAME_2, BOX, SHELF, CABLES, PANEL]);
    let all = parts(&p);
    assert_eq!(all.len(), 8, "every surface has one: {all:?}");
    assert_eq!(all["wall"], SurfacePart::Stage);
    assert_eq!(all["door"], SurfacePart::Star);
    assert_eq!(all["frame-1"], SurfacePart::Chorus);
    assert_eq!(all["frame-2"], SurfacePart::Chorus);
    assert_eq!(all["box"], SurfacePart::ReadingPlace);
    assert_eq!(all["shelf"], SurfacePart::Line);
    assert_eq!(all["cables"], SurfacePart::KeepDark);
    assert_eq!(all["panel"], SurfacePart::Spark);
    let mut names: Vec<&str> = SurfacePart::ALL.iter().map(|p| p.name()).collect();
    let mut labels: Vec<&str> = SurfacePart::ALL.iter().map(|p| p.label()).collect();
    let mut said: Vec<&str> = SurfacePart::ALL.iter().map(|p| p.say()).collect();
    for words in [&mut names, &mut labels, &mut said] {
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), SurfacePart::ALL.len());
    }
}

#[test]
fn each_projector_has_its_stage_and_a_thing_with_a_name_is_the_star() {
    let p = demo_project();
    assert_eq!(part(&p, "wall-left"), SurfacePart::Stage);
    assert_eq!(part(&p, "wall-right"), SurfacePart::Stage);
    assert_eq!(part(&p, "logo"), SurfacePart::Star);
    // The only surface there is, whatever it is called, is the Stage.
    assert_eq!(part(&room(&[DOOR]), "door"), SurfacePart::Stage);
    assert!(parts(&room(&[])).is_empty());
}

#[test]
fn a_name_that_says_where_a_thing_is_does_not_make_it_that_thing() {
    let mut p = room(&[WALL, PANEL]);
    p.surfaces[1].nicknames = vec!["next to the door".into()];
    assert_eq!(part(&p, "panel"), SurfacePart::Spark);
    p.surfaces[1].nicknames = vec!["door handle".into(), "the Door 2".into()];
    assert_eq!(part(&p, "panel"), SurfacePart::Star);
}

#[test]
fn hidden_and_cluttered_surfaces_are_kept_dark() {
    let mut p = room(&[WALL, DOOR, BOX]);
    p.surfaces[1].visible = false;
    assert_eq!(part(&p, "door"), SurfacePart::KeepDark);
    let mut cards = surface_cards(&p);
    cards[2].clutter = 0.6;
    assert_eq!(cast_surfaces(&cards)["box"], SurfacePart::KeepDark);
}

#[test]
fn a_scan_that_finds_no_room_for_words_takes_the_reading_place_back() {
    let mut cards = surface_cards(&room(&[WALL, BOX]));
    assert_eq!(cast_surfaces(&cards)["box"], SurfacePart::ReadingPlace);
    cards[1].reads = Some(false);
    assert_eq!(cast_surfaces(&cards)["box"], SurfacePart::Spark);
}

#[test]
fn a_card_measures_in_heights_of_the_picture() {
    // 0.3 of 1920 px is 576 px, which is 0.5333 of 1080.
    let card = surface_cards(&room(&[SHELF])).remove(0);
    assert!((card.width - 0.3 * 1920.0 / 1080.0).abs() < 1e-9);
    assert!((card.height - 0.1).abs() < 1e-9);
    assert!((card.share - 0.03).abs() < 1e-9);
    assert!((card.middle.x - 0.25).abs() < 1e-9 && (card.middle.y - 0.55).abs() < 1e-9);
}

/// 32 bars at 120: quiet, then middle, then loud; or all the same.
fn score(even: bool) -> Score {
    Score {
        songs: vec![Song {
            start: 0.0,
            end: 64.0,
            bpm: 120.0,
            bars: (0..32).map(|i| f64::from(i) * 2.0).collect(),
            energy: (0..32)
                .map(|i| match i / 4 {
                    _ if even => 0.6,
                    0..=2 => 0.2,
                    3 | 4 => 0.5,
                    _ => 1.0,
                })
                .collect(),
            per_bar: 4,
            ..Song::default()
        }],
    }
}

/// Whether `cue` lights a layer the show made on the surface `on`.
fn lights(cue: &Cue, on: &str) -> bool {
    let start = format!("/surface/show-{on}-");
    cue.values.iter().any(|(address, v)| {
        address.starts_with(&start) && matches!(v, ParamValue::Number(n) if *n > 0.0)
    })
}

#[test]
fn a_made_show_keeps_the_star_dark_until_the_first_big_part() {
    let mut p = room(&[WALL, DOOR, FRAME_1, FRAME_2]);
    build(&mut p, 64.0, Some(&score(false))).unwrap();
    let is_big = |c: &Cue| HIGH.iter().any(|s| s.name == c.name);
    let first = p.cues.iter().position(is_big).unwrap();
    assert!(first > 0);
    assert!(p.cues[..first].iter().any(Cue::is_hit), "hits come before");
    for cue in &p.cues[..first] {
        assert!(!lights(cue, "door"), "{} lights the door", cue.id);
    }
    assert!(lights(&p.cues[0], "wall") && lights(&p.cues[0], "frame-1"));
    assert!(lights(&p.cues[first], "door"), "then it comes in");

    // With no big part to wait for it is there from the start.
    let mut even = room(&[WALL, DOOR]);
    build(&mut even, 64.0, Some(&score(true))).unwrap();
    assert!(!even.cues.iter().any(is_big));
    assert!(lights(&even.cues[0], "door"));
}

#[test]
fn a_door_that_is_the_biggest_thing_still_waits_and_another_carries_the_quiet_part() {
    let mut p = room(&[DOOR, FRAME_1, FRAME_2, BOX]);
    build_party(&mut p, &score(false), &[]).unwrap();
    assert!(!lights(&p.cues[0], "door"));
    assert!(lights(&p.cues[0], "box") && lights(&p.cues[0], "frame-2"));
    assert!(p.cues.iter().any(|c| lights(c, "door")));
}

#[test]
fn a_door_that_is_all_its_projector_has_is_lit_in_every_scene() {
    let mut p = demo_project();
    p.surfaces.retain(|s| s.id != "wall-right");
    p.surfaces[1].nicknames = vec!["the door".into()];
    assert_eq!(part(&p, "logo"), SurfacePart::Star);
    build(&mut p, 64.0, Some(&score(false))).unwrap();
    for cue in p.cues.iter().filter(|c| !c.is_hit() && c.name != "Dark") {
        assert!(lights(cue, "logo"), "{} leaves it black", cue.id);
        assert!(lights(cue, "wall-left"), "{} leaves the wall black", cue.id);
    }
}

#[test]
fn a_made_show_leaves_clutter_dark_and_turns_off_what_was_on_it() {
    let mut p = room(&[WALL, CABLES]);
    build(&mut p, 60.0, None).unwrap();
    assert!(!p.surfaces.iter().any(|s| s.id.starts_with("show-cables")));
    assert_eq!(
        p.cues[0].values[&opacity("cables")],
        ParamValue::Number(0.0)
    );
    // The wall is alone then, and carries the accents too: no less than without the cables.
    let mut alone = room(&[WALL]);
    build(&mut alone, 60.0, None).unwrap();
    let on_wall = |p: &Project| p.surfaces.iter().filter(|s| is_made(&s.id)).count();
    assert_eq!(on_wall(&p), on_wall(&alone));

    let mut only_cables = room(&[CABLES]);
    let before = only_cables.clone();
    assert!(build(&mut only_cables, 60.0, None).is_err());
    assert_eq!(only_cables, before);
}
