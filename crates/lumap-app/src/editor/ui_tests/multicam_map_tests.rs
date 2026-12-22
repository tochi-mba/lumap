use super::super::canvas::CanvasView;
use super::super::panels::steps::map_views::{
    aux_only_hatch_boxes, drag_surface_corner_in_view, drag_surface_handle_in_view, unplaced_words,
    SeenFrom,
};
use super::super::panels::steps::who_sees::{NO_SCAN, TITLE};
use super::super::scan::multicam::AuxScanView;
use super::super::scan::{ScanData, ScanInfo};
use super::*;
use lumap_core::geom::Vec2;
use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
use lumap_core::warp::WarpKind;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};

/// A show whose first projector was scanned by a main camera that read the left part of it, and
/// by a second camera.
fn mock_multicam_editor() -> (Editor, String, String) {
    multicam_editor_reading((20, 24))
}

/// The same, with a main camera that read `read` pixels from the top left and nothing else.
fn multicam_editor_reading(read: (u32, u32)) -> (Editor, String, String) {
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    let surf_id = editor.project.surfaces[0].id.clone();

    let (w, h) = (32u32, 24u32);
    // Side camera intentionally uses a wider aspect ratio (40x16 vs Main 32x24).
    let (sw, sh) = (40u32, 16u32);
    let mut main_proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
    for y in 0..read.1 {
        for x in 0..read.0 {
            main_proj[(y * w + x) as usize] = [x as f32, y as f32];
        }
    }
    let mut side_proj = vec![[f32::NAN, f32::NAN]; (sw * sh) as usize];
    for y in 0..sh {
        for x in 8..sw {
            side_proj[(y * sw + x) as usize] = [
                (x as f32 / sw as f32) * w as f32,
                (y as f32 / sh as f32) * h as f32,
            ];
        }
    }
    let main_corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: main_proj,
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    };
    let side_corr = Correspondence {
        cam_w: sw,
        cam_h: sh,
        proj_w: w,
        proj_h: h,
        proj: side_proj,
        confidence: vec![220; (sw * sh) as usize],
        band: Vec::new(),
    };
    let scan_dir = std::env::temp_dir().join("lumap-seen-from-test");
    let mut scan = ScanData::build(
        &out_id,
        scan_dir.clone(),
        "Main Cam",
        main_corr,
        Gray::from_fn(w, h, |_, _| 200),
        Gray::from_fn(w, h, |_, _| 20),
        &Rgba::new(w, h),
        &lumap_vision::graycode::ScanStats::default(),
    );
    editor.project.outputs[0].scan = Some(scan_dir.display().to_string());
    scan.views.insert(
        "side".into(),
        AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side Cam".into(),
            role: CameraRole::SecondView,
            map: side_corr.invert(),
            corr: side_corr,
            white: Gray::from_fn(sw, sh, |_, _| 200),
            black: Gray::from_fn(sw, sh, |_, _| 20),
            stats: ScanInfo {
                camera: "Side Cam".into(),
                ..scan.stats.clone()
            },
            lag_ms: 150,
        },
    );
    editor.scans.put(scan);
    (editor, out_id, surf_id)
}

