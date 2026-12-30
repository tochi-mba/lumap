//! In-process streaming client for Anthropic's Messages API driving the Lumap Co-Pilot.
//!
//! lumap carries no HTTP stack: like the updater, the request goes through `curl` (behind the
//! [`SseTransport`] trait so tests use [`FakeTransport`] and never touch the network). The API
//! key is read from `ANTHROPIC_API_KEY`, handed to curl on its standard input as a config file
//! (never on the command line, never in a URL) and never logged.

use super::assistant_loop::{
    LoopConfig, ModelClient, ModelTurn, StopReason, ToolCall, TurnMessage,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Messages API endpoint.
pub const MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";
/// `anthropic-version` header value.
pub const API_VERSION: &str = "2026-10-21";
/// Model used when nothing else is chosen.
pub const DEFAULT_MODEL: &str = "claude-opus-5-6";
/// The default before [`DEFAULT_MODEL`]; settings that still hold it untouched move on once
/// (see `AssistantSettings::move_old_default_model`).
pub const OLD_DEFAULT_MODEL: &str = "claude-opus-5-5";
/// Fast, low-cost model used by the companion's small-talk mind.
pub const COMPANION_MODEL: &str = "claude-haiku-5-5";
/// Default output token ceiling for companion small-talk replies.
pub const COMPANION_MAX_TOKENS: u32 = 400;
/// Beta header enabling server-side refusal fallbacks (`fallbacks: "default"`).
pub const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// Output ceiling per streamed turn.
pub const MAX_TOKENS: u32 = 64_000;
/// Key placed in a tool call's input when the streamed JSON did not parse.
pub const INVALID_INPUT_KEY: &str = "__invalid_json__";
/// Error prefix emitted when `curl` cannot reach the Anthropic API.
pub const OFFLINE_ERROR_PREFIX: &str = "could not reach the Claude API:";
/// What a request ended by Stop says.
pub const STOPPED: &str = "Stopped by user.";
/// A line in a [`FakeTransport`] stream where the fake waits for Stop, as a slow answer would.
pub const FAKE_HOLD_UNTIL_STOPPED: &str = "<<hold until stopped>>";
/// How often the request in flight looks at the stop flag.
const STOP_POLL: Duration = Duration::from_millis(20);

/// Posts one streaming request and hands every response line to `on_line`.
pub trait SseTransport: Send {
    /// Sends `body` (with the optional `anthropic-beta` header) and streams the reply lines.
    fn post_stream(
        &mut self,
        body: &str,
        beta: Option<&str>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), String>;

    /// Hands the transport the run's stop flag: once it is set, the request in flight ends
    /// (curl is killed, the connection closes) and `post_stream` returns [`STOPPED`].
    fn set_cancel(&mut self, _cancel: Arc<AtomicBool>) {}

    /// Scrubs any secret held by this transport (such as an API key) from `text`.
    #[must_use]
    fn redact_error(&self, text: &str) -> String {
        text.to_string()
    }
}

/// `curl` from the PATH, fed its whole configuration (headers, key, body) on standard input.
#[derive(Clone)]
pub struct CurlTransport {
    api_key: String,
    url: String,
    max_seconds: u32,
    cancel: Option<Arc<AtomicBool>>,
}

impl std::fmt::Debug for CurlTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CurlTransport")
            .field("api_key", &"<redacted>")
            .field("url", &self.url)
            .field("max_seconds", &self.max_seconds)
            .field("cancel", &self.cancel)
            .finish()
    }
}

/// Resolves the Claude API key from an explicit stored key first, falling back to `ANTHROPIC_API_KEY`.
pub fn resolve_api_key(stored_key: Option<&str>) -> Result<String, String> {
    if let Some(k) = stored_key.map(str::trim).filter(|k| !k.is_empty()) {
        return Ok(k.to_string());
    }
    match std::env::var("ANTHROPIC_API_KEY") {
        Ok(key) if !key.trim().is_empty() => Ok(key.trim().to_string()),
        _ => Err(
            "No Claude API key configured: add your Claude key in Settings or set ANTHROPIC_API_KEY."
                .into(),
        ),
    }
}

