//! Pure-Rust rules, 20 shape outlines, timers, and safety limits for **Hold that shape**
//! (`game-hold-that-shape`).
//!
//! Works fairly with any late camera by judging one requested moment (paired with
//! `lumap-vision/src/shadow_moment.rs`):
//! - Refuses to score when the camera delay is unknown.
//! - Uses 20 normalised outlines (easy to hard) scaled individually for children and adults,
//!   with left/right splits for two players and a full-wall group mode.
//! - Returns to the first screen after [`IDLE_WAIT_SECS`] (30 s) with nobody in the light.
//! - Keeps the plain light warm and capped at [`POOL_BRIGHTNESS_CAP`] (70 %), changes the
//!   countdown digit once per second (`<= 1 Hz`), and shows scores as both number and word.
//! - Asks players to face the wall, never the projector.

/// Number of shapes played in a full game.
pub const ROUNDS_PER_GAME: usize = 10;
/// Idle timeout (seconds) with nobody in the light before returning to the first screen.
pub const IDLE_WAIT_SECS: f64 = 30.0;
/// Seconds per countdown digit when running without music.
pub const COUNTDOWN_STEP_SECS: f64 = 1.0;
/// Seconds the outline holds steady before capturing the judged moment.
pub const HOLD_MOMENT_SECS: f64 = 1.0;
/// Seconds each round's overlaid result stays on the wall.
pub const REVEAL_SECS: f64 = 3.0;
/// Maximum warm light pool brightness (70 %, never full white).
pub const POOL_BRIGHTNESS_CAP: f32 = 0.70;
/// Game tile title.
pub const GAME_TITLE: &str = "Hold that shape";
/// Game tile subtitle.
pub const GAME_SUBTITLE: &str = "1 or 2 at once, or a whole group";
/// Opening safety line drawn on the wall before the first shape.
pub const FIRST_SCREEN_MSG: &str = "Stand in the light. Face the wall, not the projector.";
/// Hover text explaining that no pictures of people are stored.
pub const PRIVACY_HOVER_MSG: &str = "Nothing is saved: the pictures are gone after two seconds.";
/// Tile disable reason when no camera is configured.
pub const NO_CAMERA_MSG: &str = "Needs a camera";
/// Tile disable reason when no wall scan exists.
pub const NO_SCAN_MSG: &str = "Needs a scan of this wall";
/// Notice shown instead of scoring when camera delay has not been measured yet.
pub const UNKNOWN_DELAY_MSG: &str = "Measure the camera delay first before scoring.";
/// Wall notice when shadows are too faint to judge.
pub const FAINT_WALL_MSG: &str = "I cannot see your shadow";
/// Card guidance paired with [`FAINT_WALL_MSG`].
pub const FAINT_CARD_MSG: &str = "Make the room darker, or stand closer to the wall";
/// Retry button label.
pub const TRY_AGAIN_LABEL: &str = "Try again";
/// Stop button label.
pub const STOP_GAME_LABEL: &str = "Stop game";

/// Player arrangement for a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayerCount {
    /// One player centred in the light.
    #[default]
    One,
    /// Two players split left half and right half.
    Two,
    /// Whole group sharing one big outline.
    Group,
}

/// Difficulty tier for a shape outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeDifficulty {
    /// Broad, forgiving silhouette.
    Easy,
    /// Clear pose with limbs or corners.
    Medium,
    /// Detailed or asymmetrical silhouette.
    Hard,
}

/// One normalised closed pose outline (`[0..=1, 0..=1]`, origin top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoseShape {
    /// Stable identifier.
    pub id: &'static str,
    /// Plain-English shape name.
    pub name: &'static str,
    /// Difficulty tier.
    pub difficulty: ShapeDifficulty,
    /// Normalised polygon vertices in order.
    pub points: &'static [[f32; 2]],
}

