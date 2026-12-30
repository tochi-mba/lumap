//! Pure decision and plain-language wording for **A quick pair of eyes**: noticing when an
//! unused second camera (such as a laptop webcam) would fix a slow phone delay or blind spot,
//! checking whether consent allows offering it, suppressing nags after *Not now* / *Got it*,
//! and summarising the measured gain afterwards.
//!
//! Never claims a measured speedup unless the second camera's delay has actually been measured
//! on this computer. Never interrupts a live show or an active scan.

/// Delay (seconds) at or above which an active camera counts as slow for live tracking.
pub const SLOW_CAMERA_SECS: f64 = 0.5;
/// Minimum wall coverage (`0.0..=1.0`) for an added camera to count as helpful.
pub const MIN_USEFUL_WALL_SHARE: f64 = 0.50;
/// Recommended minimum side offset (metres) when placing the second camera.
pub const SIDE_OFFSET_METRES: f64 = 1.0;

/// Exact line shown once per show when shadows fall in the middle of the wall.
pub const LOW_PROJECTOR_LINE: &str = "Your projector is low: people will block it. Higher or further to the side helps more than any camera.";
/// Exact line shown when a second camera would help but camera consent has not been given.
pub const ASK_CONSENT_LINE: &str = "A second camera would help. Allow one under Camera.";
/// Undoable button label when an added camera did not help.
pub const TAKE_IT_OUT_LABEL: &str = "Take it out again";
/// Dismiss button label for the low-projector advice.
pub const GOT_IT_LABEL: &str = "Got it";

/// An unused camera detected on this computer.
#[derive(Debug, Clone, PartialEq)]
pub struct UnusedCamera {
    /// Human-readable device name (e.g. `"Laptop webcam"`).
    pub name: String,
    /// Measured capture delay in seconds, if already measured on this computer.
    pub measured_delay_secs: Option<f64>,
}

/// Snapshot of the current camera setup evaluated by [`recommend_quick_eyes`].
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The flags describe independent conditions."
)]
pub struct CameraSituation {
    /// Measured delay of the active camera in seconds.
    pub active_delay_secs: f64,
    /// True if the active camera is a phone.
    pub active_is_phone: bool,
    /// Share of the wall seen by the active camera (`0.0..=1.0`).
    pub wall_seen_share: f64,
    /// True if a live feature (e.g. hand painting) is held back by delay.
    pub blocked_by_delay: bool,
    /// True if a feature is held back by a blind spot.
    pub blocked_by_blind_spot: bool,
    /// True if people's shadows fall right across the middle of the wall.
    pub shadows_in_middle: bool,
    /// True if lumap has consent to use cameras on this computer.
    pub consent_given: bool,
    /// Unused cameras available on this computer.
    pub unused_cameras: Vec<UnusedCamera>,
    /// True if the user already pressed *Not now* in this show.
    pub not_now_pressed: bool,
    /// True if the user already pressed *Got it* on the projector advice in this show.
    pub projector_got_it: bool,
    /// True during a live show (suppresses all advice).
    pub is_live_show: bool,
    /// True while a scan is running (suppresses all advice).
    pub is_scanning: bool,
}

impl Default for CameraSituation {
    fn default() -> Self {
        Self {
            active_delay_secs: 0.1,
            active_is_phone: false,
            wall_seen_share: 1.0,
            blocked_by_delay: false,
            blocked_by_blind_spot: false,
            shadows_in_middle: false,
            consent_given: true,
            unused_cameras: Vec::new(),
            not_now_pressed: false,
            projector_got_it: false,
            is_live_show: false,
            is_scanning: false,
        }
    }
}

/// Second-camera suggestion shown quietly under the active camera row.
#[derive(Debug, Clone, PartialEq)]
pub enum CameraAdvice {
    /// Camera consent is missing, so no device is offered by name.
    AskConsent {
        /// Plain line explaining how to enable a camera.
        line: &'static str,
    },
    /// Suggest trying an unused camera to cut delay or fill a blind spot.
    TryCamera {
        /// Name of the suggested camera.
        camera_name: String,
        /// Plain jargon-free line with no raw timing numbers.
        line: String,
        /// Expert hover readout containing exact measured numbers, if available.
        hover_detail: String,
        /// Accessible label for the primary button (e.g. `"Try it: Laptop webcam"`).
        try_button_label: String,
        /// Accessible label for the dismiss button (e.g. `"Not now: Laptop webcam"`).
        not_now_button_label: String,
        /// Plain placement hint derived from [`SIDE_OFFSET_METRES`].
        placement_hint: String,
        /// True only when the speedup ratio was measured on this computer.
        speedup_measured: bool,
    },
}

