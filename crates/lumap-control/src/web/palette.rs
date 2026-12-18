//! Pure HTTP parser, `#rrggbb` validator, and role guard for `POST /api/room/palette`.
//!
//! Accepts only compact JSON with three `#rrggbb` colours (`primary`, `accent`, `shadow`) and
//! target flags (`apply_lamp`, `apply_edge`, `apply_ambient`), rejecting raw image uploads and
//! restricting access to [`RemoteRole::Full`] and [`RemoteRole::Room`].

use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::FORBIDDEN;
use serde::{Deserialize, Serialize};

/// Hard byte ceiling on `POST /api/room/palette` so raw camera frames are never uploaded over LAN.
pub const MAX_PALETTE_JSON_BYTES: usize = 2048;

/// Role guard for the phone camera palette sampler (`Full` and `Room` only; `Guest`, `Show`,
/// and `Game` are refused).
#[must_use]
pub const fn role_may_apply_palette(role: RemoteRole) -> bool {
    matches!(role, RemoteRole::Full | RemoteRole::Room)
}

const fn default_true() -> bool {
    true
}

/// Typed JSON request body accepted by `POST /api/room/palette`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteApplyRequest {
    /// Hex colour (`#rrggbb`) assigned to Room Lamp (or primary swatch before swap).
    pub primary: String,
    /// Hex colour (`#rrggbb`) assigned to Room Edge glow.
    pub accent: String,
    /// Hex colour (`#rrggbb`) assigned to Ambient accent tint.
    pub shadow: String,
    /// Whether to update the Room Lamp colour.
    #[serde(default = "default_true")]
    pub apply_lamp: bool,
    /// Whether to update lit Room Edge glow sources.
    #[serde(default = "default_true")]
    pub apply_edge: bool,
    /// Whether to update Ambient accent tint and record the borrowed swatch.
    #[serde(default = "default_true")]
    pub apply_ambient: bool,
}

/// Validated 3-colour palette ready for [`lumap_session::state::Editor::apply_room_palette`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedPalette {
    /// Normalised lowercase `#rrggbb` primary colour.
    pub primary: String,
    /// Normalised lowercase `#rrggbb` accent colour.
    pub accent: String,
    /// Normalised lowercase `#rrggbb` shadow colour.
    pub shadow: String,
    /// Decoded RGB (`0..=255`) for `primary`.
    pub primary_rgb: [u8; 3],
    /// Decoded RGB (`0..=255`) for `accent`.
    pub accent_rgb: [u8; 3],
    /// Decoded RGB (`0..=255`) for `shadow`.
    pub shadow_rgb: [u8; 3],
    /// Apply to Room Lamp.
    pub apply_lamp: bool,
    /// Apply to Room Edge glow.
    pub apply_edge: bool,
    /// Apply to Ambient accent tint.
    pub apply_ambient: bool,
}

/// Parses a strict `#rrggbb` colour string into `[r, g, b]` bytes.
pub fn parse_hex_rgb(raw: &str) -> Result<[u8; 3], String> {
    let trimmed = raw.trim();
    let Some(hex) = trimmed.strip_prefix('#') else {
        return Err(format!("Colour {trimmed:?} must start with #rrggbb."));
    };
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "Colour {trimmed:?} must be 6 hex digits (#rrggbb)."
        ));
    }
    let r = u8::from_str_radix(&hex[0..2], 16)
        .map_err(|_| format!("Invalid red channel in {trimmed:?}."))?;
    let g = u8::from_str_radix(&hex[2..4], 16)
        .map_err(|_| format!("Invalid green channel in {trimmed:?}."))?;
    let b = u8::from_str_radix(&hex[4..6], 16)
        .map_err(|_| format!("Invalid blue channel in {trimmed:?}."))?;
    Ok([r, g, b])
}

/// Formats `[r, g, b]` bytes as lowercase `#rrggbb`.
#[must_use]
pub fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Validates a [`PaletteApplyRequest`] into a [`ValidatedPalette`].
pub fn validate_palette_request(req: &PaletteApplyRequest) -> Result<ValidatedPalette, String> {
    let primary_rgb = parse_hex_rgb(&req.primary)?;
    let accent_rgb = parse_hex_rgb(&req.accent)?;
    let shadow_rgb = parse_hex_rgb(&req.shadow)?;
    if !req.apply_lamp && !req.apply_edge && !req.apply_ambient {
        return Err("Select at least one room target to apply.".to_string());
    }
    Ok(ValidatedPalette {
        primary: format_hex_rgb(primary_rgb),
        accent: format_hex_rgb(accent_rgb),
        shadow: format_hex_rgb(shadow_rgb),
        primary_rgb,
        accent_rgb,
        shadow_rgb,
        apply_lamp: req.apply_lamp,
        apply_edge: req.apply_edge,
        apply_ambient: req.apply_ambient,
    })
}

