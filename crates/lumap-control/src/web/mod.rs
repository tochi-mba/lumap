//! The phone remote: a tiny HTTP server with one static page and a JSON API.
//!
//! The app publishes a [`RemoteState`] snapshot each frame; the server answers `GET
//! /api/state` from it and turns `POST /api/param` and `POST /api/cue/go` into
//! [`RemoteCommand`]s the app drains. Vanilla JS, no CDN, works on any phone browser.

use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The page served at `/`.
pub const PAGE: &str = include_str!("../../assets/remote.html");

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
    /// The ambient scene, when the show has one.
    #[serde(default)]
    pub ambient: Option<RemoteAmbient>,
    /// Live AI Companion snapshot (`lumap.companion.v1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<serde_json::Value>,
    /// Live AI Companion spatial legibility / dead-zone report (`/api/companion/zones`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_zones: Option<serde_json::Value>,
    /// Live AI Companion incremental events feed (`/api/companion/events`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_events: Option<serde_json::Value>,
    /// Live Game Mode snapshot for the phone gamepad view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<RemoteGame>,
    /// Live AI Assistant feed, pending approvals, and session cost for the Phone Remote Ask tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant: Option<serde_json::Value>,
}

/// The ambient scene (what the room shows between shows) as the page sees it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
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
    },
    /// Ambient room illuminance reading from the phone remote light sensor (lux).
    RoomLightLux(f32),
    /// Set or clear the ambient style pack from the phone remote.
    AmbientStylePack(Option<lumap_core::style_pack::StylePack>),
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
}

#[derive(Debug, Deserialize)]
struct LightBody {
    lux: f32,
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
}

