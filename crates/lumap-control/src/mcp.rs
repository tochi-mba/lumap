//! Lightweight Model Context Protocol (MCP) server for the AI Companion (`lumap.companion.v1`).
//!
//! Supports both:
//! - **Streamable HTTP**: `POST /api/companion/mcp` on [`crate::web::RemoteServer`]
//! - **Stdio JSON-RPC 2.0**: [`serve_stdio`] (in-process) and [`bridge_stdio_to_remote`] (CLI proxy
//!   talking to a running `RemoteServer`)
//!
//! Exposes read/inspect tools (`companion_state`, `companion_zones`, `companion_view`,
//! `companion_events`) and action tools (`companion_move`, `companion_say`, `companion_card`,
//! `companion_mood`) so any MCP client can see the room and drive the companion with zero boilerplate.
//! Set-up tools (`companion_avatar`, `companion_avatar_rig`, `companion_vision`,
//! `companion_surfaces`, `companion_dead_zones`) live in [`crate::mcp_config`].
//! The `show` and `studio` profiles ([`McpProfile`]) add tools generated from the canonical
//! command and query schemas. Over HTTP the profile is the one the caller's key was made for
//! ([`crate::web::RemoteServer::mcp_token`]); `?profile=` on the endpoint and `--profile` on the
//! bridge may only ask for less.

pub use crate::mcp_tools::McpProfile;
use crate::web::{RemoteCommand, RemoteState};
use lumap_core::companion::{CompanionCommand, CompanionMood};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// MCP JSON-RPC protocol version advertised during `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Waiting half of an MCP call that needs the editor thread (`lumap_preview` or a bus command).
#[derive(Debug, Clone)]
pub enum McpWait {
    /// A `lumap_preview` dry run (up to [`crate::mcp_preview::PREVIEW_TIMEOUT`]).
    Preview(crate::mcp_preview::PreviewWait),
    /// A canonical command executed through the bus (up to [`crate::mcp_tools::BUS_TIMEOUT`]).
    Bus(crate::mcp_tools::BusWait),
}

impl McpWait {
    /// Waits for the editor's answer up to this call's timeout.
    #[must_use]
    pub fn finish(&self) -> Value {
        match self {
            Self::Preview(wait) => wait.finish(crate::mcp_preview::PREVIEW_TIMEOUT),
            Self::Bus(wait) => wait.finish(crate::mcp_tools::BUS_TIMEOUT),
        }
    }
}

/// Result of handling one MCP JSON-RPC 2.0 HTTP/stdio message.
#[derive(Debug, Clone)]
pub struct McpOutcome {
    /// Suggested HTTP status code (`200` with JSON body, `202` for notifications).
    pub status: u16,
    /// Optional JSON-RPC response payload (`None` for notifications with no `id`).
    pub response: Option<Value>,
    /// Typed commands queued for the live companion editor.
    pub commands: Vec<RemoteCommand>,
    /// A `lumap_preview` call waiting for the editor's answer: [`McpOutcome::deliver`] fills
    /// `response` from it.
    pub preview: Option<crate::mcp_preview::PreviewWait>,
    /// A `lumap_<command>` bus call waiting for the editor to execute it and report success or
    /// the refusal sentence.
    pub bus: Option<crate::mcp_tools::BusWait>,
}

impl McpOutcome {
    /// Hands the queued commands to `send` (the editor's queue) and returns the response to send
    /// back, waiting for any pending preview or bus execution.
    pub fn deliver(self, send: impl FnMut(RemoteCommand)) -> Option<Value> {
        match self.hand_off(send) {
            Ok(response) => response,
            Err(wait) => Some(wait.finish()),
        }
    }

    /// Hands the queued commands to `send` without waiting: the response to send back now, or
    /// (as `Err`) the call still waiting for the editor, for whoever can afford to wait.
    pub fn hand_off(self, mut send: impl FnMut(RemoteCommand)) -> Result<Option<Value>, McpWait> {
        for c in self.commands {
            send(c);
        }
        if let Some(wait) = self.preview {
            Err(McpWait::Preview(wait))
        } else if let Some(wait) = self.bus {
            Err(McpWait::Bus(wait))
        } else {
            Ok(self.response)
        }
    }
}

