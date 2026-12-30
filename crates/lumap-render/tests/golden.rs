//! Golden-image tests.
//!
//! Every case under `tests/golden/cases` is rendered by the software oracle and compared with
//! the committed PNG in `tests/golden`. Set `UPDATE_GOLDENS=1` to rewrite them. When a GPU
//! adapter is available (on CI lavapipe on Linux and DirectX 12 on Windows, a real card on a
//! workstation) the same scene is rendered with wgpu and compared with the oracle; set
//! `LUMAP_REQUIRE_GPU=1` to turn a missing adapter into a failure, as CI does on both.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, BlendMode, Fit, FitMode, Project, Surface};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::compare::{diff, diff_image, Thresholds};
use lumap_render::gpu::{preferred_backends, GpuContext, GpuRenderer};
use lumap_render::scene::{MaskCache, Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::path::{Path, PathBuf};

/// `LUMAP_REQUIRE_GPU` turns a missing adapter into a failure; an empty value counts as unset.
fn require_gpu() -> bool {
    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty())
}

/// Parses `UPDATE_GOLDENS`: only unset, empty, or `"1"` are accepted so typos fail loudly.
fn parse_update_goldens(val: Option<&std::ffi::OsStr>) -> Result<bool, String> {
    let Some(val) = val else {
        return Ok(false);
    };
    match val.to_str() {
        Some("") => Ok(false),
        Some("1") => Ok(true),
        _ => Err(format!(
            "UPDATE_GOLDENS must be unset, empty, or \"1\" (got {})",
            val.display()
        )),
    }
}

fn update_goldens() -> bool {
    parse_update_goldens(std::env::var_os("UPDATE_GOLDENS").as_deref())
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn update_goldens_only_accepts_unset_empty_or_1() {
    use std::ffi::OsStr;
    assert_eq!(parse_update_goldens(None), Ok(false));
    assert_eq!(parse_update_goldens(Some(OsStr::new(""))), Ok(false));
    assert_eq!(parse_update_goldens(Some(OsStr::new("1"))), Ok(true));
    for bad in ["0", "false", "true"] {
        let err = parse_update_goldens(Some(OsStr::new(bad))).unwrap_err();
        assert!(err.contains("UPDATE_GOLDENS"), "{bad}: {err}");
    }
}

const GOLDEN_W: u32 = 256;
const GOLDEN_H: u32 = 144;
const FULL_HD_W: u32 = 1920;
const FULL_HD_H: u32 = 1080;
const FULL_HD_CASE: &str = "post";

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden")
}

fn cases() -> Vec<(String, Project)> {
    let mut cases = vec![("demo".to_string(), demo_project())];
    let dir = golden_dir().join("cases");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for path in files {
        let name = path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".lumap.toml")
            .to_string();
        let project = Project::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(project.is_valid(), "{name}: {:?}", project.validate());
        cases.push((name, project));
    }
    cases
}

fn scenes(project: &Project) -> Vec<Scene> {
    let (mut sources, errors) = SourceSet::open(project, &golden_dir());
    assert!(errors.is_empty(), "{errors:?}");
    sources.poll();
    project
        .outputs
        .iter()
        .map(|o| Scene::build(project, &o.id, &sources, DEFAULT_MESH_DENSITY).unwrap())
        .collect()
}

fn context() -> Option<GpuContext> {
    match GpuContext::headless() {
        Ok(ctx) => Some(ctx),
        Err(e) => {
            let said = format!("no adapter: parity not proved here ({e})");
            assert!(!require_gpu(), "LUMAP_REQUIRE_GPU is set but: {said}");
            eprintln!("{said}");
            None
        }
    }
}

fn gpu() -> Option<GpuRenderer> {
    context().map(|ctx| GpuRenderer::new(ctx.device, ctx.queue))
}

