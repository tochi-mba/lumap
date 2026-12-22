//! The sheets that stand over the editor without being one of its dialogs: Escape closes the
//! sheet and nothing else, and no key reaches the show behind it. Each sheet's own test file
//! opens it the real way and calls [`holds_the_keys_and_closes_on_escape`]. And `C`, which the
//! status bar of Perform names, keeps the look as a cue.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::shell::Workspace;

/// With the sheet headed `title` open: Delete, Space, B, M and R change nothing behind it, and
/// Escape closes it, leaving the show as it was. A sheet that gives its safe button the keyboard
/// is not sent Space, which would press that button.
pub(in crate::editor) fn holds_the_keys_and_closes_on_escape(
    h: &mut Harness<'static, LumapApp>,
    title: &str,
) {
    let open = |h: &Harness<'static, LumapApp>| h.query_all_by_label(title).count() > 0;
    assert!(open(h), "{title} is open");
    // Something Delete would take, were it heard.
    if let Some(id) = h
        .state()
        .editor
        .project
        .surfaces
        .first()
        .map(|s| s.id.clone())
    {
        h.state_mut().editor.selection = Selection::Surface { id, mask: None };
    }
    settle(h);
    assert!(open(h), "{title} is open");
    let before = h.state().editor.project.clone();
    let recording = h.state().editor.status.clone();
    for key in [Key::Delete, Key::Space, Key::B, Key::M, Key::R] {
        if key == Key::Space && h.ctx.memory(|m| m.focused().is_some()) {
            continue;
        }
        h.key_press(key);
        settle(h);
    }
    assert!(open(h), "{title} stays open");
    assert_eq!(h.state().editor.project, before, "behind {title}");
    assert_eq!(h.state().editor.status, recording, "behind {title}");
    assert_eq!(h.state().editor.cues.current, None, "behind {title}");

    h.key_press(Key::Escape);
    settle(h);
    assert!(!open(h), "Escape closes {title}");
    assert_eq!(h.state().editor.project, before);
    assert!(h.state().editor.escape_armed.is_none());
    assert!(!h.state().panels.home, "the show is still open");
}

/// A show someone sent, which asks what it may call on this computer.
const SENT: &str = r#"
schema_version = 2
name = "sent"

[[smart_home.targets]]
id = "hook"
name = "Lamp"
url = "http://127.0.0.1:9/hook?key=QUERY-SECRET"
is_home_assistant = false

[[rules]]
id = "ring"
name = "Ring"
enabled = true
run_during_show = true
cooldown_seconds = 0.0
trigger = { kind = "notification", topic = "*" }
actions = [{ kind = "call_webhook", target_id = "hook", service = "", payload_json = "{}" }]
"#;

#[test]
fn what_this_computer_may_do_holds_the_keys_and_escape_asks_later() {
    use crate::editor::panels::steps::smart_home_calls::TITLE;
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("sent.lumap.toml");
    std::fs::write(&show, SENT).unwrap();
    let editor = Editor::open_in(
        &show,
        lumap_sources::live_input::camera::backend(),
        Some(dir.path().join("computer")),
    )
    .unwrap();
    let mut h = harness(editor);
    holds_the_keys_and_closes_on_escape(&mut h, TITLE);
    assert_eq!(
        h.state().editor.show_calls()[0].say,
        lumap_session::state::private_here::Say::Unanswered,
        "Escape is Ask me later: it allowed nothing"
    );
}

#[test]
fn a_show_started_from_elsewhere_puts_a_sheet_away_and_keeps_its_keys() {
    // A phone, OSC or a timer starts the show while a sheet is open: a live show draws no sheet,
    // so one left open would hold Escape and the keys with nothing on the screen to close.
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.newer_file = Some(crate::editor::panels::newer_file::Ask {
        lost: "a part".into(),
    });
    crate::editor::panels::steps::game_kit::film_kit::open_export(&h.ctx);
    settle(&mut h);
    assert!(h.state().sheet_open(&h.ctx));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.state().panels.newer_file.is_none());
    assert!(!h.state().sheet_open(&h.ctx));

    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout, "the wall goes dark");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().editor.escape_armed.is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode, "Escape twice still leaves");
    assert!(!h.state().sheet_open(&h.ctx), "and no sheet comes back");
}

#[test]
fn escape_closes_a_dialog_over_a_sheet_first_and_then_the_sheet() {
    use crate::editor::panels::versions::{MENU_ITEM, TITLE};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    menu(&mut h, "Menu", MENU_ITEM);
    settle(&mut h);
    assert!(h.query_by_label(TITLE).is_some());
    assert!(h.state().sheet_open(&h.ctx));
    // The palette, opened over it by the lab or a phone, has the keys first.
    h.state_mut().panels.palette.open = true;
    settle(&mut h);
    assert!(!h.state().sheet_open(&h.ctx));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.palette.open, "the top one closes");
    assert!(h.query_by_label(TITLE).is_some(), "and only that one");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label(TITLE).is_none());
}

#[test]
fn c_keeps_the_look_as_a_cue_in_perform_and_nowhere_else() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.cues.clear();
    let cues = |h: &Harness<'static, LumapApp>| h.state().editor.project.cues.len();
    // Not where the status bar does not offer it.
    h.state_mut().panels.workspace = Workspace::Design;
    settle(&mut h);
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(cues(&h), 0);

    cue_list(&mut h);
    assert!(h.query_by_label("Keep look").is_some(), "the hint");
    h.state_mut().panels.cue_name = "opening".into();
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(cues(&h), 1);
    assert_eq!(h.state().editor.project.cues[0].name, "opening");
    assert_eq!(h.state().editor.project.cues[0].fade_seconds, 2.0);
    assert!(h.state().panels.cue_name.is_empty(), "as the button does");
    // One step of Undo takes it back.
    h.state_mut().editor.undo();
    assert_eq!(cues(&h), 0);

    // Held down it keeps one look, not one for every repeat.
    super::live_safety_tests::hold_key(&mut h, Key::C, 10);
    assert_eq!(cues(&h), 1);
    h.state_mut().editor.undo();

    // In a text box it is a letter.
    let field = h.get_by_role_and_label(Role::TextInput, "Cue name");
    field.focus();
    settle(&mut h);
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(cues(&h), 0);

    // Behind a dialog and in a live show it is nobody's key.
    h.state_mut().panels.help = true;
    settle(&mut h);
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(cues(&h), 0);
    h.state_mut().panels.help = false;
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    h.key_press(Key::C);
    settle(&mut h);
    assert_eq!(cues(&h), 0);
}
