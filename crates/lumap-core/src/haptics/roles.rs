//! Several controllers at once, each with a role.
//!
//! Every controller the hub sees has a stable id (`mac:...` when its MAC address is known,
//! `slot:N` for an `XInput` pad that reports none). The show keeps a list of [`RoleBinding`]s
//! from id to [`ControllerRole`]; [`assign_roles`] gives every connected pad its role for this
//! frame and [`RoleLookup`] says which pad plays which part:
//!
//! - **Players** drive games, one pad to a seat, and there is a seat for every pad. A built-in
//!   game takes as many of the first ones as it has places for
//!   ([`crate::arcade::most_players`]); the others wait for a free place.
//! - **Room lamps** stand in the room, as many as there are pads: their light bars glow, their
//!   triggers pulse the room effects, and a Tesla arc that strikes one buzzes it.
//! - **Show remotes** feed the controller rules (their buttons fire rule actions such as GO).
//! - **Off** is ignored entirely.
//!
//! A pad with no binding takes the first free player seat, so one controller on its own is
//! Player 1 and, with no room-lamp or show-remote pad, also feeds the room and the rules:
//! exactly how lumap behaved before it knew about several controllers. A pad that drops out
//! and comes back keeps its binding, because the binding is by id, not by order.

use serde::{Deserialize, Serialize};
use std::ops::Index;

/// The part one controller plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum ControllerRole {
    /// A player, by seat (`1` is Player 1, which drives the built-in game).
    Player(u8),
    /// Stands in the room as a lamp and feeds the room effects.
    RoomLamp,
    /// Feeds the controller rules (a hand-held show remote).
    ShowRemote,
    /// Ignored.
    Off,
}

impl Default for ControllerRole {
    fn default() -> Self {
        Self::Player1
    }
}

impl From<ControllerRole> for String {
    fn from(role: ControllerRole) -> Self {
        role.slug()
    }
}

impl TryFrom<String> for ControllerRole {
    type Error = String;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s).ok_or_else(|| format!("no controller role is called \"{s}\""))
    }
}

impl ControllerRole {
    /// The first seat, which drives the built-in game.
    #[allow(non_upper_case_globals)]
    pub const Player1: Self = Self::Player(1);
    /// The second seat: the other cursor in a built-in game for two.
    #[allow(non_upper_case_globals)]
    pub const Player2: Self = Self::Player(2);

    /// The roles a menu offers with `pads` controllers about: a seat for each of them (four at
    /// least), then the rest.
    #[must_use]
    pub fn menu(pads: usize) -> Vec<Self> {
        let seats = u8::try_from(pads.max(4)).unwrap_or(u8::MAX);
        (1..=seats)
            .map(Self::Player)
            .chain([Self::RoomLamp, Self::ShowRemote, Self::Off])
            .collect()
    }

