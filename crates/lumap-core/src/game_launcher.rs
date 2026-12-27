//! State, responsive grid layout, keyboard navigation, preview throttling, and readiness
//! checks for the **Interactive / Game launcher** screen.
//!
//! Reuses [`crate::arcade::GameKind`], [`crate::arcade::most_players`], and
//! [`crate::arcade::player_rgb`] directly (zero duplication). Keeps player chips readable
//! without colour alone (shape, name, and `"away"` word when hollow), throttles moving tile
//! previews to at most twice a second and only while seen, and folds difficulty/sound, light,
//! and developer sections by default.

use crate::arcade::{most_players, player_rgb, GameKind};

/// Line shown when no players/controllers are active yet.
pub const NOBODY_HERE_LINE: &str =
    "Switch on a controller, scan the code with a phone, or use the arrows and Space";
/// Primary accent button label.
pub const PLAY_LABEL: &str = "Play";
/// Pause button label while a game runs.
pub const PAUSE_LABEL: &str = "Pause";
/// Next-game button label while a game runs.
pub const NEXT_GAME_LABEL: &str = "Next game";
/// Existing card label preserved for stopping the running game.
pub const STOP_GAME_LABEL: &str = "Stop game";
/// Existing card label preserved for restarting the running game.
pub const RESTART_GAME_LABEL: &str = "Restart game";
/// Existing card label preserved for difficulty settings.
pub const DIFFICULTY_LABEL: &str = "Game difficulty";
/// Existing card label preserved for volume settings.
pub const VOLUME_LABEL: &str = "Game sound volume";
/// Existing card label preserved for developer tools.
pub const DEVELOPERS_LABEL: &str = "For game developers";
/// Word paired with a hollow chip when a player steps away.
pub const AWAY_WORD: &str = "away";
/// Minimum seconds between moving tile preview redraws (at most twice a second).
pub const PREVIEW_MIN_GAP_SECS: f64 = 0.5;

/// Shape name paired with each seat so player chips never rely on colour alone.
const SEAT_SHAPES: [&str; 8] = [
    "circle", "square", "triangle", "diamond", "star", "hexagon", "plus", "ring",
];

/// Returns the non-colour shape word for `seat` (`1..=8`).
#[must_use]
pub fn seat_shape(seat: u8) -> &'static str {
    let idx = usize::from(seat.saturating_sub(1)) % SEAT_SHAPES.len();
    SEAT_SHAPES[idx]
}

/// One player chip displayed at the top of the launcher screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerChip {
    /// Player seat from 1.
    pub seat: u8,
    /// Canonical player colour from [`player_rgb`].
    pub rgb: [u8; 3],
    /// Non-colour shape name for this seat.
    pub shape: &'static str,
    /// Display name (e.g. `"Player 1"` or `"Sam"`).
    pub name: String,
    /// Optional battery percentage (`0..=100`).
    pub battery_pct: Option<u8>,
    /// Current score while a game is running.
    pub score: u32,
    /// True when the player is away (chip draws hollow and says `"away"`).
    pub away: bool,
}

impl PlayerChip {
    /// Builds a chip using the canonical colour and shape for `seat`.
    #[must_use]
    pub fn new(seat: u8, name: impl Into<String>) -> Self {
        Self {
            seat,
            rgb: player_rgb(seat),
            shape: seat_shape(seat),
            name: name.into(),
            battery_pct: None,
            score: 0,
            away: false,
        }
    }

    /// True when the chip should render hollow.
    #[must_use]
    pub const fn is_hollow(&self) -> bool {
        self.away
    }

    /// Accessible spoken name including colour, shape, optional battery/score, and away state.
    #[must_use]
    pub fn spoken_name(&self, game_running: bool) -> String {
        let mut parts = vec![format!("{} ({})", self.name, self.shape)];
        if game_running {
            parts.push(format!("score {}", self.score));
        }
        if let Some(bat) = self.battery_pct {
            parts.push(format!("battery {bat}%"));
        }
        if self.away {
            parts.push(AWAY_WORD.to_string());
        }
        parts.join(", ")
    }
}

/// Environment inputs determining whether a game tile can launch right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct RoomReadiness {
    /// True when at least one mapped surface exists.
    pub has_surfaces: bool,
    /// True when a camera is connected and allowed.
    pub has_camera: bool,
    /// True when a room scan exists.
    pub has_scan: bool,
    /// True when music/audio input is available.
    pub has_music: bool,
    /// True when a live show currently owns the wall.
    pub show_owns_wall: bool,
    /// True when another game is already running on the wall.
    pub other_game_running: bool,
}

impl Default for RoomReadiness {
    fn default() -> Self {
        Self {
            has_surfaces: true,
            has_camera: true,
            has_scan: true,
            has_music: true,
            show_owns_wall: false,
            other_game_running: false,
        }
    }
}

/// Readiness status of a launcher tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameReadiness {
    /// Ready to play immediately.
    Ready,
    /// Cannot start right now; `reason` is shown in words on the greyed tile.
    Unavailable {
        /// Plain explanation (never colour alone).
        reason: String,
    },
}

