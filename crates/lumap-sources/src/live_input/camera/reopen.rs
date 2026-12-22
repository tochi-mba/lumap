//! One camera kept running without ever holding up whoever wants it.
//!
//! Opening a camera takes most of a second even to fail, and up to thirty when a phone is slow
//! to answer, so no attempt is made on the thread that asks. Whoever wants the camera calls
//! [`Reopener::poll`] on every frame it is wanted: the call starts an attempt on a thread of its
//! own, or takes the answer of the one under way, and returns at once either way. A camera that
//! will not open, or that stops, is tried again a little less often each time, and its stream
//! comes back by itself when the camera does.
//!
//! A stream can also get stuck while it stays open: a phone streaming as a webcam over Wi-Fi
//! stops sending pictures when its picture freezes, or keeps sending the very same picture.
//! Camera content asks to have that noticed ([`Reopener::noticing_quiet`]): such a stream is
//! stopped after [`QUIET`] without a new picture, or of the same picture, and opened again, each
//! such stop in a row waiting longer than the last ([`Pause::went_quiet`]). A stream that comes
//! back with the very picture it was stuck on is taken to show something that really does not
//! change, and is left alone until its picture changes. What counts as stuck and as the same
//! picture is the camera hub's rule too (`camera_hub::stuck_rule`). It is the last resort, so
//! it is slow and it holds back: a camera that gives its picture once is never stopped for it
//! ([`super::gives_picture_once`]), nor is a stream the camera hub watches ([`super::watched`]),
//! whose own watch is quicker and owns that case. The camera hub does not ask.
//!
//! The pauses themselves are a [`Pause`], which a screen capture that will not start uses too.
//!
//! The editor's camera hub and camera content both keep their cameras this way.

use super::{shared, CameraBackend, CameraStream, CaptureSettings};
use crate::camera_hub::stuck_rule::{Patience, Pictures};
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
/// How long a stream that is noticed for it may go without a new picture, or send the same
/// picture over and over, before it counts as stopped. Stopping a phone's stream is a gamble:
/// a phone webcam app may take seconds to take the next connection, or refuse it, so a gap it
/// would have got over by itself must never be turned into a reconnect. Thirty seconds is three
/// times the 10 to 15 s gaps the owner's Wi-Fi phone makes, nearly four times the network
/// cameras' own wait (8 s, so their words come first when they notice it themselves), ten times
/// the camera hub's (3 s,
/// [`crate::camera_hub::frozen::STUCK`]) and longer than its first restart pause (8 s), and it
/// matches [`STEADY`]: a stream that dropped and one that went quiet are judged over the same
/// half minute.
pub const QUIET: Duration = Duration::from_secs(30);
/// How long a stream just opened may take over its first picture before it counts as stopped:
/// as long as [`QUIET`], since a phone that has just answered is the slowest to start sending.
pub const FIRST_PICTURE: Duration = QUIET;
/// A run that ended in quiet counts as steady, so that its quiet stops in a row are forgotten,
/// only when it ran this long: twenty times [`QUIET`]. A phone that gaps every minute or two
/// never reaches it, so each of its quiet stops waits longer than the last however long it ran
/// in between; one that froze once after ten minutes of pictures is opened again at once.
pub const QUIET_STEADY: Duration = Duration::from_mins(10);
/// A stream not looked at for this long was not on show: its quiet is counted again from the
/// next look, so a camera is never blamed for a gap nobody watched.
const UNWATCHED: Duration = Duration::from_secs(2);

/// When to try again something that would not start or that stopped: a camera, or a screen
/// capture. The pause after a failed attempt doubles from [`FIRST_RETRY`] to [`SLOWEST_RETRY`];
/// after a stop it is none for a steady run or a first quick drop, and grows the same way with
/// each quick drop in a row (see [`STEADY`]). Stops for quiet are counted on their own and
/// back off further ([`Pause::went_quiet`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pause {
    /// When the last attempt ended (or when the thing was first asked for).
    since: Instant,
    /// How long to leave it after that before the next attempt.
    wait: Duration,
    /// Runs in a row that stopped within [`STEADY`] of starting.
    drops: u32,
    /// Runs in a row that were stopped for going quiet, none of them steady (see
    /// [`QUIET_STEADY`]).
    quiet_drops: u32,
}

