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
fn a_live_show_has_the_ring_only_where_somebody_paints_by_hand() {
    let mut e = painted("paint-ring", PaintInput::Hand);
    let plain = e.project.sources[0].id.clone();
    let ring = |e: &Editor, shown: &[&str]| e.hand_ring_on(shown.iter().copied());
    assert!(ring(&e, &[&plain]));
    e.show_mode = true;
    assert!(!ring(&e, &[&plain]));
    assert!(!ring(&e, &[]));
    assert!(ring(&e, &[&plain, "paint-ring"]));
    if let SourceKind::Paint { input, .. } = &mut e.project.sources.last_mut().unwrap().kind {
        *input = PaintInput::Light;
    }
    assert!(!ring(&e, &[&plain, "paint-ring"]));
}
