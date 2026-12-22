//! MCP capability profiles and the tools generated from the canonical [`Command`] / [`Query`](lumap_core::command::Query)
//! schemas, so every command the bus lets the MCP actor run is a tool with its real input schema.
//!
//! - `companion`: the AI Companion tools only (the default, as before).
//! - `show`: plus read-only queries and the commands that are safe while a show runs.
//! - `studio`: plus every other command the MCP actor is authorized for.

use crate::web::{RemoteCommand, RemoteState};
use lumap_core::command::{
    command_examples, command_schema_json, query_schema_json, variant_name, Actor, Command,
    LivePolicy, Risk,
};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Prefix of generated command tools (`lumap_set_param`, `lumap_go_cue`, ...).
pub const COMMAND_PREFIX: &str = "lumap_";

/// How long the MCP thread waits for the editor to execute a bus command.
pub const BUS_TIMEOUT: Duration = Duration::from_secs(3);

/// What a client is told when the editor did not execute a bus command within 3 seconds.
pub const BUS_NO_ANSWER: &str = "lumap did not answer within 3 seconds: the editor is busy or \
                                 not running. Try again.";

/// What a program is told when the person at the computer has paused other programs.
pub const PAUSED: &str = "Paused at the editor: you can look, but nothing you ask for changes \
                          anything until the person there presses Resume.";

/// Whether the published state says the person has paused other programs. The editor refuses
/// what still arrives; this is for answering truthfully the calls that do not wait for it.
pub(crate) fn paused(state: &RemoteState) -> bool {
    state
        .companion
        .as_ref()
        .is_some_and(|c| c["paused_at_editor"] == json!(true))
}

static NEXT_BUS_ID: AtomicU64 = AtomicU64::new(1);

/// A bus command waiting for the editor thread: answer it with [`BusRequest::reply`].
#[derive(Debug, Clone)]
pub struct BusRequest {
    /// Which request this is (two requests are equal only when they are the same one).
    pub id: u64,
    /// The command to execute.
    pub command: Command,
    reply: Sender<Result<Value, String>>,
}

impl PartialEq for BusRequest {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.command == other.command
    }
}

impl BusRequest {
    /// A request for `command` and the receiver its execution outcome arrives on.
    #[must_use]
    pub fn new(command: Command) -> (Self, Receiver<Result<Value, String>>) {
        let (reply, answer) = channel();
        let id = NEXT_BUS_ID.fetch_add(1, Ordering::Relaxed);
        (Self { id, command, reply }, answer)
    }

    /// Sends the execution outcome back to the waiting MCP call (dropped if it already gave up).
    pub fn reply(self, answer: Result<Value, String>) {
        let _ = self.reply.send(answer);
    }
}

/// The waiting half of an MCP bus command: the JSON-RPC id to answer and the outcome receiver.
#[derive(Debug, Clone)]
pub struct BusWait {
    rpc_id: Value,
    answer: Arc<Mutex<Receiver<Result<Value, String>>>>,
}

impl BusWait {
    /// Waits up to `timeout` for the editor's execution outcome and builds the JSON-RPC response.
    #[must_use]
    pub fn finish(&self, timeout: Duration) -> Value {
        let got = self
            .answer
            .lock()
            .map_err(|_| RecvTimeoutError::Disconnected)
            .and_then(|rx| rx.recv_timeout(timeout));
        let result = match got {
            Ok(Ok(answer)) => {
                let text = serde_json::to_string_pretty(&answer).unwrap_or_else(|_| "{}".into());
                json!({"content": [{"type": "text", "text": text}]})
            }
            Ok(Err(refusal)) => {
                let detail = refusal_payload(409, "command_refused", &refusal);
                json!({
                    "isError": true,
                    "structuredContent": detail,
                    "content": [{"type": "text", "text": refusal}]
                })
            }
            Err(_) => {
                let detail = refusal_payload(504, "mcp_timeout", BUS_NO_ANSWER);
                json!({
                    "isError": true,
                    "structuredContent": detail,
                    "content": [{"type": "text", "text": BUS_NO_ANSWER}]
                })
            }
        };
        json!({"jsonrpc": "2.0", "id": self.rpc_id, "result": result})
    }
}

