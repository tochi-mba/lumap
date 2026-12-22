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

#[test]
fn the_switch_lets_mote_follow_the_room_and_a_pose_picked_by_hand_turns_it_off() {
    use crate::editor::panels::steps::pet_illusion_ui::FOLLOW_ROOM;
    use lumap_session::state::mote_mood::MoteSetBy;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, ADD_PET);
    let mote = selected(&h);
    let set_by = |h: &Harness<'static, LumapApp>| h.state().editor.mote_set_by(&mote);
    assert_eq!(set_by(&h), MoteSetBy::You);
    assert!(h.query_by_label("Set by you.").is_some());

    click(&mut h, FOLLOW_ROOM);
    assert!(matches!(set_by(&h), MoteSetBy::Room(_)));
    assert!(h.query_by_label("Set by you.").is_none());

    // The pose it has already, picked by hand, is a pick too.
    click(&mut h, "Pose");
    h.query_all_by_label("Idle").last().unwrap().click();
    settle(&mut h);
    assert_eq!(set_by(&h), MoteSetBy::You);
    assert!(h.query_by_label("Set by you.").is_some());

    click(&mut h, FOLLOW_ROOM);
    click(&mut h, FOLLOW_ROOM);
    assert_eq!(set_by(&h), MoteSetBy::You);
}

#[test]
fn motes_inspector_keeps_the_ledge_joins_when_a_waypoint_goes_and_reset_clears_them() {
    use crate::editor::panels::steps::pet_illusion_ui::remove_waypoint_label;
    use crate::editor::panels::steps::pet_ledge::{roam_path, LedgePath};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, ADD_PET);
    let mote = selected(&h);
    click(&mut h, SHOW_ON);
    {
        let option = h.query_all_by_label("wall-left").last().unwrap();
        option.click();
    }
    settle(&mut h);

    // Roam two ledges, as "Roam every ledge" does: Mote leaps from the first ledge's last
    // waypoint (index 1) to the second ledge.
    let (path, gaps) = roam_path(&[
        LedgePath {
            label: "Shelf a".into(),
            path: vec![[0.1, 0.8], [0.3, 0.8]],
        },
        LedgePath {
            label: "Shelf b".into(),
            path: vec![[0.5, 0.5], [0.8, 0.5]],
        },
    ]);
    assert_eq!(gaps, vec![1]);
    h.state_mut().editor.edit_source(&mote, |k| {
        if let SourceKind::Pet(cfg) = k {
            cfg.path = path;
            cfg.gaps = gaps;
        }
    });
    settle(&mut h);

    // Taking out the first waypoint pulls the join back by one: the leap stays between the
    // ledges, not along the second one.
    click(&mut h, &remove_waypoint_label(0));
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    assert_eq!(pet.path.len(), 3);
    assert_eq!(pet.gaps, vec![0]);

    // Reset path takes the joins with it.
    click(&mut h, "Reset path");
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    assert!(pet.path.is_empty());
    assert!(pet.gaps.is_empty(), "no stale join: {:?}", pet.gaps);
}
