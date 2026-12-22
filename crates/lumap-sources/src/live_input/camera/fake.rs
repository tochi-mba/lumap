//! A stand-in camera for tests and the app's UI tests: frames come from a function of the frame
//! number, either on a timer or only when the test asks.

use super::{
    camera_error, lock, CameraBackend, CameraControls, CameraInfo, CameraStream, CaptureSettings,
    FakeControls, Offer, Slot, FILM_SIZE,
};
use crate::{Frame, SourceError};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

static NEXT_FAKE_SCOPE: AtomicU64 = AtomicU64::new(1);

/// Draws frame number `n` (counting from 0) of a fake camera.
pub type FrameFn = Arc<dyn Fn(u64) -> Frame + Send + Sync>;
/// Draws frame number `n` at simulated elapsed time `elapsed` of a stepped fake camera.
pub type TimedFrameFn = Arc<dyn Fn(u64, Duration) -> Frame + Send + Sync>;

/// Frames per second of [`FakeCamera::solid`].
const SOLID_FPS: u32 = 30;

/// A [`CameraBackend`] with made-up cameras.
///
/// Timed fakes ([`FakeCamera::new`], [`FakeCamera::solid`]) run a thread per open stream that
/// draws a frame `fps` times a second until the stream is dropped. Stepped fakes
/// ([`FakeCamera::stepped`]) only deliver a frame when the test calls
/// [`FakeCamera::advance`], so tests are deterministic. The `settings` passed to `open` are
/// ignored, but for a film's size ([`FakeCamera::with_film`]): frames come in whatever size the
/// frame function draws.
pub struct FakeCamera {
    scope: u64,
    cameras: Vec<CameraInfo>,
    frames: FrameFn,
    fps: Option<u32>,
    elapsed: Arc<Mutex<Duration>>,
    streams: Mutex<Vec<Weak<FakeStream>>>,
    opens: AtomicUsize,
    /// How many of its streams have ended: stopped, or dropped by everybody.
    closes: Arc<AtomicUsize>,
    /// What opening says while it refuses to.
    refusal: Mutex<Option<String>>,
    /// What can be set on its cameras, when anything can.
    controls: Option<Arc<FakeControls>>,
    /// What it says it can send, and its pictures when it is opened at a film's size.
    film: Option<(Vec<Offer>, FrameFn)>,
}

impl FakeCamera {
    /// Cameras whose frames a background thread draws `fps` times a second (at least once).
    pub fn new(cameras: Vec<CameraInfo>, fps: u32, frames: FrameFn) -> Self {
        Self::build(
            cameras,
            Some(fps.max(1)),
            frames,
            Arc::new(Mutex::new(Duration::ZERO)),
        )
    }

    /// Cameras whose frames move on only when [`FakeCamera::advance`] is called.
    pub fn stepped(cameras: Vec<CameraInfo>, frames: FrameFn) -> Self {
        Self::build(cameras, None, frames, Arc::new(Mutex::new(Duration::ZERO)))
    }

    /// Stepped cameras whose frame function receives the simulated clock set by
    /// [`FakeCamera::advance_by`] or [`FakeCamera::advance_to`] (with no real-time waiting).
    pub fn stepped_timed(cameras: Vec<CameraInfo>, frames: TimedFrameFn) -> Self {
        let elapsed = Arc::new(Mutex::new(Duration::ZERO));
        let clock = Arc::clone(&elapsed);
        let f: FrameFn = Arc::new(move |n| {
            let t = *lock(&clock);
            frames(n, t)
        });
        Self::build(cameras, None, f, elapsed)
    }

    /// One camera called `name` showing a single colour, 30 frames a second.
    pub fn solid(name: &str, width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let frame = Frame::solid(width, height, rgba);
        Self::new(
            vec![CameraInfo::new(name, name)],
            SOLID_FPS,
            Arc::new(move |_| frame.clone()),
        )
    }

    fn build(
        cameras: Vec<CameraInfo>,
        fps: Option<u32>,
        frames: FrameFn,
        elapsed: Arc<Mutex<Duration>>,
    ) -> Self {
        Self {
            scope: NEXT_FAKE_SCOPE.fetch_add(1, Ordering::Relaxed),
            cameras,
            frames,
            fps,
            elapsed,
            streams: Mutex::new(Vec::new()),
            opens: AtomicUsize::new(0),
            closes: Arc::new(AtomicUsize::new(0)),
            refusal: Mutex::new(None),
            controls: None,
            film: None,
        }
    }

