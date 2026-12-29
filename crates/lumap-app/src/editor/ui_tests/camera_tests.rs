//! The camera through the real UI: it runs only while something on screen needs it, and neither
//! opening it, listing the cameras nor loading a show that uses one as content holds up a frame.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed, Slow, SlowList};
use crate::editor::camera::{CameraHub, CameraStatus};
use crate::editor::panels::scan::CAREFULLY;
use crate::editor::scan::{Care, Kind};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::cammap::CamKey;
use lumap_core::midimap::MidiMode;
use lumap_core::project::{demo_project, Source, SourceKind, Zone};
use lumap_sources::live_input::camera::{FakeCamera, FakeRig};
use std::sync::Arc;
use std::time::Instant;

/// The picture on the Show step's Camera card.
const PICTURE: &str = "Camera picture with zones";
/// A button at the top of the Show step's Control panel, to scroll back to.
const TOP: &str = "Start remote";
/// The height of the short window below.
const SHORT: f32 = 420.0;

/// A camera for one test. Running cameras are shared by name across the whole process, so
/// each test names its own.
fn camera(name: &str) -> Arc<FakeCamera> {
    Arc::new(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]))
}

/// The editor on Show with `camera`, in a window too short for the whole Control panel: its
/// Camera card starts below the fold, the way it does on a laptop.
fn show_step(camera: &Arc<FakeCamera>) -> Harness<'static, LumapApp> {
    let mut app = app(Editor::new(demo_project(), None));
    app.camera = listed(CameraHub::new(Arc::clone(camera) as Arc<_>));
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, SHORT))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    h
}

/// Scrolls the Control panel back to its top, taking the Camera card out of view.
fn scroll_away(h: &mut Harness<'static, LumapApp>) {
    h.get_by_label(TOP).scroll_to_me();
    h.run_steps(6);
    assert!(
        h.get_by_label(PICTURE).rect().top() > SHORT,
        "still in view"
    );
}

#[test]
fn the_show_step_leaves_the_camera_off_until_its_picture_is_in_view() {
    let _settings = settings_guard();
    let camera = camera("Camera of the show (ui test)");
    let mut h = show_step(&camera);
    // The Camera card is laid out, below the fold. Nothing can see its picture, the show has
    // no zones and nothing mapped to the camera: however long the step stays open, nothing
    // asks for the camera.
    assert!(h.get_by_label(PICTURE).rect().top() > SHORT, "in view");
    h.run_steps(10);
    assert_eq!(camera.opens(), 0, "an unseen card turned the camera on");
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert!(h.state().vision.is_none());

    // Scrolled into view, the picture asks for the camera, which starts a few frames later.
    h.get_by_label(PICTURE).scroll_to_me();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.camera_frame.is_some()
    }));
    assert!(h.get_by_label(PICTURE).rect().top() < SHORT);
    assert!(matches!(h.state().camera.status(), CameraStatus::On { .. }));
    assert_eq!(camera.opens(), 1);

    // Scrolled away again, the camera goes off, and stays off.
    scroll_away(&mut h);
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert!(h.state().panels.camera_frame.is_none());
    // The worker may still hold the stream briefly after the UI releases it.
    assert!(
        eventually(|| camera.advance() == 0),
        "the camera was left running"
    );
    h.run_steps(10);
    assert_eq!(camera.opens(), 1);
}

#[test]
fn zones_are_watched_while_their_meters_are_in_view_or_they_drive_something() {
    let _settings = settings_guard();
    let camera = camera("Camera with a zone (ui test)");
    let mut h = show_step(&camera);
    // A zone nothing is mapped to: only its meter could want the camera, and the meter is
    // below the fold with the rest of the card.
    let door = Zone::rect("door", Vec2::new(0.1, 0.1), Vec2::new(0.5, 0.5));
    h.state_mut().editor.project.camera.zones.push(door);
    h.run_steps(10);
    assert!(h.state().vision.is_none());
    assert_eq!(camera.opens(), 0, "an unseen meter turned the camera on");

    // In view, the zone is watched so its meter moves.
    h.get_by_label("Delete zone door").scroll_to_me();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().vision.is_some()
    }));
    assert!(h.query_by_label("Watching").is_some(), "the card's pill");

    // Out of view again, nothing watches and the camera goes off.
    scroll_away(&mut h);
    assert!(h.state().vision.is_none());
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    // The worker may still hold the stream briefly after the UI releases it.
    assert!(
        eventually(|| camera.advance() == 0),
        "the camera was left running"
    );

    // A zone that drives something is the show's business: it is watched wherever the panel
    // is scrolled to, and on every step.
    let key = CamKey::Zone {
        zone: "door".into(),
    };
    let map = &mut h.state_mut().editor.project.camera.map;
    map.learn(key, "/show/blackout", MidiMode::Switch);
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().vision.is_some()
    }));
    design_surfaces(&mut h);
    h.run_steps(5);
    assert!(h.state().vision.is_some());

    // With the mapping gone only a meter could want it, and Map shows no meters.
    h.state_mut().editor.project.camera.map.mappings.clear();
    h.run_steps(3);
    assert!(h.state().vision.is_none());
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
}

