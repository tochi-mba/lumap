#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;
use lumap_core::project::{Output, Placement};

fn output(placement: Option<Placement>) -> Output {
    Output {
        id: "o".into(),
        width: 1920,
        height: 1080,
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        color: lumap_core::project::ColorAdjust::default(),
        placement,
        overlay: None,
        scan: None,
        display: None,
    }
}

#[test]
fn a_fullscreen_window_is_told_it_has_no_frame_for_a_few_frames_after() {
    assert!(!fills_the_display(false, false, 5), "not fullscreen");
    assert!(
        !fills_the_display(true, true, 0),
        "the frame it is asked for"
    );
    assert!(fills_the_display(true, false, 1));
    assert!(fills_the_display(true, false, FILL_FRAMES));
    assert!(
        !fills_the_display(true, false, FILL_FRAMES + 1),
        "then left alone"
    );
}

#[test]
fn cursor_hides_after_idle_and_returns_on_movement() {
    let mut s = OutputUiState::default();
    let t = Instant::now();
    assert!(!cursor_idle(&mut s, Some(egui::Pos2::new(1.0, 1.0)), t));
    assert!(cursor_idle(
        &mut s,
        Some(egui::Pos2::new(1.0, 1.0)),
        t + Duration::from_secs(3)
    ));
    assert!(!cursor_idle(
        &mut s,
        Some(egui::Pos2::new(2.0, 1.0)),
        t + Duration::from_secs(3)
    ));
    assert!(
        !cursor_idle(&mut s, None, t + Duration::from_secs(4)),
        "leaving the window counts as movement"
    );
}

#[test]
fn placed_outputs_are_locked_full_size_windows() {
    let monitors = vec![MonitorInfo {
        name: "m".into(),
        x: 1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 2.0,
    }];
    let spec = window_spec(
        &output(Some(Placement {
            monitor: "m".into(),
            x: 1920,
            y: 0,
        })),
        &monitors,
        1.0,
    );
    // On a connected display: fullscreen there, opened a quarter of the way in.
    assert_eq!(
        spec,
        WindowSpec {
            pos: Some([1200.0, 135.0]),
            size: [960.0, 540.0],
            locked: true,
            fullscreen: true,
        }
    );
    // Windows renumbered the display: the one that starts where it started is it.
    let renamed = window_spec(
        &output(Some(Placement {
            monitor: "renumbered".into(),
            x: 1920,
            y: 0,
        })),
        &monitors,
        1.0,
    );
    assert!(renamed.fullscreen, "{renamed:?}");
    // A display that is not connected: the window keeps the saved place and size.
    let spec = window_spec(
        &output(Some(Placement {
            monitor: "gone".into(),
            x: 3840,
            y: 0,
        })),
        &monitors,
        1.0,
    );
    assert!(spec.locked && !spec.fullscreen);
    // Placed by the first display's scale (2.0), as no display holds the point.
    assert_eq!(spec.pos, Some([1920.0, 0.0]));
    let spec = window_spec(
        &output(Some(Placement {
            monitor: String::new(),
            x: 10,
            y: 10,
        })),
        &[],
        1.0,
    );
    assert_eq!(spec.pos, Some([10.0, 10.0]));
    assert!(spec.locked);
}

#[test]
fn larger_text_leaves_a_projector_window_its_size_on_the_wall() {
    let beside = Placement {
        monitor: "D2".into(),
        x: 1920,
        y: 0,
    };
    let monitors = [MonitorInfo {
        name: "D2".into(),
        x: 1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.25,
    }];
    let there = output(Some(beside));
    let normal = window_spec(&there, &monitors, 1.0);
    for size in crate::settings::TextSize::ALL {
        let zoom = size.zoom();
        let spec = window_spec(&there, &monitors, zoom);
        // The toolkit multiplies points by the zoom and the display's scale.
        for (points, was) in spec.size.iter().zip(normal.size) {
            assert!((points * zoom - was).abs() < 0.01, "{size:?}");
        }
        for (points, was) in spec.pos.unwrap().iter().zip(normal.pos.unwrap()) {
            assert!((points * zoom - was).abs() < 0.01, "{size:?}");
        }
    }
}

#[test]
fn unplaced_outputs_are_small_previews() {
    let spec = window_spec(&output(None), &[], 1.0);
    assert_eq!(
        spec,
        WindowSpec {
            pos: None,
            size: [480.0, 270.0],
            locked: false,
            fullscreen: false,
        }
    );
    let mut tall = output(None);
    tall.width = 100;
    tall.height = 1000;
    assert_eq!(window_spec(&tall, &[], 1.0).size[1], 4800.0);
}

fn mon(name: &str, x: i32, y: i32, width: u32, height: u32, scale: f64) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y,
        width,
        height,
        scale,
    }
}

#[test]
fn initial_pos_for_root_scale_handles_mixed_dpi_and_negative_monitors() {
    let proj = mon(r"\\.\DISPLAY2", 1920, 0, 1920, 1080, 1.0);
    // Root window on 150% DPI laptop: physical 2400 = 1600 logical points.
    let p = initial_pos_for_root_scale(&proj, 1.5);
    assert!((p[0] - 1600.0).abs() < 1e-3 && (p[1] - 180.0).abs() < 1e-3);
    let left_of_primary = mon(r"\\.\DISPLAY3", -1280, -100, 1280, 720, 1.0);
    let p2 = initial_pos_for_root_scale(&left_of_primary, 1.25);
    assert!((p2[0] - (-960.0 / 1.25)).abs() < 1e-3 && (p2[1] - (80.0 / 1.25)).abs() < 1e-3);
}

