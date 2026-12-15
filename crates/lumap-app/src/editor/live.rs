//! The camera features, frame by frame: scans start, run and land in the show; the vision
//! worker runs only while something wants it; zones and gestures drive parameters through
//! Camera learn; hands move a cursor on the wall, paint and grab corners; the lab is answered.

use super::camera::Lent;
use super::scan::{self, Kind, Phase, ScanSession};
use super::vision::{self, ShadowInput, Vision, Wants};
use super::{panels, Editor, LumapApp};
use eframe::egui;
use lumap_core::cammap::{CamEvent, CamKey, Presses};
use lumap_core::geom::Vec2;
use lumap_core::project::CameraKind;
use lumap_core::style_pack::{PackStyle, RoomColour};
use lumap_core::words::count;
use lumap_sources::live_input::awake::Awake;
use lumap_sources::live_input::camera::actioncam;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What a use of the camera hears while it is held off.
pub const BUSY: &str =
    "The camera is busy until it is released with {\"do\": \"camera\", \"busy\": false}.";

/// How long after a scan or a check gave the wall back the camera's readings are the room's
/// again; a camera that shows things late is given its lag on top.
const LOOK_AGAIN: Duration = Duration::from_secs(3);
/// How long the camera may take to send readings again after one before it counts as gone.
const CAMERA_BACK: Duration = Duration::from_secs(20);

/// How soon the second press on the window's X must follow the first to end a live show.
pub const CLOSE_AGAIN: Duration = Duration::from_secs(3);

/// Closing lumap while a show is live.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CloseOfShow {
    /// Nobody asked.
    #[default]
    Running,
    /// Pressed once, at this time.
    Asked(Instant),
    /// Pressed twice: the show may end (a recording may still hold the close a while).
    Agreed,
}

