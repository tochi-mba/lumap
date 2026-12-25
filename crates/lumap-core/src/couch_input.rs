//! Pure state and validation for the Phone Trackpad, Couch Keyboard, and 1-Tap Clipboard Drop.
//!
//! Keeps packet sequencing, 60 Hz coalescing, 0.5 s drag-release timeout, last-touch arbitration
//! across multiple phones, batched UTF-8 keystroke sanitization, rate limiting, and clipboard URL
//! extraction pure and deterministic without OS or UI dependencies.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Maximum phone trackpad packet rate (Hz).
pub const TRACKPAD_MAX_HZ: f64 = 60.0;

/// Minimum interval between coalesced trackpad packets (~60 Hz).
pub const TRACKPAD_MIN_INTERVAL_MS: u64 = 16;

/// Silence duration (ms) after which an active trackpad drag releases automatically.
pub const DRAG_RELEASE_TIMEOUT_MS: u64 = 500;

/// Maximum UTF-8 byte length for a single batched keystroke payload.
pub const MAX_KEY_BATCH_BYTES: usize = 512;

/// Maximum UTF-8 byte length for a single clipboard drop payload.
pub const MAX_CLIPBOARD_BYTES: usize = 4096;

/// Most phones whose packet numbers are remembered at once. A page picks a new id each time it is
/// opened, so without an end to it the list would grow all evening.
pub const MAX_TRACKPAD_CLIENTS: usize = 32;

/// The longest client id taken, in bytes. The page sends a dozen or so.
pub const MAX_CLIENT_ID_BYTES: usize = 128;

/// Default maximum synthetic keystrokes / clipboard bursts permitted per second.
pub const DEFAULT_KEYS_PER_SEC: u32 = 30;

/// Single trackpad gesture packet sent from a Full remote phone (`POST /api/trackpad`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackpadPacket {
    /// Random per-tab client identifier for last-touch arbitration.
    pub client_id: String,
    /// Monotonic per-client packet sequence number.
    pub seq: u64,
    /// Relative pointer X delta in logical screen pixels.
    pub dx: f64,
    /// Relative pointer Y delta in logical screen pixels.
    pub dy: f64,
    /// Two-finger horizontal scroll delta.
    pub scroll_dx: f64,
    /// Two-finger vertical scroll delta.
    pub scroll_dy: f64,
    /// Single tap -> left click.
    pub tap_click: bool,
    /// Two-finger tap -> right click.
    pub right_click: bool,
    /// Hold-to-drag state (`Some(true)` = down, `Some(false)` = up, `None` = unchanged).
    pub drag: Option<bool>,
    /// True to jump the OS pointer onto the visible projector wall display.
    pub bring_to_wall: bool,
    /// Client or server timestamp in milliseconds.
    pub timestamp_ms: u64,
}

/// Resolved trackpad action emitted by [`TrackpadArbiter`] for OS injection.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct TrackpadStep {
    /// True when the packet was accepted as newest from the active phone.
    pub accepted: bool,
    /// Previous drag must be released before applying this step (e.g. another phone took over).
    pub release_prior_drag: bool,
    /// Relative pointer delta `(dx, dy)` in integer pixels.
    pub move_delta: Option<(i32, i32)>,
    /// Scroll delta `(dx, dy)` in integer wheel steps.
    pub scroll_delta: Option<(i32, i32)>,
    /// Button down (`Some(true)`), up (`Some(false)`), or unchanged (`None`).
    pub drag_change: Option<bool>,
    /// Tap left-click requested.
    pub tap_click: bool,
    /// Right-click requested.
    pub right_click: bool,
    /// Move OS pointer onto the visible projector wall display.
    pub bring_to_wall: bool,
}

/// Arbitrates trackpad control across multiple phones with last-touch wins and 0.5 s drag release.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TrackpadArbiter {
    active_client: Option<String>,
    /// The newest packet number of each phone, the one heard last at the back: at most
    /// [`MAX_TRACKPAD_CLIENTS`].
    seen: VecDeque<(String, u64)>,
    drag_held_by: Option<(String, u64)>,
}

