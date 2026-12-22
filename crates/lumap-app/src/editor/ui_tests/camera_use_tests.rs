//! The mark that says a camera is on: every feature that uses one is named in its list, and
//! one press there turns every camera off until it is turned on again.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::item;
use super::rig_menu_tests::camera_card_menu;
use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::camera_pill::{DOT, NOT_RECORDED, STAYS, TURN_OFF, TURN_ON};
use crate::editor::panels::steps::camera::MORE;
use crate::editor::panels::steps::rig_menus::HOLD;
use crate::editor::panels::Actions;
use crate::editor::scan::{leaning_scan, Kind};
use lumap_control::lab::LabRequest;
use lumap_core::project::{Brush, PaintInput, RoomEffect, RoomTuning, SourceKind};
use lumap_sources::camera_hub::User;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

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
    // seconds) before it is tried again, and the mark stays for that wait.
    camera.fail_for_good("the phone is locked");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera on").is_none()
    }));
}

/// [`with_camera`] for a show kept in `dir`, with the list under the mark open before a scan: the
/// scan's own sheet lies over the mark while it runs.
fn saved_with_list_open(name: &str, dir: &Path) -> Harness<'static, LumapApp> {
    let (mut h, _camera) = with_camera(name);
    let app = h.state_mut();
    app.editor.path = Some(dir.join("gala.lumap.toml"));
    app.live.camera_hold = Some(Instant::now() + std::time::Duration::from_mins(10));
    assert!(eventually(|| {
        h.run_steps(1);
        uses(&h).contains(&User::Kept)
    }));
    h.run_steps(1);
    click(&mut h, "Camera on");
    h
}

/// Starts a scan of `kind` on `left` and waits until the mark names it.
fn scan(h: &mut Harness<'static, LumapApp>, kind: Kind) {
    let started = h.state_mut().start_scan(kind, Some("left"), Instant::now());
    assert_eq!(started, Ok(()));
    assert!(eventually(|| {
        h.run_steps(1);
        uses(h).contains(&User::Scan)
    }));
    h.run_steps(2);
}

fn on_screen(h: &Harness<'static, LumapApp>, words: &str) -> usize {
    h.query_all_by_label(words).count()
}

#[test]
fn while_a_scan_runs_the_mark_says_what_it_keeps_and_where_and_not_that_nothing_is_kept() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_with_list_open("Camera of a scan that keeps photos (mark test)", dir.path());
    assert_eq!(on_screen(&h, NOT_RECORDED), 1);

    scan(&mut h, Kind::Full);
    let keeps = "The scan keeps a few photos of your room, in the folder gala.scan, beside the \
                 show's file.";
    assert_eq!(
        on_screen(&h, keeps),
        2,
        "in the list, and on the scan's sheet"
    );
    assert_eq!(on_screen(&h, NOT_RECORDED), 0);
    assert_eq!(on_screen(&h, STAYS), 1);

    // Stopped, it kept nothing.
    h.state_mut().cancel_scan();
    h.run_steps(2);
    assert_eq!(on_screen(&h, keeps), 0);
    assert_eq!(on_screen(&h, NOT_RECORDED), 1);
}

#[test]
fn a_scan_of_a_show_never_saved_says_its_photos_stay_in_a_temporary_folder() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_with_list_open("Camera of an unsaved show (mark test)", dir.path());
    h.state_mut().editor.path = None;
    scan(&mut h, Kind::Full);
    let keeps = "The scan keeps a few photos of your room, in a temporary folder for at least 30 \
                 days, also after you save the show.";
    assert_eq!(on_screen(&h, keeps), 2);

    // The photos of a walkaround spot are not on the disk before the show is.
    let scan = h.state_mut().scan.as_mut().unwrap();
    scan.for_spot("spot-1".into());
    h.run_steps(2);
    let keeps = "The scan keeps a few photos of your room, in memory until you save the show, and \
                 then beside its file.";
    assert_eq!(on_screen(&h, keeps), 2);
}

#[test]
fn a_scan_asked_to_keep_its_photos_says_so_before_it_takes_the_first() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_with_list_open("Camera of a scan that keeps all (mark test)", dir.path());
    let app = h.state_mut();
    app.panels.tapes.keep = true;
    let started = app.start_scan(Kind::Full, Some("left"), Instant::now());
    assert_eq!(started, Ok(()));
    assert_eq!(app.scan.as_ref().unwrap().photos_kept(), None);
    h.run_steps(2);
    let keeps = "The scan keeps every photo it takes of your room, in the folder gala.scan, \
                 beside the show's file.";
    assert_eq!(on_screen(&h, keeps), 2);
}

