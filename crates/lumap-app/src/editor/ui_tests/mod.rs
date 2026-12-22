//! Headless tests of the real editor UI, driven through egui's accessibility tree.

#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::print_stderr
)]

use super::handles::Mapping;
use super::panels::FakeDialogs;
use super::{Launch, LumapApp, MonitorInfo, Pending, Selection};
use crate::editor::Editor;
use eframe::egui::{self, accesskit::Role, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::geom::Vec2;
use lumap_core::project::demo_project;
use lumap_core::warp::WarpKind;
use std::path::PathBuf;

pub(super) fn monitors() -> Vec<MonitorInfo> {
    vec![
        MonitorInfo {
            name: "DISPLAY1".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        },
        MonitorInfo {
            name: "DISPLAY2".into(),
            x: 1920,
            y: 0,
            width: 1280,
            height: 720,
            scale: 1.0,
        },
    ]
}

/// Tests that write `settings.toml` share one file (the config dir is process-wide), so each
/// of them holds this lock for its whole body.
pub(super) fn settings_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    config_dir();
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn config_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("LUMAP_CONFIG_DIR", d.path());
        d
    });
    dir.path().to_path_buf()
}

pub(crate) fn app(editor: Editor) -> LumapApp {
    config_dir();
    let launch = Launch {
        project: None,
        new_show: false,
        open_show: false,
        check_updates: false,
        osc_port: Some(0),
        show: false,
        restart_on_stall: None,
        remote_port: None,
        lab: None,
        resumed: None,
        start_up: false,
    };
    let mut app = LumapApp::new(editor, &launch, monitors(), wgpu::TextureFormat::Rgba8Unorm);
    app.editor.autosave = crate::autosave::Autosave::new(std::time::Duration::from_hours(1));
    app.panels.dialogs = Box::new(FakeDialogs::default());
    // No test lists the machine's MIDI ports: the list is empty unless a test scripts one.
    app.panels.midi_lister = Vec::new;
    // A fake camera, so no test touches a real webcam or lists the machine's devices: for the
    // editor's own camera use and for camera content alike.
    let cameras: std::sync::Arc<dyn lumap_sources::live_input::camera::CameraBackend> =
        std::sync::Arc::new(lumap_sources::live_input::camera::FakeCamera::solid(
            "Test camera",
            64,
            36,
            [30, 30, 30, 255],
        ));
    app.editor.cameras = std::sync::Arc::clone(&cameras);
    // The cameras are listed on a thread of their own: have the list in before the first frame.
    app.camera = super::camera::fakes::listed(super::camera::CameraHub::new(cameras));
    // Fake encoders and a folder under the tests' own, so no test can write video anywhere.
    app.record = super::record::Recorder::new(std::sync::Arc::new(
        lumap_sources::record::FakeEncoders::default(),
    ));
    app.settings.record_folder = config_dir().join("recordings").display().to_string();
    // Keep headless UI tests deterministic regardless of host laptop battery / Energy Saver state.
    app.settings.power.mode = crate::settings::PowerMode::Off;
    // A scan starts at once: the tests of the check before it turn this on.
    app.settings.prove_camera = false;
    // No controller another test met is remembered: each test numbers its own from 1.
    app.settings.pads = lumap_session::state::pad_book::PadBook::default();
    app.editor.game.pads.book = lumap_session::state::pad_book::PadBook::default();
    // A start-up list in memory: no test reads or writes the machine's own.
    app.start_up =
        super::startup::StartUp::new(std::sync::Arc::new(super::startup::FakeList::default()));
    app
}

pub(super) fn harness(editor: Editor) -> Harness<'static, LumapApp> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h
}

/// Runs a few frames. Show mode and live sources repaint continuously, so a fixed number of
/// steps is used instead of waiting for the UI to settle.
pub(super) fn settle(h: &mut Harness<'static, LumapApp>) {
    h.run_steps(3);
}

