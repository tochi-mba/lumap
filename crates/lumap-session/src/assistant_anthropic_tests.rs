//! The Messages API client against canned SSE streams: no network.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::assistant_loop::{AgentLoop, Effort, FakeToolExecutor, PromptMode};
use std::sync::{Arc, Mutex};

#[test]
fn sse_stream_assembles_text_thinking_and_tool_calls() {
    let stream = sse_script(
        "Dimming the logo.",
        &[(
            "toolu_1",
            "lumap_command",
            json!({"command": {"cmd": "toggle_blackout"}}),
        )],
        900,
        42,
    );
    let seen = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&seen);
    let mut asm = SseAssembler::with_delta(Box::new(move |t| sink.lock().unwrap().push_str(t)));
    for line in stream.lines() {
        asm.feed_line(line);
    }
    let turn = asm.finish().unwrap();
    assert_eq!(turn.text, "Dimming the logo.");
    assert_eq!(
        *seen.lock().unwrap(),
        "Dimming the logo.",
        "text streamed as deltas"
    );
    assert_eq!(turn.stop_reason, StopReason::ToolUse);
    assert_eq!((turn.input_tokens, turn.output_tokens), (900, 42));
    assert_eq!(turn.tool_calls.len(), 1);
    assert_eq!(turn.tool_calls[0].id, "toolu_1");
    assert_eq!(
        turn.tool_calls[0].input["command"]["cmd"],
        "toggle_blackout"
    );
    assert_eq!(turn.raw_content[0]["type"], "thinking");
    assert_eq!(turn.raw_content[0]["signature"], "sig-0");
    assert_eq!(turn.raw_content.len(), 3);
}

#[test]
fn errors_truncation_and_bad_tool_json_are_reported() {
    let mut asm = SseAssembler::default();
    asm.feed_line(
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
    );
    assert_eq!(
        asm.finish().unwrap_err(),
        "authentication_error: invalid x-api-key"
    );

    let mut asm = SseAssembler::default();
    asm.feed_line(r#"data: {"type":"message_start","message":{"usage":{"input_tokens":3}}}"#);
    assert!(asm.finish().unwrap_err().contains("ended before"));

    let mut asm = SseAssembler::default();
    for l in [
        r#"data: {"type":"message_start","message":{"usage":{"input_tokens":3,"output_tokens":1}}}"#,
        r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"lumap_query","input":{}}}"#,
        r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"query\": {\"qu"}}"#,
        r#"data: {"type":"content_block_stop","index":0}"#,
        r#"data: {"type":"message_delta","delta":{"stop_reason":"max_tokens"},"usage":{"output_tokens":9}}"#,
        r#"data: {"type":"message_stop"}"#,
    ] {
        asm.feed_line(l);
    }
    let turn = asm.finish().unwrap();
    assert_eq!(turn.stop_reason, StopReason::MaxTokens);
    assert!(turn.tool_calls[0].input.get(INVALID_INPUT_KEY).is_some());
}

