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
//!
//! A stream can also stick on one picture, or send no more, without ending. That one is started
//! again too ([`frozen`]), and until it shows the room [`CameraHub::seeing`] says not to believe
//! it: a picture that stopped changing is not an empty room.

use crate::live_input::camera::actioncam::needs_restart;
use crate::live_input::camera::{
    self, CameraBackend, CameraControls, CameraInfo, CameraStream, Reopener, LOOK,
};
use crate::Frame;
use lumap_core::camera_backoff::{CameraBackoffBook, FailureKind};
use std::collections::BTreeSet;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod dark;
mod film;
pub mod frozen;
pub mod health;
pub(crate) mod stuck_rule;
mod users;
use dark::Dark;
pub use dark::{WENT_DARK, WENT_PAUSED};
pub use film::RESIZED;
use frozen::{Stuck, Trouble};
pub use frozen::{WENT_QUIET, WENT_STILL};
pub use health::{Health, Reason};
pub use users::User;

/// A camera something asked for.
struct Wanted {
    /// Asked for since the last tick.
    used: bool,
    /// The hub's watch on the stream it keeps, so that camera content showing the same stream
    /// leaves its freezes and gaps to [`Wanted::free`]. Declared before `camera` so it ends
    /// before the stream can.
    watch: Option<camera::Watch>,
    /// The camera, opened and tried again off this thread.
    camera: Reopener,
    /// Whether its stream shows anything.
    dark: Dark,
    /// Whether its stream is stuck on one picture, or has gone quiet.
    stuck: Stuck,
}

impl Wanted {
    /// Why the camera gives no picture: it would not open, it stopped, it has gone quiet, or it
    /// was opened afresh for sending no picture and none has come since.
    fn problem(&self) -> Option<String> {
        self.camera.problem().or_else(|| {
            self.camera.stream()?;
            if self.dark.waiting() {
                Some(self.dark.words().to_string())
            } else {
                let quiet = self.stuck.trouble() == Some(Trouble::Quiet);
                quiet.then(|| WENT_QUIET.to_string())
            }
        })
    }

    /// True when the camera's picture shows the room as it is now.
    fn seeing(&self) -> bool {
        self.camera.running() && self.problem().is_none() && !self.stuck.blind()
    }

    /// Starts a stream that is stuck again, when it is time to.
    fn free(&mut self, now: Instant) {
        let Some(stream) = self.camera.stream().cloned() else {
            return;
        };
        // An action camera gives one picture each time it is switched on: opening it afresh
        // brings the same stream back, and that ends by itself when it has died. Camera content
        // asks the same rule.
        let once = camera::gives_picture_once(self.camera.device());
        let Some(trouble) = self.stuck.look(&*stream, self.dark.blank(), once, now) else {
            return;
        };
        log::warn!("{}", trouble.words());
        // The watch paces its own restarts (`Stuck`): the stop is not a quick drop as well.
        self.camera.stop(trouble.words());
    }

    fn status(&self) -> CameraStatus {
        match (self.problem(), self.camera.stream()) {
            (Some(why), _) if needs_restart(&why) => CameraStatus::NeedsRestart(why),
            (Some(why), _) => CameraStatus::Failed(why),
            (None, Some(_)) if self.stuck.trouble() == Some(Trouble::Frozen) => {
                CameraStatus::Frozen {
                    name: self.camera.device().to_string(),
                    same_frames: self.stuck.same_frames(),
                }
            }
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
    /// Streaming one and the same picture for [`frozen::STUCK`] and [`frozen::FROZEN_FRAMES`]
    /// pictures or longer.
    Frozen {
        /// Device name.
        name: String,
        /// Count of consecutive identical frames.
        same_frames: u32,
    },
    /// It failed; the message says why. lumap keeps trying.
    Failed(String),
    /// An action camera whose one live picture has ended: nothing brings it back until a person
    /// takes the camera's battery out and puts it back (the message says so).
    NeedsRestart(String),
}

/// The show's cameras.
pub struct CameraHub {
    backend: Arc<dyn CameraBackend>,
    /// The cameras the system had when it last answered.
    devices: Vec<CameraInfo>,
    /// The list being fetched on another thread, if one is.
    listing: Option<Receiver<Result<Vec<CameraInfo>, String>>>,
    /// Why the last listing failed, in a sentence, until one succeeds.
    list_trouble: Option<String>,
    /// The list has been asked for since the hub was made.
    listed: bool,
    /// Every camera asked for since the tick before last. Usually one; a show that draws with
    /// a desk webcam while another camera watches the wall has two.
    wanted: Vec<Wanted>,
    /// The camera a show last chose, kept for a show that names none.
    kept: Option<String>,
    /// The camera last set upright by [`CameraHub::show_view`].
    viewed: Option<String>,
    /// The cameras lent to another app: nothing here opens them.
    lent: Lent,
    /// Who uses which camera now, by the key it is opened by.
    users: Vec<(String, User)>,
    /// Exponential retry backoff and handover deduplication for secondary cameras. Kept apart
    /// from `wanted` so releasing a failed backup camera in [`Self::tick`] never erases its
    /// rest timer.
    backoff: CameraBackoffBook,
}

/// Gives what can be set on the camera opened by a key.
pub type ControlsOf = Box<dyn Fn(&str) -> Option<Arc<dyn CameraControls>> + Send>;

/// Which cameras are lent to another app (a phone taking a call, a webcam in a video meeting).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lent {
    /// Every camera.
    pub all: bool,
    /// The cameras lent one by one, by the key they are opened by.
    pub keys: BTreeSet<String>,
}

impl Lent {
    /// True when the camera opened by `key` is lent.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.all || self.keys.contains(key)
    }
}

