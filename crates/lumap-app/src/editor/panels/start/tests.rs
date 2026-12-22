//! UI tests of the start page: the Continue last night card, through the accessibility tree.

use super::*;
use crate::recover::{LastNight, LastWindow, LastWorkspace};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::Harness;

struct StartRig {
    monitors: Vec<MonitorInfo>,
    settings: Settings,
    current_show: Option<String>,
    panels: PanelState,
    last_actions: Actions,
}

fn harness_for(
    monitors: Vec<MonitorInfo>,
    last: LastNight,
    current_show: Option<&str>,
    width: f32,
) -> Harness<'static, StartRig> {
    let rig = StartRig {
        monitors,
        settings: Settings {
            last_night: Some(last),
            ..Settings::default()
        },
        current_show: current_show.map(str::to_string),
        panels: PanelState::default(),
        last_actions: Actions::default(),
    };
    Harness::builder()
        .with_size(egui::vec2(width, 820.0))
        .build_ui_state(
            |ui, r: &mut StartRig| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                let mut actions = Actions::default();
                let check = CheckUi {
                    checking: false,
                    enabled: true,
                    detail: String::new(),
                    install_refused: None,
                };
                let ctx = StartPageCtx {
                    monitors: &r.monitors,
                    editor_monitor: Some("DISPLAY1"),
                    settings: &r.settings,
                    current_show: r.current_show.as_deref(),
                    check: &check,
                    banner: &Banner::None,
                    progress: [false; 3],
                    party_refused: None,
                };
                start_page(ui, &ctx, &mut r.panels, &mut actions);
                if actions.open_path.is_some() {
                    r.last_actions.open_path = actions.open_path;
                }
                // As the app does (`frame_actions.rs`).
                if actions.hide_last_night.is_some() {
                    r.settings.last_night_hidden = actions.hide_last_night;
                }
                r.last_actions.open_placed_outputs |= actions.open_placed_outputs;
                r.last_actions.check_placed |= actions.check_placed;
                r.last_actions.continue_last_night |= actions.continue_last_night;
            },
            rig,
        )
}

fn mon(name: &str, x: i32, width: u32, height: u32) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width,
        height,
        scale: 1.0,
    }
}

fn ln(path: std::path::PathBuf, show_name: &str, ts: u64) -> LastNight {
    LastNight {
        path: Some(path),
        show_name: show_name.into(),
        windows: vec![LastWindow {
            output_id: "left".into(),
            display_name: Some("DISPLAY2".into()),
            width: 1280,
            height: 720,
        }],
        show_mode: true,
        ambient_enabled: true,
        master: 0.8,
        cue: Some("c1".into()),
        cue_name: Some("Sunset".into()),
        workspace: LastWorkspace::Perform,
        saved_at_unix: ts,
    }
}

#[test]
fn continue_last_night_opens_show_and_windows_when_display_connected() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("friday.lumap.toml");
    lumap_core::project::demo_project().save(&show).unwrap();
    let displays = vec![
        mon("DISPLAY1", 0, 1920, 1080),
        mon("DISPLAY2", 1920, 1280, 720),
    ];
    let ts = crate::recover::now_unix_secs();
    let mut h = harness_for(displays, ln(show.clone(), "Friday Night", ts), None, 900.0);
    h.run_steps(3);
    assert!(h.query_by_label("Continue last night").is_some());
    assert!(h
        .query_by_label_contains("Friday Night - last saved")
        .is_some());
    assert!(h
        .query_by_label_contains("Workspace: Perform · Master: 80% · Ambient: On · Cue: Sunset")
        .is_some());
    assert!(h
        .query_by_label("Live Show Mode stays off until you press Go live.")
        .is_some());
    let btn = h.get_by_label(CONTINUE_LAST_NIGHT_BUTTON);
    assert!(btn.rect().height() >= 24.0);
    btn.click();
    h.run_steps(2);
    assert_eq!(h.state().last_actions.open_path, Some(show));
    // The button asks for last night back: the windows, and the position check of the
    // scanned ones, come once the show has opened (`editor/last_night.rs`), never before.
    assert!(h.state().last_actions.continue_last_night);
    assert!(!h.state().last_actions.open_placed_outputs && !h.state().last_actions.check_placed);
}

#[test]
fn unplugged_projector_missing_file_and_unsaved_guard_work_in_narrow_view() {
    let dir = tempfile::tempdir().unwrap();
    let (missing, existing) = (
        dir.path().join("gone.lumap.toml"),
        dir.path().join("here.lumap.toml"),
    );
    lumap_core::project::demo_project().save(&existing).unwrap();
    let mut h = harness_for(
        vec![mon("DISPLAY1", 0, 1920, 1080)],
        ln(missing, "Missing Show", 1_700_000_000),
        Some("Unsaved work"),
        440.0,
    );
    h.run_steps(3);
    assert!(h
        .query_by_label(lumap_session::resume::PROJECTOR_OFF_LINE)
        .is_some());
    assert!(h
        .query_by_label_contains("Cannot find Missing Show where it was saved.")
        .is_some());
    assert!(h.query_by_label("Locate show…").is_some());
    h.get_by_label(START_FRESH_INSTEAD).click();
    h.run_steps(2);
    assert!(h.query_by_label(CONTINUE_LAST_NIGHT_BUTTON).is_none());

    h.state_mut().last_actions = Actions::default();
    h.state_mut().settings.last_night = Some(ln(existing.clone(), "Here", 1_700_000_001));
    h.state_mut().monitors = vec![
        mon("DISPLAY1", 0, 1920, 1080),
        mon("DISPLAY2", 1920, 1280, 720),
    ];
    h.run_steps(3);
    h.get_by_label(CONTINUE_LAST_NIGHT_BUTTON).click();
    h.run_steps(2);
    assert_eq!(h.state().last_actions.open_path, Some(existing));
    assert!(!h.state().last_actions.open_placed_outputs);
}
