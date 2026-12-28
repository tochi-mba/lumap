//! Who plays the running built-in game, and waiting for one who went away.
//!
//! The game takes the first players there are places for. When one of them loses their
//! controller (a flat battery, a pad carried out of reach) the game holds still and says who is
//! missing, on the wall and in the editor. It goes on by itself when they are back, or without
//! them when somebody says so: *Play without Pad 2* in the editor, or Cross (A) held for a
//! second on another player's controller. A show that runs by itself waits a few seconds only.

use super::pads::{listed, PadRoster, PadView};
use super::Editor;
use lumap_core::arcade::{most_players, player_rgb, ArcadeInput, Held, MAX_PLAYERS};
use lumap_sources::live_input::gamepad::{GamepadButtons, GamepadState};
use std::time::{Duration, Instant};

#[path = "join.rs"]
mod join;
#[path = "game_people.rs"]
mod people;

pub use people::{GamePerson, Presence};

/// Gone for less than this is a hiccup of the radio.
const MISSED: Duration = Duration::from_millis(400);
/// From when they are back until the game goes on: time to take it in both hands.
const TAKE_HOLD: Duration = Duration::from_secs(3);
/// How long a show that runs by itself waits for a player.
const SHOW_WAITS: Duration = Duration::from_secs(5);
/// A controller lost this often within [`BAD_LINK_IN`] has a bad link: waiting for it again and
/// again would be no game for the others.
const BAD_LINK: usize = 3;
const BAD_LINK_IN: Duration = Duration::from_mins(1);
/// How long Cross (A) is held to play on without those who are away.
const HELD: Duration = Duration::from_secs(1);
/// A stick pushed further than this is pushed by somebody: none drifts half way.
const STEERS: f32 = 0.5;

/// Somebody who has played in the running game.
#[derive(Debug, Clone, PartialEq)]
struct Joined {
    id: String,
    name: String,
    /// Which player of the game they are, from 1.
    place: u8,
    low: bool,
    /// Cross (A) was down at the last step.
    pressing: bool,
    /// Since when the controller is not here.
    gone: Option<Instant>,
}

/// The players the game waits for.
#[derive(Debug, Clone, PartialEq)]
pub struct AwayPlayers {
    /// Their controllers, in the order of their places: those that are not here, or all that
    /// were waited for once the last of them is back.
    ids: Vec<String>,
    /// Phone seat cookie IDs when waiting for quiet phone players.
    phone_seat_ids: Vec<String>,
    /// True when waiting for quiet phones rather than disconnected controllers.
    is_phone: bool,
    /// Seconds remaining until quiet phone seats are given back.
    seconds_left: Option<u64>,
    /// What those are called, in one go: "Pad 2 and Pad 3" or "Sam's phone".
    pub name: String,
    /// Which player of the game the first of them is.
    pub place: u8,
    /// Their batteries were low when they went.
    pub flat: bool,
    since: Instant,
    back: Option<Instant>,
    /// Nobody has been holding Cross since the game stopped, so a hold from now on is meant.
    let_go: bool,
    held: Option<Instant>,
    /// What the wall says about it now.
    said: String,
}

impl AwayPlayers {
    fn new(gone: &[Joined], now: Instant) -> Self {
        let mut away = Self {
            ids: Vec::new(),
            phone_seat_ids: Vec::new(),
            is_phone: false,
            seconds_left: None,
            name: String::new(),
            place: 1,
            flat: false,
            since: now,
            back: None,
            let_go: false,
            held: None,
            said: String::new(),
        };
        away.are(gone);
        away
    }

    fn for_phones(phones: &[(u8, String, String, u64)], now: Instant) -> Self {
        let mut away = Self {
            ids: Vec::new(),
            phone_seat_ids: Vec::new(),
            is_phone: true,
            seconds_left: None,
            name: String::new(),
            place: 1,
            flat: false,
            since: now,
            back: None,
            let_go: false,
            held: None,
            said: String::new(),
        };
        away.set_phones(phones);
        away
    }

    fn set_phones(&mut self, phones: &[(u8, String, String, u64)]) {
        let names: Vec<&str> = phones.iter().map(|(_, _, n, _)| n.as_str()).collect();
        self.name = listed(&names);
        self.ids = phones
            .iter()
            .map(|(seat, _, _, _)| format!("phone:{seat}"))
            .collect();
        self.phone_seat_ids = phones.iter().map(|(_, id, _, _)| id.clone()).collect();
        self.place = phones.first().map_or(1, |(seat, _, _, _)| *seat);
        self.seconds_left = phones.iter().map(|(_, _, _, left)| *left).min();
        self.flat = false;
        self.is_phone = true;
    }

