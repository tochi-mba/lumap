use super::*;
use crate::scan::map_room::scan_of;
use lumap_core::geom::Vec2;

const DOOR: (&str, [f64; 4]) = ("Door", [200.0, 40.0, 60.0, 130.0]);
const FRAME: (&str, [f64; 4]) = ("Frame", [40.0, 40.0, 70.0, 50.0]);
const WALL: &str = "projector-1-wall";

fn display(name: &str, x: i32) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width: 1280,
        height: 720,
        scale: 1.0,
    }
}

fn lit() -> Editor {
    let show = lit_show("Living room", &[display("DISPLAY2", 1920)]);
    assert!(
        !show.validate().iter().any(|i| i.error),
        "{:?}",
        show.validate()
    );
    Editor::new(show, None)
}

/// The lit show with a scan that found `things`.
fn seen(things: &[(&str, [f64; 4])]) -> Editor {
    let mut e = lit();
    e.scans.put(scan_of("projector-1", things));
    e
}

fn sources(e: &Editor) -> Vec<&str> {
    e.project.sources.iter().map(|s| s.id.as_str()).collect()
}

#[test]
fn the_first_light_is_even_and_warm_over_the_whole_picture_of_every_projector() {
    let show = lit_show("x", &[display("DISPLAY2", 1920), display("DISPLAY3", 3200)]);
    assert_eq!(show.outputs.len(), 2);
    assert_eq!(
        show.outputs[1].placement.as_ref().unwrap().monitor,
        "DISPLAY3"
    );
    assert_eq!((show.outputs[0].width, show.outputs[0].height), (1280, 720));
    for o in &show.outputs {
        let on = show.surfaces_for_output(&o.id);
        assert_eq!(on.len(), 1);
        assert_eq!(on[0].warp, WarpKind::Quad(Quad::full_frame()));
        let kind = &show.source(&on[0].source).unwrap().kind;
        assert_eq!(kind, &SourceKind::Solid { color: GLOW }, "no test grid");
    }
    let practice = practice_show("x");
    assert!(practice.outputs[0].placement.is_none());
    assert_eq!(to_fit(&practice).as_deref(), Some(WALL));
}

#[test]
fn every_piece_there_is_goes_on_the_wall_and_leaves_nothing_of_the_one_before() {
    for known in [false, true] {
        let mut e = if known { seen(&[DOOR]) } else { lit() };
        let mut made = Vec::new();
        for piece in pieces(known, false) {
            wear(&mut e, piece, None, &mut made).unwrap();
            assert_eq!(e.project.surfaces.len(), 1);
            assert_eq!(sources(&e).len(), 1, "{piece:?}: {:?}", sources(&e));
            let wall = e.project.surface(WALL).unwrap();
            assert!(wall.visible);
            let shown = &e.project.source(&wall.source).unwrap().kind;
            match piece {
                Piece::Look(name) => {
                    assert_eq!(shown, &looks::find(name).unwrap().source_kind(), "{name}");
                }
                Piece::Room(want) => {
                    let SourceKind::Room {
                        effect, projector, ..
                    } = shown
                    else {
                        panic!("{shown:?}");
                    };
                    assert_eq!((*effect, projector.as_str()), (want, "projector-1"));
                }
            }
            assert!(!e.project.validate().iter().any(|i| i.error));
            let selected = Selection::Surface {
                id: WALL.into(),
                mask: None,
            };
            assert_eq!(e.selection, selected);
        }
        assert!(made.is_empty());
    }
}

#[test]
fn an_effect_that_plays_with_the_room_is_drawn_for_each_projector() {
    let show = lit_show("x", &[display("DISPLAY2", 1920), display("DISPLAY3", 3200)]);
    let mut e = Editor::new(show, None);
    let trace = Piece::Room(RoomEffect::Trace);
    wear(&mut e, trace, None, &mut Vec::new()).unwrap();
    assert_eq!(
        sources(&e),
        ["trace-the-room-projector-1", "trace-the-room-projector-2"]
    );
    wear(&mut e, Piece::Look("Campfire"), None, &mut Vec::new()).unwrap();
    assert_eq!(sources(&e), ["look-campfire"]);
}