/// Waits until the selected content has been drawn, then lays the panels out with it. Content
/// is drawn on a thread of its own, and its picture stands above the controls of the inspector:
/// one that arrives after a test has read where a control is moves the control away from the
/// press. Call it after selecting content, before clicking or dragging what is under it.
pub(super) fn content_drawn(h: &mut Harness<'static, LumapApp>) {
    h.state_mut().editor.poll_sources_now(false);
    settle(h);
}

pub(super) fn click(h: &mut Harness<'static, LumapApp>, label: &str) {
    // Inspectors scroll; bring the control into view and let ScrollArea settle before clicking.
    // A long page scrolls for up to 0.3 s (18 frames here): clicking sooner misses a control
    // that is still moving.
    h.get_by_label(label).scroll_to_me();
    h.run_steps(20);
    // A long panel lays its wrapped text out again once it has scrolled, which moves the
    // control a second time: bring it into view again where it has come to rest.
    h.get_by_label(label).scroll_to_me();
    h.run_steps(6);
    h.get_by_label(label).click();
    settle(h);
}

/// Where things are on screen, for the message of a click that did nothing: each label's
/// rectangles (none when it is not in the tree) and the layer under the first one's centre.
pub(super) fn whereabouts(h: &Harness<'static, LumapApp>, labels: &[&str]) -> String {
    use std::fmt::Write as _;
    let mut out = format!("screen {:?}", h.ctx.content_rect());
    for label in labels {
        let rects: Vec<egui::Rect> = h.query_all_by_label(label).map(|n| n.rect()).collect();
        let _ = write!(out, "; {label}: {rects:?}");
        if let Some(r) = rects.first() {
            let _ = write!(out, " on {:?}", h.ctx.layer_id_at(r.center()));
        }
    }
    out
}

/// Clicks a top-bar workspace tab: `"Rig"`, `"Design"`, `"Ambient"`, `"Interactive"`, or `"Perform"`.
pub(super) fn workspace(h: &mut Harness<'static, LumapApp>, tab: &str) {
    click(h, tab);
}

/// Open the operator view for cue, recording and take controls.
pub(super) fn cue_list(h: &mut Harness<'static, LumapApp>) {
    workspace(h, "Perform");
    click(h, "Cue list");
}

/// Switches to `Design` and activates the `Surfaces` left-rail tab.
pub(super) fn design_surfaces(h: &mut Harness<'static, LumapApp>) {
    click(h, "Design");
    click(h, "Surfaces");
}

/// Switches to `Design` and activates the `Library` left-rail tab.
/// Every look category is shown (the All view opens on the best twelve), so a test can reach
/// any look tile by name; `content_tests` drives the fold itself.
pub(super) fn design_library(h: &mut Harness<'static, LumapApp>) {
    click(h, "Design");
    click(h, "Library");
    h.state_mut().panels.library.more_looks = true;
    settle(h);
}

pub(super) fn menu(h: &mut Harness<'static, LumapApp>, menu: &str, item: &str) {
    click(h, menu);
    click(h, item);
}

pub(super) fn fake(h: &mut Harness<'static, LumapApp>, f: impl FnOnce(&mut FakeDialogs)) {
    let mut d = FakeDialogs::default();
    f(&mut d);
    h.state_mut().panels.dialogs = Box::new(d);
}

pub(super) fn surface_warp(h: &Harness<'static, LumapApp>, id: &str) -> WarpKind {
    h.state().editor.project.surface(id).unwrap().warp.clone()
}

/// A primary click at a screen position (press, release, settle).
pub(super) fn click_at(h: &mut Harness<'static, LumapApp>, pos: egui::Pos2) {
    h.hover_at(pos);
    settle(h);
    h.drag_at(pos);
    settle(h);
    h.drop_at(pos);
    settle(h);
}

pub(super) fn drag(h: &mut Harness<'static, LumapApp>, from: egui::Pos2, to: egui::Pos2) {
    h.hover_at(from);
    settle(h);
    h.drag_at(from);
    settle(h);
    h.hover_at(from + (to - from) * 0.5);
    settle(h);
    h.hover_at(to);
    settle(h);
    h.drop_at(to);
    settle(h);
}