impl TrackpadArbiter {
    /// Creates an idle trackpad arbiter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Client id that currently owns the trackpad ("the last one that touched has it").
    #[must_use]
    pub fn active_client(&self) -> Option<&str> {
        self.active_client.as_deref()
    }

    /// True while a drag button is currently held down.
    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.drag_held_by.is_some()
    }

    /// Processes an incoming [`TrackpadPacket`] at `now_ms`.
    pub fn apply_packet(&mut self, pkt: &TrackpadPacket, now_ms: u64) -> TrackpadStep {
        let client = pkt.client_id.trim();
        if client.is_empty() || client.len() > MAX_CLIENT_ID_BYTES {
            return TrackpadStep::default();
        }
        if !self.is_newest(client, pkt.seq) {
            return TrackpadStep::default();
        }

        let mut release_prior_drag = false;
        let switching_owner = self
            .active_client
            .as_deref()
            .is_some_and(|cur| cur != client);
        if switching_owner && self.drag_held_by.take().is_some() {
            release_prior_drag = true;
        }
        self.active_client = Some(client.to_string());

        let mut drag_change = None;
        match pkt.drag {
            Some(true) => {
                if self.drag_held_by.as_ref().is_none_or(|(c, _)| c != client) {
                    drag_change = Some(true);
                }
                self.drag_held_by = Some((client.to_string(), now_ms));
            }
            Some(false) => {
                if self.drag_held_by.take().is_some() {
                    drag_change = Some(false);
                }
            }
            None => {
                if let Some((held_client, ts)) = &mut self.drag_held_by {
                    if held_client == client {
                        *ts = now_ms;
                    }
                }
            }
        }

        let move_delta = finite_nonzero_pair(pkt.dx, pkt.dy);
        let scroll_delta = finite_nonzero_pair(pkt.scroll_dx, pkt.scroll_dy);

        TrackpadStep {
            accepted: true,
            release_prior_drag,
            move_delta,
            scroll_delta,
            drag_change,
            tap_click: pkt.tap_click,
            right_click: pkt.right_click,
            bring_to_wall: pkt.bring_to_wall,
        }
    }

    /// Notes packet `seq` of `client`; false when a newer one of that phone has come already.
    /// The phone heard longest ago is forgotten when there are too many: never the one that has
    /// the trackpad, which is always heard last.
    fn is_newest(&mut self, client: &str, seq: u64) -> bool {
        let at = self.seen.iter().position(|(id, _)| id == client);
        let newest = at.and_then(|i| self.seen.get(i)).map_or(0, |(_, n)| *n);
        if seq <= newest {
            return false;
        }
        let id = at
            .and_then(|i| self.seen.remove(i))
            .map_or_else(|| client.to_string(), |(id, _)| id);
        self.seen.push_back((id, seq));
        while self.seen.len() > MAX_TRACKPAD_CLIENTS {
            self.seen.pop_front();
        }
        true
    }

    /// Checks whether a held drag has been silent for >= [`DRAG_RELEASE_TIMEOUT_MS`] (0.5 s).
    /// Returns `true` when the caller should inject a left-button release.
    pub fn tick_timeout(&mut self, now_ms: u64) -> bool {
        let Some((_, last_ms)) = &self.drag_held_by else {
            return false;
        };
        if now_ms.saturating_sub(*last_ms) >= DRAG_RELEASE_TIMEOUT_MS {
            self.drag_held_by = None;
            return true;
        }
        false
    }

    /// Immediately clears any held drag (e.g. when trackpad permission is turned off).
    pub fn release_all(&mut self) -> bool {
        self.drag_held_by.take().is_some()
    }
}

fn finite_nonzero_pair(x: f64, y: f64) -> Option<(i32, i32)> {
    let ix = if x.is_finite() {
        x.round().clamp(-4000.0, 4000.0) as i32
    } else {
        0
    };
    let iy = if y.is_finite() {
        y.round().clamp(-4000.0, 4000.0) as i32
    } else {
        0
    };
    (ix != 0 || iy != 0).then_some((ix, iy))
}

