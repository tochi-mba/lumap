//! The switch on an edge of the room: on and off, undo, what a person does to the light in
//! between, a new scan, and a wall that is in use.

use super::room_edges::{EdgeLight, EdgeRow};
use super::{Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, EdgeLook};
use lumap_core::warp::WarpKind;
use lumap_vision::room_features::{FeatureKind, RoomFeature};

/// A strip from `a` to `b`, in shares of the picture.
fn strip(a: (f64, f64), b: (f64, f64)) -> Vec<Vec2> {
    let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
    let thick = if (b.x - a.x).abs() > (b.y - a.y).abs() {
        Vec2::new(0.0, 0.014)
    } else {
        Vec2::new(0.008, 0.0)
    };
    if thick.x > 0.0 {
        vec![a, a + thick, b + thick, b]
    } else {
        vec![a, b, b + thick, a + thick]
    }
}

fn edge(id: &str, name: &str, a: (f64, f64), b: (f64, f64)) -> RoomFeature {
    RoomFeature {
        name: name.into(),
        sure: true,
        seen: strip(a, b),
        ..RoomFeature::from_outline(id, FeatureKind::Ledge, strip(a, b))
    }
}

/// What a scan of the test room finds: two ledges, an upright one, one it is less sure of and
/// cables.
fn found() -> Vec<RoomFeature> {
    vec![
        edge("ledge-1", "Long ledge, upper left", (0.2, 0.3), (0.6, 0.31)),
        edge("ledge-2", "Ledge, lower right", (0.55, 0.7), (0.85, 0.75)),
        edge("upright-1", "Upright edge, right", (0.9, 0.2), (0.91, 0.8)),
        RoomFeature {
            sure: false,
            ..edge(
                "ledge-3",
                "Short ledge, lower left",
                (0.1, 0.8),
                (0.25, 0.8),
            )
        },
        RoomFeature {
            name: "Clutter, top right".into(),
            ..RoomFeature::from_outline(
                "clutter-1",
                FeatureKind::Clutter,
                vec![
                    Vec2::new(0.7, 0.05),
                    Vec2::new(0.85, 0.05),
                    Vec2::new(0.85, 0.2),
                    Vec2::new(0.7, 0.2),
                ],
            )
        },
    ]
}

fn scanned(e: &mut Editor, projector: &str, features: Vec<RoomFeature>) {
    let mut scan = crate::scan::leaning_scan(projector);
    scan.features = features;
    e.scans.put(scan);
}

fn room() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    scanned(&mut e, "left", found());
    e
}

fn row(e: &Editor, id: &str) -> EdgeRow {
    e.room_edges()
        .into_iter()
        .find(|r| r.id == id)
        .unwrap_or_else(|| panic!("no row {id}"))
}

fn lit(e: &Editor) -> Vec<String> {
    e.room_edges()
        .into_iter()
        .filter(|r| r.light.is_on())
        .map(|r| r.id)
        .collect()
}

#[test]
fn on_then_off_leaves_the_show_exactly_as_it_was() {
    let mut e = room();
    let before = e.project.clone();
    for id in ["ledge-1", "ledge-2", "upright-1", "ledge-3", "clutter-1"] {
        let said = e.switch_room_edge("left", id, true).unwrap();
        assert!(said.starts_with("Light on "), "{said}");
        assert_eq!(lit(&e), [id]);
        let surface = row(&e, id).light.surface().unwrap().to_string();
        assert!(matches!(&e.selection, Selection::Surface { id, .. } if *id == surface));
        // Light lies on the edge itself, not in an upright box round it.
        let WarpKind::Quad(q) = &e.project.surface(&surface).unwrap().warp else {
            panic!("a plain quad");
        };
        assert_eq!(q.corners, row(&e, id).quad);
        e.switch_room_edge("left", id, false).unwrap();
        assert_eq!(e.project, before, "{id}");
        assert!(!matches!(&e.selection, Selection::Surface { id, .. } if *id == surface));
    }
}

#[test]
fn one_press_is_one_undo_step_and_the_rows_follow_it() {
    let mut e = room();
    let before = e.project.clone();
    e.switch_room_edge("left", "ledge-1", true).unwrap();
    let with = e.project.clone();
    e.set_room_edge_look("left", "ledge-1", EdgeLook::Colours)
        .unwrap();
    assert!(matches!(
        row(&e, "ledge-1").light,
        EdgeLight::On {
            look: Some(EdgeLook::Colours),
            changed: false,
            ..
        }
    ));
    e.undo();
    assert_eq!(e.project, with);
    e.undo();
    assert_eq!(e.project, before);
    assert!(lit(&e).is_empty());
    e.redo();
    assert_eq!(lit(&e), ["ledge-1"]);
    e.switch_room_edge("left", "ledge-1", false).unwrap();
    e.undo();
    assert_eq!(lit(&e), ["ledge-1"]);
}