#[test]
fn after_a_scan_the_mark_says_where_its_photos_are_and_a_drift_check_keeps_none() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_with_list_open("Camera after a scan (mark test)", dir.path());
    let mut done = leaning_scan("left");
    done.folder = dir.path().join("gala.scan").join("left");
    std::fs::create_dir_all(&done.folder).unwrap();
    std::fs::write(done.folder.join("camera.png"), b"a photo").unwrap();
    let editor = &mut h.state_mut().editor;
    editor.project.outputs[0].scan = Some(done.folder.to_string_lossy().into());
    editor.scans.put(done);
    h.run_steps(2);
    let kept = "Photos of your room from scans are kept in the folder gala.scan, beside the \
                show's file.";
    assert_eq!(on_screen(&h, kept), 1);
    assert_eq!(on_screen(&h, NOT_RECORDED), 1, "nothing is, now");

    scan(&mut h, Kind::Drift);
    assert_eq!(on_screen(&h, NOT_RECORDED), 1);
    assert_eq!(h.query_all_by_label_contains("The scan keeps").count(), 0);
}

#[test]
fn a_program_that_keeps_the_cameras_pictures_is_named_and_not_called_nothing() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_with_list_open("Camera a program records (mark test)", dir.path());
    let app = h.state_mut();
    app.lab.core.dir = dir.path().to_path_buf();
    // The press on the mark was a person's, and a person comes first.
    app.lab.plugin_handle().lock().unwrap().person_at = None;
    let _answer = app.lab.submit(LabRequest::Record { seconds: 60.0 });
    let keeps = format!(
        "The lab keeps pictures from the camera on this computer, for a program or a proof \
         sheet, in {}.",
        dir.path().display()
    );
    assert!(eventually(|| {
        h.run_steps(1);
        on_screen(&h, &keeps) == 1
    }));
    assert_eq!(on_screen(&h, NOT_RECORDED), 0);
}

/// The names the switch had before it had one.
const OLD_NAMES: [&str; 4] = [
    "Camera busy",
    "Release",
    "Mark it busy for another app",
    "Release it back to lumap",
];

fn no_old_name(h: &Harness<'static, LumapApp>, at: &str) {
    for old in OLD_NAMES {
        assert_eq!(on_screen(h, old), 0, "{old:?} {at}");
    }
}

#[test]
fn the_switch_has_one_name_on_the_card_in_its_menu_and_on_the_note() {
    let _settings = settings_guard();
    let (mut h, _camera) = with_camera("Camera with one switch (mark test)");
    workspace(&mut h, "Rig");
    click(&mut h, MORE);
    assert_eq!(on_screen(&h, TURN_OFF), 1, "on the card");
    no_old_name(&h, "on the card");

    // The card's right-click menu has it too, and there it works the same.
    camera_card_menu(&mut h);
    assert!(h.query_by_label(HOLD).is_some(), "the menu did not open");
    assert_eq!(on_screen(&h, TURN_OFF), 2, "in the menu");
    no_old_name(&h, "in the menu");
    item(&mut h, TURN_OFF);
    assert!(h.state().live.camera_busy);
    settle(&mut h);
    assert!(h.query_by_label("The camera is off").is_some());
    assert_eq!(on_screen(&h, TURN_ON), 2, "on the card and on the note");
    assert_eq!(on_screen(&h, TURN_OFF), 0);
    no_old_name(&h, "while it is off");
    // Any of them turns it on again.
    item(&mut h, TURN_ON);
    settle(&mut h);
    assert!(!h.state().live.camera_busy);
    assert_eq!(on_screen(&h, TURN_ON), 0);
}

#[test]
fn what_needs_a_camera_that_is_off_says_so_in_words() {
    let _settings = settings_guard();
    let (mut h, _camera) = with_camera("Camera that is off (mark test)");
    h.state_mut().settings.prove_camera = false;
    h.state_mut().live.camera_busy = true;
    let actions = Actions {
        scan: Some((Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    let said = h.state().panels.error.clone().unwrap();
    assert!(said.contains(TURN_ON), "it names the switch: {said}");
    assert!(!said.contains(['{', '}', '"']), "{said}");
}
