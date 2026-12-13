//! Assistant agent loop, skill-derived prompt synthesis/sync check, cost cap, approvals,
//! image attachments, notes persistence, and offline fake-client evaluation (`assistant-agent-loop`).

use super::assistant::AssistantEvent;
use super::assistant_tools::append_note;
use std::collections::VecDeque;
use std::path::PathBuf;

/// Embedded canonical show-making skill used to generate and verify the assistant prompt.
pub const SKILL_MD: &str = include_str!("../../../.claude/skills/lumap-show/SKILL.md");

/// Header marker present in every prompt generated from [`SKILL_MD`].
pub const PROMPT_MARKER: &str = "<!-- generated from .claude/skills/lumap-show/SKILL.md -->";

/// Reasoning effort / detail level chosen in the UI or CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Effort {
    /// Fast concise checks (low thinking budget, up to 6 turns).
    Low,
    /// Balanced room mapping & editing workflow (up to 16 turns).
    #[default]
    High,
    /// Deep geometric fitting and multi-angle verification (up to 32 turns).
    XHigh,
}

impl Effort {
    /// Parses `"low"`, `"high"`, or `"xhigh"` (case-insensitive).
    pub fn parse_effort(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "high" => Ok(Self::High),
            "xhigh" | "x-high" => Ok(Self::XHigh),
            other => Err(format!(
                "unknown effort level {other:?}; expected low, high, or xhigh"
            )),
        }
    }

    /// Canonical lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
            Self::XHigh => "xhigh",
        }
    }

    /// Extended-thinking token budget sent to Anthropic's Messages API.
    #[must_use]
    pub const fn thinking_budget_tokens(self) -> u32 {
        match self {
            Self::Low => 1_024,
            Self::High => 8_192,
            Self::XHigh => 24_576,
        }
    }

    /// Maximum tool/assistant loop turns permitted for one run.
    #[must_use]
    pub const fn max_turns(self) -> usize {
        match self {
            Self::Low => 6,
            Self::High => 16,
            Self::XHigh => 32,
        }
    }
}

/// Prompt specialization mode for CLI and panel launches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptMode {
    /// Inspect scan metrics/troubles and tighten surface placement.
    #[default]
    FixScan,
    /// General interactive projection assistant session.
    Chat,
    /// Deterministic offline test harness mode.
    Eval,
}

impl PromptMode {
    /// Parses `"fix-scan"`, `"chat"`, or `"eval"`.
    pub fn parse_mode(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fix-scan" | "fix_scan" => Ok(Self::FixScan),
            "chat" => Ok(Self::Chat),
            "eval" => Ok(Self::Eval),
            other => Err(format!(
                "unknown prompt mode {other:?}; expected fix-scan, chat, or eval"
            )),
        }
    }

    /// Canonical mode slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FixScan => "fix-scan",
            Self::Chat => "chat",
            Self::Eval => "eval",
        }
    }
}

/// Runtime settings controlling model, effort, budget cap, photo consent, and show-mode safety.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopConfig {
    /// Claude model identifier (`"claude-sonnet-4-5"`, `"claude-opus-4-1"`, etc.).
    pub model: String,
    /// Reasoning detail level (`low` / `high` / `xhigh`).
    pub effort: Effort,
    /// Hard USD spending ceiling per run.
    pub max_budget_usd: f64,
    /// Whether room/camera PNG attachments may be transmitted to the model.
    pub allow_photos: bool,
    /// Live show lock preventing destructive/mutating tool execution.
    pub read_only: bool,
    /// Optional `<show>.assistant/notes.md` path (also inferred from project path when passed).
    pub notes_file: Option<PathBuf>,
}

impl Default for LoopConfig {
    fn default() -> Self {
        Self {
            model: "claude-sonnet-4-5".to_string(),
            effort: Effort::High,
            max_budget_usd: 0.50,
            allow_photos: false,
            read_only: false,
            notes_file: None,
        }
    }
}

/// Deterministic 64-bit FNV-1a digest of `bytes`, used by `prompts --check` to detect skill drift.
#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn extract_section(skill_md: &str, start_heading: &str, stop_marker: &str) -> String {
    let Some(start) = skill_md.find(start_heading) else {
        return String::new();
    };
    let tail = &skill_md[start..];
    let end = tail.find(stop_marker).unwrap_or(tail.len());
    tail[..end].trim().to_string()
}

