//! Show mode, files, welcome, drops, sources and media.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::super::{Launch, LumapApp, Pending, Selection};
use super::*;
use crate::editor::Editor;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Every key of the cheat sheet, pressed during a live show.
mod live_keys;
/// A projector off when the show goes live, switched on during it.
mod off_at_go_live;

/// Opens a library tile's settings from its right-click menu (a left click puts it on surfaces).
fn settings_of(h: &mut Harness<'static, LumapApp>, id: &str) {
    h.get_by_label(id).scroll_to_me();
    settle(h);
    h.get_by_label(id).click_secondary();
    settle(h);
    click(h, crate::editor::panels::steps::library_menu::INSPECT);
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
    assert!(h.query_by_label("LIVE LOCK").is_some());
    assert_eq!(h.state().editor.open_outputs.len(), 2);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode);
    // F10 opens the same check as the button; F10 again is its Go live.
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(!h.state().editor.show_mode, "F10 checks first");
    assert!(h.state().panels.golive);
    assert!(h.query_by_label("Before you go live").is_some());
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    assert!(!h.state().panels.golive);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(
        h.state().editor.show_mode,
        "F10 never leaves: Escape twice does"
    );
    assert!(
        !h.state().panels.golive,
        "and opens no check over a live show"
    );
    h.key_press(Key::Escape);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode);
    // Show mode opened both output windows; close them so the embedded windows do not
    // cover the tree in this headless harness.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);

    design_surfaces(&mut h);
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
    assert!(
        h.state().editor.project.surface("logo-copy").is_some(),
        "locked surface must refuse Delete"
    );
    h.key_press(Key::L);
    settle(&mut h);
    assert!(!h.state().editor.is_locked("logo-copy"));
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
fn live_lock_keeps_the_cue_deck_the_countdown_and_the_monitors() {
    let mut h = harness(Editor::new(demo_project(), None));
    {
        let e = &mut h.state_mut().editor;
        e.project.cues.clear();
        e.store_cue("opening", 0.0);
        e.store_cue("finale", 60.0);
        e.project.countdown.enabled = true;
        e.project.countdown.seconds = 120.0;
        e.project.countdown.message = "Doors".into();
    }
    // A player with a meter the test moves, in place of the machine's own sound.
    let meter = lumap_sources::audio::player::FakeOut::new(0.0);
    h.state_mut().editor.ambient_sound = lumap_sources::ambient_sound::AmbientSound::new(
        Arc::new(meter.clone()),
        Arc::new(|_| Ok(())),
        config_dir().join("live-lock-sounds"),
    );
    workspace(&mut h, "Perform");
    // The console before the show: the safety bus, a monitor per projector, the cue list.
    let console = [
        "GO",
        "Back",
        "Stop all",
        "VU: no meter",
        "Monitor left",
        "Monitor right",
        "GO opening",
        "GO finale",
        "Next: 1 · opening",
    ];
    for label in console {
        assert!(h.query_by_label(label).is_some(), "{label} in Perform");
    }
    assert!(h.query_by_label("Keep this look as a new cue").is_some());
    assert!(h.query_by_label("Countdown").is_some());

    // Live. The projector windows are separate OS windows in the app; the harness would
    // embed them over the console, so the show is locked without opening them.
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label("LIVE LOCK").is_some());
    for label in console {
        assert!(h.query_by_label(label).is_some(), "{label} while live");
    }
    // The list is locked: it sends cues, and stores, edits and reorders nothing.
    for label in [
        "Keep this look as a new cue",
        "Countdown",
        "Save what is on now into opening",
        "Layers",
    ] {
        assert!(h.query_by_label(label).is_none(), "{label} is locked away");
    }
    assert!(h
        .get_by_role_and_label(Role::SpinButton, "GO guard")
        .accesskit_node()
        .is_disabled());
    // The meter reads what plays through lumap's own mixer.
    meter.set_levels(Some([0.5, 0.25]));
    settle(&mut h);
    assert!(h.query_by_label("VU left 50 %, right 25 %").is_some());
    meter.set_levels(None);
    settle(&mut h);
    assert!(h.query_by_label("VU: no meter").is_some());

    // The first GO counts down, and the bus says so; it can be called off.
    click(&mut h, "GO");
    assert!(h.state().editor.countdown.is_some());
    assert_eq!(h.state().editor.cues.current, None);
    assert!(h.query_by_label_contains("Doors").is_some());
    assert!(
        h.query_by_label("GO").is_none(),
        "GO is GO NOW while it counts"
    );
    click(&mut h, "Cancel countdown");
    assert!(h.state().editor.countdown.is_none());
    assert_eq!(h.state().editor.cues.current, None);
    // Again: GO NOW does not wait for it. Clear last_go after re-arming to simulate time past
    // the default GO guard before clicking GO NOW.
    click(&mut h, "GO");
    h.state_mut().editor.last_go = None;
    settle(&mut h);
    h.get_by_label_contains("GO NOW").click();
    settle(&mut h);
    assert!(h.state().editor.countdown.is_none());
    assert_eq!(h.state().editor.cues.current, Some(0));
    assert!(
        h.query_by_label("live").is_some(),
        "the running cue says so"
    );

    // A cue's own GO works in the locked list; the fade shows, Stop all freezes it, Back
    // returns to the cue before.
    click(&mut h, "GO finale");
    assert_eq!(h.state().editor.cues.current, Some(1));
    assert!(h.query_by_label("fading").is_some());
    click(&mut h, "Stop all");
    assert!(h.state().editor.cues.fade.is_none());
    assert!(h.get_by_label("Stop all").accesskit_node().is_disabled());
    click(&mut h, "Back");
    assert_eq!(h.state().editor.cues.current, Some(0));
    assert!(h.get_by_label("Back").accesskit_node().is_disabled());

    // Blackout is on the bus of a live show, and lifts from the same place.
    click(&mut h, "Blackout");
    assert!(h.state().editor.project.blackout);
    click(&mut h, "End blackout");
    assert!(!h.state().editor.project.blackout);

    // Nothing selected takes the console away: the right side stays the live console.
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    assert!(h.query_by_label("Edit in Design").is_none());
    for label in [
        "Ambient & sound",
        "Phone remote - Off",
        "Record show",
        "Practice wall",
        "Unlock editor",
        "OSC: off",
        "MIDI: off",
        "Remote: off",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label} while live");
    }
    assert!(h.state().editor.show_mode);
}

