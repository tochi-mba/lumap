//! How fast each generator flashes, and the speed it is held to so that none passes three
//! flashes a second.
//!
//! A flash is a place going from dark to light and back, by a tenth of full light or more. A
//! generator is held when a quarter of its picture or more can flash like that at once: the
//! whole picture of the strobe, the tiles of the dance floor, and also stripes, rings and
//! flames that run right across the picture, since every place they pass flashes as they go
//! by. Small lights that twinkle each on their own (stars, embers, thin contour lines) are not
//! a flash of the picture.
//!
//! The rates are the ones the drawing uses: `lumap-sources` draws with the constants below, and
//! a test there measures every generator at its fastest.

use super::GeneratorKind;

/// The most whole-picture flashes a second that is safe to show: faster flashing can trigger a
/// seizure in someone with photosensitive epilepsy.
pub const PHOTOSAFE_FLASHES_PER_SECOND: f32 = 3.0;

/// How many times a second the strobe flashes at speed 1: under
/// [`PHOTOSAFE_FLASHES_PER_SECOND`], so the strobe is safe as it comes.
pub const STROBE_FLASHES_PER_SECOND: f32 = 2.5;

/// How many times a second the tiles of the dance floor change at speed 1.
pub const DISCO_BEATS_PER_SECOND: f64 = 2.0;

/// How many stripes of the barber pole pass a place in a second at speed 1.
pub const BARBER_STRIPES_PER_SECOND: f64 = 1.1;

/// How many frames of the infinite shaft pass a place in a second at speed 1.
pub const SHAFT_FRAMES_PER_SECOND: f64 = 0.8;

/// How far the ripples of the waterfall run in a second at speed 1, in radians: one ripple is
/// a whole turn.
pub const WATERFALL_RADIANS_PER_SECOND: f64 = 3.8;

/// The fastest any address may run a generator, and the fastest the generators without a rate
/// of their own were measured at.
const FASTEST: f32 = 10.0;

/// A rate this close over the limit is the limit: what rounding makes of 2.5 times 1.2.
const ROUNDING: f32 = 1e-3;

impl GeneratorKind {
    /// How many times a second a quarter of the picture or more flashes at `speed`, for a kind
    /// that can pass [`PHOTOSAFE_FLASHES_PER_SECOND`]; `None` for every other kind, which stays
    /// under it at any speed lumap runs.
    #[must_use]
    pub fn flashes_per_second(self, speed: f32) -> Option<f32> {
        const TURN: f64 = std::f64::consts::TAU;
        let at_one = match self {
            Self::Strobe => f64::from(STROBE_FLASHES_PER_SECOND),
            Self::Disco => DISCO_BEATS_PER_SECOND,
            Self::BarberPole => BARBER_STRIPES_PER_SECOND,
            Self::InfiniteTunnel => SHAFT_FRAMES_PER_SECOND,
            Self::Waterfall => WATERFALL_RADIANS_PER_SECOND / TURN,
            // Tongues of flame a third of the wall high, climbing: measured.
            Self::Fire => 1.0,
            // Two sweeps every four seconds; off the middle they come one soon after the other.
            // The cube's twelve edges sweep past a place as it turns, near and far ones: measured.
            Self::Scan | Self::Wireframe => 0.6,
            // It crosses four fifths of a cell of its noise a second: a hill and a dip are two.
            Self::Noise => 0.4,
            // Small lights, never a quarter of the picture: held all the same, since they are
            // bright and pass the same places over and over. Counted for one place. Each weight
            // has a path of its own and passes a place twice a swing; the fastest makes 23 swings
            // in 30 s, however many weights there are. At one swing a second a place may be lit
            // up a third time within a second, and never a fourth. Drawing it otherwise cannot do
            // that: how often a place is passed is the speed itself, and only weights too dim to
            // be a flash (a tenth of the light) could go faster.
            Self::PendulumWave => 3.0 * 23.0 / 30.0,
            // The fastest wave in each goes two radians a second.
            Self::Plasma | Self::GridPulse => 2.0 / TURN,
            _ => return None,
        };
        Some((at_one * f64::from(speed.abs())) as f32)
    }

    /// The fastest speed the kind is drawn at, where it flashes no more than
    /// [`PHOTOSAFE_FLASHES_PER_SECOND`] times a second.
    #[must_use]
    pub fn fastest_safe_speed(self) -> f32 {
        self.flashes_per_second(1.0).map_or(FASTEST, |at_one| {
            (PHOTOSAFE_FLASHES_PER_SECOND / at_one).min(FASTEST)
        })
    }

