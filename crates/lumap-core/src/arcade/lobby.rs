//! Multi-phone game lobby: seat allocation (`1..=8`), host authority, Crowd overflow
//! (`> 8` phones), 20 s empty-join Wi-Fi hint timing, and 3.0 s heartbeat timeout checks.

use super::lobby_seat::{rgb_to_hex, seat_rgb, JoinOutcome, PadKind, PhoneSeatInfo, SeatRole};
use super::players::{most_players, MAX_PLAYERS};
use super::GameKind;

/// Seconds on the join screen with zero joined phones before surfacing the `nics.rs` Wi-Fi hint.
pub const JOIN_TIMEOUT_HINT_SECS: f64 = 20.0;

/// Center decay window (in seconds) for phone paddle/stick input on a late network.
pub const PHONE_LATE_DECAY_SECS: f32 = 0.2;

/// Seconds without a phone heartbeat before the game pauses via `game_players.rs`.
pub const PHONE_HEARTBEAT_TIMEOUT_SECS: f32 = 3.0;

/// Most phones that wait in line in the Crowd for a seat. A full room at a party is a few
/// dozen phones; 128 waiting for an eight-seat game is never a real party. At the line's end a
/// phone that has gone quiet makes room; when every place is held by a phone still sending, a
/// new phone still watches as Crowd but is not put in line, and the owner's link always is.
pub const MAX_CROWD: usize = 128;

/// One phone waiting in the Crowd.
#[derive(Debug, Clone, PartialEq)]
struct Waiting {
    seat_id: String,
    last_seen_s: f64,
    is_full_controller: bool,
}

/// One joined phone in the active room game lobby.
#[derive(Debug, Clone, PartialEq)]
pub struct LobbySeatEntry {
    /// Opaque in-memory seat code from the `HttpOnly` `lumap_seat` cookie.
    pub seat_id: String,
    /// 1-based seat (`1..=MAX_PLAYERS`).
    pub seat: u8,
    /// True when this phone can advance, switch next game, restart, or set difficulty.
    pub is_host: bool,
    /// True when this seat came from a `Full`-role controller link.
    pub is_full_controller: bool,
    /// Session clock timestamp when this seat joined.
    pub joined_at_s: f64,
    /// Session clock timestamp of the latest input or heartbeat packet.
    pub last_seen_s: f64,
}

/// Manages player seats, host authority, and Crowd overflow for phones joining a game.
#[derive(Debug, Clone, PartialEq)]
pub struct ArcadeLobby {
    game_kind: GameKind,
    max_players: u8,
    opened_at_s: Option<f64>,
    seats: Vec<LobbySeatEntry>,
    /// Phones waiting for a seat, in the order they came, each with when it was last heard.
    crowd: Vec<Waiting>,
    /// The seats controllers are played with in, and those of controllers only switched on.
    pads: [[bool; MAX_PLAYERS]; 2],
}

impl Default for ArcadeLobby {
    fn default() -> Self {
        Self::new(GameKind::RoomBreaker, 0.0)
    }
}

impl ArcadeLobby {
    /// Opens a fresh lobby for `kind` at `opened_at_s`.
    #[must_use]
    pub fn new(kind: GameKind, opened_at_s: f64) -> Self {
        Self {
            game_kind: kind,
            max_players: most_players(kind).min(MAX_PLAYERS as u8).max(1),
            opened_at_s: Some(opened_at_s),
            seats: Vec::new(),
            crowd: Vec::new(),
            pads: [[false; MAX_PLAYERS]; 2],
        }
    }

    /// No phone takes a seat of `played`, where somebody plays with a controller, and those of
    /// `lying`, whose controllers are only switched on, are taken last.
    pub fn keep_for_pads(&mut self, played: [bool; MAX_PLAYERS], lying: [bool; MAX_PLAYERS]) {
        self.pads = [played, lying];
    }

