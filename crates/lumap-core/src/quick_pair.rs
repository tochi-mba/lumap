//! Pure recommendation helpers for "A quick pair of eyes": noticing when a slow camera or a
//! blind spot is holding back live interaction while an unused camera sits on the computer, and
//! summarizing the measured gain after adding it.
//!
//! No I/O, no UI, no clocks. All thresholds and plain-English wording live here so the Rig
//! Camera card and unit tests share one source of truth.

/// Main-camera delay (ms) at or above which live hand tracking and games feel sluggish.
pub const SLOW_DELAY_MS: u64 = 400;
/// Wall coverage below which a main camera counts as having a meaningful blind spot.
pub const BLIND_SPOT_COVERAGE: f64 = 0.85;
/// Wall coverage below which an added second camera did not help enough.
pub const MIN_HELPFUL_COVERAGE: f64 = 0.50;
/// Share of the middle of the frame in unreached shadow that suggests a low projector.
pub const CENTER_SHADOW_THRESHOLD: f64 = 0.15;
/// Factor by which a measured second camera must beat the main camera to say "about ten times
/// quicker" honestly.
pub const TEN_X_FACTOR: u64 = 8;

/// Sentence shown when no allowed unused camera is available yet, only unapproved ones.
pub const ALLOW_SECOND_CAMERA: &str = "A second camera would help. Allow one under Camera.";
/// Sentence shown once per show when shadows fall across the middle of the wall.
pub const LOW_PROJECTOR_ADVICE: &str =
    "Your projector is low: people will block it. Higher or further to the side helps more than any camera.";

/// One unused camera attached to this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnusedCamera {
    /// Human-readable device name.
    pub name: String,
    /// Measured delay in milliseconds, when already measured on this computer.
    pub delay_ms: Option<u64>,
    /// True when lumap is allowed to open this camera.
    pub allowed: bool,
}

/// Inputs describing whether a second camera recommendation should appear.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)] // Independent observations used to offer a rig change.
pub struct QuickPairInput<'a> {
    /// Measured delay of the active main camera, if known.
    pub main_delay_ms: Option<u64>,
    /// Measured wall coverage of the main camera (`0..=1`), if scanned.
    pub main_coverage: Option<f64>,
    /// True when a feature (hand painting, zones, games, or blind spots) is held back.
    pub held_back: bool,
    /// Cameras present on this computer that are not yet assigned to the show.
    pub unused_cameras: &'a [UnusedCamera],
    /// True when the user pressed *Not now* for this show.
    pub dismissed: bool,
    /// True while a show is live.
    pub is_live: bool,
    /// True while a scan or pattern is running.
    pub is_scanning: bool,
}

/// Recommendation rendered quietly on the Rig Camera card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPairSuggestion {
    /// Nothing to suggest right now.
    None,
    /// Suggest adding and aiming an unused camera already on this computer.
    TrySecondCamera {
        /// Name of the unused camera.
        name: String,
        /// Plain-English line with no numbers for a beginner.
        sentence: String,
        /// Measured numbers shown on hover.
        hover: String,
        /// Accessible label for the *Try it* button.
        try_label: String,
        /// Accessible label for the *Not now* button.
        not_now_label: String,
    },
    /// A camera exists, but lumap does not have consent to use it yet.
    AllowOne {
        /// Plain-English prompt to allow a camera first.
        sentence: String,
    },
}

/// Decides what (if anything) to suggest under the main camera on the Rig Camera card.
#[must_use]
pub fn suggest_second_camera(input: &QuickPairInput<'_>) -> QuickPairSuggestion {
    if input.dismissed || input.is_live || input.is_scanning || !input.held_back {
        return QuickPairSuggestion::None;
    }
    let slow = input.main_delay_ms.is_some_and(|ms| ms >= SLOW_DELAY_MS);
    let blind = input
        .main_coverage
        .is_some_and(|c| c.is_finite() && c < BLIND_SPOT_COVERAGE);
    if !slow && !blind {
        return QuickPairSuggestion::None;
    }
    let mut saw_disallowed = false;
    for cam in input.unused_cameras {
        if !cam.allowed {
            saw_disallowed = true;
            continue;
        }
        // If the unused camera is already measured and not quicker than a slow main camera, skip.
        if slow && !blind {
            if let (Some(main_ms), Some(cam_ms)) = (input.main_delay_ms, cam.delay_ms) {
                if cam_ms >= main_ms {
                    continue;
                }
            }
        }
        let ten_x = matches!(
            (input.main_delay_ms, cam.delay_ms),
            (Some(main_ms), Some(cam_ms)) if cam_ms > 0 && main_ms >= cam_ms.saturating_mul(TEN_X_FACTOR)
        );
        let sentence = if ten_x {
            format!(
                "{} is about ten times quicker than your main camera. Point it at the wall and lumap follows hands with it.",
                cam.name
            )
        } else {
            format!(
                "{} is usually much quicker. Point it at the wall and lumap follows hands with it.",
                cam.name
            )
        };
        let hover = format_hover(
            &cam.name,
            input.main_delay_ms,
            cam.delay_ms,
            input.main_coverage,
        );
        return QuickPairSuggestion::TrySecondCamera {
            try_label: format!("Try it: {}", cam.name),
            not_now_label: format!("Not now: {}", cam.name),
            name: cam.name.clone(),
            sentence,
            hover,
        };
    }
    if saw_disallowed {
        return QuickPairSuggestion::AllowOne {
            sentence: ALLOW_SECOND_CAMERA.to_string(),
        };
    }
    QuickPairSuggestion::None
}

