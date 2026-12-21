//! One camera kept running without ever holding up whoever wants it.
//!
//! Opening a camera takes most of a second even to fail, and up to thirty when a phone is slow
//! to answer, so no attempt is made on the thread that asks. Whoever wants the camera calls
//! [`Reopener::poll`] on every frame it is wanted: the call starts an attempt on a thread of its
//! own, or takes the answer of the one under way, and returns at once either way. A camera that
//! will not open, or that stops, is tried again a little less often each time, and its stream
//! comes back by itself when the camera does.
//!
//! The editor's camera hub and camera content both keep their cameras this way.

use super::{shared, CameraBackend, CameraStream, CaptureSettings};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a camera that would not open is left before the next attempt.
pub const FIRST_RETRY: Duration = Duration::from_secs(2);
/// The pause doubles after each failure, up to this: short enough that a phone just unlocked
/// is back before its owner wonders, long enough that the attempts cost nothing.
pub const SLOWEST_RETRY: Duration = Duration::from_secs(8);
/// How often to look for the answer of an attempt that is under way.
pub const LOOK: Duration = Duration::from_millis(50);
/// A stream that ran at least this long before it stopped was a camera that worked: it is
/// opened again at once, and the pauses start from the beginning. One that stopped sooner is a
/// camera that opens and then drops (a phone on poor Wi-Fi does it over and over), and each
/// such drop after the first waits like a failed attempt, so it is not opened twenty times a
/// second. Thirty seconds is longer than the slowest pause, so a camera that drops on every
/// attempt never looks steady.
pub const STEADY: Duration = Duration::from_secs(30);

type Opened = Result<Arc<dyn CameraStream>, String>;

/// A camera somebody wants running.
pub struct Reopener {
    device: String,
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
    /// When the stream that is running opened; `None` once its stop has been seen.
    opened: Option<Instant>,
    /// Streams in a row that stopped within [`STEADY`] of opening.
    drops: u32,
}

impl Reopener {
    /// `device`, wanted from `now` and not yet tried. An empty `device` is the first camera.
    pub fn new(device: &str, now: Instant) -> Self {
        Self {
            device: device.to_string(),
            stream: None,
            error: None,
            since: now,
            wait: Duration::ZERO,
            attempt: None,
            opened: None,
            drops: 0,
        }
    }

    /// The camera wanted, as it was asked for.
    pub fn device(&self) -> &str {
        &self.device
    }

    /// True while its stream is sending pictures.
    pub fn running(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| s.error().is_none())
    }

    /// Keeps the camera running; call it on every frame the camera is wanted. While the camera
    /// runs this does nothing. Otherwise it takes the answer of the attempt under way, if it
    /// has come, or starts an attempt through `backend` when the pause since the last one is
    /// over. Never waits.
    pub fn poll(&mut self, backend: &Arc<dyn CameraBackend>, now: Instant) {
        if self.running() {
            return;
        }
        if let Some(opened) = self.opened.take() {
            self.stopped(now.saturating_duration_since(opened), now);
        }
        let Some(attempt) = &self.attempt else {
            if now.saturating_duration_since(self.since) >= self.wait {
                let (tx, rx) = channel();
                let (backend, device) = (Arc::clone(backend), self.device.clone());
                // A thread that cannot start drops its sender, which reads as a camera that
                // did not answer: the same pause, then another attempt.
                let _ = std::thread::Builder::new()
                    .name("lumap-camera-open".into())
                    .spawn(move || {
                        let opened = shared(backend.as_ref(), &device, &CaptureSettings::default());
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
                self.opened = Some(now);
            }
            Err(e) => {
                self.error = Some(e);
                self.wait = (self.wait * 2).clamp(FIRST_RETRY, SLOWEST_RETRY);
            }
        }
    }

    /// Sees that the running stream stopped after running for `ran`, and sets the pause before
    /// the next attempt: none after a steady run or after the first quick drop, then growing
    /// as a failed attempt's does with each quick drop in a row.
    fn stopped(&mut self, ran: Duration, now: Instant) {
        self.since = now;
        if ran >= STEADY {
            self.drops = 0;
        } else {
            self.drops = self.drops.saturating_add(1);
        }
        self.wait = match self.drops {
            0 | 1 => Duration::ZERO,
            n => FIRST_RETRY
                .saturating_mul(1 << (n - 2).min(8))
                .min(SLOWEST_RETRY),
        };
    }

    /// Its stream, once it has opened. A stream that has stopped is still returned, with its
    /// last picture and its error, until the camera starts again.
    pub fn stream(&self) -> Option<&Arc<dyn CameraStream>> {
        self.stream.as_ref()
    }

    /// True while the camera is being opened for the first time: it has no picture yet and no
    /// attempt to open it has failed.
    pub fn starting(&self) -> bool {
        self.stream.is_none() && self.error.is_none()
    }

    /// True while a camera that ran and stopped is being started again, until that has failed
    /// once.
    pub fn restarting(&self) -> bool {
        self.stream.is_some() && self.error.is_none() && !self.running()
    }

    /// Why the camera is not running: the last attempt to open it failed, or it stopped.
    pub fn problem(&self) -> Option<String> {
        self.error
            .clone()
            .or_else(|| self.stream.as_ref().and_then(|s| s.error()))
    }

    /// True while an attempt to open it is under way on another thread.
    pub fn opening(&self) -> bool {
        self.attempt.is_some()
    }

    /// Ends the pause: the next [`Reopener::poll`] tries the camera straight away.
    pub fn hurry(&mut self) {
        self.wait = Duration::ZERO;
    }

    /// How soon to poll again when nothing else would: shortly while an attempt is under way,
    /// at the end of the pause while the camera waits to be tried again, and `None` while it
    /// runs.
    pub fn look_again(&self, now: Instant) -> Option<Duration> {
        if self.running() {
            None
        } else if self.attempt.is_some() {
            Some(LOOK)
        } else {
            Some(
                (self.since + self.wait)
                    .saturating_duration_since(now)
                    .max(LOOK),
            )
        }
    }
}