const STAR_PTS: &[[f32; 2]] = &[
    [0.50, 0.05],
    [0.62, 0.36],
    [0.95, 0.38],
    [0.68, 0.58],
    [0.78, 0.92],
    [0.50, 0.72],
    [0.22, 0.92],
    [0.32, 0.58],
    [0.05, 0.38],
    [0.38, 0.36],
];
const BOX_PTS: &[[f32; 2]] = &[[0.20, 0.15], [0.80, 0.15], [0.80, 0.85], [0.20, 0.85]];
const ARCH_PTS: &[[f32; 2]] = &[
    [0.15, 0.90],
    [0.15, 0.40],
    [0.32, 0.12],
    [0.68, 0.12],
    [0.85, 0.40],
    [0.85, 0.90],
];
const HOUSE_PTS: &[[f32; 2]] = &[
    [0.50, 0.08],
    [0.88, 0.40],
    [0.78, 0.40],
    [0.78, 0.90],
    [0.22, 0.90],
    [0.22, 0.40],
    [0.12, 0.40],
];
const TREE_PTS: &[[f32; 2]] = &[
    [0.50, 0.06],
    [0.82, 0.48],
    [0.66, 0.48],
    [0.88, 0.80],
    [0.58, 0.80],
    [0.58, 0.94],
    [0.42, 0.94],
    [0.42, 0.80],
    [0.12, 0.80],
    [0.34, 0.48],
    [0.18, 0.48],
];
const DIAMOND_PTS: &[[f32; 2]] = &[[0.50, 0.08], [0.88, 0.50], [0.50, 0.92], [0.12, 0.50]];
const TRIANGLE_PTS: &[[f32; 2]] = &[[0.50, 0.10], [0.90, 0.88], [0.10, 0.88]];
const HEART_PTS: &[[f32; 2]] = &[
    [0.50, 0.88],
    [0.14, 0.52],
    [0.16, 0.24],
    [0.34, 0.14],
    [0.50, 0.30],
    [0.66, 0.14],
    [0.84, 0.24],
    [0.86, 0.52],
];
const LETTER_T_PTS: &[[f32; 2]] = &[
    [0.12, 0.14],
    [0.88, 0.14],
    [0.88, 0.32],
    [0.60, 0.32],
    [0.60, 0.90],
    [0.40, 0.90],
    [0.40, 0.32],
    [0.12, 0.32],
];
const LETTER_Y_PTS: &[[f32; 2]] = &[
    [0.14, 0.12],
    [0.32, 0.12],
    [0.50, 0.42],
    [0.68, 0.12],
    [0.86, 0.12],
    [0.60, 0.56],
    [0.60, 0.90],
    [0.40, 0.90],
    [0.40, 0.56],
];
const LETTER_X_PTS: &[[f32; 2]] = &[
    [0.16, 0.12],
    [0.34, 0.12],
    [0.50, 0.38],
    [0.66, 0.12],
    [0.84, 0.12],
    [0.62, 0.50],
    [0.84, 0.88],
    [0.66, 0.88],
    [0.50, 0.62],
    [0.34, 0.88],
    [0.16, 0.88],
    [0.38, 0.50],
];
const LETTER_L_PTS: &[[f32; 2]] = &[
    [0.26, 0.12],
    [0.46, 0.12],
    [0.46, 0.72],
    [0.80, 0.72],
    [0.80, 0.90],
    [0.26, 0.90],
];
const ARROW_PTS: &[[f32; 2]] = &[
    [0.50, 0.08],
    [0.86, 0.44],
    [0.64, 0.44],
    [0.64, 0.90],
    [0.36, 0.90],
    [0.36, 0.44],
    [0.14, 0.44],
];
const CACTUS_PTS: &[[f32; 2]] = &[
    [0.42, 0.10],
    [0.58, 0.10],
    [0.58, 0.42],
    [0.80, 0.42],
    [0.80, 0.22],
    [0.90, 0.22],
    [0.90, 0.56],
    [0.58, 0.56],
    [0.58, 0.92],
    [0.42, 0.92],
    [0.42, 0.60],
    [0.12, 0.60],
    [0.12, 0.30],
    [0.22, 0.30],
    [0.22, 0.48],
    [0.42, 0.48],
];
const TEAPOT_PTS: &[[f32; 2]] = &[
    [0.36, 0.16],
    [0.64, 0.16],
    [0.68, 0.28],
    [0.88, 0.36],
    [0.84, 0.52],
    [0.74, 0.50],
    [0.74, 0.80],
    [0.26, 0.80],
    [0.26, 0.56],
    [0.10, 0.38],
    [0.18, 0.30],
    [0.28, 0.40],
    [0.32, 0.28],
];
const CROWN_PTS: &[[f32; 2]] = &[
    [0.12, 0.82],
    [0.12, 0.28],
    [0.34, 0.50],
    [0.50, 0.16],
    [0.66, 0.50],
    [0.88, 0.28],
    [0.88, 0.82],
];
const ROCKET_PTS: &[[f32; 2]] = &[
    [0.50, 0.05],
    [0.66, 0.28],
    [0.66, 0.64],
    [0.84, 0.84],
    [0.64, 0.80],
    [0.50, 0.92],
    [0.36, 0.80],
    [0.16, 0.84],
    [0.34, 0.64],
    [0.34, 0.28],
];
const BOLT_PTS: &[[f32; 2]] = &[
    [0.58, 0.06],
    [0.22, 0.54],
    [0.48, 0.54],
    [0.38, 0.94],
    [0.78, 0.44],
    [0.52, 0.44],
];
const PENGUIN_PTS: &[[f32; 2]] = &[
    [0.50, 0.08],
    [0.66, 0.20],
    [0.68, 0.42],
    [0.82, 0.62],
    [0.70, 0.66],
    [0.66, 0.90],
    [0.34, 0.90],
    [0.30, 0.66],
    [0.18, 0.62],
    [0.32, 0.42],
    [0.34, 0.20],
];
const MOON_PTS: &[[f32; 2]] = &[
    [0.62, 0.08],
    [0.38, 0.22],
    [0.26, 0.50],
    [0.38, 0.78],
    [0.62, 0.92],
    [0.46, 0.72],
    [0.42, 0.50],
    [0.46, 0.28],
];

