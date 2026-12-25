#![allow(clippy::unwrap_used)]

use crate::editor::camera::{fakes::listed, CameraHub};
use crate::editor::scan::{leaning_scan, walkaround_store, Kind, Phase, Purpose, ScanSession};
use crate::editor::{Editor, Pending};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_vision::walkaround_sample::Unplaced;
use std::sync::Arc;
use std::time::Instant;

#[test]
fn walkaround_refuses_empty_camera_then_captures_and_marks_a_seat() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.panels.home = false;
    let empty_cam = Arc::new(FakeCamera::new(
        Vec::new(),
        15,
        Arc::new(|_| unreachable!()),
    ));
    app.editor.cameras = Arc::clone(&empty_cam) as _;
    app.camera = listed(CameraHub::new(empty_cam));
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);

    let click_label = |h: &mut Harness<'static, crate::editor::LumapApp>, label: &str| {
        let node = h.get_by_label(label);
        node.scroll_to_me();
        h.run_steps(4);
        h.get_by_label(label).click();
        h.run_steps(4);
    };

    click_label(&mut h, "Rig");
    click_label(&mut h, "Use walkaround");
    assert!(h.state().panels.walkaround.enabled);

    // With no camera picture, the spot list stays empty and the card says why.
    click_label(&mut h, "Take photo from here");
    assert!(h.state().panels.walkaround.spots.is_empty());
    assert_eq!(
        h.state().panels.walkaround.status,
        Unplaced::NoPicture.says()
    );
    assert!(h.query_by_label(Unplaced::NoPicture.says()).is_some());

    // Once a camera sends frames, capturing adds spot-1.
    let cam = Arc::new(FakeCamera::solid("Cam", 64, 36, [120, 120, 120, 255]));
    {
        let st = h.state_mut();
        st.editor.project.camera.device = "Cam".into();
        st.editor.cameras = Arc::clone(&cam) as _;
        st.camera = listed(CameraHub::new(Arc::clone(&cam) as _));
        let _ = st.camera.ensure("Cam", Instant::now());
    }
    wait_for_camera_frame(&mut h);
    click_label(&mut h, "Take photo from here");
    assert_eq!(h.state().panels.walkaround.spots.len(), 1);

    click_label(&mut h, "I watch from here");
    assert!(h.state().panels.walkaround.spots[0].is_seat);
    assert_eq!(
        h.state()
            .editor
            .project
            .viewpoints
            .first()
            .map(|v| v.id.as_str()),
        Some("spot-1"),
    );

    // A photo with no map of the wall does not say where it was taken: the view stays put.
    click_label(&mut h, "View from seat");
    let wk = &h.state().panels.walkaround;
    assert_eq!(wk.preview.active_seat, None);
    assert!(wk.status.contains("does not know where this seat is"));
}

fn click_label(h: &mut Harness<'static, crate::editor::LumapApp>, label: &str) {
    let node = h.get_by_label(label);
    node.scroll_to_me();
    h.run_steps(4);
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn live_camera_harness(
    editor: Editor,
    cam: &Arc<FakeCamera>,
) -> Harness<'static, crate::editor::LumapApp> {
    let mut app = crate::editor::ui_tests::app(editor);
    app.panels.home = false;
    app.camera = listed(CameraHub::new(Arc::clone(cam) as _));
    let _ = app.camera.ensure("Cam", Instant::now());
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    for _ in 0..8 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h
}

fn wait_for_camera_frame(h: &mut Harness<'static, crate::editor::LumapApp>) {
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while h.state_mut().camera.latest("Cam", Instant::now()).is_none() {
        assert!(
            Instant::now() < deadline,
            "fake camera did not deliver a frame"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    h.step();
}

#[test]
fn test_this_spot_lights_the_wall_and_never_praises_a_spot_it_did_not_measure() {
    let solid = Arc::new(FakeCamera::solid("Cam", 64, 36, [120, 120, 120, 255]));
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.device = "Cam".into();
    editor.cameras = Arc::clone(&solid) as _;
    let mut h = live_camera_harness(editor, &solid);

    click_label(&mut h, "Rig");
    click_label(&mut h, "Use walkaround");
    wait_for_camera_frame(&mut h);
    // No projector is on a display: nothing can be measured, and lumap says so.
    click_label(&mut h, "Test this spot");
    let wk = &h.state().panels.walkaround;
    assert!(wk.last_check.is_none());
    assert!(
        wk.status.contains("No projector is on a display"),
        "{}",
        wk.status
    );
    assert!(h.query_by_label("Good spot - take the photo").is_none());

    // With one on the second display the test runs, says how far it is, and can be stopped.
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY2".into(),
        x: 1920,
        y: 0,
    });
    click_label(&mut h, "Test this spot");
    let testing = h.state().panels.walkaround.testing.clone().unwrap();
    assert!(
        testing.starts_with("Testing this spot: photo "),
        "{testing}"
    );
    assert!(h.query_by_label("Take photo from here").is_none());
    click_label(&mut h, "Stop the test");
    assert!(h.state().panels.walkaround.testing.is_none());
    assert!(h.state().editor.scan_pattern.is_none());
    assert!(h.state().editor.open_outputs.is_empty());
}