    /// `gone` are the ones who are away now.
    fn are(&mut self, gone: &[Joined]) {
        let names: Vec<&str> = gone.iter().map(|j| j.name.as_str()).collect();
        self.name = listed(&names);
        self.ids = gone.iter().map(|j| j.id.clone()).collect();
        self.place = gone.first().map_or(1, |j| j.place);
        self.flat = gone.iter().all(|j| j.low);
    }

    /// True when the game is waiting for quiet phone players.
    #[must_use]
    pub const fn is_phone(&self) -> bool {
        self.is_phone
    }

    /// What the wall and the editor say about them.
    #[must_use]
    pub fn words(&self) -> String {
        let name = &self.name;
        let several = self.ids.len() > 1;
        if self.back.is_some() {
            let are = if several { "are" } else { "is" };
            format!("{name} {are} back. The game goes on in a moment.")
        } else if self.is_phone {
            let count = self
                .seconds_left
                .map_or_else(String::new, |s| format!(" - {s}"));
            format!("Waiting for {name}{count}")
        } else if self.flat {
            let battery = if several { "batteries" } else { "battery" };
            format!("The {battery} of {name} ran out. The game waits.")
        } else {
            format!("{name} went away. The game waits.")
        }
    }

    /// What the wall says: also how to play on without them, when there is somebody who can.
    fn wall_words(&self, others: bool) -> String {
        let words = self.words();
        if self.back.is_some() {
            return words;
        }
        if self.is_phone {
            return if others {
                format!("{words} ... or hold Cross (A) to play on without.")
            } else {
                format!("{words}.")
            };
        }
        if !others {
            return words;
        }
        let what = words.trim_end_matches('.');
        let them = if self.ids.len() > 1 { "them" } else { "it" };
        format!("{what}: hold Cross (A) to play on without {them}.")
    }

    /// Whether they are back and the game is about to go on.
    #[must_use]
    pub fn is_back(&self) -> bool {
        self.back.is_some()
    }
}

/// Who plays the running built-in game: whoever pressed a button since it opened, and Player 1
/// also by steering. A controller that is only switched on is nobody.
#[derive(Debug, Clone, Default)]
pub struct GamePlayers {
    joined: Vec<Joined>,
    /// Who was lost lately, and when.
    lost: Vec<(String, Instant)>,
    /// What the game says on the light of Player 2 and each one after (the heat under them).
    pub(super) lights: [Option<[u8; 3]>; MAX_PLAYERS - 1],
    waiting: Option<AwayPlayers>,
    /// What somebody used last, when anything was.
    held: Option<Held>,
    /// Who joins the game that is about to start.
    asking: join::Asking,
    /// The place of whoever plays with the keys, when it is not Player 1's.
    pub(super) keys_place: Option<u8>,
    /// Several play and none of them is Player 1.
    pub(super) first_out: bool,
    /// Since when a game has been left alone in a running show.
    alone_since: Option<Instant>,
}

impl GamePlayers {
    /// Whether `pad` plays in `place`: it has been used since the game opened, or is now.
    fn join(&mut self, place: u8, pad: &PadView) -> Option<&mut Joined> {
        // Player 1 may start with the mouse and steer with the stick or the touchpad alone.
        // Anybody further on takes a place by pressing: a stick may lie on its side.
        let [x, y] = [pad.state.left_x, pad.state.left_y].map(f32::abs);
        let steers = place == 1 && (x.max(y) > STEERS || pad.state.touch.is_some());
        let at = self.joined.iter().position(|j| j.id == pad.id);
        if at.is_none() && pad.state.buttons.0 == 0 && !steers {
            return None;
        }
        let at = at.unwrap_or_else(|| {
            self.joined.push(Joined {
                id: pad.id.clone(),
                name: String::new(),
                place,
                low: false,
                pressing: false,
                gone: None,
            });
            self.joined.len() - 1
        });
        let joined = &mut self.joined[at];
        joined.name.clone_from(&pad.label);
        joined.place = place;
        joined.low = pad.state.is_low_battery();
        Some(joined)
    }

