//! The mark that says a camera is on: every feature that uses one is named in its list, and
//! one press there turns every camera off until it is turned on again.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::camera_pill::{DOT, NOT_RECORDED, STAYS, TURN_OFF, TURN_ON};
use lumap_core::project::{Brush, PaintInput, RoomEffect, RoomTuning, SourceKind};
use lumap_sources::camera_hub::User;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use std::sync::Arc;

/// The editor on Design with one camera, which nothing uses yet. Each test names its own: the
/// cameras that run are shared by name across the process.
fn with_camera(name: &str) -> (Harness<'static, LumapApp>, Arc<FakeCamera>) {
    // No two pictures are the same, as a real camera's never are: one that repeats a picture
    // is frozen to lumap, and is started again after three seconds.
    let picture = |n: u64| Frame::solid(64, 36, [90, 90, 90 + (n % 2) as u8, 255]);
    let camera = vec![CameraInfo::new(name, name)];
    let camera = Arc::new(FakeCamera::new(camera, 30, Arc::new(picture)));
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.device = name.into();
    let mut h = harness(editor);
    h.state_mut().editor.cameras = Arc::clone(&camera) as Arc<_>;
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&camera) as Arc<_>));
    workspace(&mut h, "Design");
    h.run_steps(2);
    (h, camera)
}

fn paint(input: PaintInput) -> SourceKind {
    SourceKind::Paint {
        projector: "left".into(),
        input,
        brush: Brush::default(),
        color: [1.0; 4],
        size: 8.0,
        fade_seconds: 0.0,
    }
}

fn uses(h: &Harness<'static, LumapApp>) -> Vec<User> {
    let on = &h.state().panels.camera_use.on;
    on.iter().flat_map(|(_, users)| users.clone()).collect()
}

#[test]
fn every_feature_that_uses_the_camera_is_named_by_the_mark() {
    type Turn = fn(&mut LumapApp);
    let features: [(User, Turn); 8] = [
        (User::PaintLight, |app| {
            app.editor.add_source(paint(PaintInput::Light));
        }),
        (User::PaintHand, |app| {
            app.editor.add_source(paint(PaintInput::Hand));
        }),
        (User::Shadows, |app| {
            app.editor.add_source(SourceKind::Room {
                projector: "left".into(),
                effect: RoomEffect::ShadowFill,
                color: [1.0; 4],
                speed: 1.0,
                text: String::new(),
                tuning: RoomTuning::default(),
            });
        }),
        (User::Game, |app| {
            app.editor.project.game.enabled = true;
            app.editor.project.game.stream_vision = true;
        }),
        (User::Companion, |app| {
            app.editor.project.companion.enabled = true;
            app.editor.project.companion.follow_camera =
                lumap_core::companion::FollowCameraMode::TowardUser;
        }),
        (User::Corners, |app| app.canvas.hands_map = true),
        (User::Kept, |app| {
            let now = std::time::Instant::now();
            app.live.camera_hold = Some(now + std::time::Duration::from_mins(10));
        }),
        (User::Preview, |app| {
            app.panels.workspace = crate::editor::panels::shell::Workspace::Rig;
            app.panels.camera_preview = true;
        }),
    ];
    let _settings = settings_guard();
    for (user, turn_on) in features {
        let (mut h, camera) = with_camera(&format!("Camera for {user:?} (mark test)"));
        assert!(h.query_by_label("Camera on").is_none());
        assert_eq!(camera.opens(), 0);
        turn_on(h.state_mut());
        assert!(
            eventually(|| {
                h.run_steps(1);
                uses(&h).contains(&user)
            }),
            "{user:?}: {:?}",
            h.state().panels.camera_use
        );
        h.run_steps(1);
        click(&mut h, "Camera on");
        assert!(h.query_by_label(user.words()).is_some(), "{user:?}");
        assert!(h.query_by_label(NOT_RECORDED).is_some(), "{user:?}");
        // A game is sent where hands are; nothing else here sends anything on.
        assert_eq!(h.query_by_label(STAYS).is_none(), user == User::Game);
    }
}

#[test]
fn one_press_turns_the_camera_off_for_content_and_tracking_until_it_is_turned_on_again() {
    let _settings = settings_guard();
    let (mut h, camera) = with_camera("Camera to turn off (mark test)");
    h.state_mut().editor.add_source(paint(PaintInput::Light));
    h.state_mut().editor.add_source(SourceKind::Camera {
        device: String::new(),
    });
    assert!(eventually(|| {
        h.run_steps(1);
        let now = uses(&h);
        now.contains(&User::PaintLight) && now.contains(&User::Content)
    }));
    // The first feature that needs the camera by itself says so, and where to turn it off.
    assert!(
        h.state()
            .editor
            .status
            .starts_with("This turns the camera on."),
        "{}",
        h.state().editor.status
    );
    click(&mut h, "Camera on");
    click(&mut h, TURN_OFF);
    h.run_steps(2);
    assert!(h.state().camera.sending().is_empty());
    assert!(h.query_by_label("Camera off").is_some());
    assert!(h.query_by_label("Camera on").is_none());
    let opens = camera.opens();
    h.run_steps(30);
    assert_eq!(camera.opens(), opens, "nothing opens it again by itself");

    click(&mut h, TURN_ON);
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera on").is_some()
    }));
}

#[test]
fn the_mark_stands_over_a_live_show_and_a_dot_on_the_wall_is_asked_for() {
    let _settings = settings_guard();
    let (mut h, _camera) = with_camera("Camera in a live show (mark test)");
    h.state_mut().editor.add_source(paint(PaintInput::Light));
    assert!(eventually(|| {
        h.run_steps(1);
        uses(&h).contains(&User::PaintLight)
    }));
    assert!(!h.state().editor.camera_dot, "nobody asked for a dot");
    click(&mut h, "Camera on");
    click(&mut h, DOT);
    h.run_steps(2);
    assert!(h.state().settings.camera_dot);
    assert!(h.state().editor.camera_dot);
    click(&mut h, DOT);
    h.run_steps(2);
    assert!(!h.state().editor.camera_dot);

    h.state_mut().panels.camera_use.open = false;
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    click(&mut h, "Camera on");
    assert!(h.query_by_label(User::PaintLight.words()).is_some());
    assert!(h.query_by_label(TURN_OFF).is_some());
}

#[test]
fn the_mark_and_its_open_list_stay_while_the_camera_starts_again() {
    let _settings = settings_guard();
    let (mut h, camera) = with_camera("Camera that drops out (mark test)");
    h.state_mut().editor.add_source(paint(PaintInput::Light));
    assert!(eventually(|| {
        h.run_steps(1);
        uses(&h).contains(&User::PaintLight)
    }));
    click(&mut h, "Camera on");
    let opens = camera.opens();
    camera.fail("the phone dropped out");
    // The mark went for the frames in between and shut the list with it: a press then hit
    // nothing.
    assert!(eventually(|| {
        h.run_steps(1);
        assert!(h.query_by_label("Camera on").is_some());
        assert!(h.query_by_label(User::PaintLight.words()).is_some());
        camera.opens() > opens && h.state().camera.restarting().is_empty()
    }));

    // One that does not come back is not on. A second quick drop waits `FIRST_RETRY` (two
    // seconds) before it is tried again, and the mark stays for that wait, so this looks for
    // longer than one `eventually` does.
    camera.fail_for_good("the phone is locked");
    assert!((0..4).any(|_| eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera on").is_none()
    })));
}
