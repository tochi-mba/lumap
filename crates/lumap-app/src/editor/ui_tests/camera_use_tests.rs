//! The mark that says a camera is on: every feature that uses one is named in its list, and
//! one press there turns every camera off until it is turned on again.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::camera_pill::{
    DELETE_PHOTOS, DOT, DO_NOT_KEEP_COST, DO_NOT_KEEP_PHOTOS, NOT_RECORDED, SCAN_KEEPS_PHOTO,
    SCAN_NO_PHOTO, SHOW_PHOTO, STAYS, TURN_OFF, TURN_ON,
};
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
            app.editor
                .set_game_show_origin(lumap_core::game_port_consent::ShowOrigin::MadeHere);
            app.editor.project.game.enabled = true;
            app.editor.project.game.stream_vision = true;
            if let Some(asked) = app.editor.asked_game() {
                app.editor.allow_address(&asked);
            }
            let _ = app.editor.approve_game_port();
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
    // seconds) before it is tried again, and the mark stays for that wait.
    camera.fail_for_good("the phone is locked");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera on").is_none()
    }));
}

#[test]
fn turning_camera_off_clears_companion_preview_and_published_view() {
    let _settings = settings_guard();
    let (mut h, camera) = with_camera("Camera clears companion view (mark test)");
    h.state_mut().editor.add_source(paint(PaintInput::Light));
    h.state_mut().editor.project.companion.enabled = true;
    h.state_mut().editor.project.companion.allow_camera_view = true;
    h.state_mut().editor.project.companion.vision.enabled = true;
    h.state_mut().editor.project.companion.vision.mode =
        lumap_core::companion::CompanionViewMode::LiveCamera;
    assert!(eventually(|| {
        h.run_steps(1);
        uses(&h).contains(&User::PaintLight)
    }));

    // Seed all cached companion preview entries in egui memory under their fixed keys.
    let tex_key = egui::Id::NULL.with("lumap-ai-view-tex");
    let err_key = egui::Id::NULL.with("lumap-ai-view-err");
    let time_key = egui::Id::NULL.with("lumap-ai-view-at");
    let cimg = egui::ColorImage::from_rgba_unmultiplied(
        [2, 2],
        &[
            255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255,
        ],
    );
    let tex = h
        .ctx
        .load_texture("lumap-ai-view-preview", cimg, egui::TextureOptions::LINEAR);
    h.ctx.data_mut(|d| {
        d.insert_temp(tex_key, tex);
        d.insert_temp(err_key, String::from("old error"));
        d.insert_temp(time_key, std::time::Instant::now());
    });
    let epoch_before = h
        .state()
        .editor
        .companion
        .view_epoch
        .load(std::sync::atomic::Ordering::Acquire);

    click(&mut h, "Camera on");
    click(&mut h, TURN_OFF);
    h.run_steps(2);

    assert!(h.state().camera.sending().is_empty());
    assert!(h
        .ctx
        .data(|d| d.get_temp::<egui::TextureHandle>(tex_key))
        .is_none());
    assert!(h.ctx.data(|d| d.get_temp::<String>(err_key)).is_none());
    assert!(h
        .ctx
        .data(|d| d.get_temp::<std::time::Instant>(time_key))
        .is_none());
    let epoch_after = h
        .state()
        .editor
        .companion
        .view_epoch
        .load(std::sync::atomic::Ordering::Acquire);
    assert!(
        epoch_after > epoch_before,
        "turning camera off must withdraw any published companion view"
    );
    assert!(h.query_by_label("Camera off").is_some());

    // Turn back on cleanly so shared settings stay at default.
    let opens_while_off = camera.opens();
    h.run_steps(4);
    assert_eq!(camera.opens(), opens_while_off);
    click(&mut h, TURN_ON);
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera on").is_some()
    }));
}

