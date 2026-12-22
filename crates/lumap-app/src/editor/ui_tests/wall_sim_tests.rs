use super::super::scan::ScanData;
use super::super::wall_sim::{pin_virtual_controller, SimTouchMode, WallSimView};
use super::*;
use crate::editor::panels::Actions;
use crate::settings::{AmbientLightMode, WallSimHost, WallSimModeSetting, WallSimSettings};
use egui_kittest::kittest::NodeT;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};

pub(super) fn scanned_unplugged_editor() -> (Editor, String) {
    let mut editor = Editor::new(demo_project(), None);
    let out_id = editor.project.outputs[0].id.clone();
    let (w, h) = (32u32, 24u32);
    let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            proj[(y * w + x) as usize] = [x as f32, y as f32];
        }
    }
    let corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj,
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    };
    let scan_dir = std::env::temp_dir().join("lumap-wall-sim-test");
    let scan = ScanData::build(
        &out_id,
        scan_dir.clone(),
        "Main Cam",
        corr,
        Gray::from_fn(w, h, |_, _| 210),
        Gray::from_fn(w, h, |_, _| 18),
        &Rgba::new(w, h),
        &lumap_vision::graycode::ScanStats::default(),
    );
    editor.project.outputs[0].scan = Some(scan_dir.display().to_string());
    editor.scans.put(scan);
    (editor, out_id)
}

#[test]
fn top_bar_and_ctrl_shift_m_toggle_wall_sim_everywhere() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.wall_sim = WallSimSettings::default();
    assert!(!h.state().wall_sim.open);

    click(&mut h, "Practice wall");
    assert!(h.state().wall_sim.open);
    assert!(h.query_by_label("Pop out").is_some());

    // Ctrl+Shift+M closes from Editor.
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::M);
    settle(&mut h);
    assert!(!h.state().wall_sim.open);

    // Ctrl+Shift+M opens during built-in Game Mode.
    h.state_mut().editor.start_builtin_game();
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::M);
    settle(&mut h);
    assert!(h.state().wall_sim.open);

    // Stop game and verify Show Mode button + Ctrl+Shift+M both toggle Wall Sim.
    h.state_mut().editor.stop_builtin_game();
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.state().wall_sim.open);
    click(&mut h, "Practice wall");
    assert!(!h.state().wall_sim.open);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::M);
    settle(&mut h);
    assert!(h.state().wall_sim.open);
}

#[test]
fn host_toggle_preserves_state_and_mode_controls_update_settings() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.wall_sim = WallSimSettings::default();
    h.state_mut().wall_sim.open = true;
    h.state_mut().wall_sim.split_x = 0.35;
    settle(&mut h);

    click(&mut h, "Side by side");
    assert_eq!(
        h.state().settings.wall_sim.mode,
        WallSimModeSetting::SplitWipeCompare
    );

    click(&mut h, "As sent");
    assert_eq!(
        h.state().settings.wall_sim.mode,
        WallSimModeSetting::RawProjector
    );

    // Pop out to detached fallback window in headless kittest, preserving state.
    click(&mut h, "Pop out");
    assert_eq!(
        h.state().settings.wall_sim.host,
        WallSimHost::DetachedViewport
    );
    assert!(h.state().wall_sim.open);
    assert_eq!(h.state().wall_sim.split_x, 0.35);
    assert_eq!(
        h.state().settings.wall_sim.mode,
        WallSimModeSetting::RawProjector
    );

    // Switch back to Embedded PiP via Dock button, then Simulated mode.
    click(&mut h, "Dock");
    assert_eq!(h.state().settings.wall_sim.host, WallSimHost::EmbeddedPip);
    assert!(h.state().wall_sim.open);

    click(&mut h, "Simulated");
    assert_eq!(
        h.state().settings.wall_sim.mode,
        WallSimModeSetting::SimulatedWall
    );

    // Scan ambient reset button returns ambient_source to MeasuredFromScan.
    h.state_mut().settings.wall_sim.ambient_source = AmbientLightMode::CustomSlider;
    click(&mut h, "Scan");
    assert_eq!(
        h.state().settings.wall_sim.ambient_source,
        AmbientLightMode::MeasuredFromScan
    );

    h.state_mut().settings.wall_sim = WallSimSettings::default();
}

