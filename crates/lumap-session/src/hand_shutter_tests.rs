//! A webcam that can be set, a hand in front of it, and what becomes of the camera's settings
//! from the first picture to the last, whichever way that ends. The camera is made of numbers:
//! how much light it gets, its noise, and how far a hand smears at its exposure.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::camera::fakes::eventually;
use crate::hand_look::HandLook;
use lumap_sources::live_input::camera::{CameraControls, FakeControls};
use lumap_vision::fake_hand::{hand, Held as Shape};
use std::path::PathBuf;
use std::sync::Arc;

const CAM: &str = "Webcam (hand shutter test)";
const FRAME: Duration = Duration::from_millis(33);

/// The camera, the room and the hand.
struct World {
    controls: Arc<FakeControls>,
    shutter: HandShutter,
    dir: tempfile::TempDir,
    now: Instant,
    /// The light in the room, 1 for one in which the camera by itself makes a hand 120 bright.
    light: f64,
    /// How grainy a hand is without gain.
    noise: f64,
    /// How quickly the hand moves, in palms a second; `None` when there is none.
    hand: Option<f64>,
    /// How sharp the picture is with the lens held, 0.5 being what autofocus makes.
    held_lens: f64,
    leave: Option<Leave>,
    /// Whether the newest picture showed the hand.
    found: bool,
    seen: Seen,
}

/// Its longest exposure while it chooses that itself, 1/16 s: shorter with more light.
const ITSELF: i32 = -4;

impl World {
    fn new() -> Self {
        Self {
            controls: Arc::new(FakeControls::webcam()),
            shutter: HandShutter::default(),
            dir: tempfile::tempdir().unwrap(),
            now: Instant::now(),
            light: 1.0,
            noise: 1.0,
            hand: Some(0.0),
            held_lens: 0.5,
            leave: None,
            found: false,
            seen: Seen::default(),
        }
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("own.toml")
    }

    /// The picture the camera makes at the settings it has now, and what its worker reports.
    fn picture(&mut self) {
        let value = |kind| self.controls.real(kind).unwrap();
        let (exposure, lens) = (value(ControlKind::Exposure), value(ControlKind::Focus));
        let gain = 1.0 + f64::from(value(ControlKind::Gain).value) / 64.0;
        let time = if exposure.auto {
            2f64.powi(ITSELF) / self.light.max(1.0)
        } else {
            2f64.powi(exposure.value)
        };
        // The gain is at 64, twice its least, while the camera chooses its exposure itself.
        let own = (120.0f64 / 255.0).powf(2.2);
        let light = own * self.light * time / 2f64.powi(ITSELF) * gain / 2.0;
        let bright = 255.0 * light.min(1.0).powf(1.0 / 2.2);
        let grain = self.noise * gain;
        let speed = self.hand.unwrap_or(0.0);
        self.found = self.hand.is_some()
            && (45.0..250.0).contains(&bright)
            && grain < bright * 0.25
            && speed * time < 0.5;
        let look = HandLook {
            bright,
            grain,
            sharp: if lens.auto { 0.5 } else { self.held_lens },
            sure: 0.9,
            speed,
        };
        let pose = hand(Shape::Open, lumap_core::Vec2::new(300.0, 200.0), 60.0, 1);
        self.seen = Seen {
            camera: CAM.into(),
            hands: self.found.then_some(pose).into_iter().collect(),
            look: Look {
                hand: self.found.then_some(look),
                level: bright * 0.6,
                bands: 0.0,
            },
            size: (640, 360),
            at: Some(self.now),
            changed: Some(self.now),
            ..Seen::default()
        };
    }