/// Camera state the app keeps between frames.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct LiveState {
    /// Last camera readings, for Camera learn edges.
    pub(super) previous: Vec<CamEvent>,
    /// Which zones and gestures are pressed, told once a visit.
    pub(super) presses: Presses,
    /// Shadow inputs per projector and camera, and when they were made.
    pub(super) shadows: HashMap<String, (Instant, ShadowInput)>,
    /// What each projector somebody paints on with a light shows, and when that was worked out.
    pub(super) lit: HashMap<String, (Instant, ShadowInput)>,
    /// A corner held by a pinching hand: surface, corner index.
    pub(super) grab: Option<(String, usize)>,
    /// The outcome of the last scan, for the lab.
    pub outcome: Option<Result<serde_json::Value, String>>,
    /// The lab started the scan that is running: nobody is at the screen to answer it.
    pub lab_scan: bool,
    /// Since when a scan the lab started has waited for an answer (see `ADVICE_WAIT`).
    pub advice_at: Option<Instant>,
    /// The next scan is careful (slower, for daylight) whatever the room; taken by it.
    pub careful: bool,
    /// Advice the running scan was given about the camera's aim and went on in spite of.
    pub warnings: Vec<String>,
    /// The last scan was adopted (or reported).
    pub settled: bool,
    /// Drift reports from the last drift check, for the go-live check.
    pub drift: Option<Vec<scan::DriftReport>>,
    /// Projectors the last scan left out because they are not on a display.
    pub skipped: Vec<String>,
    /// Hold the displays on while a projector window is open. The app sets it; tests leave it
    /// off so they start no helper program.
    pub keep_awake: bool,
    /// The displays, held on.
    awake: Option<Awake>,
    /// Holding them was tried for the windows now open, and this system has no way to.
    cannot_hold: bool,
    /// The show was live last frame: recording every live show starts and stops on the change.
    pub was_live: bool,
    /// When the recording key was last pressed in show mode (it stops on the second press).
    pub record_armed: Option<Instant>,
    /// The show whose recording waits for the one before it to be finished, and who asked.
    pub record_next: Option<(String, super::record::By)>,
    /// Since when closing lumap has waited for a recording's file.
    pub closing: Option<Instant>,
    /// How far closing lumap during a live show has got.
    pub close_of_show: CloseOfShow,
    /// Side cameras dimming projectors where somebody stands in the beam.
    pub(super) beams: super::beams::Beams,
    /// How far behind the wall the camera's picture ran in the last scan.
    pub camera_lag: Option<Duration>,
    /// Whether the camera has moved since the scans.
    pub moved: super::moved::Watch,
    /// Until when the camera is kept open with nothing else using it (the lab's photos, or
    /// `{"do": "camera", "hold": ...}`).
    pub camera_hold: Option<Instant>,
    /// Short warm-camera grace window (`15 s`) keeping the webcam alive between Setup preview and
    /// opening Room Calibration Studio or starting a scan.
    pub camera_warm_until: Option<Instant>,
    /// The camera is held off (`{"do": "camera", "busy": true}`): nothing opens it.
    pub camera_busy: bool,
    /// The cameras lent to another app one by one, by the key the hub opens each by.
    pub busy_cameras: std::collections::BTreeSet<String>,
    /// What the next recording's file is called, in place of the show's name.
    pub record_name: Option<String>,
    /// The alignment check: running, or what it found.
    pub align: scan::align::Align,
    /// The close-up checks: running, or what they did.
    pub closer: scan::closer::Closer,
    /// UDP OSC sender streaming camera vision events to the running game.
    pub(super) game_osc: Option<(String, u16, lumap_control::feedback::OscFeedback)>,
    /// Live `DS4Windows` / `XInput` controller hub + vibration output.
    pub(crate) gamepad: Option<lumap_sources::live_input::gamepad::GamepadHub>,
    /// Since when nothing has needed the controller hub: it is kept a while (no helper restart
    /// on every step change) and dropped after `live_gamepad::HUB_LINGER`.
    pub(crate) gamepad_idle_since: Option<Instant>,
    /// The dropped hub's helper closing, on a thread of its own.
    pub(crate) gamepad_closing: Option<std::thread::JoinHandle<()>>,
    /// The lamps being located by their light bars, one after another, when running.
    pub(crate) beacon: Option<scan::beacon::BeaconScan>,
    /// Start controller beacon localisation automatically once the current room scan lands.
    pub(crate) pending_controller_scan: bool,
    /// Keeps the light bars dark after locating while the scan sheet is up (or until the lamp
    /// is changed), so they cannot spoil a following projector scan.
    pub(crate) beacon_dark_hold: bool,
    /// Defer post-scan reveal playback until the automatic controller beacon finishes.
    pub(crate) reveal_after_beacon: bool,
    /// The position check under way for the go-live sheet or *Check position*.
    pub(crate) auto_placed: Option<super::lab::placed::Run>,
    /// Scanned projector ids queued for that check.
    pub(crate) auto_placed_queue: std::collections::VecDeque<String>,
    /// Cached projector position verdicts for the go-live preflight checklist.
    pub(crate) placed_reports: Vec<super::state::PlacedReport>,
    /// True once the current scanned show's go-live sheet has started its position check.
    pub(crate) placed_checked_for_show: bool,
    /// Multi-show playlist coordinator state.
    pub(crate) playlist: super::playlist::PlaylistState,
    /// Latest camera glare / stray-light reports keyed by projector id.
    pub(crate) glare_reports: HashMap<String, lumap_vision::glare::GlareReport>,
    /// Moved-projector alert and redesign proposals when an anchored piece fell off.
    pub(crate) moved_alert: Option<super::follow::MovedAlert>,
    /// Something stays in a projector's light, or it was zoomed: scan again, or leave it?
    pub(crate) light_notice: Option<super::follow::LightNotice>,
    /// When a scan or a check last had the camera, until it looks at the room again.
    pub(crate) camera_was_busy: Option<Instant>,
    /// When the next quiet Projector Follow check is due while the ambient scene is up, and
    /// what earlier checks already followed.
    pub(crate) follow_watch: super::follow::FollowWatch,
    /// The Projector Follow check under way (the projector white, then black).
    pub(crate) follow_run: Option<super::lab::placed::Run>,
    /// Dockable Claude assistant sidecar bridge state.
    pub(crate) assistant: super::assistant::AssistantState,
    /// Non-blocking microphone wake-word & STT bridge for AI Companion.
    pub(crate) companion_mic: super::state::companion_mic::CompanionMicHub,
    /// Non-blocking retro game sound-effect synthesizer/player for Room Breaker.
    pub(crate) game_sfx: super::game_sfx::GameSfxPlayer,
    /// Cached perceptual wall colour `(scan_ptr, RoomColour)` for `sync_ambient_room_light`.
    pub(crate) room_colour_cache: Option<(usize, RoomColour)>,
}

impl LumapApp {
    /// Holds the displays on while a projector window is open or the show is live, and lets go
    /// when neither is. A show runs for hours with nobody at the keyboard; without this the
    /// system turns the projectors off, and locks, after its idle minutes.
    pub(crate) fn keep_awake(&mut self) {
        let projecting = self.editor.show_mode || !self.editor.open_outputs.is_empty();
        if !(self.live.keep_awake && projecting) {
            self.live.cannot_hold = false;
            if self.live.awake.take().is_some() {
                log::info!("no projector window is open: the displays may sleep again");
            }
            return;
        }
        match self.live.awake.as_mut().map(Awake::holding) {
            Some(true) => {}
            // Nothing to run here, or what ran could not do it and ended.
            Some(false) => {
                log::warn!(
                    "cannot hold the displays on here: turn off screen blanking and the lock \
                     screen for the length of the show"
                );
                self.live.awake = None;
                self.live.cannot_hold = true;
            }
            None if self.live.cannot_hold => {}
            None => {
                let mut awake = Awake::hold();
                if awake.holding() {
                    log::info!("holding the displays on while a projector window is open");
                }
                self.live.awake = Some(awake);
            }
        }
    }

