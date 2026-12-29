//! Beam dimming through the real app: the switch on a second camera's card, the first-tick
//! comfort acknowledgement, per-pixel overlay dimming, same-frame mirror blocking, a person
//! a fake side camera sees in the beam, smooth return ramping, delay notes, and a camera that
//! stops (30 % overall by owner decision D1, keeping held person places dark).

#![allow(clippy::unwrap_used)]

use super::super::scan::multicam::AuxScanView;
use super::super::scan::{ScanData, ScanInfo};
use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use lumap_core::camview::CameraView;
use lumap_core::project::{CameraKind, CameraRole, CameraSlot, SourceKind};
use lumap_render::scene::BeamRaster;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SWITCH: &str = "Beam dimming with side";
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

/// Shared helper to build a room with one projector, a main and side camera scan, and a fake
/// side camera whose background luma is read from `wall_luma` (with a person box when `person`).
fn room_inner(
    person: &Arc<AtomicBool>,
    wall_luma: &Arc<AtomicU8>,
    lag_ms: u64,
    lit_white: bool,
) -> (Harness<'static, LumapApp>, Arc<FakeCamera>, String) {
    let mut editor = Editor::new(demo_project(), None);
    let projector = editor.project.outputs[0].id.clone();
    editor.project.outputs.truncate(1);
    if lit_white {
        let white_src = editor.add_source(SourceKind::Solid { color: [1.0; 4] });
        editor.project.surfaces.truncate(1);
        if let Some(s) = editor.project.surfaces.first_mut() {
            s.output = projector.clone();
            s.source = white_src;
            s.warp = WarpKind::default();
            s.masks.clear();
            s.visible = true;
            s.opacity = 1.0;
            s.level = 1.0;
        }
        editor.project.outputs[0].blend = lumap_core::blend::EdgeBlend::default();
        editor.project.master = 1.0;
        editor.project.blackout = false;
    } else {
        editor.project.surfaces.retain(|s| s.output == projector);
        editor.project.blackout = true;
    }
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
            lag_ms,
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
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    let there = Arc::clone(person);
    let bg = Arc::clone(wall_luma);
    let fake = Arc::new(FakeCamera::new(
        vec![CameraInfo::new(DEVICE, DEVICE)],
        30,
        Arc::new(move |n| {
            // Every picture differs a little, as a real camera's do.
            let base = bg.load(Ordering::SeqCst);
            let v = base.saturating_add((n % 2) as u8);
            let mut f = Frame::solid(w, h, [v, v, v, 255]);
            if there.load(Ordering::SeqCst) {
                for y in 10..26u32 {
                    for x in 24..40u32 {
                        let i = ((y * w + x) * 4) as usize;
                        f.rgba[i..i + 3].copy_from_slice(&[60, 60, 60]);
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

/// The app with one projector scanned by a main and a side camera, under blackout (wall dark).
fn room(person: &Arc<AtomicBool>) -> (Harness<'static, LumapApp>, Arc<FakeCamera>, String) {
    let wall_luma = Arc::new(AtomicU8::new(20));
    room_inner(person, &wall_luma, 50, false)
}

/// The app with a steady full-white surface so the camera can clearly judge the empty room.
fn room_lit(
    person: &Arc<AtomicBool>,
    lag_ms: u64,
) -> (
    Harness<'static, LumapApp>,
    Arc<FakeCamera>,
    String,
    Arc<AtomicU8>,
) {
    let wall_luma = Arc::new(AtomicU8::new(20));
    let (h, fake, projector) = room_inner(person, &wall_luma, lag_ms, true);
    (h, fake, projector, wall_luma)
}

/// The dimming the projector's window is drawn with now.
fn beam(h: &mut Harness<'static, LumapApp>, projector: &str) -> Option<Arc<BeamRaster>> {
    let scene = h.state_mut().editor.output_scene(projector).unwrap();
    scene.beam.clone()
}

/// Updates the simulated wall brightness seen by the fake camera from the current dimming raster.
fn sync_wall(h: &mut Harness<'static, LumapApp>, projector: &str, wall_luma: &AtomicU8) {
    let pass = beam(h, projector).map_or(1.0, |b| b.pass(0.05, 0.05));
    let luma = (20.0 + 180.0 * pass).round().clamp(0.0, 255.0) as u8;
    wall_luma.store(luma, Ordering::SeqCst);
}

/// Draws frames until the projector's dimming is as `want` says, optionally syncing wall luma.
fn until_synced(
    h: &mut Harness<'static, LumapApp>,
    projector: &str,
    wall_luma: Option<&AtomicU8>,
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
        // Let the beam worker pick up the new shown raster before the simulated wall reacts.
        std::thread::sleep(Duration::from_millis(12));
        if let Some(wl) = wall_luma {
            sync_wall(h, projector, wl);
        }
    }
}

fn until(
    h: &mut Harness<'static, LumapApp>,
    projector: &str,
    what: &str,
    want: impl Fn(&BeamRaster) -> bool,
) -> Arc<BeamRaster> {
    until_synced(h, projector, None, what, want)
}

#[test]
fn first_tick_asks_for_acknowledgement_and_second_camera_does_not() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, _fake, _projector) = room(&person);
    h.state_mut().editor.project.camera.views.push(CameraSlot {
        id: "side2".into(),
        name: "Side 2".into(),
        kind: CameraKind::Device {
            device: DEVICE.into(),
        },
        role: CameraRole::SecondView,
        view: CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    h.run_steps(2);
    assert_eq!(
        h.query_all_by_label_contains("This is a comfort, not a safety device.")
            .count(),
        2
    );

    // Ticking alone does NOT turn beam dimming on.
    click(&mut h, SWITCH);
    assert!(!h.state().editor.project.camera.views[0].beam_dimming);
    assert!(h.query_by_label("I understand").is_some());

    // Clicking "I understand" enables it and remembers the acknowledgement in Settings.
    click(&mut h, "I understand");
    assert!(h.state().editor.project.camera.views[0].beam_dimming);
    assert!(h.state().settings.beam_dimming_acknowledged);
    assert!(h.query_by_label("I understand").is_none());

    // A second camera turns on immediately without asking again.
    click(&mut h, "Beam dimming with side2");
    assert!(h.state().editor.project.camera.views[1].beam_dimming);
    assert!(h.query_by_label("I understand").is_none());
}

#[test]
fn a_person_in_the_beam_is_kept_dark_and_so_is_everything_when_the_camera_stops() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, fake, projector, wall_luma) = room_lit(&person, 50);
    assert!(beam(&mut h, &projector).is_none(), "off until switched on");

    // Switched on (after acknowledging once), nothing is lit until the camera says nobody is there.
    click(&mut h, SWITCH);
    click(&mut h, "I understand");
    assert!(h.state().editor.project.camera.views[0].beam_dimming);
    assert!(beam(&mut h, &projector).is_some());
    until_synced(&mut h, &projector, Some(&wall_luma), "clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });
    sync_wall(&mut h, &projector, &wall_luma);
    h.step();
    assert!(h
        .query_by_label_contains(&format!("{projector} is clear"))
        .is_some());

    // Somebody steps into the beam: the projector's pixels behind them go black, and only those.
    person.store(true, Ordering::SeqCst);
    let dimmed = until_synced(&mut h, &projector, Some(&wall_luma), "dimmed there", |b| {
        b.pass(0.5, 0.5) < 0.01 && b.pass(0.05, 0.05) > 0.99
    });
    assert!(dimmed.pass(0.95, 0.95) > 0.99);
    picture_tests::picture(&mut h, "beam dimming 3 the camera's card", &[]);
    let scene = h.state_mut().editor.output_scene(&projector).unwrap();
    assert_eq!(scene.finish([1.0; 3], 0.5, 0.5), [0.0; 3]);
    assert!(
        h.state_mut()
            .editor
            .undimmed_output_scene(&projector)
            .unwrap()
            .beam
            .is_none(),
        "window overlay uses undimmed scene to avoid double dimming"
    );

    // Owner decision D1: when a previously judging camera stops, the rest of the wall goes
    // to 30 % (not black), while the place where somebody stood stays dark for Hold's wait.
    fake.fail("unplugged");
    h.step();
    let lost = beam(&mut h, &projector).unwrap();
    assert!(
        lost.pass(0.05, 0.05) <= 0.30 && lost.pass(0.05, 0.05) >= 0.25,
        "lost camera dims wall to 30 % (D1), got {}",
        lost.pass(0.05, 0.05)
    );
    assert!(
        lost.pass(0.5, 0.5) < 0.01,
        "place where somebody stood stays dark when camera stops"
    );
    assert!(h
        .query_by_label_contains(crate::editor::beams::CAMERA_LOST)
        .is_some());

    // Switched off, the light is the show's again.
    click(&mut h, SWITCH);
    assert!(beam(&mut h, &projector).is_none());
    assert!(h.state_mut().editor.undo(), "the switch is an edit");
    assert!(h.state().editor.project.camera.views[0].beam_dimming);
}

#[test]
fn the_place_where_somebody_stood_stays_dark_when_camera_is_lost() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, fake, projector, wall_luma) = room_lit(&person, 50);
    h.state_mut().editor.project.camera.views[0].beam_dimming = true;
    until_synced(&mut h, &projector, Some(&wall_luma), "clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });
    person.store(true, Ordering::SeqCst);
    until_synced(&mut h, &projector, Some(&wall_luma), "person dark", |b| {
        b.pass(0.5, 0.5) < 0.01 && b.pass(0.05, 0.05) > 0.99
    });
    // Camera stops while person is held dark.
    fake.fail("unplugged");
    h.step();
    let lost = beam(&mut h, &projector).unwrap();
    assert!(lost.pass(0.5, 0.5) < 0.01, "held person stays dark");
    assert!(
        lost.pass(0.05, 0.05) <= 0.30 && lost.pass(0.05, 0.05) >= 0.25,
        "unoccupied area dims to 30 % (D1), got {}",
        lost.pass(0.05, 0.05)
    );
}

#[test]
fn returning_camera_picture_never_jumps_more_than_a_fifth_per_frame() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, _fake, projector, wall_luma) = room_lit(&person, 50);
    h.state_mut().editor.project.camera.views[0].beam_dimming = true;
    until_synced(&mut h, &projector, Some(&wall_luma), "clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });

    // Hold camera busy so it drops to 30 % (D1).
    h.state_mut().set_camera_busy(Some("side"), true);
    h.step();
    let mut prev_pass = beam(&mut h, &projector).unwrap().pass(0.5, 0.5);
    assert!(prev_pass <= 0.30);

    // Camera returns: track every frame step back to full; no frame jumps > 1/5 (0.2).
    h.state_mut().set_camera_busy(Some("side"), false);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        sync_wall(&mut h, &projector, &wall_luma);
        h.step();
        let cur_pass = beam(&mut h, &projector).unwrap().pass(0.5, 0.5);
        let jump = cur_pass - prev_pass;
        assert!(
            jump <= 0.20 + 1e-6,
            "frame jumped by {jump:.3} ({prev_pass:.3} -> {cur_pass:.3})"
        );
        prev_pass = cur_pass;
        if cur_pass > 0.99 {
            break;
        }
        assert!(Instant::now() < deadline, "never returned to full");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn card_shows_the_three_delay_sentences() {
    let _settings = settings_guard();
    for (lag_ms, needle) in [
        (
            100,
            "Light stays off people. Quick turns may still catch some.",
        ),
        (
            600,
            "This camera is 0.6 s behind: people walking are lit for a moment.",
        ),
        (
            1600,
            "This camera is 1.6 s behind. It can dim the picture after you stepped in, not before. A webcam would be quicker.",
        ),
    ] {
        let person = Arc::new(AtomicBool::new(false));
        let (mut h, _fake, projector) = room_inner(&person, &Arc::new(AtomicU8::new(20)), lag_ms, false);
        // Keep the wall dark without blackout override so `output_scene` carries the beam raster.
        h.state_mut().editor.project.blackout = false;
        h.state_mut().editor.project.master = 0.0;
        h.state_mut().editor.project.camera.views[0].beam_dimming = true;
        // Wait for at least one fresh judgement (black wall -> held at 30 %).
        until(&mut h, &projector, "judged", |b| {
            b.data.iter().all(|&v| v == lumap_session::beam::DIM_30)
        });
        h.step();
        assert!(
            h.query_by_label_contains(needle).is_some(),
            "lag {lag_ms} ms missing sentence: {needle}"
        );
    }
}

#[test]
fn a_camera_turned_since_its_scan_or_held_off_dims_to_thirty_percent_and_loading_stays_dark() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, _fake, projector, wall_luma) = room_lit(&person, 50);
    h.state_mut().editor.project.camera.views[0].beam_dimming = true;
    until_synced(&mut h, &projector, Some(&wall_luma), "clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });

    // Owner decision D1: camera held off after judging dims to 30 %.
    h.state_mut().set_camera_busy(Some("side"), true);
    h.step();
    assert!(beam(&mut h, &projector).unwrap().pass(0.5, 0.5) <= 0.30);
    h.state_mut().set_camera_busy(Some("side"), false);
    until_synced(&mut h, &projector, Some(&wall_luma), "clear again", |b| {
        b.data.iter().all(|v| *v == 0)
    });

    // Hold the beam worker back: mirroring the camera must still dim to <= 30 % in the same frame.
    h.state()
        .live
        .beams
        .worker_hold
        .store(true, Ordering::SeqCst);
    h.state_mut().editor.project.camera.views[0].view.mirror = true;
    h.step();
    assert!(
        beam(&mut h, &projector).unwrap().pass(0.5, 0.5) <= 0.30,
        "turned camera dims the beam to <= 30 % (D1) even with the worker held back"
    );
    h.state()
        .live
        .beams
        .worker_hold
        .store(false, Ordering::SeqCst);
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
        .query_by_label_contains("Scan the room, to dim the beam with")
        .is_some());
}

#[test]
fn paint_beam_dims_scene_and_overlay_by_the_same_share() {
    struct OverlayState {
        raster: Arc<BeamRaster>,
        cache: Option<(Arc<BeamRaster>, egui::TextureHandle)>,
        show_tex: Option<egui::TextureHandle>,
    }
    if let Err(e) = lumap_render::gpu::GpuContext::headless() {
        let require = std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
        assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
        eprintln!("skipping paint_beam_dims_scene_and_overlay_by_the_same_share: {e}");
        return;
    }
    let render_with = |byte: u8| {
        let state = OverlayState {
            raster: Arc::new(BeamRaster::new(4, 4, vec![byte; 16]).unwrap()),
            cache: None,
            show_tex: None,
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(64.0, 64.0))
            .build_ui_state(
                |ui, st: &mut OverlayState| {
                    let rect =
                        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(64.0, 64.0));
                    let left = egui::Rect::from_min_max(rect.min, egui::pos2(32.0, 64.0));
                    let right = egui::Rect::from_min_max(egui::pos2(32.0, 0.0), rect.max);
                    // Left half: undimmed white show texture.
                    let tex = st.show_tex.get_or_insert_with(|| {
                        let img = egui::ColorImage::filled([4, 4], egui::Color32::WHITE);
                        ui.ctx()
                            .load_texture("show", img, egui::TextureOptions::NEAREST)
                    });
                    ui.painter().image(
                        tex.id(),
                        left,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    // Right half: white flash drawn over the window.
                    ui.painter().rect_filled(right, 0.0, egui::Color32::WHITE);
                    super::super::outputs_paint::paint_beam(
                        ui,
                        rect,
                        "test",
                        &st.raster,
                        &mut st.cache,
                    );
                },
                state,
            );
        h.run_steps(2);
        h.render().unwrap()
    };

    // At 178, (255 - 178) / 255 ≈ 30.2% passes through: white (255) becomes ~77.
    let img_178 = render_with(178);
    let show_px = img_178.get_pixel(16, 32).0;
    let flash_px = img_178.get_pixel(48, 32).0;
    assert!(
        (73..=81).contains(&show_px[0]),
        "show pixel at raster 178: {show_px:?}"
    );
    assert!(
        (73..=81).contains(&flash_px[0]),
        "flash pixel at raster 178: {flash_px:?}"
    );
    assert_eq!(show_px[0], flash_px[0]);

    // At 255, both show and flash are completely black.
    let img_255 = render_with(255);
    assert_eq!(img_255.get_pixel(16, 32).0[0], 0);
    assert_eq!(img_255.get_pixel(48, 32).0[0], 0);
}

#[test]
fn party_now_keeps_beam_dimming_master_and_volume_and_warns_without_camera() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, fake, projector) = room(&person);
    h.state_mut().editor.edit(|p| p.name = "Living room".into());
    h.state_mut().editor.project.camera.views[0].beam_dimming = true;
    h.state_mut().editor.project.master = 0.5;
    h.state_mut().editor.project.music_volume = 0.3;
    h.state_mut().editor.project.blackout = false;
    h.state_mut().editor.jukebox = lumap_session::jukebox::Jukebox::new(Arc::new(
        lumap_sources::audio::player::FakeOut::new(0.0),
    ));
    h.state_mut().editor.maker = lumap_session::showmaker::ShowMaker::new(Arc::new(
        lumap_sources::audio::FakeEar::default(),
    ));
    h.state_mut().editor.start_ephemeral_remote();
    h.state_mut().panels.home = true;
    h.run_steps(2);

    click(&mut h, crate::editor::party::PARTY_NOW);
    assert!(h
        .query_by_label_contains("Beam dimming stays on, with Side.")
        .is_some());
    click(&mut h, crate::editor::party::PLAYING);
    h.run_steps(2);

    assert!(h.state().editor.party_on());
    assert!((h.state().editor.project.master - 0.5).abs() < 1e-6);
    assert!((h.state().editor.project.music_volume - 0.3).abs() < 1e-6);
    assert_eq!(h.state().editor.project.camera.views.len(), 1);
    assert!(h.state().editor.project.camera.views[0].beam_dimming);
    assert!(
        beam(&mut h, &projector).is_some(),
        "beam dimming stays active in party"
    );

    // Dropping the camera cuts the light to <= 30 % (D1).
    fake.fail("unplugged");
    h.step();
    let dark = beam(&mut h, &projector).unwrap();
    assert!(dark.pass(0.5, 0.5) <= 0.31);
}

#[test]
fn party_now_warns_when_no_beam_dimming_camera_is_configured() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, _fake, _projector) = room(&person);
    h.state_mut().editor.edit(|p| p.name = "Living room".into());
    h.state_mut().editor.project.blackout = false;
    h.state_mut().editor.jukebox = lumap_session::jukebox::Jukebox::new(Arc::new(
        lumap_sources::audio::player::FakeOut::new(0.0),
    ));
    h.state_mut().editor.maker = lumap_session::showmaker::ShowMaker::new(Arc::new(
        lumap_sources::audio::FakeEar::default(),
    ));
    h.state_mut().editor.start_ephemeral_remote();
    h.state_mut().panels.home = true;
    h.run_steps(2);

    click(&mut h, crate::editor::party::PARTY_NOW);
    assert!(h
        .query_by_label_contains("Nobody watches the beam: light can reach people's eyes.")
        .is_some());
}

