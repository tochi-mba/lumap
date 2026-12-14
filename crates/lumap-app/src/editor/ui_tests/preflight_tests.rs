//! The Calibration Studio's Pre-Flight camera recovery through the real UI: Retry camera opens
//! afresh the camera actually in use.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed, Slow};
use crate::editor::camera::{CameraHub, CameraStatus};
use crate::editor::panels::scan::preflight::RETRY_CAMERA;
use crate::editor::Editor;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use std::sync::Arc;

/// More identical frames than the hub needs to call a camera frozen.
const FREEZE: usize = 40;

/// The editor on Design with `hub` as its cameras, no camera picked (the show uses the first
/// one) and the Calibration Studio open on its Quick Scan track, where Pre-Flight is. Design
/// shows no camera card of its own, so the recovery row is the studio's only one.
fn studio(hub: CameraHub) -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.camera.device = String::new();
    h.state_mut().camera = hub;
    h.state_mut().panels.scan_sheet = true;
    h.run_steps(3);
    h
}

#[test]
fn retry_camera_reopens_the_first_camera_when_none_was_picked() {
    let _settings = settings_guard();
    let name = "Phone webcam that freezes (ui test)";
    // A phone that sends the same picture over and over once it freezes, and that takes as
    // long to open as the test says.
    let picture = Frame::solid(64, 36, [120, 110, 100, 255]);
    let (slow, open) = Slow::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |_| picture.clone()),
    ));
    let mut h = studio(listed(CameraHub::new(Arc::clone(&slow) as Arc<_>)));
    // Pre-Flight opens the first camera, the one the show uses.
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 1
    }));
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().camera.stream(name).is_some()
    }));
    let first = h.state().camera.stream(name).unwrap();

    // It freezes: frame after frame of the same picture.
    for _ in 0..FREEZE {
        slow.inner.advance();
        h.run_steps(1);
    }
    assert!(
        matches!(
            h.state().camera.status_for(name),
            CameraStatus::Frozen { .. }
        ),
        "{:?}",
        h.state().camera.status_for(name)
    );
    assert!(h.query_by_label("Camera feed is frozen").is_some());
    assert!(h.state().editor.project.camera.device.is_empty());

    // Retry camera closes it, though no camera was picked, and the hub opens it afresh.
    click(&mut h, RETRY_CAMERA);
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 2
    }));
    h.run_steps(2);
    assert_eq!(h.state().camera.status_for(name), CameraStatus::Starting);
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        matches!(h.state().camera.status_for(name), CameraStatus::On { .. })
    }));
    let second = h.state().camera.stream(name).unwrap();
    assert!(!Arc::ptr_eq(&first, &second), "the frozen stream came back");
    assert_eq!(slow.inner.opens(), 2);
    assert!(h.query_by_label("Camera feed is frozen").is_none());
    assert!(h.state().editor.project.camera.device.is_empty());
}