    /// True while the displays are held on.
    pub(crate) fn displays_held(&self) -> bool {
        self.live.awake.is_some()
    }

    /// Returns true when all cameras are busy or the specific `id_or_device` is marked busy.
    #[must_use]
    pub(crate) fn camera_is_busy(&self, id_or_device: &str) -> bool {
        self.live.camera_busy
            || self.live.busy_cameras.contains(id_or_device)
            || self
                .live
                .busy_cameras
                .contains(&self.camera_key(id_or_device))
    }

    /// The key the hub opens the camera by that `named` means: a slot's id, its role or its
    /// address, or a device by its name.
    fn camera_key(&self, named: &str) -> String {
        let slots = self.editor.project.camera.all_slots();
        match super::lab::rig::slot_named(&slots, named) {
            Some(slot) => slot.hub_key(),
            // The main camera of a show that has not chosen one.
            None if named == "main" => self.camera.usual().unwrap_or_default(),
            None => named.to_string(),
        }
    }

    /// Tells the hub which cameras are lent to another app, so that nothing opens them.
    pub(crate) fn lend_cameras(&mut self) {
        self.camera.lend(Lent {
            all: self.live.camera_busy,
            keys: self.live.busy_cameras.clone(),
        });
    }

    /// Updates global or per-camera busy state and closes any matching open stream.
    pub(crate) fn set_camera_busy(&mut self, id_or_device: Option<&str>, busy: bool) {
        match id_or_device {
            None => {
                self.live.camera_busy = busy;
                if busy {
                    self.live.camera_hold = None;
                } else {
                    self.live.busy_cameras.clear();
                }
            }
            Some(named) => {
                let key = self.camera_key(named);
                if busy {
                    self.live.busy_cameras.insert(key);
                } else {
                    self.live.busy_cameras.remove(&key);
                }
            }
        }
        self.lend_cameras();
    }

    /// The show's camera (its choice, or the first one), if there is a camera at all. `None`
    /// too while the cameras are still being listed and the show has not chosen one.
    pub(crate) fn camera_device(&mut self) -> Option<String> {
        if self.live.camera_busy {
            return None;
        }
        if let Some(slot) = self
            .editor
            .project
            .camera
            .views
            .iter()
            .find(|v| v.role == lumap_core::project::CameraRole::Main)
        {
            // Opened by the key every feature shares: an action camera keeps the Wi-Fi
            // adapter it binds to.
            let key = slot.hub_key();
            if self.camera_is_busy(&slot.id) || self.camera_is_busy(&key) {
                return None;
            }
            return self.camera.resolve_kept(&key);
        }
        let chosen = self.editor.project.camera.device.clone();
        if !chosen.is_empty() && self.camera_is_busy(&chosen) {
            return None;
        }
        self.camera
            .resolve_kept(&chosen)
            .filter(|device| !self.camera.is_lent(device))
    }

    /// What to say when [`LumapApp::camera_device`] has no camera: that there is none, or that
    /// the cameras are still being listed (on a thread of their own) and the answer is a
    /// moment away.
    pub(crate) fn no_camera(&self) -> String {
        if self.live.camera_busy {
            BUSY.into()
        } else if self.camera.looking() {
            "Still looking for cameras. Try again in a moment.".into()
        } else {
            "There is no camera.".into()
        }
    }

    /// A scan, drift check or re-align is under way. One that has finished but whose sheet is
    /// still open is not: the wall is free again.
    pub(crate) fn scan_running(&self) -> bool {
        self.scan.as_ref().is_some_and(|s| !s.finished()) || self.live.closer.busy()
    }

