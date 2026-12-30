//! A picture on a surface of another shape: what lands where, worked out by hand, and the
//! same from the graphics card. `tests/golden/cases/media-fit.lumap.toml` is the picture of it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use image::RgbaImage;
use lumap_core::geom::Vec2;
use lumap_core::project::{
    BlendMode, Crop, Fit, FitMode, Output, Project, Source, SourceKind, Surface,
};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::compare::{diff, Thresholds};
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::{Frame, FrameSource, SourceSet};
use std::path::Path;
use std::sync::Arc;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

/// A picture that is only itself.
struct Still(Arc<Frame>);

impl FrameSource for Still {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(self.0.clone())
    }
}

/// Red at the top third, green in the middle, blue below.
fn stripes(width: u32, height: u32) -> Frame {
    Frame::from_fn(width, height, |_, y| match y * 3 / height {
        0 => RED,
        1 => GREEN,
        _ => BLUE,
    })
}

/// A 320 by 180 projector whose light is a blue back wall under one surface.
fn show(corners: [(f64, f64); 4], fit: Fit) -> Project {
    let solid = |id: &str, color| Source {
        id: id.into(),
        kind: SourceKind::Solid { color },
    };
    let output: Output = small_output();
    let warp = WarpKind::Quad(Quad {
        corners: corners.map(|(x, y)| Vec2::new(x, y)),
    });
    let back = lumap_core::project::demo_project().surfaces[0].clone();
    let back = Surface {
        id: "back".into(),
        output: "wall".into(),
        source: "blue".into(),
        z: 0,
        opacity: 1.0,
        level: 1.0,
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        source_quad: None,
        warp: WarpKind::Quad(Quad::full_frame()),
        masks: Vec::new(),
        ..back
    };
    let photo = Surface {
        id: "photo".into(),
        source: "photo".into(),
        z: 1,
        fit,
        warp,
        ..back.clone()
    };
    Project {
        name: "fit".into(),
        outputs: vec![output],
        sources: vec![
            solid("blue", [0.0, 0.0, 0.5, 1.0]),
            solid("photo", [0.0, 0.0, 0.0, 1.0]),
        ],
        surfaces: vec![back, photo],
        ..Project::default()
    }
}

fn small_output() -> Output {
    let mut output = lumap_core::project::demo_project().outputs[0].clone();
    output.id = "wall".into();
    (output.width, output.height) = (320, 180);
    output.blend = lumap_core::blend::EdgeBlend::none();
    output.color = lumap_core::project::ColorAdjust {
        gamma: 1.0,
        ..lumap_core::project::ColorAdjust::default()
    };
    output.placement = None;
    output.overlay = None;
    output.scan = None;
    output
}

