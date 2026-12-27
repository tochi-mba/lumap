//! Hold-to-restart confirmation, `R` reservation, and game-night Escape guard
//! (`games-restart-in-the-editor-is-a-hold`).
//!
//! Enforces owner decision D3:
//! - The editor **Restart** button always requires a [`RESTART_HOLD_SECS`] (1.5 s) hold, even
//!   when the score is `0`.
//! - `R` belongs strictly to recording and is never consumed by a game (during play or on game
//!   over). `Space` or controller `Cross` plays again once a game ends.
//! - `Escape` during a game night with rounds already counted asks on the laptop first (never
//!   on the wall), while **Blackout** keeps working throughout.

/// Required continuous hold duration (seconds) to restart any game in the editor.
pub const RESTART_HOLD_SECS: f64 = 1.5;
/// Canonical prompt shown at the end of a game instead of `"PRESS R"`.
pub const PRESS_SPACE_PROMPT: &str = "PRESS SPACE";
/// Accessible label for the hold-to-restart button.
pub const HOLD_TO_RESTART_LABEL: &str = "Hold to restart";
/// Confirm button label ending a game night that already has counted rounds.
pub const END_NIGHT_LABEL: &str = "End game night";
/// Cancel button label returning to the game night.
pub const KEEP_PLAYING_LABEL: &str = "Keep playing";

/// Tracks a continuous hold on the Restart button (never instant, even at score 0).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RestartHoldState {
    held_secs: f64,
    is_holding: bool,
    fired_this_hold: bool,
}

impl RestartHoldState {
    /// Creates an idle restart hold state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            held_secs: 0.0,
            is_holding: false,
            fired_this_hold: false,
        }
    }

    /// Cancels any in-progress hold immediately.
    pub fn cancel(&mut self) {
        self.held_secs = 0.0;
        self.is_holding = false;
        self.fired_this_hold = false;
    }

    /// True while the user is currently holding Restart.
    #[must_use]
    pub const fn is_holding(&self) -> bool {
        self.is_holding
    }

    /// Normalised hold fill progress in `[0.0, 1.0]`.
    #[must_use]
    pub fn progress(&self) -> f64 {
        (self.held_secs / RESTART_HOLD_SECS).clamp(0.0, 1.0)
    }

    /// Advances the hold by `dt_secs` and returns `true` strictly once when reaching 1.5 s.
    pub fn update(&mut self, holding: bool, dt_secs: f64) -> bool {
        if !holding {
            self.cancel();
            return false;
        }
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        self.is_holding = true;
        if self.fired_this_hold {
            return false;
        }
        self.held_secs += dt;
        if self.held_secs >= RESTART_HOLD_SECS {
            self.held_secs = RESTART_HOLD_SECS;
            self.fired_this_hold = true;
            return true;
        }
        false
    }
}

/// Destination for a keyboard or controller press while a game is active or finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameKeyRoute {
    /// Always reserved for recording (`R`), never consumed by games.
    Record,
    /// Always allowed, even while a game-night exit dialog is open.
    Blackout,
    /// Starts the next round / plays again once a game is over (`Space` or `Cross`).
    PlayAgain,
    /// Requests leaving the game or game night (`Escape`).
    Escape,
    /// Passed through to normal gameplay input.
    Ignored,
}

/// Routes a key press respecting D3 (`R` records, `Space`/`Cross` play again, no repeat spam).
#[must_use]
pub fn route_game_key(key: &str, game_over: bool, is_repeat: bool) -> GameKeyRoute {
    let norm = key.trim();
    if norm.eq_ignore_ascii_case("r") {
        return GameKeyRoute::Record;
    }
    if norm.eq_ignore_ascii_case("b") || norm.eq_ignore_ascii_case("blackout") {
        return GameKeyRoute::Blackout;
    }
    if is_repeat {
        return GameKeyRoute::Ignored;
    }
    if norm.eq_ignore_ascii_case("escape") || norm.eq_ignore_ascii_case("esc") {
        return GameKeyRoute::Escape;
    }
    if game_over
        && (norm.eq_ignore_ascii_case("space")
            || norm == " "
            || norm.eq_ignore_ascii_case("cross"))
    {
        return GameKeyRoute::PlayAgain;
    }
    GameKeyRoute::Ignored
}

