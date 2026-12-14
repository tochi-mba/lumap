//! One breathing clock for everything that breathes with the room: the wall's Breath pacer
//! widget, the room lamp's *Paced breath* ([`super::LampEffect::BreathSync`]) and the breath
//! rumble. All of them read [`paced_breath`] at the same show time, so with a pacer on the wall
//! the petal, the lamp and the controller turn together.

/// A part of a breath.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreathStage {
    /// Breathing in.
    In,
    /// Holding, full.
    Hold,
    /// Breathing out.
    Out,
    /// Holding, empty.
    Rest,
}

impl BreathStage {
    /// What the wall says during it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::In => "Breathe in",
            Self::Hold => "Hold",
            Self::Out => "Breathe out",
            Self::Rest => "Rest",
        }
    }

    /// Whether the lungs are filling or full: the part of the breath a turn "in" starts.
    #[must_use]
    pub const fn inhaling(self) -> bool {
        matches!(self, Self::In | Self::Hold)
    }
}

/// A breathing rhythm, as the Breath pacer's `mode` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreathPace {
    /// 4 in, 4 held, 4 out, 4 resting (`box`).
    #[default]
    Box,
    /// 4 in, 7 held, 8 out (`478`).
    FourSevenEight,
    /// 5.5 in, 5.5 out (`coherent`).
    Coherent,
}

impl BreathPace {
    /// The rhythm a pacer's `mode` names; anything else is box.
    #[must_use]
    pub fn from_mode(mode: &str) -> Self {
        match mode.trim() {
            "478" => Self::FourSevenEight,
            "coherent" => Self::Coherent,
            _ => Self::Box,
        }
    }

    /// The `mode` that names it.
    #[must_use]
    pub const fn mode(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::FourSevenEight => "478",
            Self::Coherent => "coherent",
        }
    }

    /// Its stages and their seconds, in order.
    #[must_use]
    pub const fn stages(self) -> &'static [(BreathStage, f64)] {
        match self {
            Self::FourSevenEight => &[
                (BreathStage::In, 4.0),
                (BreathStage::Hold, 7.0),
                (BreathStage::Out, 8.0),
            ],
            Self::Coherent => &[(BreathStage::In, 5.5), (BreathStage::Out, 5.5)],
            Self::Box => &[
                (BreathStage::In, 4.0),
                (BreathStage::Hold, 4.0),
                (BreathStage::Out, 4.0),
                (BreathStage::Rest, 4.0),
            ],
        }
    }
}

/// Where a breath is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breath {
    /// The stage.
    pub stage: BreathStage,
    /// Seconds left in it.
    pub left: f64,
    /// How far through the stage, 0 to 1.
    pub share: f32,
    /// How full the lungs are, 0 (empty) to 1 (full), eased.
    pub size: f32,
    /// How far through the whole breath, 0 to 1.
    pub phase: f32,
    /// Seconds one whole breath takes.
    pub cycle: f64,
}

impl Breath {
    /// A light level for anything breathing along (a light bar): dim when empty, full when
    /// full, never quite dark.
    #[must_use]
    pub fn glow(&self) -> f32 {
        0.15 + 0.85 * self.size
    }
}

/// Eases `0..1` in and out.
fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// The breath `t` seconds into the rhythm `pace` (a time that is not a number reads as 0).
#[must_use]
pub fn paced_breath(pace: BreathPace, t: f64) -> Breath {
    let stages = pace.stages();
    let cycle: f64 = stages.iter().map(|(_, s)| s).sum();
    let t = if t.is_finite() { t } else { 0.0 };
    let pos = t.rem_euclid(cycle);
    let mut start = 0.0;
    for &(stage, secs) in stages {
        if pos < start + secs {
            let share = ((pos - start) / secs) as f32;
            let size = match stage {
                BreathStage::In => ease(share),
                BreathStage::Hold => 1.0,
                BreathStage::Out => 1.0 - ease(share),
                BreathStage::Rest => 0.0,
            };
            return Breath {
                stage,
                left: start + secs - pos,
                share,
                size,
                phase: (pos / cycle) as f32,
                cycle,
            };
        }
        start += secs;
    }
    // Only a rounding slip at the very end of the cycle lands here: the breath starts again.
    Breath {
        stage: BreathStage::Rest,
        left: 0.0,
        share: 1.0,
        size: 0.0,
        phase: 0.0,
        cycle,
    }
}

