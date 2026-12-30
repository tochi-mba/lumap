//! Wall -> Phone "Take with me" Pocket packets, strict URL scheme sanitization, and
//! Private Second Screen role/seat isolation (`/api/pocket/pull`, `/api/second-screen/*`,
//! `/api/game/player/<seat>/private`, and scoped SSE `player_private` helper).

use super::roles::RemoteRole;
use super::types::{RemoteWallItem, WallItemKind};
use super::{RemoteCommand, RemoteState, FORBIDDEN};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Maximum player seat number supported for private game hands.
const MAX_GAME_SEATS: u8 = 8;

/// Category of item captured into the phone's offline Pocket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PocketKind {
    /// Spatial memory pin from a wall.
    Pin,
    /// Checklist / To-Do piece from a wall.
    Checklist,
    /// Cast Web Link card.
    CastLink,
    /// Cast image/video/media card.
    Media,
    /// Recent AI Companion reply.
    Companion,
}

impl PocketKind {
    /// Wire slug (`"pin"`, `"checklist"`, `"cast_link"`, `"media"`, `"companion"`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Pin => "pin",
            Self::Checklist => "checklist",
            Self::CastLink => "cast_link",
            Self::Media => "media",
            Self::Companion => "companion",
        }
    }

    /// Parses a pocket kind slug case-insensitively.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "pin" | "memory_pin" => Some(Self::Pin),
            "checklist" | "todo" | "to-do" | "to_do" => Some(Self::Checklist),
            "cast_link" | "link" | "web" | "web_link" => Some(Self::CastLink),
            "media" | "image" | "video" => Some(Self::Media),
            "companion" | "answer" | "reply" => Some(Self::Companion),
            _ => None,
        }
    }
}

/// Structured pull packet returned by `/api/pocket/pull` and saved offline in `localStorage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PocketPacket {
    /// Unique source item id (e.g. `"pin:p1"` or `"companion:turn-4"`).
    pub id: String,
    /// Card headline.
    pub title: String,
    /// Card body / checklist lines / reply text.
    pub body: String,
    /// Strictly sanitized `http://` or `https://` URL, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Display name or id of the wall/source where the item lived.
    pub source_wall: String,
    /// Unix timestamp in seconds when captured.
    pub captured_at: u64,
    /// Source category.
    pub kind: PocketKind,
}

/// Request payload for `POST /api/pocket/pull`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PocketPullBody {
    /// Optional kind filter (`"pin"`, `"checklist"`, `"cast_link"`, `"media"`, `"companion"`).
    pub kind: Option<String>,
    /// Item or turn id to pull.
    pub id: Option<String>,
    /// When `true` and pulling a Memory Pin, dismisses the pin from the wall.
    pub dismiss_pin_after_take: bool,
}

/// Category of item inside an owner's private second-screen inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivateInboxKind {
    /// Personal notification held off shared walls.
    Notification,
    /// Full AI Companion reply kept private to `Full`/`Room` phones.
    CompanionReply,
}

/// One personal note routed exclusively to `Full` / `Room` phones when Private Second Screen is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateInboxNote {
    /// Unique note id.
    pub id: String,
    /// Monotonic inbox sequence number.
    pub seq: u64,
    /// Note category.
    pub kind: PrivateInboxKind,
    /// Source topic or category label.
    pub topic: String,
    /// Short headline.
    pub title: String,
    /// Full message body.
    pub body: String,
    /// Capture timestamp in seconds.
    pub at_secs: u64,
}

/// One secret card/item dealt to a player's phone in a party or board game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateCard {
    /// Card identifier.
    pub id: String,
    /// Card title/face text.
    pub label: String,
    /// Optional card hint or rules text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// True if currently selected by this player.
    #[serde(default)]
    pub selected: bool,
}

/// Private second-screen hand/prompt dealt to a single player seat (`1..=8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateHand {
    /// 1-based player seat that owns this hand.
    pub seat: u8,
    /// Active game title.
    pub game: String,
    /// Secret prompt or turn instruction for this player only.
    #[serde(default)]
    pub prompt: String,
    /// Secret cards dealt to this player only.
    #[serde(default)]
    pub cards: Vec<PrivateCard>,
    /// Optional hidden role (e.g. social deduction).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_role: Option<String>,
    /// Monotonic revision counter for SSE updates.
    #[serde(default)]
    pub revision: u64,
}

