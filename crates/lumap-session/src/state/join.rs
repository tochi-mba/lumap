//! Who plays the game that is about to start: the controllers, the phones and the keys, told to
//! the picture that asks on the wall ([`lumap_core::arcade::Join`]) once a frame.
//!
//! Any button on a controller joins and Circle (B) leaves again. The first one in is Player 1.
//! Everybody has a seat of their own, and with it a colour, a shape and a number: a phone makes
//! room for the controller whose seat it has, and the keys take the first seat nobody has.

use super::super::game_input::SharedControl;
use super::super::pads::{PadRoster, PadView};
use super::super::Editor;
use super::GamePlayers;
use lumap_control::web::RemoteRole;
use lumap_core::arcade::{
    ArcadeHud, ArcadeInput, GameKind, Held, JoinCode, JoinList, Joiner, MAX_PLAYERS,
};
use lumap_core::haptics::ControllerRole;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

/// How long somebody whose controller went away keeps their place on the wall.
const STAYS: Duration = Duration::from_secs(5);
/// How long the wall says why a controller does not join.
const TOLD: Duration = Duration::from_secs(3);
/// How often the code for phones is looked at again: the network may have changed.
const CODE_EVERY: Duration = Duration::from_secs(2);
/// In a running show, nobody has come or pressed for this long: the show has its wall back.
const GIVES_BACK: Duration = Duration::from_mins(2);

/// What is known of those who join, besides their controllers.
#[derive(Debug, Clone, Default)]
pub(in super::super) struct Asking {
    /// Somebody plays with the keys or the mouse.
    keys: bool,
    /// They pressed since the last step.
    keys_pressed: bool,
    /// Controllers that have let go of the button they joined or left with.
    let_go: Vec<String>,
    /// Controllers whose players left again: they are not waited for.
    left: Vec<String>,
    /// What the wall says for a moment, and until when.
    note: Option<(String, Instant)>,
    /// The code for phones, the link it holds, and when that was looked at.
    code: Option<(Instant, String, Option<Arc<JoinCode>>)>,
    /// What the wall was told last.
    last: JoinList,
}

impl Asking {
    fn let_go(&self, id: &str) -> bool {
        self.let_go.iter().any(|i| i == id)
    }

    fn is_down(&mut self, id: &str) {
        self.let_go.retain(|i| i != id);
    }
}

impl GamePlayers {
    /// The place of whoever joins with the keys, while the wall asks.
    pub(super) fn keys_asking(&self) -> Option<u8> {
        let mut players = self.asking.last.players.iter();
        players.find(|j| j.held == Held::Keys).map(|j| j.seat)
    }

    /// Whoever played with the keys is in the next game too, when `they` did.
    pub(super) fn keys_come_along(&mut self, they: bool) {
        self.asking.keys = they;
    }

    /// The places of those who play with a controller.
    pub(in super::super) fn pad_places(&self) -> impl Iterator<Item = u8> + '_ {
        self.joined.iter().map(|j| j.place)
    }
}

/// What the controller `id` cannot do, when its button was pressed and it is nobody's to play
/// with.
fn why_not(role: ControllerRole, label: &str) -> Option<String> {
    match role {
        ControllerRole::Player(_) => None,
        ControllerRole::RoomLamp => Some(format!("{label} is a lamp here")),
        ControllerRole::ShowRemote => Some(format!("{label} runs the show")),
        ControllerRole::Off => Some(format!("{label} is not used here")),
    }
}

impl Editor {
    /// Opens the built-in game `kind` with the question who plays on the wall: it starts when
    /// everybody who joined holds Cross (A), when Start now is pressed, or by itself for one
    /// who is alone.
    pub fn open_room_game(&mut self, kind: GameKind) {
        self.start_game_with(kind, None, true);
    }

    /// [`Self::open_room_game`] for the game called `name`, a built-in one or one of the show's
    /// own. False, and nothing starts, when there is none.
    pub fn open_room_game_named(&mut self, name: &str) -> bool {
        if let Some(kind) = GameKind::parse(name) {
            self.open_room_game(kind);
            return true;
        }
        self.own_game_named(name)
            .is_some_and(|place| self.open_own_game(place))
    }

    /// Whether the wall asks who plays the game that is about to start.
    #[must_use]
    pub fn room_game_asks(&self) -> bool {
        self.builtin_game_hud()
            .is_some_and(|hud| hud.joining.is_some())
    }

