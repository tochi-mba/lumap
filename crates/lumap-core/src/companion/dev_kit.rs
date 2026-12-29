//! Developer-kit building blocks for `lumap.companion.v1`:
//! - Rights-filtered Server-Sent Events (SSE) formatting for the live event stream.
//! - Owner-approved custom tools (loopback/HTTPS webhook or local command).
//! - Custom OpenAI-compatible chat endpoint configuration and watched system-prompt tracker.
//! - Offline drawn-room test bench (`run_bench`) that needs no projector or live hardware.

use super::{
    command_right_with, CompanionAsker, CompanionEvent, CompanionEventKind, CompanionRight,
    RightContext,
};
use crate::command::Command;
use crate::project::is_valid_id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// SSE keepalive comment sent while no new events arrive.
pub const SSE_KEEPALIVE: &str = ": keepalive\n\n";

/// Returns `true` when `asker` is allowed to receive `event` on the live event stream.
///
/// Guests never receive private speech, notifications, vision changes, or room-edit logs.
#[must_use]
pub const fn event_allowed_for(asker: CompanionAsker, event: &CompanionEvent) -> bool {
    if !asker.is_guest() {
        return true;
    }
    matches!(
        event.kind,
        CompanionEventKind::PersonEntered
            | CompanionEventKind::PersonLeft
            | CompanionEventKind::SpeechFinished
    )
}

/// Formats one [`CompanionEvent`] as an SSE frame when allowed for `asker`.
#[must_use]
pub fn format_sse_event(asker: CompanionAsker, event: &CompanionEvent) -> Option<String> {
    if !event_allowed_for(asker, event) {
        return None;
    }
    let json = serde_json::to_string(event).ok()?;
    let kind_name = event_kind_name(event.kind);
    Some(format!(
        "id: {}\nevent: {kind_name}\ndata: {json}\n\n",
        event.seq
    ))
}

/// Formats all events strictly after `since` that `asker` is allowed to receive.
#[must_use]
pub fn format_sse_batch(
    asker: CompanionAsker,
    events: &[CompanionEvent],
    since: u64,
) -> Vec<String> {
    events
        .iter()
        .filter(|ev| ev.seq > since)
        .filter_map(|ev| format_sse_event(asker, ev))
        .collect()
}

const fn event_kind_name(kind: CompanionEventKind) -> &'static str {
    match kind {
        CompanionEventKind::PersonEntered => "person_entered",
        CompanionEventKind::PersonLeft => "person_left",
        CompanionEventKind::PlacementClamped => "placement_clamped",
        CompanionEventKind::Notification => "notification",
        CompanionEventKind::SpeechFinished => "speech_finished",
        CompanionEventKind::VisionChanged => "vision_changed",
        CompanionEventKind::UserSpeech => "user_speech",
        CompanionEventKind::AmbientChanged => "ambient_changed",
        CompanionEventKind::UserMessage => "user_message",
    }
}

/// Kind of developer-supplied companion tool (for example reading a family calendar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OwnToolKind {
    /// HTTP webhook (HTTPS anywhere, or plain HTTP only on `127.0.0.1` / `localhost`).
    Webhook {
        /// Target URL.
        url: String,
    },
    /// Local command approved by name by the room owner.
    LocalCommand {
        /// Executable name or path.
        command: String,
        /// Fixed default arguments passed before tool input.
        #[serde(default)]
        args: Vec<String>,
    },
}

/// One developer-defined companion tool registered with explicit owner approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnTool {
    /// Plain identifier (`letters`, `digits`, `-`, `_`).
    pub name: String,
    /// Short human-readable summary shown during approval.
    pub description: String,
    /// Execution backend (webhook or local command).
    pub target: OwnToolKind,
    /// Must be explicitly granted by the owner by name before execution is allowed.
    #[serde(default)]
    pub approved_by_owner: bool,
}

/// Registry of developer-defined companion tools enforcing explicit owner approval.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OwnToolRegistry {
    tools: BTreeMap<String, OwnTool>,
}

