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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// The page served at `/`.
pub const PAGE: &str = include_str!("../assets/remote.html");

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
}

/// The ambient scene (what the room shows between shows) as the page sees it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteAmbient {
    /// Some of it is on the wall.
    pub showing: bool,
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

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionMoveBody {
    x: Option<f32>,
    y: Option<f32>,
    surface: Option<String>,
    size: Option<[f32; 2]>,
    instant: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionSayBody {
    text: String,
    mood: Option<String>,
    duration: Option<f64>,
    speak: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionCardBody {
    title: String,
    body: String,
    bullets: Vec<String>,
    progress: Option<f32>,
    clear: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionMoodBody {
    mood: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionAvatarBody {
    path: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionDeadZoneBody {
    label: Option<String>,
    rect: Option<[f32; 4]>,
    reason: Option<String>,
    remove: Option<String>,
    clear: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionSurfacePolicyBody {
    allow: Option<Vec<String>>,
    block: Option<Vec<String>>,
    clear: bool,
}

fn parse_dead_zone_command(body: &str) -> Result<lumap_core::companion::CompanionCommand, String> {
    use lumap_core::companion::{CompanionCommand, DeadZoneReason};
    let b: CompanionDeadZoneBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    if b.clear {
        return Ok(CompanionCommand::ClearDeadZones);
    }
    if let Some(id) = b.remove {
        return Ok(CompanionCommand::RemoveDeadZone(id));
    }
    let rect = b
        .rect
        .ok_or_else(|| "give rect [x, y, w, h], remove, or clear".to_string())?;
    if rect.iter().any(|v| !v.is_finite()) || rect[2] <= 0.0 || rect[3] <= 0.0 {
        return Err("rect [x, y, w, h] must be finite with positive width/height".into());
    }
    let reason = match b.reason {
        Some(ref r) => {
            DeadZoneReason::parse(r).ok_or_else(|| format!("unknown dead zone reason {r:?}"))?
        }
        None => DeadZoneReason::UserBlocked,
    };
    Ok(CompanionCommand::AddDeadZone {
        label: b.label.unwrap_or_else(|| "Dead zone".into()),
        rect,
        reason,
    })
}

fn companion_json_reply(
    value: Option<&serde_json::Value>,
    fallback: &serde_json::Value,
) -> (u16, &'static str, String) {
    let text = match value {
        Some(v) => serde_json::to_string(v).unwrap_or_else(|_| "{}".into()),
        None => serde_json::to_string(fallback).unwrap_or_else(|_| "{}".into()),
    };
    (200, "application/json", text)
}

fn companion_events_reply(
    value: Option<&serde_json::Value>,
    query: Option<&str>,
) -> (u16, &'static str, String) {
    let mut since = 0_u64;
    if let Some(q) = query {
        for pair in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            if k == "since" {
                since = match v.parse::<u64>() {
                    Ok(n) => n,
                    Err(_) => {
                        return (
                            400,
                            "application/json",
                            r#"{"error":"since must be an unsigned integer"}"#.into(),
                        );
                    }
                };
            } else {
                return (
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", format!("unknown parameter {k}")),
                );
            }
        }
    }
    let Some(val) = value else {
        return companion_json_reply(
            None,
            &serde_json::json!({
                "protocol": lumap_core::companion::PROTOCOL_VERSION,
                "latest_seq": 0,
                "events": []
            }),
        );
    };
    if since == 0 {
        return companion_json_reply(Some(val), &serde_json::json!({}));
    }
    let filtered: Vec<serde_json::Value> = val
        .get("events")
        .and_then(serde_json::Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter(|ev| ev.get("seq").and_then(serde_json::Value::as_u64) > Some(since))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let payload = serde_json::json!({
        "protocol": val
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(lumap_core::companion::PROTOCOL_VERSION),
        "latest_seq": val
            .get("latest_seq")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        "events": filtered,
    });
    (
        200,
        "application/json",
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()),
    )
}

fn parse_companion_command(
    path: &str,
    body: &str,
) -> Result<lumap_core::companion::CompanionCommand, String> {
    use lumap_core::companion::{CompanionCommand, CompanionMood};
    match path {
        "/api/companion/move" => {
            let b: CompanionMoveBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            if let Some(s) = b.size {
                if !s[0].is_finite() || !s[1].is_finite() {
                    return Err("size must be finite".into());
                }
            }
            if b.x.is_some_and(|v| !v.is_finite()) || b.y.is_some_and(|v| !v.is_finite()) {
                return Err("coordinates must be finite".into());
            }
            if b.x.is_none() && b.y.is_none() && b.surface.is_none() && b.size.is_none() {
                return Err("give x/y, surface, or size".into());
            }
            Ok(CompanionCommand::Move {
                x: b.x,
                y: b.y,
                surface: b.surface,
                size: b.size,
                instant: b.instant,
            })
        }
        "/api/companion/say" => {
            let b: CompanionSayBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            let mood = match b.mood {
                Some(ref m) => {
                    Some(CompanionMood::parse(m).ok_or_else(|| format!("unknown mood {m:?}"))?)
                }
                None => None,
            };
            if b.duration.is_some_and(|d| !d.is_finite() || d <= 0.0) {
                return Err("duration must be positive".into());
            }
            Ok(CompanionCommand::Say {
                text: b.text,
                mood,
                duration: b.duration,
                speak: b.speak,
            })
        }
        "/api/companion/card" => {
            let b: CompanionCardBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::Card {
                title: b.title,
                body: b.body,
                bullets: b.bullets,
                progress: b.progress.filter(|p| p.is_finite()),
                clear: b.clear,
            })
        }
        "/api/companion/mood" => {
            let b: CompanionMoodBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            let mood = CompanionMood::parse(&b.mood)
                .ok_or_else(|| format!("unknown mood {:?}", b.mood))?;
            Ok(CompanionCommand::SetMood(mood))
        }
        "/api/companion/avatar" => {
            let b: CompanionAvatarBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetAvatar(b.path))
        }
        "/api/companion/dead_zones" => parse_dead_zone_command(body),
        "/api/companion/vision" => {
            let patch: lumap_core::companion::CompanionVisionPatch =
                serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetVision(Box::new(patch)))
        }
        "/api/companion/surfaces" => {
            let b: CompanionSurfacePolicyBody =
                serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetSurfacePolicy {
                allow: b.allow,
                block: b.block,
                clear: b.clear,
            })
        }
        _ => Err("unknown companion route".into()),
    }
}

/// Parses a request into a command. Pure, so the routing is unit-tested.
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
        _ => Vec::new(),
    }
}

