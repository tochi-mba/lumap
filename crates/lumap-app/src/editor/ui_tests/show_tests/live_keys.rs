//! Every key of the cheat sheet (`panels::SHORTCUTS`), pressed in show mode through the real UI,
//! with what it does there written out: the few that act, and every other one changing nothing.

use super::super::*;
use crate::editor::state::ambient::{Content, Put};
use crate::editor::{Editor, LumapApp, Selection};
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use lumap_core::project::demo_project;

/// What a key does to a live show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Live {
    /// Nothing: the project, the undo list and everything on screen stay as they were.
    Nothing,
    /// GO: the next cue.
    Go,
    /// Blackout on.
    Blackout,
    /// The ambient scene brought or sent away; the project stays as it was.
    Ambient,
    /// The ambient sound switched over, in the project, with an undo step.
    AmbientSound,
    /// Asks to record (here, with no camera, it says it cannot).
    Record,
    /// Saves the show to its file.
    Save,
    /// The list of keys.
    Help,
    /// Wall Sim opened or closed.
    WallSim,
    /// The first Escape: asks for a second.
    ArmsEscape,
    /// Escape twice: leaves show mode.
    LeavesShow,
}

const CTRL: Modifiers = Modifiers::COMMAND;
const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;

fn ctrl_shift() -> Modifiers {
    Modifiers::COMMAND | Modifiers::SHIFT
}

/// Every key the cheat sheet lists, as it is pressed, and what it does live. The mouse entries
/// (drags, clicks, scroll) are not keys and are left out.
fn live_keys() -> Vec<(&'static str, Modifiers, Vec<Key>, Live)> {
    use Live::{
        Ambient, AmbientSound, ArmsEscape, Blackout, Go, Help, LeavesShow, Nothing, Record, Save,
        WallSim,
    };
    let one = |name, m, key, live| (name, m, vec![key], live);
    vec![
        // Everywhere.
        one("Ctrl+K", CTRL, Key::K, Nothing),
        one("Menu key", NONE, Key::Menu, Nothing),
        one("1", NONE, Key::Num1, Nothing),
        one("2", NONE, Key::Num2, Nothing),
        one("3", NONE, Key::Num3, Nothing),
        one("4", NONE, Key::Num4, Nothing),
        one("5", NONE, Key::Num5, Nothing),
        one("Ctrl+1", CTRL, Key::Num1, Nothing),
        one("Ctrl+2", CTRL, Key::Num2, Nothing),
        one("Ctrl+3", CTRL, Key::Num3, Nothing),
        one("Ctrl+4", CTRL, Key::Num4, Nothing),
        one("Ctrl+5", CTRL, Key::Num5, Nothing),
        one("Ctrl+Z", CTRL, Key::Z, Nothing),
        one("Ctrl+Y", CTRL, Key::Y, Nothing),
        one("Ctrl+Shift+Z", ctrl_shift(), Key::Z, Nothing),
        one("Ctrl+N", CTRL, Key::N, Nothing),
        one("Ctrl+O", CTRL, Key::O, Nothing),
        one("Ctrl+S", CTRL, Key::S, Save),
        one("Ctrl+Shift+S", ctrl_shift(), Key::S, Nothing),
        one("B", NONE, Key::B, Blackout),
        one("A", NONE, Key::A, Ambient),
        one("M", NONE, Key::M, AmbientSound),
        one("R", NONE, Key::R, Record),
        one("?", NONE, Key::Questionmark, Help),
        one("Shift+/", SHIFT, Key::Slash, Help),
        one("F1", NONE, Key::F1, Help),
        // Rig.
        one("I", NONE, Key::I, Nothing),
        one("T", NONE, Key::T, Nothing),
        one("Ctrl+Shift+D", ctrl_shift(), Key::D, Nothing),
        one("Alt+[", ALT, Key::OpenBracket, Nothing),
        one("Alt+]", ALT, Key::CloseBracket, Nothing),
        // Design.
        one("Left", NONE, Key::ArrowLeft, Nothing),
        one("Right", NONE, Key::ArrowRight, Nothing),
        one("Up", NONE, Key::ArrowUp, Nothing),
        one("Down", NONE, Key::ArrowDown, Nothing),
        one("Tab", NONE, Key::Tab, Nothing),
        one("Shift+2", SHIFT, Key::Num2, Nothing),
        one("0", NONE, Key::Num0, Nothing),
        one("G", NONE, Key::G, Nothing),
        one("S", NONE, Key::S, Nothing),
        one("Ctrl+A", CTRL, Key::A, Nothing),
        one("L", NONE, Key::L, Nothing),
        one("Ctrl+[", CTRL, Key::OpenBracket, Nothing),
        one("Ctrl+]", CTRL, Key::CloseBracket, Nothing),
        one("Ctrl+Shift+[", ctrl_shift(), Key::OpenBracket, Nothing),
        one("Ctrl+Shift+]", ctrl_shift(), Key::CloseBracket, Nothing),
        one("Ctrl+D", CTRL, Key::D, Nothing),
        one("Delete", NONE, Key::Delete, Nothing),
        one("Backspace", NONE, Key::Backspace, Nothing),
        // Perform.
        one("Space", NONE, Key::Space, Go),
        one("Alt+Up", ALT, Key::ArrowUp, Nothing),
        one("Alt+Down", ALT, Key::ArrowDown, Nothing),
        one("F10", NONE, Key::F10, Nothing),
        one("Ctrl+Shift+M", ctrl_shift(), Key::M, WallSim),
        one("Escape", NONE, Key::Escape, ArmsEscape),
        (
            "Escape twice",
            NONE,
            vec![Key::Escape, Key::Escape],
            LeavesShow,
        ),
        // Built-in game mode, with no game running.
        one("D", NONE, Key::D, Nothing),
        one("W", NONE, Key::W, Nothing),
        one("Enter", NONE, Key::Enter, Nothing),
    ]
}

