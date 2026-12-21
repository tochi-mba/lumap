//! Stopping a camera never waits for its ffmpeg to be gone on the thread that stops it, and the
//! next stream of the same camera waits for it before it opens the camera again. The same for a
//! network camera's ffmpeg.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::ffmpeg::FfmpegStream;
use super::netcam::NetCamStream;
use super::reap::{self, Ending};
use super::CameraStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long the stand-in process takes to go once it is killed: a process a camera driver
/// holds on to.
const SLOW_DEATH: Duration = Duration::from_secs(2);

/// A process that takes [`SLOW_DEATH`] to go after it is killed.
struct SlowToDie {
    killed: Arc<AtomicBool>,
    gone: Arc<AtomicBool>,
}

impl Ending for SlowToDie {
    fn kill(&mut self) {
        self.killed.store(true, Ordering::SeqCst);
    }
    fn wait(&mut self) {
        std::thread::sleep(SLOW_DEATH);
        self.gone.store(true, Ordering::SeqCst);
    }
}

fn slow_child() -> (Box<dyn Ending>, Arc<AtomicBool>, Arc<AtomicBool>) {
    let (killed, gone) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let child = SlowToDie {
        killed: Arc::clone(&killed),
        gone: Arc::clone(&gone),
    };
    (Box::new(child), killed, gone)
}

fn slow(id: &str) -> (FfmpegStream, Arc<AtomicBool>, Arc<AtomicBool>) {
    let (child, killed, gone) = slow_child();
    (FfmpegStream::over(id, child), killed, gone)
}

#[test]
fn a_stop_returns_at_once_while_ffmpeg_takes_seconds_to_go_and_it_is_reaped() {
    let id = "camera slow to let go (stop test)";
    let (stream, killed, gone) = slow(id);
    let started = Instant::now();
    stream.stop("stopped by the test");
    let took = started.elapsed();
    assert!(
        took < Duration::from_millis(500),
        "the stop waited {took:?} for ffmpeg to go"
    );
    assert!(killed.load(Ordering::SeqCst), "ffmpeg was killed at once");
    assert!(!gone.load(Ordering::SeqCst), "it is still going");
    assert_eq!(stream.error().as_deref(), Some("stopped by the test"));
    assert_eq!(reap::still_ending(id), 1);
    // A reopen of the same camera waits for it to be gone, off the frame thread.
    assert!(reap::wait_gone(id, Duration::from_secs(20)));
    assert!(gone.load(Ordering::SeqCst), "the reaper waited for it");
    assert_eq!(reap::still_ending(id), 0);
    // Stopping again, and dropping, end nothing twice.
    stream.stop("again");
    drop(stream);
    assert_eq!(reap::still_ending(id), 0);
}

#[test]
fn dropping_a_stream_does_not_wait_either() {
    let id = "camera slow to let go (drop test)";
    let (stream, killed, gone) = slow(id);
    let started = Instant::now();
    drop(stream);
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(killed.load(Ordering::SeqCst));
    // Another camera is never held up by this one's ffmpeg.
    assert!(reap::wait_gone(
        "another camera (drop test)",
        Duration::ZERO
    ));
    // A wait with a limit gives up at the limit.
    let started = Instant::now();
    assert!(!reap::wait_gone(id, Duration::from_millis(100)));
    assert!(started.elapsed() < SLOW_DEATH);
    assert!(reap::wait_gone(id, Duration::from_secs(20)));
    assert!(gone.load(Ordering::SeqCst));
}

#[test]
fn a_network_camera_s_stop_returns_at_once_and_its_ffmpeg_is_reaped() {
    let name = "rtsp://192.0.2.7:554/slow (network stop test)";
    let (child, killed, gone) = slow_child();
    let stream = NetCamStream::over(name, child);
    let started = Instant::now();
    stream.stop("stopped by the test");
    let took = started.elapsed();
    assert!(
        took < Duration::from_millis(500),
        "the stop waited {took:?} for ffmpeg to go"
    );
    assert!(killed.load(Ordering::SeqCst), "ffmpeg was killed at once");
    assert!(!gone.load(Ordering::SeqCst), "it is still going");
    assert_eq!(stream.error().as_deref(), Some("stopped by the test"));
    assert_eq!(reap::still_ending(name), 1);
    // The camera's next stream waits for it, off the frame thread.
    assert!(reap::wait_gone(name, Duration::from_secs(20)));
    assert!(gone.load(Ordering::SeqCst), "the reaper waited for it");
    // Stopping again, and dropping, end nothing twice.
    stream.stop("again");
    drop(stream);
    assert_eq!(reap::still_ending(name), 0);
}

#[test]
fn dropping_a_network_camera_s_stream_does_not_wait_either() {
    let name = "http://192.0.2.8/video (network drop test)";
    let (child, killed, gone) = slow_child();
    let stream = NetCamStream::over(name, child);
    let started = Instant::now();
    drop(stream);
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(killed.load(Ordering::SeqCst));
    assert!(!gone.load(Ordering::SeqCst));
    assert!(reap::wait_gone(name, Duration::from_secs(20)));
    assert!(gone.load(Ordering::SeqCst));
}