/// Builds a room with a single projector whose main camera (`ScanData` itself, no `AuxScanView`)
/// watches a full-white wall. Optional `side_person` also attaches a `SecondView` fake camera.
fn main_camera_room(
    main_person: &Arc<AtomicBool>,
    side_person: Option<&Arc<AtomicBool>>,
) -> (
    Harness<'static, LumapApp>,
    String,
    Arc<AtomicU8>,
    Option<Arc<AtomicU8>>,
) {
    use lumap_sources::live_input::camera::FakeRig;
    const MAIN_DEV: &str = "Main Cam (beam test)";
    let mut editor = Editor::new(demo_project(), None);
    let projector = editor.project.outputs[0].id.clone();
    editor.project.outputs.truncate(1);
    let white_src = editor.add_source(SourceKind::Solid { color: [1.0; 4] });
    editor.project.surfaces.truncate(1);
    if let Some(s) = editor.project.surfaces.first_mut() {
        s.output = projector.clone();
        s.source = white_src;
        s.warp = WarpKind::default();
        s.masks.clear();
        s.visible = true;
        s.opacity = 1.0;
        s.level = 1.0;
    }
    editor.project.outputs[0].blend = lumap_core::blend::EdgeBlend::default();
    editor.project.master = 1.0;
    editor.project.blackout = false;
    editor.project.camera.device = MAIN_DEV.into();
    let (w, h) = CAM;
    let folder = std::env::temp_dir().join("lumap-beam-main-test");
    let lit = || Gray::from_fn(w, h, |_, _| 200);
    let unlit = || Gray::from_fn(w, h, |_, _| 20);
    let mut scan = ScanData::build(
        &projector,
        folder.clone(),
        MAIN_DEV,
        square_on(),
        lit(),
        unlit(),
        &Rgba::new(w, h),
        &lumap_vision::graycode::ScanStats::default(),
    );
    if side_person.is_some() {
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
        editor.project.camera.views.push(CameraSlot {
            id: "side".into(),
            name: "Side".into(),
            kind: CameraKind::Device {
                device: DEVICE.into(),
            },
            role: CameraRole::SecondView,
            view: CameraView::default(),
            beam_dimming: true,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
    }
    editor.project.outputs[0].scan = Some(folder.display().to_string());
    editor.scans.put(scan);
    editor.scans.note_lag(
        MAIN_DEV,
        Duration::from_millis(50),
        lumap_session::scan::times::How::Scan,
    );
    let main_bg = Arc::new(AtomicU8::new(20));
    let mp = Arc::clone(main_person);
    let mbg = Arc::clone(&main_bg);
    let main_fake = FakeCamera::new(
        vec![CameraInfo::new(MAIN_DEV, MAIN_DEV)],
        30,
        Arc::new(move |n| {
            let v = mbg.load(Ordering::SeqCst).saturating_add((n % 2) as u8);
            let mut f = Frame::solid(w, h, [v, v, v, 255]);
            if mp.load(Ordering::SeqCst) {
                for y in 12..24u32 {
                    for x in 16..28u32 {
                        let i = ((y * w + x) * 4) as usize;
                        f.rgba[i..i + 3].copy_from_slice(&[60, 60, 60]);
                    }
                }
            }
            f
        }),
    );
    let mut cams = vec![main_fake];
    let side_bg = side_person.map(|sp| {
        let sbg = Arc::new(AtomicU8::new(20));
        let sp = Arc::clone(sp);
        let sbg_c = Arc::clone(&sbg);
        cams.push(FakeCamera::new(
            vec![CameraInfo::new(DEVICE, DEVICE)],
            30,
            Arc::new(move |n| {
                let v = sbg_c.load(Ordering::SeqCst).saturating_add((n % 2) as u8);
                let mut f = Frame::solid(w, h, [v, v, v, 255]);
                if sp.load(Ordering::SeqCst) {
                    for y in 12..24u32 {
                        for x in 40..52u32 {
                            let i = ((y * w + x) * 4) as usize;
                            f.rgba[i..i + 3].copy_from_slice(&[60, 60, 60]);
                        }
                    }
                }
                f
            }),
        ));
        sbg
    });
    let rig = Arc::new(FakeRig::new(cams));
    let mut h = harness(editor);
    h.state_mut().camera = listed(CameraHub::new(rig as Arc<_>));
    workspace(&mut h, "Rig");
    h.run_steps(2);
    (h, projector, main_bg, side_bg)
}

#[test]
fn main_camera_alone_scanned_dims_somebody_and_shows_notes() {
    let _settings = settings_guard();
    let person = Arc::new(AtomicBool::new(false));
    let (mut h, projector, main_bg, _) = main_camera_room(&person, None);
    assert!(beam(&mut h, &projector).is_none());
    assert!(h
        .query_by_label_contains(lumap_session::beam::BESIDE_PROJECTOR_NOTE)
        .is_some());
    assert!(h
        .query_by_label_contains(lumap_session::beam::MAIN_CAMERA_HELD_NOTE)
        .is_some());

    click(&mut h, "Beam dimming with main");
    click(&mut h, "I understand");
    assert!(h.state().editor.project.camera.beam_dimming);
    until_synced(&mut h, &projector, Some(&main_bg), "main clear", |b| {
        b.data.iter().all(|v| *v == 0)
    });

    // Somebody steps into the left-center of the beam: main camera dims them.
    person.store(true, Ordering::SeqCst);
    let dimmed = until_synced(
        &mut h,
        &projector,
        Some(&main_bg),
        "main dimmed left",
        |b| b.pass(0.34, 0.5) < 0.01 && b.pass(0.90, 0.5) > 0.99,
    );
    assert!(dimmed.pass(0.90, 0.5) > 0.99);

    // Held by a scan/check after judging -> dims wall safely to <= 30 %.
    h.state_mut()
        .set_camera_busy(Some("Main Cam (beam test)"), true);
    h.step();
    assert!(beam(&mut h, &projector).unwrap().pass(0.90, 0.5) <= 0.30);
}

#[test]
fn two_cameras_main_and_second_view_show_the_darker_answer() {
    let _settings = settings_guard();
    let main_person = Arc::new(AtomicBool::new(false));
    let side_person = Arc::new(AtomicBool::new(false));
    let (mut h, projector, main_bg, side_bg) = main_camera_room(&main_person, Some(&side_person));
    let side_bg = side_bg.unwrap();
    h.state_mut().editor.project.camera.beam_dimming = true;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        h.step();
        if beam(&mut h, &projector).is_some_and(|b| b.data.iter().all(|v| *v == 0)) {
            break;
        }
        assert!(Instant::now() < deadline, "two cameras never cleared");
        std::thread::sleep(Duration::from_millis(12));
        sync_wall(&mut h, &projector, &main_bg);
        sync_wall(&mut h, &projector, &side_bg);
    }

    // Main sees a person on the left-center; side sees a person on the right. Darker answer wins!
    main_person.store(true, Ordering::SeqCst);
    side_person.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + Duration::from_secs(30);
    let dimmed = loop {
        h.step();
        if let Some(b) = beam(&mut h, &projector)
            .filter(|b| b.pass(0.34, 0.5) < 0.01 && b.pass(0.72, 0.5) < 0.01)
        {
            break b;
        }
        assert!(Instant::now() < deadline, "darker union never dimmed both");
        std::thread::sleep(Duration::from_millis(12));
        sync_wall(&mut h, &projector, &main_bg);
        sync_wall(&mut h, &projector, &side_bg);
    };
    assert!(dimmed.pass(0.05, 0.05) > 0.99);
    assert!(dimmed.pass(0.95, 0.95) > 0.99);
}

#[test]
fn main_beam_dimming_defaults_false_in_old_show_files() {
    let setup: lumap_core::project::CameraSetup = toml::from_str("device = \"Webcam\"").unwrap();
    assert!(!setup.beam_dimming);
    let with_on = lumap_core::project::CameraSetup {
        device: "Webcam".into(),
        beam_dimming: true,
        ..lumap_core::project::CameraSetup::default()
    };
    let text = toml::to_string(&with_on).unwrap();
    assert!(text.contains("beam_dimming = true"), "{text}");
    let back: lumap_core::project::CameraSetup = toml::from_str(&text).unwrap();
    assert!(back.beam_dimming);
}
