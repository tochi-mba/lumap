//! Who uses a camera, and for what: the list behind the mark that says the camera is on.
//! Whether a camera sends pictures is read from the open streams themselves, never from this
//! list, so a use nobody named still shows as a camera that is on.

use super::CameraHub;
use crate::live_input::camera;

/// What a camera is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum User {
    /// A scan or a check of the wall runs.
    Scan,
    /// The Calibration Studio is open.
    Studio,
    /// The show is being filmed.
    Recording,
    /// The check before going live starts the camera for a film.
    RecordingSoon,
    /// Somebody looks through it on lumap's own screen.
    Preview,
    /// Its picture is content on a surface.
    Content,
    /// Ambient watches whether somebody is in the room.
    Presence,
    /// Paint follows a light.
    PaintLight,
    /// Paint follows a hand.
    PaintHand,
    /// A room effect watches for people's shadows.
    Shadows,
    /// It watches for people in a projector's beam, so that no light is in their eyes.
    Beam,
    /// Zones and gestures drive something, or are being learned.
    Zones,
    /// A hand moves corners on the wall.
    Corners,
    /// A game is played with it.
    Game,
    /// The companion follows somebody.
    Companion,
    /// The companion is shown the room.
    CompanionView,
    /// A program reads it through the lab.
    Program,
    /// Somebody asked for it to be kept open.
    Kept,
    /// Open between two uses, or to notice that it has been moved.
    Ready,
}

impl User {
    /// What it is used for, as one sentence.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Scan => "Measuring the wall, for a scan or a check.",
            Self::Studio => "The Calibration Studio is open.",
            Self::Recording => "Filming the show.",
            Self::RecordingSoon => "Getting ready to film the show.",
            Self::Preview => "You are looking through it.",
            Self::Content => "Its picture is shown on the wall.",
            Self::Presence => "Watching for people, for Ambient.",
            Self::PaintLight => "Following a light, for Paint.",
            Self::PaintHand => "Following a hand, for Paint.",
            Self::Shadows => "Watching for shadows, for a room effect.",
            Self::Beam => "Keeping the projector's light out of people's eyes.",
            Self::Zones => "Watching your zones and gestures.",
            Self::Corners => "Following a hand, to move corners.",
            Self::Game => "Following a hand or a light, for the game.",
            Self::Companion => "Following you, for the companion.",
            Self::CompanionView => "Showing the room to the companion.",
            Self::Program => "A program is using it, through the lab.",
            Self::Kept => "Kept open, as you asked.",
            Self::Ready => "Kept ready for the next use.",
        }
    }

    /// True for a feature that needs the camera by itself, rather than somebody who has just
    /// pressed a button to use it.
    #[must_use]
    pub const fn by_itself(self) -> bool {
        matches!(
            self,
            Self::Presence
                | Self::PaintLight
                | Self::PaintHand
                | Self::Shadows
                | Self::Beam
                | Self::Zones
                | Self::Game
                | Self::Companion
                | Self::CompanionView
        )
    }
}

impl CameraHub {
    /// The cameras sending pictures to lumap now, by the key each was opened by, whoever opened
    /// them: the hub's own and those shown as content.
    #[must_use]
    pub fn sending(&self) -> Vec<String> {
        camera::sending(self.backend.scope())
    }

    /// Sets who uses each camera now. A camera that is not in `users` has no known use.
    pub fn set_users(&mut self, users: Vec<(String, User)>) {
        self.users = users;
        self.users.sort();
        self.users.dedup();
    }

    /// Who uses the camera opened by `device`, as far as it is known.
    pub fn users_of<'a>(&'a self, device: &'a str) -> impl Iterator<Item = User> + 'a {
        self.users
            .iter()
            .filter(move |(key, _)| key == device)
            .map(|(_, user)| *user)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::camera_hub::Lent;
    use crate::live_input::camera::{open_source_with, CameraBackend, FakeCamera};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const NAME: &str = "Users camera (hub test)";

    fn until(mut done: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            if Instant::now() > deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }

    #[test]
    fn a_camera_that_is_turned_off_stops_for_everybody_until_it_is_turned_on() {
        let camera = Arc::new(FakeCamera::solid(NAME, 16, 9, [200, 10, 10, 255]));
        let mut hub = CameraHub::new(Arc::clone(&camera) as Arc<_>);
        let mut content = open_source_with(Arc::clone(&camera) as Arc<dyn CameraBackend>, NAME);
        let red = |f: Option<Arc<crate::Frame>>| f.is_some_and(|f| f.rgba[0] == 200);
        assert!(until(|| red(content.frame(0.0))));
        // The hub starts its stream on a thread of its own: wait until that start is over, so
        // no open the hub began before the camera is turned off can land after it.
        assert!(until(|| hub.ensure(NAME, Instant::now()).is_some()));
        assert_eq!(hub.sending(), [NAME]);

        hub.set_users(vec![
            (NAME.into(), User::Content),
            (NAME.into(), User::Content),
        ]);
        assert_eq!(hub.users_of(NAME).collect::<Vec<_>>(), [User::Content]);
        assert_eq!(hub.users_of("Another").count(), 0);

        let off = Lent {
            all: true,
            ..Lent::default()
        };
        hub.lend(off.clone());
        assert!(hub.sending().is_empty(), "at once, content too");
        let opened = camera.opens();
        for _ in 0..20 {
            hub.lend(off.clone());
            assert!(hub.ensure(NAME, Instant::now()).is_none());
            assert!(
                !red(content.frame(0.0)),
                "no picture of the room is left up"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(camera.opens(), opened, "nothing opens it meanwhile");

        hub.lend(Lent::default());
        assert!(until(|| hub.ensure(NAME, Instant::now()).is_some()));
        assert_eq!(hub.sending(), [NAME]);
    }
}
