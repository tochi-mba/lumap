//! Pure HTTP parsers, role guards, and response builders for Phone Cast, Aim-and-Flick,
//! media uploads (`POST /api/cast/upload`), and Surface Drop Rules (`GET/POST /api/cast/rules`).
//!
//! Integration hooks for coordinator (`web/mod.rs` & `web/routes.rs`):
//! - In `web/mod.rs`: `pub mod cast;`
//! - In `web/routes.rs`: route `GET /api/cast/rules`, `POST /api/cast/rules`, `POST /api/cast`,
//!   `POST /api/cast/upload`, `POST /api/cast/pin`, and `POST /api/cast/undo` through
//!   [`handle_cast_json_route`] / [`validate_cast_upload_http`].

use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::FORBIDDEN;
use lumap_core::cast_rules::{
    evaluate_flick_gesture, sanitize_upload_filename, validate_cast_upload, validate_cast_url,
    CastKind, CastRuleOverride, CastRulesConfig, ConflictPolicy, TargetWidgetFilter,
    MAX_CAST_IMAGE_BYTES, MAX_CAST_TEXT_CHARS, MAX_CAST_VIDEO_BYTES,
};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_CAST_ID: AtomicU64 = AtomicU64::new(1);

fn next_cast_id() -> String {
    format!("cast-{}", NEXT_CAST_ID.fetch_add(1, Ordering::Relaxed))
}

/// Ids tried before [`create_fresh`] gives up.
const FRESH_TRIES: usize = 10_000;