fn format_hover(
    name: &str,
    main_ms: Option<u64>,
    cam_ms: Option<u64>,
    main_coverage: Option<f64>,
) -> String {
    let mut parts = Vec::new();
    match (main_ms, cam_ms) {
        (Some(before), Some(after)) => {
            parts.push(format!(
                "Delay {:.1} s to {:.1} s with {name}.",
                before as f64 / 1000.0,
                after as f64 / 1000.0
            ));
        }
        (Some(before), None) => {
            parts.push(format!(
                "Current delay {:.1} s. {name}'s delay is not measured yet.",
                before as f64 / 1000.0
            ));
        }
        _ => {}
    }
    if let Some(cov) = main_coverage.filter(|c| c.is_finite()) {
        parts.push(format!(
            "Current wall coverage is {:.0}%.",
            (cov.clamp(0.0, 1.0) * 100.0).round()
        ));
    }
    if parts.is_empty() {
        format!("Adds {name} as a second camera aimed at the wall.")
    } else {
        parts.join(" ")
    }
}

/// Summarizes the measured gain (or failure) after adding and checking a second camera.
/// Returns `(message, helped)`.
#[must_use]
pub fn gain_summary(
    before_ms: Option<u64>,
    after_ms: Option<u64>,
    coverage: Option<f64>,
) -> (String, bool) {
    if let Some(cov) = coverage.filter(|c| c.is_finite()) {
        let pct = (cov.clamp(0.0, 1.0) * 100.0).round() as u32;
        if cov < MIN_HELPFUL_COVERAGE {
            return (
                format!("It did not help here: it sees {pct}% of the wall."),
                false,
            );
        }
    }
    if let (Some(before), Some(after)) = (before_ms, after_ms) {
        if after >= before {
            return (
                format!(
                    "It did not help here: delay stayed at {:.1} s.",
                    after as f64 / 1000.0
                ),
                false,
            );
        }
    }
    let mut parts = Vec::new();
    if let (Some(before), Some(after)) = (before_ms, after_ms) {
        parts.push(format!(
            "Delay {:.1} s to {:.1} s.",
            before as f64 / 1000.0,
            after as f64 / 1000.0
        ));
    }
    if let Some(cov) = coverage.filter(|c| c.is_finite()) {
        let pct = (cov.clamp(0.0, 1.0) * 100.0).round() as u32;
        parts.push(format!("Sees {pct}% of the wall."));
    }
    if parts.is_empty() {
        ("Measured the new camera.".to_string(), true)
    } else {
        (parts.join(" "), true)
    }
}

