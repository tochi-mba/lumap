//! The relief picture in a finished scan's results: a room with a box and a side wall gets
//! the "Grey by depth" switch, which lays every reading's depth by the room's rule over the
//! photo; a flat scan has no rule and no switch.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::editor::panels::scan::relief_view::{in_projector, GREY_BY_DEPTH};
use crate::editor::scan::ScanData;
use eframe::egui::accesskit::Toggled;
use egui_kittest::kittest::NodeT as _;
use lumap_core::project::Placement;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::lens::LensDistortion;
use lumap_vision::{Gray, Rgba};

/// A scan of `left` seeing a back wall at 3, a side wall at 2.2 and a box at 1.85, through a
/// lens bending by k1 = 0.03; `flat` keeps only the back wall.
fn room_scan(dir: &std::path::Path, flat: bool) -> ScanData {
    let (cw, ch) = (320u32, 180u32);
    let lens = LensDistortion {
        k1: 0.03,
        ..LensDistortion::identity(cw, ch)
    };
    let mut proj = vec![[f32::NAN, f32::NAN]; (cw * ch) as usize];
    for (i, slot) in proj.iter_mut().enumerate() {
        let v = Vec2::new((i % 320) as f64 + 0.5, (i / 320) as f64 + 0.5);
        let c = lens.undistort(v);
        let (nx, ny) = ((c.x - 160.0) / 320.0, (90.0 - c.y) / 320.0);
        let z = if flat {
            3.0
        } else if nx < -0.2 {
            2.2
        } else if (0.05..0.32).contains(&nx) && (-0.18..0.18).contains(&ny) {
            1.85
        } else {
            3.0
        };
        let (px, py) = (
            320.0 + 520.0 * (0.45 + nx * z) / z,
            180.0 - 520.0 * (0.05 + ny * z) / z,
        );
        if (0.0..640.0).contains(&px) && (0.0..360.0).contains(&py) {
            *slot = [px as f32, py as f32];
        }
    }
    let n = proj.len();
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: 640,
        proj_h: 360,
        confidence: vec![255; n],
        band: Vec::new(),
        proj,
    };
    ScanData::build(
        "left",
        dir.join("scan-left"),
        "Test camera",
        corr,
        Gray::from_fn(cw, ch, |_, _| 200),
        Gray::from_fn(cw, ch, |_, _| 20),
        &Rgba::from_fn(cw, ch, |_, _| [100; 4]),
        &lumap_vision::graycode::ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 180.0,
            bits_x: 10,
            bits_y: 9,
        },
    )
}

/// The scan sheet showing `scan` as the finished scan of `left`.
fn finished(scan: ScanData) -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    let actions = crate::editor::panels::Actions {
        scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut()
        .run_scan_action(&actions, std::time::Instant::now());
    h.run_steps(2);
    let folder = scan.folder.to_string_lossy().into_owned();
    h.state_mut()
        .editor
        .edit(|p| p.outputs[0].scan = Some(folder));
    h.state_mut().editor.scans.put(scan);
    let scan_arc = h.state().editor.scans.get("left").unwrap();
    h.state_mut().scan.as_mut().unwrap().set_done_for_test();
    settle(&mut h);
    wait_for_checks(&mut h, &scan_arc);
    h
}

/// Waits until background scan checks (`trust` and `planes`) have finished so the centered
/// modal stops resizing while the test clicks controls inside it.
fn wait_for_checks(h: &mut Harness<'static, LumapApp>, scan: &std::sync::Arc<ScanData>) {
    let key = std::sync::Arc::as_ptr(scan) as usize;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let trust_ready = scan.poll_trust().is_some();
        let planes_ready = h.ctx.data(|d| {
            d.get_temp::<std::sync::Arc<std::sync::Mutex<lumap_session::scan::planes_job::Job>>>(
                egui::Id::unique("scan-done-planes-job"),
            )
            .is_some_and(|job| job.lock().ok().is_some_and(|j| j.cached(key).is_some()))
        });
        if trust_ready && planes_ready {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "scan result checks did not finish in time \
             (trust_ready={trust_ready}, planes_ready={planes_ready})"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
    settle(h);
}

fn on(h: &Harness<'static, LumapApp>) -> bool {
    h.get_by_label(GREY_BY_DEPTH).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn a_room_with_a_box_shows_its_depth_in_grey_and_a_flat_wall_does_not_offer_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let scan = room_scan(dir.path(), false);
    assert!(scan.rule().is_some(), "a box and a side wall give a rule");
    let grey = in_projector(&scan, 480).expect("the relief picture in the projector's shape");
    assert_eq!((grey.width, grey.height), (480, 270));
    assert!(grey.data.chunks(4).any(|p| p[3] == 255));

    let mut h = finished(scan);
    assert!(!on(&h), "off until asked for");
    h.get_by_label(GREY_BY_DEPTH).click();
    settle(&mut h);
    assert!(on(&h), "pressed, the depth lies over the photo");
    h.get_by_label(GREY_BY_DEPTH).click();
    settle(&mut h);
    assert!(!on(&h), "pressed again, the photo is plain");

    let flat_dir = tempfile::tempdir().unwrap();
    let flat = room_scan(flat_dir.path(), true);
    assert!(flat.rule().is_none() && in_projector(&flat, 480).is_none());
    let h = finished(flat);
    assert!(h.query_by_label("What the projector sees").is_some());
    assert!(
        h.query_by_label(GREY_BY_DEPTH).is_none(),
        "no rule, no switch"
    );
}