impl GameInputBody {
    fn validate(&self) -> Result<(), String> {
        if self.steer.is_some_and(|s| !s.is_finite()) {
            return Err("steer must be a finite number".into());
        }
        if self.pointer_x.is_some_and(|p| !p.is_finite()) {
            return Err("pointer_x must be a finite number".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
struct ParamBody {
    address: String,
    value: ParamValue,
}

#[derive(Debug, Deserialize, Default)]
struct CueBody {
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
use assistant::{assistant_reply, parse_approve, parse_ask_prompt};
use auth::RemoteAuth;
use companion::{
    companion_events_reply, companion_json_reply, companion_view_response, parse_companion_command,
};

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct PairBody {
    pin: Option<String>,
    token: Option<String>,
}
/// Parses a request into a command. Pure, so the routing is unit-tested.
#[allow(clippy::too_many_lines)]
pub fn route(
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> (u16, &'static str, String) {
    let path = url.split('?').next().unwrap_or("");
    match (method, path) {
        ("GET", "/" | "/index.html") => (200, "text/html; charset=utf-8", PAGE.to_string()),
        ("GET", "/api/state") => (
            200,
            "application/json",
            serde_json::to_string(state).unwrap_or_else(|_| "{}".into()),
        ),
        ("POST", "/api/param") => match serde_json::from_str::<ParamBody>(body) {
            Ok(b) => match ParamAddress::parse(&b.address) {
                Ok(_) => (200, "application/json", "{\"ok\":true}".into()),
                Err(e) => (
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", e.to_string()),
                ),
            },
            Err(e) => (
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/cue/go") => {
            match serde_json::from_str::<CueBody>(if body.trim().is_empty() { "{}" } else { body })
            {
                Ok(_) => (200, "application/json", "{\"ok\":true}".into()),
                Err(e) => (
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", e.to_string()),
                ),
            }
        }
        ("POST", "/api/cue/stop" | "/remote/assistant/stop") => {
            (200, "application/json", "{\"ok\":true}".into())
        }
        ("POST", "/api/notify") => match serde_json::from_str::<NotifyBody>(body) {
            Ok(n) if n.valid() => (200, "application/json", "{\"ok\":true}".into()),
            Ok(_) => (
                400,
                "application/json",
                r#"{"error":"give at least topic, title, or body"}"#.into(),
            ),
            Err(e) => (
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("GET", "/api/companion") => companion_json_reply(
            state.companion.as_ref(),
            &serde_json::json!({
                "protocol": lumap_core::companion::PROTOCOL_VERSION,
                "enabled": false
            }),
        ),
        ("GET", "/api/companion/zones") => companion_json_reply(
            state.companion_zones.as_ref(),
            &serde_json::json!({
                "protocol": lumap_core::companion::PROTOCOL_VERSION,
                "surfaces": [],
                "dead_zones": [],
                "safe_spots": []
            }),
        ),
        ("GET", "/api/companion/events") => companion_events_reply(
            state.companion_events.as_ref(),
            url.split_once('?').map(|(_, q)| q),
        ),
        (
            "POST",
            p @ ("/api/companion/move"
            | "/api/companion/say"
            | "/api/companion/card"
            | "/api/companion/mood"
            | "/api/companion/avatar"
            | "/api/companion/avatar_rig"
            | "/api/companion/dead_zones"
            | "/api/companion/vision"
            | "/api/companion/surfaces"),
        ) => match parse_companion_command(p, body) {
            Ok(_) => (200, "application/json", "{\"ok\":true}".into()),
            Err(e) => (400, "application/json", format!("{{\"error\":{e:?}}}")),
        },
        ("POST", "/api/game/input") => match serde_json::from_str::<GameInputBody>(body) {
            Ok(g) => match g.validate() {
                Ok(()) => (200, "application/json", "{\"ok\":true}".into()),
                Err(e) => (400, "application/json", format!("{{\"error\":{e:?}}}")),
            },
            Err(e) => (
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/light") => match serde_json::from_str::<LightBody>(body) {
            Ok(b) if b.lux.is_finite() && b.lux >= 0.0 => {
                (200, "application/json", "{\"ok\":true}".into())
            }
            Ok(_) => (
                400,
                "application/json",
                r#"{"error":"lux must be a finite number >= 0"}"#.into(),
            ),
            Err(e) => (
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/ambient/style_pack") => match serde_json::from_str::<StylePackBody>(body) {
            Ok(b) => match b.resolve() {
                Ok(_) => (200, "application/json", "{\"ok\":true}".into()),
                Err(why) => (400, "application/json", format!("{{\"error\":{why:?}}}")),
            },
            Err(e) => (
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("GET", "/remote/assistant") => assistant_reply(
            state.assistant.as_ref(),
            url.split_once('?').map(|(_, q)| q),
        ),
        ("POST", "/remote/ask") => match parse_ask_prompt(body) {
            Ok(_) => (200, "application/json", "{\"ok\":true}".into()),
            Err(why) => (400, "application/json", format!("{{\"error\":{why:?}}}")),
        },
        ("POST", "/remote/assistant/approve") => match parse_approve(body) {
            Ok(_) => (200, "application/json", "{\"ok\":true}".into()),
            Err(why) => (400, "application/json", format!("{{\"error\":{why:?}}}")),
        },
        _ => (404, "text/plain", "not found".into()),
    }
}

/// Whether a POST may change the show. It must be JSON and, when the browser names where it
/// came from, come from this page. A web page on another site can send a "simple"
/// cross-origin POST (`text/plain`, no preflight); requiring `application/json` makes the
/// browser ask first, and this server never says yes, while the Origin check catches the rest.
/// GETs only read and pass.
pub fn post_allowed(
    method: &str,
    content_type: Option<&str>,
    origin: Option<&str>,
    host: Option<&str>,
) -> bool {
    if method != "POST" {
        return true;
    }
    let json = content_type.is_some_and(|c| {
        c.split(';')
            .next()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/json"))
    });
    let same_origin = match origin {
        None => true,
        Some(o) => {
            let o_host = o.split_once("://").map_or(o, |(_, rest)| rest);
            host.is_some_and(|h| o_host.trim_end_matches('/').eq_ignore_ascii_case(h.trim()))
        }
    };
    json && same_origin
}

/// Commands a request produces (only for accepted POSTs).
pub fn commands(method: &str, url: &str, body: &str) -> Vec<RemoteCommand> {
    let path = url.split('?').next().unwrap_or("");
    match (method, path) {
        ("POST", "/api/param") => serde_json::from_str::<ParamBody>(body)
            .ok()
            .and_then(|b| {
                ParamAddress::parse(&b.address).ok().map(|a| {
                    RemoteCommand::Param(ParamPatch {
                        address: a,
                        value: b.value,
                    })
                })
            })
            .into_iter()
            .collect(),
        ("POST", "/api/cue/go") => {
            serde_json::from_str::<CueBody>(if body.trim().is_empty() { "{}" } else { body })
                .ok()
                .map(|b| RemoteCommand::CueGo(b.id))
                .into_iter()
                .collect()
        }
        ("POST", "/api/cue/stop") => vec![RemoteCommand::CueStop],
        ("POST", "/api/notify") => serde_json::from_str::<NotifyBody>(body)
            .ok()
            .filter(NotifyBody::valid)
            .map(|n| RemoteCommand::Notify {
                topic: n.topic,
                title: n.title,
                body: n.body,
                color: n.color,
            })
            .into_iter()
            .collect(),
        (
            "POST",
            p @ ("/api/companion/move"
            | "/api/companion/say"
            | "/api/companion/card"
            | "/api/companion/mood"
            | "/api/companion/avatar"
            | "/api/companion/avatar_rig"
            | "/api/companion/dead_zones"
            | "/api/companion/vision"
            | "/api/companion/surfaces"),
        ) => parse_companion_command(p, body)
            .ok()
            .map(RemoteCommand::Companion)
            .into_iter()
            .collect(),
        ("POST", "/api/game/input") => serde_json::from_str::<GameInputBody>(body)
            .ok()
            .filter(|g| g.validate().is_ok())
            .map(|g| RemoteCommand::GameInput {
                steer: g.steer.map(|s| s.clamp(-1.0, 1.0)),
                pointer_x: g.pointer_x.map(|p| p.clamp(0.0, 1.0)),
                launch: g.launch,
                restart: g.restart,
            })
            .into_iter()
            .collect(),
        ("POST", "/api/light") => serde_json::from_str::<LightBody>(body)
            .ok()
            .filter(|b| b.lux.is_finite() && b.lux >= 0.0)
            .map(|b| RemoteCommand::RoomLightLux(b.lux))
            .into_iter()
            .collect(),
        ("POST", "/api/ambient/style_pack") => serde_json::from_str::<StylePackBody>(body)
            .ok()
            .and_then(|b| b.resolve().ok())
            .map(RemoteCommand::AmbientStylePack)
            .into_iter()
            .collect(),
        ("POST", "/remote/ask") => parse_ask_prompt(body)
            .ok()
            .map(RemoteCommand::AssistantAsk)
            .into_iter()
            .collect(),
        ("POST", "/remote/assistant/approve") => parse_approve(body)
            .ok()
            .map(|(id, allow)| RemoteCommand::AssistantApprove { id, allow })
            .into_iter()
            .collect(),
        ("POST", "/remote/assistant/stop") => vec![RemoteCommand::AssistantStop],
        _ => Vec::new(),
    }
}

fn respond_mcp(
    allowed: bool,
    body: &str,
    snapshot: &RemoteState,
    view_t: &Mutex<Option<Vec<u8>>>,
    view_req_t: &AtomicU64,
    tx: &Sender<RemoteCommand>,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let (status, mime, text) = if allowed {
        let outcome = crate::mcp::handle_http_json_rpc(body, snapshot, view_t, view_req_t);
        for c in outcome.commands {
            let _ = tx.send(c);
        }
        let text = outcome.response.map_or_else(String::new, |v| {
            serde_json::to_string(&v).unwrap_or_else(|_| "{}".into())
        });
        (outcome.status, "application/json", text)
    } else {
        (403, "text/plain", "forbidden".into())
    };
    let header = tiny_http::Header::from_bytes("Content-Type", mime).ok();
    let mut response = tiny_http::Response::from_string(text).with_status_code(status);
    if let Some(h) = header {
        response = response.with_header(h);
    }
    response
}

fn handle_pair(
    auth: &RemoteAuth,
    allowed: bool,
    body: &str,
) -> (u16, &'static str, String, Option<String>) {
    if !allowed {
        return (403, "text/plain", "forbidden".into(), None);
    }
    let now = Instant::now();
    if auth.is_rate_limited(now) {
        return (
            429,
            "application/json",
            "{\"error\":\"too many pairing attempts; wait 30 seconds\"}".into(),
            None,
        );
    }
    let Ok(parsed) = serde_json::from_str::<PairBody>(body) else {
        return (
            400,
            "application/json",
            "{\"error\":\"expected JSON body\"}".into(),
            None,
        );
    };
    let ok = parsed.pin.as_deref().is_some_and(|p| auth.verify_pin(p))
        || parsed
            .token
            .as_deref()
            .is_some_and(|t| auth.verify_token(t));
    if ok {
        auth.reset_failures();
        (
            200,
            "application/json",
            "{\"ok\":true}".into(),
            Some(auth.set_session_cookie_header()),
        )
    } else {
        auth.record_failure(now);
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

/// The running server.
pub struct RemoteServer {
    addr: SocketAddr,
    auth: Arc<RemoteAuth>,
    state: Arc<Mutex<Arc<RemoteState>>>,
    companion_view_png: Arc<Mutex<Option<Vec<u8>>>>,
    last_view_request: Arc<AtomicU64>,
    rx: Receiver<RemoteCommand>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for RemoteServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteServer")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

fn handle_remote_request(
    mut request: tiny_http::Request,
    auth: &RemoteAuth,
    state: &Mutex<Arc<RemoteState>>,
    view: &Mutex<Option<Vec<u8>>>,
    view_req: &AtomicU64,
    tx: &Sender<RemoteCommand>,
) {
    let mut body = String::new();
    let _ = request
        .as_reader()
        .take(64 * 1024)
        .read_to_string(&mut body);
    let method = request.method().as_str().to_ascii_uppercase();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("");
    let headers: Vec<(String, String)> = request
        .headers()
        .iter()
        .map(|h| {
            (
                h.field.as_str().as_str().to_string(),
                h.value.as_str().to_string(),
            )
        })
        .collect();
    let hdr = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };
    let allowed = post_allowed(&method, hdr("Content-Type"), hdr("Origin"), hdr("Host"));
    if method == "GET" && (path == "/" || path == "/index.html") {
        let cookie = auth
            .matches_query_token(&url)
            .then(|| auth.set_session_cookie_header());
        send_http_text(
            request,
            200,
            "text/html; charset=utf-8",
            PAGE.into(),
            cookie,
        );
        return;
    }
    if method == "POST" && path == "/api/pair" {
        let (st, mime, text, cookie) = handle_pair(auth, allowed, &body);
        send_http_text(request, st, mime, text, cookie);
        return;
    }
    if !auth.is_authorized(&headers, &url) {
        send_http_text(
            request,
            401,
            "application/json",
            "{\"error\":\"authentication required\"}".into(),
            None,
        );
        return;
    }
    if method == "GET" && path == "/api/companion/view.png" {
        view_req.store(unix_secs().max(1), Ordering::Relaxed);
        let _ = request.respond(companion_view_response(view));
        return;
    }
    let snapshot = state.lock().map(|s| Arc::clone(&*s)).unwrap_or_default();
    if method == "POST" && path == "/api/companion/mcp" {
        let response = respond_mcp(allowed, &body, &snapshot, view, view_req, tx);
        let _ = request.respond(response);
        return;
    }
    let (status, mime, text) = if allowed {
        route(&method, &url, &body, &snapshot)
    } else {
        log::warn!("phone remote: refused a {method} {url} from another page");
        (403, "text/plain", "forbidden".into())
    };
    if status == 200 {
        for c in commands(&method, &url, &body) {
            let _ = tx.send(c);
        }
    }
    send_http_text(request, status, mime, text, None);
}

impl RemoteServer {
    /// Binds `0.0.0.0:port` (`0` picks a free port) and serves on a background thread.
    pub fn bind(port: u16) -> Result<Self, String> {
        let server = tiny_http::Server::http(("0.0.0.0", port)).map_err(|e| e.to_string())?;
        // On Windows the IP arm is the only one, which clippy would rather see as a `let`.
        #[cfg_attr(not(unix), allow(clippy::infallible_destructuring_match))]
        let addr = match server.server_addr() {
            tiny_http::ListenAddr::IP(a) => a,
            #[cfg(unix)]
            tiny_http::ListenAddr::Unix(_) => return Err("unix socket".into()),
        };
        let auth = Arc::new(RemoteAuth::new());
        let state = Arc::new(Mutex::new(Arc::new(RemoteState::default())));
        let companion_view_png = Arc::new(Mutex::new(None::<Vec<u8>>));
        let last_view_request = Arc::new(AtomicU64::new(0));
        let (tx, rx): (Sender<RemoteCommand>, Receiver<RemoteCommand>) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (auth_t, state_t, view_t, view_req_t, stop_t) = (
            Arc::clone(&auth),
            Arc::clone(&state),
            Arc::clone(&companion_view_png),
            Arc::clone(&last_view_request),
            Arc::clone(&stop),
        );
        let thread = std::thread::Builder::new()
            .name("lumap-remote".into())
            .spawn(move || {
                while !stop_t.load(Ordering::Relaxed) {
                    let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(100)) else {
                        continue;
                    };
                    handle_remote_request(request, &auth_t, &state_t, &view_t, &view_req_t, &tx);
                }
            })
            .map_err(|e| e.to_string())?;
        log::info!("phone remote on http://{addr}");
        Ok(Self {
            addr,
            auth,
            state,
            companion_view_png,
            last_view_request,
            rx,
            stop,
            thread: Some(thread),
        })
    }

    /// Bound address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Cryptographic bearer/QR token required to control this session.
    pub fn token(&self) -> &str {
        self.auth.token()
    }

    /// 6-digit numeric PIN displayed alongside the QR code for manual browser pairing.
    pub fn pin(&self) -> &str {
        self.auth.pin()
    }

    /// Publishes a new snapshot for the page.
    pub fn publish(&self, state: RemoteState) {
        if let Ok(mut s) = self.state.lock() {
            *s = Arc::new(state);
        }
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

/// The LAN address other devices can reach this machine on, best effort (cached 30 s).
pub fn lan_ip() -> Option<std::net::IpAddr> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Option<std::net::IpAddr>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let now = Instant::now();
    if let Ok(guard) = cache.lock() {
        if let Some((at, ip)) = *guard {
            if now.saturating_duration_since(at) < Duration::from_secs(30) {
                return ip;
            }
        }
    }
    let ip = probe_lan_ip();
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((now, ip));
    }
    ip
}

fn probe_lan_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // Connecting a UDP socket sends nothing; it only selects the outbound interface.
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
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
#[path = "tests.rs"]
mod tests;
