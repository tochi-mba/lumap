//! Per-phone player seat types, controller pad kinds, and monotonic packet sequence guard.

use super::players::player_rgb;
use super::GameKind;
use serde::{Deserialize, Serialize};

/// Which touch pad layout a phone draws for the running built-in game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadKind {
    /// Horizontal paddle drag bar and Launch button (Room Breaker).
    #[default]
    Paddle,
    /// Two-dimensional touch pad and action button (Light Chase, Cool Wall, Paint, Mote, Echo).
    Stick,
    /// Rhythm / action tap pad with optional lane steering (Beat Catch, Pass it on).
    Tap,
}

impl PadKind {
    /// Touch pad kind requested by `kind`.
    #[must_use]
    pub const fn for_game(kind: GameKind) -> Self {
        match kind {
            GameKind::RoomBreaker => Self::Paddle,
            GameKind::BeatCatch | GameKind::PassItOn => Self::Tap,
            GameKind::LightChase
            | GameKind::EchoTheRoom
            | GameKind::CoolWall
            | GameKind::PaintTheRoom
            | GameKind::MoteFetch
            | GameKind::OwnGame => Self::Stick,
        }
    }

    /// Wire slug (`"paddle"`, `"stick"`, `"tap"`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Paddle => "paddle",
            Self::Stick => "stick",
            Self::Tap => "tap",
        }
    }

    /// Parses a pad kind slug case-insensitively.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "paddle" => Some(Self::Paddle),
            "stick" => Some(Self::Stick),
            "tap" => Some(Self::Tap),
            _ => None,
        }
    }

    /// True when the game uses vertical steering (`steer_y` / `pointer_y`).
    #[must_use]
    pub const fn has_vertical(self, kind: GameKind) -> bool {
        let _ = self;
        kind.goes_up_and_down()
    }
}

/// Role held by a joined phone inside a game lobby.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatRole {
    /// First joined phone or `Full` controller: may advance, pick next game, restart, or set difficulty.
    Host,
    /// Active player in seats `1..=MAX_PLAYERS`.
    #[default]
    Player,
    /// Spectator/crowd participant when all player seats (`> 8`) are taken.
    Crowd,
}

impl SeatRole {
    /// Wire slug (`"host"`, `"player"`, `"crowd"`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Player => "player",
            Self::Crowd => "crowd",
        }
    }
}

/// Snapshot of a joined phone's seat for the wire protocol and desktop UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhoneSeatInfo {
    /// 1-based player seat (`1..=8`), or `0` when in Crowd overflow.
    pub seat: u8,
    /// Seat role (`host`, `player`, or `crowd`).
    pub role: SeatRole,
    /// Assigned player RGB colour (`player_rgb(seat)`).
    pub rgb: [u8; 3],
    /// Lowercase `#rrggbb` hex string for phone UI theming.
    pub hex_color: String,
    /// Touch pad kind requested by the active game.
    pub pad_kind: PadKind,
    /// Whether this phone has host authority for round controls.
    pub is_host: bool,
    /// Current round score if playing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
    /// True when the phone missed heartbeats for `>= 3.0 s`.
    #[serde(default)]
    pub away: bool,
    /// Human-readable label (`"Player 1"` or `"Crowd"`).
    pub label: String,
}

/// Result returned to a phone when it joins the game via `POST /api/game/join`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinOutcome {
    /// 1-based player seat (`1..=8`), or `0` when overflowed into Crowd.
    pub seat: u8,
    /// Assigned role (`host`, `player`, or `crowd`).
    pub role: SeatRole,
    /// Assigned RGB colour (`[160, 170, 180]` for Crowd).
    pub rgb: [u8; 3],
    /// Lowercase `#rrggbb` hex colour.
    pub hex_color: String,
    /// Touch pad kind for the active game.
    pub pad_kind: PadKind,
    /// True if this phone holds host authority.
    pub is_host: bool,
    /// True when player seats were full (`> MAX_PLAYERS`) and the phone joined Crowd instead.
    pub overflowed_to_crowd: bool,
}

