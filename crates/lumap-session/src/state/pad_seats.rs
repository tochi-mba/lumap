//! Who sits where among the controllers nobody chose a role for.
//!
//! A controller with no chosen role takes the first free player seat and then stays in it: a
//! player whose controller drops out for a moment finds the others where they were, and gets
//! their own seat back. When the first seat stays empty for 20 seconds everybody moves up, since
//! a game with no Player 1 does not move; with nobody else playing, the next controller
//! switched on sits in it at once. While a built-in game runs nobody moves: it waits for
//! whoever is away ([`super::game_players`]), and only a Player 1 it goes on without is
//! replaced, by the next one.
//!
//! An Xbox controller is known only by the place Windows gave it. Its seat is kept like any
//! other, and whoever is in that place next has it.

use lumap_core::haptics::{assign_roles_held, ControllerRole, RoleBinding};
use std::time::{Duration, Instant};

/// How long a seat is kept for a controller that dropped out.
const KEPT: Duration = Duration::from_secs(20);

/// A seat somebody took by themselves.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    id: String,
    seat: u8,
    seen: Instant,
}

/// The seats taken by controllers nobody chose a role for.
#[derive(Debug, Clone, Default)]
pub struct SeatKeeper {
    held: Vec<Held>,
    /// Who last was Player 1, and when.
    first: Option<(String, Instant)>,
    /// Who was given another seat because somebody is gone for good, not yet told.
    moved: Vec<(String, u8)>,
}

impl SeatKeeper {
    /// The controller known only by its place `place` until now turned out to be `id`: the seat
    /// it had is its seat. One that had a seat of its own was sitting in two.
    pub fn same(&mut self, place: &str, id: &str) {
        if let Some(at) = self.held.iter().position(|h| h.id == place) {
            if self.held.iter().any(|h| h.id == id) {
                self.held.remove(at);
            } else {
                self.held[at].id = id.to_string();
            }
        }
        if let Some((first, _)) = self.first.as_mut().filter(|(first, _)| first == place) {
            *first = id.to_string();
        }
    }

    /// The seats kept for controllers that are not in `here`.
    pub fn kept(&self, here: &[&str]) -> Vec<(String, u8)> {
        let away = self.held.iter().filter(|h| !here.contains(&h.id.as_str()));
        away.map(|h| (h.id.clone(), h.seat)).collect()
    }

    /// The controller `id` is not waited for any more.
    pub fn release(&mut self, id: &str) {
        self.held.retain(|h| h.id != id);
        if self.first.as_ref().is_some_and(|(first, _)| first == id) {
            self.first = None;
        }
    }

    /// The controller `id` takes the first seat, and whoever had that takes its own. False when
    /// it has the first one, or none that it took by itself.
    pub fn lead(&mut self, id: &str) -> bool {
        let Some(at) = self.held.iter().position(|h| h.id == id && h.seat > 1) else {
            return false;
        };
        let seat = std::mem::replace(&mut self.held[at].seat, 1);
        for (n, h) in self.held.iter_mut().enumerate() {
            if n != at && h.seat == 1 {
                h.seat = seat;
            }
        }
        true
    }

    /// Who has another seat than before because somebody is gone for good, with the seat.
    pub fn take_moved(&mut self) -> Vec<(String, u8)> {
        std::mem::take(&mut self.moved)
    }

    /// Gives each controller connected at `now` its role. Nobody gives up or changes a seat
    /// while a game is being played (`playing`).
    pub fn assign(
        &mut self,
        ids: &[&str],
        bindings: &[RoleBinding],
        playing: bool,
        now: Instant,
    ) -> Vec<ControllerRole> {
        let chosen = |id: &str| bindings.iter().any(|b| b.id == id);
        let lately = |at: Instant| playing || now.saturating_duration_since(at) < KEPT;
        self.held
            .retain(|h| !chosen(&h.id) && (ids.contains(&h.id.as_str()) || lately(h.seen)));
        if ids.is_empty() {
            // All gone at once: whatever links them stopped. They come back one by one, in any
            // order, each to its own seat.
            return Vec::new();
        }
        let mut roles = self.roles(ids, bindings);
        if !roles.contains(&ControllerRole::Player1) {
            // Still here and doing something else, or gone for good: nobody is coming back.
            let returning = self
                .first
                .as_ref()
                .is_some_and(|(id, at)| !ids.contains(&id.as_str()) && lately(*at));
            let somebody_waits = self.held.iter().any(|h| ids.contains(&h.id.as_str()));
            if !returning || !somebody_waits {
                let before = self.held.clone();
                self.move_up(ids, bindings, playing);
                roles = self.roles(ids, bindings);
                // One that is here and does something else now made room by choice.
                let gone = (self.first.as_ref()).is_none_or(|(id, _)| !ids.contains(&id.as_str()));
                let other_seat =
                    |h: &&Held| before.iter().any(|b| b.id == h.id && b.seat != h.seat);
                if gone {
                    let moved = self.held.iter().filter(other_seat);
                    self.moved = moved.map(|h| (h.id.clone(), h.seat)).collect();
                }
            }
        }
        for (id, role) in ids.iter().zip(&roles) {
            if *role == ControllerRole::Player1 {
                self.first = Some(((*id).to_string(), now));
            }
            let Some(seat) = role.player().filter(|_| !chosen(id)) else {
                continue;
            };
            match self.held.iter_mut().find(|h| h.id == *id) {
                Some(h) => (h.seat, h.seen) = (seat, now),
                None => self.held.push(Held {
                    id: (*id).to_string(),
                    seat,
                    seen: now,
                }),
            }
        }
        roles
    }

