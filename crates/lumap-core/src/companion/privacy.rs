//! The companion studio's two simplifications over its raw settings: three privacy tiers (what
//! the companion may hear and see) and one strictness slider for its legibility thresholds.
//!
//! Both are views over [`CompanionConfig`]: a tier or a strictness sets the real fields, and the
//! fields say which tier (if any) they amount to, so nothing new is saved in the project.

use super::{CompanionConfig, CompanionViewMode, FollowCameraMode};

/// How much of the room the companion may hear and see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyTier {
    /// Nothing leaves the room but what is typed: no microphone, no camera, no wall view.
    Private,
    /// The microphone only while push-to-talk is held; the AI sees the simulated wall, never
    /// the camera.
    AskFirst,
    /// The microphone listens for the wake word and the AI may look through the camera.
    Open,
}

impl PrivacyTier {
    /// Every tier, most private first.
    pub const ALL: [Self; 3] = [Self::Private, Self::AskFirst, Self::Open];

    /// Short label for the tier picker.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Private => "Private",
            Self::AskFirst => "Push to talk",
            Self::Open => "Open room",
        }
    }

    /// One sentence on what the tier lets the companion do.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Private => {
                "No microphone, no camera and no wall view: the AI only gets what you type."
            }
            Self::AskFirst => {
                "Listens only while you hold Talk; the AI sees the simulated wall, never the camera."
            }
            Self::Open => {
                "Listens for the wake word and lets the AI look through the room camera."
            }
        }
    }

    /// Sets the microphone, camera and vision fields of `cfg` to this tier.
    pub fn apply(self, cfg: &mut CompanionConfig) {
        match self {
            Self::Private => {
                cfg.mic.enabled = false;
                cfg.allow_camera_view = false;
                cfg.vision.enabled = false;
                cfg.follow_camera = FollowCameraMode::Off;
            }
            Self::AskFirst => {
                cfg.mic.enabled = true;
                cfg.mic.push_to_talk = true;
                cfg.allow_camera_view = false;
                cfg.vision.enabled = true;
                if cfg.vision.mode == CompanionViewMode::LiveCamera {
                    cfg.vision.mode = CompanionViewMode::SimulatedWall;
                }
            }
            Self::Open => {
                cfg.mic.enabled = true;
                cfg.mic.push_to_talk = false;
                cfg.allow_camera_view = true;
                cfg.vision.enabled = true;
            }
        }
    }

    /// The tier `cfg` amounts to, or `None` when its settings were mixed by hand ("Custom").
    #[must_use]
    pub fn of(cfg: &CompanionConfig) -> Option<Self> {
        let mic = cfg.mic.enabled;
        let cam = cfg.allow_camera_view;
        let sees = cfg.vision.enabled;
        if !mic && !cam && !sees && cfg.follow_camera == FollowCameraMode::Off {
            Some(Self::Private)
        } else if mic
            && cfg.mic.push_to_talk
            && !cam
            && sees
            && cfg.vision.mode != CompanionViewMode::LiveCamera
        {
            Some(Self::AskFirst)
        } else if mic && !cfg.mic.push_to_talk && cam && sees {
            Some(Self::Open)
        } else {
            None
        }
    }
}

/// Blur allowed at the most relaxed strictness, in projector pixels.
const RELAXED_BLUR: f32 = 24.0;
/// Blur allowed at the strictest.
const STRICT_BLUR: f32 = 6.0;
/// Light needed at the most relaxed strictness (`0..=1`).
const RELAXED_LIGHT: f32 = 0.15;
/// Light needed at the strictest.
const STRICT_LIGHT: f32 = 0.6;

/// The blur limit (px) and the light floor (`0..=1`) of strictness `s` (`0` relaxed, `1`
/// strict): the Simple mode's one slider in place of the two Studio ones.
#[must_use]
pub fn strictness_thresholds(s: f32) -> (f32, f32) {
    let s = if s.is_finite() {
        s.clamp(0.0, 1.0)
    } else {
        0.5
    };
    (
        RELAXED_BLUR + (STRICT_BLUR - RELAXED_BLUR) * s,
        RELAXED_LIGHT + (STRICT_LIGHT - RELAXED_LIGHT) * s,
    )
}

/// The strictness that `max_blur_px` and `min_light` amount to: the mean of where each sits
/// between relaxed and strict, so a Simple slider opened over Studio values starts near them.
#[must_use]
pub fn strictness_of(max_blur_px: f32, min_light: f32) -> f32 {
    let along = |v: f32, lo: f32, hi: f32, fallback: f32| {
        if v.is_finite() {
            ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            fallback
        }
    };
    let blur = along(max_blur_px, RELAXED_BLUR, STRICT_BLUR, 0.5);
    let light = along(min_light, RELAXED_LIGHT, STRICT_LIGHT, 0.5);
    (blur + light) * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tier_applies_and_is_recognised_and_mixed_settings_are_custom() {
        for tier in PrivacyTier::ALL {
            let mut cfg = CompanionConfig::default();
            tier.apply(&mut cfg);
            assert_eq!(PrivacyTier::of(&cfg), Some(tier), "{tier:?}");
            assert!(!tier.label().is_empty() && tier.says().is_ascii());
        }
        // Push to talk never keeps a camera view mode.
        let mut cfg = CompanionConfig::default();
        cfg.vision.mode = CompanionViewMode::LiveCamera;
        PrivacyTier::AskFirst.apply(&mut cfg);
        assert_eq!(cfg.vision.mode, CompanionViewMode::SimulatedWall);
        assert!(!cfg.allow_camera_view && cfg.mic.push_to_talk);
        // Private turns camera following off as well.
        cfg.follow_camera = FollowCameraMode::BesideUser;
        PrivacyTier::Private.apply(&mut cfg);
        assert_eq!(cfg.follow_camera, FollowCameraMode::Off);
        // The default: mic off, camera off, but the AI sees the wall: none of the three.
        assert_eq!(PrivacyTier::of(&CompanionConfig::default()), None);
        // Open with push to talk on is custom too.
        let mut open = CompanionConfig::default();
        PrivacyTier::Open.apply(&mut open);
        open.mic.push_to_talk = true;
        assert_eq!(PrivacyTier::of(&open), None);
    }

    #[test]
    fn strictness_spans_relaxed_to_strict_and_reads_back() {
        let (b0, l0) = strictness_thresholds(0.0);
        let (b1, l1) = strictness_thresholds(1.0);
        assert!((b0 - 24.0).abs() < 1e-4 && (l0 - 0.15).abs() < 1e-4);
        assert!((b1 - 6.0).abs() < 1e-4 && (l1 - 0.6).abs() < 1e-4);
        let (bm, lm) = strictness_thresholds(f32::NAN);
        assert!((bm - 15.0).abs() < 1e-3 && (lm - 0.375).abs() < 1e-3);
        assert_eq!(strictness_thresholds(5.0), strictness_thresholds(1.0));
        for s in [0.0_f32, 0.25, 0.5, 0.8, 1.0] {
            let (b, l) = strictness_thresholds(s);
            assert!((strictness_of(b, l) - s).abs() < 1e-4, "{s}");
        }
        // Out of range values clamp; nonsense sits in the middle.
        assert!((strictness_of(100.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((strictness_of(f32::NAN, f32::INFINITY) - 0.5).abs() < 1e-6);
    }
}