    /// The seat the next phone gets.
    fn next_seat(&self) -> Option<u8> {
        let has = |pads: &[bool; MAX_PLAYERS], n: u8| pads.get(usize::from(n) - 1) == Some(&true);
        let [played, lying] = &self.pads;
        let free = |n: &u8| !has(played, *n) && self.seats.iter().all(|s| s.seat != *n);
        (1..=self.max_players)
            .find(|n| free(n) && !has(lying, *n))
            .or_else(|| (1..=self.max_players).find(free))
    }

    /// The phone in the seat `from` changes to the free seat `to`. False when it cannot.
    pub fn move_seat(&mut self, from: u8, to: u8) -> bool {
        let taken = self.seats.iter().any(|s| s.seat == to);
        if taken || to == 0 || to > self.max_players {
            return false;
        }
        let Some(entry) = self.seats.iter_mut().find(|s| s.seat == from) else {
            return false;
        };
        entry.seat = to;
        self.seats.sort_by_key(|s| s.seat);
        true
    }

    /// Resets seats and timers for a newly started `kind`.
    pub fn reset_for_game(&mut self, kind: GameKind, opened_at_s: f64) {
        self.game_kind = kind;
        self.max_players = most_players(kind).min(MAX_PLAYERS as u8).max(1);
        self.opened_at_s = Some(opened_at_s);
        self.seats.clear();
        self.crowd.clear();
    }

    /// Active game kind in this lobby.
    #[must_use]
    pub const fn game_kind(&self) -> GameKind {
        self.game_kind
    }

    /// Touch pad kind requested by the active game.
    #[must_use]
    pub const fn pad_kind(&self) -> PadKind {
        PadKind::for_game(self.game_kind)
    }

    /// Joins `seat_id` into the game, returning an existing seat if already joined, assigning
    /// the next free player seat (`1..=max_players`), or overflowing into Crowd when full. A
    /// seat that comes free goes to the phone that has waited longest in the Crowd and is still
    /// there (heard from within [`PHONE_HEARTBEAT_TIMEOUT_SECS`]), not to whichever phone
    /// happens to send the next packet.
    pub fn join(&mut self, seat_id: &str, is_full_controller: bool, now_s: f64) -> JoinOutcome {
        let pad = self.pad_kind();
        if let Some(existing) = self.seats.iter_mut().find(|s| s.seat_id == seat_id) {
            existing.last_seen_s = now_s;
            if is_full_controller {
                existing.is_full_controller = true;
                existing.is_host = true;
            }
            return outcome_for_entry(existing, pad);
        }
        let next_seat = self.next_seat();
        let in_crowd = self.crowd.iter().position(|w| w.seat_id == seat_id);
        match in_crowd {
            Some(pos) => self.crowd[pos].last_seen_s = now_s,
            None if next_seat.is_none() || self.first_waiting(now_s).is_some() => {
                self.queue(seat_id, is_full_controller, now_s);
            }
            None => {}
        }
        let Some(seat) = next_seat else {
            return crowd_outcome(is_full_controller, self.pad_kind());
        };
        // A seat came free (a player left or went quiet): it is kept for the phone that has
        // waited longest, which takes it on its next packet. Everyone else waits behind it.
        if let Some(first) = self.first_waiting(now_s) {
            if self.crowd[first].seat_id != seat_id {
                return crowd_outcome(is_full_controller, self.pad_kind());
            }
            self.crowd.remove(first);
        }
        let has_host = self.seats.iter().any(|s| s.is_host);
        let is_host = is_full_controller || !has_host;
        let entry = LobbySeatEntry {
            seat_id: seat_id.to_string(),
            seat,
            is_host,
            is_full_controller,
            joined_at_s: now_s,
            last_seen_s: now_s,
        };
        let out = outcome_for_entry(&entry, self.pad_kind());
        self.seats.push(entry);
        self.seats.sort_by_key(|s| s.seat);
        out
    }

    /// The place in the Crowd of the phone that has waited longest and is still heard from.
    fn first_waiting(&self, now_s: f64) -> Option<usize> {
        let quiet = f64::from(PHONE_HEARTBEAT_TIMEOUT_SECS);
        self.crowd
            .iter()
            .position(|w| now_s - w.last_seen_s < quiet)
    }

