//! The lab, app side. [`LabCore`] answers lab requests (see `lumap_control::lab` and
//! docs/lab.md) and is always there: each frame it takes the requests that arrived and either
//! answers at once (state, actions, scan images) or keeps them waiting for something to happen:
//! a settled camera photo, a screenshot, a fresh widget tree, input to finish, a scan.
//!
//! Requests come from two feeders. `lumap --lab` starts [`LabRuntime`]: the local HTTP server,
//! its `session.json` and the input plugin that reads and drives the editor's widgets. A
//! [`LabInbox`] submits requests in-process (the assistant does), through the same router, so
//! its replies are the same bytes the HTTP server sends.

mod act;
#[cfg(test)]
mod act_tests;
mod ambient;
mod check;
mod closeup;
mod drawn;
mod images;
mod photo;
mod placed;
pub mod plugin;
mod policy;
mod rig;
mod vision;
mod warm;
#[cfg(test)]
mod core_tests;

use super::LumapApp;
use eframe::egui;
use lumap_control::lab::{Dispatch, LabRequest, LabServer, Pending, Reply};
use lumap_sources::Frame;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a screenshot may take to arrive.
const SHOT_TIMEOUT: Duration = Duration::from_secs(5);
/// A projector's screenshot that has not come this long before its deadline is drawn
/// instead (2 s after it was asked for).
const SHOT_FALLBACK: Duration = Duration::from_secs(3);
/// How long the camera stays open after a lab photo, for the next one.
const AFTER_PHOTO: Duration = Duration::from_secs(60);