    /// Whether `pad`, which is in `place`, has just pressed Cross (A); `None` while it does not
    /// play.
    pub(super) fn pressed(&mut self, place: u8, pad: &PadView) -> Option<bool> {
        let down = pad.state.buttons.has(GamepadButtons::SOUTH);
        let joined = self.join(place, pad)?;
        let fresh = down && !joined.pressing;
        joined.pressing = down;
        Some(fresh)
    }

    /// Whether the controller `id` plays.
    pub(super) fn plays(&self, id: &str) -> bool {
        self.joined.iter().any(|j| j.id == id)
    }

    /// The places of those whose controllers are not here now.
    pub(super) fn empty_places(&mut self, pads: &PadRoster) -> Vec<u8> {
        let gone = self.joined.iter_mut();
        let gone = gone.filter(|j| pads.find(&j.id).is_none());
        gone.map(|j| {
            j.pressing = false;
            j.place
        })
        .collect()
    }

    /// Those who are away now, in the order of their places.
    fn gone(&self) -> Vec<Joined> {
        let gone = self.joined.iter().filter(|j| j.gone.is_some());
        gone.cloned().collect()
    }

    /// Notes who is here at `now` and who is not.
    fn look(&mut self, pads: &PadRoster, now: Instant) {
        for j in &mut self.joined {
            j.gone = match pads.find(&j.id) {
                Some(_) => None,
                None => j.gone.or(Some(now)),
            };
        }
        self.joined.sort_by_key(|j| j.place);
    }
}

impl PadRoster {
    /// The controllers that play a game for `most`, each with which player they are, from 1. A
    /// seat the game has a place for is that place, so a player has one colour on the wall and
    /// on their controller. The seats after those take the places that are left over. A seat
    /// kept for a player who went away is still theirs.
    #[must_use]
    pub fn players(&self, most: u8) -> Vec<(u8, &PadView)> {
        let first = self.lookup.player1().and_then(|i| self.pads.get(i));
        let here = self.pads.iter();
        let here = here.filter_map(|p| Some((p.role.player()?, Some(p))));
        let kept = self.kept_seats().into_iter().map(|(_, seat)| (seat, None));
        let mut seated: Vec<(u8, Option<&PadView>)> =
            here.chain(kept).filter(|(seat, _)| *seat > 1).collect();
        seated.sort_by_key(|(seat, _)| *seat);
        let (mut places, over): (Vec<_>, Vec<_>) =
            seated.into_iter().partition(|(seat, _)| *seat <= most);
        for (_, pad) in over {
            let taken = |n: &u8| places.iter().any(|(place, _)| place == n);
            let Some(free) = (2..=most).find(|n| !taken(n)) else {
                break;
            };
            places.push((free, pad));
        }
        places.sort_by_key(|(place, _)| *place);
        let others = places.into_iter().filter_map(|(n, pad)| Some((n, pad?)));
        first.map(|p| (1, p)).into_iter().chain(others).collect()
    }
}

impl Editor {
    /// The players the running game waits for, if it waits for any.
    #[must_use]
    pub fn waiting_for_players(&self) -> Option<&AwayPlayers> {
        self.game.players.waiting.as_ref()
    }

    /// Which player of the running built-in game the controller `id` is, from 1. `None` for one
    /// that does not play, and while no game runs.
    #[must_use]
    pub fn place_in_game(&self, id: &str) -> Option<u8> {
        let most = most_players(self.builtin_game_kind()?);
        let players = self.game.pads.players(most);
        let place = players.into_iter().find(|(_, p)| p.id == id);
        place.map(|(place, _)| place)
    }

    /// Plays on without the players who went away. When the first of them was Player 1, the
    /// next one takes that seat. For quiet phones, gives their seats back at once so Resume
    /// sticks.
    pub fn play_on_without(&mut self) {
        let now = self.game.last_tick.unwrap_or_else(Instant::now);
        self.play_on_without_at(now);
    }