#[test]
fn looking_through_a_camera_that_is_slow_to_open_keeps_the_editor_drawing() {
    let _settings = settings_guard();
    let name = "Slow phone to look through (ui test)";
    let (slow, open, hub) = Slow::hub(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = hub;
    workspace(&mut h, "Rig");
    click(&mut h, "Look through it");
    // The camera is opening, and will be for as long as this test holds it. Every one of
    // these frames is drawn all the same, and says what is going on.
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 1
    }));
    h.run_steps(5);
    assert!(h.query_by_label("Starting the camera…").is_some());
    assert!(h.query_by_label("starting").is_some(), "the card's pill");
    assert_eq!(h.state().camera.status(), CameraStatus::Starting);
    assert!(h.query_by_label("Camera picture").is_none());

    // It opens: the picture is there without anyone asking again.
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera picture").is_some()
    }));
    assert!(h.query_by_label("Starting the camera…").is_none());
    // The pill is drawn above the picture, so it reads the camera a frame behind it.
    h.run_steps(2);
    assert!(h.query_by_label("on").is_some(), "the card's pill");

    // Closing the preview turns the camera off.
    click(&mut h, "Stop looking");
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert_eq!(slow.inner.advance(), 0, "the camera was left running");
}

#[test]
fn a_scan_started_before_its_camera_is_ready_waits_for_it() {
    let _settings = settings_guard();
    let name = "Slow phone to scan with (ui test)";
    let (slow, open, hub) = Slow::hub(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    h.state_mut().camera = hub;
    h.state_mut()
        .start_scan(Kind::Full, Some("left"), Instant::now())
        .unwrap();
    // The scan is up and waiting; it used to stop on its first frame, the camera not being
    // "available" yet.
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 1
    }));
    h.run_steps(5);
    assert!(h.query_by_label("Scanning the room").is_some());
    assert!(h
        .query_by_label("Starting the camera. The scan begins as soon as its picture arrives.")
        .is_some());
    assert!(h.state().editor.scan_pattern.is_none());

    // The camera opens and the scan gets going.
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state()
            .scan_session()
            .is_some_and(|s| !s.camera_starting())
    }));
    assert!(h
        .query_by_label("Starting the camera. The scan begins as soon as its picture arrives.")
        .is_none());
    assert!(h.state().scan_session().is_some_and(|s| !s.finished()));
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
    assert!(h.state().scan_session().is_none());
}

#[test]
fn a_careful_scan_is_chosen_beside_scan_the_room_and_goes_with_the_next_scan() {
    let _settings = settings_guard();
    let camera = camera("Camera for a careful scan (ui test)");
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&camera) as Arc<_>));
    workspace(&mut h, "Rig");
    assert!(h.query_by_label("Scan the room").is_some());
    assert!(!h.state().panels.scan_careful, "off until chosen");
    click(&mut h, CAREFULLY);
    assert!(h.state().panels.scan_careful);

    // The next scan is careful whatever the room.
    let scan = |h: &mut Harness<'static, LumapApp>| {
        let actions = crate::editor::panels::Actions {
            scan: Some((Kind::Full, Some("left".into()))),
            ..Default::default()
        };
        h.state_mut().run_scan_action(&actions, Instant::now());
        h.run_steps(2);
        h.state()
            .scan_session()
            .map(lumap_session::scan::ScanSession::care)
    };
    assert_eq!(scan(&mut h), Some(Care::Always));
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");

    // Unticked, a scan judges the room by itself.
    click(&mut h, CAREFULLY);
    assert!(!h.state().panels.scan_careful);
    assert_eq!(scan(&mut h), Some(Care::Auto));
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
    assert!(h.state().scan_session().is_none());
}