/// The show as the reference draws it, after the graphics card has drawn the same.
fn drawn(project: &Project, photo: Frame) -> RgbaImage {
    let (mut sources, errors) = SourceSet::open(project, Path::new("."));
    assert!(errors.is_empty(), "{errors:?}");
    sources.insert("photo".into(), Box::new(Still(Arc::new(photo))));
    sources.poll();
    let scene = Scene::build(project, "wall", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let soft = software::render(&scene);
    match GpuContext::headless() {
        Ok(ctx) => {
            let mut gpu = GpuRenderer::new(ctx.device, ctx.queue);
            let hard = gpu
                .render_to_image(&scene, soft.width(), soft.height())
                .unwrap();
            let d = diff(&soft, &hard, Thresholds::GPU.tolerance).unwrap();
            assert!(Thresholds::GPU.accepts(&d), "the card differs: {d:?}");
        }
        Err(e) => {
            let must = std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
            assert!(!must, "LUMAP_REQUIRE_GPU is set but: {e}");
            eprintln!("skipping the graphics card: {e}");
        }
    }
    soft
}

fn at(image: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let p = image.get_pixel(x, y).0;
    [p[0], p[1], p[2]]
}

fn rgb(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

const FULL: [(f64, f64); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];

#[test]
fn a_square_picture_shown_whole_on_a_wide_wall_is_180_pixels_wide_between_black_bars() {
    // 180 of 320 pixels, so the picture runs from column 70 to column 250.
    let image = drawn(&show(FULL, Fit::of(FitMode::Whole)), stripes(240, 240));
    for y in [10, 90, 170] {
        assert_eq!(at(&image, 0, y), BLACK, "a true black bar at the left");
        assert_eq!(at(&image, 67, y), BLACK);
        assert_eq!(at(&image, 252, y), BLACK);
        assert_eq!(at(&image, 319, y), BLACK);
    }
    for x in [72, 160, 247] {
        assert_eq!(at(&image, x, 30), rgb(RED), "column {x}");
        assert_eq!(at(&image, x, 90), rgb(GREEN), "column {x}");
        assert_eq!(at(&image, x, 150), rgb(BLUE), "column {x}");
    }
}

#[test]
fn the_bars_of_a_blended_surface_let_what_is_behind_through() {
    let mut project = show(FULL, Fit::of(FitMode::Whole));
    let behind = at(
        &drawn(&show(FULL, Fit::of(FitMode::Whole)), clear()),
        160,
        90,
    );
    for mode in [BlendMode::Add, BlendMode::Screen, BlendMode::Multiply] {
        project.surfaces[1].blend_mode = mode;
        let image = drawn(&project, stripes(240, 240));
        for x in [0, 66, 253, 319] {
            assert_eq!(at(&image, x, 90), behind, "{mode:?}, column {x}");
        }
        assert_ne!(at(&image, 160, 90), behind, "{mode:?}");
    }
}

#[test]
fn the_bars_of_a_see_through_picture_hide_nothing() {
    // The bars are as see-through as the picture's nearest edge. A drawing on a clear ground
    // hides nothing beside it, and a pane of half-clear black goes on to the ends.
    let whole = show(FULL, Fit::of(FitMode::Whole));
    let behind = at(&drawn(&whole, clear()), 160, 90);
    let badge = Frame::from_fn(240, 240, |x, y| {
        let middle = (80..160).contains(&x) && (80..160).contains(&y);
        if middle {
            GREEN
        } else {
            [0, 0, 0, 0]
        }
    });
    let image = drawn(&whole, badge);
    assert_eq!(at(&image, 160, 90), rgb(GREEN));
    for x in [5, 75, 245, 315] {
        assert_eq!(at(&image, x, 90), behind, "column {x}");
    }
    let image = drawn(&whole, Frame::solid(240, 240, [0, 0, 0, 128]));
    assert_eq!(at(&image, 5, 90), at(&image, 160, 90));
    assert_ne!(at(&image, 5, 90), BLACK);
}

#[test]
fn what_the_crop_left_out_does_not_show_at_the_edge() {
    // The left half is green and the right half red. Cropped to the left half and shown whole,
    // no column has any red in it.
    let mut project = show(FULL, Fit::of(FitMode::Whole));
    project.surfaces[1].crop = Crop {
        w: 0.5,
        ..Crop::default()
    };
    let image = drawn(
        &project,
        Frame::from_fn(20, 10, |x, _| if x < 10 { GREEN } else { RED }),
    );
    assert_eq!(at(&image, 160, 90), rgb(GREEN));
    for x in 0..320 {
        assert_eq!(at(&image, x, 90)[0], 0, "column {x}");
    }
}

/// A picture with nothing in it.
fn clear() -> Frame {
    Frame::solid(240, 240, [0, 0, 0, 0])
}

#[test]
fn a_square_picture_filling_a_wide_wall_keeps_its_scale_and_the_part_above_the_middle() {
    // 0.5625 of its height shows, from (1 - 0.5625) * 0.42 = 0.18375 down. So red ends (1/3 - 0.18375) / 0.5625 = 0.266 of the way down
    // (line 47.9) and blue begins (2/3 - 0.18375) / 0.5625 = 0.8585 down (line 154.5).
    let image = drawn(&show(FULL, Fit::of(FitMode::Fill)), stripes(240, 240));
    for x in [1, 160, 318] {
        assert_eq!(at(&image, x, 44), rgb(RED), "column {x}");
        assert_eq!(at(&image, x, 52), rgb(GREEN), "column {x}");
        assert_eq!(at(&image, x, 150), rgb(GREEN), "column {x}");
        assert_eq!(at(&image, x, 158), rgb(BLUE), "column {x}");
    }
}

#[test]
fn a_surface_that_only_fades_leaves_its_bars_as_solid_as_its_picture() {
    let mut project = show(FULL, Fit::of(FitMode::Whole));
    project.surfaces[1].opacity = 0.5;
    let image = drawn(&project, Frame::solid(240, 240, BLACK_PICTURE));
    let (bar, picture) = (at(&image, 5, 90), at(&image, 160, 90));
    assert_eq!(bar, picture, "a black picture and its bars cover alike");
    assert!(
        bar[2] > 40,
        "half of the blue behind is still there: {bar:?}"
    );
}

const BLACK_PICTURE: [u8; 4] = [0, 0, 0, 255];

#[test]
fn stretch_is_what_it_always_was() {
    let stretched = drawn(&show(FULL, Fit::default()), stripes(240, 240));
    for x in [1, 160, 318] {
        assert_eq!(at(&stretched, x, 57), rgb(RED));
        assert_eq!(at(&stretched, x, 63), rgb(GREEN));
        assert_eq!(at(&stretched, x, 123), rgb(BLUE));
    }
}

#[test]
fn a_picture_shrunk_a_lot_has_no_seam_at_its_edge_on_either_renderer() {
    // A big picture on a small door reads its small copies: the edge must not pick another one.
    let door = [(0.4, 0.1), (0.5, 0.1), (0.5, 0.9), (0.4, 0.9)];
    let image = drawn(
        &show(door, Fit::of(FitMode::Whole)),
        Frame::solid(2048, 2048, GREEN),
    );
    // The door is 32 pixels wide and 144 high: the picture is its middle 32 lines, 74 to 106.
    assert_eq!(at(&image, 144, 90), rgb(GREEN));
    assert_eq!(at(&image, 144, 76), rgb(GREEN));
    assert_eq!(at(&image, 144, 70), BLACK);
    assert_eq!(at(&image, 144, 110), BLACK);
}

#[test]
fn a_leaning_wall_is_drawn_the_same_by_both() {
    let leaning = [(0.05, 0.1), (0.8, 0.25), (0.8, 0.75), (0.05, 0.95)];
    for mode in [FitMode::Fill, FitMode::Whole] {
        for toward_next in [0.0, 0.5] {
            let fit = Fit {
                toward_next,
                ..Fit::of(mode)
            };
            let img = drawn(&show(leaning, fit), stripes(240, 160));
            let lit = img
                .pixels()
                .filter(|p| p.0[0] > 40 || p.0[1] > 40)
                .count();
            assert!(
                lit > 500,
                "expected non-empty leaning wall render for {mode:?}/{toward_next}, got {lit} lit pixels"
            );
        }
    }
}

#[test]
fn one_picture_on_two_surfaces_of_different_shapes_is_whole_on_both() {
    let mut project = show(
        [(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.0, 1.0)],
        Fit::of(FitMode::Whole),
    );
    // The left half is 160 by 180: the picture is 160 lines high, 10 to 170. The strip on the
    // right is 160 by 45: 45 columns, 217.5 to 262.5.
    let mut strip = project.surfaces[1].clone();
    strip.id = "strip".into();
    strip.warp = WarpKind::Quad(Quad {
        corners: [(0.5, 0.0), (1.0, 0.0), (1.0, 0.25), (0.5, 0.25)].map(|(x, y)| Vec2::new(x, y)),
    });
    project.surfaces.push(strip);
    let image = drawn(&project, Frame::solid(200, 200, GREEN));
    assert_eq!(at(&image, 80, 5), BLACK);
    assert_eq!(at(&image, 80, 15), rgb(GREEN));
    assert_eq!(at(&image, 5, 90), rgb(GREEN));
    assert_eq!(at(&image, 210, 20), BLACK);
    assert_eq!(at(&image, 240, 20), rgb(GREEN));
    assert_eq!(at(&image, 270, 20), BLACK);
}
