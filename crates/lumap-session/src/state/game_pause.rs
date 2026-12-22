//! What holds the running built-in game still, besides a player whose controller went away
//! ([`super::game_players`]): Options / Start on any player's controller, `/game/pause`, the
//! editor's *Pause game*, a phone that went quiet, and a blackout. The wall says which.
//!
//! In a blackout nobody sees the ball, so the game stands still for as long as it lasts and
//! for a moment after. That is asked of the show itself at every step, whoever put the light
//! out (B, a cue, OSC, a phone, a rule), and is not a pause anybody has to end.

use super::pads::listed;
use super::Editor;
use lumap_core::arcade::player_rgb;
use lumap_core::params::ParamValue;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::time::{Duration, Instant};

/// The address that pauses the built-in game over OSC.
pub const PAUSE: &str = "/game/pause";
/// From the light coming back until the game goes on: time to find the ball again.
const LIGHT_BACK: Duration = Duration::from_secs(3);
/// How long Options / Start is held to start the game again.
const RESTART_HELD: Duration = Duration::from_millis(1500);
/// How long Cross (A) is held to play on without a phone that went quiet.
const CROSS_HELD: Duration = Duration::from_secs(1);

/// The phones the game waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhonesAway {
    seats: Vec<u8>,
    /// In how many seconds the first of them gives its seat back.
    pub seconds: u64,
}

impl PhonesAway {
    /// The phones in `seats`, the first of which is let go in `left`; `None` for no phones.
    pub(super) fn new(seats: &[u8], left: Duration) -> Option<Self> {
        (!seats.is_empty()).then(|| Self {
            seats: seats.to_vec(),
            seconds: left.as_secs_f32().ceil() as u64,
        })
    }

    /// Which player each of them is, from 1.
    pub(super) fn seats(&self) -> &[u8] {
        &self.seats
    }

