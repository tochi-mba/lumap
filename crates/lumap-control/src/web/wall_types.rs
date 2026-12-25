//! Wall inventory, phone gyro/touchpad pointer DTOs, and POST payload decoders.

use serde::{Deserialize, Serialize};

/// Mapped surface bounds in normalised room coordinates (`0..=1`) for the Phone Remote map
/// and OLED pointer pad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteRoomSurface {
    /// Surface id.
    pub id: String,
    /// Display name (first nickname, or id).
    pub name: String,
    /// Normalised room rectangle `[x, y, w, h]` (`0..=1`).
    pub rect: [f64; 4],
}

/// Live connected phone pointer readout published over `/api/state` and `/api/v1/events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemotePhonePointer {
    /// Zero-based slot (`0..4`).
    pub slot: u8,
    /// Stable client id sent by the phone.
    pub client_id: String,
    /// Human-friendly label (`"Phone 1"`).
    pub label: String,
    /// Active input mode (`"gyro"` or `"touchpad"`).
    pub mode: PhonePointerMode,
    /// True while the aiming beam is active (held or locked).
    pub active: bool,
    /// True when Lock Beam is toggled on.
    #[serde(default)]
    pub locked_beam: bool,
    /// Normalised room X (`0..=1`).
    pub x: f64,
    /// Normalised room Y (`0..=1`).
    pub y: f64,
    /// Slot reticle RGB colour.
    pub rgb: [u8; 3],
    /// Surface currently under the pointer beam, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_surface_id: Option<String>,
    /// Item id currently hovered by the pointer beam, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_piece_id: Option<String>,
    /// Item id currently grabbed by this phone, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grabbing_id: Option<String>,
}

/// One item sitting on a room wall for the Phone Remote's "On the Wall" map and bottom sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RemoteWallItem {
    /// Item id (unique within `kind`).
    pub id: String,
    /// Item kind (`"piece"`, `"follower"`, `"pin"`, `"wall_button"`, `"companion"`).
    pub kind: WallItemKind,
    /// Human-friendly display label.
    pub label: String,
    /// Current surface id.
    pub surface_id: String,
    /// Current surface display name.
    pub surface_name: String,
    /// Whether the item is currently visible on the wall.
    pub visible: bool,
    /// Whether a follower is pinned to this wall.
    #[serde(default)]
    pub pinned: bool,
    /// Whether the item position is locked.
    #[serde(default)]
    pub locked: bool,
    /// Optional normalised zone `[x, y, w, h]` within the surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<[f64; 4]>,
    /// Optional normalised anchor `[x, y]` within the surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<[f64; 2]>,
    /// Compact status pills (`"Pinned"`, `"Hidden"`, `"Chime: Every hour"`, `"12m left"`, ...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub status_pills: Vec<String>,
    /// Piece audio preset slug (`"silent"`, `"soft_quartz"`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_preset: Option<String>,
    /// Per-piece audio mute state when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_muted: Option<bool>,
    /// Per-piece audio volume (`0.0..=1.0`) when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_volume: Option<f32>,
    /// Plain-English chime interval label (`"Every hour"`, `"Off"`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chime_label: Option<String>,
    /// True when the item is a clock or timed horology piece.
    #[serde(default)]
    pub is_clock: bool,
    /// Memory pin note text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_text: Option<String>,
    /// Memory pin wake zone id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_zone: Option<String>,
    /// Seconds remaining on a memory pin timer, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_timer_secs: Option<i64>,
    /// Wall button enabled state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button_enabled: Option<bool>,
    /// Draw-order index within the surface or piece stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_index: Option<usize>,
    /// Widget kind slug when the piece shows a widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_kind: Option<String>,
    /// Unified widget control deck for rich Phone Remote bottom-sheet controls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_deck: Option<lumap_core::widget_controls::WidgetControlDeck>,
}

/// Phone pointer input mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhonePointerMode {
    /// Gyroscope / `DeviceOrientation` angular aiming.
    Gyro,
    /// Relative dark-room touchpad aiming.
    #[default]
    Touchpad,
}

/// Discrete contextual action emitted by the Phone Remote pointer pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhonePointerAction {
    /// Select hovered item or fire hovered wall button.
    Select,
    /// Open or focus contextual spatial menu on hovered item.
    Menu,
    /// Toggle grab-and-move on hovered item.
    GrabToggle,
    /// Drop a quick reminder pin at the aimed wall spot.
    QuickPin,
    /// Recenter beam to the centre of the room / active wall.
    Recenter,
    /// Drop / settle active grab onto last valid snapped wall.
    Drop,
    /// Cancel active grab and restore item to origin wall.
    Cancel,
}