    fn roles(&self, ids: &[&str], bindings: &[RoleBinding]) -> Vec<ControllerRole> {
        let held: Vec<(String, u8)> = self.held.iter().map(|h| (h.id.clone(), h.seat)).collect();
        assign_roles_held(ids, bindings, &held)
    }

    /// Closes the gaps, everybody keeping their order. In the middle of a game (`playing`) only
    /// the next one moves, to be Player 1: the others keep their colour and their score.
    fn move_up(&mut self, ids: &[&str], bindings: &[RoleBinding], playing: bool) {
        if playing {
            let here = self.held.iter_mut();
            let here = here.filter(|h| ids.contains(&h.id.as_str()));
            if let Some(next) = here.min_by_key(|h| h.seat) {
                next.seat = 1;
            }
            return;
        }
        self.held.retain(|h| ids.contains(&h.id.as_str()));
        self.held.sort_by_key(|h| h.seat);
        let mut taken: Vec<u8> = bindings
            .iter()
            .filter(|b| ids.contains(&b.id.as_str()))
            .filter_map(|b| b.role.player())
            .collect();
        for h in &mut self.held {
            if let Some(seat) = (1..=u8::MAX).find(|s| !taken.contains(s)) {
                h.seat = seat;
                taken.push(seat);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ControllerRole::{Player, RoomLamp};

    fn bound(id: &str, role: ControllerRole) -> RoleBinding {
        RoleBinding {
            id: id.into(),
            role,
        }
    }

    #[test]
    fn a_dropped_player_gets_the_seat_back_and_nobody_moves_meanwhile() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        let s = Duration::from_secs;
        assert_eq!(
            seats.assign(&["mac:a", "mac:b", "mac:c"], &[], false, t),
            [Player(1), Player(2), Player(3)]
        );
        // Player 1's battery is swapped; a fourth is switched on meanwhile.
        assert_eq!(
            seats.assign(&["mac:d", "mac:c", "mac:b"], &[], false, t + s(5)),
            [Player(4), Player(3), Player(2)]
        );
        assert_eq!(
            seats.assign(&["mac:a", "mac:b", "mac:c", "mac:d"], &[], false, t + s(8)),
            [Player(1), Player(2), Player(3), Player(4)]
        );
        // Gone for good: everybody moves up, in order.
        assert_eq!(
            seats.assign(&["mac:d", "mac:c", "mac:b"], &[], false, t + s(40)),
            [Player(3), Player(2), Player(1)]
        );
    }

    #[test]
    fn the_one_who_leads_changes_places_with_player_one() {
        let now = Instant::now();
        let mut seats = SeatKeeper::default();
        let ids = ["a", "b", "c"];
        seats.assign(&ids, &[], true, now);
        assert!(seats.lead("c"));
        let roles = seats.assign(&ids, &[], true, now);
        let seat = |n: usize| roles[n].player();
        assert_eq!([seat(0), seat(1), seat(2)], [Some(3), Some(2), Some(1)]);
        assert!(!seats.lead("c") && !seats.lead("nobody"));
    }

    #[test]
    fn a_lone_pad_is_player_one_at_once() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        assert_eq!(seats.assign(&["mac:a"], &[], false, t), [Player(1)]);
        // Its battery died and another is picked up.
        let later = t + Duration::from_secs(2);
        assert_eq!(seats.assign(&["mac:b"], &[], false, later), [Player(1)]);
        // A pad that was only a place until its address was read never keeps a seat twice.
        let mut seats = SeatKeeper::default();
        assert_eq!(seats.assign(&["slot:0"], &[], false, t), [Player(1)]);
        assert_eq!(seats.assign(&["mac:a"], &[], false, later), [Player(1)]);
    }

    #[test]
    fn when_player_one_becomes_a_lamp_the_next_one_plays() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        let ids = ["mac:a", "mac:b", "mac:c"];
        seats.assign(&ids, &[], false, t);
        let lamp = [bound("mac:a", RoomLamp)];
        assert_eq!(
            seats.assign(&ids, &lamp, false, t),
            [RoomLamp, Player(1), Player(2)]
        );
        // Picked up to play with: it takes the next free seat and nobody loses theirs.
        assert_eq!(
            seats.assign(&ids, &[], false, t),
            [Player(3), Player(1), Player(2)]
        );
        // Chosen for the first seat, it has it.
        let first = [bound("mac:a", Player(1))];
        let roles = seats.assign(&ids, &first, false, t);
        assert_eq!(roles[0], Player(1));
        assert!(!roles[1..].contains(&Player(1)));
    }

