//! `POST /api/companion/mcp`: the MCP endpoint on the phone remote's server.
//!
//! The server answers every request on one thread, so nothing here may wait on the editor. A
//! `lumap_preview` does (up to [`crate::mcp_preview::PREVIEW_TIMEOUT`], normally one frame), so
//! its request is handed to a small worker thread that answers it when the editor has; phones,
//! the event stream and the companion API keep being served meanwhile.

use super::{RemoteCommand, RemoteState};
use crate::mcp::McpWait;
use crate::mcp_preview::PREVIEW_TIMEOUT;
use crate::mcp_tools::BUS_TIMEOUT;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// At most this many MCP calls wait for the editor at once; one more is answered at once with
/// the no-answer error rather than given yet another thread.
pub(super) const MAX_WAITING_PREVIEWS: usize = 8;

type Reply = tiny_http::Response<std::io::Cursor<Vec<u8>>>;

/// What the MCP endpoint answers: a response now, or a call that waits for the editor.
pub(super) enum McpAnswer {
    /// Send this now.
    Now(Reply),
    /// Answer when the editor has (see [`answer_later`]).
    Wait(McpWait),
}

/// Handles one MCP call: queues its commands on `tx` and says how to answer.
pub(super) fn respond(
    allowed: bool,
    body: &str,
    snapshot: &RemoteState,
    view: &Mutex<Option<Vec<u8>>>,
    view_req: &AtomicU64,
    tx: &Sender<RemoteCommand>,
    profile: Option<&str>,
) -> McpAnswer {
    if !allowed {
        return McpAnswer::Now(reply(403, "text/plain", "forbidden".into()));
    }
    let profile = match crate::mcp::McpProfile::parse(profile.unwrap_or("")) {
        Ok(p) => p,
        Err(why) => return McpAnswer::Now(reply(400, "text/plain", why)),
    };
    let outcome = crate::mcp::handle_http_json_rpc(body, snapshot, view, view_req, profile);
    let status = outcome.status;
    match outcome.hand_off(|c| {
        let _ = tx.send(c);
    }) {
        Ok(response) => McpAnswer::Now(json_reply(status, response.as_ref())),
        Err(wait) => McpAnswer::Wait(wait),
    }
}

/// Answers a waiting MCP call from a worker thread, so the server goes straight back to other
/// requests. Past [`MAX_WAITING_PREVIEWS`] (or if no thread can be made) it is answered at once:
/// with the editor's answer if it is already there, else the error.
pub(super) fn answer_later(request: tiny_http::Request, wait: McpWait, waiting: &Arc<AtomicUsize>) {
    let finish_now = |wait: &McpWait| match wait {
        McpWait::Preview(p) => p.finish(Duration::ZERO),
        McpWait::Bus(b) => b.finish(Duration::ZERO),
    };
    if waiting.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING_PREVIEWS {
        waiting.fetch_sub(1, Ordering::SeqCst);
        let _ = request.respond(json_reply(200, Some(&finish_now(&wait))));
        return;
    }
    let count = Arc::clone(waiting);
    let worker = std::thread::Builder::new()
        .name("lumap-mcp-wait".into())
        .spawn(move || {
            let answer = match wait {
                McpWait::Preview(p) => p.finish(PREVIEW_TIMEOUT),
                McpWait::Bus(b) => b.finish(BUS_TIMEOUT),
            };
            let _ = request.respond(json_reply(200, Some(&answer)));
            count.fetch_sub(1, Ordering::SeqCst);
        });
    if let Err(e) = worker {
        // The request went down with the closure; tiny_http answers a dropped one with a 500.
        waiting.fetch_sub(1, Ordering::SeqCst);
        log::warn!("phone remote: no thread for an MCP call: {e}");
    }
}

fn json_reply(status: u16, response: Option<&Value>) -> Reply {
    let text = response.map_or_else(String::new, |v| {
        serde_json::to_string(v).unwrap_or_else(|_| "{}".into())
    });
    reply(status, "application/json", text)
}

fn reply(status: u16, mime: &str, text: String) -> Reply {
    let mut response = tiny_http::Response::from_string(text).with_status_code(status);
    if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", mime) {
        response = response.with_header(h);
    }
    response
}
