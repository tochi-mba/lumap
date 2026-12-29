//! The egui editor and show player.

mod batch7_sync;
mod beams;
mod camera_use;
mod canvas;
mod canvas_arcade;
mod canvas_dock;
mod canvas_menu;
mod chooser;
mod comeback;
mod copilot;
mod display_ask;
mod displays;
pub mod docs_reference;
#[cfg(test)]
mod e2e_tests;
mod event_loop;
mod file_drop;
mod film_kit_chooser;
mod first_light;
mod flight;
mod focus_view;
mod follow_run;
mod frame;
mod frame_actions;
mod ghost_overlay;
mod gpu_caches;
mod handed;
mod handles;
mod handles_draw;
mod idle;
mod journal;
mod lab;
pub(crate) mod lamp_marks;
mod last_night;
mod light_bridge;
mod live;
mod live_camera;
mod live_gamepad;
mod live_hands;
mod missing_go;
mod moved;
pub(crate) mod open_fail;
mod outputs;
mod outputs_paint;
mod panels;
pub(crate) mod party;
mod placed_check;
mod playlist;
#[cfg(test)]
mod prop_tests;
mod put_back;
mod record;
mod reveal_play;
mod room_ask;
pub(crate) mod room_canvas;
mod room_file;
mod rule_feeds;
pub(crate) mod scan;
mod scan_tapes;
mod sees;
mod setlist;
mod shortcuts;
mod spend_keep;
mod spot_test;
mod stage;
mod startup;
mod texture_hold;
mod thumbs;
mod tool;
mod trouble_marks;
#[cfg(test)]
mod ui_tests;
mod waking;
mod wall;
mod wall_sim;
mod wall_sim_paint;
mod watching;
mod web_page_ui;
mod window_size;
mod windows_back_ui;

pub use lumap_session::resume::{resume, Resumed};
pub use lumap_session::{
    ambient_sound, assistant, assistant_bus, assistant_loop, assistant_tools, camera, follow,
    game_sfx, helpers, levels, pace, room, room_view, square, state, vision,
};

use crate::watchdog::{Heartbeat, Watchdog};
use eframe::egui;
use lumap_core::project::{demo_project, Project};
use lumap_render::gpu::GpuRenderer;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use displays::MonitorInfo;
pub use helpers::{apply_ffmpeg_path, monitor_at, physical_to_points, scene_for, screen_scene_for};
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

/// `editor` keeping the room's ambient scene in its file across shows and restarts, with the
/// scene kept there taken in when its show has none of its own.
fn with_room_file(editor: Editor) -> Editor {
    room_file::attach_for_show(editor)
}

/// What lumap starts with when no show is named: the demo, and the draft of a show that was
/// never saved, on offer, when the last run ended with one.
fn untitled_show() -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    if let Some(draft) = crate::autosave::recoverable_draft() {
        editor.offer_recovery(draft);
    }
    editor
}

/// The show lumap starts with, with an autosave of it on offer, or with what was open put back
/// after lumap started itself again.
fn first_show(launch: &Launch, settings: &Settings) -> (Editor, Option<open_fail::OpenFailure>) {
    // `lumap show` with no file: the show opened last.
    let last = launch
        .show
        .then(|| settings.existing_recent().into_iter().next());
    match launch.project.as_ref().or(last.flatten().as_ref()) {
        Some(path) => match Editor::open(path) {
            Ok(mut editor) => {
                if let Some(auto) = crate::autosave::recoverable(path) {
                    editor.offer_recovery(auto);
                }
                if let Some(resumed) = &launch.resumed {
                    resume(&mut editor, resumed);
                }
                (with_room_file(editor), None)
            }
            Err(e) => {
                let fail = open_fail::OpenFailure::for_path(path, &e);
                fail.log();
                // Open cleanly on the welcome page with the card; never exit silently and never
                // go live with the demo on the projector.
                (
                    with_room_file(Editor::new(demo_project(), None)),
                    Some(fail),
                )
            }
        },
        None if launch.new_show && launch.resumed.is_none() => {
            (with_room_file(Editor::new(Project::default(), None)), None)
        }
        None => {
            let mut editor = untitled_show();
            if let Some(resumed) = &launch.resumed {
                resume(&mut editor, resumed);
            }
            (with_room_file(editor), None)
        }
    }
}

