//! The camera features, frame by frame: scans start, run and land in the show; the vision
//! worker runs only while something wants it; zones and gestures drive parameters through
//! Camera learn; hands move a cursor on the wall, paint and grab corners; the lab is answered.

use super::scan::{self, Kind, Phase, ScanSession};
use super::vision::{ShadowInput, Vision};
use super::{panels, LumapApp};
use eframe::egui;
use lumap_core::cammap::{CamEvent, Presses};
use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
use lumap_core::style_pack::{PackStyle, RoomColour};
use lumap_core::words::count;
use lumap_sources::live_input::awake::{Awake, Keeper};
use lumap_sources::live_input::camera::actioncam;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[path = "borrow_ring.rs"]
mod borrow_ring;
#[path = "lent_cameras.rs"]
mod lent_cameras;

/// What a use of the camera hears while it is held off.
pub const BUSY: &str = lumap_core::camera_recording_truth::LAB_BUSY_USER_MSG;

/// Sanitizes any raw camera error into plain English with zero JSON braces or protocol keys.
#[must_use]
pub fn user_camera_error(raw: &str) -> String {
    lumap_core::camera_recording_truth::sanitize_camera_error_for_user(raw)
}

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
    /// Tracks which camera zones or signs currently hold Blackout on (never a person's press).
    pub(super) blackout_holders: lumap_core::cam_blackout::BlackoutHolders,
    /// Last camera readings, for Camera learn edges.
    pub(super) previous: Vec<CamEvent>,
    /// Which zones and gestures are pressed, told once a visit.
    pub(super) presses: Presses,
    /// Shadow inputs per projector and camera, and when they were made.
    pub(super) shadows: HashMap<String, (Instant, ShadowInput)>,
    /// What each projector somebody paints on with a light shows, and when that was worked out.
    pub(super) lit: HashMap<String, (Instant, ShadowInput)>,
    /// What the hands the cameras see are doing.
    pub(super) hands: super::live_hands::HandsAtWork,
    /// Multi-camera hand and person fusion across proven cameras.
    pub(super) fusion: lumap_session::eyes::RoomFusion,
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
    awake: Keeper<Awake>,
    /// The show was live last frame: recording every live show starts and stops on the change.
    pub was_live: bool,
    /// When the recording key was last pressed in show mode (it stops on the second press).
    pub record_armed: Option<Instant>,
    /// The show whose recording waits for the one before it to be finished, and who asked.
    pub record_next: Option<(String, super::record::By)>,
    /// Since when that show has waited, and for what, when it is recorded by itself.
    pub(crate) record_waits: Option<super::record::Waits>,
    /// The Test shot, and what the film holds of its camera.
    pub(crate) film: super::record::Film,
    /// Since when closing lumap has waited for a recording's file.
    pub closing: Option<Instant>,
    /// Since when closing lumap has waited for queued disk writes to finish.
    pub closing_writer: Option<Instant>,
    /// How far closing lumap during a live show has got.
    pub close_of_show: CloseOfShow,
    /// Side cameras dimming projectors where somebody stands in the beam.
    pub(super) beams: super::beams::Beams,
    /// The check of what the cameras see.
    pub(super) sight: super::sees::Sight,
    /// Watches the hands at a desk that has a camera of its own.
    pub(super) desk: Option<Vision>,
    /// Watches the room through a camera that is there for the people in it.
    pub(super) people: Option<Vision>,
    /// Which cameras were lent (all of them, or these) when settings a crash left on a camera
    /// were last put back; `None` until that was done.
    pub(super) camera_put_back: Option<(bool, std::collections::BTreeSet<String>)>,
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
    /// A lamp of the reveal starts to flare: the light bars are told without delay.
    pub(crate) reveal_urgent: bool,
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
    /// The test of the walkaround spot the camera stands in.
    pub(crate) spot_test: Option<super::spot_test::SpotTest>,
    /// Multi-show playlist coordinator state.
    pub(crate) playlist: super::playlist::PlaylistState,
    /// Latest camera glare / stray-light reports keyed by projector id.
    pub(crate) glare_reports: HashMap<String, lumap_vision::glare::GlareReport>,
    /// Latest proof sheet summary and rendered image.
    pub(crate) last_proof: Option<super::lab::proof::ProofSummary>,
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
    /// *Put it back*: asked for, under way, and the last repair (`put_back.rs`).
    pub(crate) put_back: super::put_back::PutBack,
    /// True once the projector's window was opened for Borrow a Colour's ring that is up.
    pub(crate) borrow_window: bool,
    /// Dockable Claude assistant sidecar bridge state.
    pub(crate) assistant: super::assistant::AssistantState,
    /// Writes what the Co-Pilot spent today to the settings file, off the frame.
    pub(crate) spend_keep: super::spend_keep::SpendKeep,
    /// Non-blocking microphone wake-word & STT bridge for AI Companion.
    pub(crate) companion_mic: super::state::companion_mic::CompanionMicHub,
    /// Non-blocking retro game sound-effect synthesizer/player for Room Breaker.
    pub(crate) game_sfx: super::game_sfx::GameSfxPlayer,
    /// Cached perceptual wall colour `(scan_ptr, RoomColour)` for `sync_ambient_room_light`.
    pub(crate) room_colour_cache: Option<(usize, RoomColour)>,
    /// Last show identity `(machine_id, show_key, show_dir)` pushed to `widget::files`.
    widget_files_ctx: Option<(String, String, String)>,
    /// Last `live_show_running` flag pushed to `widget::files`.
    widget_files_live: bool,
    /// True once the published companion view was withdrawn for the current `camera_busy` span.
    camera_off_withdrew: bool,
}

