//! The Co-Pilot's chat through the real path: the editor's `AssistantState`, the in-process
//! runtime, the Messages API client and a scripted transport that keeps every request body.

use super::*;
use crate::assistant::{AssistantEvent, FakeSidecar, NativeSidecar};
use crate::assistant_anthropic::{sse_script, AnthropicClient, SseTransport};
use crate::assistant_loop::{ModelClient, CUT_SHORT};
use lumap_core::project::demo_project;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Replies = Arc<Mutex<VecDeque<Result<String, String>>>>;
type Bodies = Arc<Mutex<Vec<Value>>>;

/// Answers each request with the next reply, whichever run it belongs to.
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

fn copilot(replies: Vec<Result<String, String>>) -> (AssistantState, Bodies) {
    let replies: Replies = Arc::new(Mutex::new(replies.into()));
    let bodies = Bodies::default();
    let kept = Arc::clone(&bodies);
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(Box::new(move |_| {
        Ok(Box::new(AnthropicClient::new(Scripted {
            replies: Arc::clone(&replies),
            bodies: Arc::clone(&kept),
        })) as Box<dyn ModelClient + Send>)
    }))));
    s.set_day_clock(Arc::new(|| Some(20_000)));
    s.today_day = 20_000;
    (s, bodies)
}

fn wait(s: &mut AssistantState) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while s.running {
        s.tick();
        assert!(Instant::now() < deadline, "the run never ended");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn answer(text: &str) -> Result<String, String> {
    Ok(sse_script(text, &[], 100, 20))
}

/// The texts of request `i`'s messages, each with its role.
fn sent(bodies: &Bodies, i: usize) -> Vec<(String, String)> {
    bodies.lock().unwrap()[i]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["role"].as_str().unwrap().to_string(),
                m["content"][0]["text"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn said(role: &str, text: &str) -> (String, String) {
    (role.to_string(), text.to_string())
}

#[test]
fn a_follow_up_is_sent_with_what_came_before_until_new_chat() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let (mut s, bodies) = copilot(vec![
        answer("I made the logo blue."),
        answer("Darker now."),
        answer("Hello."),
    ]);
    s.start_run(&editor, &settings, "Make the logo blue".into());
    wait(&mut s);
    s.start_run(&editor, &settings, "A bit darker".into());
    wait(&mut s);
    assert_eq!(
        sent(&bodies, 1),
        [
            said("user", "Make the logo blue"),
            said("assistant", "I made the logo blue."),
            said("user", "A bit darker"),
        ]
    );
    assert_eq!(s.chat.earlier().count(), 1);
    assert_eq!(s.chat.asked(), Some("A bit darker"));

    s.new_chat();
    assert!(s.nothing_asked_yet());
    s.start_run(&editor, &settings, "Hi".into());
    wait(&mut s);
    assert_eq!(sent(&bodies, 2), [said("user", "Hi")]);
}

#[test]
fn a_long_chat_sends_only_its_newest_part() {
    let mut chat = Chat::default();
    for i in 0..CHAT_MAX + 3 {
        chat.begin(&format!("question {i}"), false, None);
        chat.answered(&"\u{e9}".repeat(CLIP_CHARS * 2));
    }
    chat.begin("the newest", false, None);
    assert_eq!(chat.earlier().count(), CHAT_MAX);
    let history = chat.history();
    let chars: usize = history.iter().map(|m| m.content.chars().count()).sum();
    assert!(chars <= SEND_CHARS, "{chars}");
    // Two whole exchanges fit, the newest last, and the first message is a person's.
    assert_eq!(history.len(), 4);
    assert_eq!(history[0].role, "user");
    assert_eq!(history[2].content, format!("question {}", CHAT_MAX + 2));
}

#[test]
fn a_failed_question_says_why_in_words_and_can_be_asked_again() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let refused =
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
    let (mut s, bodies) = copilot(vec![Ok(refused.into()), answer("Yes.")]);
    s.start_run(&editor, &settings, "Is the logo lit?".into());
    wait(&mut s);
    let raw = s.last_error.clone().unwrap();
    assert_eq!(raw, "authentication_error: invalid x-api-key");
    let told = trouble(&raw);
    assert_eq!(told.says, WRONG_KEY);
    assert!(told.in_settings);
    // The phone is told the same words, never the raw line.
    let phone = s.phone_snapshot(&settings, false, false);
    assert_eq!(phone["last_error"], WRONG_KEY);

    assert!(s.can_try_again());
    s.try_again(&editor, &settings);
    wait(&mut s);
    assert_eq!(s.last_summary.as_deref(), Some("Yes."));
    assert_eq!(sent(&bodies, 1), [said("user", "Is the logo lit?")]);
    assert!(!s.can_try_again());
}

#[test]
fn every_kind_of_failure_has_plain_words() {
    for (raw, says, in_settings) in [
        (
            "No Claude API key configured: add your Claude key in Settings or set ANTHROPIC_API_KEY.",
            NO_KEY,
            true,
        ),
        (
            "could not reach the Claude API: curl: (6) Could not resolve host: api.anthropic.com",
            OFFLINE,
            false,
        ),
        ("cannot run curl: No such file or directory", NO_CURL, false),
        ("overloaded_error: Overloaded", BUSY, false),
        ("rate_limit_error: This would exceed your limit", TOO_FAST, false),
        (
            "invalid_request_error: Your credit balance is too low to access the Anthropic API.",
            NO_MONEY,
            false,
        ),
        ("The person denied it.", "The person denied it.", false),
    ] {
        let told = trouble(raw);
        assert_eq!(told.says, says, "{raw}");
        assert_eq!(told.in_settings, in_settings, "{raw}");
    }
}

#[test]
fn an_answer_cut_off_at_its_longest_is_not_done_and_go_on_continues_it() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let whole = sse_script("First, the left wall", &[], 100, 20);
    let cut = whole.replace("end_turn", "max_tokens");
    assert_ne!(cut, whole);
    let (mut s, bodies) = copilot(vec![Ok(cut), answer("and then the right one.")]);
    s.start_run(&editor, &settings, "Explain the room".into());
    wait(&mut s);
    assert_eq!(s.last_summary, None);
    assert_eq!(s.last_error.as_deref(), Some(CUT_SHORT));
    s.start_run(&editor, &settings, "go on".into());
    wait(&mut s);
    assert_eq!(
        sent(&bodies, 1)[1],
        said("assistant", "First, the left wall")
    );
}

