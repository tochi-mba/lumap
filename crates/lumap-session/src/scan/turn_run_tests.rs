//! The camera's picture turned while a scan runs: the photos go on as they began, and the scan
//! is turned once it is taken in. A whole scan of a drawn wall through a fake camera.

#![allow(clippy::unwrap_used)]

use super::takes_tests::{folder, settle};
use super::tests::{run_scan_as, CH, CW};
use super::*;
use crate::scan::ScanData;
use lumap_sources::live_input::camera::set_view;

/// Scans through the camera `name`, turning its picture as `view` once the stripes are up.
fn scanned(name: &str, test: &str, view: CameraView) -> (ScanSession, Editor) {
    let late = |n: usize| n.saturating_sub(9);
    let mut ticks = 0;
    let turn = move |session: &ScanSession, editor: &mut Editor| {
        ticks += usize::from(session.code.is_some() && session.frame > 3);
        if ticks == 1 {
            // What the app does with it, frame by frame.
            editor.set_camera_view(view, None);
            set_view(name, view);
        }
    };
    let ran = run_scan_as(name, 0, late, usize::MAX, &folder(test), |s| s, turn);
    set_view(name, CameraView::default());
    ran
}

#[test]
fn a_scan_whose_camera_is_turned_under_it_is_finished_and_lands_turned() {
    let plain = CameraView::default();
    let (still, _) = scanned("not turned (turn test)", "run-still", plain);
    assert_eq!(still.phase(), &Phase::Done, "{:?}", still.problems());
    let quarter = plain.turned(90);
    let (mut session, mut editor) = scanned("turned meanwhile (turn test)", "run-turned", quarter);
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());

    // Read as if nobody had touched the camera.
    let bits = |s: &ScanData| -> Vec<[u32; 2]> {
        s.corr.proj.iter().map(|p| p.map(f32::to_bits)).collect()
    };
    let new = &session.scanned()[0];
    assert_eq!(new.stats.view, plain);
    assert_eq!(new.stats.raw_size, Some((CW, CH)));
    assert_eq!(bits(new), bits(&still.scanned()[0]));
    let (ox, oy) = quarter.to_raw((CW, CH), 30, 60);
    let read = new.corr.get(ox, oy);

    // Taken in, it is as the camera's picture is now.
    assert_eq!(session.adopt(&mut editor), 1);
    settle(&mut editor);
    let used = editor.scans.get("p").unwrap();
    assert_eq!(used.stats.view, quarter);
    assert_eq!((used.corr.cam_w, used.corr.cam_h), (CH, CW));
    assert_eq!(used.corr.get(30, 60), read);
}