/// Returns the MCP tool manifest (`tools/list`).
#[must_use]
pub fn tool_definitions() -> Value {
    let mut tools = json!([
        {
            "name": "companion_state",
            "description": "Read current AI Companion placement, mood, active speech, card, and surface info.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "companion_zones",
            "description": "Inspect spatial legibility zones, surface stats, safe spots, and dead zones.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "companion_view",
            "description": "Capture the latest simulated/clean/camera wall view as a base64 PNG image.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "companion_events",
            "description": "Poll reactive room events since an optional monotonic sequence number. A user_message event is what the person typed to the companion in lumap: answer it (with companion_say and the ambient tools) only when data.answered_by is outside_ai.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "since": { "type": "integer", "minimum": 0, "description": "Only return events with seq > since." }
                }
            }
        },
        {
            "name": "companion_move",
            "description": "Move the AI Companion to normalised coordinates (0..1) or onto a named mapped surface.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "x": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "y": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "surface": { "type": "string" },
                    "size": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 2,
                        "maxItems": 2
                    },
                    "instant": { "type": "boolean" }
                }
            }
        },
        {
            "name": "companion_say",
            "description": "Show a speech bubble (and optionally speak aloud) on the wall companion.",
            "inputSchema": {
                "type": "object",
                "required": ["text"],
                "properties": {
                    "text": { "type": "string" },
                    "mood": { "type": "string" },
                    "duration": { "type": "number", "exclusiveMinimum": 0 },
                    "speak": { "type": "boolean" }
                }
            }
        },
        {
            "name": "companion_card",
            "description": "Show or clear a structured card beneath the companion avatar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "body": { "type": "string" },
                    "bullets": { "type": "array", "items": { "type": "string" } },
                    "progress": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                    "clear": { "type": "boolean" }
                }
            }
        },
        {
            "name": "companion_mood",
            "description": "Set companion emotional expression (neutral, happy, thinking, listening, speaking, alert, sleepy).",
            "inputSchema": {
                "type": "object",
                "required": ["mood"],
                "properties": {
                    "mood": { "type": "string" }
                }
            }
        }
    ]);
    if let Some(list) = tools.as_array_mut() {
        list.extend(ambient_tool_definitions());
        list.extend(crate::mcp_config::config_tool_definitions());
    }
    tools
}

/// The ambient-scene tools of the `companion` profile.
fn ambient_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "companion_ambient",
            "description": "Read the ambient scene (what the room shows between shows): its pieces and what each shows in plain words, the room's surfaces (id, name, nicknames, number, position, size) and what can be put up (widgets, looks, 3D illusions such as the globe, soundscapes). Needs no camera.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "companion_ambient_change",
            "description": "Change the ambient scene the way a person asks: op put {what, place, zone?}, remove {piece | shows | place, all?}, replace {piece | shows | place, what}, move {piece | shows | place, to, zone?}, set {piece | shows | place, visible?, day_parts?}, show, hide. A place is a surface id, name, nickname, \"surface 2\" or a position (\"the wall in front\", \"left\"); what is {widget | look | illusion | soundscape | name}, e.g. {\"illusion\": \"globe\"}. An unclear place or piece comes back with its candidates: ask the person which. Each change is one undo step; refused while a show runs or when the person has not allowed it.",
            "inputSchema": {
                "type": "object",
                "required": ["op"],
                "properties": {
                    "op": { "type": "string", "enum": ["put", "remove", "replace", "move", "set", "show", "hide"] },
                    "what": {
                        "type": "object",
                        "properties": {
                            "widget": { "type": "string" },
                            "look": { "type": "string" },
                            "illusion": { "type": "string" },
                            "soundscape": { "type": "string" },
                            "name": { "type": "string" }
                        }
                    },
                    "place": { "type": "string" },
                    "zone": { "type": "string" },
                    "piece": { "type": "string" },
                    "shows": { "type": "string" },
                    "to": { "type": "string" },
                    "all": { "type": "boolean" },
                    "visible": { "type": "boolean" },
                    "day_parts": { "type": "array", "items": { "type": "string" } }
                }
            }
        }),
    ]
}

