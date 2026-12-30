//! Unified scan verdict, shared thresholds, preflight warnings, and measured scan-time promises.
//!
//! Gives both the editor's finished-scan card and the companion assistant one exact set of
//! thresholds so neither disagrees about whether a scan is **Good**, **Usable**, or **Scan again**.
//! All plain-English copy avoids jargon and em dashes.

/// Minimum decoded share of the lit wall for a **Good** verdict.
pub const GOOD_DECODED_SHARE: f64 = 0.65;
/// Minimum decoded share required for **Usable** (matches the assistant's 15 % floor).
pub const USABLE_DECODED_SHARE: f64 = 0.15;
/// Maximum lens residual (`rms_after`, px) for a **Good** verdict.
pub const GOOD_RMS_PX: f64 = 0.75;
/// Maximum lens residual (`rms_after`, px) for a **Usable** verdict.
pub const USABLE_RMS_PX: f64 = 2.0;
/// Minimum white-minus-black stripe contrast (0..255) for a **Good** verdict.
pub const GOOD_CONTRAST: f64 = 35.0;
/// Smallest camera pixel span across the lit wall before preflight warns that scans are coarse.
pub const MIN_WALL_PIXELS_SIDE: u32 = 320;
/// Measured camera lag (seconds) at or above which the time promise notes a slow camera.
pub const SLOW_CAMERA_LAG_S: f64 = 1.5;
/// Most suspect pairs allowed for a **Good** verdict.
pub const MAX_SUSPECT_PAIRS_GOOD: usize = 0;
/// Most suspect pairs allowed before forcing **Scan again**.
pub const MAX_SUSPECT_PAIRS_USABLE: usize = 2;

/// Verdict message when the closing check detects camera movement mid-scan.
pub const CAMERA_MOVED_MSG: &str =
    "Scan again. The camera moved during the scan. Stand it on something firm.";
/// Verdict message when the camera sees the wall too small or too soft for fine stripes.
pub const TOO_FAR_OR_SOFT_MSG: &str =
    "Scan again. The camera is too far or too soft to see the fine stripes. Move it closer, or use it sideways so the wall fills the picture.";
/// Preflight warning when the camera sees very few pixels across the lit wall.
pub const SMALL_WALL_PREFLIGHT_MSG: &str =
    "This camera sees the wall very small. The scan will be coarse. Move it closer or turn the phone sideways.";
/// Extra note added to time promises on slow cameras (such as Wi-Fi phone streams).
pub const SLOW_CAMERA_NOTE: &str = "longer than usual: this camera is slow";

/// Overall quality verdict for a finished scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VerdictKind {
    /// Clean, trustworthy scan ready for Design.
    Good,
    /// Workable scan with one noted caveat; offers both Design and Scan again.
    Usable,
    /// Too weak or inconsistent to trust; highlights Scan again as the primary action.
    ScanAgain,
}

impl VerdictKind {
    /// Plain-English verdict word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Usable => "Usable",
            Self::ScanAgain => "Scan again",
        }
    }

    /// Distinct non-colour shape name so status never relies on colour alone.
    #[must_use]
    pub const fn shape_hint(self) -> &'static str {
        match self {
            Self::Good => "check circle",
            Self::Usable => "triangle",
            Self::ScanAgain => "cross circle",
        }
    }

    /// Primary button label matching this verdict.
    #[must_use]
    pub const fn bright_button(self) -> &'static str {
        match self {
            Self::Good | Self::Usable => "See them in Design",
            Self::ScanAgain => "Scan again",
        }
    }

    /// Secondary button label matching this verdict, if any.
    #[must_use]
    pub const fn quiet_button(self) -> Option<&'static str> {
        match self {
            Self::Good => None,
            Self::Usable => Some("Scan again"),
            Self::ScanAgain => Some("Use it anyway"),
        }
    }
}