/// Combined output of [`recommend_quick_eyes`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuickEyesAdvice {
    /// Quiet second-camera suggestion, if applicable.
    pub camera_advice: Option<CameraAdvice>,
    /// One-time low-projector mounting tip, if applicable.
    pub projector_advice: Option<&'static str>,
}

/// Result shown after trying a second camera and measuring the room again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GainOutcome {
    /// The second camera genuinely improved speed or coverage.
    Improved {
        /// Measured summary line (e.g. `"Delay 1.6 s to 0.1 s. Sees 82 % of the wall."`).
        line: String,
    },
    /// The second camera was no quicker or covered less than half the wall.
    DidNotHelp {
        /// Honest failure line with measured wall share.
        line: String,
        /// One-click undoable removal button label.
        remove_button_label: &'static str,
    },
}

/// Evaluates `sit` and decides what (if anything) to suggest quietly on the Camera / Rig card.
#[must_use]
pub fn recommend_quick_eyes(sit: &CameraSituation) -> QuickEyesAdvice {
    if sit.is_live_show || sit.is_scanning {
        return QuickEyesAdvice::default();
    }
    let projector_advice =
        (sit.shadows_in_middle && !sit.projector_got_it).then_some(LOW_PROJECTOR_LINE);
    let camera_advice = decide_camera_advice(sit);
    QuickEyesAdvice {
        camera_advice,
        projector_advice,
    }
}

/// Summarises the measured gain after adding and scanning with a second camera.
#[must_use]
pub fn evaluate_second_camera_gain(
    before_delay_secs: f64,
    after_delay_secs: f64,
    seen_share: f64,
    touch_note: Option<&str>,
) -> GainOutcome {
    let before = finite_non_neg(before_delay_secs);
    let after = finite_non_neg(after_delay_secs);
    let share = if seen_share.is_finite() {
        seen_share.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (share * 100.0).round() as u32;
    if share < MIN_USEFUL_WALL_SHARE || after >= before {
        return GainOutcome::DidNotHelp {
            line: format!("It did not help here: it sees {pct} % of the wall"),
            remove_button_label: TAKE_IT_OUT_LABEL,
        };
    }
    let suffix = touch_note
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(String::new, |s| format!(" {s}"));
    GainOutcome::Improved {
        line: format!("Delay {before:.1} s to {after:.1} s. Sees {pct} % of the wall.{suffix}"),
    }
}

fn decide_camera_advice(sit: &CameraSituation) -> Option<CameraAdvice> {
    if sit.not_now_pressed {
        return None;
    }
    let held_back = sit.blocked_by_delay || sit.blocked_by_blind_spot;
    if !held_back {
        return None;
    }
    let active_delay = finite_non_neg(sit.active_delay_secs);
    let active_is_slow = active_delay >= SLOW_CAMERA_SECS;
    if !active_is_slow && !sit.blocked_by_blind_spot {
        return None;
    }
    if !sit.consent_given {
        return Some(CameraAdvice::AskConsent {
            line: ASK_CONSENT_LINE,
        });
    }
    let candidate = pick_best_unused(&sit.unused_cameras, active_delay, sit.blocked_by_blind_spot)?;
    let name = candidate.name.trim();
    let other_word = if sit.active_is_phone {
        "the phone"
    } else {
        "your current camera"
    };
    let (line, hover_detail, speedup_measured) = match candidate.measured_delay_secs {
        Some(d) if d.is_finite() && d > 1e-4 && d < active_delay => {
            let ratio = (active_delay / d).round().max(2.0) as u32;
            (
                format!(
                    "The {name} is about {ratio} times quicker than {other_word}. Point it at the wall and lumap follows hands with it."
                ),
                format!("Measured delay: {active_delay:.1} s vs {d:.2} s ({ratio}x quicker)."),
                true,
            )
        }
        Some(d) if d.is_finite() && sit.blocked_by_blind_spot => (
            format!(
                "The {name} can cover the blind spot. Point it at the wall and lumap follows hands with it."
            ),
            format!("Current delay: {active_delay:.1} s; {name}: {d:.2} s."),
            false,
        ),
        Some(_) => return None,
        None => (
            format!(
                "The {name} is usually much quicker than {other_word}. Point it at the wall and lumap follows hands with it."
            ),
            format!("Current delay: {active_delay:.1} s; {name} delay not measured yet."),
            false,
        ),
    };
    Some(CameraAdvice::TryCamera {
        camera_name: name.to_string(),
        line,
        hover_detail,
        try_button_label: format!("Try it: {name}"),
        not_now_button_label: format!("Not now: {name}"),
        placement_hint: format!("Place it at least {SIDE_OFFSET_METRES:.0} m to the side."),
        speedup_measured,
    })
}

fn pick_best_unused(
    cameras: &[UnusedCamera],
    active_delay: f64,
    needs_coverage: bool,
) -> Option<&UnusedCamera> {
    let valid: Vec<&UnusedCamera> = cameras
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .collect();
    // Prefer a camera with the lowest measured delay that actually beats the current one.
    let measured_best = valid
        .iter()
        .copied()
        .filter(|c| matches!(c.measured_delay_secs, Some(d) if d.is_finite() && d > 0.0))
        .min_by(|a, b| {
            a.measured_delay_secs
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.measured_delay_secs.unwrap_or(f64::INFINITY))
        });
    if let Some(best) = measured_best {
        let d = best.measured_delay_secs.unwrap_or(f64::INFINITY);
        if d < active_delay || needs_coverage {
            return Some(best);
        }
        return None;
    }
    valid.into_iter().find(|c| c.measured_delay_secs.is_none())
}