#[test]
fn the_day_limit_stops_a_run_with_words_and_caps_the_one_before_it() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings {
        copilot_day_limit_usd: 2.0,
        max_budget_usd: 1.0,
        ..AssistantSettings::default()
    };
    let (mut s, bodies) = copilot(vec![answer("Fine.")]);
    s.today_cost_usd = 2.0;
    s.start_run(&editor, &settings, "How is the room?".into());
    assert!(!s.running);
    assert!(bodies.lock().unwrap().is_empty(), "nothing was sent");
    let told = trouble(s.last_error.as_deref().unwrap());
    assert!(told.says.contains("$2.00") && told.in_settings, "{told:?}");

    // Twenty cents left: the run may spend those, not the whole run budget. On the default
    // model ($20 a million out) that is 10 000 tokens at most.
    s.today_cost_usd = 1.8;
    s.try_again(&editor, &settings);
    wait(&mut s);
    let max_tokens = bodies.lock().unwrap()[0]["max_tokens"].as_u64().unwrap();
    assert!(max_tokens <= 10_000, "{max_tokens}");
}

#[test]
fn a_limit_that_makes_no_sense_stops_the_co_pilot_and_never_frees_it() {
    let s = AssistantState::default();
    let left = |limit: f64| {
        s.copilot_left_today(&AssistantSettings {
            copilot_day_limit_usd: limit,
            ..AssistantSettings::default()
        })
    };
    for limit in [-5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(left(limit).abs() < 1e-12, "{limit}");
    }
    assert!((left(2.0) - 2.0).abs() < 1e-12);
    assert!(left(0.0).is_infinite(), "zero is the choice of no limit");
}

#[test]
fn trying_a_companions_hand_over_again_stays_under_the_companions_limit() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings {
        companion_day_limit_usd: 0.25,
        copilot_day_limit_usd: 5.0,
        max_budget_usd: 1.0,
        ..AssistantSettings::default()
    };
    let (mut s, bodies) = copilot(vec![
        Err("could not reach the Claude API: no route".into()),
        answer("Lined up."),
    ]);
    s.start_hand_over_run(&editor, &settings, "line up the logo")
        .unwrap();
    wait(&mut s);
    assert!(s.can_try_again());
    s.try_again(&editor, &settings);
    wait(&mut s);
    assert_eq!(s.last_summary.as_deref(), Some("Lined up."));
    // 25 cents at $20 a million out is 12 500 tokens at most; the run budget would pay for more.
    let max_tokens = bodies.lock().unwrap()[1]["max_tokens"].as_u64().unwrap();
    assert!(max_tokens <= 12_500, "{max_tokens}");
}

#[test]
fn only_a_few_questions_wait() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::ApprovalNeeded {
            id: "a1".into(),
            action: "lumap_command".into(),
            summary: "Step 1".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        }],
        Vec::new(),
        Vec::new(),
    )));
    for i in 0..QUEUE_MAX + 2 {
        s.start_run(&editor, &settings, format!("question {i}"));
    }
    assert_eq!(s.queued_prompts.len(), QUEUE_MAX);
    assert_eq!(s.steps.last().unwrap().1, QUEUE_FULL);
}