/// Builds a compact system prompt directly from `.claude/skills/lumap-show/SKILL.md`.
#[must_use]
pub fn build_system_prompt(skill_md: &str, mode: PromptMode, notes: &str) -> String {
    let digest = fnv1a_64(skill_md.as_bytes());
    let checklist = extract_section(
        skill_md,
        "## Start here: the checklist",
        "**Talk to the lab through",
    );
    let mode_guidance = match mode {
        PromptMode::FixScan => {
            "Mode: fix-scan — diagnose coverage, contrast, blur/glare troubles, and surface fit."
        }
        PromptMode::Chat => {
            "Mode: chat — assist the user with room setup, looks, cues, and verification."
        }
        PromptMode::Eval => "Mode: eval — deterministic offline verification suite.",
    };
    let mut out = format!(
        "{PROMPT_MARKER}\n<!-- skill-digest: {digest:016x} -->\n\
         You are the lumap projection-mapping room assistant driving the weftai/lab tool.\n\
         {mode_guidance}\n\n{checklist}\n"
    );
    let trimmed_notes = notes.trim();
    if !trimmed_notes.is_empty() {
        out.push_str("\n## Show Notes\n");
        out.push_str(trimmed_notes);
        out.push('\n');
    }
    out
}

/// Verifies that `prompt` matches the current `skill_md` (digest, checklist, and safety rules).
pub fn check_prompt_sync(skill_md: &str, prompt: &str) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if !prompt.contains(PROMPT_MARKER) {
        errors.push(format!("missing prompt marker {PROMPT_MARKER:?}"));
    }
    let expected_tag = format!(
        "<!-- skill-digest: {:016x} -->",
        fnv1a_64(skill_md.as_bytes())
    );
    if !prompt.contains(&expected_tag) {
        errors.push(format!("skill digest drift: expected {expected_tag}"));
    }
    if !prompt.contains("Never reuse last session's fit without a photo first") {
        errors.push("missing critical checklist safety rule from SKILL.md".to_string());
    }
    if !prompt.contains("lq.py scan") {
        errors.push("missing scan step from SKILL.md checklist".to_string());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Estimates USD API cost from token counts for Anthropic Claude models.
#[must_use]
pub fn estimate_cost_usd(model: &str, input_tokens: u64, output_tokens: u64) -> f64 {
    let lower = model.to_ascii_lowercase();
    let (in_per_m, out_per_m) = if lower.contains("opus") {
        (15.0_f64, 75.0_f64)
    } else if lower.contains("haiku") {
        (0.80_f64, 4.0_f64)
    } else {
        // Sonnet pricing baseline.
        (3.0_f64, 15.0_f64)
    };
    (input_tokens as f64 * in_per_m + output_tokens as f64 * out_per_m) / 1_000_000.0
}

/// Base64 encoder for PNG attachments without pulling extra crate dependencies.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Encoded image payload forwarded to vision-capable models when `allow_photos` is enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAttachment {
    /// MIME type (`"image/png"`).
    pub media_type: String,
    /// Base64-encoded PNG bytes.
    pub base64_data: String,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
}

impl ImageAttachment {
    /// Builds a PNG attachment from raw PNG file bytes.
    #[must_use]
    pub fn from_png(png_bytes: &[u8], width: u32, height: u32) -> Self {
        Self {
            media_type: "image/png".to_string(),
            base64_data: encode_base64(png_bytes),
            width,
            height,
        }
    }
}

/// Model-requested invocation of the `weftai` / lab / assistant toolset.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// Tool use id matching Anthropic `tool_use` blocks.
    pub id: String,
    /// Tool name (`"weftai"`, `"snap_surface"`, `"save_note"`, etc.).
    pub name: String,
    /// JSON input payload.
    pub input: serde_json::Value,
}

/// Result produced after executing (or denying) a [`ToolCall`].
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    /// Matches [`ToolCall::id`].
    pub tool_use_id: String,
    /// Textual result returned to the model.
    pub content: String,
    /// True when the tool execution failed or was denied.
    pub is_error: bool,
    /// Optional photograph captured by the tool (stripped if `!allow_photos`).
    pub attachment: Option<ImageAttachment>,
}

/// Why the model ended a streaming turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// Final natural-language answer.
    EndTurn,
    /// One or more [`ToolCall`] items need execution.
    ToolUse,
    /// Token ceiling hit.
    MaxTokens,
}