/// Destination for Couch Keyboard typing or Clipboard Drop.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KeyboardTarget {
    /// Synthetic OS keyboard injection into the focused window on the computer.
    #[default]
    ActiveWindow,
    /// Internal lumap target: Cast URL input field.
    CastUrl {
        /// Optional target surface id.
        #[serde(default)]
        surface_id: Option<String>,
    },
    /// Internal lumap target: Memory Pin note on a surface.
    MemoryPin {
        /// Surface id for the note.
        surface_id: String,
    },
    /// Internal lumap target: Message Board widget text.
    MessageBoard {
        /// Optional Message Board source id.
        #[serde(default)]
        source_id: Option<String>,
    },
    /// Internal lumap target: AI Companion One-Box prompt.
    CompanionOneBox,
}

impl KeyboardTarget {
    /// True only when typing requires OS-level `SendInput` keyboard injection.
    #[must_use]
    pub const fn requires_os_injection(&self) -> bool {
        matches!(self, Self::ActiveWindow)
    }

    /// Clear target banner text shown in the Couch Keyboard drawer.
    #[must_use]
    pub fn banner_label(&self) -> &'static str {
        match self {
            Self::ActiveWindow => "Typing into: Active window",
            Self::CastUrl { .. } => "Typing into: Cast URL",
            Self::MemoryPin { .. } => "Typing into: Memory Pin",
            Self::MessageBoard { .. } => "Typing into: Message Board",
            Self::CompanionOneBox => "Typing into: Companion",
        }
    }
}

/// Ergonomic special navigation/editing keys offered as >= 44x44 px pills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CouchKeyName {
    /// Enter / Return.
    Enter,
    /// Backspace.
    Backspace,
    /// Tab.
    Tab,
    /// Escape.
    Esc,
    /// Space bar.
    Space,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
}

impl CouchKeyName {
    /// Every special key pill in display order.
    pub const ALL: [Self; 9] = [
        Self::Enter,
        Self::Backspace,
        Self::Tab,
        Self::Esc,
        Self::Space,
        Self::Left,
        Self::Right,
        Self::Up,
        Self::Down,
    ];

    /// Wire slug (`"enter"`, `"backspace"`, ...).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Backspace => "backspace",
            Self::Tab => "tab",
            Self::Esc => "esc",
            Self::Space => "space",
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// Button text shown on the key pill.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Enter => "Enter",
            Self::Backspace => "Backspace",
            Self::Tab => "Tab",
            Self::Esc => "Esc",
            Self::Space => "Space",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Up => "Up",
            Self::Down => "Down",
        }
    }

    /// Parses a special key name case-insensitively.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "enter" | "return" => Some(Self::Enter),
            "backspace" | "bksp" => Some(Self::Backspace),
            "tab" => Some(Self::Tab),
            "esc" | "escape" => Some(Self::Esc),
            "space" | " " => Some(Self::Space),
            "left" | "arrowleft" => Some(Self::Left),
            "right" | "arrowright" => Some(Self::Right),
            "up" | "arrowup" => Some(Self::Up),
            "down" | "arrowdown" => Some(Self::Down),
            _ => None,
        }
    }
}

/// Incoming keystroke batch or clipboard drop from the phone Couch Keyboard.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeystrokeBatch {
    /// Batched UTF-8 text (typing/dictation or pasted clipboard text).
    pub text: Option<String>,
    /// Optional special key pill press (`Enter`, `Backspace`, etc.).
    pub special_key: Option<CouchKeyName>,
    /// Where this text should go (`ActiveWindow` or an internal lumap target).
    pub target: KeyboardTarget,
    /// True when sent from the 1-Tap Clipboard Drop button.
    pub is_clipboard: bool,
}

/// Validated, sanitized payload ready for OS injection or internal routing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedKeyInput {
    /// Cleaned UTF-8 text (empty when only a special key was pressed).
    pub text: String,
    /// Optional special key press.
    pub special_key: Option<CouchKeyName>,
    /// Destination target.
    pub target: KeyboardTarget,
    /// First safe `http://` or `https://` URL detected inside clipboard text, if any.
    pub detected_url: Option<String>,
}