#[test]
fn another_look_then_off_takes_everything_along() {
    let mut e = room();
    let before = e.project.clone();
    e.switch_room_edge("left", "ledge-1", true).unwrap();
    for look in EdgeLook::ALL {
        e.set_room_edge_look("left", "ledge-1", look).unwrap();
    }
    e.switch_room_edge("left", "ledge-1", false).unwrap();
    assert_eq!(e.project, before);
    assert!(e
        .set_room_edge_look("left", "ledge-1", EdgeLook::White)
        .unwrap_err()
        .contains("Switch the light on"));
}

#[test]
fn the_row_tells_the_truth_after_its_surface_is_deleted_or_another_show_opens() {
    let mut e = room();
    e.switch_room_edge("left", "ledge-1", true).unwrap();
    let surface = row(&e, "ledge-1").light.surface().unwrap().to_string();
    e.edit(|p| p.surfaces.retain(|s| s.id != surface));
    assert!(lit(&e).is_empty());
    e.undo();
    assert_eq!(lit(&e), ["ledge-1"]);
    e.project = demo_project();
    assert!(lit(&e).is_empty());
}

#[test]
fn light_a_person_changed_is_hidden_and_comes_back_as_they_left_it() {
    let mut e = room();
    e.switch_room_edge("left", "ledge-1", true).unwrap();
    let surface = row(&e, "ledge-1").light.surface().unwrap().to_string();
    e.edit(|p| p.surface_mut(&surface).unwrap().opacity = 0.3);
    assert!(matches!(
        row(&e, "ledge-1").light,
        EdgeLight::On { changed: true, .. }
    ));
    let said = e.switch_room_edge("left", "ledge-1", false).unwrap();
    assert!(said.contains("You changed"), "{said}");
    assert!(matches!(row(&e, "ledge-1").light, EdgeLight::Kept { .. }));
    e.switch_room_edge("left", "ledge-1", true).unwrap();
    let s = e.project.surface(&surface).unwrap();
    assert!(s.visible && (s.opacity - 0.3).abs() < 1e-9);
}

#[test]
fn a_surface_the_person_made_on_the_edge_counts_and_is_never_touched() {
    let mut e = room();
    e.edit(|p| {
        let mut s = p.surfaces[0].clone();
        s.id = "shelf-light".into();
        s.output = "left".into();
        s.warp = WarpKind::Quad(lumap_core::warp::Quad {
            corners: [(0.22, 0.29), (0.6, 0.3), (0.6, 0.325), (0.22, 0.315)]
                .map(|(x, y)| Vec2::new(x, y)),
        });
        p.surfaces.push(s);
    });
    let covered = row(&e, "ledge-1");
    assert_eq!(
        covered.light,
        EdgeLight::Covered {
            surface: "shelf-light".into()
        }
    );
    let before = e.project.clone();
    for on in [true, false] {
        let why = e.switch_room_edge("left", "ledge-1", on).unwrap_err();
        assert!(why.contains("shelf-light"), "{why}");
    }
    // All on lights the others and leaves it alone.
    e.switch_all_room_edges(true).unwrap();
    assert_eq!(lit(&e), ["ledge-1", "ledge-2", "upright-1"]);
    e.switch_all_room_edges(false).unwrap();
    assert_eq!(e.project, before);
}

#[test]
fn all_on_lights_what_the_scan_vouches_for_in_one_step() {
    let mut e = room();
    let before = e.project.clone();
    let order: Vec<String> = e.room_edges().into_iter().map(|r| r.id).collect();
    assert_eq!(e.switch_all_room_edges(true).unwrap(), "Light on 3 edges.");
    assert_eq!(lit(&e), ["ledge-1", "ledge-2", "upright-1"]);
    let after: Vec<String> = e.room_edges().into_iter().map(|r| r.id).collect();
    assert_eq!(order, after, "a switch never moves a row");
    assert_eq!(
        e.switch_all_room_edges(true).unwrap(),
        "Every edge is lit already."
    );
    e.undo();
    assert_eq!(e.project, before);
    e.redo();
    e.switch_room_edge("left", "ledge-3", true).unwrap();
    assert_eq!(
        e.switch_all_room_edges(false).unwrap(),
        "Light off 4 edges."
    );
    assert_eq!(e.project, before);
    assert_eq!(e.switch_all_room_edges(false).unwrap(), "No edge is lit.");
}

