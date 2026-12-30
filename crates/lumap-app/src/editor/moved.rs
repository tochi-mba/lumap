//! "The camera has moved": the camera's picture now compared with each scan's photo of the room.
//!
//! A scan's map holds only while the camera stays where it was. When the camera is on anyway
//! (nothing here opens it), a picture is compared with the scans every [`EVERY`] on a thread
//! of its own; two checks in a row that agree on a shift of [`MOVED`] pixels or more put a
//! notice in the status bar with two ways out: shift the scans' maps by what was measured
//! (seconds, nothing projected), or scan again.
//!
//! With extra cameras (`SecondView`, `AudienceView`) that are on too, each is compared with its
//! own view in the scans, and the cameras together tell what moved: the projector (every camera
//! saw the light shift), one camera (it alone saw a shift), or only the daylight.

use super::scan::ScanData;
use super::vision::{Vision, Wants};
use super::LumapApp;
use lumap_core::project::CameraRole;
use lumap_core::words::count;
use lumap_session::eyes::NudgeTracker;
use lumap_sources::Frame;
use lumap_vision::placed::{CameraObservation, MoveCause};
use lumap_vision::shift::{self, Shift};
use lumap_vision::Gray;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the camera is compared with the scans.
pub const EVERY: Duration = Duration::from_secs(15);
/// How often the 12-patch nudge check runs (twice a second, also in a live show).
pub const NUDGE_EVERY: Duration = Duration::from_millis(500);
const EXPECT_EVERY: Duration = Duration::from_millis(50);
/// The farthest shift looked for, in camera pixels.
pub const REACH: u32 = 80;
/// A shift this many camera pixels or more is worth saying.
pub const MOVED: f64 = 2.0;
/// Two checks in a row agree when they are this close.
const AGREE: f64 = 1.5;
/// What the main camera is called in a diagnosis across cameras.
pub const MAIN_CAMERA: &str = "Main camera";

/// What one comparison found for one projector's scan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seen {
    /// The projector whose scan it was.
    pub projector: String,
    /// Across, in camera pixels: what was at x in the scan's photo is at x + dx now.
    pub dx: f64,
    /// Down, in camera pixels.
    pub dy: f64,
    /// How far.
    pub moved: f64,
    /// How well the pictures matched, -1 to 1.
    pub score: f64,
    /// The match is good enough to believe.
    pub sure: bool,
}

impl Seen {
    fn of(projector: &str, s: Shift) -> Self {
        let round = |v: f64| (v * 10.0).round() / 10.0;
        Self {
            projector: projector.to_string(),
            dx: round(s.dx),
            dy: round(s.dy),
            moved: round(s.distance()),
            score: (s.score * 100.0).round() / 100.0,
            sure: s.sure(),
        }
    }
}

/// Compares a camera picture from `camera` with every scan taken at its size. Scans that record
/// another camera's name are skipped so a secondary desk webcam never triggers a main-camera
/// movement warning.
pub fn compare_for_camera(scans: &[Arc<ScanData>], camera: &str, frame: &Frame) -> Vec<Seen> {
    let now = Gray::from_rgba(&super::camera::to_rgba(frame));
    scans
        .iter()
        .filter(|s| s.stats.camera.is_empty() || camera.is_empty() || s.stats.camera == camera)
        .filter(|s| s.white.width == now.width && s.white.height == now.height)
        .filter_map(|s| shift::estimate(&s.white, &now, REACH).map(|m| Seen::of(&s.projector, m)))
        .collect()
}

/// Compares a camera picture with every scan taken at its size.
pub fn compare(scans: &[Arc<ScanData>], frame: &Frame) -> Vec<Seen> {
    compare_for_camera(scans, "", frame)
}

/// The camera's shift when two checks in a row agree on one, over [`MOVED`]: the surest
/// reading of the latest check.
pub fn agreed(before: &[Seen], latest: &[Seen]) -> Option<Seen> {
    let best = |all: &[Seen]| {
        all.iter()
            .filter(|s| s.sure)
            .max_by(|a, b| a.score.total_cmp(&b.score))
            .cloned()
    };
    let (a, b) = (best(before)?, best(latest)?);
    let close = (a.dx - b.dx).hypot(a.dy - b.dy) <= AGREE;
    (close && b.moved >= MOVED).then_some(b)
}

