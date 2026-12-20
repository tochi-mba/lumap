//! The lab waits for a person, never for itself: a scan of its own that cannot go on, the caret
//! its typing leaves and a dialog its click opens hold nothing up, and a person who has gone
//! holds nothing up for long. What it does, it does by the rules of every other way in.

#![allow(clippy::unwrap_used)]

use super::{app, cue_list, harness};
use crate::editor::lab::plugin;
use crate::editor::scan::Kind;
use crate::editor::{Editor, LumapApp};
use eframe::egui::accesskit::Role;
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_control::lab::{LabRequest, Reply, UiEvent};
use lumap_core::command::Actor;
use lumap_core::cues::ShowCountdown;
use lumap_core::project::demo_project;
use lumap_session::lab::guard::ADVICE_WAIT;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

type Ui = Harness<'static, LumapApp>;

/// The editor with the demo show, its lab listening and nobody at the mouse.
fn lab(editor: Editor) -> Ui {
    let mut h = harness(editor);
    assert!(ask(&mut h, LabRequest::State).is_some());
    h
}

/// Asks the lab, gives the editor a few frames, and returns the answer, or `None` while the
/// request is held up.
fn ask(h: &mut Ui, request: LabRequest) -> Option<Reply> {
    let answer = h.state_mut().lab.submit(request);
    h.run_steps(8);
    answer.try_recv().ok()
}

/// The answer to one action, or `None` while it is held up.
fn act(h: &mut Ui, action: Value) -> Option<Value> {
    let action = serde_json::from_value(action).unwrap();
    match ask(h, LabRequest::Act(vec![action]))? {
        Reply::Json(v) => Some(v["results"][0].clone()),
        other => panic!("an action answered {other:?}"),
    }
}

fn state(h: &mut Ui) -> Value {
    match ask(h, LabRequest::State) {
        Some(Reply::Json(v)) => v,
        other => panic!("the state answered {other:?}"),
    }
}

/// Whether an ordinary edit goes through now.
fn lets_an_edit_through(h: &mut Ui, master: f64) -> bool {
    let edit = json!({"do": "param", "address": "/show/master", "value": master});
    act(h, edit).is_some_and(|done| done["ok"] == true)
}

/// What the lab knows of the person, changed.
fn person<R>(h: &Ui, f: impl FnOnce(&mut plugin::Shared) -> R) -> R {
    let shared = h.state().lab.plugin_handle();
    let mut shared = shared.lock().unwrap();
    f(&mut shared)
}

fn ago(seconds: u64) -> Option<Instant> {
    Instant::now().checked_sub(Duration::from_secs(seconds))
}

/// A scan that waits because the camera sees nothing of the projector.
fn blind_scan(app: &mut LumapApp, of_the_lab: bool, now: Instant) {
    app.start_scan(Kind::Full, Some("left"), now).unwrap();
    app.live.lab_scan = of_the_lab;
    app.scan.as_mut().unwrap().set_blind_for_test();
}

#[test]
fn a_blind_scan_of_the_lab_holds_nothing_up_and_can_be_stopped() {
    let mut h = lab(Editor::new(demo_project(), None));
    blind_scan(h.state_mut(), true, Instant::now());
    person(&h, |p| p.person_at = Some(Instant::now()));
    assert!(lets_an_edit_through(&mut h, 0.5));
    let waiting = state(&mut h);
    assert_eq!(waiting["scan_running"], true, "{waiting}");
    assert!(
        waiting["scan"].as_str().unwrap().contains("Adjust"),
        "{waiting}"
    );
    assert!(
        h.state().panels.scan_sheet,
        "a person at the screen can answer it too"
    );

    let stopped = act(&mut h, json!({"do": "scan_control", "verb": "cancel"})).unwrap();
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(state(&mut h)["scan_running"], false);
    assert!(h.state().editor.scan_pattern.is_none());
    let late = act(&mut h, json!({"do": "scan_control", "verb": "retry"})).unwrap();
    assert_eq!(late["ok"], false, "no scan waits any more: {late}");
}

#[test]
fn a_persons_paused_scan_holds_up_edits_but_not_its_answer() {
    let mut h = lab(Editor::new(demo_project(), None));
    blind_scan(h.state_mut(), false, Instant::now());
    person(&h, |p| p.person_at = Some(Instant::now()));
    assert!(!lets_an_edit_through(&mut h, 0.5));
    // The buttons of its own sheet, and the action for them.
    let wheel = UiEvent::Scroll {
        x: 700.0,
        y: 450.0,
        dy: -20.0,
    };
    assert!(ask(&mut h, LabRequest::UiInput(wheel)).is_some());
    let retried = act(&mut h, json!({"do": "scan_control", "verb": "retry"})).unwrap();
    assert_eq!(retried["ok"], true, "{retried}");
    assert!(
        h.state().live.lab_scan,
        "whoever answers it has it from here on"
    );
}

