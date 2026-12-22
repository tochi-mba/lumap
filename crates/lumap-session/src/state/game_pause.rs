//! A built-in game held still by somebody, and by a blackout.
//!
//! Options (Start) on any player's controller pauses, and the wall says who did. While it is
//! paused, Options pressed again goes on, Options held starts again, and Share (Back) held ends
//! the game: a slip of the thumb can do no more than pause.
//!
//! A blackout holds the game still for as long as it lasts, so no life and no second is lost in
//! the dark. This module only reads the blackout: nothing here switches it on, ends it or waits
//! for the game before it counts.

use super::Editor;
use lumap_core::arcade::{player_rgb, ArcadeInput};
use lumap_core::params::ParamValue;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::time::{Duration, Instant};

/// How long Options (Start) or Share (Back) is held to start again or to end the game.
const HOLD: Duration = Duration::from_millis(1500);
/// The words are put up again each frame, and go by themselves this long after the last one.
const WORDS_LAST: Duration = Duration::from_secs(1);
/// The edge of the words when no player paused the game.
const NOBODYS_RGB: [u8; 3] = [140, 148, 142];

/// Who holds the running game still.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PausedBy {
    /// This player of the game, from 1, on their controller.
    Player(u8),
    /// Somebody at the computer.
    Computer,
    /// `/game/pause`, over OSC, MIDI or from the phone.
    Remote,
    /// A blackout that ended in the middle of a round: nobody is ready yet.
    Blackout,
}

impl PausedBy {
    /// What the wall says; `pads`: somebody has a controller to press something on.
    fn words(self, pads: bool) -> String {
        let (who, again) = match self {
            Self::Player(place) => (
                format!("Paused - P{place} pressed pause."),
                "Press again to go on",
            ),
            Self::Computer => (
                "Paused on the computer.".to_string(),
                "Press Options (Start) to go on",
            ),
            Self::Remote => (
                "Paused by remote control.".to_string(),
                "Press Options (Start) to go on",
            ),
            Self::Blackout => (
                "Paused by the blackout.".to_string(),
                "Press Options (Start) to go on",
            ),
        };
        if pads {
            format!("{who} {again}, hold it to start again. Hold Share (Back) to end the game.")
        } else {
            format!("{who} Resume game on the computer goes on.")
        }
    }

    fn rgb(self) -> [u8; 3] {
        match self {
            Self::Player(place) => player_rgb(place),
            _ => NOBODYS_RGB,
        }
    }
}

/// A button that does one thing pressed and another held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Up,
    /// Down since then; `None` for a press that has done its work, or never counted.
    Down(Option<Instant>),
}

/// What somebody did with a [`Button`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Did {
    /// Pressed it just now.
    Pressed,
    /// Let go of it before it was held for [`HOLD`].
    Tapped,
    /// Has held it for [`HOLD`]: said once.
    Held,
}

impl Button {
    /// The button after a frame in which it is `down`. A press begins to count, for a tap or a
    /// hold, only while `counts`.
    fn follow(self, down: bool, counts: bool, now: Instant) -> (Self, Option<Did>) {
        match (self, down) {
            (Self::Up, true) => (Self::Down(counts.then_some(now)), Some(Did::Pressed)),
            (Self::Down(Some(_)), false) if counts => (Self::Up, Some(Did::Tapped)),
            (_, false) => (Self::Up, None),
            (Self::Down(Some(since)), true) if counts => {
                if now.saturating_duration_since(since) >= HOLD {
                    (Self::Down(None), Some(Did::Held))
                } else {
                    (self, None)
                }
            }
            (Self::Down(_), true) => (Self::Down(None), None),
        }
    }
}

/// The two buttons of one controller that pause and end a game.
#[derive(Debug, Clone)]
struct PadButtons {
    id: String,
    options: Button,
    share: Button,
}

/// What a controller asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Pause(u8),
    GoOn,
    StartAgain,
    End,
}

