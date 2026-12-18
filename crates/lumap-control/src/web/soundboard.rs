//! HTTP routes, role guards, HTML/manifest helpers, and wire payloads for the Phone
//! Mini-Map Spatial Soundboard and Scoped NFC / Home-Screen Room Shortcuts.

use super::auth::{query_value, RemoteAuth};
use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::FORBIDDEN;
use lumap_core::room_sound::{active_speaker_setup, SpeakerSetup, SpeakerTopology};
use lumap_core::shortcuts::{
    verify_shortcut_secret, RoomShortcut, ShortcutTarget, DEFAULT_SHORTCUT_RATE_LIMIT_MS,
};
use serde::{Deserialize, Serialize};

/// Honest speaker banner for surround (`4.0+` / `5.1` / `7.1`) hardware.
pub const BANNER_SURROUND: &str = "Surround sound detected -- throwing sounds to front, side, or rear walls places them around your room.";
/// Honest speaker banner for stereo (`2.0` / headphones) hardware.
pub const BANNER_STEREO: &str =
    "Stereo speakers -- placing sounds on walls moves them left <-> right across the front.";
/// Honest speaker banner for mono hardware.
pub const BANNER_MONO: &str = "Single speaker detected -- all sounds still play, centered. Connect stereo or surround speakers to hear wall placement.";

/// Honest hardware speaker capability payload published to the Phone Remote.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RemoteSpeakerCapability {
    /// `"mono"`, `"stereo"`, or `"surround"`.
    pub speaker_layout: String,
    /// Number of active output channels.
    pub channel_count: usize,
    /// Ordered short labels for each active channel (`"M"`, `"FL"`, `"FR"`, etc.).
    pub channel_labels: Vec<String>,
    /// Honest plain-language capability banner.
    pub banner: String,
}

/// Computes [`RemoteSpeakerCapability`] from an optional calibrated [`SpeakerSetup`].
#[must_use]
pub fn speaker_capability_from_setup(setup: Option<&SpeakerSetup>) -> RemoteSpeakerCapability {
    let default_setup = SpeakerSetup::default();
    let active_setup = setup.unwrap_or(&default_setup);
    let active: Vec<_> = active_setup
        .speakers
        .iter()
        .filter(|s| !s.omitted)
        .collect();
    let dir_count = active.iter().filter(|s| !s.is_lfe).count();

    let speaker_layout = if active_setup.topology == SpeakerTopology::Mono || dir_count <= 1 {
        "mono"
    } else if active_setup.topology == SpeakerTopology::Stereo || dir_count == 2 {
        "stereo"
    } else {
        "surround"
    };
    let banner = match speaker_layout {
        "mono" => BANNER_MONO,
        "surround" => BANNER_SURROUND,
        _ => BANNER_STEREO,
    };
    let mut channel_labels: Vec<String> = active.iter().map(|s| s.id.clone()).collect();
    if channel_labels.is_empty() {
        channel_labels = if speaker_layout == "mono" {
            vec!["M".to_string()]
        } else {
            vec!["FL".to_string(), "FR".to_string()]
        };
    }
    RemoteSpeakerCapability {
        speaker_layout: speaker_layout.to_string(),
        channel_count: channel_labels.len(),
        channel_labels,
        banner: banner.to_string(),
    }
}

/// Reads [`lumap_core::room_sound::active_speaker_setup`] and returns an honest capability payload.
#[must_use]
pub fn active_speaker_capability() -> RemoteSpeakerCapability {
    speaker_capability_from_setup(active_speaker_setup().as_ref())
}

