//! A greyed control's own button does the step that is missing, and brings the person back to
//! what they wanted: pressed through the real UI, with nothing happening between the presses.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::canvas::CanvasView;
use crate::editor::panels::missing::NOT_NOW_NAME;
use crate::editor::panels::scan::StudioTab;
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::steps::map::TOOLS_MENU;
use crate::editor::panels::steps::map_views::SeenFrom;
use egui_kittest::kittest::NodeT as _;
use lumap_core::project::{Placement, Project};
use lumap_session::scan::rematch::fixture::{wall_scan, Thing, PROJECTOR};
use std::path::Path;

const DOOR: Thing = Thing {
    name: "door",
    kind: "door",
    at: [20.0, 15.0, 50.0, 75.0],
    colour: [160, 90, 50],
};

const FROM_SURFACE: &str = "Scan this projector, to look closer or check this surface";
const CHECK: &str = "Check on the wall, now the scan is done";
const FROM_VIEW: &str = "Scan the room, to see it from the camera";
const SEE_ROOM: &str = "See the whole room, now the scan is done";

/// The demo show in Design, saved in `dir`, with `left` on a display and no scan.
fn unscanned(dir: &Path) -> Harness<'static, LumapApp> {
    let mut p = demo_project();
    let left = &mut p.outputs[0];
    (left.width, left.height) = PROJECTOR;
    left.placement = Some(Placement {
        monitor: "DISPLAY2".into(),
        x: 1920,
        y: 0,
    });
    let mut editor = Editor::new(p, None);
    editor.path = Some(dir.join("gala.lumap.toml"));
    let mut h = harness(editor);
    h.state_mut().settings.scan_closeups = false;
    design_surfaces(&mut h);
    h
}

/// The camera has seen every stripe: the running scan of `left` lands.
fn land(h: &mut Harness<'static, LumapApp>, dir: &Path) {
    let scan = wall_scan("left", dir.join("new"), &[DOOR], Vec2::ZERO);
    // A real scan takes its stripes off the wall when the last photo is in, before it is done;
    // a scan landed here skips that, and what waits for the scan waits for a free wall too.
    h.state_mut().editor.scan_pattern = None;
    let session = h.state_mut().scan.as_mut().unwrap();
    session.land_for_test(scan).unwrap();
    h.run_steps(6);
    assert!(h.state().editor.scans.get("left").is_some(), "it landed");
}

fn has(h: &Harness<'static, LumapApp>, name: &str) -> bool {
    h.query_by_label(name).is_some()
}

fn open_view(h: &mut Harness<'static, LumapApp>) {
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(h);
}

fn empty() -> Harness<'static, LumapApp> {
    harness(Editor::new(Project::default(), None))
}

#[test]
fn a_surface_asks_for_its_scan_and_is_checked_after_it_with_one_press() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = unscanned(dir.path());
    let rect = h.state().canvas.last_rect.unwrap();
    right_click_at(&mut h, rect.center());
    item(&mut h, FROM_SURFACE);
    assert!(h.state().scan.is_some(), "one press started the scan");
    assert!(h.state().panels.scan_sheet);
    assert!(!has(&h, CHECK), "nothing is offered before it is done");

    // Somebody looks elsewhere while it runs.
    h.state_mut().panels.workspace = Workspace::Rig;
    h.state_mut().editor.selection = Selection::None;
    land(&mut h, dir.path());
    assert!(has(&h, CHECK), "{:?}", h.state().panels.missing);
    h.run_steps(30);
    assert!(!h.state().live.align.open, "never by itself");
    assert_eq!(h.state().panels.workspace, Workspace::Rig);

    item(&mut h, CHECK);
    assert!(h.state().live.align.open, "the check they wanted");
    assert!(!h.state().panels.scan_sheet);
    assert_eq!(h.state().panels.workspace, Workspace::Design);
    assert!(
        matches!(&h.state().editor.selection, Selection::Surface { id, .. } if id == "wall-left")
    );
    assert!(h.state().panels.missing.is_none(), "offered once");
}