/// The colour of the camera used as content below, and of the black shown before it arrives.
const CONTENT: [u8; 4] = [200, 40, 40, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// What the content panel says under camera content whose camera has not answered yet.
const STARTING: &str = "Starting the camera. It is black until its picture arrives.";

/// The colour camera content `id` shows now.
fn shown(h: &Harness<'static, LumapApp>, id: &str) -> Option<[u8; 4]> {
    h.state().editor.sources.frame(id).map(|f| f.pixel(0, 0))
}

#[test]
fn loading_a_show_with_a_slow_camera_as_content_keeps_the_editor_drawing() {
    let _settings = settings_guard();
    let name = "Slow phone as content (ui test)";
    let (slow, open) = Slow::new(FakeCamera::solid(name, 64, 36, CONTENT));
    // A show on disk with that camera on one of its surfaces.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("camera.lumap.toml");
    let mut show = demo_project();
    show.sources.push(Source {
        id: "phone".into(),
        kind: SourceKind::Camera {
            device: name.into(),
        },
    });
    show.surfaces[0].source = "phone".into();
    show.save(&path).unwrap();

    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.cameras = Arc::clone(&slow) as Arc<_>;
    // The show opens at once, though its camera has not: were the camera opened where the show
    // is loaded, this call would never return (nothing has let the camera through yet).
    h.state_mut().perform(Pending::Open(path.clone()));
    assert_eq!(h.state().editor.path.as_deref(), Some(path.as_path()));
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 1
    }));
    // The camera is opening, and will be for as long as this test holds it. Every one of these
    // frames is drawn all the same: the content is black (not the magenta of something
    // missing), nothing is reported as failed, and its panel says what is going on.
    h.run_steps(10);
    assert_eq!(shown(&h, "phone"), Some(BLACK));
    assert!(!h.state().editor.status.contains("failed to open"));
    h.state_mut().editor.selection = Selection::Source("phone".into());
    design_library(&mut h);
    assert!(h.query_by_label("Content phone").is_some());
    assert!(h.query_by_label(STARTING).is_some());
    assert_eq!(slow.entered(), 1, "one attempt, however many frames");

    // The camera answers: its picture is on the surface without anyone asking again.
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        shown(&h, "phone") == Some(CONTENT)
    }));
    h.run_steps(2);
    assert!(h.query_by_label(STARTING).is_none());

    // Other content is added and every source is opened again: the camera that is running
    // stays as it is, and its content never goes back to black.
    h.state_mut()
        .editor
        .add_source(SourceKind::Solid { color: [1.0; 4] });
    assert_eq!(shown(&h, "phone"), Some(CONTENT));
    h.run_steps(5);
    assert_eq!(shown(&h, "phone"), Some(CONTENT));
    assert_eq!(slow.entered(), 1, "the camera was opened again");
}

#[test]
fn camera_content_whose_camera_goes_away_says_so_and_keeps_the_editor_drawing() {
    let _settings = settings_guard();
    let name = "Phone as content that is not there (ui test)";
    // The cameras the show can reach do not include the one its content names: a phone that is
    // off the network.
    let cameras = Arc::new(FakeCamera::solid(
        "Another camera (ui test)",
        64,
        36,
        CONTENT,
    ));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.cameras = Arc::clone(&cameras) as Arc<_>;
    let id = h.state_mut().editor.add_source(SourceKind::Camera {
        device: name.into(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    design_library(&mut h);
    // The attempt fails on its own thread; the panel says why and that lumap keeps trying, and
    // the content is black rather than missing.
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("The camera is not sending pictures.")
            .is_some()
    }));
    assert!(h
        .query_by_label(
            "lumap keeps trying: the picture comes back by itself when the camera does."
        )
        .is_some());
    assert_eq!(shown(&h, &id), Some(BLACK));
    assert!(!h.state().editor.status.contains("failed to open"));
    assert_eq!(cameras.opens(), 0);
}

