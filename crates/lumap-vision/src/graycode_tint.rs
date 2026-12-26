//! Three-state colour tint cycle helpers for Gray-code patterns (`patterns-that-say-their-number`).
//!
//! Each stripe pattern is tinted by `[r, 1.0, b]` in a repeating cycle of three (white, slightly
//! yellow, slightly cyan). Green is always `1.0`, so decoding on green alone never sees the tint.

use super::PatternFrame;

/// Number of repeating colour states in the tint cycle.
pub const TINT_STATES: usize = 3;

/// RGB multipliers for each state: white, 25% less blue (warm yellow), 25% less red (cyan).
pub const TINT_CYCLE: [[f32; 3]; TINT_STATES] =
    [[1.0, 1.0, 1.0], [1.0, 1.0, 0.75], [0.75, 1.0, 1.0]];

/// Returns the tint RGB multiplier for cycle position `step` (mod 3).
#[must_use]
pub const fn tint_for_step(step: usize) -> [f32; 3] {
    TINT_CYCLE[step % TINT_STATES]
}

/// Returns the tint RGB multiplier for `frame` at sequence position `step`.
/// Reference `White` and `Black` frames stay neutral `[1.0, 1.0, 1.0]`.
#[must_use]
pub const fn tint_for_frame(frame: PatternFrame, step: usize) -> [f32; 3] {
    match frame {
        PatternFrame::White | PatternFrame::Black => [1.0, 1.0, 1.0],
        PatternFrame::Bit { .. } => tint_for_step(step),
    }
}
