//! Deterministic fake-camera and UI tests for `proof.rs` (`POST /lab/proof` and Perform's
//! *Show me how it looks* flow).

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::proof::{ProofMarkKind, PRESENCE_WAIT};
use crate::editor::scan::ScanData;
use crate::editor::{Editor, LumapApp};
use eframe::egui;
use lumap_control::lab::{Action, LabRequest, ProofCues, Reply};
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, Output, Source, SourceKind, Surface};
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame as CamFrame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::{Gray, Rgba};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn rect_quad(x0: f64, y0: f64, x1: f64, y1: f64) -> WarpKind {
    WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
    })
}

fn identity_scan(pid: &str, name: &str, dir: &std::path::Path, cw: u32, ch: u32) -> ScanData {
    let mut proj = Vec::with_capacity((cw * ch) as usize);
    for cy in 0..ch {
        for cx in 0..cw {
            proj.push([cx as f32 + 0.5, cy as f32 + 0.5]);
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: cw,
        proj_h: ch,
        proj,
        confidence: vec![220; (cw * ch) as usize],
        band: Vec::new(),
    };
    ScanData::build(
        pid,
        dir.join("scan"),
        name,
        corr,
        Gray {
            width: cw,
            height: ch,
            data: vec![220; (cw * ch) as usize],
        },
        Gray {
            width: cw,
            height: ch,
            data: vec![15; (cw * ch) as usize],
        },
        &Rgba::from_fn(cw, ch, |_, _| [20, 20, 20, 255]),
        &ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 205.0,
            bits_x: 8,
            bits_y: 8,
        },
    )
}

fn make_surface(id: &str, output: &str, source: &str, warp: WarpKind) -> Surface {
    Surface {
        id: id.into(),
        output: output.into(),
        source: source.into(),
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        blend_mode: lumap_core::project::BlendMode::default(),
        crop: lumap_core::project::Crop::default(),
        fit: lumap_core::project::Fit::default(),
        warp,
        masks: Vec::new(),
        locked: false,
        pins: Vec::new(),
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    }
}

fn make_test_project(cw: u32, ch: u32) -> lumap_core::project::Project {
    let mut proj = demo_project();
    proj.outputs = vec![Output {
        id: "left".into(),
        width: cw,
        height: ch,
        enabled: true,
        placement: None,
        blend: lumap_core::blend::EdgeBlend::default(),
        color: lumap_core::project::ColorAdjust::default(),
        overlay: None,
        scan: None,
        display: None,
    }];
    proj.sources = vec![Source {
        id: "white".into(),
        kind: SourceKind::Solid {
            color: [0.27, 0.27, 0.27, 1.0],
        },
    }];
    proj.surfaces = vec![
        make_surface(
            "good-surf",
            "left",
            "white",
            rect_quad(0.06, 0.15, 0.24, 0.65),
        ),
        make_surface(
            "off-surf",
            "left",
            "white",
            rect_quad(0.32, 0.15, 0.56, 0.65),
        ),
        make_surface(
            "zero-surf",
            "left",
            "white",
            rect_quad(0.72, 0.15, 0.92, 0.65),
        ),
    ];
    proj.cues.clear();
    proj
}

fn setup_fake_camera_app(
    cam_name: &str,
    frame: CamFrame,
    with_scan: bool,
) -> (
    LumapApp,
    Arc<FakeCamera>,
    Arc<Mutex<CamFrame>>,
    tempfile::TempDir,
) {
    let (cw, ch) = (frame.width, frame.height);
    let shown = Arc::new(Mutex::new(frame));
    let src = Arc::clone(&shown);
    let cam = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(cam_name, cam_name)],
        Arc::new(move |_| src.lock().unwrap().clone()),
    ));
    let backend: Arc<dyn lumap_sources::live_input::camera::CameraBackend> = cam.clone();

    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(make_test_project(cw, ch), None);
    e.open_outputs = vec!["left".into()];
    e.project.camera.device = cam_name.into();
    e.cameras = Arc::clone(&backend);
    e.open_new_sources();
    e.sources.insert(
        "white".into(),
        Box::new(lumap_sources::StaticSource(Arc::new(CamFrame::solid(
            16,
            16,
            [69, 69, 69, 255],
        )))),
    );
    e.sources.poll_one("white");
    e.store_cue("Dawn", 0.1);
    if with_scan {
        e.scans
            .put(identity_scan("left", cam_name, dir.path(), cw, ch));
    }

    let mut app = crate::editor::ui_tests::app(e);
    app.lab.core.dir = dir.path().to_path_buf();
    app.camera =
        crate::editor::camera::fakes::listed(crate::editor::camera::CameraHub::new(backend));
    let t0 = Instant::now();
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.camera.ensure(cam_name, t0).is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    (app, cam, shown, dir)
}

