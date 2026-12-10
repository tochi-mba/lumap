//! The egui editor and show player.
#![allow(
    dead_code,
    unused_imports,
    unused_qualifications,
    clippy::pedantic,
    clippy::type_complexity,
    clippy::unwrap_used
)]

mod ambient_sound;
mod camera;
mod canvas;
mod displays;
mod focus_view;
mod handles;
mod helpers;
mod idle;
mod journal;
mod jukebox;
mod lab;
mod levels;
pub(crate) mod light_bridge;
mod live;
mod moved;
mod outputs;
mod pace;
mod panels;
mod record;
mod resume;
mod room;
pub(crate) mod room_canvas;
mod room_view;
pub(crate) mod scan;
mod shortcuts;
mod showmaker;
mod square;
mod stage;
mod startup;
mod state;
mod thumbs;
#[cfg(test)]
mod ui_tests;
mod vision;
mod wall;

use crate::watchdog::{Heartbeat, Watchdog};
use eframe::egui;
use lumap_core::project::{demo_project, Project};
use lumap_render::gpu::GpuRenderer;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

pub use displays::MonitorInfo;
pub use helpers::{apply_ffmpeg_path, monitor_at, physical_to_points, scene_for};
pub use resume::{resume, Resumed};
pub use state::{AlignOp, Editor, Pending, Selection};

use crate::settings::Settings;
use std::collections::HashMap;

/// How the app was started.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct Launch {
    /// Project to open; `None` starts with the demo.
    pub project: Option<PathBuf>,
    /// Start with an empty show.
    pub new_show: bool,
    /// Ask for a project file on startup.
    pub open_show: bool,
    /// Show update controls and request a manual check at startup.
    pub check_updates: bool,
    /// OSC port from the command line, `0` to disable; `None` uses the saved setting.
    pub osc_port: Option<u16>,
    /// Start in show mode.
    pub show: bool,
    /// Relaunch after a stall of this many seconds (show mode only).
    pub restart_on_stall: Option<f64>,
    /// Phone remote port from the command line; `None` uses the saved setting.
    pub remote_port: Option<u16>,
    /// Serve the lab's automation API on this local port (`0` = any free port).
    pub lab: Option<u16>,
    /// lumap started itself again after the graphics card stopped answering.
    pub resumed: Option<Resumed>,
    /// Started with the computer: live at once, the ambient scene up (see `Editor::start_up`).
    pub start_up: bool,
}