#[test]
fn seen_from_side_view_drags_surface_corner_and_hatches_aux_only_areas() {
    let (editor, out_id, surf_id) = mock_multicam_editor();

    let hatch = aux_only_hatch_boxes(&editor.scans.get(&out_id).unwrap());
    assert!(
        !hatch.is_empty(),
        "areas seen only by side camera should hatch in Main view"
    );

    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Camera: side");
    assert_eq!(
        h.state().canvas.seen_from,
        SeenFrom::AuxCamera("side".into())
    );
    assert_eq!(
        h.state().canvas.view,
        CanvasView::WholeRoom,
        "selecting Camera: side shows the whole room"
    );
    let cam_rect = h.state().canvas.last_rect.unwrap();
    let aspect = cam_rect.width() / cam_rect.height().max(1.0);
    assert!(
        (aspect - 2.5).abs() < 0.05,
        "the whole-room view must use the side camera's 40x16 framing, got aspect {aspect}"
    );

    let before = match surface_warp(&h, &surf_id) {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    assert!(drag_surface_corner_in_view(
        &mut h.state_mut().editor,
        &surf_id,
        0,
        &SeenFrom::AuxCamera("side".into()),
        Vec2::new(0.75, 0.5),
    ));
    let after = match surface_warp(&h, &surf_id) {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    assert!(
        after.distance(before) > 0.05,
        "dragging corner in side view must move surface corner in projector space"
    );
}

#[test]
fn camera_space_obeys_locks_visibility_and_coalesces_bezier_and_quad_drags() {
    let (editor, _, surf_id) = mock_multicam_editor();
    let mut h = harness(editor);
    design_surfaces(&mut h);

    // Locked surfaces refuse camera-space edits.
    h.state_mut().editor.set_locked(&surf_id, true);
    let locked_before = surface_warp(&h, &surf_id);
    assert!(!drag_surface_corner_in_view(
        &mut h.state_mut().editor,
        &surf_id,
        0,
        &SeenFrom::AuxCamera("side".into()),
        Vec2::new(0.8, 0.5),
    ));
    assert_eq!(surface_warp(&h, &surf_id), locked_before);
    h.state_mut().editor.set_locked(&surf_id, false);
    h.state_mut().editor.history.clear();

    // Hidden surfaces refuse camera-space edits.
    h.state_mut().editor.select_surface(&surf_id, false);
    h.state_mut().editor.set_selected_visible(false);
    let hidden_before = surface_warp(&h, &surf_id);
    assert!(!drag_surface_corner_in_view(
        &mut h.state_mut().editor,
        &surf_id,
        0,
        &SeenFrom::AuxCamera("side".into()),
        Vec2::new(0.8, 0.5),
    ));
    assert_eq!(surface_warp(&h, &surf_id), hidden_before);
    h.state_mut().editor.set_selected_visible(true);

    // Multiple Bezier control-point drags collapse into one undo step on commit.
    let bez = lumap_core::warp::BezierMesh::flat(1, 1).unwrap();
    h.state_mut()
        .editor
        .set_warp(&surf_id, WarpKind::Bezier(bez));
    h.state_mut().editor.commit();
    h.state_mut().editor.history.clear();

    assert!(drag_surface_handle_in_view(
        &mut h.state_mut().editor,
        &surf_id,
        0,
        &SeenFrom::AuxCamera("side".into()),
        Vec2::new(0.6, 0.4),
    ));
    assert!(drag_surface_handle_in_view(
        &mut h.state_mut().editor,
        &surf_id,
        0,
        &SeenFrom::AuxCamera("side".into()),
        Vec2::new(0.75, 0.5),
    ));
    h.state_mut().editor.commit();
    assert_eq!(
        h.state().editor.history.undo_len(),
        1,
        "camera-space drag frames must coalesce into a single undo step"
    );
}

#[test]
fn companion_overlay_and_overlays_menu_are_isolated_per_space_and_output() {
    let (mut editor, _, _) = mock_multicam_editor();
    editor.project.companion.enabled = true;
    editor.project.companion.projector = "left".into();
    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.state_mut().canvas.companion.show_dead_zones = true;
    settle(&mut h);

    // Companion overlay draws & is draggable on its target output ("left").
    assert!(h.query_by_label("Move AI Companion anchor").is_some());

    // Switching to another projector ("right") hides Companion dead-zone overlay & input.
    click(&mut h, "right");
    assert!(h.query_by_label("Move AI Companion anchor").is_none());

    // In the whole-room view the Overlays menu has the Simulate room optics checkbox only.
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Whole room");
    click(&mut h, "Overlays");
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "Simulate room optics")
        .is_some());
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "Wall photo")
        .is_none());
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "Focus map")
        .is_none());
    assert!(h.query_by_role_and_label(Role::CheckBox, "Grid").is_none());
}

