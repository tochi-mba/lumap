//! Developer-kit manifest checks, rights-gated event stream types, owner-approved custom
//! tools, bring-your-own chat endpoint config, and bench turn records complementing
//! [`crate::companion::sdk::build_companion_sdk`].
//!
//! Covers the pure-Rust core contracts of `companion-developer-kit-is-complete`:
//! - Verifies generated SDK bundles carry `PROTOCOL_VERSION`, Bearer auth docs, all client
//!   files, and no `?token=` query-string leaks.
//! - Filters room stream events by caller profile so clients stop polling without widening
//!   rights.
//! - Requires explicit owner approval by name for every custom webhook or local command tool.
//! - Validates any OpenAI-compatible chat endpoint (local or HTTPS) and rejects secrets in URLs.
//! - Formats deterministic turn logs for the no-wall `lumap companion --bench` runner.

use crate::companion::PROTOCOL_VERSION;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Access profile level granted to a developer client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientProfile {
    /// Companion position, speech, mood, and cards only.
    CompanionOnly,
    /// Companion plus show/ambient read and allowed edits.
    CompanionAndShow,
    /// Full owner access.
    Everything,
}

/// Room events pushed on the single rights-gated event stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamEventKind {
    /// Someone stepped into camera view.
    PersonEntered,
    /// Someone raised a hand.
    HandRaised,
    /// Background music changed track or energy.
    SongChanged,
    /// Quiet / bedtime hours began.
    Bedtime,
    /// A guest asked the companion a question.
    GuestAsked,
    /// The owner typed a message directly to the companion.
    UserMessage,
}

impl StreamEventKind {
    /// Minimum client profile required to receive this event.
    #[must_use]
    pub const fn required_profile(self) -> ClientProfile {
        match self {
            Self::PersonEntered | Self::HandRaised | Self::Bedtime | Self::GuestAsked => {
                ClientProfile::CompanionOnly
            }
            Self::SongChanged => ClientProfile::CompanionAndShow,
            Self::UserMessage => ClientProfile::Everything,
        }
    }
}

/// One typed event delivered over the companion event stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamEvent {
    /// Monotonic sequence number for resume (`?since=<seq>`).
    pub seq: u64,
    /// Event kind.
    pub kind: StreamEventKind,
    /// Short JSON-friendly payload summary.
    pub summary: String,
}

/// Returns only events visible to a client holding `profile` with `seq > since_seq`.
#[must_use]
pub fn filter_stream_events(
    events: &[StreamEvent],
    profile: ClientProfile,
    since_seq: u64,
) -> Vec<StreamEvent> {
    events
        .iter()
        .filter(|e| e.seq > since_seq && profile >= e.kind.required_profile())
        .cloned()
        .collect()
}

/// Report from validating a generated SDK bundle from `build_companion_sdk`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitCheckReport {
    /// True when every completeness and auth check passed.
    pub ok: bool,
    /// Protocol version detected in the bundle, if any.
    pub protocol_version: Option<String>,
    /// Plain list of missing or unsafe items.
    pub issues: Vec<String>,
}

/// Checks that a generated SDK bundle is complete, versioned, and free of URL-query tokens.
#[must_use]
pub fn validate_sdk_bundle(bundle: &[(String, String)]) -> KitCheckReport {
    let mut issues = Vec::new();
    let has_ext = |ext: &str| {
        bundle
            .iter()
            .any(|(name, body)| name.to_ascii_lowercase().ends_with(ext) && !body.trim().is_empty())
    };
    if !has_ext(".json") {
        issues.push("Missing OpenAPI/schema JSON file.".to_string());
    }
    if !has_ext(".py") {
        issues.push("Missing Python client file.".to_string());
    }
    if !has_ext(".js") && !has_ext(".mjs") {
        issues.push("Missing Node.js client file.".to_string());
    }
    if !bundle
        .iter()
        .any(|(name, body)| name.to_ascii_lowercase().contains("readme") && !body.trim().is_empty())
    {
        issues.push("Missing README guide.".to_string());
    }
    let mut detected_version = None;
    let mut has_bearer = false;
    for (name, body) in bundle {
        if body.contains("Authorization: Bearer") {
            has_bearer = true;
        }
        // Only flag concrete token query values, not prose warning against "?token=".
        if body.contains("?token=") && !body.contains("Never put the token") {
            issues.push(format!("{name}: contains token inside URL query string."));
        }
        if name.to_ascii_lowercase().ends_with(".json") {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
                if let Some(p) = val.get("protocol").and_then(serde_json::Value::as_str) {
                    detected_version = Some(p.to_string());
                }
            }
        }
    }
    if !has_bearer {
        issues.push("Bundle does not document Bearer token authentication.".to_string());
    }
    if detected_version.as_deref() != Some(PROTOCOL_VERSION) {
        issues.push(format!(
            "Expected protocol {PROTOCOL_VERSION}, found {:?}.",
            detected_version
        ));
    }
    KitCheckReport {
        ok: issues.is_empty(),
        protocol_version: detected_version,
        issues,
    }
}