/// What a key could change, read off the app.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
struct Seen {
    project: String,
    undo: usize,
    redo: usize,
    show_mode: bool,
    open_outputs: Vec<String>,
    selection: String,
    pending: String,
    identify: bool,
    escape_armed: bool,
    cue: Option<usize>,
    ambient: (bool, bool),
    record: String,
    help: bool,
    palette: bool,
    golive: bool,
    workspace: String,
    grid: bool,
    snap: bool,
    view: String,
    wall_sim: bool,
}

fn seen(h: &Harness<'static, LumapApp>) -> Seen {
    let app = h.state();
    let e = &app.editor;
    Seen {
        project: e.project.to_toml().unwrap(),
        undo: e.history.undo_len(),
        redo: e.history.redo_len(),
        show_mode: e.show_mode,
        open_outputs: e.open_outputs.clone(),
        selection: format!("{:?}", e.selection),
        pending: format!("{:?}", e.pending),
        identify: e.identify_until.is_some(),
        escape_armed: e.escape_armed.is_some(),
        cue: e.cues.current,
        ambient: (e.ambient.showing(), e.ambient.asked_for()),
        record: format!("{:?}", app.panels.record.phase),
        help: app.panels.help,
        palette: app.panels.palette.open,
        golive: app.panels.golive,
        workspace: format!("{:?}", app.panels.workspace),
        grid: app.canvas.show_grid,
        snap: app.canvas.handles.snap,
        view: format!("{:?}", app.canvas.view),
        wall_sim: app.wall_sim.open,
    }
}