/// Fixture covering every major domain object on top of `demo_project()` for the machine UI audit.
pub(super) fn full_show() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    let mut source_ids = Vec::new();
    for kind in a11y_tests::one_of_each_kind() {
        source_ids.push(e.add_source(kind));
    }
    let out_id = e.project.outputs.first().map(|o| o.id.clone());
    let surf_ids: Vec<String> = e.project.surfaces.iter().map(|s| s.id.clone()).collect();
    if let (Some(out), Some(s0), Some(s1)) = (out_id, surf_ids.first(), surf_ids.get(1)) {
        e.create_group(&out, "Room walls", &[s0.clone(), s1.clone()]);
    }
    if let Some(s0) = surf_ids.first() {
        e.add_mask(s0);
        if let Some(src) = source_ids.first() {
            e.project.ambient.enabled = true;
            e.project
                .ambient
                .pieces
                .push(lumap_core::project::Piece::new("amb-audit-1", s0, src));
        }
    }
    e.store_cue("Intro", 1.0);
    if let Some(rule) = lumap_core::rules::Rule::preset("notification_rumble") {
        e.add_rule(rule);
    }
    e.project
        .soundtrack
        .tracks
        .push(lumap_core::soundtrack::Track {
            path: "room.wav".into(),
            title: "Room Hum".into(),
            seconds: 42.0,
        });
    e.project.companion.enabled = true;
    e.project
        .companion
        .dead_zones
        .push(lumap_core::companion::vision::DeadZone {
            id: "dz-window".into(),
            label: "Window".into(),
            rect: [0.1, 0.1, 0.25, 0.25],
            reason: lumap_core::companion::vision::DeadZoneReason::Window,
            outline: Vec::new(),
        });
    e.project.midi.learn(
        lumap_core::midimap::MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        "/show/master",
        lumap_core::midimap::MidiMode::Fader,
    );
    e.project.countdown.enabled = true;
    e
}

mod a11y_tests;
mod align_tests;
mod ambient_rule_menu_tests;
mod ambient_tests;
mod ambient_widget_tests;
mod ask_first_tests;
mod autosave_tests;
mod batch4_tests;
mod batch5_tests;
mod beam_tests;
mod beat_cut_tests;
mod borrow_ring_tests;
mod bus_tests;
mod camera_password_tests;
mod camera_tests;
mod camera_use_tests;
mod canvas_tests;
mod companion_studio_tests;
mod companion_tests;
mod content_tests;
mod context_menu_tests;
mod control_tests;
mod core_tests;
mod cue_pictures;
mod disabled_reason_tests;
mod drop_tests;
pub(crate) mod every_control_tests;
mod first_light_tests;
mod game_pictures;
mod game_tests;
mod golive_tests;
mod grey_depth_tests;
mod hand_over_tests;
mod hand_tests;
mod handle_drag_tests;
mod held_black_tests;
mod journey_tests;
mod lab_batch3_tests;
mod lab_guard_tests;
mod lab_pill_tests;
mod lamp_placing_tests;
mod lamp_tests;
mod layout_tests;
mod library_menu_tests;
mod live_safety_tests;
mod looks_tests;
mod looks_wrong_tests;
mod map_room_tests;
mod map_tests;
mod map_toolbar_tests;
mod mask_pin_menu_tests;
mod media_fit_tests;
mod missing_step_tests;
mod missing_tick_tests;
mod multicam_map_tests;
mod multicam_setup_tests;
mod music_tests;
mod newer_file_tests;
mod night_tests;
mod not_opened_tests;
mod notices_tests;
mod now_playing_tests;
mod pad_cards_tests;
mod pad_pictures;
mod pads_tests;
mod param_menu_tests;
mod party_tests;
mod perform_menu_tests;
mod picture_tests;
mod preflight_tests;
mod quiet_tests;
mod record_show_tests;
mod record_tests;
mod report_tests;
mod residents_tests;
mod rig_menu_tests;
mod room_edges_tests;
mod room_fx_tests;
mod room_safe_tests;
mod scan_again_tests;
mod scan_first_tests;
mod scroll_bar_tests;
mod sees_tests;
mod setlist_recent_tests;
mod setup_tests;
pub(in crate::editor) mod sheet_keys_tests;
mod shortcut_tests;
mod show_tests;
mod slider_tests;
mod song_strip_tests;
mod soundtrack_tests;
mod spend_keep_tests;
mod stage_tests;
mod start_page_tests;
mod startup_tests;
mod status_tests;
mod surface_inspector_tests;
mod switch_tests;
mod takes_scan_tests;
mod tape_tests;
mod terms_tests;
mod test_shot_tests;
mod text_size_tests;
mod tool_tests;
mod trouble_tests;
mod turn_tests;
mod unused_scans_tests;
mod update_tests;
mod versions_tests;
mod wall_sim_tests;
mod web_page_tests;
mod wifi_camera_tests;
mod windows_back_tests;

