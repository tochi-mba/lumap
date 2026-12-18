//! Unified game player roster combining hardware controllers (`PadRoster`) and joined
//! phones (`player_seats`) so the desktop UI, `game_players.rs`, and wire state share one
//! ordered view of who is playing and who is in the Crowd.

use super::Editor;
use lumap_core::arcade::{most_players, player_rgb, MAX_PLAYERS};
use serde::{Deserialize, Serialize};

/// Input device backing a player seat in the running room game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RosterInputKind {
    /// Hardware gamepad (`DualShock` / `XInput`).
    Pad,
    /// Phone browser seat (`lumap_seat` `HttpOnly` cookie).
    Phone,
    /// Desktop keyboard / mouse fallback.
    Keys,
}

/// One active player seat in the unified room game roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RosterPlayer {
    /// 1-based seat (`1..=8`).
    pub seat: u8,
    /// Stable controller or phone seat id.
    pub id: String,
    /// Display name (`"Pad 1"`, `"Player 2"`, ...).
    pub label: String,
    /// Backing input device kind.
    pub kind: RosterInputKind,
    /// Assigned RGB colour matching the wall cursor and controller/phone light bar.
    pub rgb: [u8; 3],
    /// True when this player has host authority over round/game selection.
    pub is_host: bool,
    /// False when a pad disconnected or a phone missed heartbeats for `>= 3.0 s`.
    pub connected: bool,
    /// Current round score if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
}

/// Combined room game roster for the desktop UI and Phone Remote lobby view.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomGameRoster {
    /// Active seated players (`1..=8`).
    pub players: Vec<RosterPlayer>,
    /// Number of phones overflowed beyond 8 seats into Crowd (`game-the-crowd-has-a-say`).
    pub crowd_count: usize,
    /// Diagnostic hint from `nics.rs` when nobody has joined after `20 s`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi_hint: Option<String>,
}

impl Editor {
    /// Builds the unified player roster across hardware controllers and joined phones.
    #[must_use]
    pub fn room_game_roster(&self, now_s: f64) -> RoomGameRoster {
        let most = self
            .builtin_game_kind()
            .map_or(MAX_PLAYERS as u8, most_players);
        let scores = self
            .builtin_game_hud()
            .map_or([None; MAX_PLAYERS], |h| h.scores);

        let mut players = Vec::new();
        for seat_info in self.phone_seats_snapshot(now_s) {
            if seat_info.seat == 0 || seat_info.seat > most {
                continue;
            }
            players.push(RosterPlayer {
                seat: seat_info.seat,
                id: format!("phone:{}", seat_info.seat),
                label: seat_info.label,
                kind: RosterInputKind::Phone,
                rgb: seat_info.rgb,
                is_host: seat_info.is_host,
                connected: !seat_info.away,
                score: seat_info.score,
            });
        }

        for (place, pad) in self.game.pads.players(most) {
            if players.iter().any(|p| p.seat == place) {
                continue;
            }
            let score = usize::from(place)
                .checked_sub(1)
                .and_then(|idx| scores.get(idx).copied().flatten());
            players.push(RosterPlayer {
                seat: place,
                id: pad.id.clone(),
                label: pad.label.clone(),
                kind: RosterInputKind::Pad,
                rgb: player_rgb(place),
                is_host: place == 1,
                connected: pad.state.connected,
                score,
            });
        }
        players.sort_by_key(|p| p.seat);

        RoomGameRoster {
            players,
            crowd_count: self.phone_crowd_count(),
            wifi_hint: self.phone_join_diagnostic(now_s),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::arcade::GameKind;
    use lumap_core::project::demo_project;
    use std::time::Instant;

    #[test]
    fn roster_lists_joined_phones_crowd_overflow_and_wifi_hint() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::LightChase);
        let t0 = Instant::now();
        e.reset_phone_seats(GameKind::LightChase, 0.0);

        let before = e.room_game_roster(21.0);
        assert!(before.players.is_empty());
        assert!(before
            .wifi_hint
            .as_deref()
            .is_some_and(|h| h.contains("Is the phone on the same Wi-Fi?")));

        for i in 1..=9 {
            e.join_phone_seat(&format!("c-{i}"), false, t0, f64::from(i));
        }
        let after = e.room_game_roster(10.0);
        assert_eq!(after.players.len(), 8);
        assert_eq!(after.crowd_count, 1);
        assert_eq!(after.wifi_hint, None);
        assert!(after.players[0].is_host);
        assert!(!after.players[1].is_host);
    }
}
