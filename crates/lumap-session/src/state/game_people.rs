//! Everybody the Game card shows: who plays the running game with what, who is away, whose
//! controller is only switched on, and what they have scored. And the way from one game to the
//! next with the same people in it.

use super::super::Editor;
use lumap_core::arcade::{most_players, GameKind, Held, MAX_PLAYERS};
use std::time::Instant;

/// Whether somebody is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Presence {
    /// They play.
    Playing,
    /// Their controller or their phone went away.
    Away,
    /// Their controller is switched on, and nobody has pressed anything on it in this game.
    On,
}

/// Somebody in front of the wall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamePerson {
    /// Their seat, from 1: their colour, their shape and their number.
    pub seat: u8,
    /// What their controller is called, or `Phone 2`, or `Keys`.
    pub name: String,
    /// What they play with.
    pub held: Held,
    /// Whether they are there.
    pub presence: Presence,
    /// How full their controller's battery is, when it says so.
    pub battery: Option<&'static str>,
    /// It will not last long.
    pub low: bool,
    /// What they have scored, once somebody has.
    pub score: Option<u32>,
}

impl Editor {
    /// Everybody with a controller, a phone or the keys, in the order of their seats: those of
    /// the running game, or without one those who could play.
    #[must_use]
    pub fn game_people(&self, now: Instant) -> Vec<GamePerson> {
        let runs = self.builtin_game_active();
        let hud = self.builtin_game_hud().filter(|_| runs);
        let asks = hud.is_some_and(|hud| hud.joining.is_some());
        let most = if runs {
            self.most_in_game()
        } else {
            MAX_PLAYERS as u8
        };
        let players = &self.game.players;
        let person = |seat: u8, name: String, held: Held, presence: Presence| GamePerson {
            seat,
            name,
            held,
            presence,
            battery: None,
            low: false,
            score: None,
        };
        let mut all = Vec::new();
        for (place, pad) in self.game.pads.players(most) {
            let presence = if runs && players.plays(&pad.id) {
                Presence::Playing
            } else {
                Presence::On
            };
            all.push(GamePerson {
                battery: pad.state.battery,
                low: pad.state.is_low_battery(),
                ..person(place, pad.label.clone(), Held::Pad, presence)
            });
        }
        if runs {
            let gone = players.joined.iter();
            let gone = gone.filter(|j| self.game.pads.find(&j.id).is_none());
            all.extend(gone.map(|j| person(j.place, j.name.clone(), Held::Pad, Presence::Away)));
            for (seat, away) in self.phones_here(now) {
                let presence = if away {
                    Presence::Away
                } else {
                    Presence::Playing
                };
                all.push(person(seat, format!("Phone {seat}"), Held::Phone, presence));
            }
            let keys = if asks {
                players.keys_asking()
            } else {
                // With nobody else as Player 1, the keys are.
                let plays = |p: &GamePerson| p.seat == 1 && p.presence != Presence::On;
                let first = !players.first_out && !all.iter().any(plays);
                players.keys_place.or(first.then_some(1))
            };
            all.extend(keys.map(|seat| person(seat, "Keys".into(), Held::Keys, Presence::Playing)));
        }
        all.retain(|p| p.seat >= 1 && p.seat <= most);
        all.sort_by_key(|p| (p.seat, p.presence));
        if let Some(hud) = hud.filter(|_| !asks) {
            let alone = all.iter().filter(|p| p.presence != Presence::On).count() == 1;
            for p in all.iter_mut().filter(|p| p.presence != Presence::On) {
                let own = hud.scores.get(usize::from(p.seat) - 1).copied().flatten();
                p.score = own.or(alone.then_some(hud.score));
            }
        }
        all
    }

    /// The game that comes after the running one: the next in the list that everybody who plays
    /// has a place in.
    #[must_use]
    pub fn next_room_game(&self) -> GameKind {
        let now = self.builtin_game_kind().unwrap_or_default();
        let people = self.game_people(Instant::now());
        let playing = people.iter().filter(|p| p.presence != Presence::On);
        let seats = playing.map(|p| p.seat).max().unwrap_or(1);
        let at = GameKind::ALL.iter().position(|k| *k == now);
        let after = at.map_or(0, |at| at + 1);
        (0..GameKind::ALL.len())
            .map(|n| GameKind::ALL[(after + n) % GameKind::ALL.len()])
            .find(|k| most_players(*k) >= seats)
            .unwrap_or(GameKind::LightChase)
    }

