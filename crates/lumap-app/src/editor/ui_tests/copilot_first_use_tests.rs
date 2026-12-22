//! The Co-Pilot drawer for somebody new to it: no key yet, a key Anthropic refuses, no
//! internet, a follow-up question, and the day's limit. Every answer comes through the real
//! runtime and Messages API client; only the network is scripted.

use super::*;
use crate::editor::panels::assistant::KEYS_URL;
use lumap_session::assistant::NativeSidecar;
use lumap_session::assistant_anthropic::{sse_script, AnthropicClient, SseTransport};
use lumap_session::assistant_chat::{NO_KEY, OFFLINE, WRONG_KEY};
use lumap_session::assistant_loop::ModelClient;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DAY: u64 = 20_000;

type Replies = Arc<Mutex<VecDeque<Result<String, String>>>>;
type Bodies = Arc<Mutex<Vec<serde_json::Value>>>;

struct Scripted {
    replies: Replies,
    bodies: Bodies,
}

impl SseTransport for Scripted {
    fn post_stream(
        &mut self,
        body: &str,
        _beta: Option<&str>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        self.bodies
            .lock()
            .unwrap()
            .push(serde_json::from_str(body).unwrap());
        let reply = self.replies.lock().unwrap().pop_front();
        for line in reply.expect("a reply for every request")?.lines() {
            on_line(line);
        }
        Ok(())
    }
}

/// The editor with the drawer open, a key (or none), and Claude answering with `replies`.
fn drawer(key: bool, replies: Vec<Result<String, String>>) -> (Harness<'static, LumapApp>, Bodies) {
    let mut h = harness(Editor::new(demo_project(), None));
    let replies: Replies = Arc::new(Mutex::new(replies.into()));
    let bodies = Bodies::default();
    let kept = Arc::clone(&bodies);
    {
        let app = h.state_mut();
        app.editor.companion.tell.claude_key_override = Some(key);
        app.live.assistant.set_day_clock(Arc::new(|| Some(DAY)));
        app.live
            .assistant
            .set_sidecar(Box::new(NativeSidecar::new(Box::new(move |_| {
                Ok(Box::new(AnthropicClient::new(Scripted {
                    replies: Arc::clone(&replies),
                    bodies: Arc::clone(&kept),
                })) as Box<dyn ModelClient + Send>)
            }))));
    }
    settle(&mut h);
    menu(&mut h, "Menu", "Lumap Co-Pilot");
    (h, bodies)
}

/// Runs frames until the question asked last has ended.
fn finish(h: &mut Harness<'static, LumapApp>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while h.state().live.assistant.running {
        assert!(Instant::now() < deadline, "the run never ended");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    settle(h);
}

fn ask(h: &mut Harness<'static, LumapApp>, question: &str) {
    let field = h.get_by_label("Ask Claude");
    field.click();
    field.type_text(question);
    settle(h);
    click(h, "Ask");
    finish(h);
}

fn answer(text: &str) -> Result<String, String> {
    Ok(sse_script(text, &[], 100, 20))
}

#[test]
fn without_a_key_the_drawer_says_the_three_steps_and_what_it_costs() {
    let (mut h, _) = drawer(false, Vec::new());
    assert!(h
        .query_by_label("The Co-Pilot needs a Claude key")
        .is_some());
    assert!(h
        .query_by_label("Claude today: $0.00 of $5.00. One question costs at most $1.00.")
        .is_some());
    h.get_by_label("Get a Claude key").click();
    h.step();
    let opened = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::OpenUrl(to) => Some(to.url.clone()),
            _ => None,
        });
    assert_eq!(opened.as_deref(), Some(KEYS_URL));
    click(&mut h, "Open Settings");
    assert!(h.state().panels.settings_open);
    assert!(h.query_by_label("Claude key").is_some());
}

#[test]
fn asking_with_no_key_says_so_and_offers_settings() {
    let (mut h, _) = drawer(false, Vec::new());
    // What the real client says when neither Settings nor the environment has a key.
    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(NativeSidecar::new(Box::new(|_| {
            Err("No Claude API key configured: add your Claude key in Settings or set ANTHROPIC_API_KEY.".into())
        }))));
    ask(&mut h, "Dim the logo");
    assert!(h.query_by_label(NO_KEY).is_some());
    assert!(h.query_by_label("Try again").is_some());
    click(&mut h, "Open Settings");
    assert!(h.state().panels.settings_open);
}

#[test]
fn a_refused_key_and_no_internet_are_said_in_words_and_try_again_asks_again() {
    let refused =
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
    let offline = "could not reach the Claude API: curl: (6) Could not resolve host";
    let (mut h, bodies) = drawer(
        true,
        vec![
            Ok(refused.into()),
            Err(offline.into()),
            answer("The logo is lit."),
        ],
    );
    assert!(h
        .query_by_label("The Co-Pilot needs a Claude key")
        .is_none());
    ask(&mut h, "Is the logo lit?");
    assert!(h.query_by_label(WRONG_KEY).is_some());
    assert!(h.query_by_label("Open Settings").is_some());

    click(&mut h, "Try again");
    finish(&mut h);
    assert!(h.query_by_label(OFFLINE).is_some());
    assert!(h.query_by_label("Open Settings").is_none());

    click(&mut h, "Try again");
    finish(&mut h);
    assert_eq!(
        h.state().live.assistant.last_summary.as_deref(),
        Some("The logo is lit.")
    );
    assert!(h.query_by_label("Try again").is_none());
    let bodies = bodies.lock().unwrap();
    assert_eq!(bodies.len(), 3);
    for body in bodies.iter() {
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["content"][0]["text"], "Is the logo lit?");
    }
}

#[test]
fn a_follow_up_remembers_and_new_chat_forgets() {
    let (mut h, bodies) = drawer(true, vec![answer("It is blue now."), answer("Darker.")]);
    ask(&mut h, "Make the logo blue");
    assert!(h.state().live.assistant.prompt.is_empty());
    ask(&mut h, "A bit darker");
    assert!(h.query_by_label("You asked: Make the logo blue").is_some());
    assert!(h.query_by_label("It is blue now.").is_some());
    assert!(h.query_by_label("You asked: A bit darker").is_some());
    {
        let bodies = bodies.lock().unwrap();
        let messages = bodies[1]["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0]["content"][0]["text"], "Make the logo blue");
        assert_eq!(messages[1]["content"][0]["text"], "It is blue now.");
    }
    click(&mut h, "New chat");
    assert!(h.query_by_label("You asked: Make the logo blue").is_none());
    assert!(h.query_by_label("You asked: A bit darker").is_none());
    assert!(h.state().live.assistant.nothing_asked_yet());
}

#[test]
fn the_days_limit_stops_the_co_pilot_with_words() {
    let (mut h, bodies) = drawer(true, Vec::new());
    h.state_mut().live.assistant.today_cost_usd = 5.0;
    settle(&mut h);
    assert!(h
        .query_by_label("Claude today: $5.00 of $5.00. One question costs at most $1.00.")
        .is_some());
    ask(&mut h, "Dim the logo");
    assert!(bodies.lock().unwrap().is_empty(), "nothing was sent");
    assert!(h
        .query_by_label(
            "The Co-Pilot has reached its limit for today ($5.00). Raise it in Settings, \
             under Companion / AI, or go on tomorrow."
        )
        .is_some());
    assert!(h.query_by_label("Open Settings").is_some());
}
