//! Camera tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::parse::explain;
use super::source::CameraSource;
use super::{
    shared, CameraBackend, CameraInfo, CameraStream, CaptureSettings, FakeCamera, FakeRig,
    FIRST_RETRY, SLOWEST_RETRY,
};
use crate::{FrameSource, SourceError, SourceSet, Standby};
use lumap_core::project::{Project, Source, SourceKind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Running cameras are shared by name across the whole process, so each test names its own.
fn fake(name: &str) -> FakeCamera {
    FakeCamera::solid(name, 4, 2, [1, 2, 3, 255])
}

#[test]
fn a_camera_runs_once_however_many_share_it_and_is_replaced_when_it_stops() {
    let name = "shared camera (sources test)";
    let cameras = fake(name);
    let settings = CaptureSettings::default();
    let first = shared(&cameras, name, &settings).expect("opens");
    let second = shared(&cameras, name, &settings).expect("shared");
    assert!(std::ptr::addr_eq(Arc::as_ptr(&first), Arc::as_ptr(&second)));
    assert_eq!(cameras.opens(), 1);
    // The first camera, by no name at all, is the same stream.
    let unnamed = shared(&cameras, "", &settings).expect("the first camera");
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&first),
        Arc::as_ptr(&unnamed)
    ));
    // A stream that stopped is not handed out again: the camera is started afresh.
    cameras.fail("unplugged");
    let again = shared(&cameras, name, &settings).expect("opens again");
    assert!(again.error().is_none());
    assert_eq!(cameras.opens(), 2);
    // Once nothing holds it the camera stops, and the next caller starts it.
    drop((first, second, unnamed, again));
    assert_eq!(cameras.advance(), 0, "left running");
    let later = shared(&cameras, name, &settings).expect("opens");
    assert_eq!(cameras.opens(), 3);
    drop(later);
    // A camera that is not there is an error, and no camera at all is one too.
    assert!(shared(&cameras, "no such camera (sources test)", &settings).is_err());
    let none = FakeCamera::stepped(Vec::new(), Arc::new(|_| crate::Frame::solid(1, 1, [0; 4])));
    assert!(shared(&none, "", &settings).is_err());
}

/// A camera whose `open` waits until the test lets it through (or drops the sender).
struct Slow {
    inner: FakeCamera,
    gate: Mutex<Receiver<()>>,
    entered: AtomicUsize,
}

impl Slow {
    /// A slow camera called `name`, with the sender that lets its attempts through.
    fn new(name: &str) -> (Arc<Self>, Sender<()>) {
        let (open, gate) = channel();
        let slow = Arc::new(Self {
            inner: fake(name),
            gate: Mutex::new(gate),
            entered: AtomicUsize::new(0),
        });
        (slow, open)
    }

    /// How many attempts to open it have begun.
    fn entered(&self) -> usize {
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
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        self.entered.fetch_add(1, Ordering::AcqRel);
        let _ = super::lock(&self.gate).recv();
        self.inner.open(device, settings)
    }
}

/// Waits, in real time, for something another thread does (two seconds at most).
fn eventually(mut what: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    what()
}

/// A show whose only content is the camera `device`, as source `cam`.
fn show_with_camera(device: &str) -> Project {
    let mut show = Project::default();
    show.sources.push(Source {
        id: "cam".into(),
        kind: SourceKind::Camera {
            device: device.into(),
        },
    });
    show
}

