#![allow(clippy::unwrap_used)]
use super::{
    channel, Arc, CameraBackend, CameraHub, CameraInfo, CameraStream, Duration, Instant, Receiver,
};
use crate::live_input::camera::{CaptureSettings, FakeCamera};
use crate::Frame;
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
    /// Whether it keeps its streams, and its cameras turned off, apart from the system's.
    own_scope: bool,
}

impl Slow {
    /// A slow `inner`, with the sender that lets its attempts through.
    pub fn new(inner: FakeCamera) -> (Arc<Self>, Sender<()>) {
        Self::build(inner, false)
    }

    /// [`Slow::new`] in `inner`'s scope rather than the system's, so that turning its cameras
    /// off reaches no other test.
    pub fn scoped(inner: FakeCamera) -> (Arc<Self>, Sender<()>) {
        Self::build(inner, true)
    }

    fn build(inner: FakeCamera, own_scope: bool) -> (Arc<Self>, Sender<()>) {
        let (open, gate) = channel();
        let slow = Arc::new(Self {
            inner,
            gate: Mutex::new(gate),
            entered: AtomicUsize::new(0),
            own_scope,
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
    fn scope(&self) -> u64 {
        if self.own_scope {
            self.inner.scope()
        } else {
            0
        }
    }

    fn list(&self) -> Vec<CameraInfo> {
        self.inner.list()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, crate::SourceError> {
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
    ) -> Result<Arc<dyn CameraStream>, crate::SourceError> {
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

/// Waits, in real time, for something another thread does (ten seconds at most, for a slow machine).
pub fn eventually(mut what: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    what()
}

/// Picture `n` of a furnished room, 64 by 36: in colour, or as a camera's night vision shows it.
/// Every picture differs from the one before, as a real camera's do.
pub fn room(n: u32, grey: bool) -> Frame {
    Frame::from_fn(64, 36, |x, y| {
        // Eight by six things of different brightness, and a little grain.
        let v = 60 + ((x / 8 * 7 + y / 6 * 5) % 9) as u8 * 16 + ((x + y + n) % 3) as u8;
        if grey {
            [v, v, v, 255]
        } else {
            [v, v - 12, v - 30, 255]
        }
    })
}

/// Has `hub` look at the room through `device` once a second, for the seconds in `secs` after
/// `from`: no test waits for a camera's watches. `show` is given each picture, for the camera
/// to send.
pub fn watch_room(
    hub: &mut CameraHub,
    device: &str,
    from: Instant,
    secs: std::ops::Range<u32>,
    grey: bool,
    mut show: impl FnMut(Frame),
) {
    for s in secs {
        show(room(s, grey));
        hub.ensure(device, from + Duration::from_secs(u64::from(s)));
    }
}