    /// Text shown on the role menu.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Player(n) => format!("Player {n}"),
            Self::RoomLamp => "Room lamp".into(),
            Self::ShowRemote => "Show remote".into(),
            Self::Off => "Off".into(),
        }
    }

    /// Wire slug (OSC, the lab API and the project file): `player1`, `room_lamp`, ...
    #[must_use]
    pub fn slug(self) -> String {
        match self {
            Self::Player(n) => format!("player{n}"),
            Self::RoomLamp => "room_lamp".into(),
            Self::ShowRemote => "show_remote".into(),
            Self::Off => "off".into(),
        }
    }

    /// Parses a slug or a label.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let t = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        match t.as_str() {
            "room_lamp" | "room" | "lamp" => Some(Self::RoomLamp),
            "show_remote" | "remote" => Some(Self::ShowRemote),
            "off" => Some(Self::Off),
            _ => {
                let n = t
                    .strip_prefix("player")
                    .or_else(|| t.strip_prefix('p'))
                    .unwrap_or(&t);
                n.trim_start_matches('_')
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .map(Self::Player)
            }
        }
    }

    /// The player number (from `1`) for a player seat.
    #[must_use]
    pub const fn player(self) -> Option<u8> {
        match self {
            Self::Player(n) => Some(n),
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

/// [`assign_roles_held`] with no seat held from before.
#[must_use]
pub fn assign_roles(ids: &[&str], bindings: &[RoleBinding]) -> Vec<ControllerRole> {
    assign_roles_held(ids, bindings, &[])
}

/// Gives each connected controller (`ids`, in the hub's order) its role this frame.
///
/// A bound pad takes its bound role, except a player seat an earlier pad already holds, which
/// it gives up as if unbound. Unbound pads then take player seats: the one they already sat in
/// (`held`, by id) when no bound pad wants it, else the first seat that is neither taken nor
/// held for somebody else. A pad that is only away keeps its seat for as long as `held` lists
/// it, so nobody changes sides because a battery was swapped. There is a seat for every pad.
#[must_use]
pub fn assign_roles_held(
    ids: &[&str],
    bindings: &[RoleBinding],
    held: &[(String, u8)],
) -> Vec<ControllerRole> {
    let mut out: Vec<Option<ControllerRole>> = Vec::with_capacity(ids.len());
    let mut taken: Vec<u8> = Vec::new();
    for id in ids {
        let bound = bindings.iter().find(|b| b.id == *id).map(|b| b.role);
        // A player seat goes to the first pad bound to it.
        out.push(match bound.and_then(ControllerRole::player) {
            Some(seat) if taken.contains(&seat) => None,
            Some(seat) => {
                taken.push(seat);
                bound
            }
            None => bound,
        });
    }
    for (slot, id) in out.iter_mut().zip(ids) {
        let kept = held.iter().find(|(h, _)| h == id).map(|(_, seat)| *seat);
        if let (None, Some(seat)) = (*slot, kept) {
            if !taken.contains(&seat) {
                taken.push(seat);
                *slot = Some(ControllerRole::Player(seat));
            }
        }
    }
    out.into_iter()
        .zip(ids)
        .map(|(role, id)| {
            role.unwrap_or_else(|| {
                let kept_for_another =
                    |seat: u8| held.iter().any(|(h, s)| *s == seat && h.as_str() != *id);
                (1..=u8::MAX)
                    .find(|seat| !taken.contains(seat) && !kept_for_another(*seat))
                    .map_or(ControllerRole::Off, |seat| {
                        taken.push(seat);
                        ControllerRole::Player(seat)
                    })
            })
        })
        .collect()
}

/// The pad in each player seat, by index into the hub's list (`seats[0]` is Player 1). A seat
/// nobody sits in, however high, reads as `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seats(Vec<Option<usize>>);

impl Index<usize> for Seats {
    type Output = Option<usize>;

    fn index(&self, seat: usize) -> &Option<usize> {
        self.0.get(seat).unwrap_or(&None)
    }
}

impl Seats {
    /// How many pads sit in a player seat.
    #[must_use]
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
}

/// Which connected pad (by index into the hub's list) plays which part.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoleLookup {
    /// The pad in each player seat (`players[0]` is Player 1).
    pub players: Seats,
    /// Every pad that is a room lamp. Empty when none is.
    pub lamps: Vec<usize>,
    /// The first pad feeding the room: the first room-lamp pad, else Player 1.
    pub room: Option<usize>,
    /// Every pad feeding the controller rules: the show-remote pads, else Player 1.
    pub remotes: Vec<usize>,
    /// The first of them.
    pub remote: Option<usize>,
}

impl RoleLookup {
    /// Reads the roles [`assign_roles`] gave.
    #[must_use]
    pub fn of(roles: &[ControllerRole]) -> Self {
        let all = |want: ControllerRole| -> Vec<usize> {
            (0..roles.len()).filter(|i| roles[*i] == want).collect()
        };
        let mut seats = Vec::new();
        for (i, role) in roles.iter().enumerate() {
            let Some(seat) = role.player().map(|n| usize::from(n.max(1)) - 1) else {
                continue;
            };
            if seats.len() <= seat {
                seats.resize(seat + 1, None);
            }
            seats[seat] = seats[seat].or(Some(i));
        }
        let players = Seats(seats);
        let lamps = all(ControllerRole::RoomLamp);
        let mut remotes = all(ControllerRole::ShowRemote);
        if remotes.is_empty() {
            remotes.extend(players[0]);
        }
        Self {
            room: lamps.first().copied().or(players[0]),
            remote: remotes.first().copied(),
            players,
            lamps,
            remotes,
        }
    }

    /// The pad in seat Player 1.
    #[must_use]
    pub fn player1(&self) -> Option<usize> {
        self.players[0]
    }
}

/// Binds `id` to `role` in `bindings`. A player seat held by another binding is taken from it
/// (that pad goes back to choosing a free seat), so two pads never claim the same seat. Any
/// number of pads can be room lamps, show remotes or off.
pub fn bind_role(bindings: &mut Vec<RoleBinding>, id: &str, role: ControllerRole) {
    if role.player().is_some() {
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use ControllerRole::{Off, Player, RoomLamp, ShowRemote};

    fn bound(id: &str, role: ControllerRole) -> RoleBinding {
        RoleBinding {
            id: id.into(),
            role,
        }
    }

    #[test]
    fn one_unbound_pad_is_player_one_and_feeds_the_room_and_rules() {
        let roles = assign_roles(&["slot:0"], &[]);
        assert_eq!(roles, vec![Player(1)]);
        let look = RoleLookup::of(&roles);
        assert_eq!(look.player1(), Some(0));
        assert_eq!(look.room, Some(0));
        assert_eq!(look.remote, Some(0));
        assert!(look.lamps.is_empty(), "nobody was made a lamp");
        assert_eq!(RoleLookup::of(&[]), RoleLookup::default());
    }

    #[test]
    fn there_is_a_seat_for_every_unbound_pad() {
        let ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
        let roles = assign_roles(&ids, &[bound("c", Player(1))]);
        let seats: Vec<u8> = roles.iter().filter_map(|r| r.player()).collect();
        assert_eq!(seats, [2, 3, 1, 4, 5, 6, 7, 8, 9]);
        let look = RoleLookup::of(&roles);
        assert_eq!(look.players.count(), 9);
        assert_eq!(look.players[8], Some(8));
        assert_eq!(look.players[40], None, "an empty seat, however high");
    }

    #[test]
    fn any_number_of_pads_can_be_lamps() {
        let ids = ["p1", "l1", "l2", "l3", "l4", "l5"];
        let mut binds = Vec::new();
        for id in &ids[1..] {
            bind_role(&mut binds, id, RoomLamp);
        }
        let roles = assign_roles(&ids, &binds);
        assert_eq!(roles[0], Player(1));
        assert!(roles[1..].iter().all(|r| *r == RoomLamp), "{roles:?}");
        let look = RoleLookup::of(&roles);
        assert_eq!(look.lamps, [1, 2, 3, 4, 5]);
        assert_eq!(look.room, Some(1), "the first lamp");
        assert_eq!(look.remote, Some(0));
    }

    #[test]
    fn with_every_pad_a_lamp_nobody_plays_and_nothing_fires_rules() {
        let binds = [bound("a", RoomLamp), bound("b", RoomLamp)];
        let look = RoleLookup::of(&assign_roles(&["a", "b"], &binds));
        assert_eq!(look.player1(), None);
        assert_eq!(look.players.count(), 0);
        assert_eq!((look.remote, look.remotes.len()), (None, 0));
        assert_eq!(look.lamps, [0, 1]);
    }

    #[test]
    fn show_remotes_feed_the_rules_and_off_pads_are_ignored() {
        let roles = assign_roles(
            &["x", "remote", "dead", "other"],
            &[
                bound("remote", ShowRemote),
                bound("dead", Off),
                bound("other", ShowRemote),
            ],
        );
        assert_eq!(roles, vec![Player(1), ShowRemote, Off, ShowRemote]);
        let look = RoleLookup::of(&roles);
        assert_eq!(look.remote, Some(1));
        assert_eq!(look.remotes, [1, 3]);
        assert_eq!(look.room, Some(0));
        assert_eq!((look.player1(), look.players.count()), (Some(0), 1));
        // Only an Off pad: nothing plays.
        let alone = RoleLookup::of(&assign_roles(&["dead"], &[bound("dead", Off)]));
        assert_eq!(alone, RoleLookup::default());
    }

    #[test]
    fn two_pads_bound_to_one_seat_give_it_to_the_first() {
        let binds = [bound("a", Player(2)), bound("b", Player(2))];
        assert_eq!(
            assign_roles(&["a", "b"], &binds),
            vec![Player(2), Player(1)]
        );
    }

    #[test]
    fn a_pad_that_returns_keeps_its_role_whatever_its_order() {
        let binds = [bound("mac:01", RoomLamp)];
        assert_eq!(
            assign_roles(&["mac:01", "slot:1"], &binds),
            vec![RoomLamp, Player(1)]
        );
        assert_eq!(
            assign_roles(&["slot:1", "mac:01"], &binds),
            vec![Player(1), RoomLamp]
        );
    }

    #[test]
    fn nobody_changes_seats_when_a_pad_drops_out_or_comes_back_in_another_order() {
        let held = [("a".to_string(), 1), ("b".to_string(), 2)];
        // Player 1 is away for a moment: Player 2 stays where it is, and so does a newcomer.
        assert_eq!(assign_roles_held(&["b"], &[], &held), vec![Player(2)]);
        assert_eq!(
            assign_roles_held(&["c", "b"], &[], &held),
            vec![Player(3), Player(2)]
        );
        // Back in another order.
        assert_eq!(
            assign_roles_held(&["b", "a"], &[], &held),
            vec![Player(2), Player(1)]
        );
        // A pad chosen for a seat takes it, whoever sat there.
        assert_eq!(
            assign_roles_held(&["a", "c"], &[bound("c", Player(1))], &held),
            vec![Player(3), Player(1)]
        );
    }

    #[test]
    fn binding_a_seat_takes_it_from_the_pad_that_had_it() {
        let mut binds = vec![bound("a", Player(1)), bound("b", RoomLamp)];
        bind_role(&mut binds, "c", Player(1));
        assert_eq!(binds, vec![bound("b", RoomLamp), bound("c", Player(1))]);
        bind_role(&mut binds, "b", Player(2));
        assert_eq!(binds, vec![bound("b", Player(2)), bound("c", Player(1))]);
        // A lamp, a remote or Off never takes anything from another pad.
        for (id, role) in [
            ("d", Off),
            ("e", Off),
            ("f", RoomLamp),
            ("g", RoomLamp),
            ("h", ShowRemote),
            ("i", ShowRemote),
        ] {
            bind_role(&mut binds, id, role);
        }
        assert_eq!(binds.len(), 8);
    }

    #[test]
    fn roles_read_and_print_their_names() {
        let menu = ControllerRole::menu(6);
        assert_eq!(menu.len(), 9, "six seats and the three other parts");
        assert_eq!(ControllerRole::menu(1).len(), 7, "four seats at least");
        for role in menu {
            assert_eq!(ControllerRole::parse(&role.slug()), Some(role));
            assert_eq!(ControllerRole::parse(&role.label()), Some(role));
        }
        assert_eq!(ControllerRole::parse("P3"), Some(Player(3)));
        assert_eq!(ControllerRole::parse("4"), Some(Player(4)));
        assert_eq!(ControllerRole::parse("p1"), Some(ControllerRole::Player1));
        assert_eq!(ControllerRole::parse("player12"), Some(Player(12)));
        assert_eq!(ControllerRole::parse("room"), Some(RoomLamp));
        assert_eq!(ControllerRole::parse("remote"), Some(ShowRemote));
        for wrong in ["banana", "player0", "p", "player", "player999", ""] {
            assert_eq!(ControllerRole::parse(wrong), None, "{wrong}");
        }
        assert_eq!(Player(3).player(), Some(3));
        assert_eq!(RoomLamp.player(), None);
        assert_eq!(ControllerRole::default(), Player(1));
    }

    #[test]
    fn roles_keep_the_names_older_shows_wrote() {
        for (text, role) in [
            ("\"player1\"", Player(1)),
            ("\"player4\"", Player(4)),
            ("\"room_lamp\"", RoomLamp),
            ("\"show_remote\"", ShowRemote),
            ("\"off\"", Off),
        ] {
            assert_eq!(serde_json::from_str::<ControllerRole>(text).unwrap(), role);
            assert_eq!(serde_json::to_string(&role).unwrap(), text);
        }
        assert!(serde_json::from_str::<ControllerRole>("\"driver\"").is_err());
    }
}
