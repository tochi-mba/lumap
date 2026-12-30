//! The live beat bus: what the music that plays is doing this frame, handed to every source
//! by [`crate::SourceSet::set_audio_pulse`]. A generator whose `audio_reactive` switch is on
//! moves with it; every other source ignores it. It is an input like the show time, never read
//! from a clock here, so a generator given the same pulse draws the same picture.

/// What the music is doing this frame, every part `0..=1`. [`AudioPulse::QUIET`] (all zero)
/// once nothing has played for a few seconds, and a look given it draws exactly what it draws
/// without music.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioPulse {
    /// How loud the sound is right now. It jumps with the sound, as often as the sound does;
    /// meters, the companion and the lamp glow read it immediately, while reactive looks follow
    /// the eased [`Self::bass`] instead of this so fast drum hits cannot flash them.
    pub env: f32,
    /// The slow body of the sound: how loud the last bar or so has been, as a share of the
    /// loudest it has lately been. lumap meters levels, not frequency bands, so this swells
    /// with the bass line and the kick rather than following them exactly. It never steps: it
    /// takes about a second to get anywhere, also down to 0 when the sound stops.
    pub bass: f32,
    /// How far through the beat the music is: 0 on the beat, rising towards 1 as the next is
    /// due. 0 until a tempo is known.
    pub beat_phase: f32,
    /// 1 on a beat, dying away after (to about a third in 0.15 s). It rises at most three times
    /// a second, whatever plays.
    pub beat_hit: f32,
}

/// How much of a reactive look's light the music can take away between beats: it dips by at
/// most this share while music plays and comes back to full on each beat.
const PUMP_DEPTH: f32 = 0.3;

/// How much of the pump is left when the music is heard softly ([`AudioPulse::softened`]).
const SOFT: f32 = 0.15;

impl AudioPulse {
    /// Nothing playing.
    pub const QUIET: Self = Self {
        env: 0.0,
        bass: 0.0,
        beat_phase: 0.0,
        beat_hit: 0.0,
    };

