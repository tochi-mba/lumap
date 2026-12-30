//! Whole scans through a main camera and an extra camera that lag by different amounts: the
//! extra camera is paced by its own measured lag, and one that freezes half way is left out
//! while the scan finishes with the main camera.

#![allow(clippy::unwrap_used)]

use super::tests::{editor_with, CH, CW, PH, PW};
use super::*;
use crate::camera::fakes::eventually;
use crate::camera::CameraHub;
use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig, FrameFn};
use lumap_vision::studio::{self, CameraModel, Room};
use std::sync::Mutex;

type Shown = Arc<Mutex<Vec<Option<Arc<Frame>>>>>;

/// A camera of a flat wall that, at its frame `n`, shows what the projector showed `behind`
/// frames earlier (black before the scan).
fn wall_camera(name: &str, shown: &Shown, behind: usize) -> FakeCamera {
    let room = Room::flat_wall(PW, PH, CW, CH);
    let cam = CameraModel {
        width: CW,
        height: CH,
        ..CameraModel::default()
    };
    let history = Arc::clone(shown);
    let photos: Mutex<std::collections::HashMap<usize, Frame>> = Mutex::default();
    let frames: FrameFn = Arc::new(move |n| {
        let up = (n as usize)
            .checked_sub(behind)
            .and_then(|tick| history.lock().unwrap().get(tick).cloned().flatten());
        let key = up.as_ref().map_or(0, |f| Arc::as_ptr(f) as usize);
        let mut photos = photos.lock().unwrap();
        photos
            .entry(key)
            .or_insert_with(|| {
                let gray = up.as_ref().map_or_else(
                    || Gray::new(PW, PH),
                    |f| {
                        Gray::from_rgba(&Rgba {
                            width: f.width,
                            height: f.height,
                            data: f.rgba.clone(),
                        })
                    },
                );
                let img = studio::photograph_numbered(&room, &gray, &cam, n);
                Frame {
                    width: img.width,
                    height: img.height,
                    rgba: img.data,
                }
            })
            .clone()
    });
    FakeCamera::stepped(vec![CameraInfo::new(name, name)], frames)
}

/// Scans projector `p` with `main` (9 frames behind) and a side camera (31 frames behind,
/// about a second); `freeze_at` stops the side camera's pictures once that many patterns are
/// photographed.
fn two_camera_scan(main: &str, side: &str, freeze_at: Option<usize>) -> (ScanSession, Editor) {
    let shown: Shown = Arc::default();
    let rig = Arc::new(FakeRig::new(vec![
        wall_camera(main, &shown, 9),
        wall_camera(side, &shown, 31),
    ]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let mut editor = editor_with("p");
    editor.project.camera.views.push(CameraSlot {
        id: "side".into(),
        name: "Side camera".into(),
        kind: CameraKind::Device {
            device: side.into(),
        },
        role: CameraRole::SecondView,
        view: CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    let dir = tempfile::tempdir().unwrap();
    editor.path = Some(dir.path().join("show.lumap.toml"));
    let start = Instant::now();
    // Both cameras are running before the clock starts, as Pre-Flight leaves them.
    for name in [main, side] {
        assert!(eventually(|| hub.ensure(name, start).is_some()));
    }
    let mut session = ScanSession::start(
        Kind::Full,
        &editor,
        &["p".into()],
        main,
        editor.scan_root(),
        start,
    );
    let mut now = start;
    for _ in 0..40_000 {
        shown
            .lock()
            .unwrap()
            .push(editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f)));
        rig.camera(0).advance();
        if freeze_at.is_none_or(|n| session.frame < n) {
            rig.camera(1).advance();
        }
        session.tick(&mut editor, &mut hub, now);
        if matches!(session.phase(), Phase::Adjust(_)) {
            session.accept();
        }
        now += Duration::from_millis(33);
        if session.finished() {
            break;
        }
        if *session.phase() == Phase::Decoding {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    assert_eq!(session.adopt(&mut editor), 1);
    (session, editor)
}

#[test]
fn two_cameras_are_each_paced_by_their_own_measured_lag() {
    let (session, editor) =
        two_camera_scan("main cam (pacing test)", "side cam (pacing test)", None);
    // The main camera runs about 330 ms behind; the side camera about a second.
    let main = session.lag().unwrap();
    assert!(
        (Duration::from_millis(250)..Duration::from_millis(500)).contains(&main),
        "main lag {main:?}"
    );
    let extras = session.extra_cameras();
    assert_eq!(extras.len(), 1);
    assert_eq!(extras[0].lost, None);
    let side = extras[0].lag.unwrap();
    assert!(
        (Duration::from_millis(900)..Duration::from_millis(1400)).contains(&side),
        "side lag {side:?}"
    );
    assert!(session.lost_cameras().is_empty());
    // Photographed only once its own lag had passed, the side camera decodes the wall: a
    // camera a second behind photographed on the main camera's clock would read stale stripes.
    let scan = editor.scans.get("p").unwrap();
    let view = scan.views.get("side").unwrap();
    assert!(view.stats.valid_fraction > 0.5, "{:?}", view.stats);
    assert!((900..1400).contains(&view.lag_ms), "{}", view.lag_ms);
    assert!(scan.stats.coverage > 0.5, "{:?}", scan.stats);
    // Both lags are kept for Camera Setup's readouts.
    assert_eq!(editor.scans.lag("main cam (pacing test)"), Some(main));
    assert_eq!(editor.scans.lag("side cam (pacing test)"), Some(side));
}

#[test]
fn a_scan_that_loses_its_extra_camera_half_way_still_finishes() {
    let (session, editor) = two_camera_scan(
        "main cam (dropout test)",
        "side cam (dropout test)",
        Some(8),
    );
    let lost = session.lost_cameras();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(
        lost[0].starts_with("Side camera was left out"),
        "{}",
        lost[0]
    );
    assert!(session.problems().is_empty(), "{:?}", session.problems());
    // The main camera's scan is whole; the lost camera adds nothing to it.
    let scan = editor.scans.get("p").unwrap();
    assert!(scan.stats.coverage > 0.5, "{:?}", scan.stats);
    assert!(scan.views.is_empty());
}