/// The colour of [`fake`]'s picture, and of the black a camera source shows before it.
const PICTURE: [u8; 4] = [1, 2, 3, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

#[test]
fn a_camera_that_is_slow_to_open_holds_up_nothing_but_itself() {
    let name = "slow camera (sources test)";
    let (slow, open) = Slow::new(name);
    let settings = CaptureSettings::default();
    // Two callers ask for the slow camera at once, each on a thread of its own.
    let ask = |slow: &Arc<Slow>| {
        let slow = Arc::clone(slow);
        std::thread::spawn(move || shared(slow.as_ref(), name, &settings))
    };
    let (one, two) = (ask(&slow), ask(&slow));
    // While it opens, another camera opens as if nothing were going on. (Were the slow one
    // holding everything up, this call would never return: nothing has let it through yet.)
    let other = "quick camera (sources test)";
    let quick = fake(other);
    let stream = shared(&quick, other, &settings).expect("opens at once");
    assert_eq!(stream.size(), (4, 2));
    assert!(!one.is_finished() && !two.is_finished());
    // Let one attempt through: both callers get the one stream it started.
    open.send(()).expect("an opener is waiting");
    let one = one.join().expect("no panic").expect("opens");
    let two = two.join().expect("no panic").expect("shared");
    assert!(std::ptr::addr_eq(Arc::as_ptr(&one), Arc::as_ptr(&two)));
    assert_eq!(slow.inner.opens(), 1);
}

#[test]
fn a_camera_that_will_not_start_is_explained_in_plain_words() {
    // What ffmpeg says for a phone used as a webcam once the phone has locked.
    let locked = [
        "[in#0 @ 0000022eec0d9f40] Error opening input: I/O error / Error opening input",
        "file video=Phone (Windows Virtual Camera). / Error opening input files: I/O error",
    ]
    .join(" ");
    let said = explain(&locked);
    assert!(!said.contains("  "), "one space between words: {said}");
    assert!(
        said.starts_with("it is connected but will not start"),
        "{said}"
    );
    assert!(
        said.contains("unlock it") && said.ends_with("(i/o error)"),
        "{said}"
    );
    assert!(
        explain("Could not run graph (sometimes caused by a device already in use)")
            .contains("another program is using the camera")
    );
    // A camera that has gone.
    let gone = explain("[dshow @ 000001] Could not find video device with name [Phone].");
    assert!(gone.starts_with("it is no longer connected"), "{gone}");
    assert!(explain("/dev/video7: No such file or directory").contains("no longer connected"));
    // Anything else is passed on untouched.
    assert_eq!(
        explain("Unrecognized option 'fps_mode'"),
        "Unrecognized option 'fps_mode'"
    );
    assert_eq!(explain(""), "");
}

#[test]
fn opening_a_show_with_a_slow_camera_returns_at_once_and_the_picture_arrives_later() {
    let name = "slow content camera (sources test)";
    let (slow, open) = Slow::new(name);
    let cameras: Arc<dyn CameraBackend> = Arc::clone(&slow) as Arc<_>;
    // Opening the show's sources opens no camera: nothing has asked the phone anything yet.
    // (Were the camera opened here, this call would never return: nothing lets it through.)
    let (mut set, errors) = SourceSet::open_with(&show_with_camera(name), Path::new("."), &cameras);
    assert!(errors.is_empty(), "a camera is never a failure to report");
    assert_eq!(slow.entered(), 0);
    assert_eq!(set.live_ids(), ["cam"]);
    assert_eq!(set.standby("cam"), Some(Standby::Starting));
    assert_eq!(set.standby("no such source"), None);
    // The first poll starts the camera on a thread of its own and has black to show, not the
    // magenta of a source that is missing.
    set.poll();
    assert_eq!(set.frame("cam").expect("black").pixel(0, 0), BLACK);
    assert!(eventually(|| slow.entered() == 1), "the camera is opening");
    // Frames go by while it opens. None of them waits, and none starts a second attempt.
    for _ in 0..500 {
        set.poll();
        assert_eq!(set.frame("cam").expect("black").pixel(0, 0), BLACK);
    }
    assert_eq!(slow.entered(), 1);
    assert_eq!(set.standby("cam"), Some(Standby::Starting));
    // The camera answers: its picture is there on a poll soon after, without anyone asking.
    open.send(()).expect("an opener is waiting");
    assert!(eventually(|| {
        set.poll();
        set.frame("cam").is_some_and(|f| f.pixel(0, 0) == PICTURE)
    }));
    assert_eq!(set.frame("cam").expect("the picture").width, 4);
    assert_eq!(set.standby("cam"), None);
    assert_eq!(slow.entered(), 1);
    // Dropping the sources stops the camera.
    drop(set);
    assert_eq!(slow.inner.advance(), 0, "left running");
}

/// A camera that opens only while `works` is set, counting every attempt.
struct Flaky {
    inner: FakeCamera,
    works: AtomicBool,
    attempts: AtomicUsize,
}

impl Flaky {
    fn new(name: &str, works: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: fake(name),
            works: AtomicBool::new(works),
            attempts: AtomicUsize::new(0),
        })
    }

    fn attempts(&self) -> usize {
        self.attempts.load(Ordering::Acquire)
    }

    /// Polls `source` as frames at `at` would until this many attempts have been made and the
    /// last one's answer is in (`done`), or two seconds of real time have gone: cameras open on
    /// another thread. Returns the colour shown.
    fn frames(
        &self,
        source: &mut CameraSource,
        at: Instant,
        attempts: usize,
        done: impl Fn(&CameraSource) -> bool,
    ) -> [u8; 4] {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let shown = source.frame_at(at).pixel(0, 0);
            let answered = self.attempts() >= attempts && !source.camera.opening();
            if (answered && done(source)) || Instant::now() > deadline {
                return shown;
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
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        self.attempts.fetch_add(1, Ordering::AcqRel);
        if self.works.load(Ordering::Acquire) {
            self.inner.open(device, settings)
        } else {
            // A camera the fake does not have: its ordinary "cannot open" error.
            self.inner.open("locked (sources test)", settings)
        }
    }
}

