use super::*;
use crate::editor::lab::plugin;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_session::this_computer::ThisComputer;
use std::path::Path;

/// A show someone sent: a token, and a rule that calls a webhook.
const SENT: &str = r#"
schema_version = 2
name = "sent"

[[smart_home.targets]]
id = "ha"
name = "Home"
url = "http://homeassistant.local:8123"
bearer_token = "SECRET-TOKEN"
is_home_assistant = true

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

const ADDRESS: &str = "http://homeassistant.local:8123";
const HOOK: &str = "http://127.0.0.1:9/hook";

fn open(dir: &Path) -> Editor {
    let show = dir.join("sent.lumap.toml");
    std::fs::write(&show, SENT).unwrap();
    Editor::open_in(
        &show,
        lumap_sources::live_input::camera::backend(),
        Some(dir.join("computer")),
    )
    .unwrap()
}

/// Puts lumap's fonts and colours on in the first frame, which draws nothing: text drawn before
/// they are there has no letters.
fn themed(ui: &egui::Ui) -> bool {
    let first = ui.ctx().cumulative_frame_nr() == 0;
    if first {
        theme::apply(ui.ctx());
        ui.ctx().request_repaint();
    }
    !first
}

fn harness(editor: Editor) -> Harness<'static, Editor> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(640.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut Editor| {
                if themed(ui) {
                    ask(ui.ctx(), editor, false);
                }
            },
            editor,
        );
    h.run_steps(3);
    h
}

#[test]
fn one_window_with_every_box_off_keeps_all_the_answers_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(open(dir.path()));
    assert!(h.query_by_label(TITLE).is_some());
    assert!(h.query_by_label_contains("SECRET").is_none());
    let hook = format!("Send a message to Lamp. For Ring ({HOOK})");
    h.get_by_label(&hook).click();
    h.run_steps(3);
    let book = || ThisComputer::load(&dir.path().join("computer")).0;
    let answers = |book: ThisComputer| {
        let mut shows = book.shows.into_values();
        shows.any(|s| !s.calls.is_empty() || !s.refused.is_empty())
    };
    assert!(!answers(book()), "a tick alone keeps nothing");
    h.get_by_label(SAVE).click();
    h.run_steps(3);
    assert!(h.query_by_label(TITLE).is_none(), "everything is answered");
    assert!(book().tokens.is_empty(), "the token was left unticked");
    assert_eq!(h.state().show_calls()[0].say, Say::Yes);
    assert!(h.state().here_questions().is_empty());
}

#[test]
fn a_rule_that_waits_says_so_on_its_card_and_opens_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = open(dir.path());
    editor.ask_here_later();
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1400.0))
        .build_ui_state(
            |ui, editor: &mut Editor| {
                if !themed(ui) {
                    return;
                }
                let rule = editor.project.rules[0].clone();
                if rule_notice(ui, editor, &rule) {
                    editor.ask_here_now();
                }
            },
            editor,
        );
    h.run_steps(3);
    assert!(h.query_by_label("Waiting for you").is_some());
    assert!(h.state().here_questions().is_empty());
    h.get_by_label("Answer now: Ring").click();
    h.run_steps(3);
    assert_eq!(h.state().here_questions().calls.len(), 1);
    h.state_mut().show_mode = true;
    h.run_steps(3);
    assert!(h.query_by_label("Answer now: Ring").is_none());
    assert!(h.query_by_label_contains("asks after the show").is_some());
}

#[test]
fn nothing_is_asked_over_a_live_show_and_later_means_later() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = open(dir.path());
    editor.show_mode = true;
    let mut h = harness(editor);
    assert!(h.query_by_label(TITLE).is_none());
    h.state_mut().show_mode = false;
    h.run_steps(3);
    assert!(h.query_by_label(TITLE).is_some());
    h.get_by_label(LATER).click();
    h.run_steps(3);
    assert!(h.query_by_label(TITLE).is_none());
    assert_eq!(h.state().show_calls()[0].say, Say::Unanswered);
}

#[test]
fn the_card_keeps_a_pasted_token_here_and_takes_a_yes_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = open(dir.path());
    let call = editor.show_calls()[0].clone();
    assert!(editor.allow_call(&call));
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1400.0))
        .build_ui_state(
            |ui, editor: &mut Editor| {
                if themed(ui) {
                    super::super::controllers_smart_home::smart_home_card(ui, editor);
                }
            },
            editor,
        );
    h.run_steps(3);
    h.get_by_label("Access token ha").focus();
    h.run_steps(2);
    h.get_by_label("Access token ha").type_text("PASTED");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let book = || ThisComputer::load(&dir.path().join("computer")).0;
    assert_eq!(book().token(ADDRESS), Some("PASTED"));
    assert!(!h.state().project.to_toml().unwrap().contains("PASTED"));
    h.get_by_label("Forget token ha").click();
    h.run_steps(3);
    assert!(book().tokens.is_empty());
    h.get_by_label(&format!("Stop allowing {HOOK}")).click();
    h.run_steps(3);
    assert_eq!(h.state().show_calls()[0].say, Say::No);
}

type Card = Harness<'static, Editor>;
type Lab = std::sync::Arc<std::sync::Mutex<plugin::Shared>>;

/// The card, with the lab's hand in it.
fn card_with_the_lab(editor: Editor) -> (Card, Lab) {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1400.0))
        .build_ui_state(
            |ui, editor: &mut Editor| {
                if themed(ui) {
                    super::super::controllers_smart_home::smart_home_card(ui, editor);
                }
            },
            editor,
        );
    let lab = Lab::default();
    h.ctx
        .add_plugin(plugin::LabPlugin::new(std::sync::Arc::clone(&lab)));
    h.run_steps(3);
    (h, lab)
}

/// The lab sends `frames`, one a frame. True when a control refused it.
fn sent(h: &mut Card, lab: &Lab, frames: Vec<Vec<egui::Event>>) -> bool {
    let steps = frames.len() + 3;
    lab.lock().unwrap().queue.extend(frames);
    h.run_steps(steps);
    plugin::was_refused(&h.ctx)
}

/// The lab clicks the first control called `label`, as its own click does. True when refused.
fn pressed(h: &mut Card, lab: &Lab, label: &str) -> bool {
    let node = plugin::find(&lab.lock().unwrap().tree, label, 0)
        .unwrap()
        .node_id;
    sent(h, lab, plugin::accesskit_click(node.unwrap()))
}

#[test]
fn the_lab_is_refused_on_allow_test_connection_and_the_token() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, lab) = card_with_the_lab(open(dir.path()));
    assert!(pressed(&mut h, &lab, &format!("Allow {HOOK}")));
    assert_eq!(h.state().show_calls()[0].say, Say::Unanswered);

    assert!(pressed(&mut h, &lab, "Test connection"));
    assert!(
        h.query_by_label("Testing...").is_none(),
        "nothing was called"
    );
    assert!(h.query_by_label("Failed").is_none());

    let at = h.get_by_label("Access token ha").rect().center();
    let mut typed = plugin::click(at);
    typed.push(vec![egui::Event::Text("LABS".into())]);
    typed.extend(plugin::key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(sent(&mut h, &lab, typed));
    let book = || ThisComputer::load(&dir.path().join("computer")).0;
    assert!(book().tokens.is_empty());

    // A person's own click on the first of them answers.
    h.get_by_label(&format!("Allow {HOOK}")).click();
    h.run_steps(3);
    assert_eq!(h.state().show_calls()[0].say, Say::Yes);
}
