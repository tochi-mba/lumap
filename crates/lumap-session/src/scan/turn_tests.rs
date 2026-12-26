//! Turning the camera's picture, or cutting its black bars, never costs a scan, a name or a
//! surface: each case through the real `Editor` and its scan store, with drawn scans.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::map_room::scan_of;
use super::{Misfit, ScanData};
use crate::camera::fakes::eventually;
use crate::camera::CameraHub;
use crate::state::{Editor, Fix};
use lumap_core::camview::CameraView;
use lumap_core::haptics::ControllerLocation;
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::{Gray, Rgba};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A door and a frame on the wall, in projector pixels.
const DOOR: (&str, [f64; 4]) = ("Door", [20.0, 30.0, 60.0, 110.0]);
const FRAME: (&str, [f64; 4]) = ("Frame", [150.0, 40.0, 70.0, 50.0]);

pub(super) fn folder(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join("turn").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn quarter(n: i32) -> CameraView {
    CameraView::default().turned(90 * n)
}

/// Takes in what the store loads or works out until it is done.
pub(super) fn settle(e: &mut Editor) {
    let until = Instant::now() + Duration::from_mins(2);
    while e.scans.any_loading() && Instant::now() < until {
        e.scans.receive();
        std::thread::sleep(Duration::from_millis(5));
    }
    e.scans.receive();
    assert!(!e.scans.any_loading(), "the scans did not settle");
}

/// A scan of `left` with a white photo no two parts of which are alike.
pub(super) fn drawn(at: &Path) -> ScanData {
    let mut scan = scan_of("left", &[DOOR, FRAME]);
    scan.folder = at.to_path_buf();
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    scan.white = Gray::from_fn(w, h, |x, y| 60 + ((x * 7 + y * 13) % 150) as u8);
    scan
}

/// The colour photo: a pale poster on a dark wall, which the scan finds.
pub(super) fn poster() -> Rgba {
    Rgba::from_fn(160, 90, |x, y| {
        if (45..115).contains(&x) && (25..65).contains(&y) {
            [230; 4]
        } else {
            [40, 40, 40, 255]
        }
    })
}

/// An editor whose `left` has a drawn scan, only in memory.
fn scanned() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.scans.put(drawn(Path::new("")));
    assert!(e.scans.get("left").is_some());
    e
}

/// A show in `dir` whose `left` has a drawn scan on the disk, not loaded yet.
pub(super) fn saved(dir: &Path) -> Editor {
    let at = dir.join("night.scan").join("left");
    std::fs::create_dir_all(&at).unwrap();
    drawn(&at).save(&poster()).unwrap();
    let mut p = demo_project();
    p.outputs[0].scan = Some("night.scan/left".into());
    p.outputs[1].scan = None;
    Editor::new(p, Some(dir.join("night.lumap.toml")))
}

pub(super) fn load(e: &mut Editor) {
    let base = e.base_dir();
    e.scans.sync(&e.project, &base);
}

/// The scan in use shows `scan`'s white photo set upright as `view`.
fn shows(e: &Editor, view: CameraView, scan: &ScanData) {
    let now = e.scans.get("left").expect("the scan is in use");
    assert_eq!(now.stats.view, view);
    let raw = (scan.corr.cam_w, scan.corr.cam_h);
    assert_eq!((now.white.width, now.white.height), view.size(raw));
    for (x, y) in [(0, 0), (3, 40), (50, 7), (80, 85)] {
        let (ox, oy) = view.to_raw(raw, x, y);
        assert_eq!(now.white.get(x, y), scan.white.get(ox, oy));
        assert_eq!(now.corr.get(x, y), scan.corr.get(ox, oy));
    }
}

#[test]
fn four_quarter_turns_give_the_very_scan_back() {
    let mut e = scanned();
    let first = e.scans.get("left").unwrap();
    for n in 1..4 {
        e.set_camera_view(quarter(n), None);
        settle(&mut e);
        shows(&e, quarter(n), &first);
    }
    e.set_camera_view(quarter(4), None);
    // At once, with nothing worked out: it is the scan as it was taken.
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
}

#[test]
fn turning_again_before_the_first_turn_is_done_ends_the_last_way() {
    let mut e = scanned();
    let first = e.scans.get("left").unwrap();
    e.set_camera_view(quarter(1), None);
    e.set_camera_view(quarter(2), None);
    settle(&mut e);
    shows(&e, quarter(2), &first);
    // There and back while it is being turned: no stale answer lands afterwards.
    e.set_camera_view(quarter(3), None);
    e.set_camera_view(quarter(0), None);
    settle(&mut e);
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
}

