//! Integration coverage for the room snow dome.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use lumap_core::geom::Vec2;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::demo_project;
use lumap_core::snow_dome::{read_snow_dome, DomeParticleKind};
use lumap_session::room::snow_dome::{apply_snow_dome, snow_dome_for_surface, take_off_snow_dome};
use lumap_session::room::Runtime;
use lumap_session::Editor;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};
use lumap_vision::physics::snow_dome::{DomeGeometry, SnowDomeSim};
use lumap_vision::Rgba;
use std::time::{Duration, Instant};

fn motion_pad(g: f32) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([9, 8, 7, 6, 5, 4]),
        slot: 0,
        rumble_slot: None,
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            motion: true,
            accel: [0.0, g, 0.0],
            ..GamepadState::default()
        },
    }
}

#[test]
fn apply_and_take_off_work_with_mapped_outline_alone_and_undo_cleanly() {
    let mut editor = Editor::new(demo_project(), None);
    let before = editor.project.clone();
    let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
    assert!(snow_dome_for_surface(&editor.project, "logo").is_some());

    let mut rt = Runtime::default();
    rt.sync(&mut editor, None);
    editor.sources.poll_now();
    let frame = editor.sources.frame(&dome_id).unwrap();
    assert_eq!((frame.width, frame.height), (640, 360));
    assert!(frame.rgba.chunks_exact(4).any(|p| p[3] > 0));

    assert!(take_off_snow_dome(&mut editor, "logo"));
    assert!(snow_dome_for_surface(&editor.project, "logo").is_none());
    assert!(editor.undo());
    assert!(snow_dome_for_surface(&editor.project, "logo").is_some());
    assert!(editor.undo());
    assert_eq!(editor.project, before);
}

#[test]
fn controller_shake_throws_dome_particles_up_within_tenth_of_a_second() {
    let mut editor = Editor::new(demo_project(), None);
    let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
    let mut rt = Runtime::default();

    let mut t = 0.0;
    for _ in 0..180 {
        rt.sync(&mut editor, None);
        t += 1.0 / 30.0;
        editor.sources.poll_at(t);
    }
    let before = editor.sources.frame(&dome_id).unwrap().clone();
    let lit_before = before.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
    assert!(lit_before > 0);

    let t0 = Instant::now();
    for i in 0..50u64 {
        let g = if i % 10 < 5 { 2.5 } else { 0.5 };
        editor.set_pads_at(&[motion_pad(g)], t0 + Duration::from_millis(i * 10));
    }
    assert_eq!(editor.game.pads.motion.shakes, 1);

    let mut upper_lit_before = 0usize;
    for y in 0..(before.height / 3) {
        for x in 0..before.width {
            let off = (y as usize * before.width as usize + x as usize) * 4;
            if before.rgba[off + 3] > 40 {
                upper_lit_before += 1;
            }
        }
    }
    for _ in 0..3 {
        rt.sync(&mut editor, None);
        t += 1.0 / 30.0;
        editor.sources.poll_at(t);
    }
    let after = editor.sources.frame(&dome_id).unwrap();
    let mut upper_lit_after = 0usize;
    for y in 0..(after.height / 3) {
        for x in 0..after.width {
            let off = (y as usize * after.width as usize + x as usize) * 4;
            if after.rgba[off + 3] > 40 {
                upper_lit_after += 1;
            }
        }
    }
    assert_ne!(before.rgba, after.rgba);
    assert!(upper_lit_after >= upper_lit_before);
}

#[test]
fn hand_passing_through_and_rule_param_shake_trigger_dome() {
    let mut editor = Editor::new(demo_project(), None);
    let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
    let mut rt = Runtime::default();
    let mut t = 0.0;
    for _ in 0..30 {
        rt.sync(&mut editor, None);
        t += 1.0 / 30.0;
        editor.sources.poll_at(t);
    }
    let f0 = editor.sources.frame(&dome_id).unwrap().clone();

    editor
        .hand_cursor
        .insert("left".into(), (Vec2::new(0.5, 0.5), false));
    rt.sync(&mut editor, None);
    t += 1.0 / 30.0;
    editor.sources.poll_at(t);
    let f1 = editor.sources.frame(&dome_id).unwrap();
    assert_ne!(f0.rgba, f1.rgba);

    editor
        .project
        .apply_patch(&ParamPatch {
            address: ParamAddress::parse(&format!("/source/{dome_id}/shake")).unwrap(),
            value: ParamValue::Bool(true),
        })
        .unwrap();
    assert_eq!(
        read_snow_dome(&editor.project, &dome_id)
            .unwrap()
            .shake_nonce,
        1
    );
}