/// True once the source says why its camera is away.
fn away(source: &CameraSource) -> bool {
    matches!(source.standby(), Some(Standby::Retrying(_)))
}

/// True once the source has its camera's picture.
fn back(source: &CameraSource) -> bool {
    source.standby().is_none()
}

#[test]
fn camera_content_that_will_not_open_is_tried_again_ever_less_often_and_comes_back() {
    let name = "locked content camera (sources test)";
    let phone = Flaky::new(name, false);
    let mut source = CameraSource::new(Arc::clone(&phone) as Arc<_>, name);
    assert!(source.is_live());
    assert_eq!(source.standby(), Some(Standby::Starting));
    let start = Instant::now();
    // The first frame starts an attempt; a few frames later it has failed, and says why. The
    // content is black, not the magenta of a source that is missing, and nothing waited.
    assert_eq!(phone.frames(&mut source, start, 1, away), BLACK);
    assert_eq!(phone.attempts(), 1);
    let Some(Standby::Retrying(why)) = source.standby() else {
        panic!("it is not starting any more: it failed")
    };
    assert!(why.contains("no camera by that name"), "{why}");
    // A thousand more frames inside the first pause try nothing.
    for ms in 0..1000 {
        assert_eq!(
            source
                .frame_at(start + Duration::from_millis(ms))
                .pixel(0, 0),
            BLACK
        );
    }
    assert_eq!(phone.attempts(), 1);
    // After the pause one attempt runs, off this thread, however many frames ask; the next
    // pause is twice as long, and it stops growing at the slowest.
    let second = start + FIRST_RETRY;
    phone.frames(&mut source, second, 2, away);
    for _ in 0..100 {
        phone.frames(&mut source, second + FIRST_RETRY, 2, away);
    }
    assert_eq!(phone.attempts(), 2);
    let third = second + FIRST_RETRY * 2;
    phone.frames(&mut source, third, 3, away);
    assert_eq!(phone.attempts(), 3);
    let mut at = third;
    for n in 4..7 {
        at += SLOWEST_RETRY;
        phone.frames(
            &mut source,
            at.checked_sub(Duration::from_millis(1)).unwrap(),
            n - 1,
            away,
        );
        assert_eq!(phone.attempts(), n - 1);
        phone.frames(&mut source, at, n, away);
        assert_eq!(phone.attempts(), n);
    }
    // The phone is unlocked: the next attempt brings the picture by itself.
    phone.works.store(true, Ordering::Release);
    assert_eq!(
        phone.frames(&mut source, at + SLOWEST_RETRY, 7, back),
        PICTURE
    );
    assert_eq!(phone.attempts(), 7);
    assert_eq!(source.standby(), None);
}