/// One streamed response turn returned by a [`ModelClient`].
#[derive(Debug, Clone, PartialEq)]
pub struct ModelTurn {
    /// Assistant prose generated in this turn.
    pub text: String,
    /// Requested tool invocations.
    pub tool_calls: Vec<ToolCall>,
    /// Billed input tokens for this turn.
    pub input_tokens: u64,
    /// Billed output tokens for this turn.
    pub output_tokens: u64,
    /// Reason this turn ended.
    pub stop_reason: StopReason,
}

/// Recorded conversation turn sent to [`ModelClient::step`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnMessage {
    /// `"user"` or `"assistant"`.
    pub role: String,
    /// Message text or tool output summary.
    pub content: String,
    /// Image attachments actually sent to the model (empty when `!allow_photos`).
    pub attachments: Vec<ImageAttachment>,
}

/// Abstract Claude / Anthropic client allowing deterministic offline testing via [`FakeModelClient`].
pub trait ModelClient {
    /// Sends the accumulated conversation and returns the next [`ModelTurn`].
    fn step(
        &mut self,
        system_prompt: &str,
        config: &LoopConfig,
        messages: &[TurnMessage],
    ) -> Result<ModelTurn, String>;
}

/// Tool execution backend (`weftai`, show edits, diagnostics).
pub trait ToolExecutor {
    /// True when the action mutates the show or sends a photo and must prompt for approval.
    fn requires_approval(&self, call: &ToolCall) -> (bool, bool, String);
    /// True when the call attempts to mutate show state (blocked under `read_only`).
    fn is_mutating(&self, call: &ToolCall) -> bool;
    /// Executes the tool call.
    fn execute(&mut self, call: &ToolCall) -> ToolResult;
}

/// Deterministic scripted [`ModelClient`] for offline tests and `lumap assistant eval`.
#[derive(Debug, Default)]
pub struct FakeModelClient {
    /// Scripted turns popped on each `step` call.
    pub turns: VecDeque<ModelTurn>,
    /// Every request payload received by `step`, useful for asserting prompt/attachment gating.
    pub requests: Vec<(String, Vec<TurnMessage>)>,
}

impl FakeModelClient {
    /// Builds a fake client from a sequence of [`ModelTurn`] responses.
    #[must_use]
    pub fn new(turns: Vec<ModelTurn>) -> Self {
        Self {
            turns: turns.into(),
            requests: Vec::new(),
        }
    }
}

impl ModelClient for FakeModelClient {
    fn step(
        &mut self,
        system_prompt: &str,
        _config: &LoopConfig,
        messages: &[TurnMessage],
    ) -> Result<ModelTurn, String> {
        self.requests
            .push((system_prompt.to_string(), messages.to_vec()));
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

impl ToolExecutor for FakeToolExecutor {
    fn requires_approval(&self, call: &ToolCall) -> (bool, bool, String) {
        let mutating = self.is_mutating(call);
        let uses_photo = call.name.contains("photo") || call.name.contains("snap");
        (
            mutating || uses_photo,
            uses_photo,
            format!("Run {} ({})", call.name, call.input),
        )
    }

    fn is_mutating(&self, call: &ToolCall) -> bool {
        matches!(
            call.name.as_str(),
            "weftai" | "apply_surface" | "snap_surface" | "design_show"
        )
    }

    fn execute(&mut self, call: &ToolCall) -> ToolResult {
        self.executed.push(call.clone());
        let attachment = if call.name.contains("photo") || call.name.contains("snap") {
            self.photo_attachment.clone()
        } else {
            None
        };
        ToolResult {
            tool_use_id: call.id.clone(),
            content: format!("executed {}", call.name),
            is_error: false,
            attachment,
        }
    }
}

/// Summary returned after an [`AgentLoop::run`] finishes.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopOutcome {
    /// Final model text.
    pub final_text: String,
    /// Number of model turns executed.
    pub turns: usize,
    /// Cumulative input tokens.
    pub total_input_tokens: u64,
    /// Cumulative output tokens.
    pub total_output_tokens: u64,
    /// Cumulative estimated USD cost.
    pub total_cost_usd: f64,
    /// True if execution halted because `max_budget_usd` was exceeded.
    pub budget_exceeded: bool,
    /// Events emitted during the run (steps, approvals, cost ticks, done/error).
    pub events: Vec<AssistantEvent>,
}

/// Orchestrates multi-turn Claude tool execution with budget caps, approvals, notes, and photo gates.
pub struct AgentLoop {
    /// Configuration for the session.
    pub config: LoopConfig,
}

impl AgentLoop {
    /// Creates an agent loop with `config`.
    #[must_use]
    pub fn new(config: LoopConfig) -> Self {
        Self { config }
    }

