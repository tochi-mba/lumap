//! The start page: what "Create 1 projector" makes, and how the page says what it found.

use super::*;
use crate::editor::panels::shell::Workspace;

/// The start page over the fresh demo, on a laptop at 125 % with `projectors` 1920x1080
/// projectors at 100 % to its right, named as Windows names them.
fn start_page(projectors: i32) -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    let display = |n: i32| MonitorInfo {
        name: format!(r"\\.\DISPLAY{n}"),
        x: (n - 1) * 1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale: if n == 1 { 1.25 } else { 1.0 },
    };
    h.state_mut().monitors = (1..=projectors + 1).map(display).collect();
    h.state_mut().editor_monitor = Some(r"\\.\DISPLAY1".into());
    h.state_mut().panels.home = true;
    settle(&mut h);
    h
}

#[test]
fn create_projectors_starts_a_show_of_its_own_with_one_on_each_display() {
    let _settings = settings_guard();
    for (n, button) in [(1, "Create 1 projector"), (2, "Create 2 projectors")] {
        let mut h = start_page(n);
        click(&mut h, button);
        let editor = &h.state().editor;
        let on: Vec<&str> = editor
            .project
            .outputs
            .iter()
            .map(|o| o.placement.as_ref().unwrap().monitor.as_str())
            .collect();
        let expected = [r"\\.\DISPLAY2", r"\\.\DISPLAY3"];
        assert_eq!(on, expected[..usize::try_from(n).unwrap()]);
        assert!(
            editor.project.outputs.iter().all(|o| o.width == 1920),
            "the projector's own pixels, whatever the laptop's scale"
        );
        assert_eq!(editor.project.surfaces.len(), on.len());
        assert_eq!(
            editor.project.name,
            ["Room with 1 projector", "Room with 2 projectors"][on.len() - 1]
        );
        assert!(editor.path.is_none());
        assert!(editor.status.contains("Next: scan the room"));
        assert!(!h.state().panels.home);
        assert_eq!(h.state().panels.workspace, Workspace::Rig);
    }
}

#[test]
fn create_projectors_asks_about_unsaved_work_first() {
    let _settings = settings_guard();
    let mut h = start_page(1);
    h.state_mut().editor.dirty = true;
    settle(&mut h);
    click(&mut h, "Create 1 projector");
    click(&mut h, "Cancel");
    assert!(h.state().panels.home);
    assert_eq!(h.state().editor.project.name, "Two projector demo");
    click(&mut h, "Create 1 projector");
    click(&mut h, "Create without saving");
    assert_eq!(h.state().editor.project.name, "Room with 1 projector");
    assert!(!h.state().panels.home);
}

#[test]
fn the_rooms_ambient_scene_brings_no_projector_of_its_own() {
    let _settings = settings_guard();
    let mut h = start_page(1);
    h.state_mut().editor.project.ambient.enabled = true;
    h.state_mut().editor.dirty = false;
    click(&mut h, "Create 1 projector");
    let editor = &h.state().editor;
    assert!(editor.project.ambient.enabled, "the room keeps its scene");
    assert_eq!(editor.project.outputs.len(), 1);
    assert_eq!(editor.project.outputs[0].id, "projector-1");
}

#[test]
fn the_page_names_displays_plainly_and_its_buttons_line_up() {
    let _settings = settings_guard();
    let mut h = start_page(1);
    assert!(h
        .query_by_label("Displays found: Display 1 (1920x1080, this screen), Display 2 (1920x1080)")
        .is_some());
    assert!(h.query_by_label_contains(r"\\.\").is_none());
    let buttons = [
        "Create 1 projector",
        "New Empty Room",
        "Scan my room",
        "Snow on wall",
        "Set up Ambient room",
        "Play Room Breaker",
    ];
    let first = h.get_by_label(buttons[0]).rect();
    for b in buttons {
        let r = h.get_by_label(b).rect();
        assert!(
            (r.left() - first.left()).abs() < 1.0
                && (r.width() - first.width()).abs() < 1.0
                && (r.height() - first.height()).abs() < 1.0,
            "{b}: {r:?}, {first:?}"
        );
    }

    // The steps fill in from the left: content without a scan does not light the last one.
    h.state_mut().editor.project.name = "My room".into();
    settle(&mut h);
    assert!(h.query_by_label("1. Projector (done)").is_some());
    assert!(h.query_by_label("2. Scan").is_some());
    assert!(h.query_by_label("3. Effect").is_some());
}