    /// Ends the running game and opens [`Self::next_room_game`] with everybody who played in it
    /// already: they hold Cross (A) and it starts.
    pub fn open_next_room_game(&mut self) {
        let kind = self.next_room_game();
        let now = Instant::now();
        let people = self.game_people(now);
        let used = |held: Held| {
            let playing = people.iter().filter(|p| p.presence == Presence::Playing);
            playing.filter(|p| p.held == held).count() > 0
        };
        // Alone with nothing pressed, the keys are only thought to be Player 1.
        let keys = used(Held::Keys) && self.game.players.held == Some(Held::Keys);
        let mut joined = std::mem::take(&mut self.game.players.joined);
        joined.retain(|j| self.game.pads.find(&j.id).is_some());
        let phones = self.take_phones();
        self.open_room_game(kind);
        for j in &mut joined {
            j.pressing = true;
        }
        self.game.players.joined = joined;
        self.game.players.keys_come_along(keys);
        self.bring_phones(phones);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::player_seats::PhoneGamePacket;
    use super::*;
    use lumap_core::arcade::ArcadeInput;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadButtons, GamepadSource, GamepadState,
    };
    use std::time::Duration;

    fn pad(n: u8, buttons: u16) -> ControllerDevice {
        ControllerDevice {
            key: ControllerKey::Mac([n, 0, 0, 0, 0, 1]),
            slot: n,
            rumble_slot: Some(n),
            light: Some(n),
            state: GamepadState {
                connected: true,
                source: GamepadSource::SonyHid,
                battery: Some("Low"),
                buttons: GamepadButtons(buttons),
                ..GamepadState::default()
            },
        }
    }

    fn step(e: &mut Editor, pads: &[ControllerDevice], now: &mut Instant) {
        *now += Duration::from_millis(16);
        let first = e.set_pads_at(pads, *now);
        let mut input = ArcadeInput::default();
        e.apply_gamepad(first, &mut input);
        let input = e.local_game_input(*now, ArcadeInput::default(), input);
        e.tick_builtin_game(*now, input);
    }

    fn who(e: &Editor, now: Instant) -> Vec<(u8, String, Presence)> {
        let people = e.game_people(now).into_iter();
        people.map(|p| (p.seat, p.name, p.presence)).collect()
    }

    #[test]
    fn everybody_is_listed_with_what_they_play_with_and_their_score() {
        let mut e = Editor::new(demo_project(), None);
        let mut now = Instant::now();
        assert!(e.game_people(now).is_empty());
        e.set_pads_at(&[pad(1, 0), pad(2, 0)], now);
        let people = e.game_people(now);
        assert_eq!(people.len(), 2);
        assert!(people.iter().all(|p| p.presence == Presence::On && p.low));
        assert_eq!(people[0].battery, Some("Low"));

        e.start_room_game(GameKind::LightChase);
        step(&mut e, &[pad(1, 0), pad(2, 0)], &mut now);
        // Nobody has pressed: the keys may still play.
        let names: Vec<_> = who(&e, now).into_iter().map(|(_, n, _)| n).collect();
        assert_eq!(names, ["Keys", "Pad 1", "Pad 2"]);
        let south = GamepadButtons::SOUTH;
        step(&mut e, &[pad(1, south), pad(2, south)], &mut now);
        step(&mut e, &[pad(1, 0), pad(2, 0)], &mut now);
        let there = e.game_people(now);
        assert!(there.iter().all(|p| p.presence == Presence::Playing));
        assert!(there.iter().all(|p| p.score == Some(0)), "{there:?}");

        step(&mut e, &[pad(1, 0)], &mut now);
        let there = who(&e, now);
        assert_eq!(there[1], (2, "Pad 2".to_string(), Presence::Away));
    }

    #[test]
    fn the_next_game_is_one_for_everybody_and_they_are_in_it_already() {
        let mut e = Editor::new(demo_project(), None);
        let mut now = Instant::now();
        let two = [pad(1, 0), pad(2, 0)];
        step(&mut e, &two, &mut now);
        e.start_room_game(GameKind::MoteFetch);
        assert_eq!(e.next_room_game(), GameKind::RoomBreaker, "after the last");
        let south = GamepadButtons::SOUTH;
        step(&mut e, &[pad(1, south), pad(2, south)], &mut now);
        assert_eq!(e.next_room_game(), GameKind::LightChase, "for two");
        let phone = PhoneGamePacket {
            heartbeat: true,
            ..PhoneGamePacket::default()
        };
        assert!(e
            .apply_phone_seat_input("ana", false, phone, now, 1.0)
            .is_ok());

        e.open_next_room_game();
        assert_eq!(e.builtin_game_kind(), Some(GameKind::LightChase));
        step(&mut e, &two, &mut now);
        assert!(e.room_game_asks());
        assert_eq!(e.builtin_game_hud().unwrap().joining.unwrap().players, 3);
        assert_eq!(e.phone_seat_map().get("ana"), Some(&3));
    }
}