/// Opens a file in `dir` that was not there before, named `{id}-{name}` with the first id
/// from `next_id` whose file does not exist yet, and returns that id, its path and the file.
///
/// The ids count from one in every lumap process, and the upload folders are shared by them
/// all and kept between runs (a kept cast lives on there). Creating with truncation would cut
/// another upload's file short while it is still being written, or empty a cast a saved show
/// still uses; the file that came out held the head of one and zeros where the rest belonged.
/// So a name already taken is skipped, never opened, and a failed upload only ever removes the
/// file it made itself.
pub(super) fn create_fresh(
    dir: &std::path::Path,
    name: &str,
    mut next_id: impl FnMut() -> String,
) -> std::io::Result<(String, PathBuf, std::fs::File)> {
    for _ in 0..FRESH_TRIES {
        let id = next_id();
        let path = dir.join(format!("{id}-{name}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((id, path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "every upload name tried is taken",
    ))
}

/// Role check for cast & upload endpoints (`Full` and `Room` only; `Guest`, `Show`, `Game` refused).
#[must_use]
pub const fn role_may_cast(role: RemoteRole) -> bool {
    matches!(role, RemoteRole::Full | RemoteRole::Room)
}

/// Validated cast intent produced by [`handle_cast_json_route`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum CastRouteAction {
    /// Cast a URL, text note, preset, or already-uploaded file path onto `surface_id`.
    CastItem {
        /// Deterministic cast id matched by `/api/cast/pin`.
        cast_id: Option<String>,
        /// Kind of media or content being cast.
        kind: CastKind,
        /// Target surface id.
        surface_id: String,
        /// Validated URL, note body, preset name, or uploaded filename.
        payload: String,
        /// Optional human-readable card title.
        title: Option<String>,
        /// Optional override for occupied-wall conflict handling.
        policy_override: Option<ConflictPolicy>,
        /// Whether this cast came from an Aim-and-Flick swipe.
        via_flick: bool,
    },
    /// Promote a temporary cast piece (`"Keep in room"`).
    PinCast {
        /// Identifier of the temporary cast entry to keep.
        cast_id: String,
    },
    /// Take one cast off its wall again (*Take it off again*, offered for 5 seconds): that one
    /// and nothing else, whatever was changed since.
    UndoCast {
        /// The id the door gave the cast when it was sent.
        cast_id: String,
    },
    /// Replace or update Surface Drop / Cast Rules.
    UpdateRules {
        /// Sanitised updated rules configuration.
        rules: CastRulesConfig,
    },
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CastBody {
    kind: String,
    surface: String,
    payload: String,
    title: Option<String>,
    policy: Option<String>,
    flick: Option<FlickBody>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct FlickBody {
    dx: f64,
    dy: f64,
    dt_ms: f64,
    locked_surface: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CastIdBody {
    cast_id: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CastRulesBody {
    default_policy: Option<String>,
    temporary_overlay_secs: Option<u32>,
    rules: Option<Vec<CastRuleOverride>>,
}

/// Parses JSON cast routes (`GET/POST /api/cast/rules`, `POST /api/cast`, `POST /api/cast/pin`,
/// `POST /api/cast/undo`) into an HTTP reply and optional [`CastRouteAction`].
#[must_use]
pub fn handle_cast_json_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    current_rules: &CastRulesConfig,
) -> (ParsedWebRequest, Option<CastRouteAction>) {
    let reply = |status: u16, json_body: String| ParsedWebRequest {
        status,
        mime: "application/json",
        body: json_body,
        commands: Vec::new(),
    };
    if !role_may_cast(role) {
        return (reply(403, FORBIDDEN.into()), None);
    }

    match (method, path) {
        ("GET", "/api/cast/rules") => {
            let text = serde_json::to_string(current_rules).unwrap_or_else(|_| "{}".into());
            (reply(200, text), None)
        }
        ("POST", "/api/cast/rules") => parse_rules_update(body, current_rules),
        ("POST", "/api/cast") => parse_cast_submit(body),
        ("POST", "/api/cast/pin" | "/api/cast/undo") => {
            match serde_json::from_str::<CastIdBody>(if body.trim().is_empty() {
                "{}"
            } else {
                body
            }) {
                Ok(b) if !b.cast_id.trim().is_empty() => {
                    let cast_id = b.cast_id.trim().to_string();
                    let action = if path == "/api/cast/pin" {
                        CastRouteAction::PinCast { cast_id }
                    } else {
                        CastRouteAction::UndoCast { cast_id }
                    };
                    (reply(200, r#"{"ok":true}"#.into()), Some(action))
                }
                Ok(_) => (
                    reply(400, r#"{"error":"cast_id is required"}"#.into()),
                    None,
                ),
                Err(e) => (
                    reply(400, format!("{{\"error\":{:?}}}", e.to_string())),
                    None,
                ),
            }
        }
        _ => (reply(404, r#"{"error":"unknown cast route"}"#.into()), None),
    }
}

/// The folder phone uploads are written to. A cast of an image or a film may only name a file
/// that is in it (see [`upload_path_for_id`]); the session checks again before opening one.
#[must_use]
pub fn cast_upload_dir() -> PathBuf {
    std::env::temp_dir().join("lumap-cast-uploads")
}

/// The path of the upload named `id` (the file name the upload door gave it), or `None` when
/// `id` is not a bare file name: a phone names an upload, never a place on the disk.
#[must_use]
pub fn upload_path_for_id(id: &str) -> Option<PathBuf> {
    let id = id.trim();
    let bare = !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains(['/', '\\', ':'])
        && !id.chars().any(char::is_control);
    bare.then(|| cast_upload_dir().join(id))
}

fn validate_cast_payload(kind: CastKind, raw: &str) -> Result<String, String> {
    match kind {
        CastKind::Url => validate_cast_url(raw),
        CastKind::TextNote => {
            let t = raw.trim().to_string();
            if t.is_empty() {
                return Err("Enter a note before casting.".into());
            }
            if t.chars().count() > MAX_CAST_TEXT_CHARS {
                return Err("Note exceeds 2000 characters.".into());
            }
            Ok(t)
        }
        CastKind::Image | CastKind::Video => upload_path_for_id(raw)
            .map(|path| path.to_string_lossy().into_owned())
            .ok_or_else(|| "Name an upload by its id.".into()),
        CastKind::AmbientPreset => {
            let t = raw.trim().to_string();
            if t.is_empty() {
                return Err("Cast payload cannot be empty.".into());
            }
            Ok(t)
        }
    }
}

fn parse_cast_submit(body: &str) -> (ParsedWebRequest, Option<CastRouteAction>) {
    let err = |status: u16, msg: &str| {
        (
            ParsedWebRequest {
                status,
                mime: "application/json",
                body: format!("{{\"error\":{msg:?}}}"),
                commands: Vec::new(),
            },
            None,
        )
    };
    let b: CastBody = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err(400, &e.to_string()),
    };
    let Some(kind) = CastKind::parse(&b.kind) else {
        return err(400, "Unknown cast kind.");
    };

    let (surface_id, via_flick) = if let Some(flick) = b.flick {
        let decision = evaluate_flick_gesture(
            flick.dx,
            flick.dy,
            flick.dt_ms,
            flick.locked_surface.as_deref().or(Some(b.surface.as_str())),
        );
        if !decision.launched {
            return err(400, "Flick upward faster to throw onto the aimed wall.");
        }
        let Some(target) = decision.target_surface else {
            return err(400, "Aim at a wall before flicking.");
        };
        (target, true)
    } else {
        let s = b.surface.trim().to_string();
        if s.is_empty() {
            return err(400, "Pick a target wall first.");
        }
        (s, false)
    };

    let payload = match validate_cast_payload(kind, &b.payload) {
        Ok(p) => p,
        Err(e) => return err(400, &e),
    };

    let policy_override = match b.policy.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match ConflictPolicy::parse(raw) {
            Some(p) => Some(p),
            None => return err(400, "Unknown conflict policy."),
        },
        _ => None,
    };

    let cast_id = next_cast_id();
    (
        ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: serde_json::json!({
                "ok": true,
                "cast_id": cast_id,
                "surface": surface_id,
                "via_flick": via_flick
            })
            .to_string(),
            commands: Vec::new(),
        },
        Some(CastRouteAction::CastItem {
            cast_id: Some(cast_id),
            kind,
            surface_id,
            payload,
            title: b
                .title
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            policy_override,
            via_flick,
        }),
    )
}

fn parse_rules_update(
    body: &str,
    current: &CastRulesConfig,
) -> (ParsedWebRequest, Option<CastRouteAction>) {
    let err = |msg: &str| {
        (
            ParsedWebRequest {
                status: 400,
                mime: "application/json",
                body: format!("{{\"error\":{msg:?}}}"),
                commands: Vec::new(),
            },
            None,
        )
    };
    let b: CastRulesBody = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err(&e.to_string()),
    };
    let mut next = current.clone();
    if let Some(dp) = b.default_policy {
        let Some(p) = ConflictPolicy::parse(&dp) else {
            return err("Unknown default conflict policy.");
        };
        next.default_policy = p;
    }
    if let Some(secs) = b.temporary_overlay_secs {
        next.temporary_overlay_secs = secs;
    }
    if let Some(rules) = b.rules {
        next.rules = rules;
    }
    let clean = next.sanitised();
    (
        ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: serde_json::to_string(&clean).unwrap_or_else(|_| "{}".into()),
            commands: Vec::new(),
        },
        Some(CastRouteAction::UpdateRules { rules: clean }),
    )
}

/// Validates a chunked or single-shot media upload (`POST /api/cast/upload`) before streaming to disk.
pub fn validate_cast_upload_http(
    role: RemoteRole,
    kind_slug: &str,
    filename: &str,
    declared_size: usize,
    header_bytes: &[u8],
) -> Result<(CastKind, &'static str, String), ParsedWebRequest> {
    let fail = |status: u16, msg: &str| ParsedWebRequest {
        status,
        mime: "application/json",
        body: format!("{{\"error\":{msg:?}}}"),
        commands: Vec::new(),
    };
    if !role_may_cast(role) {
        return Err(ParsedWebRequest {
            status: 403,
            mime: "application/json",
            body: FORBIDDEN.into(),
            commands: Vec::new(),
        });
    }
    let Some(kind) = CastKind::parse(kind_slug) else {
        return Err(fail(400, "Upload kind must be image or video."));
    };
    let cap = match kind {
        CastKind::Image => MAX_CAST_IMAGE_BYTES,
        CastKind::Video => MAX_CAST_VIDEO_BYTES,
        _ => return Err(fail(400, "Upload kind must be image or video.")),
    };
    if declared_size > cap {
        let msg = if kind == CastKind::Video {
            "Video exceeds 250 MB limit."
        } else {
            "Image exceeds 25 MB limit."
        };
        return Err(fail(413, msg));
    }
    match validate_cast_upload(kind, filename, declared_size, header_bytes) {
        Ok(v) => Ok((kind, v.mime, v.safe_filename)),
        Err(e) => Err(fail(400, &e)),
    }
}

/// Streams `POST /api/cast/upload` bytes into a temporary cache directory after enforcing role,
/// declared size limits, magic-byte validation, and actual byte cap.
pub fn validate_upload_headers(
    kind_slug: &str,
    surface_hdr: &str,
    declared_len: Option<usize>,
) -> Result<(usize, CastKind, String), (u16, &'static str)> {
    let Some(size) = declared_len.filter(|&n| n > 0) else {
        return Err((413, "Missing or empty Content-Length for upload."));
    };
    let Some(kind) = CastKind::parse(kind_slug) else {
        return Err((400, "Upload kind must be image or video."));
    };
    let cap = match kind {
        CastKind::Image => MAX_CAST_IMAGE_BYTES,
        CastKind::Video => MAX_CAST_VIDEO_BYTES,
        _ => return Err((400, "Upload kind must be image or video.")),
    };
    if size > cap {
        let msg = if kind == CastKind::Video {
            "Video exceeds 250 MB limit."
        } else {
            "Image exceeds 25 MB limit."
        };
        return Err((413, msg));
    }
    let surface_id = pct_decode(surface_hdr).trim().to_string();
    if surface_id.is_empty() {
        return Err((400, "Pick a target wall first."));
    }
    Ok((size, kind, surface_id))
}

fn handle_cast_upload_stream(
    role: RemoteRole,
    kind_slug: &str,
    filename_hdr: &str,
    surface_hdr: &str,
    declared_len: Option<usize>,
    reader: &mut dyn Read,
) -> (ParsedWebRequest, Option<CastRouteAction>) {
    let err = |req: ParsedWebRequest| (req, None);
    let fail = |status: u16, msg: &str| ParsedWebRequest {
        status,
        mime: "application/json",
        body: format!("{{\"error\":{msg:?}}}"),
        commands: Vec::new(),
    };
    if !role_may_cast(role) {
        return err(ParsedWebRequest {
            status: 403,
            mime: "application/json",
            body: FORBIDDEN.into(),
            commands: Vec::new(),
        });
    }
    let (size, _kind, surface_id) =
        match validate_upload_headers(kind_slug, surface_hdr, declared_len) {
            Ok(v) => v,
            Err((status, msg)) => return err(fail(status, msg)),
        };
    let filename = pct_decode(filename_hdr);
    let mut head = [0_u8; 64];
    let head_len = read_prefix(reader, &mut head).unwrap_or(0);
    let validated =
        match validate_cast_upload_http(role, kind_slug, &filename, size, &head[..head_len]) {
            Ok(v) => v,
            Err(resp) => return (resp, None),
        };
    let (kind, _mime, safe_name) = validated;
    let (cast_id, dest) =
        match stream_upload_file(&safe_name, kind, size, &head[..head_len], reader) {
            Ok(named) => named,
            Err((status, msg)) => return err(fail(status, &msg)),
        };
    (
        ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: serde_json::json!({
                "ok": true,
                "cast_id": cast_id,
                "surface": surface_id,
                "via_flick": false,
            })
            .to_string(),
            commands: Vec::new(),
        },
        Some(CastRouteAction::CastItem {
            cast_id: Some(cast_id),
            kind,
            surface_id,
            payload: dest.to_string_lossy().into_owned(),
            title: Some(safe_name),
            policy_override: None,
            via_flick: false,
        }),
    )
}

fn read_prefix(reader: &mut dyn Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let n = reader.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(filled)
}

/// Streams the upload into a file of its own ([`create_fresh`]) and returns its cast id and
/// path, or the status and reason it was refused (nothing is kept then).
fn stream_upload_file(
    safe_name: &str,
    kind: CastKind,
    declared: usize,
    head: &[u8],
    reader: &mut dyn Read,
) -> Result<(String, PathBuf), (u16, String)> {
    let max_bytes = if kind == CastKind::Video {
        MAX_CAST_VIDEO_BYTES
    } else {
        MAX_CAST_IMAGE_BYTES
    };
    let dir = cast_upload_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| (500, format!("Could not prepare upload dir: {e}")))?;
    let clean = sanitize_upload_filename(safe_name);
    let (cast_id, dest, mut file) = create_fresh(&dir, &clean, next_cast_id)
        .map_err(|e| (500, format!("Could not open upload file: {e}")))?;
    if file.write_all(head).is_err() {
        let _ = std::fs::remove_file(&dest);
        return Err((500, "Could not write upload header.".into()));
    }
    let mut total = head.len();
    let mut buf = [0_u8; 8 * 1024];
    let mut limited = reader.take((declared.saturating_sub(head.len())) as u64);
    loop {
        match limited.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                total = total.saturating_add(n);
                if total > max_bytes || file.write_all(&buf[..n]).is_err() {
                    let _ = std::fs::remove_file(&dest);
                    return Err((413, "Upload exceeded allowed limit.".into()));
                }
            }
            Err(_) => {
                let _ = std::fs::remove_file(&dest);
                return Err((400, "Incomplete media upload.".into()));
            }
        }
    }
    // A sender cut off part way (a stall past the idle deadline) ends the body early.
    if total < declared {
        let _ = std::fs::remove_file(&dest);
        return Err((400, "Incomplete media upload.".into()));
    }
    Ok((cast_id, dest))
}