/// All 20 built-in shapes ordered from easy to hard.
pub const SHAPES: [PoseShape; 20] = [
    PoseShape {
        id: "box",
        name: "Tall box",
        difficulty: ShapeDifficulty::Easy,
        points: BOX_PTS,
    },
    PoseShape {
        id: "triangle",
        name: "Mountain",
        difficulty: ShapeDifficulty::Easy,
        points: TRIANGLE_PTS,
    },
    PoseShape {
        id: "diamond",
        name: "Diamond",
        difficulty: ShapeDifficulty::Easy,
        points: DIAMOND_PTS,
    },
    PoseShape {
        id: "arch",
        name: "Doorway",
        difficulty: ShapeDifficulty::Easy,
        points: ARCH_PTS,
    },
    PoseShape {
        id: "house",
        name: "House",
        difficulty: ShapeDifficulty::Easy,
        points: HOUSE_PTS,
    },
    PoseShape {
        id: "heart",
        name: "Heart",
        difficulty: ShapeDifficulty::Easy,
        points: HEART_PTS,
    },
    PoseShape {
        id: "star",
        name: "Star",
        difficulty: ShapeDifficulty::Medium,
        points: STAR_PTS,
    },
    PoseShape {
        id: "tree",
        name: "Pine tree",
        difficulty: ShapeDifficulty::Medium,
        points: TREE_PTS,
    },
    PoseShape {
        id: "letter_t",
        name: "Letter T",
        difficulty: ShapeDifficulty::Medium,
        points: LETTER_T_PTS,
    },
    PoseShape {
        id: "letter_y",
        name: "Letter Y",
        difficulty: ShapeDifficulty::Medium,
        points: LETTER_Y_PTS,
    },
    PoseShape {
        id: "letter_x",
        name: "Letter X",
        difficulty: ShapeDifficulty::Medium,
        points: LETTER_X_PTS,
    },
    PoseShape {
        id: "letter_l",
        name: "Letter L",
        difficulty: ShapeDifficulty::Medium,
        points: LETTER_L_PTS,
    },
    PoseShape {
        id: "arrow",
        name: "Up arrow",
        difficulty: ShapeDifficulty::Medium,
        points: ARROW_PTS,
    },
    PoseShape {
        id: "crown",
        name: "Crown",
        difficulty: ShapeDifficulty::Medium,
        points: CROWN_PTS,
    },
    PoseShape {
        id: "cactus",
        name: "Cactus",
        difficulty: ShapeDifficulty::Hard,
        points: CACTUS_PTS,
    },
    PoseShape {
        id: "teapot",
        name: "Teapot",
        difficulty: ShapeDifficulty::Hard,
        points: TEAPOT_PTS,
    },
    PoseShape {
        id: "rocket",
        name: "Rocket",
        difficulty: ShapeDifficulty::Hard,
        points: ROCKET_PTS,
    },
    PoseShape {
        id: "bolt",
        name: "Lightning",
        difficulty: ShapeDifficulty::Hard,
        points: BOLT_PTS,
    },
    PoseShape {
        id: "penguin",
        name: "Penguin",
        difficulty: ShapeDifficulty::Hard,
        points: PENGUIN_PTS,
    },
    PoseShape {
        id: "moon",
        name: "Crescent",
        difficulty: ShapeDifficulty::Hard,
        points: MOON_PTS,
    },
];