/// Removes, on a thread, the scans of shows that were never saved and that nobody needs now.
fn clean_unsaved_scans(settings: &Settings) {
    let shows = crate::autosave::with_autosaves(settings.existing_recent());
    std::thread::spawn(move || {
        let dir = scan::home::unsaved_dir();
        scan::home::clean_unsaved_after_warning(&dir, &shows, std::time::SystemTime::now());
    });
}

/// Runs the editor until the window closes.
pub fn run(launch: &Launch) -> anyhow::Result<ExitCode> {
    let (settings, settings_trouble) = Settings::load_saying();
    let (editor, startup_open_fail) = first_show(launch, &settings);
    let told = Rc::new(RefCell::new(None));
    let tell = Rc::clone(&told);
    clean_unsaved_scans(&settings);
    panels::settings::speakers_start::use_saved_speakers();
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
            .with_inner_size(window_size::FIRST)
            .with_min_inner_size(window_size::SMALLEST),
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
    event_loop::run(
        options,
        &told,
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
            let (monitors, editor_monitor) = cc
                .winit_window()
                .map(|w| displays::detect_monitors_with_editor(w))
                .unwrap_or_default();
            let mut app = LumapApp::new(
                editor,
                &launch_for_app,
                monitors,
                render_state.target_format,
            );
            app.editor_monitor = editor_monitor;
            app.guard(launch_for_app.restart_on_stall);
            (app.flight).take_off(
                &render_state.adapter.get_info(),
                &render_state.device,
                &app.heartbeat,
            );
            *tell.borrow_mut() = Some(event_loop::Told {
                heartbeat: app.heartbeat.clone(),
                closing: Rc::clone(&app.closing),
            });
            // The settings read once at the start: a second read could tell another story.
            app.apply_settings(settings);
            if let Some(settings) = crate::settings::settings_path() {
                let times = settings.with_file_name(scan::times::FILE);
                app.editor.scans.keep_times(&times);
            }
            window_size::fit(cc, app.settings.window);
            app.panels.error = settings_trouble;
            app.open_fail = startup_open_fail;
            app.live.keep_awake = true;
            app.panels.home = app.open_fail.is_some()
                || (!launch_for_app.new_show
                    && !launch_for_app.open_show
                    && launch_for_app.project.is_none()
                    && !app.settings.skip_welcome);
            if launch_for_app.open_show {
                app.open_dialog();
            }
            if launch_for_app.check_updates {
                app.panels.settings_open = true;
                let moment = app.update_moment(Instant::now());
                if let Some(message) = app.updater.request(
                    &mut app.settings.update,
                    crate::update::Request::CheckNow,
                    moment,
                    crate::update::now_unix(),
                ) {
                    app.editor.status = message;
                }
            }
            Ok(Box::new(app))
        }),
    )?;
    Ok(ExitCode::SUCCESS)
}

