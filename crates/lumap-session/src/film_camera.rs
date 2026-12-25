//! The camera set for a film: dark enough that the wall keeps its colours.
//!
//! A webcam left to itself sets its exposure by the dark room, and the projection comes out
//! white. A [`Setter`] turns its gain down and shortens its exposure a step at a time until the
//! lit wall is no longer burnt out in the picture (`lumap_sources::recorder::exposure`), and
//! holds that for as long as it is kept. The camera's own values go back when it is dropped, and
//! after a crash when lumap next starts: that is [`crate::camera::keep`], the scan's own way.
//!
//! What suited a camera is remembered for its next film ([`FilmCamera`]). While a film holds a
//! camera ([`holds`]) its values win: whatever else sets cameras leaves this one alone.

use crate::camera::keep::Keeper;
use lumap_sources::live_input::camera::{CameraControls, Control, ControlKind};
use lumap_sources::recorder::exposure::{Exposure, Verdict};
use lumap_sources::Frame;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The shortest exposure tried, as a power of two of a second: 1/64 s, the scan's own limit. A
/// shorter one catches less than one picture of a projector, which leaves bands in the film.
const SHORTEST: i32 = -6;
/// The longest: 1/16 s. A longer one makes the camera send fewer pictures.
const LONGEST: i32 = -4;
/// The camera's lag while it has not been measured.
const UNKNOWN_LAG: Duration = Duration::from_millis(600);
/// How long after the lag a change has reached the picture whole.
const REACHED: Duration = Duration::from_millis(500);
/// How long the camera may take over one question: its helper starts with the first, and another
/// use of the camera may still be putting things back.
const SILENT: Duration = Duration::from_secs(20);
/// How long something lit is waited for: a cue may be dark for a moment.
const LIT_WAIT: Duration = Duration::from_secs(5);

/// What lumap knows of a camera for the film.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilmCamera {
    /// Its bigger picture was tried: `size` is what came of that.
    pub tried: bool,
    /// The size the film is made from, when it is not the usual one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<(u32, u32)>,
    /// What it is set to while it films, when it is set at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Values>,
}

/// What a camera is set to while it films.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    /// The exposure, as a power of two of a second.
    pub exposure: i32,
    /// The gain, on a camera that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<i32>,
}

/// Why the camera is not set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unset {
    /// It has no exposure that lumap can reach.
    Nothing,
    /// It refused.
    Refused,
    /// It did not answer in time.
    Silent,
    /// Nothing lit was in its picture to set it by.
    Dark,
}

impl Unset {
    /// The reason, in a sentence.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Nothing => "lumap cannot set this camera.",
            Self::Refused => "The camera did not take the setting, so it is as it was.",
            Self::Silent => "The camera did not answer in time, so it is left as it was.",
            Self::Dark => {
                "Nothing lit is in the camera's picture. Put the brightest part of the show on \
                 the wall, then try again."
            }
        }
    }
}

/// How far a [`Setter`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Went {
    /// Still at it.
    Busy,
    /// The camera is set and held. What the wall looks like then, when it was measured: still
    /// burnt out when the camera could not go lower.
    Set(Values, Option<Exposure>),
    /// It is as it was, and why.
    Not(Unset),
}

/// The cameras a film holds now.
static HELD: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// True while a film sets the camera opened by `device`, or holds it: nothing else may set it.
#[must_use]
pub fn holds(device: &str) -> bool {
    HELD.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(device)
}

/// Sets one camera for the film and holds it, until this is dropped.
pub struct Setter {
    keeper: Keeper,
    device: String,
    /// Nothing is searched: these are set.
    known: Option<Values>,
    exposure: Option<Control>,
    gain: Option<Control>,
    /// What it is set to now.
    at: Values,
    /// The shortest exposure that burnt the wall.
    burns: Option<i32>,
    /// Changes still to make before the next look.
    changes: VecDeque<(ControlKind, i32)>,
    /// Since when an answer is due.
    asked: Option<Instant>,
    /// From when the picture shows the last change.
    ready: Instant,
    settles: Duration,
    went: Went,
}

impl Setter {
    /// Looks for the values that keep the wall's colours, from what the camera has now. Its own
    /// are kept at `path`; `lag` is how far its picture runs behind.
    pub fn find(
        controls: Arc<dyn CameraControls>,
        device: &str,
        path: PathBuf,
        lag: Option<Duration>,
        now: Instant,
    ) -> Self {
        HELD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(device.to_string());
        Self {
            keeper: Keeper::start(controls, device, path),
            device: device.to_string(),
            known: None,
            exposure: None,
            gain: None,
            at: Values::default(),
            burns: None,
            changes: VecDeque::new(),
            asked: Some(now),
            ready: now,
            settles: lag.unwrap_or(UNKNOWN_LAG) + REACHED,
            went: Went::Busy,
        }
    }

