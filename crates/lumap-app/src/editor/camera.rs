//! The show's camera: which one, its live picture (one stream shared by the Setup preview, the
//! scanner, the trackers, the lab and any Camera content), and the cameras the system has.
//!
//! The camera only runs while something uses it: every user calls [`CameraHub::ensure`] each
//! frame it needs pictures, and [`CameraHub::tick`] closes the stream as soon as no feature used
//! it during the current frame.
//!
//! A camera that will not open, or that stops, is not asked again on every frame: opening one
//! takes most of a second even to fail, and a phone that locked itself would hold the whole
//! editor, and the projectors it draws, to a frame a second. The first attempt is made at once;
//! after it the hub tries again on a thread of its own, a little less often each time, and the
//! picture comes back by itself when the camera does.

use lumap_sources::live_input::camera::{
    self, CameraBackend, CameraInfo, CameraStream, CaptureSettings,
};
use lumap_sources::Frame;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a camera that would not open is left before the next attempt.
const FIRST_RETRY: Duration = Duration::from_secs(2);
/// The pause doubles after each failure, up to this: short enough that a phone just unlocked
/// is back before its owner wonders, long enough that the attempts cost nothing.
const SLOWEST_RETRY: Duration = Duration::from_secs(8);

type Opened = Result<Arc<dyn CameraStream>, String>;

/// A camera that is not running though something wants it, and when to try it again.
struct Retry {
    device: String,
    /// When the last attempt ended.
    since: Instant,
    /// How long to leave it after that.
    wait: Duration,
    /// The attempt in progress on another thread, if one is.
    attempt: Option<Receiver<Opened>>,
}

/// What the camera is doing, for pills and the lab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraStatus {
    /// Not running.
    Off,
    /// Streaming.
    On {
        /// Device name.
        name: String,
        /// Picture size.
        size: (u32, u32),
    },
    /// It failed; the message says why.
    Failed(String),
}

/// The show's camera.
pub struct CameraHub {
    backend: Arc<dyn CameraBackend>,
    devices: Option<Vec<CameraInfo>>,
    stream: Option<(String, Arc<dyn CameraStream>)>,
    last_used: Option<Instant>,
    used_since_tick: bool,
    error: Option<String>,
    retry: Option<Retry>,
}

impl CameraHub {
    /// A hub over `backend` (the platform's camera, or a fake one in tests).
    pub fn new(backend: Arc<dyn CameraBackend>) -> Self {
        Self {
            backend,
            devices: None,
            stream: None,
            last_used: None,
            used_since_tick: false,
            error: None,
            retry: None,
        }
    }

    /// The platform's cameras.
    pub fn platform() -> Self {
        Self::new(camera::backend())
    }

    /// The cameras the system has (listed once, then on [`CameraHub::refresh`]).
    pub fn devices(&mut self) -> &[CameraInfo] {
        if self.devices.is_none() {
            self.devices = Some(self.backend.list());
        }
        self.devices.as_deref().unwrap_or_default()
    }

    /// Lists the cameras again (a camera was plugged in), and tries one that would not open
    /// again straight away.
    pub fn refresh(&mut self) {
        self.devices = None;
        if let Some(r) = &mut self.retry {
            r.wait = Duration::ZERO;
        }
    }

    /// The camera a show means: its own choice, or the first camera when it has none.
    pub fn resolve(&mut self, chosen: &str) -> Option<String> {
        if !chosen.is_empty() {
            return Some(chosen.to_string());
        }
        self.devices().first().map(|d| d.name.clone())
    }

