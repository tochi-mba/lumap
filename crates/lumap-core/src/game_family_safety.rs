//! Family-friendly game launcher rules, camera-hand start hold, canonical labels, and eased
//! win-glow routed through the single shared output limiter (`games-family-launcher-hands-and-flashing`).
//!
//! Enforces Decision D7 without creating a second flash limiter: every win-glow luminance step
//! passes straight through [`crate::made::safety::FlashLimiter`].

use crate::made::safety::{FlashLimiter, FlashReading};

/// Quiet footer link holding developer/Spout integrations off the family tile row.
pub const FOR_DEVELOPERS_LABEL: &str = "For developers";

/// Family alternative offered when no controller is connected.
pub const USE_PHONE_LABEL: &str = "Use your phone";

/// Second family alternative offered when no controller is connected.
pub const USE_HANDS_LABEL: &str = "Use your hands";

/// Single canonical button label for leaving a game (replaces mixed `"Exit to wall"`).
pub const END_GAME_LABEL: &str = "End the game";

/// Hold time (seconds) required for a camera hand hovering on START to trigger start/restart.
pub const HAND_START_HOLD_SECS: f64 = 0.8;

/// Soft peak glow level for winning a round (never floods the whole wall full white).
pub const MAX_WIN_GLOW: f64 = 0.55;

/// Ease-in duration for a round-win glow (seconds).
pub const WIN_EASE_IN_SECS: f64 = 0.6;

/// Ease-out duration for a round-win glow (seconds).
pub const WIN_EASE_OUT_SECS: f64 = 1.4;

/// Whether a launcher tile belongs in the family row or behind **For developers**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LauncherAudience {
    /// Playable family game shown as a main tile.
    Family,
    /// Technical integration (Spout, OSC kit, custom engine) kept behind the footer link.
    Developer,
}

/// Entry displayed inside the game launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherTile {
    /// Stable identifier.
    pub id: String,
    /// Tile label.
    pub title: String,
    /// Family row vs quiet developer link.
    pub audience: LauncherAudience,
}

/// Result of splitting launcher entries so family tiles never mix with developer tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherSplit<'a> {
    /// Tiles shown on the main family grid.
    pub family_tiles: Vec<&'a LauncherTile>,
    /// Items tucked under the quiet [`FOR_DEVELOPERS_LABEL`] footer link.
    pub developer_links: Vec<&'a LauncherTile>,
}

/// Separates family game tiles from developer integrations.
#[must_use]
pub fn split_launcher_tiles(tiles: &[LauncherTile]) -> LauncherSplit<'_> {
    let mut family_tiles = Vec::new();
    let mut developer_links = Vec::new();
    for tile in tiles {
        match tile.audience {
            LauncherAudience::Family => family_tiles.push(tile),
            LauncherAudience::Developer => developer_links.push(tile),
        }
    }
    LauncherSplit {
        family_tiles,
        developer_links,
    }
}

/// Plain family options offered when zero hardware controllers are connected.
#[must_use]
pub const fn no_controller_options() -> [&'static str; 2] {
    [USE_PHONE_LABEL, USE_HANDS_LABEL]
}

/// Primary input mode driving the wall's start prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerInputMode {
    /// Camera hand pointer (`"Hold your hand on START"`).
    CameraHands,
    /// Phone remote web seat.
    Phone,
    /// Physical game controller.
    Controller,
    /// Keyboard fallback.
    Keyboard,
}

/// Returns the wall start line matching who is actually playing.
#[must_use]
pub const fn start_prompt_for(mode: PlayerInputMode) -> &'static str {
    match mode {
        PlayerInputMode::CameraHands => "Hold your hand on START",
        PlayerInputMode::Phone => "Tap Start on your phone",
        PlayerInputMode::Controller => "Press A / X to start",
        PlayerInputMode::Keyboard => "Press Space to start",
    }
}

/// Canonical short player tag shared across the wall and scoreboard (`"P1"`, `"P2"`, ...).
#[must_use]
pub fn player_short_label(seat_1_based: u8) -> String {
    format!("P{}", seat_1_based.max(1))
}

/// Dwell gate letting a camera hand start or restart by hovering over START.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HandStartHold {
    elapsed_secs: f64,
    fired: bool,
}

impl HandStartHold {
    /// Creates a fresh idle dwell gate.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            elapsed_secs: 0.0,
            fired: false,
        }
    }

    /// Progress fraction (`0.0..=1.0`) for drawing a smooth fill ring on START.
    #[must_use]
    pub fn progress(self) -> f64 {
        (self.elapsed_secs / HAND_START_HOLD_SECS).clamp(0.0, 1.0)
    }

    /// Advances the dwell timer; returns `true` on the single step where START triggers.
    pub fn update(&mut self, hand_over_start: bool, dt_secs: f64) -> bool {
        if !hand_over_start {
            self.elapsed_secs = 0.0;
            self.fired = false;
            return false;
        }
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.25)
        } else {
            0.0
        };
        self.elapsed_secs = (self.elapsed_secs + dt).min(HAND_START_HOLD_SECS * 2.0);
        if !self.fired && self.elapsed_secs >= HAND_START_HOLD_SECS {
            self.fired = true;
            return true;
        }
        false
    }
}