fn finite_non_neg(v: f64) -> f64 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn phone_and_webcam(measured_delay: Option<f64>) -> CameraSituation {
        CameraSituation {
            active_delay_secs: 1.6,
            active_is_phone: true,
            wall_seen_share: 0.78,
            blocked_by_delay: true,
            unused_cameras: vec![UnusedCamera {
                name: "Laptop webcam".into(),
                measured_delay_secs: measured_delay,
            }],
            ..CameraSituation::default()
        }
    }

    #[test]
    fn slow_phone_with_unused_webcam_gives_honest_unmeasured_or_measured_line() {
        let unmeasured = recommend_quick_eyes(&phone_and_webcam(None));
        let Some(CameraAdvice::TryCamera {
            line,
            try_button_label,
            not_now_button_label,
            speedup_measured,
            ..
        }) = unmeasured.camera_advice
        else {
            panic!("expected TryCamera advice");
        };
        assert!(line.contains("usually much quicker"));
        assert!(!speedup_measured);
        assert_eq!(try_button_label, "Try it: Laptop webcam");
        assert_eq!(not_now_button_label, "Not now: Laptop webcam");

        let measured = recommend_quick_eyes(&phone_and_webcam(Some(0.16)));
        let Some(CameraAdvice::TryCamera {
            line,
            speedup_measured,
            ..
        }) = measured.camera_advice
        else {
            panic!("expected measured TryCamera advice");
        };
        assert!(line.contains("about 10 times quicker"));
        assert!(speedup_measured);
    }

    #[test]
    fn stays_quiet_without_unused_camera_when_quick_or_after_not_now() {
        let mut no_cam = phone_and_webcam(None);
        no_cam.unused_cameras.clear();
        assert!(recommend_quick_eyes(&no_cam).camera_advice.is_none());

        let mut quick = phone_and_webcam(Some(0.08));
        quick.active_delay_secs = 0.1;
        assert!(recommend_quick_eyes(&quick).camera_advice.is_none());

        let mut dismissed = phone_and_webcam(None);
        dismissed.not_now_pressed = true;
        assert!(recommend_quick_eyes(&dismissed).camera_advice.is_none());

        let mut live = phone_and_webcam(None);
        live.is_live_show = true;
        assert!(recommend_quick_eyes(&live).camera_advice.is_none());
    }

    #[test]
    fn asks_for_consent_and_shows_low_projector_advice_once() {
        let mut sit = phone_and_webcam(None);
        sit.consent_given = false;
        sit.shadows_in_middle = true;
        let advice = recommend_quick_eyes(&sit);
        assert_eq!(
            advice.camera_advice,
            Some(CameraAdvice::AskConsent {
                line: ASK_CONSENT_LINE
            })
        );
        assert_eq!(advice.projector_advice, Some(LOW_PROJECTOR_LINE));

        sit.projector_got_it = true;
        assert!(recommend_quick_eyes(&sit).projector_advice.is_none());
    }

    #[test]
    fn evaluates_measured_gain_and_failure_honestly() {
        let ok =
            evaluate_second_camera_gain(1.6, 0.1, 0.82, Some("Touch works on the right half."));
        assert_eq!(
            ok,
            GainOutcome::Improved {
                line: "Delay 1.6 s to 0.1 s. Sees 82 % of the wall. Touch works on the right half."
                    .into()
            }
        );

        let poor_cover = evaluate_second_camera_gain(1.6, 0.1, 0.30, None);
        assert_eq!(
            poor_cover,
            GainOutcome::DidNotHelp {
                line: "It did not help here: it sees 30 % of the wall".into(),
                remove_button_label: TAKE_IT_OUT_LABEL,
            }
        );

        let no_speedup = evaluate_second_camera_gain(0.4, 0.5, 0.90, None);
        assert!(matches!(no_speedup, GainOutcome::DidNotHelp { .. }));
    }

    #[test]
    fn refuses_slower_camera_when_only_delay_blocked() {
        let sit = phone_and_webcam(Some(2.2));
        assert!(recommend_quick_eyes(&sit).camera_advice.is_none());
    }
}
