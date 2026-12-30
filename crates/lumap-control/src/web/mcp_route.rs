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

use super::{RemoteCommand, RemoteServer, RemoteState};
use crate::mcp::McpWait;
use crate::mcp_preview::PREVIEW_TIMEOUT;
use crate::mcp_tools::McpProfile;
use crate::mcp_tools::BUS_TIMEOUT;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Error message returned with HTTP 423 when MCP changes are paused at the editor.
pub(super) const MCP_PAUSED_MESSAGE: &str =
    "Paused at the editor: assistant can look, but not change anything.";

/// Plain-language summary of what an MCP profile allows.
#[must_use]
pub const fn mcp_profile_may_do(profile: McpProfile) -> &'static str {
    match profile {
        McpProfile::Companion => "Can move, speak, and arrange the companion",
        McpProfile::Show => "Can read the show and run live-safe cues",
        McpProfile::Studio => "Can edit the show and run assistant commands",
    }
}

/// One connected MCP assistant tracked while the server is running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpAssistantInfo {
    /// Stable identifier combining profile and client name.
    pub id: String,
    /// Sanitized client label (for example `"Claude"` or `"Cursor"`).
    pub client: String,
    /// Capability profile granted by the key this assistant presented.
    pub profile: McpProfile,
    /// Plain-language description of what this assistant may do.
    pub may_do: &'static str,
    /// Unix timestamp in seconds when this assistant last called the MCP endpoint.
    pub last_seen: u64,
}

/// Shared pause switch and connected-assistant roster for the MCP endpoint.
#[derive(Default)]
pub(super) struct McpGate {
    paused: AtomicBool,
    assistants: Mutex<Vec<McpAssistantInfo>>,
}

impl McpGate {
    pub(super) fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub(super) fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    pub(super) fn record_seen(&self, profile: McpProfile, client_hint: Option<&str>, now: u64) {
        let client = sanitize_client_label(client_hint);
        let id = format!("{}:{}", profile.as_str(), client.to_ascii_lowercase());
        let mut list = self
            .assistants
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(existing) = list.iter_mut().find(|a| a.id == id) {
            existing.last_seen = now;
        } else {
            // Bound growth from arbitrary header values.
            if list.len() >= 32 {
                if let Some(oldest) = list
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, a)| a.last_seen)
                    .map(|(i, _)| i)
                {
                    list.remove(oldest);
                }
            }
            list.push(McpAssistantInfo {
                id,
                client,
                profile,
                may_do: mcp_profile_may_do(profile),
                last_seen: now,
            });
        }
    }

    pub(super) fn list_assistants(&self) -> Vec<McpAssistantInfo> {
        let mut list = self
            .assistants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        list.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then_with(|| a.id.cmp(&b.id)));
        list
    }

    pub(super) fn forget_profile(&self, profile: McpProfile) {
        self.assistants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|a| a.profile != profile);
    }

    pub(super) fn find_profile(&self, id: &str) -> Option<McpProfile> {
        self.assistants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.profile)
    }
}

fn sanitize_client_label(raw: Option<&str>) -> String {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return "MCP assistant".into();
    };
    let lower = s.to_ascii_lowercase();
    if lower.contains("claude") {
        return "Claude".into();
    }
    if lower.contains("cursor") {
        return "Cursor".into();
    }
    let clean: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(32)
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        "MCP assistant".into()
    } else {
        trimmed.to_string()
    }
}

/// Returns true when a JSON-RPC MCP message invokes a mutating tool.
/// Read-only methods (`initialize`, `ping`, `tools/list`, notifications) and read-only tools
/// return `false` so paused assistants can still look without changing anything.
#[must_use]
pub(super) fn is_mutating_call(body: &str, profile: McpProfile) -> bool {
    let Ok(req) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    if req.get("method").and_then(Value::as_str) != Some("tools/call") {
        return false;
    }
    let Some(name) = req
        .get("params")
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
    else {
        return false;
    };
    if matches!(
        name,
        "companion_state"
            | "companion_zones"
            | "companion_view"
            | "companion_events"
            | "companion_ambient"
            | "lumap_query_state"
            | "lumap_query_cues"
            | "lumap_query_command_schema"
            | "lumap_preview"
    ) {
        return false;
    }
    let args = req
        .get("params")
        .and_then(|p| p.get("arguments"))
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    if let Ok(Some(cmd)) = crate::mcp_tools::parse_command(profile, name, &args) {
        return cmd.meta().risk != lumap_core::command::Risk::ReadOnly;
    }
    true
}

