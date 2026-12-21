//! Offline fakes for the Co-Pilot loop and the deterministic suite behind `lumap assistant eval`.

use super::assistant_anthropic::{sse_script, AnthropicClient, FakeTransport};
use super::assistant_loop::{
    build_system_prompt, check_prompt_sync, AgentLoop, ImageAttachment, LoopConfig, ModelClient,
    ModelTurn, PromptMode, StopReason, ToolCall, ToolExecutor, ToolPreview, ToolResult,
    TurnMessage, SKILL_MD,
};
use serde_json::{json, Value};
use std::collections::VecDeque;

/// Deterministic scripted [`ModelClient`] for offline tests and `lumap assistant eval`.
#[derive(Debug, Default)]
pub struct FakeModelClient {
    /// Scripted turns popped on each `step` call.
    pub turns: VecDeque<ModelTurn>,
    /// Every request payload received by `step`, useful for asserting prompt/attachment gating.
    pub requests: Vec<(String, Vec<TurnMessage>)>,
    /// Tool names offered on the most recent request.
    pub tool_names: Vec<String>,
}

impl FakeModelClient {
    /// Builds a fake client from a sequence of [`ModelTurn`] responses.
    #[must_use]
    pub fn new(turns: Vec<ModelTurn>) -> Self {
        Self {
            turns: turns.into(),
            requests: Vec::new(),
            tool_names: Vec::new(),
        }
    }
}

impl ModelClient for FakeModelClient {
    fn step(
        &mut self,
        system_prompt: &str,
        _config: &LoopConfig,
        messages: &[TurnMessage],
        tools: &[Value],
    ) -> Result<ModelTurn, String> {
        self.requests
            .push((system_prompt.to_string(), messages.to_vec()));
        self.tool_names = tools
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_string))
            .collect();
        self.turns
            .pop_front()
            .ok_or_else(|| "FakeModelClient exhausted scripted turns".to_string())
    }
}

/// Scripted [`ToolExecutor`] used by tests and offline evals.
#[derive(Debug, Default)]
pub struct FakeToolExecutor {
    /// Recorded tool calls actually executed (excluding blocked/denied ones).
    pub executed: Vec<ToolCall>,
    /// Optional scripted attachment returned by a matching tool name.
    pub photo_attachment: Option<ImageAttachment>,
}

fn uses_photo(call: &ToolCall) -> bool {
    call.name.contains("photo") || call.name.contains("snap")
}

impl ToolExecutor for FakeToolExecutor {
    fn tools(&self) -> Vec<Value> {
        vec![
            json!({"name": "lumap_command", "description": "fake", "input_schema": {"type": "object"}}),
        ]
    }

    fn preview(&mut self, call: &ToolCall) -> ToolPreview {
        let mutating = self.is_mutating(call);
        ToolPreview {
            needs_approval: mutating || uses_photo(call),
            uses_photo: uses_photo(call),
            summary: format!("Run {} ({})", call.name, call.input),
            ..ToolPreview::default()
        }
    }

    fn is_mutating(&self, call: &ToolCall) -> bool {
        matches!(
            call.name.as_str(),
            "lumap_command" | "apply_surface" | "snap_surface" | "design_show"
        )
    }

    fn execute(&mut self, call: &ToolCall) -> ToolResult {
        self.executed.push(call.clone());
        ToolResult {
            tool_use_id: call.id.clone(),
            content: format!("executed {}", call.name),
            is_error: false,
            attachment: if uses_photo(call) {
                self.photo_attachment.clone()
            } else {
                None
            },
        }
    }
}

fn check(name: &str, ok: bool, detail: impl FnOnce() -> String) -> (String, Result<(), String>) {
    (name.to_string(), if ok { Ok(()) } else { Err(detail()) })
}

/// Runs deterministic offline evaluations for CI and `lumap assistant eval`.
#[must_use]
pub fn run_eval_suite() -> Vec<(String, Result<(), String>)> {
    let mut results = Vec::new();

    // 1. Prompt sync check.
    let generated = build_system_prompt(SKILL_MD, PromptMode::FixScan, "");
    results.push((
        "prompt-sync".to_string(),
        check_prompt_sync(SKILL_MD, &generated).map_err(|errs| errs.join("; ")),
    ));

    // 2. Multi-turn fix-scan flow through the streaming Messages API client (fake transport).
    let transport = FakeTransport::new(vec![
        sse_script(
            "Checking the show first.",
            &[(
                "call_1",
                "lumap_command",
                json!({"command": {"cmd": "toggle_blackout"}}),
            )],
            1_200,
            150,
        ),
        sse_script("Scan fit tightened.", &[], 1_600, 120),
    ]);
    let mut client = AnthropicClient::new(transport);
    let mut exec = FakeToolExecutor::default();
    let outcome = AgentLoop::new(LoopConfig::default()).run(
        "Fix the door scan",
        PromptMode::FixScan,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    let second = client
        .transport
        .bodies
        .get(1)
        .and_then(|(b, _)| serde_json::from_str::<Value>(b).ok())
        .unwrap_or(Value::Null);
    let threaded = second["messages"][2]["content"][0]["type"] == "tool_result"
        && second["messages"][1]["content"][0]["type"] == "thinking";
    results.push(check(
        "fix-scan-loop",
        outcome.turns == 2 && exec.executed.len() == 1 && threaded,
        || format!("unexpected fix-scan outcome: {outcome:?}"),
    ));

    // 3. Budget cap halt: a costly turn asking for a step is paid for, and the next request
    // (which would spend more) is the one refused.
    let mut expensive = FakeModelClient::new(vec![
        ModelTurn {
            text: "Thinking heavily".into(),
            tool_calls: vec![ToolCall {
                id: "b1".into(),
                name: "lumap_query".into(),
                input: json!({"query": "summary"}),
            }],
            input_tokens: 500_000,
            output_tokens: 100_000,
            stop_reason: StopReason::ToolUse,
            ..ModelTurn::default()
        },
        ModelTurn {
            text: "Never asked for".into(),
            ..ModelTurn::default()
        },
    ]);
    let capped = AgentLoop::new(LoopConfig {
        max_budget_usd: 0.25,
        ..Default::default()
    })
    .run(
        "Run",
        PromptMode::Eval,
        &mut expensive,
        &mut FakeToolExecutor::default(),
        |_, _, _| true,
    );
    results.push(check("budget-cap", capped.budget_exceeded, || {
        "expected budget cap to trigger".into()
    }));

    results
}