#[test]
fn text_fields_keep_their_editing_keys() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "logo");
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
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
    h.state_mut().editor.start_ephemeral_osc();
    h.state_mut().editor.start_ephemeral_remote();
    let osc = h.state().editor.osc.as_ref().unwrap().local_addr();
    let remote = h.state().editor.remote.as_ref().unwrap().addr();
    h.state_mut().perform(Pending::Open(path));
    settle(&mut h);
    assert_eq!(
        h.state().editor.path.as_deref().map(Path::exists),
        Some(true)
    );
    assert_eq!(
        h.state()
            .editor
            .osc
            .as_ref()
            .map(lumap_control::OscServer::local_addr),
        Some(osc)
    );
    assert_eq!(
        h.state()
            .editor
            .remote
            .as_ref()
            .map(lumap_control::web::RemoteServer::addr),
        Some(remote)
    );
    h.state_mut().perform(Pending::New);
    settle(&mut h);
    assert_eq!(
        h.state()
            .editor
            .osc
            .as_ref()
            .map(lumap_control::OscServer::local_addr),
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
        let tabs: Vec<egui::Rect> = ["Rig", "Design", "Ambient", "Interactive", "Perform"]
            .iter()
            .map(|t| h.get_by_label(t).rect())
            .collect();
        let controls: &[&str] = if w >= 1100.0 {
            &["Menu", "Undo", "Redo", "Identify", "Blackout", "Go live"]
        } else {
            &["Menu", "Output: Off", "Go live"]
        };
        for control in controls {
            let r = h.get_by_label(control).rect();
            assert!(r.max.x <= w + 0.5, "{control} is cut off at {w}");
            for t in &tabs {
                assert!(
                    !r.intersects(*t),
                    "{control} covers a workspace tab at {w}x{h_px}"
                );
            }
        }
    }
}

