//! The close-up checks with a camera that answers at once: after a scan they read the glossy
//! box and the hole, merge both and give the scan's answer out; they can be skipped, turned
//! off, asked for by hand, and never run during a show.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::scan::{Kind, ScanSession};
use lumap_core::camview::CameraView;
use lumap_core::geom::Vec2;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};
use std::sync::Arc;

/// The camera, 80 by 48, sees projector pixel `(4 x + 2, 4 y + 2)` of a 320 by 192 projector
/// at its pixel `(x, y)`.
const CW: u32 = 80;
const CH: u32 = 48;
const PW: u32 = 320;
const PH: u32 = 192;

/// A glossy white box: clipped under white, read only coarsely.
fn glossy(x: u32, y: u32) -> bool {
    (16..32).contains(&x) && (16..32).contains(&y)
}

/// A hole the scan never read.
fn hole(x: u32, y: u32) -> bool {
    (50..64).contains(&x) && (18..32).contains(&y)
}

/// A scan of projector `left` with the glossy box and the hole, saved in `dir`.
fn scan(dir: &std::path::Path) -> ScanData {
    let n = (CW * CH) as usize;
    let mut corr = Correspondence {
        cam_w: CW,
        cam_h: CH,
        proj_w: PW,
        proj_h: PH,
        proj: vec![[f32::NAN; 2]; n],
        confidence: vec![0; n],
        band: Vec::new(),
    };
    for y in 0..CH {
        for x in 0..CW {
            if hole(x, y) {
                continue;
            }
            let i = (y * CW + x) as usize;
            corr.proj[i] = [(4 * x + 2) as f32, (4 * y + 2) as f32];
            corr.confidence[i] = 140;
            if glossy(x, y) {
                corr.set_band(i, 3);
            }
        }
    }
    let white = Gray::from_fn(CW, CH, |x, y| if glossy(x, y) { 255 } else { 150 });
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    let color = Rgba::from_gray(&white);
    let data = ScanData::build(
        "left",
        dir.join("left"),
        "Test camera",
        corr,
        white,
        black,
        &color,
        &lumap_vision::graycode::ScanStats::default(),
    );
    data.save(&color).unwrap();
    data
}

/// A camera that sees the projector's picture as it is, on a room lit to 10.
fn camera() -> Shoot {
    Arc::new(|picture: &Gray| {
        Gray::from_fn(CW, CH, |x, y| {
            picture.get(4 * x + 2, 4 * y + 2).saturating_add(10)
        })
    })
}

/// The demo show with projector `left` made 320 by 192 and scanned (in `dir`), a surface
/// "white-box" over the glossy box, and the camera that answers at once.
fn app(dir: &std::path::Path) -> LumapApp {
    let mut editor = Editor::new(lumap_core::project::demo_project(), None);
    let data = scan(dir);
    let left = editor.project.output_mut("left").unwrap();
    (left.width, left.height) = (PW, PH);
    left.scan = Some(data.folder.to_string_lossy().into_owned());
    let mut surface = editor.project.surfaces_for_output("left")[0].clone();
    surface.id = "white-box".into();
    let (x0, y0, x1, y1) = (66.0 / 320.0, 66.0 / 192.0, 130.0 / 320.0, 130.0 / 192.0);
    surface.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
    });
    surface.masks.clear();
    editor.project.surfaces.push(surface);
    editor.scans.put(data);
    let mut app = crate::editor::ui_tests::app(editor);
    app.settings.scan_closeups = true;
    app.live.closer.shoot = Some(camera());
    app
}

/// A finished scan of `left` on the sheet, its answer waiting.
fn scanned(app: &mut LumapApp, dir: &std::path::Path) {
    let mut session = ScanSession::start(
        Kind::Full,
        &app.editor,
        &["left".to_string()],
        "Test camera",
        dir.to_path_buf(),
        Instant::now(),
    );
    session.cancel(&mut app.editor);
    app.scan = Some(session);
    app.live.outcome = Some(Ok(json!({ "ok": true, "kind": "Full" })));
}

