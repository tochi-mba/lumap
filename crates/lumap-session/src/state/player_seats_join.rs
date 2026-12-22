//! Phones among the other players: which seats they have, moving one that is in a controller's
//! seat, the seats a phone is not to take, and what to try when no phone comes.

use super::super::Editor;
use super::{heartbeat_timeout, with_seats, with_seats_mut};
use lumap_core::arcade::{most_players, MAX_PLAYERS};
use std::time::Instant;

impl Editor {
    /// The seats phones have, in order.
    pub(in super::super) fn phone_seats(&self) -> Vec<u8> {
        with_seats(self.session_id, |hub| {
            hub.lobby.entries().iter().map(|e| e.seat).collect()
        })
    }

    /// The seats phones have, each with whether its phone has been quiet for too long.
    pub(in super::super) fn phones_here(&self, now: Instant) -> Vec<(u8, bool)> {
        with_seats(self.session_id, |hub| {
            let quiet = |seat: u8| {
                hub.inputs.get(&seat).is_none_or(|input| {
                    now.saturating_duration_since(input.last_heartbeat) >= heartbeat_timeout()
                })
            };
            let seats = hub.lobby.entries().iter();
            seats.map(|e| (e.seat, quiet(e.seat))).collect()
        })
    }

    /// The phone in the seat `from` has the free seat `to` from now on, with its colour.
    pub(in super::super) fn move_phone(&mut self, from: u8, to: u8) {
        let moved = with_seats_mut(self.session_id, |hub| {
            let moved = hub.lobby.move_seat(from, to);
            if moved {
                if let Some(input) = hub.inputs.remove(&from) {
                    hub.inputs.insert(to, input);
                }
            }
            moved
        });
        self.remote_dirty |= moved;
    }

    /// The phone in `seat` is not waited for: its seat is free.
    pub(in super::super) fn let_phone_go(&mut self, seat: u8) {
        with_seats_mut(self.session_id, |hub| {
            if let Some(input) = hub.inputs.remove(&seat) {
                hub.lobby.leave(&input.seat_id);
            }
        });
        self.remote_dirty = true;
    }

    /// The seats of controllers somebody plays with, which no phone takes, and those of
    /// controllers that are only switched on, which a phone takes last. In a game for one a
    /// phone and a controller share the one place, as they always did.
    pub(super) fn seats_of_pads(&self) -> ([bool; MAX_PLAYERS], [bool; MAX_PLAYERS]) {
        let mut played = [false; MAX_PLAYERS];
        let mut lying = [false; MAX_PLAYERS];
        let most = self.builtin_game_kind().map_or(1, most_players);
        if most < 2 {
            return (played, lying);
        }
        for (place, pad) in self.game.pads.players(most) {
            let seats = if self.game.players.plays(&pad.id) {
                &mut played
            } else if place > 1 {
                &mut lying
            } else {
                // Whoever comes first is Player 1, with a phone too.
                continue;
            };
            if let Some(seat) = seats.get_mut(usize::from(place) - 1) {
                *seat = true;
            }
        }
        (played, lying)
    }
}

/// What to try when no phone comes.
pub(super) fn format_wifi_diagnostic() -> String {
    let ifaces = lumap_control::web::lan_interfaces();
    let ip = lumap_control::web::lan_ip();
    match (ip, ifaces.first()) {
        (Some(addr), Some(nic)) => format!(
            "Is the phone on the same Wi-Fi? Lumap is listening on {} ({}).",
            addr,
            nic.label()
        ),
        (Some(addr), None) => {
            format!("Is the phone on the same Wi-Fi? Lumap is listening on {addr}.")
        }
        (None, _) => {
            "Is the phone on the same Wi-Fi? No active Wi-Fi or Ethernet address was found.".into()
        }
    }
}
