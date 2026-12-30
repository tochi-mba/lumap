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

    for tab in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
        workspace(&mut h, tab);
        let r = h.get_by_label(tab).rect();
        assert!(r.max.x <= 1280.5 && r.max.y <= 720.5, "{tab} out of bounds");
    }

    for subtab in ["Show", "Control"] {
        h.get_by_role_and_label(Role::Button, subtab).scroll_to_me();
        settle(&mut h);
        h.get_by_role_and_label(Role::Button, subtab).click();
        settle(&mut h);
        let r = h.get_by_role_and_label(Role::Button, subtab).rect();
        assert!(
            r.min.x >= 0.0 && r.max.x <= 1280.5 && r.max.y <= 720.5,
            "Perform sub-tab {subtab} overflowed 1280x720"
        );
    }

    // Selecting a surface in Perform preserves the deck and offers an Edit in Design chip.
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    assert!(h.query_by_label("Edit in Design").is_some());
    click(&mut h, "Clear");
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
    click(&mut h, "Snap corners");
    assert_ne!(h.state().canvas.handles.snap, initial_snap);
    click(&mut h, "Snap corners");
    assert_eq!(h.state().canvas.handles.snap, initial_snap);

    // Clicking OSC pill opens Perform Control tab.
    click(&mut h, "OSC off");
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Perform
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
        for tab in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
            workspace(&mut h, tab);
            let r = h.get_by_label(tab).rect();
            assert!(
                r.min.x >= 0.0 && r.max.x <= w + 1.0 && r.max.y <= h_px + 1.0,
                "{w}x{h_px}: {tab} overflowed ({r:?})"
            );
            let canvas_rect = h
                .state()
                .canvas
                .last_rect
                .unwrap_or_else(|| panic!("{w}x{h_px}: {tab} drew no canvas"));
            assert!(
                canvas_rect.width() >= 180.0 && canvas_rect.height() >= 100.0,
                "{w}x{h_px}: {tab} crushed canvas to {canvas_rect:?}"
            );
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
        let go_btn = h
            .query_by_label("Go live anyway")
            .or_else(|| h.query_by_label("Go live now"))
            .unwrap_or_else(|| panic!("{w}x{h_px}: Go live modal missing primary Go live button"));
        let gr = go_btn.rect();
        assert!(
            gr.min.x >= 0.0 && gr.max.x <= w + 1.0 && gr.max.y <= h_px + 1.0,
            "{w}x{h_px}: Go live modal overflowed ({gr:?})"
        );
        let not_yet = h
            .query_by_label("Not yet")
            .unwrap_or_else(|| panic!("{w}x{h_px}: Go live modal missing \"Not yet\" button"));
        let nr = not_yet.rect();
        assert!(
            nr.min.x >= 0.0 && nr.max.x <= w + 1.0 && nr.max.y <= h_px + 1.0,
            "{w}x{h_px}: Go live \"Not yet\" overflowed ({nr:?})"
        );
    }
}

