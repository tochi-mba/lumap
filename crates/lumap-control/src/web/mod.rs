//! The phone remote: a tiny HTTP server with one static page and a JSON API.
//!
//! The app publishes a [`RemoteState`] snapshot when something changes; the server pushes
//! what changed to every open page over `GET /api/v1/events` (server-sent events), answers
//! `GET /api/state` with the same slim view, and turns `POST /api/param` and `POST
//! /api/cue/go` into [`RemoteCommand`]s the app drains. Every link carries a token that says
//! which [`RemoteRole`] it is for, and the server refuses what that role may not do.
#[cfg(test)]
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use lumap_core::params::ParamAddress;
#[cfg(test)]
use lumap_core::params::{ParamPatch, ParamValue};

mod types;
pub use types::{
    ActionReply, RemoteAmbient, RemoteCommand, RemoteCue, RemoteEdge, RemoteGame, RemoteGo,
    RemoteMoment, RemoteScreenSummary, RemoteState, RemoteTransport,
};
use types::{
    BackBody, CueBody, GameInputBody, LightBody, NotifyBody, PairBody, ParamBody, RoomEdgeBody,
    StylePackBody,
};

/// The page served at `/`.
pub const PAGE: &str = include_str!("../../assets/remote.html");
/// The page's style sheet, served at `/remote.css`.
pub const PAGE_CSS: &str = include_str!("../../assets/remote.css");
/// The page's script, served at `/remote.js`: sync, the tabs, the Show and Room tabs.
pub const PAGE_JS: &str = include_str!("../../assets/remote.js");
/// The Companion and Game tabs' script, served at `/remote-companion.js`, after `remote.js`.
pub const PAGE_COMPANION_JS: &str = include_str!("../../assets/remote-companion.js");
/// The Ask tab's script, served at `/remote-ask.js`. It runs last and starts the page.
pub const PAGE_ASK_JS: &str = include_str!("../../assets/remote-ask.js");
/// The web-app manifest, served at `/manifest.webmanifest` ("Add to Home Screen").
pub const PAGE_MANIFEST: &str = include_str!("../../assets/remote.webmanifest");
/// The page's icon, served at `/icon.svg`.
pub const PAGE_ICON: &str = include_str!("../../assets/remote-icon.svg");

/// The files the page is made of, by path: the MIME type and the text. They hold no secrets
/// and are served to anyone, because the page has to load before it can ask for the PIN.
#[must_use]
pub fn static_asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/" | "/index.html" => Some(("text/html; charset=utf-8", PAGE)),
        "/remote.css" => Some(("text/css; charset=utf-8", PAGE_CSS)),
        "/remote.js" => Some(("text/javascript; charset=utf-8", PAGE_JS)),
        "/remote-companion.js" => Some(("text/javascript; charset=utf-8", PAGE_COMPANION_JS)),
        "/remote-ask.js" => Some(("text/javascript; charset=utf-8", PAGE_ASK_JS)),
        "/manifest.webmanifest" => Some(("application/manifest+json", phones::manifest_json())),
        "/icon.svg" => Some(("image/svg+xml", PAGE_ICON)),
        _ => assets::static_asset(path),
    }
}

/// Handles are exported in [`crate::web::types`] and [`crate::web`].
mod assets;
mod assistant;
pub mod auth;
mod caller;
pub mod cast;
mod companion;
pub mod crowd;
mod device_routes;
pub mod dock;
mod game_seat;
mod intake;
mod mcp_route;
pub mod nics;
pub mod palette;
mod panel_routes;
pub mod phones;
pub mod photo_upload;
pub mod roles;
pub mod room_walk;
pub mod second_screen;
pub mod sketchpad;
pub mod soundboard;
mod stream;
pub mod tls;
pub mod trackpad_keyboard;
mod widget_routes;
pub mod window_remote;
pub mod wire;
pub use auth::RemoteAuth;
use companion::companion_view_response;
pub(crate) use companion::{companion_ambient_change, parse_companion_command};
pub use intake::RemoteContact;
pub use mcp_route::{mcp_profile_may_do, McpAssistantInfo};
pub use nics::{lan_interfaces, lan_ip, rescan_lan_interfaces, LanInterface, NicKind};
pub use roles::RemoteRole;
use stream::Hub;