/// Ticks the checks until they end (merging runs on a thread).
fn run_out(app: &mut LumapApp) {
    for _ in 0..4000 {
        app.tick_closer(Instant::now());
        if !app.live.closer.busy() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the close-up checks never ended");
}

#[test]
fn after_a_scan_the_unsure_places_are_read_close_up_and_merged() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let before = app.editor.scans.get("left").unwrap();
    let in_hole = (25 * CW + 57) as usize;
    assert!(!before.corr.proj[in_hole][0].is_finite());
    scanned(&mut app, dir.path());
    app.after_scan(Kind::Full, true, Instant::now());
    // The scan's answer waits for the checks; the reveal too.
    assert!(app.live.closer.busy());
    assert!(app.scan_running(), "the wall is not free while they run");
    assert!(app.live.outcome.is_none());
    assert!(app.editor.reveal.is_none());
    let progress = app.live.closer.progress().unwrap();
    assert!(
        progress
            .headline
            .starts_with("Checking 2 unsure places close up: "),
        "{}",
        progress.headline
    );
    assert!(
        progress.headline.contains("the white box (glare)"),
        "{}",
        progress.headline
    );
    assert!(
        progress.headline.contains("(unread)"),
        "{}",
        progress.headline
    );
    assert!(progress.left > Duration::ZERO);
    // Another scan waits for them.
    let refused = app
        .start_scan(Kind::Full, None, Instant::now())
        .unwrap_err();
    assert!(refused.contains("Close-up checks"), "{refused}");

    run_out(&mut app);
    let outcome = app.live.outcome.clone().unwrap().unwrap();
    let closeups = &outcome["closeups"];
    assert_eq!(closeups["checked"], 2, "{outcome}");
    let places = closeups["places"].as_array().unwrap();
    let glare = places.iter().find(|p| p["reason"] == "glare").unwrap();
    assert_eq!(glare["surfaces"], json!(["white-box"]));
    assert!(glare["level"].as_u64().unwrap() <= 110, "{glare}");
    assert_eq!(glare["surround"], 0);
    assert!(glare["improved"].as_u64().unwrap() > 100, "{glare}");
    assert_eq!(glare["flagged"], 0, "{glare}");
    let unread = places.iter().find(|p| p["reason"] == "unread").unwrap();
    assert!(unread["filled"].as_u64().unwrap() > 50, "{unread}");
    // The merged scan is the store's: the hole is read now, the box finer.
    let after = app.editor.scans.get("left").unwrap();
    assert!(after.corr.proj[in_hole][0].is_finite());
    assert!(after.corr.band((20 * CW + 20) as usize) < 3);
    assert_eq!(after.stats.closeups.len(), 2);
    // ...and on disk, with what was read again and why.
    let toml = std::fs::read_to_string(after.folder.join("scan.toml")).unwrap();
    assert!(toml.contains("[[closeups]]"), "{toml}");
    assert!(toml.contains("reason = \"glare\""), "{toml}");
    // The wall is free again, and the reveal plays.
    assert!(!app.scan_running());
    assert!(app.editor.scan_pattern.is_none());
    assert!(app.editor.reveal.is_some());
    assert!(
        app.editor.status.starts_with("Read close up: "),
        "{}",
        app.editor.status
    );
}

#[test]
fn the_checks_can_be_skipped_or_turned_off_and_a_show_stops_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    scanned(&mut app, dir.path());
    app.after_scan(Kind::Full, true, Instant::now());
    assert!(app.live.closer.busy());
    app.tick_closer(Instant::now());
    assert!(app.editor.scan_pattern.is_some(), "the first picture is up");
    app.live.closer.skip();
    run_out(&mut app);
    let outcome = app.live.outcome.clone().unwrap().unwrap();
    assert_eq!(outcome["closeups"]["checked"], 0, "{outcome}");
    assert_eq!(outcome["closeups"]["stopped"], SKIPPED);
    assert_eq!(outcome["closeups"]["places"][0]["skipped"], true);
    assert!(app.editor.scan_pattern.is_none());
    assert!(app.editor.reveal.is_some(), "the reveal still plays");
    assert!(app
        .editor
        .scans
        .get("left")
        .unwrap()
        .stats
        .closeups
        .is_empty());

    // Turned off for one scan by the lab, then by the setting: the answer and the reveal at
    // once.
    for lab in [true, false] {
        let mut app = self::app(dir.path());
        scanned(&mut app, dir.path());
        if lab {
            app.live.closer.off_next = true;
        } else {
            app.settings.scan_closeups = false;
        }
        app.after_scan(Kind::Full, true, Instant::now());
        assert!(!app.live.closer.busy());
        assert!(!app.live.closer.off_next, "taken by the scan");
        assert!(app.live.outcome.is_some());
        assert!(app.editor.reveal.is_some());
    }
    // A drift check is never followed by them.
    let mut app = self::app(dir.path());
    scanned(&mut app, dir.path());
    app.after_scan(Kind::Drift, false, Instant::now());
    assert!(!app.live.closer.busy());

    // A show starting stops them, and none start during one.
    let mut app = self::app(dir.path());
    scanned(&mut app, dir.path());
    app.after_scan(Kind::Full, true, Instant::now());
    app.tick_closer(Instant::now());
    app.editor.enter_show_mode();
    run_out(&mut app);
    let outcome = app.live.outcome.clone().unwrap().unwrap();
    assert_eq!(outcome["closeups"]["stopped"], SHOW);
    assert!(app.editor.scan_pattern.is_none());
    let target = Target::Surface("white-box".into());
    let refused = app.scan_closer(&target, Instant::now()).unwrap_err();
    assert!(refused.contains("show mode"), "{refused}");
}

