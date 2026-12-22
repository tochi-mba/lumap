//! *Theatre curtain* rendered end to end over another picture, drawn through `SourceSet` and
//! `Scene` by the reference renderer: shut it hides what is beneath, and open it leaves the
//! middle exactly as it is without a curtain.

#![allow(clippy::unwrap_used)]

use image::RgbaImage;
use lumap_core::looks::find;
use lumap_core::project::{demo_project, Crop, Project, SourceKind};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::path::Path;

const W: u32 = 192;
const H: u32 = 108;

/// The demo show's left projector with one plain blue surface filling it, and, when `curtain`,
/// a second one over it with the look put on as the Library puts it.
fn stage(curtain: bool) -> (Project, String) {
    let mut p = demo_project();
    let mut beneath = p.surface("wall-left").unwrap().clone();
    let output = beneath.output.clone();
    beneath.warp = WarpKind::Quad(Quad::full_frame());
    beneath.masks.clear();
    beneath.crop = Crop::default();
    let mut over = beneath.clone();
    over.id = "over".into();
    over.z = beneath.z + 1;
    let blue = beneath.source.clone();
    p.sources.iter_mut().find(|s| s.id == blue).unwrap().kind = SourceKind::Solid {
        color: [0.1, 0.3, 0.8, 1.0],
    };
    p.surfaces = vec![beneath];
    if curtain {
        p.surfaces.push(over);
        assert!(find("Theatre curtain").unwrap().apply(&mut p, "over"));
    }
    (p, output)
}

fn render(curtain: bool, t: f64) -> RgbaImage {
    let (p, output) = stage(curtain);
    let (mut sources, errs) = SourceSet::open(&p, Path::new("."));
    assert!(errs.is_empty(), "{errs:?}");
    sources.poll_at(t);
    let scene = Scene::build(&p, &output, &sources, DEFAULT_MESH_DENSITY).unwrap();
    software::render_at(&scene, W, H)
}

#[test]
fn open_the_middle_is_the_picture_beneath_and_shut_none_of_it_shows() {
    let bare = render(false, 40.0);
    let open = render(true, 40.0);
    for y in 0..H {
        for x in W / 5..W * 4 / 5 {
            assert_eq!(open.get_pixel(x, y), bare.get_pixel(x, y), "{x},{y}");
        }
    }
    assert_ne!(open.get_pixel(W / 40, H / 2), bare.get_pixel(W / 40, H / 2));
    // Shut, the picture is red cloth all over: never more blue than red.
    let shut = render(true, 5.0);
    for y in 2..H - 2 {
        for x in 2..W - 2 {
            let p = shut.get_pixel(x, y).0;
            assert!(p[2] <= p[0].saturating_add(2), "{x},{y}: {p:?}");
        }
    }
}