#[test]
fn the_view_list_scans_the_room_and_then_shows_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = unscanned(dir.path());
    open_view(&mut h);
    item(&mut h, FROM_VIEW);
    land(&mut h, dir.path());

    // The sheet closed, the offer waits above the canvas.
    h.state_mut().close_scan();
    settle(&mut h);
    assert_eq!(h.get_all_by_label(SEE_ROOM).count(), 1);
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
    click(&mut h, SEE_ROOM);
    assert_eq!(h.state().canvas.view, CanvasView::WholeRoom);
    assert_eq!(h.state().canvas.seen_from, SeenFrom::MainCamera);
    assert!(!has(&h, SEE_ROOM));
}

#[test]
fn an_offer_is_put_away_with_not_now_and_a_scan_called_off_offers_nothing() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = unscanned(dir.path());
    open_view(&mut h);
    item(&mut h, FROM_VIEW);
    assert!(h.state().panels.missing.is_some());
    h.state_mut().cancel_scan();
    h.state_mut().close_scan();
    settle(&mut h);
    assert!(h.state().panels.missing.is_none(), "called off");

    open_view(&mut h);
    item(&mut h, FROM_VIEW);
    land(&mut h, dir.path());
    item(&mut h, NOT_NOW_NAME);
    assert!(h.state().panels.missing.is_none());
    assert!(!has(&h, SEE_ROOM));
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
}

#[test]
fn a_show_that_begins_takes_the_offer_away() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = unscanned(dir.path());
    open_view(&mut h);
    item(&mut h, FROM_VIEW);
    land(&mut h, dir.path());
    h.state_mut().close_scan();
    settle(&mut h);
    assert!(has(&h, SEE_ROOM));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(!has(&h, SEE_ROOM), "nothing new in a live show");
    assert!(h.state().panels.missing.is_none());
}

#[test]
fn with_no_camera_the_button_opens_the_studio_that_says_so() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = unscanned(dir.path());
    // The camera is lent out: the app has none to scan with.
    h.state_mut().live.camera_busy = true;
    click(&mut h, TOOLS_MENU);
    item(&mut h, "Scan this projector, to use these tools");
    assert!(h.state().scan.is_none());
    assert!(h.state().panels.scan_sheet);
    assert_eq!(h.state().panels.scan_ui.tab, StudioTab::QuickScan);
    assert!(
        h.state().panels.missing.is_some(),
        "kept for the scan that is made from there"
    );
}

#[test]
fn an_empty_canvas_adds_the_projector_and_then_the_surface() {
    let _settings = settings_guard();
    let mut h = empty();
    design_surfaces(&mut h);
    click(&mut h, "Add a projector, to start mapping");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert_eq!(h.state().panels.workspace, Workspace::Design, "still here");
    assert!(
        h.state().editor.project.surfaces.is_empty(),
        "not by itself"
    );

    click(&mut h, "Add a surface, now there is a projector");
    assert_eq!(h.state().editor.project.surfaces.len(), 1);
    assert!(h.state().panels.missing.is_none());
}

#[test]
fn a_library_tile_pressed_too_early_is_offered_again_once_there_is_a_projector() {
    let _settings = settings_guard();
    let mut h = empty();
    design_library(&mut h);
    click(&mut h, "Northern lights");
    assert!(h.state().editor.project.surfaces.is_empty());
    assert!(h.state().editor.project.outputs.is_empty());

    click(&mut h, "Add a projector, to put content on it");
    assert!(
        h.state().editor.project.surfaces.is_empty(),
        "not by itself"
    );
    click(&mut h, "Put it on the wall, now there is a projector");
    assert_eq!(h.state().editor.project.surfaces.len(), 1);
}

#[test]
fn a_spot_is_saved_with_its_scan_once_that_is_made() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = unscanned(dir.path());
    h.state_mut().panels.open_save_mapping("Desk");
    settle(&mut h);
    click(&mut h, "Scan the room, to save it too");
    assert!(h.state().scan.is_some());
    assert!(!h.state().panels.save_mapping_open, "out of the scan's way");
    land(&mut h, dir.path());
    item(&mut h, "Save the room spot, now the scan is done");
    assert!(h.state().panels.save_mapping_open);
    assert_eq!(h.state().panels.mapping_name, "Desk");
    let scans = "Include camera scans (wall photos & optical alignment maps)";
    assert!(!h.get_by_label(scans).accesskit_node().is_disabled());
}