#[test]
fn scan_closer_reads_one_surface_or_one_box_with_settings_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let now = Instant::now();
    assert!(app
        .scan_closer(&Target::Surface("nothing".into()), now)
        .unwrap_err()
        .contains("No surface"));
    let backwards = Target::Box {
        projector: None,
        corners: [90, 90, 40, 40],
    };
    assert!(app.scan_closer(&backwards, now).is_err());
    app.scan_closer(&Target::Surface("white-box".into()), now)
        .unwrap();
    assert!(app.live.closer.busy() && app.live.closer.manual);
    let refused = app
        .scan_closer(&Target::Surface("white-box".into()), now)
        .unwrap_err();
    assert!(refused.contains("running"), "{refused}");
    let progress = app.live.closer.progress().unwrap();
    assert!(
        progress
            .headline
            .starts_with("Checking 1 unsure place close up: the white box (glare)"),
        "{}",
        progress.headline
    );
    run_out(&mut app);
    let last = app.live.closer.last.clone().unwrap();
    assert_eq!(last["checked"], 1, "{last}");
    assert_eq!(last["places"][0]["surfaces"][0], "white-box");
    assert!(last["places"][0]["level"].as_u64().unwrap() <= 110);
    let scan = app.editor.scans.get("left").unwrap();
    assert_eq!(scan.stats.closeups[0].reason, "asked");
    // A box on the first scanned projector.
    let plain = Target::Box {
        projector: None,
        corners: [200, 130, 300, 190],
    };
    app.scan_closer(&plain, Instant::now()).unwrap();
    run_out(&mut app);
    let last = app.live.closer.last.clone().unwrap();
    assert_eq!(last["places"][0]["projector"], "left", "{last}");
    assert_eq!(
        app.editor.scans.get("left").unwrap().stats.closeups.len(),
        2
    );
    // Nobody scanned the right projector.
    let right = Target::Box {
        projector: Some("right".into()),
        corners: [0, 0, 100, 100],
    };
    let refused = app.scan_closer(&right, Instant::now()).unwrap_err();
    assert!(refused.contains("no room scan"), "{refused}");
}

#[test]
fn a_box_daylight_washes_out_is_left_without_a_stripe_shown() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    // Pale paint far off in daylight: the projector adds a level or two to 200.
    app.live.closer.shoot = Some(Arc::new(|picture: &Gray| {
        Gray::from_fn(CW, CH, |x, y| 200 + picture.get(4 * x + 2, 4 * y + 2) / 128)
    }));
    let mut shown = 0;
    app.scan_closer(&Target::Surface("white-box".into()), Instant::now())
        .unwrap();
    for _ in 0..10 {
        app.tick_closer(Instant::now());
        if app.editor.scan_pattern.is_some() {
            shown += 1;
        }
    }
    assert!(!app.live.closer.busy());
    assert_eq!(shown, 1, "the box lit, then it stopped");
    let last = app.live.closer.last.clone().unwrap();
    assert_eq!(last["checked"], 0, "{last}");
    let error = last["places"][0]["error"].as_str().unwrap();
    assert!(error.starts_with("too bright here to read"), "{error}");
    assert!(app
        .editor
        .scans
        .get("left")
        .unwrap()
        .stats
        .closeups
        .is_empty());
}

#[test]
fn the_scan_closer_button_starts_a_check_and_its_skip_button_ends_it() {
    use crate::editor::ui_tests::click;
    use egui_kittest::kittest::Queryable;
    let dir = tempfile::tempdir().unwrap();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 1400.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(dir.path()));
    h.run_steps(3);
    // It waits until a long inspector has come to rest: this button is far down in it.
    click(&mut h, "Design");
    click(&mut h, "Surfaces");
    click(&mut h, "white-box");
    click(&mut h, "Transform");
    click(&mut h, sheet::SCAN_CLOSER);
    assert!(h.state().live.closer.busy());
    assert!(h.state().live.closer.manual);
    for _ in 0..200 {
        if h.query_by_label(sheet::SKIP).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    assert!(h.query_by_label(sheet::SKIP).is_some());
    // At once, before the checks end by themselves; its window does not scroll.
    h.run_steps(2);
    h.get_by_label(sheet::SKIP).click();
    h.run_steps(2);
    run_out(h.state_mut());
    let last = h.state().live.closer.last.clone().unwrap();
    assert_eq!(last["stopped"], SKIPPED, "{last}");
    h.run_steps(2);
    assert!(h.query_by_label(sheet::SKIP).is_none());
}