#[test]
fn scan_adjust_modal_shows_full_camera_pane_and_controls_without_crushing() {
    let _settings = settings_guard();
    for (w, h_px) in [(1280.0, 720.0), (900.0, 600.0)] {
        let mut h = harness_sized(Editor::new(demo_project(), None), w, h_px);
        h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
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
    design_library(&mut h);
    click(&mut h, "Snow that settles");

    let e = &h.state().editor;
    assert_eq!(e.project.surfaces.len(), 1);
    let surf = &e.project.surfaces[0];
    assert_eq!(
        surf.warp,
        WarpKind::Quad(lumap_core::warp::Quad::full_frame())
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
    h.state_mut().pace = crate::editor::pace::Pace::default();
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
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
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
    click(&mut h, "Output: Off");
    click(&mut h, "Turn the wall on");
    assert!(!h.state().editor.open_outputs.is_empty());
    assert!(h.query_by_label("PREVIEW WINDOW").is_some());

    click(&mut h, "Turn the wall off");
    click(&mut h, "Close output menu");
    assert!(h.state().editor.open_outputs.is_empty());
    assert!(h.query_by_label("Output: Off").is_some());

    // Two-display check: unplaced outputs automatically place onto free displays when opened.
    let mut project = demo_project();
    project.outputs[0].placement = None;
    project.outputs[1].placement = None;
    let mut placed_h = harness(Editor::new(project, None));
    click(&mut placed_h, "Output: Off");
    click(&mut placed_h, "Turn the wall on");
    assert!(!placed_h.state().editor.open_outputs.is_empty());
    assert!(placed_h
        .state()
        .editor
        .project
        .outputs
        .iter()
        .any(|o| o.placement.is_some()));
    assert!(placed_h.query_by_label("LIVE: Disp 2").is_some());

    design_surfaces(&mut h);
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
    click(&mut h, "Transform");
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
    click(&mut h, "Output: Off");
    click(&mut h, "Turn the wall on");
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
    click(&mut single_h, "Output: Off");
    click(&mut single_h, "Turn the wall on");
    assert!(
        single_h.state().editor.status.contains("Win+P"),
        "expected Win+P guidance, got {:?}",
        single_h.state().editor.status
    );
    assert!(single_h.query_by_label("PREVIEW WINDOW").is_some());
}

#[test]
fn right_inspector_and_top_bar_do_not_clip_at_1024x680() {
    let _settings = settings_guard();
    let mut h = harness_sized(Editor::new(demo_project(), None), 1024.0, 680.0);
    design_library(&mut h);
    let first_surf = h.state().editor.project.surfaces[0].id.clone();
    h.state_mut().editor.selection = Selection::Surface {
        id: first_surf,
        mask: None,
    };
    settle(&mut h);
    for label in ["Go live", "Content", "Transform", "Masks & Pins"] {
        let r = h.get_by_label(label).rect();
        assert!(
            r.min.x >= -0.5 && r.max.x <= 1025.0,
            "{label} clipped horizontally at 1024x680: {r:?}"
        );
    }
    click(&mut h, "Transform");
    let r = h.get_by_label("Fill the whole picture").rect();
    assert!(
        r.min.x >= -0.5 && r.max.x <= 1025.0,
        "Fill the whole picture clipped horizontally at 1024x680: {r:?}"
    );
}

#[test]
fn five_workspace_top_bar_is_single_row_at_800x500_1280x760_and_4k() {
    let _settings = settings_guard();
    for (w, h_px) in [
        (800.0, 500.0),
        (1280.0, 760.0),
        (1400.0, 900.0),
        (3840.0, 2160.0),
    ] {
        let h = harness_sized(Editor::new(demo_project(), None), w, h_px);
        let tabs: Vec<(&str, egui::Rect)> = ["Rig", "Design", "Ambient", "Interactive", "Perform"]
            .into_iter()
            .map(|lbl| (lbl, h.get_by_label(lbl).rect()))
            .collect();
        let top_y = tabs[0].1.center().y;
        assert!(
            tabs[0].1.max.y <= 43.0,
            "{w}x{h_px}: top bar taller than 40px ({:?})",
            tabs[0].1
        );
        for (lbl, rect) in &tabs {
            assert!(
                (rect.center().y - top_y).abs() <= 2.0,
                "{w}x{h_px}: {lbl} wrapped off single row: {rect:?}"
            );
            assert!(rect.max.x <= w + 0.5, "{w}x{h_px}: {lbl} clipped");
        }
        let perform_right = tabs.last().unwrap().1.max.x;
        for ctrl in ["Menu", "Go live", "Output: Off"] {
            let r = h.get_by_label(ctrl).rect();
            assert!(
                (r.center().y - top_y).abs() <= 2.0,
                "{w}x{h_px}: {ctrl} wrapped off single row: {r:?}"
            );
            assert!(
                r.min.x >= perform_right - 0.5,
                "{w}x{h_px}: {ctrl} ({r:?}) overlaps Perform tab (max.x={perform_right})"
            );
            assert!(r.max.x <= w + 0.5, "{w}x{h_px}: {ctrl} clipped");
        }
    }
}

#[test]
fn copilot_drawer_slides_over_without_shrinking_canvas() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    let canvas_before = h.state().canvas.last_rect.unwrap().width();

    click(&mut h, "Co-Pilot");
    assert!(h.state().live.assistant.open);
    assert!(h.query_by_label("Lumap Co-Pilot").is_some());
    assert!(h.query_by_label("Close Co-Pilot").is_some());
    let canvas_with_drawer = h.state().canvas.last_rect.unwrap().width();
    assert!(
        (canvas_before - canvas_with_drawer).abs() < 0.5,
        "Co-Pilot drawer must overlay instead of shrinking canvas: before={canvas_before}, after={canvas_with_drawer}"
    );

    click(&mut h, "Close Co-Pilot");
    assert!(!h.state().live.assistant.open);
}

#[test]
fn ctrl_number_switches_workspaces_and_preserves_whole_room() {
    use crate::editor::canvas::CanvasView;
    use crate::editor::panels::shell::Workspace;

    let _settings = settings_guard();

    let mut h = harness(Editor::new(demo_project(), None));
    let left = h.state().editor.project.outputs[0].id.clone();
    let scan = crate::editor::wall::tests::leaning_scan(&left);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    design_surfaces(&mut h);
    h.state_mut().canvas.view = CanvasView::WholeRoom;
    settle(&mut h);

    for (key, expected) in [
        (Key::Num1, Workspace::Rig),
        (Key::Num2, Workspace::Design),
        (Key::Num3, Workspace::Ambient),
        (Key::Num4, Workspace::Interactive),
        (Key::Num5, Workspace::Perform),
    ] {
        h.key_press_modifiers(Modifiers::COMMAND, key);
        settle(&mut h);
        assert_eq!(h.state().panels.workspace, expected);
        assert_eq!(
            h.state().canvas.view,
            CanvasView::WholeRoom,
            "switching to {expected:?} must preserve WholeRoom view"
        );
    }
}

#[test]
fn canvas_selection_does_not_hijack_ambient_interactive_or_perform_right_rails() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);

    for (ws_label, expected_control) in [
        ("Ambient", "Room Lamp"),
        ("Interactive", "Enable AI Companion"),
        ("Perform", "Keep this look as a new cue"),
    ] {
        workspace(&mut h, ws_label);
        assert!(
            h.query_all_by_label(expected_control).next().is_some(),
            "{ws_label} right rail was hijacked (missing `{expected_control}`)"
        );
        assert!(h.query_by_label("Edit in Design").is_some());
    }

    click(&mut h, "Edit in Design");
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Design
    );
}

