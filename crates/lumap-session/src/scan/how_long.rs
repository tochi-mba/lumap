//! How long a scan takes, added up from the waits a scan is made of, so that no screen says a
//! number somebody made up.

use super::{AFTER_CHANGE, FRAMES_PER_PATTERN, LEAD_IN, STEADY_FRAMES, WARM_UP};
use lumap_vision::graycode::GrayCode;
use std::time::Duration;

/// How far a webcam's picture usually runs behind the projector.
pub const WEBCAM_BEHIND: Duration = Duration::from_millis(200);
/// How far a phone's does.
pub const PHONE_BEHIND: Duration = Duration::from_secs(1);
/// White and black are photographed once more at the end.
const CLOSING: usize = 2;
/// Pictures a camera sends in a second.
const RATE: f64 = 30.0;

/// How long the photos of one projector with `size` pixels take, with a camera whose picture
/// runs `behind`. Setting the camera, photos taken again and a careful scan come on top.
#[must_use]
pub fn one_projector(size: (u32, u32), behind: Duration) -> Duration {
    let photos = GrayCode::new(size.0, size.1).frames().len() + CLOSING;
    let pictures = f64::from(STEADY_FRAMES) + FRAMES_PER_PATTERN as f64;
    let each = behind + AFTER_CHANGE + Duration::from_secs_f64(pictures / RATE);
    WARM_UP + LEAD_IN + each.mul_f64(photos as f64)
}

/// How long one projector takes using steady-beat capture: five measured patterns to learn lag
/// and spread, the remaining patterns at `beat`, plus one camera lag to drain the stream.
#[must_use]
pub fn one_projector_steady_beat(size: (u32, u32), behind: Duration, beat: Duration) -> Duration {
    let photos = GrayCode::new(size.0, size.1).frames().len() + CLOSING;
    let measured = photos.min(5);
    let streamed = photos.saturating_sub(measured);
    let pictures = f64::from(STEADY_FRAMES) + FRAMES_PER_PATTERN as f64;
    let each_slow = behind + AFTER_CHANGE + Duration::from_secs_f64(pictures / RATE);
    WARM_UP + LEAD_IN + each_slow.mul_f64(measured as f64) + beat.mul_f64(streamed as f64) + behind
}

/// How long the six plain colour photos take at the end of a full scan.
#[must_use]
pub fn colour_measure(behind: Duration) -> Duration {
    crate::scan::wall_return_io::estimate_duration(behind)
}

/// How long one projector takes including the six plain colour photos at the end.
#[must_use]
pub fn one_projector_with_colours(size: (u32, u32), behind: Duration) -> Duration {
    one_projector(size, behind) + colour_measure(behind)
}

/// Typical photo budget for the proof pass (two rounds of 8 photos plus 4 rim-light photos).
pub const PROOF_PASS_PHOTOS: usize = 20;

/// Estimated time added by the automatic proof pass for a camera running `behind`.
#[must_use]
pub fn proof_pass(behind: Duration) -> Duration {
    let pictures = f64::from(STEADY_FRAMES) + FRAMES_PER_PATTERN as f64;
    let each = behind + AFTER_CHANGE + Duration::from_secs_f64(pictures / RATE);
    each.mul_f64(PROOF_PASS_PHOTOS as f64)
}

/// Estimated time for one projector including the automatic proof pass.
#[must_use]
pub fn one_projector_with_proof(size: (u32, u32), behind: Duration) -> Duration {
    one_projector(size, behind) + proof_pass(behind)
}

/// `time` in words, up to the next half minute: "about a minute and a half".
#[must_use]
pub fn words(time: Duration) -> String {
    let halves = (time.as_secs_f64() / 30.0).ceil().max(1.0) as u64;
    match (halves / 2, halves % 2) {
        (0, _) => "about half a minute".into(),
        (1, 0) => "about a minute".into(),
        (1, _) => "about a minute and a half".into(),
        (n, 0) => format!("about {n} minutes"),
        (n, _) => format!("about {n} and a half minutes"),
    }
}

/// How long one projector with `size` pixels takes, for a sentence: with the camera in use when
/// its delay was measured (`behind`), or else with a webcam and with a phone.
#[must_use]
pub fn say(size: (u32, u32), behind: Option<Duration>) -> String {
    let with = |behind| words(one_projector(size, behind));
    behind.map_or_else(
        || {
            format!(
                "{} with a webcam, {} with a phone",
                with(WEBCAM_BEHIND),
                with(PHONE_BEHIND)
            )
        },
        with,
    )
}