#[test]
fn a_new_scan_keeps_the_light_with_its_edge() {
    let mut e = room();
    e.switch_room_edge("left", "ledge-2", true).unwrap();
    // Scanned again: one more edge first, so every id moves on, and each a little elsewhere.
    scanned(
        &mut e,
        "left",
        vec![
            edge("ledge-1", "Ledge, top left", (0.1, 0.1), (0.4, 0.1)),
            edge(
                "ledge-2",
                "Long ledge, upper left",
                (0.205, 0.302),
                (0.6, 0.312),
            ),
            edge("ledge-3", "Ledge, lower right", (0.54, 0.705), (0.84, 0.75)),
        ],
    );
    assert_eq!(lit(&e), ["ledge-3"]);
    // Scanned again and not found: it can still be switched off here, under its old name.
    scanned(
        &mut e,
        "left",
        vec![edge(
            "ledge-1",
            "Ledge, lower right",
            (0.6, 0.9),
            (0.9, 0.9),
        )],
    );
    let rows = e.room_edges();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].name, "Ledge, lower right, from an earlier scan");
    assert!(rows[1].light.is_on() && rows[1].kind.is_none());
    let (projector, id) = (rows[1].projector.clone(), rows[1].id.clone());
    e.switch_room_edge(&projector, &id, false).unwrap();
    assert_eq!(e.project, demo_project());
    assert_eq!(e.room_edges().len(), 1);
}

#[test]
fn two_projectors_are_told_apart_and_no_two_rows_share_a_name() {
    let mut e = room();
    assert!(e.room_edges().iter().all(|r| !r.name.contains("projector")));
    scanned(&mut e, "right", found());
    let rows = e.room_edges();
    let mut names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains(&"Long ledge, upper left, projector right"));
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 10);
    e.switch_room_edge("right", "ledge-1", true).unwrap();
    let on: Vec<EdgeRow> = e
        .room_edges()
        .into_iter()
        .filter(|r| r.light.is_on())
        .collect();
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].projector, "right");
    let json = on[0].json();
    assert_eq!(json["light"], "on");
    assert_eq!(json["look"], "warm");
    assert_eq!(json["name"], "Long ledge, upper left, projector right");
}

#[test]
fn an_edge_is_lit_by_its_name_and_a_wrong_name_is_answered_with_the_right_ones() {
    let mut e = room();
    let before = e.project.clone();
    let said = e
        .light_room_edge(None, Some("long ledge, upper left"), true, Some("line"))
        .unwrap();
    assert_eq!(said, "Bright white line on Long ledge, upper left.");
    assert_eq!(lit(&e), ["ledge-1"]);
    let phone = e.remote_room_edges();
    assert_eq!(phone.len(), 3);
    assert!(phone[0].on && !phone[0].yours && !phone[1].on);
    e.light_room_edge(Some("left"), Some("ledge-1"), false, None)
        .unwrap();
    assert_eq!(e.project, before);
    let why = e
        .light_room_edge(None, Some("shelf"), true, None)
        .unwrap_err();
    assert!(why.contains("Ledge, lower right"), "{why}");
    let why = e
        .light_room_edge(None, Some("ledge-1"), true, Some("neon"))
        .unwrap_err();
    assert!(why.contains("warm, white, line, colours"), "{why}");
    let why = e
        .light_room_edge(Some("right"), Some("ledge-1"), true, None)
        .unwrap_err();
    assert!(why.contains("scan the room first"), "{why}");
    scanned(&mut e, "right", found());
    let why = e
        .light_room_edge(None, Some("ledge-1"), true, None)
        .unwrap_err();
    assert!(why.starts_with("Which one"), "{why}");
    e.light_room_edge(None, None, true, None).unwrap();
    assert_eq!(lit(&e).len(), 6);
}

#[test]
fn a_game_on_the_wall_is_not_ended_by_a_switch() {
    let mut e = room();
    e.project.game.enabled = true;
    let said = e.switch_room_edge("left", "ledge-1", true).unwrap();
    assert!(said.contains("game"), "{said}");
    assert!(e.project.game.enabled);
    assert!(e.switch_room_edge("left", "no-such", true).is_err());
}

#[test]
fn each_reason_for_an_empty_list_has_its_own_sentence() {
    let mut e = Editor::new(demo_project(), None);
    let notes = e.room_edge_notes();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].scan && notes[0].projector.is_none());
    for o in &mut e.project.outputs {
        (o.width, o.height) = (320, 180);
    }
    scanned(&mut e, "left", Vec::new());
    let notes = e.room_edge_notes();
    assert!(notes[0].said.contains("found no edge"), "{notes:?}");
    assert!(notes[1].said.contains("has no scan"), "{notes:?}");
    scanned(&mut e, "left", found());
    scanned(&mut e, "right", found());
    assert!(e.room_edge_notes().is_empty());
    e.project.outputs[0].width = 1920;
    let notes = e.room_edge_notes();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].said.contains("1920"), "{notes:?}");
}