fn pump_proof(app: &mut LumapApp, cam: &FakeCamera, req: LabRequest, t0: Instant) -> Reply {
    let ctx = egui::Context::default();
    let rx = app.lab.submit(req);
    for step in 0..120 {
        cam.advance();
        let t = if step < 4 {
            t0 + Duration::from_millis(step * 60)
        } else {
            t0 + Duration::from_millis(1300 + (step - 4) * 50)
        };
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(app, &ctx, t);
        app.lab = lab;
        if let Ok(reply) = rx.try_recv() {
            return reply;
        }
    }
    panic!("proof sheet request did not complete in 120 ticks");
}

#[test]
fn proof_orders_zero_and_twelve_pixel_off_surfaces_first_with_fixes() {
    let (cw, ch) = (160u32, 90u32);
    // good-surf: [10..38, 14..58] aligned (0 px off).
    // off-surf: meant [51..90, 14..58], camera sees [63..102, 14..58] (+12 px right!).
    // zero-surf: meant [115..147, 14..58], camera sees 0 ("nothing arrived").
    let frame = CamFrame::from_fn(cw, ch, |x, y| {
        let in_good = (10..39).contains(&x) && (14..59).contains(&y);
        let in_off_shifted = (63..102).contains(&x) && (14..59).contains(&y);
        if in_good || in_off_shifted {
            [70, 70, 70, 255]
        } else {
            [15, 15, 15, 255]
        }
    });

    let (mut app, cam, _shown, _dir) = setup_fake_camera_app("proof-cam-1", frame, true);
    assert!(!app.settings.assistant.allow_photos);

    let reply = pump_proof(
        &mut app,
        &cam,
        LabRequest::Proof {
            cues: ProofCues::All,
            surfaces: Vec::new(),
        },
        Instant::now(),
    );
    let Reply::Json(json) = reply else {
        panic!("expected JSON reply, got {reply:?}");
    };
    assert_eq!(json["ok"], true);
    assert_eq!(json["mode"], "scanned");
    assert_eq!(json["photos_local_only"], true);
    assert!(
        json["sheet_png_base64"].is_null(),
        "photos must stay local unless allow_photos is enabled"
    );
    let sheet_path = std::path::PathBuf::from(json["sheet_path"].as_str().unwrap());
    assert!(sheet_path.is_file(), "proof sheet PNG should exist locally");

    let marks = json["marks"].as_array().unwrap();
    assert_eq!(marks.len(), 3);

    // Worst first: 1) zero-surf (nothing_arrived), 2) off-surf (off_edge ~12px), 3) good-surf (ok).
    assert_eq!(marks[0]["surface"], "zero-surf");
    assert_eq!(marks[0]["mark"], ProofMarkKind::NothingArrived.as_str());
    let fix0: Action = serde_json::from_value(marks[0]["fix"].clone()).unwrap();
    assert!(
        matches!(fix0, Action::ScanCloser { ref surface, .. } if surface.as_deref() == Some("zero-surf")),
        "unexpected fix for zero-surf: {fix0:?}"
    );

    assert_eq!(marks[1]["surface"], "off-surf");
    assert_eq!(marks[1]["mark"], ProofMarkKind::OffEdge.as_str());
    let offset = marks[1]["edge_offset_px"].as_f64().unwrap();
    assert!(
        (offset - 12.0).abs() <= 2.0,
        "expected ~12 px edge offset, got {offset}"
    );
    let fix1: Action = serde_json::from_value(marks[1]["fix"].clone()).unwrap();
    assert_eq!(
        fix1,
        Action::AlignCheck {
            surfaces: vec!["off-surf".into()],
            apply: true,
            auto: false,
            tolerance: None,
        }
    );

    assert_eq!(marks[2]["surface"], "good-surf");
    assert_eq!(marks[2]["mark"], ProofMarkKind::Ok.as_str());
    assert!(marks[2]["fix"].is_null());

    // Now enable Co-Pilot photo permission and verify base64 PNG is included.
    app.settings.assistant.allow_photos = true;
    let reply2 = pump_proof(
        &mut app,
        &cam,
        LabRequest::Proof {
            cues: ProofCues::Current,
            surfaces: Vec::new(),
        },
        Instant::now(),
    );
    let Reply::Json(json2) = reply2 else {
        panic!("expected JSON reply");
    };
    assert_eq!(json2["photos_local_only"], false);
    assert!(json2["sheet_png_base64"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
}

#[test]
fn proof_without_scan_degrades_gracefully_to_photos_only() {
    let frame = CamFrame::solid(64, 36, [120, 120, 120, 255]);
    let (mut app, cam, _shown, _dir) = setup_fake_camera_app("proof-cam-noscan", frame, false);

    let reply = pump_proof(
        &mut app,
        &cam,
        LabRequest::Proof {
            cues: ProofCues::All,
            surfaces: Vec::new(),
        },
        Instant::now(),
    );
    let Reply::Json(json) = reply else {
        panic!("expected JSON reply");
    };
    assert_eq!(json["ok"], true);
    assert_eq!(json["mode"], "photos_only");
    assert_eq!(json["scenes"][0]["scan_available"], false);
    assert!(json["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w.as_str().unwrap_or("").contains("photos only")));
}

#[test]
fn proof_warns_and_waits_up_to_20s_when_presence_sees_someone() {
    let frame = CamFrame::solid(64, 36, [160, 160, 160, 255]);
    let (mut app, cam, _shown, _dir) = setup_fake_camera_app("proof-cam-presence", frame, false);
    app.editor.presence.seeing_someone = true;

    let ctx = egui::Context::default();
    let rx = app.lab.submit(LabRequest::Proof {
        cues: ProofCues::Current,
        surfaces: Vec::new(),
    });
    let t0 = Instant::now();

    // Still waiting at 10 s while person is present.
    for ms in [0u64, 100, 10_000, 19_500] {
        cam.advance();
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, t0 + Duration::from_millis(ms));
        app.lab = lab;
        assert!(rx.try_recv().is_err());
    }
    assert!(app.lab.keeps_pictures(), "a proof sheet's photos are kept");
    assert!(app.editor.status.contains("20 s"));

    // Past 20 s, emits warning and captures anyway.
    let mut got = None;
    for step in 0..20u64 {
        cam.advance();
        let now =
            t0 + PRESENCE_WAIT + Duration::from_millis(step * 150 + 1500 * u64::from(step > 2));
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, now);
        app.lab = lab;
        if let Ok(r) = rx.try_recv() {
            got = Some(r);
            break;
        }
    }
    let Some(Reply::Json(json)) = got else {
        panic!("expected JSON reply");
    };
    assert_eq!(json["scenes"][0]["waited_for_clear_view"], true);
    assert!(json["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w.as_str().unwrap_or("").contains("20 s")));
}

#[test]
fn show_me_how_it_looks_button_appears_in_perform() {
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(
            |ui, a: &mut LumapApp| a.frame(ui),
            crate::editor::ui_tests::app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(4);
    h.get_by_label("Perform").click();
    h.run_steps(4);
    assert!(
        h.query_by_label("Show me how it looks").is_some(),
        "Perform must display the 'Show me how it looks' proof-sheet button"
    );
}
