//! A surface whose warp fails, or whose content has no picture, is left out of the scene; the
//! rest of its output still draws.

use super::*;
use lumap_core::project::demo_project;
use std::path::Path;

fn small_demo() -> Project {
    let mut p = demo_project();
    for o in &mut p.outputs {
        o.width = 64;
        o.height = 36;
    }
    p
}

fn sources(p: &Project) -> SourceSet {
    let (mut s, errs) = SourceSet::open(p, Path::new("."));
    assert!(errs.is_empty());
    s.poll();
    s
}

fn set_logo(p: &mut Project, corners: [Vec2; 4]) {
    let logo = p.surfaces.iter_mut().find(|s| s.id == "logo").unwrap();
    logo.warp = WarpKind::Quad(Quad { corners });
}

fn ids(scene: &Scene) -> Vec<&str> {
    scene.draws.iter().map(|d| d.id.as_str()).collect()
}

#[test]
fn a_collinear_or_concave_surface_is_left_out_and_the_others_still_draw() {
    let good = small_demo();
    let s = sources(&good);
    let mut hidden = good.clone();
    hidden
        .surfaces
        .iter_mut()
        .find(|s| s.id == "logo")
        .unwrap()
        .visible = false;
    let without_logo = crate::software::render(&Scene::build(&hidden, "right", &s, 4).unwrap());
    let with_logo = crate::software::render(&Scene::build(&good, "right", &s, 4).unwrap());
    assert_ne!(with_logo, without_logo, "the logo shows when it is sound");

    let collinear = [
        Vec2::new(0.1, 0.1),
        Vec2::new(0.5, 0.5),
        Vec2::new(0.9, 0.9),
        Vec2::new(0.3, 0.3),
    ];
    let concave = [
        Vec2::new(0.6, 0.6),
        Vec2::new(0.9, 0.6),
        Vec2::new(0.7, 0.7),
        Vec2::new(0.6, 0.9),
    ];
    for corners in [collinear, concave] {
        let mut bad = good.clone();
        set_logo(&mut bad, corners);
        let WarpKind::Quad(q) = &bad.surface("logo").unwrap().warp else {
            panic!("the logo is a corner pin");
        };
        assert!(q.tessellate(4).is_err(), "{corners:?} cannot be warped");
        let scene = Scene::build(&bad, "right", &s, 4).unwrap();
        assert_eq!(
            ids(&scene),
            ["wall-right"],
            "only the bad surface is left out"
        );
        let img = crate::software::render(&scene);
        assert_eq!(
            img, without_logo,
            "the wall draws as if the logo were hidden"
        );
        assert!(
            img.pixels().any(|px| px.0[..3] != [0, 0, 0]),
            "the projector is not black"
        );
    }
}

#[test]
fn a_bad_warp_is_told_once_and_again_after_it_has_drawn() {
    let mut p = small_demo();
    let s = sources(&p);
    let mut cache = MaskCache::default();
    let line = [Vec2::new(0.2, 0.2); 4];
    set_logo(&mut p, line);
    Scene::build_cached(&p, "right", &s, 4, &mut cache).unwrap();
    assert!(cache.warp_failed.contains("logo"));
    let again = Scene::build_cached(&p, "right", &s, 4, &mut cache).unwrap();
    assert_eq!(ids(&again), ["wall-right"]);
    assert_eq!(cache.warp_failed.len(), 1, "remembered, not told again");

    let fixed = small_demo();
    let scene = Scene::build_cached(&fixed, "right", &s, 4, &mut cache).unwrap();
    assert_eq!(ids(&scene), ["wall-right", "logo"]);
    assert!(
        cache.warp_failed.is_empty(),
        "drawn again, a later failure is told again"
    );
}

#[test]
fn a_crossfade_to_a_file_that_is_not_there_fades_to_nothing_and_never_jumps() {
    use lumap_core::project::{Source, SourceKind};
    let mut show = small_demo();
    show.sources.push(Source {
        id: "gone".into(),
        kind: SourceKind::Image {
            path: "no-such-folder/no-such-photo.png".into(),
        },
    });
    let (mut s, errors) = SourceSet::open(&show, Path::new("."));
    assert_eq!(errors.len(), 1, "it is said, to the person");
    s.poll();
    let picture =
        |show: &Project| crate::software::render(&Scene::build(show, "right", &s, 4).unwrap());
    let set = |show: &mut Project, id: &str, source: &str, opacity: f64| {
        let surface = show.surfaces.iter_mut().find(|s| s.id == id).unwrap();
        surface.source = source.into();
        surface.opacity = opacity;
        surface.warp = WarpKind::default();
    };
    let mut last = u64::MAX;
    for step in 0..=10 {
        let to = f64::from(step) / 10.0;
        // The look that goes out, under the one that comes in and has no picture.
        set(&mut show, "wall-right", "grid", 1.0 - to);
        set(&mut show, "logo", "gone", to);
        let both = picture(&show);
        let mut alone = show.clone();
        alone.surfaces.retain(|s| s.id != "logo");
        assert!(both == picture(&alone), "at {to} it adds nothing");
        let light: u64 = both
            .pixels()
            .flat_map(|p| p.0[..3].to_vec())
            .map(u64::from)
            .sum();
        assert!(light < last, "at {to} the wall only gets darker");
        last = light;
    }
    let dark = picture(&show);
    assert!(
        dark.pixels().all(|p| p.0[..3] == [0, 0, 0]),
        "the wall ends truly black"
    );
}
