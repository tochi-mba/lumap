use super::*;

#[test]
fn prompt_generated_from_skill_passes_sync_check_and_detects_drift() {
    let prompt = build_system_prompt(SKILL_MD, PromptMode::FixScan, "- Keep door dark");
    assert!(prompt.contains("Keep door dark"));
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
        ModelTurn {
            text: "Fitting surface".into(),
            tool_calls: vec![
                ToolCall {
                    id: "c1".into(),
                    name: "weftai".into(),
                    input: serde_json::json!({"cmd": "snap"}),
                },
                ToolCall {
                    id: "c2".into(),
                    name: "save_note".into(),
                    input: serde_json::json!({"note": "Curtain should stay closed"}),
                },
            ],
            input_tokens: 1_000,
            output_tokens: 100,
            stop_reason: StopReason::ToolUse,
        },
        ModelTurn {
            text: "All mapped cleanly.".into(),
            tool_calls: Vec::new(),
            input_tokens: 800,
            output_tokens: 60,
            stop_reason: StopReason::EndTurn,
        },
    ]);
    let mut exec = FakeToolExecutor::default();
    let cfg = LoopConfig {
        effort: Effort::XHigh,
        notes_file: Some(notes.clone()),
        ..Default::default()
    };
    assert_eq!(cfg.effort.thinking_budget_tokens(), 24_576);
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
}

#[test]
fn agent_loop_respects_approval_denial_and_read_only() {
    let mut client = FakeModelClient::new(vec![
        ModelTurn {
            text: "Try edit".into(),
            tool_calls: vec![ToolCall {
                id: "c1".into(),
                name: "weftai".into(),
                input: serde_json::json!({}),
            }],
            input_tokens: 500,
            output_tokens: 50,
            stop_reason: StopReason::ToolUse,
        },
        ModelTurn {
            text: "Stopped after denial.".into(),
            tool_calls: Vec::new(),
            input_tokens: 400,
            output_tokens: 40,
            stop_reason: StopReason::EndTurn,
        },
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

    let mut client2 = FakeModelClient::new(vec![
        ModelTurn {
            text: "Try edit".into(),
            tool_calls: vec![ToolCall {
                id: "c2".into(),
                name: "weftai".into(),
                input: serde_json::json!({}),
            }],
            input_tokens: 200,
            output_tokens: 20,
            stop_reason: StopReason::ToolUse,
        },
        ModelTurn {
            text: "Denied cleanly.".into(),
            tool_calls: Vec::new(),
            input_tokens: 200,
            output_tokens: 20,
            stop_reason: StopReason::EndTurn,
        },
    ]);
    let mut exec2 = FakeToolExecutor::default();
    let _ = AgentLoop::new(LoopConfig::default()).run(
        "Edit wall",
        PromptMode::Chat,
        &mut client2,
        &mut exec2,
        |_, _, _| false,
    );
    assert!(exec2.executed.is_empty());
}

#[test]
fn agent_loop_stops_when_budget_cap_is_exceeded() {
    let mut client = FakeModelClient::new(vec![ModelTurn {
        text: "Too pricey".into(),
        tool_calls: Vec::new(),
        input_tokens: 1_000_000,
        output_tokens: 50_000,
        stop_reason: StopReason::EndTurn,
    }]);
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
}

#[test]
fn agent_loop_gates_image_attachments_on_allow_photos() {
    let make_turns = || {
        vec![
            ModelTurn {
                text: "Take a photo".into(),
                tool_calls: vec![ToolCall {
                    id: "p1".into(),
                    name: "snap_photo".into(),
                    input: serde_json::json!({}),
                }],
                input_tokens: 200,
                output_tokens: 20,
                stop_reason: StopReason::ToolUse,
            },
            ModelTurn {
                text: "Done".into(),
                tool_calls: Vec::new(),
                input_tokens: 200,
                output_tokens: 20,
                stop_reason: StopReason::EndTurn,
            },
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
