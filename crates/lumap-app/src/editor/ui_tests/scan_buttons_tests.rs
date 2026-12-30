//! Headless UI tests for honest scan framing advice and scan buttons that do what they say.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::panels::scan::preflight::{RETRY_CAMERA, SWITCH_CAMERA};
use crate::editor::panels::steps::camera::BLACKOUT_SCAN_HINT;
use crate::editor::scan::{Kind, ScanSession};
use crate::editor::Editor;
use egui_kittest::kittest::NodeT;
use lumap_core::project::{demo_project, Placement};
use lumap_sources::live_input::camera::{FakeCamera, FakeRig};
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::Instant;

fn with_two_cams(editor: Editor) -> Harness<'static, LumapApp> {
    let rig = FakeRig::new(vec![
        FakeCamera::solid("Cam A (scan btn test)", 64, 36, [40, 40, 40, 255]),
        FakeCamera::solid("Cam B (scan btn test)", 64, 36, [40, 40, 40, 255]),
    ]);
    let mut app = app(editor);
    app.camera = listed(CameraHub::new(Arc::new(rig) as Arc<_>));
    app.settings.prove_camera = false;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, a: &mut LumapApp| a.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h
}

fn upright_phone_framing() -> lumap_vision::framing::Framing {
    let wall = |x: u32, y: u32| 60 + ((x * 7 + y * 3) % 40) as u8;
    let black = Gray::from_fn(320, 180, |x, y| {
        if (110..210).contains(&x) {
            wall(x, y)
        } else {
            2
        }
    });
    let white = Gray::from_fn(320, 180, |x, y| {
        let lit = (118..202).contains(&x) && (30..150).contains(&y);
        let hole = (145..175).contains(&x) && (75..105).contains(&y);
        match ((110..210).contains(&x), lit && !hole) {
            (true, true) => wall(x, y).saturating_add(110),
            (true, false) => wall(x, y),
            (false, _) => 3,
        }
    });
    lumap_vision::framing::check(&white, &black)
}

#[test]
fn upright_phone_framing_shows_upright_advice_and_scan_anyway_without_blocked() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let ed = Editor::new(demo_project(), None);
    let mut sess = ScanSession::start(
        Kind::Full,
        &ed,
        &["left".into()],
        "Cam A (scan btn test)",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    sess.set_framing_for_test(upright_phone_framing());
    let mut h = with_two_cams(ed);
    h.state_mut().scan = Some(sess);
    h.state_mut().panels.scan_sheet = true;
    h.run_steps(3);
    assert!(
        h.query_all_by_label_contains(
            "The camera's picture is upright. Turn the phone on its side."
        )
        .count()
            >= 1
    );
    assert!(h.query_by_label("Scan anyway").is_some());
    assert!(h.query_by_label_contains("sends no light back").is_none());
}

#[test]
fn blind_camera_hides_scan_anyway_and_offers_try_again_and_switch_camera() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let ed = Editor::new(demo_project(), None);
    let mut sess = ScanSession::start(
        Kind::Full,
        &ed,
        &["left".into()],
        "Cam A (scan btn test)",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    sess.set_blind_for_test();
    let mut h = with_two_cams(ed);
    h.state_mut().scan = Some(sess);
    h.state_mut().panels.scan_sheet = true;
    h.run_steps(3);
    assert!(h.query_by_label("Scan anyway").is_none());
    assert!(h
        .query_by_label_contains("The camera does not see the projector's light.")
        .is_some());
    assert!(h.query_by_label("Try again").is_some());
    assert!(h
        .query_by_role_and_label(Role::ComboBox, SWITCH_CAMERA)
        .is_some());
}

#[test]
fn non_camera_scan_failure_shows_reason_and_scan_again_without_camera_buttons() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let ed = Editor::new(demo_project(), None);
    let mut sess = ScanSession::start(
        Kind::Full,
        &ed,
        &["left".into()],
        "Cam A (scan btn test)",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    sess.set_failed_for_test("Could not save the scan folder on disk.");
    let mut h = with_two_cams(ed);
    h.state_mut().scan = Some(sess);
    h.state_mut().panels.scan_sheet = true;
    h.run_steps(3);
    assert!(h.query_by_label("The scan could not finish").is_some());
    // The failure message also updates the status bar, so allow both nodes.
    assert!(
        h.query_all_by_label("Could not save the scan folder on disk.")
            .count()
            >= 1
    );
    assert!(h.query_by_label("Scan again").is_some());
    assert!(h.query_by_label(RETRY_CAMERA).is_none());
    assert!(h
        .query_by_role_and_label(Role::ComboBox, SWITCH_CAMERA)
        .is_none());
}

