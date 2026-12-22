//! Eye-safe beam dimming through the real app: the switch on a second camera's card, a person
//! a fake side camera sees in the beam, and a camera that stops.

#![allow(clippy::unwrap_used)]

use super::super::scan::multicam::AuxScanView;
use super::super::scan::{ScanData, ScanInfo};
use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use lumap_core::camview::CameraView;
use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
use lumap_render::scene::BeamRaster;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SWITCH: &str = "Eye-safe beam dimming with side";
const DEVICE: &str = "Side Cam (beam test)";
const CAM: (u32, u32) = (64, 36);

/// A camera that sees the projector's frame square on, as its picture.
fn square_on() -> Correspondence {
    let (w, h) = CAM;
    Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
            .collect(),
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    }
}

/// The app with one projector scanned by a main and a side camera, the wall black, and the side
/// camera a fake one that shows the dark room, with somebody in the middle while `person`.
fn room(person: &Arc<AtomicBool>) -> (Harness<'static, LumapApp>, Arc<FakeCamera>, String) {
    let mut editor = Editor::new(demo_project(), None);
    let projector = editor.project.outputs[0].id.clone();
    editor.project.outputs.truncate(1);
    editor.project.surfaces.retain(|s| s.output == projector);
    editor.project.blackout = true;
    let (w, h) = CAM;
    let folder = std::env::temp_dir().join("lumap-beam-test");
    let lit = || Gray::from_fn(w, h, |_, _| 200);
    let unlit = || Gray::from_fn(w, h, |_, _| 20);
    let mut scan = ScanData::build(
        &projector,
        folder.clone(),
        "Main Cam",
        square_on(),
        lit(),
        unlit(),
        &Rgba::new(w, h),
        &lumap_vision::graycode::ScanStats::default(),
    );
    scan.views.insert(
        "side".into(),
        AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: CameraRole::SecondView,
            map: square_on().invert(),
            corr: square_on(),
            white: lit(),
            black: unlit(),
            stats: ScanInfo {
                camera: DEVICE.into(),
                ..scan.stats.clone()
            },
            lag_ms: 50,
        },
    );
    editor.project.outputs[0].scan = Some(folder.display().to_string());
    editor.scans.put(scan);
    editor.project.camera.views.push(CameraSlot {
        id: "side".into(),
        name: "Side".into(),
        kind: CameraKind::Device {
            device: DEVICE.into(),
        },
        role: CameraRole::SecondView,
        view: CameraView::default(),
        beam_dimming: false,
        looks_at: None,
    });
    let there = Arc::clone(person);
    let fake = Arc::new(FakeCamera::new(
        vec![CameraInfo::new(DEVICE, DEVICE)],
        30,
        Arc::new(move |n| {
            // Every picture differs a little, as a real camera's do.
            let mut f = Frame::solid(w, h, [20 + (n % 2) as u8, 20, 20, 255]);
            if there.load(Ordering::SeqCst) {
                for y in 10..26u32 {
                    for x in 24..40u32 {
                        let i = ((y * w + x) * 4) as usize;
                        f.rgba[i..i + 3].copy_from_slice(&[90, 90, 90]);
                    }
                }
            }
            f
        }),
    ));
    let mut h = harness(editor);
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&fake) as Arc<_>));
    workspace(&mut h, "Rig");
    h.run_steps(2);
    (h, fake, projector)
}

/// The dimming the projector's window is drawn with now.
fn beam(h: &mut Harness<'static, LumapApp>, projector: &str) -> Option<Arc<BeamRaster>> {
    let scene = h.state_mut().editor.output_scene(projector).unwrap();
    scene.beam.clone()
}