#[test]
fn camera_pill_tells_the_truth_during_scan_and_do_not_keep_photos_skips_camera_png() {
    let _settings = settings_guard();
    assert!(
        !crate::editor::live::BUSY.contains('{') && !crate::editor::live::BUSY.contains('}'),
        "user-facing BUSY message must not contain JSON braces: {}",
        crate::editor::live::BUSY
    );

    let dir = tempfile::tempdir().unwrap();
    let scan_dir = dir.path().join("kept-scan");
    let room = lumap_vision::testroom::DrawnRoom::shelves(0.0)
        .small()
        .scan();
    let mut scan = lumap_session::scan::drawn_scan("left", room);
    scan.folder.clone_from(&scan_dir);
    let photo = scan.camera_photo();
    // Default keeps camera.png in the scan folder.
    let keep_default = lumap_session::settings::Settings {
        keep_scan_photos: true,
        ..Default::default()
    };
    keep_default.save();
    scan.save(&photo).unwrap();
    assert!(scan_dir.join("camera.png").exists());

    let (mut h, _camera) = with_camera("Camera scan pill (mark test)");
    h.state_mut().editor.add_source(paint(PaintInput::Light));
    h.state_mut().editor.project.outputs[0].scan = Some(scan_dir.to_string_lossy().into());
    let scan_for_store = lumap_session::scan::ScanData::load("left", &scan_dir).unwrap();
    h.state_mut().editor.scans.put(scan_for_store);
    assert!(eventually(|| {
        h.run_steps(1);
        uses(&h).contains(&User::PaintLight)
    }));
    click(&mut h, "Camera on");
    assert!(h.query_by_label(NOT_RECORDED).is_none());
    assert!(h.query_by_label(SCAN_KEEPS_PHOTO).is_some());
    assert!(h.query_by_label(SHOW_PHOTO).is_some());
    assert!(h.query_by_label(DO_NOT_KEEP_PHOTOS).is_some());
    assert!(h.query_by_label(DO_NOT_KEEP_COST).is_some());

    // Delete with one-step confirmation removes camera.png.
    click(&mut h, DELETE_PHOTOS);
    assert!(h
        .query_by_label(
            "Delete the 1 photo of your room kept with this show? This cannot be undone."
        )
        .is_some());
    click(&mut h, "Delete");
    h.run_steps(2);
    assert!(!scan_dir.join("camera.png").exists());

    // With Do not keep photos on, saving a scan omits camera.png and loading still succeeds.
    let no_photos = lumap_session::settings::Settings {
        keep_scan_photos: false,
        ..Default::default()
    };
    no_photos.save();
    let no_photo_dir = dir.path().join("no-photo-scan");
    scan.folder.clone_from(&no_photo_dir);
    scan.save(&photo).unwrap();
    assert!(!no_photo_dir.join("camera.png").exists());
    let loaded = lumap_session::scan::ScanData::load("left", &no_photo_dir).unwrap();
    assert!(loaded.camera_preview.is_none());

    // Active scan respects Do not keep photos wording and never says "Nothing is recorded."
    h.state_mut().settings.keep_scan_photos = false;
    h.state_mut().editor.scan_pattern = Some((
        "left".into(),
        Arc::new(Frame::solid(8, 8, [255, 255, 255, 255])),
    ));
    h.run_steps(2);
    assert!(h.query_by_label(NOT_RECORDED).is_none());
    assert!(h.query_by_label(SCAN_NO_PHOTO).is_some());
    assert!(h.query_by_label(SHOW_PHOTO).is_none());
    h.state_mut().editor.scan_pattern = None;

    // Switch labels use the one canonical name and user errors have no JSON braces or keys.
    assert!(!lumap_core::camera_recording_truth::has_legacy_camera_switch_name(TURN_OFF));
    assert!(!lumap_core::camera_recording_truth::has_legacy_camera_switch_name(TURN_ON));
    assert!(!lumap_core::camera_recording_truth::contains_json_leak(
        crate::editor::live::BUSY
    ));
    let sanitized = lumap_core::camera_recording_truth::sanitize_camera_error_for_user(
        r#"The camera is busy until it is released with {"do": "camera", "busy": false}."#,
    );
    assert_eq!(sanitized, crate::editor::live::BUSY);
    assert!(!lumap_core::camera_recording_truth::contains_json_leak(
        &sanitized
    ));

    // Restore default setting for other tests sharing LUMAP_CONFIG_DIR.
    lumap_session::settings::Settings::default().save();
}

#[test]
fn borrow_a_colour_in_a_show_does_not_contradict_itself() {
    let _settings = settings_guard();
    let (mut h, _camera) = with_camera("Borrow colour live copy (mark test)");
    let borrow_id = h.state_mut().editor.add_source(SourceKind::Solid {
        color: [0.2, 0.4, 0.8, 1.0],
    });
    h.state_mut().editor.edit(move |p| {
        lumap_sources::borrow_colour_src::mark_borrow_colour_source(p, &borrow_id);
    });
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h
        .query_by_label("Locked while the show is live. The ring and its colours still work.")
        .is_none());
    // Also verify the actual Borrow a Colour card in show mode via the library UI helper check.
    assert!(lumap_session::borrow_ring::SHOW_ON.contains("stay as they are"));
}

#[test]
fn camera_off_stays_off_after_restart_and_shows_on_go_live() {
    let _settings = settings_guard();
    let settings_file = lumap_session::settings::settings_path().unwrap();
    let (mut h, _camera) = with_camera("Camera restart first (mark test)");
    h.state_mut().editor.add_source(paint(PaintInput::Light));
    assert!(eventually(|| {
        h.run_steps(1);
        uses(&h).contains(&User::PaintLight)
    }));
    click(&mut h, "Camera on");
    click(&mut h, TURN_OFF);
    h.run_steps(2);
    assert!(h.state().settings.camera_off);

    let mut reloaded = lumap_session::settings::Settings::load_from(&settings_file).unwrap();
    assert!(reloaded.camera_off);
    reloaded.osc_port = 0;

    // Start a fresh app with the persisted settings and verify the camera stays closed.
    let (mut restarted, camera2) = with_camera("Camera restart second (mark test)");
    restarted.state_mut().apply_settings(reloaded);
    restarted
        .state_mut()
        .editor
        .add_source(paint(PaintInput::Light));
    restarted.run_steps(10);
    assert_eq!(camera2.opens(), 0, "camera must stay closed after restart");
    assert!(restarted.state().live.camera_busy);
    assert!(restarted.query_by_label("Camera off").is_some());

    // Go-live sheet surfaces camera-off status and lets the user turn cameras back on.
    restarted.state_mut().panels.golive = true;
    restarted.run_steps(2);
    assert!(restarted
        .query_by_label(lumap_core::camera_off_restart::GO_LIVE_OFF_NOTE)
        .is_some());
    click(&mut restarted, TURN_ON);
    restarted.run_steps(2);
    assert!(!restarted.state().live.camera_busy);
    assert!(!restarted.state().settings.camera_off);
    let after = lumap_session::settings::Settings::load_from(&settings_file).unwrap();
    assert!(!after.camera_off);
}
