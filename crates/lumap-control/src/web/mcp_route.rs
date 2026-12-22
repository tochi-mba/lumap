//! `POST /api/companion/mcp`: the MCP endpoint on the phone remote's server.
//!
//! The server answers every request on one thread, so nothing here may wait on the editor. A
//! `lumap_preview` does (up to [`crate::mcp_preview::PREVIEW_TIMEOUT`], normally one frame), so
//! its request is handed to a small worker thread that answers it when the editor has; phones,
//! the event stream and the companion API keep being served meanwhile.
//!
//! What the caller may do is read from the key it presents ([`super::RemoteAuth::mcp_token`]):
//! a `?profile=` may ask for less than the key allows, never more, and a phone-remote token
//! (the full one included) opens nothing here.

use super::mcp_gate::McpCaller;
use super::{RemoteServer, RemoteState};
use crate::mcp::McpWait;
use crate::mcp_preview::PREVIEW_TIMEOUT;
use crate::mcp_tools::McpProfile;
use crate::mcp_tools::BUS_TIMEOUT;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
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

impl RemoteServer {
    /// The key an outside AI is given for `profile`: it opens the MCP endpoint with that
    /// profile's tools at most, and no other route. The copied set-up carries this, never
    /// [`Self::token`].
    #[must_use]
    pub fn mcp_token(&self, profile: McpProfile) -> String {
        self.auth.mcp_token(profile)
    }
}

/// The profile a call gets: the one its key allows (`keyed`), or the narrower one `asked` names.
///
/// # Errors
/// A status and message: 403 when no MCP key was shown, or `asked` wants more than the key
/// allows; 400 when `asked` names no profile.
pub(super) fn choose_profile(
    keyed: Option<McpProfile>,
    asked: Option<&str>,
) -> Result<McpProfile, (u16, String)> {
    let Some(keyed) = keyed else {
        return Err((
            403,
            "This key does not open the MCP server. Copy the set-up again from Companion \
             studio, Connect AI: its key lets the AI do only what you chose there."
                .into(),
        ));
    };
    let Some(asked) = asked else {
        return Ok(keyed);
    };
    let asked = McpProfile::parse(asked).map_err(|why| (400, why))?;
    if keyed.covers(asked) {
        Ok(asked)
    } else {
        Err((
            403,
            format!(
                "The {} profile is refused because this key allows only {}. Choose more in \
                 Companion studio, Connect AI, and copy the set-up again.",
                asked.as_str(),
                keyed.as_str()
            ),
        ))
    }
}

/// Handles one MCP call with the tools of `profile`: queues its commands at the caller's gate and
/// says how to answer. A call the gate refuses is answered with why, and none of it happens.
pub(super) fn respond(
    body: &str,
    snapshot: &RemoteState,
    view: &Mutex<Option<Vec<u8>>>,
    view_req: &AtomicU64,
    caller: McpCaller<'_>,
    profile: McpProfile,
) -> McpAnswer {
    // While paused an AI gets the last picture of the wall there is. Asking for a new one could
    // open the camera.
    let unasked = AtomicU64::new(0);
    let view_req = if caller.gate.paused() {
        &unasked
    } else {
        view_req
    };
    let mut outcome = crate::mcp::handle_http_json_rpc(body, snapshot, view, view_req, profile);
    let commands = std::mem::take(&mut outcome.commands);
    if let Err(why) = caller.gate.take(caller.keyed, caller.stamp, commands) {
        return McpAnswer::Now(json_reply(200, Some(&crate::mcp::refused(body, why))));
    }
    let status = outcome.status;
    // The gate has the commands: nothing is left to hand over.
    match outcome.hand_off(|_| {}) {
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

/// A plain-text answer, for a call refused before it reaches the tools.
pub(super) fn reply(status: u16, mime: &str, text: String) -> Reply {
    let mut response = tiny_http::Response::from_string(text).with_status_code(status);
    if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", mime) {
        response = response.with_header(h);
    }
    response
}