/// Runs the editor until the window closes.
pub fn run(launch: &Launch) -> anyhow::Result<ExitCode> {
    let settings = Settings::load();
    // `lumap show` with no file: the show opened last.
    let last = launch
        .show
        .then(|| settings.existing_recent().into_iter().next());
    let editor = match launch.project.as_ref().or(last.flatten().as_ref()) {
        Some(path) => {
            let mut editor = Editor::open(path)?;
            if let Some(auto) = crate::autosave::recoverable(path) {
                editor.status = format!("autosave found: {}", auto.display());
                editor.recovery = Some(auto);
            }
            if let Some(resumed) = &launch.resumed {
                resume(&mut editor, resumed);
            }
            editor
        }
        None if launch.new_show => Editor::new(Project::default(), None),
        None => Editor::new(demo_project(), None),
    };
    let mut launch_for_app = launch.clone();
    // With no show to go live with, the editor opens instead of the demo going live.
    launch_for_app.show &= editor.path.is_some();
    launch_for_app.start_up &= editor.path.is_some();
    launch_for_app.osc_port = Some(launch.osc_port.unwrap_or(settings.osc_port));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("lumap")
            .with_app_id("lumap")
            .with_icon(crate::theme::icon_data(64))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(
                eframe::egui_wgpu::WgpuSetupCreateNew {
                    instance_descriptor: lumap_render::gpu::instance_descriptor(),
                    ..eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle()
                },
            ),
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "lumap",
        options,
        Box::new(move |cc| {
            crate::theme::apply(&cc.egui_ctx);
            let Some(render_state) = cc.wgpu_render_state.as_ref() else {
                return Err("lumap needs the wgpu backend".into());
            };
            render_state
                .renderer
                .write()
                .callback_resources
                .insert(GpuRenderer::new(
                    render_state.device.clone(),
                    render_state.queue.clone(),
                ));
            let monitors = cc
                .winit_window()
                .map(|w| {
                    w.available_monitors()
                        .map(|m| MonitorInfo {
                            name: m.name().unwrap_or_default(),
                            x: m.position().x,
                            y: m.position().y,
                            width: m.size().width,
                            height: m.size().height,
                            scale: m.scale_factor(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut app = LumapApp::new(
                editor,
                &launch_for_app,
                monitors,
                render_state.target_format,
            );
            app.apply_settings(Settings::load());
            app.live.keep_awake = true;
            app.panels.home = !launch_for_app.new_show
                && !launch_for_app.open_show
                && launch_for_app.project.is_none()
                && !app.settings.skip_welcome;
            if launch_for_app.open_show {
                app.open_dialog();
            }
            if launch_for_app.check_updates {
                app.panels.settings_open = true;
                if let Some(message) = app.updater.request(
                    &mut app.settings.update,
                    crate::update::Request::CheckNow,
                    crate::update::now_unix(),
                ) {
                    app.editor.status = message;
                }
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// The eframe application.
pub struct LumapApp {
    editor: Editor,
    monitors: Vec<MonitorInfo>,
    surface_format: wgpu::TextureFormat,
    heartbeat: Heartbeat,
    _watchdog: Option<Watchdog>,
    canvas: canvas::CanvasState,
    panels: panels::PanelState,
    pace: pace::Pace,
    last_title: String,
    /// Per-output-window interaction state.
    wall: HashMap<String, outputs::OutputUiState>,
    /// User preferences.
    settings: Settings,
    /// Set once the user confirmed quitting with unsaved changes.
    close_confirmed: bool,
    /// Files are being dragged over the window.
    drop_hover: bool,
    /// Frame clock origin.
    started: Instant,
    /// Keeps lumap current, quietly.
    updater: crate::update::Updater,
    /// The theme (fonts included) has been applied to the context.
    themed: bool,
    /// The step the canvas was last arranged for (stage view in Setup, the canvas elsewhere).
    arranged_for: Option<panels::shell::Step>,
    /// The show's camera.
    camera: camera::CameraHub,
    /// A scan in progress, or just finished.
    scan: Option<scan::ScanSession>,
    /// The camera's live eyes, while something wants them.
    vision: Option<vision::Vision>,
    /// Live room and paint content.
    room: room::Runtime,
    /// The lab's automation API, once started.
    lab: Option<lab::LabRuntime>,
    /// Start the lab on this port on the first frame.
    lab_port: Option<u16>,
    /// Camera state between frames.
    live: live::LiveState,
    /// Films the show through the camera.
    record: record::Recorder,
    /// Last user-visible and operational state written to the run journal.
    journal: journal::Journal,
    /// What runs when the computer starts.
    start_up: startup::StartUp,
    /// When the displays were last listed, looking for a projector's that was missing.
    displays_listed: Option<Instant>,
}

impl LumapApp {
    fn new(
        mut editor: Editor,
        launch: &Launch,
        monitors: Vec<MonitorInfo>,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        editor.set_osc_port(launch.osc_port.unwrap_or(Settings::default().osc_port));
        if let Some(port) = launch.remote_port {
            if let Err(e) = editor.set_remote_port(port) {
                log::warn!("remote: {e}");
            }
        }
        if launch.start_up {
            editor.start_up();
        } else if launch.show || launch.resumed.as_ref().is_some_and(|r| r.show) {
            editor.enter_show_mode();
        }
        let heartbeat = Heartbeat::new();
        let watchdog = launch.restart_on_stall.filter(|s| *s > 0.0).map(|secs| {
            let limit = Duration::from_secs_f64(secs);
            Watchdog::spawn(heartbeat.clone(), limit, move |since| {
                log::error!("render loop stalled for {since:?}; relaunching");
                let err = crate::watchdog::relaunch_self();
                log::error!("relaunch failed: {err}");
            })
        });
        Self {
            editor,
            monitors,
            surface_format,
            heartbeat,
            _watchdog: watchdog,
            canvas: canvas::CanvasState::default(),
            panels: panels::PanelState::default(),
            pace: pace::Pace::default(),
            last_title: String::new(),
            wall: HashMap::new(),
            settings: Settings::default(),
            close_confirmed: false,
            drop_hover: false,
            started: Instant::now(),
            updater: crate::update::Updater::new(),
            themed: false,
            arranged_for: None,
            camera: camera::CameraHub::platform(),
            scan: None,
            vision: None,
            room: room::Runtime::default(),
            lab: None,
            lab_port: launch.lab,
            live: live::LiveState::default(),
            record: record::Recorder::platform(),
            journal: journal::Journal::default(),
            start_up: startup::StartUp::new(lumap_sources::live_input::startup::platform()),
            displays_listed: None,
        }
        .on_first_open_step()
    }

    /// Moves to the first step the show still needs.
    fn on_first_open_step(mut self) -> Self {
        self.go_to_first_open_step();
        self
    }

    /// Puts the editor on the first step the show still needs: Setup for an empty show,
    /// Content for a mapped one with only test patterns, and so on.
    fn go_to_first_open_step(&mut self) {
        self.panels.step = panels::shell::Step::first_open(&self.editor.readiness());
    }

    /// Arranges the canvas for the step when the step changes: the stage view in Setup, the
    /// mapping canvas everywhere else. T still toggles it within a step.
    fn arrange_for_step(&mut self) {
        let step = self.panels.step;
        if self.arranged_for != Some(step) {
            self.canvas.stage = step == panels::shell::Step::Setup;
            self.arranged_for = Some(step);
        }
    }

    /// One step of the updater: never during a show or on a projector. Saves the settings
    /// when it changed them, and closes the app once an installer has been handed over.
    fn update_tick(&mut self, now: Instant) {
        let moment = self.update_moment(now);
        let before = self.settings.update.clone();
        if let Some(message) =
            self.updater
                .tick(&mut self.settings.update, moment, crate::update::now_unix())
        {
            self.editor.status = message;
        }
        if self.settings.update != before {
            self.settings.save();
        }
        // The installer starts only after the unsaved-work confirmation has finished.
        if self.updater.closing {
            self.close_confirmed = true;
        }
    }

    /// The update banner for this frame.
    fn update_banner(&self, now: Instant) -> crate::update::flow::Banner {
        let moment = self.update_moment(now);
        crate::update::Updater::banner(&self.settings.update, moment, crate::update::now_unix())
    }

    /// Looks ffmpeg up again after its path changed and remembers whether and where it was found.
    fn refresh_ffmpeg(&mut self) {
        let (tools, origin) = lumap_sources::video::Tools::discover();
        self.panels.ffmpeg_ok = tools.available();
        self.panels.ffmpeg_origin = origin;
    }

    /// Applies loaded preferences to the live state.
    pub fn apply_settings(&mut self, settings: Settings) {
        if !settings.ffmpeg_path.is_empty() {
            apply_ffmpeg_path(&settings.ffmpeg_path);
            self.refresh_ffmpeg();
            self.panels.ffmpeg_path.clone_from(&settings.ffmpeg_path);
        }
        if !settings.midi_port.is_empty() {
            self.panels.midi_port.clone_from(&settings.midi_port);
            if let Err(e) = self.editor.set_midi_port(Some(&settings.midi_port)) {
                log::warn!("midi: {e}");
            }
        }
        if !settings.osc_feedback.is_empty() {
            self.panels
                .feedback_target
                .clone_from(&settings.osc_feedback);
            if let Err(e) = self.editor.set_feedback(&settings.osc_feedback) {
                log::warn!("osc feedback: {e}");
            }
        }
        if settings.osc_port != 0 {
            self.panels.osc_port = settings.osc_port;
        }
        if settings.remote_port != 0 {
            self.panels.remote_port = settings.remote_port;
            if self.editor.remote.is_none() {
                if let Err(e) = self.editor.set_remote_port(settings.remote_port) {
                    log::warn!("remote: {e}");
                }
            }
        }
        self.canvas.show_grid = settings.show_grid;
        self.canvas.grid_divisions = settings.grid_divisions.clamp(2, 64);
        self.canvas.handles.snap = settings.snap;
        self.editor.edit_on_wall = settings.edit_on_wall;
        self.editor.autosave =
            crate::autosave::Autosave::new(Duration::from_secs(settings.autosave_seconds.max(2)));
        self.panels.update_mode = settings.update.mode;
        self.settings = settings;
        if let Some(news) = self.updater.startup(&mut self.settings.update) {
            self.editor.status = news;
            self.settings.save();
        }
    }

    /// Copies live toggles back into the preferences and saves them.
    fn persist_settings(&mut self) {
        let changed = self.settings.show_grid != self.canvas.show_grid
            || self.settings.snap != self.canvas.handles.snap
            || self.settings.edit_on_wall != self.editor.edit_on_wall;
        if changed {
            self.settings.show_grid = self.canvas.show_grid;
            self.settings.snap = self.canvas.handles.snap;
            self.settings.edit_on_wall = self.editor.edit_on_wall;
            self.settings.save();
        }
    }

    /// Remembers an opened or saved project in the recent list.
    fn note_recent(&mut self) {
        if let Some(p) = self.editor.path.clone() {
            if self.settings.recent.first() != Some(&p) {
                self.settings.push_recent(&p);
                self.settings.save();
            }
        }
    }

    /// Carries out an action the user confirmed (or that needed no confirmation).
    pub fn perform(&mut self, action: Pending) {
        match action {
            Pending::Close => {
                self.close_confirmed = true;
                self.editor.osc = None;
            }
            Pending::InstallUpdate => {
                if let Some(message) = self.updater.request(
                    &mut self.settings.update,
                    crate::update::Request::Install,
                    crate::update::now_unix(),
                ) {
                    self.editor.status = message;
                }
                self.settings.save();
                if self.updater.closing {
                    self.close_confirmed = true;
                }
            }
            Pending::New => {
                self.record_ends_with_its_show();
                let cameras = self.editor.cameras.clone();
                let fresh = Editor::with_cameras(Project::default(), None, cameras);
                let mut old = std::mem::replace(&mut self.editor, fresh);
                self.editor.adopt_services(&mut old);
                self.canvas.reset_view();
                self.panels.home = true;
            }
            Pending::Open(path) => match Editor::open_with(&path, self.editor.cameras.clone()) {
                Ok(mut e) => {
                    self.record_ends_with_its_show();
                    e.adopt_services(&mut self.editor);
                    if let Some(auto) = crate::autosave::recoverable(&path) {
                        e.recovery = Some(auto);
                    }
                    self.editor = e;
                    self.canvas.reset_view();
                    self.panels.home = false;
                    self.go_to_first_open_step();
                    self.note_recent();
                }
                Err(e) => self.panels.error = Some(format!("{}: {e}", path.display())),
            },
        }
    }

    /// Asks for an action, deferring it behind the unsaved-changes prompt when needed.
    pub fn request(&mut self, action: Pending) {
        if self.editor.request(action.clone()) {
            self.perform(action);
        }
    }

    /// Handles the window's close button: with unsaved changes the close is cancelled and
    /// the prompt opens instead.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.close_confirmed {
            return;
        }
        self.editor.write_kept(f64::INFINITY);
        if self.editor.dirty && self.editor.pending.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.editor.pending = Some(Pending::Close);
        } else if self.editor.dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    /// Files dropped onto any lumap window become sources, or apply a room mapping when dropped
    /// as a `.lumap-map.toml`.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let mut media = Vec::new();
        for path in dropped {
            if crate::mappings::is_mapping_file(&path) {
                match self.editor.apply_mapping_file(&path) {
                    Ok(_) => {
                        self.panels.home = false;
                        self.panels.step = panels::shell::Step::Map;
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            } else {
                media.push(path);
            }
        }
        if !media.is_empty() {
            self.editor.add_files(&media);
            self.panels.home = false;
        }
    }

    fn fps(&self) -> f32 {
        self.pace.fps()
    }

    /// Save, or Save As when the project has no file yet.
    pub fn save(&mut self) {
        if self.editor.path.is_some() {
            match self.editor.save() {
                Ok(()) => self.note_recent(),
                Err(e) => self.panels.error = Some(e),
            }
        } else {
            self.save_as();
        }
    }

    /// Save under a new name through the file dialog.
    pub fn save_as(&mut self) {
        let suggested = self.editor.path.clone();
        if let Some(path) = self.panels.dialogs.save_project(suggested.as_deref()) {
            match self.editor.save_as(&path) {
                Ok(()) => self.note_recent(),
                Err(e) => self.panels.error = Some(e),
            }
        }
    }

    /// Open through the file dialog.
    pub fn open_dialog(&mut self) {
        if let Some(path) = self.panels.dialogs.pick_project() {
            self.request(Pending::Open(path));
        }
    }

    /// Add media files through the file dialog.
    pub fn add_media_dialog(&mut self) {
        let files = self.panels.dialogs.pick_media();
        if !files.is_empty() {
            self.editor.add_files(&files);
        }
    }
}

impl LumapApp {
    /// Advances the clock, the sources and every controller. Returns the show clock.
    fn tick(&mut self, ctx: &egui::Context, now: Instant) -> f64 {
        self.editor
            .sources
            .set_time(now.duration_since(self.started).as_secs_f64());
        self.editor.sources.sync(&self.editor.project);
        let library = self.panels.step == panels::shell::Step::Content;
        self.editor.poll_sources(library && !self.editor.show_mode);
        let project_sources: Vec<String> = self
            .editor
            .project
            .sources
            .iter()
            .map(|s| s.id.clone())
            .collect();
        self.panels
            .thumbs
            .retain(|id| project_sources.iter().any(|s| s == id));
        let clock = self.editor.sources.time();
        if self.editor.poll_osc() > 0 {
            ctx.request_repaint();
        }
        self.editor.poll_midi(clock);
        self.editor.poll_remote(clock);
        if self.editor.tick_show(clock) > 0 || self.editor.show_busy() {
            ctx.request_repaint();
        }
        self.editor.write_kept(clock);
        clock
    }

    /// Fonts and visuals before anything is laid out; idempotent, so the launcher's own call
    /// does no harm.
    fn ensure_themed(&mut self, ctx: &egui::Context) {
        if !self.themed {
            crate::theme::apply(ctx);
            self.themed = true;
        }
    }

    /// The start page, with the windows it can open.
    fn home_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let mut actions = panels::Actions::default();
        let check = self.updater.check_ui(self.update_moment(now));
        let banner = self.update_banner(now);
        panels::start_page(
            ui,
            &self.monitors,
            &self.settings,
            &self.panels.saved_mappings,
            &mut actions,
            &check,
            &banner,
        );
        panels::settings_window(ctx, &mut self.panels, &self.settings, &mut actions, &check);
        panels::dialogs(ctx, &mut self.editor, &mut self.panels, &mut actions);
        panels::shell::toasts(ctx, &self.editor, &mut self.panels, now);
        self.run_actions(actions, ctx);
    }

    /// The four-step editor: top bar, coach line, status bar, the step's panels and the canvas.
    fn editor_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant, clock: f64) {
        self.arrange_for_step();
        let step = self.panels.step;
        let mut actions = panels::Actions::default();
        panels::shell::top_bar(
            ui,
            &mut self.editor,
            &mut self.panels,
            &self.settings,
            &mut actions,
        );
        panels::shell::coach(
            ui,
            &mut self.editor,
            &mut self.panels,
            self.monitors.len(),
            &mut actions,
        );
        let banner = self.update_banner(now);
        let check = self.updater.check_ui(self.update_moment(now));
        let keeping_room = self.start_up.is_keeping_room(self.editor.path.as_deref());
        panels::status_bar(
            ui,
            &self.editor,
            &self.canvas,
            &self.pace,
            now,
            &banner,
            &check,
            &self.live.moved,
            keeping_room,
            &mut actions,
        );
        match step {
            panels::shell::Step::Setup => {
                panels::steps::setup::projector_list(
                    ui,
                    &mut self.editor,
                    &self.monitors,
                    &mut self.camera,
                    &mut self.panels,
                    &mut actions,
                );
            }
            panels::shell::Step::Map => {
                panels::steps::map::layers_panel(
                    ui,
                    &mut self.editor,
                    &self.canvas,
                    &mut self.panels,
                    &mut actions,
                );
            }
            panels::shell::Step::Content => {
                panels::steps::content::library(
                    ui,
                    &mut self.editor,
                    &mut self.panels,
                    &self.canvas,
                    &mut actions,
                );
            }
            panels::shell::Step::Show => {
                panels::steps::show::cue_list(ui, &mut self.editor, &mut self.panels, clock);
            }
        }
        panels::inspector(
            ui,
            &mut self.editor,
            &self.monitors,
            &mut self.camera,
            &mut self.panels,
            &mut actions,
        );
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(crate::theme::CANVAS_BG))
            .show(ui, |ui| {
                panels::shell::canvas_toolbar(
                    ui,
                    &mut self.editor,
                    &mut self.canvas,
                    &mut self.panels,
                    &mut actions,
                    step,
                );
                if self.canvas.stage {
                    stage::show(
                        ui,
                        &mut self.editor,
                        &mut self.canvas,
                        &self.monitors,
                        self.surface_format,
                    );
                } else {
                    canvas::show(ui, &mut self.editor, &mut self.canvas, self.surface_format);
                }
            });
        if step == panels::shell::Step::Map {
            panels::steps::map::action_bar(ctx, &mut self.editor, &self.canvas);
        }
        if matches!(
            step,
            panels::shell::Step::Map | panels::shell::Step::Content
        ) {
            panels::steps::content::canvas_drop(ctx, &mut self.editor, &self.canvas);
        }
        panels::golive::sheet(
            ctx,
            &mut self.editor,
            &mut self.panels,
            &self.monitors,
            self.live.drift.as_deref(),
            &self.pace,
            &mut actions,
        );
        self.scan_sheet(ctx, &mut actions);
        panels::settings_window(ctx, &mut self.panels, &self.settings, &mut actions, &check);
        panels::dialogs(ctx, &mut self.editor, &mut self.panels, &mut actions);
        panels::shell::toasts(ctx, &self.editor, &mut self.panels, now);
        self.run_actions(actions, ctx);
        self.drop_hover = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if self.drop_hover {
            panels::drop_overlay(ctx);
        }
    }

    /// One frame of the whole application: input, panels, canvas, output windows.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.ensure_themed(&ctx);
        self.heartbeat.beat();
        let now = Instant::now();
        if let Some((level, line)) = self.pace.begin(now, self.editor.show_mode) {
            log::log!(level, "{line}");
        }
        let clock = self.tick(&ctx, now);
        self.pace.done(pace::Part::Show, Instant::now());
        self.update_tick(now);
        self.tick_camera(&ctx, now);
        self.pace.done(pace::Part::Camera, Instant::now());
        self.keep_awake();
        self.journal_changes();
        self.editor.maybe_autosave(now);
        self.hold_close_for_recording(&ctx, now);
        self.handle_close_request(&ctx);
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);
        let title = self.editor.title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        self.pace.done(pace::Part::Upkeep, Instant::now());

        if self.editor.show_mode {
            panels::show_mode_screen(ui, &mut self.editor, &self.pace, &self.panels.record);
            // A system close request needs its confirmation even during show mode.
            if self.editor.pending.is_some() {
                let mut actions = panels::Actions::default();
                panels::dialogs(&ctx, &mut self.editor, &mut self.panels, &mut actions);
                self.run_actions(actions, &ctx);
            }
        } else if self.panels.home {
            self.home_frame(ui, &ctx, now);
        } else {
            self.editor_frame(ui, &ctx, now, clock);
        }
        self.pace.done(pace::Part::Panels, Instant::now());
        outputs::show_output_windows(
            &ctx,
            &mut self.editor,
            &self.monitors,
            self.surface_format,
            &mut self.wall,
            self.canvas.handles.snap,
            if self.canvas.show_grid {
                self.canvas.grid_divisions
            } else {
                0
            },
        );
        self.pace.done(pace::Part::Windows, Instant::now());
        self.persist_settings();
        self.run_start_up();
        if self.close_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Keep live sources, identify flashes and the show-mode status fresh without
        // spinning when idle.
        if !self.editor.sources.live_ids().is_empty()
            || self.editor.show_mode
            || self.editor.identify_until.is_some()
            || self.scan.is_some()
            || self.vision.is_some()
            || self.record.active()
            || self.live.gamepad.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        // A camera opens, and is tried again, on a thread of its own, and the hub only hears
        // of it when a frame asks: keep frames coming while one is wanted and not yet running.
        if let Some(soon) = self.camera.look_again(now) {
            ctx.request_repaint_after(soon);
        }
    }

    /// The actions that change lumap's own preferences: updates and the start page.
    fn run_preference_actions(&mut self, actions: &panels::Actions) {
        if let Some(mode) = actions.update_mode {
            self.settings.update.mode = mode;
            self.settings.save();
        }
        if let Some(request) = actions.update {
            if request == crate::update::Request::Install {
                self.request(Pending::InstallUpdate);
            } else {
                if let Some(message) = self.updater.request(
                    &mut self.settings.update,
                    request,
                    crate::update::now_unix(),
                ) {
                    self.editor.status = message;
                }
                self.settings.save();
            }
        }
        if let Some(show) = actions.start_page {
            self.settings.skip_welcome = !show;
            self.settings.save();
        }
    }

    /// The camera actions the panels asked for.
    fn run_camera_actions(&mut self, actions: &panels::Actions) {
        let now = Instant::now();
        self.run_scan_action(actions, now);
        if actions.scan_cancel {
            self.cancel_scan();
        }
        if actions.scan_retry || actions.scan_accept {
            if let Some(s) = &mut self.scan {
                if actions.scan_retry {
                    s.retry();
                } else {
                    s.accept();
                }
            }
            self.live.outcome = None;
        }
        if actions.scan_close {
            self.close_scan();
        }
        if actions.measured_blends {
            let n = self.use_measured_blends();
            self.editor.status = format!("Measured blends on {n} edge(s).");
        }
        if actions.review_found {
            self.review_found();
        }
    }

    /// Runs the actions the panels asked for (they cannot borrow the app themselves).
    fn run_actions(&mut self, actions: panels::Actions, ctx: &egui::Context) {
        let _ = ctx;
        self.run_preference_actions(&actions);
        self.run_camera_actions(&actions);
        if actions.save {
            self.save();
        }
        if actions.save_as {
            self.save_as();
        }
        if actions.open {
            self.open_dialog();
        }
        if actions.new {
            self.request(Pending::New);
        }
        if let Some(path) = actions.open_path {
            self.request(Pending::Open(path));
        }
        if actions.add_media {
            self.add_media_dialog();
        }
        if actions.add_folder {
            if let Some(dir) = self.panels.dialogs.pick_folder() {
                self.editor.add_files(&[dir]);
            }
        }
        if actions.add_songs {
            let songs = self.panels.dialogs.pick_songs();
            self.editor.add_songs(&songs);
        }
        if actions.export_stage_kit {
            self.export_stage_kit_dialog();
        }
        if actions.pick_companion_avatar {
            self.pick_companion_avatar_dialog();
        }
        if actions.export_companion_sdk {
            self.export_companion_sdk_dialog();
        }
        if let Some(piece_id) = actions.ambient_sound_pick {
            if let Some(path) = self.panels.dialogs.pick_sound() {
                let stored = std::path::PathBuf::from(self.editor.relative_path(&path));
                self.editor.edit_ambient(|p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|pc| pc.id == piece_id) {
                        let mut ps = piece.sound.take().unwrap_or_else(|| {
                            lumap_core::project::ambient_sound::PieceSound::new(&stored)
                        });
                        ps.path = stored;
                        piece.sound = Some(ps);
                    }
                });
            }
        }
        if let Some(piece_id) = actions.ambient_track_pick {
            if let Some(path) = self.panels.dialogs.pick_track() {
                let stored = std::path::PathBuf::from(self.editor.relative_path(&path));
                self.editor.edit_ambient(|p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|pc| pc.id == piece_id) {
                        if let Some(sound) = &mut piece.sound {
                            sound.track = Some(stored);
                        }
                    }
                });
            }
        }
        if let Some(piece_id) = actions.ambient_sound_preview {
            let base = self.editor.base_dir();
            if let Err(e) =
                self.editor
                    .ambient_sound
                    .preview_once(&self.editor.project, &piece_id, &base)
            {
                self.panels.error = Some(e);
            }
        }
        if let Some(path) = actions.ffmpeg_path {
            if path != self.settings.ffmpeg_path {
                self.settings.ffmpeg_path.clone_from(&path);
                self.settings.save();
                apply_ffmpeg_path(&path);
                self.refresh_ffmpeg();
                self.editor.reload_sources();
            }
        }
        if let Some(port) = actions.midi_port {
            let r = self
                .editor
                .set_midi_port((!port.is_empty()).then_some(port.as_str()));
            if let Err(e) = r {
                self.panels.error = Some(e);
            } else {
                self.panels.error = None;
                self.settings.midi_port = port;
                self.settings.save();
            }
        }
        if let Some(target) = actions.feedback {
            match self.editor.set_feedback(&target) {
                Ok(()) => {
                    self.panels.error = None;
                    self.settings.osc_feedback = target;
                    self.settings.save();
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(port) = actions.osc_port {
            self.editor.set_osc_port(port);
            if port == 0 || self.editor.osc.is_some() {
                self.settings.osc_port = port;
                self.settings.save();
            }
        }
        if let Some(port) = actions.remote_port {
            match self.editor.set_remote_port(port) {
                Ok(()) => {
                    self.panels.error = None;
                    self.settings.remote_port = port;
                    self.settings.save();
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(name) = actions.look {
            if let Some(look) = lumap_core::looks::find(&name) {
                panels::looks::apply_look_everywhere(&mut self.editor, look);
            }
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Content;
        }
        if actions.create_outputs {
            self.editor
                .create_outputs_for_monitors(&self.monitors, true);
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Setup;
        }
        if let Some((name, note, include_scans)) = actions.save_mapping {
            if let Some(dir) = crate::mappings::mappings_dir() {
                match crate::mappings::save_in(
                    &dir,
                    &self.editor.project,
                    self.editor.path.as_deref(),
                    &name,
                    &note,
                    include_scans,
                ) {
                    Ok(saved) => {
                        self.panels.error = None;
                        self.panels.refresh_mappings();
                        self.editor.status = format!(
                            "Saved spot \"{}\" ({} projector(s), {} surface(s){}).",
                            saved.name,
                            saved.outputs,
                            saved.surfaces,
                            if saved.has_scan { " + scan" } else { "" }
                        );
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if actions.export_mapping {
            let suggested = if self.editor.project.name.trim().is_empty() {
                "room-spot".to_string()
            } else {
                self.editor.project.name.clone()
            };
            if let Some(dest) = self.panels.dialogs.save_mapping(&suggested) {
                match crate::mappings::export_to(
                    &self.editor.project,
                    self.editor.path.as_deref(),
                    &dest,
                    &suggested,
                    "",
                    true,
                ) {
                    Ok(saved) => {
                        self.panels.error = None;
                        self.editor.status =
                            format!("Exported mapping to {}.", saved.path.display());
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if actions.import_mapping {
            if let Some(src) = self.panels.dialogs.pick_mapping() {
                match self.editor.apply_mapping_file(&src) {
                    Ok(_) => {
                        self.panels.error = None;
                        self.panels.step = panels::shell::Step::Map;
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if let Some(map_path) = actions.apply_mapping {
            match self.editor.apply_mapping_file(&map_path) {
                Ok(_) => {
                    self.panels.error = None;
                    self.panels.step = panels::shell::Step::Map;
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(map_path) = actions.start_from_mapping {
            let cameras = self.editor.cameras.clone();
            let mut fresh = Editor::with_cameras(Project::default(), None, cameras);
            fresh.adopt_services(&mut self.editor);
            match fresh.apply_mapping_file(&map_path) {
                Ok(_) => {
                    self.record_ends_with_its_show();
                    self.editor = fresh;
                    self.canvas.reset_view();
                    self.panels.home = false;
                    self.panels.error = None;
                    self.panels.step = panels::shell::Step::Content;
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(slug) = actions.delete_mapping {
            if let Some(dir) = crate::mappings::mappings_dir() {
                if let Err(e) = crate::mappings::delete_in(&dir, &slug) {
                    self.panels.error = Some(e);
                } else {
                    self.panels.refresh_mappings();
                    self.editor.status = format!("Removed saved spot \"{slug}\".");
                }
            }
        }
        if actions.leave_home {
            self.panels.home = false;
            self.go_to_first_open_step();
        }
        if let Some(choice) = actions.resolve_pending {
            match choice {
                panels::PendingChoice::Save => {
                    self.save();
                    // Cancelled Save As or a failed write must never drop the pending work.
                    if !self.editor.dirty {
                        if let Some(action) = self.editor.resolve_pending(true) {
                            self.perform(action);
                        }
                    }
                }
                panels::PendingChoice::Discard => {
                    if let Some(action) = self.editor.resolve_pending(true) {
                        self.perform(action);
                    }
                }
                panels::PendingChoice::Cancel => {
                    self.editor.resolve_pending(false);
                }
            }
        }
    }
}

impl eframe::App for LumapApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.look_for_displays(frame, Instant::now());
        crate::recover::note(crate::recover::Resume {
            project: self.editor.path.clone(),
            windows: self.editor.open_outputs.clone(),
            show: self.editor.show_mode,
        });
        self.frame(ui);
    }
}