/// True when `err` indicates a network / connectivity failure rather than a model/logic refusal.
#[must_use]
pub fn is_offline_error(err: &str) -> bool {
    err.contains(OFFLINE_ERROR_PREFIX)
        || err.starts_with("cannot run curl:")
        || err.starts_with("cannot talk to curl:")
}

/// Tests `transport` with a minimal 1-token Haiku request (used for Settings *Test* and tests).
pub fn test_api_key_with_transport<T: SseTransport>(transport: &mut T) -> Result<(), String> {
    let mut client = AnthropicClient::new(transport);
    let config = LoopConfig {
        model: COMPANION_MODEL.to_string(),
        effort: super::assistant_loop::Effort::Low,
        max_turns: Some(1),
        max_tokens: Some(16),
        ..LoopConfig::default()
    };
    client
        .step("Reply with OK.", &config, &[TurnMessage::user("ping")], &[])
        .map(|_| ())
}

/// Verifies `api_key` against the Anthropic Messages API using a minimal Haiku call.
pub fn test_api_key(api_key: &str) -> Result<(), String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Enter a Claude key first.".into());
    }
    let mut transport = CurlTransport::new(key);
    test_api_key_with_transport(&mut transport)
}

impl<T: SseTransport> SseTransport for &mut T {
    fn post_stream(
        &mut self,
        body: &str,
        beta: Option<&str>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        (*self).post_stream(body, beta, on_line)
    }

    fn set_cancel(&mut self, cancel: Arc<AtomicBool>) {
        (*self).set_cancel(cancel);
    }

    fn redact_error(&self, text: &str) -> String {
        (**self).redact_error(text)
    }
}

impl CurlTransport {
    /// A transport for `api_key` against [`MESSAGES_URL`].
    #[must_use]
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            url: MESSAGES_URL.to_string(),
            max_seconds: 600,
            cancel: None,
        }
    }

    /// Reads the key from `stored_key` first, then `ANTHROPIC_API_KEY`.
    pub fn from_key_or_env(stored_key: Option<&str>) -> Result<Self, String> {
        Ok(Self::new(resolve_api_key(stored_key)?))
    }

    /// Reads the key from `ANTHROPIC_API_KEY`.
    pub fn from_env() -> Result<Self, String> {
        match std::env::var("ANTHROPIC_API_KEY") {
            Ok(key) if !key.trim().is_empty() => Ok(Self::new(key.trim())),
            _ => Err(
                "ANTHROPIC_API_KEY is not set: set it in the environment lumap starts from to use the Co-Pilot."
                    .into(),
            ),
        }
    }

    /// The command-line arguments: no secret ever appears here.
    #[must_use]
    pub fn args(&self) -> Vec<String> {
        vec![
            "-q".into(),
            "--proto".into(),
            "=https".into(),
            "--proto-redir".into(),
            "=https".into(),
            "--silent".into(),
            "--show-error".into(),
            "--no-buffer".into(),
            "--max-time".into(),
            self.max_seconds.to_string(),
            "--config".into(),
            "-".into(),
        ]
    }

    /// The curl config written to standard input: URL, headers (with the key) and the body.
    #[must_use]
    pub fn config(&self, body: &str, beta: Option<&str>) -> String {
        use std::fmt::Write as _;
        let mut out = String::with_capacity(body.len() + 512);
        let _ = writeln!(out, "url = \"{}\"", curl_quote(&self.url));
        let _ = writeln!(out, "header = \"x-api-key: {}\"", curl_quote(&self.api_key));
        let _ = writeln!(out, "header = \"anthropic-version: {API_VERSION}\"");
        out.push_str("header = \"content-type: application/json\"\n");
        out.push_str("header = \"accept: text/event-stream\"\n");
        if let Some(b) = beta {
            let _ = writeln!(out, "header = \"anthropic-beta: {}\"", curl_quote(b));
        }
        let _ = writeln!(out, "user-agent = \"lumap/{}\"", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(out, "data-binary = \"{}\"", curl_quote(body));
        out
    }
}

/// Escapes a value for a double-quoted curl config parameter.
#[must_use]
pub fn curl_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn is_set(flag: Option<&Arc<AtomicBool>>) -> bool {
    flag.is_some_and(|f| f.load(Ordering::Relaxed))
}

