//! Lumap Co-Pilot agent loop: skill-derived prompt synthesis and sync check, cost cap,
//! approvals with ghost previews, image attachments, notes persistence, and streamed events
//! (`assistant-agent-loop`). The model is any [`ModelClient`]: the real one is
//! [`super::assistant_anthropic::AnthropicClient`], tests use [`FakeModelClient`].

use super::assistant::{AssistantEvent, DiffLine, GhostShape};
use super::assistant_request_size as request_size;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

pub use super::assistant_eval::{run_eval_suite, FakeModelClient, FakeToolExecutor};

/// Embedded canonical show-making skill used to generate and verify the assistant prompt.
pub const SKILL_MD: &str = include_str!("../../../.claude/skills/lumap-show/SKILL.md");

/// Header marker present in every prompt generated from [`SKILL_MD`].
pub const PROMPT_MARKER: &str = "<!-- generated from .claude/skills/lumap-show/SKILL.md -->";

/// Reasoning effort / detail level chosen in the UI or CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Effort {
    /// Fast concise checks (up to 6 turns).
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

    /// Canonical lowercase label (also the Messages API `output_config.effort` value).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
            Self::XHigh => "xhigh",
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
    /// Lightweight room companion small-talk & ambient/companion run.
    Companion,
    /// Deterministic offline test harness mode.
    Eval,
}

impl PromptMode {
    /// Parses `"fix-scan"`, `"chat"`, `"companion"`, or `"eval"`.
    pub fn parse_mode(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fix-scan" | "fix_scan" => Ok(Self::FixScan),
            "chat" => Ok(Self::Chat),
            "companion" => Ok(Self::Companion),
            "eval" => Ok(Self::Eval),
            other => Err(format!(
                "unknown prompt mode {other:?}; expected fix-scan, chat, companion, or eval"
            )),
        }
    }

    /// Canonical mode slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FixScan => "fix-scan",
            Self::Chat => "chat",
            Self::Companion => "companion",
            Self::Eval => "eval",
        }
    }
}

/// Runtime settings controlling model, effort, budget cap, photo consent, and show-mode safety.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopConfig {
    /// Claude model identifier (default [`super::assistant_anthropic::DEFAULT_MODEL`]).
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
    /// The settings folder keeping the hashes of the notes this computer wrote (see
    /// [`super::assistant_notes`]); `None` trusts no notes file.
    pub notes_book: Option<PathBuf>,
    /// Optional override for maximum turns per run (`None` uses `effort.max_turns()`).
    pub max_turns: Option<usize>,
    /// Optional override for per-turn output token ceiling (`None` uses `MAX_TOKENS`).
    pub max_tokens: Option<u32>,
    /// Optional custom system prompt replacing the `SKILL_MD` show-maker prompt.
    pub system_prompt: Option<String>,
    /// Prior conversation turns prepended before the new user prompt.
    pub history: Vec<TurnMessage>,
}

impl Default for LoopConfig {
    fn default() -> Self {
        Self {
            model: super::assistant_anthropic::DEFAULT_MODEL.to_string(),
            effort: Effort::High,
            max_budget_usd: 0.50,
            allow_photos: false,
            read_only: false,
            notes_file: None,
            notes_book: None,
            max_turns: None,
            max_tokens: None,
            system_prompt: None,
            history: Vec::new(),
        }
    }
}