    /// Puts `seat_id` at the end of the line, keeping the line at [`MAX_CROWD`]: a full line
    /// first lets go of the phone quiet longest (a quiet phone is passed over for a seat
    /// anyway), then, for the owner's link only, of the newest guest in line. A guest that
    /// finds every place held by a phone still sending is not put in line.
    fn queue(&mut self, seat_id: &str, is_full_controller: bool, now_s: f64) {
        if self.crowd.len() >= MAX_CROWD {
            let quiet = f64::from(PHONE_HEARTBEAT_TIMEOUT_SECS);
            let quietest = self
                .crowd
                .iter()
                .enumerate()
                .filter(|(_, w)| now_s - w.last_seen_s >= quiet)
                .min_by(|a, b| a.1.last_seen_s.total_cmp(&b.1.last_seen_s))
                .map(|(i, _)| i);
            let room = quietest.or_else(|| {
                self.crowd
                    .iter()
                    .rposition(|w| !w.is_full_controller)
                    .filter(|_| is_full_controller)
            });
            match room {
                Some(i) => {
                    self.crowd.remove(i);
                }
                None if is_full_controller => {}
                None => return,
            }
        }
        self.crowd.push(Waiting {
            seat_id: seat_id.to_string(),
            last_seen_s: now_s,
            is_full_controller,
        });
    }

    /// Removes `seat_id` from the lobby; promotes the earliest remaining phone if the host left.
    pub fn leave(&mut self, seat_id: &str) -> bool {
        if let Some(pos) = self.seats.iter().position(|s| s.seat_id == seat_id) {
            let removed = self.seats.remove(pos);
            if removed.is_host && !self.seats.iter().any(|s| s.is_host) {
                if let Some(next_host) = self
                    .seats
                    .iter_mut()
                    .min_by(|a, b| a.joined_at_s.total_cmp(&b.joined_at_s))
                {
                    next_host.is_host = true;
                }
            }
            return true;
        }
        if let Some(pos) = self.crowd.iter().position(|w| w.seat_id == seat_id) {
            self.crowd.remove(pos);
            return true;
        }
        false
    }

    /// Refreshes heartbeat timestamp for `seat_id`. Returns `false` if not in player seats.
    pub fn heartbeat(&mut self, seat_id: &str, now_s: f64) -> bool {
        let Some(entry) = self.seats.iter_mut().find(|s| s.seat_id == seat_id) else {
            return false;
        };
        if now_s >= entry.last_seen_s {
            entry.last_seen_s = now_s;
        }
        true
    }

    /// Looks up a joined player seat by `seat_id`.
    #[must_use]
    pub fn seat_of(&self, seat_id: &str) -> Option<&LobbySeatEntry> {
        self.seats.iter().find(|s| s.seat_id == seat_id)
    }

    /// True when `seat_id` overflowed into the Crowd role.
    #[must_use]
    pub fn is_crowd(&self, seat_id: &str) -> bool {
        self.crowd.iter().any(|w| w.seat_id == seat_id)
    }

    /// True when `seat_id` (or a `Full` controller) may restart, change difficulty, or advance.
    #[must_use]
    pub fn can_control_round(&self, seat_id: &str, is_full_controller: bool) -> bool {
        is_full_controller || self.seat_of(seat_id).is_some_and(|s| s.is_host)
    }