/// Checks whether `kind` can be launched under `env`.
#[must_use]
pub fn check_readiness(kind: GameKind, env: &RoomReadiness) -> GameReadiness {
    if env.show_owns_wall {
        return GameReadiness::Unavailable {
            reason: "A show owns the wall".to_string(),
        };
    }
    if env.other_game_running {
        return GameReadiness::Unavailable {
            reason: "Another game owns the wall".to_string(),
        };
    }
    if !env.has_surfaces {
        return GameReadiness::Unavailable {
            reason: "Needs a surface".to_string(),
        };
    }
    if kind == GameKind::MoteFetch && (!env.has_camera || !env.has_scan) {
        return GameReadiness::Unavailable {
            reason: match (env.has_camera, env.has_scan) {
                (false, false) => "Needs a camera and a scan".to_string(),
                (false, true) => "Needs a camera".to_string(),
                _ => "Needs a scan".to_string(),
            },
        };
    }
    if kind == GameKind::BeatCatch && !env.has_music {
        return GameReadiness::Unavailable {
            reason: "Needs music".to_string(),
        };
    }
    GameReadiness::Ready
}

/// Human-readable player-count caption shown under a game tile's title.
#[must_use]
pub fn player_count_label(kind: GameKind) -> String {
    match kind {
        GameKind::PassItOn => "1 to 8, in turns".to_string(),
        other => {
            let max = most_players(other);
            if max <= 1 {
                "1 player".to_string()
            } else {
                format!("1 to {max}")
            }
        }
    }
}

/// One launcher tile ready for rendering at any window width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameTile {
    /// Game variant.
    pub kind: GameKind,
    /// Display title.
    pub title: &'static str,
    /// Player count text (e.g. `"1 to 8, in turns"`).
    pub players_label: String,
    /// Readiness state.
    pub readiness: GameReadiness,
    /// Accessible spoken name combining title, player count, and any unavailable reason.
    pub spoken_name: String,
}

/// Builds launcher tiles for every built-in game in [`GameKind::ALL`].
#[must_use]
pub fn build_tiles(env: &RoomReadiness) -> Vec<GameTile> {
    GameKind::ALL
        .into_iter()
        .map(|kind| {
            let title = kind.title();
            let players_label = player_count_label(kind);
            let readiness = check_readiness(kind, env);
            let spoken_name = match &readiness {
                GameReadiness::Ready => format!("{title}, {players_label}"),
                GameReadiness::Unavailable { reason } => {
                    format!("{title}, {players_label}, {reason}")
                }
            };
            GameTile {
                kind,
                title,
                players_label,
                readiness,
                spoken_name,
            }
        })
        .collect()
}

/// Returns how many tile columns fit comfortably at `width_px`.
///
/// Uses two tiles in a narrow window and one when narrower still.
#[must_use]
pub fn columns_for_width(width_px: f32) -> usize {
    if !width_px.is_finite() || width_px < 420.0 {
        1
    } else if width_px < 720.0 {
        2
    } else if width_px < 980.0 {
        3
    } else {
        4
    }
}

/// Arrow direction for moving keyboard focus between launcher tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDir {
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
}

/// Throttles moving tile previews to at most twice a second and only while seen.
#[derive(Debug, Clone, Default)]
pub struct PreviewTick {
    last_draw_secs: Option<f64>,
}

impl PreviewTick {
    /// Returns `true` only when the card is visible and at least `0.5 s` elapsed since last draw.
    pub fn should_redraw(&mut self, card_visible: bool, now_secs: f64) -> bool {
        if !card_visible || !now_secs.is_finite() {
            return false;
        }
        if let Some(prev) = self.last_draw_secs {
            if now_secs - prev < PREVIEW_MIN_GAP_SECS && now_secs >= prev {
                return false;
            }
        }
        self.last_draw_secs = Some(now_secs);
        true
    }
}

/// UI state for the game launcher screen (secondary sections start folded).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct LauncherState {
    /// Focused tile index inside [`GameKind::ALL`].
    pub selected_index: usize,
    /// Currently running game, if any.
    pub running: Option<GameKind>,
    /// True when the running game is paused.
    pub paused: bool,
    /// True when difficulty & sound controls are expanded.
    pub settings_open: bool,
    /// True when "playing with a light" controls are expanded.
    pub light_open: bool,
    /// True when "For game developers" is expanded.
    pub devs_open: bool,
}

impl Default for LauncherState {
    fn default() -> Self {
        Self {
            selected_index: 0,
            running: None,
            paused: false,
            settings_open: false,
            light_open: false,
            devs_open: false,
        }
    }
}

impl LauncherState {
    /// Moves tile focus across the responsive grid using arrow keys.
    pub fn move_focus(&mut self, dir: NavDir, tile_count: usize, columns: usize) {
        if tile_count == 0 {
            self.selected_index = 0;
            return;
        }
        let cols = columns.max(1);
        let cur = self.selected_index.min(tile_count - 1);
        self.selected_index = match dir {
            NavDir::Left => cur.saturating_sub(1),
            NavDir::Right => (cur + 1).min(tile_count - 1),
            NavDir::Up => cur.saturating_sub(cols),
            NavDir::Down => (cur + cols).min(tile_count - 1),
        };
    }