#[test]
#[ignore = "generates visual proof PNG into Downloads/lumap visuals"]
fn generate_dome_over_your_mug_visual_preview() {
    let (pw, ph) = (480u32, 320u32);
    let mug = vec![[0.39, 0.50], [0.61, 0.52], [0.60, 0.78], [0.40, 0.78]];
    let geom = DomeGeometry::build(pw, ph, &mug, 1.6, &[], None);
    let mut sim = SnowDomeSim::new(geom.clone(), DomeParticleKind::Snow, false, 2026);

    for _ in 0..210 {
        sim.step(1.0 / 30.0);
    }
    let mut before_rgba = Rgba::default();
    sim.render(&mut before_rgba, [1.0; 4]);

    sim.shake();
    for _ in 0..2 {
        sim.step(1.0 / 30.0);
    }
    let mut after_rgba = Rgba::default();
    sim.render(&mut after_rgba, [1.0; 4]);

    let gap = 16u32;
    let out_w = pw * 2 + gap;
    let mut img = image::RgbaImage::new(out_w, ph);
    let paint_panel = |img: &mut image::RgbaImage, ox: u32, overlay: &Rgba| {
        for y in 0..ph {
            for x in 0..pw {
                let fx = f64::from(x) + 0.5;
                let fy = f64::from(y) + 0.5;
                let (mut br, mut bg, mut bb) = if fy > geom.base_y {
                    (26.0, 20.0, 16.0)
                } else {
                    let v = 1.0
                        - 0.35
                            * ((fx / f64::from(pw) - 0.5).powi(2)
                                + (fy / f64::from(ph) - 0.5).powi(2));
                    (18.0 * v, 21.0 * v, 28.0 * v)
                };
                if geom.is_object(fx, fy) {
                    let shade =
                        0.75 + 0.35 * (1.0 - ((fx - geom.cx) / (geom.rx * 0.5)).abs()).max(0.0);
                    (br, bg, bb) = (56.0 * shade, 48.0 * shade, 44.0 * shade);
                }
                let idx = (y as usize * pw as usize + x as usize) * 4;
                let sr = f64::from(overlay.data[idx]);
                let sg = f64::from(overlay.data[idx + 1]);
                let sb = f64::from(overlay.data[idx + 2]);
                let sa = f64::from(overlay.data[idx + 3]) / 255.0;
                let r = (br + sr * sa).min(255.0).round() as u8;
                let g = (bg + sg * sa).min(255.0).round() as u8;
                let b = (bb + sb * sa).min(255.0).round() as u8;
                img.put_pixel(ox + x, y, image::Rgba([r, g, b, 255]));
            }
        }
    };
    paint_panel(&mut img, 0, &before_rgba);
    paint_panel(&mut img, pw + gap, &after_rgba);
    for y in 0..ph {
        for x in pw..(pw + gap) {
            img.put_pixel(x, y, image::Rgba([10, 12, 16, 255]));
        }
    }
    // LUMAP_VISUAL_OUT, or Downloads/lumap visuals in the home folder of whoever runs it.
    let path = std::env::var_os("LUMAP_VISUAL_OUT")
        .map_or_else(
            || {
                std::env::var_os("USERPROFILE")
                    .or_else(|| std::env::var_os("HOME"))
                    .map_or_else(std::env::temp_dir, std::path::PathBuf::from)
                    .join("Downloads")
                    .join("lumap visuals")
            },
            std::path::PathBuf::from,
        )
        .join("room-parts")
        .join("dome_over_your_mug.png");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    img.save(&path).unwrap();
}