#[test]
fn file_flows_through_dialogs_and_unsaved_prompt() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ui.lumap.toml");
    let mut h = harness(Editor::new(demo_project(), None));
    // The show is left unsaved more than once below, and the editor autosaves an unsaved show
    // on a real clock (ten seconds). On a slow run that wrote an autosave this test had just
    // seen discarded, so the timer is put out of reach.
    h.state_mut().editor.autosave =
        crate::autosave::Autosave::new(std::time::Duration::from_hours(1));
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
    h.state_mut().editor.autosave =
        crate::autosave::Autosave::new(std::time::Duration::from_hours(1));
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
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while auto.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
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
    click(&mut h, "Create 1 projector");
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
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Rig
    );
    h.state_mut().panels.home = true;
    settle(&mut h);
    // The new projector's window is a separate OS window in the app, but the test harness
    // embeds it over the middle of the page, so this click goes through accessibility.
    h.get_by_label("old.lumap.toml").click_accesskit();
    settle(&mut h);
    h.get_by_label(crate::editor::panels::output_pill::OFFER_NOT_NOW)
        .click_accesskit();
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
    workspace(&mut h, "Perform");
    click(&mut h, "right");
    h.input_mut().hovered_files.push(egui::HoveredFile {
        path: Some(img.clone()),
        mime: String::new(),
    });
    h.step();
    assert!(h.state().files.hovering());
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
    design_surfaces(&mut h);
    click(&mut h, "Overlays");
    click(&mut h, "Grid");
    assert!(h.state().canvas.show_grid);
    click(&mut h, "Edit on the wall");
    assert!(!h.state().editor.edit_on_wall);
    click(&mut h, "Edit on the wall");
    click(&mut h, "Show all of it");
    click(&mut h, "Menu");
    menu(&mut h, "Help", "Show keyboard shortcuts");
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
        resumed: None,
        start_up: false,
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
    // An empty show starts on Rig, on the stage view; the mapping canvas is on Design.
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Rig
    );
    assert!(h.state().canvas.is_stage());
    design_surfaces(&mut h);
    assert!(!h.state().canvas.is_stage());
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
    design_library(&mut h);
    // Folder dialog adds a sequence source and a surface on the first output.
    fake(&mut h, |d| d.folder = Some(seq.clone()));
    click(&mut h, "Add frame folder…");
    assert!(h.state().editor.project.source("frames").is_some());
    // Frames are drawn on the content thread and arrive a frame or more later: a thumbnail is
    // made once one has. Wait for that (never long), then require it.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while h.state().panels.thumbs.is_empty() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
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
    click(&mut h, "+ Add");
    click(&mut h, "Generator");
    h.get_all_by_label("Classic").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Generator: Plasma");
    assert!(h.state().editor.project.source("generator").is_some());
    settings_of(&mut h, "generator");
    h.get_by_value("Plasma").click();
    settle(&mut h);
    h.get_all_by_label("Radar").last().unwrap().scroll_to_me();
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
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "wall-right");
    click(&mut h, "Transform");
    click(&mut h, "Crop");
    // wall-right uses the right part of its content; drag the crop box's bottom-right
    // handle (the preview's corner) inward.
    h.get_by_label("Crop preview").scroll_to_me();
    settle(&mut h);
    let preview = h.get_by_label("Crop preview").rect();
    let br = preview.max;
    // Leave the box at full height so its centre stays clear of the top and bottom handles.
    let bottom = br.y - 2.0;
    drag(
        &mut h,
        egui::pos2(br.x - 2.0, bottom),
        egui::pos2(br.x - preview.width() * 0.25, bottom),
    );
    let initial = demo_project().surface("wall-right").unwrap().crop;
    let crop = h.state().editor.project.surface("wall-right").unwrap().crop;
    assert!(crop.w < initial.w || crop.h < initial.h, "{crop:?}");
    assert_eq!(
        h.state().editor.history.undo_len(),
        1,
        "one drag, one undo step"
    );
    // Re-read the preview bounds after the resize before aiming for the middle.
    let preview = h.get_by_label("Crop preview").rect();
    let centre = preview.min
        + egui::Vec2::new(
            preview.width() * (crop.x + crop.w / 2.0) as f32,
            preview.height() * (crop.y + crop.h / 2.0) as f32,
        );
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
    workspace(&mut h, "Perform");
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
    // Frames arrive over the next steps (poll up to 15s for loaded Windows CI machines).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while std::time::Instant::now() < deadline {
        h.step();
        if h.state().editor.sources.frame("clip").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        h.state().editor.sources.frame("clip").is_some(),
        "the video produced a frame"
    );
    design_library(&mut h);
    settings_of(&mut h, "clip");
    assert!(h.query_by_label("Pause").is_some());
    assert!(
        h.query_by_label_contains("ffmpeg found").is_none(),
        "the show panel is not visible now"
    );
}