    /// Launches the focused tile when ready, or refuses with a plain reason.
    pub fn confirm_play(&mut self, env: &RoomReadiness) -> Result<GameKind, String> {
        let kind = GameKind::ALL[self.selected_index.min(GameKind::ALL.len() - 1)];
        match check_readiness(kind, env) {
            GameReadiness::Ready => {
                self.running = Some(kind);
                self.paused = false;
                Ok(kind)
            }
            GameReadiness::Unavailable { reason } => Err(reason),
        }
    }

    /// Toggles pause while a game is running.
    pub fn toggle_pause(&mut self) {
        if self.running.is_some() {
            self.paused = !self.paused;
        }
    }

    /// Stops the running game (bound to Esc) and returns `true` if one was stopped.
    pub fn press_escape(&mut self) -> bool {
        let was_running = self.running.take().is_some();
        self.paused = false;
        was_running
    }

    /// Header message shown when `chips` is empty.
    #[must_use]
    pub fn players_header<'a>(&self, chips: &'a [PlayerChip]) -> Option<&'static str> {
        if chips.is_empty() && self.running.is_none() {
            Some(NOBODY_HERE_LINE)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_tiles_for_every_builtin_game_with_spoken_names() {
        let tiles = build_tiles(&RoomReadiness::default());
        assert_eq!(tiles.len(), GameKind::ALL.len());
        let pass = tiles
            .iter()
            .find(|t| t.kind == GameKind::PassItOn)
            .unwrap_or_else(|| panic!("missing Pass it on"));
        assert_eq!(pass.players_label, "1 to 8, in turns");
        assert!(pass.spoken_name.contains("Pass it on"));
    }

    #[test]
    fn player_chip_shows_away_hollow_and_nobody_here_line() {
        let mut chip = PlayerChip::new(1, "Sam");
        chip.battery_pct = Some(80);
        chip.score = 12;
        chip.away = true;
        assert!(chip.is_hollow());
        let spoken = chip.spoken_name(true);
        assert!(spoken.contains("Sam"));
        assert!(spoken.contains("score 12"));
        assert!(spoken.contains("battery 80%"));
        assert!(spoken.contains(AWAY_WORD));

        let state = LauncherState::default();
        assert_eq!(state.players_header(&[]), Some(NOBODY_HERE_LINE));
        assert_eq!(state.players_header(&[chip]), None);
    }

    #[test]
    fn readiness_explains_missing_camera_scan_or_wall_owner() {
        let env = RoomReadiness {
            has_camera: false,
            has_scan: false,
            ..RoomReadiness::default()
        };
        assert_eq!(
            check_readiness(GameKind::MoteFetch, &env),
            GameReadiness::Unavailable {
                reason: "Needs a camera and a scan".into()
            }
        );
        let show = RoomReadiness {
            show_owns_wall: true,
            ..RoomReadiness::default()
        };
        assert_eq!(
            check_readiness(GameKind::RoomBreaker, &show),
            GameReadiness::Unavailable {
                reason: "A show owns the wall".into()
            }
        );
    }

    #[test]
    fn responsive_columns_and_arrow_key_navigation() {
        assert_eq!(columns_for_width(360.0), 1);
        assert_eq!(columns_for_width(540.0), 2);
        assert_eq!(columns_for_width(820.0), 3);
        assert_eq!(columns_for_width(1200.0), 4);

        let mut st = LauncherState::default();
        st.move_focus(NavDir::Right, 8, 2);
        assert_eq!(st.selected_index, 1);
        st.move_focus(NavDir::Down, 8, 2);
        assert_eq!(st.selected_index, 3);
        st.move_focus(NavDir::Up, 8, 2);
        assert_eq!(st.selected_index, 1);
        st.move_focus(NavDir::Left, 8, 2);
        assert_eq!(st.selected_index, 0);
    }

    #[test]
    fn preview_redraw_caps_at_twice_per_second_and_stops_when_hidden() {
        let mut tick = PreviewTick::default();
        assert!(!tick.should_redraw(false, 0.0));
        assert!(tick.should_redraw(true, 1.0));
        assert!(!tick.should_redraw(true, 1.25));
        assert!(tick.should_redraw(true, 1.5));
        assert!(!tick.should_redraw(false, 2.0));
    }

    #[test]
    fn play_pause_escape_and_folded_sections_behave_cleanly() {
        let mut st = LauncherState::default();
        assert!(!st.settings_open && !st.light_open && !st.devs_open);
        assert_eq!(
            st.confirm_play(&RoomReadiness::default()),
            Ok(GameKind::RoomBreaker)
        );
        assert_eq!(st.running, Some(GameKind::RoomBreaker));
        st.toggle_pause();
        assert!(st.paused);
        assert!(st.press_escape());
        assert_eq!(st.running, None);
        assert!(!st.paused);
        assert!(!st.press_escape());
    }
}