/// Wire representation of one placed wall soundboard loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteSoundLoop {
    /// Loop instance id.
    pub id: String,
    /// Loop clip id (`"rain"`, ..., or `"custom:<path>"`).
    pub clip_id: String,
    /// Display label.
    pub label: String,
    /// Mapped target surface id.
    pub surface_id: String,
    /// Normalized `[u, v]` surface coordinate.
    pub uv: [f64; 2],
    /// Room depth (`0.0..=1.0`).
    pub depth: f64,
    /// Linear volume (`0.0..=1.0`).
    pub volume: f32,
    /// Mute toggle state.
    pub muted: bool,
    /// Spatial azimuth (`Place::round`) in degrees.
    pub place_round: f64,
}

/// Palette item published in [`RemoteSoundboardState`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteSoundPaletteItem {
    /// Clip id.
    pub id: String,
    /// Display label.
    pub label: String,
    /// True for user custom room clips.
    pub custom: bool,
}

/// Soundboard wire snapshot published to room-capable phone remotes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RemoteSoundboardState {
    /// Honest hardware speaker capability info.
    pub speaker: RemoteSpeakerCapability,
    /// Active wall-anchored ambient loops.
    #[serde(default)]
    pub loops: Vec<RemoteSoundLoop>,
    /// Available ambient loop palette.
    #[serde(default)]
    pub loop_palette: Vec<RemoteSoundPaletteItem>,
    /// Available one-shot SFX palette.
    #[serde(default)]
    pub sfx_palette: Vec<RemoteSoundPaletteItem>,
}

