//! End-to-end render and GPU parity checks covering all 21 Scenes, all 7 Illusions,
//! all 45+ LOOKS through `SourceSet` + `Scene`, and combined `RoomOptics` simulation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use image::RgbaImage;
use lumap_core::geom::Vec2;
use lumap_core::looks::LOOKS;
use lumap_core::optics::{BlurField, RoomOptics};
use lumap_core::project::{
    BlendMode, ColorAdjust, Crop, Fit, GeneratorCategory, GeneratorKind, Output, Project, Source,
    SourceKind, Surface,
};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::compare::{diff, Thresholds};
use lumap_render::focus;
use lumap_render::focus::gpu::FocusBlur;
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::path::Path;
use std::sync::Arc;

fn require_gpu() -> bool {
    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty())
}

fn gpu_context() -> Option<GpuContext> {
    match GpuContext::headless() {
        Ok(ctx) => Some(ctx),
        Err(e) => {
            assert!(!require_gpu(), "LUMAP_REQUIRE_GPU is set but: {e}");
            eprintln!("skipping GPU parity check: {e}");
            None
        }
    }
}

fn single_surface_project(source: Source) -> Project {
    let mut project = Project {
        name: "parity".into(),
        ..Project::default()
    };
    project.outputs.push(Output {
        id: "wall".into(),
        width: 320,
        height: 180,
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        color: ColorAdjust {
            gamma: 1.0,
            ..ColorAdjust::default()
        },
        placement: None,
        overlay: None,
        scan: None,
        display: None,
    });
    let sid = source.id.clone();
    project.sources.push(source);
    project.surfaces.push(Surface {
        id: "main".into(),
        output: "wall".into(),
        source: sid,
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        warp: WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.08, 0.08),
                Vec2::new(0.92, 0.08),
                Vec2::new(0.92, 0.92),
                Vec2::new(0.08, 0.92),
            ],
        }),
        masks: Vec::new(),
        locked: false,
        pins: Vec::new(),
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
    project
}

fn render_soft_and_optional_gpu(
    project: &Project,
    w: u32,
    h: u32,
    gpu: Option<&mut GpuRenderer>,
) -> RgbaImage {
    let (mut sources, errs) = SourceSet::open(project, Path::new("."));
    assert!(errs.is_empty(), "{errs:?}");
    sources.poll();
    let scene = Scene::build(project, "wall", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let soft = software::render_at(&scene, w, h);
    let non_black = soft
        .pixels()
        .filter(|p| p.0[0] > 4 || p.0[1] > 4 || p.0[2] > 4)
        .count();
    assert!(
        non_black > 20,
        "rendered frame is blank for {}",
        project.name
    );
    if let Some(renderer) = gpu {
        let actual = renderer.render_to_image(&scene, w, h).unwrap();
        let d = diff(&soft, &actual, Thresholds::GPU.tolerance).unwrap();
        assert!(Thresholds::GPU.accepts(&d), "GPU mismatch: {d:?}");
    }
    soft
}

#[test]
fn all_21_scenes_and_7_illusions_render_nonblank_and_match_gpu() {
    let scenes_list: Vec<GeneratorKind> = GeneratorKind::ALL
        .iter()
        .copied()
        .filter(|k| k.category() == GeneratorCategory::Scenes)
        .collect();
    let illusions_list: Vec<GeneratorKind> = GeneratorKind::ALL
        .iter()
        .copied()
        .filter(|k| k.category() == GeneratorCategory::Illusions)
        .collect();
    assert!(
        scenes_list.len() >= 21,
        "found {} scenes",
        scenes_list.len()
    );
    assert!(
        illusions_list.len() >= 7,
        "found {} illusions",
        illusions_list.len()
    );

    let mut gpu = gpu_context().map(|c| GpuRenderer::new(c.device, c.queue));
    for kind in scenes_list.into_iter().chain(illusions_list) {
        let project = single_surface_project(Source {
            id: format!("gen-{}", kind.label()),
            kind: SourceKind::Generator {
                pattern: kind,
                speed: 1.0,
                color: [1.0, 1.0, 1.0, 1.0],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        });
        let a = render_soft_and_optional_gpu(&project, 96, 54, gpu.as_mut());
        let b = render_soft_and_optional_gpu(&project, 96, 54, None);
        assert_eq!(a, b, "determinism failed for {kind:?}");
    }
}

#[test]
fn all_45_looks_render_end_to_end_through_source_set_and_scene() {
    assert!(LOOKS.len() >= 57, "found {} LOOKS", LOOKS.len());
    let mut gpu = gpu_context().map(|c| GpuRenderer::new(c.device, c.queue));
    for look in LOOKS {
        let project = single_surface_project(Source {
            id: look.source_id(),
            kind: look.source_kind(),
        });
        let img = render_soft_and_optional_gpu(&project, 64, 36, gpu.as_mut());
        assert_eq!(img.dimensions(), (64, 36));
    }
}

#[test]
fn combined_room_optics_blur_shadow_washout_gpu_parity() {
    let (w, h) = (96u32, 64u32);
    let sharp = RgbaImage::from_fn(w, h, |x, y| {
        let v = if (x + y) % 2 == 0 { 220 } else { 30 };
        image::Rgba([v, v / 2, 240 - v / 2, 255])
    });
    let cw = 16u32;
    let ch = 12u32;
    let n = (cw * ch) as usize;
    let mut blur = BlurField {
        width: cw,
        height: ch,
        px: vec![Some(0.0); n],
    };
    let mut light = vec![1.0_f32; n];
    let mut ambient = vec![0.0_f32; n];
    for y in 0..ch {
        for x in 0..cw {
            let i = (y * cw + x) as usize;
            if x >= cw / 2 {
                blur.px[i] = Some(14.0);
                light[i] = 0.45;
                ambient[i] = 0.25;
            }
        }
    }
    let optics = Arc::new(RoomOptics::new(blur, light, ambient));
    let cpu = focus::simulate(&sharp, &optics, 1.0);
    // Sharp side stays bright/high-contrast; shadowed+washed right side lifts black floor & softens.
    assert_ne!(cpu.get_pixel(10, 10), cpu.get_pixel(75, 10));
    assert!(cpu.get_pixel(75, 10).0[0] >= 55);

    let Some(ctx) = gpu_context() else { return };
    let mut focus_gpu = FocusBlur::new(ctx.device, ctx.queue);
    let actual = focus_gpu.simulate_image(&sharp, &optics, 1.0).unwrap();
    let d = diff(&cpu, &actual, 26).unwrap();
    assert!(d.max <= 28, "GPU vs CPU RoomOptics diff too high: {d:?}");
}