fn refusal_payload(status: u16, fallback_code: &str, message: &str) -> Value {
    crate::lab::classify_error(status, message)
        .unwrap_or_else(|| crate::lab::RefusalDetail {
            error: message.to_string(),
            code: fallback_code.to_string(),
            because: "The editor refused the command in the current show state.".to_string(),
            fix: json!({"method": "GET", "path": "/lab/state?brief=1"}),
            retry_after_ms: None,
        })
        .to_json()
}

/// Starts a bus command call: the command to queue for the editor and what waits for its outcome.
#[must_use]
pub fn start_bus(rpc_id: &Value, cmd: Command) -> (RemoteCommand, BusWait) {
    let (req, answer) = BusRequest::new(cmd);
    (
        RemoteCommand::BusCall(req),
        BusWait {
            rpc_id: rpc_id.clone(),
            answer: Arc::new(Mutex::new(answer)),
        },
    )
}

/// Which tools an MCP client sees and may call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum McpProfile {
    /// Companion tools only.
    #[default]
    Companion,
    /// Companion tools, queries, and live-safe commands.
    Show,
    /// Everything the MCP actor may run.
    Studio,
}

impl McpProfile {
    /// Parses `companion`, `show` or `studio`.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "companion" => Ok(Self::Companion),
            "show" => Ok(Self::Show),
            "studio" => Ok(Self::Studio),
            other => Err(format!(
                "Unknown MCP profile {other:?} because only companion, show and studio are defined. Use companion, show or studio."
            )),
        }
    }

    /// Canonical slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Companion => "companion",
            Self::Show => "show",
            Self::Studio => "studio",
        }
    }

    /// True when every tool of `other` is also a tool of this profile (companion is inside
    /// show, show inside studio).
    #[must_use]
    pub const fn covers(self, other: Self) -> bool {
        const fn rank(p: McpProfile) -> u8 {
            match p {
                McpProfile::Companion => 0,
                McpProfile::Show => 1,
                McpProfile::Studio => 2,
            }
        }
        rank(self) >= rank(other)
    }

    /// True when `cmd` is offered in this profile.
    #[must_use]
    pub fn offers(self, cmd: &Command) -> bool {
        let meta = cmd.meta();
        if !Actor::Mcp.allows_scope(meta.auth_scope) {
            return false;
        }
        match self {
            Self::Companion => false,
            Self::Show => {
                meta.live_policy == LivePolicy::Allowed
                    && matches!(meta.risk, Risk::ReadOnly | Risk::Safe | Risk::StageVisible)
            }
            Self::Studio => true,
        }
    }
}

fn variant_schema(schema: &Value, tag_name: &str, tag: &str) -> Option<Value> {
    schema["oneOf"]
        .as_array()?
        .iter()
        .find(|v| v["properties"][tag_name]["enum"][0] == tag)
        .cloned()
}

