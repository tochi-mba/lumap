//! The phone remote: a tiny HTTP server with one static page and a JSON API.
//!
//! The app publishes a [`RemoteState`] snapshot when something changes; the server pushes
//! what changed to every open page over `GET /api/v1/events` (server-sent events), answers
//! `GET /api/state` with the same slim view, and turns `POST /api/param` and `POST
//! /api/cue/go` into [`RemoteCommand`]s the app drains. Every link carries a token that says
//! which [`RemoteRole`] it is for, and the server refuses what that role may not do. Vanilla
//! JS, no CDN, works on any phone browser.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use lumap_core::params::ParamAddress;
use lumap_core::params::{ParamPatch, ParamValue};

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
        "/manifest.webmanifest" => Some(("application/manifest+json", PAGE_MANIFEST)),
        "/icon.svg" => Some(("image/svg+xml", PAGE_ICON)),
        _ => None,
    }
}

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteState {
    /// Show name.
    pub name: String,
    /// Live parameters.
    pub params: BTreeMap<String, ParamValue>,
    /// Cues in order.
    pub cues: Vec<RemoteCue>,
    /// Index of the current cue.
    pub current: Option<usize>,
    /// The show is being recorded through the camera.
    #[serde(default)]
    pub recording: bool,
    /// What is on the wall and why, in the words the app itself shows.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wall: String,
    /// The ambient scene, when the show has one.
    #[serde(default)]
    pub ambient: Option<RemoteAmbient>,
    /// Where a running show is, for the page's Pause and position bar; `None` while nothing
    /// runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<RemoteTransport>,
    /// Live AI Companion snapshot (`lumap.companion.v1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<serde_json::Value>,
    /// Live AI Companion spatial legibility / dead-zone report (`/api/companion/zones`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_zones: Option<serde_json::Value>,
    /// Live AI Companion incremental events feed (`/api/companion/events`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_events: Option<serde_json::Value>,
    /// The ambient scene as the companion's AI sees it (`/api/companion/ambient`): an
    /// [`lumap_core::companion::ambient::AmbientListing`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_ambient: Option<serde_json::Value>,
    /// The room's edges the scans found and whether each is lit, as the library lists them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_edges: Vec<RemoteEdge>,
    /// Live Game Mode snapshot for the phone gamepad view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<RemoteGame>,
    /// Live AI Assistant feed, pending approvals, and session cost for the Phone Remote Ask tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant: Option<serde_json::Value>,
    /// Today's date where the show is (`YYYY-MM-DD`), for a Habit grid check-in sent without
    /// a date. Empty until the app says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub today: String,
    /// The port the same page is served on over https, while the secure door is open. The
    /// server fills it in ([`RemoteServer::serve_secure`]); what the app publishes is ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secure_port: Option<u16>,
}

/// A running show's place, as the page's Pause button and position bar see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteTransport {
    /// Paused: its cues, its fade and its music stand still (`/cue/resume` lets it go on).
    pub paused: bool,
    /// Seconds into the show.
    pub position: f64,
    /// How long the show lasts, when it ends by itself (the bar's end).
    #[serde(default)]
    pub length: Option<f64>,
}

/// An edge of the room as the phone remote's Room tab shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteEdge {
    /// The projector whose scan found it.
    pub projector: String,
    /// What to switch it by.
    pub id: String,
    /// What it is called in the library.
    pub name: String,
    /// Whether it is lit.
    pub on: bool,
    /// Lit by a surface a person made: not switched here.
    pub yours: bool,
}

