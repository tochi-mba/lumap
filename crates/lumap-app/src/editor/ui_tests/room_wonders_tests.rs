//! The room wonders (Rising tide to Thunderstorm) reached the way a person reaches them: a
//! tile in the Library, then another from the Effect list, and a setting of it.

use super::*;
use lumap_core::project::{RoomEffect, RoomTuning, SourceKind};

/// The project's room sources: each one's id, effect and settings.
fn rooms(h: &Harness<'static, LumapApp>) -> Vec<(String, RoomEffect, RoomTuning)> {
    let sources = &h.state().editor.project.sources;
    sources
        .iter()
        .filter_map(|s| match &s.kind {
            SourceKind::Room { effect, tuning, .. } => Some((s.id.clone(), *effect, *tuning)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_tile_puts_the_rising_tide_across_the_room() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.surfaces.clear();
    let mut h = harness(Editor::new(project, None));
    design_library(&mut h);
    click(&mut h, "Rising tide");
    let tides = rooms(&h)
        .iter()
        .filter(|(_, effect, _)| *effect == RoomEffect::Tide)
        .count();
    assert!(tides > 0, "the tide is a source of the show");
    assert_eq!(h.state().editor.project.surfaces.len(), 1);
}

#[test]
fn the_effect_list_changes_a_tide_to_lanterns_and_a_setting_sticks() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_source(SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Tide,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: RoomTuning::default(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "Effect")
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::ComboBox, "Effect")
        .click_accesskit();
    settle(&mut h);
    click(&mut h, "Hanging lanterns");
    let now = |h: &Harness<'static, LumapApp>| {
        let all = rooms(h);
        let (_, effect, tuning) = all.iter().find(|(i, _, _)| *i == id).unwrap();
        (*effect, *tuning)
    };
    assert_eq!(now(&h).0, RoomEffect::Lanterns);
    // It says what is missing, and what controllers do, where it is set.
    let words = |h: &Harness<'static, LumapApp>, text: &str| h.query_by_label(text).is_some();
    assert!(words(
        &h,
        "left has no scan yet, so this cannot follow the room."
    ));
    assert!(words(
        &h,
        "Lanterns lean toward the controllers near them. A trigger brings a gust of wind."
    ));
    assert!(now(&h).1.respect_clutter);
    click(&mut h, "Respect keep-dark clutter");
    assert!(!now(&h).1.respect_clutter);
    assert_eq!(now(&h).0, RoomEffect::Lanterns);
}
