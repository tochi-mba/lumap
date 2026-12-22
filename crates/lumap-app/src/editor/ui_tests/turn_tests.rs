//! Turning the camera's picture upright through the real UI: a phone on its side, between
//! black bars, comes out the right way up and without the bars.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::Editor;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::Instant;

/// A phone on its side, small: 64 by 36 with the room between x 20 and 44 and black bars on
/// either side.
fn phone(name: &str) -> Arc<FakeCamera> {
    Arc::new(FakeCamera::new(
        vec![CameraInfo::new(name, name)],
        30,
        Arc::new(|_| {
            Frame::from_fn(64, 36, |x, _| {
                if (20..44).contains(&x) {
                    [120, 110, 100, 255]
                } else {
                    [2, 2, 2, 255]
                }
            })
        }),
    ))
}

/// The size of the newest picture the editor's camera gives.
fn shown(h: &mut Harness<'static, LumapApp>, name: &str) -> Option<(u32, u32)> {
    h.state_mut()
        .camera
        .latest(name, Instant::now())
        .map(|f| (f.width, f.height))
}

#[test]
fn rotate_right_and_left_turn_the_cameras_picture_and_cut_its_bars() {
    let _settings = settings_guard();
    let name = "Phone on its side (ui test)";
    let camera = phone(name);
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&camera) as Arc<_>));
    let device = name.to_string();
    h.state_mut().editor.edit(move |p| p.camera.device = device);
    workspace(&mut h, "Rig");
    click(&mut h, "Look through it");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera picture").is_some()
    }));
    assert!(h.query_by_label("as the camera sends it").is_some());
    assert_eq!(shown(&mut h, name), Some((64, 36)));

    // A quarter clockwise: the left edge on top, and the bars gone.
    click(&mut h, "Rotate right");
    let view = h.state().editor.project.camera.view;
    assert_eq!(view.degrees(), 90);
    assert_eq!(view.crop, Some([20, 0, 44, 36]));
    assert!(h
        .query_by_label("turned 90 degrees, black bars cut")
        .is_some());
    assert!(eventually(|| {
        h.run_steps(1);
        shown(&mut h, name) == Some((36, 24))
    }));
    let up = h.state_mut().camera.latest(name, Instant::now()).unwrap();
    assert!(up.rgba.chunks(4).all(|p| p[0] == 120), "no bar left");

    // Back a quarter: upright as it came, still without the bars.
    click(&mut h, "Rotate left");
    assert_eq!(h.state().editor.project.camera.view.degrees(), 0);
    assert!(eventually(|| {
        h.run_steps(1);
        shown(&mut h, name) == Some((24, 36))
    }));

    // The flip, and undo takes it back.
    click(&mut h, "Mirror");
    assert!(h.state().editor.project.camera.view.mirror);
    assert!(h.state_mut().editor.undo());
    assert!(!h.state().editor.project.camera.view.mirror);
}

#[test]
fn turning_camera_moves_zones_in_the_same_edit_and_keeps_scans_usable() {
    use lumap_core::geom::Vec2;
    use lumap_core::project::Zone;
    let mut e = Editor::new(demo_project(), None);
    e.edit(|p| {
        p.camera.zones.push(Zone::rect(
            "left_door",
            Vec2::new(0.1, 0.2),
            Vec2::new(0.3, 0.4),
        ));
    });
    let scan = crate::editor::wall::tests::leaning_scan("left");
    e.scans.put(scan);

    let cw90 = lumap_core::camview::CameraView {
        turn: 90,
        ..Default::default()
    };
    e.set_camera_view(cw90, None);
    let moved = e.project.camera.zones[0].points[0];
    assert!(
        (moved.x - 0.8).abs() < 1e-9 && (moved.y - 0.1).abs() < 1e-9,
        "{moved:?}"
    );

    // Poll background reorientation worker to completion.
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while e.scans.get("left").is_none() && Instant::now() < deadline {
        e.scans.receive();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(e.scans.get("left").is_some(), "turned scan stays ready");
    assert_eq!(e.scans.get("left").unwrap().stats.view, cw90);

    // Single undo restores both the zone coordinates and the previous CameraView.
    assert!(e.undo());
    assert_eq!(e.project.camera.view.degrees(), 0);
    assert!((e.project.camera.zones[0].points[0].x - 0.1).abs() < 1e-9);
}

#[test]
fn a_scan_that_waits_for_its_bars_to_be_cut_is_back_after_one_press() {
    let _settings = settings_guard();
    let name = "Phone with its bars back (ui test)";
    let camera = phone(name);
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&camera) as Arc<_>));
    let device = name.to_string();
    let e = &mut h.state_mut().editor;
    e.edit(move |p| p.camera.device = device);
    // Scanned with its bars cut by a lumap that did not note how wide the whole picture was.
    let mut scan = crate::editor::wall::tests::leaning_scan("left");
    let cut = lumap_core::camview::CameraView {
        crop: Some([20, 0, 180, 90]),
        ..Default::default()
    };
    scan.stats.view = cut;
    // The show names its scan, as it does after every scan: one it does not name is dropped.
    let folder = scan.folder.display().to_string();
    e.edit(|p| p.outputs[0].scan = Some(folder));
    e.scans.put(scan);
    assert!(e.scans.get("left").is_none());
    workspace(&mut h, "Rig");
    let button = "Cut the bars again";
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label(button).is_some()
    }));
    click(&mut h, button);
    assert_eq!(h.state().editor.project.camera.view, cut);
    assert!(h.state().editor.scans.get("left").is_some());
    h.run_steps(1);
    assert!(h.query_by_label(button).is_none());
    // One press, one step back.
    assert!(h.state_mut().editor.undo());
    assert!(h.state().editor.project.camera.view.is_plain());
}
