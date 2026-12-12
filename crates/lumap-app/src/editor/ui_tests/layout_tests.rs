//! Layout containment, Step 4 sub-tab navigation, and `← Back to Show` breadcrumb tests.

use super::*;
use egui_kittest::kittest::Queryable;

#[test]
fn step_tabs_and_step4_subtabs_fit_1280x720_without_overflow() {
    let _settings = settings_guard();
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1280.0, 720.0))
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(3);

    for tab in ["1 Setup", "2 Map", "3 Content", "4 Show"] {
        step(&mut h, tab);
        let r = h.get_by_label(tab).rect();
        assert!(r.max.x <= 1280.5 && r.max.y <= 720.5, "{tab} out of bounds");
    }

    for subtab in ["Show", "Room", "Interactive", "Control"] {
        h.get_by_role_and_label(Role::Button, subtab).scroll_to_me();
        settle(&mut h);
        h.get_by_role_and_label(Role::Button, subtab).click();
        settle(&mut h);
        let r = h.get_by_role_and_label(Role::Button, subtab).rect();
        assert!(
            r.min.x >= 0.0 && r.max.x <= 1280.5 && r.max.y <= 720.5,
            "Step 4 sub-tab {subtab} overflowed 1280x720"
        );
    }

    // Selecting a surface in Step 4 reveals the `← Back to Show` breadcrumb.
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    assert!(h.query_by_label("← Back to Show").is_some());
    click(&mut h, "← Back to Show");
    assert_eq!(h.state().editor.selection, Selection::None);
}

#[test]
fn coach_bar_and_status_quick_actions_work() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    settle(&mut h);
    assert!(!h.state().panels.coach_dismissed);

    click(&mut h, "Hide coach bar");
    assert!(h.state().panels.coach_dismissed);

    click(&mut h, "Menu");
    click(&mut h, "Show coach bar");
    assert!(!h.state().panels.coach_dismissed);

    // Clicking the snap pill toggles snapping cleanly.
    let initial_snap = h.state().canvas.handles.snap;
    let snap_label = if initial_snap { "snap on" } else { "snap off" };
    click(&mut h, snap_label);
    assert_ne!(h.state().canvas.handles.snap, initial_snap);

    // Clicking OSC pill opens Step 4 Control tab.
    click(&mut h, "OSC off");
    assert_eq!(
        h.state().panels.step,
        crate::editor::panels::shell::Step::Show
    );
    assert_eq!(
        h.state().panels.show_tab,
        crate::editor::panels::steps::controllers::ShowTab::Control
    );
}

fn harness_sized(editor: Editor, width: f32, height: f32) -> Harness<'static, LumapApp> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(width, height))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    h.run_steps(2);
    h
}

#[test]
fn responsive_steps_and_dialogs_fit_800x500_900x640_1024x680() {
    let _settings = settings_guard();
    for (w, h_px) in [(800.0, 500.0), (900.0, 640.0), (1024.0, 680.0)] {
        let mut h = harness_sized(Editor::new(demo_project(), None), w, h_px);
        for tab in ["1 Setup", "2 Map", "3 Content", "4 Show"] {
            step(&mut h, tab);
            let r = h.get_by_label(tab).rect();
            assert!(
                r.min.x >= 0.0 && r.max.x <= w + 1.0 && r.max.y <= h_px + 1.0,
                "{w}x{h_px}: {tab} overflowed ({r:?})"
            );
            if let Some(canvas_rect) = h.state().canvas.last_rect {
                assert!(
                    canvas_rect.width() >= 180.0 && canvas_rect.height() >= 100.0,
                    "{w}x{h_px}: {tab} crushed canvas to {canvas_rect:?}"
                );
            }
        }

        // Open Settings and verify its top control and footer button stay within the viewport.
        menu(&mut h, "Menu", "Settings…");
        for label in ["Show the start page when lumap opens", "Close settings"] {
            let r = h.get_by_label(label).rect();
            assert!(
                r.min.x >= 0.0 && r.max.x <= w + 1.0 && r.max.y <= h_px + 1.0,
                "{w}x{h_px}: Settings {label:?} out of bounds ({r:?})"
            );
        }
        h.state_mut().panels.settings_open = false;
        settle(&mut h);

        // Open Go live and verify the sheet stays inside the viewport.
        click(&mut h, "Go live");
        if let Some(go_btn) = h.query_by_label("Go live anyway") {
            let gr = go_btn.rect();
            assert!(
                gr.min.x >= 0.0 && gr.max.x <= w + 1.0 && gr.max.y <= h_px + 1.0,
                "{w}x{h_px}: Go live modal overflowed ({gr:?})"
            );
        } else if let Some(cancel) = h.query_by_label("Cancel") {
            let cr = cancel.rect();
            assert!(
                cr.min.x >= 0.0 && cr.max.x <= w + 1.0 && cr.max.y <= h_px + 1.0,
                "{w}x{h_px}: Go live cancel overflowed ({cr:?})"
            );
        }
    }
}