/// Measured inputs from a finished scan fed into [`judge_scan`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScanMetrics {
    /// Fraction of the lit wall decoded (`0.0..=1.0`).
    pub decoded_share: f64,
    /// Lens residual RMS error after fitting (pixels), when available.
    pub rms_after_px: Option<f64>,
    /// Typical white-minus-black stripe swing (`0..=255`), when measured.
    pub contrast: Option<f64>,
    /// Stated per-reading error (`+/- px`) retained after the scan completes.
    pub plus_minus_px: Option<f64>,
    /// True when the closing verification check detected camera movement mid-scan.
    pub closing_check_failed: bool,
    /// Number of pattern pairs flagged as suspect for motion or exposure drift.
    pub suspect_pairs: usize,
    /// Camera pixels spanning the lit wall `(width, height)`, when known.
    pub camera_wall_px: Option<(u32, u32)>,
    /// True when measured sharpness indicates a soft/out-of-focus lens.
    pub soft_lens: bool,
    /// Plain description of a weak spatial zone (for example, `"The left third"`).
    pub weak_region: Option<String>,
}

/// One measured entry shown inside the folded **Details** section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanDetailRow {
    /// Human-readable row label.
    pub label: &'static str,
    /// Formatted numeric or status value.
    pub value: String,
    /// Unit suffix (`"%"`, `"px"`, or empty).
    pub unit: &'static str,
    /// Short hover sentence explaining what a good value looks like.
    pub help: &'static str,
}

/// Complete verdict output shared between the UI card and the companion assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanVerdict {
    /// Overall verdict tier.
    pub kind: VerdictKind,
    /// Verdict word and the single most important thing to change.
    pub headline: String,
    /// Folded expert measurements with units and guidance.
    pub details: Vec<ScanDetailRow>,
    /// True when the assistant should accept this scan without asking to rescan.
    pub assistant_ok: bool,
}

/// Preflight warning shown before starting a scan on a coarse camera view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreflightWarning {
    /// Plain-English explanation and fix.
    pub message: &'static str,
    /// Primary retry button label.
    pub primary_action: &'static str,
    /// Secondary override button label.
    pub secondary_action: &'static str,
}

/// Measured scan duration estimate shown before starting.
#[derive(Debug, Clone, PartialEq)]
pub struct TimePromise {
    /// Estimated total wall-clock seconds.
    pub seconds: f64,
    /// Plain-English duration phrase (for example, `"About 2 minutes"`).
    pub text: String,
    /// Present when the camera's measured lag makes the scan unusually slow.
    pub slow_note: Option<&'static str>,
}