#[test]
fn the_camera_card_says_it_is_looking_until_the_cameras_are_listed() {
    let _settings = settings_guard();
    let name = "Camera slow to be listed (ui test)";
    let (system, list, hub) = SlowList::hub(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = hub;
    workspace(&mut h, "Rig");
    // The list is being fetched, and will be for as long as this test holds it. Every one of
    // these frames is drawn all the same, and the card says what is going on instead of
    // "No camera found".
    assert!(eventually(|| {
        h.run_steps(1);
        system.entered() == 1
    }));
    h.run_steps(10);
    assert!(h.query_by_label("Looking for cameras…").is_some());
    assert!(h.query_by_label("Look for cameras again").is_none());
    assert!(h.query_by_label("Look through it").is_none());
    assert_eq!(system.entered(), 1, "listed once, however many frames");

    // The list arrives: the card offers the camera without anyone asking again.
    list.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Look through it").is_some()
    }));
    assert!(h.query_by_label("Looking for cameras…").is_none());
    assert!(h.query_by_label("Scan the room").is_some());

    // Refresh lists them again: the camera stays on offer while the new list is fetched.
    click(&mut h, "Refresh");
    assert!(eventually(|| {
        h.run_steps(1);
        system.entered() == 2
    }));
    h.run_steps(5);
    assert!(h.query_by_label("Looking for cameras…").is_some());
    assert!(h.query_by_label("Look through it").is_some());
    list.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Looking for cameras…").is_none()
    }));
    assert!(h.query_by_label("Look through it").is_some());
}