impl LoopConfig {
    /// Effective turn ceiling for this run (`max_turns` override or `effort.max_turns()`).
    #[must_use]
    pub fn effective_max_turns(&self) -> usize {
        self.max_turns.unwrap_or_else(|| self.effort.max_turns())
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

/// Builds a compact system prompt directly from `.claude/skills/lumap-show/SKILL.md`. Saved
/// show notes never go here: they are data, sent in the person's turn (see
/// [`super::assistant_notes`]).
#[must_use]
pub fn build_system_prompt(skill_md: &str, mode: PromptMode) -> String {
    let digest = fnv1a_64(skill_md.as_bytes());
    let checklist = extract_section(
        skill_md,
        "## Start here: the checklist",
        "**Talk to the lab through",
    );
    let mode_guidance = match mode {
        PromptMode::FixScan => {
            "Mode: fix-scan - diagnose coverage, contrast, blur/glare troubles, and surface fit."
        }
        PromptMode::Chat => {
            "Mode: chat - assist the user with room setup, looks, cues, and verification."
        }
        PromptMode::Companion => {
            "Mode: companion - friendly room small talk, companion pose/mood, and ambient room scenes."
        }
        PromptMode::Eval => "Mode: eval - deterministic offline verification suite.",
    };
    format!(
        "{PROMPT_MARKER}\n<!-- skill-digest: {digest:016x} -->\n\
         You are Lumap Co-Pilot, the projection-mapping assistant inside the lumap editor.\n\
         You act only through your tools: `lumap_query` reads the show, `lumap_command` runs one \
         command on the same command bus the editor, the lab and the phone use. Every change is \
         previewed to the person, who approves or denies it; a denied step is final. Where the \
         checklist below names `lq.py` steps, use the matching tool or ask the person to do it.\n\
         {notes}\n{mode_guidance}\n\n{checklist}\n",
        notes = super::assistant_notes::SYSTEM_SENTENCE
    )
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

/// USD per million (input, output) tokens for a Claude model id (first-party API rates).
#[must_use]
pub fn price_per_million(model: &str) -> (f64, f64) {
    let m = model.to_ascii_lowercase();
    if m.contains("fable-5-2") || m.contains("mythos-5-2") {
        (8.0, 40.0)
    } else if m.contains("fable") || m.contains("mythos") {
        (10.0, 50.0)
    } else if m.contains("opus-5-5") {
        (4.0, 20.0)
    } else if m.contains("opus-4-1") || m.contains("opus-4-0") || m.ends_with("opus-4") {
        (15.0, 75.0)
    } else if m.contains("opus") {
        (5.0, 25.0)
    } else if m.contains("haiku-5") {
        (0.10, 0.50)
    } else if m.contains("haiku") {
        (1.0, 5.0)
    } else if m.contains("sonnet-5") {
        (2.0, 10.0)
    } else {
        (3.0, 15.0)
    }
}

/// Prompt-cache write multiplier over uncached input tokens (ephemeral cache creation).
pub const CACHE_WRITE_MULTIPLIER: f64 = 1.25;
/// Prompt-cache read multiplier over uncached input tokens (one twentieth of full input price).
pub const CACHE_READ_MULTIPLIER: f64 = 0.05;

/// Estimates USD API cost from detailed token counts (uncached input, cache write, cache read, output).
#[must_use]
pub fn estimate_cost_usd_detailed(
    model: &str,
    input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
    output_tokens: u64,
) -> f64 {
    let (in_per_m, out_per_m) = price_per_million(model);
    let weighted_in = input_tokens as f64
        + cache_creation_input_tokens as f64 * CACHE_WRITE_MULTIPLIER
        + cache_read_input_tokens as f64 * CACHE_READ_MULTIPLIER;
    (weighted_in * in_per_m + output_tokens as f64 * out_per_m) / 1_000_000.0
}

/// Estimates USD API cost from token counts for Anthropic Claude models.
#[must_use]
pub fn estimate_cost_usd(model: &str, input_tokens: u64, output_tokens: u64) -> f64 {
    estimate_cost_usd_detailed(model, input_tokens, 0, 0, output_tokens)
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

/// Model-requested invocation of one Co-Pilot tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Tool use id matching Anthropic `tool_use` blocks.
    pub id: String,
    /// Tool name (`"lumap_command"`, `"lumap_query"`, `"save_note"`, ...).
    pub name: String,
    /// JSON input payload.
    pub input: Value,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StopReason {
    /// Final natural-language answer.
    #[default]
    EndTurn,
    /// One or more [`ToolCall`] items need execution.
    ToolUse,
    /// Token ceiling hit.
    MaxTokens,
    /// The model declined the request.
    Refusal,
}

/// One streamed response turn returned by a [`ModelClient`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelTurn {
    /// Assistant prose generated in this turn.
    pub text: String,
    /// Requested tool invocations.
    pub tool_calls: Vec<ToolCall>,
    /// Uncached billed input tokens for this turn.
    pub input_tokens: u64,
    /// Prompt-cache creation input tokens for this turn.
    pub cache_creation_input_tokens: u64,
    /// Prompt-cache read (re-read) input tokens for this turn.
    pub cache_read_input_tokens: u64,
    /// Billed output tokens for this turn.
    pub output_tokens: u64,
    /// Reason this turn ended.
    pub stop_reason: StopReason,
    /// The content blocks exactly as received (thinking with signatures, text, tool use),
    /// passed back unchanged on the next request.
    pub raw_content: Vec<Value>,
}

/// Recorded conversation turn sent to [`ModelClient::step`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TurnMessage {
    /// `"user"` or `"assistant"`.
    pub role: String,
    /// Message text or tool output.
    pub content: String,
    /// Image attachments actually sent to the model (empty when `!allow_photos`).
    pub attachments: Vec<ImageAttachment>,
    /// Tool calls the assistant made in this message.
    pub tool_calls: Vec<ToolCall>,
    /// For a tool result: the call it answers.
    pub tool_use_id: Option<String>,
    /// For a tool result: true when the tool failed or was refused.
    pub is_error: bool,
    /// For an assistant message: the raw content blocks to echo back.
    pub raw_blocks: Vec<Value>,
}

impl TurnMessage {
    /// A plain user message.
    #[must_use]
    pub fn user(text: &str) -> Self {
        Self {
            role: "user".into(),
            content: text.into(),
            ..Self::default()
        }
    }

    /// The assistant's side of `turn`.
    #[must_use]
    pub fn assistant(turn: &ModelTurn) -> Self {
        Self {
            role: "assistant".into(),
            content: turn.text.clone(),
            tool_calls: turn.tool_calls.clone(),
            raw_blocks: turn.raw_content.clone(),
            ..Self::default()
        }
    }

    /// The result of tool call `id`.
    #[must_use]
    pub fn tool_result(
        id: &str,
        content: String,
        is_error: bool,
        attachments: Vec<ImageAttachment>,
    ) -> Self {
        Self {
            role: "user".into(),
            content,
            attachments,
            tool_use_id: Some(id.into()),
            is_error,
            ..Self::default()
        }
    }
}

/// Abstract Claude / Anthropic client allowing deterministic offline testing via [`FakeModelClient`].
pub trait ModelClient {
    /// Sends the accumulated conversation and the tool definitions; returns the next turn.
    fn step(
        &mut self,
        system_prompt: &str,
        config: &LoopConfig,
        messages: &[TurnMessage],
        tools: &[Value],
    ) -> Result<ModelTurn, String>;

    /// Hands the client the run's stop flag: once it is set, a request in flight ends (the
    /// connection is closed) instead of streaming on. Clients that cannot stop ignore it.
    fn set_cancel(&mut self, _cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) {}

    /// What the last failed or stopped [`Self::step`] was billed before it ended (its tokens
    /// so far), taken once, so a stopped turn's cost is still counted.
    fn take_spent(&mut self) -> Option<ModelTurn> {
        None
    }
}

/// What a tool call would do, shown on its approval card before it runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolPreview {
    /// True when the person must approve before the call runs.
    pub needs_approval: bool,
    /// True when running it sends a room photograph to the model.
    pub uses_photo: bool,
    /// Plain-language summary.
    pub summary: String,
    /// Structured before/after changes to the show.
    pub diff: Vec<DiffLine>,
    /// Surface outlines as they would be after the call (the canvas ghost).
    pub ghost: Vec<GhostShape>,
    /// Set when the call cannot run at all (unknown tool, refused by the bus, bad input).
    pub refused: Option<String>,
}

/// Tool execution backend.
pub trait ToolExecutor {
    /// Tool definitions offered to the model (Messages API `tools` entries).
    fn tools(&self) -> Vec<Value> {
        Vec::new()
    }
    /// Validates the call (a dry run) and describes what it would change.
    fn preview(&mut self, call: &ToolCall) -> ToolPreview;
    /// True when the call attempts to mutate show state (blocked under `read_only`).
    fn is_mutating(&self, call: &ToolCall) -> bool;
    /// Executes the tool call.
    fn execute(&mut self, call: &ToolCall) -> ToolResult;
}

/// Summary returned after an [`AgentLoop::run`] finishes.
#[derive(Debug, Clone, PartialEq, Default)]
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

/// The `save_note` tool every run offers (handled by the loop itself).
#[must_use]
pub fn save_note_tool() -> Value {
    json!({
        "name": "save_note",
        "description": "Remember one short fact about this show for next time (stored in <show>.assistant/notes.md). The person approves each note; at most 280 characters; refused while the show is live.",
        "input_schema": {
            "type": "object",
            "properties": {"note": {"type": "string", "description": "One sentence."}},
            "required": ["note"],
            "additionalProperties": false
        }
    })
}

/// Orchestrates multi-turn Claude tool execution with budget caps, approvals, notes, and photo gates.
pub struct AgentLoop {
    /// Configuration for the session.
    pub config: LoopConfig,
}

struct Tally<'a> {
    events: Vec<AssistantEvent>,
    sink: &'a mut dyn FnMut(&AssistantEvent),
    total_in: u64,
    total_cache_create: u64,
    total_cache_read: u64,
    total_out: u64,
}

