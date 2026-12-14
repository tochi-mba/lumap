//! Several controllers at once, each with a role.
//!
//! Every controller the hub sees has a stable id (`mac:...` when `DS4Windows` reports its MAC
//! address over DSU, `slot:N` for an `XInput` pad that reports none). The show keeps a list of
//! [`RoleBinding`]s from id to [`ControllerRole`]; [`assign_roles`] gives every connected pad
//! its role for this frame and [`RoleLookup`] says which pad plays which part:
//!
//! - **Player 1..4** drive games (Room Breaker reads Player 1; external games read all four).
//! - **Room lamp** feeds the room: its triggers pulse the room effects, its light bar is the
//!   room lamp, and a Tesla arc that strikes the controller buzzes it.
//! - **Show remote** feeds the controller rules (its buttons fire rule actions such as GO).
//! - **Off** is ignored entirely.
//!
//! A pad with no binding takes the first free player seat, so one controller on its own is
//! Player 1 and, with no room-lamp or show-remote pad, also feeds the room and the rules:
//! exactly how lumap behaved before it knew about several controllers. A pad that drops out
//! and comes back keeps its binding, because the binding is by id, not by order.

use serde::{Deserialize, Serialize};

/// The part one controller plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerRole {
    /// First player: drives the built-in game.
    #[default]
    Player1,
    /// Second player.
    Player2,
    /// Third player.
    Player3,
    /// Fourth player.
    Player4,
    /// Feeds the room effects and holds the room lamp.
    RoomLamp,
    /// Feeds the controller rules (a hand-held show remote).
    ShowRemote,
    /// Ignored.
    Off,
}

impl ControllerRole {
    /// Every role, in menu order.
    pub const ALL: [Self; 7] = [
        Self::Player1,
        Self::Player2,
        Self::Player3,
        Self::Player4,
        Self::RoomLamp,
        Self::ShowRemote,
        Self::Off,
    ];

    /// The player seats, in the order an unbound pad takes them.
    pub const PLAYERS: [Self; 4] = [Self::Player1, Self::Player2, Self::Player3, Self::Player4];

    /// Text shown on the role menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Player1 => "Player 1",
            Self::Player2 => "Player 2",
            Self::Player3 => "Player 3",
            Self::Player4 => "Player 4",
            Self::RoomLamp => "Room lamp",
            Self::ShowRemote => "Show remote",
            Self::Off => "Off",
        }
    }

    /// Wire slug (OSC, the lab API and the project file).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Player1 => "player1",
            Self::Player2 => "player2",
            Self::Player3 => "player3",
            Self::Player4 => "player4",
            Self::RoomLamp => "room_lamp",
            Self::ShowRemote => "show_remote",
            Self::Off => "off",
        }
    }

    /// Parses a slug or a label.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let t = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Self::ALL
            .into_iter()
            .find(|r| r.slug() == t || r.label().to_ascii_lowercase().replace(' ', "_") == t)
            .or(match t.as_str() {
                "p1" | "1" => Some(Self::Player1),
                "p2" | "2" => Some(Self::Player2),
                "p3" | "3" => Some(Self::Player3),
                "p4" | "4" => Some(Self::Player4),
                "room" | "lamp" => Some(Self::RoomLamp),
                "remote" => Some(Self::ShowRemote),
                _ => None,
            })
    }

    /// The player number (`1..=4`) for a player seat.
    #[must_use]
    pub const fn player(self) -> Option<u8> {
        match self {
            Self::Player1 => Some(1),
            Self::Player2 => Some(2),
            Self::Player3 => Some(3),
            Self::Player4 => Some(4),
            _ => None,
        }
    }
}

/// One controller's chosen role, kept with the show (`[[game.controller_roles]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleBinding {
    /// The controller's stable id (`mac:aabbccddeeff` or `slot:0`).
    pub id: String,
    /// Its role.
    pub role: ControllerRole,
}

