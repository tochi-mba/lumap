//! Who plays the running built-in game, and waiting for one who went away.
//!
//! The game takes the first players there are places for. When one of them loses their
//! controller (a flat battery, a pad carried out of reach) the game holds still and says who is
//! missing, on the wall and in the editor. It goes on by itself when they are back, or without
//! them when somebody says so: *Play without Pad 2* in the editor, or Cross (A) held for a
//! second on another player's controller. A show that runs by itself waits a few seconds only.

use super::pads::{PadRoster, PadView};
use super::Editor;
use lumap_core::arcade::{most_players, player_rgb};
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::time::{Duration, Instant};

/// Gone for less than this is a hiccup of the radio.
const MISSED: Duration = Duration::from_millis(400);
/// From when it is back until the game goes on: time to take it in both hands.
const TAKE_HOLD: Duration = Duration::from_secs(3);
/// How long a show that runs by itself waits for a player.
const SHOW_WAITS: Duration = Duration::from_secs(5);
/// A controller lost this often within [`BAD_LINK_IN`] has a bad link: waiting for it again and
/// again would be no game for the others.
const BAD_LINK: usize = 3;
const BAD_LINK_IN: Duration = Duration::from_mins(1);
/// How long Cross (A) is held to play on without the one who is away.
const HELD: Duration = Duration::from_secs(1);
/// A stick pushed further than this is pushed by somebody: none drifts half way.
const STEERS: f32 = 0.5;

/// Somebody who has played in the running game.
#[derive(Debug, Clone, PartialEq)]
struct Joined {
    id: String,
    name: String,
    seat: u8,
    low: bool,
}

/// The player the game waits for.
#[derive(Debug, Clone, PartialEq)]
pub struct AwayPlayer {
    /// The controller's id.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// The seat it played in.
    pub seat: u8,
    /// Its battery was low when it went.
    pub flat: bool,
    since: Instant,
    back: Option<Instant>,
    /// Nobody has been holding Cross since the game stopped, so a hold from now on is meant.
    let_go: bool,
    held: Option<Instant>,
    /// What the wall says about it now.
    said: String,
}

impl AwayPlayer {
    /// What the wall and the editor say about them.
    #[must_use]
    pub fn words(&self) -> String {
        let name = &self.name;
        if self.back.is_some() {
            format!("{name} is back. The game goes on in a moment.")
        } else if self.flat {
            format!("The battery of {name} ran out. The game waits.")
        } else {
            format!("{name} went away. The game waits.")
        }
    }

    /// What the wall says: also how to play on without them, when there is somebody who can.
    fn wall_words(&self, others: bool) -> String {
        let words = self.words();
        if self.back.is_some() || !others {
            return words;
        }
        let what = words.trim_end_matches('.');
        format!("{what}: hold Cross (A) to play on without it.")
    }

    /// Whether it is back and the game is about to go on.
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
    missing: Option<(String, Instant)>,
    /// Who was lost lately, and when.
    lost: Vec<(String, Instant)>,
    /// What the game says on the light of the one who plays second (the heat under them).
    pub(super) second_light: Option<[u8; 3]>,
    waiting: Option<AwayPlayer>,
}

impl GamePlayers {
    /// Whether `pad` plays: it has been used since the game opened, or is now.
    pub(super) fn join(&mut self, pad: &PadView) -> bool {
        // Player 1 may start with the mouse and steer with the stick or the touchpad alone.
        // Anybody further on takes a place by pressing: a stick may lie on its side.
        let [x, y] = [pad.state.left_x, pad.state.left_y].map(f32::abs);
        let steers =
            pad.role.player() == Some(1) && (x.max(y) > STEERS || pad.state.touch.is_some());
        let now = Joined {
            id: pad.id.clone(),
            name: pad.label.clone(),
            seat: pad.role.player().unwrap_or(1),
            low: pad.state.is_low_battery(),
        };
        if let Some(j) = self.joined.iter_mut().find(|j| j.id == pad.id) {
            *j = now;
        } else if pad.state.buttons.0 == 0 && !steers {
            return false;
        } else {
            self.joined.push(now);
        }
        true
    }

