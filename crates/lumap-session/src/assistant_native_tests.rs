//! Stop ends the Claude request in flight, through the real path (the editor's
//! `AssistantState`, the in-process runtime, the Messages API client, a fake transport that
//! holds its answer open like a slow one), and what that turn was billed is still counted.

use super::*;
use crate::assistant::AssistantState;
use crate::assistant_anthropic::{
    AnthropicClient, FakeTransport, SseTransport, FAKE_HOLD_UNTIL_STOPPED, STOPPED,
};
use crate::assistant_loop::estimate_cost_usd;
use crate::settings::AssistantSettings;
use crate::Editor;
use lumap_core::project::demo_project;
use serde_json::json;
use std::time::{Duration, Instant};

const PARTIAL: &str = "Here is the start of a long answer about the stage";

/// An answer that starts (100 000 tokens in, some text out) and then waits for Stop.
fn held_stream() -> String {
    let events = [
        json!({"type": "message_start", "message": {"id": "msg_slow", "usage": {"input_tokens": 100_000, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": PARTIAL}}),
    ];
    let mut lines: Vec<String> = events.iter().map(|v| format!("data: {v}")).collect();
    lines.push(FAKE_HOLD_UNTIL_STOPPED.into());
    lines.push(format!(
        "data: {}",
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 9_000}})
    ));
    lines.push(format!("data: {}", json!({"type": "message_stop"})));
    lines.join("\n")
}

fn held_factory(ended: Arc<AtomicBool>) -> ClientFactory {
    let mut stream = Some(held_stream());
    Box::new(move |events: Sender<AssistantEvent>| {
        let mut transport = FakeTransport::new(stream.take().into_iter().collect());
        transport.ended_by_stop = Arc::clone(&ended);
        let mut client = AnthropicClient::new(transport);
        client.on_delta(move |t| {
            let _ = events.send(AssistantEvent::Delta {
                text: t.to_string(),
            });
        });
        Ok(Box::new(client) as Box<dyn ModelClient + Send>)
    })
}

fn wait_for(s: &mut AssistantState, mut until: impl FnMut(&AssistantState) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        s.tick();
        if until(s) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn stop_ends_the_request_in_flight_and_counts_what_it_cost() {
    let ended = Arc::new(AtomicBool::new(false));
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(held_factory(Arc::clone(
        &ended,
    )))));
    s.set_day_clock(Arc::new(|| Some(20_000)));
    let settings = AssistantSettings {
        enabled: true,
        max_budget_usd: 5.0,
        ..AssistantSettings::default()
    };
    let editor = Editor::new(demo_project(), None);
    s.start_run(&editor, &settings, "Tell me about the stage.".into());
    wait_for(&mut s, |a| a.streaming.contains("long answer"));
    assert!(s.running);
    assert!(s.today_cost_usd.abs() < f64::EPSILON, "nothing counted yet");

    s.stop();
    assert!(!s.running);
    assert_eq!(s.last_error.as_deref(), Some(STOPPED));
    // The request itself ends (the transport saw the stop), and its cost arrives after.
    wait_for(&mut s, |a| a.today_cost_usd > 0.0);
    assert!(
        ended.load(Ordering::Relaxed),
        "the request was ended by Stop"
    );
    let output = (PARTIAL.len().div_ceil(4)) as u64;
    let expected = estimate_cost_usd(&settings.model, 100_000, output);
    assert!(
        (s.today_cost_usd - expected).abs() < 1e-9,
        "{} vs {expected}",
        s.today_cost_usd
    );
    // Counted once: later ticks add nothing.
    for _ in 0..20 {
        s.tick();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!((s.today_cost_usd - expected).abs() < 1e-9);
}

#[test]
fn a_request_stopped_before_it_started_costs_nothing() {
    let mut transport = FakeTransport::new(vec![held_stream()]);
    let cancel = Arc::new(AtomicBool::new(true));
    transport.set_cancel(Arc::clone(&cancel));
    let mut client = AnthropicClient::new(transport);
    let err = client
        .step(
            "system",
            &LoopConfig::default(),
            &[TurnMessage::user("hi")],
            &[],
        )
        .unwrap_err();
    assert_eq!(err, STOPPED);
    assert!(client.take_spent().is_none());
    assert!(client.transport.bodies.is_empty(), "nothing was sent");
}

#[test]
fn a_hang_names_the_co_pilot_while_claude_holds_its_answer() {
    let mut s = AssistantState::default();
    let ended = Arc::new(AtomicBool::new(false));
    s.set_sidecar(Box::new(NativeSidecar::new(held_factory(ended))));
    let settings = AssistantSettings {
        enabled: true,
        max_budget_usd: 5.0,
        ..AssistantSettings::default()
    };
    let editor = Editor::new(demo_project(), None);
    s.start_run(&editor, &settings, "Tell me about the stage.".into());
    wait_for(&mut s, |a| a.streaming.contains("long answer"));
    let line = flight::threads_line(&flight::threads(Instant::now()));
    assert!(line.contains("Co-Pilot: talking to Claude ("), "{line}");
    s.stop();
}