/// Scales a normalised shape outline around `center` to fit a player's measured height.
#[must_use]
pub fn scaled_shape_points(shape: &PoseShape, center: [f32; 2], scale_px: f32) -> Vec<[f32; 2]> {
    let s = if scale_px.is_finite() {
        scale_px.max(10.0)
    } else {
        10.0
    };
    shape
        .points
        .iter()
        .map(|p| [center[0] + (p[0] - 0.5) * s, center[1] + (p[1] - 0.5) * s])
        .collect()
}

/// Returns horizontal normalised bounds `[x_min, x_max]` for one player slot.
#[must_use]
pub const fn player_zone_bounds(players: PlayerCount, player_index: usize) -> [f32; 2] {
    match (players, player_index) {
        (PlayerCount::Two, 0) => [0.0, 0.5],
        (PlayerCount::Two, _) => [0.5, 1.0],
        _ => [0.0, 1.0],
    }
}

/// Clamps plain background pool light to warm `<= 70 %` brightness (never full white).
#[must_use]
pub fn warm_pool_rgb(requested: [f32; 3]) -> [f32; 3] {
    let clean = requested.map(|c| {
        if c.is_finite() {
            c.clamp(0.0, POOL_BRIGHTNESS_CAP)
        } else {
            0.0
        }
    });
    let warm_b = clean[2].min(clean[0] * 0.85);
    [clean[0], clean[1], warm_b]
}

/// Plain-English word paired with every numeric score so colour is never the only tell.
#[must_use]
pub const fn score_word(score: u8) -> &'static str {
    match score {
        90..=100 => "Perfect",
        75..=89 => "Great",
        55..=74 => "Nearly",
        30..=54 => "Getting there",
        _ => "Keep trying",
    }
}

/// Current phase of one **Hold that shape** game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldShapePhase {
    /// Waiting on the safety intro screen (`"Stand in the light. Face the wall, not the projector."`).
    WaitingOnFirstScreen,
    /// Counting `3`, `2`, `1` (at most one change per second or on beats).
    Countdown {
        /// Current visible countdown digit (`3`, `2`, or `1`).
        digit: u8,
    },
    /// Holding the outline steady for [`HOLD_MOMENT_SECS`].
    Holding,
    /// Waiting for the lag-compensated shadow picture taken at `target_secs`.
    AwaitingMoment {
        /// Timestamp (seconds) requested from the 2 s shadow memory.
        target_secs: f64,
    },
    /// Showing the overlaid shadow result with number and word.
    ShowingResult {
        /// Round score (`0..=100`).
        score: u8,
        /// Plain-English score word.
        word: &'static str,
    },
    /// Shadow was too faint to judge.
    FaintShadow,
    /// Camera stream stopped; game pauses safely.
    CameraPaused,
    /// All 10 rounds finished; shows final score table.
    Finished,
}

/// One completed round entry in the end-of-game score table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundResult {
    /// Name of the shape judged.
    pub shape_name: &'static str,
    /// Score from `0` to `100`.
    pub score: u8,
    /// Plain-English score word.
    pub word: &'static str,
    /// Share of the shape covered (`0.0..=1.0`).
    pub filled: f32,
    /// Share of the shadow spilling outside (`0.0..=1.0`).
    pub spilled: f32,
}

/// State machine driving one **Hold that shape** match.
#[derive(Debug, Clone, PartialEq)]
pub struct HoldShapeGame {
    players: PlayerCount,
    delay_known: bool,
    round_index: usize,
    phase: HoldShapePhase,
    phase_elapsed: f64,
    idle_elapsed: f64,
    results: Vec<RoundResult>,
}

impl HoldShapeGame {
    /// Creates a new game waiting on the first safety screen.
    #[must_use]
    pub fn new(players: PlayerCount, delay_known: bool) -> Self {
        Self {
            players,
            delay_known,
            round_index: 0,
            phase: HoldShapePhase::WaitingOnFirstScreen,
            phase_elapsed: 0.0,
            idle_elapsed: 0.0,
            results: Vec::with_capacity(ROUNDS_PER_GAME),
        }
    }