/// Kills `child` as soon as `cancel` is set, until `done` is: a read blocked on curl's output
/// then sees the end of it, so Stop ends the request, not just the waiting.
fn kill_on_stop(
    child: Arc<Mutex<std::process::Child>>,
    cancel: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !done.load(Ordering::Relaxed) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.lock().unwrap_or_else(PoisonError::into_inner).kill();
                return;
            }
            std::thread::sleep(STOP_POLL);
        }
    })
}

impl SseTransport for CurlTransport {
    fn set_cancel(&mut self, cancel: Arc<AtomicBool>) {
        self.cancel = Some(cancel);
    }

    fn post_stream(
        &mut self,
        body: &str,
        beta: Option<&str>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        if is_set(self.cancel.as_ref()) {
            return Err(STOPPED.into());
        }
        if self.api_key.chars().any(|c| c.is_ascii_control())
            || beta.is_some_and(|b| b.chars().any(|c| c.is_ascii_control()))
        {
            return Err("API key or beta header contains invalid control characters.".into());
        }
        let root = std::env::var_os("SystemRoot");
        let program =
            crate::update::worker::curl_program(root.as_deref(), std::path::Path::is_file);
        let mut child = lumap_sources::live_input::background(program)
            .env_remove("CURL_CA_BUNDLE")
            .env_remove("SSL_CERT_FILE")
            .env_remove("SSL_CERT_DIR")
            .env_remove("SSLKEYLOGFILE")
            .args(self.args())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run curl: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let config = self.config(body, beta);
            if let Err(e) = stdin.write_all(config.as_bytes()) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("cannot talk to curl: {e}"));
            }
        }
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        let done = Arc::new(AtomicBool::new(false));
        let watcher = self
            .cancel
            .clone()
            .map(|cancel| kill_on_stop(Arc::clone(&child), cancel, Arc::clone(&done)));
        if let Some(out) = stdout {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if is_set(self.cancel.as_ref()) {
                    break;
                }
                if !self.api_key.is_empty() && line.contains(&self.api_key) {
                    on_line(&redact(&line, &self.api_key));
                } else {
                    on_line(&line);
                }
            }
        }
        done.store(true, Ordering::Relaxed);
        if let Some(w) = watcher {
            let _ = w.join();
        }
        let stopped = is_set(self.cancel.as_ref());
        if stopped {
            let _ = child.lock().unwrap_or_else(PoisonError::into_inner).kill();
        }
        let mut err = String::new();
        if let Some(mut e) = stderr {
            let _ = e.read_to_string(&mut err);
        }
        let status = child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .wait()
            .map_err(|e| format!("curl: {e}"))?;
        if stopped {
            Err(STOPPED.into())
        } else if status.success() {
            Ok(())
        } else {
            Err(format!(
                "could not reach the Claude API: {}",
                redact(err.trim(), &self.api_key)
            ))
        }
    }

    fn redact_error(&self, text: &str) -> String {
        redact(text, &self.api_key)
    }
}

fn redact(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        text.to_string()
    } else {
        text.replace(secret, "<redacted>")
    }
}

/// Scripted transport for tests: each request pops one canned SSE stream. A line
/// [`FAKE_HOLD_UNTIL_STOPPED`] waits there, as a slow answer would, until Stop.
#[derive(Debug, Default)]
pub struct FakeTransport {
    /// Canned response streams, one per request.
    pub streams: VecDeque<String>,
    /// Every request body received, with its beta header.
    pub bodies: Vec<(String, Option<String>)>,
    /// The run's stop flag, once the client hands it over.
    pub cancel: Option<Arc<AtomicBool>>,
    /// Set when a request was ended by Stop (shared, so a test can look after the fake moved).
    pub ended_by_stop: Arc<AtomicBool>,
}