    fn play_on_without_at(&mut self, now: Instant) {
        let Some(away) = self.game.players.waiting.take() else {
            return;
        };
        if away.is_phone {
            for seat_id in &away.phone_seat_ids {
                self.drop_phone_seat_for_play_without(seat_id, now);
            }
            self.clear_wall_of(&away);
            self.game.paused = false;
            self.game.release_focus = true;
            self.remote_dirty = true;
            self.status = format!(
                "{} goes on without {}.",
                self.builtin_game_title(),
                away.name
            );
            return;
        }
        for id in &away.ids {
            if self.game.pads.find(id).is_none() {
                self.game.pads.release_seat(id);
            }
        }
        if away.is_back() {
            self.go_on(&away, "goes on");
        } else {
            self.go_on(&away, &format!("goes on without {}", away.name));
        }
    }

    /// Updates or starts the wall wait message for quiet phone players using the same
    /// [`AwayPlayers`] / [`Self::say_on_the_wall`] path as disconnected controllers.
    pub(super) fn wait_for_phones(&mut self, phones: &[(u8, String, String, u64)], now: Instant) {
        if phones.is_empty() {
            return;
        }
        let mut away = if let Some(mut existing) = self
            .game
            .players
            .waiting
            .take()
            .filter(AwayPlayers::is_phone)
        {
            existing.set_phones(phones);
            existing
        } else {
            AwayPlayers::for_phones(phones, now)
        };
        self.game.paused = true;
        self.status = away.words();
        self.say_on_the_wall(&mut away, now);
        self.game.players.waiting = Some(away);
    }

    /// Clears a phone wait message on the wall without affecting controller waits.
    pub(super) fn clear_phone_wait(&mut self) {
        if self
            .game
            .players
            .waiting
            .as_ref()
            .is_some_and(AwayPlayers::is_phone)
        {
            if let Some(away) = self.game.players.waiting.take() {
                self.clear_wall_of(&away);
            }
        }
    }

    /// The seat kept for the controller `id`, which is not here, is free again.
    pub fn give_seat_away(&mut self, id: &str) {
        let waited_for = self.waiting_for_players().filter(|away| !away.is_back());
        if waited_for.is_some_and(|away| away.ids == [id]) {
            self.play_on_without();
        } else {
            // The game goes on waiting for the others.
            let name = self.pad_name(id);
            self.game.pads.release_seat(id);
            self.game.players.joined.retain(|j| j.id != *id);
            self.status = format!("The seat of {name} is free.");
        }
    }

    /// True when the running game says by itself that the controller `id` went or is back, so
    /// that one event is not told twice.
    pub(super) fn game_tells_of(&self, id: &str) -> bool {
        let players = &self.game.players;
        let held_by_hand = self.game.paused && players.waiting.is_none();
        let hud = self.builtin_game_hud();
        !held_by_hand
            && players.joined.iter().any(|j| j.id == id)
            && hud.is_some_and(|hud| !hud.game_over && !hud.waiting_launch)
    }

    /// Somebody holds the game still by hand while it waits: it does not go on by itself then.
    /// `false` when it was not waiting.
    pub(super) fn stop_waiting(&mut self) -> bool {
        let away = self.game.players.waiting.take();
        if let Some(away) = &away {
            self.clear_wall_of(away);
        }
        away.is_some()
    }

    /// Forgets who played: a game starts or ends.
    pub(super) fn new_players(&mut self) {
        self.stop_waiting();
        self.reset_game_pause();
        self.game.players = GamePlayers::default();
    }

    /// What somebody last pressed something on, so the wall names its buttons: the phone, any
    /// player's controller, or the keys and the mouse. Before anything is used, Player 1's
    /// controller when there is one.
    pub(super) fn who_holds(&mut self, input: &ArcadeInput) -> Held {
        let game = &self.game;
        // Phone seats (`merge_phone_seats_input`) mark `input.held = Held::Phone` before
        // `who_holds` runs; preserve it so phone-seat players count as the holder instead of
        // falling through to `Pad` or `Keys`.
        let phone = game.phone_input_until.is_some()
            || game.phone_launch
            || game.phone_restart
            || input.held == Held::Phone;
        let pads = game.pads.players(self.most_in_game());
        let pressed = |pad: &GamepadState| {
            let pushed = pad.left_x.abs().max(pad.left_y.abs()) > STEERS;
            pad.buttons != GamepadButtons::default() || pushed || pad.touch.is_some()
        };
        // Only a controller has a stick.
        let pad = input.axis_x != 0.0
            || input.axis_y != 0.0
            || pads.iter().any(|(_, pad)| pressed(&pad.state));
        let moved = input.left || input.right || input.up || input.down;
        let keys = moved || input.launch || input.restart || input.pointer_x.is_some();
        let used = match (phone, pad, keys) {
            (true, ..) => Some(Held::Phone),
            (_, true, _) => Some(Held::Pad),
            (.., true) => Some(Held::Keys),
            _ => None,
        };
        let last = used.or(game.players.held);
        // One that is gone has no buttons to press.
        let last = last.filter(|&held| held != Held::Pad || pad || !pads.is_empty());
        let first = if game.pads.players(1).is_empty() {
            Held::Keys
        } else {
            Held::Pad
        };
        self.game.players.held = last;
        last.unwrap_or(first)
    }