/// Request body for `POST /api/second-screen/privacy`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PrivacyToggleBody {
    /// Whether personal notifications and full Companion replies stay strictly on phone.
    pub enabled: bool,
}

/// Strict URL scheme sanitizer: accepts only `http://` and `https://` URLs with a valid host
/// and no whitespace or control characters. Blocks `javascript:`, `data:`, `vbscript:`, etc.
#[must_use]
pub fn sanitize_pocket_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, h)| h)
        .split(':')
        .next()
        .unwrap_or("");
    if host.is_empty() || host.starts_with('.') || host.contains("..") {
        return None;
    }
    Some(trimmed.to_string())
}

/// Finds the first sanitized `http://` or `https://` URL embedded inside arbitrary text.
#[must_use]
pub fn extract_first_safe_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let cleaned = token
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';'));
        if let Some(safe) = sanitize_pocket_url(cleaned) {
            return Some(safe);
        }
    }
    None
}

/// Lists all pullable items currently visible on walls, memory pins, cast cards, checklists,
/// and recent Companion replies.
#[must_use]
pub fn list_pocket_packets(state: &RemoteState, now_secs: u64) -> Vec<PocketPacket> {
    let mut out = Vec::new();
    collect_pin_packets(state, now_secs, &mut out);
    collect_wall_piece_packets(&state.wall_items, now_secs, &mut out);
    collect_companion_packets(state, now_secs, &mut out);
    out
}