    /// Runs the multi-turn loop until `EndTurn`, turn limit, error, or budget exceeded.
    #[allow(clippy::too_many_lines)]
    pub fn run<C, E, A>(
        &self,
        user_prompt: &str,
        mode: PromptMode,
        client: &mut C,
        executor: &mut E,
        mut approve_fn: A,
    ) -> LoopOutcome
    where
        C: ModelClient,
        E: ToolExecutor,
        A: FnMut(&str, &str, bool) -> bool,
    {
        let notes = self
            .config
            .notes_file
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let system_prompt = build_system_prompt(SKILL_MD, mode, &notes);
        let mut messages = vec![TurnMessage {
            role: "user".to_string(),
            content: user_prompt.to_string(),
            attachments: Vec::new(),
        }];

        let mut events = Vec::new();
        let mut total_in = 0u64;
        let mut total_out = 0u64;
        let mut final_text = String::new();

        for turn_idx in 0..self.config.effort.max_turns() {
            let turn = match client.step(&system_prompt, &self.config, &messages) {
                Ok(t) => t,
                Err(e) => {
                    events.push(AssistantEvent::Error(e.clone()));
                    return LoopOutcome {
                        final_text: e,
                        turns: turn_idx,
                        total_input_tokens: total_in,
                        total_output_tokens: total_out,
                        total_cost_usd: estimate_cost_usd(&self.config.model, total_in, total_out),
                        budget_exceeded: false,
                        events,
                    };
                }
            };

            total_in = total_in.saturating_add(turn.input_tokens);
            total_out = total_out.saturating_add(turn.output_tokens);
            let cost = estimate_cost_usd(&self.config.model, total_in, total_out);
            events.push(AssistantEvent::Cost {
                usd: cost,
                tokens: total_in.saturating_add(total_out),
            });

            if !turn.text.is_empty() {
                final_text.clone_from(&turn.text);
                events.push(AssistantEvent::Step {
                    title: format!("Turn {}", turn_idx + 1),
                    detail: turn.text.clone(),
                });
            }

            if cost > self.config.max_budget_usd {
                let msg = format!(
                    "Budget limit reached (${cost:.4} > ${:.4}).",
                    self.config.max_budget_usd
                );
                events.push(AssistantEvent::Error(msg.clone()));
                return LoopOutcome {
                    final_text: msg,
                    turns: turn_idx + 1,
                    total_input_tokens: total_in,
                    total_output_tokens: total_out,
                    total_cost_usd: cost,
                    budget_exceeded: true,
                    events,
                };
            }

            if turn.tool_calls.is_empty() || turn.stop_reason != StopReason::ToolUse {
                events.push(AssistantEvent::Done {
                    summary: final_text.clone(),
                });
                return LoopOutcome {
                    final_text,
                    turns: turn_idx + 1,
                    total_input_tokens: total_in,
                    total_output_tokens: total_out,
                    total_cost_usd: cost,
                    budget_exceeded: false,
                    events,
                };
            }

            messages.push(TurnMessage {
                role: "assistant".to_string(),
                content: turn.text.clone(),
                attachments: Vec::new(),
            });

            for call in &turn.tool_calls {
                if call.name == "save_note" {
                    let note = call
                        .input
                        .get("note")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("");
                    let reply = persist_note_direct(self.config.notes_file.as_deref(), note);
                    messages.push(TurnMessage {
                        role: "user".to_string(),
                        content: reply,
                        attachments: Vec::new(),
                    });
                    continue;
                }

                if self.config.read_only && executor.is_mutating(call) {
                    let denied = format!(
                        "Blocked tool {:?}: assistant is running in read-only live show mode.",
                        call.name
                    );
                    events.push(AssistantEvent::Step {
                        title: "Read-only guard".into(),
                        detail: denied.clone(),
                    });
                    messages.push(TurnMessage {
                        role: "user".to_string(),
                        content: denied,
                        attachments: Vec::new(),
                    });
                    continue;
                }

                let (needs_approval, uses_photo, summary) = executor.requires_approval(call);
                if needs_approval {
                    events.push(AssistantEvent::ApprovalNeeded {
                        id: call.id.clone(),
                        action: call.name.clone(),
                        summary: summary.clone(),
                        uses_photo,
                    });
                    if !approve_fn(&call.name, &summary, uses_photo) {
                        messages.push(TurnMessage {
                            role: "user".to_string(),
                            content: format!("User denied tool {:?}", call.name),
                            attachments: Vec::new(),
                        });
                        continue;
                    }
                }

                let res = executor.execute(call);
                let mut attachments = Vec::new();
                let mut content = res.content;
                if let Some(att) = res.attachment {
                    if self.config.allow_photos {
                        attachments.push(att);
                    } else {
                        content.push_str(" [image omitted: allow_photos is disabled]");
                    }
                }
                messages.push(TurnMessage {
                    role: "user".to_string(),
                    content,
                    attachments,
                });
            }
        }

        let limit_msg = format!(
            "Reached turn limit ({}) without finishing.",
            self.config.effort.max_turns()
        );
        events.push(AssistantEvent::Error(limit_msg.clone()));
        LoopOutcome {
            final_text: limit_msg,
            turns: self.config.effort.max_turns(),
            total_input_tokens: total_in,
            total_output_tokens: total_out,
            total_cost_usd: estimate_cost_usd(&self.config.model, total_in, total_out),
            budget_exceeded: false,
            events,
        }
    }
}

fn persist_note_direct(notes_file: Option<&std::path::Path>, note: &str) -> String {
    let Some(path) = notes_file else {
        return "Skipped save_note: no show notes path configured.".to_string();
    };
    let trimmed = note.trim();
    if trimmed.is_empty() {
        return "Skipped save_note: empty note.".to_string();
    }
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return format!("Failed to create notes dir: {e}");
        }
    }
    let _ = append_note as fn(Option<&std::path::Path>, &str) -> Result<PathBuf, String>;
    let mut existing = std::fs::read_to_string(path).unwrap_or_default();
    if !existing.is_empty() && !existing.ends_with('\n') {
        existing.push('\n');
    }
    existing.push_str("- ");
    existing.push_str(trimmed);
    existing.push('\n');
    match std::fs::write(path, existing) {
        Ok(()) => format!("Saved note to {}", path.display()),
        Err(e) => format!("Failed to save note: {e}"),
    }
}