    /// Holds the running game still while a player's controller is away. Called once a frame,
    /// before the game's step; `launch`: somebody pressed Launch this frame.
    pub(super) fn mind_the_players(&mut self, now: Instant, launch: bool) {
        if self.sync_game_blackout(now) {
            return;
        }
        self.poll_game_pause_buttons(now);
        if !self.builtin_game_active() {
            return;
        }
        if self.room_game_asks() {
            self.mind_who_is_in(now);
            return;
        }
        if self.game.players.waiting.is_some() {
            self.wait_for_players(now, launch);
            return;
        }
        let Some((kind, hud)) = self.builtin_game_kind().zip(self.builtin_game_hud()) else {
            return;
        };
        let pads = &self.game.pads;
        let players = &mut self.game.players;
        let playing = pads.players(most_players(kind));
        for (place, pad) in &playing {
            players.join(*place, pad);
        }
        // Between rounds nobody loses anything: who left then has left. And one that is here
        // but plays no longer (it was made a lamp) did so by choice.
        let between = hud.game_over || hud.waiting_launch;
        players.joined.retain(|j| {
            playing.iter().any(|(_, p)| p.id == j.id) || (!between && pads.find(&j.id).is_none())
        });
        players.look(pads, now);
        let missed = |j: &Joined| {
            let gone = j.gone.map(|at| now.saturating_duration_since(at));
            gone.is_some_and(|away| away >= MISSED)
        };
        if self.game.paused || !players.joined.iter().any(missed) {
            return;
        }
        // Whoever went with them is waited for in one go.
        let gone = self.without_bad_links(now);
        if gone.is_empty() {
            return;
        }
        let mut away = AwayPlayers::new(&gone, now);
        self.game.paused = true;
        self.status = away.words();
        self.say_on_the_wall(&mut away, now);
        self.game.players.waiting = Some(away);
    }

    /// Those who are away and are worth waiting for. One whose link keeps breaking loses its
    /// place, and the wall says so.
    fn without_bad_links(&mut self, now: Instant) -> Vec<Joined> {
        let players = &mut self.game.players;
        let lately = |at: Instant| now.saturating_duration_since(at) < BAD_LINK_IN;
        players.lost.retain(|(_, at)| lately(*at));
        let gone = players.gone();
        players
            .lost
            .extend(gone.iter().map(|j| (j.id.clone(), now)));
        let often = |j: &Joined| players.lost.iter().filter(|(id, _)| *id == j.id).count();
        let (bad, gone): (Vec<_>, Vec<_>) = gone.into_iter().partition(|j| often(j) >= BAD_LINK);
        players.joined.retain(|j| bad.iter().all(|b| b.id != j.id));
        for j in &bad {
            self.game.pads.release_seat(&j.id);
            let name = &j.name;
            let words = format!("{name} keeps losing its link. The game goes on without it.");
            self.status.clone_from(&words);
            let until = now + Duration::from_secs(4);
            self.rules.wall_toast = Some((words, player_rgb(j.place), now, until));
        }
        gone
    }