    /// Starts the game now, with those who are in. False when the wall does not ask.
    pub fn start_game_now(&mut self) -> bool {
        if !self.room_game_asks() {
            return false;
        }
        if let Some(arcade) = &self.game.arcade {
            let mut game = arcade.lock().unwrap_or_else(PoisonError::into_inner);
            game.begin_now();
        }
        self.game.release_focus = true;
        true
    }

    /// The keys or the mouse were used while the wall asks: whoever that is plays too.
    pub(in super::super) fn note_keys(&mut self, keys: &ArcadeInput) {
        let used = keys.left || keys.right || keys.up || keys.down || keys.launch;
        if used && self.room_game_asks() {
            let asking = &mut self.game.players.asking;
            asking.keys = true;
            asking.keys_pressed |= keys.launch;
        }
    }

    /// Who came with a controller, who left and who is out of reach. Called once a frame while
    /// the wall asks.
    pub(super) fn mind_who_is_in(&mut self, now: Instant) {
        let most = self.most_in_game();
        let pads = &self.game.pads;
        let players = &mut self.game.players;
        let playing = pads.players(most);
        for pad in &pads.pads {
            let pressing = pad.state.buttons != GamepadButtons::default();
            if !pressing && !players.asking.let_go(&pad.id) {
                players.asking.let_go.push(pad.id.clone());
            }
            if let Some(why) = why_not(pad.role, &pad.label).filter(|_| pressing) {
                players.asking.note = Some((why, now + TOLD));
            }
        }
        for (place, pad) in &playing {
            let pressing = pad.state.buttons != GamepadButtons::default();
            let let_go = players.asking.let_go(&pad.id);
            if players.plays(&pad.id) {
                if let_go && pad.state.buttons.has(GamepadButtons::EAST) {
                    players.joined.retain(|j| j.id != pad.id);
                    players.asking.left.push(pad.id.clone());
                    players.asking.is_down(&pad.id);
                    continue;
                }
            } else {
                let left = players.asking.left.contains(&pad.id);
                if !pressing || (left && !let_go) {
                    continue;
                }
                players.asking.left.retain(|id| *id != pad.id);
                players.asking.is_down(&pad.id);
            }
            players.join(*place, pad);
        }
        // One that was made a lamp plays no longer, by choice; one that is gone may come back.
        players
            .joined
            .retain(|j| playing.iter().any(|(_, p)| p.id == j.id) || pads.find(&j.id).is_none());
        players.look(pads, now);
        let too_long = |at: Instant| now.saturating_duration_since(at) >= STAYS;
        let gone = players.joined.iter();
        let gone: Vec<String> = gone
            .filter(|j| j.gone.is_some_and(too_long))
            .map(|j| j.id.clone())
            .collect();
        players.joined.retain(|j| !gone.contains(&j.id));
        for id in &gone {
            self.game.pads.release_seat(id);
        }
    }

    /// Gives the first place to somebody who is in, when nobody there has it. True when a
    /// controller changes its seat for that: its part is told with the next frame.
    fn fill_the_first_place(&mut self) -> bool {
        let most = self.most_in_game();
        let phones = self.phone_seats();
        let taken = self.game.players.pad_places().any(|place| place == 1)
            || phones.contains(&1)
            || (most > 1 && self.game.players.asking.keys);
        if taken {
            return false;
        }
        let pads = &self.game.pads;
        let here = |id: &str| pads.find(id).is_some_and(|p| p.role.player().is_some());
        let joined = self.game.players.joined.iter();
        let next = joined
            .filter(|j| here(&j.id))
            .min_by_key(|j| j.place)
            .map(|j| j.id.clone());
        // In a game for one, whoever presses first plays it, whichever controller that is.
        let pressing = pads.pads.iter().find(|p| {
            most == 1
                && p.role.player().is_some_and(|seat| seat > 1)
                && p.state.buttons != GamepadButtons::default()
                && !self.game.players.asking.left.contains(&p.id)
        });
        if let Some(id) = next.or_else(|| pressing.map(|p| p.id.clone())) {
            return self.game.pads.lead(&id);
        }
        if let Some(seat) = phones.first() {
            self.move_phone(*seat, 1);
        }
        false
    }