/// Inbound coalesced pointer packet from a phone remote (`POST /api/pointer/phone`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct PhonePointerInput {
    /// Who the pointer belongs to: set by the server from the caller's remembered phone or game
    /// seat (or, for a trusted link with neither, its own namespace), never from the body. The
    /// session keys pointers by this, so one phone can never move, silence or drop another's.
    #[serde(default)]
    pub owner: String,
    /// The tag the page chose for its own pointer, sent back so the page can find it. Not an
    /// identity: two pages may send the same tag and still have two pointers.
    pub client_id: String,
    /// Monotonic per-client sequence number (`seq <= last_seq` is dropped).
    pub seq: u64,
    /// Active phone mode (`gyro` or `touchpad`).
    pub mode: PhonePointerMode,
    /// Relative horizontal delta (`-1.0..=1.0`).
    pub dx: Option<f64>,
    /// Relative vertical delta (`-1.0..=1.0`).
    pub dy: Option<f64>,
    /// Optional absolute normalised X (`0.0..=1.0`).
    pub abs_x: Option<f64>,
    /// Optional absolute normalised Y (`0.0..=1.0`).
    pub abs_y: Option<f64>,
    /// True while the aiming beam is held/locked active.
    pub active: bool,
    /// True while Lock Beam mode is active.
    pub locked_beam: bool,
    /// Explicit grab hold state (`Some(true)` holds, `Some(false)` drops).
    pub grab: Option<bool>,
    /// Explicit recenter flag.
    pub recenter: bool,
    /// Auto-sleep / pocket-safety park signal.
    pub sleep: bool,
    /// Optional discrete button/gesture action.
    pub action: Option<PhonePointerAction>,
}

/// Category of an item on a room wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallItemKind {
    /// Ambient piece (clock, widget, look, video).
    #[default]
    Piece,
    /// Named follower slot.
    Follower,
    /// Wall-anchored spatial memory pin.
    Pin,
    /// Interactive doorway/bedside wall button.
    WallButton,
    /// Floating AI Companion avatar.
    Companion,
}

/// Contextual action applied to a wall item (`POST /api/wall/item/action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallItemVerb {
    /// Move item to a destination surface.
    #[default]
    MoveWall,
    /// Pin follower or lock piece.
    Pin,
    /// Unpin follower or unlock piece.
    Unpin,
    /// Lock item position.
    Lock,
    /// Unlock item position.
    Unlock,
    /// Show hidden item.
    Show,
    /// Hide visible item.
    Hide,
    /// Remove item (ambient piece / wall button).
    Remove,
    /// Nudge item zone/anchor to `(x, y)` on its current surface.
    Nudge,
    /// Resize piece zone (`"small"`, `"medium"`, `"large"`).
    Resize,
    /// Bring piece forward in draw order.
    ZFront,
    /// Send piece back in draw order.
    ZBack,
    /// Mute or unmute per-piece audio.
    AudioMute,
    /// Switch piece audio preset.
    AudioPreset,
    /// Set piece audio volume (`0.0..=1.0`).
    AudioVolume,
    /// Ring a test chime directly from the piece's wall position.
    TestChime,
    /// Snooze a memory pin timer (default 15 minutes).
    Snooze,
    /// Edit a memory pin's note text.
    EditText,
    /// Assign or clear a memory pin's wake zone.
    SetZone,
    /// Dismiss a memory pin (done).
    Dismiss,
    /// Restore a recently dismissed memory pin (Undo toast).
    UndoDismiss,
    /// Fire an interactive wall button.
    Press,
    /// Enable a wall button.
    Enable,
    /// Disable a wall button.
    Disable,
    /// Move companion beside the user's primary wall/seat.
    MoveBesideMe,
    /// Turn companion attention toward the user.
    LookAtMe,
    /// Quiet companion for an hour.
    Quiet1h,
    /// Open or nudge Companion One-Box attention.
    OpenOneBox,
    /// Typed widget/media semantic control deck action (`widget_action` slug).
    WidgetAction,
}