/// The tools a client sees in `profile`: the companion tools, then the generated ones.
#[must_use]
pub fn tool_list(profile: McpProfile) -> Value {
    let mut tools = tool_definitions().as_array().cloned().unwrap_or_default();
    tools.extend(crate::mcp_tools::generated_tools(profile));
    Value::Array(tools)
}

/// Evaluates one raw JSON-RPC 2.0 string against a [`RemoteState`] snapshot and optional wall PNG
/// (the `companion` profile).
#[must_use]
pub fn handle_json_rpc_pure(
    body: &str,
    state: &RemoteState,
    view_png: Option<&[u8]>,
) -> McpOutcome {
    handle_json_rpc_profile(body, state, view_png, McpProfile::Companion)
}

/// Evaluates one raw JSON-RPC 2.0 string with the tools of `profile`.
#[must_use]
pub fn handle_json_rpc_profile(
    body: &str,
    state: &RemoteState,
    view_png: Option<&[u8]>,
    profile: McpProfile,
) -> McpOutcome {
    let req: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => {
            return McpOutcome {
                status: 400,
                response: Some(rpc_error(
                    &Value::Null,
                    -32700,
                    &format!("Parse error: {e}"),
                )),
                commands: Vec::new(),
                preview: None,
                bus: None,
            };
        }
    };
    let id = req.get("id").cloned();
    let Some(method) = req.get("method").and_then(Value::as_str) else {
        let id_ref = id.unwrap_or(Value::Null);
        return McpOutcome {
            status: 400,
            response: Some(rpc_error(
                &id_ref,
                -32600,
                "Invalid Request: missing method",
            )),
            commands: Vec::new(),
            preview: None,
            bus: None,
        };
    };

    // Notifications without `id` require no JSON-RPC response object.
    let Some(id_val) = id else {
        return McpOutcome {
            status: 202,
            response: None,
            commands: Vec::new(),
            preview: None,
            bus: None,
        };
    };

    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
    match method {
        "initialize" => McpOutcome {
            status: 200,
            response: Some(rpc_ok(
                &id_val,
                &json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": {
                        "name": "lumap-companion",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )),
            commands: Vec::new(),
            preview: None,
            bus: None,
        },
        "ping" => McpOutcome {
            status: 200,
            response: Some(rpc_ok(&id_val, &json!({}))),
            commands: Vec::new(),
            preview: None,
            bus: None,
        },
        "tools/list" => McpOutcome {
            status: 200,
            response: Some(rpc_ok(&id_val, &json!({ "tools": tool_list(profile) }))),
            commands: Vec::new(),
            preview: None,
            bus: None,
        },
        "tools/call" => handle_tools_call(&id_val, &params, state, view_png, profile),
        other => McpOutcome {
            status: 200,
            response: Some(rpc_error(
                &id_val,
                -32601,
                &format!("Method not found: {other}"),
            )),
            commands: Vec::new(),
            preview: None,
            bus: None,
        },
    }
}

fn tool_error_outcome(id_val: &Value, why: &str) -> McpOutcome {
    McpOutcome {
        status: 200,
        response: Some(rpc_ok(
            id_val,
            &json!({ "isError": true, "content": [{ "type": "text", "text": why }] }),
        )),
        commands: Vec::new(),
        preview: None,
        bus: None,
    }
}

fn handle_tools_call(
    id_val: &Value,
    params: &Value,
    state: &RemoteState,
    view_png: Option<&[u8]>,
    profile: McpProfile,
) -> McpOutcome {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return McpOutcome {
            status: 200,
            response: Some(rpc_error(id_val, -32602, "tools/call requires string name")),
            commands: Vec::new(),
            preview: None,
            bus: None,
        };
    };
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if name == crate::mcp_preview::PREVIEW_TOOL {
        return start_preview(id_val, &args, profile);
    }
    if name == crate::mcp_make::MAKE_TOOL {
        return crate::mcp_make::handle_outcome(id_val, &args, state, profile);
    }
    match crate::mcp_tools::parse_command(profile, name, &args) {
        Ok(Some(cmd)) => {
            let (queued, wait) = crate::mcp_tools::start_bus(id_val, cmd);
            return McpOutcome {
                status: 200,
                response: None,
                commands: vec![queued],
                preview: None,
                bus: Some(wait),
            };
        }
        Ok(None) => {}
        Err(why) => return tool_error_outcome(id_val, &why),
    }
    let called = match crate::mcp_tools::call_query(profile, name, state) {
        Ok(Some(res)) => Ok((res, Vec::new())),
        Ok(None) => call_tool(name, &args, state, view_png),
        Err(why) => Err(why),
    };
    match called {
        Ok((result, commands)) => McpOutcome {
            status: 200,
            response: Some(rpc_ok(id_val, &result)),
            commands,
            preview: None,
            bus: None,
        },
        Err(why) => tool_error_outcome(id_val, &why),
    }
}