/// Fails unless the GPU draws `scene` as the oracle drew it in `oracle`; gives its picture back.
fn assert_gpu_agrees(
    gpu: &mut GpuRenderer,
    scene: &Scene,
    oracle: &image::RgbaImage,
) -> image::RgbaImage {
    let actual = gpu.render_to_image(scene, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(oracle, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
    actual
}

/// Fails unless `a` and `b` differ by more than the GPU comparison forgives: otherwise a GPU
/// that left the thing under test out altogether would pass.
fn assert_comparison_would_notice(a: &image::RgbaImage, b: &image::RgbaImage) {
    let d = diff(a, b, Thresholds::GPU.tolerance).unwrap();
    assert!(!Thresholds::GPU.accepts(&d), "too small a change: {d:?}");
}

/// CI runs this once more on its own and shows what it prints ("Say which graphics adapter the
/// GPU tests ran on" in `ci.yml`, which looks for these words).
#[test]
fn the_graphics_adapter_is_of_the_kind_lumap_asks_for() {
    let Some(ctx) = context() else { return };
    let info = ctx.adapter.get_info();
    eprintln!(
        "GPU parity runs on: {} ({:?}, {:?}, driver {} {})",
        info.name, info.backend, info.device_type, info.driver, info.driver_info
    );
    // On Windows that is DirectX 12 alone, unless WGPU_BACKEND says otherwise.
    assert!(
        preferred_backends().contains(info.backend.into()),
        "{info:?}"
    );
}

#[test]
fn software_matches_goldens() {
    let update = update_goldens();
    let mut failures = Vec::new();
    for (name, project) in cases() {
        if lumap_render::room::wanted(&project) {
            // Covered end-to-end (load_scans + attach_scans + software + GPU) in lumap-session tests.
            continue;
        }
        for scene in scenes(&project) {
            let golden = golden_dir().join(format!("{name}.{}.png", scene.output_id));
            let actual = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
            if update {
                actual.save(&golden).unwrap();
                eprintln!("wrote {}", golden.display());
                continue;
            }
            if !golden.exists() {
                // Kept like a mismatch, so a new case's picture can be taken from CI's artifact.
                actual.save(golden.with_extension("actual.png")).unwrap();
                failures.push(format!("missing golden PNG: {}", golden.display()));
                continue;
            }
            let expected = image::open(&golden).unwrap().to_rgba8();
            let d =
                diff(&expected, &actual, Thresholds::EXACT.tolerance).expect("golden size matches");
            if !Thresholds::EXACT.accepts(&d) {
                actual.save(golden.with_extension("actual.png")).unwrap();
                diff_image(&expected, &actual, Thresholds::EXACT.tolerance)
                    .unwrap()
                    .save(golden.with_extension("diff.png"))
                    .unwrap();
                failures.push(format!("{}: {d:?}", golden.display()));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "golden mismatches (see *.actual.png / *.diff.png):\n{}",
        failures.join("\n")
    );
}

#[test]
fn gpu_matches_software_oracle() {
    let Some(mut gpu) = gpu() else { return };
    let mut failures = Vec::new();
    for (name, project) in cases() {
        if lumap_render::room::wanted(&project) {
            continue;
        }
        for scene in scenes(&project) {
            let oracle = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
            let actual = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
            let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
            eprintln!("{name}.{}: gpu vs software {d:?}", scene.output_id);
            if !Thresholds::GPU.accepts(&d) {
                actual
                    .save(golden_dir().join(format!("{name}.{}.gpu.actual.png", scene.output_id)))
                    .unwrap();
                diff_image(&oracle, &actual, Thresholds::GPU.tolerance)
                    .unwrap()
                    .save(golden_dir().join(format!("{name}.{}.gpu.diff.png", scene.output_id)))
                    .unwrap();
                failures.push(format!("{name}.{}: {d:?}", scene.output_id));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "GPU/software mismatches:\n{}",
        failures.join("\n")
    );
}

/// One case (`post`) rendered at 1920x1080 against its committed golden and on the GPU.
/// Existing 256x144 goldens are untouched; this full-HD check catches patches and
/// resolution-only bugs.
#[test]
fn full_hd_post_matches_golden_and_gpu() {
    let update = update_goldens();
    let path = golden_dir().join(format!("cases/{FULL_HD_CASE}.lumap.toml"));
    let project = Project::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(
        project.is_valid(),
        "{FULL_HD_CASE}: {:?}",
        project.validate()
    );
    let scene = scenes(&project).remove(0);
    assert_eq!((scene.width, scene.height), (FULL_HD_W, FULL_HD_H));
    let oracle = software::render_at(&scene, FULL_HD_W, FULL_HD_H);
    let stem = format!("{FULL_HD_CASE}.{}.{FULL_HD_W}x{FULL_HD_H}", scene.output_id);
    let golden = golden_dir().join(format!("{stem}.png"));
    if update {
        oracle.save(&golden).unwrap();
        eprintln!("wrote {}", golden.display());
    } else {
        assert_matches_exact_golden(&golden, &oracle);
    }
    let Some(mut gpu) = gpu() else { return };
    let actual = gpu.render_to_image(&scene, FULL_HD_W, FULL_HD_H).unwrap();
    let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
    eprintln!("{stem}: gpu vs software {d:?}");
    if !Thresholds::GPU.accepts(&d) {
        actual
            .save(golden_dir().join(format!("{stem}.gpu.actual.png")))
            .unwrap();
        diff_image(&oracle, &actual, Thresholds::GPU.tolerance)
            .unwrap()
            .save(golden_dir().join(format!("{stem}.gpu.diff.png")))
            .unwrap();
        panic!("{stem}: GPU/software mismatch: {d:?}");
    }
}

fn assert_matches_exact_golden(golden: &Path, actual: &image::RgbaImage) {
    if !golden.exists() {
        actual.save(golden.with_extension("actual.png")).unwrap();
        panic!("missing golden PNG: {}", golden.display());
    }
    let expected = image::open(golden).unwrap().to_rgba8();
    let d = diff(&expected, actual, Thresholds::EXACT.tolerance).expect("golden size matches");
    if !Thresholds::EXACT.accepts(&d) {
        actual.save(golden.with_extension("actual.png")).unwrap();
        diff_image(&expected, actual, Thresholds::EXACT.tolerance)
            .unwrap()
            .save(golden.with_extension("diff.png"))
            .unwrap();
        panic!("{}: {d:?}", golden.display());
    }
}

#[test]
fn a_finishing_tile_lies_the_same_way_in_both_renderers() {
    use lumap_render::tile::FinishTile;
    use std::sync::Arc;
    let Some(mut gpu) = gpu() else { return };
    for mut scene in scenes(&demo_project()) {
        let plain = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
        // Coarse and strong, so that one cell out of place is far outside the tolerance.
        let pitch = f64::from(scene.width) / 16.0;
        let text = format!("1;4;{pitch};0.5;0.5;0.5;00;8d27");
        scene.tile = Some(Arc::new(FinishTile::from_text(&text).unwrap()));
        let oracle = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
        let laid = diff(&plain, &oracle, Thresholds::GPU.tolerance).unwrap();
        assert!(!Thresholds::GPU.accepts(&laid), "the tile changed nothing");
        let actual = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
        let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
        assert!(Thresholds::GPU.accepts(&d), "{d:?}");
        // Taken off again, the same renderer draws the plain picture.
        scene.tile = None;
        let again = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
        let d = diff(&plain, &again, Thresholds::GPU.tolerance).unwrap();
        assert!(Thresholds::GPU.accepts(&d), "{d:?}");
    }
}

#[test]
fn the_beam_dimming_blacks_out_the_same_pixels_on_the_gpu_as_in_the_oracle() {
    use lumap_render::scene::BeamRaster;
    use std::sync::Arc;
    let mut scene = scenes(&demo_project()).remove(1);
    // Somebody standing in the beam: a box turned off, a feathered column beside it.
    let mask: Vec<u8> = (0..GOLDEN_W * GOLDEN_H)
        .map(|i| {
            let (x, y) = (i % GOLDEN_W, i / GOLDEN_W);
            match (x, y) {
                (40..=100, 20..=120) => 255,
                (101..=110, 20..=120) => 128,
                _ => 0,
            }
        })
        .collect();
    scene.beam = Some(Arc::new(BeamRaster::new(GOLDEN_W, GOLDEN_H, mask).unwrap()));
    let oracle = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
    for (x, y) in [(40, 20), (70, 70), (100, 120)] {
        let p = oracle.get_pixel(x, y).0;
        assert_eq!([p[0], p[1], p[2]], [0, 0, 0], "lit at ({x}, {y})");
    }
    let plain = software::render_at(&scenes(&demo_project())[1], GOLDEN_W, GOLDEN_H);
    assert_eq!(oracle.get_pixel(200, 70), plain.get_pixel(200, 70));
    let Some(mut gpu) = gpu() else { return };
    let actual = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
    for (x, y) in [(40, 20), (70, 70), (100, 120)] {
        let p = actual.get_pixel(x, y).0;
        assert_eq!([p[0], p[1], p[2]], [0, 0, 0], "the GPU lit ({x}, {y})");
    }
    // The beam goes: the same renderer draws everything again.
    scene.beam = None;
    let again = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&plain, &again, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
}

#[test]
fn a_surfaces_level_dims_its_colour_the_same_on_the_gpu_as_in_the_oracle() {
    let mut project = demo_project();
    for s in &mut project.surfaces {
        s.level = 0.35;
    }
    let dim = &scenes(&project)[1];
    let full = &scenes(&demo_project())[1];
    let (a, b) = (
        software::render_at(dim, GOLDEN_W, GOLDEN_H),
        software::render_at(full, GOLDEN_W, GOLDEN_H),
    );
    let sum = |img: &image::RgbaImage| {
        img.pixels()
            .map(|p| u64::from(p.0[0]) + u64::from(p.0[1]) + u64::from(p.0[2]))
            .sum::<u64>()
    };
    assert!(sum(&b) > 0);
    let ratio = sum(&a) as f64 / sum(&b) as f64;
    assert!((0.3..0.45).contains(&ratio), "{ratio}");
    let Some(mut gpu) = gpu() else { return };
    let actual = gpu.render_to_image(dim, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&a, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
}

#[test]
fn a_night_on_the_ambient_pieces_is_the_same_on_the_gpu_as_in_the_oracle() {
    let mut gpu = gpu();
    for linear in [false, true] {
        let mut project = demo_project();
        for s in &mut project.surfaces {
            s.id = format!("ambient-piece-{}", s.id);
        }
        // A picture with bars and one that is cut off are darkened by the same shader lines.
        let logo = project.surfaces[2].clone();
        for (mode, x) in [(FitMode::Whole, 0.05), (FitMode::Fill, 0.4)] {
            let corners = [(x, 0.1), (x + 0.3, 0.1), (x + 0.3, 0.3), (x, 0.3)];
            project.surfaces.push(Surface {
                id: format!("ambient-piece-{}", mode.name()),
                source: "bars".into(),
                z: 50,
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                fit: Fit::of(mode),
                warp: WarpKind::Quad(Quad {
                    corners: corners.map(|(x, y)| Vec2::new(x, y)),
                }),
                masks: Vec::new(),
                ..logo.clone()
            });
        }
        for o in &mut project.outputs {
            o.color.linear_light = linear;
        }
        let mut scene = scenes(&project).remove(1);
        let plain = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
        scene.lay_night_on_ambient(0.5, 0.9);
        let oracle = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
        assert_ne!(plain.as_raw(), oracle.as_raw());
        assert!(scene.draws.iter().any(|d| d.edge.is_some()), "one has bars");
        let Some(gpu) = gpu.as_mut() else { continue };
        let actual = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
        let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
        assert!(Thresholds::GPU.accepts(&d), "linear {linear}: {d:?}");
    }
}

#[test]
fn a_source_quad_is_drawn_in_perspective_the_same_on_the_gpu_as_in_the_oracle() {
    use lumap_core::geom::Vec2;
    // The whole source as a quad draws exactly what no quad does.
    let mut whole = demo_project();
    for s in &mut whole.surfaces {
        s.source_quad = Some([
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        s.crop = lumap_core::project::Crop::default();
    }
    let mut plain = demo_project();
    for s in &mut plain.surfaces {
        s.crop = lumap_core::project::Crop::default();
    }
    let a = software::render_at(&scenes(&whole)[1], GOLDEN_W, GOLDEN_H);
    let b = software::render_at(&scenes(&plain)[1], GOLDEN_W, GOLDEN_H);
    let d = diff(&a, &b, 1).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
    // A leaning part of the source: the GPU draws it as the oracle does.
    let mut leaning = demo_project();
    for s in &mut leaning.surfaces {
        s.source_quad = Some([
            Vec2::new(0.1, 0.2),
            Vec2::new(0.7, 0.05),
            Vec2::new(0.9, 0.95),
            Vec2::new(0.2, 0.8),
        ]);
    }
    let scene = &scenes(&leaning)[1];
    let expected = software::render_at(scene, GOLDEN_W, GOLDEN_H);
    assert_ne!(expected, b, "the quad changes what is drawn");
    let Some(mut gpu) = gpu() else { return };
    let actual = gpu.render_to_image(scene, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&expected, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
}

#[test]
fn a_mirrored_surface_is_drawn_the_same_on_the_gpu_as_in_the_oracle() {
    use lumap_core::warp::WarpKind;
    // Every surface of the right projector turned back to front: left and right corners
    // swapped, so each triangle winds the other way.
    let mut mirrored = demo_project();
    for s in &mut mirrored.surfaces {
        if let WarpKind::Quad(q) = &mut s.warp {
            let [a, b, c, d] = q.corners;
            q.corners = [b, a, d, c];
        }
    }
    let scene = &scenes(&mirrored)[1];
    let expected = software::render_at(scene, GOLDEN_W, GOLDEN_H);
    let plain = software::render_at(&scenes(&demo_project())[1], GOLDEN_W, GOLDEN_H);
    let lit = |img: &image::RgbaImage| img.pixels().filter(|p| p.0[..3] != [0, 0, 0]).count();
    assert!(
        lit(&expected) * 10 >= lit(&plain) * 9,
        "the oracle draws it"
    );
    assert_ne!(expected, plain, "the picture is turned round");
    let Some(mut gpu) = gpu() else { return };
    let actual = gpu.render_to_image(scene, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&expected, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
    assert!(lit(&actual) * 10 >= lit(&plain) * 9, "the GPU draws it");
}

#[test]
fn a_mirrored_mesh_is_drawn_the_same_on_the_gpu_as_in_the_oracle() {
    let bezier = Project::load(&golden_dir().join("cases/bezier.lumap.toml")).unwrap();
    let plain = software::render_at(&scenes(&bezier)[0], GOLDEN_W, GOLDEN_H);
    let mut gpu = gpu();
    // Reflected without `flip_horizontal`'s reordering, so that every triangle winds the other way.
    let mirrors: [fn(Vec2) -> Vec2; 2] =
        [|p| Vec2::new(1.0 - p.x, p.y), |p| Vec2::new(p.x, 1.0 - p.y)];
    for mirror in mirrors {
        let mut mirrored = bezier.clone();
        for s in &mut mirrored.surfaces {
            assert!(matches!(s.warp, WarpKind::Bezier(_)));
            s.warp = s.warp.map_points(mirror);
        }
        let scene = &scenes(&mirrored)[0];
        let oracle = software::render_at(scene, GOLDEN_W, GOLDEN_H);
        assert_comparison_would_notice(&plain, &oracle);
        let Some(gpu) = gpu.as_mut() else { continue };
        assert_gpu_agrees(gpu, scene, &oracle);
    }
}

#[test]
fn sharpening_without_linear_light_is_the_same_on_the_gpu_as_in_the_oracle() {
    let at = |amount: f64| {
        let mut project = demo_project();
        for o in &mut project.outputs {
            o.color.linear_light = false;
            o.color.sharpen = amount;
        }
        scenes(&project).remove(1)
    };
    let scene = at(2.0);
    let oracle = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
    let plain = software::render_at(&at(0.0), GOLDEN_W, GOLDEN_H);
    assert_comparison_would_notice(&plain, &oracle);
    let Some(mut gpu) = gpu() else { return };
    assert_gpu_agrees(&mut gpu, &scene, &oracle);
}

#[test]
fn the_night_filter_and_its_sliver_are_the_same_on_the_gpu_as_in_the_oracle() {
    use lumap_core::night::NightAppearance;
    let (warmth, max_luminance) = (0.75, 0.55);
    let mut scene = scenes(&demo_project()).remove(1);
    let plain = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
    scene.apply_night_appearance(NightAppearance {
        mix: 1.0,
        warmth,
        max_luminance,
        ..NightAppearance::default()
    });
    let evening = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
    assert_comparison_would_notice(&plain, &evening);
    // Asleep: nothing on the wall but the sliver.
    let mut asleep = scene.clone();
    asleep.draws.clear();
    asleep.add_orientation_sliver(&mut MaskCache::default(), warmth, max_luminance);
    let sliver = software::render_at(&asleep, GOLDEN_W, GOLDEN_H);
    // The sliver is dimmer than the comparison's tolerance, so it is looked at by itself.
    let only_a_warm_glimmer = |img: &image::RgbaImage| {
        let [r, g, b, _] = img.get_pixel(GOLDEN_W / 2, GOLDEN_H - 2).0;
        assert!(r > 0 && r >= g && g >= b, "no warm sliver: {r} {g} {b}");
        assert_eq!(img.get_pixel(GOLDEN_W / 2, GOLDEN_H / 2).0[..3], [0, 0, 0]);
    };
    only_a_warm_glimmer(&sliver);
    let Some(mut gpu) = gpu() else { return };
    assert_gpu_agrees(&mut gpu, &scene, &evening);
    let drawn = assert_gpu_agrees(&mut gpu, &asleep, &sliver);
    only_a_warm_glimmer(&drawn);
    let [ours, theirs] = [&sliver, &drawn].map(|img| img.get_pixel(GOLDEN_W / 2, GOLDEN_H - 2).0);
    assert!(
        (0..3).all(|c| ours[c].abs_diff(theirs[c]) <= Thresholds::EXACT.tolerance),
        "the sliver is {ours:?} in the oracle and {theirs:?} on the GPU"
    );
}

#[test]
fn a_sketch_on_a_surface_is_the_same_on_the_gpu_as_in_the_oracle() {
    use lumap_core::sketchpad::{SketchBrush, SketchStroke, SketchThickness};
    let project = demo_project();
    let mut scene = scenes(&project).remove(1);
    let plain = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
    let strokes: Vec<_> = project
        .surfaces_for_output(&scene.output_id)
        .into_iter()
        .map(|s| {
            SketchStroke::new(
                "cross",
                &s.id,
                SketchBrush::KeepSketch,
                SketchThickness::Marker,
                [0, 255, 128],
                vec![[0.1, 0.1], [0.9, 0.9], [0.9, 0.1], [0.1, 0.9]],
                "phone",
                0.0,
            )
        })
        .collect();
    scene.add_sketch_overlays(
        &project,
        &strokes,
        0.0,
        false,
        DEFAULT_MESH_DENSITY,
        &mut MaskCache::default(),
    );
    assert!(scene.draws.iter().any(|d| d.id.starts_with("sketch:")));
    let oracle = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
    assert_comparison_would_notice(&plain, &oracle);
    let Some(mut gpu) = gpu() else { return };
    assert_gpu_agrees(&mut gpu, &scene, &oracle);
}

#[test]
fn gpu_renders_are_stable_across_frames_and_sizes() {
    let Some(mut gpu) = gpu() else { return };
    let project = demo_project();
    let scene = &scenes(&project)[1];
    let a = gpu.render_to_image(scene, 128, 72).unwrap();
    let b = gpu.render_to_image(scene, 128, 72).unwrap();
    assert_eq!(
        a, b,
        "second frame reuses cached textures and must be identical"
    );
    let c = gpu.render_to_image(scene, 300, 50).unwrap();
    assert_eq!(c.dimensions(), (300, 50));
    gpu.retain_sources(|id| id == "grid");
    let d = gpu.render_to_image(scene, 128, 72).unwrap();
    assert_eq!(a, d, "re-uploading an evicted source changes nothing");
    assert_eq!(
        gpu.render_to_image(scene, 0, 0).unwrap().dimensions(),
        (1, 1)
    );
}

#[test]
fn gpu_renders_into_a_foreign_format_view() {
    let Some(mut gpu) = gpu() else { return };
    let project = demo_project();
    let scene = &scenes(&project)[0];
    let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    gpu.render_to_view(scene, &view, wgpu::TextureFormat::Bgra8UnormSrgb, 64, 32);
    gpu.render_to_view(scene, &view, wgpu::TextureFormat::Bgra8UnormSrgb, 64, 32);
}

#[test]
fn per_output_colour_gain_matches_between_gpu_and_software_oracle() {
    let mut project = demo_project();
    project.outputs[1].color.gain = [1.0, 0.76, 0.79];
    let scene = &scenes(&project)[1];
    let oracle = software::render_at(scene, GOLDEN_W, GOLDEN_H);
    let Some(mut gpu) = gpu() else { return };
    let actual = gpu.render_to_image(scene, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
}

#[test]
#[allow(clippy::too_many_lines)]
fn backdrop_ambient_piece_clears_under_text_surface_even_when_drawn_above() {
    use lumap_core::geom::Vec2;
    use lumap_core::project::{
        BlendMode, ClockFace, ColorAdjust, Crop, Fit, Output, Piece, Source, SourceKind, Surface,
    };
    use lumap_core::warp::{Quad, WarpKind};

    let mut project = Project::default();
    project.outputs.push(Output {
        id: "wall".into(),
        width: 128,
        height: 72,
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

    project.sources.push(Source {
        id: "white-bg".into(),
        kind: SourceKind::Solid {
            color: [1.0, 1.0, 1.0, 1.0],
        },
    });
    project.sources.push(Source {
        id: "blue-clock".into(),
        kind: SourceKind::Clock {
            face: ClockFace::Analog,
            seconds: false,
            hours24: true,
            color: [0.05, 0.2, 0.9, 1.0],
            glow: 0.0,
            wide: false,
        },
    });
    project.surfaces.push(Surface {
        id: "bg".into(),
        output: "wall".into(),
        source: "white-bg".into(),
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        warp: WarpKind::Quad(Quad::full_frame()),
        masks: Vec::new(),
        locked: false,
        pins: Vec::new(),
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
    project.surfaces.push(Surface {
        id: "clk".into(),
        output: "wall".into(),
        source: "blue-clock".into(),
        z: 1,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        warp: WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.3, 0.3),
                Vec2::new(0.7, 0.3),
                Vec2::new(0.7, 0.7),
                Vec2::new(0.3, 0.7),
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

    project.ambient.enabled = true;
    // Clock is added first (lower z), bright white backdrop is added AFTER (higher z),
    // yet marking backdrop=true punches a feathered hole around the clock.
    project
        .ambient
        .put(Piece::new("clock", "clk", "blue-clock"));
    let mut bg = Piece::new("backdrop", "bg", "white-bg");
    bg.backdrop = true;
    project.ambient.put(bg);

    let (mut sources, _) = SourceSet::open(&project, Path::new("."));
    sources.poll();

    let ambient_project = project.with_ambient(1.0);
    let scene = Scene::build(&ambient_project, "wall", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let img = software::render_at(&scene, 128, 72);

    // Corner outside the clock is bright white from the backdrop.
    let corner = img.get_pixel(8, 8);
    assert!(
        corner[0] > 240 && corner[1] > 240 && corner[2] > 240,
        "{corner:?}"
    );

    // Inside the clock's blank background quadrant (0.35, 0.35 -> px 45, 25), white backdrop is
    // completely cleared away rather than flooding white over the clock face.
    let inside_clock = img.get_pixel(45, 25);
    assert!(
        inside_clock[0] < 10 && inside_clock[1] < 10,
        "expected cleared dark backing inside clock quad, got {inside_clock:?}"
    );
}

#[test]
fn one_scene_is_drawn_once_for_every_window_that_shows_it() {
    let Some(mut gpu) = gpu() else { return };
    let project = demo_project();
    let scene = scenes(&project).remove(1);
    let format = lumap_render::gpu::COMPOSITE_FORMAT;
    let first = gpu.prepare("output:right", &scene, 320, 180, format);
    assert_eq!(gpu.composite_passes(), 1);
    // The next frame's copy of the same scene, and two previews smaller than the window.
    assert_eq!(
        gpu.prepare("output:right", &scene.clone(), 320, 180, format),
        first
    );
    assert_eq!(
        gpu.prepare_preview("preview:right", &scene, 256, 144, format),
        first
    );
    assert_eq!(
        gpu.prepare_preview("stage:right", &scene, 128, 72, format),
        first
    );
    assert_eq!(gpu.composite_passes(), 1);
    // A projector's own window is never painted from a composite of another size.
    gpu.prepare("output:copy", &scene, 160, 90, format);
    assert_eq!(gpu.composite_passes(), 2);
    // A fade changes the post pass alone.
    let mut faded = scene.clone();
    faded.post.master = 0.5;
    assert_ne!(gpu.prepare("output:right", &faded, 320, 180, format), first);
    assert_eq!(gpu.composite_passes(), 2);
    // A new frame from a source is a new picture.
    let mut moved = faded.clone();
    let frame = (*moved.draws[0].frame).clone();
    moved.draws[0].frame = std::sync::Arc::new(frame);
    gpu.prepare("output:right", &moved, 320, 180, format);
    assert_eq!(gpu.composite_passes(), 3);
    // What is reused is what would have been drawn.
    let oracle = software::render_at(&faded, GOLDEN_W, GOLDEN_H);
    gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
    let actual = gpu.render_to_image(&faded, GOLDEN_W, GOLDEN_H).unwrap();
    let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).unwrap();
    assert!(Thresholds::GPU.accepts(&d), "{d:?}");
}

#[test]
fn a_still_preview_is_not_blurred_again() {
    use lumap_core::optics::{BlurField, RoomOptics};
    use lumap_render::focus::gpu::FocusBlur;
    use std::sync::Arc;
    let Some(ctx) = context() else { return };
    let mut gpu = GpuRenderer::new(ctx.device.clone(), ctx.queue.clone());
    let mut blur = FocusBlur::new(ctx.device, ctx.queue);
    let format = lumap_render::gpu::COMPOSITE_FORMAT;
    let optics = |px| {
        Arc::new(RoomOptics::from_blur(BlurField {
            width: 1,
            height: 1,
            px: vec![Some(px)],
        }))
    };
    let soft = optics(8.0);
    let scene = scenes(&demo_project()).remove(1);
    for _ in 0..3 {
        blur.prepare_scene(&mut gpu, "focus:a", &scene, [128, 72], &soft, 1.0, format);
    }
    assert_eq!(blur.reductions(), 1);
    let mut dark = scene.clone();
    dark.post.master = 0.2;
    blur.prepare_scene(&mut gpu, "focus:a", &dark, [128, 72], &soft, 1.0, format);
    assert_eq!(blur.reductions(), 2, "a fade is a new picture");
    blur.prepare_scene(
        &mut gpu,
        "focus:a",
        &dark,
        [128, 72],
        &optics(20.0),
        1.0,
        format,
    );
    assert_eq!(blur.reductions(), 3, "new optics make a new target");
}

#[test]
fn a_source_no_picture_uses_any_more_leaves_the_graphics_card() {
    use std::time::{Duration, Instant};
    let Some(mut gpu) = gpu() else { return };
    let scene = scenes(&demo_project()).remove(1);
    let format = lumap_render::gpu::COMPOSITE_FORMAT;
    let mut own = scene.clone();
    own.draws[0].source_id = "overlay:gone".into();
    let start = Instant::now();
    gpu.prepare("output:a", &own, 64, 36, format);
    assert!(gpu.held_sources().any(|id| id == "overlay:gone"));
    // Half a minute of pictures without it, a tenth of a second apart.
    for i in 1..=300 {
        gpu.sweep(start + Duration::from_millis(100 * i));
        gpu.prepare("output:a", &scene, 64, 36, format);
    }
    assert!(!gpu.held_sources().any(|id| id == "overlay:gone"));
    assert!(gpu.held_sources().any(|id| id == scene.draws[0].source_id));
}
