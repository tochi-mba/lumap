//! Camera content's quiet watch: the last resort for a stream that stays open and sends
//! nothing. It holds back for an action camera and for a stream the camera hub watches, and it
//! backs off further with each quiet stop in a row.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::source::CameraSource;
use super::{CameraBackend, CameraInfo, FakeCamera, QUIET};
use crate::camera_hub::frozen::{FIRST_WAIT, SLOWEST};
use crate::camera_hub::{CameraHub, WENT_QUIET};
use crate::{FrameSource, Standby};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The app's frames, every half second.
const STEP: Duration = Duration::from_millis(500);

/// A camera called `name` that sends a picture only when the test asks, each a shade brighter
/// than the last, while its stream stays open and says nothing is wrong: a phone's Wi-Fi webcam
/// as it lags.
fn phone(name: &str) -> Arc<FakeCamera> {
    Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|n| crate::Frame::solid(4, 2, [(n % 250) as u8 + 1, 0, 0, 255])),
    ))
}

/// Polls `source` as a frame at `at` would until `opens` streams have been opened and its
/// camera runs: cameras open on a thread of their own. Five seconds of real time at most.
fn settle(source: &mut CameraSource, camera: &FakeCamera, at: Instant, opens: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        source.frame_at(at);
        if camera.opens() >= opens && !source.camera.opening() && source.camera.running() {
            return;
        }
        assert!(Instant::now() < deadline, "the camera never opened");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Frames from `from` until `until` with a new picture on each when `pictures`. Returns the
/// time of the last frame.
fn frames(
    source: &mut CameraSource,
    camera: &FakeCamera,
    from: Instant,
    until: Instant,
    pictures: bool,
) -> Instant {
    let mut at = from;
    while at < until {
        at += STEP;
        if pictures {
            camera.advance();
        }
        source.frame_at(at);
    }
    at
}

#[test]
fn an_action_camera_that_goes_quiet_for_a_minute_is_not_stopped() {
    // An action camera streams once each time it is switched on: stopping it for a stall on its
    // Wi-Fi would lose it until somebody power-cycles it.
    let name = "actioncam://127.0.0.9:8080";
    let camera = phone(name);
    let mut source = CameraSource::new(Arc::clone(&camera) as Arc<dyn CameraBackend>, name);
    let start = Instant::now();
    settle(&mut source, &camera, start, 1);
    camera.advance();
    assert_eq!(source.frame_at(start).pixel(0, 0), [1, 0, 0, 255]);
    let at = frames(
        &mut source,
        &camera,
        start,
        start + Duration::from_mins(1),
        false,
    );
    assert_eq!(camera.opens(), 1, "never opened afresh");
    let stream = source.camera.stream().expect("its stream");
    assert_eq!(stream.error(), None, "its one stream is left running");
    assert_eq!(source.standby(), None);
    // The stall passes and the pictures carry on in the same stream.
    camera.advance();
    assert_eq!(source.frame_at(at).pixel(0, 0), [2, 0, 0, 255]);
}

#[test]
fn a_stream_the_camera_hub_watches_is_left_to_the_hub() {
    let name = "phone the hub also watches (quiet test)";
    let camera = phone(name);
    let backend = Arc::clone(&camera) as Arc<dyn CameraBackend>;
    let mut hub = CameraHub::new(Arc::clone(&backend));
    let start = Instant::now();
    let deadline = Instant::now() + Duration::from_secs(5);
    while hub.ensure(name, start).is_none() {
        assert!(Instant::now() < deadline, "the hub never opened it");
        std::thread::sleep(Duration::from_millis(1));
    }
    // Content shows the very same stream: the camera opens once.
    let mut source = CameraSource::new(backend, name);
    settle(&mut source, &camera, start, 1);
    assert_eq!(camera.opens(), 1);
    camera.advance();
    // A minute and a half without a picture, polled only by content. Stopping the stream is the
    // hub's watch's to decide, on its own clock and with its own pauses; content does not.
    let at = frames(
        &mut source,
        &camera,
        start,
        start + Duration::from_secs(90),
        false,
    );
    assert_eq!(camera.opens(), 1, "content opened nothing afresh");
    let shared = hub.stream(name).expect("the hub's stream");
    assert_eq!(
        shared.error(),
        None,
        "content did not stop the hub's stream"
    );
    assert_eq!(source.standby(), None);
    drop(shared);

    // Once the hub lets go, content watches the stream itself, its gap counted from then: it is
    // not stopped at once, and is after QUIET.
    hub.close_device(name);
    let let_go = at;
    let at = frames(
        &mut source,
        &camera,
        let_go,
        let_go + QUIET.saturating_sub(STEP),
        false,
    );
    assert_eq!(source.standby(), None, "not blamed for the hub's minute");
    frames(&mut source, &camera, at, let_go + QUIET + STEP, false);
    settle(&mut source, &camera, let_go + QUIET + STEP, 2);
    assert_eq!(camera.opens(), 2);
}

/// The frame at `from` has been drawn. Polls `source` every [`STEP`] after it until an attempt
/// to open its camera has started, waits for that to open, and returns when it started.
fn reopened(source: &mut CameraSource, camera: &FakeCamera, from: Instant) -> Instant {
    let mut at = from;
    while !source.camera.opening() {
        at += STEP;
        assert!(at < from + SLOWEST * 2, "never opened again");
        source.frame_at(at);
    }
    settle(source, camera, at, 0);
    at
}

/// Runs `source` with pictures for forty seconds from `at`, then without until content stops
/// the stream for its quiet. Returns when it was stopped and the colour shown then.
fn run_then_gap(source: &mut CameraSource, camera: &FakeCamera, at: Instant) -> (Instant, [u8; 4]) {
    let last = frames(source, camera, at, at + Duration::from_secs(40), true);
    assert_eq!(source.standby(), None);
    let shown = source.frame_at(last).pixel(0, 0);
    let mut at = last;
    while source.camera.running() {
        at += STEP;
        source.frame_at(at);
        assert!(at <= last + QUIET + STEP, "stopped once QUIET has gone by");
    }
    assert!(at >= last + QUIET, "a gap shorter than QUIET is waited out");
    (at, shown)
}

#[test]
fn a_phone_that_gaps_every_forty_seconds_waits_longer_each_time_it_is_reconnected() {
    let name = "phone that gaps every forty seconds (quiet test)";
    let camera = phone(name);
    let mut source = CameraSource::new(Arc::clone(&camera) as Arc<dyn CameraBackend>, name);
    let start = Instant::now();
    settle(&mut source, &camera, start, 1);
    let mut at = start;
    let mut pauses = Vec::new();
    for _ in 0..4 {
        let (stopped, shown) = run_then_gap(&mut source, &camera, at);
        // What a person sees meanwhile: the last picture, and why the camera is away.
        let Some(Standby::Retrying(why)) = source.standby() else {
            panic!("the quiet camera says why it is away")
        };
        assert!(why.contains(WENT_QUIET), "{why}");
        at = reopened(&mut source, &camera, stopped);
        assert_eq!(
            source.frame_at(at).pixel(0, 0),
            shown,
            "the last picture stays"
        );
        pauses.push(at.saturating_duration_since(stopped));
    }
    // Each run was longer than STEADY, and still each reconnect waits longer than the last.
    assert_eq!(
        pauses,
        [Duration::ZERO, FIRST_WAIT, FIRST_WAIT * 2, FIRST_WAIT * 4]
    );
    assert_eq!(camera.opens(), 5);

    // A steady run that ends another way (the camera dropped) shows the camera works: the next
    // quiet stop is reconnected at once again.
    let last = frames(&mut source, &camera, at, at + Duration::from_secs(40), true);
    camera.fail("dropped");
    source.frame_at(last);
    at = reopened(&mut source, &camera, last);
    assert_eq!(at, last, "a dropped steady camera is opened again at once");
    let (stopped, _) = run_then_gap(&mut source, &camera, at);
    assert_eq!(reopened(&mut source, &camera, stopped), stopped);
}
