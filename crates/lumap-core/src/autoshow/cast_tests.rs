//! Tests of the parts surfaces play, and of a made show that goes by them.

use super::super::looks::{HIGH, HIT_ACCENT, HIT_MAIN};
use super::super::{build, build_party, opacity, Score, Song};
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
fn a_word_inside_the_name_of_something_else_does_not_count() {
    let small = |name| part(&room(&[WALL, (name, PANEL.1)]), name);
    // A thing whose name leaves doubt is lit like any other small one.
    for name in [
        "cable car",
        "clock tower poster",
        "door handle",
        "switch box",
    ] {
        assert_eq!(small(name), SurfacePart::Spark, "{name}");
    }
    assert_eq!(small("switchback"), SurfacePart::Star, "a name of its own");
    for name in ["clock", "kitchen clock", "radiator 2"] {
        assert_eq!(small(name), SurfacePart::Spark, "{name}");
    }
    for name in [
        "light switch",
        "Cables 2",
        "cables-left",
        "socket by the door",
        "cables on the wall",
        "cables at the door",
    ] {
        assert_eq!(small(name), SurfacePart::KeepDark, "{name}");
    }
    assert_eq!(small("garage door-left"), SurfacePart::Star);
    assert_eq!(small("door to the kitchen"), SurfacePart::Star);
}

#[test]
fn what_would_dazzle_or_hide_the_way_out_is_dark_wherever_its_word_stands() {
    let small = |name| part(&room(&[WALL, (name, PANEL.1)]), name);
    for name in [
        "mirror frame",
        "mirror above the sink",
        "cot",
        "baby in the cot",
        "exit sign",
        "fire exits",
    ] {
        assert_eq!(small(name), SurfacePart::KeepDark, "{name}");
    }
    assert_eq!(small("panel by the mirror"), SurfacePart::Spark);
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
    let parts = cast_surfaces(&surface_cards(&p));
    build_party(&mut p, &score(false), &[], &parts).unwrap();
    assert!(!lights(&p.cues[0], "door"));
    assert!(lights(&p.cues[0], "box") && lights(&p.cues[0], "frame-2"));
    assert!(p.cues.iter().any(|c| lights(c, "door")));
}

/// The brightest any cue makes the flash on the surface `on`.
fn brightest_hit(p: &Project, on: &str) -> f64 {
    let address = opacity(&format!("show-{on}-flash"));
    p.cues
        .iter()
        .filter_map(|c| match c.values.get(&address) {
            Some(ParamValue::Number(level)) => Some(*level),
            _ => None,
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_door_that_is_the_biggest_thing_is_never_hit_brighter_than_a_main_surface() {
    let mut p = room(&[("door", [0.3, 0.05, 0.7, 0.95]), FRAME_1, FRAME_2, BOX]);
    assert_eq!(part(&p, "door"), SurfacePart::Star);
    build(&mut p, 64.0, Some(&score(false))).unwrap();
    // The box is the main surface; the frames are smaller.
    for (on, level) in [
        ("door", HIT_MAIN),
        ("box", HIT_MAIN),
        ("frame-1", HIT_ACCENT),
    ] {
        let hit = brightest_hit(&p, on);
        assert!((hit - level).abs() < 1e-9, "{on} is hit at {hit}");
    }
    // A door smaller than the wall is an accent, as it always was.
    let mut p = room(&[WALL, DOOR]);
    build(&mut p, 64.0, Some(&score(false))).unwrap();
    assert!((brightest_hit(&p, "wall") - HIT_MAIN).abs() < 1e-9);
    assert!((brightest_hit(&p, "door") - HIT_ACCENT).abs() < 1e-9);
}

#[test]
fn surfaces_kept_dark_take_no_place_from_those_that_are_lit() {
    let cables: Vec<String> = (1..=7).map(|i| format!("cables-{i}")).collect();
    let boxes: Vec<String> = (1..=8).map(|i| format!("box-{i}")).collect();
    let mut things = vec![WALL];
    things.extend(cables.iter().map(|id| (id.as_str(), [0.1, 0.7, 0.3, 0.9])));
    // Each box is a little higher than the one before.
    things.extend(
        boxes
            .iter()
            .zip([0.15, 0.155, 0.16, 0.165, 0.17, 0.175, 0.18, 0.185])
            .map(|(id, low)| (id.as_str(), [0.1, 0.1, 0.15, low])),
    );
    let mut p = room(&things);
    build(&mut p, 60.0, None).unwrap();
    let first = &p.cues[0];
    assert!(lights(first, "wall"));
    let lit: Vec<&String> = boxes.iter().filter(|id| lights(first, id)).collect();
    assert_eq!(
        lit,
        ["box-3", "box-4", "box-5", "box-6", "box-7", "box-8"],
        "the six biggest that may be lit"
    );
    for id in &cables {
        assert!(!lights(first, id), "{id}");
        assert_eq!(first.values[&opacity(id)], ParamValue::Number(0.0), "{id}");
    }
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

#[test]
fn a_refusal_names_the_surfaces_that_are_kept_dark() {
    let mut p = room(&[CABLES, ("light switch", PANEL.1)]);
    assert_eq!(
        build(&mut p, 60.0, None).unwrap_err(),
        "There is nothing to put a show on: lumap keeps every surface here dark, as it is hidden \
         or its name says so (cables, light switch), so show one, rename one or add another in \
         Design."
    );
    // Hidden ones are named too, and a long list is cut short.
    let mut p = room(&[WALL, DOOR, FRAME_1, FRAME_2, BOX, SHELF]);
    for s in &mut p.surfaces {
        s.visible = false;
    }
    let why = build(&mut p, 60.0, None).unwrap_err();
    assert!(
        why.contains("(wall, door, frame-1, frame-2 and 2 more)"),
        "{why}"
    );
}

#[test]
fn a_door_that_is_the_biggest_thing_shows_the_looks_a_main_surface_shows() {
    // The door is bigger than the box, which is the main surface: as the biggest thing of its
    // projector it takes a scene's main looks, never the accent ones, which are brighter in
    // some scenes. So in every cue no look is brighter on the door than on the box.
    let mut p = room(&[("door", [0.3, 0.05, 0.7, 0.95]), FRAME_1, FRAME_2, BOX]);
    build(&mut p, 64.0, Some(&score(false))).unwrap();
    let mut looks = 0;
    for cue in &p.cues {
        for (address, value) in &cue.values {
            let Some(look) = address.strip_prefix("/surface/show-door-") else {
                continue;
            };
            let ParamValue::Number(on_door) = value else {
                continue;
            };
            if *on_door <= 0.0 {
                continue;
            }
            looks += 1;
            let on_box = match cue.values.get(&format!("/surface/show-box-{look}")) {
                Some(ParamValue::Number(level)) => *level,
                _ => 0.0,
            };
            assert!(
                *on_door <= on_box + 1e-9,
                "{look} is at {on_door} on the door and {on_box} on the main surface"
            );
        }
    }
    assert!(looks > 0, "the door is lit");
}
