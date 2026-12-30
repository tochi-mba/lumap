//! Plain-English verdict from a measured camera delay to what feels good on that camera.
//!
//! Pure, deterministic, no I/O, never blocks or greys out a feature on a guess, and never uses
//! milliseconds or the words `"latency"` or `"lag"` in user-facing lines.

/// Coarse speed band for a camera's measured delay behind the projectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraSpeedTier {
    /// Delay has not been measured yet (never guess or block).
    Unknown,
    /// Under `0.25 s`: responsive enough for everything including games and hands.
    Quick,
    /// `0.25 s..=0.6 s`: comfortable for painting and holding buttons.
    Fine,
    /// `0.6 s..=2.0 s`: good for presence, zones, and slow magic; too slow to steer a game.
    Slow,
    /// Over `2.0 s`: good for presence only.
    VeryLate,
}

/// Complete plain-English verdict for a camera's measured delay.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraSpeedVerdict {
    /// Coarse speed tier.
    pub tier: CameraSpeedTier,
    /// Measured delay in seconds, when known and valid.
    pub delay_secs: Option<f64>,
    /// User-facing verdict line, with seconds rounded honestly and no jargon.
    pub line: String,
    /// One suggested way out when the camera is unmeasured or too slow.
    pub suggestion: Option<&'static str>,
}

impl CameraSpeedVerdict {
    /// True when the camera's delay has been measured.
    #[must_use]
    pub const fn is_measured(&self) -> bool {
        !matches!(self.tier, CameraSpeedTier::Unknown)
    }

    /// True when the camera is quick enough to steer a game comfortably.
    #[must_use]
    pub const fn good_for_games(&self) -> bool {
        matches!(self.tier, CameraSpeedTier::Quick)
    }

    /// True when the camera is comfortable for hand painting and holding buttons.
    #[must_use]
    pub const fn good_for_painting(&self) -> bool {
        matches!(self.tier, CameraSpeedTier::Quick | CameraSpeedTier::Fine)
    }

    /// True when presence works (all tiers, including unmeasured).
    #[must_use]
    pub const fn good_for_presence(&self) -> bool {
        true
    }
}

/// Turns an optional measured delay in seconds into a plain-English [`CameraSpeedVerdict`].
#[must_use]
pub fn camera_speed_verdict(delay_secs: Option<f64>) -> CameraSpeedVerdict {
    let Some(secs) = delay_secs.filter(|s| s.is_finite() && *s >= 0.0) else {
        return CameraSpeedVerdict {
            tier: CameraSpeedTier::Unknown,
            delay_secs: None,
            line: "Speed not measured yet.".into(),
            suggestion: Some("Measure it"),
        };
    };
    if secs < 0.25 {
        CameraSpeedVerdict {
            tier: CameraSpeedTier::Quick,
            delay_secs: Some(secs),
            line: format!("Quick: everything works ({secs:.1} s behind)"),
            suggestion: None,
        }
    } else if secs <= 0.6 {
        CameraSpeedVerdict {
            tier: CameraSpeedTier::Fine,
            delay_secs: Some(secs),
            line: format!("Fine for painting and holding buttons ({secs:.1} s behind)"),
            suggestion: None,
        }
    } else if secs <= 2.0 {
        CameraSpeedVerdict {
            tier: CameraSpeedTier::Slow,
            delay_secs: Some(secs),
            line: format!(
                "Good for presence, zones and slow magic. Too slow to steer a game ({secs:.1} s behind)"
            ),
            suggestion: Some("Point with a controller"),
        }
    } else {
        CameraSpeedVerdict {
            tier: CameraSpeedTier::VeryLate,
            delay_secs: Some(secs),
            line: format!("Very late, {secs:.0} s. Good for presence only. ({secs:.1} s behind)"),
            suggestion: Some("Try the phone by cable"),
        }
    }
}

/// Formats Wi-Fi and cable delays side by side in seconds (for example `"Wi-Fi 1.6 s, cable 0.3 s"`).
#[must_use]
pub fn compare_wifi_and_cable(wifi_secs: f64, cable_secs: f64) -> String {
    let w = if wifi_secs.is_finite() && wifi_secs >= 0.0 {
        wifi_secs
    } else {
        0.0
    };
    let c = if cable_secs.is_finite() && cable_secs >= 0.0 {
        cable_secs
    } else {
        0.0
    };
    format!("Wi-Fi {w:.1} s, cable {c:.1} s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_at_key_delays_match_spec_without_jargon() {
        let u = camera_speed_verdict(None);
        assert_eq!(u.tier, CameraSpeedTier::Unknown);
        assert_eq!(u.line, "Speed not measured yet.");
        assert_eq!(u.suggestion, Some("Measure it"));
        assert!(!u.is_measured());

        assert_eq!(
            camera_speed_verdict(Some(f64::NAN)).tier,
            CameraSpeedTier::Unknown
        );
        assert_eq!(
            camera_speed_verdict(Some(-0.5)).tier,
            CameraSpeedTier::Unknown
        );

        let q = camera_speed_verdict(Some(0.1));
        assert_eq!(q.tier, CameraSpeedTier::Quick);
        assert!(q.line.starts_with("Quick: everything works"));
        assert!(q.good_for_games() && q.good_for_painting() && q.good_for_presence());

        let f = camera_speed_verdict(Some(0.4));
        assert_eq!(f.tier, CameraSpeedTier::Fine);
        assert!(f.line.starts_with("Fine for painting and holding buttons"));
        assert!(!f.good_for_games() && f.good_for_painting() && f.good_for_presence());

        let s = camera_speed_verdict(Some(1.6));
        assert_eq!(s.tier, CameraSpeedTier::Slow);
        assert!(s
            .line
            .contains("Good for presence, zones and slow magic. Too slow to steer a game"));
        assert!(s.line.contains("1.6 s behind"));
        assert_eq!(s.suggestion, Some("Point with a controller"));
        assert!(!s.good_for_games() && !s.good_for_painting() && s.good_for_presence());

        let v = camera_speed_verdict(Some(4.0));
        assert_eq!(v.tier, CameraSpeedTier::VeryLate);
        assert!(v.line.contains("Very late, 4 s. Good for presence only."));
        assert_eq!(v.suggestion, Some("Try the phone by cable"));

        for case in [u, q, f, s, v] {
            let low = case.line.to_ascii_lowercase();
            assert!(!low.contains("latency"), "{}", case.line);
            assert!(!low.contains("lag"), "{}", case.line);
            assert!(!low.contains(" ms"), "{}", case.line);
            assert!(!case.line.contains('\u{2014}'), "{}", case.line);
        }
    }

    #[test]
    fn compares_wifi_and_cable_in_seconds() {
        assert_eq!(compare_wifi_and_cable(1.6, 0.3), "Wi-Fi 1.6 s, cable 0.3 s");
    }
}