/// What a person reads when the cameras could not be listed: `why` is the lister's words.
fn list_failed(why: &str) -> String {
    format!(
        "The computer did not say which cameras it has ({why}). The list shows the cameras \
         found before. Press Refresh to ask again; if this keeps happening, unplug the camera \
         that was plugged in last."
    )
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
            list_trouble: None,
            listed: false,
            wanted: Vec::new(),
            kept: None,
            viewed: None,
            lent: Lent::default(),
            users: Vec::new(),
            backoff: CameraBackoffBook::new(),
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
                // The backend stops a lister that does not answer (a camera driver that hangs),
                // so this thread always ends and the hub always hears.
                let _ = tx.send(backend.list_checked());
            });
        self.listing = Some(rx);
        self.listed = true;
    }

    /// Takes the list being fetched, if it has come.
    fn take_list(&mut self) {
        let Some(listing) = &self.listing else { return };
        match listing.try_recv() {
            Ok(Ok(devices)) => {
                self.devices = devices;
                self.list_trouble = None;
            }
            Ok(Err(why)) => {
                // Not known is not none: the cameras it had stay in the list.
                log::warn!("the cameras could not be listed: {why}");
                self.list_trouble = Some(list_failed(&why));
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {}
        }
        self.listing = None;
    }

    /// Why the cameras could not be listed the last time they were asked for, in a sentence a
    /// person reads (the list then still shows the cameras found before). `None` once a list
    /// has come.
    #[must_use]
    pub fn list_trouble(&self) -> Option<&str> {
        self.list_trouble.as_deref()
    }

    /// Lists the cameras again (a camera was plugged in), and tries one that would not open
    /// again straight away. The list it had stays until the new one arrives.
    pub fn refresh(&mut self) {
        self.list();
        for w in &mut self.wanted {
            w.camera.hurry();
            self.backoff.reset_camera(w.camera.device());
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
    pub fn show_view(&mut self, chosen: &str, view: lumap_core::camview::CameraView) {
        let device = if chosen.is_empty() {
            self.usual()
        } else {
            Some(chosen.to_string())
        };
        if self.viewed != device {
            if let Some(old) = self.viewed.take() {
                camera::set_view(&old, lumap_core::camview::CameraView::default());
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

    /// Lends cameras to another app: those in `lent` are closed now, and nothing opens one,
    /// whoever asks, until it is called again without it. With every camera lent, content that
    /// shows one goes black too. Call it every frame.
    pub fn lend(&mut self, lent: Lent) {
        // The cameras shown as content are not the hub's: they are stopped where they are opened.
        camera::turn_off(self.backend.scope(), lent.all);
        if self.lent != lent {
            self.wanted.retain(|w| !lent.has(w.camera.device()));
            self.lent = lent;
        }
    }

    /// True when the camera opened by `device` is lent to another app ([`CameraHub::lend`]).
    #[must_use]
    pub fn is_lent(&self, device: &str) -> bool {
        self.lent.has(device)
    }

    /// Finds what can be set on a camera, for use on another thread: `None` for one that cannot
    /// be set and for one lent to another app now.
    #[must_use]
    pub fn controls(&self) -> ControlsOf {
        let (backend, lent) = (Arc::clone(&self.backend), self.lent.clone());
        Box::new(move |device: &str| {
            if lent.has(device) {
                return None;
            }
            backend.controls(device)
        })
    }

    /// The camera a show that names none means, as far as it is known without listing the
    /// cameras.
    #[must_use]
    pub fn usual(&self) -> Option<String> {
        let first = || self.devices.first().map(|d| d.name.clone());
        self.kept.clone().or_else(first)
    }

    /// The live stream of `device`. Call it every frame the camera is wanted: the first call
    /// starts opening the camera and returns at once, and the stream follows a few frames
    /// later.
    ///
    /// `None` while the camera is starting ([`CameraHub::starting`]), while it will not open
    /// ([`CameraHub::problem`] says why) and while it is lent to another app. A stream that has stopped is still returned,
    /// with its last picture and its error, until the camera starts again.
    pub fn ensure(&mut self, device: &str, now: Instant) -> Option<Arc<dyn CameraStream>> {
        if self.lent.has(device) {
            return None;
        }
        let at = self
            .wanted
            .iter()
            .position(|w| w.camera.device() == device)
            .unwrap_or_else(|| {
                self.wanted.push(Wanted {
                    used: true,
                    watch: None,
                    camera: Reopener::new(device, now),
                    dark: Dark::default(),
                    stuck: Stuck::default(),
                });
                self.wanted.len() - 1
            });
        let wanted = &mut self.wanted[at];
        wanted.used = true;
        let running = wanted
            .camera
            .stream()
            .filter(|s| s.error().is_none())
            .cloned();
        if let Some(stream) = running {
            if wanted.dark.gone(&*stream, now) {
                log::warn!("a camera has sent no picture for a while: starting it again");
                // How long black is borne grows each time (`Dark`): that is the back-off, so
                // the fresh stream is opened at once, not after a quick drop's pause as well.
                wanted.camera.stop(wanted.dark.words());
            } else {
                wanted.free(now);
            }
        } else {
            // A stream that is not there is not watched; one that opens is, from its start.
            wanted.dark.forget();
            wanted.stuck.forget();
        }
        wanted.camera.poll(&self.backend, now);
        let stream = wanted.camera.stream().cloned();
        if stream.as_ref().is_some_and(|s| s.error().is_none()) && wanted.problem().is_none() {
            self.backoff.record_success(device);
        }
        match &stream {
            Some(s) if wanted.watch.as_ref().is_some_and(|w| w.on(s)) => {}
            Some(s) => wanted.watch = Some(camera::Watch::new(s)),
            None => wanted.watch = None,
        }
        stream
    }

    /// Stops `device`'s stream so it is opened afresh: a phone that sends only black or a sign
    /// often shows the room again once it is.
    pub fn restart(&mut self, device: &str) {
        if let Some(w) = self.wanted.iter_mut().find(|w| w.camera.device() == device) {
            // Asked for: opened again at once, never after a quick drop's pause.
            w.camera.stop(WENT_DARK);
            w.stuck = Stuck::default();
        }
    }

    /// [`CameraHub::ensure`] for a scan, which turns its projector black on purpose: in a dark
    /// room the camera then shows plain black for as long as it runs behind, and starting it
    /// again would end the scan. A wall lit by one pattern looks the same for long as well. A
    /// camera that really stopped is the scan's to notice.
    pub fn ensure_through_black(
        &mut self,
        device: &str,
        now: Instant,
    ) -> Option<Arc<dyn CameraStream>> {
        if let Some(wanted) = self.wanted.iter_mut().find(|w| w.camera.device() == device) {
            wanted.dark = Dark::default();
            wanted.stuck = Stuck::default();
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

    /// Records a failure for a secondary/backup camera so it rests with exponential backoff
    /// even after [`Self::tick`] drops it from active streams. Auth failures rest much longer
    /// to avoid locking out network camera accounts. Returns the rest duration in seconds.
    pub fn record_backup_failure(&mut self, device: &str, now_secs: f64, problem: &str) -> f64 {
        let kind = if matches!(Reason::of(problem), Reason::WantsPassword) {
            FailureKind::AuthRejected
        } else {
            FailureKind::OpenOrDrop
        };
        self.backoff.record_failure(device, now_secs, kind)
    }

    /// Clears backoff for a secondary/backup camera after it opens and delivers pictures cleanly.
    pub fn record_backup_success(&mut self, device: &str) {
        self.backoff.record_success(device);
    }

    /// Manually resets backoff for `device` (for example after editing credentials or pressing
    /// retry).
    pub fn reset_backoff(&mut self, device: &str) {
        self.backoff.reset_camera(device);
    }

    /// True while secondary camera `device` is resting after a failure at `now_secs`.
    #[must_use]
    pub fn is_resting(&self, device: &str, now_secs: f64) -> bool {
        self.backoff.is_resting(device, now_secs)
    }

    /// Seconds left before secondary camera `device` may be retried (`0.0` when ready).
    #[must_use]
    pub fn remaining_rest_secs(&self, device: &str, now_secs: f64) -> f64 {
        self.backoff.remaining_rest_secs(device, now_secs)
    }

    /// Picks the first backup camera candidate not currently resting at `now_secs`.
    #[must_use]
    pub fn pick_backup<'a>(&self, candidates: &'a [String], now_secs: f64) -> Option<&'a str> {
        self.backoff.pick_backup(candidates, now_secs)
    }

    /// Returns the handover status line once when switching to `backup_camera` during an
    /// active main-camera outage; returns `None` if already announced for that camera.
    pub fn announce_handover_once(&mut self, backup_camera: &str) -> Option<String> {
        self.backoff.announce_handover_once(backup_camera)
    }

    /// Clears the handover announcement once the main camera recovers.
    pub fn clear_outage(&mut self) {
        self.backoff.clear_outage();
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

    /// A person opens `device` again: a password store that did not give its password is asked
    /// at once, not after its rest.
    pub fn ask_for_its_password_again(&self, device: &str) {
        camera::ask_store_again(self.backend.scope(), device);
    }

    /// Status of a specific `device`, or [`CameraStatus::Off`] when not open.
    #[must_use]
    pub fn status_for(&self, device: &str) -> CameraStatus {
        self.wanted
            .iter()
            .find(|w| w.camera.device() == device)
            .map_or(CameraStatus::Off, Wanted::status)
    }

    /// How `device` is, with the reason by name: what a pill, a sentence and a button are made
    /// of.
    #[must_use]
    pub fn health(&self, device: &str) -> Health {
        if self.is_lent(device) {
            return Health {
                reason: Reason::Lent,
                detail: String::new(),
            };
        }
        Health::of(&self.status_for(device))
    }

    /// What the cameras are doing, worst news first: a camera that failed, else frozen, else one
    /// still starting, else the one that is on.
    pub fn status(&self) -> CameraStatus {
        self.worst().map_or(CameraStatus::Off, |(_, status)| status)
    }

    /// The camera [`CameraHub::status`] speaks of, by the key it was opened by, and its status.
    /// `None` when no camera is open.
    pub fn worst(&self) -> Option<(&str, CameraStatus)> {
        let mut all: Vec<(&str, CameraStatus)> = self
            .wanted
            .iter()
            .map(|w| (w.camera.device(), w.status()))
            .collect();
        // The sort keeps the order they were asked for among equals.
        all.sort_by_key(|(_, status)| match status {
            CameraStatus::Failed(_) | CameraStatus::NeedsRestart(_) => 0,
            CameraStatus::Frozen { .. } => 1,
            CameraStatus::Starting => 2,
            CameraStatus::On { .. } | CameraStatus::Off => 3,
        });
        all.into_iter().next()
    }

    /// True when `device` is open and stuck on one picture ([`CameraStatus::Frozen`]).
    #[must_use]
    pub fn is_frozen(&self, device: &str) -> bool {
        matches!(self.status_for(device), CameraStatus::Frozen { .. })
    }

    /// True when `device` shows the room as it is now, so that what is not in its picture can be
    /// taken to be gone. False while it is starting, has failed, shows nothing, sends nothing
    /// new or repeats one picture.
    #[must_use]
    pub fn seeing(&self, device: &str) -> bool {
        self.wanted
            .iter()
            .find(|w| w.camera.device() == device)
            .is_some_and(Wanted::seeing)
    }

    /// The cameras that stopped a moment ago and are being started again.
    #[must_use]
    pub fn restarting(&self) -> Vec<String> {
        self.wanted
            .iter()
            .filter(|w| w.camera.restarting())
            .map(|w| w.camera.device().to_string())
            .collect()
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

#[doc(hidden)]
pub mod fakes;

#[cfg(test)]
mod tests;
