//! *Meet your companion*: from the start page to a companion on the wall, and its switches.

use super::*;
use crate::editor::panels::steps::companion_studio::StudioTab;
use lumap_session::state::companion_meet::CompanionMay;

/// Every text on the screen now.
fn words(h: &Harness<'static, LumapApp>) -> String {
    h.root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn four_presses_take_a_new_show_to_a_companion_on_the_wall_without_a_key() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let display = |n: i32| MonitorInfo {
        name: format!(r"\\.\DISPLAY{n}"),
        x: (n - 1) * 1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    };
    h.state_mut().monitors = vec![display(1), display(2)];
    h.state_mut().editor_monitor = Some(r"\\.\DISPLAY1".into());
    h.state_mut().panels.home = true;
    h.state_mut().editor.companion.tell.claude_key_override = Some(false);
    settle(&mut h);

    click(&mut h, "Create 1 projector");
    click(&mut h, "Interactive");
    let page = words(&h);
    assert!(page.contains("Meet your companion"));
    for technical in ["API", "MCP", "endpoint", "profile"] {
        let said = page
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.eq_ignore_ascii_case(technical));
        assert!(!said, "{technical:?} is on the first page:\n{page}");
    }
    click(&mut h, "Pick Ember");
    click(&mut h, "Say hello");

    let e = &h.state().editor;
    assert_eq!(e.project.companion.name, "Ember");
    let projector = e.companion_projector().unwrap();
    assert!(e.companion_active_on(&projector), "it is on the wall");
    let hello = &e.companion.speech.as_ref().unwrap().text;
    assert!(hello.contains("once I have a brain"), "{hello}");
    for what in CompanionMay::ALL {
        assert!(!what.on(&e.project.companion), "{what:?} was not chosen");
    }
}

#[test]
fn its_switches_turn_on_only_what_they_say_and_off_again() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Say hello");
    for (i, label) in [
        "Talk to me out loud",
        "Look through the camera",
        "Change the room's light",
    ]
    .into_iter()
    .enumerate()
    {
        for on in [true, false] {
            click(&mut h, label);
            settle(&mut h);
            for (j, what) in CompanionMay::ALL.into_iter().enumerate() {
                let is = what.on(&h.state().editor.project.companion);
                assert_eq!(is, on && i == j, "{what:?} after pressing {label:?}");
            }
        }
    }
}

#[test]
fn both_ways_to_a_brain_open_where_it_is_given() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Say hello");
    click(&mut h, "Connect my own AI");
    assert!(h.query_by_label(StudioTab::Connect.label()).is_some());
    assert_eq!(h.state().canvas.companion.studio_tab, StudioTab::Connect);
    click(&mut h, "Use my Claude key");
    assert!(h.state().panels.settings_open);
}

#[test]
fn a_room_with_no_projector_is_offered_one_before_the_hello() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(lumap_core::project::Project::default(), None));
    workspace(&mut h, "Interactive");
    assert!(h.query_by_label("Pick Nova").is_some());
    assert!(h.query_by_label("Say hello").is_none());
}
