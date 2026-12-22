//! HTTP route handlers and strict role/toggle gates for Screen Cover/Uncover, Phone Trackpad,
//! Couch Keyboard (including OS voice dictation), and 1-Tap Clipboard Drop.
//!
//! Coordinator hook for `crates/lumap-control/src/web/`:
//! 1. In `mod.rs`: add `pub mod trackpad_keyboard;`
//! 2. In `assets.rs`: add `pub const PAGE_TRACKPAD_JS: &str = include_str!("../../assets/remote-trackpad.js");`
//!    and serve `"/remote-trackpad.js"` in `static_asset`.
//! 3. In `roles.rs`: permit `RemoteCommand::ScreenCover` for all roles when `cover == true` and
//!    `Full` only when `cover == false`; permit `Trackpad` for `Full` only; permit `Keyboard` /
//!    `Clipboard` for `Full` / `Room`.
//! 4. In `routes.rs`: delegate `/api/screens/cover`, `/api/screens/remote-preview`,
//!    `/api/trackpad`, `/api/keyboard`, and `/api/clipboard` to
//!    `trackpad_keyboard::parse_trackpad_keyboard_route`.

use super::roles::RemoteRole;
use lumap_core::companion::rights::{may_say_yes, CompanionAsker, YES_IS_THE_OWNERS};
use lumap_core::companion::turn::says_yes;
use lumap_core::couch_input::{
    CouchKeyName, KeyRateLimiter, KeyboardTarget, KeystrokeBatch, SanitizedKeyInput, TrackpadPacket,
};
use lumap_core::params::ParamValue;
use lumap_core::screens_privacy::{CoverActor, UncoverActor};
use serde::{Deserialize, Serialize};

/// Plain-English top-bar notice shown on the computer while phone pointer control is enabled.
pub const PHONE_POINTER_ACTIVE_BANNER: &str = "A phone can move the pointer";

/// Plain-English error when a non-Full role attempts to uncover a screen.
pub const ERR_UNCOVER_ROLE: &str = "Only the computer or the Full remote can uncover screens.";

/// Plain-English error when a non-Full role attempts to use the OS trackpad.
pub const ERR_TRACKPAD_ROLE: &str = "Only the Full remote can move the computer's pointer.";

/// Plain-English error when `Let phones move the pointer` is switched off.
pub const ERR_TRACKPAD_DISABLED: &str =
    "Turn on \"Let phones move the pointer\" on the computer first.";

/// Plain-English error when an unauthorized role sends Couch Keyboard / Clipboard requests.
pub const ERR_KEYBOARD_ROLE: &str = "This link is not allowed to type or send clipboard text.";

/// Plain-English error when `Allow remote keyboard` is switched off for OS injection.
pub const ERR_KEYBOARD_DISABLED: &str = "Turn on \"Allow remote keyboard\" on the computer first.";

/// Plain-English error when OS keyboard injection is attempted during blackout.
pub const ERR_KEYBOARD_BLACKOUT: &str = "Cannot type on the computer during blackout.";

/// What a link that may be a program is told when it types "yes" to the companion.
pub const ERR_YES_FROM_A_LINK: &str = "Nothing was approved: this link may be a program, and a \
     program cannot say yes for a person. Say yes on the computer, aloud, or on a phone lumap \
     knows by name as the owner's: open a Full remote invitation on it, or type a Full remote \
     PIN under This phone.";

/// Why the yes of `asker`, who may not say yes, approved nothing.
#[must_use]
pub const fn why_its_yes_is_none(asker: CompanionAsker) -> &'static str {
    match asker {
        CompanionAsker::RoomPhone => YES_IS_THE_OWNERS,
        _ => ERR_YES_FROM_A_LINK,
    }
}

/// Transient runtime toggles gating OS pointer & keyboard control from phones.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CouchAccessPolicy {
    /// "Let phones move the pointer": off at startup, resets when lumap closes.
    pub allow_phone_pointer: bool,
    /// "Allow remote keyboard": opt-in toggle required for OS `SendInput` typing (`Full`/`Room`).
    pub allow_remote_keyboard: bool,
    /// Current show blackout state (blocks OS synthetic keyboard injection).
    pub blackout: bool,
}

