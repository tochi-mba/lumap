//! Watching a running camera that is stuck: its stream goes on sending one and the same picture
//! (a phone webcam does that), or sends no more pictures without ever ending. `Stuck` looks
//! at a stream on every frame it is wanted and says when to open it afresh, which is often all
//! it takes. Until then nobody may take its picture for the room as it is now.

use crate::live_input::camera::CameraStream;
use crate::Frame;
use std::time::{Duration, Instant};

/// Consecutive identical pictures it takes to call a stream frozen, over [`STUCK`] or longer:
/// a still room in a strongly compressed stream repeats a picture for a second or so.
pub const FROZEN_FRAMES: u32 = 30;
/// How long a stream may repeat one picture, or send none, before it counts as stuck.
pub const STUCK: Duration = Duration::from_secs(3);
/// How long a stream just opened may take over its first picture.
const FIRST_PICTURE: Duration = Duration::from_secs(10);
/// How long after opening a stream afresh it is left before that is tried again. It doubles
/// each time up to [`SLOWEST`], and starts over once the camera has been well for a while.
/// Camera content's quiet watch backs off with the same pauses
/// ([`crate::live_input::camera::Pause::went_quiet`]).
pub(crate) const FIRST_WAIT: Duration = Duration::from_secs(8);
pub(crate) const SLOWEST: Duration = Duration::from_mins(1);
/// How long the trouble shows before the stream is opened afresh, so that whoever looks at the
/// camera is told what happened to it.
const TOLD: Duration = Duration::from_millis(250);

/// What a stream stopped for repeating one picture says of itself.
pub const WENT_STILL: &str =
    "the camera is frozen on one picture. lumap is starting it again by itself";
/// What a stream stopped for sending nothing says of itself.
pub const WENT_QUIET: &str =
    "the camera has stopped sending pictures. lumap is starting it again by itself";

/// What is wrong with a stream that has not ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trouble {
    /// The same picture again and again.
    Frozen,
    /// No new pictures.
    Quiet,
}

impl Trouble {
    /// What to say of it.
    pub(super) const fn words(self) -> &'static str {
        match self {
            Self::Frozen => WENT_STILL,
            Self::Quiet => WENT_QUIET,
        }
    }
}

/// How a stream has been doing.
#[derive(Debug, Clone, Default)]
pub(super) struct Stuck {
    /// The stream's frame count when it was last looked at, and when that last grew.
    seen: u64,
    new_at: Option<Instant>,
    /// The last picture, how often it came in a row, and since when.
    picture: Option<u64>,
    same: u32,
    same_since: Option<Instant>,
    /// What is wrong now, and since when that is known.
    trouble: Option<(Trouble, Instant)>,
    /// The picture has not changed for long enough to be frozen, whether or not that is taken
    /// for a fault.
    unchanging: bool,
    /// The picture the stream was stuck on when it was opened afresh. Coming back with that very
    /// picture, the camera is taken to look at something that really does not change.
    before: Option<u64>,
    /// It was opened afresh for sending nothing, and has sent nothing since.
    waiting: bool,
    /// When it was last opened afresh, and how long to leave it from then.
    restarted: Option<Instant>,
    wait: Duration,
}