/// Eased round-win glow routed through the single shared [`FlashLimiter`] (Decision D7).
#[derive(Debug, Clone, Default)]
pub struct WinGlow {
    active: bool,
    elapsed_secs: f64,
    limiter: FlashLimiter,
}

impl WinGlow {
    /// Creates an idle win glow backed by the shared D7 limiter.
    #[must_use]
    pub fn new() -> Self {
        Self {
            active: false,
            elapsed_secs: 0.0,
            limiter: FlashLimiter::new(),
        }
    }

    /// Starts a soft eased win glow (never jumps straight to full white).
    pub fn trigger(&mut self) {
        self.active = true;
        self.elapsed_secs = 0.0;
    }

    /// Immediately resets the glow and limiter (for Blackout or game stop).
    pub fn reset(&mut self) {
        self.active = false;
        self.elapsed_secs = 0.0;
        self.limiter.reset();
    }

    /// Advances the eased glow at explicit caller time `now_secs` and returns the D7-limited
    /// brightness reading.
    pub fn step(&mut self, now_secs: f64, dt_secs: f64, blackout: bool) -> FlashReading {
        if blackout || !self.active {
            return self.limiter.limit_brightness(now_secs, 0.0);
        }
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.5)
        } else {
            0.0
        };
        self.elapsed_secs += dt;
        let total = WIN_EASE_IN_SECS + WIN_EASE_OUT_SECS;
        let raw = if self.elapsed_secs < WIN_EASE_IN_SECS {
            let t = (self.elapsed_secs / WIN_EASE_IN_SECS).clamp(0.0, 1.0);
            MAX_WIN_GLOW * (t * t * (3.0 - 2.0 * t))
        } else if self.elapsed_secs < total {
            let t = ((self.elapsed_secs - WIN_EASE_IN_SECS) / WIN_EASE_OUT_SECS).clamp(0.0, 1.0);
            MAX_WIN_GLOW * (1.0 - t * t * (3.0 - 2.0 * t))
        } else {
            self.active = false;
            0.0
        };
        self.limiter.limit_brightness(now_secs, raw)
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn launcher_hides_developer_tools_behind_footer_link_and_offers_family_options() {
        let tiles = [
            LauncherTile {
                id: "breaker".to_owned(),
                title: "Room Breaker".to_owned(),
                audience: LauncherAudience::Family,
            },
            LauncherTile {
                id: "spout".to_owned(),
                title: "Connect your own game".to_owned(),
                audience: LauncherAudience::Developer,
            },
        ];
        let split = split_launcher_tiles(&tiles);
        assert_eq!(split.family_tiles.len(), 1);
        assert_eq!(split.family_tiles[0].id, "breaker");
        assert_eq!(split.developer_links.len(), 1);
        assert_eq!(
            no_controller_options(),
            ["Use your phone", "Use your hands"]
        );
        assert_eq!(player_short_label(2), "P2");
        assert_eq!(END_GAME_LABEL, "End the game");
    }

    #[test]
    fn camera_hand_gets_hand_prompt_and_can_hold_to_start() {
        assert_eq!(
            start_prompt_for(PlayerInputMode::CameraHands),
            "Hold your hand on START"
        );
        let mut hold = HandStartHold::new();
        assert!(!hold.update(true, 0.25));
        assert!(!hold.update(true, 0.25));
        assert!(!hold.update(true, 0.25));
        assert!(hold.update(true, 0.1));
        // Stays latched until the hand leaves START.
        assert!(!hold.update(true, 0.25));
        assert!(!hold.update(false, 0.1));
        assert_eq!(hold.progress(), 0.0);
    }

    #[test]
    fn win_glow_eases_below_full_white_and_respects_shared_d7_limiter() {
        let mut glow = WinGlow::new();
        glow.trigger();
        let start = glow.step(0.0, 0.0, false);
        assert_eq!(start.luma, 0.0);

        let peak = glow.step(0.6, 0.6, false);
        assert!(peak.luma > 0.0 && peak.luma <= MAX_WIN_GLOW);
        assert!(peak.luma < 1.0);

        let black = glow.step(0.7, 0.1, true);
        assert_eq!(black.luma, 0.0);

        // Rapid re-triggers inside 1 second are caught by the shared FlashLimiter.
        let mut softened = false;
        for i in 0..6 {
            let t = 1.0 + f64::from(i) * 0.15;
            glow.trigger();
            let _ = glow.step(t, 0.0, false);
            if glow.step(t + 0.05, 0.6, false).softened {
                softened = true;
            }
        }
        assert!(softened);
    }
}
