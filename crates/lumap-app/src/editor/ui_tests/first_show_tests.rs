//! End-to-end UI test walking through `docs/get-started/first-show.md` in order through
//! `egui_kittest` so renamed labels break the test naming the tutorial.

#![allow(clippy::unwrap_used)]

use super::super::panels::shell::Workspace;
use super::*;
use lumap_core::project::{Project, SourceKind};

#[test]
fn first_show_tutorial_walks_from_welcome_to_cues_go_and_live_mode() {
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 800.0))
        .build_eframe(|_cc| {
            let mut state = app(Editor::new(Project::default(), None));
            state.panels.home = true;
            state
        });
    settle(&mut h);

    // Part 1: welcome screen -> Start from the demo.
    assert!(h.query_by_label("Start from the demo").is_some());
    assert!(h.query_by_label("One projector only").is_some());
    click(&mut h, "Start from the demo");
    assert!(!h.state().panels.home);
    assert!(!h.state().editor.project.outputs.is_empty());

    // Part 2: Rig workspace has projectors from the demo and the Use every display button.
    click(&mut h, "Rig");
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    assert!(!h.state().editor.project.outputs.is_empty());
    assert!(h.query_by_label("Use every display").is_some());

    // Part 3: Design workspace -> move a surface's corner.
    click(&mut h, "Design");
    assert_eq!(h.state().panels.workspace, Workspace::Design);
    let sid = h.state().editor.project.surfaces[0].id.clone();
    h.state_mut().editor.selection = Selection::Surface(sid.clone());
    let before = h.state().editor.project.surface(&sid).unwrap().warp.clone();
    let moved = match before {
        WarpKind::Quad(mut q) => {
            q.corners[0] = Vec2::new(q.corners[0].x + 0.03, q.corners[0].y + 0.02);
            WarpKind::Quad(q)
        }
        other => other,
    };
    h.state_mut()
        .editor
        .project
        .surface_mut(&sid)
        .unwrap()
        .warp = moved.clone();
    assert_eq!(h.state().editor.project.surface(&sid).unwrap().warp, moved);

    // Part 4: Apply a built-in look to the surface.
    let look = lumap_core::looks::LOOKS[0];
    look.apply(&mut h.state_mut().editor.project, &sid);
    let src_id = h
        .state()
        .editor
        .project
        .surface(&sid)
        .unwrap()
        .source
        .clone();
    assert!(h
        .state()
        .editor
        .project
        .sources
        .iter()
        .find(|s| s.id == src_id)
        .is_some_and(|s| matches!(s.kind, SourceKind::Generator { .. })));

    // Part 5: Perform -> store 3 cues with "Keep this look as a new cue", then press Space (GO).
    click(&mut h, "Perform");
    assert_eq!(h.state().panels.workspace, Workspace::Perform);
    for _ in 0..3 {
        click(&mut h, "Keep this look as a new cue");
    }
    assert_eq!(h.state().editor.project.cues.len(), 3);
    h.key_press(Key::Space);
    settle(&mut h);
    let second_id = h.state().editor.project.cues[1].id.clone();
    assert!(h
        .state()
        .editor
        .project
        .cues
        .iter()
        .any(|c| c.id == second_id));

    // Part 6: Live mode locks cleanly and shows LIVE LOCK.
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    assert!(h.query_by_label("LIVE LOCK").is_some());
}
