//! Cut-short film detection for clean `ffmpeg` exits (`films-cut-short-say-so`).
//!
//! When a copied or downloaded video file is truncated, `ffmpeg` may exit with no error while
//! delivering far less than `ffprobe` reported. This module compares the decoded end timestamp
//! against `ffprobe`'s duration using a conservative margin that avoids false positives on normal
//! container padding, audio tails, or variable frame rates, while exempting trims, cues, and user
//! stops.
//!
//! Pure, deterministic, no I/O, no external dependencies.

/// Icon token paired with the cut-short sentence (Decision D8: trouble uses words and an icon).
pub const CUT_SHORT_ICON: &str = "warning";

/// Minimum shortfall in seconds before a clean EOF counts as cut short.
pub const MIN_SHORTFALL_SECS: f64 = 1.5;

/// Relative shortfall margin (2%) covering container padding on longer films.
pub const SHORTFALL_SHARE: f64 = 0.02;

/// Number of frame intervals added to the shortfall margin for low-fps or VBR clips.
pub const FRAME_PAD_COUNT: f64 = 3.0;

/// Minimum total film duration (seconds) worth checking for cut-short truncation.
pub const MIN_CHECK_DURATION_SECS: f64 = 2.0;

/// Why playback of a film ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndReason {
    /// Decoder reported clean end-of-file (`ffmpeg` exited without error).
    ReachedEof,
    /// Playback reached the user's configured out-point trim.
    StoppedByTrim,
    /// A cue ended or switched away from this film.
    StoppedByCue,
    /// The user pressed stop or switched sources.
    StoppedByUser,
    /// Decoder exited with an explicit failure (handled separately).
    DecoderError,
}

/// How the projector wall behaves when a cut-short film ends during a live show.
///
/// Words are never drawn onto the wall during a live show; the line goes to Design and the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LiveWallBehavior {
    /// Hold the last decoded picture quietly.
    KeepLastFrame,
    /// Loop back to the start as configured.
    Loop,
}

/// Plain-English notice returned when a film ended clearly before its probed length.
#[derive(Debug, Clone, PartialEq)]
pub struct CutShortNotice {
    /// Decoded end timestamp (seconds).
    pub ended_secs: f64,
    /// Probed full duration (seconds).
    pub total_secs: f64,
    /// Formatted end timestamp (`m:ss` or `h:mm:ss`).
    pub ended_label: String,
    /// Formatted total timestamp (`m:ss` or `h:mm:ss`).
    pub total_label: String,
    /// Icon token paired with [`Self::message`] (Decision D8).
    pub icon: &'static str,
    /// Exact message shown in Design and on the phone remote.
    pub message: String,
    /// Wall fallback during a live show (never renders text on the projector).
    pub live_wall: LiveWallBehavior,
    /// Always `false`: live-show walls never display diagnostic text.
    pub show_on_wall: bool,
}

/// Inputs describing how one playback pass ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndCheckInput {
    /// Last decoded frame timestamp (seconds).
    pub decoded_end_secs: f64,
    /// Duration reported by `ffprobe` (seconds).
    pub probed_duration_secs: f64,
    /// Effective frame rate (`fps > 0`), used only for a tiny frame-interval pad.
    pub fps: f64,
    /// How playback stopped.
    pub reason: EndReason,
    /// Whether the film is configured to loop in a live show.
    pub looping: bool,
}

/// Computes the conservative shortfall tolerance (seconds) before flagging a film as cut short.
#[must_use]
pub fn allowed_shortfall_secs(probed_duration_secs: f64, fps: f64) -> f64 {
    let total = if probed_duration_secs.is_finite() && probed_duration_secs > 0.0 {
        probed_duration_secs
    } else {
        0.0
    };
    let frame_pad = if fps.is_finite() && fps > 0.0 {
        FRAME_PAD_COUNT / fps.max(1.0)
    } else {
        0.25
    };
    (total * SHORTFALL_SHARE)
        .max(MIN_SHORTFALL_SECS)
        .max(frame_pad)
}

