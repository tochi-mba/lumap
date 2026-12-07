//! The show's cameras: which one the show means, their live pictures (one stream a camera,
//! shared by the Setup preview, the scanner, the trackers, the lab and any Camera content), and
//! the cameras the system has.
//!
//! A camera only runs while something uses it: every user calls [`CameraHub::ensure`] each
//! frame it needs pictures, and [`CameraHub::tick`] closes the stream as soon as no feature used
//! it during the current frame.
//!
//! Opening a camera never holds up a frame. It takes most of a second even to fail, and up to
//! thirty when a phone is slow to answer, so every attempt runs on a thread of its own: `ensure`
//! answers at once with what it has, and the stream is there a few frames later. A camera that
//! will not open, or that stops, is tried again a little less often each time, and the picture
//! comes back by itself when the camera does.
//!
//! A camera can also go on running with nothing behind it: a phone streamed as a webcam whose
//! camera stopped (too hot, taken by another app, put away) sends plain black, or a paused sign
//! on black, for as long as the stream stays open, and often the room again as soon as it is
//! opened afresh. So a stream that has sent nothing else for a while is stopped and started
//! again, and until a picture comes the camera counts as failed, with the reason.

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
/// How often to look for the answer of an attempt that is under way.
const LOOK: Duration = Duration::from_millis(50);
/// How long a stream may send no picture (see `lumap_vision::feed::is_dead`) before it is opened
/// afresh: longer than the few seconds of black and spinner a phone sends while it connects.
const FIRST_DARK: Duration = Duration::from_secs(8);
/// That doubles each time opening afresh brings no picture, up to this.
const SLOWEST_DARK: Duration = Duration::from_secs(60);
/// What a stream stopped for sending no picture says of itself.
const WENT_DARK: &str = "the camera is sending no picture. If it is a phone, its camera has \
                         paused: check it is unlocked, not too hot, and that no other app took it";

type Opened = Result<Arc<dyn CameraStream>, String>;

/// How long a stream has sent no picture, and how long that is borne.
struct Dark {
    /// The stream's frame count when its picture was last looked at.
    seen: u64,
    since: Option<Instant>,
    patience: Duration,
}

impl Default for Dark {
    fn default() -> Self {
        Self {
            seen: u64::MAX,
            since: None,
            patience: FIRST_DARK,
        }
    }
}

/// A camera something asked for.
struct Wanted {
    device: String,
    /// Asked for since the last tick.
    used: bool,
    /// Its stream, once it has opened. One that stopped stays, with its last picture and its
    /// error, until the camera starts again.
    stream: Option<Arc<dyn CameraStream>>,
    /// Why the last attempt to open it failed.
    error: Option<String>,
    /// When the last attempt ended (or when the camera was first asked for).
    since: Instant,
    /// How long to leave it after that before the next attempt.
    wait: Duration,
    /// The attempt in progress on another thread, if one is.
    attempt: Option<Receiver<Opened>>,
    /// Whether its stream shows anything.
    dark: Dark,
}

