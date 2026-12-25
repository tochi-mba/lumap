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
    }
}