#[test]
fn stop_all_works_in_a_list_run_by_hand() {
    let mut p = demo_project();
    p.outputs[0].scan = Some("demo.scan/left".into());
    p.cues.clear();
    let mut e = Editor::new(p, None);
    e.store_cue("one", 0.0);
    e.store_cue("two", 0.0);
    e.store_cue("three", 0.0);
    e.show_mode = true;
    let mut h = harness(e);
    settle(&mut h);

    // Before the first GO, nothing holds the room.
    assert!(h.get_by_label("Stop all").accesskit_node().is_disabled());
    assert!(!h
        .get_by_label("Put it back: every projector")
        .accesskit_node()
        .is_disabled());

    // After GO on a list with no follow-on and no music, the fade ends yet the list still
    // holds the room: Stop all is enabled and Put it back waits for it.
    click(&mut h, "GO");
    let now = h.state().editor.sources.time();
    assert!(h.state().editor.cues.fade.is_none());
    assert!(h.state().editor.transport(now).is_none());
    assert_eq!(h.state().editor.cues.current, Some(0));
    assert!(!h.get_by_label("Stop all").accesskit_node().is_disabled());
    assert!(h
        .get_by_label("Put it back: every projector")
        .accesskit_node()
        .is_disabled());

    // Pressing Stop all gives the room back so Put it back can run.
    click(&mut h, "Stop all");
    assert!(h.get_by_label("Stop all").accesskit_node().is_disabled());
    assert!(!h
        .get_by_label("Put it back: every projector")
        .accesskit_node()
        .is_disabled());

    // On the last cue the room is already given back, so Stop all stays disabled.
    h.state_mut().editor.last_go = None;
    click(&mut h, "GO two");
    h.state_mut().editor.last_go = None;
    click(&mut h, "GO three");
    assert_eq!(h.state().editor.cues.current, Some(2));
    assert!(h.get_by_label("Stop all").accesskit_node().is_disabled());
    assert!(!h
        .get_by_label("Put it back: every projector")
        .accesskit_node()
        .is_disabled());

    // An empty list also leaves Stop all disabled.
    h.state_mut().editor.cue_stop();
    h.state_mut().editor.project.cues.clear();
    h.state_mut().editor.cues.current = None;
    settle(&mut h);
    assert!(h.get_by_label("Stop all").accesskit_node().is_disabled());
}