    /// One frame, in which the camera sends a picture when `sends`.
    fn frame(&mut self, sends: bool) {
        self.now += FRAME;
        if sends {
            self.picture();
        }
        let watched = Watched {
            device: CAM,
            seen: &self.seen,
            delay: Duration::from_millis(100),
        };
        let (controls, file) = (Arc::clone(&self.controls), self.file());
        let open = |device: &str| {
            let controls: Arc<dyn CameraControls> = controls;
            Some(Keeper::start(controls, device, file))
        };
        self.shutter.tick(Some(watched), self.leave, open, self.now);
        // This clock runs faster than the camera's thread, so its answers are waited for.
        if self.shutter.asked.is_some() {
            if let Some(keeper) = &mut self.shutter.keeper {
                keeper.wait();
            }
        }
    }

    fn run(&mut self, long: Duration) {
        let end = self.now + long;
        while self.now < end {
            self.frame(true);
        }
    }

    /// Runs until the camera stands as `done` says, for ten seconds at most.
    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        let end = self.now + Duration::from_secs(10);
        while !done(self) {
            assert!(self.now < end, "still {:?}", self.shutter.stands());
            self.frame(true);
        }
    }

    fn held(&self) -> Option<i32> {
        match self.shutter.stands() {
            HandCamera::Held(at) => Some(at),
            _ => None,
        }
    }

    /// Follows a still hand until the camera is held.
    fn hold(&mut self) -> i32 {
        self.until(|w| w.held().is_some());
        self.held().unwrap()
    }

    fn is(&self, kind: ControlKind) -> (i32, bool) {
        let c = self.controls.real(kind).unwrap();
        (c.value, c.auto)
    }

    /// Whether the camera has the settings it came with, and nothing is left to put back.
    fn has_its_own(&self) -> bool {
        self.is(ControlKind::Exposure) == (-4, true)
            && self.is(ControlKind::Gain) == (64, false)
            && self.is(ControlKind::Focus) == (60, true)
            && self.is(ControlKind::WhiteBalance) == (4600, true)
            && !self.file().exists()
    }

    fn sets(&self) -> usize {
        self.controls.sets().len()
    }
}

#[test]
fn a_hand_that_smears_gets_a_shorter_exposure_and_is_followed() {
    let mut w = World::new();
    // A quick hand is lost in the camera's own exposure.
    w.hand = Some(30.0);
    w.run(Duration::from_secs(2));
    assert!(!w.found);
    assert_eq!(w.sets(), 0, "nothing is touched before a hand was seen");

    w.hand = Some(0.0);
    w.until(|w| w.sets() > 0);
    let began = w.now;
    assert_eq!(w.hold(), -7);
    assert!(
        w.now - began < Duration::from_secs(4),
        "{:?}",
        w.now - began
    );
    assert_eq!(w.is(ControlKind::Exposure), (-7, false));
    assert!(w.is(ControlKind::Gain).0 > 64, "gain makes up for it");
    assert_eq!(w.is(ControlKind::Focus), (60, false), "the lens is held");
    assert!(w.is(ControlKind::WhiteBalance).1, "that is not in the way");
    assert!(w.file().is_file(), "its own settings are on the disk");
    let told = w.shutter.words().unwrap();
    assert!(told.contains("1/128"), "{told}");

    w.hand = Some(30.0);
    w.run(Duration::from_secs(2));
    assert!(w.found, "the same quick hand is followed now");
}

#[test]
fn the_camera_has_its_own_settings_back_in_every_ending() {
    type Ending = fn(&mut World);
    let endings: [(&str, Ending); 7] = [
        ("hands are not followed any more", |w| {
            w.shutter.tick(None, None, |_| None, w.now);
        }),
        ("it is switched off", |w| {
            w.leave = Some(Leave::Off);
            w.frame(true);
        }),
        ("a scan starts", |w| {
            w.leave = Some(Leave::Scan);
            w.frame(true);
        }),
        ("a film starts", |w| {
            w.leave = Some(Leave::Film);
            w.frame(true);
        }),
        ("the camera sends nothing new", |w| {
            for _ in 0..60 {
                w.frame(false);
            }
        }),
        ("nobody is there", |w| {
            w.hand = None;
            w.run(NOBODY + Duration::from_secs(1));
        }),
        ("lumap closes", |w| w.shutter = HandShutter::default()),
    ];
    for (name, end) in endings {
        // Once it is held, and in the middle of the search.
        for held in [true, false] {
            let mut w = World::new();
            if held {
                w.hold();
            } else {
                w.until(|w| !w.is(ControlKind::Exposure).1);
                assert_eq!(w.held(), None);
            }
            end(&mut w);
            assert!(eventually(|| w.has_its_own()), "{name}, held: {held}");
            assert_eq!(w.held(), None, "{name}");
        }
    }
}

