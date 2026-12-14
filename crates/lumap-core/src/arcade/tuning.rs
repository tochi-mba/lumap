//! How hard Room Breaker plays: [`Difficulty`] and the numbers each one sets, and where a
//! falling ball will cross the paddle's row (the faint landing line Chill draws).

use super::{
    BALL_RADIUS, BASE_BALL_SPEED, BASE_PADDLE_W, MAX_BALL_SPEED, PADDLE_HALF_H, PADDLE_Y,
    WIDE_PADDLE_W,
};
use serde::{Deserialize, Serialize};

/// How hard the built-in game plays (`/game/difficulty`: `chill`, `normal` or `arcade`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    /// For anyone: a slow ball that speeds up only per wave, the wide paddle, five lives, a
    /// faint line where the ball will land, and a stick that eases the paddle along.
    #[default]
    Chill,
    /// Room Breaker as it always played.
    Normal,
    /// Faster, a narrower paddle.
    Arcade,
}

impl Difficulty {
    /// Every difficulty, easiest first.
    pub const ALL: [Self; 3] = [Self::Chill, Self::Normal, Self::Arcade];

    /// The name shown and kept (`chill`, `normal`, `arcade`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Chill => "chill",
            Self::Normal => "normal",
            Self::Arcade => "arcade",
        }
    }

    /// The label on the picker.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Chill => "Chill",
            Self::Normal => "Normal",
            Self::Arcade => "Arcade",
        }
    }

    /// Its number on the wire (`0` Chill, `1` Normal, `2` Arcade).
    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::Chill => 0,
            Self::Normal => 1,
            Self::Arcade => 2,
        }
    }

    /// The difficulty named `text` (any case), or numbered `0..=2`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|d| d.name() == t || t.parse::<u8>().is_ok_and(|n| n == d.index()))
    }

    /// The difficulty numbered `n` (rounded, held to `0..=2`); `None` when not finite.
    #[must_use]
    pub fn from_number(n: f64) -> Option<Self> {
        if !n.is_finite() {
            return None;
        }
        Some(match n.round().clamp(0.0, 2.0) as u8 {
            0 => Self::Chill,
            1 => Self::Normal,
            _ => Self::Arcade,
        })
    }

    /// True for the default ([`Self::Chill`]), which a project file leaves out.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The numbers it plays with.
    #[must_use]
    pub(crate) const fn tuning(self) -> Tuning {
        match self {
            Self::Normal => Tuning {
                base_speed: BASE_BALL_SPEED,
                max_speed: MAX_BALL_SPEED,
                per_wave: 0.04,
                portal_boost: 1.08,
                paddle_w: BASE_PADDLE_W,
                wide_w: WIDE_PADDLE_W,
                lives: 3,
                hard_cap: false,
                landing_line: false,
                eased_stick: false,
            },
            Self::Chill => Tuning {
                base_speed: 0.38,
                max_speed: 0.7,
                per_wave: 0.03,
                portal_boost: 1.0,
                paddle_w: WIDE_PADDLE_W,
                wide_w: 0.32,
                lives: 5,
                hard_cap: true,
                landing_line: true,
                eased_stick: true,
            },
            Self::Arcade => Tuning {
                base_speed: 0.75,
                max_speed: 1.35,
                per_wave: 0.05,
                portal_boost: 1.1,
                paddle_w: 0.14,
                wide_w: 0.22,
                lives: 3,
                hard_cap: true,
                landing_line: false,
                eased_stick: false,
            },
        }
    }
}

/// The numbers a [`Difficulty`] plays with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tuning {
    /// A launched ball's speed in wave 1, and the least a paddle sends one back at, in stage
    /// heights a second.
    pub base_speed: f32,
    /// The fastest a launch (and a portal) makes a ball.
    pub max_speed: f32,
    /// How much faster each wave launches.
    pub per_wave: f32,
    /// How much faster a ball leaves a portal than it went in.
    pub portal_boost: f32,
    /// The paddle's width, as a share of the stage's width.
    pub paddle_w: f32,
    /// Its width during a Wide power-up.
    pub wide_w: f32,
    /// Lives at the start.
    pub lives: u32,
    /// No ball ever flies faster than `max_speed`, whatever sends it (a door's second ball, a
    /// copied multiball).
    pub hard_cap: bool,
    /// Draw a faint line where each falling ball will cross the paddle's row.
    pub landing_line: bool,
    /// The stick eases the paddle up to speed, with fine control near the middle.
    pub eased_stick: bool,
}

/// Where a ball at `(x, y)` flying `(vx, vy)` (stage heights a second) will cross the row where
/// it first touches the paddle, bouncing off the side walls on the way, on a picture `aspect`
/// wide for its height. `None` while it climbs or once it is past that row.
#[must_use]
pub(crate) fn landing_x(x: f32, y: f32, vx: f32, vy: f32, aspect: f32) -> Option<f32> {
    let row = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS;
    let finite = x.is_finite() && y.is_finite() && vx.is_finite() && vy.is_finite();
    if !finite || vy <= 0.0 || y > row {
        return None;
    }
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let t = (row - y) / vy;
    let reach = BALL_RADIUS / aspect;
    let (lo, hi) = (reach, 1.0 - reach);
    let room = hi - lo;
    if room <= 0.0 {
        return Some(0.5);
    }
    let travelled = x + vx * t / aspect;
    let mut u = (travelled - lo).rem_euclid(2.0 * room);
    if u > room {
        u = 2.0 * room - u;
    }
    Some(lo + u)
}
