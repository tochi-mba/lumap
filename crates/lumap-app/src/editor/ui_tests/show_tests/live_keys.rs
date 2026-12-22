//! Every key of the cheat sheet (`panels::SHORTCUTS`), pressed in show mode through the real UI,
//! with what it does there written out: the few that act, and every other one changing nothing.
//! The few are the rows of `crate::editor::live_keys::LIVE_KEYS`.

use super::super::live_safety_tests::hold_key;
use super::super::*;
use crate::editor::live_keys::LIVE_KEYS;
use crate::editor::state::ambient::{Content, Put};
use crate::editor::{Editor, LumapApp, Selection};
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_core::soundtrack::Track;
use lumap_session::jukebox::Jukebox;
use lumap_sources::audio::player::FakeOut;
use std::sync::Arc;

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
    /// All sound muted; the project and the undo list stay as they were. It used to switch the
    /// ambient sound alone and write that into the show, which nobody could undo live.
    Mute,
    /// Asks for the big moment of the effects on the wall (here, with none, it says so).
    Moment,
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
        Ambient, ArmsEscape, Blackout, Go, Help, LeavesShow, Moment, Mute, Nothing, Record, Save,
        WallSim,
    };
    let one = |name, m, key, live| (name, m, vec![key], live);
    vec![
        // Everywhere.
        one("Ctrl+K", CTRL, Key::K, Nothing),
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
        one("M", NONE, Key::M, Mute),
        one("R", NONE, Key::R, Record),
        one("E", NONE, Key::E, Moment),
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
        one("C", NONE, Key::C, Nothing),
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
    muted: bool,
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
        muted: e.show_is_muted(),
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

/// The project with its blackout put back, to see that nothing else changed.
fn project_without(h: &Harness<'static, LumapApp>, blackout: bool) -> String {
    let mut p = h.state().editor.project.clone();
    p.blackout = blackout;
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
                assert_eq!(project_without(&h, blackout), before.project);
                want.project.clone_from(&after.project);
            }
            Live::Ambient => {
                assert_ne!(after.ambient, before.ambient, "{name}: the ambient scene");
                want.ambient = after.ambient;
            }
            Live::Mute => {
                assert!(!before.muted, "{name}: a show starts with its sound on");
                want.muted = true;
            }
            Live::Moment => assert_eq!(
                h.state().editor.status,
                "No room effect on the wall has a big moment to ask for.",
                "{name}"
            ),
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

#[test]
fn of_every_letter_and_digit_only_those_of_the_table_act_in_a_live_show() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("letters.lumap.toml");
    let mut h = live_show(&file);
    // The ambient scene comes by itself when nothing happens for long enough: not in this test.
    h.state_mut().editor.project.ambient.after_seconds = 86_400.0;
    settle(&mut h);
    let (listed, others): (Vec<Key>, Vec<Key>) = Key::ALL
        .iter()
        .copied()
        .filter(|k| k.name().len() == 1 && k.name().as_bytes()[0].is_ascii_alphanumeric())
        .partition(|k| LIVE_KEYS.iter().any(|row| row.key == k.name()));
    assert_eq!(listed.len() + others.len(), 36);
    assert_eq!(listed, [Key::A, Key::B, Key::E, Key::M, Key::R]);
    let before = seen(&h);
    let said = h.state().editor.status.clone();
    for key in others {
        h.key_press(key);
        settle(&mut h);
        assert_eq!(seen(&h), before, "{key:?} in a live show");
        assert_eq!(h.state().editor.status, said, "{key:?} in a live show");
    }
    // The keys with no letter, and egui's own that resize the window.
    let zoom = h.ctx.zoom_factor();
    let bare = [
        Key::Enter,
        Key::Delete,
        Key::Backspace,
        Key::Insert,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::F2,
        Key::F5,
        Key::F8,
        Key::F10,
        Key::F11,
        Key::F12,
    ];
    let sized = [Key::Minus, Key::Plus, Key::Equals, Key::Num0];
    let chords = bare.map(|k| (NONE, k)).into_iter();
    for (modifiers, key) in chords.chain(sized.map(|k| (CTRL, k))) {
        h.key_press_modifiers(modifiers, key);
        settle(&mut h);
        assert_eq!(seen(&h), before, "{modifiers:?} {key:?} in a live show");
        assert!(
            (h.ctx.zoom_factor() - zoom).abs() < 1e-6,
            "{key:?} resized the window"
        );
    }
    assert!(!file.exists(), "nothing saved the show");
    // And each of the table's does something, or says why it cannot.
    for key in listed {
        let before = (seen(&h), h.state().editor.status.clone());
        h.key_press(key);
        settle(&mut h);
        let after = (seen(&h), h.state().editor.status.clone());
        assert_ne!(after, before, "{key:?} in a live show");
    }
}