#[test]
fn room_view_badge_converts_to_quad_and_add_surface_defaults_to_current_projector() {
    let (mut editor, out_id, _) = mock_multicam_editor();
    let inner_src = editor.project.sources[0].id.clone();
    let rv_id = crate::editor::room_view::lay_over_room(&mut editor, &inner_src).unwrap();
    let mut h = harness(editor);
    design_surfaces(&mut h);

    let rv_surf = h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .find(|s| s.output == out_id && s.source == rv_id)
        .unwrap()
        .id
        .clone();
    h.state_mut().editor.select_surface(&rv_surf, false);
    settle(&mut h);
    click(&mut h, "Transform");
    let why = "This surface follows the room scan, so its corners cannot be dragged.";
    assert!(h.query_by_label(why).is_some());
    click(&mut h, "Let me move it myself");
    assert!(
        h.query_by_label(why).is_none(),
        "it follows the scan no more"
    );
    assert_eq!(
        h.state().editor.project.surface(&rv_surf).unwrap().source,
        inner_src
    );
    assert!(h.state_mut().editor.undo());
    assert_eq!(
        h.state().editor.project.surface(&rv_surf).unwrap().source,
        rv_id
    );

    // Selecting "right" projector tab and clearing selection makes Add surface target "right".
    click(&mut h, "right");
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    let before_right = h.state().editor.project.surfaces_for_output("right").len();
    h.get_all_by_label("Add surface").last().unwrap().click();
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surfaces_for_output("right").len(),
        before_right + 1,
        "empty Design inspector Add surface must target current_projector()"
    );
}

#[test]
fn whole_room_has_a_handle_where_the_scan_read_nothing() {
    // The main camera read the left part of the picture only.
    let (editor, _, surf_id) = mock_multicam_editor();
    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Whole room");
    h.state_mut().editor.history.clear();
    settle(&mut h);
    assert!(h
        .query_by_label(&format!("{surf_id} view corner 0"))
        .is_some());
    let name = format!("{surf_id} view corner 1, less exact");
    let from = h.get_by_label(&name).rect().center();
    let rect = h.state().canvas.last_rect.unwrap();
    let corner = |h: &Harness<'static, LumapApp>| surface_warp(h, &surf_id).points()[1];
    let before = corner(&h);
    let seen = f64::from((from.x - rect.min.x) / rect.width());
    assert!((seen - before.x).abs() < 0.04, "{seen} is not {}", before.x);

    let by = -0.08 * rect.width();
    drag(&mut h, from, from + egui::vec2(by, 0.0));
    let after = corner(&h);
    assert!(
        (after.x - before.x + 0.08).abs() < 0.04,
        "{after:?} from {before:?}"
    );
    assert_eq!(h.state().editor.history.undo_len(), 1);
}