/// What the running game's pause remembers.
#[derive(Debug, Default)]
pub struct GamePause {
    /// Who holds it still. `None` while it plays, and while it waits for a controller or a
    /// phone that went away.
    by: Option<PausedBy>,
    since: Option<Instant>,
    /// What the wall says about it now.
    said: String,
    /// A blackout holds it still.
    dark: bool,
    buttons: Vec<PadButtons>,
}

impl Editor {
    /// Holds the running game still for `by`, over a wait for a controller or a phone. One that
    /// somebody holds already stays theirs.
    pub(super) fn pause_game_by(&mut self, by: PausedBy, now: Instant) {
        if !self.builtin_game_active() {
            return;
        }
        let waited = self.stop_waiting();
        let took_over = self.owner_takes_phone_pause();
        let pause = &mut self.game.pause;
        if self.game.paused && pause.by.is_some() && !waited && !took_over {
            return;
        }
        (pause.by, pause.since) = (Some(by), Some(now));
        self.game.paused = true;
        // The button that was pressed keeps no focus: B and Space are the app's again.
        self.game.release_focus = true;
        let title = self.builtin_game_title();
        self.status = match by {
            PausedBy::Player(place) => {
                format!("{title} paused by P{place}: Resume game to play on, or End the game")
            }
            _ => format!("{title} paused: Resume game to play on, or Exit to wall"),
        };
    }

    /// Lets a paused game go on. Not in a blackout, which holds it still until it ends.
    pub(super) fn resume_game(&mut self) {
        if !self.builtin_game_paused() {
            return;
        }
        let title = self.builtin_game_title();
        self.game.release_focus = true;
        if self.project.blackout {
            self.status = format!("The blackout holds {title} still: end the blackout first");
            return;
        }
        // Now, not at the next frame: a player who is missing holds it again in this one, and
        // that wait is nobody's pause.
        (self.game.paused, self.game.pause.by) = (false, None);
        self.status = format!("{title} resumed");
    }

    /// Handles `/game/pause` (`pause`) and `/game/resume`. A 0, which a button sends as it is
    /// let go, does nothing. Returns whether the game is as it was asked to be.
    pub(super) fn game_pause_control(&mut self, value: &ParamValue, pause: bool) -> bool {
        if value.as_bool() == Some(false) {
            return true;
        }
        if !self.builtin_game_active() {
            self.status = "No built-in game is running".into();
            return false;
        }
        if pause {
            self.pause_game_by(PausedBy::Remote, Instant::now());
        } else {
            self.resume_game();
        }
        self.remote_dirty = true;
        self.game.paused == pause
    }

    /// Reads Options (Start) and Share (Back) of everybody who has a place in the game, and
    /// does what they ask for. Called once a frame, before the game's step.
    pub(super) fn mind_the_pause_buttons(&mut self, now: Instant) {
        if !self.builtin_game_active() {
            return;
        }
        let dark = self.project.blackout;
        let most = self.most_in_game();
        let game = &mut self.game;
        if !game.paused {
            // It was started again, or goes on some other way.
            game.pause.by = None;
        }
        let held = game.pause.by.is_some();
        let counts = held && !dark;
        let before = std::mem::take(&mut game.pause.buttons);
        let mut asked = None;
        for (place, pad) in game.pads.players(most) {
            let [options_down, share_down] =
                [GamepadButtons::OPTIONS, GamepadButtons::SHARE].map(|b| pad.state.buttons.has(b));
            // One already down when the controller comes was not pressed for this.
            let at_first = |down| if down { Button::Down(None) } else { Button::Up };
            let (options, share) = before
                .iter()
                .find(|b| b.id == pad.id)
                .map_or((at_first(options_down), at_first(share_down)), |b| {
                    (b.options, b.share)
                });
            let (options, did) = options.follow(options_down, counts, now);
            let (share, did_share) = share.follow(share_down, counts, now);
            let asks = match (did, did_share) {
                (_, Some(Did::Held)) => Some(Asked::End),
                (Some(Did::Held), _) => Some(Asked::StartAgain),
                (Some(Did::Tapped), _) => Some(Asked::GoOn),
                (Some(Did::Pressed), _) if !held && !dark => Some(Asked::Pause(place)),
                _ => None,
            };
            asked = asked.or(asks);
            game.pause.buttons.push(PadButtons {
                id: pad.id.clone(),
                options,
                share,
            });
        }
        match asked {
            Some(Asked::Pause(place)) => self.pause_game_by(PausedBy::Player(place), now),
            Some(Asked::GoOn) => self.resume_game(),
            Some(Asked::StartAgain) => self.restart_builtin_game(),
            Some(Asked::End) => self.exit_arcade_to_wall(),
            None => {}
        }
    }