/// A live show with a song playing through a player of the test's own, and no projector window
/// over the console.
fn live_with_music() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    {
        let e = &mut h.state_mut().editor;
        e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
        e.project.soundtrack.tracks = vec![Track {
            path: "song.flac".into(),
            title: String::new(),
            seconds: 3600.0,
        }];
        e.show_mode = true;
        let clock = e.sources.time();
        assert!(e.toggle_music(clock));
    }
    settle(&mut h);
    assert!(h.state().editor.jukebox.playing() && !h.state().editor.jukebox.muted());
    h
}

#[test]
fn m_mutes_the_music_once_a_press_saves_nothing_and_ends_with_the_show() {
    let _settings = settings_guard();
    let mut h = live_with_music();
    let before = seen(&h);
    let dirty = h.state().editor.dirty;
    let console = "The sound is muted. Press M to hear it again.";
    assert!(h.query_by_label(console).is_none());

    // Held for 21 repeats: once, not on and off.
    hold_key(&mut h, Key::M, 21);
    settle(&mut h);
    let e = &h.state().editor;
    assert!(e.jukebox.playing() && e.jukebox.muted(), "silent, and on");
    assert_eq!(e.status, "Sound muted until the show ends.");
    assert_eq!(e.dirty, dirty, "nothing to save");
    let mut want = before.clone();
    want.muted = true;
    assert_eq!(seen(&h), want, "neither the show nor the undo list changed");
    assert!(h.query_by_label(console).is_some(), "it stays said");

    h.key_press(Key::M);
    settle(&mut h);
    assert!(
        !h.state().editor.jukebox.muted(),
        "again: the sound is back"
    );
    assert_eq!(seen(&h), before);

    // The button does the same.
    click(&mut h, "Mute sound");
    assert!(h.state().editor.jukebox.muted());
    click(&mut h, "Unmute sound");
    assert!(!h.state().editor.jukebox.muted());

    // The mute ends with the show, its song stops, and the next one starts with its sound on.
    click(&mut h, "Mute sound");
    h.state_mut().editor.exit_show_mode();
    settle(&mut h);
    let e = &h.state().editor;
    assert!(!e.jukebox.muted() && !e.jukebox.playing());
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(!h.state().editor.jukebox.muted());
}

#[test]
fn b_darkens_the_wall_and_the_music_plays_on() {
    let _settings = settings_guard();
    let mut h = live_with_music();
    h.key_press(Key::B);
    settle(&mut h);
    let e = &h.state().editor;
    assert!(e.project.blackout);
    assert!(e.jukebox.playing() && !e.jukebox.muted());
}

#[test]
fn m_waits_while_a_question_or_the_list_of_keys_is_open() {
    let _settings = settings_guard();
    let mut h = live_with_music();
    h.key_press(Key::F1);
    settle(&mut h);
    let before = seen(&h);
    for key in [Key::M, Key::R, Key::A, Key::E] {
        h.key_press(key);
        settle(&mut h);
    }
    assert_eq!(seen(&h), before);
}

#[test]
fn a_held_key_opens_the_list_and_practice_wall_once() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    // An odd number of repeats: counted, they would close it again.
    hold_key(&mut h, Key::F1, 21);
    assert!(h.state().panels.help);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.help);
    let was = h.state().wall_sim.open;
    for _ in 0..22 {
        h.key_down_modifiers(ctrl_shift(), Key::M);
        h.run_steps(1);
    }
    h.key_up_modifiers(ctrl_shift(), Key::M);
    h.run_steps(1);
    assert_eq!(h.state().wall_sim.open, !was);
}

#[test]
fn the_live_screen_lists_the_keys_that_act_and_saves_with_a_button() {
    let _settings = settings_guard();
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("button.lumap.toml");
    let mut h = harness(Editor::new(demo_project(), Some(file.clone())));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    let edits = "Duplicate the selected surfaces";
    click(&mut h, "Keys");
    assert!(h.state().panels.help);
    for row in LIVE_KEYS {
        assert!(
            h.query_all_by_label(row.what).count() > 0,
            "{} is listed",
            row.key
        );
    }
    assert_eq!(
        h.query_all_by_label(edits).count(),
        0,
        "it does not act now"
    );
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!file.exists());
    click(&mut h, "Save show");
    assert!(file.exists());
    assert!(h.state().editor.show_mode, "the show goes on");

    // While the show is being made the whole list is there.
    h.state_mut().editor.show_mode = false;
    settle(&mut h);
    h.key_press(Key::F1);
    settle(&mut h);
    assert!(h.query_all_by_label(edits).count() > 0);
}
