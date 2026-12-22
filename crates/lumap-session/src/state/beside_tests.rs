#![allow(clippy::unwrap_used)]

use super::super::{Editor, Selection};
use super::STEP_PX;
use lumap_core::geom::Vec2;
use lumap_core::project::demo_project;

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

fn first_point(e: &Editor, id: &str) -> Vec2 {
    e.project.surface(id).unwrap().warp.points()[0]
}

/// How far `b` is from `a`, in pixels of the projector of `a`.
fn apart(e: &Editor, a: &str, b: &str) -> (f64, f64) {
    let output = &e.project.surface(a).unwrap().output;
    let o = e.project.output(output).unwrap();
    let d = first_point(e, b) - first_point(e, a);
    (d.x * f64::from(o.width), d.y * f64::from(o.height))
}

fn one_step(d: (f64, f64)) -> bool {
    (d.0 - STEP_PX).abs() < 1e-6 && (d.1 - STEP_PX).abs() < 1e-6
}

#[test]
fn a_new_surface_lands_beside_the_one_it_would_cover_and_is_the_only_one_selected() {
    let mut e = editor();
    let first = e.add_surface("left").unwrap();
    e.select_surface("wall-left", true);
    let second = e.add_surface("left").unwrap();
    assert!(one_step(apart(&e, &first, &second)));
    let third = e.add_surface("left").unwrap();
    assert!(one_step(apart(&e, &second, &third)));
    assert_eq!(e.selected_surfaces(), [third.clone()]);
    assert_eq!(e.status, format!("Added {third}. Ctrl+Z takes it back."));
    assert!(e.undo());
    assert!(e.project.surface(&third).is_none());
}

#[test]
fn copies_land_beside_the_originals() {
    let mut e = editor();
    let copy = e.duplicate_surface("logo").unwrap();
    assert!(one_step(apart(&e, "logo", &copy)));
    assert_eq!(e.status, "Added logo-copy. Ctrl+Z takes it back.");
    // The place beside the original is taken now.
    let again = e.duplicate_surface("logo").unwrap();
    assert!(one_step(apart(&e, &copy, &again)));

    e.select_surface("logo", false);
    e.select_surface("wall-right", true);
    let steps = e.history.undo_len();
    let copies = e.duplicate_selected_surfaces();
    assert_eq!(copies.len(), 2);
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(e.status, "Added 2 surfaces. Ctrl+Z takes them back.");
    assert_ne!(
        first_point(&e, "wall-right"),
        first_point(&e, "wall-right-copy")
    );
}

#[test]
fn pasted_surfaces_go_beside_the_originals_in_one_step_and_are_selected() {
    let mut e = editor();
    e.set_locked("logo", true);
    let clips: Vec<_> = ["logo", "wall-right"]
        .iter()
        .map(|id| e.project.surface(id).unwrap().clone())
        .collect();
    let steps = e.history.undo_len();
    let ids = e.paste_surfaces(&clips, "right");
    assert_eq!(ids, ["logo-copy", "wall-right-copy"]);
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(e.selected_surfaces(), ids);
    assert!(!e.is_locked("logo-copy"), "a copy can be moved");
    assert!(one_step(apart(&e, "logo", "logo-copy")));

    // Nothing is in the way on the other projector.
    let there = e.paste_surfaces(&clips[..1], "left");
    assert_eq!(e.project.surface(&there[0]).unwrap().output, "left");
    assert_eq!(first_point(&e, &there[0]), first_point(&e, "logo"));

    e.enter_show_mode();
    assert!(e.paste_surfaces(&clips, "right").is_empty());
    assert!(e.paste_surfaces(&[], "right").is_empty());
}

#[test]
fn undo_steps_are_named_in_words() {
    use super::super::step_words::change_words;
    assert_eq!(
        change_words("/surface/logo/opacity"),
        "Change opacity of logo"
    );
    assert_eq!(change_words("/surface/logo/visible"), "Show or hide logo");
    assert_eq!(
        change_words("/output/left/blend/gamma"),
        "Change blend gamma of left"
    );
    assert_eq!(change_words("/show/go_guard"), "Change go guard");
    assert_eq!(change_words("/music/volume"), "Change music volume");

    let mut e = editor();
    e.selection = Selection::None;
    let warp = e.project.surface("logo").unwrap().warp.clone();
    let shift = Vec2::new(0.01, 0.0);
    e.set_warp("logo", warp.map_points(|p| p + shift));
    e.commit();
    assert_eq!(e.undo_name(), Some("Move logo"));
    let first = warp.points()[0];
    let bent = warp.map_points(|p| if p == first { p + shift * 3.0 } else { p });
    e.set_warp("logo", bent);
    e.commit();
    assert_eq!(e.undo_name(), Some("Move corners of logo"));
}
