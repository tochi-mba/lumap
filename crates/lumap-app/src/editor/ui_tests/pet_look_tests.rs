//! The pet's look in its settings card, by real clicks: a kind, its parts, a surprise, a name,
//! and one step to undo for each.

use super::*;
use crate::editor::panels::steps::pet_look_ui::{kind_label, NAME, PLAIN, SURPRISE};
use crate::editor::panels::steps::residents::ADD_PET;
use lumap_core::pet::{PetConfig, PetEars, PetKind, PetPose};
use lumap_core::project::SourceKind;

fn with_a_pet() -> (Harness<'static, LumapApp>, String) {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, ADD_PET);
    let Selection::Source(id) = h.state().editor.selection.clone() else {
        panic!("the new pet is picked")
    };
    (h, id)
}

fn pet(h: &Harness<'static, LumapApp>, id: &str) -> PetConfig {
    match &h.state().editor.project.source(id).unwrap().kind {
        SourceKind::Pet(p) => p.clone(),
        other => panic!("expected a pet, got {other:?}"),
    }
}

#[test]
fn a_kind_and_its_parts_are_picked_by_clicks_one_undo_each() {
    let _settings = settings_guard();
    let (mut h, id) = with_a_pet();
    let first = pet(&h, &id);
    assert_eq!(first.look.as_ref().unwrap().kind, PetKind::Mote);
    assert_eq!(first.pose, PetPose::Roam, "a new pet lives by itself");

    click(&mut h, &kind_label(PetKind::Bunny));
    let bunny = pet(&h, &id);
    assert_eq!(bunny.look.as_ref().unwrap().kind, PetKind::Bunny);
    assert_eq!(bunny.build().unwrap().ears, PetEars::Long);

    click(&mut h, "Ears or horns");
    click(&mut h, "Floppy");
    assert_eq!(pet(&h, &id).build().unwrap().ears, PetEars::Floppy);
    click(&mut h, "Glasses");
    assert!(pet(&h, &id).build().unwrap().glasses);

    // One step back for each choice.
    assert!(h.state_mut().editor.undo());
    assert!(!pet(&h, &id).build().unwrap().glasses);
    assert_eq!(pet(&h, &id).build().unwrap().ears, PetEars::Floppy);
    assert!(h.state_mut().editor.undo());
    assert_eq!(pet(&h, &id), bunny);
    assert!(h.state_mut().editor.undo());
    assert_eq!(pet(&h, &id), first);
}

#[test]
fn parts_that_do_not_fit_a_kind_are_not_offered() {
    let _settings = settings_guard();
    let (mut h, id) = with_a_pet();
    assert!(h.query_by_label("Tail").is_some());
    assert!(h.query_by_label("Round its neck").is_some());
    click(&mut h, &kind_label(PetKind::Octopus));
    settle(&mut h);
    assert!(h.query_by_label("Tail").is_none());
    assert!(h.query_by_label("Round its neck").is_none());
    assert!(h.query_by_label("Hat").is_some());
    assert_eq!(pet(&h, &id).look.unwrap().kind, PetKind::Octopus);
}

#[test]
fn surprise_me_makes_a_whole_pet_and_one_undo_brings_the_old_one_back() {
    let _settings = settings_guard();
    let (mut h, id) = with_a_pet();
    let first = pet(&h, &id);
    click(&mut h, SURPRISE);
    let second = pet(&h, &id);
    assert_ne!(second, first);
    let look = second.look.clone().unwrap();
    assert!(!look.name.is_empty());
    assert!(h.state().editor.status.contains(&look.name));
    assert!(h.query_by_label(NAME).is_some());
    click(&mut h, PLAIN);
    let plain = pet(&h, &id).look.unwrap();
    assert_eq!((plain.kind, plain.name), (look.kind, look.name));
    assert!(plain.second.is_none());
    assert!(h.state_mut().editor.undo());
    assert_eq!(pet(&h, &id), second);
    assert!(h.state_mut().editor.undo());
    assert_eq!(pet(&h, &id), first);
}

#[test]
fn the_first_mote_says_what_it_is_and_a_kind_makes_it_new() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Pet(PetConfig::default()));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    workspace(&mut h, "Interactive");
    settle(&mut h);
    assert!(pet(&h, &id).look.is_none());
    assert!(h.query_by_label(NAME).is_none(), "no parts to change yet");
    click(&mut h, &kind_label(PetKind::Owl));
    assert_eq!(pet(&h, &id).look.unwrap().kind, PetKind::Owl);
    assert!(h.state_mut().editor.undo());
    assert!(
        pet(&h, &id).look.is_none(),
        "Undo brings the first Mote back"
    );
}