impl Pause {
    /// Nothing tried yet: the first attempt may start at `now`.
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            since: now,
            wait: Duration::ZERO,
            drops: 0,
            quiet_drops: 0,
        }
    }

    /// True once the pause is over at `now`.
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.wait
    }

    /// How long from `now` until the pause is over (zero once it is).
    #[must_use]
    pub fn left(&self, now: Instant) -> Duration {
        (self.since + self.wait).saturating_duration_since(now)
    }

    /// An attempt ended in failure at `now`: the pause doubles, from [`FIRST_RETRY`] up to
    /// [`SLOWEST_RETRY`].
    pub fn failed(&mut self, now: Instant) {
        self.since = now;
        self.wait = (self.wait * 2).clamp(FIRST_RETRY, SLOWEST_RETRY);
    }

    /// An attempt succeeded at `now`.
    pub fn started(&mut self, now: Instant) {
        self.since = now;
    }

    /// What was running stopped at `now` after running for `ran`: no pause after a steady run
    /// or after the first quick drop, then growing as a failed attempt's does with each quick
    /// drop in a row.
    /// A steady run that ended this way also forgets the quiet stops before it: the camera
    /// worked.
    pub fn stopped(&mut self, ran: Duration, now: Instant) {
        self.since = now;
        if ran >= STEADY {
            self.drops = 0;
            self.quiet_drops = 0;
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

    /// What was running was stopped at `now` for sending no new picture, after running for
    /// `ran`. The first such stop in a row is opened again at once (it has been quiet for
    /// [`QUIET`] already); each one after it waits longer, from the camera hub's first restart
    /// pause (8 s) doubling to its slowest (a minute), the same pauses the hub's own watch keeps.
    /// How long each run lasted does not matter unless it reached [`QUIET_STEADY`], so a phone
    /// that gaps every minute is not reconnected every minute.
    pub fn went_quiet(&mut self, ran: Duration, now: Instant) {
        use crate::camera_hub::frozen::{FIRST_WAIT, SLOWEST};
        self.since = now;
        if ran >= QUIET_STEADY {
            self.quiet_drops = 0;
        }
        self.quiet_drops = self.quiet_drops.saturating_add(1);
        self.wait = match self.quiet_drops {
            0 | 1 => Duration::ZERO,
            n => FIRST_WAIT.saturating_mul(1 << (n - 2).min(8)).min(SLOWEST),
        };
    }

    /// What was running was stopped at `now` by whoever keeps it, whose own watch paces such
    /// stops (the camera hub's, which waits longer each time a fresh stream brings no picture):
    /// it is opened again at once, and the stop is not a quick drop, so the two back-offs never
    /// add up. Quick drops before it stay counted.
    pub fn paced(&mut self, now: Instant) {
        self.since = now;
        self.wait = Duration::ZERO;
    }

    /// Ends the pause: the next attempt may start at once.
    pub fn hurry(&mut self) {
        self.wait = Duration::ZERO;
    }
}

/// How patient camera content's watch is: [`FIRST_PICTURE`] for a first picture, then
/// [`QUIET`].
const PATIENCE: Patience = Patience {
    first: FIRST_PICTURE,
    stuck: QUIET,
};

/// The watch over a running stream's pictures, for [`Reopener::noticing_quiet`].
#[derive(Debug, Clone)]
struct Quiet {
    /// What has been seen of its pictures, as the one rule reads them.
    pictures: Pictures,
    /// When the stream was last looked at.
    looked: Instant,
}

type Opened = Result<Arc<dyn CameraStream>, String>;

/// A camera somebody wants running.
pub struct Reopener {
    device: String,
    /// Its stream, once it has opened. One that stopped stays, with its last picture and its
    /// error, until the camera starts again.
    stream: Option<Arc<dyn CameraStream>>,
    /// Why the last attempt to open it failed.
    error: Option<String>,
    /// When to try it again.
    pause: Pause,
    /// The attempt in progress on another thread, if one is.
    attempt: Option<Receiver<Opened>>,
    /// When the stream that is running opened; `None` once its stop has been seen.
    opened: Option<Instant>,
    /// Whether a stream that stops sending pictures without ending is stopped here.
    notice_quiet: bool,
    /// The watch over the running stream's pictures, when it is noticed. It outlives a stream
    /// stopped for being stuck, so the next one is not stopped again for the same picture.
    quiet: Option<Quiet>,
    /// The running stream was stopped here for going quiet, so its stop waits as one
    /// ([`Pause::went_quiet`]).
    hushed: bool,
    /// The running stream was stopped by its keeper ([`Reopener::stop`]), whose own watch paces
    /// that, so its stop waits for nothing ([`Pause::paced`]).
    kept: bool,
}

impl Reopener {
    /// `device`, wanted from `now` and not yet tried. An empty `device` is the first camera.
    pub fn new(device: &str, now: Instant) -> Self {
        Self {
            device: device.to_string(),
            stream: None,
            error: None,
            pause: Pause::new(now),
            attempt: None,
            opened: None,
            notice_quiet: false,
            quiet: None,
            hushed: false,
            kept: false,
        }
    }

    /// The same, also stopping a stream that sends no new picture for [`QUIET`] (or none at all
    /// for [`FIRST_PICTURE`] after it opened), or sends nothing but the same picture for
    /// [`QUIET`], though it has not ended, so that it is opened again, each time in a row after
    /// a longer pause ([`Pause::went_quiet`]). The stream says why:
    /// [`crate::camera_hub::WENT_QUIET`] or [`crate::camera_hub::WENT_STILL`]. One that comes
    /// back with the picture it was stuck on is left alone until that picture changes. Never a
    /// camera that gives its picture once ([`super::gives_picture_once`]) and never while the
    /// camera hub watches the stream.
    #[must_use]
    pub fn noticing_quiet(mut self) -> Self {
        self.notice_quiet = true;
        self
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
            self.look_for_quiet(now);
            if self.running() {
                return;
            }
        }
        if let Some(opened) = self.opened.take() {
            let ran = now.saturating_duration_since(opened);
            if std::mem::take(&mut self.hushed) {
                self.pause.went_quiet(ran, now);
            } else if std::mem::take(&mut self.kept) {
                self.pause.paced(now);
            } else {
                self.pause.stopped(ran, now);
            }
        }
        let Some(attempt) = &self.attempt else {
            // Told yes a moment ago: opened at once, not at the end of a failure's pause.
            if self.waits_for_a_yes() && super::refusal(backend.scope(), &self.device).is_none() {
                self.pause.hurry();
            }
            if self.pause.due(now) {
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
        match opened {
            Ok(stream) => {
                self.pause.started(now);
                self.stream = Some(stream);
                self.error = None;
                self.opened = Some(now);
                if let Some(quiet) = &mut self.quiet {
                    quiet.pictures.forget();
                }
                self.hushed = false;
                self.kept = false;
            }
            Err(e) => {
                self.pause.failed(now);
                self.error = Some(e);
            }
        }
    }

    /// Stops the running stream when it is noticed for it and is stuck by the one rule: no new
    /// picture, or only the same one, for too long. It says why; the stop is then seen like any
    /// other, and waits as a quiet one.
    ///
    /// A camera that gives its picture once is left running: stopping it would lose it until it
    /// is power-cycled, where a stall on its Wi-Fi often passes. A stream the camera hub watches
    /// is left to the hub, whose quicker watch has its own pauses: the gap is not counted
    /// meanwhile, so content never stops it the moment the hub lets go.
    fn look_for_quiet(&mut self, now: Instant) {
        if !self.notice_quiet || super::gives_picture_once(&self.device) {
            return;
        }
        let Some(stream) = &self.stream else {
            return;
        };
        if super::watched::by_hub(stream) {
            self.quiet = None;
            return;
        }
        let watch = self.quiet.get_or_insert_with(|| Quiet {
            pictures: Pictures::default(),
            looked: now,
        });
        if now.saturating_duration_since(watch.looked) >= UNWATCHED {
            watch.pictures.unwatched(now);
        }
        watch.looked = now;
        // Content has no judge of a blank picture: a phone that sends the very same black for
        // half a minute is opened afresh once, like any other picture that froze.
        watch.pictures.take(&**stream, false, now);
        if let Some(trouble) = watch.pictures.stuck(now, PATIENCE) {
            stream.stop(trouble.words());
            watch.pictures.restarted();
            self.hushed = true;
        }
    }

    /// Stops the running stream, saying `why`, so that it is opened again at once: for a keeper
    /// whose own watch decides how often that may happen (the camera hub, when a stream sends
    /// no picture or is stuck, or when a person asks). Such a stop is not counted as a quick
    /// drop ([`STEADY`]), which is for a camera that drops by itself. Nothing happens to a
    /// stream that has already stopped.
    pub fn stop(&mut self, why: &str) {
        if let Some(stream) = self.stream.as_ref().filter(|s| s.error().is_none()) {
            stream.stop(why);
            self.kept = true;
        }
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

    /// True while the camera's address waits for a person's yes ([`super::WAITING_FOR_YOU`]):
    /// it is not called, and opens at the first poll after the yes.
    pub fn waits_for_a_yes(&self) -> bool {
        self.problem()
            .is_some_and(|why| why.contains(super::WAITING_FOR_YOU))
    }

    /// True while an attempt to open it is under way on another thread.
    pub fn opening(&self) -> bool {
        self.attempt.is_some()
    }

    /// Ends the pause: the next [`Reopener::poll`] tries the camera straight away.
    pub fn hurry(&mut self) {
        self.pause.hurry();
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
            Some(self.pause.left(now).max(LOOK))
        }
    }
}