/// The running server.
pub struct RemoteServer {
    addr: SocketAddr,
    state: Arc<Mutex<RemoteState>>,
    companion_view_png: Arc<Mutex<Option<Vec<u8>>>>,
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

fn companion_view_response(
    view: &Mutex<Option<Vec<u8>>>,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let png = view.lock().ok().and_then(|g| g.clone());
    let mut response = if let Some(bytes) = png {
        let mut r = tiny_http::Response::from_data(bytes).with_status_code(200);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "image/png") {
            r = r.with_header(h);
        }
        r
    } else {
        let mut r = tiny_http::Response::from_string(
            r#"{"error":"companion vision image not ready or disabled"}"#,
        )
        .with_status_code(503);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "application/json") {
            r = r.with_header(h);
        }
        r
    };
    if let Ok(h) = tiny_http::Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(h);
    }
    response
}

impl RemoteServer {
    /// Binds `0.0.0.0:port` (`0` picks a free port) and serves on a background thread.
    pub fn bind(port: u16) -> Result<Self, String> {
        let server = tiny_http::Server::http(("0.0.0.0", port)).map_err(|e| e.to_string())?;
        // On Windows the IP arm is the only one, which clippy would rather see as a `let`.
        #[allow(clippy::infallible_destructuring_match)]
        let addr = match server.server_addr() {
            tiny_http::ListenAddr::IP(a) => a,
            #[cfg(unix)]
            tiny_http::ListenAddr::Unix(_) => return Err("unix socket".into()),
        };
        let state = Arc::new(Mutex::new(RemoteState::default()));
        let companion_view_png = Arc::new(Mutex::new(None::<Vec<u8>>));
        let (tx, rx): (Sender<RemoteCommand>, Receiver<RemoteCommand>) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (state_t, view_t, stop_t) = (
            Arc::clone(&state),
            Arc::clone(&companion_view_png),
            Arc::clone(&stop),
        );
        let thread = std::thread::Builder::new()
            .name("lumap-remote".into())
            .spawn(move || {
                while !stop_t.load(Ordering::Relaxed) {
                    let Ok(Some(mut request)) = server.recv_timeout(Duration::from_millis(100))
                    else {
                        continue;
                    };
                    let mut body = String::new();
                    let _ = request
                        .as_reader()
                        .take(64 * 1024)
                        .read_to_string(&mut body);
                    let method = request.method().as_str().to_ascii_uppercase();
                    let url = request.url().to_string();
                    if method == "GET" && url.split('?').next() == Some("/api/companion/view.png") {
                        let _ = request.respond(companion_view_response(&view_t));
                        continue;
                    }
                    let header = |name: &str| {
                        request
                            .headers()
                            .iter()
                            .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
                            .map(|h| h.value.as_str().to_string())
                    };
                    let allowed = post_allowed(
                        &method,
                        header("Content-Type").as_deref(),
                        header("Origin").as_deref(),
                        header("Host").as_deref(),
                    );
                    let snapshot = state_t.lock().map(|s| s.clone()).unwrap_or_default();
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
                    let header = tiny_http::Header::from_bytes("Content-Type", mime).ok();
                    let mut response =
                        tiny_http::Response::from_string(text).with_status_code(status);
                    if let Some(h) = header {
                        response = response.with_header(h);
                    }
                    let _ = request.respond(response);
                }
            })
            .map_err(|e| e.to_string())?;
        log::info!("phone remote on http://{addr}");
        Ok(Self {
            addr,
            state,
            companion_view_png,
            rx,
            stop,
            thread: Some(thread),
        })
    }