#[test]
fn starter_and_studio_mode_toggle_persists_to_settings() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    assert_eq!(h.state().panels.ui_mode, crate::settings::UiMode::Starter);

    click(&mut h, "Studio");
    assert_eq!(h.state().panels.ui_mode, crate::settings::UiMode::Studio);
    assert_eq!(
        crate::settings::Settings::load().ui_mode,
        crate::settings::UiMode::Studio
    );

    click(&mut h, "Starter");
    assert_eq!(h.state().panels.ui_mode, crate::settings::UiMode::Starter);
    assert_eq!(
        crate::settings::Settings::load().ui_mode,
        crate::settings::UiMode::Starter
    );
}

#[test]
fn output_pill_reports_honest_states_and_popover_controls() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(h.query_by_label("Output: Off").is_some());

    // Open on single floating preview -> PREVIEW WINDOW (never LIVE fullscreen).
    h.state_mut().monitors.truncate(1);
    settle(&mut h);
    click(&mut h, "Output: Off");
    click(&mut h, "Turn the wall on");
    assert!(h.query_by_label("PREVIEW WINDOW").is_some());

    // Reconnect DISPLAY2 and place left onto it -> LIVE: Disp 2.
    h.state_mut().monitors = monitors();
    let disp2 = h.state().monitors[1].clone();
    h.state_mut().editor.place_output("left", Some(&disp2));
    settle(&mut h);
    assert!(h.query_by_label("LIVE: Disp 2").is_some());

    // Test Card & Identify inside popover.
    click(&mut h, "Flash the names");
    assert!(h.state().editor.identify_until.is_some());
    click(&mut h, "Test picture");
    assert_eq!(
        h.state().editor.project.output("left").unwrap().overlay,
        Some(lumap_core::project::Overlay::Grid)
    );
    click(&mut h, "Test picture");
    assert_eq!(
        h.state().editor.project.output("left").unwrap().overlay,
        None
    );

    // Unplug DISPLAY2 while left stays assigned -> DISCONNECTED.
    h.state_mut().monitors.truncate(1);
    settle(&mut h);
    assert!(h.query_by_label("DISCONNECTED").is_some());

    // Engage Hold Wall (on placed restored monitor) -> HOLDING WALL; Blackout overrides -> BLACKOUT.
    h.state_mut().monitors = monitors();
    settle(&mut h);
    click(&mut h, crate::editor::panels::param_menu::hold_label(false));
    assert!(h.query_by_label("HOLDING WALL").is_some());
    click(&mut h, "Blackout");
    assert!(h
        .query_by_role_and_label(Role::Button, "BLACKOUT")
        .is_some());
}

