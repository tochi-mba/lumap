//! Interactive's Wall Residents: Mote and the 3D illusions added and set up beside the AI
//! Companion, and Mote's path dragged on the canvas.

use super::*;
use crate::editor::panels::steps::pet_canvas::waypoint_label;
use crate::editor::panels::steps::residents::{ADD_ILLUSION, ADD_PET, CREATURES, HEADING, SHOW_ON};
use lumap_core::pet::PetPose;
use lumap_core::project::SourceKind;

fn kind_of(h: &Harness<'static, LumapApp>, id: &str) -> SourceKind {
    h.state().editor.project.source(id).unwrap().kind.clone()
}

fn selected(h: &Harness<'static, LumapApp>) -> String {
    match &h.state().editor.selection {
        Selection::Source(id) => id.clone(),
        other => panic!("expected a selected source, got {other:?}"),
    }
}

#[test]
fn wall_residents_add_a_mote_and_an_illusion_and_drag_motes_path() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    assert!(h.query_by_label(HEADING).is_some());
    assert!(h.query_by_label(CREATURES).is_some());
    assert!(h.query_by_label("AI Companion").is_some());

    click(&mut h, ADD_ILLUSION);
    let globe = selected(&h);
    assert!(matches!(kind_of(&h, &globe), SourceKind::Illusion(_)));

    click(&mut h, ADD_PET);
    let mote = selected(&h);
    assert_ne!(mote, globe);
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    assert!(pet.path.is_empty());

    // Every demo surface shows something, so Mote waits to be put on one.
    click(&mut h, SHOW_ON);
    {
        let option = h.query_all_by_label("wall-left").last().unwrap();
        option.click();
    }
    settle(&mut h);
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .source,
        mote
    );

    // Its inspector is in the card: walk.
    click(&mut h, "Pose");
    click(&mut h, "Walk");
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    assert_eq!(pet.pose, PetPose::Walk);

    // Its path is on the canvas: drag the first waypoint to the right.
    let start = h.get_by_label(&waypoint_label(0)).rect().center();
    assert!(h.query_by_label(&waypoint_label(1)).is_some());
    drag(&mut h, start, start + egui::Vec2::new(60.0, 0.0));
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    assert_eq!(
        pet.path.len(),
        2,
        "the default ledge became a path of its own"
    );
    assert!(pet.path[0][0] > 0.13, "moved right: {:?}", pet.path);
    assert!(
        (pet.path[0][1] - 0.78).abs() < 0.05,
        "kept its height: {:?}",
        pet.path
    );
    // One drag, one undo step.
    assert!(h.state_mut().editor.undo());
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    assert!(pet.path.is_empty() || (pet.path[0][0] - 0.12).abs() < 1e-9);
}