#[test]
fn unplugged_prompt_opens_and_dismisses_and_offline_game_auto_opens() {
    let _settings = settings_guard();
    let (editor, out_id) = scanned_unplugged_editor();
    let mut h = harness(editor);
    h.state_mut().settings.wall_sim = WallSimSettings::default();
    // Leave only the operator monitor plugged in so the scanned projector is offline.
    h.state_mut().monitors.truncate(1);
    settle(&mut h);

    assert!(h.query_by_label("Open Practice wall").is_some());
    click(&mut h, "Dismiss");
    assert!(h.query_by_label("Open Practice wall").is_none());

    // Reset prompt dismissal and accept Open Practice wall.
    h.state_mut().wall_sim.prompt_dismissed_for = None;
    settle(&mut h);
    click(&mut h, "Open Practice wall");
    assert!(h.state().wall_sim.open);

    // Offline quick_play_game auto-opens Wall Sim when no placed projector window opens.
    h.state_mut().wall_sim.open = false;
    h.state_mut().editor.open_outputs.clear();
    let actions = Actions {
        quick_play_game: true,
        ..Actions::default()
    };
    let ctx = h.ctx.clone();
    h.state_mut().run_actions(actions, &ctx);
    settle(&mut h);
    assert!(h.state().editor.builtin_game_active());
    assert!(h.state().wall_sim.open);

    // Cycle Sim touch tool and inject pointer into room::Runtime without panic.
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::Off);
    click(&mut h, "Sim: Off");
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::ShadowBlob);
    click(&mut h, "Sim: Shadow");
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::LightSpot);

    h.state_mut().wall_sim.sim_pointer = Some((out_id.clone(), [0.4, 0.5], false));
    settle(&mut h);

    // Virtual controller pin maps view coordinates onto project controller_location.
    pin_virtual_controller(
        &mut h.state_mut().editor,
        &WallSimView::SingleProjector(out_id),
        [0.5, 0.5],
        "",
    );
    assert!(h.state().editor.project.game.controller_location.is_some());

    h.state_mut().settings.wall_sim = WallSimSettings::default();
}

/// The demo show with the Simulated Wall open in the editor, on default settings.
fn open_wall_sim() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.wall_sim = WallSimSettings::default();
    h.state_mut().wall_sim.open = true;
    settle(&mut h);
    h
}

#[test]
fn bar_toggles_say_what_they_do_and_options_holds_the_presets() {
    let _settings = settings_guard();
    let mut h = open_wall_sim();

    // The two picture toggles go by what they do, not by "Optics" and "Lamp".
    assert_eq!(h.query_all_by_label("Optics").count(), 0);
    assert_eq!(h.query_all_by_label("Lamp").count(), 0);
    let blur = h.state().settings.wall_sim.optics_sim;
    click(&mut h, "Blur and shadows");
    assert_eq!(h.state().settings.wall_sim.optics_sim, !blur);
    let glow = h.state().settings.wall_sim.show_controller_glow;
    click(&mut h, "Controller glow");
    assert_eq!(h.state().settings.wall_sim.show_controller_glow, !glow);

    // The room-light presets were in the right-click menu only; Options shows them.
    assert_eq!(h.query_all_by_label("Daylight (80%)").count(), 0);
    click(&mut h, "Room and light");
    for preset in [
        "Midnight (0%)",
        "Dim Lamp (25%)",
        "Measured Scan Light",
        "Daylight (80%)",
    ] {
        assert!(h.query_by_label(preset).is_some(), "{preset} is in Options");
    }
    // Outside Wipe there is no divider to turn, so that item is greyed out.
    assert!(h
        .get_by_label("Flip wipe axis")
        .accesskit_node()
        .is_disabled());
    click(&mut h, "Daylight (80%)");
    assert_eq!(h.state().settings.wall_sim.room_ambient, 0.8);
    assert_eq!(
        h.state().settings.wall_sim.ambient_source,
        AmbientLightMode::CustomSlider
    );
    assert_eq!(
        h.query_all_by_label("Daylight (80%)").count(),
        0,
        "choosing a preset closes the menu"
    );

    // The scan's own light keeps the level the slider was left at.
    click(&mut h, "Room and light");
    click(&mut h, "Measured Scan Light");
    assert_eq!(
        h.state().settings.wall_sim.ambient_source,
        AmbientLightMode::MeasuredFromScan
    );
    assert_eq!(h.state().settings.wall_sim.room_ambient, 0.8);

    // In Wipe the divider can be turned from the same menu.
    click(&mut h, "Side by side");
    assert!(h.state().wall_sim.split_vertical);
    click(&mut h, "Room and light");
    click(&mut h, "Flip wipe axis");
    assert!(!h.state().wall_sim.split_vertical);

    h.state_mut().settings.wall_sim = WallSimSettings::default();
}