#[test]
fn with_no_answer_the_labs_scan_lets_the_wall_go() {
    let mut app = app(Editor::new(demo_project(), None));
    let start = Instant::now();
    let at = |s: u64| start + Duration::from_secs(s);
    blind_scan(&mut app, true, start);
    app.tick_scan(start);
    let told = app.scan_outcome().unwrap().unwrap();
    assert_eq!(told["ok"], false);
    assert!(told["next"].as_str().unwrap().contains("retry"), "{told}");

    let wait = ADVICE_WAIT.as_secs();
    app.tick_scan(at(wait - 1));
    assert!(app.scan_running());
    // Somebody at the editor is putting the camera right.
    app.lab.plugin_handle().lock().unwrap().person_at = Some(at(60));
    app.tick_scan(at(wait + 1));
    assert!(app.scan_running());
    app.tick_scan(at(60 + wait + 1));
    assert!(!app.scan_running());
    app.tick_scan(at(60 + wait + 2));
    assert!(app.scan_outcome().unwrap().is_err());
    assert!(app.editor.scan_pattern.is_none());
    assert!(!app.panels.scan_sheet, "nobody is there to close it");
}

#[test]
fn a_waiting_scan_never_lights_a_live_show() {
    let mut app = app(Editor::new(demo_project(), None));
    let now = Instant::now();
    blind_scan(&mut app, true, now);
    let white = lumap_sources::Frame::solid(4, 4, [255; 4]);
    app.editor.scan_pattern = Some(("left".into(), std::sync::Arc::new(white)));
    app.editor.enter_show_mode();
    app.tick_scan(now);
    assert!(!app.scan_running());
    assert!(app.editor.scan_pattern.is_none());
}

#[test]
fn a_caret_is_typing_only_while_a_person_types() {
    let mut h = lab(Editor::new(demo_project(), None));
    cue_list(&mut h);
    let field = |h: &Ui| h.get_by_role_and_label(Role::TextInput, "Cue name").rect();
    h.get_by_role_and_label(Role::TextInput, "Cue name")
        .scroll_to_me();
    h.run_steps(20);
    let field = field(&h).center();
    person(&h, |p| {
        p.person_at = ago(60);
        p.pressed_at = ago(60);
    });
    let into = UiEvent::ClickAt {
        x: field.x,
        y: field.y,
    };
    assert!(ask(&mut h, LabRequest::UiInput(into)).is_some());
    let text = UiEvent::Type {
        label: None,
        text: "Intro".into(),
    };
    assert!(ask(&mut h, LabRequest::UiInput(text)).is_some());
    assert_eq!(h.state().panels.cue_name, "Intro");
    assert!(
        person(&h, |p| p.wants_keyboard),
        "its caret is in the field"
    );
    // Even with a hand on the mouse.
    person(&h, |p| p.person_at = Some(Instant::now()));
    assert!(lets_an_edit_through(&mut h, 0.5));

    // A person goes on writing there.
    h.key_press(Key::A);
    h.run_steps(3);
    assert!(!lets_an_edit_through(&mut h, 0.6));
    // Ten seconds after their last key only the caret is left.
    person(&h, |p| {
        p.person_at = ago(11);
        p.pressed_at = ago(11);
        p.lab_at = None;
    });
    assert!(person(&h, |p| p.wants_keyboard));
    assert!(lets_an_edit_through(&mut h, 0.7));
}

/// Asks the lab and gives the editor up to 40 frames to answer.
fn ask_patiently(h: &mut Ui, request: LabRequest) -> Reply {
    let answer = h.state_mut().lab.submit(request);
    for _ in 0..40 {
        h.run_steps(1);
        if let Ok(reply) = answer.try_recv() {
            return reply;
        }
    }
    panic!("the lab gave no answer in 40 frames");
}