#[test]
fn camera_content_shows_the_camera_chosen_in_setup_and_follows_the_choice() {
    let _settings = settings_guard();
    // A laptop with its own webcam, which the system lists first, and a phone.
    let (webcam, phone) = ("Laptop webcam (ui test)", "Phone chosen in Setup (ui test)");
    let seen_by_webcam = [10, 0, 0, 255];
    let rig = Arc::new(FakeRig::new(vec![
        FakeCamera::solid(webcam, 64, 36, seen_by_webcam),
        FakeCamera::solid(phone, 64, 36, CONTENT),
    ]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
    // The show's camera is the phone, as chosen on Setup's Camera card, and the Camera tile's
    // content names no camera: it shows the phone, not the first camera the system lists.
    let choose = |h: &mut Harness<'static, LumapApp>, name: &str| {
        let name = name.to_string();
        h.state_mut().editor.edit(move |p| p.camera.device = name);
        h.state_mut().editor.commit();
    };
    choose(&mut h, phone);
    let id = h.state_mut().editor.add_source(SourceKind::Camera {
        device: String::new(),
    });
    h.state_mut().editor.commit();
    assert!(eventually(|| {
        h.run_steps(1);
        shown(&h, &id) == Some(CONTENT)
    }));
    assert_eq!(
        rig.camera(0).opens(),
        0,
        "the first camera listed was opened"
    );
    // Another camera is chosen: the content follows within a few frames, with nothing
    // reopened by hand, and goes back when the choice is undone.
    choose(&mut h, webcam);
    assert!(eventually(|| {
        h.run_steps(1);
        shown(&h, &id) == Some(seen_by_webcam)
    }));
    assert!(h.state_mut().editor.undo());
    assert!(eventually(|| {
        h.run_steps(1);
        shown(&h, &id) == Some(CONTENT)
    }));
    assert_eq!(h.state().editor.project.camera.device, phone);
}

#[test]
fn add_rename_and_change_role_in_cameras_card() {
    let _settings = settings_guard();
    let rig = Arc::new(FakeRig::new(vec![
        FakeCamera::solid("Main Cam (ui test)", 64, 36, CONTENT),
        FakeCamera::solid("Side Cam (ui test)", 64, 36, CONTENT),
    ]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
    workspace(&mut h, "Rig");
    h.run_steps(2);

    click(&mut h, "+ Add camera");
    h.run_steps(1);
    click(&mut h, "Save camera");
    h.run_steps(1);
    assert_eq!(h.state().editor.project.camera.views.len(), 1);
    assert_eq!(
        h.state().editor.project.camera.views[0].role,
        lumap_core::project::CameraRole::SecondView
    );

    let first_name = h.state().editor.project.camera.views[0].name.clone();
    let first_id = h.state().editor.project.camera.views[0].id.clone();
    click(&mut h, &format!("Rename {first_name}"));
    h.run_steps(1);
    if let Some((_, draft)) = &mut h.state_mut().panels.cameras_ui.renaming {
        *draft = "Sofa Seat".into();
    }
    click(&mut h, "Save name");
    h.run_steps(1);
    assert_eq!(h.state().editor.project.camera.views[0].name, "Sofa Seat");

    click(&mut h, &format!("Remove {first_id}"));
    h.run_steps(1);
    assert!(h.state().editor.project.camera.views.is_empty());
}

#[test]
fn optical_scan_active_warm_grace_studio_modal_and_quick_snow() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(!h.state().optical_scan_active());

    // 1. optical_scan_active() covers scan_pattern, beacon, and align checks.
    h.state_mut().editor.scan_pattern = Some((
        "left".into(),
        Arc::new(lumap_sources::Frame::solid(8, 8, [255, 255, 255, 255])),
    ));
    assert!(h.state().optical_scan_active());
    h.state_mut().editor.scan_pattern = None;
    assert!(!h.state().optical_scan_active());

    // 2. 15s warm-camera grace window stays distinct from explicit camera_hold.
    let now = Instant::now();
    h.state_mut().touch_camera_warm(now);
    assert!(h.state().live.camera_warm_until.is_some());
    assert!(h.state().live.camera_hold.is_none());
    h.state_mut()
        .keep_camera_held(now + std::time::Duration::from_secs(5));
    assert!(h.state().live.camera_warm_until.is_some());
    h.state_mut()
        .keep_camera_held(now + std::time::Duration::from_secs(16));
    assert!(h.state().live.camera_warm_until.is_none());

    // 3. Calibration Studio opens from Rig on its checklist, switches tabs, closes on Esc.
    let scan = crate::editor::scan::ScanData::build(
        "left",
        dir.path().join("scan-left"),
        "Test camera",
        lumap_vision::correspondence::Correspondence {
            cam_w: 16,
            cam_h: 9,
            proj_w: 1920,
            proj_h: 1080,
            proj: vec![[0.0, 0.0]; 16 * 9],
            confidence: vec![200; 16 * 9],
            band: Vec::new(),
        },
        lumap_vision::Gray {
            width: 16,
            height: 9,
            data: vec![200; 16 * 9],
        },
        lumap_vision::Gray {
            width: 16,
            height: 9,
            data: vec![20; 16 * 9],
        },
        &lumap_vision::Rgba::new(16, 9),
        &lumap_vision::graycode::ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 180.0,
            bits_x: 11,
            bits_y: 11,
        },
    );
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    workspace(&mut h, "Rig");
    // With a scan, the camera card's one entry opens straight on the checklist.
    click(
        &mut h,
        crate::editor::panels::steps::camera::CHECK_AND_FINE_TUNE,
    );
    assert!(h.state().panels.scan_sheet);
    assert!(h.query_by_label("Sharpen unsure spots").is_some());
    assert!(h.query_by_label("Check glare").is_some());
    click(&mut h, "Quick Scan");
    assert!(h.query_by_label("Start Quick Scan").is_some());
    click(&mut h, crate::editor::panels::scan::studio::CHECKLIST);
    assert!(h.query_by_label("Sharpen unsure spots").is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.scan_sheet);

    // 4. Deduplicated surface inspector has only one Look closer / no Scan closer duplicate.
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    assert_eq!(h.get_all_by_label("Look closer").count(), 1);
    assert!(h.query_by_label("Scan closer").is_none());

    // 5. quick_room_effect opens an unplaced floating projector window immediately.
    h.state_mut().editor.edit(|p| {
        for o in &mut p.outputs {
            o.placement = None;
        }
    });
    h.state_mut().editor.open_outputs.clear();
    let actions = crate::editor::panels::Actions {
        quick_room_effect: Some(lumap_core::project::RoomEffect::Snow),
        ..Default::default()
    };
    let ctx = h.ctx.clone();
    h.state_mut().run_actions(actions, &ctx);
    assert!(!h.state().editor.open_outputs.is_empty());
}

#[test]
fn the_camera_card_has_one_way_into_the_checks_and_one_locate_row() {
    use crate::editor::panels::scan::StudioTab;
    use crate::editor::panels::steps::camera::CHECK_AND_FINE_TUNE;
    use crate::editor::panels::steps::locate_ui::{Status, CONTROLLER_OFF, LOCATE};
    use egui_kittest::kittest::NodeT;
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(h.query_by_label("Scan the room").is_some());
    for gone in [
        "Calibration Studio",
        "Check projector drift",
        "Verify & Refine\u{2026}",
    ] {
        assert!(
            h.query_by_label(gone).is_none(),
            "{gone} is folded into {CHECK_AND_FINE_TUNE}"
        );
    }
    // No controller and no location: the card says nothing about one.
    assert!(h.query_by_label(LOCATE).is_none());

    // Nothing scanned yet: the one entry opens on the camera check and the scan.
    click(&mut h, CHECK_AND_FINE_TUNE);
    assert!(h.state().panels.scan_sheet);
    assert_eq!(h.state().panels.scan_ui.tab, StudioTab::QuickScan);
    assert!(h.query_by_label("Start Quick Scan").is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.scan_sheet);

    // A controller turns on: the row says it is not located yet, and the button is live.
    h.state_mut().editor.game.gamepad_state.connected = true;
    settle(&mut h);
    assert!(h.query_by_label(Status::NotLocated.label()).is_some());
    assert!(!h.get_by_label(LOCATE).accesskit_node().is_disabled());

    // Off again, with a place found earlier: the row says where, and why it cannot look again.
    h.state_mut().editor.game.gamepad_state.connected = false;
    h.state_mut().editor.project.game.controller_location =
        Some(lumap_core::haptics::ControllerLocation {
            camera_pos: [0.5, 0.5],
            projector: Some("left".into()),
            projector_pos: Some([0.5, 0.5]),
            stage_pos: [0.25, 0.5],
            surface_id: None,
            confidence: 0.9,
            by_hand: false,
        });
    settle(&mut h);
    assert!(h.query_by_label(Status::Located.label()).is_some());
    assert!(h
        .query_by_label("Controller located in projector left's light (25%, 50%)")
        .is_some());
    assert!(h.get_by_label(LOCATE).accesskit_node().is_disabled());
    assert!(h.query_by_label(CONTROLLER_OFF).is_none());
    h.get_by_label(LOCATE).scroll_to_me();
    h.run_steps(6);
    h.get_by_label(LOCATE).hover();
    h.run_steps(6);
    assert!(
        h.query_all_by_label(CONTROLLER_OFF).count() >= 1,
        "a greyed-out Locate controller says the controller is off"
    );
}

#[test]
fn a_zones_menu_test_fires_it_and_renames_it_with_its_ties() {
    use super::context_menu_tests::{item, right_click_at};
    use crate::editor::panels::steps::control_menus::{
        NEW_ZONE_NAME, PUT_BACK, RENAME_ZONE, TEST_FIRE,
    };
    let _settings = settings_guard();
    let camera = camera("Camera for the zone menu (ui test)");
    let mut h = show_step(&camera);
    let door = Zone::rect("door", Vec2::new(0.1, 0.1), Vec2::new(0.5, 0.5));
    h.state_mut().editor.project.camera.zones.push(door);
    let key = CamKey::Zone {
        zone: "door".into(),
    };
    let map = &mut h.state_mut().editor.project.camera.map;
    map.learn(key, "/show/blackout", MidiMode::Switch);
    h.run_steps(3);
    // The camera's picture above the zone list arrives a few frames late and pushes the list
    // down, so a right-click can land where the name was: try again until the menu is up.
    let open = |h: &mut Harness<'static, LumapApp>, name: &str| {
        for _ in 0..4 {
            h.get_by_label(&format!("Delete zone {name}"))
                .scroll_to_me();
            h.run_steps(20);
            // The name sits at the panel's left edge, where the panel's resize handle takes the
            // pointer: press on the name's right end, clear of it.
            let r = h.get_by_role_and_label(Role::Label, name).rect();
            let at = egui::pos2(r.max.x - 3.0, r.center().y);
            right_click_at(h, at);
            if h.query_by_label(TEST_FIRE).is_some() {
                return;
            }
            h.key_press(Key::Escape);
            h.run_steps(3);
        }
        let delete = format!("Delete zone {name}");
        panic!(
            "no menu on {name}: {}",
            whereabouts(h, &[name, delete.as_str(), "Camera picture with zones"])
        );
    };

    open(&mut h, "door");
    item(&mut h, TEST_FIRE);
    assert!(
        h.state().editor.project.blackout,
        "what is learned for the zone fired"
    );
    open(&mut h, "door");
    item(&mut h, PUT_BACK);
    assert!(!h.state().editor.project.blackout);

    open(&mut h, "door");
    let field = h.get_by_role_and_label(Role::TextInput, NEW_ZONE_NAME);
    field.focus();
    field.type_text("front door");
    settle(&mut h);
    item(&mut h, RENAME_ZONE);
    let project = &h.state().editor.project;
    assert_eq!(project.camera.zones.last().unwrap().id, "front-door");
    assert_eq!(
        project.camera.map.mappings[0].key,
        CamKey::Zone {
            zone: "front-door".into()
        },
        "its camera tie follows the new name"
    );
}