/// Builds a JSON-RPC HTTP 423 response refusing a mutating MCP tool call while paused.
pub(super) fn paused_reply(body: &str) -> Reply {
    let id = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("id").cloned())
        .unwrap_or(Value::Null);
    let payload = serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": -32000,
            "message": MCP_PAUSED_MESSAGE,
        }
    });
    json_reply(423, Some(&payload))
}

/// At most this many MCP calls wait for the editor at once; one more is answered at once with
/// the no-answer error rather than given yet another thread.
pub(super) const MAX_WAITING_PREVIEWS: usize = 8;

/// Responses larger than this are written on a worker thread so a slow or stalled reader (for
/// example an 11 MB camera view over Wi-Fi) cannot hold up the phone server's request thread.
pub(super) const LARGE_REPLY_BYTES: usize = 64 * 1024;

/// At most this many large MCP replies stream on background writer threads at once.
pub(super) const MAX_LARGE_WRITERS: usize = 8;

static LARGE_WRITERS: AtomicUsize = AtomicUsize::new(0);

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

    /// True while mutating MCP calls are paused at the editor (reads still work).
    #[must_use]
    pub fn mcp_paused(&self) -> bool {
        self.mcp_gate.is_paused()
    }

    /// Pauses or resumes mutating MCP tool calls immediately.
    pub fn set_mcp_paused(&self, paused: bool) {
        self.mcp_gate.set_paused(paused);
    }

    /// Connected MCP assistants seen by this server, newest first, with what each may do.
    #[must_use]
    pub fn mcp_assistants(&self) -> Vec<McpAssistantInfo> {
        self.mcp_gate.list_assistants()
    }

    /// Revokes `profile`'s MCP key immediately by rotating it and clears matching entries from
    /// [`Self::mcp_assistants`]. Requests using the old key are refused with HTTP 401.
    pub fn revoke_mcp_profile(&self, profile: McpProfile) -> Result<String, String> {
        let fresh = self.auth.try_rotate_mcp(profile)?;
        self.mcp_gate.forget_profile(profile);
        Ok(fresh)
    }

    /// Revokes the key backing connected assistant `id` immediately. Returns `Ok(None)` when no
    /// assistant matches `id`.
    pub fn revoke_mcp_assistant(&self, id: &str) -> Result<Option<String>, String> {
        let Some(profile) = self.mcp_gate.find_profile(id) else {
            return Ok(None);
        };
        self.revoke_mcp_profile(profile).map(Some)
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

/// Handles one MCP call with the tools of `profile`: queues its commands on `tx` and says how
/// to answer.
pub(super) fn respond(
    body: &str,
    snapshot: &RemoteState,
    view: &Mutex<Option<Vec<u8>>>,
    view_req: &AtomicU64,
    tx: &Sender<RemoteCommand>,
    profile: McpProfile,
) -> McpAnswer {
    let outcome = crate::mcp::handle_http_json_rpc(body, snapshot, view, view_req, profile);
    let status = outcome.status;
    match outcome.hand_off(|c| {
        let _ = tx.send(c);
    }) {
        Ok(response) => McpAnswer::Now(json_reply(status, response.as_ref())),
        Err(wait) => McpAnswer::Wait(wait),
    }
}

/// Releases an `Arc<AtomicUsize>` concurrency slot on drop, even if a worker panics.
struct WaitingSlot(Arc<AtomicUsize>);

impl Drop for WaitingSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Releases a `'static` `AtomicUsize` concurrency slot on drop, even if a worker panics.
struct WriterSlot(&'static AtomicUsize);

impl Drop for WriterSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn try_take_waiting(waiting: &Arc<AtomicUsize>) -> Option<WaitingSlot> {
    if waiting.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING_PREVIEWS {
        waiting.fetch_sub(1, Ordering::SeqCst);
        return None;
    }
    Some(WaitingSlot(Arc::clone(waiting)))
}

fn try_take_writer(writers: &'static AtomicUsize) -> Option<WriterSlot> {
    if writers.fetch_add(1, Ordering::SeqCst) >= MAX_LARGE_WRITERS {
        writers.fetch_sub(1, Ordering::SeqCst);
        return None;
    }
    Some(WriterSlot(writers))
}

/// Answers a waiting MCP call from a worker thread, so the server goes straight back to other
/// requests. Past [`MAX_WAITING_PREVIEWS`] (or if no thread can be made) it is answered at once:
/// with the editor's answer if it is already there, else the error.
pub(super) fn answer_later(request: tiny_http::Request, wait: McpWait, waiting: &Arc<AtomicUsize>) {
    let finish_now = |wait: &McpWait| match wait {
        McpWait::Preview(p) => p.finish(Duration::ZERO),
        McpWait::Bus(b) => b.finish(Duration::ZERO),
    };
    let Some(slot) = try_take_waiting(waiting) else {
        let body = finish_now(&wait);
        send_reply(request, json_reply(200, Some(&body)));
        return;
    };
    let worker = std::thread::Builder::new()
        .name("lumap-mcp-wait".into())
        .spawn(move || {
            let _slot = slot;
            let answer = match wait {
                McpWait::Preview(p) => p.finish(PREVIEW_TIMEOUT),
                McpWait::Bus(b) => b.finish(BUS_TIMEOUT),
            };
            send_reply(request, json_reply(200, Some(&answer)));
        });
    if let Err(e) = worker {
        // The request and slot went down with the closure; tiny_http answers a dropped one with a
        // 500 and `WaitingSlot::drop` releases the slot.
        log::warn!("phone remote: no thread for an MCP call: {e}");
    }
}

/// Sends an MCP reply inline when small (<= [`LARGE_REPLY_BYTES`]), or off the request thread
/// on a bounded worker so a slow or stalled reader never holds up phones or live Blackout.
pub(super) fn send_reply(request: tiny_http::Request, response: Reply) {
    send_reply_with(request, response, &LARGE_WRITERS);
}

/// Dispatches `POST /api/companion/mcp`.
pub(super) fn dispatch_companion_mcp(
    request: tiny_http::Request,
    served: &super::Served<'_>,
    meta: &super::RequestMeta,
    body: &str,
    snapshot: &RemoteState,
) {
    let keyed = super::caller::mcp_key_profile(served.auth, &meta.headers, &meta.method, &meta.url);
    let profile = match choose_profile(keyed, super::auth::query_value(&meta.url, "profile")) {
        Ok(profile) => profile,
        Err((status, why)) => {
            let _ = request.respond(reply(status, "text/plain", why));
            return;
        }
    };
    let client_hint = meta
        .header("X-Lumap-Lab-Client")
        .or_else(|| meta.header("User-Agent"));
    // Record the keyed profile backing this token, not a narrower `?profile=` query, so revoking
    // the assistant always rotates the real key it presented.
    if let Some(keyed_profile) = keyed {
        served
            .mcp_gate
            .record_seen(keyed_profile, client_hint, super::unix_secs());
    }
    if served.mcp_gate.is_paused() && is_mutating_call(body, profile) {
        let _ = request.respond(paused_reply(body));
        return;
    }
    let answer = respond(
        body,
        snapshot,
        served.view,
        served.view_req,
        served.tx,
        profile,
    );
    served.wake.notify();
    match answer {
        McpAnswer::Now(response) => send_reply(request, response),
        McpAnswer::Wait(wait) => {
            answer_later(request, wait, served.previews);
        }
    }
}

fn send_reply_with(request: tiny_http::Request, response: Reply, writers: &'static AtomicUsize) {
    let is_large = response
        .data_length()
        .is_none_or(|len| len > LARGE_REPLY_BYTES);
    if !is_large {
        let _ = request.respond(response);
        return;
    }
    let Some(slot) = try_take_writer(writers) else {
        let busy = serde_json::json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": {
                "code": -32000,
                "message": "Too many large MCP responses are still sending; try again shortly.",
            }
        });
        let _ = request.respond(json_reply(503, Some(&busy)));
        return;
    };
    let worker = std::thread::Builder::new()
        .name("lumap-mcp-write".into())
        .spawn(move || {
            let _slot = slot;
            let _ = request.respond(response);
        });
    if let Err(e) = worker {
        // The request and slot went down with the closure; `WriterSlot::drop` releases the slot.
        log::warn!("phone remote: no thread to write a large MCP reply: {e}");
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
    for (name, value) in [
        ("Content-Type", mime),
        ("Cache-Control", "no-store"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
    ] {
        if let Ok(h) = tiny_http::Header::from_bytes(name, value) {
            response = response.with_header(h);
        }
    }
    response
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Instant;

    fn spawn_slow_reader(
        mut slow: TcpStream,
        stop: Arc<AtomicBool>,
        chunks: Arc<AtomicUsize>,
        bytes: Arc<AtomicUsize>,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let _ = slow.set_read_timeout(Some(Duration::from_millis(500)));
            let mut buf = [0_u8; 4096];
            while !stop.load(Ordering::Acquire) {
                match slow.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        chunks.fetch_add(1, Ordering::Release);
                        bytes.fetch_add(n, Ordering::Release);
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }
        })
    }

    #[test]
    fn slow_11mb_mcp_reply_does_not_delay_phone_blackout() {
        const SLOW_BODY_BYTES: usize = 11 * 1024 * 1024;
        static TEST_WRITERS: AtomicUsize = AtomicUsize::new(0);
        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
        let addr = server.server_addr().to_ip().unwrap();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let srv = Arc::clone(&server);
        let dispatch = std::thread::spawn(move || {
            for req in srv.incoming_requests() {
                match req.url() {
                    "/slow" => {
                        let big = "a".repeat(SLOW_BODY_BYTES);
                        send_reply_with(req, reply(200, "application/json", big), &TEST_WRITERS);
                        let _ = started_tx.send(());
                    }
                    "/blackout" => {
                        send_reply_with(
                            req,
                            reply(200, "application/json", "{\"ok\":true}".into()),
                            &TEST_WRITERS,
                        );
                    }
                    "/stop" => {
                        let _ = req.respond(reply(200, "text/plain", "bye".into()));
                        break;
                    }
                    _ => {
                        let _ = req.respond(reply(404, "text/plain", "nope".into()));
                    }
                }
            }
        });

        let mut slow = TcpStream::connect(addr).unwrap();
        slow.write_all(b"GET /slow HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();

        // Drain slowly in 4 KiB chunks, sleeping between reads while Blackout runs.
        let stop_slow = Arc::new(AtomicBool::new(false));
        let chunks = Arc::new(AtomicUsize::new(0));
        let bytes = Arc::new(AtomicUsize::new(0));
        let reader = spawn_slow_reader(
            slow,
            Arc::clone(&stop_slow),
            Arc::clone(&chunks),
            Arc::clone(&bytes),
        );
        let ready_deadline = Instant::now() + Duration::from_secs(2);
        while chunks.load(Ordering::Acquire) < 3 && Instant::now() < ready_deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(chunks.load(Ordering::Acquire) >= 3);
        assert_eq!(TEST_WRITERS.load(Ordering::SeqCst), 1);

        let t0 = Instant::now();
        let mut phone = TcpStream::connect(addr).unwrap();
        phone
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        phone
            .write_all(b"POST /blackout HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut out = String::new();
        phone.read_to_string(&mut out).unwrap();
        let elapsed = t0.elapsed();
        assert!(
            out.contains("200 OK") && out.contains("\"ok\":true"),
            "{out}"
        );
        assert!(
            elapsed < Duration::from_millis(100),
            "phone blackout delayed by slow 11 MB MCP reply: {elapsed:?}"
        );
        assert_eq!(TEST_WRITERS.load(Ordering::SeqCst), 1);

        // Stop the slow reader so the writer thread unwinds and releases its slot.
        stop_slow.store(true, Ordering::Release);
        reader.join().unwrap();
        assert!(bytes.load(Ordering::Acquire) < SLOW_BODY_BYTES);
        let mut stop = TcpStream::connect(addr).unwrap();
        stop.write_all(b"GET /stop HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        dispatch.join().unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while TEST_WRITERS.load(Ordering::SeqCst) != 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(TEST_WRITERS.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn slot_guards_release_on_panic() {
        static PANIC_WRITERS: AtomicUsize = AtomicUsize::new(0);
        let waiting = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&waiting);
        let res = std::panic::catch_unwind(move || {
            let _guard = try_take_waiting(&w).unwrap();
            assert_eq!(w.load(Ordering::SeqCst), 1);
            panic!("boom");
        });
        assert!(res.is_err());
        assert_eq!(waiting.load(Ordering::SeqCst), 0);

        let res = std::panic::catch_unwind(|| {
            let _guard = try_take_writer(&PANIC_WRITERS).unwrap();
            assert_eq!(PANIC_WRITERS.load(Ordering::SeqCst), 1);
            panic!("boom");
        });
        assert!(res.is_err());
        assert_eq!(PANIC_WRITERS.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn large_reply_returns_503_immediately_when_writer_limit_is_full() {
        static FULL_WRITERS: AtomicUsize = AtomicUsize::new(MAX_LARGE_WRITERS);
        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
        let addr = server.server_addr().to_ip().unwrap();
        let srv = Arc::clone(&server);
        let dispatch = std::thread::spawn(move || {
            for req in srv.incoming_requests().take(2) {
                if req.url() == "/big" {
                    let big = "b".repeat(LARGE_REPLY_BYTES + 1);
                    send_reply_with(req, reply(200, "application/json", big), &FULL_WRITERS);
                } else {
                    send_reply_with(
                        req,
                        reply(200, "application/json", "{\"ok\":true}".into()),
                        &FULL_WRITERS,
                    );
                }
            }
        });

        let mut c1 = TcpStream::connect(addr).unwrap();
        c1.write_all(b"GET /big HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut big_out = String::new();
        c1.read_to_string(&mut big_out).unwrap();
        assert!(big_out.contains("503"), "{big_out}");

        let mut c2 = TcpStream::connect(addr).unwrap();
        c2.write_all(b"GET /small HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut small_out = String::new();
        c2.read_to_string(&mut small_out).unwrap();
        assert!(small_out.contains("200 OK"), "{small_out}");

        dispatch.join().unwrap();
        assert_eq!(FULL_WRITERS.load(Ordering::SeqCst), MAX_LARGE_WRITERS);
    }

    #[test]
    fn reply_sets_baseline_security_headers() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr().to_ip().unwrap();
        let dispatch = std::thread::spawn(move || {
            if let Some(req) = server.incoming_requests().next() {
                let _ = req.respond(reply(403, "text/plain", "denied".into()));
            }
        });
        let mut client = TcpStream::connect(addr).unwrap();
        client
            .write_all(b"POST /api/companion/mcp HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut out = String::new();
        client.read_to_string(&mut out).unwrap();
        dispatch.join().unwrap();
        let lower = out.to_ascii_lowercase();
        for expected in [
            "cache-control: no-store",
            "referrer-policy: no-referrer",
            "x-content-type-options: nosniff",
            "x-frame-options: deny",
        ] {
            assert!(
                lower.contains(expected),
                "missing header {expected:?} in response:\n{out}"
            );
        }
    }
}