    /// Phones that have the place of a controller somebody plays with, or presses now, move to
    /// a free one.
    pub(in super::super) fn phones_make_room(&mut self) {
        let most = self.most_in_game();
        if most < 2 {
            return;
        }
        let phones = self.phone_seats();
        if phones.is_empty() {
            return;
        }
        let pads: Vec<u8> = self
            .game
            .pads
            .players(most)
            .into_iter()
            .filter(|(_, p)| {
                self.game.players.plays(&p.id) || p.state.buttons != GamepadButtons::default()
            })
            .map(|(place, _)| place)
            .collect();
        for seat in phones {
            if pads.contains(&seat) {
                let all = self.phone_seats();
                let free = |n: &u8| !pads.contains(n) && !all.contains(n);
                if let Some(to) = (1..=most).find(free) {
                    self.move_phone(seat, to);
                }
            }
        }
    }

    /// The first place that no player and no phone has, one with no controller waiting for its
    /// player before the others.
    pub(in super::super) fn free_place(&self) -> Option<u8> {
        let most = self.most_in_game().min(MAX_PLAYERS as u8);
        let phones = self.phone_seats();
        let free = |n: &u8| self.game.players.pad_places().all(|p| p != *n) && !phones.contains(n);
        let pads = self.game.pads.players(most);
        let quiet = |n: &u8| pads.iter().all(|(place, _)| place != n);
        // The first is Player 1's: that one is taken even with a controller lying there.
        (1..=most)
            .find(|n| free(n) && (*n == 1 || quiet(n)))
            .or_else(|| (1..=most).find(free))
    }

    /// The code for phones, while the phone remote runs.
    fn phone_code(&mut self, now: Instant) -> Option<Arc<JoinCode>> {
        let asking = &self.game.players.asking;
        let lately = |at: Instant| now.saturating_duration_since(at) < CODE_EVERY;
        if let Some((_, _, code)) = asking.code.as_ref().filter(|(at, ..)| lately(*at)) {
            return code.clone();
        }
        let link = self.remote_role_url(RemoteRole::Game).unwrap_or_default();
        let same = asking.code.as_ref().filter(|(_, url, _)| *url == link);
        let code = match same {
            Some((_, _, code)) => code.clone(),
            None if link.is_empty() => None,
            None => lumap_control::web::qr_modules(&link)
                .map(|(side, dark)| Arc::new(JoinCode { side, dark })),
        };
        self.game.players.asking.code = Some((now, link, code.clone()));
        code
    }

    /// Everybody who is in now, and what else the wall says. `phones` is what the phones did
    /// since the last step.
    fn who_is_in(&mut self, phones: &ArcadeInput, now: Instant) -> JoinList {
        let most = self.most_in_game();
        let mut list = JoinList {
            code: self.phone_code(now),
            calm: self.game.calm,
            ..JoinList::default()
        };
        let pads: &PadRoster = &self.game.pads;
        let players = &self.game.players;
        for j in players.joined.iter().filter(|j| j.place <= most) {
            let pad = pads.find(&j.id);
            let held = pad.is_some_and(|p| p.state.buttons.has(GamepadButtons::SOUTH));
            list.players.push(Joiner {
                seat: j.place,
                name: j.name.clone(),
                held: Held::Pad,
                holding: held && players.asking.let_go(&j.id),
                pressed: false,
                here: pad.is_some(),
            });
        }
        for (seat, away) in self.phones_here(now) {
            if seat <= most && list.players.iter().all(|j| j.seat != seat) {
                list.players.push(Joiner {
                    seat,
                    name: format!("Phone {seat}"),
                    held: Held::Phone,
                    holding: false,
                    pressed: phones.pressed(usize::from(seat - 1)),
                    here: !away,
                });
            }
        }
        if players.asking.keys {
            let free = self.free_place();
            if let Some(seat) = free.filter(|n| list.players.iter().all(|j| j.seat != *n)) {
                list.players.push(Joiner {
                    seat,
                    name: "Keys".into(),
                    held: Held::Keys,
                    holding: false,
                    pressed: players.asking.keys_pressed,
                    here: true,
                });
            }
        }
        list.players.sort_by_key(|j| j.seat);
        let idle = pads.players(most).into_iter();
        list.waiting = idle
            .filter(|(_, p)| !players.plays(&p.id))
            .filter(|(_, p)| !players.asking.left.contains(&p.id))
            .count();
        let note = players.asking.note.as_ref();
        list.note = note
            .filter(|(_, until)| now < *until)
            .map(|(words, _)| words.clone());
        list
    }