impl Stuck {
    /// Looks at `stream` and returns the trouble it has to be opened afresh for, when it is time
    /// to. `blank` is a picture with nothing on it, which is [`super::dark`]'s to judge. A
    /// camera that gives its picture only `once` is never opened afresh
    /// ([`crate::live_input::camera::gives_picture_once`]).
    pub(super) fn look(
        &mut self,
        stream: &dyn CameraStream,
        blank: bool,
        once: bool,
        now: Instant,
    ) -> Option<Trouble> {
        let new_at = *self.new_at.get_or_insert(now);
        let seen = stream.frames_seen();
        let found = if seen == self.seen {
            let patience = if seen == 0 { FIRST_PICTURE } else { STUCK };
            if now.saturating_duration_since(new_at) >= patience {
                Some(Trouble::Quiet)
            } else {
                self.trouble.map(|(t, _)| t)
            }
        } else {
            (self.seen, self.new_at, self.waiting) = (seen, Some(now), false);
            if let Some(picture) = stream.latest().filter(|_| !blank) {
                self.compare(hash_frame(&picture), now);
            } else {
                (self.picture, self.same, self.unchanging) = (None, 0, false);
            }
            (self.unchanging && self.before != self.picture).then_some(Trouble::Frozen)
        };
        let known = self.trouble;
        self.trouble = found.map(|t| (t, known.filter(|k| k.0 == t).map_or(now, |k| k.1)));
        let (trouble, since) = self.trouble.filter(|_| !once)?;
        let due = now.saturating_duration_since(since) >= TOLD
            && self
                .restarted
                .is_none_or(|at| now.saturating_duration_since(at) >= self.wait);
        due.then(|| {
            self.restarted = Some(now);
            self.wait = (self.wait * 2).clamp(FIRST_WAIT, SLOWEST);
            self.before = self.picture;
            self.waiting = trouble == Trouble::Quiet;
            trouble
        })
    }

    /// Takes in the next picture.
    fn compare(&mut self, picture: u64, now: Instant) {
        if self.picture != Some(picture) {
            let first = self.picture.is_none();
            (self.picture, self.same, self.same_since) = (Some(picture), 1, Some(now));
            self.unchanging = false;
            if !first {
                self.before = None;
                let well = |at| now.saturating_duration_since(at) >= self.wait;
                if self.restarted.is_some_and(well) {
                    (self.restarted, self.wait) = (None, Duration::ZERO);
                }
            }
            return;
        }
        self.same = self.same.saturating_add(1);
        let long = self
            .same_since
            .is_some_and(|since| now.saturating_duration_since(since) >= STUCK);
        self.unchanging = self.same >= FROZEN_FRAMES && long;
    }

    /// The stream it watched is gone: the next one is watched from its first picture.
    pub(super) fn forget(&mut self) {
        (self.seen, self.new_at, self.trouble) = (0, None, None);
        (self.picture, self.same, self.unchanging) = (None, 0, false);
    }

    /// What is wrong, if anything is.
    pub(super) fn trouble(&self) -> Option<Trouble> {
        self.trouble
            .map(|(trouble, _)| trouble)
            .or_else(|| self.waiting.then_some(Trouble::Quiet))
    }

    /// Number of consecutive identical pictures so far.
    pub(super) const fn same_frames(&self) -> u32 {
        self.same
    }

    /// True while the picture says nothing of the room as it is now: none has come, or it is
    /// always the same one, down to the last bit. A real camera's noise changes every picture,
    /// so even one that is taken to look at something still is not believed here.
    pub(super) fn blind(&self) -> bool {
        self.seen == 0 || self.unchanging || self.trouble().is_some()
    }
}