#[test]
fn scan_adjust_modal_shows_full_camera_pane_and_controls_without_crushing() {
    let _settings = settings_guard();
    for (w, h_px) in [(1280.0, 720.0), (900.0, 600.0)] {
        let mut h = harness_sized(Editor::new(demo_project(), None), w, h_px);
        let actions = crate::editor::panels::Actions {
            scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
            ..Default::default()
        };
        h.state_mut()
            .run_scan_action(&actions, std::time::Instant::now());
        h.run_steps(2);
        h.state_mut()
            .scan
            .as_mut()
            .unwrap()
            .set_adjust_for_test(vec![
                "Cut off at the right: aim the camera slightly wider.".into()
            ]);
        h.run_steps(3);

        let pane = h.get_by_label("What the camera sees").rect();
        assert!(
            pane.height() >= 160.0 && pane.max.y <= h_px + 1.0,
            "{w}x{h_px}: scan camera pane crushed or clipped ({pane:?})"
        );
        for label in [
            "Fix the camera first",
            "Check again",
            "Scan anyway",
            "Stop scanning",
        ] {
            let r = h.get_by_label(label).rect();
            assert!(
                r.min.x >= 0.0 && r.max.x <= w + 1.0 && r.max.y <= h_px + 1.0,
                "{w}x{h_px}: {label:?} out of bounds ({r:?})"
            );
        }
    }
}

#[test]
fn clicking_snow_that_settles_creates_full_frame_room_layer_and_low_fps_scan_starts() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.surfaces.clear();
    let mut h = harness(Editor::new(project, None));
    step(&mut h, "3 Content");
    click(&mut h, "Snow that settles");

    let e = &h.state().editor;
    assert_eq!(e.project.surfaces.len(), 1);
    let surf = &e.project.surfaces[0];
    assert_eq!(
        surf.warp,
        lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad::full_frame())
    );
    let src = e.project.source(&surf.source).unwrap();
    assert!(matches!(
        src.kind,
        lumap_core::project::SourceKind::Room {
            effect: lumap_core::project::RoomEffect::Snow,
            ..
        }
    ));

    // Low editor FPS (e.g. 8 fps) should warn & pause previews rather than blocking Scan.
    let mut at = std::time::Instant::now();
    for _ in 0..25 {
        h.state_mut().pace.begin(at, false);
        at += std::time::Duration::from_millis(125);
        h.state_mut()
            .pace
            .done(crate::editor::pace::Part::Panels, at);
    }
    assert!(h
        .state()
        .pace
        .slow_for_scan(&h.state().editor.sources)
        .is_some());
    assert!(h
        .state_mut()
        .start_scan(crate::editor::scan::Kind::Full, Some("left"), at)
        .is_ok());
}

#[test]
fn top_bar_projector_toggle_and_layer_order_buttons_work() {
    let _settings = settings_guard();
    // Single-display check: toggle Projector preview open & closed without a full-size deferred
    // DISPLAY2 viewport covering the top bar inside kittest.
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().monitors.truncate(1);
    settle(&mut h);

    assert!(h.state().editor.open_outputs.is_empty());
    click(&mut h, "Show on wall");
    assert!(!h.state().editor.open_outputs.is_empty());
    assert!(h.query_by_label("Projector on").is_some());

    click(&mut h, "Projector on");
    assert!(h.state().editor.open_outputs.is_empty());
    assert!(h.query_by_label("Show on wall").is_some());

    // Two-display check: unplaced outputs automatically place onto free displays when opened.
    let mut project = demo_project();
    project.outputs[0].placement = None;
    project.outputs[1].placement = None;
    let mut placed_h = harness(Editor::new(project, None));
    click(&mut placed_h, "Show on wall");
    assert!(!placed_h.state().editor.open_outputs.is_empty());
    assert!(placed_h
        .state()
        .editor
        .project
        .outputs
        .iter()
        .any(|o| o.placement.is_some()));

    step(&mut h, "2 Map");
    click(&mut h, "right");
    let top_before = h
        .state()
        .editor
        .project
        .surfaces_for_output("right")
        .last()
        .unwrap()
        .id
        .clone();
    click(&mut h, &top_before);
    click(&mut h, "Send layer to back");
    let back_after = h
        .state()
        .editor
        .project
        .surfaces_for_output("right")
        .first()
        .unwrap()
        .id
        .clone();
    assert_eq!(back_after, top_before);
}

#[test]
fn stale_disconnected_placement_auto_replaces_onto_free_projector_and_single_display_warns() {
    let _settings = settings_guard();
    let mut project = demo_project();
    project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: r"\\.\DISPLAY99".into(),
        x: 5000,
        y: 0,
    });
    let mut h = harness(Editor::new(project, None));
    click(&mut h, "Show on wall");
    assert_eq!(
        h.state().editor.project.outputs[0]
            .placement
            .as_ref()
            .map(|p| p.monitor.as_str()),
        Some("DISPLAY2")
    );
    assert!(h.state().editor.status.contains("fullscreen"));

    let mut single_project = demo_project();
    single_project.outputs[0].placement = None;
    single_project.outputs[1].placement = None;
    let mut single_h = harness(Editor::new(single_project, None));
    single_h.state_mut().monitors.truncate(1);
    settle(&mut single_h);
    click(&mut single_h, "Show on wall");
    assert!(
        single_h.state().editor.status.contains("Win+P"),
        "expected Win+P guidance, got {:?}",
        single_h.state().editor.status
    );
}

#[test]
fn right_inspector_and_top_bar_do_not_clip_at_1024x680() {
    let _settings = settings_guard();
    let mut h = harness_sized(Editor::new(demo_project(), None), 1024.0, 680.0);
    step(&mut h, "3 Content");
    let first_surf = h.state().editor.project.surfaces[0].id.clone();
    h.state_mut().editor.selection = Selection::Surface {
        id: first_surf,
        mask: None,
    };
    settle(&mut h);
    for label in ["Go live", "Apply look", "Reset shape"] {
        let r = h.get_by_label(label).rect();
        assert!(
            r.min.x >= -0.5 && r.max.x <= 1025.0,
            "{label} clipped horizontally at 1024x680: {r:?}"
        );
    }
}