impl OwnToolRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a tool (always unapproved initially until [`Self::approve`] is called).
    pub fn register(&mut self, mut tool: OwnTool) -> Result<(), &'static str> {
        if !is_valid_id(&tool.name) {
            return Err("Tool name must use plain letters, digits, '-' or '_'.");
        }
        if tool.description.trim().is_empty() {
            return Err("Describe what this tool does before adding it.");
        }
        match &tool.target {
            OwnToolKind::Webhook { url } => {
                if !is_safe_endpoint_url(url) {
                    return Err("Webhook must use HTTPS, or plain HTTP on localhost only.");
                }
            }
            OwnToolKind::LocalCommand { command, .. } => {
                if command.trim().is_empty() {
                    return Err("Local command cannot be empty.");
                }
            }
        }
        tool.approved_by_owner = false;
        self.tools.insert(tool.name.clone(), tool);
        Ok(())
    }

    /// Explicitly approves a registered tool by name (owner action).
    pub fn approve(&mut self, name: &str) -> Result<(), &'static str> {
        let Some(tool) = self.tools.get_mut(name) else {
            return Err("No custom tool with that name.");
        };
        tool.approved_by_owner = true;
        Ok(())
    }

    /// Revokes owner approval for `name`.
    pub fn revoke(&mut self, name: &str) -> bool {
        self.tools.get_mut(name).is_some_and(|t| {
            t.approved_by_owner = false;
            true
        })
    }

    /// Returns the tool when registered and approved by the owner.
    pub fn check_callable(&self, name: &str) -> Result<&OwnTool, &'static str> {
        let Some(tool) = self.tools.get(name) else {
            return Err("Unknown custom tool.");
        };
        if !tool.approved_by_owner {
            return Err("This custom tool needs the owner's approval before it can run.");
        }
        Ok(tool)
    }

    /// Number of registered tools.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// True when no custom tools are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

/// Custom OpenAI-compatible chat endpoint configuration (local model or remote HTTPS API).
///
/// Never stores a raw API key: only the name of an environment variable holding it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainEndpoint {
    /// Base URL such as `http://127.0.0.1:11434/v1` or `https://api.example.com/v1`.
    pub base_url: String,
    /// Model name sent in chat-completion requests.
    pub model: String,
    /// Environment variable name holding the bearer token (empty for keyless local models).
    #[serde(default)]
    pub api_key_env: String,
    /// Request timeout in seconds (`5..=180`).
    #[serde(default = "default_brain_timeout")]
    pub timeout_secs: u16,
}

const fn default_brain_timeout() -> u16 {
    45
}

impl BrainEndpoint {
    /// Validates endpoint security and ensures no raw API secret is saved in config.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !is_safe_endpoint_url(&self.base_url) {
            return Err("Model endpoint must use HTTPS, or plain HTTP on localhost only.");
        }
        if self.model.trim().is_empty() {
            return Err("Model name cannot be empty.");
        }
        let env = self.api_key_env.trim();
        if !env.is_empty()
            && (env.starts_with("sk-")
                || !env
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_'))
        {
            return Err("Give an environment variable name, never a raw API key.");
        }
        if !(5..=180).contains(&self.timeout_secs) {
            return Err("Timeout must be between 5 and 180 seconds.");
        }
        Ok(())
    }
}

/// Tracks a watched system-prompt text file without performing I/O inside `lumap-core`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemPromptWatch {
    /// File path shown in diagnostics and settings.
    pub path: String,
    content: String,
    hash: u64,
}

impl SystemPromptWatch {
    /// Starts watching `path` with initial text `initial`.
    #[must_use]
    pub fn new(path: impl Into<String>, initial: impl Into<String>) -> Self {
        let content = initial.into();
        let hash = fnv1a_64(content.as_bytes());
        Self {
            path: path.into(),
            content,
            hash,
        }
    }

    /// Current system prompt text.
    #[must_use]
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Feeds newly read text from disk; returns `true` only when the prompt changed.
    pub fn reload(&mut self, next: &str) -> bool {
        let next_hash = fnv1a_64(next.as_bytes());
        if next_hash == self.hash && next == self.content {
            return false;
        }
        self.content = next.to_owned();
        self.hash = next_hash;
        true
    }
}