/// Queues a `lumap_preview` for the editor, or answers at once why it cannot be previewed.
fn start_preview(id_val: &Value, args: &Value, profile: McpProfile) -> McpOutcome {
    match crate::mcp_preview::parse(profile, args) {
        Ok(cmd) => {
            let (queued, wait) = crate::mcp_preview::start(id_val, cmd);
            McpOutcome {
                status: 200,
                response: None,
                commands: vec![queued],
                preview: Some(wait),
                bus: None,
            }
        }
        Err(why) => tool_error_outcome(id_val, &why),
    }
}

/// Evaluates an HTTP `POST /api/companion/mcp` body using locked `RemoteServer` view buffers.
pub(crate) fn handle_http_json_rpc(
    body: &str,
    state: &RemoteState,
    view_png: &Mutex<Option<Vec<u8>>>,
    last_view_request: &AtomicU64,
    profile: McpProfile,
) -> McpOutcome {
    let asks_view = serde_json::from_str::<Value>(body).is_ok_and(|req| {
        req.get("method").and_then(Value::as_str) == Some("tools/call")
            && req["params"]["name"].as_str() == Some("companion_view")
    });
    if asks_view {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_secs())
            .max(1);
        last_view_request.store(now, Ordering::Relaxed);
    }
    let png_bytes = view_png.lock().ok().and_then(|g| g.clone());
    handle_json_rpc_profile(body, state, png_bytes.as_deref(), profile)
}

fn call_tool(
    name: &str,
    args: &Value,
    state: &RemoteState,
    view_png: Option<&[u8]>,
) -> Result<(Value, Vec<RemoteCommand>), String> {
    match name {
        "companion_state" | "companion_zones" | "companion_view" | "companion_events" => {
            call_read_tool(name, args, state, view_png)
        }
        "companion_move" | "companion_say" | "companion_card" | "companion_mood" => {
            call_action_tool(name, args)
        }
        "companion_ambient" => {
            let val = state.companion_ambient.clone().unwrap_or_else(|| {
                json!({
                    "protocol": lumap_core::companion::PROTOCOL_VERSION,
                    "may_change": false,
                    "why_not": "the companion is off",
                })
            });
            Ok((text_result(&val), Vec::new()))
        }
        "companion_ambient_change" => match crate::web::companion_ambient_change(args, state) {
            Ok((answer, op)) => Ok((
                text_result(&answer),
                vec![RemoteCommand::CompanionAmbient(op)],
            )),
            Err((_, answer)) => Err(answer.to_string()),
        },
        other => crate::mcp_config::call_config_tool(other, args)
            .unwrap_or_else(|| Err(format!("unknown MCP tool {other:?}"))),
    }
}

fn call_read_tool(
    name: &str,
    args: &Value,
    state: &RemoteState,
    view_png: Option<&[u8]>,
) -> Result<(Value, Vec<RemoteCommand>), String> {
    match name {
        "companion_state" => {
            let val = state.companion.clone().unwrap_or_else(
                || json!({ "enabled": false, "protocol": lumap_core::companion::PROTOCOL_VERSION }),
            );
            Ok((text_result(&val), Vec::new()))
        }
        "companion_zones" => {
            let val = state.companion_zones.clone().unwrap_or_else(|| {
                json!({
                    "protocol": lumap_core::companion::PROTOCOL_VERSION,
                    "surfaces": [],
                    "dead_zones": [],
                    "safe_spots": []
                })
            });
            Ok((text_result(&val), Vec::new()))
        }
        "companion_view" => {
            let Some(bytes) = view_png.filter(|b| !b.is_empty()) else {
                return Err(crate::web::companion_view_unavailable_reason(state).into());
            };
            let encoded = encode_base64(bytes);
            Ok((
                json!({
                    "content": [{ "type": "image", "mimeType": "image/png", "data": encoded }]
                }),
                Vec::new(),
            ))
        }
        _ => {
            let since = args.get("since").and_then(Value::as_u64).unwrap_or(0);
            let mut val = state.companion_events.clone().unwrap_or_else(|| {
                json!({
                    "protocol": lumap_core::companion::PROTOCOL_VERSION,
                    "latest_seq": 0,
                    "events": []
                })
            });
            if since > 0 {
                if let Some(arr) = val.get("events").and_then(Value::as_array) {
                    let filtered: Vec<Value> = arr
                        .iter()
                        .filter(|ev| ev.get("seq").and_then(Value::as_u64) > Some(since))
                        .cloned()
                        .collect();
                    if let Some(obj) = val.as_object_mut() {
                        obj.insert("events".into(), Value::Array(filtered));
                    }
                }
            }
            Ok((text_result(&val), Vec::new()))
        }
    }
}