    /// The speed the kind is drawn at when it is set to `speed`: the same, but never past
    /// [`Self::fastest_safe_speed`], forwards or backwards. The project keeps what was set.
    #[must_use]
    pub fn safe_speed(self, speed: f32) -> f32 {
        let fastest = self.fastest_safe_speed();
        speed.clamp(-fastest, fastest)
    }

    /// The fewest beats of a song one cycle may last when the kind keeps the beat, so that a
    /// kind that flashes more than once in a cycle still flashes at most once a beat. Zero for
    /// every other kind.
    #[must_use]
    pub fn fewest_beats_per_cycle(self) -> f64 {
        let flashes = self
            .cycle()
            .zip(self.flashes_per_second(1.0))
            .map_or(0.0, |((seconds, _), rate)| {
                (seconds * f64::from(rate) - f64::from(ROUNDING)).ceil()
            });
        if flashes > 1.0 {
            flashes
        } else {
            0.0
        }
    }

    /// What to tell whoever sets `speed` when the kind would then flash faster than is safe to
    /// show, and what lumap does about it: `None` while it is safe.
    #[must_use]
    pub fn photosensitivity_warning(self, speed: f32) -> Option<String> {
        let rate = self.flashes_per_second(speed)?;
        // Rounded down: the speed it names is a safe one.
        let held = ((self.fastest_safe_speed() + ROUNDING) * 10.0).floor() / 10.0;
        (rate > PHOTOSAFE_FLASHES_PER_SECOND + ROUNDING).then(|| {
            format!(
                "{} would flash {rate:.1} times a second at this speed. More than \
                 {PHOTOSAFE_FLASHES_PER_SECOND:.0} flashes a second can trigger seizures in \
                 people with photosensitive epilepsy, so lumap draws it no faster than at \
                 speed {held:.1}.",
                self.label(),
            )
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_held_at_three_flashes_a_second_and_left_alone_under_it() {
        for kind in GeneratorKind::ALL {
            let fastest = kind.fastest_safe_speed();
            assert!(fastest >= 1.2 - ROUNDING, "{kind:?} is safe as it comes");
            for asked in [-50.0, -4.0, 4.0, 10.0, 50.0_f32] {
                let drawn = kind.safe_speed(asked);
                let rate = kind.flashes_per_second(drawn).unwrap_or(0.0);
                assert!(rate <= 3.0 + ROUNDING, "{kind:?} at {asked}: {rate}");
                assert_eq!(drawn.signum(), asked.signum(), "it keeps its direction");
            }
            // Under the limit the speed is the one that was set, to the last bit.
            for slow in [0.0, 0.3, 1.0, -1.0, 1.1] {
                assert_eq!(kind.safe_speed(slow), slow, "{kind:?}");
                assert_eq!(kind.photosensitivity_warning(slow), None, "{kind:?}");
            }
        }
    }

    #[test]
    fn a_look_that_flashes_says_so_and_names_the_speed_it_is_held_to() {
        for (kind, rate, held) in [
            (GeneratorKind::Strobe, "10.0 times", "speed 1.2."),
            (GeneratorKind::Disco, "8.0 times", "speed 1.5."),
            (GeneratorKind::BarberPole, "4.4 times", "speed 2.7."),
            (GeneratorKind::Fire, "4.0 times", "speed 3.0."),
            (GeneratorKind::InfiniteTunnel, "3.2 times", "speed 3.7."),
        ] {
            let said = kind.photosensitivity_warning(4.0).unwrap();
            assert!(said.contains(rate) && said.ends_with(held), "{said}");
            assert!(said.starts_with(kind.label()), "{said}");
            assert_eq!(
                kind.photosensitivity_warning(kind.fastest_safe_speed()),
                None,
                "{kind:?} at its limit is safe"
            );
        }
        assert_eq!(GeneratorKind::Stars.photosensitivity_warning(10.0), None);
        assert_eq!(GeneratorKind::Scan.photosensitivity_warning(4.0), None);
    }

    #[test]
    fn a_look_that_flashes_twice_a_cycle_keeps_a_cycle_long_enough() {
        assert_eq!(GeneratorKind::Scan.fewest_beats_per_cycle(), 3.0);
        assert_eq!(GeneratorKind::Disco.fewest_beats_per_cycle(), 0.0);
        assert_eq!(GeneratorKind::Radar.fewest_beats_per_cycle(), 0.0);
        for kind in GeneratorKind::ALL {
            if let Some((_, beats)) = kind.cycle() {
                assert!(beats >= kind.fewest_beats_per_cycle(), "{kind:?}");
            }
        }
    }
}
