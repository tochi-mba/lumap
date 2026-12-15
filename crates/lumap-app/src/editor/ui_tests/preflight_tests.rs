//! The Calibration Studio's Pre-Flight camera recovery through the real UI: Retry camera opens
//! afresh the camera actually in use, and Switch camera picks another one.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed, Slow};
use crate::editor::camera::{CameraHub, CameraStatus};
use crate::editor::panels::scan::preflight::{RETRY_CAMERA, SWITCH_CAMERA};
use crate::editor::Editor;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{
    CameraBackend, CameraInfo, CameraStream, CaptureSettings, FakeCamera,
};
use lumap_sources::{Frame, SourceError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Longer than the hub needs to call a camera frozen.
const FREEZE: Duration = Duration::from_secs(10);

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
    let until = Instant::now() + FREEZE;
    while !h.state().camera.is_frozen(name) && Instant::now() < until {
        slow.inner.advance();
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(20));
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

    // The hub opens it afresh by itself, and the phone takes its time over that.
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 2
    }));
    assert!(h.query_by_label("Camera feed is frozen").is_some());

    // Retry camera does not wait for that: it closes the camera, though none was picked, and
    // opens it once more.
    click(&mut h, RETRY_CAMERA);
    assert_eq!(h.state().camera.status_for(name), CameraStatus::Starting);
    open.send(()).unwrap();
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        matches!(h.state().camera.status_for(name), CameraStatus::On { .. })
    }));
    let second = h.state().camera.stream(name).unwrap();
    assert!(!Arc::ptr_eq(&first, &second), "the frozen stream came back");
    assert!(slow.inner.opens() >= 2);
    assert!(h.query_by_label("Camera feed is frozen").is_none());
    assert!(h.state().editor.project.camera.device.is_empty());
}

/// A computer whose first camera is held by another app and will not open, and a second one
/// that works.
struct BusyFirst {
    busy: CameraInfo,
    rest: FakeCamera,
}

impl CameraBackend for BusyFirst {
    fn list(&self) -> Vec<CameraInfo> {
        std::iter::once(self.busy.clone())
            .chain(self.rest.list())
            .collect()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        if device.is_empty() || device == self.busy.name {
            return Err(SourceError::Video(
                PathBuf::from(&self.busy.name),
                "it is connected, but another program is using the camera. Close that program. \
                 (could not run graph)"
                    .into(),
            ));
        }
        self.rest.open(device, settings)
    }
}

#[test]
fn switch_camera_is_found_by_its_name_and_picks_another_camera() {
    let _settings = settings_guard();
    let (busy, other) = (
        "Webcam held by another app (ui test)",
        "Second webcam to switch to (ui test)",
    );
    let backend = Arc::new(BusyFirst {
        busy: CameraInfo::new(busy, busy),
        rest: FakeCamera::solid(other, 64, 36, [120, 110, 100, 255]),
    });
    let mut h = studio(listed(CameraHub::new(backend as Arc<_>)));
    // The first camera, the one the show uses, will not open: Pre-Flight says why.
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera is busy in another app").is_some()
    }));

    // The picker has a name, so it can be found and opened by it.
    h.get_by_role_and_label(Role::ComboBox, SWITCH_CAMERA)
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::ComboBox, SWITCH_CAMERA)
        .click();
    settle(&mut h);
    click(&mut h, other);
    assert_eq!(h.state().editor.project.camera.device, other);

    // Pre-Flight looks at the camera picked, which runs, and the trouble is gone.
    assert!(eventually(|| {
        h.run_steps(1);
        matches!(h.state().camera.status_for(other), CameraStatus::On { .. })
    }));
    h.run_steps(3);
    assert!(h.query_by_label("Camera is busy in another app").is_none());
}
