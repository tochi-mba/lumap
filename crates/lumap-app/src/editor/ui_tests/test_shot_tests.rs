//! The Test shot through the real UI: when it can be made, what it says of a wall the camera
//! burns out, the button that sets the camera, and the camera held at that while it films and
//! only then.

#![allow(clippy::unwrap_used)]

use super::record_tests::{show_step, until};
use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::record::Phase;
use lumap_sources::live_input::camera::{
    CameraControls, CameraInfo, ControlKind, FakeCamera, FakeControls,
};
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A webcam that looks at a wall in four colours, far too bright for it as it sets itself. The
/// picture follows what the camera is set to, and grains a little like any camera's.
fn webcam(name: &str) -> (CameraHub, Arc<FakeControls>) {
    let controls = Arc::new(FakeControls::webcam());
    let of = Arc::clone(&controls);
    let camera = FakeCamera::new(
        vec![CameraInfo::new(name, name)],
        30,
        Arc::new(move |n| {
            let set = |kind| f64::from(of.real(kind).unwrap().value);
            let gain = 1.0 + set(ControlKind::Gain) / 64.0;
            let light = 900.0 * (set(ControlKind::Exposure) + 4.0).exp2() * gain;
            Frame::from_fn(64, 36, |x, y| {
                let [r, g, b] = [[10, 9, 8], [10, 3, 2], [2, 4, 10], [3, 10, 3]][(x / 16) as usize];
                let grain = f64::from((x + y * 3 + n as u32) % 5);
                let level = |v: u32| (light * f64::from(v) / 10.0 + grain).min(255.0) as u8;
                [level(r), level(g), level(b), 255]
            })
        }),
    )
    .with_controls(Arc::clone(&controls));
    (listed(CameraHub::new(Arc::new(camera) as Arc<_>)), controls)
}

/// Runs frames until `done`, for up to twenty seconds of the real clock.
fn wait_for(h: &mut Harness<'static, LumapApp>, what: &str, done: impl Fn(&LumapApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(h.state()) {
        assert!(
            Instant::now() < deadline,
            "never {what}: {:?}; {}",
            h.state().panels.record_card,
            h.state().editor.status
        );
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
}

#[test]
fn a_test_shot_finds_the_wall_burnt_and_one_button_sets_the_camera_for_every_film() {
    let _settings = settings_guard();
    let name = "webcam that burns the wall (ui test)";
    let (mut h, _fake, _dir) = show_step("camera before the webcam (ui test)");
    let (hub, controls) = webcam(name);
    let own = controls.list().unwrap();
    h.state_mut().camera = hub;
    h.run_steps(2);
    // Nothing on the wall: the button says why it waits.
    let blocked = h.state().panels.record_card.film.blocked.unwrap();
    assert!(blocked.contains("No projector window"), "{blocked}");
    h.state_mut().editor.open_outputs.push("left".into());
    h.run_steps(2);
    assert_eq!(h.state().panels.record_card.film.blocked, None);

    click(&mut h, "Test shot");
    wait_for(&mut h, "judged", |app| {
        app.panels.record_card.film.seen().is_some()
    });
    settle(&mut h);
    assert!(h.query_by_label_contains("Burnt out:").is_some());
    assert!(h.query_by_label("What the film would show").is_some());
    // Looking changes nothing on the camera.
    assert!(controls.sets().is_empty());
    wait_for(&mut h, "done", |app| {
        app.panels.record_card.film.busy.is_none()
    });

    click(&mut h, "Set the camera for the film");
    wait_for(&mut h, "set", |app| app.panels.record_card.film.held);
    settle(&mut h);
    assert!(h
        .query_by_label_contains("The wall keeps its colours")
        .is_some());
    let values = h.state().settings.film_cameras[name].values.unwrap();
    assert_eq!((values.exposure, values.gain), (-6, Some(0)));
    // Nothing films, so the camera has its own settings back.
    wait_for(&mut h, "given back", |_| controls.list().unwrap() == own);

    // It films: held at what suited it, without another look, and given back after it.
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    wait_for(&mut h, "held", |_| {
        controls.real(ControlKind::Exposure).unwrap().value == -6
    });
    assert!(lumap_session::film_camera::holds(name));
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    wait_for(&mut h, "given back again", |_| {
        controls.list().unwrap() == own
    });

    // And left alone once somebody says so.
    click(&mut h, "Leave the camera as it is");
    let known = h.state().settings.film_cameras.get(name).copied();
    assert_eq!(known.and_then(|k| k.values), None);
    h.state_mut().settings.film_cameras.clear();
    h.state().settings.save();
}
