//! The show's cameras: which one the show means, their live pictures (one stream a camera,
//! shared by the Setup preview, the scanner, the trackers, the lab and any Camera content), and
//! the cameras the system has.
//!
//! A camera only runs while something uses it: every user calls [`CameraHub::ensure`] each
//! frame it needs pictures, and [`CameraHub::tick`] closes the stream as soon as no feature used
//! it during the current frame.
//!
//! Nothing here ever holds up a frame. Opening a camera takes most of a second even to fail,
//! and up to thirty when a phone is slow to answer, so every attempt runs on a thread of its
//! own: `ensure` answers at once with what it has, and the stream is there a few frames later. A
//! camera that will not open, or that stops, is tried again a little less often each time, and
//! the picture comes back by itself when the camera does (camera content keeps its cameras the
//! same way, with the same [`Reopener`]). Listing the cameras runs a program too, so
//! [`CameraHub::devices`] answers with the list it has while a thread fetches the new one.
//!
//! A camera can also go on running with nothing behind it: a phone streamed as a webcam whose
//! camera stopped (locked, too hot, taken by another app) sends plain black, or a sign on
//! black, for as long as the stream stays open, and often the room again as soon as it is
//! opened afresh. So a stream that has sent nothing else for a while is stopped and started
//! again, and until a picture comes the camera counts as failed, with the reason.

use lumap_sources::live_input::camera::{
    self, CameraBackend, CameraInfo, CameraStream, Reopener, LOOK,
};
use lumap_sources::Frame;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod dark;
pub(crate) mod frozen;
pub mod upright;
use dark::{Dark, WENT_DARK};
use frozen::FrozenWatch;

/// A camera something asked for.
struct Wanted {
    /// Asked for since the last tick.
    used: bool,
    /// The camera, opened and tried again off this thread.
    camera: Reopener,
    /// Whether its stream shows anything.
    dark: Dark,
    /// Whether its stream is sending repeated identical frames.
    frozen: FrozenWatch,
}

impl Wanted {
    /// Why the camera gives no picture: it would not open, it stopped, or it was opened afresh
    /// for sending no picture and none has come since.
    fn problem(&self) -> Option<String> {
        self.camera.problem().or_else(|| {
            (self.camera.stream().is_some() && self.dark.waiting()).then(|| WENT_DARK.to_string())
        })
    }

