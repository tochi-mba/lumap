#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_core::warp::Quad;
use lumap_vision::{graycode::ScanStats, Gray, Rgba};

fn identity_scan(out_id: &str, w: u32, h: u32, tag: &str) -> (ScanData, String) {
    let proj = (0..h)
        .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
        .collect();
    let corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj,
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    };
    let dir = std::env::temp_dir().join(format!("lumap-map-views-{tag}"));
    let scan = ScanData::build(
        out_id,
        dir.clone(),
        "Main Cam",
        corr,
        Gray::from_fn(w, h, |_, _| 200),
        Gray::from_fn(w, h, |_, _| 20),
        &Rgba::new(w, h),
        &ScanStats::default(),
    );
    (scan, dir.display().to_string())
}

#[test]
fn drag_surface_corner_in_view_coalesces_until_commit() {
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    let surf_id = editor.project.surfaces[0].id.clone();
    let (scan, scan_dir) = identity_scan(&out_id, 32, 24, "coalesce-test");
    editor.project.outputs[0].scan = Some(scan_dir);
    editor.scans.put(scan);

    let before = match &editor.project.surface(&surf_id).unwrap().warp {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    for (x, y) in [(0.25, 0.25), (0.45, 0.35), (0.60, 0.50)] {
        assert!(drag_surface_corner_in_view(
            &mut editor,
            &surf_id,
            0,
            &SeenFrom::MainCamera,
            Vec2::new(x, y),
        ));
    }
    editor.commit();
    let after = match &editor.project.surface(&surf_id).unwrap().warp {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    assert_ne!(after, before);
    assert!(editor.undo(), "expected one coalesced undo step");
    let reverted = match &editor.project.surface(&surf_id).unwrap().warp {
        WarpKind::Quad(q) => q.corners[0],
        WarpKind::Bezier(_) => panic!("expected quad"),
    };
    assert_eq!(reverted, before);
    assert!(
        !editor.undo(),
        "repeated view drags before commit should collapse to a single undo step"
    );
}

#[test]
fn the_view_switcher_offers_the_room_only_once_a_scan_exists() {
    let cameras = vec!["side".to_string()];
    let seats = vec![("seat-1".to_string(), "Front row".to_string())];
    assert_eq!(
        view_choices(false, &cameras, &seats),
        vec![(SeenFrom::Projector, "Projector".to_string())]
    );
    let all = view_choices(true, &cameras, &seats);
    let labels: Vec<&str> = all.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Projector",
            "Whole room",
            "Camera: side",
            "Audience: Front row"
        ]
    );
    assert_eq!(all[1].0, SeenFrom::MainCamera);
    assert_eq!(all[3].0, SeenFrom::Audience("seat-1".into()));
    assert!(NEEDS_SCAN.is_ascii());
}

#[test]
fn the_switcher_names_the_view_the_canvas_is_on_and_a_pick_sets_view_and_viewpoint() {
    let choices = view_choices(true, &["side".to_string()], &[]);
    let room = current_choice(CanvasView::WholeRoom, &SeenFrom::Projector);
    assert_eq!(room, Some(SeenFrom::MainCamera));
    assert_eq!(view_label(room.as_ref(), &choices), "Whole room");
    let projector = current_choice(CanvasView::Projector, &SeenFrom::MainCamera);
    assert_eq!(view_label(projector.as_ref(), &choices), "Projector");
    let side = current_choice(CanvasView::WholeRoom, &SeenFrom::AuxCamera("side".into()));
    assert_eq!(view_label(side.as_ref(), &choices), "Camera: side");
    let stage = current_choice(CanvasView::Stage, &SeenFrom::Projector);
    assert_eq!(stage, None);
    assert_eq!(view_label(stage.as_ref(), &choices), "Stage view");
    let gone = SeenFrom::AuxCamera("gone".into());
    assert_eq!(view_label(Some(&gone), &choices), "Camera: gone");

    let mut canvas = CanvasState::default();
    apply_choice(&mut canvas, SeenFrom::AuxCamera("side".into()));
    assert_eq!(canvas.view, CanvasView::WholeRoom);
    assert_eq!(canvas.seen_from, SeenFrom::AuxCamera("side".into()));
    apply_choice(&mut canvas, SeenFrom::Projector);
    assert_eq!(canvas.view, CanvasView::Projector);
    assert_eq!(canvas.seen_from, SeenFrom::Projector);
}

struct RoomState {
    editor: Editor,
    canvas: CanvasState,
    scans: Vec<(String, std::sync::Arc<ScanData>)>,
    last_guides: Vec<crate::editor::handles::SnapGuide>,
}

