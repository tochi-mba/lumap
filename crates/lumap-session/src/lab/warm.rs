//! A photo through a camera that had to be started for it. Outside a scan and a recording
//! nothing holds the camera open, so a lab photo often opens it, and a phone streamed as a
//! webcam sends black and then a loading spinner for its first seconds. Taken at once, the
//! photo was that spinner, and looked like a camera that had gone to sleep. A cold camera is
//! waited for: the photo's settle time starts at its first picture of the room, and a camera
//! that never sends one gets an answer that says so instead of a black picture.

use lumap_core::feed::is_dead;
use lumap_sources::Frame;
use std::time::{Duration, Instant};

/// How long a cold camera is given to send a picture of the room.
pub const LONGEST: Duration = Duration::from_secs(15);

/// What is said when it never does.
pub const NO_PICTURE: &str = "The camera opened but is sending no picture of the room, only \
    black or a sign (a loading spinner, a paused camera). If it is a phone, wake it and open \
    its camera app, then ask again.";

/// Shown live while waiting for a sleeping phone camera's first real picture of the room.
pub const WAKE_PHONE: &str = "Waiting for the camera - wake the phone and open its camera app";

/// How long a photo waits for the camera's exposure to stop moving before it takes the
/// picture as it is: a film on the wall changes brightness for good reason.
pub const UNSTEADY: Duration = Duration::from_secs(3);

/// The picture's mean brightness, 0 to 255, from every fourth pixel each way.
pub fn level(f: &Frame) -> f64 {
    let (w, h) = (f.width as usize, f.height as usize);
    if w == 0 || h == 0 || f.rgba.len() < w * h * 4 {
        return 0.0;
    }
    let (mut sum, mut n) = (0u64, 0u64);
    for y in (0..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let p = &f.rgba[(y * w + x) * 4..];
            sum += u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]);
            n += 3;
        }
    }
    sum as f64 / n as f64
}

/// True when a frame at `this` level follows one at `before` closely enough that the camera's
/// exposure is standing still: within 6 % or a level and a half. A phone hunting for its
/// exposure after the projector's picture changed moves by a quarter a frame.
pub fn steady(before: Option<f64>, this: f64) -> bool {
    before.is_some_and(|b| (b - this).abs() <= (b.max(this) * 0.06).max(1.5))
}

/// What to do with a frame that came in for a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    /// Part of the photo.
    Keep,
    /// A sign or a picture still changing: leave it out.
    Skip,
    /// Only signs came, for too long.
    NoPicture,
}

/// Judges a frame for a photo: `before` is the level of the frame before it, and `patient`
/// is true while the photo still waits for a steady picture.
pub fn take(f: &Frame, before: Option<f64>, patient: bool) -> Take {
    if cold(Some(f)) {
        if patient {
            Take::Skip
        } else {
            Take::NoPicture
        }
    } else if steady(before, level(f)) || !patient {
        Take::Keep
    } else {
        Take::Skip
    }
}

/// How a cold camera stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warm {
    /// No picture of the room yet: keep waiting.
    Wait,
    /// It shows the room: the photo can settle and be taken.
    Ready,
    /// It had its time and sent none.
    GaveUp,
}

/// True when the camera has no picture of the room to give yet: none at all, or one with no
/// camera behind it (see `lumap_core::feed::is_dead`). A dark room is not that.
pub fn cold(picture: Option<&Frame>) -> bool {
    picture.is_none_or(|f| is_dead(f.width, f.height, &f.rgba))
}

/// Where a cold camera stands at `now`, given until `deadline`.
pub fn judge(picture: Option<&Frame>, now: Instant, deadline: Instant) -> Warm {
    if !cold(picture) {
        Warm::Ready
    } else if now >= deadline {
        Warm::GaveUp
    } else {
        Warm::Wait
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn frame(pixel: impl Fn(u32, u32) -> u8) -> Frame {
        let (width, height) = (320, 180);
        let rgba = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let v = pixel(x, y);
                [v, v, v, 255]
            })
            .collect();
        Frame {
            width,
            height,
            rgba,
        }
    }

    /// A lit wall with the grain and shading a sensor gives it.
    fn room() -> Frame {
        frame(|x, y| (60 + (x * 7 + y * 13) % 120) as u8)
    }

    /// A ring on exact black: what a phone sends while it connects.
    fn spinner() -> Frame {
        frame(|x, y| {
            let (dx, dy) = (i64::from(x) - 160, i64::from(y) - 90);
            let d = dx * dx + dy * dy;
            if (400..=484).contains(&d) {
                255
            } else {
                0
            }
        })
    }

    #[test]
    fn a_camera_with_no_picture_black_or_a_spinner_is_cold_and_a_room_is_not() {
        assert!(cold(None));
        assert!(cold(Some(&frame(|_, _| 0))));
        assert!(cold(Some(&spinner())));
        assert!(!cold(Some(&room())));
    }

    #[test]
    fn a_cold_camera_is_waited_for_until_it_shows_the_room_or_its_time_is_up() {
        let start = Instant::now();
        let deadline = start + LONGEST;
        let soon = start + Duration::from_secs(3);
        assert_eq!(judge(None, start, deadline), Warm::Wait);
        assert_eq!(judge(Some(&spinner()), soon, deadline), Warm::Wait);
        assert_eq!(judge(Some(&room()), soon, deadline), Warm::Ready);
        assert_eq!(judge(Some(&spinner()), deadline, deadline), Warm::GaveUp);
        // The room at the last moment still counts.
        assert_eq!(judge(Some(&room()), deadline, deadline), Warm::Ready);
        assert!(NO_PICTURE.contains("no picture"));
    }

    /// The room at a tenth more or less light.
    fn lit(percent: u32) -> Frame {
        frame(move |x, y| ((60 + (x * 7 + y * 13) % 120) * percent / 100).min(255) as u8)
    }

    #[test]
    fn a_photo_leaves_out_signs_and_frames_whose_exposure_is_moving() {
        let room = room();
        let now = level(&room);
        assert!((now - level(&lit(100))).abs() < 0.01);
        // The first frame has nothing before it to agree with.
        assert_eq!(take(&room, None, true), Take::Skip);
        assert_eq!(take(&room, Some(now), true), Take::Keep);
        // Halfway through an exposure change: a quarter darker than the frame before.
        assert_eq!(take(&lit(75), Some(now), true), Take::Skip);
        assert_eq!(take(&lit(75), Some(level(&lit(75))), true), Take::Keep);
        assert_eq!(take(&lit(103), Some(now), true), Take::Keep);
        // A spinner in the middle of a photo is never part of it.
        assert_eq!(take(&spinner(), Some(now), true), Take::Skip);
        // When the wait is over a moving picture is taken as it is, and a sign is an error.
        assert_eq!(take(&lit(75), Some(now), false), Take::Keep);
        assert_eq!(take(&spinner(), Some(now), false), Take::NoPicture);
        assert_eq!(level(&frame(|_, _| 0)), 0.0);
    }
}
