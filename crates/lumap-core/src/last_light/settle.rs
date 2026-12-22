//! Keeps a Last Light from ever moving at a jump. Its own sunset and morning take five minutes
//! at least; anything quicker (somebody back in an empty room, a new bedtime, lumap started
//! again, an hour looked at) is eased here, and slowest towards the light.

/// Seconds from all dark to all the way up, at the quickest.
pub const UP_SECS: f64 = 60.0;
/// Seconds from all the way up to all dark, at the quickest.
pub const DOWN_SECS: f64 = 20.0;
/// The longest step towards the light in one go, in seconds: a computer that was held up, or
/// asleep, does not make up for it.
const LONGEST_STEP: f64 = 1.0;

/// How dark the wall is now, on its way to how dark it should be. It starts dark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settle {
    dark: f64,
}

impl Default for Settle {
    fn default() -> Self {
        Self { dark: 1.0 }
    }
}

impl Settle {
    /// Moves towards `target` (0 by day, 1 at night) for `dt` seconds; how dark it is then.
    pub fn step(&mut self, target: f32, dt: f64) -> f32 {
        let target = f64::from(target).clamp(0.0, 1.0);
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.dark = if target < self.dark {
            (self.dark - dt.min(LONGEST_STEP) / UP_SECS).max(target)
        } else {
            (self.dark + dt / DOWN_SECS).min(target)
        };
        self.dark as f32
    }
}
