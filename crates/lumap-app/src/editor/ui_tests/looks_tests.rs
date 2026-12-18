//! Choosing built-in looks through the real UI: the welcome chips, the surface inspector and
//! the "+ content" menu grouped by category.

use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, BlendMode, GeneratorKind, SourceKind};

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