impl FakeTransport {
    /// A fake answering requests with `streams` in order.
    #[must_use]
    pub fn new(streams: Vec<String>) -> Self {
        Self {
            streams: streams.into(),
            bodies: Vec::new(),
            cancel: None,
            ended_by_stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Waits up to ten seconds for Stop; true when it came.
    fn hold_until_stopped(&self) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            if is_set(self.cancel.as_ref()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }
}

impl SseTransport for FakeTransport {
    fn set_cancel(&mut self, cancel: Arc<AtomicBool>) {
        self.cancel = Some(cancel);
    }

    fn post_stream(
        &mut self,
        body: &str,
        beta: Option<&str>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        if is_set(self.cancel.as_ref()) {
            return Err(STOPPED.into());
        }
        self.bodies
            .push((body.to_string(), beta.map(str::to_string)));
        let stream = self
            .streams
            .pop_front()
            .ok_or_else(|| "FakeTransport has no more scripted streams".to_string())?;
        for line in stream.lines() {
            if line == FAKE_HOLD_UNTIL_STOPPED {
                if self.hold_until_stopped() {
                    self.ended_by_stop.store(true, Ordering::Relaxed);
                    return Err(STOPPED.into());
                }
                continue;
            }
            on_line(line);
        }
        Ok(())
    }
}

/// Builds an SSE stream for tests and the offline eval: `text`, then any `tool_use` calls.
#[must_use]
pub fn sse_script(text: &str, tools: &[(&str, &str, Value)], input: u64, output: u64) -> String {
    let mut lines = Vec::new();
    let mut push = |v: Value| {
        lines.push(format!("event: {}", v["type"].as_str().unwrap_or("")));
        lines.push(format!("data: {v}"));
        lines.push(String::new());
    };
    push(
        json!({"type": "message_start", "message": {"id": "msg_fake", "usage": {"input_tokens": input, "output_tokens": 1}}}),
    );
    push(
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
    );
    push(
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig-0"}}),
    );
    push(json!({"type": "content_block_stop", "index": 0}));
    let mut index = 1;
    if !text.is_empty() {
        push(
            json!({"type": "content_block_start", "index": index, "content_block": {"type": "text", "text": ""}}),
        );
        let mid = text.len() / 2;
        let (a, b) = text.split_at(
            text.char_indices()
                .map(|(i, _)| i)
                .find(|&i| i >= mid)
                .unwrap_or(0),
        );
        for part in [a, b] {
            if !part.is_empty() {
                push(
                    json!({"type": "content_block_delta", "index": index, "delta": {"type": "text_delta", "text": part}}),
                );
            }
        }
        push(json!({"type": "content_block_stop", "index": index}));
        index += 1;
    }
    for (id, name, args) in tools {
        push(
            json!({"type": "content_block_start", "index": index, "content_block": {"type": "tool_use", "id": id, "name": name, "input": {}}}),
        );
        let raw = args.to_string();
        let cut = raw.len() / 2;
        let (a, b) = raw.split_at(cut);
        for part in [a, b] {
            push(
                json!({"type": "content_block_delta", "index": index, "delta": {"type": "input_json_delta", "partial_json": part}}),
            );
        }
        push(json!({"type": "content_block_stop", "index": index}));
        index += 1;
    }
    let stop = if tools.is_empty() {
        "end_turn"
    } else {
        "tool_use"
    };
    push(
        json!({"type": "message_delta", "delta": {"stop_reason": stop}, "usage": {"output_tokens": output}}),
    );
    push(json!({"type": "message_stop"}));
    lines.join("\n")
}

/// Receives each streamed text fragment.
pub type DeltaFn = Box<dyn FnMut(&str) + Send>;

/// Turns streamed Server-Sent Events into one [`ModelTurn`].
#[derive(Default)]
pub struct SseAssembler {
    blocks: BTreeMap<usize, Value>,
    partial: BTreeMap<usize, String>,
    input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
    output_tokens: u64,
    stop_reason: Option<String>,
    error: Option<String>,
    done: bool,
    started: bool,
    streamed_chars: usize,
    on_delta: Option<DeltaFn>,
}

impl SseAssembler {
    /// An assembler that reports each streamed text fragment to `on_delta`.
    #[must_use]
    pub fn with_delta(on_delta: DeltaFn) -> Self {
        Self {
            on_delta: Some(on_delta),
            ..Self::default()
        }
    }

    /// Feeds one response line.
    pub fn feed_line(&mut self, line: &str) {
        let line = line.trim_end_matches('\r');
        if let Some(data) = line.strip_prefix("data:") {
            if let Ok(v) = serde_json::from_str::<Value>(data.trim()) {
                self.event(&v);
            }
        } else if line.trim_start().starts_with('{') {
            // A plain JSON body (an HTTP error answered without a stream).
            if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                self.event(&v);
            }
        }
    }

    fn event(&mut self, v: &Value) {
        let index = v["index"].as_u64().map_or(0, |i| i as usize);
        match v["type"].as_str().unwrap_or("") {
            "message_start" => {
                self.started = true;
                let u = &v["message"]["usage"];
                self.input_tokens = u["input_tokens"].as_u64().unwrap_or(0);
                self.cache_creation_input_tokens =
                    u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
                self.cache_read_input_tokens = u["cache_read_input_tokens"].as_u64().unwrap_or(0);
                self.output_tokens = u["output_tokens"].as_u64().unwrap_or(0);
            }
            "content_block_start" => {
                let mut block = v["content_block"].clone();
                if block["type"] == "tool_use" {
                    block["input"] = json!({});
                    self.partial.insert(index, String::new());
                }
                self.blocks.insert(index, block);
            }
            "content_block_delta" => self.delta(index, &v["delta"]),
            "content_block_stop" => self.stop_block(index),
            "message_delta" => {
                if let Some(r) = v["delta"]["stop_reason"].as_str() {
                    self.stop_reason = Some(r.to_string());
                }
                if let Some(i) = v["usage"]["input_tokens"].as_u64() {
                    self.input_tokens = i;
                }
                if let Some(c) = v["usage"]["cache_creation_input_tokens"].as_u64() {
                    self.cache_creation_input_tokens = c;
                }
                if let Some(r) = v["usage"]["cache_read_input_tokens"].as_u64() {
                    self.cache_read_input_tokens = r;
                }
                if let Some(o) = v["usage"]["output_tokens"].as_u64() {
                    self.output_tokens = o;
                }
            }
            "message_stop" => self.done = true,
            "error" => {
                let msg = v["error"]["message"]
                    .as_str()
                    .unwrap_or("the Claude API reported an error");
                let kind = v["error"]["type"].as_str().unwrap_or("error");
                self.error = Some(format!("{kind}: {msg}"));
            }
            _ => {}
        }
    }

    fn delta(&mut self, index: usize, d: &Value) {
        let Some(block) = self.blocks.get_mut(&index) else {
            return;
        };
        self.streamed_chars += ["text", "thinking", "partial_json"]
            .iter()
            .filter_map(|k| d[*k].as_str())
            .map(str::len)
            .sum::<usize>();
        match d["type"].as_str().unwrap_or("") {
            "text_delta" => {
                let t = d["text"].as_str().unwrap_or("");
                let joined = format!("{}{t}", block["text"].as_str().unwrap_or(""));
                block["text"] = Value::String(joined);
                if let Some(cb) = self.on_delta.as_mut() {
                    cb(t);
                }
            }
            "thinking_delta" => {
                let t = d["thinking"].as_str().unwrap_or("");
                let joined = format!("{}{t}", block["thinking"].as_str().unwrap_or(""));
                block["thinking"] = Value::String(joined);
            }
            "signature_delta" => {
                let t = d["signature"].as_str().unwrap_or("");
                let joined = format!("{}{t}", block["signature"].as_str().unwrap_or(""));
                block["signature"] = Value::String(joined);
            }
            "input_json_delta" => {
                let t = d["partial_json"].as_str().unwrap_or("");
                self.partial.entry(index).or_default().push_str(t);
            }
            _ => {}
        }
    }

    fn stop_block(&mut self, index: usize) {
        let Some(raw) = self.partial.remove(&index) else {
            return;
        };
        let parsed = if raw.trim().is_empty() {
            Ok(json!({}))
        } else {
            serde_json::from_str::<Value>(&raw)
        };
        if let Some(block) = self.blocks.get_mut(&index) {
            block["input"] = match parsed {
                Ok(v) if v.is_object() => v,
                _ => json!({ INVALID_INPUT_KEY: raw }),
            };
        }
    }

    /// What the request was billed so far, once the API accepted it: its input tokens and the
    /// output tokens it reported, or (for a turn ended before it said them) about one per four
    /// characters streamed. `None` before the message started (nothing was billed).
    #[must_use]
    pub fn billed(&self) -> Option<ModelTurn> {
        self.started.then(|| ModelTurn {
            input_tokens: self.input_tokens,
            cache_creation_input_tokens: self.cache_creation_input_tokens,
            cache_read_input_tokens: self.cache_read_input_tokens,
            output_tokens: self
                .output_tokens
                .max(self.streamed_chars.div_ceil(4) as u64),
            ..ModelTurn::default()
        })
    }

    /// The finished turn, or why the stream failed.
    pub fn finish(self) -> Result<ModelTurn, String> {
        if let Some(e) = self.error {
            return Err(e);
        }
        if !self.done {
            return Err("the Claude API stream ended before the message finished".into());
        }
        let raw_content: Vec<Value> = self.blocks.into_values().collect();
        let text = raw_content
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("");
        let tool_calls = raw_content
            .iter()
            .filter(|b| b["type"] == "tool_use")
            .map(|b| ToolCall {
                id: b["id"].as_str().unwrap_or_default().to_string(),
                name: b["name"].as_str().unwrap_or_default().to_string(),
                input: b["input"].clone(),
            })
            .collect();
        let stop_reason = match self.stop_reason.as_deref() {
            Some("tool_use") => StopReason::ToolUse,
            Some("max_tokens") => StopReason::MaxTokens,
            Some("refusal") => StopReason::Refusal,
            _ => StopReason::EndTurn,
        };
        Ok(ModelTurn {
            text,
            tool_calls,
            input_tokens: self.input_tokens,
            cache_creation_input_tokens: self.cache_creation_input_tokens,
            cache_read_input_tokens: self.cache_read_input_tokens,
            output_tokens: self.output_tokens,
            stop_reason,
            raw_content,
        })
    }
}

/// True for models that take `thinking: {type: "adaptive"}` and `output_config.effort`.
#[must_use]
pub fn supports_adaptive(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    !(m.contains("claude-3")
        || m.contains("-4-5")
        || m.contains("-4-1")
        || m.contains("-4-0")
        || m.ends_with("-4")
        || m.contains("haiku-4"))
}

/// Model families that accept the server-side `fallbacks` parameter, newest first. Haiku has
/// no server-side fallback.
pub const FALLBACK_MODELS: [&str; 7] = [
    "fable-5-2",
    "opus-5-6",
    "sonnet-5-6",
    "fable-5-1",
    "opus-5-5",
    "sonnet-5-5",
    "opus-5",
];

/// True for models that accept the server-side `fallbacks` parameter.
#[must_use]
pub fn supports_fallbacks(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    FALLBACK_MODELS.iter().any(|k| m.ends_with(k))
}

fn effort_value(config: &LoopConfig) -> &'static str {
    match config.effort {
        super::assistant_loop::Effort::Low => "low",
        super::assistant_loop::Effort::High => "high",
        super::assistant_loop::Effort::XHigh => {
            if config.model.contains("4-6") {
                "max"
            } else {
                "xhigh"
            }
        }
    }
}