    /// Whether the controller `id` plays.
    pub(super) fn plays(&self, id: &str) -> bool {
        self.joined.iter().any(|j| j.id == id)
    }

    /// Whether the one who plays second has no controller here now.
    pub(super) fn second_is_missing(&self, pads: &PadRoster) -> bool {
        self.joined
            .iter()
            .any(|j| j.seat > 1 && pads.find(&j.id).is_none())
    }
}

impl PadRoster {
    /// The controller that plays second in a game for two: the one in the lowest seat after
    /// Player 1's. A seat kept for a player who went away is still theirs.
    #[must_use]
    pub fn second_player(&self) -> Option<&PadView> {
        let seat = |p: &PadView| p.role.player().filter(|s| *s > 1);
        let second = self.pads.iter().filter(|p| seat(p).is_some());
        let second = second.min_by_key(|p| seat(p))?;
        let kept = self.kept_seats().into_iter().map(|(_, s)| s);
        let first_kept = kept.filter(|s| *s > 1).min();
        let here_first = first_kept.is_none_or(|k| Some(k) > seat(second));
        here_first.then_some(second)
    }

    /// The controllers that play a game for `most`, in the order of their seats.
    #[must_use]
    pub fn players(&self, most: u8) -> Vec<&PadView> {
        let first = self.lookup.player1().and_then(|i| self.pads.get(i));
        let second = self.second_player().filter(|_| most > 1);
        first.into_iter().chain(second).collect()
    }
}

impl Editor {
    /// The player the running game waits for, if it waits for one.
    #[must_use]
    pub fn waiting_for_player(&self) -> Option<&AwayPlayer> {
        self.game.players.waiting.as_ref()
    }

    /// Plays on without the player who went away. The others move up.
    pub fn play_on_without(&mut self) {
        let Some(away) = self.game.players.waiting.take() else {
            return;
        };
        self.game.pads.release_seat(&away.id);
        self.go_on(&away, &format!("goes on without {}", away.name));
    }

    /// The seat kept for the controller `id`, which is not here, is free again.
    pub fn give_seat_away(&mut self, id: &str) {
        if self
            .waiting_for_player()
            .is_some_and(|away| away.id == *id && !away.is_back())
        {
            self.play_on_without();
        } else {
            let name = self.pad_name(id);
            self.game.pads.release_seat(id);
            self.status = format!("The seat of {name} is free.");
        }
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
        self.game.players = GamePlayers::default();
    }

    /// Holds the running game still while a player's controller is away. Called once a frame,
    /// before the game's step; `launch`: somebody pressed Launch this frame.
    pub(super) fn mind_the_players(&mut self, now: Instant, launch: bool) {
        if self.game.players.waiting.is_some() {
            self.wait_for_player(now, launch);
            return;
        }
        let Some((kind, hud)) = self.builtin_game_kind().zip(self.builtin_game_hud()) else {
            return;
        };
        let pads = &self.game.pads;
        let players = &mut self.game.players;
        let playing = pads.players(most_players(kind));
        for pad in &playing {
            players.join(pad);
        }
        // Between rounds nobody loses anything: who left then has left. And one that is here
        // but plays no longer (it was made a lamp) did so by choice.
        let between = hud.game_over || hud.waiting_launch;
        players.joined.retain(|j| {
            playing.iter().any(|p| p.id == j.id) || (!between && pads.find(&j.id).is_none())
        });
        players.joined.sort_by_key(|j| j.seat);
        let gone = players.joined.iter().find(|j| pads.find(&j.id).is_none());
        let Some(gone) = gone.cloned() else {
            players.missing = None;
            return;
        };
        if self.game.paused {
            return;
        }
        let since = match &players.missing {
            Some((id, at)) if *id == gone.id => *at,
            _ => {
                players.missing = Some((gone.id.clone(), now));
                now
            }
        };
        if now.saturating_duration_since(since) < MISSED {
            return;
        }
        players.missing = None;
        let lately = |at: Instant| now.saturating_duration_since(at) < BAD_LINK_IN;
        players.lost.retain(|(_, at)| lately(*at));
        players.lost.push((gone.id.clone(), now));
        if players.lost.iter().filter(|(id, _)| *id == gone.id).count() >= BAD_LINK {
            players.joined.retain(|j| j.id != gone.id);
            self.game.pads.release_seat(&gone.id);
            let words = format!(
                "{} keeps losing its link. The game goes on without it.",
                gone.name
            );
            self.status.clone_from(&words);
            let until = now + Duration::from_secs(4);
            self.rules.wall_toast = Some((words, player_rgb(gone.seat), now, until));
            return;
        }
        let mut away = AwayPlayer {
            id: gone.id,
            name: gone.name,
            seat: gone.seat,
            flat: gone.low,
            since: now,
            back: None,
            let_go: false,
            held: None,
            said: String::new(),
        };
        self.game.paused = true;
        self.status = away.words();
        self.say_on_the_wall(&mut away, now);
        self.game.players.waiting = Some(away);
    }