#[test]
fn a_photo_from_the_same_place_is_not_kept_twice_and_its_angle_is_not_made_up() {
    // A textured room picture: it can be told whether the camera has moved.
    let frame = lumap_sources::Frame::from_fn(64, 36, |x, y| {
        let v = (((x / 8) + (y / 6)) % 4 * 50 + 40) as u8;
        [v, v, v, 255]
    });
    let room_cam = Arc::new(FakeCamera::new(
        vec![CameraInfo::new("Cam", "Cam")],
        30,
        Arc::new(move |_| frame.clone()),
    ));
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.device = "Cam".into();
    editor.cameras = Arc::clone(&room_cam) as _;
    let mut h = live_camera_harness(editor, &room_cam);
    click_label(&mut h, "Rig");
    click_label(&mut h, "Use walkaround");
    wait_for_camera_frame(&mut h);

    click_label(&mut h, "Take photo from here");
    let wk = &h.state().panels.walkaround;
    assert_eq!(wk.spots.len(), 1);
    assert!(wk.spots[0].lift_levels.abs() < 1e-9);
    assert_eq!(wk.spots[0].lag_ms, 0);
    // It has no map of the wall yet, so nobody knows where it stood.
    assert_eq!(wk.spots[0].azimuth_deg, None);
    assert!(wk.preview.frustums.is_empty());

    click_label(&mut h, "Take photo from here");
    let wk = &h.state().panels.walkaround;
    assert_eq!(wk.spots.len(), 1);
    assert!(wk.status.contains("has not moved"), "{}", wk.status);
}

#[test]
fn remove_spot_button_deletes_spot_seat_and_saved_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let dir = walkaround_store::folder(&lumap_session::scan::scan_root(&path));

    let cam = Arc::new(FakeCamera::solid("Cam", 64, 36, [120, 120, 120, 255]));
    let mut editor = Editor::open_with(&path, Arc::clone(&cam) as _).unwrap();
    editor.project.camera.device = "Cam".into();
    let mut h = live_camera_harness(editor, &cam);

    click_label(&mut h, "Rig");
    click_label(&mut h, "Use walkaround");
    // The camera opens on a thread of its own once the card asks for it: until its first
    // picture is in, the photo button rightly says there is no picture yet.
    wait_for_camera_frame(&mut h);
    click_label(&mut h, "Take photo from here");
    assert_eq!(h.state().panels.walkaround.spots.len(), 1);
    assert_eq!(walkaround_store::load(&dir).len(), 1);

    click_label(&mut h, "I watch from here");
    assert_eq!(h.state().editor.project.viewpoints.len(), 1);

    click_label(&mut h, "Remove Spot 1");
    let st = h.state();
    assert!(st.panels.walkaround.spots.is_empty());
    assert!(st.editor.project.viewpoints.is_empty());
    assert!(st.panels.walkaround.preview.active_seat.is_none());
    assert!(st.panels.walkaround.pending_scan.is_none());
    assert_eq!(st.panels.walkaround.status, "Removed spot 1.");
    assert!(walkaround_store::load(&dir).is_empty());
}

#[test]
fn spot_scan_leaves_room_scan_photo_and_found_surfaces_unchanged() {
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    editor.project.outputs[0].scan = Some("scans/orig".into());
    let scan = leaning_scan(&out_id);
    let orig_photo = scan.photo.data.clone();
    let orig_found = scan.found.len();
    editor.scans.put(scan);

    let mut session = ScanSession::start(
        Kind::Full,
        &editor,
        std::slice::from_ref(&out_id),
        "Cam",
        editor.scan_root(),
        Instant::now(),
    );
    session.for_spot("spot-1".into());
    session.set_done_for_test();

    assert_eq!(session.purpose(), &Purpose::Spot("spot-1".into()));
    assert_eq!(session.adopt(&mut editor), 0);
    assert_eq!(
        editor.project.outputs[0].scan.as_deref(),
        Some("scans/orig")
    );
    let current = editor.scans.get(&out_id).unwrap();
    assert_eq!(current.photo.data, orig_photo);
    assert_eq!(current.found.len(), orig_found);
}