/// Renders the welcome screen and the editor on the demo project to `docs/images/`, through
/// the same harness the UI tests use, so the README and the website show the real app. Ignored
/// by default because it writes into the repository; run it on purpose after a visual change:
/// `WGPU_BACKEND=dx12 cargo test -p lumap-app -- --ignored render_doc_screenshots`.
#[test]
#[ignore = "writes docs/images; run on purpose after a visual change"]
fn render_doc_screenshots() {
    let _settings = settings_guard();
    let _dir = config_dir();
    let comparison = std::env::var_os("LUMAP_CAPTURE_DIR");
    let out = comparison.clone().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/images"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&out).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 860.0))
        .with_pixels_per_point(1.0)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    h.run_steps(4);
    h.render().unwrap().save(out.join("editor.png")).unwrap();
    std::fs::create_dir_all(out.join("steps")).unwrap();
    for ws in super::panels::shell::Workspace::ALL {
        h.state_mut().panels.workspace = ws;
        // Rig shows a projector being set up; Design shows surfaces.
        h.state_mut().editor.selection = match ws {
            super::panels::shell::Workspace::Rig => Selection::Output("left".into()),
            super::panels::shell::Workspace::Design => Selection::Surface {
                id: "wall-left".into(),
                mask: None,
            },
            super::panels::shell::Workspace::Ambient
            | super::panels::shell::Workspace::Interactive
            | super::panels::shell::Workspace::Perform => Selection::None,
        };
        if ws == super::panels::shell::Workspace::Perform {
            // A look on every surface and a short running order, the first cue running.
            let e = &mut h.state_mut().editor;
            let look = lumap_core::looks::find("Northern lights").unwrap();
            let ids: Vec<String> = e.project.surfaces.iter().map(|s| s.id.clone()).collect();
            for id in &ids {
                look.apply(&mut e.project, id);
            }
            e.reload_sources();
            e.store_cue("Opening", 3.0);
            e.set_param("/show/master", lumap_core::params::ParamValue::Number(0.6));
            e.commit();
            e.store_cue("Warm wash", 5.0);
            e.set_param(
                "/surface/logo/opacity",
                lumap_core::params::ParamValue::Number(0.0),
            );
            e.commit();
            e.store_cue("Logo out", 1.5);
            e.cue_go(0, 0.0);
            if let Some(f) = e.cues.fade.as_mut() {
                f.duration = 0.0;
            }
        }
        h.run_steps(4);
        let name = ws.label().to_lowercase();
        h.render()
            .unwrap()
            .save(out.join("steps").join(format!("{name}.png")))
            .unwrap();
    }
    // The Library's live widgets, the four art clocks among them.
    if comparison.is_some() {
        h.state_mut().panels.workspace = super::panels::shell::Workspace::Design;
        h.state_mut().editor.selection = Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        };
        h.run_steps(4);
        h.render().unwrap().save(out.join("selected.png")).unwrap();
        h.set_size(egui::vec2(900.0, 640.0));
        h.run_steps(4);
        h.render().unwrap().save(out.join("narrow.png")).unwrap();
        h.set_size(egui::vec2(1400.0, 860.0));
        h.state_mut().editor.selection = Selection::None;
    }
    let panels = &mut h.state_mut().panels;
    panels.workspace = super::panels::shell::Workspace::Design;
    panels.design_tab = super::panels::DesignTab::Library;
    panels.library.filter = super::panels::steps::content::Filter::Widgets;
    panels.library.search = "clock".into();
    h.run_steps(4);
    h.render()
        .unwrap()
        .save(out.join("steps").join("library-widgets.png"))
        .unwrap();
    let panels = &mut h.state_mut().panels;
    panels.library.filter = super::panels::steps::content::Filter::All;
    panels.library.search.clear();
    h.state_mut().panels.golive = true;
    h.run_steps(4);
    h.render()
        .unwrap()
        .save(out.join("steps").join("golive.png"))
        .unwrap();
    h.state_mut().panels.golive = false;
    h.state_mut().panels.home = true;
    h.run_steps(4);
    h.render().unwrap().save(out.join("welcome.png")).unwrap();
    if comparison.is_some() {
        capture_output_states(&mut h, &out);
    }
}