/// The ambient scene (what the room shows between shows) as the page sees it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RemoteAmbient {
    /// Some of it is on the wall.
    pub showing: bool,
    /// Held on the wall (`true`) rather than leaving on show activity.
    #[serde(default)]
    pub held: bool,
    /// Automatically shows between shows when idle.
    #[serde(default)]
    pub enabled: bool,
    /// Ambient master level (`0.0..=1.0`).
    #[serde(default)]
    pub level: f64,
    /// Seconds until it comes back by itself, while it waits.
    pub next_in: Option<f64>,
    /// True when at least one ambient piece carries a sound.
    #[serde(default)]
    pub has_sound: bool,
    /// Room-wide ambient sound enable flag (`true` = audible, `false` = muted).
    #[serde(default)]
    pub sound: bool,
    /// Room-wide ambient sound volume (`0.0..=1.0`).
    #[serde(default)]
    pub sound_level: f64,
    /// Latest measured room luminance (`0.0..=1.0`), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_light_luma: Option<f32>,
    /// Active ambient style pack across widgets (`None` = default widget colours).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_pack: Option<lumap_core::style_pack::StylePack>,
    /// The presence badge's word (`active`, `greeting`, `resting`, `dark`) while presence
    /// runs the room; `None` when presence is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_state: Option<String>,
    /// A manual override holds: automation (presence, the clock, the rules) is paused until
    /// Resume Auto (`/ambient/resume`).
    #[serde(default, rename = "override")]
    pub override_on: bool,
    /// What the room switch says about the override, while it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_line: Option<String>,
}

/// Live Game Mode state published to the phone remote for touch gamepad control.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RemoteGame {
    /// True while Game Mode is active.
    pub active: bool,
    /// True when running the built-in Room Breaker game (false = external Spout game over OSC).
    pub builtin: bool,
    /// Built-in Room Breaker score.
    pub score: u32,
    /// Built-in Room Breaker lives left.
    pub lives: u8,
    /// Current wave.
    pub wave: u32,
    /// Waiting to launch the ball.
    pub waiting_launch: bool,
    /// True once all lives are exhausted.
    pub game_over: bool,
    /// How hard Room Breaker plays (`/game/difficulty`), so every phone shows the same choice.
    #[serde(default)]
    pub difficulty: lumap_core::arcade::Difficulty,
    /// The built-in game's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Its score, clock or lives and where it is, in one line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// Its cursor goes up and down as well as across.
    #[serde(default)]
    pub up_and_down: bool,
}

/// A cue as the page sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteCue {
    /// Id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Fade seconds.
    pub fade: f64,
}

/// Something the page asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteCommand {
    /// Set a parameter.
    Param(ParamPatch),
    /// GO a cue by id, or the next one when `None`.
    CueGo(Option<String>),
    /// Stop the running cue fade / self-running list.
    CueStop,
    /// Incoming notification webhook for IFTTT rules.
    Notify {
        /// Topic/category (`"alert"`, `"doorbell"`, …).
        topic: String,
        /// Short headline.
        title: String,
        /// Optional message detail.
        body: String,
        /// Optional RGB colour accent.
        color: Option<[u8; 3]>,
    },
    /// AI Companion control command (`lumap.companion.v1`).
    Companion(lumap_core::companion::CompanionCommand),
    /// A change to the ambient scene from the companion's AI, its names already made exact
    /// against the published listing (`POST /api/companion/ambient`).
    CompanionAmbient(lumap_core::companion::ambient::AmbientOp),
    /// Phone Remote Gamepad touch controller input.
    GameInput {
        /// Horizontal paddle velocity steer (`-1.0..=1.0`).
        steer: Option<f32>,
        /// Normalised horizontal touch position (`0.0..=1.0`).
        pointer_x: Option<f32>,
        /// Fire / launch button press.
        launch: bool,
        /// Restart wave / game button press.
        restart: bool,
        /// Vertical steer (`-1.0..=1.0`, positive up), for a cursor that goes anywhere.
        steer_y: Option<f32>,
        /// Normalised vertical touch position (`0.0..=1.0`, down the stage).
        pointer_y: Option<f32>,
    },
    /// Ambient room illuminance reading from the phone remote light sensor (lux).
    RoomLightLux(f32),
    /// Set or clear the ambient style pack from the phone remote.
    AmbientStylePack(Option<lumap_core::style_pack::StylePack>),
    /// Light an edge of the room a scan found, or take its light off (`POST /api/room/edge`).
    RoomEdge {
        /// The projector whose scan found it.
        projector: String,
        /// Its id in the list ([`RemoteEdge::id`]).
        id: String,
        /// On or off.
        on: bool,
    },
    /// Ask the Claude room assistant from the Phone Remote (`POST /remote/ask`).
    AssistantAsk(String),
    /// Approve (`true`) or Skip/Deny (`false`) a pending assistant approval from the Phone Remote.
    AssistantApprove {
        /// Pending approval request id.
        id: String,
        /// `true` to approve, `false` to skip/deny.
        allow: bool,
    },
    /// Stop the running assistant run from the Phone Remote.
    AssistantStop,
    /// Undo every change the assistant's last run made (`POST /remote/assistant/undo`).
    AssistantUndo,
    /// A canonical command from an MCP client (`show` / `studio` profiles), run through the
    /// command bus as the MCP actor so its scope and live-show policy apply.
    Bus(lumap_core::command::Command),
    /// An MCP client's `lumap_preview`: try the command without running it and answer with the
    /// dry-run verdict, the diff and the ghost outlines.
    Preview(crate::mcp_preview::PreviewRequest),
}