#[test]
fn camera_content_that_drops_out_keeps_its_last_picture_and_returns_by_itself() {
    let name = "content camera that drops out (sources test)";
    // A camera whose every picture is a shade brighter than the last, so a new one shows.
    let phone = Arc::new(Flaky {
        inner: FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(|n| crate::Frame::solid(4, 2, [n as u8 + 1, 0, 0, 255])),
        ),
        works: AtomicBool::new(true),
        attempts: AtomicUsize::new(0),
    });
    let mut source = CameraSource::new(Arc::clone(&phone) as Arc<_>, name);
    let start = Instant::now();
    // It opens, and is black until its first picture arrives.
    assert_eq!(phone.frames(&mut source, start, 1, back), BLACK);
    assert_eq!(phone.inner.advance(), 1);
    assert_eq!(source.frame_at(start).pixel(0, 0), [1, 0, 0, 255]);
    assert_eq!(phone.inner.advance(), 1);
    assert_eq!(source.frame_at(start).pixel(0, 0), [2, 0, 0, 255]);
    // The phone locks: the stream ends with an error and will not open again. The content
    // keeps the last picture it had, and says why the camera is away.
    phone.works.store(false, Ordering::Release);
    phone.inner.fail("the phone went away");
    assert_eq!(phone.frames(&mut source, start, 2, away), [2, 0, 0, 255]);
    assert_eq!(phone.attempts(), 2);
    assert!(away(&source));
    // It comes back after the pause, without anyone asking: the old picture stays up until the
    // new stream's first one arrives, then the content is live again.
    phone.works.store(true, Ordering::Release);
    let later = start + FIRST_RETRY;
    assert_eq!(phone.frames(&mut source, later, 3, back), [2, 0, 0, 255]);
    assert_eq!(phone.attempts(), 3);
    assert_eq!(phone.inner.advance(), 1, "one stream: the new one");
    assert_eq!(source.frame_at(later).pixel(0, 0), [1, 0, 0, 255]);
    assert_eq!(source.standby(), None);
}