#[test]
fn quick_scan_defaults_to_closeups_and_allows_manual_sharpen() {
    assert!(
        crate::settings::Settings::default().scan_closeups,
        "A one-press scan includes close-ups by default"
    );
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.settings.scan_closeups = false;
    scanned(&mut app, dir.path());
    let now = Instant::now();
    app.after_scan(Kind::Full, true, now);
    assert!(!app.live.closer.busy());
    // Explicit opt-in Sharpen unsure spots starts close-ups on demand.
    app.sharpen_unsure_spots(now).unwrap();
    assert!(app.live.closer.busy());
}

#[test]
fn a_place_two_cameras_disagree_about_is_read_again_closer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let planned = |app: &LumapApp| app.plan_closeups(&["left".to_string()]).0;
    let before = planned(&app);
    // A patch of plain wall the wall camera read well.
    let patch = |x: u32, y: u32| (66..74).contains(&x) && (36..46).contains(&y);
    let inside = |j: &Planned| {
        let [x, y, w, h] = j.job.area;
        // Where the second camera's wrong readings land, right of the patch.
        (x..x + w).contains(&304) && (y..y + h).contains(&160)
    };
    assert!(!before.iter().any(inside), "{before:?}");

    // The second camera stands beside the first, and light bounced off something reaches it
    // there: it sees other projector pixels in the patch.
    let mut scan = scan(dir.path());
    let mut corr = scan.corr.clone();
    for y in 0..CH {
        for x in 0..CW {
            if patch(x, y) {
                corr.proj[(y * CW + x) as usize][0] += 24.0;
            }
        }
    }
    scan.views.insert(
        "side".into(),
        crate::editor::scan::multicam::AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: lumap_core::project::CameraRole::SecondView,
            map: corr.invert(),
            corr,
            white: scan.white.clone(),
            black: scan.black.clone(),
            stats: scan.stats.clone(),
            lag_ms: 0,
        },
    );
    assert!(!scan.unsure_areas().is_empty());
    app.editor.scans.put(scan);
    let after = planned(&app);
    let place = after.iter().find(|j| inside(j));
    let place = place.unwrap_or_else(|| panic!("{after:?}"));
    assert_eq!(place.job.reason, doubt::Reason::Uneven);
    assert!(place.label().contains("readings disagree"));
    assert!(place.job.area[2] < PW / 2, "a place, not the picture");
}

/// The rig's phone: scanned on its side, its picture turned and its sides cut afterwards. What
/// the close-ups read then goes into the whole scan, in its folder too.
#[test]
fn close_ups_through_a_turned_and_cut_picture_keep_the_whole_scan() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let raw = (CW, CH);
    let before = app.editor.scans.get("left").unwrap();
    let view = CameraView {
        crop: Some([8, 0, 72, 48]),
        ..CameraView::default().turned(90)
    };
    app.editor.set_camera_view(view, Some(raw));
    let receive = |app: &mut LumapApp| {
        app.editor.scans.receive();
        std::thread::sleep(Duration::from_millis(5));
    };
    for _ in 0..4000 {
        if app.editor.scans.any_loading() {
            receive(&mut app);
        }
    }
    assert!(app.editor.scans.get("left").is_some());
    let whole = camera();
    let (w, h) = view.size(raw);
    app.live.closer.shoot = Some(Arc::new(move |picture: &Gray| {
        let seen = whole(picture);
        Gray::from_fn(w, h, |x, y| {
            let (rx, ry) = view.to_raw(raw, x, y);
            seen.get(rx, ry)
        })
    }));
    scanned(&mut app, dir.path());
    app.after_scan(Kind::Full, true, Instant::now());
    assert!(app.live.closer.busy());
    for _ in 0..4000 {
        app.tick_closer(Instant::now());
        if !app.live.closer.busy() {
            break;
        }
        receive(&mut app);
    }
    assert!(!app.live.closer.busy(), "the close-up checks never ended");
    // In use as the picture is set upright, by the time the scan's answer is given.
    assert_eq!(app.editor.scans.get("left").unwrap().stats.view, view);

    // Turned back, and as it is on the disk: the whole picture, all it had read, and the hole.
    app.editor.set_camera_view(CameraView::default(), Some(raw));
    let used = app.editor.scans.get("left").unwrap();
    let kept = Arc::new(ScanData::load("left", &dir.path().join("left")).unwrap());
    for scan in [used, kept] {
        assert_eq!((scan.corr.cam_w, scan.corr.cam_h), raw);
        for (x, y) in (0..CH).flat_map(|y| (0..CW).map(move |x| (x, y))) {
            if before.corr.get(x, y).is_none() && (x, y) != (57, 25) {
                continue;
            }
            let looks_at = Vec2::new(f64::from(4 * x + 2), f64::from(4 * y + 2));
            let read = scan.corr.get(x, y);
            assert!(
                read.is_some_and(|p| p.distance(looks_at) < 6.0),
                "({x}, {y}): {read:?}"
            );
        }
    }
}
