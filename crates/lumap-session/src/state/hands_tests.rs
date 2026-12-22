#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::{demo_project, Brush, Source};

/// An editor whose show has the paint `id`, drawn by `input`, with three strokes on it. Each
/// test names its own: what is painted is known by that name across the process.
fn painted(id: &str, input: PaintInput) -> Editor {
    let mut project = demo_project();
    project.sources.push(Source {
        id: id.into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input,
            brush: Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
    });
    // As the thread that draws it does.
    room::bring_paint_back(id);
    room::note_strokes(id, 3);
    Editor::new(project, None)
}

#[test]
fn one_undo_brings_wiped_paint_back_and_the_next_undoes_the_edit_before() {
    let mut e = painted("paint-undo", PaintInput::Hand);
    e.add_source(SourceKind::Solid { color: [1.0; 4] });
    let sources = e.project.sources.len();
    assert!(e.wipe_hand_paint());
    assert_eq!(e.status, "The paint is wiped. Undo brings it back.");
    assert_eq!(e.undo_name(), Some("Wipe the paint"));
    assert!(e.undo());
    assert_eq!(e.status, "The paint is back.");
    assert!(!e.can_bring_paint_back());
    assert_eq!(e.project.sources.len(), sources, "no edit was undone");
    assert!(e.undo());
    assert_eq!(e.project.sources.len(), sources - 1);
}

#[test]
fn an_edit_made_after_a_wipe_is_undone_first() {
    let mut e = painted("paint-then-edit", PaintInput::Hand);
    assert!(e.wipe_hand_paint());
    e.add_source(SourceKind::Solid { color: [1.0; 4] });
    let sources = e.project.sources.len();
    assert_ne!(e.undo_name(), Some("Wipe the paint"));
    assert!(e.undo());
    assert_eq!(e.project.sources.len(), sources - 1);
    assert_eq!(e.undo_name(), Some("Wipe the paint"));
    assert!(e.undo());
    assert!(!e.can_undo());
}

#[test]
fn a_wipe_can_be_undone_in_a_live_show_and_an_edit_cannot() {
    let mut e = painted("paint-live", PaintInput::Hand);
    e.add_source(SourceKind::Solid { color: [1.0; 4] });
    e.show_mode = true;
    assert!(e.wipe_hand_paint());
    assert!(e.undo());
    assert!(!e.undo());
}

#[test]
fn wiping_nothing_leaves_nothing_to_undo() {
    let mut e = painted("paint-empty", PaintInput::Hand);
    room::note_strokes("paint-empty", 0);
    assert!(e.wipe_hand_paint(), "it runs");
    assert!(!e.can_bring_paint_back() && !e.can_undo());
    assert!(!e.wipe_paint(&["paint-nobody".into()]));
}

#[test]
fn a_fist_wipes_only_what_hands_painted() {
    let mut e = painted("paint-torch", PaintInput::Light);
    assert!(!e.wipe_hand_paint());
    assert!(!e.can_bring_paint_back());
    assert!(e.wipe_paint(&["paint-torch".into()]));
    assert!(e.can_bring_paint_back());
}

#[test]
fn a_live_show_has_the_ring_only_when_somebody_asked_for_it() {
    // Paint drawn by hand is no such wish: the paint itself shows where the hand is.
    let mut e = painted("paint-ring", PaintInput::Hand);
    let at = (Vec2::new(0.25, 0.5), true);
    e.hand_cursor.insert("left".into(), at);
    assert_eq!(e.hand_ring("left"), Some(at));
    assert_eq!(e.hand_ring("right"), None);
    e.show_mode = true;
    assert_eq!(e.hand_ring("left"), None);
    e.project.camera.hand_ring_live = true;
    assert_eq!(e.hand_ring("left"), Some(at));
}

#[test]
fn a_hand_that_is_only_tried_has_its_ring_and_moves_nothing() {
    let mut e = painted("paint-tried", PaintInput::Hand);
    e.hands.trying = true;
    e.hands
        .tried
        .insert("left".into(), (Vec2::new(0.5, 0.5), false));
    assert!(e.hand_ring("left").is_some());
    assert!(e.hand_cursor.is_empty());
    e.hands.trying = false;
    assert_eq!(e.hand_ring("left"), None);
}

#[test]
fn hands_off_is_one_undo_step_in_the_editor() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.hands_on());
    assert!(e.toggle_hands(0.0));
    assert!(!e.hands_on());
    assert!(e.dirty);
    assert_eq!(
        e.status,
        "Hands are off: no hand draws or makes a sign until you turn them on."
    );
    assert_eq!(e.undo_name(), Some("Follow hands"));
    assert!(e.undo());
    assert!(e.hands_on());
    assert!(!e.can_undo());
}