/// How full the room lamp's paced breath is at `t` (0 to 1) and whether it is the breath in:
/// the wall's pacer's rhythm when there is one (`pace`), else the lamp's own 5.5 s in and 5.5 s
/// out ([`super::breath_at`]).
#[must_use]
pub fn lamp_breath(pace: Option<BreathPace>, t: f64) -> (f32, bool) {
    match pace {
        Some(pace) => {
            let b = paced_breath(pace, t);
            (b.size, b.stage.inhaling())
        }
        None => super::breath_at(t),
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn box_breathing_goes_in_hold_out_rest_every_sixteen_seconds() {
        let b = paced_breath(BreathPace::Box, 2.0);
        assert_eq!(b.stage, BreathStage::In);
        assert!((b.share - 0.5).abs() < 1e-6 && (b.size - 0.5).abs() < 1e-6);
        assert!((b.left - 2.0).abs() < 1e-9 && (b.cycle - 16.0).abs() < 1e-9);
        assert_eq!(paced_breath(BreathPace::Box, 5.0).stage, BreathStage::Hold);
        let out = paced_breath(BreathPace::Box, 9.0);
        assert_eq!(out.stage, BreathStage::Out);
        assert!(out.size > 0.8 && out.size < 1.0, "{}", out.size);
        assert_eq!(paced_breath(BreathPace::Box, 13.0).stage, BreathStage::Rest);
        assert_eq!(
            paced_breath(BreathPace::Box, 18.0),
            paced_breath(BreathPace::Box, 2.0)
        );
        assert!((paced_breath(BreathPace::Box, 4.0).phase - 0.25).abs() < 1e-6);
        assert_eq!(
            paced_breath(BreathPace::Coherent, f64::NAN).stage,
            BreathStage::In
        );
    }

    #[test]
    fn the_modes_name_their_rhythms_and_anything_else_is_box() {
        for pace in [
            BreathPace::Box,
            BreathPace::FourSevenEight,
            BreathPace::Coherent,
        ] {
            assert_eq!(BreathPace::from_mode(pace.mode()), pace);
        }
        assert_eq!(BreathPace::from_mode(" 478 "), BreathPace::FourSevenEight);
        assert_eq!(BreathPace::from_mode("nonsense"), BreathPace::Box);
        let b = paced_breath(BreathPace::FourSevenEight, 10.0);
        assert_eq!(b.stage, BreathStage::Hold);
        assert!((b.left - 1.0).abs() < 1e-9 && (b.cycle - 19.0).abs() < 1e-9);
        let c = paced_breath(BreathPace::Coherent, 8.25);
        assert_eq!(c.stage, BreathStage::Out);
        assert!((c.glow() - 0.575).abs() < 1e-6);
        assert_eq!(BreathStage::Rest.words(), "Rest");
        assert_eq!(BreathStage::In.words(), "Breathe in");
        assert!(BreathStage::Hold.inhaling() && !BreathStage::Rest.inhaling());
    }

    #[test]
    fn the_lamp_breathes_with_the_pacer_when_there_is_one() {
        // Box: full and still "in" through the hold, empty and "out" through the rest.
        assert_eq!(lamp_breath(Some(BreathPace::Box), 6.0), (1.0, true));
        assert_eq!(lamp_breath(Some(BreathPace::Box), 14.0), (0.0, false));
        // 4-7-8: half full two seconds in, breathing out at 12 s.
        let (half, inhaling) = lamp_breath(Some(BreathPace::FourSevenEight), 2.0);
        assert!((half - 0.5).abs() < 1e-6 && inhaling);
        assert!(!lamp_breath(Some(BreathPace::FourSevenEight), 12.0).1);
        // Coherent and the lamp's own breath turn at the same moments.
        for t in [1.0, 4.0, 6.0, 9.0, 12.0] {
            assert_eq!(
                lamp_breath(Some(BreathPace::Coherent), t).1,
                lamp_breath(None, t).1,
                "{t}"
            );
        }
        assert_eq!(lamp_breath(None, 5.5), super::super::breath_at(5.5));
    }

    #[test]
    fn the_paced_lamp_level_follows_the_pacers_phase_in_each_mode() {
        use super::super::{
            effect_gain_moving, resolve_lamp_moving, LampEffect, LampMode, LampMotion,
            LightbarConfig,
        };
        let gain = |pace, t| {
            let motion = LampMotion { glow: 0.0, pace };
            effect_gain_moving(LampEffect::BreathSync, t, motion)
        };
        for pace in [
            BreathPace::Box,
            BreathPace::FourSevenEight,
            BreathPace::Coherent,
        ] {
            // Sampled through a whole breath, the lamp is the pacer's fullness, never dark.
            let cycle = paced_breath(pace, 0.0).cycle;
            for k in 0..40 {
                let t = cycle * f64::from(k) / 40.0;
                let want = 0.18 + 0.82 * paced_breath(pace, t).size;
                assert!((gain(Some(pace), t) - want).abs() < 1e-6, "{pace:?} {t}");
                assert!(gain(Some(pace), t) >= 0.18 - 1e-6);
            }
        }
        // Box holds full through its hold and dim through its rest; 4-7-8 holds for 7 s.
        assert!((gain(Some(BreathPace::Box), 6.0) - 1.0).abs() < 1e-6);
        assert!((gain(Some(BreathPace::Box), 14.0) - 0.18).abs() < 1e-6);
        assert!((gain(Some(BreathPace::FourSevenEight), 10.0) - 1.0).abs() < 1e-6);
        // With no pacer it keeps its own breath: dim at 0, full at 5.5 s.
        assert!((gain(None, 0.0) - 0.18).abs() < 1e-6);
        assert!((gain(None, 5.5) - 1.0).abs() < 1e-5);
        // And the resolved colour carries it.
        let cfg = LightbarConfig {
            rgb: [200, 100, 50],
            lamp_mode: LampMode::Manual,
            effect: LampEffect::BreathSync,
            ..LightbarConfig::default()
        };
        let at = |t| {
            let motion = LampMotion {
                glow: 0.0,
                pace: Some(BreathPace::Box),
            };
            resolve_lamp_moving(false, None, 0.0, 12.0, t, motion, &cfg).rgb
        };
        assert_eq!(at(6.0), [200, 100, 50]);
        assert!(at(14.0)[0] < 50, "{:?}", at(14.0));
    }
}