    /// Starts a scan, drift check or re-align of one projector, or of every projector that is
    /// on in show mode (re-align and drift: every scanned projector).
    pub(crate) fn start_scan(
        &mut self,
        kind: Kind,
        projector: Option<&str>,
        now: Instant,
    ) -> Result<(), String> {
        let careful = std::mem::take(&mut self.live.careful);
        if self.editor.show_mode {
            return Err("Leave show mode to scan.".into());
        }
        if self.live.align.busy() {
            return Err("An alignment check is running: wait for it, or stop it.".into());
        }
        if self.live.closer.busy() {
            return Err("Close-up checks are running: wait for them, or skip them.".into());
        }
        if let Some(why) = self.pace.slow_for_scan(&self.editor.sources) {
            log::warn!("starting scan while editor is slow (pausing live previews): {why}");
            self.editor.status =
                "lumap was busy drawing your looks, so it paused them for the scan. They come back when it ends."
                    .into();
        }
        if let Some(s) = &mut self.scan {
            if matches!(s.phase(), Phase::Adjust(_)) {
                s.retry();
                self.live.outcome = None;
                return Ok(());
            }
            if !s.finished() {
                return Err("A scan is already running.".into());
            }
        }
        let Some(device) = self.camera_device() else {
            return Err(if self.live.camera_busy || self.camera.looking() {
                self.no_camera()
            } else {
                "There is no camera. Plug one in, or pick one in Rig.".into()
            });
        };
        // A projector that is not on a display shows its stripes in a window on this screen,
        // where the camera cannot see them: auto-place if a spare display is connected.
        let mut unplaced = self.editor.unplaced_projectors(&self.monitors);
        let find_ids = |editor: &Editor, unplaced: &[String]| -> Vec<String> {
            match projector {
                Some(p) => vec![p.to_string()],
                None => editor
                    .project
                    .outputs
                    .iter()
                    .filter(|o| !unplaced.contains(&o.id))
                    .filter(|o| match kind {
                        Kind::Full => o.enabled,
                        Kind::Drift | Kind::Realign => editor.scans.get(&o.id).is_some(),
                    })
                    .map(|o| o.id.clone())
                    .collect(),
            }
        };
        let mut ids = find_ids(&self.editor, &unplaced);
        if projector.is_none() && kind == Kind::Full && ids.is_empty() && !unplaced.is_empty() {
            self.editor
                .place_on_free_displays_excluding(&self.monitors, self.editor_monitor.as_deref());
            unplaced = self.editor.unplaced_projectors(&self.monitors);
            if unplaced.len() == 1 && !self.monitors.is_empty() {
                self.editor.place_on_free_displays(&self.monitors);
                unplaced = self.editor.unplaced_projectors(&self.monitors);
            }
            ids = find_ids(&self.editor, &unplaced);
        }
        if ids.is_empty() {
            return Err(match kind {
                Kind::Full if !unplaced.is_empty() => {
                    "No projector is on a display yet. In Rig, pick each projector's Display, \
                     then scan."
                        .into()
                }
                Kind::Full => "There is no projector to scan.".into(),
                Kind::Drift | Kind::Realign => "No projector has a scan yet.".into(),
            });
        }
        self.live.skipped = if projector.is_none() && kind == Kind::Full {
            unplaced
        } else {
            Vec::new()
        };
        // A reveal still playing gives its projectors back first: the scan remembers which
        // windows were open, to put them back the same way. Any active controller beacon also
        // stops and the lightbar turns off before the first stripe hits the wall.
        self.end_reveal();
        self.live.beacon = None;
        self.editor.game.beacon_view = None;
        self.live.reveal_after_beacon = false;
        self.extinguish_controller_lightbar();
        let root = self.editor.scan_root();
        self.panels.scan_ui = panels::scan::ScanUi::default();
        self.scan = Some(
            ScanSession::start(kind, &self.editor, &ids, &device, root, now).carefully(careful),
        );
        self.live.outcome = None;
        self.live.settled = false;
        self.live.lab_scan = false;
        self.live.warnings.clear();
        self.panels.scan_sheet = true;
        self.touch_camera_warm(now);
        Ok(())
    }

    /// The finished scan's outcome, once (for the lab).
    pub(crate) fn scan_outcome(&mut self) -> Option<Result<serde_json::Value, String>> {
        self.live.outcome.clone()
    }

