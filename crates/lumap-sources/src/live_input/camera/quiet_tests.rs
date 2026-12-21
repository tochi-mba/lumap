//! Camera content's quiet watch: the last resort for a stream that stays open and sends
//! nothing, or nothing but the same picture. It holds back for an action camera and for a
//! stream the camera hub watches, it backs off further with each quiet stop in a row, and it
//! leaves alone a stream that comes back with the very picture it was stuck on.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::source::CameraSource;
use super::{CameraBackend, CameraInfo, FakeCamera, QUIET};
use crate::camera_hub::frozen::{FIRST_WAIT, SLOWEST};
use crate::camera_hub::{CameraHub, WENT_QUIET, WENT_STILL};
use crate::{Frame, FrameSource, Standby};
use std::sync::atomic::{AtomicBool, Ordering};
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
        Arc::new(|n| Frame::solid(4, 2, [(n % 250) as u8 + 1, 0, 0, 255])),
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

/// A camera called `name` that sends a picture only when the test asks: each a shade brighter
/// than the last while `frozen` is unset, and the very same bytes while it is set, as a phone
/// webcam app does when it freezes and keeps streaming.
fn freezing(name: &str, frozen: &Arc<AtomicBool>) -> Arc<FakeCamera> {
    let frozen = Arc::clone(frozen);
    Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |n| {
            if frozen.load(Ordering::Acquire) {
                Frame::solid(4, 2, [7, 7, 7, 255])
            } else {
                Frame::solid(4, 2, [(n % 200) as u8 + 10, 0, 0, 255])
            }
        }),
    ))
}

/// A camera called `name` that sends the same picture every time the test asks.
fn still(name: &str) -> Arc<FakeCamera> {
    Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|_| Frame::solid(4, 2, [7, 7, 7, 255])),
    ))
}

/// Frames with the same new picture on each from `froze` (the frame before the first repeat)
/// until content stops the stream. Returns when it stopped it.
fn repeat_until_stopped(source: &mut CameraSource, camera: &FakeCamera, froze: Instant) -> Instant {
    let mut at = froze;
    while source.camera.running() {
        at += STEP;
        camera.advance();
        source.frame_at(at);
        assert!(
            at <= froze + QUIET + STEP * 2,
            "stopped once it has repeated one picture for QUIET"
        );
    }
    assert!(
        at >= froze + QUIET,
        "a repeat shorter than QUIET is waited out"
    );
    at
}

#[test]
fn a_stream_repeating_one_picture_is_reopened_once_and_then_left_until_the_picture_changes() {
    let name = "phone app frozen on one picture (repeat test)";
    let frozen = Arc::new(AtomicBool::new(false));
    let camera = freezing(name, &frozen);
    let mut source = CameraSource::new(Arc::clone(&camera) as Arc<dyn CameraBackend>, name);
    let start = Instant::now();
    settle(&mut source, &camera, start, 1);
    let at = frames(
        &mut source,
        &camera,
        start,
        start + Duration::from_secs(5),
        true,
    );

    // The app freezes: pictures keep coming, every one bit for bit the same.
    frozen.store(true, Ordering::Release);
    let stopped = repeat_until_stopped(&mut source, &camera, at);
    let Some(Standby::Retrying(why)) = source.standby() else {
        panic!("the frozen camera says why it is away")
    };
    assert!(why.contains(WENT_STILL), "{why}");
    let at = reopened(&mut source, &camera, stopped);
    assert_eq!(
        at, stopped,
        "the first stop in a row is opened again at once"
    );
    assert_eq!(camera.opens(), 2);

    // The fresh stream comes back with the very same picture: it shows something that really
    // does not change, and reopening it every half minute would only blink the wall.
    let at = frames(&mut source, &camera, at, at + Duration::from_mins(3), true);
    assert_eq!(camera.opens(), 2, "not reopened again for the same picture");
    assert_eq!(source.standby(), None);
    assert_eq!(source.frame_at(at).pixel(0, 0), [7, 7, 7, 255]);

    // The picture changes, and later freezes again: that is a new freeze, caught again.
    frozen.store(false, Ordering::Release);
    let at = frames(&mut source, &camera, at, at + Duration::from_secs(2), true);
    frozen.store(true, Ordering::Release);
    let stopped = repeat_until_stopped(&mut source, &camera, at);
    reopened(&mut source, &camera, stopped);
    assert_eq!(camera.opens(), 3);
}

#[test]
fn a_still_room_with_sensor_noise_is_never_reopened() {
    // A tripod camera on a dark, still room: every picture differs from the last by a level in
    // one byte, which is no freeze.
    let name = "camera on a dark still room (repeat test)";
    let camera = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|n| {
            let mut picture = Frame::solid(4, 2, [12, 12, 12, 255]);
            picture.rgba[5] = 12 + (n % 2) as u8;
            picture
        }),
    ));
    let mut source = CameraSource::new(Arc::clone(&camera) as Arc<dyn CameraBackend>, name);
    let start = Instant::now();
    settle(&mut source, &camera, start, 1);
    frames(
        &mut source,
        &camera,
        start,
        start + Duration::from_mins(3),
        true,
    );
    assert_eq!(camera.opens(), 1);
    assert_eq!(source.standby(), None);
    let stream = source.camera.stream().expect("its stream");
    assert_eq!(stream.error(), None);
}

#[test]
fn an_action_camera_repeating_one_picture_is_not_stopped() {
    let name = "actioncam://127.0.0.8:8080";
    let camera = still(name);
    let mut source = CameraSource::new(Arc::clone(&camera) as Arc<dyn CameraBackend>, name);
    let start = Instant::now();
    settle(&mut source, &camera, start, 1);
    frames(
        &mut source,
        &camera,
        start,
        start + Duration::from_mins(2),
        true,
    );
    assert_eq!(camera.opens(), 1, "its one stream is never opened afresh");
    let stream = source.camera.stream().expect("its stream");
    assert_eq!(stream.error(), None, "and never stopped");
    assert_eq!(source.standby(), None);
}

#[test]
fn a_stream_the_camera_hub_watches_repeating_one_picture_is_left_to_the_hub() {
    let name = "phone the hub watches, frozen (repeat test)";
    let camera = still(name);
    let backend = Arc::clone(&camera) as Arc<dyn CameraBackend>;
    let mut hub = CameraHub::new(Arc::clone(&backend));
    let start = Instant::now();
    let deadline = Instant::now() + Duration::from_secs(5);
    while hub.ensure(name, start).is_none() {
        assert!(Instant::now() < deadline, "the hub never opened it");
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut source = CameraSource::new(backend, name);
    settle(&mut source, &camera, start, 1);
    frames(
        &mut source,
        &camera,
        start,
        start + Duration::from_secs(90),
        true,
    );
    assert_eq!(camera.opens(), 1, "content opened nothing afresh");
    let shared = hub.stream(name).expect("the hub's stream");
    assert_eq!(
        shared.error(),
        None,
        "content did not stop the hub's stream"
    );
    assert_eq!(source.standby(), None);
}