#[test]
fn switching_shows_preserves_target_shows_existing_spots_on_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let path_a = tmp.path().join("show-a.lumap.toml");
    let path_b = tmp.path().join("show-b.lumap.toml");
    demo_project().save(&path_a).unwrap();
    demo_project().save(&path_b).unwrap();

    // Show B already has two saved spots on disk.
    let dir_b = walkaround_store::folder(&lumap_session::scan::scan_root(&path_b));
    let mut existing = vec![
        lumap_vision::walkaround::WalkaroundSpot {
            id: "spot-1".into(),
            label: "Spot 1".into(),
            azimuth_deg: None,
            is_seat: false,
            lag_ms: 0,
            lift_levels: 40.0,
            corr: lumap_vision::correspondence::Correspondence {
                cam_w: 8,
                cam_h: 8,
                proj_w: 8,
                proj_h: 8,
                proj: vec![[f32::NAN; 2]; 64],
                confidence: vec![0; 64],
                band: Vec::new(),
            },
            white: lumap_vision::Gray::from_fn(8, 8, |_, _| 20),
            black: lumap_vision::Gray::from_fn(8, 8, |_, _| 10),
            coverage: 0.0,
        },
        lumap_vision::walkaround::WalkaroundSpot {
            id: "spot-2".into(),
            label: "Spot 2".into(),
            azimuth_deg: None,
            is_seat: false,
            lag_ms: 0,
            lift_levels: 40.0,
            corr: lumap_vision::correspondence::Correspondence {
                cam_w: 8,
                cam_h: 8,
                proj_w: 8,
                proj_h: 8,
                proj: vec![[f32::NAN; 2]; 64],
                confidence: vec![0; 64],
                band: Vec::new(),
            },
            white: lumap_vision::Gray::from_fn(8, 8, |_, _| 40),
            black: lumap_vision::Gray::from_fn(8, 8, |_, _| 10),
            coverage: 0.0,
        },
    ];
    existing[0].white.data[0] = 21;
    walkaround_store::save(&dir_b, &existing).unwrap();

    let cam = Arc::new(FakeCamera::solid("Cam", 32, 18, [180, 180, 180, 255]));
    let mut editor = Editor::open_with(&path_a, Arc::clone(&cam) as _).unwrap();
    editor.project.camera.device = "Cam".into();
    let mut app = crate::editor::ui_tests::app(editor);
    app.panels.home = false;
    app.camera = listed(CameraHub::new(Arc::clone(&cam) as _));
    let _ = app.camera.ensure("Cam", Instant::now());
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    for _ in 0..8 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    h.get_by_label("Rig").click();
    h.run_steps(4);
    h.get_by_label("Use walkaround").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Use walkaround").click();
    for _ in 0..8 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.get_by_label("Take photo from here").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Take photo from here").click();
    h.run_steps(4);
    assert_eq!(h.state().panels.walkaround.spots.len(), 1);

    // Open Show B and take another photo: B's two earlier spots must still exist on disk.
    assert!(h.state_mut().perform(Pending::Open(path_b.clone())));
    {
        let st = h.state_mut();
        st.editor.project.camera.device = "Cam".into();
        st.camera = listed(CameraHub::new(Arc::clone(&cam) as _));
        let _ = st.camera.ensure("Cam", Instant::now());
        st.panels.walkaround.enabled = true;
    }
    h.get_by_label("Rig").click();
    for _ in 0..8 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.get_by_label("Take photo from here").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Take photo from here").click();
    h.run_steps(4);
    assert_eq!(walkaround_store::load(&dir_b).len(), 3);
}

#[test]
fn cancelled_spot_scan_ends_wait_and_offers_try_again() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.panels.home = false;
    let out_id = app.editor.project.outputs[0].id.clone();
    let mut session = ScanSession::start(
        Kind::Full,
        &app.editor,
        std::slice::from_ref(&out_id),
        "Cam",
        app.editor.scan_root(),
        Instant::now(),
    );
    session.for_spot("spot-1".into());
    app.scan = Some(session);
    app.panels.walkaround.enabled = true;
    app.panels.walkaround.pending_scan = Some(("spot-1".into(), 1));
    app.cancel_scan();

    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h.get_by_label("Rig").click();
    h.run_steps(4);

    assert_eq!(
        h.state().panels.walkaround.pending_scan,
        Some(("spot-1".into(), 0))
    );
    assert!(h.state().panels.walkaround.status.contains("was stopped"));
    assert!(h.query_by_label("Try again").is_some());
}

#[test]
fn failed_spot_scan_ends_wait_and_offers_try_again() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.panels.home = false;
    let mut session = ScanSession::start(
        Kind::Full,
        &app.editor,
        &[],
        "Cam",
        app.editor.scan_root(),
        Instant::now(),
    );
    session.for_spot("spot-1".into());
    assert!(matches!(session.phase(), Phase::Failed(_)));
    assert!(session.finished());
    app.scan = Some(session);
    app.panels.walkaround.enabled = true;
    app.panels.walkaround.pending_scan = Some(("spot-1".into(), 1));

    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h.get_by_label("Rig").click();
    h.run_steps(4);

    assert_eq!(
        h.state().panels.walkaround.pending_scan,
        Some(("spot-1".into(), 0))
    );
    assert!(h.state().panels.walkaround.status.contains("was stopped"));
    assert!(h.query_by_label("Try again").is_some());
}