    /// Tells the wall who is in, and gives back the input of a step in which nobody plays yet.
    pub(in super::super) fn join_input(&mut self, now: Instant) -> ArcadeInput {
        // Keys pressed in a projector window or on the canvas were noted when they came.
        self.game.queued_input = None;
        if std::mem::take(&mut self.game.phone_launch) {
            // The owner's own phone, which has no seat: it starts the game.
            self.start_game_now();
        }
        self.game.phone_restart = false;
        self.phones_make_room();
        let moves = self.fill_the_first_place();
        let mut phones = ArcadeInput::default();
        self.merge_phone_seats_input(now, &mut phones);
        let held = self.who_holds(&ArcadeInput {
            launch: self.game.players.asking.keys_pressed,
            ..ArcadeInput::default()
        });
        if !moves {
            let list = self.who_is_in(&phones, now);
            self.game.players.asking.keys_pressed = false;
            if let Some(arcade) = &self.game.arcade {
                let mut game = arcade.lock().unwrap_or_else(PoisonError::into_inner);
                game.meet(&list);
            }
            self.game.players.asking.last = list;
        }
        ArcadeInput {
            held,
            ..ArcadeInput::default()
        }
    }

    /// The game has started with those who were in: they keep their places, and whoever was
    /// out of reach is not waited for.
    pub(in super::super) fn the_game_begins(&mut self, now: Instant) {
        let asking = std::mem::take(&mut self.game.players.asking);
        let in_now: Vec<&Joiner> = asking.last.players.iter().filter(|j| j.here).collect();
        for (seat, away) in self.phones_here(now) {
            if away {
                self.let_phone_go(seat);
            }
        }
        let pads = &self.game.pads;
        let players = &mut self.game.players;
        let mut gone = Vec::new();
        players.joined.retain_mut(|j| {
            let pad = pads.find(&j.id);
            // Cross is still down from the hold: that is not a press in the game.
            j.pressing = pad.is_some_and(|p| p.state.buttons.has(GamepadButtons::SOUTH));
            if pad.is_none() {
                gone.push(j.id.clone());
            }
            pad.is_some()
        });
        let keys = in_now.iter().find(|j| j.held == Held::Keys).map(|j| j.seat);
        let first = in_now.iter().find(|j| j.seat == 1).map(|j| j.held);
        players.keys_place = keys.filter(|seat| *seat > 1);
        players.first_out = in_now.len() > 1 && first.is_none();
        let both = keys.is_some() && first == Some(Held::Pad);
        self.game.shared_control = SharedControl::agreed(both);
        for id in &gone {
            self.game.pads.release_seat(id);
        }
        let kind = self.builtin_game_kind().unwrap_or_default();
        let own = self.game.own_running;
        let own = own.and_then(|place| self.project.game.own.get(place));
        let (title, how) = own.map_or_else(
            || (kind.title().to_string(), kind.how_to_play().to_string()),
            |rules| (rules.name.clone(), rules.sentence()),
        );
        self.status = match in_now.len() {
            0 | 1 => format!("{title}: {how}"),
            n => format!("{title} with {n} players: {how}"),
        };
        self.remote_dirty = true;
    }

    /// In a show that runs by itself nobody is there to press End the game: when nobody has
    /// come to play, or a game that is over has been left alone, the show has its wall back.
    pub(in super::super) fn give_the_wall_back(&mut self, now: Instant, hud: &ArcadeHud) {
        let nobody = hud.joining.is_some_and(|join| join.players == 0);
        let pressed =
            |p: &PadView| p.role.player().is_some() && p.state.buttons != GamepadButtons::default();
        let alone = nobody || (hud.joining.is_none() && hud.game_over);
        if !self.show_mode || !alone || self.game.pads.pads.iter().any(pressed) {
            self.game.players.alone_since = None;
            return;
        }
        let since = *self.game.players.alone_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= GIVES_BACK {
            let title = self.builtin_game_title();
            self.exit_arcade_to_wall();
            self.status = format!("{title} was left alone: the show has its wall back");
        }
    }
}

#[cfg(test)]
#[path = "join_tests.rs"]
mod tests;