#[test]
fn stopping_a_multi_projector_scan_keeps_finished_projectors_and_offers_the_rest() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut p = demo_project();
    let mut middle = p.outputs[0].clone();
    middle.id = "middle".into();
    p.outputs.insert(1, middle);
    let mut ed = Editor::new(p, None);
    ed.path = Some(dir.path().join("show.lumap.toml"));
    let root = ed.scan_root();
    let mut sess = ScanSession::start(
        Kind::Full,
        &ed,
        &["left".into(), "middle".into(), "right".into()],
        "Cam A (scan btn test)",
        root,
        Instant::now(),
    );
    let mut left_scan = lumap_session::scan::leaning_scan("left");
    left_scan.corr.proj_w = 1920;
    left_scan.corr.proj_h = 1080;
    let mut middle_scan = lumap_session::scan::leaning_scan("middle");
    middle_scan.corr.proj_w = 1920;
    middle_scan.corr.proj_h = 1080;
    sess.add_finished_for_test(left_scan).unwrap();
    sess.add_finished_for_test(middle_scan).unwrap();

    let mut h = with_two_cams(ed);
    h.state_mut().scan = Some(sess);
    h.state_mut().panels.scan_sheet = true;
    h.run_steps(3);
    click(&mut h, "Stop scanning");
    assert!(h.state().editor.scans.get("left").is_some());
    assert!(h.state().editor.scans.get("middle").is_some());
    assert!(h.state().editor.scans.get("right").is_none());
    assert!(h
        .query_by_label("Stopped. left and middle are scanned and kept. right is not.")
        .is_some());
    assert!(h.query_by_label("Scan right").is_some());
}

#[test]
fn leaving_rig_stops_wall_aiming_with_message() {
    let _settings = settings_guard();
    let mut ed = Editor::new(demo_project(), None);
    ed.project.outputs[0].placement = Some(Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    ed.open_outputs.push("left".into());
    let mut h = with_two_cams(ed);
    h.state_mut().panels.workspace = crate::editor::panels::shell::Workspace::Rig;
    h.state_mut().editor.start_wall_aim(
        vec!["Cam A (scan btn test)".into()],
        &["left".into()],
        vec!["left".into()],
        Instant::now(),
    );
    h.run_steps(2);
    assert!(h.state().editor.sightings.is_aiming());
    h.state_mut().panels.workspace = crate::editor::panels::shell::Workspace::Design;
    h.run_steps(2);
    assert!(!h.state().editor.sightings.is_aiming());
    assert_eq!(h.state().editor.status, "Aiming stopped.");
}

#[test]
fn unplaced_scan_refuses_with_win_p_and_minor_guards_work() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut ed = Editor::new(demo_project(), None);
    ed.project.camera.device = "Cam A (scan btn test)".into();
    let mut h = with_two_cams(ed);
    h.state_mut().monitors = vec![MonitorInfo {
        name: "DISPLAY1".into(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    }];
    let one_err = h
        .state_mut()
        .start_scan(Kind::Full, Some("left"), Instant::now())
        .unwrap_err();
    assert!(
        one_err.contains("Win+P") && one_err.contains("left"),
        "{one_err}"
    );
    let all_err = h
        .state_mut()
        .start_scan(Kind::Full, None, Instant::now())
        .unwrap_err();
    assert!(all_err.contains("Win+P"), "{all_err}");

    // Stop while decoding is available.
    let ed_ref = &h.state().editor;
    let mut sess = ScanSession::start(
        Kind::Full,
        ed_ref,
        &["left".into()],
        "Cam A (scan btn test)",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    sess.set_decoding_for_test();
    h.state_mut().scan = Some(sess);
    h.state_mut().panels.scan_sheet = true;
    h.run_steps(2);
    assert!(h.query_by_label("Stop scanning").is_some());
    h.state_mut().scan = None;
    h.state_mut().panels.scan_sheet = false;

    // Scan button is disabled under blackout with the exact hover hint.
    h.state_mut().editor.project.blackout = true;
    h.state_mut().panels.workspace = crate::editor::panels::shell::Workspace::Rig;
    h.run_steps(2);
    assert!(h
        .get_by_label("Scan the room")
        .accesskit_node()
        .is_disabled());
    assert_eq!(
        crate::editor::panels::steps::camera::why_not(false, true, "cam", false),
        Some(BLACKOUT_SCAN_HINT)
    );
}