    /// The live stream of `device`, opened if needed. Call it every frame the camera is wanted.
    ///
    /// `None` while the camera will not open. A stream that has stopped is still returned, with
    /// its last picture and its error, until the camera starts again.
    pub fn ensure(&mut self, device: &str, now: Instant) -> Option<Arc<dyn CameraStream>> {
        self.last_used = Some(now);
        self.used_since_tick = true;
        let held = self
            .stream
            .as_ref()
            .filter(|(name, _)| name == device)
            .map(|(_, s)| Arc::clone(s));
        if held.as_ref().is_some_and(|s| s.error().is_none()) {
            return held;
        }
        if held.is_none() {
            self.stream = None;
        }
        if self.retry.as_ref().is_some_and(|r| r.device != device) {
            self.retry = None;
        }
        let Some(retry) = &mut self.retry else {
            if held.is_some() {
                // It was running and stopped: start it again without holding up this frame.
                self.retry = Some(Retry {
                    device: device.to_string(),
                    since: now,
                    wait: Duration::ZERO,
                    attempt: None,
                });
                return held;
            }
            let id = self.id_of(device);
            let opened = open(self.backend.as_ref(), &id);
            return self.opened(device, opened, now, FIRST_RETRY);
        };
        if let Some(attempt) = &retry.attempt {
            let opened = match attempt.try_recv() {
                Ok(opened) => opened,
                Err(TryRecvError::Empty) => return held,
                Err(TryRecvError::Disconnected) => Err("the camera did not answer".to_string()),
            };
            let next = (retry.wait * 2).clamp(FIRST_RETRY, SLOWEST_RETRY);
            return self.opened(device, opened, now, next).or(held);
        }
        if now.saturating_duration_since(retry.since) >= retry.wait {
            let (tx, rx) = channel();
            let (backend, id) = (Arc::clone(&self.backend), self.id_of(device));
            let started = std::thread::Builder::new()
                .name("lumap-camera-open".into())
                .spawn(move || {
                    let _ = tx.send(open(backend.as_ref(), &id));
                });
            if let (Ok(_), Some(retry)) = (started, &mut self.retry) {
                retry.attempt = Some(rx);
            }
        }
        held
    }

    /// The name the backend knows `device` by.
    fn id_of(&mut self, device: &str) -> String {
        self.devices()
            .iter()
            .find(|d| d.name == device)
            .map_or_else(|| device.to_string(), |d| d.name.clone())
    }

    /// Takes the result of an attempt to open `device`: the stream, or the error to show and
    /// `wait` before the next attempt.
    fn opened(
        &mut self,
        device: &str,
        opened: Opened,
        now: Instant,
        wait: Duration,
    ) -> Option<Arc<dyn CameraStream>> {
        match opened {
            Ok(s) => {
                self.error = None;
                self.retry = None;
                self.stream = Some((device.to_string(), Arc::clone(&s)));
                Some(s)
            }
            Err(e) => {
                self.error = Some(e);
                self.retry = Some(Retry {
                    device: device.to_string(),
                    since: now,
                    wait,
                    attempt: None,
                });
                None
            }
        }
    }

    /// The newest picture of `device`, opening it if needed.
    pub fn latest(&mut self, device: &str, now: Instant) -> Option<Arc<Frame>> {
        self.ensure(device, now).and_then(|s| s.latest())
    }

    /// Closes the stream immediately when nothing used it during this app frame. UI camera
    /// consumers request it every frame, so leaving Camera turns off the OS privacy indicator
    /// on the next frame instead of keeping the phone/webcam active speculatively.
    pub fn tick(&mut self) {
        if self.used_since_tick {
            self.used_since_tick = false;
        } else {
            self.stream = None;
            self.last_used = None;
            self.retry = None;
        }
    }

    /// Stops the camera now.
    pub fn close(&mut self) {
        self.stream = None;
        self.last_used = None;
        self.used_since_tick = false;
        self.retry = None;
    }

    /// What the camera is doing.
    pub fn status(&self) -> CameraStatus {
        if let Some(e) = &self.error {
            return CameraStatus::Failed(e.clone());
        }
        match &self.stream {
            Some((name, s)) => match s.error() {
                Some(e) => CameraStatus::Failed(e),
                None => CameraStatus::On {
                    name: name.clone(),
                    size: s.size(),
                },
            },
            None => CameraStatus::Off,
        }
    }

    /// The open stream, if any, without keeping it alive.
    pub fn current(&self) -> Option<Arc<dyn CameraStream>> {
        self.stream.as_ref().map(|(_, s)| Arc::clone(s))
    }
}

/// Opens `id` through `backend`, sharing a stream something else already has running.
fn open(backend: &dyn CameraBackend, id: &str) -> Opened {
    camera::shared(backend, id, &CaptureSettings::default()).map_err(|e| e.to_string())
}

/// Converts a camera frame into the vision crate's RGBA buffer (one copy of the bytes).
pub fn to_rgba(frame: &Frame) -> lumap_vision::Rgba {
    lumap_vision::Rgba {
        width: frame.width,
        height: frame.height,
        data: frame.rgba.clone(),
    }
}

/// Converts a vision RGBA buffer into a frame.
pub fn to_frame(image: lumap_vision::Rgba) -> Frame {
    Frame {
        width: image.width,
        height: image.height,
        rgba: image.data,
    }
}

