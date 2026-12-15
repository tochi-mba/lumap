//! How far an animation has run: show time times speed, carried on smoothly when the speed
//! changes, so a speed edited mid-show does not throw the picture hundreds of seconds ahead
//! or back.

/// The phase of an animation running at a speed that can change while it runs.
///
/// Until the speed first changes the phase is exactly `t * speed`, to the last bit, so a
/// source that never has its speed edited draws the very pictures it always has. A new speed
/// takes over from the phase the animation had reached at the last time it was asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phase {
    /// The show time the current speed took over at.
    since: f64,
    /// The phase at that time.
    reached: f64,
    speed: f64,
    /// The last show time asked about.
    seen: Option<f64>,
}

impl Phase {
    /// An animation running at `speed` since time zero.
    #[must_use]
    pub fn new(speed: f32) -> Self {
        Self {
            since: 0.0,
            reached: 0.0,
            speed: f64::from(speed),
            seen: None,
        }
    }

    /// The phase at show time `t`, remembered as the latest time asked about.
    pub fn at(&mut self, t: f64) -> f64 {
        self.saw(t);
        self.peek(t)
    }

    /// Remembers show time `t` as the latest time asked about, for a source that draws for
    /// another instant than the one it is asked about (a slot's start, say).
    pub fn saw(&mut self, t: f64) {
        self.seen = Some(t);
    }

    /// The phase at show time `t`, without remembering it.
    #[must_use]
    pub fn peek(&self, t: f64) -> f64 {
        self.reached + (t - self.since) * self.speed
    }

    /// The latest show time asked about, if any.
    #[must_use]
    pub fn last(&self) -> Option<f64> {
        self.seen
    }

    /// Puts the animation at `phase` at show time `t`: it carries on from there.
    pub fn put(&mut self, t: f64, phase: f64) {
        self.saw(t);
        (self.since, self.reached) = (t, phase);
    }

    /// Changes the speed, carrying on from the phase reached at the last time asked about.
    pub fn set_speed(&mut self, speed: f32) {
        let speed = f64::from(speed);
        if speed.to_bits() == self.speed.to_bits() {
            return;
        }
        if let Some(t) = self.seen {
            self.reached = self.peek(t);
            self.since = t;
        }
        self.speed = speed;
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn an_unchanged_speed_is_exactly_time_times_speed() {
        let mut p = Phase::new(1.37);
        for t in [0.0, 0.1, 1.0 / 3.0, 120.0, 98_765.432_1, -4.0] {
            assert_eq!(p.at(t).to_bits(), (t * f64::from(1.37_f32)).to_bits());
        }
        p.set_speed(1.37);
        assert_eq!(p.at(7.0).to_bits(), (7.0 * f64::from(1.37_f32)).to_bits());
    }

    #[test]
    fn a_new_speed_carries_on_from_where_the_animation_was() {
        let mut p = Phase::new(1.0);
        assert_eq!(p.at(120.0), 120.0);
        p.set_speed(4.0);
        // No jump: the next frame is a frame's worth on, not 360 seconds on.
        assert_eq!(p.at(120.0), 120.0);
        assert_eq!(p.at(120.5), 122.0);
        p.set_speed(0.0);
        assert_eq!(p.at(200.0), 122.0, "speed zero holds it still");
        p.set_speed(1.0);
        assert_eq!(p.at(201.0), 123.0);
        assert_eq!(p.peek(199.0), 121.0, "time going back runs it back as far");
    }

    #[test]
    fn a_speed_set_before_anything_was_drawn_starts_from_zero() {
        let mut p = Phase::new(1.0);
        p.set_speed(2.0);
        assert_eq!(p.at(3.0), 6.0);
    }
}
