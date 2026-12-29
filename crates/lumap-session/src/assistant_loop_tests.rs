use super::*;

fn call(id: &str, name: &str, input: Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: name.into(),
        input,
    }
}

fn tool_turn(text: &str, calls: Vec<ToolCall>, input: u64, output: u64) -> ModelTurn {
    ModelTurn {
        text: text.into(),
        tool_calls: calls,
        input_tokens: input,
        output_tokens: output,
        stop_reason: StopReason::ToolUse,
        raw_content: Vec::new(),
        ..ModelTurn::default()
    }
}

fn end_turn(text: &str, input: u64, output: u64) -> ModelTurn {
    ModelTurn {
        text: text.into(),
        input_tokens: input,
        output_tokens: output,
        ..ModelTurn::default()
    }
}

#[test]
fn prompt_generated_from_skill_passes_sync_check_and_detects_drift() {
    let prompt = build_system_prompt(SKILL_MD, PromptMode::FixScan);
    assert!(prompt.contains(super::super::assistant_notes::SYSTEM_SENTENCE));
    assert!(prompt.contains("Lumap Co-Pilot"));
    assert!(!prompt.contains("weftai"));
    check_prompt_sync(SKILL_MD, &prompt).unwrap();

    let mutated_skill = format!("{SKILL_MD}\n# Extra edited rule\n");
    let err = check_prompt_sync(&mutated_skill, &prompt).unwrap_err();
    assert!(err.iter().any(|e| e.contains("digest drift")));
}

#[test]
fn agent_loop_executes_tools_approves_edits_and_persists_notes() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("demo.lumap.toml");
    let notes = super::super::assistant_tools::notes_path(Some(&show)).unwrap();

    let mut client = FakeModelClient::new(vec![
        tool_turn(
            "Fitting surface",
            vec![
                call(
                    "c1",
                    "lumap_command",
                    serde_json::json!({"command": {"cmd": "identify"}}),
                ),
                call(
                    "c2",
                    "save_note",
                    serde_json::json!({"note": "Curtain should stay closed"}),
                ),
            ],
            1_000,
            100,
        ),
        end_turn("All mapped cleanly.", 800, 60),
    ]);
    let mut exec = FakeToolExecutor::default();
    let cfg = LoopConfig {
        effort: Effort::XHigh,
        notes_file: Some(notes.clone()),
        notes_book: Some(dir.path().to_path_buf()),
        ..Default::default()
    };
    assert_eq!(cfg.effort.max_turns(), 32);
    let outcome = AgentLoop::new(cfg).run(
        "Fix the scan",
        PromptMode::FixScan,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    assert_eq!(outcome.final_text, "All mapped cleanly.");
    assert_eq!(exec.executed.len(), 1);
    assert!(!outcome.budget_exceeded);
    let saved = std::fs::read_to_string(&notes).unwrap();
    assert!(saved.contains("Curtain should stay closed"));
    // Each call is answered by a tool result carrying its id.
    let second = &client.requests[1].1;
    assert_eq!(second[1].role, "assistant");
    assert_eq!(second[1].tool_calls.len(), 2);
    assert_eq!(second[2].tool_use_id.as_deref(), Some("c1"));
    assert_eq!(second[3].tool_use_id.as_deref(), Some("c2"));
    assert!(client.tool_names.contains(&"save_note".to_string()));
}

#[path = "assistant_notes_tests.rs"]
mod notes_tests;