fn image_block(att: &super::assistant_loop::ImageAttachment) -> Value {
    json!({
        "type": "image",
        "source": {"type": "base64", "media_type": att.media_type, "data": att.base64_data}
    })
}

fn message_blocks(m: &TurnMessage) -> Vec<Value> {
    if m.role == "assistant" {
        if !m.raw_blocks.is_empty() {
            return m.raw_blocks.clone();
        }
        let mut out = Vec::new();
        if !m.content.is_empty() {
            out.push(json!({"type": "text", "text": m.content}));
        }
        for c in &m.tool_calls {
            out.push(json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.input}));
        }
        return out;
    }
    let images: Vec<Value> = m.attachments.iter().map(image_block).collect();
    let text = if m.content.is_empty() {
        "(no output)".to_string()
    } else {
        m.content.clone()
    };
    if let Some(id) = &m.tool_use_id {
        let mut content = vec![json!({"type": "text", "text": text})];
        content.extend(images);
        return vec![json!({
            "type": "tool_result",
            "tool_use_id": id,
            "content": content,
            "is_error": m.is_error,
        })];
    }
    let mut out = images;
    out.push(json!({"type": "text", "text": text}));
    out
}

/// Builds the Messages API request body (`stream: true`) for one loop turn.
#[must_use]
pub fn build_request(
    system: &str,
    config: &LoopConfig,
    messages: &[TurnMessage],
    tools: &[Value],
) -> Value {
    let mut api_messages: Vec<Value> = Vec::new();
    for m in messages {
        let role = if m.role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        let blocks = message_blocks(m);
        if blocks.is_empty() {
            continue;
        }
        match api_messages.last_mut() {
            Some(last) if last["role"] == role => {
                if let Some(arr) = last["content"].as_array_mut() {
                    // Tool results lead a user message; plain text follows them.
                    for b in blocks {
                        if b["type"] == "tool_result" {
                            let at = arr
                                .iter()
                                .position(|x| x["type"] != "tool_result")
                                .unwrap_or(arr.len());
                            arr.insert(at, b);
                        } else {
                            arr.push(b);
                        }
                    }
                }
            }
            _ => api_messages.push(json!({"role": role, "content": blocks})),
        }
    }
    let tools: Vec<Value> = tools
        .iter()
        .map(|t| {
            let mut t = t.clone();
            t["eager_input_streaming"] = Value::Bool(true);
            t
        })
        .collect();
    let mut body = json!({
        "model": config.model,
        "max_tokens": config.max_tokens.unwrap_or(MAX_TOKENS),
        "stream": true,
        "system": [{"type": "text", "text": system, "cache_control": {"type": "ephemeral"}}],
        "messages": api_messages,
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
    }
    if supports_adaptive(&config.model) {
        body["thinking"] = json!({"type": "adaptive"});
        body["output_config"] = json!({"effort": effort_value(config)});
    }
    if supports_fallbacks(&config.model) {
        body["fallbacks"] = json!("default");
    }
    body
}

/// [`ModelClient`] streaming turns from the Messages API through an [`SseTransport`].
pub struct AnthropicClient<T: SseTransport> {
    /// The transport (curl in the app, a fake in tests).
    pub transport: T,
    on_delta: Option<DeltaFn>,
    spent: Option<ModelTurn>,
}

impl<T: SseTransport> AnthropicClient<T> {
    /// A client over `transport`.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            on_delta: None,
            spent: None,
        }
    }

    /// Reports streamed text fragments to `f` as they arrive.
    pub fn on_delta(&mut self, f: impl FnMut(&str) + Send + 'static) {
        self.on_delta = Some(Box::new(f));
    }
}