/// Gives each connected controller (`ids`, in the hub's order) its role this frame.
///
/// A bound pad takes its bound role, except a player seat an earlier pad already holds, which
/// it gives up as if unbound. Unbound pads then take the free player seats in order, and
/// [`ControllerRole::Off`] when all four are taken.
#[must_use]
pub fn assign_roles(ids: &[&str], bindings: &[RoleBinding]) -> Vec<ControllerRole> {
    let mut out: Vec<Option<ControllerRole>> = vec![None; ids.len()];
    for (slot, id) in out.iter_mut().zip(ids) {
        *slot = bindings.iter().find(|b| b.id == *id).map(|b| b.role);
    }
    // A player seat goes to the first pad bound to it.
    let mut seated = Vec::new();
    for slot in &mut out {
        if let Some(role) = *slot {
            if role.player().is_some() {
                if seated.contains(&role) {
                    *slot = None;
                } else {
                    seated.push(role);
                }
            }
        }
    }
    let mut taken: Vec<ControllerRole> = out.iter().flatten().copied().collect();
    out.into_iter()
        .map(|r| {
            r.unwrap_or_else(|| {
                let seat = ControllerRole::PLAYERS
                    .into_iter()
                    .find(|p| !taken.contains(p))
                    .unwrap_or(ControllerRole::Off);
                taken.push(seat);
                seat
            })
        })
        .collect()
}

/// Which connected pad (by index into the hub's list) plays which part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoleLookup {
    /// The pad in each player seat (`players[0]` is Player 1).
    pub players: [Option<usize>; 4],
    /// The pad feeding the room: the first room-lamp pad, else Player 1.
    pub room: Option<usize>,
    /// The pad feeding the controller rules: the first show-remote pad, else Player 1.
    pub remote: Option<usize>,
}

impl RoleLookup {
    /// Reads the roles [`assign_roles`] gave.
    #[must_use]
    pub fn of(roles: &[ControllerRole]) -> Self {
        let first = |want: ControllerRole| roles.iter().position(|r| *r == want);
        let players = ControllerRole::PLAYERS.map(first);
        Self {
            players,
            room: first(ControllerRole::RoomLamp).or(players[0]),
            remote: first(ControllerRole::ShowRemote).or(players[0]),
        }
    }

    /// The pad in seat Player 1.
    #[must_use]
    pub const fn player1(&self) -> Option<usize> {
        self.players[0]
    }
}