#[test]
fn reopening_a_shows_sources_keeps_a_camera_that_is_running() {
    let (name, other) = (
        "camera kept across a reload (sources test)",
        "camera chosen instead (sources test)",
    );
    let cameras = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name), CameraInfo::new(other, other)],
        Arc::new(|_| crate::Frame::solid(4, 2, PICTURE)),
    ));
    let backend: Arc<dyn CameraBackend> = Arc::clone(&cameras) as Arc<_>;
    let show = show_with_camera(name);
    let (mut first, _) = SourceSet::open_with(&show, Path::new("."), &backend);
    first.poll();
    assert!(eventually(|| {
        first.poll();
        first.standby("cam").is_none()
    }));
    assert_eq!(cameras.advance(), 1);
    first.poll();
    assert_eq!(
        first.frame("cam").expect("the picture").pixel(0, 0),
        PICTURE
    );
    // Something else in the show is edited and every source is opened again. The camera
    // content is the same, so its running camera and its picture move to the new set: the
    // camera is not opened a second time, and the content never goes black.
    let (mut second, _) = SourceSet::open_with(&show, Path::new("."), &backend);
    second.keep_cameras(&mut first);
    drop(first);
    assert_eq!(second.frame("cam").expect("kept").pixel(0, 0), PICTURE);
    assert_eq!(second.standby("cam"), None);
    for _ in 0..50 {
        second.poll();
        assert_eq!(second.frame("cam").expect("kept").pixel(0, 0), PICTURE);
    }
    assert_eq!(cameras.opens(), 1);
    assert_eq!(cameras.advance(), 1, "still the one stream");
    // The content is pointed at another camera: that one is new, so it starts from black,
    // and the camera no longer shown is let go.
    let (mut third, _) = SourceSet::open_with(&show_with_camera(other), Path::new("."), &backend);
    third.keep_cameras(&mut second);
    assert!(third.frame("cam").is_none(), "nothing kept");
    assert_eq!(third.standby("cam"), Some(Standby::Starting));
    third.poll();
    assert_eq!(third.frame("cam").expect("black").pixel(0, 0), BLACK);
    drop(second);
    assert!(eventually(|| {
        third.poll();
        third.standby("cam").is_none()
    }));
    assert_eq!(cameras.opens(), 2);
    assert_eq!(cameras.advance(), 1, "the first camera was let go");
    // A source put in by hand is not a camera the set knows how to keep.
    third.insert(
        "cam".into(),
        Box::new(crate::StaticSource(Arc::new(crate::Frame::solid(
            1, 1, [9; 4],
        )))),
    );
    let (mut fourth, _) = SourceSet::open_with(&show_with_camera(other), Path::new("."), &backend);
    fourth.keep_cameras(&mut third);
    assert_eq!(fourth.standby("cam"), Some(Standby::Starting));
}

#[test]
fn making_camera_content_opens_nothing() {
    // Through the platform's own cameras: the source exists at once, and until something polls
    // it no camera is listed or opened (this test never polls, so it touches no hardware).
    let source = crate::open_source(
        &show_with_camera("camera nobody opens (sources test)").sources[0],
        Path::new("."),
    )
    .expect("a camera source never fails to be made");
    assert!(source.is_live());
    assert_eq!(source.standby(), Some(Standby::Starting));
    let (set, errors) = SourceSet::open(
        &show_with_camera("camera nobody opens (sources test)"),
        Path::new("."),
    );
    assert!(errors.is_empty());
    assert_eq!(set.standby("cam"), Some(Standby::Starting));
}