#[test]
fn hold_wall_freezes_output_scene_until_the_push() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    click(&mut h, "Output: Off");
    click(&mut h, "Turn the wall on");
    let baseline = h.state_mut().editor.output_scene("left").unwrap();
    let surf_id = h.state().editor.project.surfaces_for_output("left")[0]
        .id
        .clone();

    click(&mut h, crate::editor::panels::param_menu::hold_label(false));
    assert!(h.state().editor.stage.wall_held);

    // Edit the live canvas (turn off visibility of surface 0 on left) while wall is held.
    let sid = surf_id;
    h.state_mut().editor.edit(move |p| {
        if let Some(s) = p.surface_mut(&sid) {
            s.visible = false;
        }
    });
    let live_now = crate::editor::scene_for(&mut h.state_mut().editor, "left").unwrap();
    let held_now = h.state_mut().editor.output_scene("left").unwrap();
    assert_ne!(
        live_now.draws.len(),
        baseline.draws.len(),
        "live canvas should reflect private edit"
    );
    assert_eq!(
        held_now.draws.len(),
        baseline.draws.len(),
        "output_scene must remain frozen while Hold Wall is active"
    );

    // The push publishes the pending edit, and the wall is still held.
    h.get_all_by_label(crate::editor::panels::output_pill::PUSH)
        .last()
        .unwrap()
        .click();
    settle(&mut h);
    assert!(h.state().editor.stage.wall_held);
    let pushed_now = h.state_mut().editor.output_scene("left").unwrap();
    assert_eq!(pushed_now.draws.len(), live_now.draws.len());
    // The press that held the wall lets it go.
    h.get_all_by_label(crate::editor::panels::param_menu::hold_label(true))
        .last()
        .unwrap()
        .click();
    settle(&mut h);
    assert!(!h.state().editor.stage.wall_held);
}

#[test]
fn stage_view_click_monitor_assigns_projector_and_shows_optical_blends() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(h.state().canvas.is_stage());
    assert_eq!(h.state().canvas.stage_monitor_rects.len(), 2);

    // Clicking the second monitor assigns the first unplaced projector ("left") onto DISPLAY2.
    let disp2_rect = h.state().canvas.stage_monitor_rects[1].1;
    click_at(&mut h, disp2_rect.center());
    assert_eq!(h.state().editor.selection, Selection::Output("left".into()));
    assert_eq!(
        h.state()
            .editor
            .project
            .output("left")
            .unwrap()
            .placement
            .as_ref()
            .map(|p| p.monitor.as_str()),
        Some("DISPLAY2")
    );

    // Assigning right onto DISPLAY1 creates adjacent extended monitors -> Suggest blends sets 12% seams.
    h.state_mut().editor.selection = Selection::Output("right".into());
    settle(&mut h);
    let disp1_rect = h.state().canvas.stage_monitor_rects[0].1;
    click_at(&mut h, disp1_rect.center());
    h.state_mut()
        .editor
        .project
        .output_mut("left")
        .unwrap()
        .blend = lumap_core::blend::EdgeBlend::none();
    h.state_mut()
        .editor
        .project
        .output_mut("right")
        .unwrap()
        .blend = lumap_core::blend::EdgeBlend::none();
    settle(&mut h);
    click(&mut h, "Suggest blends");
    assert!(
        (h.state()
            .editor
            .project
            .output("right")
            .unwrap()
            .blend
            .right
            .width
            - 0.12)
            .abs()
            < 1e-6
    );
    assert!(
        (h.state()
            .editor
            .project
            .output("left")
            .unwrap()
            .blend
            .left
            .width
            - 0.12)
            .abs()
            < 1e-6
    );
}

#[test]
fn gamma_bracket_keys_target_selected_output_first() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    h.state_mut().canvas.output = Some("left".into());
    h.state_mut().editor.selection = Selection::Output("right".into());
    settle(&mut h);

    let left_before = h.state().editor.project.output("left").unwrap().blend.gamma;
    let right_before = h
        .state()
        .editor
        .project
        .output("right")
        .unwrap()
        .blend
        .gamma;
    h.key_press_modifiers(Modifiers::ALT, Key::CloseBracket);
    settle(&mut h);

    assert!(
        (h.state()
            .editor
            .project
            .output("right")
            .unwrap()
            .blend
            .gamma
            - right_before
            - 0.05)
            .abs()
            < 1e-9
    );
    assert!(
        (h.state().editor.project.output("left").unwrap().blend.gamma - left_before).abs() < 1e-9
    );
}

