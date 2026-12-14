//! The room lamp's two living-room effects, frame by frame: the music glow
//! ([`LampEffect::AudioPulse`]) follows the beat bus through a smoothing that lets nothing
//! faster than 3 Hz through, and the paced breath ([`LampEffect::BreathSync`]) can nudge the
//! controller as each breath turns.

use super::Editor;
use lumap_core::haptics::{breath_at, follow_audio_glow, LampEffect, RumblePulse};

/// The longest step between two frames the glow counts: a stall does not make it jump.
const LONGEST_FRAME_S: f64 = 0.25;

/// What the lamp remembers between frames.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LampGlow {
    /// The music glow now, `0..=1`.
    pub glow: f32,
    /// The show time of the last frame.
    at: Option<f64>,
    /// Whether the last frame was a breath in, while the breath is felt.
    inhaling: Option<bool>,
}

impl LampGlow {
    /// One frame on at `time_s`, hearing `heard` (`0..=1`): the glow now.
    pub fn follow(&mut self, heard: f32, time_s: f64) -> f32 {
        let dt = match self.at {
            Some(at) if time_s.is_finite() => (time_s - at).clamp(0.0, LONGEST_FRAME_S),
            _ => 0.0,
        };
        if time_s.is_finite() {
            self.at = Some(time_s);
        }
        self.glow = follow_audio_glow(self.glow, heard, dt);
        self.glow
    }

    /// The nudge for a breath that turned since the last frame at `time_s`: breathing in or
    /// out. Nothing on the first frame felt, or while the breath goes on.
    pub fn breath_turn(&mut self, time_s: f64) -> Option<RumblePulse> {
        let (_, inhaling) = breath_at(time_s);
        match self.inhaling.replace(inhaling) {
            Some(before) if before != inhaling => Some(if inhaling {
                RumblePulse::BREATH_IN
            } else {
                RumblePulse::BREATH_OUT
            }),
            _ => None,
        }
    }

    /// Stops feeling the breath: the next turn felt is the one after it starts again.
    pub fn rest_breath(&mut self) {
        self.inhaling = None;
    }
}

impl Editor {
    /// The music glow this frame, from what the beat bus hears (half how loud it is now, half
    /// the body of the last bar).
    pub(super) fn lamp_glow(&mut self, time_s: f64) -> f32 {
        let p = self.sources.audio_pulse().clamped();
        self.game.glow.follow(0.5 * (p.env + p.bass), time_s)
    }

    /// Nudges the controller as a paced breath turns, while the lamp breathes for the ambient
    /// scene (`owner` is who has the lamp this frame) and the breath rumble is on.
    pub(super) fn breathe_with_lamp(&mut self, time_s: f64, owner: &str) {
        let lamp = &self.project.game.lightbar;
        if !(lamp.breath_rumble && lamp.effect == LampEffect::BreathSync && owner == "Ambient") {
            self.game.glow.rest_breath();
            return;
        }
        if let Some(pulse) = self.game.glow.breath_turn(time_s) {
            self.trigger_rumble(pulse);
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::haptics::BREATH_PERIOD_S;

    #[test]
    fn the_glow_counts_real_frames_only() {
        let mut g = LampGlow::default();
        // The first frame has no step to count: nothing moves.
        assert_eq!(g.follow(1.0, 10.0), 0.0);
        let one = g.follow(1.0, 10.0 + 1.0 / 60.0);
        assert!(one > 0.2 && one < 0.3, "{one}");
        // Time going back (a show started again) and a stall count as no step and a short one.
        assert_eq!(g.follow(1.0, 2.0), one);
        let after_stall = g.follow(0.0, 1_000.0);
        assert!(after_stall < one && after_stall > 0.0, "{after_stall}");
        // A time that is not a number moves nothing and is not kept.
        assert_eq!(g.follow(1.0, f64::NAN), after_stall);
    }

    #[test]
    fn each_turn_of_the_breath_is_felt_once() {
        let mut g = LampGlow::default();
        assert_eq!(g.breath_turn(0.1), None, "the first frame is not a turn");
        assert_eq!(g.breath_turn(1.0), None);
        assert_eq!(
            g.breath_turn(BREATH_PERIOD_S / 2.0 + 0.1),
            Some(RumblePulse::BREATH_OUT)
        );
        assert_eq!(g.breath_turn(BREATH_PERIOD_S / 2.0 + 0.2), None);
        assert_eq!(
            g.breath_turn(BREATH_PERIOD_S + 0.1),
            Some(RumblePulse::BREATH_IN)
        );
        g.rest_breath();
        assert_eq!(g.breath_turn(BREATH_PERIOD_S * 1.5 + 0.1), None);
    }

    #[test]
    fn the_breath_rumbles_only_when_asked_and_the_ambient_lamp_breathes() {
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        e.project.game.vibration = true;
        e.project.game.lightbar.effect = LampEffect::BreathSync;
        e.breathe_with_lamp(0.1, "Ambient");
        e.breathe_with_lamp(5.6, "Ambient");
        assert_eq!(e.game.pending_rumble, None, "the breath rumble is off");

        e.project.game.lightbar.breath_rumble = true;
        e.breathe_with_lamp(0.1, "Show Cue");
        e.breathe_with_lamp(5.6, "Show Cue");
        assert_eq!(e.game.pending_rumble, None, "a show has the lamp");

        e.breathe_with_lamp(0.1, "Ambient");
        e.breathe_with_lamp(5.6, "Ambient");
        assert!(e.game.pending_rumble.is_some(), "the breath turned to out");
    }
}