#[test]
fn camera_content_that_names_no_camera_shows_the_shows_camera_and_follows_it() {
    // A laptop with its own webcam, which the system lists first, and a phone.
    let (webcam, phone) = (
        "laptop webcam (sources test)",
        "phone the show chose (sources test)",
    );
    let (seen_by_webcam, seen_by_phone) = ([10, 0, 0, 255], [0, 20, 0, 255]);
    let rig = Arc::new(FakeRig::new(vec![
        FakeCamera::solid(webcam, 4, 2, seen_by_webcam),
        FakeCamera::solid(phone, 4, 2, seen_by_phone),
    ]));
    let backend: Arc<dyn CameraBackend> = Arc::clone(&rig) as Arc<_>;
    let shows = |set: &mut SourceSet, colour: [u8; 4]| {
        eventually(|| {
            set.poll();
            set.frame("cam").is_some_and(|f| f.pixel(0, 0) == colour)
        })
    };
    // The show chose the phone in Setup, and its camera content names no camera.
    let mut show = show_with_camera("");
    show.camera.device = phone.into();
    let (mut set, _) = SourceSet::open_with(&show, Path::new("."), &backend);
    assert!(shows(&mut set, seen_by_phone), "the show's camera");
    assert_eq!(
        rig.camera(0).opens(),
        0,
        "the first camera listed was opened"
    );
    // Frame after frame of the same show changes nothing.
    for _ in 0..100 {
        set.sync(&show);
        set.poll();
    }
    assert_eq!(rig.camera(1).opens(), 1);

    // The show chooses the webcam instead: the content goes to it, by way of black, and the
    // phone is let go.
    show.camera.device = webcam.into();
    set.sync(&show);
    set.poll();
    assert_eq!(set.frame("cam").expect("black").pixel(0, 0), BLACK);
    assert!(shows(&mut set, seen_by_webcam), "it follows the show");
    assert_eq!(rig.camera(1).advance(), 0, "the phone was left running");

    // Content that names a camera shows that one, whatever the show has chosen.
    show.sources[0].kind = SourceKind::Camera {
        device: phone.into(),
    };
    set.sync(&show);
    assert!(shows(&mut set, seen_by_phone), "the camera it names");
    assert_eq!(rig.camera(0).advance(), 0, "the webcam was left running");

    // With no camera chosen anywhere, it is the first camera the system lists.
    show.sources[0].kind = SourceKind::Camera {
        device: String::new(),
    };
    show.camera.device = String::new();
    set.sync(&show);
    assert!(shows(&mut set, seen_by_webcam), "the first camera");

    // Reopening the sources keeps the camera only while the show still means the same one.
    let (mut same, _) = SourceSet::open_with(&show, Path::new("."), &backend);
    same.keep_cameras(&mut set);
    assert_eq!(same.standby("cam"), None, "kept");
    show.camera.device = phone.into();
    let (mut other, _) = SourceSet::open_with(&show, Path::new("."), &backend);
    other.keep_cameras(&mut same);
    assert_eq!(
        other.standby("cam"),
        Some(Standby::Starting),
        "a new camera"
    );
    // A camera the rig does not have is an error like any other.
    assert!(rig
        .open("no such camera (sources test)", &CaptureSettings::default())
        .is_err());
}

#[test]
fn a_camera_that_ran_steadily_is_opened_again_at_once_and_one_that_keeps_dropping_waits() {
    use super::{Reopener, STEADY};
    let name = "camera that drops after a steady run (sources test)";
    let camera = Arc::new(fake(name));
    let backend = Arc::clone(&camera) as Arc<dyn CameraBackend>;
    let start = Instant::now();
    let mut r = Reopener::new(name, start);
    // Polls at `at` until an attempt has been answered.
    let answered = |r: &mut Reopener, at: Instant| {
        r.poll(&backend, at);
        assert!(r.opening(), "an attempt starts");
        assert!(eventually(|| {
            r.poll(&backend, at);
            !r.opening()
        }));
    };
    answered(&mut r, start);
    assert!(r.running());
    assert_eq!(camera.opens(), 1);
    // Two quick drops in a row: the first is opened again at once, the second waits.
    camera.fail("dropped");
    answered(&mut r, start);
    assert_eq!(camera.opens(), 2);
    camera.fail("dropped");
    r.poll(&backend, start);
    assert!(!r.opening(), "the second quick drop waits");
    assert_eq!(r.look_again(start), Some(FIRST_RETRY));
    answered(&mut r, start + FIRST_RETRY);
    assert_eq!(camera.opens(), 3);
    // It runs steadily, then drops: opened again at once, the quick drops forgotten.
    let later = start + FIRST_RETRY + STEADY;
    r.poll(&backend, later);
    assert!(r.running());
    camera.fail("one blink after a long run");
    answered(&mut r, later);
    assert_eq!(camera.opens(), 4);
    assert!(r.running());
    // And the next quick drop after that is again opened at once, as the first of a run.
    camera.fail("dropped");
    answered(&mut r, later);
    assert_eq!(camera.opens(), 5);
}