fn call_action_tool(name: &str, args: &Value) -> Result<(Value, Vec<RemoteCommand>), String> {
    match name {
        "companion_move" => call_move_tool(args),
        "companion_say" => call_say_tool(args),
        "companion_card" => Ok(call_card_tool(args)),
        "companion_mood" => {
            let m = args
                .get("mood")
                .and_then(Value::as_str)
                .ok_or_else(|| "companion_mood requires mood".to_string())?;
            let mood = CompanionMood::parse(m).ok_or_else(|| format!("unknown mood {m:?}"))?;
            Ok((
                text_result(&json!({ "ok": true, "mood": mood.slug() })),
                vec![RemoteCommand::Companion(CompanionCommand::SetMood(mood))],
            ))
        }
        other => Err(format!("unknown MCP tool {other:?}")),
    }
}

fn call_move_tool(args: &Value) -> Result<(Value, Vec<RemoteCommand>), String> {
    let x = args
        .get("x")
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .filter(|v| v.is_finite());
    let y = args
        .get("y")
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .filter(|v| v.is_finite());
    let surface = args
        .get("surface")
        .and_then(Value::as_str)
        .map(str::to_string);
    let size = args
        .get("size")
        .and_then(Value::as_array)
        .filter(|a| a.len() == 2)
        .and_then(|a| Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32]))
        .filter(|s| s[0].is_finite() && s[1].is_finite());
    if x.is_none() && y.is_none() && surface.is_none() && size.is_none() {
        return Err("companion_move requires x/y, surface, or size".into());
    }
    let instant = args
        .get("instant")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let cmd = CompanionCommand::Move {
        x,
        y,
        surface,
        size,
        instant,
    };
    Ok((
        text_result(&json!({ "ok": true })),
        vec![RemoteCommand::Companion(cmd)],
    ))
}

fn call_say_tool(args: &Value) -> Result<(Value, Vec<RemoteCommand>), String> {
    let text = args
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| "companion_say requires text".to_string())?
        .to_string();
    let mood = match args.get("mood").and_then(Value::as_str) {
        Some(m) => Some(CompanionMood::parse(m).ok_or_else(|| format!("unknown mood {m:?}"))?),
        None => None,
    };
    let duration = args
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d > 0.0);
    let speak = args.get("speak").and_then(Value::as_bool);
    let cmd = CompanionCommand::Say {
        text,
        mood,
        duration,
        speak,
    };
    Ok((
        text_result(&json!({ "ok": true })),
        vec![RemoteCommand::Companion(cmd)],
    ))
}

fn call_card_tool(args: &Value) -> (Value, Vec<RemoteCommand>) {
    let clear = args.get("clear").and_then(Value::as_bool).unwrap_or(false);
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let body = args
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let bullets = args
        .get("bullets")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let progress = args
        .get("progress")
        .and_then(Value::as_f64)
        .filter(|p| p.is_finite())
        .map(|p| p as f32);
    let cmd = CompanionCommand::Card {
        title,
        body,
        bullets,
        progress,
        clear,
    };
    (
        text_result(&json!({ "ok": true })),
        vec![RemoteCommand::Companion(cmd)],
    )
}

fn text_result(v: &Value) -> Value {
    let text = serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".into());
    json!({
        "content": [{ "type": "text", "text": text }]
    })
}

