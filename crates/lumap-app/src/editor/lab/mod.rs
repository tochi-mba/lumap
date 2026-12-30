//! The lab, app side: `lumap --lab` serves a local automation API (see `lumap_control::lab` and
//! docs/developers/lab.md) and this module answers it. Each frame it takes the requests that arrived and
//! either answers at once (state, actions, scan images) or keeps them waiting for something to
//! happen: a settled camera photo, a screenshot, a fresh widget tree, input to finish, a scan.

pub(crate) mod act;
#[cfg(test)]
mod act_tests;
pub(crate) mod activity;
mod ambient;
mod batch;
mod check;
mod closeup;
mod drawn;
mod editor_ops;
mod game;
pub(crate) mod glare;
pub(crate) mod guard;
mod images;
pub(crate) mod lint;
#[cfg(test)]
mod live_safety_tests;
#[cfg(test)]
mod perf_tests;
pub(crate) mod photo;
pub(crate) mod pill;
pub(crate) mod placed;
pub mod plugin;
pub(crate) mod presenter;
mod preview;
pub(crate) mod preview_clip;
pub(crate) mod progress;
pub(crate) mod proof;
mod proof_render;
mod proof_score;
#[cfg(test)]
mod proof_tests;
pub(crate) mod rig;
pub(crate) mod scheduled_preview;
pub(crate) use lumap_session::lab::warm;

use super::LumapApp;
use batch::{advance_act, drift, ActBatch};
use eframe::egui;
use lumap_control::lab::{LabRequest, Pending, Reply};
use lumap_sources::Frame;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a screenshot may take to arrive.
const SHOT_TIMEOUT: Duration = Duration::from_secs(5);
/// A projector's screenshot that has not come this long before its deadline is drawn
/// instead (2 s after it was asked for).
const SHOT_FALLBACK: Duration = Duration::from_secs(3);
/// How long the camera stays open after a lab photo, for the next one.
pub(super) const AFTER_PHOTO: Duration = Duration::from_mins(1);

/// Requests that put a picture on a projector and photograph it: a Set up tool left up would be
/// in the photo, so it comes off first.
fn takes_the_wall(request: &LabRequest) -> bool {
    matches!(
        request,
        LabRequest::Scan { .. }
            | LabRequest::Realign
            | LabRequest::Closeup { .. }
            | LabRequest::ProjectorCheck { .. }
            | LabRequest::OutlineCheck { .. }
            | LabRequest::GlareCheck { .. }
            | LabRequest::Preview { .. }
            | LabRequest::PreviewClip { .. }
            | LabRequest::Proof { .. }
    )
}

/// Something a request is waiting for.
pub(super) enum Wait {
    Camera {
        device: String,
        pending: Pending,
        until: Instant,
        need: usize,
        got: Vec<Arc<Frame>>,
        seen: u64,
        /// How long the photo settles for, counted from the camera's first picture of the
        /// room when the camera had to be started for it.
        settle: Duration,
        /// Set while a camera that had no picture of the room is waited for: until when.
        warming: Option<Instant>,
        /// The brightness of the frame before, to tell when the exposure stands still.
        level: Option<f64>,
        /// Until when the photo waits for a steady picture, once frames come.
        unsteady: Option<Instant>,
        /// The camera was already started afresh once for sending no picture.
        retried: bool,
        /// Hard timeout if no fresh post-request frame arrives (`503`).
        deadline: Instant,
    },
    Closeup {
        pending: Pending,
        run: Box<closeup::Run>,
    },
    Check {
        pending: Pending,
        run: Box<check::Run>,
    },
    PreviewClip {
        pending: Pending,
        run: Box<preview_clip::Run>,
    },
    Placed {
        pending: Pending,
        run: Box<placed::Run>,
    },
    Glare {
        pending: Pending,
        run: Box<glare::Run>,
    },
    Preview {
        pending: Pending,
        run: Box<preview::Run>,
    },
    Proof {
        pending: Pending,
        run: Box<proof::Run>,
    },
    Shot {
        pending: Pending,
        rx: Receiver<Arc<egui::ColorImage>>,
        deadline: Instant,
        /// A projector's window: drawn by the reference renderer if no screenshot comes.
        projector: Option<String>,
    },
    Tree {
        pending: Pending,
        after: u64,
    },
    Input {
        pending: Pending,
    },
    Scan {
        pending: Pending,
    },
    Beacon {
        pending: Pending,
    },
    Act {
        pending: Pending,
        rest: Vec<lumap_control::lab::Action>,
        resume: Instant,
        done: Vec<serde_json::Value>,
        announced: bool,
    },
    Busy {
        pending: Pending,
        since: Instant,
    },
    Record {
        pending: Pending,
        until: Instant,
        dir: PathBuf,
        seen: u64,
        count: u32,
    },
    Drift {
        pending: Pending,
        until: Instant,
        seen: Option<u64>,
    },
}

