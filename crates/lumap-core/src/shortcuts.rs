//! Scoped, revocable room shortcut registry for NFC stickers, Apple Shortcuts,
//! Android Routines, and one-tap home-screen bookmarks.
//!
//! Each [`RoomShortcut`] holds its own revocable `secret_token` and authorizes
//! strictly one [`ShortcutTarget`] action. A physical NFC tag never carries or
//! grants the host's master, show, or settings token.

use crate::project::Project;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Key used to persist room shortcuts in `Project::extra` without bumping `SCHEMA_VERSION`.
pub const ROOM_SHORTCUTS_KEY: &str = "room_shortcuts";

/// Default anti-bounce cooldown in milliseconds (prevents double-taps when hovering over an NFC tag).
pub const DEFAULT_SHORTCUT_RATE_LIMIT_MS: u64 = 1500;

/// Minimum configurable anti-bounce cooldown in milliseconds.
pub const MIN_SHORTCUT_RATE_LIMIT_MS: u64 = 250;

/// Maximum configurable anti-bounce cooldown in milliseconds.
pub const MAX_SHORTCUT_RATE_LIMIT_MS: u64 = 60_000;

static SECRET_SEQ: AtomicU64 = AtomicU64::new(1);

fn default_true() -> bool {
    true
}

fn default_rate_limit_ms() -> u64 {
    DEFAULT_SHORTCUT_RATE_LIMIT_MS
}

/// Single room action authorized by a [`RoomShortcut`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum ShortcutTarget {
    /// Recall a saved custom Atmosphere by id.
    RecallAtmosphere(String),
    /// Fire a show cue by id, or the next cue when `None`.
    CueGo(Option<String>),
    /// Toggle Ambient Focus / Do Not Disturb mode.
    ToggleFocus,
    /// Enable (`true`) or disable (`false`) Evening Wind-Down.
    SetWindDown(bool),
    /// Toggle room blackout.
    ToggleBlackout,
    /// Toggle night orientation path-light sliver (and wake from stillness sleep).
    PathLight,
    /// Trigger an interactive wall button by id.
    TriggerWallButton(String),
}

impl ShortcutTarget {
    /// Short snake-case kind slug for HTTP payloads and UI selectors.
    #[must_use]
    pub const fn slug(&self) -> &'static str {
        match self {
            Self::RecallAtmosphere(_) => "recall_atmosphere",
            Self::CueGo(_) => "cue_go",
            Self::ToggleFocus => "toggle_focus",
            Self::SetWindDown(_) => "set_wind_down",
            Self::ToggleBlackout => "toggle_blackout",
            Self::PathLight => "path_light",
            Self::TriggerWallButton(_) => "trigger_wall_button",
        }
    }

    /// Plain-English summary of what this shortcut fires.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::RecallAtmosphere(id) => format!("Recall Atmosphere ({id})"),
            Self::CueGo(Some(id)) => format!("Go cue ({id})"),
            Self::CueGo(None) => "Next cue (GO)".to_string(),
            Self::ToggleFocus => "Toggle Focus mode".to_string(),
            Self::SetWindDown(true) => "Start Evening wind-down".to_string(),
            Self::SetWindDown(false) => "End Evening wind-down".to_string(),
            Self::ToggleBlackout => "Toggle Blackout".to_string(),
            Self::PathLight => "Path light".to_string(),
            Self::TriggerWallButton(id) => format!("Wall button ({id})"),
        }
    }

    /// Returns a cleaned target with trimmed identifiers.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        match self {
            Self::RecallAtmosphere(id) => Self::RecallAtmosphere(id.trim().to_string()),
            Self::CueGo(id) => Self::CueGo(
                id.as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
            ),
            Self::TriggerWallButton(id) => Self::TriggerWallButton(id.trim().to_string()),
            other => other.clone(),
        }
    }

    /// True when required target identifiers are non-empty.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        match self {
            Self::RecallAtmosphere(id) | Self::TriggerWallButton(id) => !id.trim().is_empty(),
            _ => true,
        }
    }
}

