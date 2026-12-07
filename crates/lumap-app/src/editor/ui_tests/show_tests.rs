//! Show mode, files, welcome, drops, sources and media.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::super::{Launch, LumapApp, Pending, Selection};
use super::*;
use crate::editor::Editor;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Opens a library tile's settings from its right-click menu (a left click puts it on surfaces).
fn settings_of(h: &mut Harness<'static, LumapApp>, id: &str) {
    h.get_by_label(id).scroll_to_me();
    settle(h);
    h.get_by_label(id).click_secondary();
    settle(h);
    click(h, "Settings");
}

#[test]
fn show_mode_screen_and_shortcuts() {
    let mut h = harness(Editor::new(demo_project(), None));
    // Go live checks first; the demo is not ready, and can go live anyway.
    click(&mut h, "Go live");
    assert!(!h.state().editor.show_mode);
    assert!(h.query_by_label("Before you go live").is_some());
    click(&mut h, "Go live anyway");
    assert!(h.state().editor.show_mode);
    assert!(!h.state().panels.golive);
    assert!(h.query_by_label("SHOW MODE").is_some());
    assert_eq!(h.state().editor.open_outputs.len(), 2);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(
        h.state().editor.show_mode,
        "F10 never leaves: Escape twice does"
    );
    h.key_press(Key::Escape);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode);
    // Show mode opened both output windows; close them so the embedded windows do not
    // cover the tree in this headless harness.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);

    step(&mut h, "2 Map");
    click(&mut h, "right");
    click(&mut h, "logo");
    h.state_mut().editor.set_param(
        "/surface/logo/opacity",
        lumap_core::params::ParamValue::Number(0.1),
    );
    h.state_mut().editor.commit();
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().opacity,
        0.8
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().opacity,
        0.1
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo-copy").is_some());
    h.key_press(Key::L);
    settle(&mut h);
    assert!(h.state().editor.is_locked("logo-copy"));
    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo-copy").is_none());
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    h.key_press(Key::I);
    settle(&mut h);
    assert!(h.state().editor.identify_until.is_some());
    h.key_press(Key::Questionmark);
    settle(&mut h);
    assert!(h.state().panels.help);
    assert!(h.query_by_label("Keyboard shortcuts").is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.help);
}

#[test]
fn show_mode_answers_only_go_blackout_and_escape() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.cues.clear();
    h.state_mut().editor.store_cue("A", 0.0);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    h.state_mut().editor.selection = Selection::Output("left".into());
    let windows = h.state().editor.open_outputs.clone();
    let grid = h.state().canvas.show_grid;
    assert!(windows.contains(&"left".to_string()));
    h.key_press(Key::Delete);
    h.key_press(Key::Backspace);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.key_press(Key::I);
    h.key_press(Key::G);
    settle(&mut h);
    assert_eq!(h.state().editor.open_outputs, windows, "no window closed");
    assert!(h.state().editor.project.output("left").is_some());
    assert!(
        h.state().editor.identify_until.is_none(),
        "no names on the wall"
    );
    assert_eq!(h.state().canvas.show_grid, grid);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(
        h.state().editor.project.blackout,
        "B blacks out a live show"
    );
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(h.state().editor.cues.current, Some(0));
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(
        h.state().editor.cues.current,
        Some(0),
        "GO stops at the end"
    );
    assert!(h.state().editor.show_mode);
}

#[test]
fn text_fields_keep_their_editing_keys() {
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "2 Map");
    click(&mut h, "right");
    click(&mut h, "logo");
    let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
    field.focus();
    field.type_text("-renamedXY");
    settle(&mut h);
    h.key_press(Key::Backspace);
    h.key_press(Key::Backspace);
    h.key_press(Key::Delete);
    h.key_press(Key::G);
    settle(&mut h);
    assert!(
        h.state().editor.project.surface("logo").is_some(),
        "nothing deleted"
    );
    h.key_press(Key::Enter);
    settle(&mut h);
    let ids: Vec<_> = h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert!(
        ids.iter()
            .any(|id| id.starts_with("logo-renamed") && !id.contains("XY")),
        "Backspace edited the name: {ids:?}"
    );
}

#[test]
fn shift_variants_redo_and_save_as() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("first.lumap.toml");
    let copy = dir.path().join("copy.lumap.toml");
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut()
        .editor
        .set_param("/show/master", lumap_core::params::ParamValue::Number(0.3));
    h.state_mut().editor.commit();
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(h.state().editor.project.master, 1.0);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    settle(&mut h);
    assert_eq!(h.state().editor.project.master, 0.3, "Ctrl+Shift+Z redoes");
    h.state_mut().editor.save_as(&path).unwrap();
    fake(&mut h, |d| d.save = Some(copy.clone()));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
    settle(&mut h);
    assert!(copy.exists(), "Ctrl+Shift+S asks where to save");
    assert_eq!(h.state().editor.path.as_deref(), Some(copy.as_path()));
}