/// Mutating soundboard command emitted by [`handle_soundboard_route`].
#[derive(Debug, Clone, PartialEq)]
pub enum SoundboardCommand {
    /// Place a new ambient loop onto a wall surface.
    PlaceLoop {
        /// Loop clip id.
        clip_id: String,
        /// Target surface id.
        surface_id: String,
        /// Normalized `[u, v]` position.
        uv: [f64; 2],
        /// Room depth (`0.0..=1.0`).
        depth: f64,
    },
    /// Move an existing wall loop to another surface or coordinate.
    MoveLoop {
        /// Loop instance id.
        id: String,
        /// Target surface id.
        surface_id: String,
        /// Normalized `[u, v]` position.
        uv: [f64; 2],
        /// Room depth (`0.0..=1.0`).
        depth: f64,
    },
    /// Update loop volume.
    SetLoopVolume {
        /// Loop instance id.
        id: String,
        /// Linear volume (`0.0..=1.0`).
        volume: f32,
    },
    /// Mute or unmute a loop.
    SetLoopMuted {
        /// Loop instance id.
        id: String,
        /// Muted state.
        muted: bool,
    },
    /// Remove a placed loop.
    RemoveLoop {
        /// Loop instance id.
        id: String,
    },
    /// Fire a live one-shot SFX at `(surface_id, [u, v])`.
    PlaySfx {
        /// Target surface id.
        surface_id: String,
        /// Normalized `[u, v]` coordinate.
        uv: [f64; 2],
        /// One-shot SFX clip id.
        clip_id: String,
    },
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct LoopPosBody {
    id: String,
    clip_id: String,
    surface_id: String,
    uv: Option<[f64; 2]>,
    depth: Option<f64>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct VolumeLoopBody {
    id: String,
    volume: f32,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct MuteLoopBody {
    id: String,
    muted: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct IdBody {
    id: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SfxBody {
    surface_id: String,
    uv: Option<[f64; 2]>,
    clip_id: String,
}

fn json_reply(status: u16, body: String) -> ParsedWebRequest {
    ParsedWebRequest {
        status,
        mime: "application/json",
        body,
        commands: Vec::new(),
    }
}

fn err_reply(status: u16, msg: &str) -> (ParsedWebRequest, Option<SoundboardCommand>) {
    (json_reply(status, format!("{{\"error\":{msg:?}}}")), None)
}

fn valid_uv(uv: Option<[f64; 2]>) -> Result<[f64; 2], &'static str> {
    let pair = uv.unwrap_or([0.5, 0.5]);
    if !pair[0].is_finite() || !pair[1].is_finite() {
        return Err("uv coordinates must be finite numbers");
    }
    Ok([pair[0].clamp(0.0, 1.0), pair[1].clamp(0.0, 1.0)])
}

/// Parses and role-checks `/api/soundboard*` HTTP routes.
#[must_use]
pub fn handle_soundboard_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteSoundboardState,
) -> (ParsedWebRequest, Option<SoundboardCommand>) {
    if !role.runs_the_room() {
        return (json_reply(403, FORBIDDEN.into()), None);
    }
    match (method, path) {
        ("GET", "/api/soundboard") => {
            let text = serde_json::to_string(state).unwrap_or_else(|_| "{}".into());
            (json_reply(200, text), None)
        }
        ("POST", "/api/soundboard/loop") => parse_loop_pos(body, false),
        ("POST", "/api/soundboard/loop/move") => parse_loop_pos(body, true),
        ("POST", "/api/soundboard/loop/volume") => parse_volume_loop(body),
        ("POST", "/api/soundboard/loop/mute") => parse_mute_loop(body),
        ("POST", "/api/soundboard/loop/remove") => match serde_json::from_str::<IdBody>(body) {
            Ok(b) if !b.id.trim().is_empty() => (
                json_reply(200, r#"{"ok":true}"#.into()),
                Some(SoundboardCommand::RemoveLoop {
                    id: b.id.trim().to_string(),
                }),
            ),
            Ok(_) => err_reply(400, "loop id is required"),
            Err(e) => err_reply(400, &e.to_string()),
        },
        ("POST", "/api/soundboard/sfx") => parse_play_sfx(body),
        _ => err_reply(404, "unknown soundboard route"),
    }
}

fn parse_loop_pos(body: &str, is_move: bool) -> (ParsedWebRequest, Option<SoundboardCommand>) {
    let b: LoopPosBody = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err_reply(400, &e.to_string()),
    };
    let req_key = if is_move { &b.id } else { &b.clip_id };
    if req_key.trim().is_empty() || b.surface_id.trim().is_empty() {
        return err_reply(400, "loop/clip id and surface_id are required");
    }
    let uv = match valid_uv(b.uv) {
        Ok(v) => v,
        Err(why) => return err_reply(400, why),
    };
    let depth = b.depth.unwrap_or(0.0);
    if !depth.is_finite() {
        return err_reply(400, "depth must be finite");
    }
    let d = depth.clamp(0.0, 1.0);
    let cmd = if is_move {
        SoundboardCommand::MoveLoop {
            id: b.id.trim().to_string(),
            surface_id: b.surface_id.trim().to_string(),
            uv,
            depth: d,
        }
    } else {
        SoundboardCommand::PlaceLoop {
            clip_id: b.clip_id.trim().to_string(),
            surface_id: b.surface_id.trim().to_string(),
            uv,
            depth: d,
        }
    };
    (json_reply(200, r#"{"ok":true}"#.into()), Some(cmd))
}

fn parse_volume_loop(body: &str) -> (ParsedWebRequest, Option<SoundboardCommand>) {
    let b: VolumeLoopBody = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err_reply(400, &e.to_string()),
    };
    if b.id.trim().is_empty() || !b.volume.is_finite() {
        return err_reply(400, "id and finite volume are required");
    }
    (
        json_reply(200, r#"{"ok":true}"#.into()),
        Some(SoundboardCommand::SetLoopVolume {
            id: b.id.trim().to_string(),
            volume: b.volume.clamp(0.0, 1.0),
        }),
    )
}

fn parse_mute_loop(body: &str) -> (ParsedWebRequest, Option<SoundboardCommand>) {
    let b: MuteLoopBody = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err_reply(400, &e.to_string()),
    };
    if b.id.trim().is_empty() {
        return err_reply(400, "id is required");
    }
    (
        json_reply(200, r#"{"ok":true}"#.into()),
        Some(SoundboardCommand::SetLoopMuted {
            id: b.id.trim().to_string(),
            muted: b.muted,
        }),
    )
}

fn parse_play_sfx(body: &str) -> (ParsedWebRequest, Option<SoundboardCommand>) {
    let b: SfxBody = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(e) => return err_reply(400, &e.to_string()),
    };
    if b.clip_id.trim().is_empty() || b.surface_id.trim().is_empty() {
        return err_reply(400, "surface_id and clip_id are required");
    }
    let uv = match valid_uv(b.uv) {
        Ok(v) => v,
        Err(why) => return err_reply(400, why),
    };
    (
        json_reply(200, r#"{"ok":true}"#.into()),
        Some(SoundboardCommand::PlaySfx {
            surface_id: b.surface_id.trim().to_string(),
            uv,
            clip_id: b.clip_id.trim().to_string(),
        }),
    )
}

// ---- Scoped NFC / Home-Screen Shortcuts -----------------------------------------------------

/// Non-secret shortcut metadata safe for general state views.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutPublicView {
    /// Stable shortcut id.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Short target kind slug.
    pub target_slug: String,
    /// Plain-English target description.
    pub target_label: String,
    /// Enabled flag.
    pub enabled: bool,
    /// Anti-bounce cooldown in milliseconds.
    pub rate_limit_ms: u64,
}

/// Authenticated builder view returned by `GET /api/shortcuts` for `Full`/`Room` roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutBuilderView {
    /// Stable shortcut id.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Mapped single room action.
    pub target: ShortcutTarget,
    /// Plain-English target description.
    pub target_label: String,
    /// Enabled flag.
    pub enabled: bool,
    /// Anti-bounce cooldown in milliseconds.
    pub rate_limit_ms: u64,
    /// Scoped secret token for this shortcut only.
    pub secret_token: String,
    /// Relative webhook endpoint (`POST /api/shortcut/<id>`).
    pub webhook_url: String,
    /// Relative NFC NDEF / deep link (`/go/<id>?k=<secret>`).
    pub nfc_url: String,
    /// Relative Pin-to-Home-Screen helper page (`/api/shortcut/<id>/pin?k=<secret>`).
    pub pin_url: String,
}

/// Builds a redacted [`ShortcutPublicView`] (never exposes `secret_token`).
#[must_use]
pub fn public_shortcut_view(sc: &RoomShortcut) -> ShortcutPublicView {
    ShortcutPublicView {
        id: sc.id.clone(),
        label: sc.label.clone(),
        target_slug: sc.target.slug().to_string(),
        target_label: sc.target.describe(),
        enabled: sc.enabled,
        rate_limit_ms: sc.rate_limit_ms,
    }
}

/// Builds an authenticated [`ShortcutBuilderView`] with scoped preview URLs.
#[must_use]
pub fn builder_shortcut_view(sc: &RoomShortcut) -> ShortcutBuilderView {
    ShortcutBuilderView {
        id: sc.id.clone(),
        label: sc.label.clone(),
        target: sc.target.clone(),
        target_label: sc.target.describe(),
        enabled: sc.enabled,
        rate_limit_ms: sc.rate_limit_ms,
        secret_token: sc.secret_token.clone(),
        webhook_url: format!("/api/shortcut/{}", sc.id),
        nfc_url: format!("/go/{}?k={}", sc.id, sc.secret_token),
        pin_url: format!("/api/shortcut/{}/pin?k={}", sc.id, sc.secret_token),
    }
}

/// Shortcut command emitted by public trigger routes or authenticated builder routes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutRouteAction {
    /// Execute a verified, scoped shortcut trigger (`/go/<id>?k=<secret>` or `POST /api/shortcut/<id>`).
    Trigger {
        /// Shortcut id.
        id: String,
        /// Verified secret token.
        secret: String,
    },
    /// Create a new shortcut.
    Create {
        /// Human label.
        label: String,
        /// Target action.
        target: ShortcutTarget,
        /// Optional cooldown override in ms.
        rate_limit_ms: Option<u64>,
    },
    /// Revoke/disable a shortcut.
    Revoke {
        /// Shortcut id.
        id: String,
    },
    /// Regenerate a shortcut's secret key.
    Regenerate {
        /// Shortcut id.
        id: String,
    },
    /// Delete a shortcut.
    Delete {
        /// Shortcut id.
        id: String,
    },
}

/// Extracts a shortcut secret from `?k=`, `?secret=`, `X-Shortcut-Secret`, `Authorization: Bearer`,
/// or JSON `{"k":...}` / `{"secret":...}`.
#[must_use]
pub fn extract_shortcut_secret(
    headers: &[(String, String)],
    url: &str,
    body: &str,
) -> Option<String> {
    if let Some(k) = query_value(url, "k").or_else(|| query_value(url, "secret")) {
        let t = k.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    for (name, val) in headers {
        if name.eq_ignore_ascii_case("X-Shortcut-Secret") && !val.trim().is_empty() {
            return Some(val.trim().to_string());
        }
        if name.eq_ignore_ascii_case("Authorization") {
            let trimmed = val.trim();
            if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
                let tok = trimmed[7..].trim();
                if !tok.is_empty() {
                    return Some(tok.to_string());
                }
            }
        }
    }
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("k")
                .or_else(|| v.get("secret"))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
}

fn html_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn confirmation_html(sc: &RoomShortcut, pin_mode: bool) -> String {
    let title = html_escape(&sc.label);
    let action = html_escape(&sc.target.describe());
    let id_esc = html_escape(&sc.id);
    let key_esc = html_escape(&sc.secret_token);
    let heading = if pin_mode {
        "Pin to Home Screen"
    } else {
        "Shortcut triggered"
    };
    let note = if pin_mode {
        "Use your browser's Share -> Add to Home Screen menu to pin this one-tap shortcut."
    } else {
        "Done -- this scoped tag only triggers this room action."
    };
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"apple-mobile-web-app-capable\" content=\"yes\">\n\
         <meta name=\"apple-mobile-web-app-status-bar-style\" content=\"black-translucent\">\n\
         <meta name=\"apple-mobile-web-app-title\" content=\"{title}\">\n\
         <link rel=\"icon\" href=\"/icon.svg\" type=\"image/svg+xml\">\n\
         <link rel=\"apple-touch-icon\" href=\"/icon.svg\">\n\
         <link rel=\"manifest\" href=\"/api/shortcut/{id_esc}/manifest.webmanifest?k={key_esc}\">\n\
         <link rel=\"stylesheet\" href=\"/remote.css\">\n\
         <title>{title} -- lumap shortcut</title>\n</head>\n<body>\n\
         <main class=\"card\">\n<h1>{heading}</h1>\n<p>{title}</p>\n\
         <p class=\"muted\">{action}</p>\n<p class=\"empty\">{note}</p>\n\
         </main>\n</body>\n</html>\n"
    )
}

fn shortcut_manifest_json(sc: &RoomShortcut) -> String {
    serde_json::json!({
        "name": format!("{} -- lumap", sc.label),
        "short_name": sc.label,
        "start_url": format!("/go/{}?k={}", sc.id, sc.secret_token),
        "scope": format!("/go/{}", sc.id),
        "display": "standalone",
        "background_color": "#080a09",
        "theme_color": "#080a09",
        "icons": [{ "src": "/icon.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "any" }]
    })
    .to_string()
}

/// Handles public scoped shortcut endpoints (`GET /go/<id>?k=...`, `POST /api/shortcut/<id>`,
/// `GET /api/shortcut/<id>/pin?k=...`, and `GET /api/shortcut/<id>/manifest.webmanifest?k=...`).
///
/// Scoped shortcut keys never verify against [`RemoteAuth`] and never issue master/role cookies.
#[must_use]
pub fn handle_shortcut_public_route(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &str,
    shortcuts: &[RoomShortcut],
) -> (ParsedWebRequest, Option<ShortcutRouteAction>) {
    let path = url.split('?').next().unwrap_or("");
    let Some((id, kind)) = classify_shortcut_path(path) else {
        return (json_reply(404, r#"{"error":"not found"}"#.into()), None);
    };
    if id.is_empty() || id.contains('/') {
        return (
            json_reply(400, r#"{"error":"invalid shortcut id"}"#.into()),
            None,
        );
    }
    let Some(sc) = shortcuts.iter().find(|s| s.id == id) else {
        return shortcut_auth_error(
            404,
            kind,
            r#"{"error":"shortcut not found"}"#,
            "Shortcut not found.",
        );
    };
    let secret = extract_shortcut_secret(headers, url, body).unwrap_or_default();
    if !verify_shortcut_secret(sc, &secret) {
        return shortcut_auth_error(
            403,
            kind,
            r#"{"error":"invalid or revoked shortcut key"}"#,
            "This shortcut key is invalid or revoked.",
        );
    }
    dispatch_verified_shortcut(method, kind, sc, secret)
}

fn classify_shortcut_path(path: &str) -> Option<(&str, &'static str)> {
    if let Some(rest) = path.strip_prefix("/go/") {
        return Some((rest.trim(), "go"));
    }
    let rest = path.strip_prefix("/api/shortcut/")?;
    if let Some(id) = rest.strip_suffix("/pin") {
        Some((id.trim(), "pin"))
    } else if let Some(id) = rest.strip_suffix("/manifest.webmanifest") {
        Some((id.trim(), "manifest"))
    } else {
        Some((rest.trim(), "post"))
    }
}

fn shortcut_auth_error(
    status: u16,
    kind: &str,
    json_err: &str,
    html_msg: &str,
) -> (ParsedWebRequest, Option<ShortcutRouteAction>) {
    if kind == "post" {
        return (json_reply(status, json_err.into()), None);
    }
    (
        ParsedWebRequest {
            status,
            mime: "text/html; charset=utf-8",
            body: format!(
                "<!doctype html><html lang=\"en\"><body><p>{}</p></body></html>",
                html_escape(html_msg)
            ),
            commands: Vec::new(),
        },
        None,
    )
}

fn dispatch_verified_shortcut(
    method: &str,
    kind: &str,
    sc: &RoomShortcut,
    secret: String,
) -> (ParsedWebRequest, Option<ShortcutRouteAction>) {
    match (method, kind) {
        ("GET", "go") => (
            ParsedWebRequest {
                status: 200,
                mime: "text/html; charset=utf-8",
                body: confirmation_html(sc, false),
                commands: Vec::new(),
            },
            Some(ShortcutRouteAction::Trigger {
                id: sc.id.clone(),
                secret,
            }),
        ),
        ("GET", "pin") => (
            ParsedWebRequest {
                status: 200,
                mime: "text/html; charset=utf-8",
                body: confirmation_html(sc, true),
                commands: Vec::new(),
            },
            None,
        ),
        ("GET", "manifest") => (
            ParsedWebRequest {
                status: 200,
                mime: "application/manifest+json",
                body: shortcut_manifest_json(sc),
                commands: Vec::new(),
            },
            None,
        ),
        ("POST", "post") => (
            json_reply(
                200,
                serde_json::json!({
                    "ok": true,
                    "id": sc.id,
                    "label": sc.label,
                    "target": sc.target.describe(),
                })
                .to_string(),
            ),
            Some(ShortcutRouteAction::Trigger {
                id: sc.id.clone(),
                secret,
            }),
        ),
        _ => (
            json_reply(405, r#"{"error":"method not allowed"}"#.into()),
            None,
        ),
    }
}

#[derive(Debug, Deserialize)]
struct CreateShortcutBody {
    label: String,
    target: ShortcutTarget,
    #[serde(default = "default_rl")]
    rate_limit_ms: Option<u64>,
}

#[allow(clippy::unnecessary_wraps)] // Serde default requires Option<u64> to match field type
fn default_rl() -> Option<u64> {
    Some(DEFAULT_SHORTCUT_RATE_LIMIT_MS)
}

/// Handles authenticated Room Shortcut builder routes (`/api/shortcuts*`) for `Full` and `Room`.
#[must_use]
pub fn handle_shortcut_manage_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    shortcuts: &[RoomShortcut],
) -> (ParsedWebRequest, Option<ShortcutRouteAction>) {
    if !role.runs_the_room() {
        return (json_reply(403, FORBIDDEN.into()), None);
    }
    match (method, path) {
        ("GET", "/api/shortcuts") => {
            let views: Vec<ShortcutBuilderView> =
                shortcuts.iter().map(builder_shortcut_view).collect();
            (
                json_reply(
                    200,
                    serde_json::to_string(&views).unwrap_or_else(|_| "[]".into()),
                ),
                None,
            )
        }
        ("POST", "/api/shortcuts") => match serde_json::from_str::<CreateShortcutBody>(body) {
            Ok(b) if b.target.is_valid() => (
                json_reply(200, r#"{"ok":true}"#.into()),
                Some(ShortcutRouteAction::Create {
                    label: b.label.trim().to_string(),
                    target: b.target.sanitised(),
                    rate_limit_ms: b.rate_limit_ms,
                }),
            ),
            Ok(_) => (
                json_reply(400, r#"{"error":"invalid shortcut target"}"#.into()),
                None,
            ),
            Err(e) => (
                json_reply(400, format!("{{\"error\":{:?}}}", e.to_string())),
                None,
            ),
        },
        ("POST", "/api/shortcuts/revoke") => {
            parse_shortcut_id(body, |id| ShortcutRouteAction::Revoke { id })
        }
        ("POST", "/api/shortcuts/regenerate") => {
            parse_shortcut_id(body, |id| ShortcutRouteAction::Regenerate { id })
        }
        ("POST", "/api/shortcuts/delete") => {
            parse_shortcut_id(body, |id| ShortcutRouteAction::Delete { id })
        }
        _ => (
            json_reply(404, r#"{"error":"unknown shortcut route"}"#.into()),
            None,
        ),
    }
}

fn parse_shortcut_id(
    body: &str,
    make: impl FnOnce(String) -> ShortcutRouteAction,
) -> (ParsedWebRequest, Option<ShortcutRouteAction>) {
    match serde_json::from_str::<IdBody>(body) {
        Ok(b) if !b.id.trim().is_empty() => (
            json_reply(200, r#"{"ok":true}"#.into()),
            Some(make(b.id.trim().to_string())),
        ),
        Ok(_) => (
            json_reply(400, r#"{"error":"id is required"}"#.into()),
            None,
        ),
        Err(e) => (
            json_reply(400, format!("{{\"error\":{:?}}}", e.to_string())),
            None,
        ),
    }
}

/// Checks whether a shortcut secret token can ever impersonate any [`RemoteRole`] in [`RemoteAuth`].
#[must_use]
pub fn shortcut_never_grants_remote_role(auth: &RemoteAuth, shortcut: &RoomShortcut) -> bool {
    auth.role_of_token(&shortcut.secret_token).is_none()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn speaker_capability_payload_matches_hardware_honestly() {
        let mono = speaker_capability_from_setup(Some(&SpeakerSetup::from_topology(
            SpeakerTopology::Mono,
        )));
        assert_eq!(mono.speaker_layout, "mono");
        assert_eq!(mono.banner, BANNER_MONO);

        let stereo = speaker_capability_from_setup(Some(&SpeakerSetup::from_topology(
            SpeakerTopology::Stereo,
        )));
        assert_eq!(stereo.speaker_layout, "stereo");
        assert_eq!(stereo.banner, BANNER_STEREO);

        let surround = speaker_capability_from_setup(Some(&SpeakerSetup::from_topology(
            SpeakerTopology::Surround71,
        )));
        assert_eq!(surround.speaker_layout, "surround");
        assert_eq!(surround.channel_count, 8);
        assert_eq!(surround.banner, BANNER_SURROUND);
    }

    #[test]
    fn soundboard_routes_enforce_roles_and_finite_coords() {
        let st = RemoteSoundboardState::default();
        let (guest, act) = handle_soundboard_route(
            RemoteRole::Guest,
            "POST",
            "/api/soundboard/sfx",
            r#"{"surface_id":"wall","clip_id":"bell","uv":[0.2,0.8]}"#,
            &st,
        );
        assert_eq!(guest.status, 403);
        assert!(act.is_none());

        let (ok, act) = handle_soundboard_route(
            RemoteRole::Room,
            "POST",
            "/api/soundboard/sfx",
            r#"{"surface_id":"wall","clip_id":"bell","uv":[0.2,0.8]}"#,
            &st,
        );
        assert_eq!(ok.status, 200);
        assert_eq!(
            act,
            Some(SoundboardCommand::PlaySfx {
                surface_id: "wall".into(),
                uv: [0.2, 0.8],
                clip_id: "bell".into(),
            })
        );
    }

    #[test]
    fn shortcut_token_is_scoped_rejects_bad_or_revoked_and_cannot_escalate_to_api_cue_go() {
        let auth = RemoteAuth::new();
        let sc = RoomShortcut {
            id: "bedtime".into(),
            label: "Bedtime".into(),
            secret_token: "nfc-secret-xyz".into(),
            target: ShortcutTarget::SetWindDown(true),
            enabled: true,
            rate_limit_ms: 1500,
        };
        assert!(shortcut_never_grants_remote_role(&auth, &sc));
        // Escalation attempt: NFC secret presented to RemoteAuth /api/cue/go yields None (HTTP 401).
        let hdrs = vec![
            (
                "Authorization".to_string(),
                format!("Bearer {}", sc.secret_token),
            ),
            ("X-Lumap-Token".to_string(), sc.secret_token.clone()),
        ];
        assert_eq!(
            auth.role_for(&hdrs, "/api/cue/go"),
            None,
            "NFC sticker secret must never grant /api/cue/go or master access"
        );

        let shortcuts = vec![sc.clone()];
        // Wrong secret rejected.
        let (bad, act) =
            handle_shortcut_public_route("GET", "/go/bedtime?k=wrong", &[], "", &shortcuts);
        assert_eq!(bad.status, 403);
        assert!(act.is_none());

        // Valid /go/<id>?k=<secret> returns lightweight HTML without inline JS/CSS and emits Trigger.
        let (good, act) = handle_shortcut_public_route(
            "GET",
            "/go/bedtime?k=nfc-secret-xyz",
            &[],
            "",
            &shortcuts,
        );
        assert_eq!(good.status, 200);
        assert!(!good.body.contains("<script"));
        assert!(!good.body.contains("<style"));
        assert_eq!(
            act,
            Some(ShortcutRouteAction::Trigger {
                id: "bedtime".into(),
                secret: "nfc-secret-xyz".into(),
            })
        );

        // Revoked shortcut is rejected.
        let mut revoked = sc;
        revoked.enabled = false;
        let (rev_resp, rev_act) = handle_shortcut_public_route(
            "POST",
            "/api/shortcut/bedtime",
            &[("X-Shortcut-Secret".into(), "nfc-secret-xyz".into())],
            "",
            &[revoked],
        );
        assert_eq!(rev_resp.status, 403);
        assert!(rev_act.is_none());
    }
}