fn hash_frame(frame: &Frame) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in frame
        .width
        .to_le_bytes()
        .into_iter()
        .chain(frame.height.to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    // Sample across the buffer smoothly while visiting every byte on typical webcam frames,
    // staying fast even on 4K frames.
    let step = (frame.rgba.len() / 8192).max(1);
    for &b in frame.rgba.iter().step_by(step) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= frame.rgba.len() as u64;
    h
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{CameraHub, CameraStatus};
    use super::*;
    use crate::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// A camera whose pictures change while `moving` is set and repeat while it is not.
    struct Rig {
        name: &'static str,
        camera: Arc<FakeCamera>,
        moving: Arc<AtomicBool>,
        hub: CameraHub,
        start: Instant,
    }

    impl Rig {
        fn new(name: &'static str) -> Self {
            let moving = Arc::new(AtomicBool::new(true));
            let moves = Arc::clone(&moving);
            let camera = Arc::new(FakeCamera::stepped(
                vec![CameraInfo::new(name, name)],
                Arc::new(move |n| {
                    let level = if moves.load(Ordering::Acquire) {
                        100 + (n % 50) as u8
                    } else {
                        90
                    };
                    Frame::solid(8, 4, [level, 90, 90, 255])
                }),
            ));
            let hub = CameraHub::new(Arc::clone(&camera) as Arc<dyn CameraBackend>);
            Self {
                name,
                camera,
                moving,
                hub,
                start: Instant::now(),
            }
        }

        /// The app's frames from `from` to `to`, in tenths of a second, with a new picture on
        /// each when `pictures`. An attempt to open the camera is waited for.
        fn run(&mut self, from: u64, to: u64, pictures: bool) {
            for tenth in from..to {
                if pictures {
                    self.camera.advance();
                }
                let at = self.start + Duration::from_millis(tenth * 100);
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    self.hub.ensure(self.name, at);
                    self.hub.tick();
                    let opening = self.hub.wanted.iter().any(|w| w.camera.opening());
                    if !opening {
                        break;
                    }
                    assert!(Instant::now() < deadline, "it never opened");
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }

        fn status(&self) -> CameraStatus {
            self.hub.status_for(self.name)
        }
    }

    #[test]
    fn a_camera_that_repeats_one_picture_is_not_believed_and_is_started_again() {
        let mut rig = Rig::new("Phone that freezes (stuck test)");
        rig.run(0, 20, true);
        assert!(rig.hub.seeing(rig.name));
        rig.moving.store(false, Ordering::Release);
        // Two and a half seconds of one picture is a still room in a compressed stream.
        rig.run(20, 45, true);
        assert!(rig.hub.seeing(rig.name) && rig.camera.opens() == 1);
        rig.run(45, 51, true);
        assert!(!rig.hub.seeing(rig.name), "{:?}", rig.status());
        rig.run(51, 70, true);
        assert_eq!(rig.camera.opens(), 2, "started again within five seconds");
        // It moves again: believed at once.
        rig.moving.store(true, Ordering::Release);
        rig.run(70, 80, true);
        assert!(rig.hub.seeing(rig.name));
        assert!(matches!(rig.status(), CameraStatus::On { .. }));
    }

    #[test]
    fn a_camera_that_comes_back_with_the_same_picture_is_left_alone_and_still_not_believed() {
        let mut rig = Rig::new("Camera on a test card (stuck test)");
        rig.moving.store(false, Ordering::Release);
        rig.run(0, 400, true);
        assert_eq!(rig.camera.opens(), 2, "tried once, and not over and over");
        assert!(matches!(rig.status(), CameraStatus::On { .. }));
        assert!(!rig.hub.seeing(rig.name));
    }

    #[test]
    fn a_camera_that_goes_silent_is_started_again_ever_less_often() {
        let mut rig = Rig::new("Phone that goes silent (stuck test)");
        rig.run(0, 20, true);
        rig.run(20, 52, false);
        assert!(!rig.hub.seeing(rig.name));
        rig.run(52, 70, false);
        assert_eq!(rig.camera.opens(), 2, "started again within five seconds");
        assert!(
            matches!(rig.status(), CameraStatus::Failed(why) if why == WENT_QUIET),
            "{:?}",
            rig.status()
        );
        // Nothing comes from the fresh stream either: the next ones are further apart.
        rig.run(70, 160, false);
        assert_eq!(rig.camera.opens(), 3);
        rig.run(160, 260, false);
        assert_eq!(rig.camera.opens(), 3);
        rig.run(260, 330, true);
        assert!(rig.hub.seeing(rig.name));
        assert!(matches!(rig.status(), CameraStatus::On { .. }));
    }

    #[test]
    fn an_action_camera_is_never_started_again_for_it() {
        let mut rig = Rig::new("actioncam://127.0.0.6:8080");
        rig.moving.store(false, Ordering::Release);
        rig.run(0, 200, true);
        assert!(matches!(rig.status(), CameraStatus::Frozen { .. }));
        rig.run(200, 300, false);
        assert_eq!(rig.camera.opens(), 1);
        assert!(!rig.hub.seeing(rig.name));
    }
}