/// One turn replayed by the offline companion test bench (`lumap companion --bench`).
#[derive(Debug, Clone, PartialEq)]
pub struct BenchTurn {
    /// Input sentence or recorded evening line.
    pub user_text: String,
    /// Who asked.
    pub asker: CompanionAsker,
    /// Command the companion proposed.
    pub command: Command,
    /// Context for right evaluation (current volume, person target, estimated cost).
    pub context: RightContext,
}

/// Outcome of one replayed turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchOutcome {
    /// Allowed immediately under [`CompanionRight::DoesIt`].
    Allowed,
    /// Would ask the owner first under [`CompanionRight::AsksFirst`].
    AskedFirst,
    /// Refused with a plain-English reason.
    Refused(&'static str),
}

/// Result row for one replayed bench turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchEntry {
    /// 1-based turn number.
    pub turn: usize,
    /// Input text.
    pub user_text: String,
    /// Asker attribution.
    pub asker: CompanionAsker,
    /// Resulting policy decision.
    pub outcome: BenchOutcome,
}

/// Summary of an offline companion test-bench run (no projector required).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchReport {
    /// Per-turn outcomes in order.
    pub entries: Vec<BenchEntry>,
    /// Turns allowed immediately.
    pub allowed: usize,
    /// Turns held for owner confirmation.
    pub asked_first: usize,
    /// Turns refused.
    pub refused: usize,
}

impl BenchReport {
    /// Plain-text report printed by `lumap companion --bench`.
    #[must_use]
    pub fn format_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "Companion bench (no projector): {} turns ({} allowed, {} asked first, {} refused)",
            self.entries.len(),
            self.allowed,
            self.asked_first,
            self.refused
        );
        for e in &self.entries {
            let status = match e.outcome {
                BenchOutcome::Allowed => "ALLOWED".to_owned(),
                BenchOutcome::AskedFirst => "ASKS FIRST".to_owned(),
                BenchOutcome::Refused(why) => format!("REFUSED: {why}"),
            };
            let _ = writeln!(
                out,
                "  #{:02} [{}] {:?} -> {}",
                e.turn,
                e.asker.label(),
                e.user_text,
                status
            );
        }
        out
    }
}

/// Runs a sequence of turns against the single rights table without a projector or camera.
#[must_use]
pub fn run_bench(turns: &[BenchTurn]) -> BenchReport {
    let mut entries = Vec::with_capacity(turns.len());
    let (mut allowed, mut asked_first, mut refused) = (0usize, 0usize, 0usize);
    for (idx, t) in turns.iter().enumerate() {
        let outcome = if t.asker.is_guest() {
            refused += 1;
            BenchOutcome::Refused("guests may ask questions only, never change the room")
        } else {
            match command_right_with(&t.command, &t.context) {
                CompanionRight::DoesIt => {
                    allowed += 1;
                    BenchOutcome::Allowed
                }
                CompanionRight::AsksFirst => {
                    asked_first += 1;
                    BenchOutcome::AskedFirst
                }
                CompanionRight::Never => {
                    refused += 1;
                    BenchOutcome::Refused("this action is never allowed to the companion")
                }
            }
        };
        entries.push(BenchEntry {
            turn: idx + 1,
            user_text: t.user_text.clone(),
            asker: t.asker,
            outcome,
        });
    }
    BenchReport {
        entries,
        allowed,
        asked_first,
        refused,
    }
}

