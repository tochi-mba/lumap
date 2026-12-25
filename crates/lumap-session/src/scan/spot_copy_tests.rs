//! A show started from a saved spot works on its own copy of the spot's scans: whatever it does
//! to them (a camera shift, a turn) never changes the saved room. And a scan set aside by a
//! swap that stopped part-way is put back when it is loaded. In folders inside the test sandbox,
//! through the real `Editor`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{folders, ScanData};
use crate::state::Editor;
use lumap_core::camview::CameraView;
use lumap_core::project::{demo_project, Project};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A folder of its own in the sandbox for the test `name`, empty.
fn folder(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join("spot-copy").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a whole scan of projector `left` into `at`.
fn scan_into(at: &Path) {
    let mut scan = super::leaning_scan("left");
    scan.folder = at.to_path_buf();
    let color = lumap_vision::Rgba::from_gray(&scan.white);
    scan.save(&color).unwrap();
}

/// Every file under `dir` with what it holds.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    out
}

/// Takes in what the scan store loads or works out until it is done.
fn settle(e: &mut Editor) {
    let until = Instant::now() + Duration::from_mins(2);
    while e.scans.any_loading() && Instant::now() < until {
        e.scans.receive();
        std::thread::sleep(Duration::from_millis(10));
    }
    e.scans.receive();
    assert!(!e.scans.any_loading(), "the scans did not settle");
}

/// A room spot saved in `dir`'s library whose projector `left` has a scan. Returns the map
/// file and the library's scan folder of `left`.
fn saved_spot(dir: &Path) -> (PathBuf, PathBuf) {
    let show_dir = dir.join("shows");
    scan_into(&show_dir.join("gala.scan").join("left"));
    let mut p = demo_project();
    p.outputs[0].scan = Some("gala.scan/left".into());
    let lib = dir.join("mappings");
    let saved = crate::mappings::save_in(
        &lib,
        &p,
        Some(&show_dir.join("gala.lumap.toml")),
        "Desk",
        "",
        true,
    )
    .unwrap();
    let in_lib = lib.join("desk.scan").join("left");
    assert!(in_lib.join("scan.toml").is_file());
    (saved.path, in_lib)
}

/// A show with no file, started from the spot, with its scans loaded. Returns it and the
/// folder its scan of `left` is in.
fn started_from(map: &Path, in_lib: &Path) -> (Editor, PathBuf) {
    let mut e = Editor::new(Project::default(), None);
    let report = e.apply_mapping_file(map).unwrap();
    assert_eq!(report.scans, 1);
    settle(&mut e);
    let own = e.scans.get("left").expect("the scan loaded").folder.clone();
    assert!(!folders::holds(in_lib, &own), "{}", own.display());
    assert!(
        !own.starts_with(in_lib.parent().unwrap()),
        "{}",
        own.display()
    );
    // The show's own scan folder is where its scan is: a new scan goes there too.
    assert_eq!(own, e.scan_root().join("left"));
    (e, own)
}

#[test]
fn a_camera_shift_in_a_show_started_from_a_spot_leaves_the_saved_room_as_it_was() {
    let dir = folder("shift");
    let (map, in_lib) = saved_spot(&dir);
    let before = files(&in_lib);
    let (mut e, own) = started_from(&map, &in_lib);
    assert_eq!(e.scans.shift_all(3.0, -2.0), 1);
    settle(&mut e);
    assert_eq!(e.scans.get("left").unwrap().folder, own);
    assert!(
        files(&in_lib) == before,
        "the saved room's scan was changed"
    );
    // The show's own copy holds the change.
    let read = |at: &Path| std::fs::read(at.join("cam2proj.png")).unwrap();
    assert_ne!(read(&own), read(&in_lib), "the show's copy did not move");
    assert!(ScanData::load("left", &own).is_ok());
}

#[test]
fn turning_the_camera_in_a_show_started_from_a_spot_leaves_the_saved_room_as_it_was() {
    let dir = folder("turn");
    let (map, in_lib) = saved_spot(&dir);
    let before = files(&in_lib);
    let (mut e, own) = started_from(&map, &in_lib);
    let copy = files(&own);
    let turned = CameraView::default().turned(90);
    e.set_camera_view(turned, None);
    settle(&mut e);
    let scan = e.scans.get("left").expect("the turned scan is in use");
    assert_eq!(scan.folder, own);
    assert!(
        files(&in_lib) == before,
        "the saved room's scan was changed"
    );
    // The scan in use is turned; the show's copy stays as it was scanned, so turning back
    // gives the very scan and nothing is lost on the way.
    assert_eq!(scan.stats.view, turned);
    assert_eq!((scan.corr.cam_w, scan.corr.cam_h), (90, 160));
    assert!(files(&own) == copy, "turning wrote to the scan's files");
}

#[test]
fn the_first_save_brings_the_spots_scan_beside_the_show() {
    let dir = folder("first-save");
    let (map, in_lib) = saved_spot(&dir);
    let before = files(&in_lib);
    let (mut e, _) = started_from(&map, &in_lib);
    let show = dir.join("mine").join("night.lumap.toml");
    e.save_as(&show).unwrap();
    assert_eq!(
        e.project.output("left").unwrap().scan.as_deref(),
        Some("night.scan/left")
    );
    assert!(dir.join("mine/night.scan/left/scan.toml").is_file());
    assert!(
        files(&in_lib) == before,
        "the saved room's scan was changed"
    );
}

/// A show saved in `dir` whose projector `left` has its scan at `night.scan/left`.
fn show_in(dir: &Path) -> (Editor, PathBuf) {
    let show = dir.join("night.lumap.toml");
    let mut p = demo_project();
    p.outputs[0].scan = Some("night.scan/left".into());
    p.outputs[1].scan = None;
    (
        Editor::new(p, Some(show)),
        dir.join("night.scan").join("left"),
    )
}

#[test]
fn a_scan_left_set_aside_by_a_stopped_swap_is_put_back_when_it_loads() {
    let dir = folder("set-aside");
    let (mut e, home) = show_in(&dir);
    // Stopped between the swap's two renames: the old scan is aside, nothing in its place.
    let going = folders::beside(&home, ".going");
    scan_into(&going);
    let base = e.base_dir();
    e.scans.sync(&e.project, &base);
    settle(&mut e);
    assert!(e.scans.get("left").is_some(), "{:?}", e.scans.error("left"));
    assert!(home.join("scan.toml").is_file());
    assert!(!going.exists());
}

#[test]
fn a_scan_set_aside_after_the_new_one_went_in_is_removed_when_it_loads() {
    let dir = folder("set-aside-whole");
    let (mut e, home) = show_in(&dir);
    // Stopped after the new scan went in, before the old one was removed.
    scan_into(&home);
    let going = folders::beside(&home, ".going");
    std::fs::create_dir_all(&going).unwrap();
    std::fs::write(going.join("scan.toml"), "the old scan").unwrap();
    let new = files(&home);
    let base = e.base_dir();
    e.scans.sync(&e.project, &base);
    settle(&mut e);
    assert!(e.scans.get("left").is_some(), "{:?}", e.scans.error("left"));
    assert!(!going.exists());
    assert!(files(&home) == new, "the scan in use was changed");
}