#[test]
fn the_camera_row_keeps_its_label_on_one_line_on_a_laptop() {
    let _settings = settings_guard();
    let name = "A phone whose name is far too long for the card it is in (ui test)";
    let camera = FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]);
    // 1920x1080 at 125 %.
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1536.0, 864.0))
        .with_pixels_per_point(1.25)
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.state_mut().camera = listed(CameraHub::new(Arc::new(camera)));
    workspace(&mut h, "Rig");
    h.run_steps(3);
    let combo = h.get_by_role_and_label(Role::ComboBox, "Camera").rect();
    assert!(combo.width() >= 90.0, "{combo:?}");
    let refresh = h.get_by_label("Refresh").rect();
    for label in ["Camera", "as the camera sends it"] {
        let nodes: Vec<egui::Rect> = h
            .query_all(
                egui_kittest::kittest::by()
                    .label(label)
                    .role(Role::Label)
                    .include_labels(),
            )
            .map(|n| n.rect())
            .collect();
        assert!(!nodes.is_empty(), "no label {label:?}");
        for rect in nodes {
            // One line: no taller than a button, and wider than a letter.
            assert!(rect.height() < 30.0, "{label:?} wraps: {rect:?}");
            assert!(rect.width() > 30.0, "{label:?} is squeezed: {rect:?}");
        }
    }
    assert!(refresh.height() < 30.0, "{refresh:?}");
}