/// Monotonic sequence counter guard so stale or out-of-order game input packets never
/// overwrite newer ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeqGuard {
    last_seq: u64,
    has_seen: bool,
}

impl SeqGuard {
    /// Creates an empty sequence guard ready for the first packet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_seq: 0,
            has_seen: false,
        }
    }

    /// Validates an incoming optional `seq` number. Returns `true` and advances the watermark
    /// when fresh; returns `false` for stale or duplicate sequence numbers.
    pub fn accept(&mut self, seq: Option<u64>) -> bool {
        match seq {
            Some(n) => {
                if self.has_seen && n <= self.last_seq {
                    return false;
                }
                self.last_seq = n;
                self.has_seen = true;
                true
            }
            None => !self.has_seen,
        }
    }

    /// Latest accepted sequence number (`0` before any sequenced packet arrives).
    #[must_use]
    pub const fn last_seq(&self) -> u64 {
        self.last_seq
    }

    /// Resets the sequence watermark (for example, on round restart).
    pub fn reset(&mut self) {
        self.last_seq = 0;
        self.has_seen = false;
    }
}

/// Formats `[r, g, b]` as lowercase `#rrggbb`.
#[must_use]
pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Player colour for 1-based `seat`, or neutral slate `[148, 163, 184]` for Crowd (`0`).
#[must_use]
pub fn seat_rgb(seat: u8) -> [u8; 3] {
    if seat == 0 {
        [148, 163, 184]
    } else {
        player_rgb(seat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_kinds_match_games_and_parse() {
        assert_eq!(PadKind::for_game(GameKind::RoomBreaker), PadKind::Paddle);
        assert_eq!(PadKind::for_game(GameKind::BeatCatch), PadKind::Tap);
        assert_eq!(PadKind::for_game(GameKind::PassItOn), PadKind::Tap);
        assert_eq!(PadKind::for_game(GameKind::LightChase), PadKind::Stick);
        assert_eq!(PadKind::for_game(GameKind::CoolWall), PadKind::Stick);
        assert_eq!(PadKind::for_game(GameKind::PaintTheRoom), PadKind::Stick);
        assert_eq!(PadKind::for_game(GameKind::MoteFetch), PadKind::Stick);
        assert_eq!(PadKind::for_game(GameKind::EchoTheRoom), PadKind::Stick);
        assert!(!PadKind::Paddle.has_vertical(GameKind::RoomBreaker));
        assert!(PadKind::Stick.has_vertical(GameKind::LightChase));
        for kind in [PadKind::Paddle, PadKind::Stick, PadKind::Tap] {
            assert_eq!(PadKind::parse(kind.slug()), Some(kind));
        }
        assert_eq!(PadKind::parse("unknown"), None);
    }

    #[test]
    fn seq_guard_rejects_stale_and_duplicate_packets() {
        let mut guard = SeqGuard::new();
        assert!(guard.accept(Some(1)));
        assert_eq!(guard.last_seq(), 1);
        assert!(guard.accept(Some(4)));
        assert!(!guard.accept(Some(3)), "stale packet rejected");
        assert!(!guard.accept(Some(4)), "duplicate packet rejected");
        assert!(
            !guard.accept(None),
            "unsequenced packet rejected once seq started"
        );
        assert!(guard.accept(Some(5)));
        guard.reset();
        assert!(guard.accept(Some(0)));
        assert!(!guard.accept(Some(0)));
        assert!(guard.accept(Some(1)));
    }

    #[test]
    fn seat_colours_format_as_hex() {
        assert_eq!(rgb_to_hex(seat_rgb(1)), "#e86f2c");
        assert_eq!(rgb_to_hex(seat_rgb(2)), "#38bdf8");
        assert_eq!(rgb_to_hex(seat_rgb(0)), "#94a3b8");
    }
}