/// Every UI panel that can show a live camera picture, used to keep camera-off clearing aligned.
#[allow(dead_code)]
pub(crate) const CAMERA_PICTURE_PANELS: &[&str] = &[
    "camera-card",
    "companion-view",
    "scan-sheet",
    "borrow-colour",
];

fn local_machine_id() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "this-computer".to_owned())
}

impl LumapApp {
    /// Keeps `lumap_sources::widget::files`'s per-computer consent context synchronized with the
    /// currently open show file and live Show Mode state.
    pub(crate) fn sync_widget_files_context(&mut self) {
        let Some(path) = self.editor.path.as_deref() else {
            if self.live.widget_files_ctx.take().is_some() {
                self.live.widget_files_live = false;
                lumap_sources::widget::files::clear_show_context();
            }
            return;
        };
        let next = (
            local_machine_id(),
            path.to_string_lossy().into_owned(),
            self.editor.base_dir().to_string_lossy().into_owned(),
        );
        let live = self.editor.show_mode;
        if self.live.widget_files_ctx.as_ref() != Some(&next) {
            lumap_sources::widget::files::set_show_context(&next.0, &next.1, &next.2, live);
            self.live.widget_files_ctx = Some(next);
            self.live.widget_files_live = live;
        } else if self.live.widget_files_live != live {
            lumap_sources::widget::files::set_live_show(live);
            self.live.widget_files_live = live;
        }
    }

    /// Holds the displays on while a projector window is open or the show is live, and lets go
    /// when neither is. A show runs for hours with nobody at the keyboard; without this the
    /// system turns the projectors off, and locks, after its idle minutes.
    pub(crate) fn keep_awake(&mut self) {
        self.sync_widget_files_context();
        let projecting = self.editor.show_mode || !self.editor.open_outputs.is_empty();
        if self.live.keep_awake && projecting {
            self.live.awake.keep_displays();
        } else {
            self.live.awake.let_go();
        }
    }

    /// True while the displays are held on.
    pub(crate) fn displays_held(&self) -> bool {
        self.live.awake.holding()
    }

    /// A scan, drift check or re-align is under way. One that has finished but whose sheet is
    /// still open is not: the wall is free again.
    pub(crate) fn scan_running(&self) -> bool {
        self.scan
            .as_ref()
            .is_some_and(|s| !s.finished() || s.reviewing())
            || self.live.closer.busy()
    }

