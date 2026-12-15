//! Who sits where among the controllers nobody chose a role for.
//!
//! A controller with no chosen role takes the first free player seat and then stays in it: a
//! player whose controller drops out for a moment finds the others where they were, and gets
//! their own seat back. When the first seat stays empty for [`KEPT`] everybody moves up, since
//! a game with no Player 1 does not move; with nobody else playing, the next controller
//! switched on sits in it at once.

use super::pad_book::known_by_itself;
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
}

impl SeatKeeper {
    /// Gives each controller connected at `now` its role.
    pub fn assign(
        &mut self,
        ids: &[&str],
        bindings: &[RoleBinding],
        now: Instant,
    ) -> Vec<ControllerRole> {
        let chosen = |id: &str| bindings.iter().any(|b| b.id == id);
        let lately = |at: Instant| now.saturating_duration_since(at) < KEPT;
        self.held.retain(|h| {
            !chosen(&h.id)
                && (ids.contains(&h.id.as_str()) || (known_by_itself(&h.id) && lately(h.seen)))
        });
        let mut roles = self.roles(ids, bindings);
        if !roles.contains(&ControllerRole::Player1) {
            // Still here and doing something else, or gone for good: nobody is coming back.
            let returning = self.first.as_ref().is_some_and(|(id, at)| {
                !ids.contains(&id.as_str()) && known_by_itself(id) && lately(*at)
            });
            let somebody_waits = self.held.iter().any(|h| ids.contains(&h.id.as_str()));
            if !returning || !somebody_waits {
                self.move_up(ids, bindings);
                roles = self.roles(ids, bindings);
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

    /// Closes the gaps, everybody keeping their order.
    fn move_up(&mut self, ids: &[&str], bindings: &[RoleBinding]) {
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
            seats.assign(&["mac:a", "mac:b", "mac:c"], &[], t),
            [Player(1), Player(2), Player(3)]
        );
        // Player 1's battery is swapped; a fourth is switched on meanwhile.
        assert_eq!(
            seats.assign(&["mac:d", "mac:c", "mac:b"], &[], t + s(5)),
            [Player(4), Player(3), Player(2)]
        );
        assert_eq!(
            seats.assign(&["mac:a", "mac:b", "mac:c", "mac:d"], &[], t + s(8)),
            [Player(1), Player(2), Player(3), Player(4)]
        );
        // Gone for good: everybody moves up, in order.
        assert_eq!(
            seats.assign(&["mac:d", "mac:c", "mac:b"], &[], t + s(40)),
            [Player(3), Player(2), Player(1)]
        );
    }

    #[test]
    fn a_lone_pad_is_player_one_at_once() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        assert_eq!(seats.assign(&["mac:a"], &[], t), [Player(1)]);
        // Its battery died and another is picked up.
        let later = t + Duration::from_secs(2);
        assert_eq!(seats.assign(&["mac:b"], &[], later), [Player(1)]);
        // A pad that was only a place until its address was read never keeps a seat twice.
        let mut seats = SeatKeeper::default();
        assert_eq!(seats.assign(&["slot:0"], &[], t), [Player(1)]);
        assert_eq!(seats.assign(&["mac:a"], &[], later), [Player(1)]);
    }

    #[test]
    fn when_player_one_becomes_a_lamp_the_next_one_plays() {
        let mut seats = SeatKeeper::default();
        let t = Instant::now();
        let ids = ["mac:a", "mac:b", "mac:c"];
        seats.assign(&ids, &[], t);
        let lamp = [bound("mac:a", RoomLamp)];
        assert_eq!(
            seats.assign(&ids, &lamp, t),
            [RoomLamp, Player(1), Player(2)]
        );
        // Picked up to play with: it takes the next free seat and nobody loses theirs.
        assert_eq!(
            seats.assign(&ids, &[], t),
            [Player(3), Player(1), Player(2)]
        );
        // Chosen for the first seat, it has it.
        let first = [bound("mac:a", Player(1))];
        let roles = seats.assign(&ids, &first, t);
        assert_eq!(roles[0], Player(1));
        assert!(!roles[1..].contains(&Player(1)));
    }
}
