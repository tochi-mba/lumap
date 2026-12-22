//! *Scan the room* comes first: on screen without scrolling on a fresh show, one click from the
//! Studio, and through the camera that sees the projector's light largest.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera::{CHECK_AND_FINE_TUNE, MORE};
use crate::editor::Editor;
use egui_kittest::kittest::{NodeT, Queryable};
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{FakeCamera, FakeRig};
use std::sync::Arc;

const SCAN: &str = "Scan the room";
/// The height of a laptop's window.
const LAPTOP: f32 = 860.0;

/// A show with one projector and nothing scanned, on Rig, with a camera called `name`, or none.
fn fresh(name: Option<&str>) -> Harness<'static, LumapApp> {
    let mut editor = Editor::new(demo_project(), None);
    editor.project.outputs.truncate(1);
    let mut app = app(editor);
    let cameras = name.map(|n| FakeCamera::solid(n, 64, 36, [40, 40, 40, 255]));
    let rig = Arc::new(FakeRig::new(cameras.into_iter().collect()));
    app.camera = listed(CameraHub::new(rig as Arc<_>));
    app.settings.prove_camera = false;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, LAPTOP))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Rig");
    h.run_steps(3);
    h
}

#[test]
fn the_scan_button_is_on_screen_on_a_fresh_show_and_stands_over_the_other_controls() {
    let _settings = settings_guard();
    let h = fresh(Some("Camera of a fresh show (ui test)"));
    let button = h.get_by_label(SCAN).rect();
    // The status bar takes the last points of the window.
    assert!(button.bottom() < LAPTOP - 40.0, "{button:?}");
    assert!(!h.get_by_label(SCAN).accesskit_node().is_disabled());
    for below in [
        "Refresh",
        "Look through it",
        "Check what the camera sees",
        MORE,
    ] {
        let at = h.get_by_label(below).rect();
        assert!(at.top() > button.bottom(), "{below}: {at:?}");
    }
    assert!(h.query_by_label("Keep the camera open").is_none(), "folded");
}

#[test]
fn a_scan_starts_with_one_click_from_the_studio() {
    let _settings = settings_guard();
    let mut h = fresh(Some("Camera for one click (ui test)"));
    click(&mut h, CHECK_AND_FINE_TUNE);
    assert!(h.state().panels.scan_sheet);
    assert!(h.query_all_by_label_contains("Step 0").next().is_none());
    click(&mut h, "Start Quick Scan");
    assert!(h.state().scan_session().is_some());
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
}

#[test]
fn without_a_camera_the_button_is_there_and_waits_for_one() {
    let _settings = settings_guard();
    let h = fresh(None);
    assert!(h.get_by_label(SCAN).accesskit_node().is_disabled());
    assert!(h.query_by_label("Look for cameras again").is_some());
}
