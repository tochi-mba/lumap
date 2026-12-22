//! Every way an edit reaches a surface, tried on a locked one: it stays as it was, there is no
//! new step to undo, and the status line says why.

use super::super::{AlignOp, Selection};
use super::*;
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_core::project::{demo_project, Fit, FitMode};
use lumap_core::warp::{Quad, WarpKind};

const SAID: &str = "logo is locked. Press L to unlock it.";

/// The demo show with the logo, which has a cut-out, chosen, locked and off the edges.
fn locked() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.set_warp(
        "logo",
        WarpKind::Quad(Quad {
            corners: [(0.2, 0.2), (0.6, 0.25), (0.55, 0.7), (0.25, 0.6)]
                .map(|(x, y)| Vec2::new(x, y)),
        }),
    );
    e.commit();
    e.select_surface("logo", false);
    e.set_locked("logo", true);
    e
}

/// Runs `edit` on the locked logo and on the same logo unlocked: it changes only the second.
fn only_unlocked(what: &str, edit: impl Fn(&mut Editor)) {
    let mut e = locked();
    let before = e.project.clone();
    let steps = e.history.undo_len();
    e.status.clear();
    edit(&mut e);
    assert_eq!(e.project, before, "{what} changed a locked surface");
    assert_eq!(e.history.undo_len(), steps, "{what} left a step to undo");
    assert_eq!(e.status, SAID, "{what}");

    e.set_locked("logo", false);
    let before = e.project.clone();
    edit(&mut e);
    assert_ne!(e.project, before, "{what} works on an unlocked surface");
}

#[test]
fn every_edit_of_a_locked_surfaces_shape_is_refused_with_one_sentence() {
    only_unlocked("Fill the whole picture", |e| {
        e.set_warp("logo", WarpKind::default());
        e.commit();
    });
    for op in [
        AlignOp::FlipHorizontal,
        AlignOp::FlipVertical,
        AlignOp::RotateQuarter,
        AlignOp::FitOutput,
        AlignOp::Centre,
        AlignOp::MatchSourceAspect,
    ] {
        only_unlocked(&format!("{op:?}"), |e| {
            e.align("logo", op);
        });
        only_unlocked(&format!("{op:?} of all"), |e| {
            e.align_selected(op);
        });
    }
    only_unlocked("a Precise field", |e| {
        e.set_param("/surface/logo/corner/2/x", ParamValue::Number(0.9));
        e.commit();
    });
    only_unlocked("an arrow key or a drag of all", |e| {
        e.translate_selected_surfaces(Vec2::new(0.01, 0.0));
        e.commit();
    });
    only_unlocked("a new cut-out", |e| e.add_mask("logo"));
    only_unlocked("a cut-out's new point", |e| {
        e.insert_mask_vertex("logo", 0, 0, Vec2::new(0.5, 0.5));
    });
    only_unlocked("Delete", Editor::delete_selection);
}

#[test]
fn delete_on_a_locked_surfaces_cut_out_keeps_it_chosen() {
    let mut e = locked();
    let chosen = Selection::Surface {
        id: "logo".into(),
        mask: Some(0),
    };
    e.selection = chosen.clone();
    let before = e.project.clone();
    e.delete_selection();
    assert_eq!(e.project, before);
    assert_eq!(e.selection, chosen);
    assert_eq!(e.status, SAID);
}

#[test]
fn deleting_several_leaves_the_locked_one_there_and_chosen() {
    let mut e = locked();
    e.select_surface("wall-left", true);
    e.delete_selection();
    assert!(e.project.surface("wall-left").is_none());
    assert!(e.project.surface("logo").is_some());
    assert_eq!(e.selected_surfaces(), ["logo"]);
    assert_eq!(e.status, SAID);
    assert!(e.undo(), "one step");
    assert!(e.project.surface("wall-left").is_some());
}

#[test]
fn aligning_several_changes_the_others_and_names_the_locked_one() {
    let mut e = locked();
    e.select_surface("wall-left", true);
    let logo = e.project.surface("logo").unwrap().clone();
    let wall = e.project.surface("wall-left").unwrap().warp.clone();
    assert!(e.align_selected(AlignOp::FlipHorizontal));
    assert_eq!(*e.project.surface("logo").unwrap(), logo);
    assert_ne!(e.project.surface("wall-left").unwrap().warp, wall);
    assert_eq!(
        e.status,
        "logo is locked and stays as it is. Press Unlock all to change it."
    );
}

#[test]
fn a_locked_surface_still_takes_what_it_shows_and_how_bright_it_is() {
    let mut e = locked();
    for (address, value) in [
        ("/surface/logo/opacity", 0.25),
        ("/surface/logo/level", 0.5),
    ] {
        assert!(e.set_param(address, ParamValue::Number(value)), "{address}");
        assert_eq!(e.get_param(address), Some(ParamValue::Number(value)));
    }
    e.commit();
    let whole = Fit {
        mode: FitMode::Whole,
        ..Fit::default()
    };
    e.set_fit("logo", whole);
    assert_eq!(e.project.surface("logo").unwrap().fit.mode, FitMode::Whole);
    assert!(e.is_locked("logo"));
}

#[test]
fn locking_and_unlocking_are_one_step_each() {
    let mut e = locked();
    let steps = e.history.undo_len();
    e.set_locked("logo", false);
    assert_eq!(e.history.undo_len(), steps + 1);
    assert!(e.undo());
    assert!(e.is_locked("logo"));
    assert!(e.undo());
    assert!(!e.is_locked("logo"));
}
