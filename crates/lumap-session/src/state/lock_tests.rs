//! A locked surface keeps its shape, place and layer against every way in, and the status line
//! says so each time.

use crate::state::{AlignOp, Editor, Selection};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_core::warp::WarpKind;

const SAYS: &str = "wall-left is locked. Press L to unlock it.";

/// `wall-left` locked under a second surface, and selected.
fn locked() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.add_surface("left").unwrap();
    e.add_mask("wall-left");
    e.set_locked("wall-left", true);
    e.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    e.extra_selected.clear();
    e
}

/// Does `edit` to a locked surface: the show and the undo list stay, and the line is there.
fn refused(what: &str, edit: impl FnOnce(&mut Editor)) {
    let mut e = locked();
    let (before, steps) = (e.project.clone(), e.history.undo_len());
    e.status.clear();
    edit(&mut e);
    assert_eq!(e.project, before, "{what}");
    assert_eq!(e.history.undo_len(), steps, "{what}");
    assert_eq!(e.status, SAYS, "{what}");
}

fn osc(e: &mut Editor, address: &str, value: f64) -> Result<(), String> {
    let set = Command::SetParam {
        address: address.into(),
        value: ParamValue::Number(value),
    };
    e.dispatch(CommandEnvelope::new(Actor::Osc, set), 0.0)
        .map(|_| ())
}

#[test]
fn no_edit_changes_the_shape_of_a_locked_surface() {
    // "Fill the whole picture", and every curve and corner button.
    refused("fill", |e| {
        e.set_warp("wall-left", WarpKind::default());
    });
    for op in [
        AlignOp::FlipHorizontal,
        AlignOp::FlipVertical,
        AlignOp::RotateQuarter,
        AlignOp::FitOutput,
        AlignOp::Centre,
        AlignOp::MatchSourceAspect,
    ] {
        refused("align", |e| {
            e.align("wall-left", op);
        });
        refused("align all", |e| {
            e.align_selected(op);
        });
    }
    refused("a Precise field", |e| {
        e.set_param("/surface/wall-left/corner/0/x", ParamValue::Number(0.3));
    });
    refused("several moved together", |e| {
        e.translate_selected_surfaces(Vec2::new(0.1, 0.0));
    });
    refused("add a cut-out", |e| e.add_mask("wall-left"));
    refused("a cut-out point", |e| {
        e.delete_mask_vertex("wall-left", 0, 0);
    });
    refused("a cut-out", |e| {
        e.delete_cut_out("wall-left", 0);
    });
    refused("delete", |e| {
        e.delete_selection();
    });
}

#[test]
fn no_edit_moves_a_locked_surface_to_another_layer() {
    refused("up", |e| e.move_surface("wall-left", 1));
    refused("front", |e| e.send_surface("wall-left", true));
    refused("dragged in the list", |e| {
        let other = e.project.surfaces_for_output("left")[1].id.clone();
        e.reorder_surface_relative("wall-left", &other, true);
    });
    refused("its layer as a value", |e| {
        e.set_param("/surface/wall-left/z", ParamValue::Number(9.0));
    });

    // With its group.
    let mut e = Editor::new(demo_project(), None);
    let group = e
        .create_group("right", "Front things", &["logo".into()])
        .unwrap();
    e.set_locked("logo", true);
    let before = e.project.clone();
    assert!(!e.send_group(&group, false));
    assert_eq!(e.status, "logo is locked. Press L to unlock it.");
    assert_eq!(e.project, before);
}

#[test]
fn osc_cannot_move_a_corner_but_still_fades_a_locked_surface() {
    refused("a corner over OSC", |e| {
        let why = osc(e, "/surface/wall-left/corner/2/y", 0.4).unwrap_err();
        assert_eq!(why, SAYS);
    });
    refused("a layer over OSC", |e| {
        assert!(osc(e, "/surface/wall-left/z", 5.0).is_err());
    });
    let mut e = locked();
    osc(&mut e, "/surface/wall-left/opacity", 0.25).unwrap();
    osc(&mut e, "/surface/wall-left/level", 0.5).unwrap();
    let s = e.project.surface("wall-left").unwrap();
    assert!((s.opacity - 0.25).abs() < 1e-9 && (s.level - 0.5).abs() < 1e-9);
}

#[test]
fn among_several_only_the_unlocked_go_and_the_line_names_what_stayed() {
    let mut e = locked();
    let other = e.project.surfaces_for_output("left")[1].id.clone();
    assert!(e.delete_surfaces(&["wall-left".into(), other.clone()]));
    assert!(e.project.surface(&other).is_none());
    assert!(e.project.surface("wall-left").is_some());
    assert!(
        e.status.ends_with("Locked, so kept: wall-left."),
        "{}",
        e.status
    );
}

#[test]
fn locking_and_unlocking_are_one_undo_step_each() {
    let mut e = Editor::new(demo_project(), None);
    let steps = e.history.undo_len();
    e.set_locked("logo", true);
    assert_eq!(e.history.undo_len(), steps + 1);
    e.set_locked("logo", false);
    assert_eq!(e.history.undo_len(), steps + 2);
    e.undo();
    assert!(e.is_locked("logo"));
    e.undo();
    assert!(!e.is_locked("logo"));
}