#[test]
fn one_thing_shows_it_alone_and_the_wall_comes_back_whole() {
    let mut e = seen(&[DOOR, FRAME]);
    let on = things(&e);
    let called: Vec<&str> = on.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(called, ["Door", "Frame"], "the largest first");
    let mut made = Vec::new();
    let look = Piece::Look("Campfire");
    wear(&mut e, look, Some(&on[0]), &mut made).unwrap();
    assert_eq!(made, ["door"]);
    let s = |id: &str, e: &Editor| e.project.surface(id).map(|s| (s.visible, s.source.clone()));
    assert_eq!(s("door", &e), Some((true, "look-campfire".into())));
    assert!(!s(WALL, &e).unwrap().0, "the wall round it is dark");
    // Pressed again it stays the one surface.
    wear(&mut e, Piece::Look("Sky lanterns"), Some(&on[0]), &mut made).unwrap();
    assert_eq!(e.project.surfaces.len(), 2);
    // Another thing takes its place, and the whole wall that one's.
    wear(&mut e, look, Some(&on[1]), &mut made).unwrap();
    assert_eq!(made, ["frame"]);
    assert!(e.project.surface("door").is_none());
    wear(&mut e, look, None, &mut made).unwrap();
    assert_eq!(e.project.surfaces.len(), 1);
    assert!(s(WALL, &e).unwrap().0);
    assert!(made.is_empty());
}

#[test]
fn a_run_closed_in_the_middle_still_knows_what_it_made() {
    let mut e = seen(&[DOOR, FRAME]);
    let on = things(&e);
    let look = Piece::Look("Campfire");
    wear(&mut e, look, Some(&on[0]), &mut Vec::new()).unwrap();
    let mut made = made_before(&e);
    assert_eq!(made, ["door"]);
    wear(&mut e, look, None, &mut made).unwrap();
    assert_eq!(e.project.surfaces.len(), 1);
}

#[test]
fn what_somebody_brought_themselves_stays() {
    let mut e = seen(&[DOOR]);
    e.project.sources.push(Source {
        id: "holiday".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    let own = whole_wall("mine", "projector-1");
    e.project.surfaces.push(own);
    wear(&mut e, Piece::Look("Campfire"), None, &mut Vec::new()).unwrap();
    assert!(e.project.source("holiday").is_some());
    assert!(e.project.surface("mine").is_some());
    assert!(e.project.source(GLOW_ID).is_some(), "it is still shown");
}

#[test]
fn two_things_of_one_name_are_told_apart_and_a_place_like_the_whole_wall_is_not_offered() {
    let whole = ("Wall", [0.0, 0.0, 320.0, 180.0]);
    let other = ("Door", [40.0, 40.0, 40.0, 100.0]);
    let e = seen(&[whole, DOOR, other]);
    let called: Vec<String> = things(&e).into_iter().map(|t| t.name).collect();
    assert_eq!(called, ["Door", "Door 2"]);
    let many: Vec<(&str, [f64; 4])> = (0..8)
        .map(|i| ("Tile", [f64::from(i) * 38.0, 40.0, 30.0, 60.0]))
        .collect();
    assert_eq!(things(&seen(&many)).len(), MOST_THINGS);
    assert!(things(&lit()).is_empty());
}

#[test]
fn the_corners_somebody_dragged_stay_when_something_plays() {
    let mut e = lit();
    let mut quad = Quad::full_frame();
    quad.set_corner(0, Vec2::new(0.1, 0.05));
    assert!(e.set_warp(WALL, WarpKind::Quad(quad)));
    wear(&mut e, Piece::Look("Campfire"), None, &mut Vec::new()).unwrap();
    assert_eq!(e.project.surface(WALL).unwrap().warp, WarpKind::Quad(quad));
}

#[test]
fn nothing_changes_in_a_live_show() {
    let mut e = lit();
    e.show_mode = true;
    let before = e.project.clone();
    let look = Piece::Look("Campfire");
    assert!(wear(&mut e, look, None, &mut Vec::new()).is_err());
    assert_eq!(e.project, before);
}

#[test]
fn a_show_that_is_opened_again_says_what_plays_and_where() {
    let mut e = seen(&[DOOR, FRAME]);
    assert_eq!(worn(&e), None, "the warm light is nothing to pick");
    let mut made = Vec::new();
    for piece in [Piece::Look("Campfire"), Piece::Room(RoomEffect::Snow)] {
        wear(&mut e, piece, None, &mut made).unwrap();
        assert_eq!(worn(&e), Some((piece, None)));
    }
    let door = things(&e).into_iter().find(|t| t.name == "Door").unwrap();
    let look = Piece::Look("Sky lanterns");
    wear(&mut e, look, Some(&door), &mut made).unwrap();
    assert_eq!(worn(&e), Some((look, Some(door))));
}