/// Something a request is waiting for.
enum Wait {
    Camera {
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
    },
    Closeup {
        pending: Pending,
        run: Box<closeup::Run>,
    },
    Check {
        pending: Pending,
        run: Box<check::Run>,
    },
    Placed {
        pending: Pending,
        run: Box<placed::Run>,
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
    Act {
        pending: Pending,
        rest: Vec<lumap_control::lab::Action>,
        resume: Instant,
        done: Vec<serde_json::Value>,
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

/// Why a scan, a check or a pattern waits while a check has the wall.
const CHECKING: &str = "A wall check is running: wait for it to finish.";

/// Why the widget routes answer nothing without `--lab`.
const NO_PLUGIN: &str =
    "The editor's widgets are read and driven only under `lumap --lab` (its input plugin).";

/// What lab requests are answered with, whoever sent them: the waiting requests, the wall
/// guard and the live policy. Always on the app, with or without `--lab`.
pub struct LabCore {
    waits: Vec<Wait>,
    dir: PathBuf,
    /// The cameras whose names lab answers hide, as last told to the server.
    cameras: Vec<(String, String)>,
    /// The input plugin, under `--lab` only.
    plugin: Option<Arc<Mutex<plugin::Shared>>>,
    /// Requests submitted in-process.
    queue: Receiver<Pending>,
    inbox: LabInbox,
}

impl Default for LabCore {
    fn default() -> Self {
        let (tx, queue) = channel();
        Self {
            waits: Vec::new(),
            dir: lab_dir(),
            cameras: Vec::new(),
            plugin: None,
            queue,
            inbox: LabInbox {
                tx,
                shared: Arc::default(),
            },
        }
    }
}

/// What an inbox shares with its core.
#[derive(Default)]
struct InboxShared {
    /// Repaints the editor when a request arrives, once the core has seen a frame.
    waker: Option<egui::Context>,
    /// When the core last took requests, for `GET /lab/ping`.
    drained: Option<Instant>,
}

/// Submits lab requests in-process, from any thread. Clone it freely.
#[derive(Clone)]
pub struct LabInbox {
    tx: Sender<Pending>,
    shared: Arc<Mutex<InboxShared>>,
}

impl LabInbox {
    /// Asks the lab, as `METHOD path` with a JSON (or empty) body would over HTTP, and returns
    /// where the reply arrives: at once for a refused request or `GET /lab/ping`, else once the
    /// editor has answered it, in this frame or a later one. [`Reply::to_wire`] gives the very
    /// bytes `lumap --lab` would send, a PNG's included. The receiver is closed without a
    /// reply when the app drops the request.
    pub fn submit(&self, method: &str, path: &str, body: &[u8]) -> Receiver<Reply> {
        let shared = || self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        match lumap_control::lab::dispatch(method, path, body) {
            Err((status, message)) => Pending::answered(Reply::Error(status, message)),
            Ok(Dispatch::Ping) => {
                Pending::answered(Reply::Json(lumap_control::lab::ping(shared().drained)))
            }
            Ok(Dispatch::App(request)) => {
                let (pending, answer) = Pending::new(request);
                let _ = self.tx.send(pending);
                if let Some(ctx) = &shared().waker {
                    ctx.request_repaint();
                }
                answer
            }
        }
    }
}

/// The `--lab` feeder: the HTTP server and its session file.
pub struct LabRuntime {
    server: LabServer,
}

/// The lab's folder: `%LOCALAPPDATA%\lumap\lab` (or the platform's data folder).
pub fn lab_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("lumap")
        .join("lab")
}

impl LabRuntime {
    /// Starts the server on `port` (0 = any free port), registers the input plugin with `core`
    /// and writes the session file a client reads.
    pub fn start(ctx: &egui::Context, port: u16, core: &mut LabCore) -> Result<Self, String> {
        let server = LabServer::bind(port)?;
        // An idle editor runs no frames; without this a request would wait out its timeout.
        let waker = ctx.clone();
        server.set_waker(move || waker.request_repaint());
        let dir = lab_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let session = server.write_session(&dir).map_err(|e| e.to_string())?;
        // The token stays in the session file; logs get shared in bug reports.
        log::info!(
            "lab: http://{} (token in {})",
            server.addr(),
            session.display()
        );
        let plugin = Arc::new(Mutex::new(plugin::Shared::default()));
        ctx.add_plugin(plugin::LabPlugin::new(Arc::clone(&plugin)));
        ctx.enable_accesskit();
        core.plugin = Some(plugin);
        core.dir = dir;
        Ok(Self { server })
    }

    /// Where the lab listens.
    pub fn url(&self) -> String {
        format!("http://{}", self.server.addr())
    }

    /// The requests that came over HTTP since the last frame.
    pub fn drain(&self) -> Vec<Pending> {
        self.server.drain()
    }
}

impl LabCore {
    /// Where requests can be submitted in-process.
    pub fn inbox(&self) -> LabInbox {
        self.inbox.clone()
    }

    /// A close-up, projector check or outline check has the wall: its pictures are on a
    /// projector, and another scan, check or pattern would spoil its photos.
    fn checking_the_wall(&self) -> bool {
        self.waits.iter().any(|w| {
            matches!(
                w,
                Wait::Closeup { .. } | Wait::Check { .. } | Wait::Placed { .. }
            )
        })
    }

    /// Answers new requests (`fed` from the HTTP server, and the in-process ones) and finishes
    /// waiting ones; call once per frame.
    pub fn tick(
        &mut self,
        app: &mut LumapApp,
        ctx: &egui::Context,
        now: Instant,
        fed: Vec<Pending>,
    ) {
        {
            let mut shared = self.inbox.shared.lock().unwrap_or_else(PoisonError::into_inner);
            shared.drained = Some(Instant::now());
            if shared.waker.is_none() {
                shared.waker = Some(ctx.clone());
            }
        }
        // The cameras are listed on a thread of their own. With the lab on, ask from the first
        // frame, so a script's first request finds "the first camera" already known.
        let mut cameras: Vec<(String, String)> = app
            .camera
            .devices()
            .iter()
            .map(|d| (d.name.clone(), d.id.clone()))
            .collect();
        let chosen = app.editor.project.camera.device.clone();
        if !chosen.is_empty() && !cameras.iter().any(|(name, _)| *name == chosen) {
            cameras.push((chosen.clone(), chosen));
        }
        if cameras != self.cameras {
            // Lab answers name cameras by alias: a phone is often named after its owner.
            lumap_control::lab::alias::set_cameras(
                cameras.iter().map(|(n, i)| (n.as_str(), i.as_str())),
            );
            self.cameras = cameras;
        }
        let local: Vec<Pending> = self.queue.try_iter().collect();
        for pending in fed.into_iter().chain(local) {
            self.handle(app, ctx, pending, now);
        }
        // Read before the waits are taken out to be moved on: an action list run below must
        // not put a pattern over a check's.
        let checking = self.checking_the_wall();
        let waits = std::mem::take(&mut self.waits);
        for w in waits {
            if let Some(w) = self.advance(app, ctx, w, now, checking) {
                self.waits.push(w);
            }
        }
        if !self.waits.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn handle(&mut self, app: &mut LumapApp, ctx: &egui::Context, pending: Pending, now: Instant) {
        match pending.request.clone() {
            LabRequest::State => pending.reply(Reply::Json(images::state(app))),
            LabRequest::Act(actions) => self.waits.push(Wait::Act {
                pending,
                rest: actions,
                resume: now,
                done: Vec::new(),
            }),
            LabRequest::Camera { settle_ms, frames } => {
                let Some(device) = app.camera_device() else {
                    pending.reply(Reply::Error(409, app.no_camera()));
                    return;
                };
                let stream = app.camera.ensure(&device, now);
                let seen = stream.as_ref().map_or(0, |s| s.frames_seen());
                let picture = stream.as_ref().and_then(|s| s.latest());
                // During a show the picture moves on purpose: a still of the moment, one frame
                // taken as it comes, with no wait for it to settle.
                let live = app.editor.show_mode;
                let settle = if live {
                    Duration::ZERO
                } else {
                    Duration::from_millis(settle_ms)
                };
                self.waits.push(Wait::Camera {
                    pending,
                    until: now + settle,
                    need: if live { 1 } else { frames.max(1) as usize },
                    got: Vec::new(),
                    seen,
                    settle,
                    warming: warm::cold(picture.as_deref()).then(|| now + warm::LONGEST),
                    level: None,
                    unsteady: None,
                    retried: false,
                });
            }
            LabRequest::CameraInfo => pending.reply(Reply::Json(images::camera_info(app))),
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
                // A minimised editor paints no window: the picture is drawn instead.
                if ctx.input(|i| i.viewport().minimized == Some(true)) {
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
            LabRequest::UiTree | LabRequest::UiInput(_) if self.plugin.is_none() => {
                pending.reply(Reply::Error(409, NO_PLUGIN.into()));
            }
            LabRequest::UiTree => {
                let after = self.plugin_state(|s| s.tree_frames);
                self.waits.push(Wait::Tree { pending, after });
            }
            LabRequest::UiInput(event) => match self.queue_input(&event) {
                Ok(()) => self.waits.push(Wait::Input { pending }),
                Err(e) => pending.reply(Reply::Error(404, e)),
            },
            LabRequest::Record { seconds } => {
                let Some(device) = app.camera_device() else {
                    pending.reply(Reply::Error(409, app.no_camera()));
                    return;
                };
                let stamp = images::stamp();
                let dir = self.dir.join("recordings").join(stamp);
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
            | LabRequest::Closeup { .. }
            | LabRequest::ProjectorCheck { .. }
            | LabRequest::OutlineCheck { .. }
                if self.checking_the_wall() =>
            {
                pending.reply(Reply::Error(409, CHECKING.into()));
            }
            LabRequest::Scan { projector } => {
                let kind = super::scan::Kind::Full;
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
            LabRequest::ScanImage { projector, which } => {
                pending.reply(images::scan_image(app, &projector, which));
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
            LabRequest::ToProjector { projector, points } => {
                pending.reply(vision::to_projector(app, &projector, &points));
            }
            LabRequest::Snap {
                projector,
                points,
                reach,
                step,
            } => {
                // Reading the photo and following its edges takes a moment: not on the frame.
                match vision::snap_job(app, &projector, points, reach, &step) {
                    Ok(job) => {
                        std::thread::spawn(move || pending.reply(job()));
                    }
                    Err(reply) => pending.reply(reply),
                }
            }
            LabRequest::Logs { lines, level, grep } => {
                let lines = crate::logging::recent(lines as usize, level.to_log(), grep.as_deref());
                pending.reply(Reply::Json(serde_json::json!({
                    "file": crate::logging::current_file().map(|p| p.display().to_string()),
                    "lines": lines,
                })));
            }
        }
    }

    /// Runs `f` on the input plugin's state; on an empty one without `--lab`.
    fn plugin_state<R>(&self, f: impl FnOnce(&mut plugin::Shared) -> R) -> R {
        match &self.plugin {
            Some(p) => f(&mut p.lock().unwrap_or_else(PoisonError::into_inner)),
            None => f(&mut plugin::Shared::default()),
        }
    }

    /// Turns a UI event into frames of raw input for the plugin.
    fn queue_input(&self, event: &lumap_control::lab::UiEvent) -> Result<(), String> {
        use lumap_control::lab::UiEvent;
        let frames = self.plugin_state(|s| -> Result<Vec<Vec<egui::Event>>, String> {
            let at = |label: &str, nth: Option<usize>| {
                plugin::find(&s.tree, label, nth.unwrap_or(0))
                    .map(plugin::Widget::centre)
                    .ok_or_else(|| format!("No widget labelled {label:?} on screen."))
            };
            Ok(match event {
                UiEvent::Click { label, nth } => plugin::click(at(label, *nth)?),
                UiEvent::ClickAt { x, y } => plugin::click(egui::pos2(*x, *y)),
                UiEvent::Type { label, text } => {
                    let mut frames = match label {
                        Some(l) => plugin::click(at(l, None)?),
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
        self.plugin_state(|s| s.queue.extend(frames));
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
                mut rest,
                resume,
                mut done,
            } => {
                if now < resume {
                    return Some(Wait::Act {
                        pending,
                        rest,
                        resume,
                        done,
                    });
                }
                while !rest.is_empty() {
                    let action = rest.remove(0);
                    if let lumap_control::lab::Action::Wait { ms } = action {
                        done.push(serde_json::json!({ "do": "wait", "ok": true }));
                        return Some(Wait::Act {
                            pending,
                            rest,
                            resume: now + Duration::from_millis(ms),
                            done,
                        });
                    }
                    if checking && matches!(action, lumap_control::lab::Action::ShowPattern { .. })
                    {
                        done.push(serde_json::json!({
                            "do": "show_pattern", "ok": false, "error": CHECKING
                        }));
                        continue;
                    }
                    done.push(act::run(app, ctx, &action, now));
                }
                pending.reply(Reply::Json(serde_json::json!({ "results": done })));
                None
            }
            Wait::Drift {
                pending,
                until,
                seen,
            } => drift(app, pending, until, seen, now),
            Wait::Camera {
                pending,
                mut until,
                need,
                mut got,
                mut seen,
                settle,
                mut warming,
                mut level,
                mut unsteady,
                retried,
            } => {
                let Some(device) = app.camera_device() else {
                    pending.reply(Reply::Error(409, app.no_camera()));
                    return None;
                };
                let Some(stream) = app.camera.ensure(&device, now) else {
                    // The camera opens on a thread of its own: its stream is a few frames away.
                    if app.camera.starting(&device) {
                        return Some(Wait::Camera {
                            pending,
                            until,
                            need,
                            got,
                            seen,
                            settle,
                            warming,
                            level,
                            unsteady,
                            retried,
                        });
                    }
                    let why = app.camera.problem(&device).unwrap_or_default();
                    let why = format!("The camera is not available. {why}");
                    pending.reply(Reply::Error(503, why.trim_end().into()));
                    return None;
                };
                if let Some(deadline) = warming {
                    match warm::judge(stream.latest().as_deref(), now, deadline) {
                        warm::Warm::Wait => {
                            return Some(Wait::Camera {
                                pending,
                                until,
                                need,
                                got,
                                seen,
                                settle,
                                warming,
                                level,
                                unsteady,
                                retried,
                            });
                        }
                        // A phone streamed as a webcam often shows the room again once
                        // it is opened afresh: once, before giving up.
                        warm::Warm::GaveUp if !retried => {
                            log::info!("lab photo: the camera sends no picture; starting it again");
                            app.camera.restart(&device);
                            return Some(Wait::Camera {
                                pending,
                                until,
                                need,
                                got,
                                seen,
                                settle,
                                warming: Some(now + warm::LONGEST),
                                level,
                                unsteady,
                                retried: true,
                            });
                        }
                        warm::Warm::GaveUp => {
                            pending.reply(Reply::Error(503, warm::NO_PICTURE.into()));
                            return None;
                        }
                        // The room is there: the photo settles from now.
                        warm::Warm::Ready => {
                            warming = None;
                            until = now + settle;
                            seen = stream.frames_seen();
                        }
                    }
                }
                if now >= until && stream.frames_seen() > seen {
                    seen = stream.frames_seen();
                    if let Some(f) = stream.latest() {
                        // Signs and frames taken while the exposure moves stay out of it.
                        let patient = now < *unsteady.get_or_insert(now + warm::UNSTEADY);
                        let still = app.editor.show_mode && !warm::cold(Some(&f));
                        let verdict = if still {
                            warm::Take::Keep
                        } else {
                            warm::take(&f, level, patient)
                        };
                        match verdict {
                            warm::Take::Keep => {
                                level = Some(warm::level(&f));
                                got.push(f);
                            }
                            warm::Take::Skip => level = Some(warm::level(&f)),
                            warm::Take::NoPicture => {
                                pending.reply(Reply::Error(503, warm::NO_PICTURE.into()));
                                return None;
                            }
                        }
                    }
                }
                if got.len() < need {
                    return Some(Wait::Camera {
                        pending,
                        until,
                        need,
                        got,
                        seen,
                        settle,
                        warming,
                        level,
                        unsteady,
                        retried,
                    });
                }
                // The next photo finds the camera framed as this one was.
                app.hold_camera(now, AFTER_PHOTO);
                let scans = app.editor.scans.ready();
                // The median, the framing and the PNG take a moment: not on the frame.
                std::thread::spawn(move || pending.reply(photo_reply(&got, &scans)));
                None
            }
            Wait::Shot {
                pending,
                rx,
                deadline,
                projector,
            } => match rx.try_recv() {
                Ok(img) => {
                    pending.reply(images::color_image_png(&img));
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
                            pending.reply(Reply::Error(504, "The screenshot never came.".into()))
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
                pending.reply(Reply::Json(serde_json::json!({ "widgets": tree })));
                None
            }
            Wait::Input { pending } => {
                if self.plugin_state(|s| s.queue.is_empty()) {
                    pending.reply(Reply::Json(serde_json::json!({ "ok": true })));
                    None
                } else {
                    ctx.request_repaint();
                    Some(Wait::Input { pending })
                }
            }
            Wait::Closeup { pending, mut run } => match run.tick(app, now) {
                None => {
                    ctx.request_repaint();
                    Some(Wait::Closeup { pending, run })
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
            Wait::Placed { pending, mut run } => match run.tick(app, now) {
                None => {
                    ctx.request_repaint();
                    Some(Wait::Placed { pending, run })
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
            Wait::Check { pending, mut run } => match run.tick(app, now) {
                None => {
                    ctx.request_repaint();
                    Some(Wait::Check { pending, run })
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
            Wait::Scan { pending } => match app.scan_outcome() {
                None => Some(Wait::Scan { pending }),
                Some(Ok(json)) => {
                    pending.reply(Reply::Json(json));
                    None
                }
                Some(Err(e)) => {
                    pending.reply(Reply::Error(500, e));
                    None
                }
            },
            Wait::Record {
                pending,
                until,
                dir,
                mut seen,
                mut count,
            } => {
                let stream = app.camera_device().and_then(|d| app.camera.ensure(&d, now));
                if let Some(s) = stream {
                    if s.frames_seen() > seen {
                        seen = s.frames_seen();
                        if let Some(f) = s.latest() {
                            count += 1;
                            let path = dir.join(format!("frame-{count:05}.png"));
                            std::thread::spawn(move || {
                                if let Some(img) =
                                    image::RgbaImage::from_raw(f.width, f.height, f.rgba.clone())
                                {
                                    let _ = img.save(path);
                                }
                            });
                        }
                    }
                }
                if now < until {
                    return Some(Wait::Record {
                        pending,
                        until,
                        dir,
                        seen,
                        count,
                    });
                }
                pending.reply(Reply::Json(serde_json::json!({
                    "dir": dir.display().to_string(),
                    "frames": count,
                })));
                None
            }
        }
    }
}

/// A lab photo: the median of `got` as a PNG, with how far its framing is from each scan's
/// photo of the room (camera pixels) in the `X-Lumap-Framing` header.
fn photo_reply(got: &[Arc<Frame>], scans: &[Arc<super::scan::ScanData>]) -> Reply {
    let Some(img) = super::camera::median(got) else {
        return Reply::Error(500, "No camera frame.".into());
    };
    let frame = super::camera::to_frame(img);
    let framing: serde_json::Map<String, serde_json::Value> = super::moved::compare(scans, &frame)
        .into_iter()
        .map(|s| {
            let v = serde_json::json!({
                "dx": s.dx, "dy": s.dy, "moved": s.moved, "score": s.score, "sure": s.sure,
            });
            (s.projector, v)
        })
        .collect();
    match images::png_reply(frame.width, frame.height, frame.rgba) {
        Reply::Png(png) => Reply::Photo {
            png,
            framing: serde_json::Value::Object(framing),
        },
        other => other,
    }
}

/// `GET /lab/camera/drift`: waits for a few fresh pictures of the room, then compares the
/// newest with each scan's photo.
fn drift(
    app: &mut LumapApp,
    pending: Pending,
    until: Instant,
    seen: Option<u64>,
    now: Instant,
) -> Option<Wait> {
    /// Fresh frames to let pass, so the picture is of the camera as it stands now.
    const FRESH: u64 = 3;
    let Some(device) = app.camera_device() else {
        pending.reply(Reply::Error(409, app.no_camera()));
        return None;
    };
    if app.editor.scans.ready().is_empty() {
        pending.reply(Reply::Error(409, "No projector has a scan.".into()));
        return None;
    }
    let stream = app.camera.ensure(&device, now);
    let picture = stream.as_ref().and_then(|s| s.latest());
    let warm = !warm::cold(picture.as_deref());
    let frames = stream.as_ref().map(|s| s.frames_seen());
    let seen = match (seen, frames) {
        (None, Some(f)) if warm => Some(f),
        (s, _) => s,
    };
    let ready = matches!((seen, frames), (Some(s), Some(f)) if f >= s + FRESH);
    if !ready {
        if now >= until {
            pending.reply(Reply::Error(503, warm::NO_PICTURE.into()));
            return None;
        }
        return Some(Wait::Drift {
            pending,
            until,
            seen,
        });
    }
    let frame = picture?;
    let scans = app.editor.scans.ready();
    let found = super::moved::compare(&scans, &frame);
    let left_out: Vec<&str> = scans
        .iter()
        .filter(|s| !found.iter().any(|f| f.projector == s.projector))
        .map(|s| s.projector.as_str())
        .collect();
    pending.reply(Reply::Json(serde_json::json!({
        "camera_size": [frame.width, frame.height],
        "scans": found,
        // Scans taken at another camera size, or with nothing to match on.
        "not_compared": left_out,
        "moved": super::moved::MOVED,
        "notice": app.live.moved.notice(),
    })));
    None
}