#[test]
fn opening_a_show_keeps_the_controllers_running() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("other.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.set_osc_port(free_udp_port());
    let free_tcp = std::net::TcpListener::bind("0.0.0.0:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    h.state_mut().editor.set_remote_port(free_tcp).unwrap();
    let osc = h.state().editor.osc.as_ref().unwrap().local_addr();
    let remote = h.state().editor.remote.as_ref().unwrap().addr();
    h.state_mut().perform(Pending::Open(path));
    settle(&mut h);
    assert_eq!(
        h.state().editor.path.as_deref().map(Path::exists),
        Some(true)
    );
    assert_eq!(
        h.state().editor.osc.as_ref().map(|o| o.local_addr()),
        Some(osc)
    );
    assert_eq!(
        h.state().editor.remote.as_ref().map(|r| r.addr()),
        Some(remote)
    );
    h.state_mut().perform(Pending::New);
    settle(&mut h);
    assert_eq!(
        h.state().editor.osc.as_ref().map(|o| o.local_addr()),
        Some(osc)
    );
    assert!(h.state().editor.remote.is_some());
}

#[test]
fn the_top_bar_never_draws_over_the_step_tabs() {
    // The default window (1280x800) and the smallest one (800x500) once had Menu over "4 Show".
    for (w, h_px) in [(1280.0, 800.0), (800.0, 500.0), (1400.0, 900.0)] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(w, h_px))
            .build_ui_state(
                |ui, app: &mut LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.run_steps(4);
        let tabs: Vec<egui::Rect> = ["1 Setup", "2 Map", "3 Content", "4 Show"]
            .iter()
            .map(|t| h.get_by_label(t).rect())
            .collect();
        for control in ["Menu", "Undo", "Redo", "Identify", "Blackout", "Go live"] {
            let r = h.get_by_label(control).rect();
            assert!(r.max.x <= w + 0.5, "{control} is cut off at {w}");
            for t in &tabs {
                assert!(
                    !r.intersects(*t),
                    "{control} covers a step tab at {w}x{h_px}"
                );
            }
        }
    }
}

