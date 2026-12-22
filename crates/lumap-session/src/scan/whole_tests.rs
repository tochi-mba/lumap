//! What a cut took off a scan is never lost: a close-up, a nudge of the camera and the bars
//! brought back, each through the real scan store and the files in the scan's folder.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::turn_tests::{drawn, folder, load, poster, quarter, saved, settle};
use super::super::{CloseupNote, ScanData, ScanStore};
use super::Way;
use crate::state::Editor;
use lumap_core::camview::CameraView;
use lumap_core::geom::{Homography, Vec2};
use lumap_vision::closeup::Reading;
use std::path::{Path, PathBuf};

/// The camera's own picture, as the drawn scan was taken in it.
const RAW: (u32, u32) = (160, 90);
/// A place the first scan could not read, in that picture.
const HOLE: [u32; 4] = [60, 30, 66, 36];

/// The camera's picture turned and cut to its middle.
fn cut() -> CameraView {
    CameraView {
        crop: Some([30, 0, 130, 90]),
        ..quarter(1)
    }
}

fn in_hole(x: u32, y: u32) -> bool {
    let [l, t, r, b] = HOLE;
    (l..r).contains(&x) && (t..b).contains(&y)
}

/// A show whose scan has a hole in it, on the disk and in use through [`cut`]. Its folder and
/// the scan as the files have it.
fn cut_show(name: &str) -> (Editor, PathBuf, ScanData) {
    let dir = folder(name);
    let mut e = saved(&dir);
    let at = dir.join("night.scan").join("left");
    let mut scan = drawn(&at);
    for y in 0..RAW.1 {
        for x in 0..RAW.0 {
            if in_hole(x, y) {
                let i = (y * RAW.0 + x) as usize;
                (scan.corr.proj[i], scan.corr.confidence[i]) = ([f32::NAN; 2], 0);
            }
        }
    }
    scan.save(&poster()).unwrap();
    load(&mut e);
    settle(&mut e);
    e.set_camera_view(cut(), Some(RAW));
    settle(&mut e);
    let used = e.scans.get("left").unwrap();
    assert_eq!((used.corr.cam_w, used.corr.cam_h), (90, 100));
    let first = ScanData::load("left", &at).unwrap();
    (e, at, first)
}

/// Turns and cuts the picture back, and gives the scan in use and the one in the folder.
fn back(e: &mut Editor, at: &Path) -> [ScanData; 2] {
    e.set_camera_view(quarter(0), Some(RAW));
    settle(e);
    let used = e.scans.get("left").expect("the scan is in use");
    let used = super::super::reorient::reorient_scan(&used, quarter(0)).unwrap();
    let kept = ScanData::load("left", at).unwrap();
    for scan in [&used, &kept] {
        assert_eq!(scan.stats.view, quarter(0));
        assert_eq!((scan.corr.cam_w, scan.corr.cam_h), RAW, "the whole picture");
        assert_eq!((scan.white.width, scan.white.height), RAW);
    }
    [used, kept]
}

fn close(a: Option<Vec2>, b: Option<Vec2>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.distance(b) < 0.1,
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// Close-up readings of the hole, at the pixels of the turned and cut picture: between what the
/// camera pixels on either side of it look at.
fn read_hole(first: &ScanData) -> Vec<Reading> {
    let (w, h) = cut().size(RAW);
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (rx, ry) = cut().to_raw(RAW, x, y);
            if in_hole(rx, ry) {
                let beside = |x: u32| first.corr.get(x, ry).unwrap();
                let (from, to) = (beside(HOLE[0] - 1), beside(HOLE[2]));
                let along = f64::from(rx + 1 - HOLE[0]) / f64::from(HOLE[2] + 1 - HOLE[0]);
                let p = from + (to - from).scale(along);
                out.push(Reading {
                    cam: (x, y),
                    proj: [p.x as f32, p.y as f32],
                    band: [1, 1],
                });
            }
        }
    }
    assert_eq!(out.len(), 36);
    out
}

fn note() -> CloseupNote {
    CloseupNote {
        area: [100, 50, 40, 40],
        reason: "unread".into(),
        surfaces: Vec::new(),
        level: 200,
        low: 0,
        surround: 0,
        finest: 0,
        frames: 3,
        min_diff: 4,
        read: 0,
        improved: 0,
        filled: 0,
        flagged: 0,
        moved: false,
        taken: 0,
    }
}