/// Said when input that still waited was thrown away.
const QUESTION_CAME_UP: &str =
    "A phone's question came up for the person at the editor, so the rest was not done: try again.";
/// Why a scan, a check or a pattern waits while a check has the wall.
const CHECKING: &str = "A wall check is running: wait for it to finish.";

/// In-process automation runner used both directly by the app and by the optional HTTP
/// [`lumap_control::lab::LabServer`] (`--lab`).
pub struct LabCore {
    pub(crate) core: lumap_session::lab::LabCore,
    plugin: Arc<Mutex<plugin::Shared>>,
    plugin_installed: bool,
    waits: Vec<Wait>,
    /// Queued `POST /lab/preview` requests, drained serially one at a time.
    preview_queue: VecDeque<(Pending, String, Vec<u8>, f64)>,
}

pub use lumap_session::lab::lab_dir;

impl Default for LabCore {
    fn default() -> Self {
        Self::new()
    }
}

impl LabCore {
    /// Creates an in-process lab core with no HTTP server bound.
    #[must_use]
    pub fn new() -> Self {
        Self {
            core: lumap_session::lab::LabCore::new(),
            plugin: Arc::new(Mutex::new(plugin::Shared::default())),
            plugin_installed: false,
            waits: Vec::new(),
            preview_queue: VecDeque::new(),
        }
    }

    /// Shared AccessKit/input plugin handle used by the presenter to draw root rings.
    #[must_use]
    pub fn plugin_handle(&self) -> Arc<Mutex<plugin::Shared>> {
        Arc::clone(&self.plugin)
    }

    /// Binds an HTTP [`lumap_control::lab::LabServer`] on `port` (`0` = any free port), attaches the input plugin,
    /// and writes the session file.
    pub fn attach_server(&mut self, ctx: &egui::Context, port: u16) -> Result<String, String> {
        self.attach_server_in(ctx, port, lab_dir())
    }

    /// Like [`Self::attach_server`], writing `session.json` into `dir`.
    pub(crate) fn attach_server_in(
        &mut self,
        ctx: &egui::Context,
        port: u16,
        dir: PathBuf,
    ) -> Result<String, String> {
        let waker = ctx.clone();
        let url = self
            .core
            .attach_server_in(port, dir, move || waker.request_repaint())?;
        self.ensure_plugin(ctx);
        Ok(url)
    }

    /// True when the local HTTP lab server is attached (`--lab`).
    #[must_use]
    pub fn has_server(&self) -> bool {
        self.core.has_server()
    }

    /// Installs the UI-inspection plugin onto `ctx` on first use.
    fn ensure_plugin(&mut self, ctx: &egui::Context) {
        if !self.plugin_installed {
            ctx.add_plugin(plugin::LabPlugin::new(Arc::clone(&self.plugin)));
            ctx.enable_accesskit();
            self.plugin_installed = true;
        }
    }

    /// When a person last touched the editor's window. `this_frame` is what its events say; it
    /// is the answer until the lab feeds the window events of its own among them.
    pub(crate) fn person_at(&self, this_frame: Option<Instant>) -> Option<Instant> {
        if self.plugin_installed {
            self.plugin_state(|s| s.person_at)
        } else {
            this_frame
        }
    }