    fn status(&self) -> CameraStatus {
        match (self.problem(), self.camera.stream()) {
            (Some(why), _) => CameraStatus::Failed(why),
            (None, Some(_)) if self.frozen.is_frozen() => CameraStatus::Frozen {
                name: self.camera.device().to_string(),
                same_frames: self.frozen.same_frames(),
            },
            (None, Some(s)) => CameraStatus::On {
                name: self.camera.device().to_string(),
                size: s.size(),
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
    /// Streaming repeated byte-identical frames (`FROZEN_FRAMES`+ times in a row).
    Frozen {
        /// Device name.
        name: String,
        /// Count of consecutive identical frames.
        same_frames: u32,
    },
    /// It failed; the message says why.
    Failed(String),
}

/// The show's cameras.
pub struct CameraHub {
    backend: Arc<dyn CameraBackend>,
    /// The cameras the system had when it last answered.
    devices: Vec<CameraInfo>,
    /// The list being fetched on another thread, if one is.
    listing: Option<Receiver<Vec<CameraInfo>>>,
    /// The list has been asked for since the hub was made.
    listed: bool,
    /// Every camera asked for since the tick before last. Usually one; a show that draws with
    /// a desk webcam while another camera watches the wall has two.
    wanted: Vec<Wanted>,
    /// The camera a show last chose, kept for a show that names none.
    kept: Option<String>,
    /// The camera last set upright by [`CameraHub::show_view`].
    viewed: Option<String>,
}

/// The camera for a show that names none: the one the last show chose when the computer still
/// has it, or else the first.
fn kept_or_first<'a>(
    kept: Option<&str>,
    mut names: impl Iterator<Item = &'a str> + Clone,
) -> Option<String> {
    kept.filter(|k| names.clone().any(|n| n == *k))
        .or_else(|| names.next())
        .map(str::to_string)
}

impl CameraHub {
    /// A hub over `backend` (the platform's camera, or a fake one in tests).
    pub fn new(backend: Arc<dyn CameraBackend>) -> Self {
        Self {
            backend,
            devices: Vec::new(),
            listing: None,
            listed: false,
            wanted: Vec::new(),
            kept: None,
            viewed: None,
        }
    }

    /// The platform's cameras.
    pub fn platform() -> Self {
        Self::new(camera::backend())
    }

    /// The cameras the system has: listed once, then on [`CameraHub::refresh`].
    ///
    /// Listing runs a program and can take a second, so it happens on a thread of its own. The
    /// first call starts it and has nothing yet; the list is there a few frames later, and
    /// [`CameraHub::looking`] says when one is on its way. Never waits.
    pub fn devices(&mut self) -> &[CameraInfo] {
        if !self.listed {
            self.list();
        }
        self.take_list();
        &self.devices
    }

    /// True while the cameras are being listed: [`CameraHub::devices`] has asked and the
    /// answer has not come. Until it does, an empty list means "not known yet", not "none".
    pub fn looking(&self) -> bool {
        self.listing.is_some()
    }

    /// Starts listing the cameras on a thread of its own, in place of any listing under way.
    fn list(&mut self) {
        let (tx, rx) = channel();
        let backend = Arc::clone(&self.backend);
        // A thread that cannot start drops its sender: the list stays as it was.
        let _ = std::thread::Builder::new()
            .name("lumap-camera-list".into())
            .spawn(move || {
                let _ = tx.send(backend.list());
            });
        self.listing = Some(rx);
        self.listed = true;
    }

    /// Takes the list being fetched, if it has come.
    fn take_list(&mut self) {
        let Some(listing) = &self.listing else { return };
        match listing.try_recv() {
            Ok(devices) => self.devices = devices,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {}
        }
        self.listing = None;
    }

    /// Lists the cameras again (a camera was plugged in), and tries one that would not open
    /// again straight away. The list it had stays until the new one arrives.
    pub fn refresh(&mut self) {
        self.list();
        for w in &mut self.wanted {
            w.camera.hurry();
        }
    }

    /// The camera a show means: its own choice, or the first camera when it has none. `None`
    /// when there is no camera, and while the cameras are still being listed for the first
    /// time ([`CameraHub::looking`]).
    ///
    /// Like [`CameraHub::resolve`], and it remembers a show's choice: opening a show that
    /// names no camera (one made by hand, an old one) keeps the camera in use, where it used
    /// to fall to the first in the list, on a laptop the one in its lid.
    pub fn resolve_kept(&mut self, chosen: &str) -> Option<String> {
        if !chosen.is_empty() {
            if self.kept.as_deref() != Some(chosen) {
                self.kept = Some(chosen.to_string());
            }
            return Some(chosen.to_string());
        }
        let kept = self.kept.clone();
        let names = self.devices().iter().map(|d| d.name.as_str());
        let found = kept_or_first(kept.as_deref(), names);
        if kept.is_some() && found != kept {
            log::warn!("the camera in use is gone; using the first camera");
        }
        found
    }

    /// Remembers `device` as the camera in use, for a show opened next that names none.
    pub fn keep(&mut self, device: &str) {
        if !device.is_empty() {
            self.kept = Some(device.to_string());
        }
    }

    /// Sets the show's camera upright everywhere it is watched (see
    /// [`camera::set_view`]): `chosen` is the show's choice, empty for the one
    /// [`CameraHub::resolve_kept`] would give, as far as it is known without listing the
    /// cameras. A camera the show no longer uses goes back to plain. Call it every frame.
    pub fn show_view(&mut self, chosen: &str, view: upright::CameraView) {
        let device = if chosen.is_empty() {
            self.kept
                .clone()
                .or_else(|| self.devices.first().map(|d| d.name.clone()))
        } else {
            Some(chosen.to_string())
        };
        if self.viewed != device {
            if let Some(old) = self.viewed.take() {
                camera::set_view(&old, upright::CameraView::default());
            }
        }
        if let Some(device) = device {
            camera::set_view(&device, view);
            self.viewed = Some(device);
        }
    }

    /// The camera a show means: its own choice, or the first camera when it has none. `None`
    /// when there is no camera, and while the cameras are still being listed for the first
    /// time ([`CameraHub::looking`]).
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
            .position(|w| w.camera.device() == device)
            .unwrap_or_else(|| {
                self.wanted.push(Wanted {
                    used: true,
                    camera: Reopener::new(device, now),
                    dark: Dark::default(),
                    frozen: FrozenWatch::default(),
                });
                self.wanted.len() - 1
            });
        let wanted = &mut self.wanted[at];
        wanted.used = true;
        match wanted.camera.stream().filter(|s| s.error().is_none()) {
            Some(stream) => {
                if let Some(frame) = stream.latest() {
                    wanted.frozen.observe(stream.frames_seen(), &frame);
                }
                if wanted.dark.gone(&**stream, now) {
                    log::warn!("{device} has sent no picture for a while: starting it again");
                    stream.stop(WENT_DARK);
                    wanted.frozen.reset();
                }
            }
            // A stream that is not there is not watched; one that opens is, from its start.
            None => {
                wanted.dark.forget();
                wanted.frozen.reset();
            }
        }
        wanted.camera.poll(&self.backend, now);
        wanted.camera.stream().cloned()
    }

    /// Stops `device`'s stream so it is opened afresh: a phone that sends only black or a sign
    /// often shows the room again once it is.
    pub fn restart(&mut self, device: &str) {
        if let Some(w) = self.wanted.iter_mut().find(|w| w.camera.device() == device) {
            if let Some(stream) = w.camera.stream() {
                stream.stop(WENT_DARK);
            }
            w.frozen.reset();
        }
    }

    /// [`CameraHub::ensure`] for a scan, which turns its projector black on purpose: in a dark
    /// room the camera then shows plain black for as long as it runs behind, and starting it
    /// again would end the scan. A camera that really stopped is the scan's to notice.
    pub fn ensure_through_black(
        &mut self,
        device: &str,
        now: Instant,
    ) -> Option<Arc<dyn CameraStream>> {
        if let Some(wanted) = self.wanted.iter_mut().find(|w| w.camera.device() == device) {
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
            .any(|w| w.camera.device() == device && w.camera.starting())
    }

    /// Why `device` is not running though something asks for it: the last attempt to open it
    /// failed, or it stopped.
    pub fn problem(&self, device: &str) -> Option<String> {
        self.wanted
            .iter()
            .find(|w| w.camera.device() == device)
            .and_then(Wanted::problem)
    }

    /// How soon to ask again when nothing else would draw a frame: shortly while a camera is
    /// being opened or the cameras are being listed, at the end of the pause while a camera
    /// waits to be tried again, and `None` when every camera wanted is running and the list is
    /// in. The hub only moves when a frame asks it to.
    pub fn look_again(&self, now: Instant) -> Option<Duration> {
        self.wanted
            .iter()
            .filter_map(|w| w.camera.look_again(now))
            .chain(self.looking().then_some(LOOK))
            .min()
    }

    /// Closes every stream nothing used during this app frame. UI camera consumers request
    /// theirs every frame, so leaving Camera turns off the OS privacy indicator on the next
    /// frame instead of keeping the phone/webcam active speculatively. An attempt to open a
    /// camera nobody wants any more is left to finish, and its stream closed as it arrives.
    /// A list of cameras that has arrived is taken in, whether or not anything asked this frame.
    pub fn tick(&mut self) {
        self.wanted.retain_mut(|w| std::mem::take(&mut w.used));
        self.take_list();
    }

    /// Stops the cameras now.
    pub fn close(&mut self) {
        self.wanted.clear();
    }

    /// Stops `device` immediately (without waiting for an idle tick).
    pub fn close_device(&mut self, device: &str) {
        self.wanted.retain(|w| w.camera.device() != device);
    }

    /// Status of a specific `device`, or [`CameraStatus::Off`] when not open.
    #[must_use]
    pub fn status_for(&self, device: &str) -> CameraStatus {
        self.wanted
            .iter()
            .find(|w| w.camera.device() == device)
            .map_or(CameraStatus::Off, Wanted::status)
    }

    /// What the cameras are doing, worst news first: a camera that failed, else frozen, else one
    /// still starting, else the one that is on.
    pub fn status(&self) -> CameraStatus {
        let all: Vec<CameraStatus> = self.wanted.iter().map(Wanted::status).collect();
        let find = |pick: fn(&CameraStatus) -> bool| all.iter().find(|s| pick(s)).cloned();
        find(|s| matches!(s, CameraStatus::Failed(_)))
            .or_else(|| find(|s| matches!(s, CameraStatus::Frozen { .. })))
            .or_else(|| find(|s| *s == CameraStatus::Starting))
            .or_else(|| all.first().cloned())
            .unwrap_or(CameraStatus::Off)
    }

    /// True when `device` is open and flagged as frozen (repeated identical frames).
    #[must_use]
    pub fn is_frozen(&self, device: &str) -> bool {
        self.wanted
            .iter()
            .find(|w| w.camera.device() == device)
            .is_some_and(|w| w.frozen.is_frozen())
    }

    /// The open stream for `device`, if any, without marking it used.
    pub fn stream(&self, device: &str) -> Option<Arc<dyn CameraStream>> {
        self.wanted
            .iter()
            .find(|w| w.camera.device() == device)
            .and_then(|w| w.camera.stream().cloned())
    }

    /// An open stream, if any, without keeping it alive.
    pub fn current(&self) -> Option<Arc<dyn CameraStream>> {
        self.wanted.iter().find_map(|w| w.camera.stream().cloned())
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
    use lumap_sources::live_input::camera::{CaptureSettings, FakeCamera};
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
        /// A slow `inner`, with the sender that lets its attempts through.
        pub fn new(inner: FakeCamera) -> (Arc<Self>, Sender<()>) {
            let (open, gate) = channel();
            let slow = Arc::new(Self {
                inner,
                gate: Mutex::new(gate),
                entered: AtomicUsize::new(0),
            });
            (slow, open)
        }

        /// A hub over a slow `inner`, with the sender that lets its attempts through. Only
        /// opening is slow: the hub already has its list of cameras.
        pub fn hub(inner: FakeCamera) -> (Arc<Self>, Sender<()>, CameraHub) {
            let (slow, open) = Self::new(inner);
            let hub = listed(CameraHub::new(Arc::clone(&slow) as Arc<_>));
            (slow, open, hub)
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

    /// A system whose list of cameras does not come until the test lets it: ffmpeg taking its
    /// time over the device list. Each `()` sent lets one listing through; dropping the sender
    /// lets them all through. Opening is not held up.
    pub struct SlowList {
        /// The cameras it lists in the end.
        pub inner: FakeCamera,
        gate: Mutex<Receiver<()>>,
        entered: AtomicUsize,
    }

    impl SlowList {
        /// A hub over an `inner` that is slow to list, with the sender that lets its listings
        /// through.
        pub fn hub(inner: FakeCamera) -> (Arc<Self>, Sender<()>, CameraHub) {
            let (list, gate) = channel();
            let slow = Arc::new(Self {
                inner,
                gate: Mutex::new(gate),
                entered: AtomicUsize::new(0),
            });
            (Arc::clone(&slow), list, CameraHub::new(slow))
        }

        /// How many listings have begun.
        pub fn entered(&self) -> usize {
            self.entered.load(Ordering::Acquire)
        }
    }

    impl CameraBackend for SlowList {
        fn list(&self) -> Vec<CameraInfo> {
            self.entered.fetch_add(1, Ordering::AcqRel);
            let _ = self.gate.lock().unwrap().recv();
            self.inner.list()
        }

        fn open(
            &self,
            device: &str,
            settings: &CaptureSettings,
        ) -> Result<Arc<dyn CameraStream>, lumap_sources::SourceError> {
            self.inner.open(device, settings)
        }
    }

    /// `hub` once its list of cameras has arrived: the list comes from a thread of its own, so
    /// a test that needs "the first camera" on its first frame waits for it here.
    pub fn listed(mut hub: CameraHub) -> CameraHub {
        assert!(
            eventually(|| {
                hub.devices();
                !hub.looking()
            }),
            "the cameras were never listed"
        );
        hub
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
    use super::fakes::{eventually, listed, Slow, SlowList};
    use super::*;
    use lumap_sources::live_input::camera::{
        CaptureSettings, FakeCamera, FIRST_RETRY, SLOWEST_RETRY,
    };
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
        let mut h = listed(CameraHub::new(Arc::new(FakeCamera::solid(
            name,
            8,
            4,
            [10, 20, 30, 255],
        ))));
        assert_eq!(h.devices().len(), 1);
        assert_eq!(h.resolve("").as_deref(), Some(name));
        assert_eq!(h.resolve("Other").as_deref(), Some("Other"));
        // A show that names no camera keeps the one the last show chose, while it is there.
        assert_eq!(h.resolve_kept("").as_deref(), Some(name));
        assert_eq!(h.resolve_kept("Phone").as_deref(), Some("Phone"));
        assert_eq!(
            h.resolve_kept("").as_deref(),
            Some(name),
            "the phone is gone"
        );
        let two = ["Lid", "Phone"];
        assert_eq!(
            kept_or_first(Some("Phone"), two.into_iter()).as_deref(),
            Some("Phone")
        );
        assert_eq!(kept_or_first(None, two.into_iter()).as_deref(), Some("Lid"));
        assert_eq!(kept_or_first(Some("Phone"), [].into_iter()), None);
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
    fn listing_the_cameras_never_holds_up_the_frame_that_asks() {
        let name = "Camera slow to be listed (hub test)";
        let (system, list, mut h) = SlowList::hub(FakeCamera::solid(name, 8, 4, [10, 20, 30, 255]));
        let now = Instant::now();
        // Nothing lists the cameras until something asks for them.
        assert!(!h.looking());
        assert_eq!(h.look_again(now), None);
        assert_eq!(system.entered(), 0);
        // The frame that first asks has its answer at once, though the system has not given
        // the list: were it fetched on this thread, this call would never return.
        assert!(h.devices().is_empty());
        assert!(h.looking(), "empty means not known yet");
        assert_eq!(h.resolve(""), None, "the first camera is not known yet");
        assert_eq!(h.resolve(name).as_deref(), Some(name), "a chosen one is");
        assert_eq!(h.look_again(now), Some(LOOK), "frames keep coming");
        assert!(eventually(|| system.entered() == 1), "the list is coming");
        // Frames go by while it comes. None of them waits, and none asks the system again.
        for _ in 0..500 {
            assert!(h.devices().is_empty());
            h.tick();
        }
        assert_eq!(system.entered(), 1);
        // The list arrives, and is taken in by a frame that does not even ask for it.
        list.send(()).unwrap();
        assert!(eventually(|| {
            h.tick();
            !h.looking()
        }));
        assert_eq!(h.look_again(now), None);
        assert_eq!(h.resolve("").as_deref(), Some(name));
        assert_eq!(h.devices().len(), 1);
        assert_eq!(system.entered(), 1, "listed once");

        // Looking again keeps the list it has until the new one arrives.
        h.refresh();
        assert!(h.looking());
        assert!(eventually(|| system.entered() == 2));
        for _ in 0..100 {
            assert_eq!(h.devices().len(), 1);
            assert_eq!(h.resolve("").as_deref(), Some(name));
        }
        list.send(()).unwrap();
        assert!(eventually(|| {
            h.devices();
            !h.looking()
        }));
        assert_eq!(h.devices().len(), 1);
        assert_eq!(system.entered(), 2);
        // Opening its camera was never held up by the listing.
        assert!(frames(&mut h, name, now, |h| h.current().is_some()).is_some());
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
                self.attempts() >= attempts && h.wanted.iter().all(|w| !w.camera.opening())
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
        assert!(!h.wanted[0].camera.opening());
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
        // The search for cameras `refresh` started may still be running on a busy computer:
        // that is a reason to look again, not a pause. Once it is in, there is none.
        assert!(eventually(|| {
            h.take_list();
            !h.looking()
        }));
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