/// Returns once-per-show advice when unreached shadows fall across the middle of the wall.
#[must_use]
pub fn low_projector_advice(
    center_shadow_share: f64,
    dismissed: bool,
    is_live: bool,
    is_scanning: bool,
) -> Option<&'static str> {
    if dismissed
        || is_live
        || is_scanning
        || !center_shadow_share.is_finite()
        || center_shadow_share < CENTER_SHADOW_THRESHOLD
    {
        return None;
    }
    Some(LOW_PROJECTOR_ADVICE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn webcam(delay_ms: Option<u64>, allowed: bool) -> UnusedCamera {
        UnusedCamera {
            name: "Laptop webcam".into(),
            delay_ms,
            allowed,
        }
    }

    #[test]
    fn slow_phone_with_unmeasured_webcam_and_hands_suggests_once_without_numbers() {
        let cams = [webcam(None, true)];
        let res = suggest_second_camera(&QuickPairInput {
            main_delay_ms: Some(1600),
            main_coverage: Some(0.9),
            held_back: true,
            unused_cameras: &cams,
            dismissed: false,
            is_live: false,
            is_scanning: false,
        });
        match res {
            QuickPairSuggestion::TrySecondCamera {
                name,
                sentence,
                hover,
                try_label,
                not_now_label,
            } => {
                assert_eq!(name, "Laptop webcam");
                assert!(sentence.contains("is usually much quicker"), "{sentence}");
                assert!(
                    !sentence.chars().any(|c| c.is_ascii_digit()),
                    "beginner sentence must have no numbers: {sentence}"
                );
                assert!(hover.contains("1.6 s"), "{hover}");
                assert_eq!(try_label, "Try it: Laptop webcam");
                assert_eq!(not_now_label, "Not now: Laptop webcam");
            }
            other => panic!("expected TrySecondCamera, got {other:?}"),
        }
    }

    #[test]
    fn measured_ten_x_webcam_says_about_ten_times_quicker() {
        let cams = [webcam(Some(100), true)];
        let res = suggest_second_camera(&QuickPairInput {
            main_delay_ms: Some(1600),
            main_coverage: None,
            held_back: true,
            unused_cameras: &cams,
            dismissed: false,
            is_live: false,
            is_scanning: false,
        });
        match res {
            QuickPairSuggestion::TrySecondCamera {
                sentence, hover, ..
            } => {
                assert!(sentence.contains("about ten times quicker"), "{sentence}");
                assert!(
                    hover.contains("Delay 1.6 s to 0.1 s with Laptop webcam."),
                    "{hover}"
                );
            }
            other => panic!("expected TrySecondCamera, got {other:?}"),
        }
    }

    #[test]
    fn stays_silent_without_unused_camera_when_fast_dismissed_live_or_scanning() {
        let cams = [webcam(Some(100), true)];
        // No unused camera
        assert_eq!(
            suggest_second_camera(&QuickPairInput {
                main_delay_ms: Some(1600),
                main_coverage: Some(0.6),
                held_back: true,
                unused_cameras: &[],
                dismissed: false,
                is_live: false,
                is_scanning: false,
            }),
            QuickPairSuggestion::None
        );
        // Main camera already quick and good coverage
        assert_eq!(
            suggest_second_camera(&QuickPairInput {
                main_delay_ms: Some(100),
                main_coverage: Some(0.95),
                held_back: true,
                unused_cameras: &cams,
                dismissed: false,
                is_live: false,
                is_scanning: false,
            }),
            QuickPairSuggestion::None
        );
        // Not now pressed
        assert_eq!(
            suggest_second_camera(&QuickPairInput {
                main_delay_ms: Some(1600),
                main_coverage: None,
                held_back: true,
                unused_cameras: &cams,
                dismissed: true,
                is_live: false,
                is_scanning: false,
            }),
            QuickPairSuggestion::None
        );
        // Live or scanning
        assert_eq!(
            suggest_second_camera(&QuickPairInput {
                main_delay_ms: Some(1600),
                main_coverage: None,
                held_back: true,
                unused_cameras: &cams,
                dismissed: false,
                is_live: true,
                is_scanning: false,
            }),
            QuickPairSuggestion::None
        );
        assert_eq!(
            suggest_second_camera(&QuickPairInput {
                main_delay_ms: Some(1600),
                main_coverage: None,
                held_back: true,
                unused_cameras: &cams,
                dismissed: false,
                is_live: false,
                is_scanning: true,
            }),
            QuickPairSuggestion::None
        );
    }

    #[test]
    fn disallowed_camera_prompts_to_allow_instead_of_offering_it() {
        let cams = [webcam(None, false)];
        assert_eq!(
            suggest_second_camera(&QuickPairInput {
                main_delay_ms: Some(1600),
                main_coverage: None,
                held_back: true,
                unused_cameras: &cams,
                dismissed: false,
                is_live: false,
                is_scanning: false,
            }),
            QuickPairSuggestion::AllowOne {
                sentence: ALLOW_SECOND_CAMERA.into(),
            }
        );
    }

    #[test]
    fn gain_summary_reports_both_improvement_and_failure() {
        assert_eq!(
            gain_summary(Some(1600), Some(100), Some(0.82)),
            ("Delay 1.6 s to 0.1 s. Sees 82% of the wall.".into(), true)
        );
        assert_eq!(
            gain_summary(Some(1600), Some(100), Some(0.30)),
            (
                "It did not help here: it sees 30% of the wall.".into(),
                false
            )
        );
        assert_eq!(
            gain_summary(Some(1200), Some(1300), Some(0.85)),
            ("It did not help here: delay stayed at 1.3 s.".into(), false)
        );
    }

    #[test]
    fn low_projector_advice_respects_threshold_got_it_live_and_scanning() {
        assert_eq!(
            low_projector_advice(0.25, false, false, false),
            Some(LOW_PROJECTOR_ADVICE)
        );
        assert_eq!(low_projector_advice(0.05, false, false, false), None);
        assert_eq!(low_projector_advice(0.25, true, false, false), None);
        assert_eq!(low_projector_advice(0.25, false, true, false), None);
        assert_eq!(low_projector_advice(0.25, false, false, true), None);
    }
}