/// The per-pixel median of a few frames: steadier than any one webcam frame.
pub fn median(frames: &[Arc<Frame>]) -> Option<lumap_vision::Rgba> {
    let first = frames.first()?;
    let (w, h) = (first.width, first.height);
    if frames.iter().any(|f| f.width != w || f.height != h) {
        return Some(to_rgba(first));
    }
    let n = frames.len();
    let mut out = vec![0u8; first.rgba.len()];
    let mut values = Vec::with_capacity(n);
    for (i, o) in out.iter_mut().enumerate() {
        values.clear();
        values.extend(frames.iter().map(|f| f.rgba[i]));
        values.sort_unstable();
        *o = values[n / 2];
    }
    Some(lumap_vision::Rgba {
        width: w,
        height: h,
        data: out,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_sources::live_input::camera::FakeCamera;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn hub() -> CameraHub {
        CameraHub::new(Arc::new(FakeCamera::solid(
            "Fake cam",
            8,
            4,
            [10, 20, 30, 255],
        )))
    }

    #[test]
    fn the_hub_lists_resolves_opens_and_closes_when_the_frame_stops_using_it() {
        let mut h = hub();
        assert_eq!(h.devices().len(), 1);
        assert_eq!(h.resolve("").as_deref(), Some("Fake cam"));
        assert_eq!(h.resolve("Other").as_deref(), Some("Other"));
        assert_eq!(h.status(), CameraStatus::Off);
        let now = Instant::now();
        let s = h.ensure("Fake cam", now).unwrap();
        assert_eq!(s.size(), (8, 4));
        assert!(matches!(h.status(), CameraStatus::On { .. }));
        assert!(h.current().is_some());
        h.tick();
        assert!(h.current().is_some(), "used in this frame");
        h.tick();
        assert!(h.current().is_none(), "closed on the first unused frame");
        h.refresh();
        assert_eq!(h.devices().len(), 1);
        h.ensure("Fake cam", now);
        h.close();
        assert_eq!(h.status(), CameraStatus::Off);
    }

    /// A camera that opens only while `works` is set, counting every attempt. Running cameras
    /// are shared by name across the whole process, so each test names its own.
    struct Flaky {
        name: &'static str,
        inner: FakeCamera,
        works: AtomicBool,
        attempts: AtomicUsize,
    }

    impl Flaky {
        fn hub(name: &'static str, works: bool) -> (Arc<Self>, CameraHub) {
            let flaky = Arc::new(Self {
                name,
                inner: FakeCamera::solid(name, 8, 4, [1, 2, 3, 255]),
                works: AtomicBool::new(works),
                attempts: AtomicUsize::new(0),
            });
            (Arc::clone(&flaky), CameraHub::new(flaky))
        }

        fn attempts(&self) -> usize {
            self.attempts.load(Ordering::Acquire)
        }

        /// Asks `h` for the camera as frames at `at` would, until this many attempts have been
        /// made and the hub has the last one's answer (attempts after the first run on another
        /// thread), or two seconds of real time have gone.
        fn frames(
            &self,
            h: &mut CameraHub,
            at: Instant,
            attempts: usize,
        ) -> Option<Arc<dyn CameraStream>> {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                let got = h.ensure(self.name, at);
                h.tick();
                let answered = h.retry.as_ref().is_none_or(|r| r.attempt.is_none());
                if (self.attempts() >= attempts && answered) || Instant::now() > deadline {
                    return got;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    impl CameraBackend for Flaky {
        fn list(&self) -> Vec<CameraInfo> {
            self.inner.list()
        }

        fn open(
            &self,
            device: &str,
            settings: &CaptureSettings,
        ) -> Result<Arc<dyn CameraStream>, lumap_sources::SourceError> {
            self.attempts.fetch_add(1, Ordering::AcqRel);
            if self.works.load(Ordering::Acquire) {
                self.inner.open(device, settings)
            } else {
                // A camera the fake does not have: its ordinary "cannot open" error.
                self.inner.open("locked", settings)
            }
        }
    }

    #[test]
    fn a_camera_that_will_not_open_is_tried_again_ever_less_often_and_comes_back() {
        let (phone, mut h) = Flaky::hub("Locked phone", false);
        let start = Instant::now();
        // The first frame tries at once, and says why it failed.
        assert!(h.ensure(phone.name, start).is_none());
        assert_eq!(phone.attempts(), 1);
        assert!(matches!(h.status(), CameraStatus::Failed(_)));
        // A thousand more frames inside the first pause try nothing.
        for ms in 0..1000 {
            assert!(h
                .ensure(phone.name, start + Duration::from_millis(ms))
                .is_none());
            h.tick();
        }
        assert_eq!(phone.attempts(), 1);
        assert!(h.retry.as_ref().is_some_and(|r| r.attempt.is_none()));
        // After the pause one attempt runs, off this thread, however many frames ask.
        let second = start + FIRST_RETRY;
        phone.frames(&mut h, second, 2);
        assert_eq!(phone.attempts(), 2);
        // The next pause is twice as long.
        for _ in 0..100 {
            phone.frames(&mut h, second + FIRST_RETRY, 2);
        }
        assert_eq!(phone.attempts(), 2);
        let third = second + FIRST_RETRY * 2;
        phone.frames(&mut h, third, 3);
        assert_eq!(phone.attempts(), 3);
        // It stops growing at the slowest.
        let mut at = third;
        for n in 4..8 {
            at += SLOWEST_RETRY;
            phone.frames(&mut h, at - Duration::from_millis(1), n - 1);
            assert_eq!(phone.attempts(), n - 1);
            phone.frames(&mut h, at, n);
            assert_eq!(phone.attempts(), n);
        }
        // The phone is unlocked: the next attempt brings the picture back by itself.
        phone.works.store(true, Ordering::Release);
        assert!(phone.frames(&mut h, at + SLOWEST_RETRY, 8).is_some());
        assert!(matches!(h.status(), CameraStatus::On { .. }));
        assert!(h.retry.is_none());
    }

    #[test]
    fn looking_again_or_choosing_another_camera_does_not_wait_out_the_pause() {
        let (phone, mut h) = Flaky::hub("Phone to look for again", false);
        let start = Instant::now();
        assert!(h.ensure(phone.name, start).is_none());
        h.refresh();
        phone.frames(&mut h, start, 2);
        assert_eq!(phone.attempts(), 2);
        // Another camera is tried at once, and coming back to the first is too.
        assert!(h.ensure("Other", start).is_none());
        assert_eq!(phone.attempts(), 3);
        assert!(h.ensure(phone.name, start).is_none());
        assert_eq!(phone.attempts(), 4);
        // Nothing asks for the camera any more: nothing tries it either.
        h.tick();
        h.tick();
        assert!(h.retry.is_none());
        assert!(h.ensure(phone.name, start).is_none());
        h.close();
        assert!(h.retry.is_none());
    }

    #[test]
    fn a_camera_that_stops_keeps_its_last_picture_and_starts_again_by_itself() {
        let (phone, mut h) = Flaky::hub("Phone that drops out", true);
        let start = Instant::now();
        let first = h.ensure(phone.name, start).unwrap();
        // The phone locks: the stream ends with an error, and will not open again.
        phone.works.store(false, Ordering::Release);
        phone.inner.fail("the phone went away");
        let held = phone.frames(&mut h, start, 2).unwrap();
        assert_eq!(phone.attempts(), 2);
        assert!(std::ptr::addr_eq(Arc::as_ptr(&held), Arc::as_ptr(&first)));
        assert!(matches!(h.status(), CameraStatus::Failed(_)));
        // It comes back: a new stream replaces the dead one without anyone asking.
        phone.works.store(true, Ordering::Release);
        let back = phone.frames(&mut h, start + FIRST_RETRY, 3).unwrap();
        assert!(back.error().is_none());
        assert!(!std::ptr::addr_eq(Arc::as_ptr(&back), Arc::as_ptr(&first)));
        assert!(matches!(h.status(), CameraStatus::On { .. }));
    }

    #[test]
    fn the_median_of_frames_drops_a_flash() {
        let f = |v: u8| Arc::new(Frame::solid(2, 1, [v, v, v, 255]));
        let m = median(&[f(10), f(250), f(12)]).unwrap();
        assert_eq!(&m.data[..4], &[12, 12, 12, 255]);
        assert!(median(&[]).is_none());
        let odd = median(&[f(1), Arc::new(Frame::solid(1, 1, [9, 9, 9, 255]))]).unwrap();
        assert_eq!(
            odd.width, 2,
            "mismatched sizes fall back to the first frame"
        );
        let back = to_frame(to_rgba(&f(7)));
        assert_eq!(back.width, 2);
    }
}