#[test]
fn camera_content_whose_pictures_stop_is_opened_again_with_the_same_pauses() {
    use super::{QUIET, STEADY};
    let name = "content camera that freezes (sources test)";
    // A phone's Wi-Fi webcam: each picture a shade brighter than the last, and none at all
    // unless the test sends one, while the stream stays open and says nothing is wrong.
    let phone = Arc::new(Flaky {
        inner: FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(|n| crate::Frame::solid(4, 2, [n as u8 + 1, 0, 0, 255])),
        ),
        works: AtomicBool::new(true),
        attempts: AtomicUsize::new(0),
    });
    let mut source = CameraSource::new(Arc::clone(&phone) as Arc<_>, name);
    let step = Duration::from_millis(500);
    // Frames every half second from `from` until just short of `until`, the picture frozen.
    let frozen = |source: &mut CameraSource, from: Instant, until: Instant| {
        let mut at = from;
        while at + step < until {
            at += step;
            source.frame_at(at);
        }
    };
    let start = Instant::now();
    phone.frames(&mut source, start, 1, back);
    assert_eq!(phone.inner.advance(), 1);
    assert_eq!(source.frame_at(start).pixel(0, 0), [1, 0, 0, 255]);

    // Its pictures stop. Until QUIET has gone by it is left alone.
    frozen(&mut source, start, start + QUIET);
    assert_eq!(phone.attempts(), 1);
    assert!(back(&source), "a short gap is not a frozen camera");
    // Then it is stopped and, as the first quick drop in a row, opened again at once. The last
    // picture stays up until the new stream sends one.
    let first_freeze = start + QUIET;
    assert_eq!(
        phone.frames(&mut source, first_freeze, 2, back),
        [1, 0, 0, 255]
    );
    assert_eq!(phone.attempts(), 2);
    assert_eq!(phone.inner.advance(), 1, "one stream: the new one");
    assert_eq!(source.frame_at(first_freeze).pixel(0, 0), [1, 0, 0, 255]);

    // It freezes again soon after: a second quick drop waits the first pause, and says why.
    frozen(&mut source, first_freeze, first_freeze + QUIET);
    let second_freeze = first_freeze + QUIET;
    source.frame_at(second_freeze);
    assert!(away(&source), "a frozen camera is said to be away");
    let Some(Standby::Retrying(why)) = source.standby() else {
        panic!("the frozen camera says why it is away")
    };
    assert!(why.contains("stopped sending pictures"), "{why}");
    for ms in (0..FIRST_RETRY.as_millis()).step_by(100) {
        source.frame_at(second_freeze + Duration::from_millis(ms as u64));
    }
    assert_eq!(phone.attempts(), 2, "it waits out the pause");
    let third = second_freeze + FIRST_RETRY;
    phone.frames(&mut source, third, 3, back);
    assert_eq!(phone.attempts(), 3);

    // It runs steadily, then freezes: opened again at once, the quick drops forgotten.
    let mut at = third;
    while at < third + STEADY {
        at += step;
        phone.inner.advance();
        source.frame_at(at);
    }
    assert!(back(&source));
    frozen(&mut source, at, at + QUIET);
    phone.frames(&mut source, at + QUIET, 4, back);
    assert_eq!(
        phone.attempts(),
        4,
        "a steady camera is opened again at once"
    );
    assert_eq!(source.standby(), None);
}

#[test]
fn the_camera_hub_s_reopener_leaves_a_quiet_stream_to_the_hub() {
    use super::{Reopener, QUIET};
    let name = "hub camera that goes quiet (sources test)";
    let camera = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|n| crate::Frame::solid(4, 2, [n as u8 + 1, 0, 0, 255])),
    ));
    let backend = Arc::clone(&camera) as Arc<dyn CameraBackend>;
    let start = Instant::now();
    let mut r = Reopener::new(name, start);
    r.poll(&backend, start);
    assert!(eventually(|| {
        r.poll(&backend, start);
        r.running()
    }));
    camera.advance();
    let mut at = start;
    while at < start + QUIET * 2 {
        at += Duration::from_millis(500);
        r.poll(&backend, at);
    }
    assert!(
        r.running(),
        "only a reopener that asks notices a quiet stream"
    );
    assert_eq!(camera.opens(), 1);
}