    /// Number of active phone player seats (`0..=8`).
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.seats.len()
    }

    /// Number of overflowed Crowd phones.
    #[must_use]
    pub fn crowd_count(&self) -> usize {
        self.crowd.len()
    }

    /// All active player seat entries in seat order (`1..=8`).
    #[must_use]
    pub fn entries(&self) -> &[LobbySeatEntry] {
        &self.seats
    }

    /// True once 20 seconds have elapsed on the join screen with zero joined phones.
    #[must_use]
    pub fn should_show_wifi_hint(&self, now_s: f64) -> bool {
        self.seats.is_empty()
            && self
                .opened_at_s
                .is_some_and(|opened| now_s >= opened && now_s - opened >= JOIN_TIMEOUT_HINT_SECS)
    }

    /// 1-based seats whose heartbeat is older than [`PHONE_HEARTBEAT_TIMEOUT_SECS`] (`3.0 s`).
    #[must_use]
    pub fn away_seats(&self, now_s: f64) -> Vec<u8> {
        self.seats
            .iter()
            .filter(|s| now_s - s.last_seen_s >= f64::from(PHONE_HEARTBEAT_TIMEOUT_SECS))
            .map(|s| s.seat)
            .collect()
    }

    /// Seat view for `seat_id`, if joined as player or Crowd.
    #[must_use]
    pub fn info_for(
        &self,
        seat_id: &str,
        scores: &[Option<u32>; MAX_PLAYERS],
        now_s: f64,
    ) -> Option<PhoneSeatInfo> {
        if let Some(entry) = self.seat_of(seat_id) {
            return Some(entry_to_info(entry, self.pad_kind(), scores, now_s));
        }
        self.is_crowd(seat_id).then(|| PhoneSeatInfo {
            seat: 0,
            role: SeatRole::Crowd,
            rgb: seat_rgb(0),
            hex_color: rgb_to_hex(seat_rgb(0)),
            pad_kind: self.pad_kind(),
            is_host: false,
            score: None,
            away: false,
            label: "Crowd".into(),
        })
    }

    /// Ordered snapshot of all joined player seats (`1..=8`).
    #[must_use]
    pub fn snapshot(&self, scores: &[Option<u32>; MAX_PLAYERS], now_s: f64) -> Vec<PhoneSeatInfo> {
        self.seats
            .iter()
            .map(|entry| entry_to_info(entry, self.pad_kind(), scores, now_s))
            .collect()
    }
}

fn outcome_for_entry(entry: &LobbySeatEntry, pad_kind: PadKind) -> JoinOutcome {
    let rgb = seat_rgb(entry.seat);
    JoinOutcome {
        seat: entry.seat,
        role: if entry.is_host {
            SeatRole::Host
        } else {
            SeatRole::Player
        },
        rgb,
        hex_color: rgb_to_hex(rgb),
        pad_kind,
        is_host: entry.is_host,
        overflowed_to_crowd: false,
    }
}

fn crowd_outcome(is_full_controller: bool, pad_kind: PadKind) -> JoinOutcome {
    let rgb = seat_rgb(0);
    JoinOutcome {
        seat: 0,
        role: SeatRole::Crowd,
        rgb,
        hex_color: rgb_to_hex(rgb),
        pad_kind,
        is_host: is_full_controller,
        overflowed_to_crowd: true,
    }
}