fn rpc_ok(id: &Value, result: &Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

/// Runs newline-delimited MCP JSON-RPC 2.0 over `(reader, writer)` against a local snapshot and
/// command sink (used in tests and embedded tooling).
pub fn serve_stdio<R: BufRead, W: Write, F>(
    reader: R,
    mut writer: W,
    state: &RemoteState,
    view_png: Option<&[u8]>,
    mut sink: F,
) -> std::io::Result<()>
where
    F: FnMut(RemoteCommand),
{
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let outcome = handle_json_rpc_pure(trimmed, state, view_png);
        if let Some(resp) = outcome.deliver(&mut sink) {
            let text = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".into());
            writeln!(writer, "{text}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

/// Bridges stdio newline-delimited MCP JSON-RPC requests to a live HTTP Remote server's
/// `/api/companion/mcp` endpoint (`remote_host_port` like `"127.0.0.1:8080"`).
pub fn bridge_stdio_to_remote<R: BufRead, W: Write>(
    reader: R,
    writer: W,
    remote_host_port: &str,
) -> std::io::Result<()> {
    bridge_stdio_to_remote_with_token(reader, writer, remote_host_port, None)
}

/// Bridges stdio newline-delimited MCP JSON-RPC requests to an authenticated Remote server.
pub fn bridge_stdio_to_remote_with_token<R: BufRead, W: Write>(
    reader: R,
    writer: W,
    remote_host_port: &str,
    token: Option<&str>,
) -> std::io::Result<()> {
    bridge_stdio_to_remote_with_profile(
        reader,
        writer,
        remote_host_port,
        token,
        McpProfile::Companion,
    )
}

/// Bridges stdio MCP to a Remote server, asking it for the tools of `profile`.
pub fn bridge_stdio_to_remote_with_profile<R: BufRead, W: Write>(
    reader: R,
    mut writer: W,
    remote_host_port: &str,
    token: Option<&str>,
    profile: McpProfile,
) -> std::io::Result<()> {
    let trimmed_target = remote_host_port
        .trim()
        .trim_start_matches("http://")
        .trim_end_matches('/');
    let (host_port, url_token) = if let Some((hp, q)) = trimmed_target.split_once('?') {
        let hp = hp.trim_end_matches('/');
        let tok = q
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, v)| *k == "token" && !v.is_empty())
            .map(|(_, v)| v.to_string());
        (hp, tok)
    } else {
        (trimmed_target, None)
    };
    let effective_token = token
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or(url_token);
    // Always named: the key decides what is allowed, and the bridge may ask for less.
    let path = format!("/api/companion/mcp?profile={}", profile.as_str());
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let answer = crate::http_client::post_json(
            host_port,
            &path,
            trimmed,
            effective_token.as_deref(),
            Duration::from_secs(10),
        )
        .and_then(|resp| {
            let body = resp.body.trim().to_string();
            if resp.status == 200 || resp.status == 202 || body.starts_with('{') {
                Ok(body)
            } else {
                Err(std::io::Error::other(format!(
                    "HTTP {} {}",
                    resp.status,
                    body.chars().take(80).collect::<String>()
                )))
            }
        });
        match answer {
            Ok(body) => {
                if !body.is_empty() {
                    writeln!(writer, "{body}")?;
                    writer.flush()?;
                }
            }
            Err(why) => {
                let id = serde_json::from_str::<Value>(trimmed)
                    .ok()
                    .and_then(|v| v.get("id").cloned())
                    .unwrap_or(Value::Null);
                let err = rpc_error(&id, -32000, &format!("lumap remote unreachable: {why}"));
                let text = serde_json::to_string(&err).unwrap_or_else(|_| "{}".into());
                writeln!(writer, "{text}")?;
                writer.flush()?;
            }
        }
    }
    Ok(())
}

use lumap_core::crypto::base64_encode as encode_base64;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::web::RemoteServer;
    use std::io::Cursor;

    fn sample_state() -> RemoteState {
        RemoteState {
            companion: Some(json!({ "enabled": true, "name": "Nova", "mood": "neutral" })),
            companion_zones: Some(json!({
                "surfaces": [{ "id": "wall", "clear_cells": 24 }],
                "safe_spots": [{ "surface": "wall", "x": 0.5, "y": 0.5 }]
            })),
            companion_events: Some(json!({
                "latest_seq": 2,
                "events": [
                    { "seq": 1, "kind": "person_entered" },
                    { "seq": 2, "kind": "speech_finished" }
                ]
            })),
            ..RemoteState::default()
        }
    }

    #[test]
    fn stdio_mcp_initializes_lists_tools_reads_zones_and_dispatches_say() {
        let state = sample_state();
        let png = [137_u8, 80, 78, 71, 13, 10, 26, 10];
        let requests = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"companion_zones","arguments":{}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"companion_view","arguments":{}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"companion_say","arguments":{"text":"Hello MCP","mood":"happy"}}}"#,
            "\n"
        );
        let mut out = Vec::new();
        let mut dispatched = Vec::new();
        serve_stdio(
            Cursor::new(requests.as_bytes()),
            &mut out,
            &state,
            Some(&png),
            |cmd| dispatched.push(cmd),
        )
        .unwrap();

        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0]["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 15);
        assert!(lines[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("safe_spots"));
        assert_eq!(lines[3]["result"]["content"][0]["type"], "image");
        assert_eq!(
            lines[3]["result"]["content"][0]["data"],
            encode_base64(&png)
        );
        assert_eq!(dispatched.len(), 1);
        assert!(matches!(
            &dispatched[0],
            RemoteCommand::Companion(CompanionCommand::Say { text, mood: Some(CompanionMood::Happy), .. })
            if text == "Hello MCP"
        ));
    }

    #[test]
    fn live_http_mcp_endpoint_and_stdio_bridge_round_trip() {
        let srv = RemoteServer::bind(0).unwrap();
        srv.publish(sample_state());
        srv.publish_companion_view(Some(vec![137, 80, 78, 71, 1, 2, 3]));
        let addr = format!("127.0.0.1:{}", srv.addr().port());

        let input = concat!(
            r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"companion_events","arguments":{"since":1}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"companion_move","arguments":{"x":0.4,"y":0.6,"instant":true}}}"#,
            "\n"
        );
        let mut output = Vec::new();
        bridge_stdio_to_remote_with_token(
            Cursor::new(input.as_bytes()),
            &mut output,
            &addr,
            Some(&srv.mcp_token(McpProfile::Companion)),
        )
        .unwrap();

        let text = String::from_utf8(output).unwrap();
        let resps: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(resps.len(), 2);
        let ev_text = resps[0]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(ev_text.contains("speech_finished"));
        assert!(!ev_text.contains("person_entered"));

        let cmds = srv.drain();
        assert_eq!(cmds.len(), 1);
        assert!(matches!(
            &cmds[0],
            RemoteCommand::Companion(CompanionCommand::Move {
                x: Some(_),
                y: Some(_),
                instant: true,
                ..
            })
        ));
    }

    #[test]
    fn mcp_companion_view_reports_no_recent_ask_reason() {
        let state = RemoteState {
            companion: Some(json!({
                "enabled": true,
                "vision": { "enabled": true, "mode": "live_camera" },
                "permissions": { "allow_camera_view": true }
            })),
            ..RemoteState::default()
        };
        let req = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"companion_view","arguments":{}}}"#;
        let out = handle_json_rpc_pure(req, &state, None);
        let resp = out.response.unwrap();
        assert_eq!(resp["result"]["isError"], true);
        assert_eq!(
            resp["result"]["content"][0]["text"],
            crate::web::NO_RECENT_ASK_REASON
        );
    }

    #[test]
    fn last_view_request_updates_only_for_companion_view_calls() {
        let (state, view, last) = (sample_state(), Mutex::new(None), AtomicU64::new(0));
        for body in [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"companion_state","arguments":{}}}"#,
        ] {
            let _ = handle_http_json_rpc(body, &state, &view, &last, McpProfile::Companion);
            assert_eq!(last.load(Ordering::Relaxed), 0, "updated on {body}");
        }
        let call = r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"companion_view","arguments":{}}}"#;
        let _ = handle_http_json_rpc(call, &state, &view, &last, McpProfile::Companion);
        assert!(last.load(Ordering::Relaxed) > 0);
    }
}