    fn wait_for_players(&mut self, now: Instant, launch: bool) {
        if self
            .game
            .players
            .waiting
            .as_ref()
            .is_some_and(AwayPlayers::is_phone)
        {
            if !self.game.paused {
                // A restart (not Resume) cleared `paused` without dropping the phone; clear the
                // stale wait banner so `check_phone_heartbeats` pauses for it again this tick.
                if let Some(away) = self.game.players.waiting.take() {
                    self.clear_wall_of(&away);
                }
                return;
            }
            let Some(mut away) = self.game.players.waiting.take() else {
                return;
            };
            let mut pads = self.game.pads.pads.iter();
            let holding = pads
                .any(|p| p.role.player().is_some() && p.state.buttons.has(GamepadButtons::SOUTH));
            away.let_go |= !holding;
            away.held = if holding && away.let_go {
                away.held.or(Some(now))
            } else {
                None
            };
            let held_for = away.held.map(|at| now.saturating_duration_since(at));
            let meant = held_for.is_some_and(|held| held >= HELD);
            let waited = now.saturating_duration_since(away.since);
            let alone_in_a_show = self.show_mode && waited >= SHOW_WAITS;
            self.game.players.waiting = Some(away);
            if meant || alone_in_a_show {
                self.play_on_without_at(now);
            }
            return;
        }
        if !self.game.paused {
            // Somebody pressed Resume game.
            self.play_on_without_at(now);
            return;
        }
        let Some(mut away) = self.game.players.waiting.take() else {
            return;
        };
        if launch {
            // Player 1's controller is gone, so this was the keyboard, a phone or another
            // controller that has their seat now: they play on with that.
            let gone = |j: &Joined| j.place == 1 && j.gone.is_some();
            self.game.players.joined.retain(|j| !gone(j));
        }
        self.game.players.look(&self.game.pads, now);
        let mut gone = self.game.players.gone();
        if away.is_back() && !gone.is_empty() {
            away.back = None;
            away.since = now;
            gone = self.without_bad_links(now);
        }
        match away.back {
            None if gone.is_empty() => {
                let joined = self.game.players.joined.iter();
                let back = joined.filter(|j| away.ids.contains(&j.id));
                let back: Vec<Joined> = back.cloned().collect();
                if back.is_empty() {
                    self.go_on(&away, "goes on");
                    return;
                }
                away.are(&back);
                away.back = Some(now);
                self.status = away.words();
            }
            None => {
                let before = std::mem::take(&mut away.ids);
                away.are(&gone);
                if away.ids != before {
                    self.status = away.words();
                }
            }
            Some(at) if now.saturating_duration_since(at) >= TAKE_HOLD => {
                let are = if away.ids.len() > 1 { "are" } else { "is" };
                self.go_on(&away, &format!("goes on: {} {are} back", away.name));
                return;
            }
            Some(_) => {}
        }
        let mut pads = self.game.pads.pads.iter();
        let holding =
            pads.any(|p| p.role.player().is_some() && p.state.buttons.has(GamepadButtons::SOUTH));
        away.let_go |= !holding;
        away.held = if holding && away.let_go {
            away.held.or(Some(now))
        } else {
            None
        };
        let held_for = away.held.map(|at| now.saturating_duration_since(at));
        let meant = held_for.is_some_and(|held| held >= HELD);
        let waited = now.saturating_duration_since(away.since);
        let alone_in_a_show = self.show_mode && waited >= SHOW_WAITS;
        let enough = !away.is_back() && (meant || alone_in_a_show);
        self.say_on_the_wall(&mut away, now);
        self.game.players.waiting = Some(away);
        if enough {
            self.play_on_without_at(now);
        }
    }

    fn go_on(&mut self, away: &AwayPlayers, how: &str) {
        self.clear_wall_of(away);
        let pads = &self.game.pads;
        let players = &mut self.game.players;
        players.joined.retain(|j| pads.find(&j.id).is_some());
        self.game.paused = false;
        self.game.release_focus = true;
        self.status = format!("{} {how}.", self.builtin_game_title());
    }

    /// Says on the wall, in the first one's own colour, who the game waits for.
    fn say_on_the_wall(&mut self, away: &mut AwayPlayers, now: Instant) {
        let mut pads = self.game.pads.pads.iter();
        let others = pads.any(|p| p.role.player().is_some() && !away.ids.contains(&p.id));
        away.said = away.wall_words(others);
        let from = away.back.unwrap_or(away.since);
        let until = now + Duration::from_secs(1);
        let words = away.said.clone();
        self.rules.wall_toast = Some((words, player_rgb(away.place), from, until));
    }

    fn clear_wall_of(&mut self, away: &AwayPlayers) {
        let ours = |(words, ..): &(String, [u8; 3], Instant, Instant)| *words == away.said;
        if self.rules.wall_toast.as_ref().is_some_and(ours) {
            self.rules.wall_toast = None;
        }
    }
}

#[cfg(test)]
#[path = "game_players_tests.rs"]
mod tests;