/// The tool input schema for a command variant: its fields, without the `cmd` tag.
fn input_schema(root: &Value, variant: &Value, tag_name: &str) -> Value {
    let mut props = variant["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    props.remove(tag_name);
    let required: Vec<Value> = variant["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r.as_str() != Some(tag_name))
        .cloned()
        .collect();
    let mut out = Map::new();
    out.insert("type".into(), json!("object"));
    out.insert("properties".into(), Value::Object(props));
    if !required.is_empty() {
        out.insert("required".into(), Value::Array(required));
    }
    if let Some(defs) = root
        .get("definitions")
        .filter(|d| d.as_object().is_some_and(|o| !o.is_empty()))
    {
        out.insert("definitions".into(), defs.clone());
    }
    Value::Object(out)
}

/// Generated command and query tools for `profile` (none for `companion`).
#[must_use]
pub fn generated_tools(profile: McpProfile) -> Vec<Value> {
    if profile == McpProfile::Companion {
        return Vec::new();
    }
    let root = command_schema_json();
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for cmd in command_examples() {
        let tag = variant_name(&cmd);
        if seen.contains(&tag) || !profile.offers(&cmd) {
            continue;
        }
        seen.push(tag);
        let Some(variant) = variant_schema(&root, "cmd", tag) else {
            continue;
        };
        let meta = cmd.meta();
        let doc = variant["description"].as_str().unwrap_or(meta.title);
        out.push(json!({
            "name": format!("{COMMAND_PREFIX}{tag}"),
            "description": format!("{} ({}). {doc}", meta.title, meta.id),
            "inputSchema": input_schema(&root, &variant, "cmd"),
        }));
    }
    for (name, desc) in [
        (
            "lumap_query_state",
            "Read the show: name, parameters, cues, the current cue, recording and ambient state.",
        ),
        (
            "lumap_query_cues",
            "Read the cue list and which cue is current.",
        ),
        (
            "lumap_query_command_schema",
            "The JSON Schema of every lumap command and query.",
        ),
    ] {
        out.push(json!({
            "name": name,
            "description": desc,
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
        }));
    }
    out.push(crate::mcp_preview::tool_definition());
    out
}

/// Answers a generated read-only query tool: `Ok(None)` when `name` is not a generated query.
pub fn call_query(
    profile: McpProfile,
    name: &str,
    state: &RemoteState,
) -> Result<Option<Value>, String> {
    let read = |v: Value| {
        let text = serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into());
        json!({"content": [{"type": "text", "text": text}]})
    };
    let query = match name {
        "lumap_query_state" => Some(json!({
            "name": state.name, "params": state.params, "cues": cue_list(state),
            "current": state.current, "recording": state.recording,
            "ambient": state.ambient.as_ref().map(|a| json!({"showing": a.showing, "enabled": a.enabled})),
        })),
        "lumap_query_cues" => Some(json!({"cues": cue_list(state), "current": state.current})),
        "lumap_query_command_schema" => Some(json!({
            "command": command_schema_json(), "query": query_schema_json(),
        })),
        _ => None,
    };
    if let Some(v) = query {
        if profile == McpProfile::Companion {
            return Err(format!(
                "{name} is refused because the companion MCP profile hides read-only show queries. Restart the MCP server with the show or studio profile."
            ));
        }
        return Ok(Some(read(v)));
    }
    Ok(None)
}

/// Parses a generated `lumap_<command>` tool call into a [`Command`], checking `profile`.
/// Returns `Ok(None)` when `name` is not a generated command tool.
pub fn parse_command(
    profile: McpProfile,
    name: &str,
    args: &Value,
) -> Result<Option<Command>, String> {
    let Some(tag) = name.strip_prefix(COMMAND_PREFIX) else {
        return Ok(None);
    };
    let mut obj = args.as_object().cloned().unwrap_or_default();
    obj.insert("cmd".into(), Value::String(tag.to_string()));
    let Ok(cmd) = serde_json::from_value::<Command>(Value::Object(obj)) else {
        if command_examples().iter().any(|c| variant_name(c) == tag) {
            return Err(format!(
                "Bad arguments for {name} because the input does not match its schema. Call lumap_query_command_schema to check the required fields."
            ));
        }
        return Ok(None);
    };
    if !profile.offers(&cmd) {
        return Err(format!(
            "{name} is not available in the {} MCP profile because that profile restricts its tool scope. Restart the MCP server with the show or studio profile.",
            profile.as_str()
        ));
    }
    Ok(Some(cmd))
}

fn cue_list(state: &RemoteState) -> Vec<Value> {
    state
        .cues
        .iter()
        .map(|c| json!({"id": c.id, "name": c.name, "fade": c.fade}))
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn names(p: McpProfile) -> Vec<String> {
        generated_tools(p)
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn profiles_nest_and_follow_the_command_metadata() {
        assert!(names(McpProfile::Companion).is_empty());
        let show = names(McpProfile::Show);
        let studio = names(McpProfile::Studio);
        assert!(show.contains(&"lumap_set_param".to_string()));
        assert!(show.contains(&"lumap_toggle_blackout".to_string()));
        assert!(show.contains(&"lumap_query_state".to_string()));
        assert!(
            show.iter().all(|n| studio.contains(n)),
            "show is a subset of studio"
        );
        assert!(studio.len() >= show.len());
        // Nothing the MCP actor cannot run is ever offered.
        for cmd in command_examples() {
            if !Actor::Mcp.allows_scope(cmd.meta().auth_scope) {
                assert!(!studio.contains(&format!("lumap_{}", variant_name(&cmd))));
            }
        }
        assert!(!studio.contains(&"lumap_add_surface".to_string()));
        let set = generated_tools(McpProfile::Show)
            .into_iter()
            .find(|t| t["name"] == "lumap_set_param")
            .unwrap();
        let schema = &set["inputSchema"];
        assert!(schema["properties"].get("cmd").is_none());
        assert!(schema["properties"].get("address").is_some());
        assert!(schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("address")));
        assert_eq!(McpProfile::parse("STUDIO").unwrap(), McpProfile::Studio);
        assert!(McpProfile::parse("root").is_err());
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn json_rpc_lists_and_calls_the_full_tool_set_per_profile() {
        let state = RemoteState::default();
        let list = |p| {
            crate::mcp::handle_json_rpc_profile(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
                &state,
                None,
                p,
            )
            .response
            .unwrap()["result"]["tools"]
                .as_array()
                .unwrap()
                .len()
        };
        assert_eq!(list(McpProfile::Companion), 15);
        assert_eq!(
            list(McpProfile::Show),
            15 + generated_tools(McpProfile::Show).len()
        );
        assert_eq!(
            list(McpProfile::Studio),
            15 + generated_tools(McpProfile::Studio).len()
        );
        let out = crate::mcp::handle_json_rpc_profile(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lumap_toggle_blackout","arguments":{}}}"#,
            &state,
            None,
            McpProfile::Show,
        );
        assert!(out.response.is_none() && out.bus.is_some());
        assert!(matches!(
            &out.commands[..],
            [RemoteCommand::BusCall(req)] if req.command == Command::ToggleBlackout
        ));
        let ok = out
            .deliver(|c| {
                if let RemoteCommand::BusCall(req) = c {
                    req.reply(Ok(
                        json!({"ok": true, "command": "blackout.toggle", "changed": true}),
                    ));
                }
            })
            .unwrap();
        assert_ne!(ok["result"]["isError"], json!(true));
        assert!(ok["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("blackout.toggle"));

        // A refused bus command returns isError: true with the refusal sentence.
        let refused_call = crate::mcp::handle_json_rpc_profile(
            r#"{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"lumap_go_cue","arguments":{}}}"#,
            &state,
            None,
            McpProfile::Show,
        );
        let refused_resp = refused_call
            .deliver(|c| {
                if let RemoteCommand::BusCall(req) = c {
                    req.reply(Err("No next cue".into()));
                }
            })
            .unwrap();
        assert_eq!(refused_resp["result"]["isError"], json!(true));
        assert_eq!(
            refused_resp["result"]["content"][0]["text"],
            json!("No next cue")
        );
        assert_eq!(
            refused_resp["result"]["structuredContent"]["code"],
            json!("unknown_cue")
        );
        assert!(refused_resp["result"]["structuredContent"]["fix"].is_object());
        assert!(refused_resp["result"]["structuredContent"]["because"].is_string());

        // Dropped without reply times out / disconnects as isError: true.
        let dropped_call = crate::mcp::handle_json_rpc_profile(
            r#"{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"lumap_toggle_blackout","arguments":{}}}"#,
            &state,
            None,
            McpProfile::Show,
        );
        let dropped_resp = dropped_call.deliver(drop).unwrap();
        assert_eq!(dropped_resp["result"]["isError"], json!(true));
        assert_eq!(
            dropped_resp["result"]["content"][0]["text"],
            json!(BUS_NO_ANSWER)
        );
        assert_eq!(
            dropped_resp["result"]["structuredContent"]["code"],
            json!("mcp_timeout")
        );
        assert_eq!(
            dropped_resp["result"]["structuredContent"]["retry_after_ms"],
            json!(1000)
        );
        // The preview tool is offered with the generated tools, never to the companion.
        let has_preview = |p: McpProfile| {
            generated_tools(p)
                .iter()
                .any(|t| t["name"] == crate::mcp_preview::PREVIEW_TOOL)
        };
        assert!(has_preview(McpProfile::Show) && has_preview(McpProfile::Studio));
        assert!(!has_preview(McpProfile::Companion));
        let preview = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"lumap_preview","arguments":{"command":{"cmd":"toggle_blackout"}}}}"#;
        let queued = crate::mcp::handle_json_rpc_profile(preview, &state, None, McpProfile::Show);
        assert!(queued.response.is_none() && queued.preview.is_some());
        assert!(matches!(
            &queued.commands[..],
            [RemoteCommand::Preview(req)] if req.command == Command::ToggleBlackout
        ));
        let answered = queued
            .deliver(|c| {
                if let RemoteCommand::Preview(req) = c {
                    req.reply(json!({"ok": true, "diff": [], "ghost": []}));
                }
            })
            .unwrap();
        assert!(answered["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"ghost\""));
        let companion =
            crate::mcp::handle_json_rpc_profile(preview, &state, None, McpProfile::Companion);
        assert!(companion.commands.is_empty());
        assert_eq!(
            companion.response.unwrap()["result"]["isError"],
            json!(true)
        );
        let refused = crate::mcp::handle_json_rpc_profile(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"lumap_toggle_blackout","arguments":{}}}"#,
            &state,
            None,
            McpProfile::Companion,
        );
        assert!(refused.commands.is_empty());
        assert_eq!(refused.response.unwrap()["result"]["isError"], json!(true));
    }

    #[test]
    fn calls_queue_bus_commands_within_the_profile() {
        let state = RemoteState::default();
        let cmd = parse_command(
            McpProfile::Show,
            "lumap_set_param",
            &json!({"address": "/show/master", "value": 0.5}),
        )
        .unwrap()
        .unwrap();
        assert!(matches!(&cmd, Command::SetParam { address, .. } if address == "/show/master"));
        let (remote_cmd, wait) = start_bus(&json!(1), cmd);
        let RemoteCommand::BusCall(req) = remote_cmd else {
            panic!("expected BusCall");
        };
        assert_eq!(req.clone(), req);
        req.reply(Ok(json!({"ok": true, "command": "param.set"})));
        let res = wait.finish(Duration::from_millis(50));
        assert!(res["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("param.set"));

        assert!(parse_command(
            McpProfile::Companion,
            "lumap_set_param",
            &json!({"address": "/show/master", "value": 0.5}),
        )
        .is_err());
        assert!(parse_command(McpProfile::Show, "lumap_set_param", &json!({})).is_err());
        assert!(parse_command(McpProfile::Show, "companion_say", &json!({}))
            .unwrap()
            .is_none());
        assert!(parse_command(McpProfile::Show, "lumap_nope", &json!({}))
            .unwrap()
            .is_none());
        let q = call_query(McpProfile::Studio, "lumap_query_cues", &state)
            .unwrap()
            .unwrap();
        assert!(q["content"][0]["text"].as_str().unwrap().contains("cues"));
        assert!(call_query(McpProfile::Companion, "lumap_query_state", &state).is_err());
    }
}
