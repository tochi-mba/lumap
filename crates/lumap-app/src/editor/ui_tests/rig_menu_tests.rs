//! Right-click menus in Rig and on a finished scan: a projector's card, the Camera card, an
//! extra camera's row and the scan results' picture each open their own menu, and its items do
//! what the buttons beside them do.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::camera::fakes::eventually;
use crate::editor::panels::scan::done_menu::{RELIEF, REVIEW, TRY};
use crate::editor::panels::steps::patterns::Choice;
use crate::editor::panels::steps::rig_menus::{
    look_label, pattern_item, role_item, CAMERA_CARD, DELETE, MIRROR, NEW_NAME, PATTERN,
    REMOVE_CAMERA, RENAME, RENAME_CAMERA, STUDIO, TURN_RIGHT, USE_AS,
};
use crate::editor::stage::menu::IDENTIFY;
use lumap_core::project::{CameraKind, CameraRole, CameraSlot, Overlay, Placement};

fn on_rig() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    h
}

/// Right-clicks the projector card of `id`.
fn card_menu(h: &mut Harness<'static, LumapApp>, id: &str) {
    h.get_by_label(&format!("Select projector {id}"))
        .click_secondary();
    settle(h);
}

#[test]
fn a_projector_cards_menu_renames_it_puts_up_a_pattern_identifies_and_deletes_it() {
    let _settings = settings_guard();
    let mut h = on_rig();
    card_menu(&mut h, "right");
    assert_eq!(
        h.state().editor.selection,
        Selection::Output("right".into()),
        "the click selects the projector"
    );

    // Renamed from the field at the top of its menu.
    let field = h.get_by_role_and_label(Role::TextInput, NEW_NAME);
    field.focus();
    field.type_text("stage right");
    settle(&mut h);
    item(&mut h, RENAME);
    assert!(h.state().editor.project.output("stage-right").is_some());
    assert!(h.state().editor.project.output("right").is_none());
    assert!(
        h.query_by_label(NEW_NAME).is_none(),
        "renaming closes the menu"
    );

    // A test pattern from its submenu, in place of the picker.
    card_menu(&mut h, "stage-right");
    item(&mut h, PATTERN);
    item(&mut h, &pattern_item(Some(Choice::Kept(Overlay::Grid))));
    assert_eq!(
        h.state()
            .editor
            .project
            .output("stage-right")
            .unwrap()
            .overlay,
        Some(Overlay::Grid)
    );

    // The stage menu's own items are there too.
    card_menu(&mut h, "stage-right");
    item(&mut h, IDENTIFY);
    assert!(h
        .state_mut()
        .editor
        .identify_active(std::time::Instant::now()));

    // Deleted, and undo brings it back.
    card_menu(&mut h, "stage-right");
    item(&mut h, DELETE);
    assert!(h.state().editor.project.output("stage-right").is_none());
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.output("stage-right").is_some());
}

/// Right-clicks the free margin in the top-left corner of the node called `label`, scrolled
/// into view: off every control inside it.
fn corner_menu(h: &mut Harness<'static, LumapApp>, label: &str, inset: egui::Vec2) {
    // Twice, as `click` does: a long panel may lay itself out again once it has scrolled.
    for steps in [20, 6] {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(steps);
    }
    let at = h.get_by_label(label).rect().left_top() + inset;
    right_click_at(h, at);
}

/// Right-clicks the Camera card, on the free space beside its Refresh button, which has a row
/// to itself. The card is taller than its panel, so its own corner may be out of sight.
fn camera_card_menu(h: &mut Harness<'static, LumapApp>) {
    for steps in [20, 6] {
        h.get_by_label("Refresh").scroll_to_me();
        h.run_steps(steps);
    }
    let at = h.get_by_label("Refresh").rect().right_center() + egui::vec2(40.0, 0.0);
    let card = h.get_by_label(CAMERA_CARD).rect();
    assert!(card.contains(at), "{at:?} is off the card {card:?}");
    right_click_at(h, at);
    let after = h.get_by_label(CAMERA_CARD).rect();
    assert_eq!(after.min, card.min, "the card moved under the click");
}

#[test]
fn the_camera_cards_menu_turns_the_picture_looks_through_it_and_opens_the_studio() {
    let _settings = settings_guard();
    let mut h = on_rig();
    let card = camera_card_menu;

    card(&mut h);
    item(&mut h, TURN_RIGHT);
    assert_eq!(h.state().editor.project.camera.view.degrees(), 90);
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.camera.view.degrees(), 0);

    assert!(!h.state().panels.camera_preview);
    card(&mut h);
    item(&mut h, look_label(false));
    assert!(
        h.state().panels.camera_preview,
        "the picture shows on the card"
    );
    // The card scrolls to its picture once, when the first one comes from the camera's thread: a
    // click while it moves lands beside its place.
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera picture").is_some()
    }));

    card(&mut h);
    item(&mut h, MIRROR);
    assert!(h.state().editor.project.camera.view.mirror);
    h.key_press(Key::Escape);
    settle(&mut h);

    card(&mut h);
    item(&mut h, STUDIO);
    assert!(
        h.state().panels.scan_sheet,
        "the Calibration Studio is open"
    );
}