#[test]
fn a_close_up_through_a_turned_and_cut_picture_is_laid_over_the_whole_scan() {
    let (mut e, at, first) = cut_show("whole-closeup");
    let readings = read_hole(&first);
    let (scan, way) = e.scans.to_add_to("left", cut()).unwrap();
    let (data, said) = scan
        .with_closeup(&way.readings(&readings), &[], note())
        .unwrap();
    assert_eq!((said.filled, said.flagged), (36, 0), "{said:?}");
    e.scans.put_again(data);
    settle(&mut e);
    // In use as the camera's picture is, with the hole read where the photos saw it.
    let used = e.scans.get("left").unwrap();
    assert_eq!(used.stats.view, cut());
    for r in &readings {
        let want = Vec2::new(f64::from(r.proj[0]), f64::from(r.proj[1]));
        assert!(close(used.corr.get(r.cam.0, r.cam.1), Some(want)));
    }
    for scan in back(&mut e, &at) {
        for (x, y) in (0..RAW.1).flat_map(|y| (0..RAW.0).map(move |x| (x, y))) {
            let now = scan.corr.get(x, y);
            if in_hole(x, y) {
                assert!(now.is_some(), "({x}, {y}) was read close up");
            } else {
                assert!(close(now, first.corr.get(x, y)), "({x}, {y}) was lost");
            }
        }
        assert_eq!(scan.white.data, first.white.data);
        assert_eq!(scan.stats.closeups.len(), 1);
    }
}

#[test]
fn a_nudge_seen_through_a_turned_and_cut_picture_moves_the_whole_scan() {
    let (mut e, at, first) = cut_show("whole-nudge");
    // Three to the right and two up in the turned picture: two to the left and three up in the
    // camera's own.
    assert_eq!(e.scans.shift_all(3.0, -2.0), 1);
    settle(&mut e);
    let used = e.scans.get("left").unwrap();
    assert_eq!(used.stats.view, cut());
    let was = |x: u32, y: u32| {
        let (rx, ry) = cut().to_raw(RAW, x, y);
        first.white.get(rx, ry)
    };
    for (x, y) in [(10, 10), (45, 50), (80, 90)] {
        assert_eq!(used.white.get(x, y), was(x - 3, y + 2), "({x}, {y})");
    }
    for scan in back(&mut e, &at) {
        // Every pixel the camera still sees, those the cut had taken off included.
        for (x, y) in (0..RAW.1 - 3).flat_map(|y| (0..RAW.0 - 2).map(move |x| (x, y))) {
            let (ox, oy) = (x + 2, y + 3);
            assert_eq!(scan.white.get(x, y), first.white.get(ox, oy), "({x}, {y})");
            assert!(
                close(scan.corr.get(x, y), first.corr.get(ox, oy)),
                "({x}, {y}) was lost"
            );
        }
    }
}

#[test]
fn a_move_goes_the_way_its_pixels_go() {
    let mut store = ScanStore::default();
    store.put(drawn(Path::new("")));
    let mut flipped = cut();
    flipped.mirror = true;
    for view in [
        quarter(0),
        quarter(1),
        quarter(2),
        quarter(3),
        cut(),
        flipped,
    ] {
        let (_, way) = store.to_add_to("left", view).unwrap();
        let (w, h) = view.size(RAW);
        // Pixels land where the picture says they were, and none outside it.
        for at in [(0, 0), (w - 1, h - 1), (20, 33)] {
            let want = view.to_raw(RAW, at.0, at.1);
            assert_eq!(way.pixels(&[(at, 7)]), [(want, 7)], "{view:?}");
        }
        if view != quarter(0) {
            assert!(way.pixels(&[((w, 0), 7), ((0, h), 7)]).is_empty());
        }
        // A move of the picture, whichever way it is said.
        let corners = [(0.0, 0.0), (80.0, 0.0), (80.0, 80.0), (0.0, 80.0)];
        let corners = corners.map(|(x, y)| Vec2::new(x, y));
        let by = Vec2::new(4.0, -3.0);
        let moved = Homography::from_points(corners, corners.map(|p| p + by)).unwrap();
        let motion = way.motion(&moved).unwrap();
        let (dx, dy) = way.shift((by.x, by.y));
        for (x, y) in [(20, 30), (50, 60)] {
            let to_raw = |x: f64, y: f64| view.point_to_raw(RAW, Vec2::new(x, y));
            let (from, to) = (
                to_raw(f64::from(x), f64::from(y)),
                to_raw(f64::from(x) + by.x, f64::from(y) + by.y),
            );
            assert!(motion.map(from).unwrap().distance(to) < 1e-6, "{view:?}");
            assert!((from + Vec2::new(dx, dy)).distance(to) < 1e-9, "{view:?}");
        }
    }
    assert_eq!(Way::SAME.shift((1.0, 2.0)), (1.0, 2.0));
}