#[test]
fn whole_room_says_which_surfaces_have_corners_it_cannot_show() {
    // The main camera read four pixels: no place can be worked out from that.
    let (editor, _, surf_id) = multicam_editor_reading((2, 2));
    let mut h = harness(editor);
    design_surfaces(&mut h);
    let said = unplaced_words(std::slice::from_ref(&surf_id));
    assert!(
        h.query_by_label(&said).is_none(),
        "the projector's own view"
    );
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Whole room");
    let note = h.get_by_label(&said).rect();
    assert!(note.bottom() <= h.ctx.content_rect().bottom(), "{note:?}");

    // Where the camera read enough, a guessed corner has a handle and nothing is missing.
    let (editor, _, _) = mock_multicam_editor();
    let mut h = harness(editor);
    design_surfaces(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Whole room");
    assert!(h.query_by_label_contains("Corners missing here").is_none());
}

#[test]
fn many_surfaces_with_missing_corners_are_named_three_at_most() {
    let ids = ["a", "b", "c", "d", "e"].map(String::from);
    assert!(unplaced_words(&ids[..3]).starts_with("Corners missing here: a, b, c. "));
    assert!(unplaced_words(&ids).starts_with("Corners missing here: a, b, c and 2 more. "));
}

/// The show's camera is the one that scanned, and only the first projector is in use.
fn scanned_with_main(editor: &mut Editor) {
    editor.project.camera.device = "Main Cam".into();
    for output in editor.project.outputs.iter_mut().skip(1) {
        output.enabled = false;
    }
}

/// An extra camera on the Camera card, on the system camera `device`.
fn extra_camera(id: &str, name: &str, device: &str) -> CameraSlot {
    CameraSlot {
        id: id.into(),
        name: name.into(),
        kind: CameraKind::Device {
            device: device.into(),
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
    }
}

#[test]
fn the_camera_card_says_where_one_camera_sees_nothing() {
    // The camera read the left 12 of the projector's 32 columns.
    let (mut editor, out_id, _) = multicam_editor_reading((12, 24));
    scanned_with_main(&mut editor);
    let mut h = harness(editor);
    workspace(&mut h, "Rig");
    assert!(h.query_by_label(TITLE).is_some());
    let map = format!("Map of what each camera sees of {out_id}");
    assert!(h.query_by_role_and_label(Role::Image, &map).is_some());
    assert!(h
        .query_by_label("Right third: no camera sees this.")
        .is_some());
    assert!(h.query_by_label_contains("Left third").is_none());
    assert!(h.query_by_label_contains("Main Cam sees about").is_some());
    // The scan's other view is of a camera the show no longer has, so there is nothing to choose.
    assert!(h.query_by_label_contains("Show only what").is_none());

    // The camera is late: said once it is known.
    assert!(h.query_by_label_contains("too late to follow").is_none());
    let how = crate::editor::scan::times::How::Scan;
    let behind = std::time::Duration::from_millis(1600);
    h.state_mut().editor.scans.note_lag("Main Cam", behind, how);
    settle(&mut h);
    assert!(h
        .query_by_label_contains("Main Cam is 1.6 s behind")
        .is_some());
}

#[test]
fn a_second_camera_fills_the_map_and_can_be_shown_alone() {
    let (mut editor, out_id, _) = multicam_editor_reading((12, 24));
    scanned_with_main(&mut editor);
    let views = &mut editor.project.camera.views;
    views.push(extra_camera("side", "Side", "Side Cam"));
    views.push(extra_camera(
        "new",
        "New one",
        "Never scanned (who sees test)",
    ));
    let mut h = harness(editor);
    let on_the_wall = |h: &mut Harness<'static, LumapApp>| {
        let scene = h.state_mut().editor.output_scene(&out_id).unwrap();
        scene.draws.len()
    };
    let before = on_the_wall(&mut h);
    workspace(&mut h, "Rig");
    assert!(h.query_by_label_contains("no camera sees").is_none());
    assert!(h.query_by_label_contains("Side sees about").is_some());
    let unknown = "The last scan has nothing from New one";
    assert!(h.query_by_label_contains(unknown).is_some());

    let only = |h: &Harness<'static, LumapApp>| h.state().panels.cameras_ui.who_sees_only.clone();
    click(&mut h, "Show only what Side sees");
    assert_eq!(only(&h).as_deref(), Some("Side Cam"));
    assert!(
        h.query_by_label_contains("Main Cam sees about").is_some(),
        "the words stay"
    );
    assert_eq!(on_the_wall(&mut h), before, "none of it is on the wall");
    click(&mut h, "Show only what Side sees");
    assert_eq!(only(&h), None);
}

#[test]
fn a_scan_of_another_camera_says_nothing_about_what_is_unseen() {
    let (mut editor, _, _) = multicam_editor_reading((12, 24));
    scanned_with_main(&mut editor);
    editor.project.camera.device = "Swapped in later (who sees test)".into();
    let mut h = harness(editor);
    workspace(&mut h, "Rig");
    assert!(h
        .query_by_label_contains("The last scan has nothing from Swapped in later")
        .is_some());
    assert!(h.query_by_label_contains("Map of what each").is_none());
    assert!(h.query_by_label_contains("camera sees this").is_none());
}

#[test]
fn without_a_scan_the_camera_card_says_what_one_would_show() {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(h.query_by_label(NO_SCAN).is_some());
    assert!(h.query_by_label_contains("Map of what each").is_none());
}