    /// Holds the running game still while the blackout is on, whatever else let it go on
    /// (a restart, a phone, a new game). Returns whether it does: the game is not stepped then.
    pub(super) fn blackout_holds_the_game(&mut self, now: Instant) -> bool {
        if !self.builtin_game_active() {
            return false;
        }
        if !self.project.blackout {
            self.the_blackout_is_over(now);
            return false;
        }
        // Nobody is waited for in the dark: the wait begins again with the light.
        self.stop_waiting();
        self.owner_takes_phone_pause();
        self.clear_pause_words();
        self.game.paused = true;
        self.game.pause.dark = true;
        self.game.last_tick = Some(now);
        // Paused, so this times nobody out: it keeps every phone's seat.
        self.check_phone_heartbeats(now);
        self.drop_game_input(now);
        true
    }

    /// The first frame after a blackout: a round in the middle stays paused until somebody is
    /// ready, and one that has not begun, or is over, goes on as it was.
    fn the_blackout_is_over(&mut self, now: Instant) {
        if !std::mem::take(&mut self.game.pause.dark) || !self.game.paused {
            return;
        }
        self.game.pause.since = Some(now);
        if self.game.pause.by.is_some() {
            return;
        }
        let playing = self
            .builtin_game_hud()
            .is_some_and(|hud| !hud.game_over && !hud.waiting_launch);
        if playing {
            self.game.pause.by = Some(PausedBy::Blackout);
            let title = self.builtin_game_title();
            self.status = format!("{title} is still paused after the blackout: Resume game");
        } else {
            self.game.paused = false;
        }
    }

    /// Forgets what was pressed or steered while the game is held still, so that nothing of it
    /// is played when the game goes on.
    pub(super) fn drop_game_input(&mut self, now: Instant) {
        self.game.queued_input = None;
        self.game.phone_launch = false;
        self.game.phone_restart = false;
        self.merge_phone_seats_input(now, &mut ArcadeInput::default());
    }

    /// Says on the wall who paused the game and how it goes on. A notice that is up stays up
    /// first.
    pub(super) fn say_who_paused(&mut self, now: Instant) {
        let Some(by) = self.game.pause.by else {
            return;
        };
        let pads = !self.game.pads.players(self.most_in_game()).is_empty();
        let words = by.words(pads);
        let pause = &mut self.game.pause;
        let theirs = self.rules.wall_toast.as_ref();
        if theirs.is_some_and(|(up, _, _, until)| *up != pause.said && now < *until) {
            return;
        }
        pause.said.clone_from(&words);
        let from = pause.since.unwrap_or(now);
        self.rules.wall_toast = Some((words, by.rgb(), from, now + WORDS_LAST));
    }

    /// Takes the words about the pause off the wall, and nobody else's.
    pub(super) fn clear_pause_words(&mut self) {
        let said = std::mem::take(&mut self.game.pause.said);
        let up = self.rules.wall_toast.as_ref();
        if !said.is_empty() && up.is_some_and(|(words, ..)| *words == said) {
            self.rules.wall_toast = None;
        }
    }

    /// Forgets the pause: a game starts or ends.
    pub(super) fn forget_pause(&mut self) {
        self.clear_pause_words();
        self.game.pause = GamePause::default();
    }
}

#[cfg(test)]
#[path = "game_pause_tests.rs"]
mod tests;