#[test]
fn after_a_scan_the_hand_has_the_short_exposure_again() {
    let mut w = World::new();
    w.hold();
    w.leave = Some(Leave::Scan);
    w.run(Duration::from_secs(5));
    assert!(eventually(|| w.has_its_own()));
    assert_eq!(w.shutter.stands(), HandCamera::Left(Leave::Scan));
    let sets = w.sets();
    w.run(Duration::from_secs(5));
    assert_eq!(w.sets(), sets, "the scan has the camera to itself");
    w.leave = None;
    assert_eq!(w.hold(), -7);
    // The lens, the gain and the exposure, once each: it knows what it found.
    assert_eq!(w.sets() - sets, 3);
}

#[test]
fn a_picture_that_changes_on_the_wall_never_makes_the_camera_pump() {
    let mut w = World::new();
    w.hold();
    let sets = w.sets();
    // Three minutes of a show that lights the hand from a tenth to three times as much, a
    // scene lasting up to seven seconds, the longest of them dark.
    let scenes = [0.1, 3.0, 0.5, 1.0, 0.1, 2.0, 0.3, 1.5];
    for (i, light) in scenes.iter().cycle().take(48).enumerate() {
        w.light = *light;
        w.run(Duration::from_millis(500 + 1300 * (i as u64 % 6)));
        w.light = 1.0;
        w.run(FRAME);
    }
    assert_eq!(w.sets(), sets);
    assert!(w.held().is_some());
}

#[test]
fn light_that_stays_another_sets_it_anew_and_seldom() {
    let mut w = World::new();
    w.hold();
    let before = w.is(ControlKind::Gain).0;
    let sets = w.sets();
    w.light = 5.0;
    w.run(LONG.saturating_sub(Duration::from_secs(1)));
    assert_eq!(w.sets(), sets, "it may pass");
    w.run(Duration::from_secs(8));
    assert!(w.held().is_some(), "{:?}", w.shutter.stands());
    assert!(w.is(ControlKind::Gain).0 < before, "there is light now");

    // A light that somebody turns on and off all evening is not followed up and down.
    let searches = |w: &World| {
        let back = |s: &&(ControlKind, i32, bool)| s.0 == ControlKind::Exposure && s.2;
        w.controls.sets().iter().filter(back).count()
    };
    let so_far = searches(&w);
    for i in 0..40 {
        w.light = if i % 2 == 0 { 1.0 } else { 5.0 };
        w.run(Duration::from_secs(15));
    }
    let more = searches(&w) - so_far;
    assert!((1..=6).contains(&more), "{more} in ten minutes");
}

#[test]
fn a_room_too_dark_for_it_says_so_and_keeps_the_camera_as_it_is() {
    let mut w = World::new();
    (w.light, w.noise) = (0.18, 4.0);
    w.until(|w| w.shutter.too_dark());
    assert!(eventually(|| w.has_its_own()));
    assert!(w.shutter.words().unwrap().contains("Turn on a light"));
    let sets = w.sets();
    w.run(PAUSE.saturating_sub(Duration::from_secs(12)));
    assert_eq!(w.sets(), sets, "it does not try again and again");
    assert!(w.found, "a slow hand is still followed");
    // With the light on it does not wait for the rest of the pause.
    (w.light, w.noise) = (1.0, 1.0);
    w.run(LONG + Duration::from_secs(1));
    w.hold();
}