impl CouchAccessPolicy {
    /// Top-bar banner shown at the computer when phone pointer movement is allowed.
    #[must_use]
    pub const fn top_bar_pointer_notice(&self) -> Option<&'static str> {
        if self.allow_phone_pointer {
            Some(PHONE_POINTER_ACTIVE_BANNER)
        } else {
            None
        }
    }
}

/// Decoded body for `POST /api/screens/cover`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ScreenCoverBody {
    /// `true` to cover, `false` to uncover.
    pub cover: bool,
    /// Optional single screen source id; when `None`, applies to all screens.
    pub screen_id: Option<String>,
}

/// Decoded body for `POST /api/screens/remote-preview`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteScreenPreviewBody {
    /// Whether the Full remote may view uncovered screens in its mini-wall.
    pub enabled: bool,
}

/// Decoded body for `POST /api/keyboard` and `POST /api/clipboard`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct KeyboardRouteBody {
    /// Batched UTF-8 text or clipboard text.
    pub text: Option<String>,
    /// Optional special key pill name (`enter`, `backspace`, `tab`, `esc`, `space`, arrows).
    pub special_key: Option<String>,
    /// Target kind (`active_window`, `cast_url`, `memory_pin`, `message_board`, `companion`).
    pub target_kind: Option<String>,
    /// Optional surface id for `cast_url` or `memory_pin`.
    pub surface_id: Option<String>,
    /// Optional source id for `message_board`.
    pub source_id: Option<String>,
}

/// Validated command emitted by [`parse_trackpad_keyboard_route`].
#[derive(Debug, Clone, PartialEq)]
pub enum TrackpadKeyboardCommand {
    /// Cover (`true`) or uncover (`false`) all screens or a specific screen id.
    ScreenCover {
        /// `true` to cover, `false` to uncover.
        cover: bool,
        /// Optional specific screen id (`None` = all screens).
        screen_id: Option<String>,
        /// Origin role for cover/uncover auditing.
        role: RemoteRole,
    },
    /// Toggle Full-remote screen preview visibility (`off` by default).
    SetRemoteScreenPreview(bool),
    /// Coalesced 60 Hz OS pointer trackpad gesture packet (`Full` + `allow_phone_pointer`).
    Trackpad(TrackpadPacket),
    /// Validated Couch Keyboard or 1-Tap Clipboard Drop payload.
    Keyboard {
        /// Sanitized text, optional special key, target, and detected URL.
        input: SanitizedKeyInput,
        /// `true` when sent via `/api/clipboard`.
        is_clipboard: bool,
    },
}

impl TrackpadKeyboardCommand {
    /// The words typed or pasted to the companion, when that is where they go. Who sent them
    /// then matters (a "yes" approves what the companion asked), so
    /// [`RemoteRole::asked`] names them.
    #[must_use]
    pub fn text_for_the_companion(&self) -> Option<&str> {
        match self {
            Self::Keyboard { input, .. } if input.target == KeyboardTarget::CompanionOneBox => {
                Some(&input.text)
            }
            _ => None,
        }
    }

    /// Why `role`, from a remembered phone or not, may not send this: it is a "yes" to the
    /// companion, and the sender may be a program or is a friend's phone. The session refuses
    /// it too.
    #[must_use]
    pub(super) fn why_not_this_yes(
        &self,
        role: RemoteRole,
        remembered_phone: bool,
    ) -> Option<&'static str> {
        let asker = role.companion_asker_for(remembered_phone);
        let a_yes = self.text_for_the_companion().is_some_and(says_yes);
        (a_yes && !may_say_yes(asker)).then(|| why_its_yes_is_none(asker))
    }
}

/// Parsed HTTP reply and optional validated command for Batch 7 routes.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackpadRouteResult {
    /// HTTP status code (`200`, `400`, `403`, `409`, `429`).
    pub status: u16,
    /// JSON response body.
    pub body: String,
    /// Validated command when `status == 200`.
    pub command: Option<TrackpadKeyboardCommand>,
}

/// Maps a [`RemoteRole`] to [`CoverActor`] when covering screens.
#[must_use]
pub const fn cover_actor_for_role(role: RemoteRole) -> CoverActor {
    match role {
        RemoteRole::Full => CoverActor::RemoteFull,
        RemoteRole::Show => CoverActor::RemoteShow,
        RemoteRole::Room => CoverActor::RemoteRoom,
        RemoteRole::Guest => CoverActor::RemoteGuest,
        RemoteRole::Game => CoverActor::RemoteGame,
    }
}

