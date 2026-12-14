//! A shake of the controller, told from its accelerometer: the acceleration's size swinging
//! past [`SHAKE_G`] three times within [`SHAKE_WINDOW_S`], then quiet for
//! [`SHAKE_REFRACTORY_S`] so one long shake fires once. Fed the pad's acceleration in g
//! (resting flat it reads about 1 g, gravity), it fires [`super::RuleEvent::GamepadShake`].

/// The acceleration (in g, gravity included) a swing must reach.
pub const SHAKE_G: f32 = 1.8;
/// The acceleration a swing must fall back under before the next one counts.
pub const REARM_G: f32 = 1.4;
/// How many swings make a shake.
pub const SHAKE_SWINGS: usize = 3;
/// The time the swings of one shake fall within, in seconds.
pub const SHAKE_WINDOW_S: f64 = 0.6;
/// How long after a shake no new one is told, in seconds.
pub const SHAKE_REFRACTORY_S: f64 = 1.0;

/// Tells shakes from a stream of accelerometer readings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShakeDetector {
    /// True while the acceleration is past [`SHAKE_G`] and has not fallen under [`REARM_G`].
    high: bool,
    /// When each recent swing started, oldest first.
    swings: Vec<f64>,
    /// No shake is told before this time.
    quiet_until: Option<f64>,
}

/// The size of an acceleration (`None` when any part is not finite).
#[must_use]
pub fn magnitude(accel: [f32; 3]) -> Option<f32> {
    accel
        .iter()
        .all(|v| v.is_finite())
        .then(|| accel.iter().map(|v| v * v).sum::<f32>().sqrt())
}

impl ShakeDetector {
    /// Takes one reading (`accel` in g at `t_s` seconds); true on the reading that completes a
    /// shake.
    pub fn feed(&mut self, t_s: f64, accel: [f32; 3]) -> bool {
        let Some(m) = magnitude(accel).filter(|_| t_s.is_finite()) else {
            return false;
        };
        if self.swings.last().is_some_and(|last| t_s < *last) {
            // The clock went back: start again.
            *self = Self::default();
        }
        if self.high {
            if m <= REARM_G {
                self.high = false;
            }
            return false;
        }
        if m < SHAKE_G {
            return false;
        }
        self.high = true;
        if self.quiet_until.is_some_and(|q| t_s < q) {
            return false;
        }
        self.swings.retain(|s| t_s - s <= SHAKE_WINDOW_S);
        self.swings.push(t_s);
        if self.swings.len() < SHAKE_SWINGS {
            return false;
        }
        self.swings.clear();
        self.quiet_until = Some(t_s + SHAKE_REFRACTORY_S);
        true
    }

    /// Forgets everything (the pad went away or another pad is watched).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recorded-looking shake: readings every 10 ms from `t0`, swinging between about
    /// 0.3 g and 2.4 g at `hz` swings a second for `secs`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn shake(d: &mut ShakeDetector, t0: f64, hz: f64, secs: f64) -> Vec<f64> {
        let mut fired = Vec::new();
        let steps = (secs * 100.0).round() as u32;
        for i in 0..steps {
            let t = t0 + f64::from(i) * 0.01;
            let phase = (t - t0) * hz * std::f64::consts::TAU;
            let y = (1.35 + 1.05 * phase.sin()) as f32;
            if d.feed(t, [0.05, y, -0.1]) {
                fired.push(t);
            }
        }
        fired
    }

    #[test]
    fn three_quick_swings_are_a_shake_and_one_long_shake_fires_once_a_second() {
        let mut d = ShakeDetector::default();
        // Four swings a second for 0.9 s: the third swing (at about 0.52 s) fires.
        let fired = shake(&mut d, 10.0, 4.0, 0.9);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert!(fired[0] > 10.4 && fired[0] < 10.7, "{fired:?}");
        // Shaking on for three seconds fires about once a second, never faster.
        let mut d = ShakeDetector::default();
        let fired = shake(&mut d, 0.0, 5.0, 3.0);
        assert!((2..=3).contains(&fired.len()), "{fired:?}");
        assert!(fired.windows(2).all(|w| w[1] - w[0] >= SHAKE_REFRACTORY_S));
    }

    #[test]
    fn a_resting_pad_slow_waves_and_single_knocks_are_not_shakes() {
        let mut d = ShakeDetector::default();
        for i in 0..500u32 {
            assert!(!d.feed(f64::from(i) * 0.01, [0.0, 1.0, 0.02]), "resting");
        }
        // One swing a second: never three in 0.6 s.
        let mut d = ShakeDetector::default();
        assert!(shake(&mut d, 0.0, 1.0, 4.0).is_empty());
        // A pad held hard against something stays high: one swing, not many.
        let mut d = ShakeDetector::default();
        for i in 0..100u32 {
            assert!(!d.feed(f64::from(i) * 0.01, [0.0, 2.5, 0.0]));
        }
        assert_eq!(d.swings.len(), 1);
    }

    #[test]
    fn broken_readings_and_a_clock_that_goes_back_start_again() {
        let mut d = ShakeDetector::default();
        assert!(!d.feed(0.0, [f32::NAN, 1.0, 0.0]));
        assert!(!d.feed(f64::NAN, [0.0, 3.0, 0.0]));
        assert!(!d.feed(0.0, [0.0, 3.0, 0.0]));
        assert!(!d.feed(0.05, [0.0, 0.5, 0.0]));
        assert!(!d.feed(0.1, [0.0, 3.0, 0.0]));
        assert_eq!(d.swings.len(), 2);
        // Back in time: what was counted is forgotten.
        assert!(!d.feed(0.0, [0.0, 0.5, 0.0]));
        assert!(d.swings.is_empty());
        assert!(!d.feed(0.01, [0.0, 3.0, 0.0]));
        d.reset();
        assert_eq!(d, ShakeDetector::default());
        assert_eq!(magnitude([3.0, 4.0, 0.0]), Some(5.0));
        assert_eq!(magnitude([f32::INFINITY, 0.0, 0.0]), None);
    }
}