/// Binds `id` to `role` in `bindings`. A player seat or the room-lamp or show-remote part
/// held by another binding is taken from it (that pad goes back to choosing a free seat), so
/// two pads never claim the same seat.
pub fn bind_role(bindings: &mut Vec<RoleBinding>, id: &str, role: ControllerRole) {
    if role != ControllerRole::Off {
        bindings.retain(|b| b.id == id || b.role != role);
    }
    match bindings.iter_mut().find(|b| b.id == id) {
        Some(b) => b.role = role,
        None => bindings.push(RoleBinding {
            id: id.to_string(),
            role,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ControllerRole::{Off, Player1, Player2, Player3, Player4, RoomLamp, ShowRemote};

    fn bound(id: &str, role: ControllerRole) -> RoleBinding {
        RoleBinding {
            id: id.into(),
            role,
        }
    }

    #[test]
    fn one_unbound_pad_is_player_one_and_feeds_the_room_and_rules() {
        let roles = assign_roles(&["slot:0"], &[]);
        assert_eq!(roles, vec![Player1]);
        let look = RoleLookup::of(&roles);
        assert_eq!(look.player1(), Some(0));
        assert_eq!(look.room, Some(0));
        assert_eq!(look.remote, Some(0));
        assert_eq!(RoleLookup::of(&[]), RoleLookup::default());
    }

    #[test]
    fn unbound_pads_take_free_seats_in_order_and_the_fifth_is_off() {
        let ids = ["a", "b", "c", "d", "e"];
        let roles = assign_roles(&ids, &[bound("c", Player1)]);
        assert_eq!(roles, vec![Player2, Player3, Player1, Player4, Off]);
    }

    #[test]
    fn a_room_lamp_pad_feeds_the_room_and_player_one_does_not() {
        let roles = assign_roles(&["p1", "lamp"], &[bound("lamp", RoomLamp)]);
        assert_eq!(roles, vec![Player1, RoomLamp]);
        let look = RoleLookup::of(&roles);
        assert_eq!(look.player1(), Some(0));
        assert_eq!(look.room, Some(1));
        assert_eq!(look.remote, Some(0));
    }

    #[test]
    fn a_show_remote_feeds_the_rules_and_off_pads_are_ignored() {
        let roles = assign_roles(
            &["x", "remote", "dead"],
            &[bound("remote", ShowRemote), bound("dead", Off)],
        );
        assert_eq!(roles, vec![Player1, ShowRemote, Off]);
        let look = RoleLookup::of(&roles);
        assert_eq!(look.remote, Some(1));
        assert_eq!(look.room, Some(0));
        assert_eq!(look.players, [Some(0), None, None, None]);
        // Only an Off pad: nothing plays.
        let alone = RoleLookup::of(&assign_roles(&["dead"], &[bound("dead", Off)]));
        assert_eq!(alone, RoleLookup::default());
    }

    #[test]
    fn two_pads_bound_to_one_seat_give_it_to_the_first() {
        let roles = assign_roles(&["a", "b"], &[bound("a", Player2), bound("b", Player2)]);
        assert_eq!(roles, vec![Player2, Player1]);
    }

    #[test]
    fn a_pad_that_returns_keeps_its_role_whatever_its_order() {
        let binds = [bound("mac:01", RoomLamp)];
        assert_eq!(
            assign_roles(&["mac:01", "slot:1"], &binds),
            vec![RoomLamp, Player1]
        );
        assert_eq!(
            assign_roles(&["slot:1", "mac:01"], &binds),
            vec![Player1, RoomLamp]
        );
    }

    #[test]
    fn binding_a_seat_takes_it_from_the_pad_that_had_it() {
        let mut binds = vec![bound("a", Player1), bound("b", RoomLamp)];
        bind_role(&mut binds, "c", Player1);
        assert_eq!(binds, vec![bound("b", RoomLamp), bound("c", Player1)]);
        bind_role(&mut binds, "b", Player2);
        assert_eq!(binds, vec![bound("b", Player2), bound("c", Player1)]);
        // Off never takes anything from another pad.
        bind_role(&mut binds, "d", Off);
        bind_role(&mut binds, "e", Off);
        assert_eq!(binds.len(), 4);
    }

    #[test]
    fn roles_read_and_print_their_names() {
        for role in ControllerRole::ALL {
            assert_eq!(ControllerRole::parse(role.slug()), Some(role));
            assert_eq!(ControllerRole::parse(role.label()), Some(role));
        }
        assert_eq!(ControllerRole::parse("P3"), Some(Player3));
        assert_eq!(ControllerRole::parse("4"), Some(Player4));
        assert_eq!(ControllerRole::parse("p1"), Some(Player1));
        assert_eq!(ControllerRole::parse("2"), Some(Player2));
        assert_eq!(ControllerRole::parse("room"), Some(RoomLamp));
        assert_eq!(ControllerRole::parse("remote"), Some(ShowRemote));
        assert_eq!(ControllerRole::parse("banana"), None);
        assert_eq!(Player3.player(), Some(3));
        assert_eq!(RoomLamp.player(), None);
        assert_eq!(ControllerRole::default(), Player1);
        let toml = serde_json::to_string(&bound("slot:0", RoomLamp)).unwrap_or_default();
        assert!(toml.contains("room_lamp"), "{toml}");
    }
}
