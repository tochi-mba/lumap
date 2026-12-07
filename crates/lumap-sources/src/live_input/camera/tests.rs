//! Camera tests.

#![allow(clippy::expect_used)]

use super::parse::explain;
use super::{shared, CameraBackend, CameraInfo, CameraStream, CaptureSettings, FakeCamera};
use crate::SourceError;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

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

#[test]
fn camera_content_carries_on_with_the_stream_that_replaces_one_that_stopped() {
    let name = "content camera (sources test)";
    let cameras = FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|n| crate::Frame::solid(2, 1, [n as u8 + 1, 0, 0, 255])),
    );
    let settings = CaptureSettings::default();
    // The show's content opens the camera, by no name at all: the first one listed.
    let mut content = super::open_source_with(&cameras, "cam", "").expect("opens");
    assert!(content.is_live());
    assert!(content.frame(0.0).is_none(), "no picture yet");
    cameras.advance();
    cameras.advance();
    assert_eq!(content.frame(0.0).expect("a picture").rgba[0], 2);
    // The camera stops. Nothing has started it again: the content keeps its last picture.
    cameras.stop_all("the phone paused");
    assert_eq!(content.frame(0.0).expect("the last picture").rgba[0], 2);
    assert_eq!(
        cameras.opens(),
        1,
        "content never opens a camera while drawing"
    );
    // The editor starts it again: the content shows the new stream's pictures.
    let again = shared(&cameras, name, &settings).expect("opens again");
    cameras.advance();
    assert_eq!(content.frame(0.0).expect("a new picture").rgba[0], 1);
    cameras.advance();
    assert_eq!(content.frame(0.0).expect("and the next").rgba[0], 2);
    assert_eq!(cameras.opens(), 2);
    drop(again);
    cameras.advance();
    assert_eq!(
        content.frame(0.0).expect("still running").rgba[0],
        3,
        "the content keeps the camera open by itself"
    );
}

/// A camera whose `open` waits until the test lets it through (or drops the sender).
struct Slow {
    inner: FakeCamera,
    gate: Mutex<Receiver<()>>,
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
        let _ = super::lock(&self.gate).recv();
        self.inner.open(device, settings)
    }
}

#[test]
fn a_camera_that_is_slow_to_open_holds_up_nothing_but_itself() {
    let name = "slow camera (sources test)";
    let (open, gate) = channel();
    let slow = Arc::new(Slow {
        inner: fake(name),
        gate: Mutex::new(gate),
    });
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
