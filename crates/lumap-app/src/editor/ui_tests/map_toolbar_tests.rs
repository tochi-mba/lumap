//! The Map canvas toolbar through the real UI: the one view switcher, the "+ Add" and "Tools"
//! menus, Hands under Edit on the wall, and the strips docked in the canvas's corner.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::canvas::{CanvasView, Tool, NO_ROOM_YET};
use crate::editor::panels::steps::map::{tools_title, ADD_MENU, FIT_VIEW_HINT, TOOLS_MENU};
use crate::editor::panels::steps::map_views::{SeenFrom, NEEDS_SCAN};
use egui_kittest::kittest::NodeT;

fn on_map() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h
}

/// Gives the first projector a scan, named by the show the way a real scan leaves it.
fn scan_left(h: &mut Harness<'static, LumapApp>) {
    let left = h.state().editor.project.outputs[0].id.clone();
    let scan = crate::editor::wall::tests::leaning_scan(&left);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(h);
}

fn open_view(h: &mut Harness<'static, LumapApp>) {
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(h);
}

/// What the closed view switcher shows.
fn view_text(h: &Harness<'static, LumapApp>) -> Option<String> {
    h.get_by_role_and_label(Role::ComboBox, "View").value()
}

fn select_wall_left(h: &mut Harness<'static, LumapApp>) {
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(h);
}

#[test]
fn one_view_switcher_replaces_the_buttons_and_offers_the_room_only_after_a_scan() {
    let mut h = on_map();
    // One control: the pair of buttons and the "Seen from" dropdown are gone.
    assert!(h
        .query_by_role_and_label(Role::ComboBox, "Seen from")
        .is_none());
    assert!(h.query_by_label("Whole room").is_none());
    assert_eq!(view_text(&h).as_deref(), Some("Projector"));

    // No scan yet: the list has the projector's own picture only, and says why.
    open_view(&mut h);
    assert!(h.query_by_label("Whole room").is_none());
    assert!(h.query_by_label("Main camera").is_none());
    assert!(h.query_by_label(NEEDS_SCAN).is_some());
    click(&mut h, "Projector");
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
    assert!(
        h.query_by_label(NEEDS_SCAN).is_none(),
        "picking a view closes the list"
    );

    scan_left(&mut h);
    open_view(&mut h);
    assert!(h.query_by_label(NEEDS_SCAN).is_none());
    click(&mut h, "Whole room");
    assert_eq!(h.state().canvas.view, CanvasView::WholeRoom);
    assert_eq!(h.state().canvas.seen_from, SeenFrom::MainCamera);
    assert_eq!(view_text(&h).as_deref(), Some("Whole room"));

    open_view(&mut h);
    click(&mut h, "Projector");
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
    assert_eq!(h.state().canvas.seen_from, SeenFrom::Projector);
    assert_eq!(view_text(&h).as_deref(), Some("Projector"));
}

#[test]
fn a_room_view_with_no_scan_goes_back_to_the_projector_and_says_why() {
    let mut h = on_map();
    {
        let canvas = &mut h.state_mut().canvas;
        canvas.view = CanvasView::WholeRoom;
        canvas.seen_from = SeenFrom::MainCamera;
    }
    settle(&mut h);
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
    assert_eq!(
        h.state().canvas.seen_from,
        SeenFrom::Projector,
        "the switcher follows what the canvas shows"
    );
    assert_eq!(h.state().editor.status, NO_ROOM_YET);
    assert_eq!(view_text(&h).as_deref(), Some("Projector"));
}

#[test]
fn adding_and_tools_are_two_menus_and_the_scan_tools_wait_for_a_scan() {
    let mut h = on_map();
    click(&mut h, "wall-left");
    // Loose on the toolbar: only the groups.
    for inside in [
        "Add surface",
        "Add cut-out",
        "Straight screen",
        "Pick a thing in the photo",
        "Pin a point",
        "Even out bright and pale",
        "Mappings",
    ] {
        assert!(
            h.query_by_label(inside).is_none(),
            "{inside} belongs in a menu"
        );
    }
    for group in [
        ADD_MENU,
        TOOLS_MENU,
        "Overlays",
        "Snap",
        "Edit on the wall",
        "Show all of it",
    ] {
        assert!(
            h.query_by_label(group).is_some(),
            "the toolbar is missing {group}"
        );
    }

    click(&mut h, ADD_MENU);
    for item in ["Add surface", "Add cut-out", "Straight screen"] {
        assert!(h.query_by_label(item).is_some(), "+ Add is missing {item}");
    }
    let before = h.state().editor.project.surfaces.len();
    click(&mut h, "Add surface");
    assert_eq!(h.state().editor.project.surfaces.len(), before + 1);
    assert!(
        h.query_by_label("Add cut-out").is_none(),
        "picking an item closes the menu"
    );

    // Without a scan the tools that work on the wall photo are listed, greyed out.
    select_wall_left(&mut h);
    click(&mut h, TOOLS_MENU);
    for item in [
        "Find surfaces",
        "Pick a thing in the photo",
        "Pin a point",
        "Even out bright and pale",
    ] {
        assert!(
            h.get_by_label(item).accesskit_node().is_disabled(),
            "{item} needs a scan"
        );
    }
    assert!(
        !h.get_by_label("Mappings").accesskit_node().is_disabled(),
        "saved mappings need no scan"
    );
    click(&mut h, TOOLS_MENU);
    assert!(h.query_by_label("Pick a thing in the photo").is_none());

    scan_left(&mut h);
    click(&mut h, TOOLS_MENU);
    let found = h.state().editor.scans.get("left").unwrap().found.len();
    assert!(h
        .query_by_label(&format!("Find surfaces ({found})"))
        .is_some());
    click(&mut h, "Pick a thing in the photo");
    assert_eq!(h.state().canvas.tool, Tool::Pick);
    assert!(
        h.query_by_label("Pick tool").is_some(),
        "the tool in use has its strip on the canvas"
    );
    // The button now names the tool in use and is still found as "Tools".
    click(&mut h, TOOLS_MENU);
    click(&mut h, "Pin a point");
    assert_eq!(h.state().canvas.tool, Tool::Pin);
    assert!(h.query_by_label("Pick tool").is_none());
    assert!(h.query_by_label("Pin tool").is_some());
    click(&mut h, "Done");
    assert_eq!(h.state().canvas.tool, Tool::Edit);
    assert!(h.query_by_label("Pin tool").is_none());
}