#[test]
fn waiting_for_monitor_detects_unplugged_named_display_without_triggering_floating() {
    let monitors = [mon(r"\\.\DISPLAY1", 0, 0, 1920, 1080, 1.5)];
    let unplugged = output(Some(Placement {
        monitor: r"\\.\DISPLAY2".into(),
        x: 1920,
        y: 0,
    }));
    assert!(waiting_for_monitor(&unplugged, &monitors));
    assert!(!waiting_for_monitor(&output(None), &monitors));
}

#[test]
fn a_projector_window_lives_past_its_first_frame_so_it_can_go_fullscreen() {
    let mut windows = HashMap::new();
    for _ in 0..5 {
        window_state(&mut windows, "wall", true).frames += 1;
    }
    assert_eq!(windows["wall"].frames, 5);
    // Unplaced, it becomes a preview: another window, begun afresh.
    window_state(&mut windows, "wall", false).frames += 1;
    assert_eq!(windows["wall"].frames, 1);
    window_state(&mut windows, "wall", false).frames += 1;
    assert_eq!(windows["wall"].frames, 2);
}

#[test]
fn a_window_that_did_not_go_fullscreen_is_asked_again_a_few_times() {
    let mut s = OutputUiState {
        fullscreen: true,
        fullscreen_at: 3,
        frames: 3 + FULLSCREEN_WITHIN,
        is_fullscreen: Some(false),
        ..OutputUiState::default()
    };
    assert!(!s.lost_fullscreen(), "it still has time");
    s.frames += 1;
    assert!(s.lost_fullscreen());
    s.is_fullscreen = Some(true);
    assert!(!s.lost_fullscreen());
    s.is_fullscreen = None;
    assert!(!s.lost_fullscreen(), "a backend that does not tell");
    s.is_fullscreen = Some(false);
    s.asked_again = FULLSCREEN_TRIES;
    assert!(!s.lost_fullscreen(), "left as it is");
}

#[test]
fn the_editor_says_so_when_a_window_stays_short_of_fullscreen() {
    let mut s = OutputUiState {
        is_fullscreen: Some(false),
        frames: 10,
        ..OutputUiState::default()
    };
    assert!(!s.falls_short(), "still opening");
    s.asked_again = 1;
    assert!(s.falls_short());
    s.is_fullscreen = Some(true);
    assert!(!s.falls_short());
    s.is_fullscreen = None;
    assert!(!s.falls_short(), "a backend that does not tell");
    s = OutputUiState {
        is_fullscreen: Some(false),
        frames: 2 * FULLSCREEN_WITHIN + 1,
        ..OutputUiState::default()
    };
    assert!(s.falls_short(), "never asked for at all");
}

/// Ctrl+Shift+D in a projector window closes them all while editing, and never while live:
/// the audience is looking at them, and nothing opens them again.
#[test]
fn ctrl_shift_d_in_a_projector_window_never_closes_the_live_show() {
    let mut editor = Editor::new(lumap_core::project::demo_project(), None);
    editor.enter_show_mode();
    let open = editor.open_outputs.clone();
    assert!(!open.is_empty());
    assert!(!close_all_projector_windows(&mut editor));
    assert_eq!(
        editor.open_outputs, open,
        "the wall went to the desktop mid-show"
    );
    assert_eq!(editor.status, SHOW_KEEPS_WINDOWS);
    editor.exit_show_mode();
    assert!(close_all_projector_windows(&mut editor));
    assert!(editor.open_outputs.is_empty());
}

/// `/output/<id>/enabled 0` from a controller or a cue during the show turns that projector's
/// wall black; its window stays open, and the other projector keeps the show.
#[test]
fn a_projector_switched_off_during_the_show_goes_dark_and_comes_back() {
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    let switch = |editor: &mut Editor, on: bool| {
        let patch = ParamPatch {
            address: ParamAddress::parse("/output/right/enabled").unwrap(),
            value: ParamValue::Bool(on),
        };
        let now = editor.sources.time();
        assert!(editor.handle_control(&patch, now));
    };
    let mut editor = Editor::new(lumap_core::project::demo_project(), None);
    editor.enter_show_mode();
    assert!(editor.open_outputs.contains(&"right".to_string()));
    assert!(!dark_in_show(&editor, "right") && !dark_in_show(&editor, "left"));
    switch(&mut editor, false);
    assert!(
        dark_in_show(&editor, "right"),
        "the switched-off projector still lit the wall"
    );
    assert!(!dark_in_show(&editor, "left"));
    assert!(
        editor.open_outputs.contains(&"right".to_string()),
        "its window stays up, black, ready to come back"
    );
    switch(&mut editor, true);
    assert!(
        !dark_in_show(&editor, "right"),
        "switched on again, it shows"
    );
    // Outside a show an output that is off is not blacked out under the person editing it.
    switch(&mut editor, false);
    editor.exit_show_mode();
    assert!(!dark_in_show(&editor, "right"));
    assert!(!dark_in_show(&editor, "nobody"));
}

#[test]
fn a_display_of_another_shape_shows_the_whole_picture_between_black_bars() {
    let window = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1024.0, 768.0));
    let picture = in_bars(window, (1920, 1080));
    assert_eq!(picture.center(), window.center());
    assert!((picture.width() - 1024.0).abs() < 0.01, "{picture:?}");
    assert!((picture.height() - 576.0).abs() < 0.01, "{picture:?}");
}