    /// The same pulse with every part a number in its range: anything not a number is 0, and
    /// the beat's phase is under 1.
    #[must_use]
    pub fn clamped(self) -> Self {
        let unit = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            env: unit(self.env),
            bass: unit(self.bass),
            beat_phase: unit(self.beat_phase).min(1.0 - f32::EPSILON),
            beat_hit: unit(self.beat_hit),
        }
    }

    /// True when it carries nothing: a look draws as it does without music.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        self.clamped() == Self::QUIET
    }

    /// How much of its light a reactive look that has no beat response of its own keeps this
    /// frame: all of it while nothing plays and on each beat, a little less between beats while
    /// music plays, so the look breathes with the song. Never more than all of it, so a tint
    /// is never pushed past white, and it follows the eased `bass` and gated `beat_hit` rather
    /// than the raw `env`, so short loud hits cannot flash the look between beats.
    #[must_use]
    pub fn pump(&self) -> f32 {
        let p = self.clamped();
        let presence = (2.0 * p.bass).min(1.0);
        1.0 - PUMP_DEPTH * presence * (1.0 - p.beat_hit)
    }

    /// The same music heard softly, for a look that flashes by itself: its light dips by under
    /// a tenth between beats ([`AudioPulse::pump`]), too little to be a flash of its own.
    #[must_use]
    pub fn softened(self) -> Self {
        let p = self.clamped();
        Self {
            env: p.env.min(0.5) * SOFT,
            bass: p.bass.min(0.5) * SOFT,
            ..p
        }
    }

    /// Brightness and reach multipliers `(brightness, reach)` in `(0..=1]` for subtle LED
    /// strip swelling with the music: `(1.0, 1.0)` while nothing plays (`AudioPulse::QUIET`),
    /// breathing smoothly with the eased `bass` and gated `beat_hit` between beats and peaking
    /// at `(1.0, 1.0)` on each beat.
    #[must_use]
    pub fn swell(&self) -> (f32, f32) {
        let p = self.clamped();
        let presence = (2.0 * p.bass).min(1.0);
        let gap = presence * (1.0 - p.beat_hit);
        (1.0 - PUMP_DEPTH * gap, 1.0 - 0.15 * gap)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn quiet_is_all_zero_and_a_pulse_is_kept_in_range() {
        assert_eq!(AudioPulse::default(), AudioPulse::QUIET);
        assert!(AudioPulse::QUIET.is_quiet());
        let wild = AudioPulse {
            env: f32::NAN,
            bass: 3.0,
            beat_phase: 1.0,
            beat_hit: -2.0,
        }
        .clamped();
        assert_eq!(wild.env, 0.0);
        assert_eq!(wild.bass, 1.0);
        assert!(wild.beat_phase < 1.0 && wild.beat_phase > 0.99);
        assert_eq!(wild.beat_hit, 0.0);
        assert!(!wild.is_quiet());
        // Nonsense alone is still quiet.
        let nonsense = AudioPulse {
            env: f32::INFINITY,
            bass: -1.0,
            beat_phase: f32::NAN,
            beat_hit: f32::NEG_INFINITY,
        };
        assert!(nonsense.is_quiet());
    }

    #[test]
    fn the_pump_dips_between_beats_only_while_music_plays() {
        assert_eq!(AudioPulse::QUIET.pump(), 1.0, "silence keeps every bit");
        let between = AudioPulse {
            env: 0.6,
            bass: 0.4,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        // Follows the eased bass alone: 2 * 0.4 = 0.8 of the depth.
        assert!(
            (between.pump() - (1.0 - 0.3 * 0.8)).abs() < 1e-6,
            "{}",
            between.pump()
        );
        let on_beat = AudioPulse {
            beat_hit: 1.0,
            ..between
        };
        assert_eq!(on_beat.pump(), 1.0);
        let soft = AudioPulse {
            env: 0.1,
            ..between
        };
        assert!((soft.pump() - (1.0 - 0.3 * 0.8)).abs() < 1e-6);
        let full = AudioPulse {
            bass: 0.6,
            ..between
        };
        assert!((full.pump() - 0.7).abs() < 1e-6, "{}", full.pump());
        for hit in [0.0, 0.3, 0.9] {
            let p = AudioPulse {
                beat_hit: hit,
                ..full
            };
            assert!((0.7..=1.0).contains(&p.pump()));
        }
    }

    #[test]
    fn raw_env_spikes_do_not_move_pump_or_swell_over_low_bass() {
        let low = AudioPulse {
            env: 0.1,
            bass: 0.1,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        let spike = AudioPulse { env: 0.9, ..low };
        assert_eq!(low.pump(), spike.pump());
        assert_eq!(low.swell(), spike.swell());
        // Full env over zero bass does not dip the light at all.
        let onset = AudioPulse {
            env: 1.0,
            bass: 0.0,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        assert_eq!(onset.pump(), 1.0);
        assert_eq!(onset.swell(), (1.0, 1.0));
    }

    #[test]
    fn softened_the_pump_dips_too_little_to_be_a_flash() {
        for level in [0.05, 0.4, 1.0] {
            let between = AudioPulse {
                env: level,
                bass: level,
                beat_phase: 0.5,
                beat_hit: 0.0,
            };
            let soft = between.softened();
            assert!(soft.pump() > 0.95 && soft.pump() < 1.0, "{}", soft.pump());
            assert_eq!((soft.beat_phase, soft.beat_hit), (0.5, 0.0));
        }
        assert!(AudioPulse::QUIET.softened().is_quiet());
    }

    #[test]
    fn swell_holds_still_when_quiet_and_breathes_with_music() {
        assert_eq!(AudioPulse::QUIET.swell(), (1.0, 1.0));
        let between = AudioPulse {
            env: 0.6,
            bass: 0.4,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        let (b, r) = between.swell();
        assert!((0.7..1.0).contains(&b) && (0.85..1.0).contains(&r));
        let on_beat = AudioPulse {
            beat_hit: 1.0,
            ..between
        };
        assert_eq!(on_beat.swell(), (1.0, 1.0));
    }
}