/// The eframe application.
#[allow(clippy::struct_excessive_bools)]
pub struct LumapApp {
    editor: Editor,
    monitors: Vec<MonitorInfo>,
    /// OS monitor name currently hosting the editor window (so projectors avoid covering it).
    editor_monitor: Option<String>,
    surface_format: wgpu::TextureFormat,
    heartbeat: Heartbeat,
    /// Starts lumap again when a live show is stuck (only in the real app).
    stuck_guard: Option<Watchdog>,
    /// Whether the guard may act: a live show is on, or the start asked for it.
    guard_armed: Arc<AtomicBool>,
    /// The guard is wanted outside show mode too.
    guard_always: bool,
    /// This frame leaves lumap to be closed, as somebody asked.
    closing: Rc<Cell<bool>>,
    /// Writes to the log which part of a frame the app froze in.
    _freeze_log: [Watchdog; 2],
    canvas: canvas::CanvasState,
    panels: panels::PanelState,
    pace: pace::Pace,
    flight: flight::Flight,
    last_title: String,
    /// Per-output-window interaction state.
    wall: HashMap<String, outputs::OutputUiState>,
    /// The main window's textures, while the windows inside its frame are painted.
    textures: texture_hold::TextureHold,
    /// The main window's size, watched to open with it the next time.
    window_size: window_size::SizeWatch,
    /// User preferences.
    settings: Settings,
    /// Set once the user confirmed quitting with unsaved changes.
    close_confirmed: bool,
    /// Files that are being dragged in, pasted or asked about.
    files: file_drop::FileDrop,
    /// Frame clock origin.
    started: Instant,
    /// Show time, which stands still while the computer sleeps.
    show_clock: lumap_core::show_clock::ShowClock,
    /// Keeps lumap current, quietly.
    updater: crate::update::Updater,
    /// The theme (fonts included) has been applied to the context.
    themed: bool,
    /// The workspace the canvas view was last arranged for (stage in Rig, canvas elsewhere).
    arranged_for: Option<panels::shell::Workspace>,
    /// The show's camera.
    camera: camera::CameraHub,
    /// A scan in progress, or just finished.
    scan: Option<scan::ScanSession>,
    /// The camera's live eyes, while something wants them.
    vision: Option<vision::Vision>,
    /// Live room and paint content.
    room: room::Runtime,
    /// In-process lab automation runner, with optional local HTTP server attached (`--lab`).
    pub(crate) lab: lab::LabCore,
    /// Start the lab on this port on the first frame.
    lab_port: Option<u16>,
    /// Camera state between frames.
    live: live::LiveState,
    /// Films the show through the camera.
    record: record::Recorder,
    /// The beat cut being made and the thread that lists the takes.
    beat_cut: record::BeatCut,
    /// Last user-visible and operational state written to the run journal.
    journal: journal::Journal,
    /// What runs when the computer starts.
    start_up: startup::StartUp,
    /// When the displays were last listed, looking for a projector's that was missing.
    displays_listed: Option<Instant>,
    /// Set by UI actions to refresh `self.monitors` on the next `eframe::App` tick.
    rescan_displays: bool,
    /// When the OS power / Energy Saver probe was last sampled into `last_power_reading`.
    power_checked_at: Option<Instant>,
    /// Latest OS power / battery snapshot used by [`crate::settings::evaluate_power`].
    last_power_reading: lumap_sources::live_input::device_status::Reading,
    /// The device status and media session read for the automation rules.
    rule_feeds: rule_feeds::RuleFeeds,
    /// Last recovery signature written via `recover::note` to avoid per-frame clones/locks.
    last_resume: Option<crate::recover::Resume>,
    /// Periodic (60 s) and on-close persistence for Welcome -> Continue last night.
    last_night: crate::recover::LastNightRecorder,
    /// Last `(sources_epoch, surfaces.len(), outputs.len(), open_outputs.len(), wall_sim_open)`
    /// used to prune GPU caches.
    last_prune_key: (u64, usize, usize, usize, bool),
    /// The settings file has been read, so what this run learns may be written to it.
    settings_applied: bool,
    /// Offline Simulated Wall Mini-Window runtime state.
    pub(crate) wall_sim: wall_sim::WallSimState,
    /// *Party now*: its question, and what it goes back to.
    party: party::PartyUi,
    /// Pending "Could not open" card shown at the top of the welcome page.
    pub(crate) open_fail: Option<open_fail::OpenFailure>,
}

