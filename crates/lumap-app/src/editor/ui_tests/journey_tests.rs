//! Deterministic visual/layout snapshot regressions across viewports and a strict
//! zero-`state_mut()` UI-only end-to-end user journey test.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::a11y_tests::unnamed;
use super::{
    app, click, design_library, design_surfaces, harness, settings_guard, settle, workspace,
    Editor, LumapApp,
};
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;

fn snapshot_signature(h: &Harness<'static, LumapApp>, w: f32, h_px: f32) -> Vec<(String, String)> {
    let _ = h_px;
    let mut sig = Vec::new();
    for node in h.root().children_recursive() {
        let ak = node.accesskit_node();
        if ak.has_bounds() {
            let b = node.rect();
            assert!(
                b.min.x.is_finite()
                    && b.min.y.is_finite()
                    && b.max.x.is_finite()
                    && b.max.y.is_finite(),
                "non-finite node bounds: {b:?}"
            );
            assert!(
                b.max.x <= w + 16.0,
                "node overflowed viewport width {w}: {b:?}"
            );
        }
        if let Some(label) = ak.label() {
            let trimmed = label.trim();
            if !trimmed.is_empty() {
                sig.push((format!("{:?}", ak.role()), trimmed.to_string()));
            }
        }
    }
    sig
}

fn harness_sized(editor: Editor, w: f32, h_px: f32, home: bool) -> Harness<'static, LumapApp> {
    let mut app_state = app(editor);
    app_state.panels.home = home;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(w, h_px))
        .build_ui_state(|ui, st: &mut LumapApp| st.frame(ui), app_state);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h
}

#[test]
fn deterministic_view_snapshots_across_all_steps_and_1280x720() {
    let _settings = settings_guard();
    // 1. Welcome snapshot determinism + a11y
    let w1 = harness_sized(Editor::new(demo_project(), None), 1400.0, 900.0, true);
    let w2 = harness_sized(Editor::new(demo_project(), None), 1400.0, 900.0, true);
    assert!(
        unnamed(&w1).is_empty(),
        "Welcome unnamed: {:?}",
        unnamed(&w1)
    );
    assert_eq!(
        snapshot_signature(&w1, 1400.0, 900.0),
        snapshot_signature(&w2, 1400.0, 900.0)
    );

    // 2. All 4 steps + Go live modal at both 1400x900 and 1280x720
    for (vw, vh) in [(1400.0_f32, 900.0_f32), (1280.0_f32, 720.0_f32)] {
        let mut a = harness_sized(Editor::new(demo_project(), None), vw, vh, false);
        let mut b = harness_sized(Editor::new(demo_project(), None), vw, vh, false);
        for (idx, tab) in ["Rig", "Design", "Ambient", "Interactive", "Perform"]
            .iter()
            .enumerate()
        {
            workspace(&mut a, tab);
            workspace(&mut b, tab);
            assert_eq!(a.state().panels.workspace.number(), idx + 1);
            assert!(
                unnamed(&a).is_empty(),
                "{vw}x{vh} {tab} unnamed: {:?}",
                unnamed(&a)
            );
            assert_eq!(
                snapshot_signature(&a, vw, vh),
                snapshot_signature(&b, vw, vh)
            );
        }

        // Go live modal snapshot check
        click(&mut a, "Go live");
        click(&mut b, "Go live");
        assert!(
            unnamed(&a).is_empty(),
            "Go live modal unnamed: {:?}",
            unnamed(&a)
        );
        assert_eq!(
            snapshot_signature(&a, vw, vh),
            snapshot_signature(&b, vw, vh)
        );
    }

    // 3. Show mode operator deck snapshot check
    let mut s1 = harness(Editor::new(demo_project(), None));
    let mut s2 = harness(Editor::new(demo_project(), None));
    for h in [&mut s1, &mut s2] {
        click(h, "Go live");
        if h.query_by_label("Go live now").is_some() {
            click(h, "Go live now");
        } else {
            click(h, "Go live anyway");
        }
        assert!(h.state().editor.show_mode);
    }
    assert!(
        unnamed(&s1).is_empty(),
        "Show mode unnamed: {:?}",
        unnamed(&s1)
    );
    assert_eq!(
        snapshot_signature(&s1, 1400.0, 900.0),
        snapshot_signature(&s2, 1400.0, 900.0)
    );
}

#[test]
fn zero_shortcut_full_gui_journey() {
    let _settings = settings_guard();
    // Strictly ZERO `state_mut()` calls once the harness starts on Welcome.
    let mut h = harness_sized(Editor::new(demo_project(), None), 1400.0, 900.0, true);
    assert!(h.query_by_label("Start from the demo").is_some());
    assert!(h.state().panels.home);

    // Welcome -> Editor via visible button
    click(&mut h, "Start from the demo");
    assert!(!h.state().panels.home);

    // Rig -> Design (Surfaces)
    workspace(&mut h, "Rig");
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Rig
    );
    design_surfaces(&mut h);
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Design
    );

    // Select wall-left, apply a built-in look from Library, and add a surface through real buttons
    let initial_surfaces = h.state().editor.project.surfaces.len();
    click(&mut h, "wall-left");
    design_library(&mut h);
    click(&mut h, "Campfire");
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .source,
        "look-campfire"
    );
    design_surfaces(&mut h);
    click(&mut h, "+ surface");
    assert_eq!(
        h.state().editor.project.surfaces.len(),
        initial_surfaces + 1
    );

    // Design (Library)
    design_library(&mut h);
    assert_eq!(
        h.state().panels.design_tab,
        crate::editor::panels::DesignTab::Library
    );
    assert!(h.query_by_label("All").is_some());

    // Perform -> Store cue -> Go live -> Unlock editor
    workspace(&mut h, "Perform");
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Perform
    );
    click(&mut h, "Keep this look as a new cue");
    assert_eq!(h.state().editor.project.cues.len(), 1);
    if h.query_by_label("GO").is_some() {
        click(&mut h, "GO");
    }

    click(&mut h, "Go live");
    assert!(h.state().panels.golive);
    if h.query_by_label("Go live now").is_some() {
        click(&mut h, "Go live now");
    } else {
        click(&mut h, "Go live anyway");
    }
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    assert!(h.query_by_label("Unlock editor").is_some());

    click(&mut h, "Unlock editor");
    assert!(h.query_by_label("Tap again to unlock editor").is_some());
    click(&mut h, "Tap again to unlock editor");
    assert!(!h.state().editor.show_mode);
}