#[test]
fn the_touch_simulator_is_off_and_greyed_out_in_wipe() {
    let _settings = settings_guard();
    let mut h = open_wall_sim();

    click(&mut h, "Sim: Off");
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::ShadowBlob);
    assert!(!h.get_by_label("Sim: Shadow").accesskit_node().is_disabled());

    // In Wipe a drag in the picture moves the divider, so the tool is switched off...
    click(&mut h, "Side by side");
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::Off);
    assert!(h.state().wall_sim.sim_pointer.is_none());
    // ...and its button is greyed out and does nothing.
    assert!(h.get_by_label("Sim: Off").accesskit_node().is_disabled());
    click(&mut h, "Sim: Off");
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::Off);

    // Back in a mode without a divider it works again.
    click(&mut h, "As sent");
    assert!(!h.get_by_label("Sim: Off").accesskit_node().is_disabled());
    click(&mut h, "Sim: Off");
    assert_eq!(h.state().wall_sim.sim_touch_mode, SimTouchMode::ShadowBlob);

    h.state_mut().settings.wall_sim = WallSimSettings::default();
}

#[test]
fn the_resize_grip_has_a_resize_cursor_and_works_after_a_click_in_the_window() {
    let _settings = settings_guard();
    let mut h = open_wall_sim();
    assert!(h.state().settings.wall_sim.pip_rect.is_none());

    // A click inside the window first: that used to bring the window in front of its own grip,
    // which then could not be reached any more.
    click(&mut h, "As sent");
    let grip = h.get_by_label("Resize Simulated Wall").rect().center();
    h.hover_at(grip);
    settle(&mut h);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeNwSe
    );

    // Dragging it 60 points to the left makes the window 60 points narrower: 460 to 400.
    drag(&mut h, grip, grip - egui::vec2(60.0, 0.0));
    // The new size is remembered in the settings.
    let [_, _, width, _] = h.state().settings.wall_sim.pip_rect.unwrap();
    assert!((width - 400.0).abs() < 2.0, "{width}");

    // Folded down to its title there is nothing to resize.
    click(&mut h, "Min");
    assert!(h.query_by_label("Resize Simulated Wall").is_none());
    h.state_mut().settings.wall_sim = WallSimSettings::default();
}

/// The frames drawn, the steps the game was told to take and the steps it took, so far.
fn game_counts(h: &Harness<'static, LumapApp>) -> (u64, u64, u64) {
    let editor = &h.state().editor;
    let steps = editor.game.arcade.as_ref().map_or(0, |game| {
        game.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .steps()
    });
    (h.ctx.cumulative_pass_nr(), editor.game.ticks, steps)
}

#[test]
fn room_breaker_takes_one_step_a_frame_whatever_else_steers_it() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.wall_sim = WallSimSettings::default();
    h.state_mut().editor.start_builtin_game();
    // A projector window reads the keys too, and the wall view the pointer.
    h.state_mut().editor.open_outputs.push("left".into());
    h.state_mut().wall_sim.open = true;
    settle(&mut h);
    assert!(h.state().editor.builtin_game_active());

    // The pointer over the wall view's picture (between its title and its buttons, or where
    // it opens), a steering key held down and the ball launched: every place that has
    // something to tell the game, in the same frames.
    let over_view = match (
        h.query_by_label("Pop out"),
        h.query_by_label("Side by side"),
    ) {
        (Some(above), Some(below)) => {
            let (above, below) = (above.rect(), below.rect());
            egui::pos2(
                f32::midpoint(above.center().x, below.center().x),
                f32::midpoint(above.bottom(), below.top()),
            )
        }
        _ => egui::pos2(1154.0, 715.0),
    };
    let before = game_counts(&h);
    h.hover_at(over_view);
    h.key_down(Key::D);
    h.key_press(Key::Space);
    h.run_steps(6);
    let after = game_counts(&h);

    let frames = after.0 - before.0;
    assert!(frames >= 6, "{frames}");
    assert_eq!(after.1 - before.1, frames, "one step asked for a frame");
    assert_eq!(after.2 - before.2, frames, "and one taken");
    assert!(
        !h.state().editor.builtin_game_hud().unwrap().waiting_launch,
        "Space still launches the ball"
    );
    // Nothing is left waiting for a step that will not come.
    h.key_up(Key::D);
    h.state_mut().editor.stop_builtin_game();
    settle(&mut h);
    assert!(h.state().editor.game.queued_input.is_none());

    h.state_mut().editor.open_outputs.clear();
    h.state_mut().settings.wall_sim = WallSimSettings::default();
}