    /// Bound address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Publishes a new snapshot for the page.
    pub fn publish(&self, state: RemoteState) {
        if let Ok(mut s) = self.state.lock() {
            *s = state;
        }
    }

    /// Publishes the latest PNG frame served on `GET /api/companion/view.png`.
    pub fn publish_companion_view(&self, png: Option<Vec<u8>>) {
        if let Ok(mut v) = self.companion_view_png.lock() {
            *v = png;
        }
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

/// The LAN address other devices can reach this machine on, best effort.
pub fn lan_ip() -> Option<std::net::IpAddr> {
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;

    fn http(addr: SocketAddr, method: &str, path: &str, body: &str) -> (u16, String) {
        http_with(
            addr,
            method,
            path,
            body,
            "Content-Type: application/json\r\n",
        )
    }

    fn http_with(
        addr: SocketAddr,
        method: &str,
        path: &str,
        body: &str,
        headers: &str,
    ) -> (u16, String) {
        let mut s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut text = String::new();
        s.read_to_string(&mut text).unwrap();
        let status: u16 = text.split_whitespace().nth(1).unwrap().parse().unwrap();
        let body = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, body)
    }

    #[test]
    fn routing_is_pure() {
        let mut state = RemoteState::default();
        state
            .params
            .insert("/show/master".into(), ParamValue::Number(1.0));
        assert_eq!(route("GET", "/", "", &state).0, 200);
        assert!(route("GET", "/?x=1", "", &state)
            .2
            .contains("<title>lumap remote"));
        let (status, mime, json) = route("GET", "/api/state", "", &state);
        assert_eq!((status, mime), (200, "application/json"));
        assert!(json.contains("/show/master"));
        assert_eq!(
            route(
                "POST",
                "/api/param",
                r#"{"address":"/show/master","value":0.5}"#,
                &state
            )
            .0,
            200
        );
        assert_eq!(
            route(
                "POST",
                "/api/param",
                r#"{"address":"bad","value":0.5}"#,
                &state
            )
            .0,
            400
        );
        assert_eq!(route("POST", "/api/param", "not json", &state).0, 400);
        assert_eq!(route("POST", "/api/cue/go", "", &state).0, 200);
        assert_eq!(route("POST", "/api/cue/go", r#"{"id":"x"}"#, &state).0, 200);
        assert_eq!(route("POST", "/api/cue/go", "[1", &state).0, 400);
        assert_eq!(route("GET", "/nope", "", &state).0, 404);
        assert_eq!(
            commands(
                "POST",
                "/api/param",
                r#"{"address":"/show/blackout","value":true}"#
            ),
            vec![RemoteCommand::Param(ParamPatch {
                address: ParamAddress::parse("/show/blackout").unwrap(),
                value: ParamValue::Bool(true)
            })]
        );
        assert_eq!(
            commands("POST", "/api/cue/go", ""),
            vec![RemoteCommand::CueGo(None)]
        );
        assert_eq!(
            commands("POST", "/api/cue/go", r#"{"id":"c1"}"#),
            vec![RemoteCommand::CueGo(Some("c1".into()))]
        );
        assert!(commands("POST", "/api/param", "junk").is_empty());
        assert!(commands("GET", "/api/state", "").is_empty());

        let (code, _, body) = route(
            "POST",
            "/api/notify",
            r#"{"topic":"alert","title":"Front Door","color":[250,204,21]}"#,
            &RemoteState::default(),
        );
        assert_eq!((code, body), (200, "{\"ok\":true}".to_string()));
        assert_eq!(
            route("POST", "/api/notify", "{}", &RemoteState::default()).0,
            400
        );
        let cmds = commands(
            "POST",
            "/api/notify",
            r#"{"topic":"alert","title":"Front Door"}"#,
        );
        assert_eq!(
            cmds,
            vec![RemoteCommand::Notify {
                topic: "alert".into(),
                title: "Front Door".into(),
                body: String::new(),
                color: None,
            }]
        );
    }

    #[test]
    fn server_round_trip() {
        let server = RemoteServer::bind(0).unwrap();
        let addr = SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
        let mut state = RemoteState {
            name: "Test show".into(),
            ..Default::default()
        };
        state
            .params
            .insert("/show/master".into(), ParamValue::Number(0.75));
        state.cues.push(RemoteCue {
            id: "c1".into(),
            name: "One".into(),
            fade: 2.0,
        });
        server.publish(state);
        let (status, page) = http(addr, "GET", "/", "");
        assert_eq!(status, 200);
        assert!(page.contains("lumap remote"));
        let (status, json) = http(addr, "GET", "/api/state", "");
        assert_eq!(status, 200);
        let parsed: RemoteState = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.name, "Test show");
        assert_eq!(parsed.cues[0].id, "c1");
        assert_eq!(
            http(
                addr,
                "POST",
                "/api/param",
                r#"{"address":"/show/master","value":0.25}"#
            )
            .0,
            200
        );
        assert_eq!(http(addr, "POST", "/api/cue/go", r#"{"id":"c1"}"#).0, 200);
        assert_eq!(http(addr, "POST", "/api/param", "nope").0, 400);
        assert_eq!(http(addr, "GET", "/missing", "").0, 404);
        std::thread::sleep(Duration::from_millis(100));
        let cmds = server.drain();
        assert_eq!(cmds.len(), 2, "{cmds:?}");
        assert!(matches!(&cmds[0], RemoteCommand::Param(p) if p.value == ParamValue::Number(0.25)));
        assert_eq!(cmds[1], RemoteCommand::CueGo(Some("c1".into())));
        assert!(server.drain().is_empty());
        assert!(format!("{server:?}").contains("RemoteServer"));
        drop(server);
        let taken = RemoteServer::bind(0).unwrap();
        assert!(RemoteServer::bind(taken.addr().port()).is_err());
    }

    #[test]
    fn only_json_from_this_page_may_post() {
        let json = Some("application/json");
        let host = Some("192.168.1.2:8080");
        assert!(post_allowed("GET", None, Some("http://evil.example"), host));
        assert!(
            post_allowed("POST", json, None, host),
            "phones send no Origin"
        );
        assert!(post_allowed(
            "POST",
            Some("Application/JSON; charset=utf-8"),
            Some("http://192.168.1.2:8080"),
            host
        ));
        assert!(!post_allowed("POST", Some("text/plain"), None, host));
        assert!(!post_allowed("POST", None, None, host));
        assert!(!post_allowed(
            "POST",
            json,
            Some("http://evil.example"),
            host
        ));
        assert!(!post_allowed(
            "POST",
            json,
            Some("http://192.168.1.2:8080"),
            None
        ));
        assert!(!post_allowed("POST", json, Some("null"), host));
    }

    #[test]
    fn cross_site_posts_change_nothing() {
        let server = RemoteServer::bind(0).unwrap();
        let addr = SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
        let body = r#"{"address":"/show/master","value":0.3}"#;
        let plain = "Content-Type: text/plain\r\n";
        assert_eq!(http_with(addr, "POST", "/api/param", body, plain).0, 403);
        let foreign = "Content-Type: application/json\r\nOrigin: http://evil.example\r\n";
        assert_eq!(http_with(addr, "POST", "/api/cue/go", "", foreign).0, 403);
        let own = format!("Content-Type: application/json\r\nOrigin: http://{addr}\r\n");
        assert_eq!(http_with(addr, "POST", "/api/param", body, &own).0, 200);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(server.drain().len(), 1, "only the page's own POST counts");
    }

    #[test]
    fn page_never_builds_markup_from_names() {
        assert!(!PAGE.contains("innerHTML"));
    }

    #[test]
    fn helpers() {
        let (w, modules) = qr_modules("http://192.168.1.2:8080").unwrap();
        assert!(w >= 21);
        assert_eq!(modules.len(), w * w);
        assert!(modules.iter().any(|m| *m) && modules.iter().any(|m| !*m));
        assert!(
            qr_modules(&"x".repeat(10_000)).is_none(),
            "too long for any QR version"
        );
        let _ = lan_ip();
    }

    #[test]
    fn companion_endpoints_parse_and_validate() {
        let state = RemoteState {
            companion: Some(serde_json::json!({
                "protocol": lumap_core::companion::PROTOCOL_VERSION,
                "enabled": true
            })),
            ..Default::default()
        };
        let (code, _, body) = route("GET", "/api/companion", "", &state);
        assert_eq!(code, 200);
        assert!(body.contains(lumap_core::companion::PROTOCOL_VERSION));

        let mv = route(
            "POST",
            "/api/companion/move",
            r#"{"x":0.4,"y":0.5,"instant":true}"#,
            &state,
        );
        assert_eq!(mv.0, 200);
        assert_eq!(
            commands(
                "POST",
                "/api/companion/move",
                r#"{"x":0.4,"y":0.5,"instant":true}"#
            )
            .len(),
            1
        );
        assert_eq!(route("POST", "/api/companion/move", "{}", &state).0, 400);

        let say = route(
            "POST",
            "/api/companion/say",
            r#"{"text":"Hello wall","mood":"happy","speak":true}"#,
            &state,
        );
        assert_eq!(say.0, 200);
        assert_eq!(
            route(
                "POST",
                "/api/companion/mood",
                r#"{"mood":"bad_mood"}"#,
                &state
            )
            .0,
            400
        );
        assert_eq!(
            route(
                "POST",
                "/api/companion/dead_zones",
                r#"{"label":"Window","rect":[0.1,0.1,0.2,0.2],"reason":"window"}"#,
                &state
            )
            .0,
            200
        );
        assert_eq!(route("GET", "/api/companion/zones", "", &state).0, 200);
        assert_eq!(
            route(
                "POST",
                "/api/companion/vision",
                r#"{"mode":"split_compare","mask_blurry_zones":true,"mask_fill":"transparent"}"#,
                &state
            )
            .0,
            200
        );
        assert_eq!(
            commands(
                "POST",
                "/api/companion/surfaces",
                r#"{"allow":["door"],"block":["lamp"]}"#
            )
            .len(),
            1
        );
        assert_eq!(
            route("POST", "/api/companion/vision", "not-json", &state).0,
            400
        );
    }

    #[test]
    fn companion_events_filters_by_since() {
        let state = RemoteState {
            companion_events: Some(serde_json::json!({
                "protocol": lumap_core::companion::PROTOCOL_VERSION,
                "latest_seq": 2,
                "events": [
                    { "seq": 1, "kind": "person_entered" },
                    { "seq": 2, "kind": "speech_finished" }
                ]
            })),
            ..Default::default()
        };
        let all = route("GET", "/api/companion/events", "", &state);
        assert_eq!(all.0, 200);
        assert!(all.2.contains("person_entered") && all.2.contains("speech_finished"));
        let since = route("GET", "/api/companion/events?since=1", "", &state);
        assert_eq!(since.0, 200);
        assert!(!since.2.contains("person_entered") && since.2.contains("speech_finished"));
        assert_eq!(
            route("GET", "/api/companion/events?since=abc", "", &state).0,
            400
        );
    }

    #[test]
    fn gamepad_endpoints_parse_and_validate() {
        let state = RemoteState {
            game: Some(RemoteGame {
                active: true,
                builtin: true,
                score: 120,
                lives: 3,
                wave: 2,
                waiting_launch: true,
                game_over: false,
            }),
            ..Default::default()
        };
        let (code, _, json) = route("GET", "/api/state", "", &state);
        assert_eq!(code, 200);
        assert!(json.contains("\"score\":120"));

        assert_eq!(
            route(
                "POST",
                "/api/game/input",
                r#"{"pointer_x":0.6,"launch":true}"#,
                &state
            )
            .0,
            200
        );
        assert_eq!(route("POST", "/api/game/input", "not json", &state).0, 400);
        assert_eq!(
            commands(
                "POST",
                "/api/game/input",
                r#"{"steer":2.5,"pointer_x":0.4,"launch":true,"restart":false}"#
            ),
            vec![RemoteCommand::GameInput {
                steer: Some(1.0),
                pointer_x: Some(0.4),
                launch: true,
                restart: false,
            }]
        );
    }
}