#[test]
fn an_extra_cameras_menu_changes_what_it_is_for_renames_and_removes_it() {
    let _settings = settings_guard();
    let mut h = on_rig();
    h.state_mut().editor.edit(|p| {
        p.camera.views.push(CameraSlot {
            id: "sofa".into(),
            name: "Sofa seat".into(),
            kind: CameraKind::Device {
                device: "Test camera".into(),
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
    });
    settle(&mut h);
    let row =
        |h: &mut Harness<'static, LumapApp>| corner_menu(h, "Camera sofa", egui::vec2(3.0, 3.0));

    row(&mut h);
    item(&mut h, USE_AS);
    item(&mut h, &role_item(CameraRole::AudienceView));
    assert_eq!(
        h.state().editor.project.camera.views[0].role,
        CameraRole::AudienceView
    );

    row(&mut h);
    item(&mut h, RENAME_CAMERA);
    assert_eq!(
        h.state().panels.cameras_ui.renaming,
        Some(("sofa".into(), "Sofa seat".into())),
        "the row's own rename field opens"
    );
    h.state_mut().panels.cameras_ui.renaming = None;
    settle(&mut h);

    row(&mut h);
    item(&mut h, REMOVE_CAMERA);
    assert!(h.state().editor.project.camera.views.is_empty());
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.camera.views.len(), 1);
}

/// A scan of "left" with nothing much in it, as the camera tests make one.
fn plain_scan(dir: &std::path::Path) -> crate::editor::scan::ScanData {
    crate::editor::scan::ScanData::build(
        "left",
        dir.join("scan-left"),
        "Test camera",
        lumap_vision::correspondence::Correspondence {
            cam_w: 16,
            cam_h: 9,
            proj_w: 1920,
            proj_h: 1080,
            proj: vec![[0.0, 0.0]; 16 * 9],
            confidence: vec![200; 16 * 9],
            band: Vec::new(),
        },
        lumap_vision::Gray {
            width: 16,
            height: 9,
            data: vec![200; 16 * 9],
        },
        lumap_vision::Gray {
            width: 16,
            height: 9,
            data: vec![20; 16 * 9],
        },
        &lumap_vision::Rgba::new(16, 9),
        &lumap_vision::graycode::ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 180.0,
            bits_x: 11,
            bits_y: 11,
        },
    )
}

/// The scan sheet with the results of a scan of `left`, which are kept in `dir`.
fn finished_scan(dir: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    let actions = crate::editor::panels::Actions {
        scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut()
        .run_scan_action(&actions, std::time::Instant::now());
    h.run_steps(2);
    // The scan landed: its results are the one put here, and the show points at it as
    // adopting a scan does. Without that, the next frame's `ScanStore::sync` drops a scan no
    // projector names, and the results view has nothing to draw.
    let scan = plain_scan(dir);
    let folder = scan.folder.to_string_lossy().into_owned();
    h.state_mut()
        .editor
        .edit(|p| p.outputs[0].scan = Some(folder));
    h.state_mut().editor.scans.put(scan);
    h.state_mut().scan.as_mut().unwrap().set_done_for_test();
    settle(&mut h);
    h
}

#[test]
fn an_effect_is_tried_on_the_wall_taken_off_again_and_kept_only_when_asked() {
    use crate::editor::panels::scan::done_menu::KEEP;
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = finished_scan(dir.path());
    let show = h.state().editor.project.clone();
    let steps = h.state().editor.history.undo_len();
    let open = h.state().editor.open_outputs.clone();

    click(&mut h, "Snow that settles");
    assert!(h.state().editor.trying().is_some());
    assert!(h.state().panels.scan_sheet, "the results stay on screen");
    click(&mut h, "Snow that settles");
    assert!(h.state().editor.trying().is_none());
    assert_eq!(h.state().editor.project, show);
    assert_eq!(h.state().editor.open_outputs, open);
    assert_eq!(h.state().editor.history.undo_len(), steps);

    // Another one takes its place, and leaving the results takes it off.
    click(&mut h, "Snow that settles");
    click(&mut h, "Trace the room");
    assert_eq!(
        h.state().editor.project.surfaces.len(),
        show.surfaces.len() + 1
    );
    h.state_mut().close_scan();
    settle(&mut h);
    assert_eq!(h.state().editor.project, show);

    // Kept, it is one step of the show.
    let mut h = finished_scan(dir.path());
    let steps = h.state().editor.history.undo_len();
    click(&mut h, "Bouncing light");
    click(&mut h, KEEP);
    assert!(h.state().editor.trying().is_none());
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(!h.state().panels.scan_sheet);
}

#[test]
fn the_finished_scans_picture_has_a_menu_that_goes_to_map() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = finished_scan(dir.path());

    let pane = h.get_by_label("What the projector sees").rect().center();
    right_click_at(&mut h, pane);
    // The layers are listed, greyed out where this scan has nothing to show for one.
    assert!(h.query_by_label(RELIEF).is_some());
    assert!(h.query_by_label(TRY).is_some());
    item(&mut h, REVIEW);
    assert!(h.state().scan_session().is_none(), "the sheet closed");
    assert!(h.state().canvas.show_found);
}