fn free_udp_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn file_flows_through_dialogs_and_unsaved_prompt() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ui.lumap.toml");
    let mut h = harness(Editor::new(demo_project(), None));
    // Ctrl+S on an untitled project goes through Save As with the scripted dialog.
    fake(&mut h, |d| d.save = Some(path.clone()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    settle(&mut h);
    assert!(path.exists());
    assert_eq!(h.state().editor.path.as_deref(), Some(path.as_path()));
    assert!(h.state().settings.recent.contains(&path));
    // A cancelled dialog does nothing.
    fake(&mut h, |_| {});
    menu(&mut h, "Menu", "Save as…");
    assert!(h.state().panels.error.is_none());
    // Open a missing file: error dialog.
    fake(&mut h, |d| {
        d.project = Some(dir.path().join("missing.toml"));
    });
    menu(&mut h, "Menu", "Open…");
    assert!(h.state().panels.error.is_some());
    click(&mut h, "Dismiss");
    // Dirty + New: prompt, cancel keeps everything.
    h.state_mut()
        .editor
        .set_param("/show/master", lumap_core::params::ParamValue::Number(0.3));
    h.state_mut().editor.commit();
    menu(&mut h, "Menu", "New show");
    assert!(h.query_by_label("Unsaved changes").is_some());
    click(&mut h, "Cancel");
    assert_eq!(h.state().editor.project.master, 0.3);
    // Prompt, discard: new project.
    h.key_press_modifiers(Modifiers::COMMAND, Key::N);
    settle(&mut h);
    click(&mut h, "Create without saving");
    assert!(h.state().editor.path.is_none());
    assert!(h.state().panels.home, "a new show starts on the start page");
    click(&mut h, "Start from the demo");
    assert!(!h.state().panels.home);
    // Open the saved file through the dialog; then save dirty changes before opening another.
    fake(&mut h, |d| d.project = Some(path.clone()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    settle(&mut h);
    assert_eq!(h.state().editor.path.as_deref(), Some(path.as_path()));
    h.state_mut()
        .editor
        .set_param("/show/master", lumap_core::params::ParamValue::Number(0.6));
    h.state_mut().editor.commit();
    let other = dir.path().join("other.lumap.toml");
    demo_project().save(&other).unwrap();
    fake(&mut h, |d| d.project = Some(other.clone()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    settle(&mut h);
    click(&mut h, "Save and open");
    assert_eq!(h.state().editor.path.as_deref(), Some(other.as_path()));
    assert_eq!(
        lumap_core::project::Project::load(&path).unwrap().master,
        0.6,
        "saved before switching"
    );
    // Recovery prompt.
    let auto = crate::autosave::autosave_path(&other);
    let mut changed = demo_project();
    changed.master = 0.4;
    changed.save(&auto).unwrap();
    h.state_mut().editor.recovery = Some(auto.clone());
    settle(&mut h);
    click(&mut h, "Recover");
    assert_eq!(h.state().editor.project.master, 0.4);
    h.state_mut().editor.recovery = Some(auto.clone());
    settle(&mut h);
    click(&mut h, "Discard");
    assert!(!auto.exists());
    // Close with unsaved changes: cancelled, prompt, confirm.
    h.state_mut().editor.dirty = true;
    h.state_mut().request(Pending::Close);
    settle(&mut h);
    assert!(h.query_by_label("Unsaved changes").is_some());
    click(&mut h, "Quit without saving");
    assert!(h.state().close_confirmed);
}

#[test]
fn welcome_screen_creates_outputs_and_remembers_recent() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let recent = dir.path().join("old.lumap.toml");
    demo_project().save(&recent).unwrap();
    let mut h = harness(Editor::new(lumap_core::project::Project::default(), None));
    h.state_mut().settings.push_recent(&recent);
    h.state_mut().panels.home = true;
    settle(&mut h);
    assert!(h.query_by_label("Welcome to lumap").is_some());
    click(&mut h, "Create 1 projector(s)");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert_eq!(
        h.state().editor.project.outputs[0]
            .placement
            .as_ref()
            .unwrap()
            .monitor,
        "DISPLAY2"
    );
    assert!(!h.state().panels.home);
    assert_eq!(
        h.state().panels.step,
        crate::editor::panels::shell::Step::Setup
    );
    h.state_mut().panels.home = true;
    settle(&mut h);
    // The new projector's window is a separate OS window in the app, but the test harness
    // embeds it over the middle of the page, so this click goes through accessibility.
    h.get_by_label("old.lumap.toml").click_accesskit();
    settle(&mut h);
    assert!(
        h.query_by_label("Unsaved changes").is_some(),
        "the fresh outputs are unsaved"
    );
    click(&mut h, "Open without saving");
    assert_eq!(h.state().editor.path.as_deref(), Some(recent.as_path()));
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, "Show this page when lumap opens");
    assert!(h.state().settings.skip_welcome);
    assert!(
        h.state().panels.home,
        "the checkbox does not leave the page"
    );
    click(&mut h, "Start from the demo");
    assert!(!h.state().panels.home);
    menu(&mut h, "Menu", "Home");
    assert!(h.state().panels.home);
    click(&mut h, "Show this page when lumap opens");
    assert!(!h.state().settings.skip_welcome);
    click(&mut h, "Start from the demo");
    assert!(!h.state().panels.home);
}

#[test]
fn connecting_and_disconnecting_a_projector_refreshes_home_without_restarting() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(lumap_core::project::Project::default(), None));
    h.state_mut().panels.home = true;
    h.state_mut().monitors.truncate(1);
    settle(&mut h);

    assert!(h.query_by_label("Create 1 projector(s)").is_none());
    assert!(h.query_by_label("Welcome to lumap").is_some());
    assert!(crate::editor::monitors::apply_snapshot(
        &mut h.state_mut().monitors,
        monitors()
    ));
    settle(&mut h);
    click(&mut h, "Create 1 projector(s)");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert_eq!(
        h.state().editor.project.outputs[0]
            .placement
            .as_ref()
            .unwrap()
            .monitor,
        "DISPLAY2"
    );

    // Unplugging a projector must update the UI but must not delete its show.
    h.state_mut().editor.open_outputs.clear();
    h.state_mut().panels.home = true;
    assert!(crate::editor::monitors::apply_snapshot(
        &mut h.state_mut().monitors,
        monitors()[..1].to_vec()
    ));
    settle(&mut h);
    assert!(h.query_by_label("Create 1 projector(s)").is_none());
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert_eq!(
        h.state().editor.project.outputs[0]
            .placement
            .as_ref()
            .unwrap()
            .monitor,
        "DISPLAY2"
    );
}

#[derive(Debug)]
struct TestDrop(PathBuf);

impl egui::DroppedFile for TestDrop {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

#[test]
fn dropped_files_become_sources_and_hover_shows_an_overlay() {
    let dir = tempfile::tempdir().unwrap();
    let img = dir.path().join("drop.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 1, 1, 255]))
        .save(&img)
        .unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "4 Show");
    click(&mut h, "right");
    h.input_mut().hovered_files.push(egui::HoveredFile {
        path: Some(img.clone()),
        mime: String::new(),
    });
    h.step();
    assert!(h.state().drop_hover);
    h.input_mut().hovered_files.clear();
    h.input_mut().dropped_files.push(Arc::new(TestDrop(img)));
    h.step();
    settle(&mut h);
    assert!(h.state().editor.project.source("drop").is_some());
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("drop-surface")
            .unwrap()
            .output,
        "right"
    );
}

#[test]
fn view_menu_toggles_and_output_windows_carry_handles() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "2 Map");
    click(&mut h, "Grid");
    assert!(h.state().canvas.show_grid);
    click(&mut h, "Edit on the wall");
    assert!(!h.state().editor.edit_on_wall);
    click(&mut h, "Edit on the wall");
    click(&mut h, "Fit view");
    menu(&mut h, "Menu", "Keyboard shortcuts");
    assert!(h.state().panels.help);
    click(&mut h, "Close");
    // Settings persisted the toggles.
    let saved = crate::settings::Settings::load();
    assert!(saved.show_grid);
    click(&mut h, "wall-left");
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    settle(&mut h);
    assert!(h.state().editor.project.surface("wall-left-copy").is_some());
    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(h.state().editor.project.surface("wall-left-copy").is_none());
    click(&mut h, "Undo");
    click(&mut h, "Redo");
    click(&mut h, "Identify");
    h.get_all_by_label("Blackout").next().unwrap().click();
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    // An open output window with a selected surface draws the on-wall handles.
    click(&mut h, "wall-left");
    h.state_mut().editor.toggle_output_window("left");
    h.state_mut().editor.identify(std::time::Instant::now());
    settle(&mut h);
    assert!(h.state().wall.contains_key("left"));
}