/// Validated contextual wall item action command (`POST /api/wall/item/action`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WallItemAction {
    /// Target item category.
    pub kind: WallItemKind,
    /// Target item id.
    pub id: String,
    /// Verb to apply.
    pub action: WallItemVerb,
    /// Destination surface id (`move_wall`).
    pub surface: Option<String>,
    /// Normalised X (`0..=1`) for `nudge`.
    pub x: Option<f64>,
    /// Normalised Y (`0..=1`) for `nudge`.
    pub y: Option<f64>,
    /// Size preset (`"small" | "medium" | "large"`) for `resize`.
    pub size: Option<String>,
    /// Piece audio preset slug (`audio_preset`).
    pub preset: Option<String>,
    /// Audio volume (`0.0..=1.0`) for `audio_volume`.
    pub volume: Option<f32>,
    /// Mute flag (`audio_mute`).
    pub muted: Option<bool>,
    /// Updated text (`edit_text`).
    pub text: Option<String>,
    /// Wake zone id (`set_zone`).
    pub zone: Option<String>,
    /// Snooze duration in minutes (`snooze`, default 15).
    pub minutes: Option<u32>,
    /// Explicit visible flag (`show` / `hide`).
    pub visible: Option<bool>,
    /// Semantic widget deck action id (`widget_action`, e.g. `"toggle_play_pause"`).
    pub widget_action: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct SaveAtmosphereBody {
    pub(in crate::web) name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct PhonePointerBody {
    pub(in crate::web) client_id: String,
    pub(in crate::web) seq: Option<u64>,
    pub(in crate::web) mode: Option<String>,
    pub(in crate::web) kind: Option<String>,
    pub(in crate::web) dx: Option<f64>,
    pub(in crate::web) dy: Option<f64>,
    pub(in crate::web) abs_x: Option<f64>,
    pub(in crate::web) abs_y: Option<f64>,
    pub(in crate::web) x: Option<f64>,
    pub(in crate::web) y: Option<f64>,
    pub(in crate::web) active: Option<bool>,
    pub(in crate::web) trigger: Option<bool>,
    pub(in crate::web) locked_beam: bool,
    pub(in crate::web) grab: Option<bool>,
    pub(in crate::web) recenter: bool,
    pub(in crate::web) sleep: bool,
    pub(in crate::web) action: Option<String>,
}

impl PhonePointerBody {
    /// Who this packet's pointer belongs to: the caller's remembered phone, else its game seat,
    /// else (for a link that runs the room, which may already press the wall) a pointer of the
    /// link's own that no phone or seat can name. `None` for a player with neither.
    pub(in crate::web) fn owner(
        &self,
        role: super::super::roles::RemoteRole,
        phone_id: Option<&str>,
        seat_code: Option<&str>,
    ) -> Option<String> {
        if let Some(phone) = phone_id.filter(|p| !p.is_empty()) {
            return Some(format!("phone:{phone}"));
        }
        if let Some(seat) = seat_code.filter(|s| !s.is_empty()) {
            return Some(format!("seat:{seat}"));
        }
        role.runs_the_room().then(|| {
            let tag: String = self.client_id.trim().chars().take(64).collect();
            format!("link:{tag}")
        })
    }

    pub(in crate::web) fn into_input(self, owner: String) -> Result<PhonePointerInput, String> {
        let client_id: String = self.client_id.trim().chars().take(64).collect();
        if client_id.is_empty() {
            return Err("client_id must not be empty".into());
        }
        let raw_mode = self
            .mode
            .as_deref()
            .or(self.kind.as_deref())
            .unwrap_or("touchpad")
            .trim()
            .to_ascii_lowercase();
        let mode = match raw_mode.as_str() {
            "gyro" => PhonePointerMode::Gyro,
            "touchpad" | "pad" => PhonePointerMode::Touchpad,
            _ => return Err(format!("unknown pointer mode {raw_mode:?}")),
        };
        for (name, val) in [
            ("dx", self.dx),
            ("dy", self.dy),
            ("abs_x", self.abs_x),
            ("abs_y", self.abs_y),
            ("x", self.x),
            ("y", self.y),
        ] {
            if val.is_some_and(|v| !v.is_finite()) {
                return Err(format!("{name} must be a finite number"));
            }
        }
        let action = match self
            .action
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            None => None,
            Some(a) => Some(match a.to_ascii_lowercase().as_str() {
                "select" | "click" => PhonePointerAction::Select,
                "menu" => PhonePointerAction::Menu,
                "grab_toggle" | "grab" => PhonePointerAction::GrabToggle,
                "quick_pin" | "pin" => PhonePointerAction::QuickPin,
                "recenter" => PhonePointerAction::Recenter,
                "drop" => PhonePointerAction::Drop,
                "cancel" => PhonePointerAction::Cancel,
                _ => return Err(format!("unknown pointer action {a:?}")),
            }),
        };
        Ok(PhonePointerInput {
            owner,
            client_id,
            seq: self.seq.unwrap_or(1),
            mode,
            dx: self.dx.map(|v| v.clamp(-1.0, 1.0)),
            dy: self.dy.map(|v| v.clamp(-1.0, 1.0)),
            abs_x: self.abs_x.or(self.x).map(|v| v.clamp(0.0, 1.0)),
            abs_y: self.abs_y.or(self.y).map(|v| v.clamp(0.0, 1.0)),
            active: self.active.or(self.trigger).unwrap_or(false) && !self.sleep,
            locked_beam: self.locked_beam && !self.sleep,
            grab: self.grab,
            recenter: self.recenter || action == Some(PhonePointerAction::Recenter),
            sleep: self.sleep,
            action,
        })
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub(in crate::web) struct WallItemActionBody {
    pub(in crate::web) kind: String,
    pub(in crate::web) id: String,
    pub(in crate::web) action: String,
    pub(in crate::web) surface: Option<String>,
    pub(in crate::web) x: Option<f64>,
    pub(in crate::web) y: Option<f64>,
    pub(in crate::web) size: Option<String>,
    pub(in crate::web) preset: Option<String>,
    pub(in crate::web) volume: Option<f32>,
    pub(in crate::web) muted: Option<bool>,
    pub(in crate::web) text: Option<String>,
    pub(in crate::web) zone: Option<String>,
    pub(in crate::web) minutes: Option<u32>,
    pub(in crate::web) visible: Option<bool>,
    pub(in crate::web) widget_action: Option<String>,
}

impl WallItemActionBody {
    pub(in crate::web) fn into_action(self) -> Result<WallItemAction, String> {
        let kind = match self.kind.trim().to_ascii_lowercase().as_str() {
            "piece" | "ambient_piece" => WallItemKind::Piece,
            "follower" => WallItemKind::Follower,
            "pin" | "memory_pin" => WallItemKind::Pin,
            "wall_button" | "button" => WallItemKind::WallButton,
            "companion" => WallItemKind::Companion,
            other => return Err(format!("unknown wall item kind {other:?}")),
        };
        let id = self.id.trim().to_string();
        if id.is_empty() && kind != WallItemKind::Companion {
            return Err("give wall item id".into());
        }
        let action = match self.action.trim().to_ascii_lowercase().as_str() {
            "move_wall" | "move" => WallItemVerb::MoveWall,
            "pin" => WallItemVerb::Pin,
            "unpin" => WallItemVerb::Unpin,
            "lock" => WallItemVerb::Lock,
            "unlock" => WallItemVerb::Unlock,
            "show" => WallItemVerb::Show,
            "hide" => WallItemVerb::Hide,
            "remove" => WallItemVerb::Remove,
            "nudge" => WallItemVerb::Nudge,
            "resize" => WallItemVerb::Resize,
            "z_front" | "bring_forward" => WallItemVerb::ZFront,
            "z_back" | "send_back" => WallItemVerb::ZBack,
            "audio_mute" | "mute" => WallItemVerb::AudioMute,
            "audio_preset" | "preset" => WallItemVerb::AudioPreset,
            "audio_volume" | "volume" => WallItemVerb::AudioVolume,
            "test_chime" => WallItemVerb::TestChime,
            "snooze" => WallItemVerb::Snooze,
            "edit_text" => WallItemVerb::EditText,
            "set_zone" => WallItemVerb::SetZone,
            "dismiss" => WallItemVerb::Dismiss,
            "undo_dismiss" => WallItemVerb::UndoDismiss,
            "press" => WallItemVerb::Press,
            "enable" => WallItemVerb::Enable,
            "disable" => WallItemVerb::Disable,
            "move_beside_me" => WallItemVerb::MoveBesideMe,
            "look_at_me" => WallItemVerb::LookAtMe,
            "quiet_1h" => WallItemVerb::Quiet1h,
            "open_one_box" => WallItemVerb::OpenOneBox,
            "widget_action" => WallItemVerb::WidgetAction,
            other => return Err(format!("unknown wall item action {other:?}")),
        };
        if self.x.is_some_and(|v| !v.is_finite()) || self.y.is_some_and(|v| !v.is_finite()) {
            return Err("coordinates must be finite".into());
        }
        if self.volume.is_some_and(|v| !v.is_finite()) {
            return Err("volume must be finite".into());
        }
        if action == WallItemVerb::MoveWall
            && self.surface.as_deref().map_or("", str::trim).is_empty()
        {
            return Err("give destination surface".into());
        }
        if action == WallItemVerb::EditText && self.text.as_deref().map_or("", str::trim).is_empty()
        {
            return Err("give note text".into());
        }
        if action == WallItemVerb::WidgetAction
            && self
                .widget_action
                .as_deref()
                .and_then(lumap_core::widget_controls::WidgetActionKind::from_stable_id)
                .is_none()
        {
            return Err("unknown or missing widget_action".into());
        }
        Ok(WallItemAction {
            kind,
            id,
            action,
            surface: self.surface.map(|s| s.trim().to_string()),
            x: self.x.map(|v| v.clamp(0.0, 1.0)),
            y: self.y.map(|v| v.clamp(0.0, 1.0)),
            size: self.size.map(|s| s.trim().to_ascii_lowercase()),
            preset: self.preset.map(|s| s.trim().to_ascii_lowercase()),
            volume: self.volume.map(|v| v.clamp(0.0, 1.0)),
            muted: self.muted,
            text: self.text.map(|s| s.trim().to_string()),
            zone: self
                .zone
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            minutes: self.minutes,
            visible: self.visible,
            widget_action: self.widget_action.map(|s| s.trim().to_ascii_lowercase()),
        })
    }
}
