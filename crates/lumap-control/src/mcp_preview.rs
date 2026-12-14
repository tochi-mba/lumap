//! The MCP `lumap_preview` tool (profiles `show` and `studio`): "what would this command do",
//! answered on the editor thread with the bus's dry-run verdict, the structured diff and the
//! ghost outlines, changing nothing.
//!
//! The editor owns the show, so the answer cannot be made on the MCP thread. The call queues a
//! [`PreviewRequest`] (as [`RemoteCommand::Preview`]) carrying the sending half of a channel, the
//! same way a Lab request carries its reply ([`crate::lab::Pending`]); the MCP thread waits on
//! the other half for at most [`PREVIEW_TIMEOUT`] and answers with a clear error if nothing came.
//! On the phone remote's server that wait happens on a worker thread of its own, never on the
//! one thread every phone is served from.

use crate::mcp_tools::McpProfile;
use crate::web::RemoteCommand;
use lumap_core::command::Command;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Name of the preview tool.
pub const PREVIEW_TOOL: &str = "lumap_preview";

/// How long the MCP thread waits for the editor to answer a preview.
pub const PREVIEW_TIMEOUT: Duration = Duration::from_secs(2);

/// What a client is told when the editor did not answer in time.
pub const NO_ANSWER: &str = "lumap did not answer the preview within 2 seconds: the editor is \
                             busy or not running. Nothing was changed; try again.";

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A preview waiting for the editor thread: answer it with [`PreviewRequest::reply`].
#[derive(Debug, Clone)]
pub struct PreviewRequest {
    /// Which request this is (two requests are equal only when they are the same one).
    pub id: u64,
    /// The command to try.
    pub command: Command,
    reply: Sender<Value>,
}

impl PartialEq for PreviewRequest {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.command == other.command
    }
}

impl PreviewRequest {
    /// A request for `command` and the receiver its answer arrives on.
    #[must_use]
    pub fn new(command: Command) -> (Self, Receiver<Value>) {
        let (reply, answer) = channel();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        (Self { id, command, reply }, answer)
    }

    /// Sends the answer back to the waiting MCP call (dropped if it already gave up).
    pub fn reply(self, answer: Value) {
        let _ = self.reply.send(answer);
    }
}

/// The waiting half of a preview: the JSON-RPC id to answer and the receiver.
#[derive(Debug, Clone)]
pub struct PreviewWait {
    rpc_id: Value,
    answer: Arc<Mutex<Receiver<Value>>>,
}

impl PreviewWait {
    /// Waits up to `timeout` for the editor's answer and makes the JSON-RPC response from it.
    #[must_use]
    pub fn finish(&self, timeout: Duration) -> Value {
        let got = self
            .answer
            .lock()
            .map_err(|_| RecvTimeoutError::Disconnected)
            .and_then(|rx| rx.recv_timeout(timeout));
        let result = match got {
            Ok(answer) => {
                let text = serde_json::to_string_pretty(&answer).unwrap_or_else(|_| "{}".into());
                json!({"content": [{"type": "text", "text": text}]})
            }
            Err(_) => json!({"isError": true, "content": [{"type": "text", "text": NO_ANSWER}]}),
        };
        json!({"jsonrpc": "2.0", "id": self.rpc_id, "result": result})
    }
}

/// The tool definition listed in the `show` and `studio` profiles.
#[must_use]
pub fn tool_definition() -> Value {
    json!({
        "name": PREVIEW_TOOL,
        "description": "Ask what a lumap command would do before running it, changing nothing: \
            pass {\"command\": {\"cmd\": <name>, ...fields}} (the same fields as the lumap_<name> \
            tool). Answers with the dry-run verdict (ok, or why it would be refused), the \
            structured diff (path, before, after) and the outline of each surface it touches \
            (normalised output space; added, changed or removed).",
        "inputSchema": {
            "type": "object",
            "required": ["command"],
            "properties": {
                "command": {"type": "object", "description": "A command object tagged by `cmd`."}
            }
        }
    })
}

/// Reads the command out of the tool's arguments (`{"command": {...}}`, or the command itself).
pub fn parse(profile: McpProfile, args: &Value) -> Result<Command, String> {
    if profile == McpProfile::Companion {
        return Err(format!(
            "{PREVIEW_TOOL} needs the show or studio MCP profile"
        ));
    }
    let raw = if args.get("cmd").is_some() {
        args.clone()
    } else {
        args.get("command").cloned().unwrap_or(Value::Null)
    };
    let cmd: Command =
        serde_json::from_value(raw).map_err(|e| format!("not a lumap command: {e}"))?;
    if !profile.offers(&cmd) {
        return Err(format!(
            "{} is not available in the {} MCP profile",
            cmd.meta().id,
            profile.as_str()
        ));
    }
    Ok(cmd)
}

/// Starts a preview: the command to queue for the editor and what waits for its answer.
#[must_use]
pub fn start(rpc_id: &Value, cmd: Command) -> (RemoteCommand, PreviewWait) {
    let (req, answer) = PreviewRequest::new(cmd);
    (
        RemoteCommand::Preview(req),
        PreviewWait {
            rpc_id: rpc_id.clone(),
            answer: Arc::new(Mutex::new(answer)),
        },
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_command_is_read_from_either_shape_and_only_within_the_profile() {
        let set = json!({"cmd": "set_param", "address": "/show/master", "value": 0.5});
        assert!(matches!(
            parse(McpProfile::Show, &set).unwrap(),
            Command::SetParam { .. }
        ));
        assert!(parse(McpProfile::Studio, &json!({ "command": set })).is_ok());
        assert!(parse(McpProfile::Companion, &set).is_err());
        assert!(parse(McpProfile::Show, &json!({"command": {"cmd": "nope"}})).is_err());
        assert!(parse(McpProfile::Show, &json!({})).is_err());
    }

    #[test]
    fn an_answer_comes_back_and_a_missing_one_is_an_error_not_a_hang() {
        let (queued, wait) = start(&json!(7), Command::ToggleBlackout);
        let RemoteCommand::Preview(req) = queued else {
            panic!("not a preview")
        };
        assert_eq!(req.clone(), req);
        req.reply(json!({"ok": true}));
        let out = wait.finish(Duration::from_millis(10));
        assert_eq!(out["id"], json!(7));
        assert!(out["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"ok\": true"));

        // The editor dropped it without answering: the call ends at once with the error.
        let (queued, wait) = start(&json!(8), Command::ToggleBlackout);
        drop(queued);
        let out = wait.finish(Duration::from_secs(5));
        assert_eq!(out["result"]["isError"], json!(true));
        assert_eq!(out["result"]["content"][0]["text"], json!(NO_ANSWER));
    }
}