    /// Sets the camera to `values`, which suited it before.
    pub fn hold(
        controls: Arc<dyn CameraControls>,
        device: &str,
        path: PathBuf,
        values: Values,
        now: Instant,
    ) -> Self {
        let mut setter = Self::find(controls, device, path, None, now);
        setter.known = Some(values);
        setter
    }

    /// The camera it sets.
    #[must_use]
    pub fn device(&self) -> &str {
        &self.device
    }

    /// How far it is.
    #[must_use]
    pub const fn went(&self) -> Went {
        self.went
    }

    /// Goes on, a step at most: call it every frame. `picture` is the newest of the projection,
    /// asked for only when it is to be looked at.
    pub fn tick(&mut self, picture: impl FnOnce() -> Option<Arc<Frame>>, now: Instant) -> Went {
        if self.went != Went::Busy {
            return self.went;
        }
        if let Some(asked) = self.asked {
            match self.keeper.poll() {
                Some(Ok(answer)) => {
                    self.asked = None;
                    self.answered(&answer, now);
                }
                Some(Err(why)) => {
                    log::warn!("the camera is not set for the film: {why}");
                    self.stop(Unset::Refused);
                }
                None if now.saturating_duration_since(asked) >= SILENT => self.stop(Unset::Silent),
                None => {}
            }
        } else if let Some((kind, value)) = self.changes.pop_front() {
            self.keeper.set(kind, value, false);
            self.asked = Some(now);
        } else if self.known.is_some() {
            self.went = Went::Set(self.at, None);
        } else if now >= self.ready {
            match picture().and_then(|p| Exposure::of(&p)) {
                Some(seen) => self.judge(seen),
                None if now.saturating_duration_since(self.ready) >= LIT_WAIT => {
                    self.stop(Unset::Dark);
                }
                None => {}
            }
        }
        self.went
    }

    /// The camera said what it has, or what a change made of it.
    fn answered(&mut self, answer: &[Control], now: Instant) {
        self.ready = now + self.settles;
        let of = |kind| answer.iter().copied().find(|c| c.kind == kind);
        if self.exposure.is_some() {
            if let Some(exposure) = of(ControlKind::Exposure) {
                self.at.exposure = exposure.value;
            }
            if let Some(gain) = of(ControlKind::Gain) {
                self.at.gain = Some(gain.value);
            }
            return;
        }
        let settable = |c: &Control| c.can_manual;
        let Some(exposure) = of(ControlKind::Exposure).filter(settable) else {
            self.stop(Unset::Nothing);
            return;
        };
        self.exposure = Some(exposure);
        self.gain = of(ControlKind::Gain).filter(settable);
        let (first, gain) = match self.known {
            Some(values) => (values.exposure, values.gain),
            None => (exposure.value.clamp(SHORTEST, LONGEST), None),
        };
        // Gain only makes a bright wall brighter and a dark room noisy: it goes to its least.
        if let Some(has) = self.gain {
            let least = has.nearest(gain.unwrap_or(has.min));
            self.changes.push_back((ControlKind::Gain, least));
        }
        self.try_exposure(first);
    }

    fn try_exposure(&mut self, value: i32) {
        if let Some(has) = self.exposure {
            let value = has.nearest(value);
            self.at.exposure = value;
            self.changes.push_back((ControlKind::Exposure, value));
        }
    }

    /// Goes a step darker or brighter by what the wall looks like now, or is done.
    fn judge(&mut self, seen: Exposure) {
        let at = self.at.exposure;
        let (least, most) = self
            .exposure
            .map_or((at, at), |c| (c.min.max(SHORTEST), c.max.min(LONGEST)));
        let next = match seen.verdict() {
            Verdict::Good => None,
            Verdict::Burnt => {
                self.burns = Some(self.burns.map_or(at, |b| b.min(at)));
                Some(at - 1).filter(|v| *v >= least)
            }
            Verdict::Dim => {
                // Never up to one that burnt: dim keeps its colours, white does not.
                Some(at + 1).filter(|v| *v <= most && self.burns.is_none_or(|b| *v < b))
            }
        };
        match next {
            Some(value) => self.try_exposure(value),
            None => self.went = Went::Set(self.at, Some(seen)),
        }
    }

    fn stop(&mut self, why: Unset) {
        self.went = Went::Not(why);
        self.changes.clear();
        self.keeper.give_back();
        self.let_go();
    }

    fn let_go(&self) {
        HELD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.device);
    }
}