impl Tally<'_> {
    fn emit(&mut self, ev: AssistantEvent) {
        (self.sink)(&ev);
        self.events.push(ev);
    }

    fn record_turn(&mut self, model: &str, turn: &ModelTurn) -> f64 {
        self.total_in = self.total_in.saturating_add(turn.input_tokens);
        self.total_cache_create = self
            .total_cache_create
            .saturating_add(turn.cache_creation_input_tokens);
        self.total_cache_read = self
            .total_cache_read
            .saturating_add(turn.cache_read_input_tokens);
        self.total_out = self.total_out.saturating_add(turn.output_tokens);
        let cost = estimate_cost_usd_detailed(
            model,
            self.total_in,
            self.total_cache_create,
            self.total_cache_read,
            self.total_out,
        );
        let tokens = self
            .total_in
            .saturating_add(self.total_cache_create)
            .saturating_add(self.total_cache_read)
            .saturating_add(self.total_out);
        self.emit(AssistantEvent::Cost { usd: cost, tokens });
        cost
    }
}

impl AgentLoop {
    /// Creates an agent loop with `config`.
    #[must_use]
    pub fn new(config: LoopConfig) -> Self {
        Self { config }
    }

    /// Runs the loop and returns every event at the end.
    pub fn run<C, E, A>(
        &self,
        user_prompt: &str,
        mode: PromptMode,
        client: &mut C,
        executor: &mut E,
        approve_fn: A,
    ) -> LoopOutcome
    where
        C: ModelClient,
        E: ToolExecutor,
        A: FnMut(&str, &str, bool) -> bool,
    {
        self.run_streaming(user_prompt, mode, client, executor, approve_fn, &mut |_| {})
    }