impl LumapApp {
    fn new(
        mut editor: Editor,
        launch: &Launch,
        monitors: Vec<MonitorInfo>,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let osc_port = launch.osc_port.unwrap_or(Settings::default().osc_port);
        if let Err(e) = editor.set_osc_port_with_bind(osc_port, false) {
            log::warn!("osc: {e}");
        }
        if let Some(port) = launch.remote_port {
            if let Err(e) = editor.set_remote_port(port) {
                log::warn!("remote: {e}");
            }
        }
        if launch.start_up {
            if let Some(p) = editor.path.clone() {
                let plan = startup::RestorePlan::from_saved(&p, &editor.project);
                startup::apply_restore_plan(&mut editor, &plan);
            } else {
                editor.start_up();
            }
        } else if let Some(resumed) = launch.resumed.as_ref().filter(|r| r.show) {
            resumed.go_live(&mut editor);
        } else if launch.show {
            editor.enter_show_mode();
        }
        editor.tell_what_waits_live();
        let heartbeat = Heartbeat::new();
        let freeze_log = flight::freeze_log(&heartbeat);
        Self {
            editor,
            monitors,
            editor_monitor: None,
            surface_format,
            heartbeat,
            stuck_guard: None,
            guard_armed: Arc::default(),
            guard_always: false,
            closing: Rc::default(),
            _freeze_log: freeze_log,
            canvas: canvas::CanvasState::default(),
            panels: panels::PanelState::default(),
            pace: pace::Pace::default(),
            flight: flight::Flight::default(),
            last_title: String::new(),
            wall: HashMap::new(),
            textures: texture_hold::TextureHold::default(),
            window_size: window_size::SizeWatch::default(),
            settings: Settings::default(),
            close_confirmed: false,
            files: file_drop::FileDrop::default(),
            started: Instant::now(),
            show_clock: lumap_core::show_clock::ShowClock::default(),
            updater: crate::update::Updater::new(),
            themed: false,
            arranged_for: None,
            camera: camera::CameraHub::platform(),
            scan: None,
            vision: None,
            room: room::Runtime::default(),
            lab: lab::LabCore::new(),
            lab_port: launch.lab,
            live: live::LiveState::default(),
            record: record::Recorder::platform(),
            beat_cut: record::BeatCut::default(),
            journal: journal::Journal::default(),
            start_up: startup::StartUp::new(lumap_sources::live_input::startup::platform()),
            displays_listed: None,
            rescan_displays: false,
            power_checked_at: None,
            last_power_reading: lumap_sources::live_input::device_status::Reading::unknown(),
            rule_feeds: rule_feeds::RuleFeeds::default(),
            last_resume: None,
            last_night: crate::recover::LastNightRecorder::default(),
            last_prune_key: (0, 0, 0, 0, false),
            settings_applied: false,
            wall_sim: wall_sim::WallSimState::default(),
            party: party::PartyUi::default(),
            open_fail: None,
        }
        .on_initial_workspace()
    }

    /// Opens the workspace that matches the project's readiness.
    fn on_initial_workspace(mut self) -> Self {
        self.set_initial_workspace();
        self
    }

    /// Selects `Rig` until at least one projector is ready, otherwise `Design`.
    fn set_initial_workspace(&mut self) {
        self.panels.workspace = panels::shell::Workspace::initial(&self.editor.readiness());
    }

    /// Arranges the canvas view when switching workspaces: enters Stage view for `Rig` unless
    /// currently in `WholeRoom`, and returns from `Stage` to `Projector` in other workspaces while
    /// preserving `WholeRoom`.
    fn arrange_for_workspace(&mut self) {
        let ws = self.panels.workspace;
        if self.arranged_for != Some(ws) {
            if ws == panels::shell::Workspace::Rig {
                if self.canvas.view != canvas::CanvasView::WholeRoom {
                    self.canvas.view = canvas::CanvasView::Stage;
                }
            } else if self.canvas.view == canvas::CanvasView::Stage {
                self.canvas.view = canvas::CanvasView::Projector;
            }
            self.arranged_for = Some(ws);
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
        self.settings_applied = true;
        if let Some(offset) = settings.utc_offset {
            lumap_sources::live_input::localtime::remember(offset);
        }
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
            self.panels.osc_lan = settings.osc_lan;
            if let Err(e) = self
                .editor
                .set_osc_port_with_bind(settings.osc_port, settings.osc_lan)
            {
                log::warn!("osc: {e}");
            }
        } else {
            self.panels.osc_lan = settings.osc_lan;
        }
        self.editor.remote_host = settings.remote_host.trim().parse().ok();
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
        self.canvas.magnifier = settings.magnifier;
        self.editor.edit_on_wall = settings.edit_on_wall;
        self.editor.autosave =
            crate::autosave::Autosave::new(Duration::from_secs(settings.autosave_seconds.max(2)));
        self.panels.update_mode = settings.update.mode;
        self.panels.ui_mode = settings.ui_mode;
        self.panels.cameras_ui.beam_dimming_acknowledged = settings.beam_dimming_acknowledged;
        self.live.camera_busy = settings.camera_off;
        self.panels.camera_busy = settings.camera_off;
        self.lend_cameras();
        self.editor
            .game
            .sticks
            .rests
            .clone_from(&settings.stick_rests);
        self.editor.restore_game_settings(&settings.games);
        self.editor.game.pads.book.clone_from(&settings.pads);
        let today = assistant::current_epoch_day_or(settings.utc_offset);
        self.live
            .assistant
            .init_daily_spend_from(&settings.assistant, today);
        self.panels.companion_today_usd = self.live.assistant.today_cost_usd;
        panels::settings::settings_claude::spawn_load_claude_key(&mut self.panels);
        self.settings = settings;
        if let Some(news) = self.updater.startup(&mut self.settings.update) {
            self.editor.status = news;
            self.settings.save();
        }
    }