fn collect_pin_packets(state: &RemoteState, now_secs: u64, out: &mut Vec<PocketPacket>) {
    let Some(pins) = state
        .memory_pins
        .as_ref()
        .and_then(|v| v.get("pins"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for view in pins {
        let Some(pin) = view.get("pin") else { continue };
        if pin.get("dismissed").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let id = pin.get("id").and_then(Value::as_str).unwrap_or("").trim();
        let text = pin.get("text").and_then(Value::as_str).unwrap_or("").trim();
        if id.is_empty() || text.is_empty() {
            continue;
        }
        let surface_id = pin
            .get("surface_id")
            .and_then(Value::as_str)
            .unwrap_or("wall");
        let source_wall = state
            .surface_names
            .get(surface_id)
            .cloned()
            .unwrap_or_else(|| surface_id.to_string());
        out.push(PocketPacket {
            id: id.to_string(),
            title: "Wall note".into(),
            body: text.to_string(),
            url: extract_first_safe_url(text),
            source_wall,
            captured_at: now_secs,
            kind: PocketKind::Pin,
        });
    }
}

fn collect_wall_piece_packets(
    items: &[RemoteWallItem],
    now_secs: u64,
    out: &mut Vec<PocketPacket>,
) {
    for item in items {
        match item.kind {
            WallItemKind::Pin => {
                if out
                    .iter()
                    .any(|p| p.kind == PocketKind::Pin && p.id == item.id)
                {
                    continue;
                }
                let text = item.pin_text.as_deref().unwrap_or(&item.label).trim();
                if text.is_empty() {
                    continue;
                }
                out.push(PocketPacket {
                    id: item.id.clone(),
                    title: "Wall note".into(),
                    body: text.to_string(),
                    url: extract_first_safe_url(text),
                    source_wall: wall_name_for_item(item),
                    captured_at: now_secs,
                    kind: PocketKind::Pin,
                });
            }
            WallItemKind::Piece => {
                if let Some(pkt) = piece_to_packet(item, now_secs) {
                    out.push(pkt);
                }
            }
            WallItemKind::Follower | WallItemKind::WallButton | WallItemKind::Companion => {}
        }
    }
}

fn wall_name_for_item(item: &RemoteWallItem) -> String {
    if item.surface_name.trim().is_empty() {
        item.surface_id.clone()
    } else {
        item.surface_name.clone()
    }
}

fn piece_to_packet(item: &RemoteWallItem, now_secs: u64) -> Option<PocketPacket> {
    let wk = item
        .widget_kind
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    let deck_json = item
        .widget_deck
        .as_ref()
        .and_then(|d| serde_json::to_value(d).ok());
    let summary_lines = deck_json
        .as_ref()
        .map(extract_deck_lines)
        .unwrap_or_default();
    let raw_url = deck_json
        .as_ref()
        .and_then(|d| {
            d.get("url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| extract_first_safe_url(&summary_lines.join(" ")))
        })
        .or_else(|| extract_first_safe_url(&item.label));
    let url = raw_url.as_deref().and_then(sanitize_pocket_url);

    let kind = if wk.contains("checklist") || wk.contains("todo") || wk.contains("habit") {
        PocketKind::Checklist
    } else if wk.contains("web") || wk.contains("link") || url.is_some() {
        PocketKind::CastLink
    } else if wk.contains("media") || wk.contains("image") || wk.contains("video") {
        PocketKind::Media
    } else if item.widget_deck.is_some() {
        PocketKind::Checklist
    } else {
        return None;
    };

    let body = if !summary_lines.is_empty() {
        summary_lines.join("\n")
    } else if !item.status_pills.is_empty() {
        item.status_pills.join(" - ")
    } else {
        item.label.clone()
    };

    Some(PocketPacket {
        id: item.id.clone(),
        title: if item.label.trim().is_empty() {
            "Wall item".into()
        } else {
            item.label.clone()
        },
        body,
        url,
        source_wall: wall_name_for_item(item),
        captured_at: now_secs,
        kind,
    })
}

fn extract_deck_lines(deck: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    let state_obj = deck.get("state");
    for candidate in [
        deck.get("subtitle").and_then(Value::as_str),
        state_obj
            .and_then(|s| s.get("headline"))
            .and_then(Value::as_str),
        state_obj
            .and_then(|s| s.get("subtitle"))
            .and_then(Value::as_str),
    ]
    .into_iter()
    .flatten()
    {
        if !candidate.trim().is_empty() {
            lines.push(candidate.trim().to_string());
        }
    }
    if let Some(items) = deck.get("items").and_then(Value::as_array) {
        for entry in items {
            let text = entry
                .get("label")
                .or_else(|| entry.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if text.is_empty() {
                continue;
            }
            let done = entry
                .get("done")
                .or_else(|| entry.get("checked"))
                .and_then(Value::as_bool);
            match done {
                Some(true) => lines.push(format!("[x] {text}")),
                Some(false) => lines.push(format!("[ ] {text}")),
                None => lines.push(text.to_string()),
            }
        }
    }
    lines
}

fn collect_companion_packets(state: &RemoteState, now_secs: u64, out: &mut Vec<PocketPacket>) {
    let Some(comp) = state.companion.as_ref() else {
        return;
    };
    let name = comp
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Companion");
    let placement = comp
        .get("placement")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Companion");
    let Some(turns) = comp.get("turns").and_then(Value::as_array) else {
        return;
    };
    for turn in turns.iter().rev() {
        if turn.get("speaker").and_then(Value::as_str) != Some("companion") {
            continue;
        }
        let text = turn
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if text.is_empty() {
            continue;
        }
        let turn_id = turn.get("id").and_then(Value::as_u64).map_or_else(
            || format!("turn-{}", out.len() + 1),
            |n| format!("turn-{n}"),
        );
        out.push(PocketPacket {
            id: turn_id,
            title: format!("{name} reply"),
            body: text.to_string(),
            url: extract_first_safe_url(text),
            source_wall: placement.to_string(),
            captured_at: now_secs,
            kind: PocketKind::Companion,
        });
    }
}

/// Resolves a `POST /api/pocket/pull` request into a sanitized [`PocketPacket`] and optional
/// `MemoryPinDismiss` command when `dismiss_pin_after_take` is set on a pin.
pub fn pull_pocket_packet(
    state: &RemoteState,
    req: &PocketPullBody,
    now_secs: u64,
) -> Result<(PocketPacket, Option<RemoteCommand>), (u16, String)> {
    let wanted_kind = match req.kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(
            PocketKind::parse(raw).ok_or_else(|| (400, format!("unknown pocket kind {raw:?}")))?,
        ),
        None => None,
    };
    let wanted_id = req.id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let packets = list_pocket_packets(state, now_secs);
    let found = packets
        .into_iter()
        .find(|p| wanted_kind.is_none_or(|k| p.kind == k) && wanted_id.is_none_or(|id| p.id == id))
        .ok_or_else(|| (404, "item not found on wall".to_string()))?;

    let cmd = (req.dismiss_pin_after_take && found.kind == PocketKind::Pin).then(|| {
        RemoteCommand::MemoryPinDismiss {
            id: found.id.clone(),
        }
    });
    Ok((found, cmd))
}

/// Authorizes access to owner personal notifications / Private Second Screen inbox.
pub fn authorize_private_inbox(role: RemoteRole) -> Result<(), (u16, &'static str)> {
    if role.runs_the_room() {
        Ok(())
    } else {
        Err((403, FORBIDDEN))
    }
}

/// Authorizes access to `/api/game/player/<seat>/private` for `role` and `caller_seat`.
/// Enforces that `Guest` and wrong-seat cookies NEVER read another player's secret hand.
pub fn authorize_player_private_hand(
    role: RemoteRole,
    caller_seat: Option<u8>,
    requested_seat: u8,
) -> Result<(), (u16, &'static str)> {
    if !(1..=MAX_GAME_SEATS).contains(&requested_seat) {
        return Err((400, r#"{"error":"invalid player seat"}"#));
    }
    if !role.plays() {
        return Err((403, FORBIDDEN));
    }
    match caller_seat {
        Some(seat) if seat == requested_seat => Ok(()),
        _ => Err((403, FORBIDDEN)),
    }
}

/// Parses `/api/game/player/<seat>/private` into its 1-based player seat number.
#[must_use]
pub fn parse_player_private_path(path: &str) -> Option<u8> {
    let rest = path.strip_prefix("/api/game/player/")?;
    let seat_str = rest.strip_suffix("/private")?;
    let seat: u8 = seat_str.parse().ok()?;
    (1..=MAX_GAME_SEATS).contains(&seat).then_some(seat)
}

/// Filters private inbox data for `/api/state` and SSE snapshots: `Guest` / `Game` / `Show`
/// ALWAYS receive `Value::Null`. Under *Keep personal on phone*, unpaired links never receive
/// personal message text or codes (D12).
#[must_use]
pub fn wire_private_inbox(
    notes: Option<&[PrivateInboxNote]>,
    keep_personal: bool,
    role: RemoteRole,
) -> Value {
    wire_private_inbox_for_caller(notes, keep_personal, role, false)
}

/// Filters private inbox data using the D12 rule: when `keep_personal` is on, only a paired
/// `Full` or `Room` phone receives whole notes (including codes).
#[must_use]
pub fn wire_private_inbox_for_caller(
    notes: Option<&[PrivateInboxNote]>,
    keep_personal: bool,
    role: RemoteRole,
    is_paired: bool,
) -> Value {
    if !role.runs_the_room() {
        return Value::Null;
    }
    let proof = if is_paired {
        lumap_core::friends_guard::PhoneProof::PairedPhone
    } else {
        lumap_core::friends_guard::PhoneProof::OneTapLink
    };
    let caller = lumap_core::friends_guard::CallerContext::phone(role.phone_link_role(), proof);
    if !lumap_core::friends_guard::may_receive_personal_messages(&caller, keep_personal) {
        return json!({
            "keep_personal": keep_personal,
            "redacted": true,
            "notice": lumap_core::friends_guard::PERSONAL_REDACTED_MSG,
            "notes": [],
        });
    }
    json!({
        "keep_personal": keep_personal,
        "notes": notes.unwrap_or(&[]),
    })
}

/// Builds a scoped `player_private` SSE event payload ONLY when `role` plays and
/// `caller_seat` owns `hand.seat`. Never emits another player's secret hand.
#[must_use]
pub fn player_private_sse_event(
    hand: Option<&PrivateHand>,
    role: RemoteRole,
    caller_seat: Option<u8>,
) -> Option<(&'static str, String)> {
    let hand = hand?;
    if authorize_player_private_hand(role, caller_seat, hand.seat).is_err() {
        return None;
    }
    serde_json::to_string(hand)
        .ok()
        .map(|data| ("player_private", data))
}

/// Builds a scoped `private_inbox` SSE event payload ONLY for `Full` / `Room` phones.
/// Fails closed (returns `None`) for unpaired links when `keep_personal` is on (D12).
#[must_use]
pub fn owner_private_sse_event(
    notes: &[PrivateInboxNote],
    keep_personal: bool,
    role: RemoteRole,
) -> Option<(&'static str, String)> {
    owner_private_sse_event_for_caller(notes, keep_personal, role, false)
}

/// Builds a scoped `private_inbox` SSE event payload under D12: when `keep_personal` is on,
/// only paired `Full` / `Room` phones receive the payload.
#[must_use]
pub fn owner_private_sse_event_for_caller(
    notes: &[PrivateInboxNote],
    keep_personal: bool,
    role: RemoteRole,
    is_paired: bool,
) -> Option<(&'static str, String)> {
    if authorize_private_inbox(role).is_err() {
        return None;
    }
    let proof = if is_paired {
        lumap_core::friends_guard::PhoneProof::PairedPhone
    } else {
        lumap_core::friends_guard::PhoneProof::OneTapLink
    };
    let caller = lumap_core::friends_guard::CallerContext::phone(role.phone_link_role(), proof);
    if !lumap_core::friends_guard::may_receive_personal_messages(&caller, keep_personal) {
        return None;
    }
    Some((
        "private_inbox",
        json!({
            "keep_personal": keep_personal,
            "notes": notes,
        })
        .to_string(),
    ))
}

/// Handles `/api/pocket/pull` and `/api/game/player/<seat>/private` requests purely.
pub fn handle_second_screen_route(
    role: RemoteRole,
    caller_seat: Option<u8>,
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteState,
    hands: &[PrivateHand],
    now_secs: u64,
) -> (u16, &'static str, String, Vec<RemoteCommand>) {
    let json_err = |status: u16, msg: &str| {
        (
            status,
            "application/json",
            json!({ "error": msg }).to_string(),
            Vec::new(),
        )
    };
    if path == "/api/pocket/pull" {
        if !role.runs_the_room() {
            return (403, "application/json", FORBIDDEN.into(), Vec::new());
        }
        return match method {
            "GET" => {
                let packets = list_pocket_packets(state, now_secs);
                (
                    200,
                    "application/json",
                    json!({ "packets": packets }).to_string(),
                    Vec::new(),
                )
            }
            "POST" => {
                let parsed: PocketPullBody = if body.trim().is_empty() {
                    PocketPullBody::default()
                } else {
                    match serde_json::from_str(body) {
                        Ok(b) => b,
                        Err(e) => return json_err(400, &e.to_string()),
                    }
                };
                match pull_pocket_packet(state, &parsed, now_secs) {
                    Ok((packet, cmd)) => {
                        let dismissed_pin = cmd.is_some();
                        let commands = cmd.into_iter().collect();
                        (
                            200,
                            "application/json",
                            json!({
                                "ok": true,
                                "packet": packet,
                                "dismissed_pin": dismissed_pin,
                            })
                            .to_string(),
                            commands,
                        )
                    }
                    Err((status, why)) => json_err(status, &why),
                }
            }
            _ => (
                405,
                "application/json",
                r#"{"error":"method not allowed"}"#.into(),
                Vec::new(),
            ),
        };
    }

    if let Some(seat) = parse_player_private_path(path) {
        if let Err((status, raw)) = authorize_player_private_hand(role, caller_seat, seat) {
            return (status, "application/json", raw.into(), Vec::new());
        }
        let hand = hands.iter().find(|h| h.seat == seat);
        return match hand {
            Some(h) => (
                200,
                "application/json",
                serde_json::to_string(h).unwrap_or_else(|_| "{}".into()),
                Vec::new(),
            ),
            None => (
                200,
                "application/json",
                json!({ "seat": seat, "prompt": "", "cards": [] }).to_string(),
                Vec::new(),
            ),
        };
    }

    (404, "text/plain", "not found".into(), Vec::new())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::widget_controls::{
        WidgetControlDeck, WidgetControlKind, WidgetControlPrefs, WidgetControlState,
    };

    #[test]
    fn url_sanitizer_allows_only_http_and_https_and_blocks_xss_schemes() {
        assert_eq!(
            sanitize_pocket_url("https://example.com/recipe?id=7"),
            Some("https://example.com/recipe?id=7".into())
        );
        assert_eq!(
            sanitize_pocket_url("  http://192.168.1.5:8080/menu  "),
            Some("http://192.168.1.5:8080/menu".into())
        );
        for bad in [
            "",
            "javascript:alert(1)",
            "JAVASCRIPT:alert(document.cookie)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
            "file:///etc/passwd",
            "https://evil.com/\nnewline",
            "https://",
            "http://..bad",
        ] {
            assert_eq!(sanitize_pocket_url(bad), None, "must block {bad:?}");
        }
    }

    #[test]
    fn pull_pocket_packet_handles_pins_checklists_links_and_companion_answers() {
        let mut state = RemoteState::default();
        state
            .surface_names
            .insert("kitchen".into(), "Kitchen Wall".into());
        state.memory_pins = Some(json!({
            "pins": [{
                "pin": {
                    "id": "pin-1",
                    "surface_id": "kitchen",
                    "text": "Pick up oat milk https://shop.example.com/list",
                    "dismissed": false
                }
            }]
        }));
        let wstate = WidgetControlState {
            subtitle: Some("Buy coffee beans".into()),
            ..Default::default()
        };
        let deck = WidgetControlDeck::for_kind(
            WidgetControlKind::MessageBoard,
            "todo-1",
            "Weekend Checklist",
            "kitchen",
            wstate,
            &WidgetControlPrefs::default(),
        );
        state.wall_items.push(RemoteWallItem {
            id: "todo-1".into(),
            kind: WallItemKind::Piece,
            label: "Weekend Checklist".into(),
            surface_id: "kitchen".into(),
            surface_name: "Kitchen Wall".into(),
            visible: true,
            widget_kind: Some("checklist".into()),
            widget_deck: Some(deck),
            ..RemoteWallItem::default()
        });
        state.wall_items.push(RemoteWallItem {
            id: "xss-link".into(),
            kind: WallItemKind::Piece,
            label: "javascript:alert(1)".into(),
            surface_id: "kitchen".into(),
            surface_name: "Kitchen Wall".into(),
            visible: true,
            widget_kind: Some("web_link".into()),
            ..RemoteWallItem::default()
        });
        state.companion = Some(json!({
            "name": "Lumi",
            "placement": "Living Wall",
            "turns": [
                { "id": 1, "speaker": "you", "text": "Pasta recipe?" },
                { "id": 2, "speaker": "companion", "text": "Simmer garlic and basil for 15 minutes." }
            ]
        }));

        let pull = |kind: &str, id: Option<&str>, dismiss: bool| PocketPullBody {
            kind: Some(kind.into()),
            id: id.map(str::to_string),
            dismiss_pin_after_take: dismiss,
        };
        let (pin_pkt, cmd) =
            pull_pocket_packet(&state, &pull("pin", Some("pin-1"), true), 1700).unwrap();
        assert_eq!(pin_pkt.kind, PocketKind::Pin);
        assert_eq!(pin_pkt.source_wall, "Kitchen Wall");
        assert_eq!(
            pin_pkt.url.as_deref(),
            Some("https://shop.example.com/list")
        );
        assert_eq!(
            cmd,
            Some(RemoteCommand::MemoryPinDismiss { id: "pin-1".into() })
        );

        let (list_pkt, list_cmd) =
            pull_pocket_packet(&state, &pull("checklist", Some("todo-1"), false), 1700).unwrap();
        assert_eq!(list_pkt.kind, PocketKind::Checklist);
        assert!(list_pkt.body.contains("Buy coffee beans"));
        assert_eq!(list_cmd, None);

        let (comp_pkt, _) =
            pull_pocket_packet(&state, &pull("companion", None, false), 1700).unwrap();
        assert_eq!(comp_pkt.kind, PocketKind::Companion);
        assert_eq!(comp_pkt.title, "Lumi reply");
        assert!(comp_pkt.body.contains("Simmer garlic"));
    }

    #[test]
    fn guest_and_wrong_seat_cookies_cannot_read_owner_inbox_or_another_players_hand() {
        let notes = vec![PrivateInboxNote {
            id: "n1".into(),
            seq: 1,
            kind: PrivateInboxKind::Notification,
            topic: "Bank".into(),
            title: "Secret code 9941".into(),
            body: "Do not project".into(),
            at_secs: 100,
        }];
        assert_eq!(
            wire_private_inbox(Some(&notes), true, RemoteRole::Guest),
            Value::Null
        );
        assert_eq!(
            wire_private_inbox(Some(&notes), true, RemoteRole::Game),
            Value::Null
        );
        assert_eq!(
            wire_private_inbox(Some(&notes), true, RemoteRole::Show),
            Value::Null
        );
        let unpaired_full = wire_private_inbox(Some(&notes), true, RemoteRole::Full);
        assert_eq!(unpaired_full["redacted"], true);
        assert_eq!(unpaired_full["notes"], json!([]));
        assert!(!unpaired_full.to_string().contains("9941"));
        assert!(
            wire_private_inbox_for_caller(Some(&notes), true, RemoteRole::Full, true)["notes"]
                .as_array()
                .is_some_and(|a| a.len() == 1)
        );
        assert!(owner_private_sse_event(&notes, true, RemoteRole::Guest).is_none());
        assert!(owner_private_sse_event(&notes, true, RemoteRole::Room).is_none());
        assert!(
            owner_private_sse_event_for_caller(&notes, true, RemoteRole::Room, true)
                .is_some_and(|(_, payload)| payload.contains("9941"))
        );

        let hands = vec![
            PrivateHand {
                seat: 1,
                game: "Spyfall".into(),
                prompt: "You are the Spy".into(),
                cards: vec![],
                hidden_role: Some("Spy".into()),
                revision: 1,
            },
            PrivateHand {
                seat: 2,
                game: "Spyfall".into(),
                prompt: "Location: Bakery".into(),
                cards: vec![],
                hidden_role: Some("Baker".into()),
                revision: 1,
            },
        ];

        // Seat 1 reads Seat 1 -> allowed.
        let (st_ok, _, body_ok, _) = handle_second_screen_route(
            RemoteRole::Game,
            Some(1),
            "GET",
            "/api/game/player/1/private",
            "",
            &RemoteState::default(),
            &hands,
            100,
        );
        assert_eq!(st_ok, 200);
        assert!(body_ok.contains("You are the Spy"));
        assert!(!body_ok.contains("Bakery"));

        // Seat 2 (wrong-seat cookie) tries to read Seat 1 -> 403 Forbidden.
        let (st_wrong, _, body_wrong, _) = handle_second_screen_route(
            RemoteRole::Guest,
            Some(2),
            "GET",
            "/api/game/player/1/private",
            "",
            &RemoteState::default(),
            &hands,
            100,
        );
        assert_eq!(st_wrong, 403);
        assert!(!body_wrong.contains("Spy"));

        // No seat cookie at all -> 403 Forbidden.
        let (st_none, _, _, _) = handle_second_screen_route(
            RemoteRole::Guest,
            None,
            "GET",
            "/api/game/player/1/private",
            "",
            &RemoteState::default(),
            &hands,
            100,
        );
        assert_eq!(st_none, 403);

        // Scoped SSE helper never emits wrong seat's hand.
        assert!(player_private_sse_event(Some(&hands[0]), RemoteRole::Game, Some(1)).is_some());
        assert!(player_private_sse_event(Some(&hands[0]), RemoteRole::Game, Some(2)).is_none());
        assert!(player_private_sse_event(Some(&hands[0]), RemoteRole::Room, Some(1)).is_none());
    }
}