#[test]
fn starting_in_show_mode_and_osc_port_zero() {
    config_dir();
    let launch = Launch {
        project: None,
        new_show: false,
        open_show: false,
        check_updates: false,
        osc_port: Some(0),
        show: true,
        restart_on_stall: Some(60.0),
        remote_port: None,
        lab: None,
    };
    let app = LumapApp::new(
        Editor::new(demo_project(), None),
        &launch,
        monitors(),
        wgpu::TextureFormat::Rgba8Unorm,
    );
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(800.0, 600.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    assert!(h.state().editor.osc.is_none());
    h.run_steps(3);
    assert!(h.state().fps() > 0.0);
}

#[test]
fn empty_project_canvas_asks_for_an_output() {
    let mut h = harness(Editor::new(lumap_core::project::Project::default(), None));
    // An empty show starts on Setup, on the stage view; the mapping canvas is on Map.
    assert_eq!(
        h.state().panels.step,
        crate::editor::panels::shell::Step::Setup
    );
    assert!(h.state().canvas.stage);
    step(&mut h, "2 Map");
    assert!(!h.state().canvas.stage);
    assert!(h
        .query_by_label("Add a projector to start mapping (or drop an image here).")
        .is_some());
    assert!(h.state().canvas.last_rect.is_none());
}

#[test]
fn source_inspector_transport_and_generator_controls() {
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("frames");
    std::fs::create_dir(&seq).unwrap();
    for i in 0..3 {
        image::RgbaImage::from_pixel(4, 2, image::Rgba([i * 40, 0, 0, 255]))
            .save(seq.join(format!("f{i}.png")))
            .unwrap();
    }
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "3 Content");
    // Folder dialog adds a sequence source and a surface on the first output.
    fake(&mut h, |d| d.folder = Some(seq.clone()));
    click(&mut h, "Add frame folder…");
    assert!(h.state().editor.project.source("frames").is_some());
    assert!(
        !h.state().panels.thumbs.is_empty(),
        "thumbnails are built for sources with frames"
    );
    settings_of(&mut h, "frames");
    assert_eq!(
        h.state().editor.selection,
        Selection::Source("frames".into())
    );
    assert!(h.query_by_label("Content frames").is_some());
    click(&mut h, "Pause");
    assert!(
        h.state()
            .editor
            .project
            .source("frames")
            .unwrap()
            .kind
            .playback()
            .unwrap()
            .paused
    );
    click(&mut h, "Play");
    assert!(
        !h.state()
            .editor
            .project
            .source("frames")
            .unwrap()
            .kind
            .playback()
            .unwrap()
            .paused
    );
    click(&mut h, "Loop");
    assert!(
        !h.state()
            .editor
            .project
            .source("frames")
            .unwrap()
            .kind
            .playback()
            .unwrap()
            .looping
    );
    click(&mut h, "Restart");
    assert_eq!(
        h.state()
            .editor
            .project
            .source("frames")
            .unwrap()
            .kind
            .playback()
            .unwrap()
            .restart_token,
        1
    );
    assert!(h.query_by_label("Remove from the show").is_some());

    // Generators from the menu, with the pattern combo.
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    click(&mut h, "+ generator");
    h.get_all_by_label("Classic").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Generator: Plasma");
    assert!(h.state().editor.project.source("generator").is_some());
    settings_of(&mut h, "generator");
    h.get_by_value("Plasma").click();
    settle(&mut h);
    h.get_all_by_label("Radar").last().unwrap().click();
    settle(&mut h);
    assert!(matches!(
        h.state().editor.project.source("generator").unwrap().kind,
        lumap_core::project::SourceKind::Generator {
            pattern: lumap_core::project::GeneratorKind::Radar,
            ..
        }
    ));
    assert!(h
        .state()
        .editor
        .sources
        .live_ids()
        .contains(&"generator".to_string()));
    // Unused generator can be deleted from its inspector.
    click(&mut h, "Remove from the show");
    assert!(h.state().editor.project.source("generator").is_none());
    assert_eq!(h.state().editor.selection, Selection::None);
    // A used source cannot be deleted (status says why).
    h.state_mut().editor.selection = Selection::Source("grid".into());
    h.state_mut().editor.delete_selection();
    assert!(h.state().editor.project.source("grid").is_some());
    assert!(h.state().editor.status.contains("still used"));
}