#[test]
fn undo_and_redo_of_a_turn_bring_the_scan_along() {
    let mut e = scanned();
    let first = e.scans.get("left").unwrap();
    e.set_camera_view(quarter(1), None);
    settle(&mut e);
    assert!(e.undo());
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
    assert!(e.redo());
    settle(&mut e);
    shows(&e, quarter(1), &first);
}

#[test]
fn a_scan_being_read_from_the_disk_lands_turned() {
    let dir = folder("loading");
    let mut e = saved(&dir);
    load(&mut e);
    assert!(e.scans.loading("left"));
    // The camera is turned before the files are read.
    e.set_camera_view(quarter(1), None);
    settle(&mut e);
    let at = dir.join("night.scan").join("left");
    let kept = ScanData::load("left", &at).unwrap();
    assert_eq!(
        kept.stats.view,
        quarter(0),
        "the files stay as they were scanned"
    );
    shows(&e, quarter(1), &kept);
    // So does another show opened with its camera turned already.
    let mut other = Editor::new(e.project.clone(), Some(dir.join("night.lumap.toml")));
    load(&mut other);
    settle(&mut other);
    shows(&other, quarter(1), &kept);
}

#[test]
fn a_scan_or_a_close_up_begun_before_the_turn_lands_turned() {
    let mut e = scanned();
    let first = e.scans.get("left").unwrap();
    e.set_camera_view(quarter(3), None);
    settle(&mut e);
    // Photographed before the camera was turned, worked out after.
    e.scans.put(drawn(Path::new("")));
    settle(&mut e);
    shows(&e, quarter(3), &first);
    e.scans.put_again(drawn(Path::new("")));
    settle(&mut e);
    shows(&e, quarter(3), &first);
}

#[test]
fn a_scan_moved_along_with_its_camera_while_the_camera_is_turned_lands_turned() {
    let dir = folder("moved");
    let mut e = saved(&dir);
    load(&mut e);
    settle(&mut e);
    assert_eq!(e.scans.shift_all(3.0, -2.0), 1);
    e.set_camera_view(quarter(1), None);
    settle(&mut e);
    let kept = ScanData::load("left", &dir.join("night.scan").join("left")).unwrap();
    let now = e.scans.get("left").expect("the scan is in use");
    assert_eq!(now.stats.view, quarter(1));
    let (ox, oy) = quarter(1).to_raw((160, 90), 30, 50);
    assert_eq!(now.white.get(30, 50), kept.white.get(ox, oy));
}

#[test]
fn cutting_the_bars_and_bringing_them_back_gives_the_very_scan() {
    let mut e = scanned();
    let first = e.scans.get("left").unwrap();
    let (w, h) = (first.corr.cam_w, first.corr.cam_h);
    let cut = CameraView {
        crop: Some([10, 0, w - 10, h]),
        ..quarter(1)
    };
    e.set_camera_view(cut, Some((w, h)));
    settle(&mut e);
    let now = e.scans.get("left").unwrap();
    assert_eq!((now.corr.cam_w, now.corr.cam_h), (h, w - 20));
    e.set_camera_view(quarter(0), Some((w, h)));
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
}

/// `scanned`, with a scan cut by a lumap that did not note how large the whole picture was.
fn cut_long_ago() -> (Editor, CameraView) {
    let mut e = Editor::new(demo_project(), None);
    let cut = CameraView {
        crop: Some([20, 0, 180, 90]),
        ..CameraView::default()
    };
    e.set_camera_view(cut, None);
    let mut scan = drawn(Path::new(""));
    scan.stats.view = cut;
    e.scans.put(scan);
    assert!(e.scans.get("left").is_some());
    (e, cut)
}

#[test]
fn a_scan_that_needs_its_bars_cut_says_so_and_one_press_brings_it_back() {
    let (mut e, cut) = cut_long_ago();
    let first = e.scans.get("left").unwrap();
    e.set_camera_view(quarter(0), None);
    settle(&mut e);
    assert!(e.scans.get("left").is_none());
    assert_eq!(e.scans.unfit("left"), Some(Misfit::BarsBack));
    assert_eq!(e.scan_unfit(), Some((Misfit::BarsBack, Fix::CutBars)));
    assert_eq!(e.scan_missing(), None, "it is not missing");
    let steps = e.history.undo_len();
    assert!(e.cut_bars_again());
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(e.project.camera.view, cut);
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
    assert_eq!(e.scan_unfit(), None);
    assert!(!e.cut_bars_again(), "nothing waits for it any more");
}