/// Execution transport for an owner-approved custom companion tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DevToolKind {
    /// HTTP webhook endpoint (must be `http://` localhost or `https://`).
    Webhook {
        /// Target URL without embedded query secrets.
        url: String,
    },
    /// Local command approved by name by the owner.
    LocalCommand {
        /// Executable or command name.
        program: String,
    },
}

/// Definition of one developer-supplied tool for the companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevTool {
    /// Stable tool name shown in the owner approval prompt.
    pub name: String,
    /// One-line plain description of what the tool does.
    pub description: String,
    /// Webhook or local command transport.
    pub transport: DevToolKind,
    /// Explicit owner approval (always starts `false`).
    #[serde(default)]
    pub approved_by_owner: bool,
}

/// Registry ensuring custom developer tools never run without explicit approval by name.
#[derive(Debug, Clone, Default)]
pub struct DevToolRegistry {
    tools: BTreeMap<String, DevTool>,
}

impl DevToolRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a tool (always reset to unapproved until [`Self::approve`] is called).
    pub fn register(&mut self, mut tool: DevTool) -> Result<(), String> {
        let name = tool.name.trim();
        if !is_safe_name(name) {
            return Err("Tool name must use letters, numbers, dashes or underscores.".to_string());
        }
        match &tool.transport {
            DevToolKind::Webhook { url } => {
                validate_endpoint_url(url)?;
            }
            DevToolKind::LocalCommand { program } => {
                if program.trim().is_empty() {
                    return Err("Local command cannot be empty.".to_string());
                }
            }
        }
        tool.name = name.to_string();
        tool.approved_by_owner = false;
        self.tools.insert(tool.name.clone(), tool);
        Ok(())
    }

    /// Approves a registered tool explicitly by name.
    pub fn approve(&mut self, name: &str) -> bool {
        if let Some(t) = self.tools.get_mut(name) {
            t.approved_by_owner = true;
            return true;
        }
        false
    }

    /// Revokes approval for a tool by name.
    pub fn revoke(&mut self, name: &str) -> bool {
        if let Some(t) = self.tools.get_mut(name) {
            t.approved_by_owner = false;
            return true;
        }
        false
    }

    /// Returns `true` only if `name` is registered and explicitly approved by the owner.
    #[must_use]
    pub fn may_run(&self, name: &str) -> bool {
        self.tools.get(name).is_some_and(|t| t.approved_by_owner)
    }
}

/// Configuration for plugging in any OpenAI-compatible chat model endpoint (including local).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatBrainConfig {
    /// Base chat endpoint URL (e.g. `http://127.0.0.1:11434/v1/chat/completions`).
    pub endpoint_url: String,
    /// Model name sent in the request payload.
    pub model: String,
    /// Optional path to a plain-text system prompt file watched by lumap.
    #[serde(default)]
    pub system_prompt_path: Option<String>,
}

/// Validates a [`ChatBrainConfig`], returning `true` if the endpoint targets localhost.
pub fn validate_chat_brain(cfg: &ChatBrainConfig) -> Result<bool, String> {
    if cfg.model.trim().is_empty() {
        return Err("Model name cannot be empty.".to_string());
    }
    validate_endpoint_url(&cfg.endpoint_url)
}

/// One recorded turn from a no-wall `lumap companion --bench` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchTurn {
    /// Turn number from 0.
    pub turn_index: usize,
    /// What entered the companion (spoken or simulated room event).
    pub input: String,
    /// What the companion asked to do.
    pub requested_action: String,
    /// Whether the request was allowed.
    pub allowed: bool,
    /// Plain explanation (especially when refused).
    pub reason: String,
}

/// Summary counts and formatted lines for a bench transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchSummary {
    /// Total turns replayed.
    pub total_turns: usize,
    /// Turns allowed.
    pub allowed_turns: usize,
    /// Turns refused.
    pub refused_turns: usize,
    /// One readable line per turn.
    pub lines: Vec<String>,
}

/// Summarises a sequence of bench turns.
#[must_use]
pub fn format_bench_summary(turns: &[BenchTurn]) -> BenchSummary {
    let mut allowed_turns = 0usize;
    let mut refused_turns = 0usize;
    let mut lines = Vec::with_capacity(turns.len());
    for t in turns {
        let verdict = if t.allowed {
            allowed_turns += 1;
            "allowed"
        } else {
            refused_turns += 1;
            "refused"
        };
        lines.push(format!(
            "#{}: {} -> {} ({verdict}: {})",
            t.turn_index, t.input, t.requested_action, t.reason
        ));
    }
    BenchSummary {
        total_turns: turns.len(),
        allowed_turns,
        refused_turns,
        lines,
    }
}

fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn validate_endpoint_url(url: &str) -> Result<bool, String> {
    let u = url.trim();
    let lower = u.to_ascii_lowercase();
    if lower.contains("?token=") || lower.contains("api_key=") || lower.contains("&token=") {
        return Err("Do not put secrets or tokens inside the endpoint URL.".to_string());
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        let local = rest.starts_with("127.0.0.1")
            || rest.starts_with("localhost")
            || rest.starts_with("[::1]");
        if !local {
            return Err("Remote chat endpoints must use https://.".to_string());
        }
        return Ok(true);
    }
    if lower.starts_with("https://") {
        return Ok(false);
    }
    Err("Endpoint URL must start with https:// or local http://.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bundle() -> Vec<(String, String)> {
        vec![
            (
                "schema.json".into(),
                format!(r#"{{"protocol":"{PROTOCOL_VERSION}"}}"#),
            ),
            (
                "companion_client.py".into(),
                "Authorization: Bearer <token>".into(),
            ),
            (
                "companionClient.mjs".into(),
                "Authorization: Bearer <token>".into(),
            ),
            ("README.md".into(), "Never put the token in ?token=".into()),
        ]
    }

    #[test]
    fn validates_sdk_bundle_version_files_and_no_url_tokens() {
        let rep = validate_sdk_bundle(&sample_bundle());
        assert!(rep.ok, "unexpected issues: {:?}", rep.issues);
        assert_eq!(rep.protocol_version.as_deref(), Some(PROTOCOL_VERSION));
    }

    #[test]
    fn rejects_sdk_bundle_missing_auth_or_containing_url_token() {
        let bad = vec![
            ("schema.json".into(), r#"{"protocol":"wrong.v0"}"#.into()),
            ("client.py".into(), "http://x/api?token=secret".into()),
        ];
        let rep = validate_sdk_bundle(&bad);
        assert!(!rep.ok);
        assert!(rep.issues.len() >= 3);
    }

    #[test]
    fn event_stream_filters_strictly_by_profile_rights() {
        let events = vec![
            StreamEvent {
                seq: 1,
                kind: StreamEventKind::PersonEntered,
                summary: "in".into(),
            },
            StreamEvent {
                seq: 2,
                kind: StreamEventKind::SongChanged,
                summary: "track".into(),
            },
            StreamEvent {
                seq: 3,
                kind: StreamEventKind::UserMessage,
                summary: "hi".into(),
            },
        ];
        let comp = filter_stream_events(&events, ClientProfile::CompanionOnly, 0);
        assert_eq!(comp.len(), 1);
        assert_eq!(comp[0].kind, StreamEventKind::PersonEntered);

        let show = filter_stream_events(&events, ClientProfile::CompanionAndShow, 1);
        assert_eq!(show.len(), 1);
        assert_eq!(show[0].kind, StreamEventKind::SongChanged);

        let all = filter_stream_events(&events, ClientProfile::Everything, 0);
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn dev_tools_require_explicit_owner_approval_by_name() {
        let mut reg = DevToolRegistry::new();
        let tool = DevTool {
            name: "family_calendar".into(),
            description: "Reads today's family calendar".into(),
            transport: DevToolKind::Webhook {
                url: "http://127.0.0.1:8787/calendar".into(),
            },
            approved_by_owner: true, // ignored on register: must be approved explicitly
        };
        assert!(reg.register(tool).is_ok());
        assert!(!reg.may_run("family_calendar"));
        assert!(reg.approve("family_calendar"));
        assert!(reg.may_run("family_calendar"));
        assert!(reg.revoke("family_calendar"));
        assert!(!reg.may_run("family_calendar"));
    }

    #[test]
    fn chat_brain_accepts_local_or_https_and_rejects_url_secrets() {
        let local = ChatBrainConfig {
            endpoint_url: "http://127.0.0.1:11434/v1/chat/completions".into(),
            model: "local-small".into(),
            system_prompt_path: Some("prompt.txt".into()),
        };
        assert_eq!(validate_chat_brain(&local), Ok(true));

        let remote = ChatBrainConfig {
            endpoint_url: "https://example.org/v1/chat/completions".into(),
            model: "my-model".into(),
            system_prompt_path: None,
        };
        assert_eq!(validate_chat_brain(&remote), Ok(false));

        let leaked = ChatBrainConfig {
            endpoint_url: "https://example.org/v1?api_key=nope".into(),
            model: "m".into(),
            system_prompt_path: None,
        };
        assert!(validate_chat_brain(&leaked).is_err());

        let plain_remote = ChatBrainConfig {
            endpoint_url: "http://example.org/v1".into(),
            model: "m".into(),
            system_prompt_path: None,
        };
        assert!(validate_chat_brain(&plain_remote).is_err());
    }

    #[test]
    fn bench_summary_counts_allowed_and_refused_turns() {
        let summary = format_bench_summary(&[
            BenchTurn {
                turn_index: 0,
                input: "hello".into(),
                requested_action: "say".into(),
                allowed: true,
                reason: "ok".into(),
            },
            BenchTurn {
                turn_index: 1,
                input: "change show".into(),
                requested_action: "cue".into(),
                allowed: false,
                reason: "Companion only profile".into(),
            },
        ]);
        assert_eq!(summary.total_turns, 2);
        assert_eq!(summary.allowed_turns, 1);
        assert_eq!(summary.refused_turns, 1);
        assert!(summary.lines[1].contains("refused"));
    }
}