    /// Submits a [`LabRequest`] directly in-process, returning the channel receiving its [`Reply`].
    pub fn submit(&mut self, request: LabRequest) -> Receiver<Reply> {
        self.core.submit(request)
    }

    #[cfg(test)]
    pub(crate) fn push_closeup_decoding_for_test(
        &mut self,
        projector: &str,
        rx: Receiver<Result<(crate::editor::scan::ScanData, serde_json::Value), String>>,
    ) -> Receiver<Reply> {
        let (pending, reply_rx) = Pending::new(LabRequest::State);
        let run =
            closeup::Run::with_decoding_for_test(projector, rx).unwrap_or_else(|e| panic!("{e}"));
        self.waits.push(Wait::Closeup {
            pending,
            run: Box::new(run),
        });
        reply_rx
    }

    /// A close-up, projector check or outline check has the wall: its pictures are on a
    /// projector, and another scan, check or pattern would spoil its photos.
    pub(crate) fn checking_the_wall(&self) -> bool {
        self.waits.iter().any(|w| {
            matches!(
                w,
                Wait::Closeup { .. }
                    | Wait::Check { .. }
                    | Wait::Placed { .. }
                    | Wait::Glare { .. }
                    | Wait::Preview { .. }
                    | Wait::Proof { .. }
            )
        })
    }

    /// True while a glare check or proof sheet is capturing against the live projected show.
    pub(crate) fn photographing_live_show(&self) -> bool {
        self.waits.iter().any(|w| {
            matches!(
                w,
                Wait::Glare { run, .. } if run.photographing_live_show()
            ) || matches!(
                w,
                Wait::Proof { run, .. } if run.photographing_live_show()
            )
        })
    }