mod routes;
pub use routes::{
    commands, parse_request, parse_request_as, post_allowed, route, ParsedWebRequest,
};

/// What a role is told when it asks for something that is not its to ask for.
const FORBIDDEN: &str = r#"{"error":"this link is not allowed to do that"}"#;

#[cfg(test)]
use auth::handle_pair;

fn send_http_text(
    request: tiny_http::Request,
    status: u16,
    mime: &str,
    text: String,
    set_cookie: Option<String>,
) {
    send_http_text_opt(request, status, mime, text, set_cookie, false);
}

fn send_http_text_opt(
    request: tiny_http::Request,
    status: u16,
    mime: &str,
    text: String,
    set_cookie: Option<String>,
    close: bool,
) {
    let mut response = tiny_http::Response::from_string(text).with_status_code(status);
    if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", mime) {
        response = response.with_header(h);
    }
    if close {
        if let Ok(h) = tiny_http::Header::from_bytes("Connection", "close") {
            response = response.with_header(h);
        }
    }
    if let Some(cookie) = set_cookie {
        if let Ok(h) = tiny_http::Header::from_bytes("Set-Cookie", cookie.as_bytes()) {
            response = response.with_header(h);
        }
    }
    let _ = request.respond(response);
}

/// Sends one of the page's own files. `no-cache` makes the browser ask again each time, so a
/// newer lumap is never driven by an older copy of its page.
fn send_static(
    request: tiny_http::Request,
    mime: &str,
    text: &'static str,
    set_cookie: Option<String>,
) {
    let mut response = tiny_http::Response::from_string(text).with_status_code(200);
    for (name, value) in [
        ("Content-Type", Some(mime.to_string())),
        ("Cache-Control", Some("no-cache".to_string())),
        ("Set-Cookie", set_cookie),
    ] {
        if let Some(Ok(header)) = value.map(|v| tiny_http::Header::from_bytes(name, v.as_bytes())) {
            response = response.with_header(header);
        }
    }
    let _ = request.respond(response);
}

/// The running server.
pub struct RemoteServer {
    /// Repaint signal for pending input.
    pub wake: crate::InputWake,
    addr: SocketAddr,
    tls_relay_port: u16,
    reachability: intake::Gate,
    gate_thread: Option<std::thread::JoinHandle<()>>,
    auth: Arc<RemoteAuth>,
    mcp_gate: Arc<mcp_route::McpGate>,
    phones: Arc<phones::PhoneStore>,
    hub: Arc<Hub>,
    companion_view_png: Arc<Mutex<Option<Vec<u8>>>>,
    last_view_request: Arc<AtomicU64>,
    last_events_read: Arc<AtomicU64>,
    photos_in: Arc<photo_upload::PhotoUploadInbox>,
    rx: Receiver<RemoteCommand>,
    stop: Arc<AtomicBool>,

    /// The same server over https, once [`RemoteServer::serve_secure`] opened it.
    secure: Option<tls::SecureDoor>,
    /// Keeps that door open, once asked to ([`RemoteServer::keep_secure`]).
    keeper: Option<tls::keeper::DoorKeeper>,
}

impl std::fmt::Debug for RemoteServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteServer")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

/// What a request says about itself, read once.
struct RequestMeta {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
}

impl RequestMeta {
    fn of(request: &tiny_http::Request) -> Self {
        Self {
            method: request.method().as_str().to_ascii_uppercase(),
            url: request.url().to_string(),
            headers: request
                .headers()
                .iter()
                .map(|h| {
                    (
                        h.field.as_str().as_str().to_string(),
                        h.value.as_str().to_string(),
                    )
                })
                .collect(),
        }
    }