    fn resolve_system_prompt(&self, mode: PromptMode) -> String {
        if let Some(custom) = &self.config.system_prompt {
            return custom.clone();
        }
        if mode == PromptMode::Companion {
            return super::assistant_companion::companion_system_prompt("Companion", true);
        }
        build_system_prompt(SKILL_MD, mode)
    }

    /// The saved show notes as a user turn of data, when this computer wrote them; notes it did
    /// not write are left out and said so once in the run's steps.
    fn notes_turn(&self, mode: PromptMode, t: &mut Tally<'_>) -> Option<TurnMessage> {
        use super::assistant_notes::{as_user_turn, read, Notes, FOREIGN_SENTENCE};
        if self.config.system_prompt.is_some() || mode == PromptMode::Companion {
            return None;
        }
        match read(
            self.config.notes_file.as_deref(),
            self.config.notes_book.as_deref(),
        ) {
            Notes::None => None,
            Notes::Mine(text) => Some(TurnMessage::user(&as_user_turn(&text))),
            Notes::Foreign => {
                t.emit(AssistantEvent::Step {
                    title: "Show notes ignored".into(),
                    detail: FOREIGN_SENTENCE.into(),
                });
                None
            }
        }
    }

    /// Runs the multi-turn loop until `EndTurn`, turn limit, error, or budget exceeded, handing
    /// every event to `on_event` as it happens.
    pub fn run_streaming<C, E, A>(
        &self,
        user_prompt: &str,
        mode: PromptMode,
        client: &mut C,
        executor: &mut E,
        mut approve_fn: A,
        on_event: &mut dyn FnMut(&AssistantEvent),
    ) -> LoopOutcome
    where
        C: ModelClient,
        E: ToolExecutor,
        A: FnMut(&str, &str, bool) -> bool,
    {
        let system_prompt = self.resolve_system_prompt(mode);
        let mut tools = executor.tools();
        if mode != PromptMode::Companion {
            tools.push(save_note_tool());
        }
        let mut t = Tally {
            events: Vec::new(),
            sink: on_event,
            total_in: 0,
            total_cache_create: 0,
            total_cache_read: 0,
            total_out: 0,
        };
        let mut messages = self.config.history.clone();
        messages.extend(self.notes_turn(mode, &mut t));
        messages.push(TurnMessage::user(user_prompt));
        let mut final_text = String::new();
        let max_turns = self.config.effective_max_turns();

        let mut cost = 0.0;
        let mut sized = self.config.clone();
        for turn_idx in 0..max_turns {
            // The budget is checked before a request is sent, never after: an answer already
            // paid for is always shown, and the request that would go over is the one refused.
            if cost >= self.config.max_budget_usd {
                let msg = budget_sentence(mode, cost, self.config.max_budget_usd);
                t.emit(AssistantEvent::Error(msg.clone()));
                return self.outcome(msg, turn_idx, true, t);
            }
            // And the request is sized so that even its worst case fits what is left.
            match self.size_request(mode, cost, &system_prompt, &messages, &tools) {
                Ok(max_tokens) => sized.max_tokens = Some(max_tokens),
                Err(msg) => {
                    t.emit(AssistantEvent::Error(msg.clone()));
                    return self.outcome(msg, turn_idx, true, t);
                }
            }
            let turn = match client.step(&system_prompt, &sized, &messages, &tools) {
                Ok(turn) => turn,
                Err(e) => {
                    // A stopped or broken turn was still billed for what streamed before it
                    // ended: count it before saying why the run ended.
                    if let Some(spent) = client.take_spent() {
                        t.record_turn(&self.config.model, &spent);
                    }
                    t.emit(AssistantEvent::Error(e.clone()));
                    return self.outcome(e, turn_idx, false, t);
                }
            };
            cost = t.record_turn(&self.config.model, &turn);
            if !turn.text.is_empty() {
                final_text.clone_from(&turn.text);
                t.emit(AssistantEvent::Step {
                    title: format!("Turn {}", turn_idx + 1),
                    detail: turn.text.clone(),
                });
            }
            if turn.stop_reason == StopReason::Refusal {
                let msg = "Claude declined this request.".to_string();
                t.emit(AssistantEvent::Error(msg.clone()));
                return self.outcome(msg, turn_idx + 1, false, t);
            }
            if turn.tool_calls.is_empty() || turn.stop_reason != StopReason::ToolUse {
                t.emit(AssistantEvent::Done {
                    summary: final_text.clone(),
                });
                return self.outcome(final_text, turn_idx + 1, false, t);
            }
            messages.push(TurnMessage::assistant(&turn));
            for call in &turn.tool_calls {
                let reply = self.answer_call(call, executor, &mut approve_fn, &mut t);
                let handed_over =
                    call.name == super::assistant_bus::HAND_OVER_TOOL && !reply.is_error;
                messages.push(reply);
                if handed_over {
                    let reason = call.input["reason"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Show work requested")
                        .to_string();
                    let summary = format!("Handing over to the full Co-Pilot: {reason}");
                    t.emit(AssistantEvent::HandOver { reason });
                    t.emit(AssistantEvent::Done {
                        summary: summary.clone(),
                    });
                    return self.outcome(summary, turn_idx + 1, false, t);
                }
            }
        }

        let limit_msg = format!("Reached turn limit ({max_turns}) without finishing.");
        t.emit(AssistantEvent::Error(limit_msg.clone()));
        self.outcome(limit_msg, max_turns, false, t)
    }

    /// The `max_tokens` for the next request, with `cost` spent so far, so that its worst case
    /// fits what is left of the budget (see `assistant_request_size`); why it is not sent
    /// otherwise.
    fn size_request(
        &self,
        mode: PromptMode,
        cost: f64,
        system_prompt: &str,
        messages: &[TurnMessage],
        tools: &[Value],
    ) -> Result<u32, String> {
        let left = self.config.max_budget_usd - cost;
        let input = request_size::input_tokens(system_prompt, messages, tools);
        let configured = self
            .config
            .max_tokens
            .unwrap_or(super::assistant_anthropic::MAX_TOKENS);
        request_size::sized_max_tokens(&self.config.model, configured, input, left).ok_or_else(
            || {
                if mode == PromptMode::Companion {
                    budget_sentence(mode, cost, self.config.max_budget_usd)
                } else {
                    request_size::too_little_sentence(left)
                }
            },
        )
    }

    fn outcome(&self, text: String, turns: usize, over: bool, t: Tally<'_>) -> LoopOutcome {
        let total_input = t
            .total_in
            .saturating_add(t.total_cache_create)
            .saturating_add(t.total_cache_read);
        LoopOutcome {
            final_text: text,
            turns,
            total_input_tokens: total_input,
            total_output_tokens: t.total_out,
            total_cost_usd: estimate_cost_usd_detailed(
                &self.config.model,
                t.total_in,
                t.total_cache_create,
                t.total_cache_read,
                t.total_out,
            ),
            budget_exceeded: over,
            events: t.events,
        }
    }

    /// Runs (or refuses) one call and returns the tool result message for it.
    fn answer_call<E, A>(
        &self,
        call: &ToolCall,
        executor: &mut E,
        approve_fn: &mut A,
        t: &mut Tally<'_>,
    ) -> TurnMessage
    where
        E: ToolExecutor,
        A: FnMut(&str, &str, bool) -> bool,
    {
        let refuse = |msg: String| TurnMessage::tool_result(&call.id, msg, true, Vec::new());
        if let Some(raw) = call
            .input
            .get(super::assistant_anthropic::INVALID_INPUT_KEY)
        {
            return refuse(format!(
                "INVALID_JSON: the input for {:?} did not parse ({raw}); send it again.",
                call.name
            ));
        }
        let is_note = call.name == "save_note";
        if self.config.read_only && (is_note || executor.is_mutating(call)) {
            let denied = format!(
                "Blocked tool {:?}: the show is live, so the Co-Pilot is read-only.",
                call.name
            );
            t.emit(AssistantEvent::Step {
                title: "Read-only guard".into(),
                detail: denied.clone(),
            });
            return refuse(denied);
        }
        if is_note {
            return self.answer_save_note(call, approve_fn, t);
        }
        let preview = executor.preview(call);
        if let Some(why) = preview.refused {
            t.emit(AssistantEvent::Step {
                title: format!("Refused {}", call.name),
                detail: why.clone(),
            });
            return refuse(why);
        }
        if preview.needs_approval {
            t.emit(AssistantEvent::ApprovalNeeded {
                id: call.id.clone(),
                action: call.name.clone(),
                summary: preview.summary.clone(),
                uses_photo: preview.uses_photo,
                diff: preview.diff.clone(),
                ghost: preview.ghost.clone(),
            });
            if !approve_fn(&call.name, &preview.summary, preview.uses_photo) {
                return refuse(format!(
                    "The person denied {:?}. Do not retry it.",
                    call.name
                ));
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
        TurnMessage::tool_result(&call.id, content, res.is_error, attachments)
    }

    /// `save_note`: asked like any other change, then appended to the show's notes and kept as
    /// written by this computer.
    fn answer_save_note<A>(
        &self,
        call: &ToolCall,
        approve_fn: &mut A,
        t: &mut Tally<'_>,
    ) -> TurnMessage
    where
        A: FnMut(&str, &str, bool) -> bool,
    {
        use super::assistant_notes::{append, tidy};
        let refuse = |msg: String| TurnMessage::tool_result(&call.id, msg, true, Vec::new());
        let Some(file) = self.config.notes_file.as_deref() else {
            return refuse(
                "Skipped save_note: save the show first so notes can be kept beside it.".into(),
            );
        };
        let note = match tidy(call.input["note"].as_str().unwrap_or("")) {
            Ok(note) => note,
            Err(why) => return refuse(why),
        };
        let summary = format!("Remember for next time: {note}");
        t.emit(AssistantEvent::ApprovalNeeded {
            id: call.id.clone(),
            action: call.name.clone(),
            summary: summary.clone(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        });
        if !approve_fn(&call.name, &summary, false) {
            return refuse(format!(
                "The person denied {:?}. Do not retry it.",
                call.name
            ));
        }
        match append(file, &note, self.config.notes_book.as_deref()) {
            Ok(()) => TurnMessage::tool_result(
                &call.id,
                format!("Saved the note to {}", file.display()),
                false,
                Vec::new(),
            ),
            Err(why) => refuse(why),
        }
    }
}

/// Why a run stopped before its next request: the companion's day limit, or a run's budget.
fn budget_sentence(mode: PromptMode, cost: f64, budget: f64) -> String {
    if mode == PromptMode::Companion {
        "I have reached today's Claude spending limit. Raise it in Settings or try again tomorrow."
            .to_string()
    } else {
        format!("Budget limit reached (${cost:.4} of ${budget:.4} spent), so I stopped before asking Claude again.")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_loop_tests.rs"]
mod tests;