/// Scoped, revocable room shortcut bound to a single [`ShortcutTarget`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomShortcut {
    /// Stable URL-safe slug identifier (`"welcome-home"`, `"bedtime"`).
    pub id: String,
    /// Human-friendly label shown in desktop, phone, and home-screen icons.
    pub label: String,
    /// Scoped secret token required by `/go/<id>?k=<secret>` and `POST /api/shortcut/<id>`.
    /// This computer's: no show file holds it ([`crate::private_keys`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub secret_token: String,
    /// Single room action this shortcut is allowed to fire.
    pub target: ShortcutTarget,
    /// When `false`, the shortcut is revoked/disabled and all triggers are rejected.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Anti-bounce cooldown in milliseconds (default `1500`).
    #[serde(default = "default_rate_limit_ms")]
    pub rate_limit_ms: u64,
}

impl Default for RoomShortcut {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            secret_token: String::new(),
            target: ShortcutTarget::ToggleFocus,
            enabled: true,
            rate_limit_ms: DEFAULT_SHORTCUT_RATE_LIMIT_MS,
        }
    }
}

impl RoomShortcut {
    /// Clamps `rate_limit_ms`, trims strings, and sanitizes `target`.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let label = self.label.trim().to_string();
        let id = sanitize_slug(&self.id);
        let rate_limit_ms = if self.rate_limit_ms == 0 {
            DEFAULT_SHORTCUT_RATE_LIMIT_MS
        } else {
            self.rate_limit_ms
                .clamp(MIN_SHORTCUT_RATE_LIMIT_MS, MAX_SHORTCUT_RATE_LIMIT_MS)
        };
        Self {
            id: if id.is_empty() {
                "shortcut".to_string()
            } else {
                id
            },
            label: if label.is_empty() {
                "Room shortcut".to_string()
            } else {
                label
            },
            secret_token: self.secret_token.trim().to_string(),
            target: self.target.sanitised(),
            enabled: self.enabled,
            rate_limit_ms,
        }
    }
}

/// Sanitizes arbitrary text into a lowercase URL-safe slug.
#[must_use]
pub fn sanitize_slug(raw: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = true;
    for ch in raw.trim().chars().take(48) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    slug.trim_matches('-').to_string()
}

/// Generates a unique slug id derived from `label` that does not collide with `existing`.
#[must_use]
pub fn fresh_shortcut_id(existing: &[RoomShortcut], label: &str) -> String {
    let base = sanitize_slug(label);
    let base = if base.is_empty() {
        "shortcut".to_string()
    } else {
        base
    };
    if !existing.iter().any(|s| s.id == base) {
        return base;
    }
    let mut idx = 2usize;
    loop {
        let cand = format!("{base}-{idx}");
        if !existing.iter().any(|s| s.id == cand) {
            return cand;
        }
        idx += 1;
    }
}

/// Generates a fresh 32-character hex scoped secret token for a shortcut.
#[must_use]
pub fn fresh_shortcut_secret() -> String {
    let seq = SECRET_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1_u128, |d| d.as_nanos());
    let hi = mix_hash(seq, nanos);
    let lo = mix_hash(seq.wrapping_add(0x9E37_79B9_7F4A_7C15), nanos ^ 0xA5A5_5A5A);
    format!("{hi:016x}{lo:016x}")
}

fn mix_hash(seq: u64, nanos: u128) -> u64 {
    let rs = RandomState::new();
    let mut h = rs.build_hasher();
    h.write_u64(seq);
    h.write_u128(nanos);
    h.finish()
}

/// Constant-time equality comparison for secret byte slices.
#[must_use]
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// Verifies that `shortcut` is enabled, has a non-empty secret, and matches `candidate`
/// in constant time.
#[must_use]
pub fn verify_shortcut_secret(shortcut: &RoomShortcut, candidate: &str) -> bool {
    let trimmed = candidate.trim();
    if !shortcut.enabled || shortcut.secret_token.is_empty() || trimmed.is_empty() {
        return false;
    }
    ct_eq(shortcut.secret_token.as_bytes(), trimmed.as_bytes())
}

