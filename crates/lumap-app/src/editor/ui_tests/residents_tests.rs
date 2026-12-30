//! Interactive's Wall Residents: Mote and the 3D illusions added and set up beside the AI
//! Companion, and Mote's path dragged on the canvas.

#![allow(clippy::expect_used, reason = "test assertions")]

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

#[test]
fn character_sliders_and_stroke_button_work_on_creatures_card() {
    use crate::editor::panels::steps::pet_character_ui::{
        LAZY_TO_LIVELY, PUT_ON_SURFACE, QUIET_TO_NOISY, SHY_TO_BOLD, SWEET_TO_CHEEKY,
    };
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, ADD_PET);
    let mote = selected(&h);

    // Before putting the pet on a surface, interaction buttons explain what to do first.
    assert!(h.query_by_label(PUT_ON_SURFACE).is_some());

    // Place the pet on wall-left so the four interaction buttons become active.
    click(&mut h, SHOW_ON);
    {
        let option = h.query_all_by_label("wall-left").last().unwrap();
        option.click();
    }
    settle(&mut h);

    // Move each of the four character sliders by accessible name.
    for label in [LAZY_TO_LIVELY, SHY_TO_BOLD, SWEET_TO_CHEEKY, QUIET_TO_NOISY] {
        h.get_by_role_and_label(Role::Slider, label).scroll_to_me();
        h.run_steps(20);
        h.get_by_role_and_label(Role::Slider, label).scroll_to_me();
        h.run_steps(6);
        let rect = h.get_by_role_and_label(Role::Slider, label).rect();
        drag(
            &mut h,
            rect.center(),
            egui::pos2(rect.right() - 4.0, rect.center().y),
        );
    }
    settle(&mut h);
    let SourceKind::Pet(pet) = kind_of(&h, &mote) else {
        panic!("expected a pet")
    };
    let ch = pet.character.expect("expected character sliders saved");
    assert!(ch.energy > 0.65, "energy={}", ch.energy);
    assert!(ch.boldness > 0.65, "boldness={}", ch.boldness);
    assert!(ch.cheekiness > 0.65, "cheekiness={}", ch.cheekiness);
    assert!(ch.voice > 0.65, "voice={}", ch.voice);

    // Stroke works without a camera.
    click(&mut h, "Stroke");
    assert!(
        h.state().editor.status.contains("stroke"),
        "status={}",
        h.state().editor.status
    );
}
