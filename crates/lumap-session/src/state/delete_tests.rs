//! Delete takes what is named and nothing else, says so, and one Undo brings all of it back.

use super::THREE_POINTS;
use crate::state::{Editor, Selection};
use lumap_core::project::{demo_project, SourceKind, TestPattern};
use std::time::{Duration, Instant};

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

fn surface(id: &str, mask: Option<usize>) -> Selection {
    Selection::Surface {
        id: id.into(),
        mask,
    }
}

#[test]
fn escape_lets_go_of_every_surface_so_delete_then_takes_nothing() {
    let mut e = editor();
    e.select_surface("wall-right", false);
    e.select_surface("logo", true);
    e.press_escape(Instant::now(), Duration::from_secs(2));
    assert!(e.selected_surfaces().is_empty());
    let before = e.project.clone();
    assert!(!e.delete_selection());
    assert_eq!(e.project, before);
}

#[test]
fn surfaces_picked_before_it_do_not_go_with_a_cut_out_content_or_a_projector() {
    // Three things selected with "wall-right" left over from an earlier multi-selection.
    let mut e = editor();
    e.selection = surface("logo", Some(0));
    e.extra_selected = vec!["wall-right".into()];
    assert!(e.delete_selection());
    assert!(e.project.surface("wall-right").is_some());
    assert!(e.project.surface("logo").unwrap().masks.is_empty());

    let mut e = editor();
    let spare = e.add_source(SourceKind::TestPattern {
        pattern: TestPattern::Bars,
    });
    e.selection = Selection::Source(spare.clone());
    e.extra_selected = vec!["wall-right".into()];
    assert!(e.delete_selection());
    assert!(e.project.source(&spare).is_none());
    assert!(e.project.surface("wall-right").is_some());

    let mut e = editor();
    e.selection = Selection::Output("left".into());
    e.extra_selected = vec!["wall-right".into()];
    assert!(e.delete_selection());
    assert!(e.project.output("left").is_none());
    assert!(e.project.surface("wall-right").is_some());
}

#[test]
fn only_whole_surfaces_stay_selected_together() {
    let mut e = editor();
    for alone in [
        Selection::None,
        Selection::Output("left".into()),
        Selection::Source("grid".into()),
        surface("logo", Some(0)),
    ] {
        e.selection = alone;
        e.extra_selected = vec!["wall-right".into()];
        e.tidy_selection();
        assert!(e.extra_selected.is_empty(), "{:?}", e.selection);
    }
    e.selection = surface("logo", None);
    e.extra_selected = vec!["wall-right".into()];
    e.tidy_selection();
    assert_eq!(e.extra_selected, ["wall-right"]);
}

#[test]
fn every_delete_says_what_went_and_one_undo_brings_all_of_it_back() {
    let mut e = editor();
    let before = e.project.clone();
    assert!(e.delete_surfaces(&["logo".into(), "wall-left".into(), "ghost".into()]));
    assert_eq!(
        e.status,
        "Deleted logo and 1 more. Ctrl+Z brings them back."
    );
    assert!(e.undo());
    assert_eq!(e.project, before);

    assert!(e.delete_surfaces(&["logo".into()]));
    assert_eq!(e.status, "Deleted logo. Ctrl+Z brings it back.");
    assert!(e.undo());
    assert_eq!(e.project, before);

    // A nudge that is still open is a step of its own: Undo of the delete keeps it.
    let mut masks = e.project.surface("logo").unwrap().masks.clone();
    masks[0].points[0].x += 0.01;
    assert!(e.set_masks("logo", masks));
    let nudged = e.project.clone();
    assert!(e.delete_cut_out("logo", 0));
    assert_eq!(
        e.status,
        "Deleted a cut-out of logo. Ctrl+Z brings it back."
    );
    assert!(e.undo());
    assert_eq!(e.project, nudged);
}

#[test]
fn deleting_another_cut_out_leaves_the_same_one_selected() {
    let mut e = editor();
    e.add_mask("wall-left");
    e.add_mask("wall-left");
    assert_eq!(e.selection, surface("wall-left", Some(1)));
    assert!(e.delete_cut_out("wall-left", 0));
    assert_eq!(e.selection, surface("wall-left", Some(0)));
    assert!(!e.delete_cut_out("wall-left", 5));
    assert_eq!(e.selection, surface("wall-left", Some(0)));
    assert!(e.delete_cut_out("wall-left", 0));
    assert_eq!(e.selection, surface("wall-left", None));
}

#[test]
fn undo_opens_the_window_of_a_deleted_projector_again_and_only_undo_does() {
    let mut e = editor();
    e.open_outputs = vec!["left".into()];
    let placed = e.project.output("left").unwrap().placement.clone();
    assert!(e.delete_projector("left"));
    assert!(e.open_outputs.is_empty());
    assert!(e.undo());
    assert_eq!(e.open_outputs, ["left"]);
    assert_eq!(e.project.output("left").unwrap().placement, placed);
    assert!(e.redo());
    assert!(e.open_outputs.is_empty());
    assert!(e.undo());
    assert_eq!(e.open_outputs, ["left"]);

    // One whose window was shut comes back shut.
    e.open_outputs.clear();
    assert!(e.delete_projector("left"));
    assert!(e.undo());
    assert!(e.open_outputs.is_empty());

    // A new projector that gets the old one's name opens no window by itself.
    e.open_outputs = vec!["left".into()];
    assert!(e.delete_projector("left"));
    let mut new = demo_project().output("left").unwrap().clone();
    new.placement = None;
    e.edit(|p| p.outputs.push(new));
    assert!(e.open_outputs.is_empty());
}

#[test]
fn a_projector_is_asked_about_and_stays_during_a_show() {
    let mut e = editor();
    e.ask_to_delete_projector("ghost");
    assert_eq!(e.ask_delete_projector, None);
    e.ask_to_delete_projector("left");
    assert_eq!(e.ask_delete_projector.as_deref(), Some("left"));
    assert!(e.project.output("left").is_some(), "asking deletes nothing");

    e.ask_delete_projector = None;
    e.enter_show_mode();
    let refused = "Not during a show. Leave show mode first.";
    e.status.clear();
    e.ask_to_delete_projector("left");
    assert_eq!(e.status, refused);
    assert_eq!(e.ask_delete_projector, None);
    e.status.clear();
    assert!(!e.delete_projector("left"));
    assert_eq!(e.status, refused);
    assert!(e.project.output("left").is_some());
}

#[test]
fn a_cut_out_of_three_points_keeps_them_and_says_why() {
    let mut e = editor();
    e.add_mask("wall-left");
    assert!(e.delete_mask_vertex("wall-left", 0, 0));
    let before = e.project.clone();
    e.status.clear();
    assert!(!e.delete_mask_vertex("wall-left", 0, 0));
    assert_eq!(e.status, THREE_POINTS);
    assert_eq!(e.project, before);
}