impl Wanted {
    /// True while its stream is sending pictures.
    fn running(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| s.error().is_none())
    }

    /// True once its stream has sent nothing but black or a paused sign for longer than is
    /// borne: time to open it afresh. Each time that brings no picture the next wait is twice
    /// as long; the first real picture makes it short again.
    fn gone_dark(&mut self, now: Instant) -> bool {
        let Some(stream) = &self.stream else {
            return false;
        };
        let seen = stream.frames_seen();
        if seen != self.dark.seen {
            self.dark.seen = seen;
            let dead = stream
                .latest()
                .is_some_and(|f| lumap_vision::feed::is_dead(f.width, f.height, &f.rgba));
            if !dead {
                self.dark.since = None;
                if seen > 0 {
                    self.dark.patience = FIRST_DARK;
                }
                return false;
            }
            self.dark.since.get_or_insert(now);
        }
        let waited = self
            .dark
            .since
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        if self.dark.since.is_none() || waited < self.dark.patience {
            return false;
        }
        self.dark.since = None;
        self.dark.patience = (self.dark.patience * 2).min(SLOWEST_DARK);
        true
    }

    /// Takes the answer of the attempt under way, if it has come, or starts an attempt when
    /// the pause since the last one is over. Never waits.
    fn open(&mut self, backend: &Arc<dyn CameraBackend>, now: Instant) {
        let Some(attempt) = &self.attempt else {
            if now.saturating_duration_since(self.since) >= self.wait {
                let (tx, rx) = channel();
                let (backend, device) = (Arc::clone(backend), self.device.clone());
                // A thread that cannot start drops its sender, which reads as a camera that
                // did not answer: the same pause, then another attempt.
                let _ = std::thread::Builder::new()
                    .name("lumap-camera-open".into())
                    .spawn(move || {
                        let opened =
                            camera::shared(backend.as_ref(), &device, &CaptureSettings::default());
                        let _ = tx.send(opened.map_err(|e| e.to_string()));
                    });
                self.attempt = Some(rx);
            }
            return;
        };
        let opened = match attempt.try_recv() {
            Ok(opened) => opened,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the camera did not answer".to_string()),
        };
        self.attempt = None;
        self.since = now;
        match opened {
            Ok(stream) => {
                self.stream = Some(stream);
                self.error = None;
                self.wait = Duration::ZERO;
                // A new stream is watched from its first picture; how long black is borne
                // stays as it was until one shows the room.
                (self.dark.seen, self.dark.since) = (u64::MAX, None);
            }
            Err(e) => {
                self.error = Some(e);
                self.wait = (self.wait * 2).clamp(FIRST_RETRY, SLOWEST_RETRY);
            }
        }
    }

    fn status(&self) -> CameraStatus {
        match (&self.error, &self.stream) {
            (Some(e), _) => CameraStatus::Failed(e.clone()),
            (None, Some(s)) => match s.error() {
                Some(e) => CameraStatus::Failed(e),
                // Opened afresh for sending no picture, and none has come since.
                None if self.dark.patience > FIRST_DARK => {
                    CameraStatus::Failed(WENT_DARK.to_string())
                }
                None => CameraStatus::On {
                    name: self.device.clone(),
                    size: s.size(),
                },
            },
            (None, None) => CameraStatus::Starting,
        }
    }
}

/// What the camera is doing, for pills and the lab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraStatus {
    /// Not running: nothing asks for it.
    Off,
    /// Asked for and being opened; no picture yet.
    Starting,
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

/// The show's cameras.
pub struct CameraHub {
    backend: Arc<dyn CameraBackend>,
    devices: Option<Vec<CameraInfo>>,
    /// Every camera asked for since the tick before last. Usually one; a show that draws with
    /// a desk webcam while another camera watches the wall has two.
    wanted: Vec<Wanted>,
}