impl<T: SseTransport> ModelClient for AnthropicClient<T> {
    fn step(
        &mut self,
        system_prompt: &str,
        config: &LoopConfig,
        messages: &[TurnMessage],
        tools: &[Value],
    ) -> Result<ModelTurn, String> {
        let body = build_request(system_prompt, config, messages, tools);
        let beta = supports_fallbacks(&config.model).then_some(FALLBACK_BETA);
        let text = serde_json::to_string(&body).map_err(|e| e.to_string())?;
        let mut asm = match self.on_delta.take() {
            Some(cb) => SseAssembler::with_delta(cb),
            None => SseAssembler::default(),
        };
        let sent = self
            .transport
            .post_stream(&text, beta, &mut |line| asm.feed_line(line));
        self.on_delta = asm.on_delta.take();
        let billed = asm.billed();
        let turn = asm.finish();
        match (sent, turn) {
            (_, Ok(turn)) => Ok(turn),
            (Err(e), Err(_)) | (Ok(()), Err(e)) => {
                self.spent = billed;
                Err(self.transport.redact_error(&e))
            }
        }
    }

    fn set_cancel(&mut self, cancel: Arc<AtomicBool>) {
        self.transport.set_cancel(cancel);
    }

    fn take_spent(&mut self) -> Option<ModelTurn> {
        self.spent.take()
    }
}

#[cfg(test)]
#[path = "assistant_anthropic_tests.rs"]
mod tests;

#[cfg(test)]
mod redaction_tests {
    use super::{CurlTransport, SseTransport};

    #[test]
    fn curl_transport_redacts_api_key_in_error_messages() {
        let secret = "example-test-token-987654321";
        let transport = CurlTransport::new(secret);
        let raw = format!("authentication_error: invalid x-api-key {secret}");
        let scrubbed = transport.redact_error(&raw);
        assert!(scrubbed.contains("<redacted>"), "{scrubbed}");
        assert!(!scrubbed.contains(secret), "{scrubbed}");
    }
}