#[test]
fn typing_at_a_caption_reaches_the_field_it_names_or_says_there_is_none() {
    let mut h = lab(Editor::new(demo_project(), None));
    cue_list(&mut h);
    h.get_by_role_and_label(Role::TextInput, "Cue name")
        .scroll_to_me();
    h.run_steps(20);
    person(&h, |p| {
        p.person_at = ago(60);
        p.pressed_at = ago(60);
    });
    assert!(matches!(
        ask_patiently(&mut h, LabRequest::UiTree),
        Reply::Json(_)
    ));
    // The field has no words of its own: it is named after the caption beside it.
    let tree = person(&h, |p| p.tree.clone());
    assert!(
        tree.iter()
            .any(|w| w.role == "TextInput" && w.label == "Cue name"),
        "the field takes its caption's words"
    );
    let words = |w: &plugin::Widget| w.label == "New cue" || w.value.as_deref() == Some("New cue");
    assert!(tree.iter().any(words), "the heading is on screen");

    // Words on screen with no field beside them: an error that says so, and nothing typed.
    let nowhere = UiEvent::Type {
        label: Some("New cue".into()),
        text: "Lost".into(),
    };
    match ask_patiently(&mut h, LabRequest::UiInput(nowhere)) {
        Reply::Error(404, why) => assert!(
            why.contains("No editable text field") && why.contains("New cue"),
            "{why}"
        ),
        other => panic!("typing at a heading answered {other:?}"),
    }
    assert_eq!(h.state().panels.cue_name, "");

    // By the caption's words the text goes into the field.
    let typed = UiEvent::Type {
        label: Some("Cue name".into()),
        text: "Intro".into(),
    };
    match ask_patiently(&mut h, LabRequest::UiInput(typed)) {
        Reply::Json(done) => assert_eq!(done["ok"], true, "{done}"),
        other => panic!("typing into the cue name answered {other:?}"),
    }
    assert_eq!(h.state().panels.cue_name, "Intro");
}

#[test]
fn a_dialog_the_lab_opened_is_its_own_until_a_person_takes_it_over() {
    let mut h = lab(Editor::new(demo_project(), None));
    person(&h, |p| {
        p.person_at = None;
        p.pressed_at = None;
        p.lab_at = Some(Instant::now());
    });
    h.state_mut().panels.settings_open = true;
    assert!(lets_an_edit_through(&mut h, 0.5));
    assert!(person(&h, |p| p.settings).unwrap().by_lab);

    // A person clicks in it: it is theirs.
    person(&h, |p| {
        p.person_at = Some(Instant::now());
        p.pressed_at = p.person_at;
    });
    assert!(!lets_an_edit_through(&mut h, 0.6));
    // They have been gone for minutes and it still stands open.
    person(&h, |p| {
        p.person_at = ago(130);
        p.pressed_at = ago(130);
        p.settings.as_mut().unwrap().at = ago(130).unwrap();
    });
    assert!(lets_an_edit_through(&mut h, 0.7));

    // One that a person opened holds the lab up from the start.
    h.state_mut().panels.settings_open = false;
    h.run_steps(2);
    person(&h, |p| {
        p.person_at = Some(Instant::now());
        p.pressed_at = p.person_at;
    });
    h.state_mut().panels.golive = true;
    assert!(!lets_an_edit_through(&mut h, 0.8));
    assert!(!person(&h, |p| p.golive).unwrap().by_lab);
}

#[test]
fn the_labs_go_keeps_the_go_guard_and_the_countdown() {
    let mut e = Editor::new(demo_project(), None);
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.edit(|p| {
        p.go_guard = 3.0;
        p.countdown = ShowCountdown {
            enabled: true,
            seconds: 60.0,
            message: "Soon".into(),
        };
    });
    let mut h = lab(e);
    let go = json!({"do": "go"});
    let first = act(&mut h, go.clone()).unwrap();
    assert_eq!(first["ok"], true, "{first}");
    assert!(
        first["result"]["counting_down"].as_f64().unwrap() > 50.0,
        "{first}"
    );
    assert!(h.state().editor.cues.current.is_none(), "it counts down");
    assert!(state(&mut h)["counting_down"].as_f64().unwrap() > 0.0);

    // A doubled GO is held back for the lab too, or it would skip the countdown.
    let now = h.state().editor.sources.time();
    h.state_mut().editor.last_go = Some(now);
    let doubled = act(&mut h, go).unwrap();
    assert_eq!(doubled["ok"], false, "{doubled}");
    assert!(
        doubled["error"].as_str().unwrap().contains("GO guard"),
        "{doubled}"
    );
    assert!(h.state().editor.countdown.is_some());

    // A command by its address does what it does for a controller.
    let stop = json!({"do": "param", "address": "/cue/stop", "value": true});
    assert_eq!(act(&mut h, stop).unwrap()["ok"], true);
    assert!(h.state().editor.countdown.is_none());
    let audit = h.state().editor.bus.recent_audit();
    assert_eq!(audit.back().unwrap().actor, Actor::Lab);
}