/// Returns `true` when enough cooldown time (`rate_limit_ms`) has elapsed since `last_fired_ms`.
#[must_use]
pub fn cooldown_elapsed(last_fired_ms: Option<u64>, now_ms: u64, rate_limit_ms: u64) -> bool {
    let Some(prev) = last_fired_ms else {
        return true;
    };
    let effective = if rate_limit_ms == 0 {
        DEFAULT_SHORTCUT_RATE_LIMIT_MS
    } else {
        rate_limit_ms
    };
    now_ms.saturating_sub(prev) >= effective
}

/// Reads persisted [`RoomShortcut`] entries from a TOML extra table.
#[must_use]
pub fn read_room_shortcuts_from_table(table: &toml::Table) -> Vec<RoomShortcut> {
    let Some(val) = table.get(ROOM_SHORTCUTS_KEY) else {
        return Vec::new();
    };
    val.clone()
        .try_into::<Vec<RoomShortcut>>()
        .unwrap_or_default()
}

/// Writes [`RoomShortcut`] entries into a TOML extra table (removing the key when empty).
pub fn write_room_shortcuts_to_table(table: &mut toml::Table, list: &[RoomShortcut]) {
    if list.is_empty() {
        table.remove(ROOM_SHORTCUTS_KEY);
    } else if let Ok(val) = toml::Value::try_from(list) {
        table.insert(ROOM_SHORTCUTS_KEY.to_string(), val);
    }
}

/// Reads persisted [`RoomShortcut`] entries from `project.extra`.
#[must_use]
pub fn read_room_shortcuts(project: &Project) -> Vec<RoomShortcut> {
    read_room_shortcuts_from_table(&project.extra)
}

/// Writes [`RoomShortcut`] entries into `project.extra` without bumping `SCHEMA_VERSION`.
pub fn write_room_shortcuts(project: &mut Project, list: &[RoomShortcut]) {
    write_room_shortcuts_to_table(&mut project.extra, list);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    #[test]
    fn shortcuts_persist_in_project_extra_without_bumping_schema_version() {
        let mut proj = demo_project();
        let ver = proj.schema_version;
        let secret = fresh_shortcut_secret();
        assert_eq!(secret.len(), 32);
        assert_ne!(secret, fresh_shortcut_secret());

        let item = RoomShortcut {
            id: fresh_shortcut_id(&[], "Welcome Home"),
            label: "Welcome Home".into(),
            secret_token: secret.clone(),
            target: ShortcutTarget::RecallAtmosphere("welcome".into()),
            enabled: true,
            rate_limit_ms: DEFAULT_SHORTCUT_RATE_LIMIT_MS,
        };
        assert_eq!(item.id, "welcome-home");
        write_room_shortcuts(&mut proj, std::slice::from_ref(&item));

        let saved = proj.to_toml().unwrap();
        let loaded = Project::from_toml(&saved).unwrap();
        assert_eq!(loaded.schema_version, ver);
        // The key is this computer's: the file holds the shortcut without it.
        assert!(!saved.contains(&secret) && !saved.contains("secret_token"));
        let without = RoomShortcut {
            secret_token: String::new(),
            ..item
        };
        assert_eq!(read_room_shortcuts(&loaded), vec![without]);
    }

    #[test]
    fn secret_verification_and_cooldown_reject_bad_or_revoked_or_bounced_taps() {
        let mut sc = RoomShortcut {
            id: "focus".into(),
            label: "Focus / DND".into(),
            secret_token: "abc123token".into(),
            target: ShortcutTarget::ToggleFocus,
            enabled: true,
            rate_limit_ms: 1500,
        };
        assert!(verify_shortcut_secret(&sc, "abc123token"));
        assert!(!verify_shortcut_secret(&sc, "wrong"));
        assert!(!verify_shortcut_secret(&sc, ""));

        sc.enabled = false;
        assert!(!verify_shortcut_secret(&sc, "abc123token"));

        assert!(cooldown_elapsed(None, 1000, 1500));
        assert!(!cooldown_elapsed(Some(1000), 2000, 1500));
        assert!(cooldown_elapsed(Some(1000), 2500, 1500));
    }
}
