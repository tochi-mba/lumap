//! A recording that tells the truth, through the real UI: a show whose camera comes late, one
//! that never gets a camera, what the go-live check says of a camera that films nothing worth
//! having, and a film cut only by what its own camera saw.

#![allow(clippy::unwrap_used)]

use super::record_tests::{show_step, until};
use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::record::{Asker, Late, Phase, Trouble, View};
use crate::settings::RecordPolicy;
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::live_input::camera::FakeCamera;
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::Duration;

/// A computer with no camera at all.
pub(super) fn no_camera() -> CameraHub {
    let none = FakeCamera::stepped(
        Vec::new(),
        Arc::new(|_| Frame::solid(64, 36, [90, 90, 90, 255])),
    );
    listed(CameraHub::new(Arc::new(none) as Arc<_>))
}

#[test]
fn a_camera_that_appears_during_a_show_films_it_from_then_on() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera unplugged before the show (ui test)");
    h.state_mut().camera = no_camera();
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.state_mut().editor.enter_show_mode_by(Asker::Hand);
    h.run_steps(3);
    // The show runs and nothing films it: said, in the warning's pill, and it stays wanted.
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    assert!(h.state().panels.record.waits());
    assert!(h.query_by_label("REC waiting: no camera").is_some());
    assert!(h.query_by_label("Stop waiting").is_some());
    // The recording key does not give it up.
    h.key_press(Key::R);
    h.run_steps(2);
    assert!(h.state().panels.record.waits());

    // Twenty seconds into the show somebody plugs the camera in.
    let waits = h.state_mut().live.record_waits.as_mut().unwrap();
    waits.began = waits.began.checked_sub(Duration::from_secs(20)).unwrap();
    let camera = FakeCamera::solid("camera that came late (ui test)", 64, 36, [90; 4]);
    h.state_mut().camera = listed(CameraHub::new(Arc::new(camera) as Arc<_>));
    until(&mut h, Phase::Recording);
    assert!(!h.state().panels.record.waits());
    assert_eq!(fake.starts().len(), 1);

    // It ends with the show, and says what of the show is not in it.
    h.state_mut().editor.exit_show_mode();
    until(&mut h, Phase::Off);
    let last = h.state().panels.record.last.clone().unwrap();
    let (missed, why) = last.late.unwrap();
    assert!((20.0..40.0).contains(&missed), "{missed}");
    assert_eq!(why, Late::Camera);
    assert!(last
        .summary()
        .contains("of the show is not in it: the camera came late."));
}

#[test]
fn a_show_that_never_gets_a_camera_says_that_it_was_not_recorded() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera that never comes (ui test)");
    h.state_mut().camera = no_camera();
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.state_mut().editor.enter_show_mode_by(Asker::Hand);
    h.run_steps(3);
    h.state_mut().editor.exit_show_mode();
    h.run_steps(1);
    let said = h.state().editor.status.clone();
    assert!(
        said.contains("was not recorded: there was no camera."),
        "{said}"
    );
    assert!(!h.state().panels.record.waits());

    // Given up by hand, it stays given up when a camera comes.
    h.state_mut().editor.enter_show_mode_by(Asker::Hand);
    h.run_steps(3);
    click(&mut h, "Stop waiting");
    let camera = FakeCamera::solid("camera nobody waits for (ui test)", 64, 36, [90; 4]);
    h.state_mut().camera = listed(CameraHub::new(Arc::new(camera) as Arc<_>));
    h.run_steps(5);
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    assert!(fake.starts().is_empty());
    h.state_mut().editor.exit_show_mode();
    h.run_steps(1);
}

#[test]
fn the_check_does_not_call_a_stuck_camera_ready() {
    let view = |trouble| View {
        every_show: true,
        camera_ready: true,
        trouble,
        ..View::default()
    };
    let good = Editor::preflight_recording(&view(None)).unwrap();
    assert!(good.ok && good.text.contains("ready to record"));
    for trouble in [Trouble::Stuck, Trouble::NotWall] {
        let check = Editor::preflight_recording(&view(Some(trouble))).unwrap();
        assert!(!check.ok && check.fix.is_some(), "{trouble:?}");
        assert_eq!(check.text, trouble.before());
    }
}

#[test]
fn a_film_is_cut_only_by_what_its_own_camera_saw() {
    let (mut h, _fake, _dir) = show_step("camera beside the scan's (ui test)");
    let at = |x: f64, y: f64| Vec2::new(x, y);
    let editor = &mut h.state_mut().editor;
    let surface = &mut editor.project.surfaces[0];
    surface.output = "left".into();
    surface.warp = WarpKind::Quad(Quad {
        corners: [at(0.3, 0.3), at(0.7, 0.3), at(0.7, 0.7), at(0.3, 0.7)],
    });
    editor.project.surfaces.truncate(1);
    let mut scan = crate::editor::wall::tests::leaning_scan("left");
    scan.stats.camera = "the camera that scanned".into();
    editor.project.output_mut("left").unwrap().scan =
        Some(scan.folder.to_string_lossy().into_owned());
    editor.scans.put(scan);
    let app = h.state();
    assert!(app.record_crop(Some("the camera that scanned")).is_some());
    assert_eq!(app.record_crop(Some("another camera")), None);
}