    /// Answers new requests and finishes waiting ones; call once per frame.
    pub fn tick(&mut self, app: &mut LumapApp, ctx: &egui::Context, now: Instant) {
        // Every frame, or a dialog the lab opened would be seen too late to know it by.
        self.plugin_state(|s| guard::watch_dialogs(app, s, now));
        let has_http = self.core.server.is_some();
        if has_http {
            app.panels.lab.active = true;
        }
        if !has_http
            && self.core.inbox.is_empty()
            && self.waits.is_empty()
            && self.preview_queue.is_empty()
        {
            app.panels.lab.busy = false;
            return;
        }
        self.ensure_plugin(ctx);
        // The cameras are listed on a thread of their own. With the lab on, ask from the first
        // frame, so a script's first request finds "the first camera" already known.
        let mut cameras: Vec<(String, String)> = app
            .camera
            .devices()
            .iter()
            .map(|d| (d.name.clone(), d.id.clone()))
            .collect();
        let chosen = app.editor.project.camera.main_camera();
        if !chosen.is_empty() && !cameras.iter().any(|(name, _)| *name == chosen) {
            cameras.push((chosen.clone(), chosen));
        }
        self.core.set_cameras(&cameras);
        let pending_reqs = self.core.drain_requests();
        for pending in pending_reqs {
            self.handle(app, ctx, pending, now);
        }
        // Read before the waits are taken out to be moved on: an action list run below must
        // not put a pattern over a check's.
        let checking = self.checking_the_wall() || app.live.align.busy();
        let waits = std::mem::take(&mut self.waits);
        for w in waits {
            if let Some(w) = self.advance(app, ctx, w, now, checking) {
                self.waits.push(w);
            }
        }
        if !self.checking_the_wall() && !app.live.align.busy() && !app.scan_running() {
            while let Some((pending, projector, png, seconds)) = self.preview_queue.pop_front() {
                if app.panels.lab.paused {
                    pending.reply(Reply::Error(423, "Paused at the editor".into()));
                    continue;
                }
                match preview::Run::start(app, &projector, &png, seconds) {
                    Ok(run) => {
                        self.waits.push(Wait::Preview {
                            pending,
                            run: Box::new(run),
                        });
                        break;
                    }
                    Err(e) => pending.reply(Reply::Error(409, e)),
                }
            }
        }
        progress::sync_and_maybe_stop(&mut self.waits, app, now);
        if let Some(server) = &self.core.server {
            server.set_pace(app.panels.lab.pace);
        }
        app.panels.lab.busy = !self.waits.is_empty() || !self.preview_queue.is_empty();
        if app.panels.lab.busy {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    #[allow(clippy::too_many_lines)]
    fn handle(&mut self, app: &mut LumapApp, ctx: &egui::Context, pending: Pending, now: Instant) {
        if app.panels.lab.paused && pending.request.is_mutating() {
            let _ = activity::before_handle(app, &pending, now);
            pending.reply(Reply::Error(423, "Paused at the editor".into()));
            return;
        }
        let busy = self.plugin_state(|s| guard::holds_up(app, s, &pending.request, now));
        if busy.is_none() && takes_the_wall(&pending.request) {
            app.editor.exit_tool_stage();
        }
        if busy.is_some() {
            self.waits.push(Wait::Busy {
                pending,
                since: now,
            });
            return;
        }
        if !activity::before_handle(app, &pending, now) {
            pending.reply(Reply::Error(423, "Paused at the editor".into()));
            return;
        }
        match pending.request.clone() {
            LabRequest::State => pending.reply(Reply::Json(images::state(app))),
            LabRequest::Act(actions) => self.waits.push(Wait::Act {
                pending,
                rest: actions,
                resume: now,
                done: Vec::new(),
                announced: false,
            }),
            LabRequest::Camera {
                settle_ms,
                frames,
                camera,
            } => {
                let device = match camera.as_deref() {
                    Some(target) => match rig::resolve_slot_device(app, target) {
                        Ok(d) => d,
                        Err(e) => {
                            pending.reply(Reply::Error(409, e));
                            return;
                        }
                    },
                    None => {
                        if let Some(d) = app.camera_device() {
                            d
                        } else {
                            pending.reply(Reply::Error(409, app.no_camera()));
                            return;
                        }
                    }
                };
                if app.camera.is_frozen(&device) {
                    pending.reply(Reply::Error(
                        503,
                        "The camera is frozen: repeated identical frames.".into(),
                    ));
                    return;
                }
                let stream = app.camera.ensure(&device, now);
                let seen = stream.as_ref().map_or(0, |s| s.frames_seen());
                let picture = stream.as_ref().and_then(|s| s.latest());
                // During a show the picture moves on purpose: a still of the moment, one frame
                // taken as it comes, with no wait for it to settle.
                let live = app.editor.show_mode;
                let settle = if live {
                    Duration::ZERO
                } else {
                    settle_ms.map_or_else(
                        || photo::settle_for(photo::DEFAULT_CAMERA_SETTLE, app.live.camera_lag),
                        Duration::from_millis,
                    )
                };
                let need = if live {
                    1
                } else {
                    frames.map_or_else(
                        || photo::frames_for(photo::DEFAULT_CAMERA_FRAMES, app.live.camera_lag),
                        |f| f.max(1) as usize,
                    )
                };
                self.waits.push(Wait::Camera {
                    device,
                    pending,
                    until: now + settle,
                    need,
                    got: Vec::new(),
                    seen,
                    settle,
                    warming: warm::cold(picture.as_deref()).then(|| now + warm::LONGEST),
                    level: None,
                    unsteady: None,
                    retried: false,
                    deadline: now + settle + Duration::from_secs(15),
                });
            }
            LabRequest::CameraInfo => pending.reply(Reply::Json(images::camera_info(app))),
            LabRequest::Cameras => pending.reply(Reply::Json(images::cameras_json(app))),
            LabRequest::Rig => pending.reply(Reply::Json(images::rig_status(app, now))),
            LabRequest::CameraDrift => self.waits.push(Wait::Drift {
                pending,
                until: now + warm::LONGEST,
                seen: None,
            }),
            LabRequest::Projector { id } => {
                if !app.editor.open_outputs.contains(&id) {
                    pending.reply(Reply::Error(
                        409,
                        format!("Projector {id}'s window is not open."),
                    ));
                    return;
                }
                // A minimised editor paints no window, private media stays redacted when
                // `share_assistant_media` is off, and a shared screen's pixels never leave this
                // computer (there is no switch for them): render through the redacted pass.
                if !app.editor.share_assistant_media
                    || drawn::has_screen(&app.editor)
                    || ctx.input(|i| i.viewport().minimized == Some(true))
                {
                    drawn::answer(app, &id, pending);
                    return;
                }
                let viewport = egui::ViewportId::from_hash_of(("lumap-output", &id));
                let (tx, rx) = std::sync::mpsc::channel();
                ctx.send_viewport_cmd_to(
                    viewport,
                    egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                        let _ = tx.send(img);
                    })),
                );
                self.waits.push(Wait::Shot {
                    pending,
                    rx,
                    deadline: now + SHOT_TIMEOUT,
                    projector: Some(id),
                });
            }
            LabRequest::Ui => {
                if let Some(why) = drawn::ui_picture_withheld(&app.editor) {
                    pending.reply(Reply::Error(409, why));
                    return;
                }
                let (tx, rx) = std::sync::mpsc::channel();
                ctx.request_screenshot(move |img| {
                    let _ = tx.send(img);
                });
                self.waits.push(Wait::Shot {
                    pending,
                    rx,
                    deadline: now + SHOT_TIMEOUT,
                    projector: None,
                });
            }
            LabRequest::UiTree => {
                self.ensure_plugin(ctx);
                let after = self.plugin_state(|s| s.tree_frames);
                self.waits.push(Wait::Tree { pending, after });
            }
            LabRequest::UiInput(event) => {
                self.ensure_plugin(ctx);
                plugin::was_refused(ctx);
                match self.queue_input(&app.editor, &event) {
                    Ok(()) => self.waits.push(Wait::Input { pending }),
                    Err(e) => pending.reply(Reply::Error(404, e)),
                }
            }
            LabRequest::Record { seconds } => {
                let Some(device) = app.camera_device() else {
                    pending.reply(Reply::Error(409, app.no_camera()));
                    return;
                };
                let stamp = images::stamp();
                let dir = self.core.dir.join("recordings").join(stamp);
                if let Err(e) = std::fs::create_dir_all(&dir) {
                    pending.reply(Reply::Error(500, e.to_string()));
                    return;
                }
                let seen = app
                    .camera
                    .ensure(&device, now)
                    .map_or(0, |s| s.frames_seen());
                self.waits.push(Wait::Record {
                    pending,
                    until: now
                        + Duration::from_secs_f64(
                            seconds.clamp(0.1, lumap_control::lab::MAX_RECORD_SECONDS),
                        ),
                    dir,
                    seen,
                    count: 0,
                });
            }
            LabRequest::Scan { .. }
            | LabRequest::Realign
            | LabRequest::LocateController { .. }
            | LabRequest::Closeup { .. }
            | LabRequest::ProjectorCheck { .. }
            | LabRequest::OutlineCheck { .. }
            | LabRequest::Proof { .. }
                if self.checking_the_wall() || app.live.align.busy() =>
            {
                pending.reply(Reply::Error(409, CHECKING.into()));
            }
            LabRequest::Scan {
                projector,
                careful,
                closeups,
            } => {
                let kind = super::scan::Kind::Full;
                app.live.careful = careful;
                app.live.closer.off_next = !closeups;
                match app.start_scan(kind, projector.as_deref(), now) {
                    Ok(()) => {
                        app.live.lab_scan = true;
                        self.waits.push(Wait::Scan { pending });
                    }
                    Err(e) => pending.reply(Reply::Error(409, e)),
                }
            }
            LabRequest::Closeup {
                projector,
                area,
                levels,
                finest,
                slow,
            } => match closeup::Run::start(app, &projector, area, levels, finest, slow) {
                Ok(run) => self.waits.push(Wait::Closeup {
                    pending,
                    run: Box::new(run),
                }),
                Err(e) => pending.reply(Reply::Error(409, e)),
            },
            LabRequest::ProjectorCheck { projector } => match placed::Run::start(app, &projector) {
                Ok(run) => self.waits.push(Wait::Placed {
                    pending,
                    run: Box::new(run),
                }),
                Err(e) => pending.reply(Reply::Error(409, e)),
            },
            LabRequest::OutlineCheck {
                projector,
                outlines,
                many,
                step,
                reach,
            } => match check::Run::start(app, &projector, &outlines, many, &step, reach) {
                Ok(run) => self.waits.push(Wait::Check {
                    pending,
                    run: Box::new(run),
                }),
                Err(e) => pending.reply(Reply::Error(409, e)),
            },
            LabRequest::Realign => match app.start_scan(super::scan::Kind::Realign, None, now) {
                Ok(()) => {
                    // Nobody is at the screen to press "Scan anyway" for a re-align either.
                    app.live.lab_scan = true;
                    self.waits.push(Wait::Scan { pending });
                }
                Err(e) => pending.reply(Reply::Error(409, e)),
            },
            LabRequest::LocateController { pad } => {
                if let Some(w) = progress::start_beacon(app, ctx, pad.as_deref(), pending, now) {
                    self.waits.push(w);
                }
            }
            LabRequest::Preview {
                projector,
                png,
                seconds,
            } => {
                self.preview_queue
                    .push_back((pending, projector, png, seconds));
                ctx.request_repaint();
            }
            LabRequest::ScanImage { projector, which } => {
                pending.reply(images::scan_image(app, &projector, which));
            }
            LabRequest::ScanFeatures { projector } => {
                pending.reply(images::features(app, &projector));
            }
            LabRequest::Found { projector } => pending.reply(images::found(app, &projector)),
            LabRequest::Pins { surface } => {
                pending.reply(
                    match crate::editor::square::pins::list(&app.editor, &surface) {
                        Ok(v) => Reply::Json(v),
                        Err(e) => Reply::Error(404, e),
                    },
                );
            }
            LabRequest::Vision { name } => pending.reply(images::vision(app, &name, now)),
            LabRequest::VisionToProjector {
                projector,
                points,
                normalized,
            } => {
                pending.reply(images::vision_to_projector(
                    app, &projector, &points, normalized,
                ));
            }
            LabRequest::VisionSnap {
                projector,
                points,
                reach,
                step,
            } => {
                pending.reply(images::vision_snap(app, &projector, &points, reach, &step));
            }
            LabRequest::CompanionView { patch } => {
                pending.reply(images::companion_view(app, &patch, now));
            }
            LabRequest::CompanionZones => pending.reply(images::companion_zones(app)),
            LabRequest::CompanionEvents { since } => {
                // Whoever reads the feed is an outside AI listening to the companion.
                app.editor.mark_companion_feed_read();
                pending.reply(images::companion_events(app, since));
            }
            LabRequest::Logs { lines, level, grep } => {
                let lines = crate::logging::recent(lines as usize, level.to_log(), grep.as_deref());
                pending.reply(Reply::Json(serde_json::json!({
                    "file": crate::logging::current_file().map(|p| p.display().to_string()),
                    "lines": lines,
                })));
            }
            LabRequest::Why { run } => {
                // Reading a run back reads and parses its whole file (megabytes after a long
                // show): never on the frame thread. The thread owns the reply; should it not
                // start, the dropped request answers the client with a 500.
                let _ = std::thread::Builder::new()
                    .name("lumap-why".into())
                    .spawn(move || pending.reply(crate::logging::read::lab_reply(run.as_deref())));
            }
            LabRequest::Activity { since } => {
                pending.reply(activity::activity_reply(&app.panels.lab, since));
            }
            LabRequest::AmbientLint { surface, png } => {
                pending.reply(lint::handle_request(app, &surface, png.as_deref()));
            }
            LabRequest::LintFrame { projector, png } => {
                pending.reply(lint::handle_frame_lint(app, &projector, &png));
            }
            LabRequest::GlareCheck {
                projector,
                white_field,
            } => {
                if let Some(w) = glare::start_wait(app, pending, &projector, white_field) {
                    self.waits.push(w);
                }
            }
            LabRequest::SchedulePreview { .. } => scheduled_preview::refuse(pending),
            LabRequest::PreviewClip {
                projector,
                source,
                seconds,
                frames,
            } => match preview_clip::Run::start(app, &projector, &source, seconds, frames) {
                Ok(run) => self.waits.push(Wait::PreviewClip {
                    pending,
                    run: Box::new(run),
                }),
                Err(e) => pending.reply(Reply::Error(409, e)),
            },
            LabRequest::Proof { cues, surfaces } => {
                match proof::Run::start(app, &cues, surfaces, self.core.dir.clone(), now) {
                    Ok(run) => self.waits.push(Wait::Proof {
                        pending,
                        run: Box::new(run),
                    }),
                    Err(e) => pending.reply(Reply::Error(409, e)),
                }
            }
        }
    }

    fn plugin_state<R>(&self, f: impl FnOnce(&mut plugin::Shared) -> R) -> R {
        f(&mut self.plugin.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Turns a UI event into frames of raw input for the plugin, searching the same title-masked
    /// widget tree that `/lab/ui/tree` serves.
    fn queue_input(
        &self,
        editor: &crate::editor::Editor,
        event: &lumap_control::lab::UiEvent,
    ) -> Result<(), String> {
        use lumap_control::lab::UiEvent;
        let frames = self.plugin_state(|s| -> Result<Vec<Vec<egui::Event>>, String> {
            let tree = drawn::without_titles(editor, s.tree.clone());
            let find_w = |label: &str, nth: Option<usize>| {
                plugin::find(&tree, label, nth.unwrap_or(0))
                    .ok_or_else(|| format!("No widget labelled {label:?} on screen."))
            };
            Ok(match event {
                UiEvent::Click { label, nth } => {
                    let w = find_w(label, *nth)?;
                    match w.node_id {
                        Some(node) => plugin::accesskit_click(node),
                        None => plugin::click(w.centre()),
                    }
                }
                UiEvent::ClickAt { x, y } => plugin::click(egui::pos2(*x, *y)),
                UiEvent::Type { label, text } => {
                    let mut frames = match label {
                        Some(l) => plugin::click(
                            plugin::field(&tree, l)
                                .ok_or_else(|| {
                                    format!("No editable text field labelled {l:?} on screen.")
                                })?
                                .centre(),
                        ),
                        None => Vec::new(),
                    };
                    frames.push(vec![egui::Event::Text(text.clone())]);
                    frames
                }
                UiEvent::Key { key, modifiers } => {
                    let k = egui::Key::from_name(key)
                        .ok_or_else(|| format!("No key called {key:?}."))?;
                    plugin::key(k, plugin::modifiers(modifiers))
                }
                UiEvent::Drag { from, to } => {
                    plugin::drag(egui::pos2(from[0], from[1]), egui::pos2(to[0], to[1]))
                }
                UiEvent::Scroll { x, y, dy } => plugin::scroll(egui::pos2(*x, *y), *dy),
            })
        })?;
        self.plugin_state(|s| {
            s.queue.extend(frames);
            s.dropped = false;
        });
        Ok(())
    }

    /// Moves a waiting request on; gives it back while it still waits.
    #[allow(clippy::too_many_lines)]
    fn advance(
        &mut self,
        app: &mut LumapApp,
        ctx: &egui::Context,
        wait: Wait,
        now: Instant,
        checking: bool,
    ) -> Option<Wait> {
        match wait {
            Wait::Act {
                pending,
                rest,
                resume,
                done,
                announced,
            } => advance_act(
                app,
                ctx,
                &self.plugin,
                ActBatch {
                    pending,
                    rest,
                    resume,
                    done,
                    announced,
                },
                now,
                checking,
            ),
            Wait::Busy { pending, since } => {
                let busy = self.plugin_state(|s| guard::holds_up(app, s, &pending.request, now));
                if let Some(why) = busy {
                    if now.saturating_duration_since(since) >= self.core.busy_timeout {
                        pending.reply(Reply::Error(
                            409,
                            format!("The person at the editor is {why}: try again."),
                        ));
                        None
                    } else {
                        Some(Wait::Busy { pending, since })
                    }
                } else {
                    self.core.inbox.push(pending);
                    None
                }
            }
            Wait::Drift {
                pending,
                until,
                seen,
            } => drift(app, pending, until, seen, now),
            wait @ Wait::Camera { .. } => progress::step_camera(app, wait, now),
            Wait::Shot {
                pending,
                rx,
                deadline,
                projector,
            } => match rx.try_recv() {
                Ok(img) => {
                    // A screen shared or a picker opened while the screenshot was on its way.
                    let redact =
                        !app.editor.share_assistant_media || drawn::has_screen(&app.editor);
                    if let Some(id) = projector.as_ref().filter(|_| redact) {
                        drawn::answer(app, id, pending);
                    } else if let Some(why) = projector
                        .is_none()
                        .then(|| drawn::ui_picture_withheld(&app.editor))
                        .flatten()
                    {
                        pending.reply(Reply::Error(409, why));
                    } else {
                        pending.reply(images::color_image_png(&img));
                    }
                    None
                }
                Err(_)
                    if now > deadline
                        || (projector.is_some() && now + SHOT_FALLBACK > deadline) =>
                {
                    match projector {
                        // The window did not paint (minimised, hidden): draw its picture.
                        Some(id) => drawn::answer(app, &id, pending),
                        None => {
                            pending.reply(Reply::Error(504, "The screenshot never came.".into()));
                        }
                    }
                    None
                }
                Err(_) => Some(Wait::Shot {
                    pending,
                    rx,
                    deadline,
                    projector,
                }),
            },
            Wait::Tree { pending, after } => {
                let (frames, tree) = self.plugin_state(|s| (s.tree_frames, s.tree.clone()));
                if frames <= after + 1 {
                    ctx.request_repaint();
                    return Some(Wait::Tree { pending, after });
                }
                let tree = drawn::without_titles(&app.editor, tree);
                pending.reply(Reply::Json(serde_json::json!({ "widgets": tree })));
                None
            }
            Wait::Input { pending } => {
                let (done, dropped) = self.plugin_state(|s| {
                    let known = s.dropped || s.settled_frames > 0;
                    (s.queue.is_empty() && known, s.dropped)
                });
                if done {
                    pending.reply(if dropped {
                        Reply::Error(409, QUESTION_CAME_UP.into())
                    } else if plugin::was_refused(ctx) {
                        Reply::Error(403, plugin::ONLY_A_PERSON.into())
                    } else {
                        Reply::Json(serde_json::json!({ "ok": true }))
                    });
                    None
                } else {
                    ctx.request_repaint();
                    Some(Wait::Input { pending })
                }
            }
            Wait::Glare { pending, run } => glare::advance_wait(app, ctx, pending, run, now),
            Wait::Proof { pending, mut run } => match run.tick(app, now) {
                None => {
                    ctx.request_repaint();
                    Some(Wait::Proof { pending, run })
                }
                Some(Ok(json)) => {
                    pending.reply(Reply::Json(json));
                    None
                }
                Some(Err(e)) => {
                    pending.reply(Reply::Error(500, e));
                    None
                }
            },
            other @ (Wait::Closeup { .. }
            | Wait::Placed { .. }
            | Wait::Preview { .. }
            | Wait::PreviewClip { .. }
            | Wait::Check { .. }
            | Wait::Scan { .. }) => progress::advance_run_wait(app, ctx, other, now),
            Wait::Beacon { pending } => progress::advance_beacon(app, ctx, pending),
            Wait::Record {
                pending,
                until,
                dir,
                seen,
                count,
            } => progress::step_record(app, pending, until, dir, seen, count, now),
        }
    }
}