    #[test]
    fn nobody_changes_seats_while_a_game_is_played() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        let long = t + Duration::from_mins(10);
        // Xbox controllers, known only by their places.
        seats.assign(&["slot:0", "slot:1"], &[], true, t);
        assert_eq!(seats.assign(&["slot:1"], &[], true, long), [Player(2)]);
        assert_eq!(seats.kept(&["slot:1"]), [("slot:0".to_string(), 1)]);
        assert!(seats.take_moved().is_empty());
        assert_eq!(
            seats.assign(&["slot:0", "slot:1"], &[], true, long),
            [Player(1), Player(2)]
        );
        // Not waited for any more: the other one moves up, and is told so.
        seats.assign(&["slot:1"], &[], true, long);
        seats.release("slot:0");
        assert_eq!(seats.assign(&["slot:1"], &[], true, long), [Player(1)]);
        assert_eq!(seats.take_moved(), [("slot:1".to_string(), 1)]);
        assert!(seats.take_moved().is_empty());

        // Of several only the next one moves: the others keep their colour and their score.
        let mut seats = SeatKeeper::default();
        let ids = ["slot:0", "slot:1", "slot:2", "slot:3"];
        seats.assign(&ids, &[], true, t);
        seats.assign(&ids[1..], &[], true, t);
        seats.release("slot:0");
        assert_eq!(
            seats.assign(&ids[1..], &[], true, long),
            [Player(1), Player(3), Player(4)]
        );
        assert_eq!(seats.take_moved(), [("slot:1".to_string(), 1)]);
    }

    #[test]
    fn when_all_of_them_drop_out_each_comes_back_to_its_own_seat() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        let s = Duration::from_secs;
        seats.assign(&["slot:0", "slot:1"], &[], false, t);
        assert!(seats.assign(&[], &[], false, t + s(2)).is_empty());
        assert_eq!(seats.kept(&[]).len(), 2);
        let one = seats.assign(&["slot:1"], &[], false, t + s(4));
        assert_eq!(one, [Player(2)], "the other is on its way");
        let both = seats.assign(&["slot:1", "slot:0"], &[], false, t + s(5));
        assert_eq!(both, [Player(2), Player(1)]);
        // Nobody came back: the next evening starts afresh.
        seats.assign(&[], &[], false, t + s(60));
        assert!(seats.kept(&[]).is_empty());
    }

    #[test]
    fn a_place_that_turns_out_to_be_a_known_controller_keeps_one_seat() {
        let t = Instant::now();
        let mut seats = SeatKeeper::default();
        seats.assign(&["slot:0", "slot:1"], &[], false, t);
        seats.same("slot:0", "mac:a");
        assert_eq!(
            seats.assign(&["mac:a", "slot:1"], &[], false, t),
            [Player(1), Player(2)]
        );
        // Shown twice until now, as a place and by its address: its second seat is free.
        let mut seats = SeatKeeper::default();
        seats.assign(&["slot:0", "mac:a", "mac:b"], &[], true, t);
        seats.same("slot:0", "mac:a");
        assert!(seats.kept(&["mac:a", "mac:b"]).is_empty());
        let roles = seats.assign(&["mac:a", "mac:b"], &[], true, t);
        assert!(roles.contains(&Player(1)), "{roles:?}");
    }
}
