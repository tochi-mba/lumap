//! Choosing built-in looks through the real UI: the welcome chips, the surface inspector and
//! the "+ content" menu grouped by category.

use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, BlendMode, GeneratorKind, SourceKind};
use lumap_core::warp::Quad;

#[test]
fn a_welcome_chip_puts_the_look_on_every_surface_and_closes_the_welcome() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, "Campfire");
    let state = h.state();
    assert!(!state.panels.home);
    assert_eq!(
        state.panels.workspace,
        crate::editor::panels::shell::Workspace::Design
    );
    assert_eq!(
        state.panels.design_tab,
        crate::editor::panels::DesignTab::Library
    );
    assert!(state
        .editor
        .project
        .surfaces
        .iter()
        .all(|s| s.source == "look-campfire"));
    assert!(matches!(
        state.editor.project.source("look-campfire").unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::Fire,
            ..
        }
    ));
    assert_eq!(state.editor.status, "Campfire on every surface");
    // One undo puts every surface back.
    click(&mut h, "Undo");
    assert!(h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .all(|s| s.source != "look-campfire"));
}

#[test]
fn the_surface_inspector_applies_the_chosen_look_to_that_surface() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Night windows");
    let p = &h.state().editor.project;
    let left = p.surface("wall-left").unwrap();
    assert_eq!(left.source, "look-night-windows");
    assert_eq!(left.blend_mode, BlendMode::Normal);
    assert_ne!(
        p.surface("wall-right").unwrap().source,
        "look-night-windows"
    );
}

#[test]
fn the_source_menu_groups_generators_by_category() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    click(&mut h, "+ Add");
    click(&mut h, "Generator");
    // Two "Nature"s: the open menu's and the library's category header; take the menu item.
    h.get_all_by_label("Nature").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Generator: Aurora");
    assert!(h.state().editor.project.sources.iter().any(|s| matches!(
        s.kind,
        SourceKind::Generator {
            pattern: GeneratorKind::Aurora,
            ..
        }
    )));
}

#[test]
fn the_library_lays_the_edges_of_the_room_over_every_scanned_projector() {
    let mut p = demo_project();
    p.outputs[0].scan = Some("demo.scan/left".into());
    p.outputs[1].scan = Some("demo.scan/right".into());
    let mut h = harness(Editor::new(p, None));
    design_library(&mut h);
    h.get_by_label("Room view of");
    // On, off again from the same place, and on.
    let bare = h.state().editor.project.surfaces.clone();
    let put_over = crate::editor::panels::steps::roomview::PUT_OVER;
    let take_off = crate::editor::panels::steps::roomview::TAKE_OFF;
    click(&mut h, put_over);
    assert_ne!(h.state().editor.project.surfaces, bare);
    click(&mut h, take_off);
    assert_eq!(h.state().editor.project.surfaces, bare);
    click(&mut h, put_over);
    let p = &h.state().editor.project;
    assert!(matches!(
        &p.source("room-edges").unwrap().kind,
        SourceKind::RoomEdges { projector, .. } if projector == "left"
    ));
    assert_eq!(
        p.source("room-room-edges").map(|s| &s.kind),
        Some(&SourceKind::RoomView {
            content: "room-edges".into()
        })
    );
    let outputs: Vec<&str> = p
        .surfaces
        .iter()
        .filter(|s| s.source == "room-room-edges")
        .map(|s| s.output.as_str())
        .collect();
    assert_eq!(outputs, ["left", "right"]);
    // The room view's own panel: what it shows and each projector's share.
    h.state_mut().editor.selection = Selection::Source("room-room-edges".into());
    settle(&mut h);
    h.get_by_label("Shows");
    h.get_by_label("left: its scan is not in yet");
    h.get_by_label("Lay over every scanned projector");
}

#[test]
fn somebodys_in_there_lights_round_the_chosen_door_and_one_undo_takes_it_away() {
    let mut h = harness(Editor::new(door_demo(0.8), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    let before = h.state().editor.project.clone();
    design_library(&mut h);
    click(&mut h, "Somebody's in there");
    let behind = lumap_core::behind_door::behind_id("wall-left");
    let p = &h.state().editor.project;
    // A surface behind the door, a little larger, carries the light; the door shows black.
    let light = p.surface(&behind).unwrap();
    assert_eq!(light.source, "look-somebodys-in-there");
    assert_eq!(light.blend_mode, BlendMode::Screen);
    assert!(matches!(
        p.source("look-somebodys-in-there").unwrap().kind,
        SourceKind::Generator {
            pattern: GeneratorKind::SomebodysInThere,
            audio_reactive: true,
            ..
        }
    ));
    let door = p.surface("wall-left").unwrap();
    assert!(matches!(
        p.source(&door.source).unwrap().kind,
        SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0]
        }
    ));
    assert_eq!(p.surfaces.len(), before.surfaces.len() + 1);
    assert_ne!(p.surface("wall-right").unwrap().source, door.source);
    // One undo takes the light's surface away and gives the door back what it showed.
    click(&mut h, "Undo");
    let p = &h.state().editor.project;
    assert!(p.surface(&behind).is_none());
    assert_eq!(p.surfaces, before.surfaces);
}

/// The demo show with `wall-left` a door-sized surface whose bottom is `bottom` down the
/// picture.
fn door_demo(bottom: f64) -> lumap_core::project::Project {
    let mut p = demo_project();
    p.surface_mut("wall-left").unwrap().warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.4, 0.3),
            Vec2::new(0.6, 0.3),
            Vec2::new(0.6, bottom),
            Vec2::new(0.4, bottom),
        ],
    });
    p
}

#[test]
fn a_door_the_projector_does_not_reach_below_gets_no_floor_light_and_says_why() {
    use lumap_core::behind_door::sides;
    let mut h = harness(Editor::new(door_demo(1.05), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Somebody's in there");
    assert_eq!(
        sides::off(&h.state().editor.project, "wall-left"),
        [false, false, true, false]
    );
    // The door's own panel shows the side off, and why, and turns it back on by hand.
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    h.get_by_label(sides::OUT_OF_REACH);
    click(&mut h, sides::Side::Bottom.label());
    assert_eq!(
        sides::off(&h.state().editor.project, "wall-left"),
        [false; 4]
    );
    // And off again, now as a person's choice; one undo is one switch.
    click(&mut h, sides::Side::Top.label());
    assert!(sides::off(&h.state().editor.project, "wall-left")[0]);
    click(&mut h, "Undo");
    assert_eq!(
        sides::off(&h.state().editor.project, "wall-left"),
        [false; 4]
    );
}

#[test]
fn a_door_with_no_wall_in_the_picture_is_refused_in_plain_words() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut()
        .editor
        .project
        .surface_mut("wall-left")
        .unwrap()
        .warp = WarpKind::Quad(Quad::full_frame());
    let before = h.state().editor.project.clone();
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Somebody's in there");
    let state = h.state();
    assert_eq!(state.editor.project.surfaces, before.surfaces);
    assert_eq!(state.editor.status, lumap_core::behind_door::sides::NOWHERE);
}
