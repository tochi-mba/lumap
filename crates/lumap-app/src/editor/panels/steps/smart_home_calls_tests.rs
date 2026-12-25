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

const GARDEN: &str = "http://192.0.2.7:8080/video";

/// A show someone sent whose camera content is at an address, on cameras of its own.
fn open_camera(dir: &Path) -> Editor {
    let show = dir.join("camera.lumap.toml");
    let text = format!(
        "schema_version = 2\nname = \"sent\"\n\n[[sources]]\nid = \"Garden\"\nkind = \"camera\"\n\
         device = \"{GARDEN}\"\n"
    );
    std::fs::write(&show, text).unwrap();
    let cameras =
        lumap_sources::live_input::camera::FakeCamera::solid(GARDEN, 8, 8, [200, 0, 0, 255]);
    Editor::open_in(
        &show,
        std::sync::Arc::new(cameras),
        Some(dir.join("computer")),
    )
    .unwrap()
}

fn drawing(
    editor: Editor,
    mut draw: impl FnMut(&mut egui::Ui, &mut Editor) + 'static,
) -> (Card, Lab) {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1400.0))
        .build_ui_state(
            move |ui, editor: &mut Editor| {
                if themed(ui) {
                    draw(ui, editor);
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

#[test]
fn the_window_asks_about_a_camera_at_an_address_and_keeps_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(open_camera(dir.path()));
    assert!(h.query_by_label(TITLE).is_some());
    h.get_by_label_contains("Open the camera Garden").click();
    h.run_steps(3);
    let book = || ThisComputer::load(&dir.path().join("computer")).0;
    assert!(book().addresses.is_empty(), "a tick alone keeps nothing");
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::Unanswered));
    h.get_by_label(SAVE).click();
    h.run_steps(3);
    assert!(h.query_by_label(TITLE).is_none());
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::Yes));
    assert_eq!(book().addresses.len(), 1);
}

#[test]
fn the_lab_is_refused_on_a_camera_s_address_and_a_person_changes_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, lab) = drawing(open_camera(dir.path()), section);
    let say = |h: &Card| h.state().camera_say(GARDEN).unwrap();
    assert!(pressed(&mut h, &lab, &format!("Allow {GARDEN}")));
    assert_eq!(say(&h), Say::Unanswered);
    h.get_by_label(&format!("Allow {GARDEN}")).click();
    h.run_steps(3);
    assert_eq!(say(&h), Say::Yes);
    assert!(pressed(&mut h, &lab, &format!("Stop allowing {GARDEN}")));
    assert_eq!(say(&h), Say::Yes);
    h.get_by_label(&format!("Stop allowing {GARDEN}")).click();
    h.run_steps(3);
    assert_eq!(say(&h), Say::No);
}

#[test]
fn a_camera_that_waits_says_so_where_it_is_shown_and_opens_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = open_camera(dir.path());
    editor.ask_here_later();
    let (mut h, lab) = drawing(editor, |ui, editor| {
        camera_notice(ui, editor, GARDEN, "Garden");
    });
    assert!(h.query_by_label("Waiting for you").is_some());
    assert!(h.query_by_label_contains(GARDEN).is_some());
    h.get_by_label("Answer now: Garden").click();
    h.run_steps(3);
    assert_eq!(h.state().here_questions().addresses.len(), 1);

    // Live, nothing is asked and nothing is sent.
    h.state_mut().show_mode = true;
    h.run_steps(3);
    assert!(h.query_by_label("Answer now: Garden").is_none());
    assert!(h.query_by_label_contains("asks after the show").is_some());
    h.state_mut().show_mode = false;

    // Told no, it says that and how to change it. The lab cannot.
    let asked = h.state().asked_camera(GARDEN).unwrap();
    assert!(h.state_mut().refuse_address(&asked));
    h.run_steps(3);
    assert!(h.query_by_label("Not allowed").is_some());
    assert!(pressed(&mut h, &lab, "Allow: Garden"));
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::No));
    h.get_by_label("Allow: Garden").click();
    h.run_steps(3);
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::Yes));
    assert!(h.query_by_label("Not allowed").is_none());
}

#[test]
fn an_address_the_lab_types_is_asked_about_and_a_person_s_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, lab) = drawing(open_camera(dir.path()), |ui, editor| {
        if ui.button("Save camera").clicked() {
            let device = GARDEN.to_string();
            camera_typed(ui.ctx(), editor, &CameraKind::Device { device });
        }
    });
    pressed(&mut h, &lab, "Save camera");
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::Unanswered));
    h.get_by_label("Save camera").click();
    h.run_steps(3);
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::Yes));
}

#[test]
fn answers_that_cannot_be_written_close_the_window_and_say_how_long_they_count() {
    let dir = tempfile::tempdir().unwrap();
    let editor = open_camera(dir.path());
    let folder = dir.path().join("computer");
    std::fs::create_dir_all(&folder).unwrap();
    let lock = folder.join(lumap_session::this_computer::LOCK_FILE);
    let held = lumap_session::folders::hold_lock(&lock).unwrap();
    let mut h = harness(editor);
    h.get_by_label_contains("Open the camera Garden").click();
    h.run_steps(3);
    h.get_by_label(SAVE).click();
    h.run_steps(3);
    assert!(h.query_by_label(TITLE).is_none(), "it stays open for ever");
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::Yes));
    let said = &h.state().status;
    assert!(said.contains("until you close this show"), "{said}");
    drop(held);
}

/// A phone's hands on this computer, moved by a stand-in for the system's pointer.
fn moved_by_a_phone(editor: &mut Editor) {
    use lumap_sources::live_input::input_inject::{
        InputInjector as _, OsInputInjector, PointerInjectOp,
    };
    let desk = lumap_sources::live_input::web_page::FakeDesktop::default();
    editor.input_injector = OsInputInjector::with_helper(desk.starter());
    let _ = editor
        .input_injector
        .inject_pointer(PointerInjectOp::MoveDelta { dx: 1, dy: 1 });
}

#[test]
fn a_phone_that_has_the_pointer_allows_nothing_and_can_still_say_no() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _lab) = drawing(open_camera(dir.path()), |ui, editor| {
        crate::editor::web_page_ui::say_whose_hands(ui.ctx(), editor);
        section(ui, editor);
        camera_notice(ui, editor, GARDEN, "Garden");
    });
    let asked = h.state().asked_camera(GARDEN).unwrap();
    assert!(h.state_mut().refuse_address(&asked));
    moved_by_a_phone(h.state_mut());
    h.run_steps(2);
    for allow in [format!("Allow {GARDEN}"), "Allow: Garden".to_string()] {
        h.state_mut().status.clear();
        h.get_by_label(&allow).click();
        h.run_steps(3);
        assert_eq!(h.state().camera_say(GARDEN), Some(Say::No), "{allow}");
        assert_eq!(h.state().status, PHONE_HANDS, "{allow}");
    }
    // An address it types is no yes either.
    let typed = CameraKind::Device {
        device: "http://192.0.2.8/video".into(),
    };
    let ctx = h.ctx.clone();
    camera_typed(&ctx, h.state_mut(), &typed);
    assert_eq!(
        h.state().camera_say("http://192.0.2.8/video"),
        Some(Say::Unanswered)
    );
    // Taking a yes back is safe from anywhere.
    assert!(h.state_mut().allow_address(&asked));
    h.run_steps(2);
    h.get_by_label(&format!("Stop allowing {GARDEN}")).click();
    h.run_steps(3);
    assert_eq!(h.state().camera_say(GARDEN), Some(Say::No));
}
