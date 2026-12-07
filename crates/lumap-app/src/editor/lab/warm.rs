//! A photo through a camera that had to be started for it. Outside a scan and a recording
//! nothing holds the camera open, so a lab photo often opens it, and a phone streamed as a
//! webcam sends black and then a loading spinner for its first seconds. Taken at once, the
//! photo was that spinner, and looked like a camera that had gone to sleep. A cold camera is
//! waited for: the photo's settle time starts at its first picture of the room, and a camera
//! that never sends one gets an answer that says so instead of a black picture.

use lumap_sources::Frame;
use lumap_vision::feed::is_dead;
use std::time::{Duration, Instant};

/// How long a cold camera is given to send a picture of the room.
pub const LONGEST: Duration = Duration::from_secs(15);

/// What is said when it never does.
pub const NO_PICTURE: &str = "The camera opened but is sending no picture of the room, only \
    black or a sign (a loading spinner, a paused camera). If it is a phone, wake it and open \
    its camera app, then ask again.";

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
/// camera behind it (see `lumap_vision::feed::is_dead`). A dark room is not that.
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
}