/// Decision when pressing `Escape` during a game night.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NightExitDecision {
    /// No rounds counted yet: exit immediately without prompting.
    EndNow,
    /// Rounds already counted: confirm on the laptop only while keeping Blackout live.
    AskOnLaptop {
        /// Number of completed rounds that would be ended.
        rounds_counted: u32,
        /// Plain-English confirmation prompt.
        prompt: String,
        /// Always `false`: confirmation never appears on the projector wall.
        show_on_wall: bool,
        /// Always `true`: Blackout keeps working while the prompt is open.
        blackout_allowed: bool,
    },
}

/// Decides whether `Escape` ends a game night immediately or asks on the laptop first.
#[must_use]
pub fn decide_escape_in_game_night(rounds_counted: u32) -> NightExitDecision {
    if rounds_counted == 0 {
        return NightExitDecision::EndNow;
    }
    let round_word = if rounds_counted == 1 {
        "round"
    } else {
        "rounds"
    };
    NightExitDecision::AskOnLaptop {
        rounds_counted,
        prompt: format!(
            "End this game night? {rounds_counted} {round_word} have already been counted."
        ),
        show_on_wall: false,
        blackout_allowed: true,
    }
}

/// Replaces legacy `"PRESS R"` prompts with [`PRESS_SPACE_PROMPT`] (`"PRESS SPACE"`).
#[must_use]
pub fn normalize_play_again_prompt(prompt: &str) -> String {
    prompt
        .replace("PRESS R", PRESS_SPACE_PROMPT)
        .replace("Press R", "Press Space")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_requires_full_one_point_five_second_hold_even_at_score_zero() {
        let mut hold = RestartHoldState::new();
        assert!(!hold.update(true, 0.5));
        assert!(!hold.update(true, 0.99));
        assert!(hold.is_holding());
        assert!(hold.progress() > 0.98 && hold.progress() < 1.0);

        // Reaching 1.5 s fires exactly once; continuing to hold does not repeat.
        assert!(hold.update(true, 0.02));
        assert!(!hold.update(true, 0.5));

        // Early release resets progress cleanly.
        assert!(!hold.update(false, 0.1));
        assert!(hold.progress().abs() < 1e-9);
        assert!(!hold.update(true, 1.0));
        assert!(!hold.update(false, 0.1));
        assert!(!hold.update(true, 1.0));
    }

    #[test]
    fn r_always_routes_to_record_and_space_or_cross_play_again_after_game_over() {
        assert_eq!(route_game_key("r", false, false), GameKeyRoute::Record);
        assert_eq!(route_game_key("R", true, false), GameKeyRoute::Record);
        assert_eq!(
            route_game_key("Space", true, false),
            GameKeyRoute::PlayAgain
        );
        assert_eq!(
            route_game_key("Cross", true, false),
            GameKeyRoute::PlayAgain
        );
        assert_eq!(route_game_key("Space", false, false), GameKeyRoute::Ignored);
        assert_eq!(route_game_key("Space", true, true), GameKeyRoute::Ignored);
        assert_eq!(
            route_game_key("Blackout", true, false),
            GameKeyRoute::Blackout
        );
    }

    #[test]
    fn escape_asks_on_laptop_only_when_rounds_counted_and_keeps_blackout_live() {
        assert_eq!(decide_escape_in_game_night(0), NightExitDecision::EndNow);
        let NightExitDecision::AskOnLaptop {
            rounds_counted,
            prompt,
            show_on_wall,
            blackout_allowed,
        } = decide_escape_in_game_night(3)
        else {
            panic!("expected laptop confirmation");
        };
        assert_eq!(rounds_counted, 3);
        assert!(prompt.contains("3 rounds"));
        assert!(!show_on_wall);
        assert!(blackout_allowed);
    }

    #[test]
    fn normalizes_press_r_prompts_to_press_space() {
        assert_eq!(
            normalize_play_again_prompt("GAME OVER - PRESS R"),
            "GAME OVER - PRESS SPACE"
        );
        assert_eq!(
            normalize_play_again_prompt("Press R to play again"),
            "Press Space to play again"
        );
    }

    #[test]
    fn all_copy_has_no_em_dashes() {
        for s in [
            PRESS_SPACE_PROMPT,
            HOLD_TO_RESTART_LABEL,
            END_NIGHT_LABEL,
            KEEP_PLAYING_LABEL,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}