fn pct_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Helper building default `TargetWidgetFilter::ALL` + `ConflictPolicy::ALL` schema metadata
/// for Phone Remote's **Cast Rules** drawer.
#[must_use]
pub fn cast_rules_ui_schema() -> serde_json::Value {
    serde_json::json!({
        "policies": ConflictPolicy::ALL.iter().map(|p| {
            serde_json::json!({ "slug": p.slug(), "label": p.label(), "summary": p.summary() })
        }).collect::<Vec<_>>(),
        "filters": TargetWidgetFilter::ALL.iter().map(|f| {
            serde_json::json!({ "filter": f, "label": f.label() })
        }).collect::<Vec<_>>(),
        "max_image_bytes": MAX_CAST_IMAGE_BYTES,
        "max_video_bytes": MAX_CAST_VIDEO_BYTES,
    })
}

fn authorize_upload_before_slot(
    role: Option<RemoteRole>,
    method: &str,
    origin: Option<&str>,
    host: Option<&str>,
) -> Result<RemoteRole, (u16, &'static str)> {
    let Some(role) = role else {
        return Err((401, r#"{"error":"authentication required"}"#));
    };
    if !super::routes::post_same_origin(method, origin, host) || !role_may_cast(role) {
        return Err((403, FORBIDDEN));
    }
    Ok(role)
}

fn cleanup_uploaded_cast(act: Option<&CastRouteAction>) {
    if let Some(CastRouteAction::CastItem { payload, .. }) = act {
        let _ = std::fs::remove_file(payload);
    }
}

/// HTTP adapter for `POST /api/cast/upload`.
pub(super) fn handle_cast_upload_http(
    mut request: tiny_http::Request,
    served: &super::Served<'_>,
    meta: &super::RequestMeta,
    role: Option<RemoteRole>,
) {
    let peer_addr = request.remote_addr().copied();
    let role = match authorize_upload_before_slot(
        role,
        &meta.method,
        meta.header("Origin"),
        meta.header("Host"),
    ) {
        Ok(role) => role,
        Err((status, body)) => {
            served.gate.close_upload(peer_addr);
            super::send_http_text_opt(request, status, "application/json", body.into(), None, true);
            return;
        }
    };
    let kind_hdr = meta.header("X-Lumap-Cast-Kind").unwrap_or("");
    let filename_hdr = meta.header("X-Lumap-Cast-Filename").unwrap_or("");
    let surface_hdr = meta.header("X-Lumap-Cast-Surface").unwrap_or("");
    let declared_len = request.body_length();
    if let Err((status, msg)) = validate_upload_headers(kind_hdr, surface_hdr, declared_len) {
        served.gate.close_upload(peer_addr);
        super::send_http_text_opt(
            request,
            status,
            "application/json",
            format!("{{\"error\":{msg:?}}}"),
            None,
            true,
        );
        return;
    }
    if !served.gate.begin_upload(peer_addr) {
        served.gate.close_upload(peer_addr);
        super::send_http_text_opt(
            request,
            503,
            "application/json",
            super::intake::UPLOADS_BUSY.into(),
            None,
            true,
        );
        return;
    }
    let (resp, act) = handle_cast_upload_stream(
        role,
        kind_hdr,
        filename_hdr,
        surface_hdr,
        declared_len,
        request.as_reader(),
    );
    if !served.gate.complete(&request) {
        cleanup_uploaded_cast(act.as_ref());
        served.gate.drop_addr(peer_addr);
        return;
    }
    if let Some(a) = act {
        let _ = served.tx.send(super::RemoteCommand::Cast(a));
        served.wake.notify();
    }
    super::send_http_text_opt(
        request,
        resp.status,
        resp.mime,
        resp.body,
        None,
        resp.status != 200,
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_cast_of_an_image_or_film_names_an_upload_never_a_path() {
        let state = super::super::RemoteState::default();
        for payload in [
            r"\\192.168.1.77\share\a.png",
            "C:/Users/owner/Pictures/private.jpg",
            "/home/owner/private.jpg",
            "../../etc/passwd",
            "..",
        ] {
            for kind in ["image", "video"] {
                let body = serde_json::json!({"kind": kind, "surface": "wall", "payload": payload})
                    .to_string();
                let res =
                    RemoteRole::Room.parse_request_from(None, "POST", "/api/cast", &body, &state);
                assert_eq!(res.status, 400, "{kind} {payload}: {}", res.body);
                assert!(res.commands.is_empty(), "{kind} {payload}");
            }
        }
        let body = r#"{"kind":"image","surface":"wall","payload":"cast-7-pic.png"}"#;
        let res = RemoteRole::Room.parse_request_from(None, "POST", "/api/cast", body, &state);
        assert_eq!(res.status, 200, "{}", res.body);
        let expected = cast_upload_dir().join("cast-7-pic.png");
        assert!(matches!(
            res.commands.as_slice(),
            [super::super::RemoteCommand::Cast(CastRouteAction::CastItem { payload, .. })]
                if std::path::Path::new(payload) == expected
        ));
    }

    #[test]
    fn taking_a_cast_off_again_names_the_cast() {
        let state = super::super::RemoteState::default();
        let ask = |role: RemoteRole, body: &str| {
            role.parse_request_from(None, "POST", "/api/cast/undo", body, &state)
        };
        for body in ["", "{}", r#"{"cast_id":"  "}"#] {
            let res = ask(RemoteRole::Room, body);
            assert_eq!(res.status, 400, "{body:?}: which one is not said");
            assert!(res.commands.is_empty());
        }
        let named = ask(RemoteRole::Room, r#"{"cast_id":"cast-7"}"#);
        assert_eq!(
            named.commands,
            [super::super::RemoteCommand::Cast(
                CastRouteAction::UndoCast {
                    cast_id: "cast-7".into()
                }
            )]
        );
        for role in [RemoteRole::Guest, RemoteRole::Show, RemoteRole::Game] {
            assert_eq!(ask(role, r#"{"cast_id":"cast-7"}"#).status, 403, "{role:?}");
        }
    }

    #[test]
    fn guest_role_is_forbidden_from_casting_and_uploading() {
        let cfg = CastRulesConfig::default();
        let (resp, act) = handle_cast_json_route(
            RemoteRole::Guest,
            "POST",
            "/api/cast",
            r#"{"kind":"url","surface":"wall","payload":"https://example.com"}"#,
            &cfg,
        );
        assert_eq!(resp.status, 403);
        assert!(act.is_none());

        let up = validate_cast_upload_http(
            RemoteRole::Guest,
            "image",
            "pic.png",
            100,
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
        );
        assert_eq!(up.unwrap_err().status, 403);
    }

    #[test]
    fn url_validation_flick_locking_and_oversized_video_error_work() {
        let cfg = CastRulesConfig::default();
        let (bad_url, _) = handle_cast_json_route(
            RemoteRole::Room,
            "POST",
            "/api/cast",
            r#"{"kind":"url","surface":"wall","payload":"javascript:alert(1)"}"#,
            &cfg,
        );
        assert_eq!(bad_url.status, 400);

        let (flick_ok, act) = handle_cast_json_route(
            RemoteRole::Full,
            "POST",
            "/api/cast",
            r#"{"kind":"url","surface":"other","payload":"https://lumap.app","flick":{"dx":5,"dy":-130,"dt_ms":110,"locked_surface":"bedroom"}}"#,
            &cfg,
        );
        assert_eq!(flick_ok.status, 200);
        let Some(CastRouteAction::CastItem {
            surface_id,
            via_flick,
            ..
        }) = act
        else {
            panic!("expected CastItem")
        };
        assert_eq!(surface_id, "bedroom");
        assert!(via_flick);

        let mp4_hdr = [0, 0, 0, 24, b'f', b't', b'y', b'p', b'm', b'p', b'4', b'2'];
        let big = validate_cast_upload_http(
            RemoteRole::Room,
            "video",
            "../../movie.mp4",
            MAX_CAST_VIDEO_BYTES + 1,
            &mp4_hdr,
        )
        .unwrap_err();
        assert_eq!(big.status, 413);
        assert!(big.body.contains("250 MB"));
    }

    #[test]
    fn cast_upload_stream_validates_role_size_and_png_magic() {
        let png = [
            0x89_u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 1,
        ];
        let mut cursor = std::io::Cursor::new(&png);
        let (guest_res, guest_act) = handle_cast_upload_stream(
            RemoteRole::Guest,
            "image",
            "wall.png",
            "main",
            Some(png.len()),
            &mut cursor,
        );
        assert_eq!(guest_res.status, 403);
        assert!(guest_act.is_none());

        let mut ok_cursor = std::io::Cursor::new(&png);
        let (ok_res, ok_act) = handle_cast_upload_stream(
            RemoteRole::Full,
            "image",
            "wall%20art.png",
            "main",
            Some(png.len()),
            &mut ok_cursor,
        );
        assert_eq!(ok_res.status, 200);
        assert!(ok_res.body.contains("\"cast_id\":\"cast-"));
        let Some(CastRouteAction::CastItem { payload, .. }) = ok_act else {
            panic!("expected CastItem")
        };
        let _ = std::fs::remove_file(payload);
    }

    /// Another lumap counts its uploads from one too, and a cast kept from an earlier run
    /// stays in the folder: a new upload skips a name that is taken and never cuts that file.
    #[test]
    fn an_upload_never_overwrites_a_file_that_is_already_there() {
        let dir = std::env::temp_dir().join(format!("lumap-fresh-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("cast-1-wall.png"), b"kept from before").unwrap();
        let mut ids = ["cast-1", "cast-1", "cast-2"].into_iter();
        let (id, path, mut file) =
            create_fresh(&dir, "wall.png", || ids.next().unwrap().to_string()).unwrap();
        assert_eq!(id, "cast-2");
        assert_eq!(path, dir.join("cast-2-wall.png"));
        file.write_all(b"new").unwrap();
        drop(file);
        assert_eq!(
            std::fs::read(dir.join("cast-1-wall.png")).unwrap(),
            b"kept from before"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forbidden_roles_and_oversized_uploads_are_rejected_before_slot_or_read() {
        struct PanicReader;
        impl Read for PanicReader {
            fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
                panic!("stream must not be read for rejected uploads")
            }
        }

        assert_eq!(
            authorize_upload_before_slot(None, "POST", None, Some("127.0.0.1:7414")),
            Err((401, r#"{"error":"authentication required"}"#))
        );
        for role in [RemoteRole::Guest, RemoteRole::Game, RemoteRole::Show] {
            assert_eq!(
                authorize_upload_before_slot(Some(role), "POST", None, Some("127.0.0.1:7414")),
                Err((403, FORBIDDEN)),
                "{role:?}"
            );
            let (res, act) = handle_cast_upload_stream(
                role,
                "image",
                "wall.png",
                "main",
                Some(128),
                &mut PanicReader,
            );
            assert_eq!(res.status, 403, "{role:?}");
            assert!(act.is_none());
        }
        for role in [RemoteRole::Full, RemoteRole::Room] {
            assert_eq!(
                authorize_upload_before_slot(Some(role), "POST", None, Some("127.0.0.1:7414")),
                Ok(role),
                "{role:?}"
            );
        }
        let (big_img, act) = handle_cast_upload_stream(
            RemoteRole::Room,
            "image",
            "huge.png",
            "main",
            Some(MAX_CAST_IMAGE_BYTES + 1),
            &mut PanicReader,
        );
        assert_eq!(big_img.status, 413);
        assert!(act.is_none());

        let (big_vid, act) = handle_cast_upload_stream(
            RemoteRole::Full,
            "video",
            "huge.mp4",
            "main",
            Some(MAX_CAST_VIDEO_BYTES + 1),
            &mut PanicReader,
        );
        assert_eq!(big_vid.status, 413);
        assert!(act.is_none());

        for (k, s, len, code) in [
            ("image", "main", Some(MAX_CAST_IMAGE_BYTES + 1), 413),
            ("video", "main", Some(MAX_CAST_VIDEO_BYTES + 1), 413),
            ("bogus", "main", Some(128), 400),
            ("image", "   ", Some(128), 400),
        ] {
            assert_eq!(validate_upload_headers(k, s, len).unwrap_err().0, code);
        }
        assert!(validate_upload_headers("image", "main", Some(128)).is_ok());
    }

    #[test]
    fn cleanup_uploaded_cast_removes_temp_file() {
        let path =
            std::env::temp_dir().join(format!("lumap-cleanup-test-{}.bin", std::process::id()));
        std::fs::write(&path, b"temp upload bytes").unwrap();
        assert!(path.exists());
        let act = CastRouteAction::CastItem {
            cast_id: Some("cast-99".into()),
            kind: CastKind::Image,
            surface_id: "wall".into(),
            payload: path.to_string_lossy().into_owned(),
            title: None,
            policy_override: None,
            via_flick: false,
        };
        cleanup_uploaded_cast(Some(&act));
        assert!(!path.exists());
    }
}