/// What one check found: the main camera against each scan, and what moved when more than one
/// camera could be compared with the scans.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Check {
    /// The main camera's picture against each projector's scan.
    pub seen: Vec<Seen>,
    /// What moved, told apart by two cameras or more; `None` with only one to look through.
    pub cause: Option<MoveCause>,
}

/// An extra camera's newest picture, for a check.
pub struct SideLook {
    /// Its slot, which names its view in the scans.
    pub slot_id: String,
    /// What it is called, for the diagnosis.
    pub name: String,
    /// Its picture now.
    pub frame: Arc<Frame>,
}

/// One check: the main camera (`main_cam`, its picture `main`) against the scans, and with the
/// extra cameras `sides`, what moved.
pub fn check(scans: &[Arc<ScanData>], main_cam: &str, main: &Frame, sides: &[SideLook]) -> Check {
    let seen = compare_for_camera(scans, main_cam, main);
    let mut observations: Vec<CameraObservation> = scans
        .iter()
        .filter(|s| s.stats.camera.is_empty() || main_cam.is_empty() || s.stats.camera == main_cam)
        .find_map(|s| observe_camera(MAIN_CAMERA, &s.white, main))
        .into_iter()
        .collect();
    for side in sides {
        let seen_by_side = scans
            .iter()
            .filter_map(|s| s.views.get(&side.slot_id))
            .find_map(|view| observe_camera(&side.name, &view.white, &side.frame));
        observations.extend(seen_by_side);
    }
    let cause = (observations.len() >= 2).then(|| diagnose_multicam_move(&observations));
    Check { seen, cause }
}

/// What moved, in a sentence for the status bar: `None` while nothing did.
#[must_use]
pub fn diagnosis(cause: &MoveCause) -> Option<String> {
    Some(match cause {
        MoveCause::Steady => return None,
        MoveCause::ProjectorMoved => {
            "Projector shifted: every camera saw its light move. Scan again.".into()
        }
        MoveCause::CameraMoved { camera_id } if camera_id == MAIN_CAMERA => {
            "Main camera bumped: the other cameras held still, so the projector did not move. \
             Put the camera back, or re-align the scans to it."
                .into()
        }
        MoveCause::CameraMoved { camera_id } => format!(
            "Side camera bumped: {camera_id} moved while the main camera held still. Scan again \
             with it, or put it back."
        ),
        MoveCause::MultipleCamerasMoved(ids) => format!(
            "Cameras bumped: {} moved different ways. Scan again.",
            ids.join(", ")
        ),
        MoveCause::DaylightChanged => {
            "Daylight changed: neither the cameras nor the projector moved.".into()
        }
    })
}

struct NudgeJob {
    key: String,
    scan: Arc<ScanData>,
    frame: Arc<Frame>,
    now: Instant,
}

struct NudgeSnapshot {
    untrusted: HashSet<String>,
    lost: HashSet<String>,
}

/// The watch between frames.
#[derive(Default)]
pub struct Watch {
    next: Option<Instant>,
    running: Option<Receiver<Check>>,
    last: Vec<Seen>,
    /// How the camera's picture was set upright for what is above.
    view: lumap_core::camview::CameraView,
    /// The camera's agreed shift since the scans, while it stands.
    pub moved: Option<Seen>,
    /// Disambiguated cause across multiple cameras, when available.
    pub multicam_cause: Option<MoveCause>,
    /// Scans being shifted: the notice waits for them.
    pub shifting: bool,
    /// Consecutive checks where every scan comparison stayed unsure (camera sees a different wall).
    unsure_checks: u32,
    nudge_next: Option<Instant>,
    nudge_tx: Option<SyncSender<Vec<NudgeJob>>>,
    nudge_rx: Option<Receiver<NudgeSnapshot>>,
    nudge_busy: bool,
    nudge_untrusted: HashSet<String>,
    nudge_lost: HashSet<String>,
    takeover_note: Option<String>,
    backup_worker: Option<Vision>,
    expect_at: Option<Instant>,
}