/// Maps a [`RemoteRole`] to [`UncoverActor`] when attempting to uncover screens.
#[must_use]
pub const fn uncover_actor_for_role(role: RemoteRole) -> UncoverActor {
    match role {
        RemoteRole::Full => UncoverActor::RemoteFull,
        RemoteRole::Show => UncoverActor::RemoteShow,
        RemoteRole::Room => UncoverActor::RemoteRoom,
        RemoteRole::Guest => UncoverActor::RemoteGuest,
        RemoteRole::Game => UncoverActor::RemoteGame,
    }
}

/// Authorizes covering (any phone role) or uncovering (`Full` role only).
pub const fn authorize_screen_cover(role: RemoteRole, cover: bool) -> Result<(), &'static str> {
    if cover || matches!(role, RemoteRole::Full) {
        Ok(())
    } else {
        Err(ERR_UNCOVER_ROLE)
    }
}

/// Authorizes OS trackpad pointer control (`Full` role AND `allow_phone_pointer` only).
pub const fn authorize_trackpad(
    role: RemoteRole,
    policy: &CouchAccessPolicy,
) -> Result<(), &'static str> {
    if !matches!(role, RemoteRole::Full) {
        return Err(ERR_TRACKPAD_ROLE);
    }
    if !policy.allow_phone_pointer {
        return Err(ERR_TRACKPAD_DISABLED);
    }
    Ok(())
}

/// Authorizes Couch Keyboard or Clipboard Drop (`Full`/`Room` only; OS injection requires opt-in and non-blackout).
pub const fn authorize_keyboard_or_clipboard(
    role: RemoteRole,
    requires_os_injection: bool,
    policy: &CouchAccessPolicy,
) -> Result<(), (u16, &'static str)> {
    if !matches!(role, RemoteRole::Full | RemoteRole::Room) {
        return Err((403, ERR_KEYBOARD_ROLE));
    }
    if requires_os_injection {
        if !policy.allow_remote_keyboard {
            return Err((403, ERR_KEYBOARD_DISABLED));
        }
        if policy.blackout {
            return Err((409, ERR_KEYBOARD_BLACKOUT));
        }
    }
    Ok(())
}

/// Resolves a wire `target_kind` into a [`KeyboardTarget`].
#[must_use]
pub fn resolve_keyboard_target(body: &KeyboardRouteBody) -> KeyboardTarget {
    let kind = body
        .target_kind
        .as_deref()
        .map_or("active_window", str::trim)
        .to_ascii_lowercase();
    let surface_id = body
        .surface_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let source_id = body
        .source_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    match kind.as_str() {
        "cast_url" | "cast" => KeyboardTarget::CastUrl { surface_id },
        "memory_pin" | "pin" => KeyboardTarget::MemoryPin {
            surface_id: surface_id.unwrap_or_else(|| "wall".into()),
        },
        "message_board" | "board" => KeyboardTarget::MessageBoard { source_id },
        "companion" | "companion_one_box" => KeyboardTarget::CompanionOneBox,
        _ => KeyboardTarget::ActiveWindow,
    }
}

/// Parses an OSC `/screens/cover` value (`1`/`true` -> cover, `0`/`false` -> attempt uncover).
pub fn parse_osc_screens_cover(val: &ParamValue) -> Result<bool, String> {
    match val {
        ParamValue::Bool(b) => Ok(*b),
        ParamValue::Number(n) if n.is_finite() => Ok(*n >= 0.5),
        ParamValue::Text(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "cover" => Ok(true),
            "0" | "false" | "off" | "uncover" => Ok(false),
            _ => Err("Use 1 to cover screens.".into()),
        },
        ParamValue::Number(_) => Err("Use 1 to cover screens.".into()),
    }
}

pub(super) fn json_err(status: u16, msg: &str) -> TrackpadRouteResult {
    TrackpadRouteResult {
        status,
        body: serde_json::json!({ "error": msg }).to_string(),
        command: None,
    }
}