/// Evaluates whether a film ended clearly before its probed length.
///
/// Returns `None` for normal whole films, container/audio padding, unknown/non-finite durations,
/// explicit decoder errors, and trim/cue/user stops.
#[must_use]
pub fn detect_cut_short(input: EndCheckInput) -> Option<CutShortNotice> {
    if input.reason != EndReason::ReachedEof {
        return None;
    }
    if !input.decoded_end_secs.is_finite() || !input.probed_duration_secs.is_finite() {
        return None;
    }
    if input.probed_duration_secs < MIN_CHECK_DURATION_SECS {
        return None;
    }
    let ended = input.decoded_end_secs.max(0.0);
    let total = input.probed_duration_secs;
    let shortfall = total - ended;
    if shortfall <= allowed_shortfall_secs(total, input.fps) {
        return None;
    }
    let ended_label = format_duration_clock(ended);
    let total_label = format_duration_clock(total);
    let message = format!(
        "This film ends at {ended_label} of {total_label}: the file looks cut off. Copy it again."
    );
    let live_wall = if input.looping {
        LiveWallBehavior::Loop
    } else {
        LiveWallBehavior::KeepLastFrame
    };
    Some(CutShortNotice {
        ended_secs: ended,
        total_secs: total,
        ended_label,
        total_label,
        icon: CUT_SHORT_ICON,
        message,
        live_wall,
        show_on_wall: false,
    })
}

/// Formats seconds as `m:ss` under one hour, or `h:mm:ss` at one hour and above.
#[must_use]
pub fn format_duration_clock(seconds: f64) -> String {
    let total_secs = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(
        ended: f64,
        total: f64,
        fps: f64,
        reason: EndReason,
        looping: bool,
    ) -> Option<CutShortNotice> {
        detect_cut_short(EndCheckInput {
            decoded_end_secs: ended,
            probed_duration_secs: total,
            fps,
            reason,
            looping,
        })
    }

    #[test]
    fn truncated_film_reports_exact_message_and_stays_off_live_wall() {
        let notice = check(72.0, 220.0, 30.0, EndReason::ReachedEof, false)
            .unwrap_or_else(|| panic!("expected cut-short notice"));
        assert_eq!(notice.ended_label, "1:12");
        assert_eq!(notice.total_label, "3:40");
        assert_eq!(notice.icon, CUT_SHORT_ICON);
        assert_eq!(
            notice.message,
            "This film ends at 1:12 of 3:40: the file looks cut off. Copy it again."
        );
        assert!(!notice.message.contains('\u{2014}'));
        assert_eq!(notice.live_wall, LiveWallBehavior::KeepLastFrame);
        assert!(!notice.show_on_wall);

        let looping = check(72.0, 220.0, 30.0, EndReason::ReachedEof, true)
            .unwrap_or_else(|| panic!("expected notice"));
        assert_eq!(looping.live_wall, LiveWallBehavior::Loop);
        assert!(!looping.show_on_wall);
    }

    #[test]
    fn normal_whole_films_and_container_padding_do_not_false_positive() {
        assert!(check(10.0, 10.0, 30.0, EndReason::ReachedEof, false).is_none());
        // 0.8 s audio tail on a 10 s clip stays inside the 1.5 s floor.
        assert!(check(9.2, 10.0, 30.0, EndReason::ReachedEof, false).is_none());
        // 2.5 s container padding on a 3 min clip stays inside 2% (3.6 s).
        assert!(check(177.5, 180.0, 24.0, EndReason::ReachedEof, false).is_none());
        // Low-fps VBR clip with 2-frame pad stays silent.
        assert!(check(28.8, 30.0, 1.5, EndReason::ReachedEof, false).is_none());
    }

    #[test]
    fn trims_cues_user_stops_and_decoder_errors_are_exempt() {
        for reason in [
            EndReason::StoppedByTrim,
            EndReason::StoppedByCue,
            EndReason::StoppedByUser,
            EndReason::DecoderError,
        ] {
            assert!(
                check(12.0, 220.0, 30.0, reason, false).is_none(),
                "{reason:?}"
            );
        }
    }

    #[test]
    fn clock_formatting_and_degenerate_inputs_are_clean() {
        assert_eq!(format_duration_clock(0.0), "0:00");
        assert_eq!(format_duration_clock(72.9), "1:12");
        assert_eq!(format_duration_clock(220.0), "3:40");
        assert_eq!(format_duration_clock(3_661.0), "1:01:01");
        assert_eq!(format_duration_clock(f64::NAN), "0:00");
        assert_eq!(format_duration_clock(-5.0), "0:00");
        assert!(check(f64::NAN, 100.0, 30.0, EndReason::ReachedEof, false).is_none());
        assert!(check(0.0, 1.0, 30.0, EndReason::ReachedEof, false).is_none());
    }
}