impl KeystrokeBatch {
    /// Sanitizes control characters, validates UTF-8 length caps, and detects castable URLs.
    pub fn validate_and_sanitize(&self) -> Result<SanitizedKeyInput, String> {
        let max_bytes = if self.is_clipboard {
            MAX_CLIPBOARD_BYTES
        } else {
            MAX_KEY_BATCH_BYTES
        };
        let raw = self.text.as_deref().unwrap_or("");
        if raw.len() > max_bytes {
            return Err(format!(
                "Text is too long ({} bytes; max {max_bytes}).",
                raw.len()
            ));
        }
        let cleaned: String = raw
            .chars()
            .filter(|&c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
            .collect();
        if cleaned.is_empty() && self.special_key.is_none() {
            return Err("Nothing to type or send.".into());
        }
        let detected_url = if self.is_clipboard || !cleaned.is_empty() {
            extract_first_castable_url(&cleaned)
        } else {
            None
        };
        Ok(SanitizedKeyInput {
            text: cleaned,
            special_key: self.special_key,
            target: self.target.clone(),
            detected_url,
        })
    }
}

/// Sliding 1-second rate limiter preventing slow Wi-Fi bursts from flooding OS key injection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRateLimiter {
    max_per_sec: usize,
    timestamps_ms: VecDeque<u64>,
}

impl Default for KeyRateLimiter {
    fn default() -> Self {
        Self::new(DEFAULT_KEYS_PER_SEC as usize)
    }
}

impl KeyRateLimiter {
    /// Creates a rate limiter allowing up to `max_per_sec` operations in any 1000 ms window.
    #[must_use]
    pub fn new(max_per_sec: usize) -> Self {
        Self {
            max_per_sec: max_per_sec.max(1),
            timestamps_ms: VecDeque::new(),
        }
    }

    /// Attempts to consume `units` tokens at `now_ms`. Returns `Err` when rate-limited.
    pub fn try_acquire(&mut self, units: usize, now_ms: u64) -> Result<(), String> {
        let cutoff = now_ms.saturating_sub(1000);
        while self.timestamps_ms.front().is_some_and(|&t| t <= cutoff) {
            self.timestamps_ms.pop_front();
        }
        let cost = units.clamp(1, self.max_per_sec);
        if self.timestamps_ms.len() + cost > self.max_per_sec {
            return Err("Slow down: too many keys sent at once.".into());
        }
        for _ in 0..cost {
            self.timestamps_ms.push_back(now_ms);
        }
        Ok(())
    }
}

/// Validates and sanitizes a single candidate URL (`http://` or `https://` only).
#[must_use]
pub fn sanitize_clipboard_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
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

/// Extracts all sanitized `http://` / `https://` URLs embedded inside `text`.
#[must_use]
pub fn extract_and_sanitize_urls(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| {
            matches!(
                c,
                '.' | '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';' | '"' | '\''
            )
        });
        let cleaned = cleaned.trim_end_matches('.');
        if let Some(url) = sanitize_clipboard_url(cleaned) {
            if !out.contains(&url) {
                out.push(url);
            }
        }
    }
    out
}