fn spawn_nudge_worker() -> (SyncSender<Vec<NudgeJob>>, Receiver<NudgeSnapshot>) {
    let (job_tx, job_rx) = std::sync::mpsc::sync_channel::<Vec<NudgeJob>>(1);
    let (res_tx, res_rx) = channel::<NudgeSnapshot>();
    let _ = std::thread::Builder::new()
        .name("lumap-nudge-check".into())
        .spawn(move || {
            let mut tracker = NudgeTracker::default();
            let mut active_scans: std::collections::HashMap<String, Arc<ScanData>> =
                std::collections::HashMap::new();
            let mut untrusted = HashSet::new();
            let mut lost = HashSet::new();
            while let Ok(jobs) = job_rx.recv() {
                for job in jobs {
                    let gray = Gray::from_rgba(&super::camera::to_rgba(&job.frame));
                    let Some(e) = job.scan.eye(&job.key) else {
                        continue;
                    };
                    if e.white.width != gray.width || e.white.height != gray.height {
                        continue;
                    }
                    let ptr = Arc::as_ptr(&job.scan) as usize;
                    tracker.update(&job.key, ptr, e.white, e.black, e.corr, gray, job.now);
                    active_scans.insert(job.key.clone(), job.scan);
                    if tracker.untrusted(&job.key) {
                        untrusted.insert(job.key.clone());
                    } else {
                        untrusted.remove(&job.key);
                    }
                    if tracker.lost_proof(&job.key) {
                        lost.insert(job.key);
                    } else {
                        lost.remove(&job.key);
                    }
                }
                if res_tx
                    .send(NudgeSnapshot {
                        untrusted: untrusted.clone(),
                        lost: lost.clone(),
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
    (job_tx, res_rx)
}

impl Watch {
    /// The camera's picture is set upright as `view` now: how far it had moved was measured
    /// the other way round, so that is measured again and never moves a scan the wrong way.
    fn turned(&mut self, view: lumap_core::camview::CameraView) {
        self.view = view;
        self.running = None;
        self.moved = None;
        self.multicam_cause = None;
        self.unsure_checks = 0;
        self.last.clear();
    }

    /// True once two checks in a row stayed unsure across every scan (a different wall).
    #[must_use]
    #[allow(
        dead_code,
        reason = "used by note_moved_unsure awaiting trigger wiring"
    )]
    pub fn wall_looks_different(&self) -> bool {
        self.unsure_checks >= 2
    }

    /// True if `camera` lost its proof via a live nudge/move check.
    #[cfg(test)]
    #[must_use]
    pub fn lost_proof(&self, camera: &str) -> bool {
        self.nudge_lost.contains(camera)
    }

    /// True while what `camera` sees is not to be placed on the wall: it has moved.
    pub(super) fn untrusted(&self, camera: &str) -> bool {
        self.nudge_untrusted.contains(camera)
    }

    fn poll_nudge_results(&mut self) -> bool {
        let Some(rx) = &self.nudge_rx else {
            return false;
        };
        let mut updated = false;
        loop {
            match rx.try_recv() {
                Ok(snap) => {
                    self.nudge_busy = false;
                    self.nudge_untrusted = snap.untrusted;
                    self.nudge_lost = snap.lost;
                    updated = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.nudge_busy = false;
                    self.nudge_tx = None;
                    self.nudge_rx = None;
                    break;
                }
            }
        }
        updated
    }

    /// Latest backup camera `Seen` report when a backup camera took over.
    #[must_use]
    pub fn backup_seen(&self) -> Option<super::vision::Seen> {
        self.backup_worker.as_ref().map(Vision::seen)
    }

    /// Active soft-handover banner info for the camera pill when a backup camera has taken over.
    #[must_use]
    pub fn handover_pill(&self) -> Option<lumap_session::eyes::HandoverPillInfo> {
        let text = self.takeover_note.as_ref()?.clone();
        Some(lumap_session::eyes::HandoverPillInfo {
            text,
            offer_put_back: false,
            offer_rescan: true,
            stay_dim: self.backup_worker.is_none(),
        })
    }

    /// Translation `(dx, dy)` to offer `"Re-align"` only when it is safe to move the main
    /// camera's scan (main camera shifted, not while shifting, and not a projector/aux move).
    #[must_use]
    pub fn can_realign(&self) -> Option<(f64, f64)> {
        if self.shifting || self.takeover_note.is_some() {
            return None;
        }
        if matches!(
            self.multicam_cause,
            Some(
                MoveCause::ProjectorMoved
                    | MoveCause::DaylightChanged
                    | MoveCause::MultipleCamerasMoved(_)
            )
        ) || matches!(
            &self.multicam_cause,
            Some(MoveCause::CameraMoved { camera_id }) if camera_id != MAIN_CAMERA
        ) {
            return None;
        }
        self.moved.as_ref().map(|m| (m.dx, m.dy))
    }

    /// The status bar's notice, when there is one.
    pub fn notice(&self) -> Option<String> {
        if self.shifting && self.moved.is_some() {
            return Some("Re-aligning the scans to the camera...".into());
        }
        if let Some(note) = &self.takeover_note {
            return Some(note.clone());
        }
        if let Some(cause) = &self.multicam_cause {
            // Daylight is said only when it explains a move the main camera saw.
            let daylight_alone = *cause == MoveCause::DaylightChanged && self.moved.is_none();
            if let Some(s) = diagnosis(cause).filter(|_| !daylight_alone) {
                return Some(s);
            }
        }
        let m = self.moved.as_ref()?;
        Some(format!("Camera moved {:.0} px since the scan", m.moved))
    }

    /// Takes in a finished check; true when it changed what the notice says.
    fn receive(&mut self) -> bool {
        let Some(rx) = &self.running else {
            return false;
        };
        let Ok(Check { seen, cause }) = rx.try_recv() else {
            return false;
        };
        self.running = None;
        let cause_before = std::mem::replace(&mut self.multicam_cause, cause);
        let moved = agreed(&self.last, &seen);
        // One check that sees the camera where the scan had it clears the notice.
        let still = seen
            .iter()
            .any(|s| s.sure && s.moved < MOVED && !self.shifting);
        let all_unsure = !seen.is_empty() && seen.iter().all(|s| !s.sure);
        let unsure_before = self.unsure_checks;
        self.unsure_checks = if all_unsure {
            self.unsure_checks.saturating_add(1)
        } else {
            0
        };
        self.last = seen;
        let before = self.moved.clone();
        if moved.is_some() {
            self.moved = moved;
        } else if still {
            self.moved = None;
        }
        before != self.moved
            || cause_before != self.multicam_cause
            || (unsure_before >= 2) != (self.unsure_checks >= 2)
    }
}

impl LumapApp {
    /// Feeds 160x90 projector luma snapshots into the running vision worker at ~20 Hz.
    pub(super) fn feed_expect(&mut self, camera: &str, now: Instant) {
        let Some(v) = &self.vision else { return };
        if self
            .live
            .moved
            .expect_at
            .is_some_and(|t| now.saturating_duration_since(t) < EXPECT_EVERY)
        {
            return;
        }
        self.live.moved.expect_at = Some(now);
        let delay = self
            .editor
            .seen_delay(camera)
            .or(self.live.camera_lag)
            .map(|d| d.as_secs_f64());
        let room = &self.room;
        v.feed_expect_from(&mut self.editor, |p| room.shadow_watchers(p), camera, delay);
    }

    /// Checks whether `seen`'s camera is still trusted to place hands on the wall; if not,
    /// hands over to a backup camera when available.
    pub(super) fn allow_hand_cursor(&mut self, seen: &super::vision::Seen) -> bool {
        if seen.camera.is_empty() || !self.live.moved.untrusted(&seen.camera) {
            return true;
        }
        if let Some(backup) = self
            .live
            .moved
            .backup_seen()
            .filter(|b| b.camera != seen.camera && !b.hands.is_empty())
        {
            self.hand_cursor(&backup);
        }
        false
    }

    /// Runs the 12-patch nudge & carry check twice a second off the UI thread, including live.
    fn check_nudges(&mut self, now: Instant) {
        let got_result = self.live.moved.poll_nudge_results();
        let scans = self.editor.scans.ready();
        if scans.is_empty() {
            self.live.moved.backup_worker = None;
            return;
        }
        let main_cam = self.camera_device();
        let views: Vec<lumap_core::project::CameraSlot> = self
            .editor
            .project
            .camera
            .view_cameras()
            .into_iter()
            .cloned()
            .collect();
        let due = !self.optical_scan_active()
            && !self.live.moved.nudge_busy
            && self.live.moved.nudge_next.is_none_or(|t| now >= t);
        if due {
            self.live.moved.nudge_next = Some(now + NUDGE_EVERY);
            let mut jobs = Vec::new();
            for key in main_cam
                .iter()
                .cloned()
                .chain(views.iter().map(lumap_core::project::CameraSlot::hub_key))
            {
                let Some(frame) = (!key.is_empty())
                    .then(|| self.camera.stream(&key)?.latest())
                    .flatten()
                else {
                    continue;
                };
                let Some(scan) = scans.iter().find(|s| {
                    s.eye(&key).is_some_and(|e| {
                        e.white.width == frame.width && e.white.height == frame.height
                    })
                }) else {
                    continue;
                };
                jobs.push(NudgeJob {
                    key,
                    scan: Arc::clone(scan),
                    frame,
                    now,
                });
            }
            if !jobs.is_empty() {
                if self.live.moved.nudge_tx.is_none() {
                    let (tx, rx) = spawn_nudge_worker();
                    self.live.moved.nudge_tx = Some(tx);
                    self.live.moved.nudge_rx = Some(rx);
                }
                if let Some(tx) = &self.live.moved.nudge_tx {
                    match tx.try_send(jobs) {
                        Ok(()) => self.live.moved.nudge_busy = true,
                        Err(std::sync::mpsc::TrySendError::Full(_)) => {}
                        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                            self.live.moved.nudge_tx = None;
                            self.live.moved.nudge_rx = None;
                            self.live.moved.nudge_busy = false;
                        }
                    }
                }
            }
        } else if !got_result && !self.editor.show_mode {
            return;
        }
        self.update_nudge_handover(&scans, main_cam.as_deref(), &views, now);
    }

    fn update_nudge_handover(
        &mut self,
        scans: &[Arc<ScanData>],
        main_cam: Option<&str>,
        views: &[lumap_core::project::CameraSlot],
        now: Instant,
    ) {
        if !self.editor.show_mode || !main_cam.is_some_and(|m| self.live.moved.untrusted(m)) {
            self.live.moved.takeover_note = None;
            self.live.moved.backup_worker = None;
            return;
        }
        let backup = views.iter().find(|s| {
            let k = s.hub_key();
            s.role == CameraRole::SecondView
                && !self.live.moved.untrusted(&k)
                && scans.iter().any(|sc| sc.eye(&k).is_some())
                && self.camera.stream(&k).is_some()
        });
        let Some(slot) = backup else {
            self.live.moved.backup_worker = None;
            return;
        };
        let k = slot.hub_key();
        let main_name = self.editor.project.camera.main_camera_name();
        let note = format!("{main_name} was moved. {} has taken over.", slot.name);
        if self.live.moved.takeover_note.as_deref() != Some(&note) {
            self.live.moved.takeover_note = Some(note.clone());
            self.editor.status = note;
        }
        if let Some(stream) = self.camera.ensure(&k, now) {
            let w = &mut self.live.moved;
            if w.backup_worker
                .as_ref()
                .is_none_or(|v| v.camera() != k || !v.watches(&stream))
            {
                w.backup_worker = Some(Vision::start(&k, stream, super::vision::models_dir()));
            }
            if let Some(v) = &w.backup_worker {
                v.want(Wants {
                    hands: true,
                    spot: true,
                    ..Wants::default()
                });
            }
        }
    }

    /// Compares the camera with the scans now and then, when the camera is on anyway and no
    /// show or scan is running.
    pub(crate) fn watch_camera(&mut self, now: Instant) {
        let view = self.editor.project.camera.view;
        if self.live.moved.view != view {
            self.live.moved.turned(view);
        }
        self.check_nudges(now);
        let w = &mut self.live.moved;
        if w.receive() {
            if let Some(why) = w.multicam_cause.as_ref().and_then(diagnosis) {
                log::warn!("{why}");
            }
            if let Some(m) = &w.moved {
                log::warn!(
                    "the camera has moved {:.1} px since {}'s scan ({:+.1}, {:+.1})",
                    m.moved,
                    m.projector,
                    m.dx,
                    m.dy
                );
            }
            if says_rig_moved(w.moved.as_ref(), w.multicam_cause.as_ref()) {
                let clock = self.editor.sources.time();
                self.editor.note_rig_moved(clock);
            }
        }
        let busy = self.editor.show_mode || self.scan.as_ref().is_some_and(|s| !s.finished());
        if busy
            || self.live.moved.running.is_some()
            || self.live.moved.next.is_some_and(|t| now < t)
        {
            return;
        }
        let Some(main_cam) = self.camera_device() else {
            return;
        };
        let Some(frame) = self.camera.stream(&main_cam).and_then(|s| s.latest()) else {
            return;
        };
        let scans = self.editor.scans.ready();
        if scans.is_empty() {
            return;
        }
        // The extra cameras that are on anyway: nothing here opens one.
        let sides: Vec<SideLook> = self
            .editor
            .project
            .camera
            .view_cameras()
            .into_iter()
            .filter_map(|slot| {
                let frame = self.camera.stream(&slot.hub_key())?.latest()?;
                Some(SideLook {
                    slot_id: slot.id.clone(),
                    name: slot.name.clone(),
                    frame,
                })
            })
            .collect();
        let w = &mut self.live.moved;
        w.next = Some(now + EVERY);
        let (tx, rx) = channel();
        w.running = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(check(&scans, &main_cam, &frame, &sides));
        });
    }

    /// Shifts every scan taken at the camera's size by the camera's measured move, so they fit
    /// where it stands now. Returns how many are being shifted.
    pub(crate) fn follow_camera(&mut self, dx: f64, dy: f64) -> usize {
        let n = self.editor.scans.shift_all(dx, dy);
        self.live.moved.shifting = n > 0;
        self.editor.status = if n > 0 {
            format!(
                "Re-aligning {scans} to where the camera is now.",
                scans = count(n, "scan")
            )
        } else {
            "There is no scan to re-align.".into()
        };
        n
    }

    /// Takes in shifted scans; the notice goes once they are all in.
    pub(crate) fn followed_camera(&mut self) {
        let w = &mut self.live.moved;
        if w.shifting && !self.editor.scans.any_loading() {
            w.shifting = false;
            w.moved = None;
            w.last.clear();
            self.editor.status = "The scans fit the camera again.".into();
        }
    }
}