#[test]
fn agent_loop_respects_approval_denial_and_read_only() {
    let mut client = FakeModelClient::new(vec![
        tool_turn(
            "Try edit",
            vec![call("c1", "lumap_command", serde_json::json!({}))],
            500,
            50,
        ),
        end_turn("Stopped after denial.", 400, 40),
    ]);
    let mut exec = FakeToolExecutor::default();
    let outcome = AgentLoop::new(LoopConfig {
        read_only: true,
        ..Default::default()
    })
    .run(
        "Edit wall",
        PromptMode::Chat,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    assert!(exec.executed.is_empty());
    assert_eq!(outcome.final_text, "Stopped after denial.");
    let reply = &client.requests[1].1[2];
    assert!(reply.is_error && reply.content.contains("read-only"));

    let mut client2 = FakeModelClient::new(vec![
        tool_turn(
            "Try edit",
            vec![call("c2", "lumap_command", serde_json::json!({}))],
            200,
            20,
        ),
        end_turn("Denied cleanly.", 200, 20),
    ]);
    let mut exec2 = FakeToolExecutor::default();
    let out2 = AgentLoop::new(LoopConfig::default()).run(
        "Edit wall",
        PromptMode::Chat,
        &mut client2,
        &mut exec2,
        |_, _, _| false,
    );
    assert!(exec2.executed.is_empty());
    assert!(out2
        .events
        .iter()
        .any(|e| matches!(e, AssistantEvent::ApprovalNeeded { id, .. } if id == "c2")));
    assert!(client2.requests[1].1[2].content.contains("denied"));
}

#[test]
fn agent_loop_refuses_the_next_request_once_the_budget_is_spent() {
    let mut client = FakeModelClient::new(vec![
        tool_turn(
            "Looking first",
            vec![call(
                "q1",
                "lumap_query",
                serde_json::json!({"query": "summary"}),
            )],
            1_000_000,
            50_000,
        ),
        end_turn("Never asked for", 10, 10),
    ]);
    let mut exec = FakeToolExecutor::default();
    let outcome = AgentLoop::new(LoopConfig {
        max_budget_usd: 0.10,
        ..Default::default()
    })
    .run(
        "Help",
        PromptMode::Chat,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    assert!(outcome.budget_exceeded);
    assert!(outcome.total_cost_usd > 0.10);
    // Only the first request was sent: the second is refused before it costs anything.
    assert_eq!(client.requests.len(), 1);
    assert_eq!(outcome.turns, 1);
}

#[test]
fn an_answer_already_paid_for_is_shown_even_past_the_budget() {
    let mut client = FakeModelClient::new(vec![end_turn("Here is the answer.", 1_000_000, 50_000)]);
    let mut exec = FakeToolExecutor::default();
    let outcome = AgentLoop::new(LoopConfig {
        max_budget_usd: 0.10,
        ..Default::default()
    })
    .run(
        "Help",
        PromptMode::Companion,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    assert!(!outcome.budget_exceeded);
    assert_eq!(outcome.final_text, "Here is the answer.");
    assert!(outcome.total_cost_usd > 0.10, "the turn is still counted");
    assert!(matches!(
        outcome.events.last(),
        Some(AssistantEvent::Done { summary }) if summary == "Here is the answer."
    ));
    assert!(!outcome
        .events
        .iter()
        .any(|e| matches!(e, AssistantEvent::Error(_))));
}

#[test]
fn a_run_with_nothing_left_to_spend_sends_no_request() {
    let mut client = FakeModelClient::new(vec![end_turn("Never asked for", 10, 10)]);
    let outcome = AgentLoop::new(LoopConfig {
        max_budget_usd: 0.0,
        ..Default::default()
    })
    .run(
        "Help",
        PromptMode::Companion,
        &mut client,
        &mut FakeToolExecutor::default(),
        |_, _, _| true,
    );
    assert!(outcome.budget_exceeded);
    assert!(client.requests.is_empty());
    assert!(outcome.final_text.contains("today's Claude spending limit"));
}

#[test]
fn refusals_bad_tool_json_and_streamed_events() {
    let mut client = FakeModelClient::new(vec![
        tool_turn(
            "",
            vec![call(
                "c1",
                "lumap_command",
                serde_json::json!({ super::super::assistant_anthropic::INVALID_INPUT_KEY: "{\"cm" }),
            )],
            10,
            10,
        ),
        ModelTurn {
            stop_reason: StopReason::Refusal,
            ..ModelTurn::default()
        },
    ]);
    let mut exec = FakeToolExecutor::default();
    let mut seen = Vec::new();
    let out = AgentLoop::new(LoopConfig::default()).run_streaming(
        "x",
        PromptMode::Chat,
        &mut client,
        &mut exec,
        |_, _, _| true,
        &mut |ev| seen.push(ev.clone()),
    );
    assert!(exec.executed.is_empty(), "invalid input never runs");
    assert!(client.requests[1].1[2].content.starts_with("INVALID_JSON"));
    assert_eq!(out.final_text, "Claude declined this request.");
    assert_eq!(seen, out.events, "every event was streamed as it happened");
}

#[test]
fn prices_follow_current_models() {
    assert_eq!(price_per_million("claude-opus-5-5"), (4.0, 20.0));
    assert_eq!(price_per_million("claude-opus-5-6"), (4.0, 20.0));
    assert_eq!(price_per_million("claude-sonnet-5-6"), (2.0, 10.0));
    assert_eq!(price_per_million("claude-sonnet-4-6"), (3.0, 15.0));
    assert_eq!(price_per_million("claude-sonnet-5-5"), (2.0, 10.0));
    assert_eq!(price_per_million("claude-haiku-5-5"), (0.10, 0.50));
    assert_eq!(price_per_million("claude-haiku-4-5"), (1.0, 5.0));
    assert_eq!(price_per_million("claude-fable-5-2"), (8.0, 40.0));
    assert_eq!(price_per_million("claude-opus-4-8"), (5.0, 25.0));
    assert!((estimate_cost_usd("claude-opus-5-5", 1_000_000, 0) - 4.0).abs() < 1e-9);
}

#[test]
fn agent_loop_gates_image_attachments_on_allow_photos() {
    let make_turns = || {
        vec![
            tool_turn(
                "Take a photo",
                vec![call("p1", "snap_photo", serde_json::json!({}))],
                200,
                20,
            ),
            end_turn("Done", 200, 20),
        ]
    };

    let sample = ImageAttachment::from_png(&[137, 80, 78, 71, 13, 10, 26, 10], 64, 36);
    let mut exec_off = FakeToolExecutor {
        photo_attachment: Some(sample.clone()),
        ..Default::default()
    };
    let mut client_off = FakeModelClient::new(make_turns());
    let _ = AgentLoop::new(LoopConfig {
        allow_photos: false,
        ..Default::default()
    })
    .run(
        "Inspect room",
        PromptMode::FixScan,
        &mut client_off,
        &mut exec_off,
        |_, _, _| true,
    );
    let sent_when_off: usize = client_off.requests[1]
        .1
        .iter()
        .map(|m| m.attachments.len())
        .sum();
    assert_eq!(sent_when_off, 0);

    let mut exec_on = FakeToolExecutor {
        photo_attachment: Some(sample),
        ..Default::default()
    };
    let mut client_on = FakeModelClient::new(make_turns());
    let _ = AgentLoop::new(LoopConfig {
        allow_photos: true,
        ..Default::default()
    })
    .run(
        "Inspect room",
        PromptMode::FixScan,
        &mut client_on,
        &mut exec_on,
        |_, _, _| true,
    );
    let sent_when_on: usize = client_on.requests[1]
        .1
        .iter()
        .map(|m| m.attachments.len())
        .sum();
    assert_eq!(sent_when_on, 1);
}

#[test]
fn eval_suite_passes_offline_with_fake_client() {
    let suite = run_eval_suite();
    assert_eq!(suite.len(), 3);
    for (name, res) in suite {
        assert!(res.is_ok(), "eval case {name} failed: {res:?}");
    }
}

#[test]
fn max_tokens_cutoff_is_reported_as_error_not_done() {
    let mut client = FakeModelClient::new(vec![ModelTurn {
        text: "Partial answer".into(),
        stop_reason: StopReason::MaxTokens,
        input_tokens: 100,
        output_tokens: 64_000,
        ..ModelTurn::default()
    }]);
    let mut exec = FakeToolExecutor::default();
    let outcome = AgentLoop::new(LoopConfig::default()).run(
        "Write a long answer",
        PromptMode::Chat,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    assert!(outcome
        .events
        .iter()
        .any(|e| matches!(e, AssistantEvent::Error(msg) if msg.contains("stopped early"))));
    assert!(!outcome
        .events
        .iter()
        .any(|e| matches!(e, AssistantEvent::Done { .. })));
}

#[test]
fn query_results_are_fenced_as_tool_data() {
    let prompt = build_system_prompt(SKILL_MD, PromptMode::Chat);
    assert!(prompt.contains("<tool-data>"));
    let mut client = FakeModelClient::new(vec![
        tool_turn(
            "Checking show",
            vec![call(
                "q1",
                "lumap_query",
                serde_json::json!({"query": {"query": "summary"}}),
            )],
            50,
            20,
        ),
        end_turn("All good.", 50, 10),
    ]);
    let mut exec = FakeToolExecutor::default();
    let _ = AgentLoop::new(LoopConfig::default()).run(
        "Check",
        PromptMode::Chat,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    let reply = client.requests[1]
        .1
        .iter()
        .find(|m| m.tool_use_id.as_deref() == Some("q1"))
        .map(|m| m.content.as_str())
        .unwrap_or("");
    assert!(reply.contains("<tool-data>\n"));
    assert!(reply.contains("\n</tool-data>"));
}
