//! *Somebody's in there* rendered end to end: put on a door the way the Library puts it, drawn
//! through `SourceSet` and `Scene` by the reference renderer. The door is black all over, the
//! light falls round it, and a door whose bottom is past the projector's picture gets no light
//! along the floor.

#![allow(clippy::unwrap_used)]

use image::RgbaImage;
use lumap_core::behind_door::{behind_id, sides};
use lumap_core::geom::Vec2;
use lumap_core::looks::find;
use lumap_core::project::{
    BlendMode, ColorAdjust, Crop, Fit, Output, Project, Source, SourceKind, Surface,
};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::path::Path;

const W: u32 = 320;
const H: u32 = 180;

/// One projector and a door on it from `top` to `bottom` down the picture, the look put on.
fn door(top: f64, bottom: f64) -> Project {
    let mut p = Project {
        name: "door".into(),
        ..Project::default()
    };
    p.outputs.push(Output {
        id: "wall".into(),
        width: W,
        height: H,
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
    p.sources.push(Source {
        id: "white".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    p.surfaces.push(Surface {
        id: "door".into(),
        output: "wall".into(),
        source: "white".into(),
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
                Vec2::new(0.42, top),
                Vec2::new(0.58, top),
                Vec2::new(0.58, bottom),
                Vec2::new(0.42, bottom),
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
    assert!(find("Somebody's in there").unwrap().apply(&mut p, "door"));
    p
}

fn render(p: &Project) -> RgbaImage {
    let (mut sources, errs) = SourceSet::open(p, Path::new("."));
    assert!(errs.is_empty(), "{errs:?}");
    sources.poll();
    let scene = Scene::build(p, "wall", &sources, DEFAULT_MESH_DENSITY).unwrap();
    software::render_at(&scene, W, H)
}

/// The brightest of red, green and blue at `(x, y)` (0 to 1 across and down).
fn at(img: &RgbaImage, x: f64, y: f64) -> u8 {
    let p = img.get_pixel(
        ((x * f64::from(W)) as u32).min(W - 1),
        ((y * f64::from(H)) as u32).min(H - 1),
    );
    p.0[0].max(p.0[1]).max(p.0[2])
}

/// The brightest pixel in a box (0 to 1 across and down).
fn brightest(img: &RgbaImage, x: (f64, f64), y: (f64, f64)) -> u8 {
    let mut most = 0;
    for py in (y.0 * f64::from(H)) as u32..(y.1 * f64::from(H)).min(f64::from(H)) as u32 {
        for px in (x.0 * f64::from(W)) as u32..(x.1 * f64::from(W)) as u32 {
            let p = img.get_pixel(px, py);
            most = most.max(p.0[0].max(p.0[1]).max(p.0[2]));
        }
    }
    most
}

#[test]
fn a_door_in_the_picture_is_black_with_light_all_round_and_most_under_it() {
    let p = door(0.2, 0.75);
    assert_eq!(sides::off(&p, "door"), [false; 4]);
    let img = render(&p);
    // The whole door face, in from its edges by a pixel, is black.
    assert_eq!(brightest(&img, (0.43, 0.57), (0.215, 0.74)), 0);
    // Light just outside every side, and under it.
    assert!(at(&img, 0.5, 0.765) > 20, "under: {}", at(&img, 0.5, 0.765));
    assert!(brightest(&img, (0.38, 0.42), (0.4, 0.6)) > 10, "left");
    assert!(brightest(&img, (0.58, 0.62), (0.4, 0.6)) > 10, "right");
    assert!(brightest(&img, (0.45, 0.55), (0.16, 0.2)) > 5, "top");
    // And none far from the door.
    assert_eq!(brightest(&img, (0.0, 0.2), (0.0, 1.0)), 0);
}

#[test]
fn a_door_whose_bottom_is_past_the_picture_has_no_floor_light_and_still_lit_sides() {
    let p = door(0.3, 1.05);
    assert_eq!(sides::off(&p, "door"), [false, false, true, false]);
    let light = p.surface(&behind_id("door")).unwrap();
    assert_eq!(light.masks.len(), 1);
    let img = render(&p);
    assert_eq!(
        brightest(&img, (0.43, 0.57), (0.315, 1.0)),
        0,
        "the door is black"
    );
    assert!(
        brightest(&img, (0.38, 0.42), (0.5, 0.8)) > 10,
        "the sides are lit"
    );
    assert!(
        brightest(&img, (0.45, 0.55), (0.25, 0.3)) > 5,
        "the top is lit"
    );
    // Its light's surface reaches past the picture, and the picture is all there is.
    assert_eq!(img.dimensions(), (W, H));
}