#[test]
fn a_hand_that_leaves_in_the_middle_is_not_blamed_on_the_exposure() {
    let mut w = World::new();
    w.light = 2.0;
    w.until(|w| !w.is(ControlKind::Exposure).1);
    w.hand = None;
    w.until(|w| w.shutter.stands() == HandCamera::Waiting);
    assert!(eventually(|| w.has_its_own()));
    w.run(Duration::from_secs(5));
    assert!(w.has_its_own());
    w.hand = Some(0.0);
    assert_eq!(w.hold(), -7);
}

#[test]
fn a_lens_that_is_softer_held_stays_with_autofocus() {
    let mut w = World::new();
    w.held_lens = 0.3;
    assert_eq!(w.hold(), -7);
    assert_eq!(w.is(ControlKind::Focus), (60, true));
}

#[test]
fn cameras_that_cannot_be_set_or_do_not_follow_are_left_alone() {
    // A phone.
    let mut w = World::new();
    w.picture();
    for _ in 0..60 {
        w.now += FRAME;
        w.picture();
        let watched = Watched {
            device: CAM,
            seen: &w.seen,
            delay: Duration::ZERO,
        };
        w.shutter.tick(Some(watched), None, |_| None, w.now);
    }
    assert_eq!(w.shutter.stands(), HandCamera::Cannot);
    assert!(w.shutter.words().unwrap().contains("webcams on Windows"));

    // One that has nothing to set.
    let mut w = World::new();
    w.controls.refuse(Some("no such thing"));
    w.until(|w| w.shutter.stands() == HandCamera::Refused);
    assert_eq!(w.sets(), 0);

    // One that says yes, and whose picture stays as it was.
    let mut w = World::new();
    w.controls.go_deaf();
    w.until(|w| w.shutter.stands() == HandCamera::Same);
    assert!(eventually(|| !w.file().exists()));
}

#[test]
fn a_camera_that_is_pulled_out_gets_its_settings_when_it_is_back() {
    let mut w = World::new();
    w.hold();
    w.controls.refuse(Some("the camera is not connected"));
    for _ in 0..60 {
        w.frame(false);
    }
    assert!(eventually(|| w.shutter.returned() == Some(Returned::Later)));
    assert!(w.file().is_file(), "what it had is not forgotten");
    assert!(w.shutter.words().unwrap().contains("tries again"));
    w.controls.refuse(None);
    w.hold();
    w.shutter.let_go();
    assert!(eventually(|| w.has_its_own()));
}

#[test]
fn who_comes_before_hands_is_decided_in_one_place() {
    let rule = |users: &[User]| leave_alone(true, false, false, users.iter().copied());
    assert_eq!(leave_alone(false, true, true, []), Some(Leave::Off));
    assert_eq!(leave_alone(true, true, true, []), Some(Leave::Scan));
    assert_eq!(leave_alone(true, false, true, []), Some(Leave::Film));
    // The others only watch, and see as well as before.
    let watch = [
        User::PaintHand,
        User::Presence,
        User::Zones,
        User::Shadows,
        User::Game,
        User::Companion,
        User::Preview,
        User::Kept,
    ];
    assert_eq!(rule(&watch), None);
    for (user, why) in [
        (User::Scan, Leave::Scan),
        (User::Studio, Leave::Scan),
        (User::Recording, Leave::Film),
        (User::RecordingSoon, Leave::Film),
        (User::Content, Leave::OnTheWall),
        (User::Borrow, Leave::Colour),
        (User::Beam, Leave::Eyes),
    ] {
        assert_eq!(rule(&[User::PaintHand, user]), Some(why));
        assert!(HandCamera::Left(why).words().is_some());
    }
}