fn handle_keyboard_post(
    role: RemoteRole,
    body: &str,
    is_clipboard: bool,
    policy: &CouchAccessPolicy,
    limiter: &mut KeyRateLimiter,
    now_ms: u64,
) -> TrackpadRouteResult {
    let Ok(parsed) = serde_json::from_str::<KeyboardRouteBody>(body) else {
        return json_err(400, "Invalid keyboard JSON payload.");
    };
    let target = resolve_keyboard_target(&parsed);
    if let Err((status, msg)) =
        authorize_keyboard_or_clipboard(role, target.requires_os_injection(), policy)
    {
        return json_err(status, msg);
    }
    let special_key = match parsed.special_key.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match CouchKeyName::parse(raw) {
            Some(k) => Some(k),
            None => return json_err(400, "Unknown special key."),
        },
        _ => None,
    };
    let batch = KeystrokeBatch {
        text: parsed.text,
        special_key,
        target,
        is_clipboard,
    };
    let san = match batch.validate_and_sanitize() {
        Ok(s) => s,
        Err(e) => return json_err(400, &e),
    };
    if san.target.requires_os_injection() {
        let units = if is_clipboard {
            1
        } else {
            san.text.chars().count().clamp(1, 8)
        };
        if let Err(msg) = limiter.try_acquire(units, now_ms) {
            return json_err(429, &msg);
        }
    }
    let reply_json = serde_json::json!({
        "ok": true,
        "banner": san.target.banner_label(),
        "detected_url": san.detected_url,
        "requires_os_injection": san.target.requires_os_injection(),
    });
    TrackpadRouteResult {
        status: 200,
        body: reply_json.to_string(),
        command: Some(TrackpadKeyboardCommand::Keyboard {
            input: san,
            is_clipboard,
        }),
    }
}