#[test]
fn settings_window_scrolls_unconditionally_at_1280x760() {
    let _settings = settings_guard();
    let mut h = harness_sized(Editor::new(demo_project(), None), 1280.0, 760.0);
    menu(&mut h, "Menu", "Settings…");
    let close_rect = h.get_by_label("Close settings").rect();
    assert!(
        close_rect.max.y <= 760.0,
        "Close settings button clipped at 1280x760: {close_rect:?}"
    );
    click(&mut h, "Close settings");
    assert!(!h.state().panels.settings_open);
}

#[test]
fn welcome_3_paths_dedup_demo_snow_on_wall_and_unsaved_new_room() {
    use crate::editor::panels::{shell::Workspace, DesignTab};

    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);
    assert!(h.query_by_label("Start from the demo").is_some());
    // The one-projector demo is an option of the one demo button, not a second button.
    assert!(h.query_by_label("One projector only").is_some());
    assert!(h.query_by_label("1-Projector Demo").is_none());
    assert!(h.query_by_label("New Empty Room").is_some());
    assert!(
        h.query_by_label("Continue editing Two projector demo")
            .is_none(),
        "fresh demo launch must not duplicate Continue + Start demo"
    );

    // Clicking New Empty Room when dirty prompts Unsaved changes and stays on Home on Cancel.
    h.state_mut().editor.dirty = true;
    settle(&mut h);
    click(&mut h, "New Empty Room");
    assert!(h.query_by_label("Unsaved changes").is_some());
    assert!(h.state().panels.home);
    click(&mut h, "Cancel");
    assert!(h.state().panels.home);
    assert!(!h.state().editor.project.outputs.is_empty());

    // Discarding proceeds to a clean blank room and enters the editor.
    click(&mut h, "New Empty Room");
    click(&mut h, "Create without saving");
    assert!(!h.state().panels.home);
    assert!(h.state().editor.project.outputs.is_empty());

    // From a 0-output Welcome screen, Snow on wall auto-creates an output and lands in Design Library.
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, "Snow on wall");
    assert!(!h.state().panels.home);
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert_eq!(h.state().panels.workspace, Workspace::Design);
    assert_eq!(h.state().panels.design_tab, DesignTab::Library);
}

#[test]
fn the_start_page_offers_three_paths_says_displays_once_and_what_each_action_needs() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);
    for path in ["Try it", "Set up my room", "Open a show"] {
        assert!(
            h.query_by_label(path).is_some(),
            "the start page lacks {path}"
        );
    }
    // The harness has two displays: they are said once, with one Rescan and one empty room.
    assert_eq!(
        h.query_all_by_label("Rescan displays").count(),
        1,
        "one Rescan displays"
    );
    assert_eq!(h.query_all_by_label("New Empty Room").count(), 1);
    assert!(h
        .query_by_label("Displays found: Display 1 (1920x1080, this screen), Display 2 (1280x720)")
        .is_some());
    assert!(h.query_by_label("Create 1 projector").is_some());
    // Each quick action says what it needs beside it.
    for (action, need) in [
        (
            "Scan my room",
            "2. Needs a projector and a camera. The projector shows stripes for a minute or two while the camera learns the room.",
        ),
        (
            "Snow on wall",
            "3. Needs nothing to start: snow falls on your projector now, and settles on ledges and objects once the room is scanned.",
        ),
    ] {
        assert!(h.query_by_label(action).is_some(), "{action} is offered");
        assert!(h.query_by_label(need).is_some(), "{action} says what it needs");
    }
    // A fresh demo is nobody's room yet: no step of the setup is shown as done.
    for step in ["1. Projector", "2. Scan", "3. Effect"] {
        assert!(h.query_by_label(step).is_some());
    }

    // The one-projector option goes with the one demo button.
    click(&mut h, "One projector only");
    click(&mut h, "Start from the demo");
    assert!(!h.state().panels.home);
    assert_eq!(h.state().editor.project.name, "One projector demo");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    // Two displays are plugged in, so the demo plays on them, not in the preview.
    assert!(!h.state().wall_sim.open);
}