#[test]
fn hands_is_offered_only_while_edit_on_the_wall_is_on() {
    let _settings = settings_guard();
    let mut h = on_map();
    h.state_mut().editor.edit_on_wall = true;
    settle(&mut h);
    // No scan: nothing to pinch against, so no Hands at all.
    assert!(h.query_by_label("Hands").is_none());
    scan_left(&mut h);
    assert!(
        h.query_by_label("Hands").is_some(),
        "offered beside Edit on the wall"
    );
    click(&mut h, "Edit on the wall");
    assert!(!h.state().editor.edit_on_wall);
    assert!(
        h.query_by_label("Hands").is_none(),
        "gone with Edit on the wall"
    );
    assert!(!h.state().canvas.hands_map);
    // Back on, for the tests that share the saved settings.
    click(&mut h, "Edit on the wall");
    assert!(h.state().editor.edit_on_wall);
    assert!(h.query_by_label("Hands").is_some());
    assert!(!h.state().canvas.hands_map, "it does not turn itself on");
}

#[test]
fn the_canvas_strips_stack_in_one_dock_and_the_tool_strip_outlives_the_focus_map() {
    let mut h = on_map();
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    scan.found = vec![lumap_vision::find::Suggestion {
        kind: lumap_vision::find::SuggestionKind::Quad,
        points: vec![
            Vec2::new(40.0, 30.0),
            Vec2::new(200.0, 30.0),
            Vec2::new(200.0, 120.0),
            Vec2::new(40.0, 120.0),
        ],
        score: 0.9,
        label: "door".into(),
    }];
    // A scan that measured focus, so the Focus map really draws, key and all.
    let (w, hh) = (scan.white.width, scan.white.height);
    scan.sharp = lumap_vision::Rgba::from_fn(w, hh, |_, _| [3, 8, 24, 56]);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    {
        // Everything that used to be drawn over each other, at once.
        let canvas = &mut h.state_mut().canvas;
        canvas.focus.preview = true;
        canvas.focus.map = true;
        canvas.show_found = true;
        canvas.tool = Tool::Pick;
    }
    settle(&mut h);
    let pill = h.get_by_label("Simulate room optics: on").rect();
    let tool = h.get_by_label("Pick tool").rect();
    let found = h.get_by_label("1 area found").rect();
    assert!(
        pill.bottom() <= tool.top(),
        "the pill sits above the tool strip: {pill:?} {tool:?}"
    );
    assert!(
        tool.bottom() <= found.top(),
        "the tool strip sits above the found areas: {tool:?} {found:?}"
    );

    // Docked to the canvas's corner, not to the picture: panning does not move them.
    h.state_mut().canvas.pan = egui::vec2(120.0, 60.0);
    settle(&mut h);
    let panned = h.get_by_label("Pick tool").rect();
    assert!(
        (panned.min - tool.min).length() < 0.5,
        "{panned:?} {tool:?}"
    );

    // The Focus map is on, and the tool in use still says so and still has its way out.
    assert!(h.state().canvas.focus.map);
    click(&mut h, "Done");
    assert_eq!(h.state().canvas.tool, Tool::Edit);
    assert!(h.query_by_label("Pick tool").is_none());
    assert!(h.query_by_label("1 area found").is_some());
}

#[test]
fn simulate_room_optics_is_one_name_on_the_checkbox_and_the_canvas_pill() {
    let mut h = on_map();
    scan_left(&mut h);
    assert!(h.query_by_label("Simulate room optics: on").is_none());
    click(&mut h, "Overlays");
    assert!(
        h.query_by_label("Room preview").is_none(),
        "the old name is gone"
    );
    click(&mut h, "Simulate room optics");
    assert!(h.state().canvas.focus.preview);
    assert!(
        h.query_by_label("Simulate room optics: on").is_some(),
        "the pill on the canvas says the same words"
    );
    click(&mut h, "Overlays");
    click(&mut h, "Simulate room optics");
    assert!(!h.state().canvas.focus.preview);
    assert!(h.query_by_label("Simulate room optics: on").is_none());
}

#[test]
fn the_fit_view_tooltip_spells_out_its_key_and_the_tools_button_names_the_tool() {
    assert!(!FIT_VIEW_HINT.contains("(0)"), "a bare (0) read as a count");
    assert!(FIT_VIEW_HINT.contains("0 (zero) key"));
    assert!(FIT_VIEW_HINT.is_ascii());
    assert_eq!(tools_title(Tool::Edit), "Tools");
    assert_eq!(tools_title(Tool::Pick), "Tools: Pick");
    assert_eq!(tools_title(Tool::Pin), "Tools: Pin");
    assert_eq!((ADD_MENU, TOOLS_MENU), ("Add to canvas", "Tools"));
}