    /// Why the scan on the sheet may be neither replaced nor put away by anything but its own
    /// buttons: it waits for the person's answer, or is being compared to ask for one.
    pub(crate) fn review_open(&self) -> Option<&'static str> {
        let scan = self.scan.as_ref()?;
        scan.reviewing().then_some(if scan.comparing() {
            "The last scan is still being compared with the one before. Wait a moment, then \
             answer it, or press Keep the old scan."
        } else {
            "The last scan waits for an answer in Review surface positions. Answer it, or press \
             Keep the old scan there, then scan again."
        })
    }

    /// Whether a finished scan waits for its review while a show runs. Nothing puts it away then:
    /// a key or button meant for the show must not lose it.
    pub(crate) fn review_waits(&self) -> bool {
        self.editor.show_mode && self.review_open().is_some()
    }

    /// Stops a running scan.
    pub(crate) fn cancel_scan(&mut self) {
        // The lab may still stop a scan of its own.
        if self.review_waits() && !self.live.lab_scan {
            return;
        }
        if let Some(s) = &mut self.scan {
            s.cancel(&mut self.editor);
        }
    }

    /// Closes the scan sheet and forgets the finished session.
    pub(crate) fn close_scan(&mut self) {
        if self.review_waits() {
            self.editor.status = panels::scan::places::SHOW_ON.into();
            return;
        }
        if self.scan.as_ref().is_some_and(ScanSession::reviewing) {
            self.editor.status =
                "The new scan was put away. Your show keeps its old scan and every surface.".into();
        }
        if self.scan.as_ref().is_none_or(ScanSession::finished) {
            self.scan = None;
        }
        self.panels.scan_sheet = false;
    }

    /// Why no scan may start now, whatever else is going on: a live show, or a Blackout (a
    /// scan lights the wall the top bar says is dark).
    fn scan_refused(&self) -> Option<&'static str> {
        if self.editor.show_mode {
            Some("Leave show mode to scan.")
        } else if self.editor.project.blackout {
            Some("The wall is blacked out: end the blackout to scan.")
        } else {
            None
        }
    }

    /// What else is lighting the wall for the camera, so a scan has to wait for it.
    fn wall_in_use(&self) -> Option<&'static str> {
        if self.live.put_back.busy() {
            Some(super::put_back::PUT_BACK_BUSY)
        } else if self.live.align.busy() {
            Some("An alignment check is running: wait for it, or stop it.")
        } else if self.live.closer.busy() {
            Some("Close-up checks are running: wait for them, or skip them.")
        } else {
            None
        }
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
        if let Some(why) = self.review_open() {
            self.panels.scan_sheet = true;
            return Err(why.into());
        }
        self.stop_sight();
        if let Some(why) = self.scan_refused().or_else(|| self.wall_in_use()) {
            return Err(why.into());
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
        let (ids, skipped) = super::displays::scan_targets(
            &mut self.editor,
            &self.monitors,
            self.editor_monitor.as_deref(),
            kind == Kind::Full,
            projector,
        )?;
        self.live.skipped = skipped;
        // A Set up tool and a reveal still playing give their projectors back first: the scan
        // remembers which windows were open, to put them back the same way. Any active
        // controller beacon also stops and the lightbar turns off before the first stripe hits
        // the wall.
        self.free_the_wall();
        self.live.beacon = None;
        self.editor.game.beacon_view = None;
        self.live.reveal_after_beacon = false;
        self.extinguish_controller_lightbar();
        let root = self.editor.scan_root();
        self.panels.scan_ui = panels::scan::ScanUi::default();
        self.scan = Some(
            ScanSession::start(kind, &self.editor, &ids, &device, root, now)
                .carefully(careful)
                .keeping_photos(self.settings.keep_scan_photos && self.panels.tapes.keep)
                .behind(self.editor.seen_delay(&device))
                .set_the_camera(self.own_camera_settings()),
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
        if self.editor.show_mode
            || self.editor.project.blackout
            || self.editor.reveal.as_ref().is_some_and(over)
        {
            self.editor.stop_reveal();
        }
        let mut landed = false;
        let rereading = self.scan.as_ref().is_some_and(ScanSession::rereading);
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
        if session.review_places(&self.editor) {
            if session.comparing() || !self.live.lab_scan {
                // Nothing goes in before it is answered, so the question is on screen.
                self.panels.scan_sheet = true;
                return;
            }
            // Nobody is at the screen to answer: the surfaces stay, and the result names them.
            session.take_unanswered();
        }
        self.live.settled = true;
        if let Some((id, map)) = session.finish_spot(&self.editor) {
            let wk = &mut self.panels.walkaround;
            self.panels.scan_sheet = false;
            self.live.pending_controller_scan = false;
            let spot_name = id.replace('-', " ");
            if wk
                .pending_scan
                .as_ref()
                .is_some_and(|(want, _)| want == &id)
            {
                let ok = map.is_some_and(|m| wk.give_map(&id, m.corr, m.white, m.black));
                if ok {
                    wk.pending_scan = None;
                    wk.status = format!("{spot_name} has its own map of the wall now.");
                    panels::scan::walkaround_ui::save_spots(&self.editor, wk);
                } else {
                    wk.status = format!("The scan from {spot_name} was stopped.");
                    wk.pending_scan = Some((id, 0));
                }
                self.editor.status.clone_from(&wk.status);
            }
            return;
        }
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
                    // Nothing went in: why, and what to do about it.
                    Kind::Full | Kind::Realign
                        if adopted == 0 && !session.problems().is_empty() =>
                    {
                        session.problems().join(" ")
                    }
                    Kind::Full if session.rereading() => format!(
                        "Read {} again from its photos. {}",
                        session.projectors().next().unwrap_or_default(),
                        session.told()
                    )
                    .trim_end()
                    .to_string(),
                    Kind::Full => format!(
                        "Scanned {projectors}. {told}",
                        projectors = count(adopted, "projector"),
                        told = session.told()
                    )
                    .trim_end()
                    .to_string(),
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
                    "surfaces": session.told(),
                    "problems": session.problems(),
                    "skipped": self.live.skipped,
                    "lag_ms": session.lag().map(|l| l.as_millis()),
                    "careful": session.carefully_scanned(),
                    "warnings": self.live.warnings,
                    "notes": session.notes(),
                    "camera": session.camera_told(),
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
        self.panels.tapes.forget();
        if rereading {
            // Nothing was on the wall, so nothing goes on it now: no close-ups and no reveal.
            return;
        }
        if landed {
            self.reset_placed_check();
            self.live.placed_checked_for_show = true;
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
            self.editor.exit_tool_stage();
            self.live.reveal_after_beacon = true;
            let lamps = self.editor.lamps_to_locate();
            self.live.beacon = Some(scan::beacon::BeaconScan::start(lamps, now));
        } else if !self.editor.show_mode {
            self.start_reveal(now);
        }
    }

    /// Takes off what may be left on the wall, a Set up tool or a reveal still playing, so that
    /// something else can have it.
    fn free_the_wall(&mut self) {
        self.editor.exit_tool_stage();
        self.editor.stop_reveal();
    }

    /// The scan sheet, while it is up.
    pub(crate) fn scan_sheet(&mut self, ctx: &egui::Context, actions: &mut panels::Actions) {
        let closer = self.live.closer.progress();
        if self.panels.scan_sheet {
            if let Some(session) = self.scan.as_mut() {
                if session.reviewing() {
                    panels::scan::review_places(ctx, session, &self.editor);
                    return;
                }
            }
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
        if !self.editor.show_mode {
            if self.live.moved_alert.is_some() {
                self.live.align.mark_stale_after_bump();
            }
            scan::align::sheet::sheet(ctx, &mut self.live.align, actions);
        }
        panels::steps::sees::window(ctx, &self.panels, actions);
    }

    /// Before anything looks through a camera: its pictures come out upright, with the exposure
    /// that was chosen.
    fn set_up_cameras(&mut self) {
        let setup = &self.editor.project.camera;
        // The extra cameras first: the main one's own turn wins when a slot is the same camera.
        let extra = |s: &&CameraSlot| s.role != CameraRole::Main;
        for slot in setup.views.iter().filter(extra) {
            lumap_sources::live_input::camera::set_view(&slot.hub_key(), slot.view);
        }
        self.camera.show_view(&setup.device, setup.view);
        for slot in &setup.views {
            if let CameraKind::ActionCam { exposure, .. } = slot.kind {
                actioncam::want_exposure(&slot.hub_key(), exposure);
            }
        }
    }

    /// The camera features' part of a frame: the lab, scans, the vision worker, live room
    /// content, and the camera picture panels asked for.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn tick_camera(&mut self, ctx: &egui::Context, now: Instant) {
        self.sync_widget_files_context();
        // Before anything opens a camera: one lent to another app stays closed.
        self.lend_and_put_back();
        if panels::steps::camera_slots::take_companion_turn_camera_on(ctx) {
            self.live.camera_busy = false;
            self.panels.camera_busy = false;
            let _ = self
                .settings
                .turn_camera_on(lumap_core::camera_off_restart::CameraSwitchActor::OwnerAtEditor);
            self.settings.save();
            self.lend_cameras();
        }
        panels::steps::camera_slots::set_companion_camera_off(ctx, self.live.camera_busy);
        if self.live.camera_busy {
            // Turned off in lumap: no picture of the room stays on screen or in memory.
            panels::steps::camera_slots::forget_pictures(
                &mut self.panels,
                ctx,
                &self.editor.project.camera.views,
            );
            // End any active camera-view ask window so turning cameras back on stays quiet.
            self.editor.end_companion_camera_view();
            let live_cam = self.editor.project.companion.vision.mode
                == lumap_core::companion::CompanionViewMode::LiveCamera;
            if live_cam || !self.live.camera_off_withdrew {
                self.editor.withdraw_companion_view();
                self.live.camera_off_withdrew = true;
            }
        } else {
            self.live.camera_off_withdrew = false;
        }
        if let Some(keep) = panels::camera_pill::take_keep_photos(ctx) {
            self.settings.keep_scan_photos = keep;
            self.settings.save();
        }
        if panels::camera_pill::take_delete_photos(ctx) {
            let mut removed = 0usize;
            for s in self.editor.scans.ready() {
                let p = s.folder.join("camera.png");
                if p.exists() && std::fs::remove_file(&p).is_ok() {
                    removed += 1;
                }
                self.editor.scans.clear_camera_preview(&s.folder);
            }
            self.editor.status = format!("Deleted {} of your room.", count(removed, "kept photo"));
        }
        if let Some(path) = panels::camera_pill::take_show_photo(ctx) {
            lumap_sources::live_input::os::open_in_file_manager(path.parent().unwrap_or(&path));
        }
        if panels::camera_pill::take_handover_rescan(ctx) && !self.editor.show_mode {
            let _ = self.start_scan(Kind::Full, None, now);
        }
        if panels::camera_pill::take_handover_put_back(ctx) {
            self.editor.stage.put_back_asked = true;
        }
        let kept_photos: Vec<std::path::PathBuf> = self
            .editor
            .scans
            .ready()
            .into_iter()
            .map(|s| s.folder.join("camera.png"))
            .filter(|p| p.exists())
            .collect();
        panels::camera_pill::set_scan_photos(ctx, kept_photos, self.settings.keep_scan_photos);
        self.set_up_cameras();
        self.tick_lab(ctx, now);
        self.tick_scan(now);
        self.tick_reveal(now);
        self.tick_sight(now);
        self.tick_closer(now);
        self.tick_align(now);
        self.tick_placed_check(now);
        self.tick_follow(now);
        self.tick_put_back(now);
        let cam_dev = self.camera_device();
        self.tick_borrow(ctx, cam_dev.as_deref(), now);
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
        panels::camera_pill::set_handover(ctx, self.live.moved.handover_pill());
        if let Some(device) = cam_dev.as_deref().filter(|_| {
            !self.editor.show_mode && !self.live.camera_busy && !self.optical_scan_active()
        }) {
            let scans = &mut self.editor.scans;
            scans.watch_camera(&self.camera, device, now);
        }
        self.followed_camera();
        self.tick_vision(now);
        if let Some(v) = &self.vision {
            let views = &self.editor.project.camera.views;
            let mode = views
                .iter()
                .find(|s| s.hub_key() == v.camera())
                .map_or(lumap_core::project::NightVisionMode::Auto, |s| {
                    s.night_vision
                });
            v.set_night_vision_mode(mode);
        }
        self.tick_beams(now);
        self.room.set_sim_pointer(self.wall_sim.sim_pointer.clone());
        let shared = self.vision.as_ref().map(Vision::shared);
        self.room
            .set_desk(self.live.desk.as_ref().map(Vision::shared));
        self.room.sync(&mut self.editor, shared.as_ref());
        // A Tesla arc that struck a lamp taps that one.
        let strikes = lumap_session::room::light_fx::take_strikes();
        self.editor
            .feel_strikes(strikes, lumap_session::room::light_fx::ARC_TAP);
        // A crowd of points that landed round a lamp thuds in it.
        let landings = lumap_session::room::light_fx::take_landings();
        self.editor
            .feel_strikes(landings, lumap_session::room::light_fx::LANDING_THUD);
        self.panels.seen = self.vision.as_ref().map(Vision::seen);
        self.panels.desk_seen = self.live.desk.as_ref().map(Vision::seen);
        self.tell_of_the_hand(now);
        let now_secs = self.editor.sources.time();
        let comp_seen = self.panels.seen.as_ref().or(self.panels.desk_seen.as_ref());
        let comp_seen = comp_seen.map(|seen| self.for_the_show(seen));
        let was_dimmed = self.editor.companion.face_dimmed;
        self.editor
            .tick_companion(now, now_secs, comp_seen.as_deref());
        if self.editor.companion.face_dimmed != was_dimmed {
            self.editor.invalidate_frame_scenes();
        }
        let pause_view = self.editor.power.pause_previews && !self.editor.show_mode;
        if !pause_view
            && !self.optical_scan_active()
            && crate::editor::state::companion_view::should_publish_companion_view(
                &self.editor,
                now,
            )
        {
            let cam_frame = (!self.live.camera_busy
                && self.editor.project.companion.vision.mode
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
            let cam_mode = self.editor.project.companion.vision.mode
                == lumap_core::companion::CompanionViewMode::LiveCamera;
            if cam_mode && cam_frame.is_none() {
                self.editor.withdraw_companion_view();
            } else {
                crate::editor::state::companion_view::maybe_publish_companion_view(
                    &mut self.editor,
                    cam_frame.as_ref(),
                    now,
                );
            }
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
        self.name_camera_users(now);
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

    /// True while a scan or a check has the camera, and until it sees the room as it is again
    /// (`fresh`: it sends readings): the check's white is not somebody moving.
    pub(super) fn camera_is_busy_elsewhere(&mut self, fresh: bool, now: Instant) -> bool {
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

    /// Updates `editor.room_light` from dark main wall-camera photos or scan black frames.
    pub(crate) fn sync_ambient_room_light(&mut self, _now: Instant) {
        use lumap_sources::room_light::{LightAdaptation, LightSource, RoomLightReading};
        if self.optical_scan_active() {
            return;
        }
        let dark = self.editor.project.blackout || self.editor.open_outputs.is_empty();
        if self.editor.scan_pattern.is_none() && !self.live.camera_busy && dark {
            let wall_cam = self.camera_device().filter(|d| {
                self.editor.project.camera.looks_at(d) == lumap_core::project::LooksAt::Wall
                    && self.editor.sees_wall(d) != lumap_session::sighting::Sees::No
            });
            if let Some(f) = wall_cam
                .and_then(|d| self.camera.stream(&d))
                .and_then(|s| s.latest())
                .filter(|f| !super::lab::warm::cold(Some(f)))
            {
                self.editor.room_light = Some(RoomLightReading::from_black_frame(&f));
            }
        }
        if self.editor.room_light.is_none() {
            if let Some(scan) = self.editor.scans.ready().into_iter().next() {
                let (mut sum, mut n) = (0u64, 0u64);
                let step = (scan.black.data.len() / 256).max(1);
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