impl Drop for Setter {
    /// The camera's own values go back (its [`Keeper`] does that).
    fn drop(&mut self) {
        self.let_go();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_sources::live_input::camera::FakeControls;

    /// What the camera sees of a wall in four colours: `light` is how bright the wall is at
    /// 1/16 s with no gain.
    fn wall(controls: &FakeControls, light: f64) -> Arc<Frame> {
        let of = |kind| controls.real(kind).unwrap().value;
        let stops = f64::from(of(ControlKind::Exposure) - LONGEST);
        let bright = light * stops.exp2() * (1.0 + f64::from(of(ControlKind::Gain)) / 64.0);
        let level = |share: f64| (bright * share).clamp(0.0, 255.0) as u8;
        Arc::new(Frame::from_fn(80, 40, |x, _| {
            let [r, g, b] = [
                [1.0, 0.9, 0.8],
                [1.0, 0.3, 0.2],
                [0.2, 0.4, 1.0],
                [0.3, 1.0, 0.3],
            ][(x / 20) as usize];
            [level(r), level(g), level(b), 255]
        }))
    }

    /// Ticks `setter` until it is done, on a clock of its own.
    fn run(
        setter: &mut Setter,
        mut now: Instant,
        picture: impl Fn() -> Option<Arc<Frame>>,
    ) -> Went {
        for _ in 0..500 {
            if setter.asked.is_some() {
                setter.keeper.wait();
            }
            now += Duration::from_millis(200);
            let went = setter.tick(&picture, now);
            if went != Went::Busy {
                return went;
            }
        }
        panic!("the camera was never set");
    }

    /// Waits until the camera has its own values back.
    fn returned(controls: &FakeControls, own: &[Control]) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while controls.list().unwrap() != own {
            assert!(Instant::now() < deadline, "{:?}", controls.list());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_burnt_wall_gets_its_colours_back_and_the_camera_its_own_values_afterwards() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("camera.toml");
        let camera = Arc::new(FakeControls::webcam());
        let own = camera.list().unwrap();
        // By itself, with its gain, the camera burns it: 900 is far over white.
        assert_eq!(
            Exposure::of(&wall(&camera, 900.0)).unwrap().verdict(),
            Verdict::Burnt
        );
        let name = "webcam (film camera test)";
        let now = Instant::now();
        let mut setter = Setter::find(Arc::clone(&camera) as Arc<_>, name, path.clone(), None, now);
        assert!(holds(name) && !holds("another"));
        let went = run(&mut setter, now, || Some(wall(&camera, 900.0)));
        let Went::Set(values, Some(seen)) = went else {
            panic!("{went:?}");
        };
        assert_eq!(seen.verdict(), Verdict::Good);
        // 900, 450, then 225 at 1/64 s.
        assert_eq!((values.exposure, values.gain), (-6, Some(0)));
        assert_eq!(camera.real(ControlKind::Exposure).unwrap().value, -6);
        assert!(!camera.real(ControlKind::Exposure).unwrap().auto);
        // The film is over.
        drop(setter);
        assert!(!holds(name));
        returned(&camera, &own);

        // The next film is set at once, with nothing to look at.
        let mut again = Setter::hold(Arc::clone(&camera) as Arc<_>, name, path, values, now);
        assert_eq!(run(&mut again, now, || None), Went::Set(values, None));
        assert_eq!(camera.real(ControlKind::Exposure).unwrap().value, -6);
        assert_eq!(camera.real(ControlKind::Gain).unwrap().value, 0);
        drop(again);
        returned(&camera, &own);
    }

    #[test]
    fn a_wall_too_bright_for_the_camera_says_so_and_a_good_one_is_left_bright() {
        let dir = tempfile::tempdir().unwrap();
        let now = Instant::now();
        let camera = Arc::new(FakeControls::webcam());
        let path = dir.path().join("bright.toml");
        let mut setter = Setter::find(
            Arc::clone(&camera) as Arc<_>,
            "bright (film test)",
            path,
            None,
            now,
        );
        let went = run(&mut setter, now, || Some(wall(&camera, 9000.0)));
        assert!(
            matches!(went, Went::Set(v, Some(e))
                if v.exposure == SHORTEST && e.verdict() == Verdict::Burnt),
            "{went:?}"
        );
        // Only the gain was too much: the exposure stays, and the film as bright as it can be.
        let camera = Arc::new(FakeControls::webcam());
        let path = dir.path().join("gain.toml");
        let mut setter = Setter::find(
            Arc::clone(&camera) as Arc<_>,
            "gain (film test)",
            path,
            None,
            now,
        );
        let went = run(&mut setter, now, || Some(wall(&camera, 240.0)));
        assert!(
            matches!(went, Went::Set(v, _) if v.exposure == -4),
            "{went:?}"
        );
    }

    #[test]
    fn a_camera_with_nothing_to_set_or_nothing_to_see_is_left_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let now = Instant::now();
        let bare = Arc::new(FakeControls::new(Vec::new()));
        let path = dir.path().join("bare.toml");
        let mut setter = Setter::find(
            Arc::clone(&bare) as Arc<_>,
            "bare (film test)",
            path,
            None,
            now,
        );
        assert_eq!(run(&mut setter, now, || None), Went::Not(Unset::Nothing));
        assert!(!holds("bare (film test)"));
        let camera = Arc::new(FakeControls::webcam());
        let own = camera.list().unwrap();
        let path = dir.path().join("dark.toml");
        let mut setter = Setter::find(
            Arc::clone(&camera) as Arc<_>,
            "dark (film test)",
            path,
            None,
            now,
        );
        assert_eq!(run(&mut setter, now, || None), Went::Not(Unset::Dark));
        returned(&camera, &own);
    }
}