    /// Ticks the running scan; when it ends, adopts it into the show and records the outcome.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn tick_scan(&mut self, now: Instant) {
        self.editor
            .scans
            .sync(&self.editor.project, &self.editor.base_dir());
        let over = |r: &scan::reveal::Reveal| r.at(now).is_none();
        if self.editor.show_mode || self.editor.reveal.as_ref().is_some_and(over) {
            self.end_reveal();
        }
        let mut landed = false;
        let Some(session) = &mut self.scan else {
            return;
        };
        session.tick(&mut self.editor, &mut self.camera, now);
        if let Phase::Adjust(advice) = session.phase() {
            let blind = session.framing().is_some_and(|f| {
                f.problems
                    .iter()
                    .any(lumap_vision::framing::Problem::is_blocking)
            });
            if self.live.lab_scan && !blind {
                // Nobody is at the screen to press "scan anyway": a scan the lab started goes
                // on, and says what it was advised when it is done.
                self.live.warnings.clone_from(advice);
                session.accept();
                return;
            }
            if self.live.outcome.is_none() {
                self.live.outcome = Some(Ok(serde_json::json!({
                    "ok": false,
                    "adjust": advice,
                    "bounds": session.framing().and_then(|f| f.bounds),
                    "coverage": session.framing().map(|f| f.coverage),
                    "next": "Once the camera sees the wall: {\"do\": \"scan_control\", \"verb\": \
                             \"retry\"}. To give the wall back now: \"cancel\". With no answer the \
                             scan stops by itself in two minutes.",
                })));
            }
            if self.live.lab_scan {
                // Its sheet stays up, so whoever is at the screen can answer it too, and takes
                // the time they need.
                let shared = self.lab.plugin_handle();
                let person = shared.lock().ok().and_then(|s| s.person_at);
                let since = *self.live.advice_at.get_or_insert(now);
                let last = person.map_or(since, |at| at.max(since));
                if now.saturating_duration_since(last) >= lumap_session::lab::guard::ADVICE_WAIT {
                    log::info!("the lab's scan waited for an answer in vain: it stopped");
                    session.cancel(&mut self.editor);
                    self.editor.status =
                        "The scan stopped: the camera does not see the projector's light.".into();
                }
            }
            return;
        }
        self.live.advice_at = None;
        if !session.finished() || self.live.settled {
            return;
        }
        self.live.settled = true;
        self.live.camera_lag = session.lag().or(self.live.camera_lag);
        let kind = session.kind;
        self.live.outcome = Some(match session.phase().clone() {
            Phase::Done => {
                let adopted = session.adopt(&mut self.editor);
                landed = kind != Kind::Drift && adopted > 0;
                if kind == Kind::Drift {
                    self.live.drift = Some(session.drifts().to_vec());
                } else {
                    self.live.drift = None;
                }
                let drift: Vec<serde_json::Value> = session
                    .drifts()
                    .iter()
                    .map(|d| {
                        serde_json::json!({
                            "projector": d.projector,
                            "mean": d.mean,
                            "max": d.max,
                            "camera_moved": d.camera_moved,
                        })
                    })
                    .collect();
                self.editor.status = match kind {
                    Kind::Full => format!(
                        "Scanned {projectors}.",
                        projectors = count(adopted, "projector")
                    ),
                    Kind::Realign => format!(
                        "Re-aligned {projectors}.",
                        projectors = count(adopted, "projector")
                    ),
                    Kind::Drift => "Checked the projectors with the camera.".into(),
                };
                Ok(serde_json::json!({
                    "ok": true,
                    "kind": format!("{kind:?}"),
                    "adopted": adopted,
                    "drift": drift,
                    "problems": session.problems(),
                    "skipped": self.live.skipped,
                    "lag_ms": session.lag().map(|l| l.as_millis()),
                    "careful": session.carefully_scanned(),
                    "warnings": self.live.warnings,
                }))
            }
            Phase::Failed(e) => {
                self.editor.status.clone_from(&e);
                Err(e)
            }
            Phase::Cancelled => Err("The scan was cancelled.".into()),
            Phase::Showing | Phase::Decoding | Phase::Adjust(_) => return,
        });
        if self.live.lab_scan {
            self.panels.scan_sheet = false;
        }
        // Lamps located in the camera's view before are placed on the projectors that were
        // scanned now.
        if landed {
            self.reset_placed_check();
            self.live.placed_checked_for_show = true;
            let scans = self.editor.scans.ready();
            let project = &self.editor.project;
            let remap = |loc: &_| scan::beacon::remap_location(project, &scans, loc);
            let mut game = project.game.clone();
            let mut moved = false;
            for place in game.places_mut() {
                if let Some(updated) = remap(place) {
                    *place = updated;
                    moved = true;
                }
            }
            if moved {
                self.editor.edit(|p| p.game = game);
            }
        } else {
            self.live.pending_controller_scan = false;
        }
        // The scan is in the show: read what it is unsure of close up, locate any controller
        // beacon if requested, then prove it on the wall.
        self.after_scan(kind, landed, now);
    }

    /// Finishes the scan pipeline after scans (and any close-up checks): runs an automatic
    /// controller beacon first if requested and connected, otherwise starts the reveal now.
    pub(crate) fn finish_scan_pipeline(&mut self, now: Instant) {
        if std::mem::take(&mut self.live.pending_controller_scan)
            && self.editor.lamps_to_look_for()
            && !self.editor.show_mode
        {
            self.live.reveal_after_beacon = true;
            let lamps = self.editor.lamps_to_locate();
            self.live.beacon = Some(scan::beacon::BeaconScan::start(lamps, now));
        } else if !self.editor.show_mode {
            self.start_reveal(now);
        }
    }

    /// Plays the reveal on the wall: every scanned projector of the scan on the sheet (or,
    /// with no scan there, of the show) draws what its scan found for a few seconds. A
    /// projector whose window is closed gets it opened for as long as the reveal plays.
    pub(crate) fn start_reveal(&mut self, now: Instant) {
        if self.editor.show_mode {
            return;
        }
        self.end_reveal();
        let of_scan: Option<Vec<String>> = self
            .scan
            .as_ref()
            .map(|s| s.projectors().map(str::to_string).collect());
        let projectors: Vec<String> = self
            .editor
            .project
            .outputs
            .iter()
            .map(|o| &o.id)
            .filter(|id| of_scan.as_ref().is_none_or(|ids| ids.contains(id)))
            .filter(|id| self.editor.scans.get(id).is_some())
            .cloned()
            .collect();
        if projectors.is_empty() {
            return;
        }
        let opened: Vec<String> = projectors
            .iter()
            .filter(|id| !self.editor.open_outputs.contains(id))
            .cloned()
            .collect();
        self.editor.open_outputs.extend(opened.iter().cloned());
        self.editor.reveal = Some(scan::reveal::Reveal::new(projectors, opened, now));
    }

    /// Ends the reveal, closing the projector windows that were opened for it (show mode
    /// keeps its windows).
    fn end_reveal(&mut self) {
        if let Some(reveal) = self.editor.reveal.take() {
            if !self.editor.show_mode {
                self.editor
                    .open_outputs
                    .retain(|id| !reveal.opened().contains(id));
            }
        }
    }

    /// The scan sheet, while it is up.
    pub(crate) fn scan_sheet(&mut self, ctx: &egui::Context, actions: &mut panels::Actions) {
        let closer = self.live.closer.progress();
        if self.panels.scan_sheet {
            panels::scan::sheet(
                ctx,
                &mut self.editor,
                &mut self.camera,
                self.scan.as_ref(),
                closer.as_ref().filter(|_| !self.live.closer.manual),
                &self.live.skipped,
                &mut self.panels,
                actions,
            );
        }
        if let Some(p) = closer.filter(|_| self.live.closer.manual || !self.panels.scan_sheet) {
            scan::closer::sheet::window(ctx, &p, &self.editor.scans, actions);
        }
        scan::align::sheet::sheet(ctx, &mut self.live.align, actions);
    }

    /// The camera features' part of a frame: the lab, scans, the vision worker, live room
    /// content, and the camera picture panels asked for.
    pub(crate) fn tick_camera(&mut self, ctx: &egui::Context, now: Instant) {
        // Before anything opens a camera: one lent to another app stays closed.
        self.lend_cameras();
        // Before anything looks through the camera: its pictures come out upright.
        let setup = &self.editor.project.camera;
        self.camera.show_view(&setup.device, setup.view);
        for slot in &setup.views {
            if let CameraKind::ActionCam { exposure, .. } = slot.kind {
                actioncam::want_exposure(&slot.hub_key(), exposure);
            }
        }
        self.tick_lab(ctx, now);
        self.tick_scan(now);
        self.tick_closer(now);
        self.tick_align(now);
        self.tick_placed_check(now);
        self.tick_follow(now);
        let cam_dev = self.camera_device();
        let beacon_done = scan::beacon::tick(
            &mut self.live.beacon,
            &mut self.editor,
            &mut self.camera,
            cam_dev.as_deref(),
            self.live.camera_lag,
            now,
        );
        if beacon_done {
            // Dark only for a scan that may follow: anywhere else the lamps light up again.
            self.live.beacon_dark_hold = self.panels.scan_sheet;
            if std::mem::take(&mut self.live.reveal_after_beacon) && !self.editor.show_mode {
                self.start_reveal(now);
            }
        }
        self.watch_camera(now);
        self.followed_camera();
        self.tick_vision(now);
        self.tick_beams(now);
        self.room.set_sim_pointer(self.wall_sim.sim_pointer.clone());
        let shared = self.vision.as_ref().map(Vision::shared);
        self.room.sync(&mut self.editor, shared.as_ref());
        // A Tesla arc that struck a lamp taps that one.
        let strikes = lumap_session::room::light_fx::take_strikes();
        self.editor
            .feel_strikes(strikes, lumap_session::room::light_fx::ARC_TAP);
        self.panels.seen = self.vision.as_ref().map(Vision::seen);
        let now_secs = self.editor.sources.time();
        self.editor
            .tick_companion(now, now_secs, self.panels.seen.as_ref());
        let pause_view = self.editor.power.pause_previews && !self.editor.show_mode;
        if !pause_view
            && !self.optical_scan_active()
            && crate::editor::state::companion_view::should_publish_companion_view(
                &self.editor,
                now,
            )
        {
            let cam_frame = (self.editor.project.companion.vision.mode
                == lumap_core::companion::CompanionViewMode::LiveCamera
                && self.editor.project.companion.allow_camera_view)
                .then(|| {
                    self.camera_device()
                        .and_then(|d| self.camera.latest(&d, now))
                        .map(|f| lumap_vision::Rgba {
                            width: f.width,
                            height: f.height,
                            data: f.rgba.clone(),
                        })
                })
                .flatten();
            crate::editor::state::companion_view::maybe_publish_companion_view(
                &mut self.editor,
                cam_frame.as_ref(),
                now,
            );
        }
        // Keep the 15 s warm-camera grace window alive across Calibration Studio and optical
        // scans without holding the OS camera open once the user closes Setup's "Look through it".
        if self.panels.scan_sheet || self.optical_scan_active() {
            self.touch_camera_warm(now);
        }
        self.panels.camera_frame = if std::mem::take(&mut self.panels.want_camera) {
            self.camera_device()
                .and_then(|d| self.camera.latest(&d, now))
        } else {
            None
        };
        self.tick_record(now);
        self.tick_cut();
        self.keep_camera_held(now);
        self.camera.tick();
    }

    /// Refreshes the 15-second warm-camera grace window across Setup -> Scan transitions.
    pub(crate) fn touch_camera_warm(&mut self, now: Instant) {
        if self.editor.show_mode || self.live.camera_busy {
            self.live.camera_warm_until = None;
            return;
        }
        let until = now + Duration::from_secs(15);
        if self.live.camera_warm_until.is_none_or(|t| t < until) {
            self.live.camera_warm_until = Some(until);
        }
    }

    /// Runs the vision worker while something wants it and feeds its reports to Camera learn,
    /// gestures, paint clearing, the hand cursor and room presence. Presence reads the same
    /// worker on the hub's one camera stream; with no fresh picture it gets nothing and the
    /// room is run by hand. A camera that only looks at something else for a while (a scan, a
    /// position check) holds presence still instead.
    pub(crate) fn tick_vision(&mut self, now: Instant) {
        let presence = self.editor.presence_wants_camera();
        let reading = self.watch_vision(now, presence);
        let clock = self.editor.sources.time();
        if self.camera_is_busy_elsewhere(reading.is_some(), now) {
            self.editor.pause_presence(clock);
        } else {
            self.editor.feed_presence(clock, reading);
        }
    }

    /// True while a scan or a check has the camera, and until it sees the room as it is again
    /// (`fresh`: it sends readings): the check's white is not somebody moving.
    fn camera_is_busy_elsewhere(&mut self, fresh: bool, now: Instant) -> bool {
        if self.optical_scan_active() {
            self.live.camera_was_busy = Some(now);
            return true;
        }
        let Some(at) = self.live.camera_was_busy else {
            return false;
        };
        let wait = if fresh {
            super::lab::photo::settle_for(LOOK_AGAIN, self.live.camera_lag)
        } else {
            CAMERA_BACK
        };
        if now.saturating_duration_since(at) < wait {
            return true;
        }
        self.live.camera_was_busy = None;
        false
    }

    fn watch_vision(
        &mut self,
        now: Instant,
        presence: bool,
    ) -> Option<crate::editor::state::ambient_presence::PresenceReading> {
        self.flush_phone_gamepad_osc();
        let (spot, hand_paint, shadows) = self.room.needs_camera();
        let setup = &self.editor.project.camera;
        let vision_device = if hand_paint && !setup.draw_device.is_empty() {
            setup.draw_device.clone()
        } else {
            setup.device.clone()
        };
        let zones: Vec<(String, Vec<Vec2>, f64)> = setup
            .zones
            .iter()
            .filter(|z| z.is_valid())
            .map(|z| (z.id.clone(), z.points.clone(), z.sensitivity))
            .collect();
        let gesture_mapped = setup
            .map
            .mappings
            .iter()
            .any(|m| matches!(m.key, CamKey::Gesture { .. }));
        let learning = self.editor.cam_learn.is_some();
        let game_camera = self.editor.camera_plays_game();
        self.editor.game.camera_lag = self.live.camera_lag;
        let hands = hand_paint
            || gesture_mapped
            || self.canvas.hands_map
            || learning
            || game_camera
            || self.editor.rules_need_hands();
        // Zones are watched while they drive something, or while their meters are on screen.
        let meters = std::mem::take(&mut self.panels.camera_meters);
        let game_vision = (self.editor.project.game.enabled
            && self.editor.project.game.stream_vision)
            || game_camera;
        let companion_vision = self.editor.project.companion.enabled
            && self.editor.project.companion.follow_camera
                != lumap_core::companion::FollowCameraMode::Off;
        let spot = spot || game_vision || companion_vision;
        let wanted = spot
            || hands
            || shadows
            || game_vision
            || companion_vision
            || presence
            || (!zones.is_empty()
                && (!setup.map.mappings.is_empty()
                    || learning
                    || meters
                    || self.editor.rules_need_zones()));
        if !wanted || self.optical_scan_active() {
            self.stop_watching();
            return None;
        }
        let hands = hands || companion_vision;
        let Some(device) = self.camera.resolve(&vision_device) else {
            self.stop_watching();
            return None;
        };
        let Some(stream) = self.camera.ensure(&device, now) else {
            self.stop_watching();
            return None;
        };
        if self
            .vision
            .as_ref()
            .is_none_or(|v| v.camera() != device || !v.watches(&stream))
        {
            self.stop_watching();
            self.vision = Some(Vision::start(&device, stream, vision::models_dir()));
        }
        let shadow_inputs = if shadows {
            self.shadow_inputs(now)
        } else {
            Vec::new()
        };
        let lit = self.spot_inputs(now);
        let delay = self.lag_of(Some(&device)).unwrap_or_default();
        let v = self.vision.as_ref()?;
        v.set_delay(delay);
        v.want(Wants {
            spot,
            zones,
            shadows: shadow_inputs,
            hands,
            lit,
            presence,
        });
        let mut seen = v.seen();
        // A camera that repeats one picture shows no motion, which is not an empty room.
        let presence = presence && self.camera.seeing(&device);
        if seen.stale(now, delay) {
            self.let_go(&mut seen);
        } else if seen.at.is_some() {
            self.camera_events(&seen);
        }
        self.hand_cursor(&seen);
        self.stream_game_vision(&seen);
        super::live_camera::presence_reading(&seen, presence, now)
    }

    /// Updates `editor.room_light` from dark camera photos or scan black frames and syncs
    /// [`lumap_sources::SourceSet::set_room_light`] for Ambient room-light adaptation.
    pub(crate) fn sync_ambient_room_light(&mut self, _now: Instant) {
        use lumap_sources::room_light::{LightAdaptation, LightSource, RoomLightReading};
        if self.optical_scan_active() {
            return;
        }
        if self.editor.scan_pattern.is_none()
            && !self.live.camera_busy
            && (self.editor.project.blackout || self.editor.open_outputs.is_empty())
        {
            if let Some(f) = self.camera.current().and_then(|s| s.latest()) {
                if !super::lab::warm::cold(Some(&f)) {
                    self.editor.room_light = Some(RoomLightReading::from_black_frame(&f));
                }
            }
        }
        if self.editor.room_light.is_none() {
            if let Some(scan) = self.editor.scans.ready().into_iter().next() {
                let mut sum = 0u64;
                let step = (scan.black.data.len() / 256).max(1);
                let mut n = 0u64;
                for &v in scan.black.data.iter().step_by(step) {
                    sum += u64::from(v);
                    n += 1;
                }
                if n > 0 {
                    #[allow(clippy::cast_precision_loss)]
                    let luma = ((sum as f32 / n as f32) / 255.0).clamp(0.0, 1.0);
                    self.editor.room_light = Some(RoomLightReading {
                        luma,
                        source: LightSource::CameraBlack,
                    });
                }
            }
        }
        let adapt = self
            .editor
            .project
            .ambient
            .adapt_to_room_light
            .then_some(self.editor.room_light)
            .flatten()
            .map(|r| LightAdaptation::for_luma(r.luma));
        self.editor.sources.set_room_light(adapt);

        let room_colour = self.editor.scans.ready().into_iter().next().and_then(|s| {
            let ptr = std::sync::Arc::as_ptr(&s) as usize;
            if let Some((_, colour)) = self.live.room_colour_cache.filter(|(c, _)| *c == ptr) {
                return Some(colour);
            }
            let computed = RoomColour::from_rgba_slice(&s.photo.data)?;
            self.live.room_colour_cache = Some((ptr, computed));
            Some(computed)
        });
        let scene_pack = self
            .editor
            .project
            .ambient
            .style_pack
            .map(|sp| PackStyle::resolve(sp, room_colour));
        let overrides = self
            .editor
            .project
            .ambient
            .pieces
            .iter()
            .filter_map(|p| {
                p.style_pack
                    .map(|ov| (p.source.clone(), PackStyle::resolve(ov, room_colour)))
            })
            .collect();
        self.editor.sources.set_style_pack(scene_pack, overrides);
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