#[derive(Debug, Deserialize)]
pub(super) struct LightBody {
    lux: f32,
}

/// The body of `POST /api/room/edge`.
#[derive(Debug, Deserialize)]
pub(super) struct RoomEdgeBody {
    projector: String,
    id: String,
    on: bool,
}

#[derive(Debug, Deserialize)]
struct StylePackBody {
    pack: Option<String>,
}

impl StylePackBody {
    fn resolve(&self) -> Result<Option<lumap_core::style_pack::StylePack>, &'static str> {
        match self.pack.as_deref().map(str::trim) {
            None | Some("" | "none") => Ok(None),
            Some(name) => lumap_core::style_pack::StylePack::parse(name)
                .map(Some)
                .ok_or("unknown style pack"),
        }
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct GameInputBody {
    steer: Option<f32>,
    pointer_x: Option<f32>,
    launch: bool,
    restart: bool,
    steer_y: Option<f32>,
    pointer_y: Option<f32>,
}

impl GameInputBody {
    fn validate(&self) -> Result<(), String> {
        if self.steer.is_some_and(|s| !s.is_finite()) {
            return Err("steer must be a finite number".into());
        }
        if self.pointer_x.is_some_and(|p| !p.is_finite()) {
            return Err("pointer_x must be a finite number".into());
        }
        if self.steer_y.is_some_and(|s| !s.is_finite()) {
            return Err("steer_y must be a finite number".into());
        }
        if self.pointer_y.is_some_and(|p| !p.is_finite()) {
            return Err("pointer_y must be a finite number".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct ParamBody {
    address: String,
    value: ParamValue,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct CueBody {
    #[serde(default)]
    id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct NotifyBody {
    topic: String,
    title: String,
    body: String,
    color: Option<[u8; 3]>,
}

impl NotifyBody {
    fn valid(&self) -> bool {
        !(self.topic.trim().is_empty()
            && self.title.trim().is_empty()
            && self.body.trim().is_empty())
    }
}

mod assistant;
pub mod auth;
mod companion;
mod mcp_route;
pub mod nics;
pub mod roles;
mod stream;
pub mod tls;
mod widget_routes;
pub mod wire;
use auth::RemoteAuth;
use companion::companion_view_response;
pub(crate) use companion::{companion_ambient_change, parse_companion_command};
pub use nics::{lan_interfaces, lan_ip, rescan_lan_interfaces, LanInterface, NicKind};
pub use roles::RemoteRole;
use stream::Hub;

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct PairBody {
    pin: Option<String>,
    token: Option<String>,
}

mod routes;
pub use routes::{
    commands, parse_request, parse_request_as, post_allowed, route, ParsedWebRequest,
};

/// What a role is told when it asks for something that is not its to ask for.
const FORBIDDEN: &str = r#"{"error":"this link is not allowed to do that"}"#;

fn handle_pair(
    auth: &RemoteAuth,
    allowed: bool,
    body: &str,
) -> (u16, &'static str, String, Option<String>) {
    if !allowed {
        return (403, "text/plain", "forbidden".into(), None);
    }
    let now = Instant::now();
    let Ok(parsed) = serde_json::from_str::<PairBody>(body) else {
        return (
            400,
            "application/json",
            "{\"error\":\"expected JSON body\"}".into(),
            None,
        );
    };
    // Only a PIN is short enough to guess. A phone that holds a link is not kept out because
    // somebody else is trying PINs.
    if parsed.pin.is_some() && auth.is_rate_limited(now) {
        return (
            429,
            "application/json",
            "{\"error\":\"too many pairing attempts; wait 30 seconds\"}".into(),
            None,
        );
    }
    // The PIN is read off the desktop, so it gives everything; a token gives its own role. A PIN
    // is judged alone: a guest's token beside a wrong one must not make the try a success, or
    // whoever holds a guest link could guess for as long as they like.
    let role = match parsed.pin.as_deref() {
        Some(pin) => auth.verify_pin(pin).then_some(RemoteRole::Full),
        None => parsed.token.as_deref().and_then(|t| auth.role_of_token(t)),
    };
    if let Some(role) = role {
        // Nor does a token's success wipe out the wrong PINs before it.
        if parsed.pin.is_some() {
            auth.reset_failures();
        }
        (
            200,
            "application/json",
            format!("{{\"ok\":true,\"role\":\"{}\"}}", role.slug()),
            Some(auth.session_cookie_for(role)),
        )
    } else {
        if parsed.pin.is_some() {
            auth.record_failure(now);
        }
        (
            401,
            "application/json",
            "{\"error\":\"invalid pin\"}".into(),
            None,
        )
    }
}

fn send_http_text(
    request: tiny_http::Request,
    status: u16,
    mime: &str,
    text: String,
    set_cookie: Option<String>,
) {
    let mut response = tiny_http::Response::from_string(text).with_status_code(status);
    if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", mime) {
        response = response.with_header(h);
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
    addr: SocketAddr,
    auth: Arc<RemoteAuth>,
    hub: Arc<Hub>,
    companion_view_png: Arc<Mutex<Option<Vec<u8>>>>,
    last_view_request: Arc<AtomicU64>,
    last_events_read: Arc<AtomicU64>,
    rx: Receiver<RemoteCommand>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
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

/// The parts of a running server a request is answered from.
struct Served<'a> {
    auth: &'a RemoteAuth,
    hub: &'a Arc<Hub>,
    view: &'a Mutex<Option<Vec<u8>>>,
    view_req: &'a AtomicU64,
    events_read: &'a AtomicU64,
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

fn handle_remote_request(mut request: tiny_http::Request, served: &Served<'_>) {
    let mut body = String::new();
    let _ = request
        .as_reader()
        .take(64 * 1024)
        .read_to_string(&mut body);
    let meta = RequestMeta::of(&request);
    let (method, path) = (meta.method.as_str(), meta.path());
    let allowed = meta.may_post();
    let refuse = |request: tiny_http::Request, status: u16, text: &str| {
        send_http_text(request, status, "application/json", text.into(), None);
    };
    if method == "GET" {
        if let Some((mime, text)) = static_asset(path) {
            // A link's token becomes its role's cookie, so the page can drop it from the
            // address bar and still be let in.
            let cookie = served
                .auth
                .query_role(&meta.url)
                .map(|role| served.auth.session_cookie_for(role));
            send_static(request, mime, text, cookie);
            return;
        }
    }
    if method == "POST" && path == "/api/pair" {
        let (st, mime, text, cookie) = handle_pair(served.auth, allowed, &body);
        send_http_text(request, st, mime, text, cookie);
        return;
    }
    let Some(role) = served.auth.role_for(&meta.headers, &meta.url) else {
        refuse(request, 401, "{\"error\":\"authentication required\"}");
        return;
    };
    if method == "GET" && !role.may_read(path) {
        refuse(request, 403, FORBIDDEN);
        return;
    }
    if reads_companion_events(method, path, &body) {
        served
            .events_read
            .store(unix_secs().max(1), Ordering::Relaxed);
    }
    if method == "GET" && path == "/api/v1/events" {
        let ask_seq = auth::query_value(&meta.url, "ask_since")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        stream::serve(request, served.hub, role, ask_seq);
        return;
    }
    if method == "GET" && path == "/api/companion/view.png" {
        served.view_req.store(unix_secs().max(1), Ordering::Relaxed);
        let _ = request.respond(companion_view_response(served.view));
        return;
    }
    let snapshot = served.hub.snapshot();
    if method == "POST" && path == "/api/companion/mcp" {
        if role == RemoteRole::Full {
            let answer = mcp_route::respond(
                allowed,
                &body,
                &snapshot,
                served.view,
                served.view_req,
                served.tx,
                auth::query_value(&meta.url, "profile"),
            );
            match answer {
                mcp_route::McpAnswer::Now(response) => {
                    let _ = request.respond(response);
                }
                mcp_route::McpAnswer::Preview(wait) => {
                    mcp_route::answer_later(request, wait, served.previews);
                }
            }
        } else {
            refuse(request, 403, FORBIDDEN);
        }
        return;
    }
    let (status, mime, text) = if allowed {
        let parsed = parse_request_as(role, method, &meta.url, &body, &snapshot);
        if parsed.status == 200 {
            for c in parsed.commands {
                let _ = served.tx.send(c);
            }
        }
        (parsed.status, parsed.mime, parsed.body)
    } else {
        log::warn!(
            "phone remote: refused a {method} {} from another page",
            meta.path()
        );
        (403, "text/plain", "forbidden".into())
    };
    send_http_text(request, status, mime, text, None);
}

impl RemoteServer {
    /// Binds `0.0.0.0:port` (`0` picks a free port) and serves on a background thread.
    pub fn bind(port: u16) -> Result<Self, String> {
        let server = tiny_http::Server::http(("0.0.0.0", port)).map_err(|e| e.to_string())?;
        let addr = crate::platform::listen_addr_ip(server.server_addr())?;
        let auth = Arc::new(RemoteAuth::new());
        let hub = Arc::new(Hub::new());
        let companion_view_png = Arc::new(Mutex::new(None::<Vec<u8>>));
        let last_view_request = Arc::new(AtomicU64::new(0));
        let last_events_read = Arc::new(AtomicU64::new(0));
        let (tx, rx): (Sender<RemoteCommand>, Receiver<RemoteCommand>) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (auth_t, hub_t, view_t, view_req_t, stop_t) = (
            Arc::clone(&auth),
            Arc::clone(&hub),
            Arc::clone(&companion_view_png),
            Arc::clone(&last_view_request),
            Arc::clone(&stop),
        );
        let events_read_t = Arc::clone(&last_events_read);
        let previews_t = Arc::new(AtomicUsize::new(0));
        let thread = std::thread::Builder::new()
            .name("lumap-remote".into())
            .spawn(move || {
                let served = Served {
                    auth: &auth_t,
                    hub: &hub_t,
                    view: &view_t,
                    view_req: &view_req_t,
                    events_read: &events_read_t,
                    tx: &tx,
                    previews: &previews_t,
                };
                while !stop_t.load(Ordering::Relaxed) {
                    let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(100)) else {
                        continue;
                    };
                    handle_remote_request(request, &served);
                }
            })
            .map_err(|e| e.to_string())?;
        log::info!("phone remote on http://{addr}");
        Ok(Self {
            addr,
            auth,
            hub,
            companion_view_png,
            last_view_request,
            last_events_read,
            rx,
            stop,
            thread: Some(thread),
            secure: None,
            keeper: None,
        })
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
        let door = tls::SecureDoor::open(port, &cert, self.addr.port())?;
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
        let opened = keeper.poll(&names, &mut self.secure, self.addr.port());
        if opened {
            self.publish((*self.hub.snapshot()).clone());
        }
        opened
    }

    /// Bound address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Cryptographic bearer/QR token required to control this session.
    pub fn token(&self) -> &str {
        self.auth.token()
    }

    /// The token a link for `role` carries. A request that shows it is held to that role.
    pub fn role_token(&self, role: RemoteRole) -> &str {
        self.auth.token_for(role)
    }

    /// 6-digit numeric PIN displayed alongside the QR code for manual browser pairing.
    pub fn pin(&self) -> &str {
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
        self.stop.store(true, Ordering::Relaxed);
        // Every open page is told the remote stopped, then its stream ends.
        self.hub.close();
        if let Some(t) = self.thread.take() {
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
mod sync_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