impl CameraHub {
    /// A hub over `backend` (the platform's camera, or a fake one in tests).
    pub fn new(backend: Arc<dyn CameraBackend>) -> Self {
        Self {
            backend,
            devices: None,
            wanted: Vec::new(),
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
        for w in &mut self.wanted {
            w.wait = Duration::ZERO;
        }
    }

    /// The camera a show means: its own choice, or the first camera when it has none.
    pub fn resolve(&mut self, chosen: &str) -> Option<String> {
        if !chosen.is_empty() {
            return Some(chosen.to_string());
        }
        self.devices().first().map(|d| d.name.clone())
    }

    /// The live stream of `device`. Call it every frame the camera is wanted: the first call
    /// starts opening the camera and returns at once, and the stream follows a few frames
    /// later.
    ///
    /// `None` while the camera is starting ([`CameraHub::starting`]) and while it will not
    /// open ([`CameraHub::problem`] says why). A stream that has stopped is still returned,
    /// with its last picture and its error, until the camera starts again.
    pub fn ensure(&mut self, device: &str, now: Instant) -> Option<Arc<dyn CameraStream>> {
        let at = self
            .wanted
            .iter()
            .position(|w| w.device == device)
            .unwrap_or_else(|| {
                self.wanted.push(Wanted {
                    device: device.to_string(),
                    used: true,
                    stream: None,
                    error: None,
                    since: now,
                    wait: Duration::ZERO,
                    attempt: None,
                    dark: Dark::default(),
                });
                self.wanted.len() - 1
            });
        let wanted = &mut self.wanted[at];
        wanted.used = true;
        if wanted.running() && wanted.gone_dark(now) {
            log::warn!("{device} has sent no picture for a while: starting it again");
            if let Some(stream) = &wanted.stream {
                stream.stop(WENT_DARK);
            }
        }
        if !wanted.running() {
            wanted.open(&self.backend, now);
        }
        wanted.stream.clone()
    }

    /// [`CameraHub::ensure`] for a scan, which turns its projector black on purpose: in a dark
    /// room the camera then shows plain black for as long as it runs behind, and starting it
    /// again would end the scan. A camera that really stopped is the scan's to notice.
    pub fn ensure_through_black(
        &mut self,
        device: &str,
        now: Instant,
    ) -> Option<Arc<dyn CameraStream>> {
        if let Some(wanted) = self.wanted.iter_mut().find(|w| w.device == device) {
            wanted.dark = Dark::default();
        }
        self.ensure(device, now)
    }

    /// The newest picture of `device`, opening it if needed.
    pub fn latest(&mut self, device: &str, now: Instant) -> Option<Arc<Frame>> {
        self.ensure(device, now).and_then(|s| s.latest())
    }

    /// True while `device` is being opened for the first time: it has been asked for, has no
    /// picture yet, and no attempt to open it has failed.
    pub fn starting(&self, device: &str) -> bool {
        self.wanted
            .iter()
            .any(|w| w.device == device && w.stream.is_none() && w.error.is_none())
    }

    /// Why `device` is not running though something asks for it: the last attempt to open it
    /// failed, or it stopped.
    pub fn problem(&self, device: &str) -> Option<String> {
        self.wanted
            .iter()
            .find(|w| w.device == device)
            .and_then(|w| match w.status() {
                CameraStatus::Failed(why) => Some(why),
                _ => None,
            })
    }

    /// How soon to ask again when nothing else would draw a frame: shortly while a camera is
    /// being opened, at the end of the pause while one waits to be tried again, and `None`
    /// when every camera wanted is running. The hub only moves when a frame asks it to.
    pub fn look_again(&self, now: Instant) -> Option<Duration> {
        self.wanted
            .iter()
            .filter(|w| !w.running())
            .map(|w| {
                if w.attempt.is_some() {
                    LOOK
                } else {
                    (w.since + w.wait).saturating_duration_since(now).max(LOOK)
                }
            })
            .min()
    }

    /// Closes every stream nothing used during this app frame. UI camera consumers request
    /// theirs every frame, so leaving Camera turns off the OS privacy indicator on the next
    /// frame instead of keeping the phone/webcam active speculatively. An attempt to open a
    /// camera nobody wants any more is left to finish, and its stream closed as it arrives.
    pub fn tick(&mut self) {
        self.wanted.retain_mut(|w| std::mem::take(&mut w.used));
    }

    /// Stops the cameras now.
    pub fn close(&mut self) {
        self.wanted.clear();
    }

    /// What the cameras are doing, worst news first: a camera that failed, else one still
    /// starting, else the one that is on.
    pub fn status(&self) -> CameraStatus {
        let all: Vec<CameraStatus> = self.wanted.iter().map(Wanted::status).collect();
        let find = |pick: fn(&CameraStatus) -> bool| all.iter().find(|s| pick(s)).cloned();
        find(|s| matches!(s, CameraStatus::Failed(_)))
            .or_else(|| find(|s| *s == CameraStatus::Starting))
            .or_else(|| all.first().cloned())
            .unwrap_or(CameraStatus::Off)
    }

    /// An open stream, if any, without keeping it alive.
    pub fn current(&self) -> Option<Arc<dyn CameraStream>> {
        self.wanted.iter().find_map(|w| w.stream.clone())
    }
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

/// Stand-in cameras for this module's tests and for the scan and UI tests.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub mod fakes {
    use super::*;
    use lumap_sources::live_input::camera::FakeCamera;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Mutex;

    /// A camera whose `open` does not return until the test lets it: a phone taking its ten
    /// seconds. Each `()` sent lets one attempt through; dropping the sender lets them all
    /// through, so a failed assertion cannot leave one stuck.
    pub struct Slow {
        /// The camera it opens in the end.
        pub inner: FakeCamera,
        gate: Mutex<Receiver<()>>,
        entered: AtomicUsize,
    }

    impl Slow {
        /// A hub over a slow `inner`, with the sender that lets its attempts through.
        pub fn hub(inner: FakeCamera) -> (Arc<Self>, Sender<()>, CameraHub) {
            let (open, gate) = channel();
            let slow = Arc::new(Self {
                inner,
                gate: Mutex::new(gate),
                entered: AtomicUsize::new(0),
            });
            (Arc::clone(&slow), open, CameraHub::new(slow))
        }

        /// How many attempts to open it have begun.
        pub fn entered(&self) -> usize {
            self.entered.load(Ordering::Acquire)
        }
    }

    impl CameraBackend for Slow {
        fn list(&self) -> Vec<CameraInfo> {
            self.inner.list()
        }

        fn open(
            &self,
            device: &str,
            settings: &CaptureSettings,
        ) -> Result<Arc<dyn CameraStream>, lumap_sources::SourceError> {
            self.entered.fetch_add(1, Ordering::AcqRel);
            let _ = self.gate.lock().unwrap().recv();
            self.inner.open(device, settings)
        }
    }

    /// Waits, in real time, for something another thread does (two seconds at most).
    pub fn eventually(mut what: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if what() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        what()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::fakes::{eventually, Slow};
    use super::*;
    use lumap_sources::live_input::camera::FakeCamera;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// Runs frames that ask `h` for `device` at `at` (ask, then tick) until `done`, or until
    /// two seconds of real time have gone: cameras open on another thread. Returns the last
    /// answer.
    fn frames(
        h: &mut CameraHub,
        device: &str,
        at: Instant,
        done: impl Fn(&CameraHub) -> bool,
    ) -> Option<Arc<dyn CameraStream>> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let got = h.ensure(device, at);
            h.tick();
            if done(h) || Instant::now() > deadline {
                return got;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn the_hub_lists_resolves_opens_and_closes_when_the_frame_stops_using_it() {
        let name = "Fake cam";
        let mut h = CameraHub::new(Arc::new(FakeCamera::solid(name, 8, 4, [10, 20, 30, 255])));
        assert_eq!(h.devices().len(), 1);
        assert_eq!(h.resolve("").as_deref(), Some(name));
        assert_eq!(h.resolve("Other").as_deref(), Some("Other"));
        assert_eq!(h.status(), CameraStatus::Off);
        let now = Instant::now();
        frames(&mut h, name, now, |h| h.current().is_some());
        let s = h.ensure(name, now).unwrap();
        assert_eq!(s.size(), (8, 4));
        assert_eq!(h.latest(name, now).unwrap().width, 8);
        assert!(matches!(h.status(), CameraStatus::On { .. }));
        h.tick();
        assert!(h.current().is_some(), "used in this frame");
        h.tick();
        assert!(h.current().is_none(), "closed on the first unused frame");
        assert_eq!(h.status(), CameraStatus::Off);
        h.refresh();
        assert_eq!(h.devices().len(), 1);
        h.ensure(name, now);
        h.close();
        assert_eq!(h.status(), CameraStatus::Off);
    }

    #[test]
    fn opening_a_camera_never_holds_up_the_frame_that_asks() {
        let name = "Phone that takes its time";
        let (slow, open, mut h) = Slow::hub(FakeCamera::solid(name, 8, 4, [9, 9, 9, 255]));
        let start = Instant::now();
        // The frame that first asks has its answer at once, though the camera has not opened:
        // were the attempt made on this thread, this call would never return.
        assert!(h.ensure(name, start).is_none());
        assert!(h.starting(name));
        assert_eq!(h.status(), CameraStatus::Starting);
        assert_eq!(h.look_again(start), Some(LOOK));
        assert!(eventually(|| slow.entered() == 1), "the camera is opening");
        // Frames go by while it opens. None of them waits, and none starts a second attempt.
        for ms in 0..500 {
            assert!(h.ensure(name, start + Duration::from_millis(ms)).is_none());
            h.tick();
        }
        assert_eq!(slow.entered(), 1);
        assert!(h.starting(name));
        assert!(h.problem(name).is_none());
        // The camera opens: its stream is there on a frame soon after.
        open.send(()).unwrap();
        let later = start + Duration::from_secs(1);
        let stream = frames(&mut h, name, later, |h| h.current().is_some()).unwrap();
        assert_eq!(stream.size(), (8, 4));
        assert!(!h.starting(name));
        assert!(matches!(h.status(), CameraStatus::On { .. }));
        assert_eq!(h.look_again(later), None, "nothing left to look for");
        assert_eq!(slow.entered(), 1);
    }

    #[test]
    fn a_camera_nobody_wants_any_more_is_closed_as_soon_as_it_opens() {
        let name = "Phone asked for and let go";
        let (slow, open, mut h) = Slow::hub(FakeCamera::solid(name, 8, 4, [9, 9, 9, 255]));
        let start = Instant::now();
        assert!(h.ensure(name, start).is_none());
        assert!(eventually(|| slow.entered() == 1));
        // The picture that asked for it is closed while the camera is still opening.
        h.tick();
        h.tick();
        assert_eq!(h.status(), CameraStatus::Off);
        assert_eq!(h.look_again(start), None);
        // It opens after all: nothing holds the stream, so the camera goes off again.
        open.send(()).unwrap();
        assert!(eventually(|| slow.inner.opens() == 1));
        assert!(eventually(|| slow.inner.advance() == 0), "left running");
        assert!(h.current().is_none());
        // Asked for again, it starts afresh.
        open.send(()).unwrap();
        assert!(frames(&mut h, name, start, |h| h.current().is_some()).is_some());
        assert_eq!(slow.inner.opens(), 2);
    }

    #[test]
    fn two_cameras_wanted_in_the_same_frame_both_run() {
        let (wall, desk) = ("Wall camera (hub test)", "Desk webcam (hub test)");
        let fake = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new(wall, wall), CameraInfo::new(desk, desk)],
            Arc::new(|_| Frame::solid(8, 4, [5, 5, 5, 255])),
        ));
        let mut h = CameraHub::new(Arc::clone(&fake) as Arc<dyn CameraBackend>);
        let now = Instant::now();
        // The tracker asks for the desk webcam and a preview for the wall camera, every frame.
        let both = |h: &mut CameraHub| {
            let got = (h.ensure(desk, now).is_some(), h.ensure(wall, now).is_some());
            h.tick();
            got
        };
        assert_eq!(both(&mut h), (false, false));
        assert!(eventually(|| fake.opens() == 2));
        for _ in 0..200 {
            assert_eq!(both(&mut h), (true, true));
        }
        // Each opened once: neither pushed the other out.
        assert_eq!(fake.opens(), 2);
        assert_eq!(fake.advance(), 2);
        assert!(matches!(h.status(), CameraStatus::On { .. }));
        // The preview closes: its camera goes off, the tracker's stays.
        for _ in 0..3 {
            assert!(h.ensure(desk, now).is_some());
            h.tick();
        }
        assert_eq!(fake.advance(), 1);
        assert_eq!(fake.opens(), 2);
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
        /// made and the hub has the last one's answer, or two seconds of real time have gone.
        fn frames(
            &self,
            h: &mut CameraHub,
            at: Instant,
            attempts: usize,
        ) -> Option<Arc<dyn CameraStream>> {
            frames(h, self.name, at, |h| {
                self.attempts() >= attempts && h.wanted.iter().all(|w| w.attempt.is_none())
            })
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
        // The first frame starts an attempt; a few frames later it has failed, and says why.
        assert!(h.ensure(phone.name, start).is_none());
        assert!(phone.frames(&mut h, start, 1).is_none());
        assert_eq!(phone.attempts(), 1);
        assert!(matches!(h.status(), CameraStatus::Failed(_)));
        assert!(h.problem(phone.name).is_some());
        assert!(!h.starting(phone.name), "it is not starting: it failed");
        // A thousand more frames inside the first pause try nothing.
        for ms in 0..1000 {
            assert!(h
                .ensure(phone.name, start + Duration::from_millis(ms))
                .is_none());
            h.tick();
        }
        assert_eq!(phone.attempts(), 1);
        assert!(h.wanted[0].attempt.is_none());
        // With nothing else to draw a frame, the next look is when the pause ends.
        let half = start + FIRST_RETRY / 2;
        assert_eq!(h.look_again(half), Some(FIRST_RETRY / 2));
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
        assert!(h.problem(phone.name).is_none());
    }

    #[test]
    fn looking_again_or_choosing_another_camera_does_not_wait_out_the_pause() {
        let (phone, mut h) = Flaky::hub("Phone to look for again", false);
        let start = Instant::now();
        phone.frames(&mut h, start, 1);
        assert!(h.problem(phone.name).is_some());
        // Looking for cameras again tries it straight away.
        h.refresh();
        phone.frames(&mut h, start, 2);
        assert_eq!(phone.attempts(), 2);
        // Another camera is tried at once, whatever pause the first is in.
        assert!(h.ensure("Other (hub test)", start).is_none());
        assert!(eventually(|| phone.attempts() == 3));
        // Nothing asks for a camera any more: nothing tries one either.
        h.tick();
        h.tick();
        assert!(h.wanted.is_empty());
        assert_eq!(h.status(), CameraStatus::Off);
        assert_eq!(h.look_again(start), None);
        // Asked for again after being let go, the first is tried at once: its pause went
        // with it.
        phone.frames(&mut h, start, 4);
        assert_eq!(phone.attempts(), 4);
        h.close();
        assert!(h.wanted.is_empty());
    }

    #[test]
    fn a_camera_that_stops_keeps_its_last_picture_and_starts_again_by_itself() {
        let (phone, mut h) = Flaky::hub("Phone that drops out", true);
        let start = Instant::now();
        let first = phone.frames(&mut h, start, 1).unwrap();
        // The phone locks: the stream ends with an error, and will not open again.
        phone.works.store(false, Ordering::Release);
        phone.inner.fail("the phone went away");
        let held = phone.frames(&mut h, start, 2).unwrap();
        assert_eq!(phone.attempts(), 2);
        assert!(std::ptr::addr_eq(Arc::as_ptr(&held), Arc::as_ptr(&first)));
        assert!(matches!(h.status(), CameraStatus::Failed(_)));
        assert!(!h.starting(phone.name), "it has a picture, if an old one");
        // It comes back: a new stream replaces the dead one without anyone asking.
        phone.works.store(true, Ordering::Release);
        let back = phone.frames(&mut h, start + FIRST_RETRY, 3).unwrap();
        assert!(back.error().is_none());
        assert!(!std::ptr::addr_eq(Arc::as_ptr(&back), Arc::as_ptr(&first)));
        assert!(matches!(h.status(), CameraStatus::On { .. }));
    }

    /// A phone whose camera has paused: every stream opened before `back` is set sends black
    /// for as long as it stays open, and one opened after shows the room.
    struct Paused {
        name: &'static str,
        black: FakeCamera,
        room: FakeCamera,
        back: AtomicBool,
    }

    impl Paused {
        fn hub(name: &'static str) -> (Arc<Self>, CameraHub) {
            let fake = |v: u8| {
                let frame = Frame::solid(8, 4, [v, v, v, 255]);
                FakeCamera::stepped(
                    vec![CameraInfo::new(name, name)],
                    Arc::new(move |_| frame.clone()),
                )
            };
            let phone = Arc::new(Self {
                name,
                black: fake(0),
                room: fake(90),
                back: AtomicBool::new(false),
            });
            let hub = CameraHub::new(Arc::clone(&phone) as Arc<dyn CameraBackend>);
            (phone, hub)
        }

        /// One camera frame, then the app's frames `secs` after `start` until no attempt to
        /// open the camera is under way. Returns the stream, the status and how long black
        /// is borne.
        fn frame(
            &self,
            h: &mut CameraHub,
            at: Instant,
        ) -> (Arc<dyn CameraStream>, CameraStatus, Duration) {
            self.black.advance();
            self.room.advance();
            let opened = |h: &CameraHub| h.wanted.iter().all(|w| w.attempt.is_none());
            let stream = frames(h, self.name, at, opened).unwrap();
            (stream, h.status(), h.wanted[0].dark.patience)
        }
    }

    impl CameraBackend for Paused {
        fn list(&self) -> Vec<CameraInfo> {
            self.room.list()
        }

        fn open(
            &self,
            device: &str,
            settings: &CaptureSettings,
        ) -> Result<Arc<dyn CameraStream>, lumap_sources::SourceError> {
            if self.back.load(Ordering::Acquire) {
                self.room.open(device, settings)
            } else {
                self.black.open(device, settings)
            }
        }
    }

    #[test]
    fn a_camera_that_sends_no_picture_is_opened_afresh_ever_less_often() {
        let (phone, mut h) = Paused::hub("Phone that paused");
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let (first, ..) = phone.frame(&mut h, at(0));
        // Black while a phone connects is nothing to act on.
        for secs in [1, 5, 8] {
            let (s, status, _) = phone.frame(&mut h, at(secs));
            assert!(s.error().is_none(), "{secs} s in");
            assert!(matches!(status, CameraStatus::On { .. }));
        }
        // Black for eight seconds is a camera that stopped: the stream is ended and says why.
        let held = h.ensure(phone.name, at(9)).unwrap();
        assert!(std::ptr::addr_eq(Arc::as_ptr(&held), Arc::as_ptr(&first)));
        assert!(held.error().is_some_and(|why| why.contains("no picture")));
        // It is opened afresh without anyone asking. The phone is still paused, so that brings
        // no picture: the camera still counts as failed, and the next time is left twice as
        // long.
        let (second, status, patience) = phone.frame(&mut h, at(9));
        assert!(!std::ptr::addr_eq(
            Arc::as_ptr(&second),
            Arc::as_ptr(&first)
        ));
        assert!(second.error().is_none());
        assert!(matches!(status, CameraStatus::Failed(why) if why.contains("no picture")));
        assert_eq!((phone.black.opens(), patience), (2, FIRST_DARK * 2));
        for secs in [10, 18, 25] {
            let (s, ..) = phone.frame(&mut h, at(secs));
            assert!(s.error().is_none(), "{secs} s in");
        }
        assert!(h.ensure(phone.name, at(26)).unwrap().error().is_some());
        // The phone's camera is running again: the next fresh stream shows the room, and
        // black is borne no longer than at first.
        phone.back.store(true, Ordering::Release);
        phone.frame(&mut h, at(26));
        let (back, status, patience) = phone.frame(&mut h, at(27));
        assert!(back.error().is_none());
        assert_eq!(back.latest().unwrap().rgba[0], 90);
        assert!(matches!(status, CameraStatus::On { .. }));
        assert_eq!((phone.room.opens(), patience), (1, FIRST_DARK));
    }

    #[test]
    fn a_scan_keeps_a_camera_that_shows_black_while_its_projector_is_dark() {
        let (phone, mut h) = Paused::hub("Phone in a dark room");
        let start = Instant::now();
        phone.frame(&mut h, start);
        for secs in [1, 9, 60, 200] {
            phone.black.advance();
            let at = start + Duration::from_secs(secs);
            let kept = h.ensure_through_black(phone.name, at).unwrap();
            assert!(kept.error().is_none(), "{secs} s into the scan");
            assert!(matches!(h.status(), CameraStatus::On { .. }));
            h.tick();
        }
        assert_eq!(phone.black.opens(), 1);
        // The scan is over: black is borne as long as ever, counted from now.
        let after = |secs: u64| start + Duration::from_secs(200 + secs);
        phone.black.advance();
        assert!(h.ensure(phone.name, after(7)).unwrap().error().is_none());
        assert!(h.ensure(phone.name, after(8)).unwrap().error().is_some());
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