#[test]
fn look_through_it_shows_the_picture_under_its_button_and_on_screen() {
    let _settings = settings_guard();
    let camera = camera("Phone to look through (ui test)");
    // A window so short that the Camera card, at the bottom of the panel, never fits.
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, SHORT))
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.state_mut().camera = listed(CameraHub::new(camera as Arc<_>));
    workspace(&mut h, "Rig");
    click(&mut h, "Look through it");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera picture").is_some()
    }));
    // The panel scrolls to it.
    h.run_steps(30);
    let button = h.get_by_label("Stop looking").rect();
    let picture = h.get_by_label("Camera picture").rect();
    assert!(picture.top() >= button.bottom(), "{button:?} {picture:?}");
    assert!(
        picture.top() - button.bottom() < 40.0,
        "something stands between them: {button:?} {picture:?}"
    );
    assert!(
        picture.top() >= 0.0 && picture.bottom() <= SHORT,
        "off the screen: {picture:?}"
    );
}

#[test]
fn wifi_cam_shows_protocol_and_redacted_url_without_battery_pull_copy() {
    use lumap_core::project::{CameraKind, CameraRole, CameraSlot, WifiCamProtocol};
    let _settings = settings_guard();
    let mut ed = Editor::new(demo_project(), None);
    ed.project.camera.views.push(CameraSlot {
        id: "bodycam".into(),
        name: "ZC Bodycam".into(),
        kind: CameraKind::WifiCam {
            url: "rtsp://admin:hunter2@192.168.169.1:5000/live".into(),
            protocol: WifiCamProtocol::ViidureRtsp,
            adapter: Some("Wi-Fi 2".into()),
            wakeup_url: Some("http://192.168.169.1/app/getmediainfo".into()),
            username: Some("admin".into()),
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    // As if typed here: nothing is asked about it.
    let kind = ed.project.camera.views[0].kind.clone();
    ed.camera_typed_here(&kind);
    let mut h = harness(ed);
    workspace(&mut h, "Rig");
    h.run_steps(3);

    assert!(h.query_by_label("ZC Bodycam").is_some());
    assert!(h.query_by_label("Wi-Fi camera - Viidure RTSP").is_some());
    assert!(h
        .query_by_label("rtsp://admin:***@192.168.169.1:5000/live")
        .is_some());
    assert!(h.query_by_label("(via Wi-Fi 2)").is_some());
    assert!(h.query_by_label("Edit or re-test ZC Bodycam").is_some());

    // Must never show Generalplus-only copy on a WifiCam.
    assert!(h.query_by_label_contains("battery").is_none());
    assert!(h.query_by_label_contains("one picture").is_none());
    assert!(h.query_by_label("Exposure of bodycam").is_none());
}

#[test]
#[allow(clippy::too_many_lines)]
fn night_vision_badge_hints_and_borrow_colour_notice() {
    use lumap_core::project::{CameraKind, CameraRole, CameraSlot, NightVisionMode};
    use lumap_sources::camera_hub::health::{
        clear_ir_night_vision, ir_night_vision, set_ir_night_vision, NIGHT_VISION_BADGE,
        NIGHT_VISION_BORROW_COLOUR_NOTICE, NIGHT_VISION_DARK_JOB_HINT, NIGHT_VISION_SCAN_HINT,
    };

    struct IrGuard<'a>(&'a [&'a str]);
    impl Drop for IrGuard<'_> {
        fn drop(&mut self) {
            for key in self.0 {
                clear_ir_night_vision(key);
            }
        }
    }

    let _settings = settings_guard();
    let main_key = "IR Main Cam (ui test)";
    let slot_key = "IR Slot Cam (ui test)";
    let _ir = IrGuard(&[main_key, slot_key]);
    set_ir_night_vision(main_key, true);
    set_ir_night_vision(slot_key, true);

    let rig = Arc::new(FakeRig::new(vec![
        FakeCamera::solid(main_key, 64, 36, [120, 120, 120, 255]),
        FakeCamera::solid(slot_key, 64, 36, [120, 120, 120, 255]),
    ]));
    let mut ed = Editor::new(demo_project(), None);
    ed.project.camera.device = main_key.into();
    ed.project.camera.views.push(CameraSlot {
        id: "night-side".into(),
        name: "Night Side".into(),
        kind: CameraKind::Device {
            device: slot_key.into(),
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: NightVisionMode::default(),
    });
    let output = ed.project.surfaces[0].output.clone();
    ed.open_outputs = vec![output];
    let mut h = harness(ed);
    tool_tests::windows_apart(&h.ctx);
    h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));

    workspace(&mut h, "Rig");
    h.run_steps(3);
    let badge_count = h.query_all_by_label(NIGHT_VISION_BADGE).count();
    assert!(
        badge_count >= 1,
        "expected Night vision badge (got {badge_count}): {}",
        whereabouts(
            &h,
            &[
                NIGHT_VISION_BADGE,
                "Night Side",
                "Camera",
                "Scan the room",
                NIGHT_VISION_DARK_JOB_HINT,
                NIGHT_VISION_SCAN_HINT,
            ]
        )
    );
    assert!(
        h.query_by_label(NIGHT_VISION_DARK_JOB_HINT).is_some(),
        "missing dark job hint: {}",
        whereabouts(&h, &[NIGHT_VISION_DARK_JOB_HINT, "Night Side"])
    );
    assert!(
        h.query_by_label(NIGHT_VISION_SCAN_HINT).is_some(),
        "missing scan hint: {}",
        whereabouts(&h, &[NIGHT_VISION_SCAN_HINT, "Scan the room"])
    );

    // Dismissing the scan hint with Got it hides it until IR toggles off and back on.
    click(&mut h, "Got it");
    settle(&mut h);
    assert!(h.query_by_label(NIGHT_VISION_SCAN_HINT).is_none());

    clear_ir_night_vision(main_key);
    settle(&mut h);
    set_ir_night_vision(main_key, true);
    settle(&mut h);
    assert!(h.query_by_label(NIGHT_VISION_SCAN_HINT).is_some());

    // Switching Night vision On -> Find out by itself clears the forced badge/health state.
    let pick = |h: &mut Harness<'static, LumapApp>, mode: NightVisionMode| {
        click(h, "Night vision for night-side");
        let p = h
            .query_all_by_label(mode.label())
            .last()
            .unwrap()
            .rect()
            .center();
        click_at(h, p);
    };
    pick(&mut h, NightVisionMode::On);
    assert!(ir_night_vision(slot_key));
    let badges_on = h.query_all_by_label(NIGHT_VISION_BADGE).count();
    assert!(badges_on >= 2, "expected forced slot badge while On");
    pick(&mut h, NightVisionMode::Auto);
    assert!(!ir_night_vision(slot_key));
    let slot_mode = h
        .state()
        .editor
        .project
        .camera
        .views
        .iter()
        .find(|v| v.id == "night-side");
    assert_eq!(slot_mode.unwrap().night_vision, NightVisionMode::Auto);
    assert!(h.query_all_by_label(NIGHT_VISION_BADGE).count() < badges_on);

    // Borrow a Colour card warns when the main camera is in Night vision.
    design_library(&mut h);
    click(&mut h, "Borrow a Colour");
    settle(&mut h);
    assert!(h
        .query_by_label(NIGHT_VISION_BORROW_COLOUR_NOTICE)
        .is_some());

    clear_ir_night_vision(main_key);
    settle(&mut h);
    assert!(h
        .query_by_label(NIGHT_VISION_BORROW_COLOUR_NOTICE)
        .is_none());
}