/// Draws frames until the projector's dimming is as `want` says.
fn until(
    h: &mut Harness<'static, LumapApp>,
    projector: &str,
    what: &str,
    want: impl Fn(&BeamRaster) -> bool,
) -> Arc<BeamRaster> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        h.step();
        if let Some(b) = beam(h, projector).filter(|b| want(b)) {
            return b;
        }
        assert!(Instant::now() < deadline, "never {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_person_in_the_beam_is_kept_dark_and_so_is_everything_when_the_camera_stops() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, fake, projector) = room(&person);
    assert!(beam(&mut h, &projector).is_none(), "off until switched on");

    // Switched on, nothing is lit until the camera has said that nobody is there.
    click(&mut h, SWITCH);
    assert!(h.state().editor.project.camera.views[0].beam_dimming);
    assert!(beam(&mut h, &projector).is_some());
    until(&mut h, &projector, "clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });
    h.step();
    assert!(h
        .query_by_label_contains(&format!("{projector} is clear"))
        .is_some());

    // Somebody steps into the beam: the projector's pixels behind them go black, and only those.
    person.store(true, Ordering::SeqCst);
    let dimmed = until(&mut h, &projector, "dimmed there", |b| {
        b.pass(0.5, 0.5) < 0.01 && b.pass(0.05, 0.05) > 0.99
    });
    assert!(dimmed.pass(0.95, 0.95) > 0.99);
    picture_tests::picture(&mut h, "beam dimming 3 the camera's card", &[]);
    let scene = h.state_mut().editor.output_scene(&projector).unwrap();
    assert_eq!(scene.finish([1.0; 3], 0.5, 0.5), [0.0; 3]);

    // The camera stops: no light at all, at once.
    fake.fail("unplugged");
    h.step();
    let dark = beam(&mut h, &projector).unwrap();
    assert!(dark.pass(0.05, 0.05) < 0.01, "no camera, no light");

    // Switched off, the light is the show's again.
    click(&mut h, SWITCH);
    assert!(beam(&mut h, &projector).is_none());
    assert!(h.state_mut().editor.undo(), "the switch is an edit");
    assert!(h.state().editor.project.camera.views[0].beam_dimming);
}

#[test]
fn a_camera_turned_since_its_scan_or_held_off_lets_no_light_through() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, _fake, projector) = room(&person);
    h.state_mut().editor.project.camera.views[0].beam_dimming = true;
    until(&mut h, &projector, "clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });

    h.state_mut().set_camera_busy(Some("side"), true);
    h.step();
    assert!(beam(&mut h, &projector).unwrap().pass(0.5, 0.5) < 0.01);
    h.state_mut().set_camera_busy(Some("side"), false);
    until(&mut h, &projector, "clear again", |b| {
        b.data.iter().all(|v| *v == 0)
    });

    h.state_mut().editor.project.camera.views[0].view.mirror = true;
    h.step();
    assert!(beam(&mut h, &projector).unwrap().pass(0.5, 0.5) < 0.01);
    h.state_mut().editor.project.camera.views[0].view.mirror = false;

    // While lumap measures the room its patterns arrive whole.
    h.state_mut().editor.scan_pattern = Some((
        projector.clone(),
        Arc::new(Frame::solid(8, 8, [255, 255, 255, 255])),
    ));
    h.step();
    assert!(h.state().editor.beams.is_empty());
    h.state_mut().editor.scan_pattern = None;

    // A projector this camera never scanned is left alone, and the card says so.
    h.state_mut().editor.project.outputs[0].scan = None;
    h.run_steps(2);
    assert!(beam(&mut h, &projector).is_none());
    assert!(h
        .query_by_label_contains(&format!("{projector} is not protected"))
        .is_some());
    assert!(h
        .query_by_label_contains("Scan the room, to protect eyes with")
        .is_some());
}

#[test]
fn the_dark_boxes_cover_exactly_the_dark_pixels() {
    use super::super::outputs_paint::beam_boxes;
    #[rustfmt::skip]
    let data = vec![
        0, 255, 255, 0,
        0, 255, 255, 0,
        255, 0, 0, 255,
    ];
    let mut boxes = beam_boxes(&BeamRaster::new(4, 3, data).unwrap());
    boxes.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let third = 2.0 / 3.0;
    assert_eq!(
        boxes,
        vec![
            [0.0, third, 0.25, 1.0],
            [0.25, 0.0, 0.75, third],
            [0.75, third, 1.0, 1.0],
        ]
    );
    let all = beam_boxes(&lumap_session::beam::dark());
    assert_eq!(all, vec![[0.0, 0.0, 1.0, 1.0]]);
}