/// Measures one camera's image shift and ambient brightness delta against its scan baseline.
pub fn observe_camera(
    camera_id: &str,
    scan_white: &Gray,
    now_frame: &Frame,
) -> Option<CameraObservation> {
    let now = Gray::from_rgba(&super::camera::to_rgba(now_frame));
    if scan_white.width != now.width || scan_white.height != now.height {
        return None;
    }
    let shift = shift::estimate(scan_white, &now, REACH)?;
    let mean = |g: &Gray| {
        let sum: u64 = g.data.iter().map(|&v| u64::from(v)).sum();
        sum as f64 / g.data.len().max(1) as f64
    };
    let light_changed = (mean(&now) - mean(scan_white)).abs() >= 12.0;
    Some(CameraObservation {
        camera_id: camera_id.to_string(),
        dx: shift.dx,
        dy: shift.dy,
        sure: shift.sure(),
        light_changed,
    })
}

/// Disambiguates projector move, single-camera move, or daylight across multiple cameras.
#[must_use]
pub fn diagnose_multicam_move(observations: &[CameraObservation]) -> MoveCause {
    lumap_vision::placed::classify_two_camera_move(observations)
}

/// Whether a new agreed move means the rig no longer fits its scan (the `Projector moved`
/// rule trigger): a move is there, and two cameras do not say it was only one camera or only
/// the daylight.
#[must_use]
pub fn says_rig_moved(moved: Option<&Seen>, cause: Option<&MoveCause>) -> bool {
    use MoveCause;
    let rig = match cause {
        Some(MoveCause::ProjectorMoved) => return true,
        Some(
            MoveCause::CameraMoved { .. }
            | MoveCause::MultipleCamerasMoved(_)
            | MoveCause::DaylightChanged,
        ) => false,
        Some(MoveCause::Steady) | None => true,
    };
    rig && moved.is_some()
}

#[cfg(test)]
#[path = "moved_tests.rs"]
mod moved_tests;