/// Extracts the first sanitized `http://` / `https://` URL inside `text`, if any.
#[must_use]
pub fn extract_first_castable_url(text: &str) -> Option<String> {
    extract_and_sanitize_urls(text).into_iter().next()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_that_keeps_naming_itself_anew_does_not_fill_the_memory() {
        let packet = |id: String, seq| TrackpadPacket {
            client_id: id,
            seq,
            ..TrackpadPacket::default()
        };
        let mut arbiter = TrackpadArbiter::new();
        for i in 0..5_000 {
            assert!(
                arbiter
                    .apply_packet(&packet(format!("tab-{i}"), 7), i)
                    .accepted
            );
        }
        assert_eq!(arbiter.seen.len(), MAX_TRACKPAD_CLIENTS);
        // The last ones are still known, so a late packet of theirs is still passed over.
        assert!(
            !arbiter
                .apply_packet(&packet("tab-4999".into(), 6), 1)
                .accepted
        );
        assert!(
            !arbiter
                .apply_packet(&packet("tab-4980".into(), 7), 1)
                .accepted
        );
        assert_eq!(arbiter.active_client(), Some("tab-4999"));
        // A phone in use among many others is never forgotten.
        for i in 0..200 {
            assert!(
                arbiter
                    .apply_packet(&packet("mine".into(), 10 + i), i)
                    .accepted
            );
            arbiter.apply_packet(&packet(format!("other-{i}"), 1), i);
        }
        assert!(!arbiter.apply_packet(&packet("mine".into(), 12), 1).accepted);
        // Nor is a name of any length kept.
        let long = "x".repeat(MAX_CLIENT_ID_BYTES + 1);
        assert!(!arbiter.apply_packet(&packet(long, 1), 1).accepted);
        assert_eq!(arbiter.seen.len(), MAX_TRACKPAD_CLIENTS);
    }

    #[test]
    fn trackpad_arbiter_handles_last_touch_seq_and_half_second_drag_timeout() {
        let mut arb = TrackpadArbiter::new();

        // Phone A starts dragging at t=1000.
        let s1 = arb.apply_packet(
            &TrackpadPacket {
                client_id: "phone-a".into(),
                seq: 1,
                dx: 12.0,
                dy: -4.0,
                drag: Some(true),
                ..Default::default()
            },
            1000,
        );
        assert!(s1.accepted);
        assert_eq!(s1.move_delta, Some((12, -4)));
        assert_eq!(s1.drag_change, Some(true));
        assert!(arb.is_dragging());

        // Stale out-of-order seq is dropped.
        let stale = arb.apply_packet(
            &TrackpadPacket {
                client_id: "phone-a".into(),
                seq: 1,
                dx: 50.0,
                ..Default::default()
            },
            1016,
        );
        assert!(!stale.accepted);

        // Phone B touches while Phone A was dragging -> last touch wins and releases A's drag.
        let s2 = arb.apply_packet(
            &TrackpadPacket {
                client_id: "phone-b".into(),
                seq: 1,
                dx: 5.0,
                dy: 2.0,
                ..Default::default()
            },
            1050,
        );
        assert!(s2.accepted);
        assert!(s2.release_prior_drag);
        assert_eq!(arb.active_client(), Some("phone-b"));
        assert!(!arb.is_dragging());

        // Phone B starts a drag and goes silent (phone sleeps): releases after 500 ms.
        arb.apply_packet(
            &TrackpadPacket {
                client_id: "phone-b".into(),
                seq: 2,
                drag: Some(true),
                ..Default::default()
            },
            2000,
        );
        assert!(!arb.tick_timeout(2400));
        assert!(arb.tick_timeout(2500));
        assert!(!arb.is_dragging());
    }

    #[test]
    fn keystroke_batch_sanitizes_limits_and_extracts_safe_urls() {
        let batch = KeystrokeBatch {
            text: Some("Check out https://youtu.be/dQw4w9WgXcQ.\x00".into()),
            special_key: Some(CouchKeyName::Enter),
            target: KeyboardTarget::ActiveWindow,
            is_clipboard: true,
        };
        let san = batch.validate_and_sanitize().unwrap();
        assert!(!san.text.contains('\0'));
        assert_eq!(
            san.detected_url.as_deref(),
            Some("https://youtu.be/dQw4w9WgXcQ")
        );
        assert!(KeyboardTarget::ActiveWindow.requires_os_injection());
        assert!(!KeyboardTarget::CastUrl { surface_id: None }.requires_os_injection());
        assert_eq!(
            KeyboardTarget::ActiveWindow.banner_label(),
            "Typing into: Active window"
        );

        // Unsafe URLs are never extracted.
        assert_eq!(
            extract_first_castable_url("javascript:alert(1) data:text/html,hi file:///c:/x"),
            None
        );
        assert_eq!(
            extract_first_castable_url("Look: (https://example.com/watch?v=1)."),
            Some("https://example.com/watch?v=1".into())
        );

        // Oversized keystroke batch is rejected cleanly.
        let too_big = KeystrokeBatch {
            text: Some("a".repeat(MAX_KEY_BATCH_BYTES + 1)),
            ..Default::default()
        };
        assert!(too_big.validate_and_sanitize().is_err());
    }

    #[test]
    fn key_rate_limiter_enforces_per_second_budget() {
        let mut lim = KeyRateLimiter::new(5);
        assert!(lim.try_acquire(3, 1000).is_ok());
        assert!(lim.try_acquire(2, 1200).is_ok());
        assert!(lim.try_acquire(1, 1500).is_err());
        assert!(lim.try_acquire(1, 2001).is_ok());
    }
}