fn clamp_share(share: f64) -> f64 {
    if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn wall_too_small(wall_px: (u32, u32)) -> bool {
    wall_px.0.min(wall_px.1) < MIN_WALL_PIXELS_SIDE
}

fn build_details(m: &ScanMetrics, share: f64) -> Vec<ScanDetailRow> {
    let mut rows = vec![ScanDetailRow {
        label: "Wall read",
        value: format!("{:.0}", share * 100.0),
        unit: "%",
        help: "Good is 65 % or more of the lit wall.",
    }];
    if let Some(rms) = m.rms_after_px.filter(|v| v.is_finite()) {
        rows.push(ScanDetailRow {
            label: "Lens residual",
            value: format!("{rms:.2}"),
            unit: "px",
            help: "Good is 0.75 px or lower after straightening the lens.",
        });
    }
    if let Some(c) = m.contrast.filter(|v| v.is_finite()) {
        rows.push(ScanDetailRow {
            label: "Stripe contrast",
            value: format!("{c:.0}"),
            unit: "",
            help: "Good is 35 or higher in a dim room.",
        });
    }
    if let Some(pm) = m.plus_minus_px.filter(|v| v.is_finite()) {
        rows.push(ScanDetailRow {
            label: "Reading error",
            value: format!("+/- {pm:.2}"),
            unit: "px",
            help: "Typical uncertainty of each decoded wall reading.",
        });
    }
    rows.push(ScanDetailRow {
        label: "Suspect pairs",
        value: m.suspect_pairs.to_string(),
        unit: "",
        help: "Good is 0 pairs showing motion or light drift.",
    });
    rows
}

/// Evaluates finished scan metrics into one [`ScanVerdict`] shared by UI and assistant.
#[must_use]
pub fn judge_scan(metrics: &ScanMetrics) -> ScanVerdict {
    let share = clamp_share(metrics.decoded_share);
    let pct = (share * 100.0).round() as u32;
    let rms_bad = metrics
        .rms_after_px
        .is_some_and(|r| r.is_finite() && r > USABLE_RMS_PX);
    let rms_soft = metrics
        .rms_after_px
        .is_some_and(|r| r.is_finite() && r > GOOD_RMS_PX);
    let small_or_soft = metrics.soft_lens || metrics.camera_wall_px.is_some_and(wall_too_small);
    let contrast_low = metrics
        .contrast
        .is_some_and(|c| c.is_finite() && c < GOOD_CONTRAST);

    let (kind, headline) = if metrics.closing_check_failed {
        (VerdictKind::ScanAgain, CAMERA_MOVED_MSG.to_string())
    } else if small_or_soft {
        (VerdictKind::ScanAgain, TOO_FAR_OR_SOFT_MSG.to_string())
    } else if share < USABLE_DECODED_SHARE {
        (
            VerdictKind::ScanAgain,
            format!("Scan again. Only {pct} % of the wall was read. Darken the room or turn the projector up."),
        )
    } else if rms_bad {
        (
            VerdictKind::ScanAgain,
            format!(
                "Scan again. The lens fit is still off by {:.2} px. Keep the camera square and steady.",
                metrics.rms_after_px.unwrap_or(0.0)
            ),
        )
    } else if metrics.suspect_pairs > MAX_SUSPECT_PAIRS_USABLE {
        (
            VerdictKind::ScanAgain,
            format!(
                "Scan again. {} pairs looked unsteady during the scan. Hold the camera still.",
                metrics.suspect_pairs
            ),
        )
    } else if let Some(region) = &metrics.weak_region {
        (
            VerdictKind::Usable,
            format!("Usable. {region} is weak: the camera sees it at a slant. Surfaces there may sit a little off."),
        )
    } else if metrics.suspect_pairs > MAX_SUSPECT_PAIRS_GOOD {
        (
            VerdictKind::Usable,
            format!(
                "Usable. {} pairs looked slightly unsteady. Hold still next time for a cleaner map.",
                metrics.suspect_pairs
            ),
        )
    } else if share < GOOD_DECODED_SHARE {
        (
            VerdictKind::Usable,
            format!(
                "Usable. lumap read {pct} % of the lit wall. Dimming the room helps fill the rest."
            ),
        )
    } else if rms_soft {
        (
            VerdictKind::Usable,
            format!(
                "Usable. Lens residual is {:.2} px. Moving the camera closer sharpens edges.",
                metrics.rms_after_px.unwrap_or(0.0)
            ),
        )
    } else if contrast_low {
        (
            VerdictKind::Usable,
            "Usable. Stripe contrast was low. Close curtains for a sharper scan.".to_string(),
        )
    } else {
        (
            VerdictKind::Good,
            format!("Good. lumap read {pct} % of the lit wall."),
        )
    };

    ScanVerdict {
        kind,
        headline,
        details: build_details(metrics, share),
        assistant_ok: kind != VerdictKind::ScanAgain,
    }
}

/// Checks camera wall coverage before starting a scan.
#[must_use]
pub fn preflight_check(wall_px: (u32, u32)) -> Option<PreflightWarning> {
    wall_too_small(wall_px).then_some(PreflightWarning {
        message: SMALL_WALL_PREFLIGHT_MSG,
        primary_action: "I moved it, look again",
        secondary_action: "Scan anyway",
    })
}

/// Estimates scan duration directly from measured camera lag and frame time.
#[must_use]
pub fn promise_scan_time(
    pattern_count: u32,
    measured_lag_s: f64,
    per_frame_s: f64,
    finish_s: f64,
) -> TimePromise {
    let lag = if measured_lag_s.is_finite() {
        measured_lag_s.max(0.0)
    } else {
        0.0
    };
    let frame = if per_frame_s.is_finite() {
        per_frame_s.max(0.0)
    } else {
        0.0
    };
    let finish = if finish_s.is_finite() {
        finish_s.max(0.0)
    } else {
        0.0
    };
    let seconds = f64::from(pattern_count) * (lag + 2.0 * frame) + finish;
    let text = if seconds < 55.0 {
        format!("About {} seconds", seconds.round().max(1.0) as u32)
    } else {
        let mins = (seconds / 60.0).round().max(1.0) as u32;
        if mins == 1 {
            "About 1 minute".to_string()
        } else {
            format!("About {mins} minutes")
        }
    };
    let slow_note = (lag >= SLOW_CAMERA_LAG_S).then_some(SLOW_CAMERA_NOTE);
    TimePromise {
        seconds,
        text,
        slow_note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good_metrics() -> ScanMetrics {
        ScanMetrics {
            decoded_share: 0.96,
            rms_after_px: Some(0.32),
            contrast: Some(110.0),
            plus_minus_px: Some(0.18),
            closing_check_failed: false,
            suspect_pairs: 0,
            camera_wall_px: Some((1280, 720)),
            soft_lens: false,
            weak_region: None,
        }
    }

    #[test]
    fn good_scan_verdict_and_assistant_agreement() {
        let v = judge_scan(&good_metrics());
        assert_eq!(v.kind, VerdictKind::Good);
        assert!(v.assistant_ok);
        assert_eq!(v.headline, "Good. lumap read 96 % of the lit wall.");
        assert_eq!(v.kind.bright_button(), "See them in Design");
        assert_eq!(v.kind.quiet_button(), None);
        assert!(v.details.iter().any(|r| r.label == "Reading error"));
        assert!(!v.headline.contains('\u{2014}'));
    }

    #[test]
    fn camera_moved_closing_check_forces_scan_again() {
        let mut m = good_metrics();
        m.closing_check_failed = true;
        let v = judge_scan(&m);
        assert_eq!(v.kind, VerdictKind::ScanAgain);
        assert!(!v.assistant_ok);
        assert_eq!(v.headline, CAMERA_MOVED_MSG);
        assert_eq!(v.kind.bright_button(), "Scan again");
        assert_eq!(v.kind.quiet_button(), Some("Use it anyway"));
    }

    #[test]
    fn low_decoded_share_and_soft_lens_explain_exact_fix() {
        let mut low = good_metrics();
        low.decoded_share = 0.06;
        let v = judge_scan(&low);
        assert_eq!(v.kind, VerdictKind::ScanAgain);
        assert!(!v.assistant_ok);
        assert!(v.headline.contains("Only 6 % of the wall was read"));

        let mut soft = good_metrics();
        soft.soft_lens = true;
        assert_eq!(judge_scan(&soft).headline, TOO_FAR_OR_SOFT_MSG);
    }

    #[test]
    fn usable_scan_names_weak_region_and_suspect_pairs() {
        let mut m = good_metrics();
        m.weak_region = Some("The left third".to_string());
        let v = judge_scan(&m);
        assert_eq!(v.kind, VerdictKind::Usable);
        assert!(v.assistant_ok);
        assert!(v.headline.starts_with("Usable. The left third is weak"));
        assert_eq!(v.kind.quiet_button(), Some("Scan again"));

        let mut unsteady = good_metrics();
        unsteady.suspect_pairs = 1;
        assert_eq!(judge_scan(&unsteady).kind, VerdictKind::Usable);
        unsteady.suspect_pairs = 3;
        assert_eq!(judge_scan(&unsteady).kind, VerdictKind::ScanAgain);
    }

    #[test]
    fn preflight_warns_only_for_small_camera_wall() {
        let warn = preflight_check((240, 180));
        assert!(warn.is_some());
        if let Some(w) = warn {
            assert_eq!(w.message, SMALL_WALL_PREFLIGHT_MSG);
            assert_eq!(w.primary_action, "I moved it, look again");
            assert_eq!(w.secondary_action, "Scan anyway");
        }
        assert!(preflight_check((1280, 720)).is_none());
    }

    #[test]
    fn time_promise_tracks_measured_lag_and_flags_slow_camera() {
        let fast = promise_scan_time(46, 0.2, 0.1, 8.0);
        assert!(fast.slow_note.is_none());
        assert!((fast.seconds - 26.4).abs() < 1e-9);
        assert_eq!(fast.text, "About 26 seconds");

        let slow = promise_scan_time(46, 2.5, 0.1, 8.0);
        assert_eq!(slow.slow_note, Some(SLOW_CAMERA_NOTE));
        assert!((slow.seconds - 132.2).abs() < 1e-9);
        assert_eq!(slow.text, "About 2 minutes");
    }
}