    /// The same cameras, which say they can send `offers` and, opened at [`FILM_SIZE`], send
    /// the pictures `frames` draws.
    #[must_use]
    pub fn with_film(mut self, offers: Vec<Offer>, frames: FrameFn) -> Self {
        self.film = Some((offers, frames));
        self
    }

    /// The same cameras, which can be set through `controls`.
    #[must_use]
    pub fn with_controls(mut self, controls: Arc<FakeControls>) -> Self {
        self.controls = Some(controls);
        self
    }

    /// Current simulated elapsed time for [`FakeCamera::stepped_timed`].
    pub fn elapsed(&self) -> Duration {
        *lock(&self.elapsed)
    }

    /// Advances the simulated clock by `dt` and delivers one frame to every open stream.
    pub fn advance_by(&self, dt: Duration) -> usize {
        *lock(&self.elapsed) += dt;
        self.advance()
    }

    /// Sets the simulated clock to `elapsed` and delivers one frame to every open stream.
    pub fn advance_to(&self, elapsed: Duration) -> usize {
        *lock(&self.elapsed) = elapsed;
        self.advance()
    }

    fn live_streams(&self) -> Vec<Arc<FakeStream>> {
        let mut streams = lock(&self.streams);
        streams.retain(|s| s.strong_count() > 0);
        streams.iter().filter_map(Weak::upgrade).collect()
    }

    /// Delivers the next frame to every stream this backend has open; returns how many got one.
    pub fn advance(&self) -> usize {
        let streams = self.live_streams();
        for s in &streams {
            s.step();
        }
        streams.len()
    }

    /// Stops every open stream with `reason`, as if the camera were unplugged.
    pub fn fail(&self, reason: &str) {
        for s in self.live_streams() {
            s.slot.fail(reason.to_string());
        }
    }

    /// Stops every open stream with `reason`, and opening one again fails with it too: a phone
    /// that stays locked, or an action camera that has given its one picture.
    pub fn fail_for_good(&self, reason: &str) {
        *lock(&self.refusal) = Some(reason.to_string());
        self.fail(reason);
    }

    /// How many streams `open` has started, so tests can check a camera is shared.
    pub fn opens(&self) -> usize {
        self.opens.load(Ordering::Acquire)
    }

    /// How many of the streams `open` started have ended, stopped or dropped by everybody, so
    /// tests can check a stream nobody may have was really closed.
    pub fn closes(&self) -> usize {
        self.closes.load(Ordering::Acquire)
    }
}

impl CameraBackend for FakeCamera {
    fn scope(&self) -> u64 {
        self.scope
    }

    fn list(&self) -> Vec<CameraInfo> {
        self.cameras.clone()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        let camera = self
            .cameras
            .iter()
            .find(|c| device.is_empty() || c.name == device || c.id == device)
            .ok_or_else(|| camera_error(device, crate::camera_hub::health::NO_SUCH))?;
        if let Some(why) = &*lock(&self.refusal) {
            return Err(camera_error(device, why));
        }
        let frames = match &self.film {
            Some((_, big)) if settings.size == Some(FILM_SIZE) => big,
            _ => &self.frames,
        };
        let first = frames(0);
        let stream = Arc::new(FakeStream {
            name: camera.name.clone(),
            size: (first.width, first.height),
            frames: Arc::clone(frames),
            slot: Arc::new(Slot::default()),
            closes: Arc::clone(&self.closes),
            closed: AtomicBool::new(false),
        });
        if let Some(fps) = self.fps {
            stream.slot.publish(Arc::new(first));
            let period = Duration::from_secs(1) / fps;
            let weak = Arc::downgrade(&stream);
            let _ = std::thread::Builder::new()
                .name("lumap-fake-camera".into())
                .spawn(move || loop {
                    std::thread::sleep(period);
                    match weak.upgrade() {
                        Some(stream) => stream.step(),
                        None => break,
                    }
                });
        }
        lock(&self.streams).push(Arc::downgrade(&stream));
        self.opens.fetch_add(1, Ordering::AcqRel);
        Ok(stream)
    }

    fn controls(&self, _device: &str) -> Option<Arc<dyn CameraControls>> {
        let controls = Arc::clone(self.controls.as_ref()?);
        Some(controls)
    }

