//! Every button of a scan does what it says: what a drift check offers, what a scan that failed
//! or was stopped says, and when a scan cannot be started at all.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::scan::preflight::RETRY_CAMERA;
use crate::editor::panels::scan::studio::START;
use crate::editor::panels::steps::camera::CHECK_AND_FINE_TUNE;
use crate::editor::scan::{DriftReport, Kind};
use egui_kittest::kittest::NodeT;
use lumap_core::project::Placement;
use std::time::Instant;

const AGAIN: &str = "Scan again";
const REALIGN: &str = "Re-align";
const ONE: &str = "Scan this projector";

/// The demo show with both projectors on a display, and a scan of `projector` or both under way.
fn scanning(projector: Option<&str>) -> Harness<'static, LumapApp> {
    let mut show = demo_on_a_display();
    show.outputs[1].placement = Some(Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    let mut h = harness(Editor::new(show, None));
    let app = h.state_mut();
    app.start_scan(Kind::Full, projector, Instant::now())
        .unwrap();
    h.run_steps(2);
    h
}

/// The sheet of a drift check that found `left` 9 px off and the camera `camera_moved` elsewhere.
fn drifted(camera_moved: f64) -> Harness<'static, LumapApp> {
    let mut h = scanning(Some("left"));
    let session = h.state_mut().scan.as_mut().unwrap();
    session.kind = Kind::Drift;
    session.drift_for_test(vec![DriftReport {
        projector: "left".into(),
        mean: 9.0,
        max: 12.0,
        camera_moved,
    }]);
    settle(&mut h);
    h
}

fn greyed(h: &Harness<'static, LumapApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn a_drift_check_that_says_scan_again_has_that_button_and_no_realign() {
    let _settings = settings_guard();
    let mut h = drifted(0.5);
    let told = "left: the camera moved since the scan. Scan again.";
    assert!(h.query_by_label(told).is_some());
    assert!(h.query_by_label(REALIGN).is_none());
    click(&mut h, AGAIN);
    let session = h.state().scan_session().unwrap();
    assert_eq!(session.kind, Kind::Full);
    assert!(!session.finished());
}

#[test]
fn a_drift_check_offers_a_realign_when_only_the_projector_moved() {
    let _settings = settings_guard();
    let h = drifted(0.0);
    assert!(h
        .query_by_label("left: moved 9 px since its scan.")
        .is_some());
    assert!(h.query_by_label(REALIGN).is_some());
    assert!(h.query_by_label(AGAIN).is_none());
}

#[test]
fn a_scan_that_blackout_ended_does_not_blame_the_camera_and_scans_that_projector_again() {
    let _settings = settings_guard();
    let mut h = scanning(Some("left"));
    h.state_mut().editor.project.blackout = true;
    settle(&mut h);
    assert!(h.query_by_label("The scan could not finish").is_some());
    let why = "Blackout is on, so the scan stopped. The previous calibration is unchanged.";
    // The status bar says it too.
    assert!(h.query_all_by_label(why).next().is_some());
    assert!(h.query_by_label(RETRY_CAMERA).is_none());
    assert!(greyed(&h, AGAIN), "the wall is still dark");

    h.state_mut().editor.project.blackout = false;
    settle(&mut h);
    click(&mut h, AGAIN);
    let session = h.state().scan_session().unwrap();
    assert!(!session.finished());
    assert_eq!(session.projectors().collect::<Vec<_>>(), ["left"]);
}

#[test]
fn a_stopped_scan_says_that_the_projectors_before_it_were_not_kept() {
    let _settings = settings_guard();
    let mut h = scanning(None);
    click(&mut h, "Stop scanning");
    assert!(h.query_by_label("Stopped.").is_some(), "none was done");
    h.state_mut().scan.as_mut().unwrap().reach_for_test(1);
    settle(&mut h);
    let told = "Stopped. Nothing of this scan was kept, also not of left. To scan them all, \
                start again.";
    assert!(h.query_by_label(told).is_some());
}

#[test]
fn a_projector_on_no_display_is_not_scanned_and_lumap_says_what_to_do() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    click(&mut h, ONE);
    assert!(h.state().scan_session().is_none());
    let said = h.state_mut().panels.error.take().unwrap();
    assert_eq!(
        said,
        "left is not on a display. In Rig, pick its Display, then scan."
    );

    h.state_mut().monitors.truncate(1);
    settle(&mut h);
    click(&mut h, ONE);
    assert!(h.state().scan_session().is_none());
    let said = h.state_mut().panels.error.take().unwrap();
    assert!(said.contains("Extend (Win+P)"), "{said}");
}

#[test]
fn no_scan_button_can_be_pressed_under_blackout() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_on_a_display(), None));
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    assert!(!greyed(&h, "Scan the room") && !greyed(&h, ONE));
    h.state_mut().editor.project.blackout = true;
    settle(&mut h);
    assert!(greyed(&h, "Scan the room") && greyed(&h, ONE));
    click(&mut h, CHECK_AND_FINE_TUNE);
    assert!(greyed(&h, START));
}