    fn wait_for_player(&mut self, now: Instant, launch: bool) {
        if !self.game.paused {
            // Somebody pressed Resume game.
            self.play_on_without();
            return;
        }
        let Some(mut away) = self.game.players.waiting.take() else {
            return;
        };
        let here = self.game.pads.find(&away.id).is_some();
        match away.back {
            None if here => {
                away.back = Some(now);
                self.status = away.words();
            }
            Some(_) if !here => {
                away.back = None;
                away.since = now;
                self.status = away.words();
            }
            Some(at) if now.saturating_duration_since(at) >= TAKE_HOLD => {
                self.go_on(&away, &format!("goes on: {} is back", away.name));
                return;
            }
            _ => {}
        }
        let holding = self
            .game
            .pads
            .pads
            .iter()
            .any(|p| p.role.player().is_some() && p.state.buttons.has(GamepadButtons::SOUTH));
        away.let_go |= !holding;
        away.held = if holding && away.let_go {
            away.held.or(Some(now))
        } else {
            None
        };
        let meant = away
            .held
            .is_some_and(|at| now.saturating_duration_since(at) >= HELD);
        let waited = now.saturating_duration_since(away.since);
        if !here && launch && away.seat == 1 {
            // Their controller is gone, so this was the keyboard, a phone or another
            // controller that has their seat now: they play on with that.
            self.go_on(&away, "goes on");
            return;
        }
        let alone_in_a_show = self.show_mode && waited >= SHOW_WAITS;
        let say = !here && (meant || alone_in_a_show);
        self.say_on_the_wall(&mut away, now);
        self.game.players.waiting = Some(away);
        if say {
            self.play_on_without();
        }
    }

    fn go_on(&mut self, away: &AwayPlayer, how: &str) {
        self.clear_wall_of(away);
        let players = &mut self.game.players;
        if self.game.pads.find(&away.id).is_none() {
            players.joined.retain(|j| j.id != away.id);
        }
        self.game.paused = false;
        self.game.release_focus = true;
        self.status = format!("{} {how}.", self.builtin_game_title());
    }

    /// Says on the wall, in the player's own colour, who the game waits for.
    fn say_on_the_wall(&mut self, away: &mut AwayPlayer, now: Instant) {
        let mut pads = self.game.pads.pads.iter();
        let others = pads.any(|p| p.role.player().is_some() && p.id != away.id);
        away.said = away.wall_words(others);
        let from = away.back.unwrap_or(away.since);
        let until = now + Duration::from_secs(1);
        let words = away.said.clone();
        self.rules.wall_toast = Some((words, player_rgb(away.seat), from, until));
    }

    fn clear_wall_of(&mut self, away: &AwayPlayer) {
        let ours = |(words, ..): &(String, [u8; 3], Instant, Instant)| *words == away.said;
        if self.rules.wall_toast.as_ref().is_some_and(ours) {
            self.rules.wall_toast = None;
        }
    }
}

#[cfg(test)]
#[path = "game_players_tests.rs"]
mod tests;