fn capture_output_states(h: &mut Harness<'static, LumapApp>, out: &std::path::Path) {
    // Render synthetic projector viewports in a separate context so they cannot cover the editor.
    egui::Context::set_immediate_viewport_renderer(|_, viewport| {
        let mut output =
            egui::Context::default().run_ui(egui::RawInput::default(), viewport.viewport_ui_cb);
        output.textures_delta.clear();
    });
    h.ctx.set_embed_viewports(false);
    let ui = h.state_mut();
    ui.panels.home = false;
    ui.panels.workspace = super::panels::shell::Workspace::Design;
    let display = ui.monitors[1].clone();
    ui.editor.place_output("left", Some(&display));
    ui.editor.open_outputs.push("left".into());
    ui.editor.set_wall_held(true);
    h.run_steps(4);
    h.render().unwrap().save(out.join("held.png")).unwrap();

    h.state_mut().monitors.truncate(1);
    h.run_steps(4);
    h.render()
        .unwrap()
        .save(out.join("disconnected.png"))
        .unwrap();

    let ui = h.state_mut();
    ui.editor = Editor::new(lumap_core::project::Project::default(), None);
    ui.panels = super::panels::PanelState::default();
    ui.panels.home = false;
    ui.panels.workspace = super::panels::shell::Workspace::Rig;
    ui.panels.design_tab = super::panels::DesignTab::Surfaces;
    h.run_steps(4);
    h.render().unwrap().save(out.join("empty.png")).unwrap();
}

#[test]
fn setup_cards_list_projectors_and_add_or_create_them() {
    let mut h = harness(Editor::new(lumap_core::project::Project::default(), None));
    assert_eq!(
        h.state().panels.workspace,
        super::panels::shell::Workspace::Rig
    );
    assert!(h.query_by_label("No projectors yet").is_some());
    click(&mut h, "Add a projector");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    click(&mut h, "Use every display");
    assert!(h.state().editor.project.outputs.len() >= 2);
    // The new projectors' windows are separate OS windows in the app; the harness embeds them
    // over the panels, so close them before clicking around.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    let first = h.state().editor.project.outputs[0].id.clone();
    click(&mut h, &first);
    assert_eq!(h.state().editor.selection, Selection::Output(first.clone()));
    assert!(
        h.query_by_label("Grid").is_none(),
        "no pattern is on, and the picker's list is closed"
    );
    click(&mut h, "Test pattern");
    click(&mut h, "Grid");
    assert_eq!(
        h.state().editor.project.output(&first).unwrap().overlay,
        Some(lumap_core::project::Overlay::Grid)
    );
    // The list has closed again, so a Grid still on screen is the pill on the card.
    assert!(h.query_by_label("Crosshair").is_none());
    assert!(
        h.query_all_by_label("Grid").count() >= 1,
        "the card shows the test pattern"
    );
}