    /// Copies live toggles back into the preferences and saves them.
    fn persist_settings(&mut self) {
        self.keep_time_zone();
        let changed = self.settings.show_grid != self.canvas.show_grid
            || self.settings.snap != self.canvas.handles.snap
            || self.settings.magnifier != self.canvas.magnifier
            || self.settings.edit_on_wall != self.editor.edit_on_wall
            || self.settings.beam_dimming_acknowledged
                != self.panels.cameras_ui.beam_dimming_acknowledged
            || self.settings.stick_rests != self.editor.game.sticks.rests
            || self.settings.pads != self.editor.game.pads.book;
        if changed {
            self.settings
                .stick_rests
                .clone_from(&self.editor.game.sticks.rests);
            self.settings.pads.clone_from(&self.editor.game.pads.book);
            self.settings.show_grid = self.canvas.show_grid;
            self.settings.snap = self.canvas.handles.snap;
            self.settings.magnifier = self.canvas.magnifier;
            self.settings.edit_on_wall = self.editor.edit_on_wall;
            self.settings.beam_dimming_acknowledged =
                self.panels.cameras_ui.beam_dimming_acknowledged;
            self.settings.save();
        }
        let now = Instant::now();
        if let Some(games) = self.editor.game_settings_to_keep(&self.settings.games, now) {
            self.settings.games = games;
            self.settings.save();
        }
    }