/// Parses and authorizes Screen Cover, Trackpad, Couch Keyboard, and Clipboard Drop HTTP routes.
/// Returns `None` when `(method, path)` is not one of these routes.
pub fn parse_trackpad_keyboard_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    policy: &CouchAccessPolicy,
    limiter: &mut KeyRateLimiter,
    now_ms: u64,
) -> Option<TrackpadRouteResult> {
    if method != "POST" {
        return None;
    }
    match path {
        "/api/screens/cover" => {
            let Ok(req) = serde_json::from_str::<ScreenCoverBody>(body) else {
                return Some(json_err(400, "Invalid cover request."));
            };
            if let Err(msg) = authorize_screen_cover(role, req.cover) {
                return Some(json_err(403, msg));
            }
            let screen_id = req
                .screen_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            Some(TrackpadRouteResult {
                status: 200,
                body: serde_json::json!({ "ok": true, "cover": req.cover }).to_string(),
                command: Some(TrackpadKeyboardCommand::ScreenCover {
                    cover: req.cover,
                    screen_id,
                    role,
                }),
            })
        }
        "/api/screens/remote-preview" => {
            if role != RemoteRole::Full {
                return Some(json_err(
                    403,
                    "Only the Full remote can toggle screen previews.",
                ));
            }
            let Ok(req) = serde_json::from_str::<RemoteScreenPreviewBody>(body) else {
                return Some(json_err(400, "Invalid preview request."));
            };
            Some(TrackpadRouteResult {
                status: 200,
                body: serde_json::json!({ "ok": true, "enabled": req.enabled }).to_string(),
                command: Some(TrackpadKeyboardCommand::SetRemoteScreenPreview(req.enabled)),
            })
        }
        "/api/trackpad" => {
            if let Err(msg) = authorize_trackpad(role, policy) {
                return Some(json_err(403, msg));
            }
            let Ok(pkt) = serde_json::from_str::<TrackpadPacket>(body) else {
                return Some(json_err(400, "Invalid trackpad packet."));
            };
            if pkt.client_id.trim().is_empty() {
                return Some(json_err(400, "Missing trackpad client_id."));
            }
            Some(TrackpadRouteResult {
                status: 200,
                body: "{\"ok\":true}".into(),
                command: Some(TrackpadKeyboardCommand::Trackpad(pkt)),
            })
        }
        "/api/keyboard" => Some(handle_keyboard_post(
            role, body, false, policy, limiter, now_ms,
        )),
        "/api/clipboard" => Some(handle_keyboard_post(
            role, body, true, policy, limiter, now_ms,
        )),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn screen_cover_allows_every_role_but_only_full_can_uncover() {
        let mut lim = KeyRateLimiter::default();
        let pol = CouchAccessPolicy::default();
        for role in RemoteRole::ALL {
            let cover = parse_trackpad_keyboard_route(
                role,
                "POST",
                "/api/screens/cover",
                r#"{"cover":true}"#,
                &pol,
                &mut lim,
                1000,
            )
            .unwrap();
            assert_eq!(cover.status, 200, "{role:?} must cover");

            let uncover = parse_trackpad_keyboard_route(
                role,
                "POST",
                "/api/screens/cover",
                r#"{"cover":false}"#,
                &pol,
                &mut lim,
                1001,
            )
            .unwrap();
            if role == RemoteRole::Full {
                assert_eq!(uncover.status, 200);
            } else {
                assert_eq!(uncover.status, 403, "{role:?} must not uncover");
            }
        }
    }

    #[test]
    fn trackpad_requires_full_role_and_computer_toggle() {
        let mut lim = KeyRateLimiter::default();
        let mut pol = CouchAccessPolicy::default();
        let pkt = r#"{"client_id":"p1","seq":1,"dx":4,"dy":-2}"#;

        // Off at startup even for Full.
        let r_off = parse_trackpad_keyboard_route(
            RemoteRole::Full,
            "POST",
            "/api/trackpad",
            pkt,
            &pol,
            &mut lim,
            1000,
        )
        .unwrap();
        assert_eq!(r_off.status, 403);

        // Switched on at computer: Full works, Room/Show/Guest/Game blocked.
        pol.allow_phone_pointer = true;
        assert_eq!(
            pol.top_bar_pointer_notice(),
            Some("A phone can move the pointer")
        );
        for role in RemoteRole::ALL {
            let res = parse_trackpad_keyboard_route(
                role,
                "POST",
                "/api/trackpad",
                pkt,
                &pol,
                &mut lim,
                1016,
            )
            .unwrap();
            assert_eq!(res.status, if role == RemoteRole::Full { 200 } else { 403 });
        }
    }

    #[test]
    fn keyboard_and_clipboard_enforce_roles_toggle_blackout_rate_and_internal_targets() {
        let mut lim = KeyRateLimiter::new(3);
        let mut pol = CouchAccessPolicy::default();

        // Internal target (CastUrl / MemoryPin / MessageBoard / Companion) works for Full/Room
        // even when allow_remote_keyboard is false, and is blocked for Guest/Show/Game.
        let internal_body =
            r#"{"text":"https://example.com/v","target_kind":"cast_url","surface_id":"wall"}"#;
        assert_eq!(
            parse_trackpad_keyboard_route(
                RemoteRole::Room,
                "POST",
                "/api/clipboard",
                internal_body,
                &pol,
                &mut lim,
                1000,
            )
            .unwrap()
            .status,
            200
        );
        assert_eq!(
            parse_trackpad_keyboard_route(
                RemoteRole::Guest,
                "POST",
                "/api/clipboard",
                internal_body,
                &pol,
                &mut lim,
                1000,
            )
            .unwrap()
            .status,
            403
        );

        // ActiveWindow OS injection requires allow_remote_keyboard && !blackout.
        let os_body = r#"{"text":"hi","target_kind":"active_window"}"#;
        assert_eq!(
            parse_trackpad_keyboard_route(
                RemoteRole::Full,
                "POST",
                "/api/keyboard",
                os_body,
                &pol,
                &mut lim,
                1000,
            )
            .unwrap()
            .status,
            403
        );

        pol.allow_remote_keyboard = true;
        pol.blackout = true;
        assert_eq!(
            parse_trackpad_keyboard_route(
                RemoteRole::Full,
                "POST",
                "/api/keyboard",
                os_body,
                &pol,
                &mut lim,
                1000,
            )
            .unwrap()
            .status,
            409
        );

        pol.blackout = false;
        let ok = parse_trackpad_keyboard_route(
            RemoteRole::Room,
            "POST",
            "/api/keyboard",
            os_body,
            &pol,
            &mut lim,
            1000,
        )
        .unwrap();
        assert_eq!(ok.status, 200);

        // Rate limit triggers at 429 on excess burst within 1 second.
        let burst = parse_trackpad_keyboard_route(
            RemoteRole::Room,
            "POST",
            "/api/keyboard",
            os_body,
            &pol,
            &mut lim,
            1050,
        )
        .unwrap();
        assert_eq!(burst.status, 429);
    }
}
