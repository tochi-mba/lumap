//! The show's camera as the app opens it.

#![allow(clippy::unwrap_used)]

use super::super::{Editor, LumapApp};
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot, ACTIONCAM_ADDRESS};

fn app() -> LumapApp {
    crate::editor::ui_tests::app(Editor::new(demo_project(), None))
}

fn main_slot(kind: CameraKind) -> CameraSlot {
    CameraSlot {
        id: "main".into(),
        name: "Main camera".into(),
        kind,
        role: CameraRole::Main,
        view: lumap_core::camview::CameraView::default(),
    }
}

#[test]
fn a_main_action_camera_is_opened_with_the_adapter_it_binds_to() {
    let mut app = app();
    let slot = main_slot(CameraKind::ActionCam {
        address: ACTIONCAM_ADDRESS.into(),
        adapter: Some("192.168.100.30".into()),
        exposure: None,
    });
    let key = slot.kind.stream_key();
    assert_eq!(key, "actioncam://192.168.100.1:8080?bind=192.168.100.30");
    app.editor.edit(move |p| p.camera.views.push(slot));
    // Opened by its stream key, as extra cameras are: not by the bare address, which loses
    // the adapter its stream and keep-alive go out of.
    assert_eq!(app.camera_device().as_deref(), Some(key.as_str()));

    // Held busy by that key, or by its slot, nothing opens it.
    app.set_camera_busy(Some(&key), true);
    assert_eq!(app.camera_device(), None);
    app.set_camera_busy(Some(&key), false);
    app.set_camera_busy(Some("main"), true);
    assert_eq!(app.camera_device(), None);
    app.set_camera_busy(Some("main"), false);
    assert_eq!(app.camera_device().as_deref(), Some(key.as_str()));

    // An adapter given by name is no bind address: whatever the stream key says is used.
    app.editor.edit(|p| {
        p.camera.views[0].kind = CameraKind::ActionCam {
            address: ACTIONCAM_ADDRESS.into(),
            adapter: Some("Wi-Fi 2".into()),
            exposure: None,
        };
    });
    let named = app.editor.project.camera.views[0].kind.stream_key();
    assert_eq!(app.camera_device(), Some(named));
}

#[test]
fn a_main_device_is_still_opened_by_its_name() {
    let mut app = app();
    app.editor.edit(|p| {
        p.camera.views.push(main_slot(CameraKind::Device {
            device: "Test camera".into(),
        }));
    });
    assert_eq!(app.camera_device().as_deref(), Some("Test camera"));
    app.set_camera_busy(Some("Test camera"), true);
    assert_eq!(app.camera_device(), None);
}
