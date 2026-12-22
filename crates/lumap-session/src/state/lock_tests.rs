//! A locked surface keeps its shape, place and layer against a hand in the editor, and the status
//! line says so each time; a show goes past the lock.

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

const CORNER: &str = "/surface/wall-left/corner/2/y";

fn corner(e: &Editor) -> f64 {
    e.get_param(CORNER).unwrap().as_f64().unwrap()
}

#[test]
fn a_cue_and_its_fade_still_move_a_locked_surface() {
    let mut e = locked();
    let start = corner(&e);
    let id = e.store_cue("Move it", 2.0);
    let cue = e.project.cues.iter_mut().find(|c| c.id == id).unwrap();
    cue.values = [
        (CORNER.to_string(), ParamValue::Number(start - 0.4)),
        (
            "/surface/wall-left/opacity".to_string(),
            ParamValue::Number(0.0),
        ),
    ]
    .into();
    e.enter_show_mode();
    assert!(e.cue_go_id(&id, 10.0));
    e.tick_cues(11.0);
    let half = corner(&e);
    assert!(half < start && half > start - 0.4, "{start} {half}");
    e.tick_cues(13.0);
    assert!((corner(&e) - (start - 0.4)).abs() < 1e-9);
    let s = e.project.surface("wall-left").unwrap();
    assert!(s.locked && s.opacity.abs() < 1e-9);
}

#[test]
fn osc_the_phone_and_a_rule_still_move_a_locked_surface() {
    let mut e = locked();
    for (n, actor) in [Actor::Osc, Actor::Midi, Actor::PhoneRemote, Actor::Rule]
        .into_iter()
        .enumerate()
    {
        let to = 0.4 + 0.05 * f64::from(u8::try_from(n).unwrap());
        let set = Command::SetParam {
            address: CORNER.into(),
            value: ParamValue::Number(to),
        };
        e.dispatch(CommandEnvelope::new(actor, set), 0.0).unwrap();
        assert!((corner(&e) - to).abs() < 1e-9);
    }
    osc(&mut e, "/surface/wall-left/z", 5.0).unwrap();
    osc(&mut e, "/surface/wall-left/opacity", 0.25).unwrap();
    osc(&mut e, "/surface/wall-left/level", 0.5).unwrap();
    let s = e.project.surface("wall-left").unwrap();
    assert!(s.locked && s.z == 5);
    assert!((s.opacity - 0.25).abs() < 1e-9 && (s.level - 0.5).abs() < 1e-9);
}

#[test]
fn undo_and_redo_go_past_a_lock() {
    let mut e = Editor::new(demo_project(), None);
    let start = corner(&e);
    assert!(e.set_param(CORNER, ParamValue::Number(start - 0.2)));
    e.commit();
    // Locked by no step of its own, so that Undo reaches the move while the lock is on.
    e.project.surface_mut("wall-left").unwrap().locked = true;
    assert!(e.undo());
    assert!((corner(&e) - start).abs() < 1e-9 && e.is_locked("wall-left"));
    assert!(e.redo());
    assert!((corner(&e) - (start - 0.2)).abs() < 1e-9);
}

#[test]
fn the_lab_is_told_that_a_lock_is_why_its_edit_was_refused() {
    refused("a corner from the lab", |e| {
        let set = Command::SetParam {
            address: CORNER.into(),
            value: ParamValue::Number(0.4),
        };
        let why = e.dispatch(CommandEnvelope::new(Actor::Lab, set), 0.0);
        assert_eq!(why.map(|_| ()).unwrap_err(), SAYS);
    });
}

#[test]
fn several_moved_or_aligned_together_leave_the_locked_one_and_say_so() {
    let changes: [fn(&mut Editor) -> bool; 2] = [
        |e| e.translate_selected_surfaces(Vec2::new(0.1, 0.0)),
        |e| e.align_selected(AlignOp::FlipHorizontal),
    ];
    for change in changes {
        let mut e = locked();
        let other = e.project.surfaces_for_output("left")[1].id.clone();
        e.extra_selected = vec![other.clone()];
        let shape = |e: &Editor, id: &str| e.project.surface(id).unwrap().warp.clone();
        let (kept, moved) = (shape(&e, "wall-left"), shape(&e, &other));
        assert!(change(&mut e));
        assert_eq!(shape(&e, "wall-left"), kept);
        assert_ne!(shape(&e, &other), moved);
        assert_eq!(e.status, "Left 1 locked surface as it is.");
    }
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