fn is_safe_endpoint_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    if u.starts_with("https://") && u.len() > "https://".len() {
        return true;
    }
    if let Some(rest) = u.strip_prefix("http://") {
        let host = rest.split(['/', ':', '?']).next().unwrap_or("");
        return matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    }
    false
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01B3);
    }
    hash
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::params::ParamValue;

    #[test]
    fn sse_stream_filters_by_rights_and_formats_frames() {
        let private_ev = CompanionEvent {
            seq: 1,
            kind: CompanionEventKind::Notification,
            at_s: 1.0,
            message: "private".into(),
            position: None,
            data: None,
        };
        let public_ev = CompanionEvent {
            seq: 2,
            kind: CompanionEventKind::PersonEntered,
            at_s: 2.0,
            message: "entered".into(),
            position: Some([0.5, 0.5]),
            data: None,
        };
        assert!(format_sse_event(CompanionAsker::GuestPhone, &private_ev).is_none());
        let guest_ok = format_sse_event(CompanionAsker::GuestPhone, &public_ev).unwrap();
        assert!(guest_ok.starts_with("id: 2\nevent: person_entered\ndata: "));
        assert!(guest_ok.ends_with("\n\n"));

        let batch = format_sse_batch(
            CompanionAsker::OutsideAi,
            &[private_ev, public_ev],
            1,
        );
        assert_eq!(batch.len(), 1);
        assert!(batch[0].contains("person_entered"));
    }

    #[test]
    fn own_tools_require_owner_approval_and_safe_webhook_urls() {
        let mut reg = OwnToolRegistry::new();
        assert!(reg
            .register(OwnTool {
                name: "bad_hook".into(),
                description: "unsafe remote http".into(),
                target: OwnToolKind::Webhook {
                    url: "http://example.com/hook".into(),
                },
                approved_by_owner: true,
            })
            .is_err());

        reg.register(OwnTool {
            name: "family_calendar".into(),
            description: "Reads today's family calendar".into(),
            target: OwnToolKind::Webhook {
                url: "http://127.0.0.1:9000/calendar".into(),
            },
            approved_by_owner: true, // Ignored until explicit approve()
        })
        .unwrap();
        assert!(reg.check_callable("family_calendar").is_err());
        reg.approve("family_calendar").unwrap();
        assert!(reg.check_callable("family_calendar").is_ok());
        assert!(reg.revoke("family_calendar"));
        assert!(reg.check_callable("family_calendar").is_err());
    }

    #[test]
    fn brain_endpoint_and_prompt_watch_stay_safe_and_detect_reloads() {
        let local = BrainEndpoint {
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: "llama3.2".into(),
            api_key_env: String::new(),
            timeout_secs: 45,
        };
        assert!(local.validate().is_ok());

        let leaked = BrainEndpoint {
            base_url: "https://api.example.com/v1".into(),
            model: "custom".into(),
            api_key_env: "sk-ant-secret".into(),
            timeout_secs: 45,
        };
        assert!(leaked.validate().is_err());

        let remote_http = BrainEndpoint {
            base_url: "http://example.com/v1".into(),
            ..local
        };
        assert!(remote_http.validate().is_err());

        let mut watch = SystemPromptWatch::new("prompt.txt", "Be calm.");
        assert!(!watch.reload("Be calm."));
        assert!(watch.reload("Be cheerful."));
        assert_eq!(watch.content(), "Be cheerful.");
    }

    #[test]
    fn bench_replays_turns_and_reports_allowed_asked_and_refused() {
        let turns = vec![
            BenchTurn {
                user_text: "dim the logo".into(),
                asker: CompanionAsker::OutsideAi,
                command: Command::SetParam {
                    address: "/surface/logo/opacity".into(),
                    value: ParamValue::Number(0.5),
                },
                context: RightContext::default(),
            },
            BenchTurn {
                user_text: "rename surface a to b".into(),
                asker: CompanionAsker::OutsideAi,
                command: Command::RenameSurface {
                    old: "a".into(),
                    new: "b".into(),
                },
                context: RightContext::default(),
            },
            BenchTurn {
                user_text: "save the show".into(),
                asker: CompanionAsker::OutsideAi,
                command: Command::Save,
                context: RightContext::default(),
            },
            BenchTurn {
                user_text: "guest dim".into(),
                asker: CompanionAsker::GuestPhone,
                command: Command::SetParam {
                    address: "/surface/logo/opacity".into(),
                    value: ParamValue::Number(0.2),
                },
                context: RightContext::default(),
            },
        ];
        let report = run_bench(&turns);
        assert_eq!((report.allowed, report.asked_first, report.refused), (1, 1, 2));
        let text = report.format_text();
        assert!(text.contains("ALLOWED"));
        assert!(text.contains("ASKS FIRST"));
        assert!(text.contains("REFUSED:"));
    }
}