/// Runs deterministic offline fake-client evaluations for CI and `lumap assistant eval`.
#[must_use]
pub fn run_eval_suite() -> Vec<(String, Result<(), String>)> {
    let mut results = Vec::new();

    // 1. Prompt sync check.
    let generated = build_system_prompt(SKILL_MD, PromptMode::FixScan, "");
    results.push((
        "prompt-sync".to_string(),
        check_prompt_sync(SKILL_MD, &generated).map_err(|errs| errs.join("; ")),
    ));

    // 2. Multi-turn fix-scan flow with weftai approval.
    let mut client = FakeModelClient::new(vec![
        ModelTurn {
            text: "Checking scan state via weftai.".into(),
            tool_calls: vec![ToolCall {
                id: "call_1".into(),
                name: "weftai".into(),
                input: serde_json::json!({"action": "check_scan"}),
            }],
            input_tokens: 1_200,
            output_tokens: 150,
            stop_reason: StopReason::ToolUse,
        },
        ModelTurn {
            text: "Scan fit tightened.".into(),
            tool_calls: Vec::new(),
            input_tokens: 1_600,
            output_tokens: 120,
            stop_reason: StopReason::EndTurn,
        },
    ]);
    let mut exec = FakeToolExecutor::default();
    let outcome = AgentLoop::new(LoopConfig::default()).run(
        "Fix the door scan",
        PromptMode::FixScan,
        &mut client,
        &mut exec,
        |_, _, _| true,
    );
    let fix_ok = if outcome.turns == 2 && exec.executed.len() == 1 && !outcome.budget_exceeded {
        Ok(())
    } else {
        Err(format!("unexpected fix-scan outcome: {outcome:?}"))
    };
    results.push(("fix-scan-loop".to_string(), fix_ok));

    // 3. Budget cap halt.
    let mut expensive = FakeModelClient::new(vec![ModelTurn {
        text: "Thinking heavily".into(),
        tool_calls: Vec::new(),
        input_tokens: 500_000,
        output_tokens: 100_000,
        stop_reason: StopReason::EndTurn,
    }]);
    let mut exec2 = FakeToolExecutor::default();
    let capped = AgentLoop::new(LoopConfig {
        max_budget_usd: 0.25,
        ..Default::default()
    })
    .run(
        "Run",
        PromptMode::Eval,
        &mut expensive,
        &mut exec2,
        |_, _, _| true,
    );
    results.push((
        "budget-cap".to_string(),
        if capped.budget_exceeded {
            Ok(())
        } else {
            Err("expected budget cap to trigger".into())
        },
    ));

    results
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_loop_tests.rs"]
mod tests;