    fn path(&self) -> &str {
        self.url.split('?').next().unwrap_or("")
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// See [`post_allowed`].
    fn may_post(&self) -> bool {
        post_allowed(
            &self.method,
            self.header("Content-Type"),
            self.header("Origin"),
            self.header("Host"),
        )
    }
}

/// At most this many companion view image responses may stream concurrently on their own threads.
const MAX_VIEW_RESPONSES: usize = 16;

/// The parts of a running server a request is answered from.
struct Served<'a> {
    wake: &'a crate::InputWake,
    stop: &'a AtomicBool,
    gate: &'a intake::Gate,
    auth: &'a Arc<RemoteAuth>,
    mcp_gate: &'a Arc<mcp_route::McpGate>,
    phones: &'a Arc<phones::PhoneStore>,
    key_limiter: &'a Mutex<lumap_core::couch_input::KeyRateLimiter>,
    hub: &'a Arc<Hub>,
    view: &'a Mutex<Option<Vec<u8>>>,
    view_req: &'a AtomicU64,
    view_responses: &'a Arc<AtomicUsize>,
    events_read: &'a AtomicU64,
    photos_in: &'a Arc<photo_upload::PhotoUploadInbox>,
    tx: &'a Sender<RemoteCommand>,
    /// MCP previews waiting for the editor on their own threads.
    previews: &'a Arc<AtomicUsize>,
}

/// True when a request reads the companion's event feed (`GET /api/companion/events`, or the
/// MCP `companion_events` tool): an outside AI is listening.
#[must_use]
pub fn reads_companion_events(method: &str, path: &str, body: &str) -> bool {
    match (method, path) {
        ("GET", "/api/companion/events") => true,
        ("POST", "/api/companion/mcp") => serde_json::from_str::<serde_json::Value>(body)
            .is_ok_and(|v| {
                let calls = match v {
                    serde_json::Value::Array(batch) => batch,
                    one => vec![one],
                };
                calls
                    .iter()
                    .any(|c| c["params"]["name"].as_str() == Some("companion_events"))
            }),
        _ => false,
    }
}