#[test]
fn request_threads_tool_results_and_sets_current_model_options() {
    let config = LoopConfig {
        effort: Effort::XHigh,
        ..LoopConfig::default()
    };
    assert_eq!(config.model, "claude-opus-5-6");
    let turn = ModelTurn {
        text: "Looking".into(),
        tool_calls: vec![ToolCall {
            id: "a".into(),
            name: "lumap_query".into(),
            input: json!({"query": {"query": "state"}}),
        }],
        raw_content: vec![json!({"type": "thinking", "thinking": "", "signature": "s"})],
        ..ModelTurn::default()
    };
    let messages = vec![
        TurnMessage::user("Hi"),
        TurnMessage::assistant(&turn),
        TurnMessage::tool_result("a", "{}".into(), false, Vec::new()),
        TurnMessage::tool_result("b", "denied".into(), true, Vec::new()),
    ];
    let tools = vec![json!({"name": "lumap_query", "input_schema": {"type": "object"}})];
    let body = build_request("sys", &config, &messages, &tools);
    assert_eq!(body["model"], "claude-opus-5-6");
    assert_eq!(body["stream"], true);
    assert_eq!(body["thinking"]["type"], "adaptive");
    assert_eq!(body["output_config"]["effort"], "xhigh");
    assert_eq!(body["fallbacks"], "default");
    assert!(body.get("temperature").is_none());
    assert_eq!(body["tools"][0]["eager_input_streaming"], true);
    assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
    let msgs = body["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 3, "both tool results share one user message");
    assert_eq!(
        msgs[1]["content"][0]["signature"], "s",
        "thinking echoed unchanged"
    );
    assert_eq!(msgs[2]["content"][0]["tool_use_id"], "a");
    assert_eq!(msgs[2]["content"][1]["is_error"], true);

    let older = LoopConfig {
        model: "claude-haiku-4-5".into(),
        ..LoopConfig::default()
    };
    let body = build_request("sys", &older, &messages, &[]);
    assert!(body.get("thinking").is_none() && body.get("fallbacks").is_none());
    assert!(body.get("tools").is_none());
}

#[test]
fn curl_gets_the_key_on_stdin_never_on_the_command_line() {
    let t = CurlTransport::new("sk-test-123");
    assert!(t.args().iter().all(|a| !a.contains("sk-test")));
    let cfg = t.config(r#"{"a":"q\"uote"}"#, Some(FALLBACK_BETA));
    assert!(cfg.contains("header = \"x-api-key: sk-test-123\""));
    assert!(cfg.contains(r#"data-binary = "{\"a\":\"q\\\"uote\"}""#));
    assert!(cfg.contains(&format!("anthropic-version: {API_VERSION}")));
    assert!(cfg.contains("anthropic-beta: server-side-fallback-2026-07-01"));
    assert!(!format!("{t:?}").contains("sk-test"));
    assert_eq!(
        redact("bad key sk-test-123", "sk-test-123"),
        "bad key <redacted>"
    );
}

#[test]
fn agent_loop_runs_over_the_streaming_client() {
    let transport = FakeTransport::new(vec![
        sse_script(
            "Checking.",
            &[(
                "c1",
                "lumap_command",
                json!({"command": {"cmd": "toggle_blackout"}}),
            )],
            100,
            10,
        ),
        sse_script("Done.", &[], 100, 10),
    ]);
    let mut client = AnthropicClient::new(transport);
    let streamed = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&streamed);
    client.on_delta(move |t| sink.lock().unwrap().push_str(t));
    let mut exec = FakeToolExecutor::default();
    let out = AgentLoop::new(LoopConfig::default()).run(
        "Blackout please",
        PromptMode::Chat,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    assert_eq!(out.final_text, "Done.");
    assert_eq!(exec.executed.len(), 1);
    assert_eq!(*streamed.lock().unwrap(), "Checking.Done.");
    let (first, beta) = &client.transport.bodies[0];
    assert_eq!(beta.as_deref(), Some(FALLBACK_BETA));
    let first: Value = serde_json::from_str(first).unwrap();
    let names: Vec<&str> = first["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"save_note"));
    assert!(client.transport.streams.is_empty());
}

#[test]
fn cached_input_is_billed_at_the_models_cache_price_and_guide_prices_match() {
    use crate::assistant_loop::estimate_cost_usd_detailed;
    // Guide: 5,000 in + 200 out = $0.0006 on Haiku 5.5, $0.024 on Opus 5.5.
    let haiku = estimate_cost_usd_detailed("claude-haiku-5-5", 5_000, 0, 0, 200);
    assert!((haiku - 0.0006).abs() < 1e-9, "haiku={haiku}");
    let opus = estimate_cost_usd_detailed("claude-opus-5-5", 5_000, 0, 0, 200);
    assert!((opus - 0.024).abs() < 1e-9, "opus={opus}");

    // Cache read tokens in SSE must NOT be folded into full-price input_tokens.
    let stream = [
        r"event: message_start",
        r#"data: {"type":"message_start","message":{"id":"m1","usage":{"input_tokens":1000,"cache_creation_input_tokens":2000,"cache_read_input_tokens":100000,"output_tokens":1}}}"#,
        r"event: content_block_start",
        r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        r"event: content_block_delta",
        r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#,
        r"event: content_block_stop",
        r#"data: {"type":"content_block_stop","index":0}"#,
        r"event: message_delta",
        r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":100}}"#,
        r"event: message_stop",
        r#"data: {"type":"message_stop"}"#,
    ]
    .join("\n");
    let mut asm = SseAssembler::default();
    for line in stream.lines() {
        asm.feed_line(line);
    }
    let turn = asm.finish().unwrap();
    assert_eq!(turn.input_tokens, 1_000);
    assert_eq!(turn.cache_creation_input_tokens, 2_000);
    assert_eq!(turn.cache_read_input_tokens, 100_000);
    assert_eq!(turn.output_tokens, 100);
    let cost = estimate_cost_usd_detailed(
        "claude-haiku-5-5",
        turn.input_tokens,
        turn.cache_creation_input_tokens,
        turn.cache_read_input_tokens,
        turn.output_tokens,
    );
    // The full prompt is 103,000 tokens, so cache reads use the $0.05 long-prompt tier.
    // (1000*0.50 + 2000*0.625 + 100000*0.05 + 100*2.50) / 1_000_000 = $0.007.
    assert!((cost - 0.007).abs() < 1e-9, "cost={cost}");
}

#[test]
fn resolve_api_key_prefers_stored_key_and_test_transport_works() {
    assert_eq!(
        resolve_api_key(Some("  sk-stored-1  ")).unwrap(),
        "sk-stored-1"
    );
    let mut fake = FakeTransport::new(vec![sse_script("OK", &[], 10, 2)]);
    test_api_key_with_transport(&mut fake).unwrap();
    assert_eq!(fake.bodies.len(), 1);
    let req: Value = serde_json::from_str(&fake.bodies[0].0).unwrap();
    assert_eq!(req["model"], COMPANION_MODEL);
    assert_eq!(req["max_tokens"], 16);
}

#[test]
fn fallbacks_cover_the_current_models_newest_first() {
    assert_eq!(
        FALLBACK_MODELS,
        [
            "fable-5-2",
            "opus-5-6",
            "sonnet-5-6",
            "fable-5-1",
            "opus-5-5",
            "sonnet-5-5",
            "opus-5"
        ]
    );
    for model in [
        "claude-fable-5-2",
        "claude-opus-5-6",
        "claude-sonnet-5-6",
        "claude-opus-5-5",
    ] {
        assert!(supports_fallbacks(model), "{model}");
    }
    assert!(supports_fallbacks(DEFAULT_MODEL));
    // Haiku has no server-side fallback, and older models do not take the parameter.
    for model in ["claude-haiku-5-5", "claude-sonnet-5", "claude-opus-4-8"] {
        assert!(!supports_fallbacks(model), "{model}");
    }
}
