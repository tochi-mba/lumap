//! Pictures that take turns on a surface: whichever is up is drawn, and one changes softly into
//! the next.

use super::*;
use lumap_core::project::{demo_project, Source, Turns};
use std::path::Path;

/// The demo's right projector, small, with a red and a blue picture taking turns on its wall
/// and nothing else.
fn show(blend_mode: BlendMode) -> (Project, SourceSet) {
    let mut p = demo_project();
    for o in &mut p.outputs {
        o.width = 64;
        o.height = 36;
        o.blend = EdgeBlend::none();
        o.color = ColorAdjust::default();
    }
    p.surfaces.retain(|s| s.id == "wall-right");
    for (id, color) in [
        ("red", [1.0, 0.0, 0.0, 1.0]),
        ("blue", [0.0, 0.0, 1.0, 1.0]),
    ] {
        p.sources.push(Source {
            id: id.into(),
            kind: SourceKind::Solid { color },
        });
    }
    p.sources.push(Source {
        id: "both".into(),
        kind: SourceKind::Turns(Turns::new(vec!["red".into(), "blue".into()], 8.0, 0.0)),
    });
    p.surfaces[0].source = "both".into();
    p.surfaces[0].blend_mode = blend_mode;
    let (s, errs) = SourceSet::open(&p, Path::new("."));
    assert!(errs.is_empty());
    (p, s)
}

fn at(p: &Project, s: &mut SourceSet, time: f64) -> Scene {
    s.poll_at(time);
    Scene::build(p, "right", s, 4).unwrap()
}

/// The middle of the picture, as the reference renderer draws it.
fn middle(scene: &Scene) -> [u8; 4] {
    crate::software::render(scene).get_pixel(32, 18).0
}

#[test]
fn whichever_picture_is_up_is_drawn_and_nothing_else() {
    let (p, mut s) = show(BlendMode::Normal);
    for (time, source) in [(1.0, "red"), (9.0, "blue"), (17.0, "red")] {
        let scene = at(&p, &mut s, time);
        assert_eq!(scene.draws.len(), 1, "at {time}");
        assert_eq!(scene.draws[0].id, "wall-right");
        assert_eq!(scene.draws[0].source_id, source, "at {time}");
    }
}

#[test]
fn one_picture_changes_softly_into_the_next_and_the_light_never_dips() {
    let (p, mut s) = show(BlendMode::Normal);
    let scene = at(&p, &mut s, 7.25);
    let names: Vec<_> = scene.draws.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(names, ["wall-right", "wall-right+next"]);
    let [r, _, b, _] = middle(&scene);
    assert!(
        (120..=135).contains(&r) && (120..=135).contains(&b),
        "{r} {b}"
    );
    for step in 0..=15 {
        let [r, _, b, _] = middle(&at(&p, &mut s, 6.5 + f64::from(step) * 0.1));
        let light = u32::from(r) + u32::from(b);
        assert!(light >= 235, "step {step}: {r} and {b}");
    }
}

#[test]
fn a_surface_mixed_into_what_is_behind_it_is_never_brighter_than_one_picture() {
    let (p, mut s) = show(BlendMode::Add);
    let scene = at(&p, &mut s, 7.25);
    assert!((scene.draws[0].opacity - 0.5).abs() < 1e-9);
    assert!((scene.draws[1].opacity - 0.5).abs() < 1e-9);
}