    /// What they are called, in one go: "Phone 1 and Phone 3".
    #[must_use]
    pub fn name(&self) -> String {
        let names: Vec<String> = self.seats.iter().map(|s| format!("Phone {s}")).collect();
        listed(&names.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// What the wall and the editor say about them.
    #[must_use]
    pub fn words(&self) -> String {
        let them = if self.seats.len() > 1 { "them" } else { "it" };
        format!(
            "{} went away. The game goes on without {them} in {}.",
            self.name(),
            lumap_core::words::count(self.seconds as usize, "second")
        )
    }
}

/// Options / Start going down on one controller.
#[derive(Debug, Clone, PartialEq)]
struct Press {
    id: String,
    since: Instant,
    /// It has done its work: letting go does nothing more.
    spent: bool,
    /// Held long enough, it starts the game again.
    restarts: bool,
}

/// Who holds the running game still.
#[derive(Debug, Default)]
pub struct GamePause {
    /// The player who pressed pause: their controller's name and their colour.
    by: Option<(String, [u8; 3])>,
    /// The phones it waits for.
    pub(super) phones: Option<PhonesAway>,
    /// The controllers Options is down on; `None` until the game's first step has looked.
    options: Option<Vec<Press>>,
    /// Since when Cross is held while it waits for a phone, once it was seen let go.
    cross: Option<Instant>,
    cross_let_go: bool,
    /// When the game goes on after a blackout.
    light_back: Option<Instant>,
    /// What the wall says about it now.
    said: String,
}

impl Editor {
    /// Whether the running game stands still for a blackout: it is dark, or the light has only
    /// just come back.
    pub(super) fn waits_for_light(&self, now: Instant) -> bool {
        self.project.blackout || self.game.pause.light_back.is_some_and(|at| now < at)
    }

    /// Whether the running built-in game stands still for a blackout now.
    #[must_use]
    pub fn game_waits_for_light(&self) -> bool {
        self.builtin_game_active() && self.waits_for_light(Instant::now())
    }

    /// Whether the game is held still at this step, for whatever reason; the wall says why.
    /// Called once a frame, before the game's step.
    pub(super) fn held_still(&mut self, now: Instant) -> bool {
        self.options_pressed(now);
        self.cross_plays_on(now);
        if !self.game.paused {
            self.game.pause.by = None;
        }
        if self.project.blackout {
            let playing = self
                .builtin_game_hud()
                .is_some_and(|h| !h.game_over && !h.waiting_launch);
            self.game.pause.light_back = playing.then_some(now + LIGHT_BACK);
        }
        self.say_why_it_waits(now);
        self.game.paused || self.waits_for_light(now)
    }

    /// Forgets who held the game still: a game starts or ends.
    pub(super) fn forget_pause(&mut self) {
        let old = std::mem::take(&mut self.game.pause);
        self.clear_pause_words(&old.said);
    }

    /// Options / Start on any player's controller: a press pauses, another goes on, and held
    /// for [`RESTART_HELD`] it starts the game again. While the game waits for somebody it does
    /// nothing, so a press does not send them away.
    fn options_pressed(&mut self, now: Instant) {
        let pads = self.game.pads.pads.iter();
        let pads: Vec<(String, String, [u8; 3], bool)> = pads
            .filter_map(|p| {
                let rgb = player_rgb(p.role.player()?);
                let down = p.state.connected && p.state.buttons.has(GamepadButtons::OPTIONS);
                Some((p.id.clone(), p.label.clone(), rgb, down))
            })
            .collect();
        let waits = self.waiting_for_players().is_some() || self.waiting_for_phones().is_some();
        // The press that started the game (a rule can do that) is not one that pauses it.
        let idle = waits || self.game.pause.options.is_none();
        let mut presses = self.game.pause.options.take().unwrap_or_default();
        presses.retain(|press| pads.iter().any(|(id, ..)| *id == press.id));
        for (id, label, rgb, down) in pads {
            let at = presses.iter().position(|press| press.id == id);
            match (at, down) {
                (None, false) => {}
                (None, true) => {
                    let pauses = !idle && !self.game.paused;
                    if pauses {
                        self.pause_builtin_game(true);
                        self.status = format!("{label} paused {}", self.builtin_game_title());
                        self.game.pause.by = Some((label, rgb));
                    }
                    presses.push(Press {
                        id,
                        since: now,
                        spent: idle || pauses,
                        restarts: !idle,
                    });
                }
                (Some(at), true) => {
                    let press = &mut presses[at];
                    let held = now.saturating_duration_since(press.since) >= RESTART_HELD;
                    if held && std::mem::take(&mut press.restarts) {
                        press.spent = true;
                        self.restart_builtin_game();
                    }
                }
                (Some(at), false) => {
                    if !presses.swap_remove(at).spent && !waits {
                        self.pause_builtin_game(false);
                    }
                }
            }
        }
        self.game.pause.options = Some(presses);
    }

    /// Cross (A) held on a player's controller plays on without a phone that went quiet, as it
    /// does for a controller that went away.
    fn cross_plays_on(&mut self, now: Instant) {
        let waits = self.waiting_for_phones().is_some();
        let mut pads = self.game.pads.pads.iter();
        let down =
            pads.any(|p| p.role.player().is_some() && p.state.buttons.has(GamepadButtons::SOUTH));
        let pause = &mut self.game.pause;
        if !waits {
            (pause.cross, pause.cross_let_go) = (None, false);
            return;
        }
        // Pressing away as the game stops is no decision: a hold counts from the next press.
        pause.cross_let_go |= !down;
        pause.cross = (down && pause.cross_let_go).then(|| pause.cross.unwrap_or(now));
        let held = pause.cross.map(|at| now.saturating_duration_since(at));
        if held.is_some_and(|held| held >= CROSS_HELD) {
            self.play_on_without_phones();
        }
    }

    /// What the wall says about a game that is held still, and in whose colour.
    fn why_it_waits(&self, now: Instant) -> Option<(String, [u8; 3])> {
        if self.project.blackout || self.waiting_for_players().is_some() {
            // Dark, or `game_players` says who is missing.
            return None;
        }
        let mut pads = self.game.pads.pads.iter();
        let pads = pads.any(|p| p.role.player().is_some());
        if let Some(away) = self.waiting_for_phones() {
            let how = if pads {
                " Hold Cross (A) to play on now."
            } else {
                ""
            };
            let first = away.seats().first().copied().unwrap_or(1);
            return Some((format!("{}{how}", away.words()), player_rgb(first)));
        }
        if self.game.paused {
            let (who, rgb) = match &self.game.pause.by {
                Some((label, rgb)) => (format!("{label} paused the game."), *rgb),
                None => ("The game is paused.".to_string(), player_rgb(1)),
            };
            let how = if pads {
                " Press Options (Start) to go on, or hold it to start again."
            } else {
                ""
            };
            return Some((format!("{who}{how}"), rgb));
        }
        self.waits_for_light(now).then(|| {
            let words = "The light is back. The game goes on in a moment.";
            (words.to_string(), player_rgb(1))
        })
    }

    /// Keeps what the wall says about a game that is held still up to date. A notice that came
    /// in stays as long as it would anyway.
    fn say_why_it_waits(&mut self, now: Instant) {
        let why = self.why_it_waits(now);
        let said = std::mem::take(&mut self.game.pause.said);
        let Some((words, rgb)) = why else {
            self.clear_pause_words(&said);
            return;
        };
        let toast = self.rules.wall_toast.as_ref();
        let ours = toast.filter(|(text, ..)| *text == said);
        let from = ours.map(|(_, _, from, _)| *from);
        if from.is_some() || toast.is_none_or(|(.., until)| now >= *until) {
            let until = now + Duration::from_secs(1);
            self.rules.wall_toast = Some((words.clone(), rgb, from.unwrap_or(now), until));
            self.game.pause.said = words;
        }
    }

    fn clear_pause_words(&mut self, said: &str) {
        let toast = self.rules.wall_toast.as_ref();
        if toast.is_some_and(|(text, ..)| text == said) {
            self.rules.wall_toast = None;
        }
    }

    /// Handles [`PAUSE`] from OSC, MIDI, a rule or the phone: 1 holds the running built-in game
    /// still and 0 lets it go on; anything else, or no game to pause, is refused with a reason.
    pub(super) fn game_pause_control(&mut self, value: &ParamValue) -> bool {
        self.game.dev.said_no = None;
        let on = match value {
            ParamValue::Number(n) if !n.is_finite() => None,
            other => other.as_bool(),
        };
        let Some(on) = on else {
            return self.game_osc_refused(PAUSE, "Pausing a game takes 1 to pause or 0 to go on.");
        };
        if !self.builtin_game_active() {
            return self.game_osc_refused(PAUSE, "No built-in game is running, so none is paused.");
        }
        self.pause_builtin_game(on);
        true
    }
}

#[cfg(test)]
#[path = "game_pause_tests.rs"]
mod tests;