#[test]
fn seeing_the_cameras_picture_brings_such_a_scan_back_by_itself() {
    let (mut e, _) = cut_long_ago();
    e.set_camera_view(quarter(0), None);
    assert_eq!(e.scans.unfit("left"), Some(Misfit::BarsBack));
    // The camera's picture is 20 pixels wider on either side: what the bars were cut from.
    e.scans
        .look_at("cam", &Frame::solid(200, 90, [90, 90, 90, 255]));
    settle(&mut e);
    let now = e.scans.get("left").expect("the scan follows");
    assert_eq!((now.corr.cam_w, now.corr.cam_h), (200, 90));
}

/// A phone's picture: the room between black bars that leave it `room` pixels wide.
fn phone(size: (u32, u32), room: u32) -> Frame {
    let bar = (size.0 - room) / 2;
    Frame::from_fn(size.0, size.1, |x, _| {
        let lit = (bar..size.0 - bar).contains(&x);
        if lit {
            [120, 120, 120, 255]
        } else {
            [0, 0, 0, 255]
        }
    })
}

#[test]
fn a_phone_turned_by_hand_is_told_of_and_costs_nothing() {
    let mut e = scanned();
    let first = e.scans.get("left").unwrap();
    // On its side as at the scan, whatever size it streams at.
    for _ in 0..5 {
        e.scans.look_at("cam", &phone((320, 180), 320));
    }
    assert_eq!(e.scans.unfit("left"), None);
    // Held upright: said once a few looks agree, and the scan stays in use.
    let upright = phone((320, 180), 100);
    e.scans.look_at("cam", &upright);
    assert_eq!(e.scans.unfit("left"), None, "one look is not enough");
    e.scans.look_at("cam", &upright);
    e.scans.look_at("cam", &upright);
    assert_eq!(e.scan_unfit(), Some((Misfit::PhoneTurned, Fix::Rescan)));
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
    // The room goes dark: nothing new is known.
    e.scans
        .look_at("cam", &Frame::solid(320, 180, [0, 0, 0, 255]));
    assert_eq!(e.scans.unfit("left"), Some(Misfit::PhoneTurned));
    // Put back as it was.
    for _ in 0..3 {
        e.scans.look_at("cam", &phone((320, 180), 320));
    }
    assert_eq!(e.scan_unfit(), None);
    // Another camera says nothing of this scan.
    for _ in 0..3 {
        e.scans.look_at("some webcam", &upright);
    }
    assert_eq!(e.scan_unfit(), None);
}

#[test]
fn a_picture_of_another_shape_is_told_of_as_that() {
    let mut e = scanned();
    for _ in 0..3 {
        e.scans.look_at("cam", &phone((240, 180), 240));
    }
    let (why, fix) = e.scan_unfit().unwrap();
    assert_eq!((why, fix), (Misfit::OtherPicture, Fix::Rescan));
    assert!(why.told().contains("Scan again"));
}