    fn offers(&self, _device: &str) -> Vec<Offer> {
        self.film
            .as_ref()
            .map_or_else(Vec::new, |(offers, _)| offers.clone())
    }
}

/// Several fake backends as one system: a laptop's webcam and a phone, say, each with a picture
/// of its own so a test can tell which camera something opened.
pub struct FakeRig {
    cameras: Vec<FakeCamera>,
}

impl FakeRig {
    /// A system with the cameras of every backend given, listed in that order.
    pub fn new(cameras: Vec<FakeCamera>) -> Self {
        Self { cameras }
    }

    /// The backend given at `index`, to count its opens or stop its streams.
    pub fn camera(&self, index: usize) -> &FakeCamera {
        &self.cameras[index]
    }

    /// Number of cameras in the rig.
    pub fn len(&self) -> usize {
        self.cameras.len()
    }

    /// True when the rig contains no cameras.
    pub fn is_empty(&self) -> bool {
        self.cameras.is_empty()
    }

    /// Advances every camera in the rig by one frame, returning total frames delivered.
    pub fn advance(&self) -> usize {
        self.cameras.iter().map(FakeCamera::advance).sum()
    }

    /// Advances every camera's simulated clock by `dt` and delivers a frame to each open stream.
    pub fn advance_by(&self, dt: Duration) -> usize {
        self.cameras.iter().map(|c| c.advance_by(dt)).sum()
    }

    /// Sets every camera's simulated clock to `elapsed` and delivers a frame to each open stream.
    pub fn advance_to(&self, elapsed: Duration) -> usize {
        self.cameras.iter().map(|c| c.advance_to(elapsed)).sum()
    }
}

impl CameraBackend for FakeRig {
    fn scope(&self) -> u64 {
        self.cameras.first().map_or(0, FakeCamera::scope)
    }

    fn list(&self) -> Vec<CameraInfo> {
        self.cameras.iter().flat_map(FakeCamera::list).collect()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        self.cameras
            .iter()
            .find(|c| {
                c.cameras
                    .iter()
                    .any(|info| device.is_empty() || info.name == device || info.id == device)
            })
            .ok_or_else(|| camera_error(device, crate::camera_hub::health::NO_SUCH))?
            .open(device, settings)
    }
}

/// One open fake camera.
struct FakeStream {
    name: String,
    size: (u32, u32),
    frames: FrameFn,
    slot: Arc<Slot>,
    closes: Arc<AtomicUsize>,
    closed: AtomicBool,
}

impl FakeStream {
    /// Counts this stream as ended, once.
    fn close(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            self.closes.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Publishes the next frame in the sequence.
    fn step(&self) {
        let n = self.slot.seen();
        self.slot.publish(Arc::new((self.frames)(n)));
    }
}

impl CameraStream for FakeStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        self.slot.latest()
    }
    fn frames_seen(&self) -> u64 {
        self.slot.seen()
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn error(&self) -> Option<String> {
        self.slot.error()
    }
    fn stop(&self, why: &str) {
        self.slot.fail(why.to_string());
        self.close();
    }
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn stepped_timed_and_fake_rig_advance_without_waiting() {
        let fast = FakeCamera::stepped_timed(
            vec![CameraInfo::new("fast", "fast")],
            Arc::new(|_, t| Frame::solid(4, 2, [t.as_secs() as u8, 0, 0, 255])),
        );
        let delayed = FakeCamera::stepped_timed(
            vec![CameraInfo::new("slow", "slow")],
            Arc::new(|_, t| {
                let seen = t.saturating_sub(Duration::from_secs(1));
                Frame::solid(4, 2, [seen.as_secs() as u8, 0, 0, 255])
            }),
        );
        let rig = FakeRig::new(vec![fast, delayed]);
        assert_eq!(rig.len(), 2);
        let s0 = rig.open("fast", &CaptureSettings::default()).unwrap();
        let s1 = rig.open("slow", &CaptureSettings::default()).unwrap();
        assert_eq!(rig.advance_to(Duration::from_secs(2)), 2);
        assert_eq!(s0.latest().unwrap().pixel(0, 0)[0], 2);
        assert_eq!(s1.latest().unwrap().pixel(0, 0)[0], 1);
        assert_eq!(rig.advance_by(Duration::from_secs(1)), 2);
        assert_eq!(s0.latest().unwrap().pixel(0, 0)[0], 3);
        assert_eq!(s1.latest().unwrap().pixel(0, 0)[0], 2);
    }
}