    /// Starts the first round (countdown `3, 2, 1`).
    pub fn start(&mut self) {
        self.round_index = 0;
        self.results.clear();
        self.phase = HoldShapePhase::Countdown { digit: 3 };
        self.phase_elapsed = 0.0;
        self.idle_elapsed = 0.0;
    }

    /// Current game phase.
    #[must_use]
    pub const fn phase(&self) -> HoldShapePhase {
        self.phase
    }

    /// Current player arrangement.
    #[must_use]
    pub const fn players(&self) -> PlayerCount {
        self.players
    }

    /// Current shape for this round.
    #[must_use]
    pub fn current_shape(&self) -> &'static PoseShape {
        &SHAPES[self.round_index % SHAPES.len()]
    }

    /// Completed round results so far.
    #[must_use]
    pub fn results(&self) -> &[RoundResult] {
        &self.results
    }

    /// Sum of all completed round scores.
    #[must_use]
    pub fn total_score(&self) -> u32 {
        self.results.iter().map(|r| u32::from(r.score)).sum()
    }

    /// Retries the current round after a faint shadow.
    pub fn retry_round(&mut self) {
        self.phase = HoldShapePhase::Countdown { digit: 3 };
        self.phase_elapsed = 0.0;
    }

    /// Advances game timers; returns to the first screen after 30 s idle or pauses if camera drops.
    pub fn tick(
        &mut self,
        dt_secs: f64,
        someone_in_light: bool,
        camera_running: bool,
        beat_hit: bool,
        now_secs: f64,
    ) {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, 2.0)
        } else {
            0.0
        };
        if !camera_running {
            self.phase = HoldShapePhase::CameraPaused;
            return;
        }
        if self.phase == HoldShapePhase::CameraPaused {
            self.phase = HoldShapePhase::WaitingOnFirstScreen;
            self.phase_elapsed = 0.0;
            return;
        }
        if someone_in_light {
            self.idle_elapsed = 0.0;
        } else {
            self.idle_elapsed += dt;
            if self.idle_elapsed >= IDLE_WAIT_SECS
                && !matches!(
                    self.phase,
                    HoldShapePhase::WaitingOnFirstScreen | HoldShapePhase::Finished
                )
            {
                self.phase = HoldShapePhase::WaitingOnFirstScreen;
                self.phase_elapsed = 0.0;
                return;
            }
        }
        self.phase_elapsed += dt;
        match self.phase {
            HoldShapePhase::Countdown { digit } => {
                let advance = if beat_hit {
                    self.phase_elapsed >= 0.4
                } else {
                    self.phase_elapsed >= COUNTDOWN_STEP_SECS
                };
                if advance {
                    self.phase_elapsed = 0.0;
                    self.phase = if digit > 1 {
                        HoldShapePhase::Countdown { digit: digit - 1 }
                    } else {
                        HoldShapePhase::Holding
                    };
                }
            }
            HoldShapePhase::Holding if self.phase_elapsed >= HOLD_MOMENT_SECS => {
                self.phase_elapsed = 0.0;
                self.phase = HoldShapePhase::AwaitingMoment {
                    target_secs: now_secs,
                };
            }
            HoldShapePhase::ShowingResult { .. } if self.phase_elapsed >= REVEAL_SECS => {
                self.phase_elapsed = 0.0;
                self.round_index += 1;
                self.phase = if self.round_index >= ROUNDS_PER_GAME {
                    HoldShapePhase::Finished
                } else {
                    HoldShapePhase::Countdown { digit: 3 }
                };
            }
            _ => {}
        }
    }

    /// Applies a shadow fit score once the requested moment arrives.
    ///
    /// Returns `None` when camera delay is unknown (refuses to score the wrong moment).
    pub fn submit_moment_score(
        &mut self,
        filled: f32,
        spilled: f32,
        shadow_visible: bool,
    ) -> Option<RoundResult> {
        if !self.delay_known {
            return None;
        }
        if !shadow_visible {
            self.phase = HoldShapePhase::FaintShadow;
            self.phase_elapsed = 0.0;
            return None;
        }
        let f = if filled.is_finite() {
            filled.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let s = if spilled.is_finite() {
            spilled.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let raw = ((f - 0.5 * s).clamp(0.0, 1.0) * 100.0).round();
        let score = u8_from_percent(raw);
        let word = score_word(score);
        let result = RoundResult {
            shape_name: self.current_shape().name,
            score,
            word,
            filled: f,
            spilled: s,
        };
        self.results.push(result);
        self.phase = HoldShapePhase::ShowingResult { score, word };
        self.phase_elapsed = 0.0;
        Some(result)
    }
}

fn u8_from_percent(v: f32) -> u8 {
    let mut best = 0u8;
    while best < 100 && f32::from(best + 1) <= v {
        best += 1;
    }
    best
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn twenty_shapes_scale_for_child_and_adult_and_split_two_players() {
        assert_eq!(SHAPES.len(), 20);
        for shape in &SHAPES {
            assert!(shape.points.len() >= 3);
        }
        let child = scaled_shape_points(&SHAPES[0], [100.0, 100.0], 100.0);
        let adult = scaled_shape_points(&SHAPES[0], [100.0, 100.0], 180.0);
        assert!((adult[1][0] - adult[0][0]) > (child[1][0] - child[0][0]));
        assert_eq!(player_zone_bounds(PlayerCount::Two, 0), [0.0, 0.5]);
        assert_eq!(player_zone_bounds(PlayerCount::Two, 1), [0.5, 1.0]);
        assert_eq!(player_zone_bounds(PlayerCount::Group, 0), [0.0, 1.0]);
    }

    #[test]
    fn full_round_countdown_hold_score_and_unknown_delay_refusal() {
        let mut unknown = HoldShapeGame::new(PlayerCount::One, false);
        unknown.start();
        assert!(unknown.submit_moment_score(1.0, 0.0, true).is_none());

        let mut game = HoldShapeGame::new(PlayerCount::One, true);
        game.start();
        assert_eq!(game.phase(), HoldShapePhase::Countdown { digit: 3 });
        game.tick(1.0, true, true, false, 1.0);
        assert_eq!(game.phase(), HoldShapePhase::Countdown { digit: 2 });
        game.tick(1.0, true, true, false, 2.0);
        assert_eq!(game.phase(), HoldShapePhase::Countdown { digit: 1 });
        game.tick(1.0, true, true, false, 3.0);
        assert_eq!(game.phase(), HoldShapePhase::Holding);
        game.tick(1.0, true, true, false, 4.0);
        assert_eq!(
            game.phase(),
            HoldShapePhase::AwaitingMoment { target_secs: 4.0 }
        );

        let Some(res) = game.submit_moment_score(0.95, 0.04, true) else {
            panic!("expected score result");
        };
        assert!(res.score >= 90);
        assert_eq!(res.word, "Perfect");
        assert_eq!(game.total_score(), u32::from(res.score));
    }

    #[test]
    fn faint_shadow_camera_pause_and_thirty_second_idle_timeout() {
        let mut game = HoldShapeGame::new(PlayerCount::One, true);
        game.start();
        assert!(game.submit_moment_score(0.0, 0.0, false).is_none());
        assert_eq!(game.phase(), HoldShapePhase::FaintShadow);
        game.retry_round();
        assert_eq!(game.phase(), HoldShapePhase::Countdown { digit: 3 });

        game.tick(0.1, true, false, false, 5.0);
        assert_eq!(game.phase(), HoldShapePhase::CameraPaused);
        game.tick(0.1, true, true, false, 5.1);
        assert_eq!(game.phase(), HoldShapePhase::WaitingOnFirstScreen);

        game.start();
        for i in 0..16 {
            game.tick(2.0, false, true, false, 10.0 + f64::from(i) * 2.0);
        }
        assert_eq!(game.phase(), HoldShapePhase::WaitingOnFirstScreen);
    }

    #[test]
    fn warm_pool_caps_at_seventy_percent_and_copy_has_no_em_dashes() {
        let rgb = warm_pool_rgb([1.0, 1.0, 1.0]);
        assert!(rgb[0] <= POOL_BRIGHTNESS_CAP + 1e-6);
        assert!(rgb[1] <= POOL_BRIGHTNESS_CAP + 1e-6);
        assert!(rgb[2] < rgb[0]);
        for s in [
            GAME_TITLE,
            GAME_SUBTITLE,
            FIRST_SCREEN_MSG,
            PRIVACY_HOVER_MSG,
            NO_CAMERA_MSG,
            NO_SCAN_MSG,
            UNKNOWN_DELAY_MSG,
            FAINT_WALL_MSG,
            FAINT_CARD_MSG,
            TRY_AGAIN_LABEL,
            STOP_GAME_LABEL,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