fn room_harness(tag: &str) -> Harness<'static, RoomState> {
    let mut project = demo_project();
    project.outputs.truncate(1);
    project.outputs[0].width = 1000;
    project.outputs[0].height = 500;
    project.surfaces.truncate(1);
    project.surfaces[0].id = "door".into();
    project.surfaces[0].output = "left".into();
    project.surfaces[0].locked = false;
    project.surfaces[0].warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.2, 0.2),
            Vec2::new(0.4, 0.2),
            Vec2::new(0.4, 0.7),
            Vec2::new(0.2, 0.7),
        ],
    });
    let mut editor = Editor::new(project, None);
    let (scan, scan_dir) = identity_scan("left", 1000, 500, tag);
    editor.project.outputs[0].scan = Some(scan_dir);
    editor.scans.put(scan);
    let scan_arc = editor.scans.get("left").unwrap();
    editor.select_surface("door", false);
    let mut canvas = CanvasState::default();
    canvas.view = CanvasView::WholeRoom;
    canvas.seen_from = SeenFrom::MainCamera;
    canvas.handles.snap = true;
    canvas.magnifier = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 500.0))
        .build_ui_state(
            |ui, st: &mut RoomState| {
                let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 500.0));
                let _ =
                    draw_seen_from_overlay(ui, rect, rect, &mut st.editor, &st.canvas, &st.scans);
                st.last_guides = edit::last_guides(ui.ctx());
            },
            RoomState {
                editor,
                canvas,
                scans: vec![("left".into(), scan_arc)],
                last_guides: Vec::new(),
            },
        );
    h.run_steps(2);
    h
}

#[test]
fn room_view_side_drag_and_corner_snap_match_canvas() {
    let mut h = room_harness("room-kittest-drag");
    // 1. Side handle exists by accessible name and dragging it moves both top corners straight.
    let start = h.get_by_label("door view side top").rect().center();
    let drag_to = Pos2::new(start.x, start.y + 40.0);
    h.input_mut().events.push(egui::Event::PointerMoved(start));
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: start,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(drag_to));
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: drag_to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    let pts = h
        .state()
        .editor
        .project
        .surface("door")
        .unwrap()
        .warp
        .points();
    assert!(
        (pts[0].y - pts[1].y).abs() < 1e-3,
        "top corners stay level: {pts:?}"
    );
    assert!(pts[0].y > 0.26, "top side moved down: {pts:?}");

    // 2. Dragging corner 0 near the horizontal centre line (y = 0.5) snaps and emits SnapGuide.
    let c0 = h.get_by_label("door view corner 0").rect().center();
    let near_mid = Pos2::new(c0.x, 246.0);
    h.input_mut().events.push(egui::Event::PointerMoved(c0));
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: c0,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(near_mid));
    h.run_steps(2);
    let snapped_y = h
        .state()
        .editor
        .project
        .surface("door")
        .unwrap()
        .warp
        .points()[0]
        .y;
    assert!(
        (snapped_y - 0.5).abs() < 0.005,
        "corner should snap to y = 0.5, got {snapped_y}"
    );
    assert!(h
        .state()
        .last_guides
        .contains(&crate::editor::handles::SnapGuide::Horizontal(0.5)));
}

#[test]
fn room_view_arrow_keys_nudge_active_handle_one_undo_step_each() {
    let mut h = room_harness("room-kittest-arrows");
    h.get_by_label("door view corner 0").click();
    h.run_steps(2);
    let before = h
        .state()
        .editor
        .project
        .surface("door")
        .unwrap()
        .warp
        .points()[0];
    let send_key = |h: &mut Harness<'_, RoomState>, key: egui::Key, modifiers: egui::Modifiers| {
        h.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        h.run_steps(2);
    };
    send_key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    let after_1 = h
        .state()
        .editor
        .project
        .surface("door")
        .unwrap()
        .warp
        .points()[0];
    assert!(((after_1.x - before.x) * 1000.0 - 1.0).abs() < 1e-3);
    send_key(&mut h, egui::Key::ArrowDown, egui::Modifiers::SHIFT);
    let after_10 = h
        .state()
        .editor
        .project
        .surface("door")
        .unwrap()
        .warp
        .points()[0];
    assert!(((after_10.y - after_1.y) * 500.0 - 10.0).abs() < 1e-3);
    send_key(&mut h, egui::Key::ArrowLeft, egui::Modifiers::ALT);
    let after_tenth = h
        .state()
        .editor
        .project
        .surface("door")
        .unwrap()
        .warp
        .points()[0];
    assert!(((after_tenth.x - after_10.x) * 1000.0 + 0.1).abs() < 1e-3);
    assert!(h.state_mut().editor.undo());
    assert!(
        (h.state()
            .editor
            .project
            .surface("door")
            .unwrap()
            .warp
            .points()[0]
            .x
            - after_10.x)
            .abs()
            < 1e-6
    );
    assert!(h.state_mut().editor.undo());
    assert!(
        (h.state()
            .editor
            .project
            .surface("door")
            .unwrap()
            .warp
            .points()[0]
            .y
            - after_1.y)
            .abs()
            < 1e-6
    );
    assert!(h.state_mut().editor.undo());
    assert!(
        (h.state()
            .editor
            .project
            .surface("door")
            .unwrap()
            .warp
            .points()[0]
            .x
            - before.x)
            .abs()
            < 1e-6
    );
}