fn entry_to_info(
    entry: &LobbySeatEntry,
    pad_kind: PadKind,
    scores: &[Option<u32>; MAX_PLAYERS],
    now_s: f64,
) -> PhoneSeatInfo {
    let rgb = seat_rgb(entry.seat);
    let score = usize::from(entry.seat)
        .checked_sub(1)
        .and_then(|idx| scores.get(idx).copied().flatten());
    let away = now_s - entry.last_seen_s >= f64::from(PHONE_HEARTBEAT_TIMEOUT_SECS);
    PhoneSeatInfo {
        seat: entry.seat,
        role: if entry.is_host {
            SeatRole::Host
        } else {
            SeatRole::Player
        },
        rgb,
        hex_color: rgb_to_hex(rgb),
        pad_kind,
        is_host: entry.is_host,
        score,
        away,
        label: format!("Player {}", entry.seat),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_takes_no_seat_of_somebody_who_plays_with_a_controller() {
        let mut lobby = ArcadeLobby::new(GameKind::LightChase, 0.0);
        let at = |seats: &[usize]| std::array::from_fn(|n| seats.contains(&(n + 1)));
        lobby.keep_for_pads(at(&[1, 3]), at(&[2]));
        let seats: Vec<u8> = (0..7)
            .map(|n| lobby.join(&format!("p{n}"), false, 1.0).seat)
            .collect();
        // The seat of the controller nobody has touched is the last one given away.
        assert_eq!(seats, [4, 5, 6, 7, 8, 2, 0]);
        assert!(lobby.is_crowd("p6"));

        assert!(!lobby.move_seat(4, 5), "taken");
        assert!(!lobby.move_seat(1, 3), "no phone sits there");
        assert!(lobby.leave("p1") && lobby.move_seat(4, 5));
        assert_eq!(lobby.seat_of("p0").map(|s| s.seat), Some(5));
        assert!(!lobby.move_seat(5, 9));
    }

    #[test]
    fn up_to_eight_phones_join_and_ninth_overflows_to_crowd() {
        let mut lobby = ArcadeLobby::new(GameKind::LightChase, 0.0);
        for i in 1..=8 {
            let out = lobby.join(&format!("cookie-{i}"), false, f64::from(i));
            assert_eq!(out.seat, i);
            assert!(!out.overflowed_to_crowd);
            assert_eq!(out.is_host, i == 1);
            assert_eq!(out.pad_kind, PadKind::Stick);
        }
        assert_eq!(lobby.player_count(), 8);
        let ninth = lobby.join("cookie-9", false, 9.0);
        assert_eq!(ninth.seat, 0);
        assert_eq!(ninth.role, SeatRole::Crowd);
        assert!(ninth.overflowed_to_crowd);
        assert_eq!(lobby.crowd_count(), 1);
        assert!(lobby.is_crowd("cookie-9"));
    }

    #[test]
    fn a_crowd_phone_takes_the_seat_that_comes_free() {
        let mut lobby = ArcadeLobby::new(GameKind::RoomBreaker, 0.0);
        assert_eq!(lobby.join("first", false, 1.0).seat, 1);
        assert!(lobby.join("waiting", false, 2.0).overflowed_to_crowd);
        assert!(lobby.join("waiting", false, 3.0).overflowed_to_crowd);
        assert_eq!(lobby.crowd_count(), 1, "asking again does not queue twice");
        assert!(lobby.leave("first"));
        let out = lobby.join("waiting", false, 4.0);
        assert_eq!(out.seat, 1);
        assert!(!out.overflowed_to_crowd);
        assert!(out.is_host);
        assert_eq!(lobby.crowd_count(), 0);
        assert!(!lobby.is_crowd("waiting"));
    }

    #[test]
    fn a_freed_seat_goes_to_the_phone_that_waited_longest_not_the_quickest_packet() {
        let mut lobby = ArcadeLobby::new(GameKind::RoomBreaker, 0.0);
        assert_eq!(lobby.join("first", false, 1.0).seat, 1);
        assert!(lobby.join("waited-longest", false, 2.0).overflowed_to_crowd);
        assert!(lobby.join("came-later", false, 2.5).overflowed_to_crowd);
        assert!(lobby.leave("first"));
        // The later phone's packet happens to arrive first: it keeps waiting.
        assert!(lobby.join("came-later", false, 3.0).overflowed_to_crowd);
        // So does a phone that was never in the crowd, and the one that just left.
        assert!(lobby.join("new-phone", false, 3.1).overflowed_to_crowd);
        assert!(lobby.join("first", false, 3.2).overflowed_to_crowd);
        let out = lobby.join("waited-longest", false, 3.4);
        assert_eq!(out.seat, 1);
        assert!(!out.overflowed_to_crowd);
        assert!(lobby.is_crowd("came-later"));
        assert!(lobby.seat_of("came-later").is_none());
    }

    #[test]
    fn a_crowd_phone_that_went_quiet_does_not_hold_up_the_freed_seat() {
        let mut lobby = ArcadeLobby::new(GameKind::RoomBreaker, 0.0);
        assert_eq!(lobby.join("first", false, 1.0).seat, 1);
        assert!(lobby.join("gone-home", false, 2.0).overflowed_to_crowd);
        assert!(lobby.join("still-here", false, 2.5).overflowed_to_crowd);
        assert!(lobby.leave("first"));
        // "gone-home" was last heard at 2.0; at 10.0 it is passed over.
        let out = lobby.join("still-here", false, 10.0);
        assert_eq!(out.seat, 1);
        assert!(!out.overflowed_to_crowd);
        assert!(lobby.is_crowd("gone-home"));
    }

    #[test]
    fn a_flood_of_new_phones_stops_at_the_crowd_cap_and_the_owner_still_gets_in_line() {
        let mut lobby = ArcadeLobby::new(GameKind::RoomBreaker, 0.0);
        assert_eq!(lobby.join("player", false, 0.0).seat, 1);
        // A guest's flood: a new seat code every packet, all within one second.
        for i in 0..(MAX_CROWD * 4) {
            let out = lobby.join(&format!("flood-{i}"), false, 1.0);
            assert!(out.overflowed_to_crowd);
        }
        assert_eq!(lobby.crowd_count(), MAX_CROWD, "the line stops at its cap");
        assert!(
            lobby.is_crowd("flood-0"),
            "the first in line keep their place"
        );
        assert!(!lobby.is_crowd(&format!("flood-{MAX_CROWD}")));
        // The owner's link gets in line all the same, in the place of the newest guest.
        let owner = lobby.join("owner", true, 1.5);
        assert!(owner.overflowed_to_crowd && owner.is_host);
        assert!(lobby.is_crowd("owner"));
        assert!(!lobby.is_crowd(&format!("flood-{}", MAX_CROWD - 1)));
        assert_eq!(lobby.crowd_count(), MAX_CROWD);
        assert!(lobby.can_control_round("owner", true));
        // A line full of owner's links only takes one more owner's link past the cap.
        let mut owners = ArcadeLobby::new(GameKind::RoomBreaker, 0.0);
        assert_eq!(owners.join("player", false, 0.0).seat, 1);
        for i in 0..MAX_CROWD {
            owners.join(&format!("owner-{i}"), true, 1.0);
        }
        owners.join("owner-last", true, 1.0);
        assert_eq!(owners.crowd_count(), MAX_CROWD + 1);
    }

    #[test]
    fn a_full_line_makes_room_by_letting_the_quietest_phone_go() {
        let mut lobby = ArcadeLobby::new(GameKind::RoomBreaker, 0.0);
        assert_eq!(lobby.join("player", false, 0.0).seat, 1);
        assert!(lobby.join("went-home", false, 0.5).overflowed_to_crowd);
        for i in 1..MAX_CROWD {
            lobby.join(&format!("waiting-{i}"), false, 9.0);
        }
        assert_eq!(lobby.crowd_count(), MAX_CROWD);
        // At 10 s "went-home" has been quiet for 9.5 s: it makes room for the newcomer.
        assert!(lobby.join("newcomer", false, 10.0).overflowed_to_crowd);
        assert!(lobby.is_crowd("newcomer"));
        assert!(!lobby.is_crowd("went-home"));
        assert_eq!(lobby.crowd_count(), MAX_CROWD);
    }

    #[test]
    fn full_controller_and_first_phone_hold_host_authority() {
        let mut lobby = ArcadeLobby::new(GameKind::CoolWall, 0.0);
        let p1 = lobby.join("guest-1", false, 1.0);
        let p2 = lobby.join("guest-2", false, 2.0);
        assert!(p1.is_host);
        assert!(!p2.is_host);
        assert!(lobby.can_control_round("guest-1", false));
        assert!(!lobby.can_control_round("guest-2", false));
        assert!(lobby.can_control_round("guest-2", true));

        // If first host leaves, second phone becomes host.
        assert!(lobby.leave("guest-1"));
        assert!(lobby.can_control_round("guest-2", false));
    }

    #[test]
    fn wifi_hint_triggers_after_twenty_seconds_empty_and_heartbeats_timeout_at_three_seconds() {
        let mut lobby = ArcadeLobby::new(GameKind::LightChase, 10.0);
        assert!(!lobby.should_show_wifi_hint(29.9));
        assert!(lobby.should_show_wifi_hint(30.0));

        lobby.join("phone-a", false, 30.5);
        assert!(!lobby.should_show_wifi_hint(31.0));
        assert!(lobby.away_seats(33.0).is_empty());
        assert_eq!(lobby.away_seats(33.5), vec![1]);

        assert!(lobby.heartbeat("phone-a", 33.6));
        assert!(lobby.away_seats(34.0).is_empty());
    }
}