/// Handles `POST /api/room/palette`, returning an HTTP response and optional [`ValidatedPalette`].
#[must_use]
pub fn handle_palette_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
) -> (ParsedWebRequest, Option<ValidatedPalette>) {
    let reply = |status: u16, json_body: String| ParsedWebRequest {
        status,
        mime: "application/json",
        body: json_body,
        commands: Vec::new(),
    };
    if path != "/api/room/palette" {
        return (
            reply(404, r#"{"error":"unknown palette route"}"#.into()),
            None,
        );
    }
    if method != "POST" {
        return (
            reply(405, r#"{"error":"use POST for /api/room/palette"}"#.into()),
            None,
        );
    }
    if !role_may_apply_palette(role) {
        return (reply(403, FORBIDDEN.into()), None);
    }
    if body.len() > MAX_PALETTE_JSON_BYTES {
        return (
            reply(
                413,
                r#"{"error":"palette payload must be compact JSON colours only"}"#.into(),
            ),
            None,
        );
    }
    let req: PaletteApplyRequest = match serde_json::from_str(body) {
        Ok(parsed) => parsed,
        Err(err) => {
            return (
                reply(400, format!("{{\"error\":{:?}}}", err.to_string())),
                None,
            );
        }
    };
    match validate_palette_request(&req) {
        Ok(validated) => {
            let ok_json = serde_json::json!({
                "ok": true,
                "primary": validated.primary,
                "accent": validated.accent,
                "shadow": validated.shadow,
                "apply_lamp": validated.apply_lamp,
                "apply_edge": validated.apply_edge,
                "apply_ambient": validated.apply_ambient,
            })
            .to_string();
            (reply(200, ok_json), Some(validated))
        }
        Err(msg) => (reply(400, format!("{{\"error\":{msg:?}}}")), None),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn palette_route_restricts_roles_and_validates_hex_payloads() {
        let valid_body = r##"{
            "primary": "#E8A020",
            "accent": "#22b8cf",
            "shadow": "#1a2238",
            "apply_lamp": true,
            "apply_edge": true,
            "apply_ambient": true
        }"##;

        for allowed in [RemoteRole::Full, RemoteRole::Room] {
            let (res, parsed) =
                handle_palette_route(allowed, "POST", "/api/room/palette", valid_body);
            assert_eq!(res.status, 200);
            let p = parsed.unwrap();
            assert_eq!(p.primary, "#e8a020");
            assert_eq!(p.primary_rgb, [232, 160, 32]);
            assert_eq!(p.accent_rgb, [34, 184, 207]);
            assert_eq!(p.shadow_rgb, [26, 34, 56]);
        }

        for denied in [RemoteRole::Guest, RemoteRole::Show, RemoteRole::Game] {
            let (res, parsed) =
                handle_palette_route(denied, "POST", "/api/room/palette", valid_body);
            assert_eq!(res.status, 403);
            assert!(parsed.is_none());
        }
    }

    #[test]
    fn palette_route_rejects_bad_hex_and_oversized_payloads() {
        let bad_hex = r##"{"primary":"red","accent":"#22b8cf","shadow":"#1a2238"}"##;
        let (res, parsed) =
            handle_palette_route(RemoteRole::Full, "POST", "/api/room/palette", bad_hex);
        assert_eq!(res.status, 400);
        assert!(parsed.is_none());

        let short_hex = r##"{"primary":"#fff","accent":"#22b8cf","shadow":"#1a2238"}"##;
        let (res, _) =
            handle_palette_route(RemoteRole::Full, "POST", "/api/room/palette", short_hex);
        assert_eq!(res.status, 400);

        let no_targets = r##"{"primary":"#ffaa00","accent":"#22b8cf","shadow":"#1a2238","apply_lamp":false,"apply_edge":false,"apply_ambient":false}"##;
        let (res, _) =
            handle_palette_route(RemoteRole::Room, "POST", "/api/room/palette", no_targets);
        assert_eq!(res.status, 400);

        let huge = "x".repeat(MAX_PALETTE_JSON_BYTES + 10);
        let (res, _) = handle_palette_route(RemoteRole::Full, "POST", "/api/room/palette", &huge);
        assert_eq!(res.status, 413);
    }
}