fn authorize_and_read(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    pairing: bool,
    hook_req: bool,
    role: Option<RemoteRole>,
) -> Option<(tiny_http::Request, String)> {
    let peer_addr = request.remote_addr().copied();
    let method = meta.method.as_str();
    let allowed = meta.may_post();
    let unread_body = method != "GET" && method != "HEAD" && request.body_length().unwrap_or(1) > 0;
    let fixed_empty_body = request.body_length() == Some(0);
    let reject = |request: tiny_http::Request, status: u16, text: &str| {
        if request.body_length().is_none_or(|n| n > 64 * 1024) && method != "GET" {
            served.gate.drop_addr(peer_addr);
        }
        if unread_body {
            served.gate.close_upload(peer_addr);
        }
        send_http_text_opt(
            request,
            status,
            "application/json",
            text.into(),
            None,
            unread_body,
        );
    };
    let notify_ok =
        caller::is_notify_only_authorized(served.auth, &meta.headers, method, meta.path());
    let public_post = pairing
        || hook_req
        || notify_ok
        || meta.path() == "/api/phones/invite/redeem"
        || meta.path() == "/api/phones/pending";
    if !public_post && role.is_none() {
        reject(request, 401, r#"{"error":"authentication required"}"#);
        return None;
    }
    if !allowed {
        reject(request, 403, FORBIDDEN);
        return None;
    }
    if method == "POST" {
        let limit = routes::post_body_limit(meta.path());
        if request.body_length().is_none_or(|n| n > limit) {
            served.gate.close_upload(peer_addr);
            send_http_text_opt(
                request,
                413,
                "application/json",
                r#"{"error":"missing or excessive body length"}"#.into(),
                None,
                true,
            );
            return None;
        }
        return intake::read(request, pairing, served.gate);
    }
    if !fixed_empty_body && !served.gate.complete(&request) {
        served.gate.drop_addr(peer_addr);
        return None;
    }
    Some((request, String::new()))
}

fn handle_early_static_or_upload(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    fixed_empty_body: bool,
    peer_addr: Option<SocketAddr>,
    _phone: std::net::IpAddr,
) -> Option<tiny_http::Request> {
    let (method, path) = (meta.method.as_str(), meta.path());
    if method == "GET" {
        if let Some((mime, text)) = static_asset(path) {
            if !fixed_empty_body && !served.gate.complete(&request) {
                served.gate.drop_addr(peer_addr);
                return None;
            }
            let (cookie, kept) = caller::cookie_for_index_request(
                served.auth,
                served.phones,
                &meta.headers,
                &meta.url,
                unix_secs(),
            );
            if let Some(role) = kept.filter(|_| matches!(path, "/" | "/index.html")) {
                let location = if role == RemoteRole::Full {
                    "/?already=1".to_string()
                } else {
                    format!("/?role={}&already=1", role.slug())
                };
                let mut response = tiny_http::Response::empty(303);
                for (name, value) in [
                    ("Location", location.as_str()),
                    ("Cache-Control", "no-store"),
                ] {
                    if let Ok(header) = tiny_http::Header::from_bytes(name, value.as_bytes()) {
                        response = response.with_header(header);
                    }
                }
                let _ = request.respond(response);
            } else {
                send_static(request, mime, text, cookie);
            }
            return None;
        }
        if let Some((mime, bytes)) = assets::static_binary_asset(path) {
            if !fixed_empty_body && !served.gate.complete(&request) {
                served.gate.drop_addr(peer_addr);
                return None;
            }
            assets::send_binary_asset(request, mime, bytes, None);
            return None;
        }
    }
    if path.starts_with("/go/")
        || (path.starts_with("/api/shortcut/") && !path.starts_with("/api/shortcuts"))
    {
        panel_routes::serve_public_shortcut(request, served, meta, fixed_empty_body);
        return None;
    }
    Some(request)
}

#[allow(clippy::too_many_lines)]
fn handle_remote_request(request: tiny_http::Request, served: &Served<'_>) {
    let Some(phone) = served.gate.peer(&request) else {
        return;
    };
    let peer_addr = request.remote_addr().copied();
    if request
        .headers()
        .iter()
        .any(|h| h.field.equiv("Transfer-Encoding"))
    {
        served.gate.drop_addr(peer_addr);
        send_http_text(
            request,
            413,
            "application/json",
            r#"{"error":"chunked uploads are not supported"}"#.into(),
            None,
        );
        return;
    }
    let fixed_empty_body = request.body_length() == Some(0);
    if fixed_empty_body && !served.gate.complete(&request) {
        served.gate.drop_addr(peer_addr);
        return;
    }
    let meta = RequestMeta::of(&request);
    let Some(request) =
        handle_early_static_or_upload(request, served, &meta, fixed_empty_body, peer_addr, phone)
    else {
        return;
    };
    let (method, path) = (meta.method.as_str(), meta.path());
    let pairing = method == "POST" && path == "/api/pair";
    let hook_req = method == "POST" && path.starts_with("/api/hook/");
    let (role, caller_phone, party) = caller::resolve_caller_at(
        served.auth,
        served.phones,
        &meta.headers,
        &meta.url,
        unix_secs(),
    );
    if method == "POST" && path == "/api/cast/upload" {
        cast::handle_cast_upload_http(request, served, &meta, role);
        return;
    }
    if method == "POST" && path == photo_upload::UPLOAD_PATH {
        photo_upload::handle_http(
            request,
            served.gate,
            served.wake,
            served.photos_in,
            &meta,
            role,
        );
        return;
    }
    let allowed = meta.may_post();
    let Some((request, body)) = authorize_and_read(request, served, &meta, pairing, hook_req, role)
    else {
        return;
    };
    if served.stop.load(Ordering::Relaxed) || !served.gate.complete(&request) {
        served.gate.drop_addr(peer_addr);
        return;
    }
    if pairing {
        let (st, mime, text, cookie) = device_routes::handle_pair_with_phones(
            phone,
            served.auth,
            served.phones,
            allowed,
            &body,
            false,
            unix_secs(),
        );
        send_http_text(request, st, mime, text, cookie);
        return;
    }
    if hook_req {
        panel_routes::dispatch_inbound_hook(request, served, &meta, body);
        return;
    }
    if path == "/api/phones" || path.starts_with("/api/phones/") {
        device_routes::dispatch_phones(request, served, &meta, caller_phone.as_ref(), role, &body);
        return;
    }
    if method == "POST"
        && path == "/api/notify"
        && role.is_none()
        && caller::is_notify_only_authorized(served.auth, &meta.headers, method, path)
    {
        dispatch(request, served, &meta, RemoteRole::Room, None, &body, party);
        return;
    }
    let Some(role) = role else {
        return;
    };
    if method == "GET" && !role.may_read(path) {
        send_http_text(request, 403, "application/json", FORBIDDEN.into(), None);
        return;
    }
    if reads_companion_events(method, path, &body) {
        served
            .events_read
            .store(unix_secs().max(1), Ordering::Relaxed);
    }
    if method == "GET" && (path == "/api/v1/events" || path == "/api/companion/view.png") {
        serve_special_get(request, served, &meta, role, caller_phone.as_ref(), party);
        return;
    }
    dispatch(
        request,
        served,
        &meta,
        role,
        caller_phone.as_ref(),
        &body,
        party,
    );
}

fn serve_special_get(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    role: RemoteRole,
    caller_phone: Option<&phones::KnownPhoneSummary>,
    party: u64,
) {
    if meta.path() == "/api/v1/events" {
        let ask_seq = auth::query_value(&meta.url, "ask_since")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let snap = served.hub.snapshot();
        let caller_seat = served
            .auth
            .seat_code_from_headers(&meta.headers)
            .and_then(|c| snap.seat_map.get(&c).copied());
        let guard =
            caller::stream_phone_guard(served.auth, served.phones, caller_phone, role, party);
        stream::serve(request, served.hub, role, ask_seq, caller_seat, guard);
    } else {
        served.view_req.store(unix_secs().max(1), Ordering::Relaxed);
        let response = companion_view_response(served.view);
        if served.view_responses.fetch_add(1, Ordering::SeqCst) >= MAX_VIEW_RESPONSES {
            served.view_responses.fetch_sub(1, Ordering::SeqCst);
            send_http_text_opt(
                request,
                503,
                "application/json",
                r#"{"error":"too many companion view requests"}"#.into(),
                None,
                true,
            );
            return;
        }
        let count = Arc::clone(served.view_responses);
        if std::thread::Builder::new()
            .name("lumap-remote-view".into())
            .spawn(move || {
                let _ = request.respond(response);
                count.fetch_sub(1, Ordering::SeqCst);
            })
            .is_err()
        {
            served.view_responses.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

fn dispatch(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    role: RemoteRole,
    caller_phone: Option<&phones::KnownPhoneSummary>,
    body: &str,
    party: u64,
) {
    let method = meta.method.as_str();
    let snapshot = served.hub.snapshot();
    if method == "POST" && meta.path() == "/api/companion/mcp" {
        mcp_route::dispatch_companion_mcp(request, served, meta, body, &snapshot);
        return;
    }
    if method == "POST" && matches!(meta.path(), "/api/game/join" | "/api/game/crowd/watch") {
        game_seat::dispatch_game_seat(request, served, meta, role, caller_phone, body, party);
        return;
    }
    let seat_code = served.auth.seat_code_from_headers(&meta.headers);
    let caller_seat = seat_code
        .as_deref()
        .and_then(|c| snapshot.seat_map.get(c).copied());
    let action_id = if method == "POST" {
        routes::extract_action_id(meta.path(), body, meta.header("X-Lumap-Action-Id"))
    } else {
        None
    };
    let stream_id = meta
        .header("X-Lumap-Client")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut parsed = routes::parse_request_with_context(
        role,
        seat_code.as_deref(),
        caller_seat,
        caller_phone.map(|p| p.id.as_str()),
        Some(served.key_limiter),
        method,
        &meta.url,
        body,
        &snapshot,
    );
    caller::stamp_party(&mut parsed.commands, role, body, party);
    let (status, mime, text) =
        finish_parsed_dispatch(served, parsed, action_id, stream_id.as_deref());
    send_http_text(request, status, mime, text, None);
}

fn finish_parsed_dispatch(
    served: &Served<'_>,
    parsed: ParsedWebRequest,
    action_id: Option<String>,
    stream_id: Option<&str>,
) -> (u16, &'static str, String) {
    if parsed.status != 200 {
        return (parsed.status, parsed.mime, parsed.body);
    }
    if let Some(id) = action_id.filter(|_| !parsed.commands.is_empty()) {
        let total = parsed.commands.len();
        for (i, c) in parsed.commands.into_iter().enumerate() {
            let cmd = if i + 1 == total {
                RemoteCommand::Tracked {
                    command: Box::new(c),
                    reply: ActionReply::new(
                        Arc::clone(served.hub),
                        stream_id.map(str::to_string),
                        id.clone(),
                    ),
                }
            } else {
                c
            };
            let _ = served.tx.send(cmd);
            served.wake.notify();
        }
        return (
            202,
            "application/json",
            serde_json::json!({ "id": id }).to_string(),
        );
    }
    for c in parsed.commands {
        let _ = served.tx.send(c);
        served.wake.notify();
    }
    (parsed.status, parsed.mime, parsed.body)
}

impl RemoteServer {
    /// Binds `0.0.0.0:port` (`0` picks a free port) and serves on a background thread.
    pub fn bind(port: u16) -> Result<Self, String> {
        Self::bind_with_phones(port, Arc::new(phones::PhoneStore::new_in_memory()))
    }

    /// Binds `0.0.0.0:port` sharing `phones` with the desktop editor UI.
    pub fn bind_with_phones(port: u16, phones: Arc<phones::PhoneStore>) -> Result<Self, String> {
        Self::bind_with_phones_and_keys(port, phones, None)
    }

    /// Binds `0.0.0.0:port` sharing `phones` and reusing saved keys from `persisted` when present.
    pub fn bind_with_phones_and_keys(
        port: u16,
        phones: Arc<phones::PhoneStore>,
        persisted: Option<&auth::PersistedRemoteKeys>,
    ) -> Result<Self, String> {
        let server = tiny_http::Server::http(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let upstream = crate::platform::listen_addr_ip(server.server_addr())?;
        let stop = Arc::new(AtomicBool::new(false));
        let gate = intake::Gate::default();
        let reachability = gate.clone();
        let (addr, tls_relay_port, gate_thread) =
            gate.listen(port, upstream.port(), Arc::clone(&stop))?;
        let auth = Arc::new(RemoteAuth::try_following_persisted(
            phones.party_count(),
            persisted,
        )?);
        let mcp_gate = Arc::new(mcp_route::McpGate::default());
        let key_limiter = Arc::new(Mutex::new(
            lumap_core::couch_input::KeyRateLimiter::default(),
        ));
        let hub = Arc::new(Hub::new());
        let companion_view_png = Arc::new(Mutex::new(None::<Vec<u8>>));
        let last_view_request = Arc::new(AtomicU64::new(0));
        let last_events_read = Arc::new(AtomicU64::new(0));
        let photos_in = Arc::new(photo_upload::PhotoUploadInbox::default());
        let (tx, rx): (Sender<RemoteCommand>, Receiver<RemoteCommand>) = channel();
        let wake = crate::InputWake::default();
        let signal = wake.clone();
        let (auth_t, mcp_gate_t, phones_t, limiter_t, hub_t, view_t, view_req_t, stop_t) = (
            Arc::clone(&auth),
            Arc::clone(&mcp_gate),
            Arc::clone(&phones),
            Arc::clone(&key_limiter),
            Arc::clone(&hub),
            Arc::clone(&companion_view_png),
            Arc::clone(&last_view_request),
            Arc::clone(&stop),
        );
        let events_read_t = Arc::clone(&last_events_read);
        let photos_in_t = Arc::clone(&photos_in);
        let previews_t = Arc::new(AtomicUsize::new(0));
        let view_responses_t = Arc::new(AtomicUsize::new(0));
        std::thread::Builder::new()
            .name("lumap-remote".into())
            .spawn(move || {
                let served = Served {
                    gate: &gate,
                    stop: &stop_t,
                    wake: &signal,
                    auth: &auth_t,
                    mcp_gate: &mcp_gate_t,
                    phones: &phones_t,
                    key_limiter: &limiter_t,
                    hub: &hub_t,
                    view: &view_t,
                    view_req: &view_req_t,
                    view_responses: &view_responses_t,
                    events_read: &events_read_t,
                    photos_in: &photos_in_t,
                    tx: &tx,
                    previews: &previews_t,
                };
                intake::serve_in_lanes(&server, &served, handle_remote_request);
            })
            .map_err(|e| {
                stop.store(true, Ordering::Relaxed);
                e.to_string()
            })?;
        log::info!("phone remote on http://{addr}");
        Ok(Self {
            wake,
            addr,
            tls_relay_port,
            reachability,
            gate_thread: Some(gate_thread),
            auth,
            mcp_gate,
            phones,
            hub,
            companion_view_png,
            last_view_request,
            last_events_read,
            photos_in,
            rx,
            stop,

            secure: None,
            keeper: None,
        })
    }

    /// Returns the shared [`phones::PhoneStore`] used by HTTP endpoints and desktop UI.
    #[must_use]
    pub fn phones(&self) -> Arc<phones::PhoneStore> {
        Arc::clone(&self.phones)
    }

    /// Opens the secure door: the same page and API over https on `port` (`0` picks a free
    /// one), with the certificate kept in `dir` (made there for this machine's addresses when
    /// it is missing, out of date, or lacks one of them). Phones get *Hold to talk*, the Wake
    /// Lock and the light sensor there. The addresses are the ones known now ([`lan_ip`] and
    /// [`lan_interfaces`], which are listed in the background at first): open it again once
    /// they are listed, or after a rescan, and the certificate is made again if one is new.
    /// Returns the address and whether the certificate is new (phones warn about a new one
    /// once).
    pub fn serve_secure(
        &mut self,
        dir: &std::path::Path,
        port: u16,
    ) -> Result<(SocketAddr, bool), String> {
        let names: Vec<String> = lan_interfaces()
            .iter()
            .map(|n| n.ip.to_string())
            .chain(lan_ip().map(|ip| ip.to_string()))
            .collect();
        self.serve_secure_for(dir, port, &names)
    }

    /// [`Self::serve_secure`] with the addresses the certificate must name given (loopback and
    /// `localhost` are always added).
    pub fn serve_secure_for(
        &mut self,
        dir: &std::path::Path,
        port: u16,
        names: &[String],
    ) -> Result<(SocketAddr, bool), String> {
        // A door already open lets go of its port first, so it can be opened again on it.
        self.secure = None;
        let (cert, made) = tls::cert::load_or_make(dir, names, unix_secs())?;
        let door = tls::SecureDoor::open(port, &cert, self.tls_relay_port)?;
        let addr = door.addr();
        self.secure = Some(door);
        self.publish((*self.hub.snapshot()).clone());
        Ok((addr, made))
    }

    /// Where the secure door listens, while it is open.
    #[must_use]
    pub fn secure_addr(&self) -> Option<SocketAddr> {
        self.secure
            .as_ref()
            .filter(|door| door.is_open())
            .map(tls::SecureDoor::addr)
    }

    /// Keeps a secure door open from now on, on `port` or a free one when that is taken, with
    /// the certificate kept in `dir`. Nothing opens here: [`Self::poll_secure`] does it.
    pub fn keep_secure(&mut self, dir: std::path::PathBuf, port: u16) {
        self.keeper = Some(tls::keeper::DoorKeeper::new(dir, port));
    }

    /// Opens the door of [`Self::keep_secure`] once its certificate is ready, and has one made
    /// again when `picked` or an address this machine is now known to have is not in it. The
    /// door then keeps its port. Never waits, so it can be called every frame. True when the
    /// door has just opened.
    pub fn poll_secure(&mut self, picked: Option<std::net::IpAddr>) -> bool {
        let Some(keeper) = &mut self.keeper else {
            return false;
        };
        let names: Vec<String> = lan_interfaces()
            .iter()
            .map(|n| std::net::IpAddr::V4(n.ip))
            .chain(lan_ip())
            .chain(picked)
            .map(|ip| ip.to_string())
            .collect();
        let opened = keeper.poll(&names, &mut self.secure, self.tls_relay_port);
        if opened {
            self.publish((*self.hub.snapshot()).clone());
        }
        opened
    }

    /// Distinct non-self phone count and time of the latest non-self request, if any arrived.
    #[must_use]
    pub fn contact_summary(&self) -> Option<RemoteContact> {
        self.reachability.contact_summary()
    }

    /// Bound address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Cryptographic bearer/QR token for full control right now.
    pub fn token(&self) -> String {
        self.auth.token()
    }

    /// Notify-only token accepted exclusively by `POST /api/notify`.
    pub fn notify_token(&self) -> String {
        self.auth.notify_token()
    }

    /// Ends `role`'s current link, rotating its token and dropping open streams for it.
    pub fn try_rotate_role(&self, role: RemoteRole) -> Result<String, String> {
        self.auth.try_rotate_role(role)
    }

    /// Snapshot of all current keys for persisting in `this-computer.toml`.
    pub fn persisted_keys(&self) -> auth::PersistedRemoteKeys {
        self.auth.persisted_keys()
    }

    /// The token a link for `role` carries. A request that shows it is held to that role.
    pub fn role_token(&self, role: RemoteRole) -> String {
        self.auth.token_for(role)
    }

    /// 6-digit numeric PIN displayed alongside the QR code for manual browser pairing.
    pub fn pin(&self) -> String {
        self.auth.pin()
    }

    /// Publishes a new snapshot for the page. Open pages are sent what changed; publishing
    /// the same snapshot again sends nothing.
    pub fn publish(&self, mut state: RemoteState) {
        state.secure_port = self.secure_addr().map(|a| a.port());
        self.hub.publish(state);
    }

    /// Pages listening for changes right now (open event streams).
    pub fn connected(&self) -> usize {
        self.hub.streams()
    }

    /// Publishes the latest PNG frame served on `GET /api/companion/view.png`.
    pub fn publish_companion_view(&self, png: Option<Vec<u8>>) {
        if let Ok(mut v) = self.companion_view_png.lock() {
            *v = png;
        }
    }

    /// Returns the shared buffer storing `GET /api/companion/view.png` bytes for background workers.
    #[must_use]
    pub fn view_png_target(&self) -> Arc<Mutex<Option<Vec<u8>>>> {
        Arc::clone(&self.companion_view_png)
    }

    /// True if an external client fetched `/api/companion/view.png` within `within_secs`.
    #[must_use]
    pub fn recent_view_request(&self, within_secs: u64) -> bool {
        let last = self.last_view_request.load(Ordering::Relaxed);
        last > 0 && unix_secs().saturating_sub(last) <= within_secs
    }

    /// True if a client read the companion's event feed (`GET /api/companion/events` or the
    /// MCP `companion_events` tool) within `within_secs`: an outside AI is listening.
    #[must_use]
    pub fn recent_events_read(&self, within_secs: u64) -> bool {
        let last = self.last_events_read.load(Ordering::Relaxed);
        last > 0 && unix_secs().saturating_sub(last) <= within_secs
    }

    /// Drains validated photos uploaded via `POST /api/photo/upload` since the last call.
    #[must_use]
    pub fn drain_photos(&self) -> Vec<photo_upload::UploadedPhoto> {
        self.photos_in.drain()
    }

    /// Commands received since the last call.
    pub fn drain(&self) -> Vec<RemoteCommand> {
        let mut out = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(c) => out.push(c),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return out,
            }
        }
    }
}

impl Drop for RemoteServer {
    fn drop(&mut self) {
        // Every open page is told the remote stopped, then its stream ends cleanly before sockets close.
        let had_streams = self.hub.streams() > 0;
        self.hub.close();
        let deadline = Instant::now() + Duration::from_millis(100);
        while self.hub.streams() > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        if had_streams {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.stop.store(true, Ordering::SeqCst);
        self.secure = None;
        if let Some(t) = self.gate_thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// QR code modules for a URL (true = dark), row-major with its width.
pub fn qr_modules(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let w = code.width();
    Some((
        w,
        code.to_colors()
            .into_iter()
            .map(|c| c == qrcode::Color::Dark)
            .collect(),
    ))
}

#[cfg(test)]
mod remote_links_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