/// The demo live with one cue, an ambient piece on the logo, a selected surface, something to
/// undo and something to redo, a file to save to, and no camera.
fn live_show(file: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    {
        let app = h.state_mut();
        app.live.camera_busy = true;
        let e = &mut app.editor;
        e.path = Some(file.to_path_buf());
        e.project.cues.clear();
        e.store_cue("A", 0.0);
        e.ambient_put(Put {
            id: "live-keys".into(),
            surface: "logo".into(),
            content: Content::Source("bars".into()),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
        for opacity in [0.3, 0.2] {
            e.set_param(
                "/surface/logo/opacity",
                lumap_core::params::ParamValue::Number(opacity),
            );
            e.commit();
        }
        e.undo();
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        e.enter_show_mode();
    }
    settle(&mut h);
    let before = seen(&h);
    assert!(before.show_mode);
    assert!(before.undo > 0 && before.redo > 0, "{before:?}");
    h
}

/// The project with its blackout and ambient sound put back, to see that nothing else changed.
fn project_without(h: &Harness<'static, LumapApp>, blackout: bool, sound: bool) -> String {
    let mut p = h.state().editor.project.clone();
    p.blackout = blackout;
    p.ambient.sound = sound;
    p.to_toml().unwrap()
}

/// How many tests share the keys, so that they run beside each other: each key needs a live
/// show of its own.
const PARTS: usize = 4;

/// Presses every key of one part in a live show, and checks what it did.
fn press_live(part: usize) {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("live keys.lumap.toml");
    for (name, modifiers, keys, live) in live_keys().into_iter().skip(part).step_by(PARTS) {
        let mut h = live_show(&file);
        let before = seen(&h);
        let blackout = h.state().editor.project.blackout;
        let sound = h.state().editor.project.ambient.sound;
        assert!(!file.exists(), "{name}: nothing saved the show before");
        for key in keys {
            h.key_press_modifiers(modifiers, key);
        }
        settle(&mut h);
        let after = seen(&h);
        let mut want = before.clone();
        match live {
            Live::Nothing => {}
            Live::Go => {
                assert_eq!(after.cue, Some(0), "{name}: GO");
                want.cue = Some(0);
                // A cue sets the show's values: what it changes is the cue's business.
                want.project.clone_from(&after.project);
            }
            Live::Blackout => {
                assert!(h.state().editor.project.blackout, "{name}: blackout");
                assert_eq!(project_without(&h, blackout, sound), before.project);
                want.project.clone_from(&after.project);
            }
            Live::Ambient => {
                assert_ne!(after.ambient, before.ambient, "{name}: the ambient scene");
                want.ambient = after.ambient;
            }
            Live::AmbientSound => {
                assert_eq!(h.state().editor.project.ambient.sound, !sound, "{name}");
                assert_eq!(project_without(&h, blackout, sound), before.project);
                want.project.clone_from(&after.project);
                want.undo = before.undo + 1;
                want.redo = 0;
            }
            Live::Record => {
                assert!(
                    h.state().editor.status.starts_with("Cannot record"),
                    "{name}: {}",
                    h.state().editor.status
                );
            }
            Live::Save => {
                assert!(file.exists(), "{name}: the show was saved");
                std::fs::remove_file(&file).unwrap();
            }
            Live::Help => want.help = true,
            Live::WallSim => want.wall_sim = !before.wall_sim,
            Live::ArmsEscape => want.escape_armed = true,
            Live::LeavesShow => {
                assert!(!after.show_mode, "{name}: left show mode");
                assert_eq!(after.project, before.project, "{name}");
                assert_eq!(after.undo, before.undo, "{name}");
                continue;
            }
        }
        assert_eq!(after, want, "{name} in show mode ({live:?})");
        if live == Live::Go {
            h.key_press(Key::Space);
            settle(&mut h);
            assert_eq!(
                h.state().editor.cues.current,
                Some(0),
                "GO stops at the end"
            );
        }
    }
}

#[test]
fn live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_1() {
    press_live(0);
}

#[test]
fn live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_2() {
    press_live(1);
}

#[test]
fn live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_3() {
    press_live(2);
}

#[test]
fn live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_4() {
    press_live(3);
}