/// Like [`say`], and flags slow cameras (2 s or more behind) so the time promise stays honest.
#[must_use]
pub fn say_honest(size: (u32, u32), behind: Option<Duration>) -> String {
    let base = say(size, behind);
    if behind.is_some_and(|b| b >= Duration::from_secs(2)) {
        format!("{base} (longer than usual: this camera is slow)")
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: (u32, u32) = (1920, 1080);

    #[test]
    fn a_webcam_takes_about_43_seconds_and_a_phone_about_82() {
        let webcam = one_projector(FULL_HD, WEBCAM_BEHIND).as_secs_f64();
        let phone = one_projector(FULL_HD, PHONE_BEHIND).as_secs_f64();
        assert!((webcam - 43.0).abs() < 1.5, "{webcam}");
        assert!((phone - 82.0).abs() < 1.5, "{phone}");
        let steady = one_projector_steady_beat(FULL_HD, PHONE_BEHIND, Duration::from_millis(600))
            .as_secs_f64();
        assert!(steady < phone * 0.55, "steady={steady} vs phone={phone}");
    }

    #[test]
    fn a_time_is_said_up_to_the_next_half_minute() {
        let said = |secs| words(Duration::from_secs(secs));
        assert_eq!(said(20), "about half a minute");
        assert_eq!(said(43), "about a minute");
        assert_eq!(said(82), "about a minute and a half");
        assert_eq!(said(100), "about 2 minutes");
        assert_eq!(said(125), "about 2 and a half minutes");
    }

    #[test]
    fn a_camera_whose_delay_is_known_is_spoken_of_alone() {
        assert_eq!(
            say(FULL_HD, None),
            "about a minute with a webcam, about a minute and a half with a phone"
        );
        assert_eq!(say(FULL_HD, Some(WEBCAM_BEHIND)), "about a minute");
        assert_eq!(
            say(FULL_HD, Some(Duration::from_secs(2))),
            "about 2 and a half minutes"
        );
        assert_eq!(
            say_honest(FULL_HD, Some(Duration::from_secs(2))),
            "about 2 and a half minutes (longer than usual: this camera is slow)"
        );
        assert_eq!(
            say_honest(FULL_HD, Some(PHONE_BEHIND)),
            "about a minute and a half"
        );
    }

    #[test]
    fn colour_measure_counts_all_six_held_photos() {
        let webcam_extra = colour_measure(WEBCAM_BEHIND);
        let phone_extra = colour_measure(PHONE_BEHIND);
        assert!(webcam_extra >= crate::scan::wall_return_io::COLOUR_HOLD * 6);
        assert!(phone_extra > webcam_extra);
        assert!(
            one_projector_with_colours(FULL_HD, WEBCAM_BEHIND)
                > one_projector(FULL_HD, WEBCAM_BEHIND)
        );
    }

    #[test]
    fn promised_time_matches_summed_schedule_within_five_percent() {
        let photos = (GrayCode::new(FULL_HD.0, FULL_HD.1).frames().len() + CLOSING) as f64;
        for behind in [WEBCAM_BEHIND, PHONE_BEHIND, Duration::from_millis(2500)] {
            let expected = (WARM_UP + LEAD_IN).as_secs_f64()
                + photos
                    * (behind.as_secs_f64()
                        + AFTER_CHANGE.as_secs_f64()
                        + (f64::from(STEADY_FRAMES) + FRAMES_PER_PATTERN as f64) / RATE);
            let promised = one_projector(FULL_HD, behind).as_secs_f64();
            let diff = (promised - expected).abs() / expected.max(1.0);
            assert!(
                diff <= 0.05,
                "behind={behind:?} promised={promised:.2} expected={expected:.2} diff={diff:.3}"
            );
        }
    }

    #[test]
    fn proof_pass_time_scales_with_camera_lag() {
        let webcam = proof_pass(WEBCAM_BEHIND);
        let phone = proof_pass(PHONE_BEHIND);
        assert!(phone > webcam);
        assert!(
            one_projector_with_proof(FULL_HD, WEBCAM_BEHIND)
                > one_projector(FULL_HD, WEBCAM_BEHIND)
        );
    }
}