#[test]
fn crop_preview_drags_and_resets() {
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "2 Map");
    click(&mut h, "right");
    click(&mut h, "wall-right");
    click(&mut h, "Crop");
    // wall-right uses the right part of its content; drag the crop box's bottom-right
    // handle (the preview's corner) inward.
    h.get_by_label("Crop preview").scroll_to_me();
    settle(&mut h);
    let preview = h.get_by_label("Crop preview").rect();
    let br = preview.max;
    drag(
        &mut h,
        br - egui::Vec2::new(2.0, 2.0),
        br - egui::Vec2::new(80.0, 40.0),
    );
    let initial = demo_project().surface("wall-right").unwrap().crop;
    let crop = h.state().editor.project.surface("wall-right").unwrap().crop;
    assert!(crop.w < initial.w || crop.h < initial.h, "{crop:?}");
    assert_eq!(
        h.state().editor.history.undo_len(),
        1,
        "one drag, one undo step"
    );
    // Move the box.
    let centre = preview.center();
    drag(&mut h, centre, centre + egui::Vec2::new(10.0, 0.0));
    let moved = h.state().editor.project.surface("wall-right").unwrap().crop;
    assert!(moved.x > crop.x, "{moved:?} vs {crop:?}");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surface("wall-right").unwrap().crop,
        initial
    );
}

#[test]
fn media_dialog_accepts_video_when_ffmpeg_exists() {
    let tools = lumap_sources::video::Tools::from_env();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "4 Show");
    assert_eq!(h.state().panels.ffmpeg_ok, tools.available());
    if !tools.available() {
        eprintln!("skipping video part: no ffmpeg");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("clip.mp4");
    let ok = std::process::Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=32x18:rate=5:duration=1",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&clip)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    click(&mut h, "right");
    fake(&mut h, |d| d.media = vec![clip.clone()]);
    menu(&mut h, "Menu", "Add media…");
    assert!(matches!(
        h.state().editor.project.source("clip").unwrap().kind,
        lumap_core::project::SourceKind::Video { .. }
    ));
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("clip-surface")
            .unwrap()
            .output,
        "right"
    );
    // Frames arrive over the next steps.
    for _ in 0..100 {
        if h.state().editor.sources.frame("clip").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    assert!(
        h.state().editor.sources.frame("clip").is_some(),
        "the video produced a frame"
    );
    step(&mut h, "3 Content");
    settings_of(&mut h, "clip");
    assert!(h.query_by_label("Pause").is_some());
    assert!(
        h.query_by_label_contains("ffmpeg found").is_none(),
        "the show panel is not visible now"
    );
}