    /// Keeps the offset from UTC the system last said, to go by when it does not say it.
    fn keep_time_zone(&mut self) {
        use lumap_sources::live_input::localtime;
        if !self.settings_applied || localtime::unknown() {
            return;
        }
        if localtime::zone().is_none() {
            return;
        }
        let offset = localtime::utc_offset();
        if self.settings.utc_offset != Some(offset) {
            self.settings.utc_offset = Some(offset);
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

    /// Carries out an action the user confirmed (or that needed no confirmation). False when it
    /// could not be done and the open show is still there.
    pub fn perform(&mut self, action: Pending) -> bool {
        if self.editor.party_on() {
            // Whatever was decided was about the party's show. The one that waits behind it has
            // edits of its own, which are asked about.
            self.request(action);
            return self.editor.pending.is_none() && !self.party.asks();
        }
        match action {
            Pending::Close => {
                self.leave_lights_on();
                self.close_confirmed = true;
                self.editor.osc = None;
                true
            }
            Pending::InstallUpdate => {
                let moment = self.update_moment(Instant::now());
                if let Some(message) = self.updater.request(
                    &mut self.settings.update,
                    crate::update::Request::Install,
                    moment,
                    crate::update::now_unix(),
                ) {
                    self.editor.status = message;
                }
                self.settings.save();
                if self.updater.closing {
                    self.close_confirmed = true;
                }
                self.close_confirmed
            }
            Pending::New => {
                self.record_ends_with_its_show();
                self.reset_placed_check();
                let cameras = self.editor.cameras.clone();
                let fresh = Editor::with_cameras(Project::default(), None, cameras);
                let mut old = std::mem::replace(&mut self.editor, fresh);
                self.editor.adopt_services(&mut old);
                // Keep the new show in the same room.
                room_file::preserve_for_new(&mut self.editor, &old);
                self.canvas.reset_view();
                self.panels.home = true;
                true
            }
            Pending::NewKeepOutputs => room_file::new_keep_outputs(self),
            Pending::NewForDisplays => {
                self.new_show_for_displays();
                true
            }
            Pending::StartFromSpot(path) => self.start_from_spot(&path),
            Pending::Demo(count) => {
                self.load_demo_show(count);
                true
            }
            Pending::Playlist(entry) => self.play_playlist_from(entry, Instant::now()),
            Pending::FirstLight => self.begin_first_light(),
            Pending::ContinueLastNight(path) => self.continue_last_night(&path),
            Pending::Open(path) => match Editor::open_with(&path, self.editor.cameras.clone()) {
                Ok(mut e) => {
                    self.record_ends_with_its_show();
                    self.reset_placed_check();
                    e.adopt_services(&mut self.editor);
                    room_file::switch_for_open(&mut e, &self.editor);
                    if let Some(auto) = crate::autosave::recoverable(&path) {
                        e.recovery = Some(auto);
                    }
                    self.editor = e;
                    self.open_fail = None;
                    self.canvas.reset_view();
                    self.panels.home = false;
                    self.set_initial_workspace();
                    self.note_recent();
                    true
                }
                Err(e) => {
                    let fail = open_fail::OpenFailure::for_path(&path, &e);
                    fail.log();
                    self.panels.error = Some(fail.short_summary());
                    self.open_fail = Some(fail);
                    false
                }
            },
        }
    }

    /// Asks for an action, deferring it behind the unsaved-changes prompt when needed.
    pub fn request(&mut self, action: Pending) {
        self.end_the_party();
        if self.party_asks_before(&action) {
            return;
        }
        if self.editor.request(action.clone()) {
            self.perform(action);
        }
    }

    /// A new show with one projector on each display besides the editor's, and nothing else of
    /// the show that was open.
    fn new_show_for_displays(&mut self) {
        self.record_ends_with_its_show();
        self.reset_placed_check();
        let cameras = self.editor.cameras.clone();
        let mut fresh = Editor::with_cameras(Project::default(), None, cameras);
        // The projectors first: the room's ambient scene then goes onto them, where a show with
        // none would take in the projectors it was made on.
        let made = fresh.create_outputs_for_monitors_excluding(
            &self.monitors,
            self.editor_monitor.as_deref(),
            true,
        );
        let count = panels::start::projectors(made.len());
        fresh.project.name = format!("Room with {count}");
        fresh.status = format!("New show with {count}. Next: scan the room with a camera.");
        let mut old = std::mem::replace(&mut self.editor, fresh);
        self.editor.adopt_services(&mut old);
        room_file::preserve_for_new(&mut self.editor, &old);
        self.canvas.reset_view();
        self.panels.home = false;
        self.panels.workspace = panels::shell::Workspace::Rig;
    }

    /// [`Self::perform`] for a person who chose not to save: once the show has gone, so does
    /// its autosave, or the next start would offer what they just gave up. If it has not gone
    /// after all (the other show would not open), the autosave stays with it.
    pub fn perform_without_saving(&mut self, action: Pending) {
        let given_up = self.editor.give_up_autosaves();
        if self.perform(action) {
            given_up.remove_unless_on_offer_with(
                self.editor.recovery.as_ref(),
                &self.editor.disk_writer,
            );
        } else {
            self.editor.autosaved = given_up.autosaved;
        }
    }

    /// Closing a live show asks first unless `allow_close_during_show` is enabled: the first
    /// close opens a confirmation modal (a second close press within `CLOSE_AGAIN` still exits
    /// right away). True while this frame's close is held.
    fn hold_close_of_a_live_show(&mut self, ctx: &egui::Context, now: Instant) -> bool {
        if !self.editor.show_mode {
            self.live.close_of_show = live::CloseOfShow::Running;
            self.panels.live_close_open = false;
            return false;
        }
        if self.settings.allow_close_during_show
            || self.close_confirmed
            || matches!(self.live.close_of_show, live::CloseOfShow::Agreed)
        {
            self.panels.live_close_open = false;
            return false;
        }
        if !ctx.input(|i| i.viewport().close_requested()) {
            return self.panels.live_close_open;
        }
        match self.live.close_of_show {
            live::CloseOfShow::Asked(at)
                if now.saturating_duration_since(at) <= live::CLOSE_AGAIN =>
            {
                self.live.close_of_show = live::CloseOfShow::Agreed;
                self.panels.live_close_open = false;
                false
            }
            _ => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.live.close_of_show = live::CloseOfShow::Asked(now);
                self.panels.live_close_open = true;
                self.panels.live_close_dont_ask = false;
                self.editor.status = "The show is running. Close again to stop it.".into();
                true
            }
        }
    }

    /// Handles the window's close button: with unsaved changes the close is cancelled and
    /// the prompt opens instead.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.close_confirmed {
            return;
        }
        if self.party_holds_the_close(ctx) {
            return;
        }
        self.editor.write_kept(f64::INFINITY);
        if !self.editor.dirty {
            self.leave_lights_on();
        }
        self.remember_window_size(ctx, Instant::now(), true);
        if self.editor.dirty && self.editor.pending.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.editor.pending = Some(Pending::Close);
        } else if self.editor.dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        } else {
            // All of it is in the show's own file: nothing is left to recover.
            self.editor.drop_autosave();
        }
    }

    fn fps(&self) -> f32 {
        self.pace.fps()
    }

    /// Save, or Save As when the project has no file yet.
    pub fn save(&mut self) {
        if self.ask_about_newer_file() {
            return;
        }
        if self.editor.path.is_some() {
            match self.editor.save() {
                Ok(()) => self.note_recent(),
                Err(e) => self.panels.error = Some(e),
            }
        } else if self.editor.show_mode {
            self.save_live();
        } else {
            self.save_as();
        }
    }

    /// Saves a live show that has no file yet under its own name, beside the show opened last
    /// or among the user's documents: a box that asks where would hold the wall still.
    fn save_live(&mut self) {
        if let Some(path) = self.free_file(&self.editor.project.name) {
            self.save_to(&path);
        } else {
            self.panels.error =
                Some("There is no folder to save to. Leave the show, then press Ctrl+S.".into());
        }
    }

    /// A file no show has yet for one called `name`: beside the show opened last, or among the
    /// user's documents.
    fn free_file(&self, name: &str) -> Option<PathBuf> {
        let recent = self.settings.existing_recent();
        let beside = recent
            .first()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf);
        let folder =
            beside.or_else(|| lumap_session::folders::documents_dir().map(|d| d.join("lumap")))?;
        let name = record::files::clean_name(name);
        let first = folder.join(format!("{name}.lumap.toml"));
        std::iter::once(first)
            .chain((2..1000).map(|n| folder.join(format!("{name} {n}.lumap.toml"))))
            .find(|p| !p.exists())
    }

    /// Save under a new name through the file dialog.
    pub fn save_as(&mut self) {
        self.save_as_for(false);
    }

    /// Save under a new name; when `finish_pending`, carry on with any deferred action once saved.
    fn save_as_for(&mut self, finish_pending: bool) {
        let suggested = self.editor.path.clone();
        self.choose(
            move |dialogs| dialogs.save_project(suggested.as_deref()),
            move |app, answer| app.save_as_reply(answer, finish_pending),
        );
    }

    /// Saves the show to `path` and goes on with that file.
    fn save_to(&mut self, path: &Path) {
        let first = self.editor.path.is_none();
        match self.editor.save_as(path) {
            Ok(()) => {
                if first && !self.panels.walkaround.spots.is_empty() {
                    let spots = &mut self.panels.walkaround;
                    panels::scan::walkaround_ui::save_spots(&self.editor, spots);
                }
                self.note_recent();
            }
            Err(e) => self.panels.error = Some(e),
        }
    }

    /// Open through the file dialog.
    pub fn open_dialog(&mut self) {
        self.choose(
            move |dialogs| dialogs.pick_project(),
            move |app, answer| {
                if let Some(path) = answer {
                    app.request(Pending::Open(path));
                }
            },
        );
    }

    /// Add media files through the file dialog.
    pub fn add_media_dialog(&mut self) {
        if !self.editor.may_take_files() {
            return;
        }
        self.choose(|d| d.pick_media(), |app, files| app.take_picked(&files));
    }
}

impl eframe::App for LumapApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.rescan_displays {
            self.rescan_displays = false;
            self.rescan(frame);
        }
        self.look_for_displays(ui.ctx(), frame, Instant::now());
        self.note_what_is_open();
        open_fail::sync_into(ui.ctx(), &mut self.open_fail);
        self.frame(ui);
        open_fail::take_back(ui.ctx(), &mut self.open_fail);
        self.prune_gpu_caches(frame);
        self.serve_pictures(frame);
    }
}