/// The show with a second camera, and `left` scanned by both.
fn two_cameras(dir: &Path, key: &str) -> Editor {
    let at = dir.join("night.scan").join("left");
    let mut e = saved(dir);
    let mut scan = drawn(&at);
    let mut stats = scan.stats.clone();
    stats.camera = key.into();
    let side = super::multicam::AuxScanView {
        camera_id: "side".into(),
        camera_name: "Side".into(),
        role: CameraRole::SecondView,
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: scan.white.clone(),
        black: scan.black.clone(),
        stats,
        lag_ms: 0,
    };
    scan.views.insert("side".into(), side);
    scan.save(&poster()).unwrap();
    e.project.camera.views.push(CameraSlot {
        id: "side".into(),
        name: "Side".into(),
        kind: CameraKind::Device { device: key.into() },
        role: CameraRole::SecondView,
        view: CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    e
}

#[test]
fn a_second_cameras_turn_is_still_there_when_the_show_is_opened_again_and_undone() {
    let dir = folder("second-camera");
    let mut e = two_cameras(&dir, "Side camera (turn test)");
    load(&mut e);
    settle(&mut e);
    let side = |e: &Editor| e.scans.get("left").unwrap().views["side"].stats.view;
    let first = e.scans.get("left").unwrap();
    e.edit(|p| p.camera.views[0].view = quarter(1));
    settle(&mut e);
    assert_eq!(side(&e), quarter(1));
    let now = e.scans.get("left").unwrap();
    assert_eq!(now.stats.view, quarter(0), "the main camera's stays");
    let (ox, oy) = quarter(1).to_raw((160, 90), 30, 50);
    let (map, was) = (&now.views["side"].corr, &first.views["side"].corr);
    assert_eq!(map.get(30, 50), was.get(ox, oy));

    let mut again = Editor::new(e.project.clone(), Some(dir.join("night.lumap.toml")));
    load(&mut again);
    settle(&mut again);
    assert_eq!(side(&again), quarter(1));

    assert!(e.undo());
    settle(&mut e);
    assert!(Arc::ptr_eq(&e.scans.get("left").unwrap(), &first));
}

#[test]
fn names_and_switches_outlive_a_turn_and_a_scan_made_again_in_another_order() {
    let mut e = scanned();
    e.scans.rename_found("left", 1, "Grandma's picture");
    e.scans.switch_found("left", 0, false);
    e.set_camera_view(quarter(1), None);
    settle(&mut e);
    assert_eq!(e.scans.found_name("left", 1), Some("Grandma's picture"));
    assert_eq!(e.scans.found_switch("left", 0), Some(false));
    // A close-up finds a kettle first, and the picture a little off where it was.
    let picture = ("Frame", [152.0, 41.0, 69.0, 50.0]);
    let kettle = ("Kettle", [240.0, 120.0, 30.0, 40.0]);
    e.scans.put_again(scan_of("left", &[kettle, picture, DOOR]));
    settle(&mut e);
    assert_eq!(e.scans.found_name("left", 0), None);
    assert_eq!(e.scans.found_name("left", 1), Some("Grandma's picture"));
    assert_eq!(e.scans.found_name("left", 2), None);
    assert_eq!(e.scans.found_switch("left", 0), None);
    assert_eq!(e.scans.found_switch("left", 2), Some(false));
}

#[test]
fn a_name_given_while_the_picture_is_turned_is_kept_with_the_scan() {
    let dir = folder("names");
    let mut e = saved(&dir);
    load(&mut e);
    settle(&mut e);
    e.set_camera_view(quarter(1), None);
    settle(&mut e);
    let named = |e: &Editor| {
        let found = e.scans.get("left").unwrap().found.len();
        (0..found).any(|i| e.scans.found_name("left", i) == Some("The poster"))
    };
    e.scans.rename_found("left", 0, "The poster");
    assert!(named(&e), "nothing was found on the drawn wall");
    // Moved along with its camera, everything made again: the name is still that place's.
    assert_eq!(e.scans.shift_all(1.0, 0.0), 1);
    settle(&mut e);
    assert!(named(&e));
    // And it is there when the show is opened again.
    let mut again = Editor::new(e.project.clone(), Some(dir.join("night.lumap.toml")));
    load(&mut again);
    settle(&mut again);
    assert!(named(&again));
}

#[test]
fn where_the_camera_saw_a_controller_turns_with_it_in_the_same_undo_step() {
    let mut e = scanned();
    let seen = |x: f64, y: f64| ControllerLocation {
        camera_pos: [x, y],
        projector: Some("left".into()),
        projector_pos: Some([0.4, 0.6]),
        stage_pos: [0.2, 0.6],
        surface_id: None,
        confidence: 0.9,
        by_hand: false,
    };
    e.edit(|p| p.game.controller_location = Some(seen(0.1, 0.2)));
    let steps = e.history.undo_len();
    e.set_camera_view(quarter(1), None);
    assert_eq!(e.history.undo_len(), steps + 1);
    let place = |e: &Editor| e.project.game.controller_location.clone().unwrap();
    let [x, y] = place(&e).camera_pos;
    assert!((x - 0.8).abs() < 1e-9 && (y - 0.1).abs() < 1e-9, "{x} {y}");
    assert_eq!(place(&e).projector_pos, Some([0.4, 0.6]));
    assert!(e.undo());
    let [x, y] = place(&e).camera_pos;
    assert!((x - 0.1).abs() < 1e-9 && (y - 0.2).abs() < 1e-9, "{x} {y}");
}

#[test]
fn the_camera_is_looked_at_away_from_the_thread_that_draws() {
    let name = "a phone turned by hand (turn test)";
    let fake = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|_| phone((320, 180), 100)),
    ));
    let mut hub = CameraHub::new(Arc::clone(&fake) as Arc<_>);
    let mut now = Instant::now();
    assert!(eventually(|| hub.ensure(name, now).is_some()));
    fake.advance();
    let mut e = Editor::new(demo_project(), None);
    let mut scan = drawn(Path::new(""));
    scan.stats.camera = name.into();
    e.scans.put(scan);
    // The call itself only asks: whatever the picture costs, a frame does not wait for it.
    e.scans.watch_camera(&hub, name, now);
    assert_eq!(e.scans.raw_size(), None);
    // What the looks say is taken in by later frames.
    assert!(eventually(|| {
        now += Duration::from_secs(2);
        e.scans.watch_camera(&hub, name, now);
        e.scans.unfit("left") == Some(Misfit::PhoneTurned)
    }));
    assert_eq!(e.scans.raw_size(), Some((320, 180)));
}
