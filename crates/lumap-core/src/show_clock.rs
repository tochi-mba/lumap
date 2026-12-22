//! The show clock, and which clocks stand still while the computer sleeps.
//!
//! When a laptop's lid is closed, or a driver holds lumap up for many seconds, real time goes on
//! and no frame is drawn. What happens to each clock then is decided here and nowhere else:
//!
//! - **Goes on where it was.** Whatever a person watches or waits through: looks, films, cues and
//!   their follow-ons, fades, the soundtrack, the pre-show countdown, a setlist's countdowns and
//!   gaps, timers on the wall, the ambient scene and its fades, casts shown for a while, how long
//!   a room has been still or empty. They all read [`ShowClock::time`], which does not count the
//!   time that nobody saw.
//! - **Goes on with the song.** While a song sounds on through a stall, the show clock moves by
//!   what was heard, so the picture is back in step with the music at once. A song stands still
//!   while the computer sleeps, and so does the show.
//! - **Follows the clock on the wall.** Whatever is a time of day or a promise about one: clocks,
//!   quiet hours, the parts of the day, timed rules, the sun, *for 10 minutes* in a rule,
//!   *Quiet until 21:30*, a rule's pause before it may run again, how long a question waits for a
//!   yes. Those with an end in show time are told how much was missed ([`ShowClock::missed`]) and
//!   bring that end forward ([`sooner`]).
//!
//! No clock and no I/O in here: the caller says what time it is, so tests make time up.

/// The longest a frame may take, in seconds, while a show runs. Anything longer is the computer
/// asleep or lumap held up, not a slow picture.
pub const LONGEST_FRAME: f64 = 2.0;

/// How far the show moves on over a gap that is not counted, in seconds: one ordinary frame.
pub const ORDINARY_FRAME: f64 = 1.0 / 60.0;

/// Turns real time into show time. See the [module's own words](self) for what reads which.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShowClock {
    time: f64,
    real: f64,
    missed: f64,
    expecting: bool,
}

impl ShowClock {
    /// Says that a frame was asked for right after this one. Only then is a long gap a sleep or a
    /// stall: an editor in which nothing moves draws no frames, and its clock just goes on.
    pub fn expect_a_frame(&mut self) {
        self.expecting = true;
    }

    /// Moves the clock to `real` seconds since lumap started. `heard` is how far the song that
    /// sounds has played on since the last frame, when one does.
    pub fn tick(&mut self, real: f64, heard: Option<f64>) {
        let expected = std::mem::take(&mut self.expecting);
        let gap = (real - self.real).max(0.0);
        if !gap.is_finite() {
            return;
        }
        self.real = self.real.max(real);
        let moved = if expected && gap > LONGEST_FRAME {
            heard
                .filter(|s| s.is_finite())
                .unwrap_or(0.0)
                .clamp(ORDINARY_FRAME, gap)
        } else {
            gap
        };
        self.time += moved;
        self.missed = gap - moved;
    }

    /// Show time, in seconds.
    #[must_use]
    pub const fn time(&self) -> f64 {
        self.time
    }

    /// How much real time the last frame did not count, in seconds: `0` for an ordinary frame.
    #[must_use]
    pub const fn missed(&self) -> f64 {
        self.missed
    }
}

/// Brings a moment kept in show time forward by the `missed` seconds the show clock did not
/// count, so that it comes when the clock on the wall says it should.
pub fn sooner(moment: &mut Option<f64>, missed: f64) {
    if let Some(at) = moment {
        *at -= missed;
    }
}

/// How long the show stood still, for a person: "40 seconds", "12 minutes", "3 h 5 min".
#[must_use]
pub fn stood_for(seconds: f64) -> String {
    // Saturates; nobody sleeps that long.
    let seconds = seconds.max(0.0).round() as usize;
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => crate::words::count(seconds, "second"),
        (0, minutes) => crate::words::count(minutes, "minute"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// A clock that has run for ten seconds of ordinary frames.
    fn running() -> ShowClock {
        let mut clock = ShowClock::default();
        for tenth in 1..=100 {
            clock.expect_a_frame();
            clock.tick(f64::from(tenth) * 0.1, None);
            assert!(near(clock.missed(), 0.0));
        }
        assert!(near(clock.time(), 10.0));
        clock.expect_a_frame();
        clock
    }

    #[test]
    fn an_hour_asleep_is_one_ordinary_frame() {
        let mut clock = running();
        clock.tick(3610.0, None);
        assert!(near(clock.time(), 10.0 + ORDINARY_FRAME));
        assert!(near(clock.missed(), 3600.0 - ORDINARY_FRAME));
        // Awake again, it runs as it did, and the hour is not counted a second time.
        clock.expect_a_frame();
        clock.tick(3610.5, None);
        assert!(near(clock.time(), 10.5 + ORDINARY_FRAME));
        assert!(near(clock.missed(), 0.0));
    }

    #[test]
    fn a_slow_frame_is_still_a_frame() {
        let mut clock = running();
        clock.tick(10.0 + LONGEST_FRAME, None);
        assert!(near(clock.time(), 10.0 + LONGEST_FRAME));
        assert!(near(clock.missed(), 0.0));
    }

    #[test]
    fn a_song_that_sounded_on_takes_the_show_along() {
        let mut clock = running();
        clock.tick(15.0, Some(4.9));
        assert!(near(clock.time(), 14.9) && near(clock.missed(), 0.1));
        // Asleep, the song stood still: a report a moment old is not an hour of music.
        clock.expect_a_frame();
        clock.tick(3615.0, Some(0.4));
        assert!(near(clock.time(), 15.3));
        // Never further than real time, never back, and never not a number.
        for (heard, moved) in [
            (90.0, 5.0),
            (-7.0, ORDINARY_FRAME),
            (f64::NAN, ORDINARY_FRAME),
        ] {
            let mut clock = running();
            clock.tick(15.0, Some(heard));
            assert!(near(clock.time(), 10.0 + moved), "{heard}");
        }
    }

    #[test]
    fn an_editor_in_which_nothing_moves_is_not_asleep() {
        let mut clock = ShowClock::default();
        clock.tick(60.0, None);
        assert!(near(clock.time(), 60.0) && near(clock.missed(), 0.0));
    }

    #[test]
    fn a_clock_set_back_or_broken_never_takes_the_show_back() {
        let mut clock = running();
        clock.tick(3.0, None);
        assert!(near(clock.time(), 10.0));
        clock.tick(f64::INFINITY, None);
        assert!(near(clock.time(), 10.0));
        clock.tick(10.5, None);
        assert!(near(clock.time(), 10.5));
    }

    #[test]
    fn a_moment_that_follows_the_wall_comes_sooner() {
        let mut until = Some(100.0);
        sooner(&mut until, 60.0);
        assert!(until.is_some_and(|at| near(at, 40.0)));
        let mut none = None;
        sooner(&mut none, 60.0);
        assert!(none.is_none());
    }

    #[test]
    fn how_long_it_stood_is_said_in_words() {
        for (seconds, words) in [
            (2.4, "2 seconds"),
            (61.0, "1 minute"),
            (754.0, "12 minutes"),
            (7200.0, "2 h"),
            (11_100.0, "3 h 5 min"),
        ] {
            assert_eq!(stood_for(seconds), words);
        }
    }
}
