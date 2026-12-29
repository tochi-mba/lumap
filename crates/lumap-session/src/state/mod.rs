//! Editor state and every edit operation, kept free of egui so it can be tested headless.

use crate::autosave::{self, Autosave};
use lumap_control::feedback::OscFeedback;
use lumap_control::midi::MidiListener;
use lumap_control::web::RemoteServer;
use lumap_control::OscServer;
use lumap_core::project::{Crop, Fit, Playback, Project, SourceKind};
use lumap_core::undo::{Command, History};
use lumap_core::{
    camlearn::CamLearn,
    cues::CueRunner,
    mask::Mask,
    midimap::{MidiEvent, MidiMode},
    warp::WarpKind,
};
use lumap_render::scene::MaskCache;
use lumap_sources::live_input::camera::{self, CameraBackend};
use lumap_sources::SourceSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// What the inspector shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selection {
    /// Nothing; the show panel is shown.
    #[default]
    None,
    /// An output.
    Output(String),
    /// A surface, and optionally one of its masks.
    Surface {
        /// Surface id.
        id: String,
        /// Selected mask index.
        mask: Option<usize>,
    },
    /// A source.
    Source(String),
}

/// Replaces a surface's whole warp or mask list; coalesces while a handle is dragged.
#[derive(Debug, Clone)]
pub struct SetGeometry {
    /// Surface id.
    pub surface: String,
    /// Which geometry.
    pub what: GeometryKind,
    /// Before.
    pub before: Geometry,
    /// After.
    pub after: Geometry,
}

/// Which part of a surface a [`SetGeometry`] edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryKind {
    /// The warp.
    Warp,
    /// The masks.
    Masks,
    /// The source crop.
    Crop,
    /// How the picture sits on the surface.
    Fit,
}

/// Payload of a [`SetGeometry`].
#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    /// A warp.
    Warp(WarpKind),
    /// A mask list.
    Masks(Vec<Mask>),
    /// A crop rectangle.
    Crop(Crop),
    /// How the picture sits on the surface.
    Fit(Fit),
}

impl SetGeometry {
    fn put(&self, p: &mut Project, geom: &Geometry) {
        let old = matches!(geom, Geometry::Warp(_) | Geometry::Masks(_))
            .then(|| {
                p.surface(&self.surface)
                    .and_then(crate::scan::map_room::cutouts::visible_outline)
            })
            .flatten();
        if let Some(s) = p.surface_mut(&self.surface) {
            match geom {
                Geometry::Warp(w) => s.warp.clone_from(w),
                Geometry::Masks(m) => s.masks.clone_from(m),
                Geometry::Crop(c) => s.crop = *c,
                Geometry::Fit(f) => s.fit = *f,
            }
        }
        if let Some(old) = old {
            crate::scan::map_room::cutouts::sync_parent_cutouts(p, &self.surface, &old);
        }
    }
}

impl Command<Project> for SetGeometry {
    fn apply(&self, p: &mut Project) {
        self.put(p, &self.after);
    }
    fn revert(&self, p: &mut Project) {
        self.put(p, &self.before);
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(format!("geometry:{}:{:?}", self.surface, self.what))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.surface == self.surface && l.what == self.what => {
                self.after = l.after.clone();
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Source kind for a file or folder picked or dropped, by extension.
pub fn source_kind_for(path: &Path) -> Option<SourceKind> {
    let text = path.to_string_lossy().into_owned();
    if path.is_dir() {
        return Some(SourceKind::Sequence {
            path: text,
            fps: 25.0,
            playback: Playback::default(),
        });
    }
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" => Some(SourceKind::Image { path: text }),
        "gif" => Some(SourceKind::Sequence {
            path: text,
            fps: 25.0,
            playback: Playback::default(),
        }),
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" | "mpg" | "mpeg" | "wmv" => {
            Some(SourceKind::Video {
                path: text,
                playback: Playback::default(),
            })
        }
        _ => None,
    }
}

/// File extensions the media dialog offers.
pub const MEDIA_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "mp4", "mov", "mkv", "webm", "avi", "m4v", "mpg", "mpeg", "wmv",
];

/// The editor's model.
#[allow(clippy::struct_excessive_bools)]
pub struct Editor {
    /// Current project.
    pub project: Project,
    /// Where it lives, once saved.
    pub path: Option<PathBuf>,
    /// Undo history.
    pub history: History<Project>,
    /// What was changed live, which Undo and Redo leave as it is (see [`undo_live`]).
    live_set: undo_live::LiveSet,
    /// Inspector selection.
    pub selection: Selection,
    /// Unsaved changes.
    pub dirty: bool,
    /// Locked show mode.
    pub show_mode: bool,
    /// Autosave timer.
    pub autosave: Autosave,
    /// OSC server when enabled.
    pub osc: Option<OscServer>,
    /// Last status line.
    pub status: String,
    /// What could not be done, until the window that shows it takes it ([`Editor::problem`]).
    pub problem: Option<String>,
    /// An effect on the wall that is not in the show: see [`Editor::try_on_wall`].
    try_out: Option<try_out::TryOut>,
    /// Opened sources.
    pub sources: SourceSet,
    /// Where camera content finds its cameras: the platform's, or stand-ins in tests.
    pub cameras: Arc<dyn CameraBackend>,
    /// Mask raster cache for scene building.
    pub mask_cache: MaskCache,
    /// Output windows the user has opened (ids).
    pub open_outputs: Vec<String>,
    /// Time of the last Escape press in show mode (double-tap exits).
    pub escape_armed: Option<Instant>,
    /// The last change a controller or a live fader made, as `address = value`, for display.
    pub last_patch: Option<String>,
    /// An autosave newer than the project, offered for recovery.
    pub recovery: Option<PathBuf>,
    /// Autosave file holding this editor's unsaved edits (only this one may be deleted).
    pub autosaved: Option<PathBuf>,
    /// Id marking this editor's autosaves (`autosave::writer_id`).
    pub autosave_id: String,
    /// Adopted autosave and its original mark (ours to delete unless overwritten).
    pub autosave_adopted: Option<(PathBuf, Option<String>)>,
    /// True while another window's autosave holds our place (said once on the status line).
    pub autosave_held: bool,
    /// Ordered background writer for autosaves, kept live settings, room and override files.
    pub disk_writer: crate::disk_writer::DiskWriter,
    /// Last known outer position (points) of each open output window.
    pub window_positions: std::collections::HashMap<String, (f32, f32)>,
    /// Open projector windows that should fill their display and say they do not.
    pub windows_not_fullscreen: std::collections::HashSet<String>,
    /// Every projector shows a small dot: a camera is on, and the dot is asked for.
    pub camera_dot: bool,
    /// Session-only consent. A project file cannot grant access to personal media.
    pub share_assistant_media: bool,
    /// Which cameras see which projectors, as far as it was checked.
    pub sightings: crate::sighting::Sightings,
    /// The ring of Borrow a Colour, and what its walls were told.
    pub borrow: crate::borrow_ring::Borrow,
    /// Outputs flash their id and colour until this instant.
    pub identify_until: Option<Instant>,
    /// Additional surfaces selected with Shift-click (the primary is in `selection`).
    pub extra_selected: Vec<String>,
    /// An action waiting for the user to decide about unsaved changes.
    pub pending: Option<Pending>,
    /// Handles are drawn on the output windows while editing.
    pub edit_on_wall: bool,
    /// Cue playback.
    pub cues: CueRunner,
    /// Selected cue in the cue list.
    pub selected_cue: Option<usize>,
    /// Open MIDI port.
    pub midi: Option<MidiListener>,
    /// Address (and mode) waiting for the next MIDI message to map it.
    pub midi_learn: Option<(String, MidiMode)>,
    /// Last MIDI message seen, for display.
    pub last_midi: Option<MidiEvent>,
    /// OSC feedback destination.
    pub feedback: Option<OscFeedback>,
    /// Recording ask queued for the app's recorder tick.
    pub record_ask: Option<crate::record::Ask>,
    /// Caller identity for `record_ask`.
    pub record_asker: Option<lumap_core::recording_consent::RecordingAsker>,
    /// Two-second live-show stop guard for shortcuts and controllers.
    pub record_stop_guard: lumap_core::recording_consent::LiveStopGuard,
    /// One-time notice tracker for legacy movement-to-record ties.
    pub legacy_movement_record_notice: lumap_core::recording_consent::LegacyMovementNotice,
    /// A recording is under way (the app says so each frame), for the phone remote.
    pub recording: bool,
    /// What this computer agreed to for this show: camera view, microphone, internet.
    pub consents: crate::consents::Keeper,
    /// What belongs to this computer and not to the show (see [`private_here`]).
    here: private_here::Here,
    /// When the projectors' sync flash for a recording began, while it shows.
    pub sync_flash: Option<Instant>,
    /// Phone remote server.
    pub remote: Option<RemoteServer>,
    /// Projector scans, loaded in the background.
    pub scans: super::scan::ScanStore,
    /// While a scan runs: the projector showing a pattern, and the pattern. Every other open
    /// projector shows black.
    pub scan_pattern: Option<(String, Arc<lumap_sources::Frame>)>,
    /// The Set up tool on the wall (see [`tool_stage`]).
    tool: tool_stage::ToolStage,
    /// After a scan lands: the reveal playing on the scanned projectors.
    pub reveal: Option<super::scan::reveal::Reveal>,
    /// Where the wall glows for the edge of the room that is pointed at in a list.
    pub edge_glow: edge_glow::EdgeGlow,
    /// Counts the patterns a scan has put up, so a projector window can say which one it drew.
    pub scan_generation: u64,
    /// What the scanned projector's window has drawn on its display: the pattern's generation
    /// and how many frames it has drawn it for, once the window fills its display.
    pub scan_shown: Option<ScanShown>,
    /// Where a tracked hand points on each projector (normalised) and whether it pinches.
    pub hand_cursor: std::collections::HashMap<String, (lumap_core::geom::Vec2, bool)>,
    /// Whether hands are followed, and the paint a wipe took off.
    pub hands: hands::Hands,
    /// The camera zone or gesture being taught, and what it is for.
    pub cam_learn: Option<CamLearn>,
    /// Bumped whenever every source is reopened, so the app can attach live room content.
    pub sources_epoch: u64,
    /// The films and pictures of the show just opened that are still on their way.
    pub arriving: Arriving,
    /// The content a live show has said cannot be shown.
    said_trouble: content_trouble::SaidTrouble,
    /// What the show's room views have been handed (see [`super::room_view`]).
    pub room_views: super::room_view::RoomViews,
    /// When each room effect was last asked for its big moment.
    pub moments: big_moment::Asked,
    /// The show's music, playing.
    pub jukebox: super::jukebox::Jukebox,
    /// The ambient scene's sounds, playing.
    pub ambient_sound: super::ambient_sound::AmbientSound,
    /// Hears the songs and the ambient sounds for the looks that move with the music.
    pub pulse: super::pulse::PulseFollower,
    /// Latest snapshot of music played outside lumap (updated each [`Editor::hear_music`]).
    pub last_outside: lumap_sources::now_playing::OutsideHearing,
    /// Reads picked songs and listens to the music for a show, in the background.
    pub maker: super::showmaker::ShowMaker,
    /// What it has finished that waits for a show to be over ([`Editor::new_show_note`]).
    waiting: new_show::Waiting,
    /// When the ambient scene plays (the scene itself is in the project).
    pub ambient: lumap_core::ambient::Flow,
    /// Since when the ambient scene has been fully on and nobody has touched anything.
    pub ambient_on_since: Option<f64>,
    /// The hour (0 to 24) the ambient scene is at: `None` while no piece has hours of its own.
    pub ambient_time: Option<f64>,
    /// The last hour that had a piece to draw: what fades to dark when its part of the day ends
    /// ([`Editor::ambient_drawn_hour`]).
    pub ambient_last_drawn: Option<f64>,
    /// An hour being looked at (*Preview an hour*): the editor's own picture shows the ambient
    /// scene as it is then. The wall, the automations and the lamp never read it.
    pub preview_hour: Option<f64>,
    /// An hour held on the wall for a photograph ([`Editor::hold_hour`]).
    pub held_hour: Option<room_time::HeldHour>,
    /// The ambient piece picked in the Ambient workspace (its inspector shows it), by id.
    pub ambient_selected: Option<String>,
    /// Room presence from the camera, and the manual override.
    pub presence: ambient_presence::PresenceRoom,
    /// Room ambient file path (`ambient-room.toml`); `None` disables persistence.
    pub room_file: Option<PathBuf>,
    /// Where the show lived before it was where it is now.
    homes: super::scan::home::Homes,
    /// Projector settings changed while live, on their way to the show file.
    pub kept: keep::Kept,
    /// Game Mode runtime state.
    pub game: game::GameRuntime,
    /// Authoritative projector stage ownership and Hold Wall snapshot runtime.
    pub stage: stage::StageArbiter,
    /// Centralized typed command dispatch bus, audit log, and event stream.
    pub bus: command_bus::CommandBus,
    /// IFTTT rules & incoming notification runtime state.
    pub rules: rules::RuleRuntime,
    /// The one notification road's memory: what came lately, for de-duplication and floods.
    pub notices: notify::NoticeGate,
    /// Spatial AI Companion runtime (`lumap.companion.v1`).
    pub companion: companion::CompanionRuntime,
    /// Step-aside runtime for readable ambient pieces.
    pub step_aside: step_aside::StepAsideRuntime,
    /// Latest power & battery status snapshot evaluated against user settings.
    pub power: crate::settings::PowerStatus,
    /// Per-frame rendered scene cache keyed by output id (active during UI render pass only).
    pub frame_scenes: Option<std::collections::HashMap<String, Arc<lumap_render::Scene>>>,
    /// Where workers ask the app's renderer for a scene as pixels.
    pub reader: lumap_render::gpu_read::SceneReader,
    /// Show time (`sources.time()`) of the last HTTP remote snapshot publish.
    remote_published_at: Option<f64>,
    /// Bound port of the `RemoteServer` on the last publish (resets throttle if replaced).
    remote_published_port: Option<u16>,
    /// Marks local edits / control changes so `poll_remote` publishes immediately.
    pub remote_dirty: bool,
    /// Preferred host IP for phone remote links and QR codes (`None` auto-picks default route).
    pub remote_host: Option<std::net::IpAddr>,
    /// Per-projector beam-shadow raster mask computed each frame (`crate::beam`).
    pub beams: std::collections::HashMap<String, Arc<lumap_render::scene::BeamRaster>>,
    /// What the Map inspector says of the wall ([`Editor::wall_advice()`]).
    pub wall_advice: wall_check::WallAdvice,
    /// What beam dimming does now, a line per projector, by camera slot.
    pub beam_notes: std::collections::HashMap<String, Vec<String>>,
    /// Fixed wall-clock seconds read once from `LUMAP_CLOCK_TIME`, avoiding per-frame env lookups.
    pub fixed_clock_secs: Option<f64>,
    /// Cache of last solar ephemeris lookup.
    pub(super) sun_cache:
        std::sync::Mutex<Option<(SunCacheKey, Option<lumap_core::sun::SunTimes>)>>,
    /// Measured room luminance from scan black frame, dark camera frame, or phone light sensor.
    pub room_light: Option<lumap_sources::room_light::RoomLightReading>,
    /// Per-piece ambient frame lint findings from `/lab/ambient/lint` and `ambient_put`.
    pub ambient_lint:
        std::collections::HashMap<String, Vec<lumap_vision::ambient_lint::LintFinding>>,
    /// Phone remote assistant snapshot and queued commands.
    pub remote_assistant: Option<serde_json::Value>,
    /// Pending assistant prompts queued by the phone remote UI. An answer to a Co-Pilot card is
    /// queued wrapped in `RemoteCommand::Asked` with who gave it
    /// ([`copilot_card::copilot_card_answer`]).
    pub pending_phone_assistant: Vec<lumap_control::web::RemoteCommand>,
    /// Authoritative show A/V sync clock coordinator and mutual buffer hold.
    pub av_sync: AvSyncCoordinator,
    /// Active pre-show countdown waiting to fire GO.
    pub countdown: Option<music::ActiveCountdown>,
    /// A setlist's countdown to its next show, while one runs: seconds left, seconds in all
    /// and what to say. The projectors show it as they show the show's own countdown.
    pub setlist_countdown: Option<(f64, f64, String)>,
    /// When GO (the next cue) was last pressed, on the show clock: what the GO guard measures
    /// a doubled press from.
    pub last_go: Option<f64>,
    /// Incremented on every change to `project.blackout` so camera blackout holders notice even
    /// an off-then-on press between two camera reports.
    pub blackout_epoch: u64,
    blackout_seen: bool,
    /// The fader range the control being learned gets (`None`: the whole 0 to 1).
    pub midi_learn_range: Option<(f64, f64)>,
    /// Why the MIDI port that was asked for is not open, until one opens or it is switched off.
    pub midi_error: Option<String>,
    /// Why the OSC port that was asked for does not listen, until one does or it is switched
    /// off.
    pub osc_error: Option<String>,
    /// A timed Master fade to black or back, while one runs, and the level it goes back to.
    pub master_fade: master_fade::MasterRamp,
    /// Unique per-open-show id so delayed async pickers never land on another unsaved show.
    pub session_id: u64,
    /// Per-session live screen/window share runtime & picker state.
    pub screens: screens::ScreensState,
    /// Non-persisted privacy state for covering/auto-locking live screen shares.
    pub cover_screens: lumap_core::screens_privacy::CoverScreensState,
    /// Transient runtime policy gating OS phone pointer and Couch Keyboard input.
    pub couch_policy: lumap_control::web::trackpad_keyboard::CouchAccessPolicy,
    /// Multi-phone trackpad arbitration (last-touch wins, 0.5 s drag auto-release).
    pub trackpad_arbiter: lumap_core::couch_input::TrackpadArbiter,
    /// Platform-isolated synthetic mouse/keyboard injector (`live_input::input_inject`).
    pub input_injector: lumap_sources::live_input::input_inject::OsInputInjector,
    /// Web pages on surfaces and shared windows worked from a phone.
    pub window_remote: window_remote::WindowRemote,
    /// Timestamp (secs) of previous desktop-lock/sleep-gap check.
    pub last_lock_check_secs: Option<f64>,
    /// Timestamp (secs) of last synchronous OS desktop-security query (throttled to >= 0.25 s).
    pub last_desktop_poll_secs: Option<f64>,
}

/// Cache key for solar ephemeris lookups.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SunCacheKey {
    pub day: i64,
    pub offset: i32,
    pub lat_bits: u64,
    pub lon_bits: u64,
}

/// Something the user asked for that would lose unsaved changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// Quit the application.
    Close,
    /// Install a verified update, restarting the editor.
    InstallUpdate,
    /// Start a new project.
    New,
    /// Start a new project while keeping the existing outputs, scans, and open windows.
    NewKeepOutputs,
    /// Start a new project with one projector on each display besides the editor's.
    NewForDisplays,
    /// Open this project.
    Open(PathBuf),
    /// Open this project and put last night back as it was, never going live by itself.
    ContinueLastNight(PathBuf),
    /// Start a new show from this saved room.
    StartFromSpot(PathBuf),
    /// Start from the demo with this many projectors.
    Demo(usize),
    /// Play the playlist from this entry.
    Playlist(usize),
    /// First light: the guided first run, which makes a show of its own.
    FirstLight,
}

/// Geometry operations offered by the Align menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignOp {
    /// Mirror left/right.
    FlipHorizontal,
    /// Mirror top/bottom.
    FlipVertical,
    /// Quarter turn clockwise.
    RotateQuarter,
    /// Cover the whole output.
    FitOutput,
    /// Move to the output centre.
    Centre,
    /// Largest centred rectangle with the source's aspect ratio.
    MatchSourceAspect,
}

/// The folder the file at `path` is in, which its content is looked for in: the folder lumap was
/// started in for a show not saved yet, or one opened by its bare file name. Made absolute, so a
/// relative media name is never handed on as something `ffmpeg` or Windows reads another way.
fn folder_of(path: Option<&Path>) -> PathBuf {
    lumap_sources::local_path::show_folder(path)
}

impl Editor {
    /// Bumps [`Self::blackout_epoch`] whenever `project.blackout` changed since the last check,
    /// returning the current epoch.
    pub fn sync_blackout_epoch(&mut self) -> u64 {
        if self.project.blackout != self.blackout_seen {
            self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
            self.blackout_seen = self.project.blackout;
        }
        self.blackout_epoch
    }

    /// Bumps [`Self::blackout_epoch`] even when `project.blackout` is written twice in one frame.
    pub fn bump_blackout_epoch(&mut self) {
        self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
        self.blackout_seen = self.project.blackout;
    }

    /// Says that something could not be done and what to do about it. It stays on the screen
    /// until somebody closes it, where [`Editor::status`] goes by itself after a few seconds
    /// and is for good news.
    pub fn problem(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.status.clone_from(&text);
        self.problem = Some(text);
    }

    /// Creates an editor around a project.
    pub fn new(project: Project, path: Option<PathBuf>) -> Self {
        Self::with_cameras(project, path, camera::backend())
    }

    /// [`Editor::new`] with camera content reaching its cameras through `cameras`.
    ///
    /// No camera is opened here, however slow: camera content starts its camera on a thread of
    /// its own and is black until the first picture arrives.
    #[allow(clippy::too_many_lines)]
    pub fn with_cameras(
        project: Project,
        path: Option<PathBuf>,
        cameras: Arc<dyn CameraBackend>,
    ) -> Self {
        let dir = crate::consents::default_dir();
        Self::with_cameras_in(project, path, cameras, dir, Opening::Now)
    }

    /// [`Editor::with_cameras`] with this computer's consents kept in the settings folder
    /// `consent_dir`. What the show's file turns on that this computer has not agreed to for
    /// it is off before any content opens, which then opens as `content` says.
    #[allow(clippy::too_many_lines)]
    fn with_cameras_in(
        mut project: Project,
        path: Option<PathBuf>,
        cameras: Arc<dyn CameraBackend>,
        consent_dir: Option<PathBuf>,
        content: Opening,
    ) -> Self {
        static NEXT_SESSION_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let dir = consent_dir.as_deref();
        let here = private_here::Here::open(&mut project, path.as_deref(), dir, cameras.scope());
        let file_said = crate::consents::ShowConsents::of(&project);
        let opening = crate::consents::gate(&mut project, path.as_deref(), consent_dir.as_deref());
        let consents = crate::consents::Keeper {
            last: Some((path.clone(), crate::consents::ShowConsents::of(&project))),
            dir: consent_dir,
            opening,
            file_said,
            touched: crate::consents::ShowConsents::default(),
            ..crate::consents::Keeper::default()
        };
        let session_id = NEXT_SESSION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base = folder_of(path.as_deref());
        // Where a controller lay when the show was saved says nothing of where it is now. One
        // that was made a lamp stands where it stood.
        project.game.controller_location = None;
        crate::scan::beacon::forget_lost(None, &mut project);
        let (sources, status, arriving) = Self::open_content_as(&project, &base, &cameras, content);
        let initial_hands_off = project.camera.hands_off;
        let initial_blackout = project.blackout;
        Self {
            project,
            path,
            history: History::default(),
            live_set: undo_live::LiveSet::default(),
            selection: Selection::None,
            dirty: false,
            show_mode: false,
            autosave: Autosave::new(autosave::DEFAULT_INTERVAL),
            osc: None,
            status,
            problem: None,
            try_out: None,
            sources: SourceSet::open(&Project::default(), &base).0,
            cameras,
            mask_cache: MaskCache::default(),
            open_outputs: Vec::new(),
            escape_armed: None,
            last_patch: None,
            recovery: None,
            autosaved: None,
            autosave_id: autosave::writer_id(),
            autosave_adopted: None,
            autosave_held: false,
            disk_writer: Default::default(),
            window_positions: std::collections::HashMap::new(),
            windows_not_fullscreen: std::collections::HashSet::new(),
            camera_dot: false,
            share_assistant_media: false,
            sightings: crate::sighting::Sightings::default(),
            borrow: crate::borrow_ring::Borrow::default(),
            identify_until: None,
            extra_selected: Vec::new(),
            pending: None,
            edit_on_wall: true,
            cues: CueRunner::default(),
            selected_cue: None,
            midi: None,
            midi_learn: None,
            last_midi: None,
            feedback: None,
            record_ask: None,
            record_asker: None,
            record_stop_guard: Default::default(),
            legacy_movement_record_notice: Default::default(),
            recording: false,
            consents,
            here,
            sync_flash: None,
            remote: None,
            scans: super::scan::ScanStore::default(),
            scan_pattern: None,
            tool: tool_stage::ToolStage::default(),
            reveal: None,
            edge_glow: edge_glow::EdgeGlow::default(),
            scan_generation: 0,
            scan_shown: None,
            hand_cursor: std::collections::HashMap::new(),
            hands: hands::Hands::with_off(initial_hands_off),
            cam_learn: None,
            sources_epoch: 0,
            arriving,
            said_trouble: content_trouble::SaidTrouble::default(),
            room_views: super::room_view::RoomViews::default(),
            moments: big_moment::Asked::default(),
            jukebox: super::jukebox::Jukebox::default(),
            ambient_sound: super::ambient_sound::AmbientSound::default(),
            pulse: super::pulse::PulseFollower::default(),
            last_outside: lumap_sources::now_playing::OutsideHearing::default(),
            maker: super::showmaker::ShowMaker::default(),
            waiting: new_show::Waiting::default(),
            ambient: lumap_core::ambient::Flow::new(),
            ambient_on_since: None,
            ambient_time: None,
            ambient_last_drawn: None,
            preview_hour: None,
            held_hour: None,
            ambient_selected: None,
            presence: ambient_presence::PresenceRoom::default(),
            room_file: None,
            homes: super::scan::home::Homes::default(),
            kept: keep::Kept::default(),
            game: game::GameRuntime::default(),
            stage: stage::StageArbiter::default(),
            bus: command_bus::CommandBus::default(),
            rules: rules::RuleRuntime::default(),
            notices: notify::NoticeGate::default(),
            companion: companion::CompanionRuntime::default(),
            step_aside: step_aside::StepAsideRuntime::default(),
            power: crate::settings::PowerStatus::default(),
            frame_scenes: None,
            reader: lumap_render::gpu_read::SceneReader::default(),
            remote_published_at: None,
            remote_published_port: None,
            remote_dirty: true,
            remote_host: None,
            beams: std::collections::HashMap::new(),
            beam_notes: std::collections::HashMap::new(),
            wall_advice: wall_check::WallAdvice::default(),
            fixed_clock_secs: room_time::fixed_clock(),
            sun_cache: std::sync::Mutex::new(None),
            room_light: None,
            ambient_lint: std::collections::HashMap::new(),
            remote_assistant: None,
            pending_phone_assistant: Vec::new(),
            av_sync: AvSyncCoordinator::new(),
            countdown: None,
            setlist_countdown: None,
            last_go: None,
            blackout_epoch: 0,
            blackout_seen: initial_blackout,
            midi_learn_range: None,
            midi_error: None,
            osc_error: None,
            master_fade: master_fade::MasterRamp::default(),
            session_id,
            screens: screens::ScreensState::default(),
            cover_screens: lumap_core::screens_privacy::CoverScreensState::new(),
            couch_policy: lumap_control::web::trackpad_keyboard::CouchAccessPolicy::default(),
            trackpad_arbiter: lumap_core::couch_input::TrackpadArbiter::new(),
            input_injector: lumap_sources::live_input::input_inject::OsInputInjector::new(),
            window_remote: window_remote::WindowRemote::new(),
            last_lock_check_secs: None,
            last_desktop_poll_secs: None,
        }
        .with_sources(sources)
        .with_hydrated_room_extras()
    }

    /// Opens a project's content, and says for the status bar how that went.
    fn open_content(
        project: &Project,
        base: &Path,
        cameras: &Arc<dyn CameraBackend>,
    ) -> (SourceSet, String) {
        let (mut sources, errors) = SourceSet::open_with(project, base, cameras);
        sources.poll();
        let status = if errors.is_empty() {
            String::from("ready")
        } else {
            editor_ops::failed_to_open(&errors)
        };
        (sources, status)
    }

    fn with_sources(mut self, sources: SourceSet) -> Self {
        self.sources = sources;
        self.sync_game_source();
        self.sync_companion_source();
        self
    }

    fn with_hydrated_room_extras(mut self) -> Self {
        self.hydrate_room_extras_from_project();
        self
    }

    /// Opens a project file.
    pub fn open(path: &Path) -> Result<Self, lumap_core::project::ProjectError> {
        Self::open_with(path, camera::backend())
    }

    /// [`Editor::open`] with camera content reaching its cameras through `cameras`.
    pub fn open_with(
        path: &Path,
        cameras: Arc<dyn CameraBackend>,
    ) -> Result<Self, lumap_core::project::ProjectError> {
        Self::open_in(path, cameras, crate::consents::default_dir())
    }

    /// [`Editor::open_with`] with this computer's consents kept in the settings folder
    /// `consent_dir` (a test gives each computer a folder of its own). Its films and pictures
    /// open on threads of their own and fill in as they arrive (see [`Editor::arriving`]).
    pub fn open_in(
        path: &Path,
        cameras: Arc<dyn CameraBackend>,
        consent_dir: Option<PathBuf>,
    ) -> Result<Self, lumap_core::project::ProjectError> {
        Self::open_in_as(path, cameras, consent_dir, Opening::Later(None, None))
    }

    /// [`Editor::open_in`] with the content opened as `opening` says.
    pub(crate) fn open_in_as(
        path: &Path,
        cameras: Arc<dyn CameraBackend>,
        consent_dir: Option<PathBuf>,
        opening: Opening,
    ) -> Result<Self, lumap_core::project::ProjectError> {
        let (project, repaired) = Project::load_repaired(path)?;
        let file = Some(path.to_path_buf());
        let mut editor = Self::with_cameras_in(project, file, cameras, consent_dir, opening);
        // Every message of opening is kept, in this order; none replaces another.
        let mut said: Vec<String> = Vec::new();
        // Opening a show never changes its file: the next save brings the scan along.
        if super::scan::home::waits(&editor.project) {
            said.push(super::scan::home::WAITS.into());
        }
        // A show someone sent may name a projector anything: it still opens, without a scan
        // folder for that projector.
        let odd = editor
            .project
            .outputs
            .iter()
            .map(|o| o.id.as_str())
            .find(|id| !super::scan::folders::is_plain_name(id))
            .map(super::scan::folders::odd_id);
        said.extend(odd);
        // What opening put right (numbers the app could not use) is said, never hidden.
        said.extend(repaired);
        said.extend(newer_file::opened(path));
        said.extend(hooks_without_secret(&editor.project));
        // What the file turns on that this computer has not agreed to for this show.
        said.extend(editor.consents.opening.take());
        said.extend(editor.here_opening());
        if !said.is_empty() {
            editor.status = said.join(" ");
        }
        Ok(editor)
    }
}

/// The sentence for inbound webhooks saved with no secret (by an older lumap): they answer
/// nobody until one is set, which the owner hears once, on opening.
fn hooks_without_secret(project: &Project) -> Option<String> {
    let ids: Vec<&str> = project
        .smart_home
        .inbound_hooks
        .iter()
        .filter(|h| !h.has_secret())
        .map(|h| h.id.as_str())
        .collect();
    match ids.as_slice() {
        [] => None,
        [id] => Some(format!(
            "The inbound webhook {id} has no secret, so it answers nobody until you set one \
             in Smart Home & Webhooks."
        )),
        _ => Some(format!(
            "The inbound webhooks {} have no secret, so they answer nobody until you set one \
             in Smart Home & Webhooks.",
            ids.join(", ")
        )),
    }
}

mod ambient_atmosphere;
mod ambient_presets;
mod ambient_recipes;
mod arcade_play;
mod companion_runtime;
mod consent_keep;
mod editor_ops;
mod objects_layout;
mod open_later;
pub mod step_aside;
pub use companion_runtime::ReplyNote;
pub use editor_ops::{measure_white_balance_gain, measure_white_balance_gain_from_scan};
pub use open_later::Arriving;
use open_later::Opening;
pub mod ambient;
pub mod ambient_ask;
pub mod ambient_presence;
pub mod ambient_room;
pub mod ambient_snapshots;
pub mod ambient_studio;
pub mod av_sync;
pub mod beat;
pub mod bedside_dock;
pub mod big_moment;
mod camera_zones;
pub mod cast;
mod cast_qr;
pub mod command_bus;
pub mod companion;
pub mod companion_mic;
pub mod companion_rights;
pub mod companion_tell;
pub mod companion_view;
pub mod content_trouble;
pub mod control;
mod control_batch7;
mod control_midi;
mod control_room_ext;
pub mod copilot_card;
pub mod crowd;
mod cue_edits;
mod disk_sync;
pub mod dropped;
pub mod edge_glow;
pub mod game;
pub mod game_dev;
mod game_input;
pub mod game_osc;
pub mod game_players;
pub mod game_scores;
pub mod groups;
pub mod hands;
pub mod keep;
pub mod lamp_glow;
pub mod lamp_placing;
pub mod lamps;
pub mod live_checks;
pub mod master_fade;
pub mod media_fit;
mod music;
mod new_show;
pub mod newer_file;
pub mod notify;
mod objects;
pub(crate) use objects::{starting_content, surface_shaped};
pub mod osc_queue;
pub mod own_games;
mod owner_only;
pub mod pad_book;
pub mod pad_live;
pub mod pad_motion;
pub mod pad_seats;
pub mod pads;
pub mod palette_sampler;
pub mod phone_pointer;
pub mod phones;
pub mod player_seats;
pub mod private_here;
pub mod quiet;
mod readiness;
mod rebuild_song;
pub mod reconcile;
pub mod room_audio;
pub mod room_edges;
pub mod room_games;
mod room_time;
pub mod roster;
mod rule_steps;
pub mod rule_tries;
pub mod rules;
mod rules_hands;
mod rules_watch;
pub mod screens;
pub mod screens_back;
pub mod selection;
mod session;
pub mod shortcuts;
pub mod sketchpad;
mod smart_home_state;
pub mod soundboard;
mod source_group;
pub mod spatial_menu;
pub mod stage;
mod steps;
mod story_pack_load;
use steps::SetSourceKind;
pub use steps::Snapshot;
pub mod stick_rest;
mod surface_parts;
pub mod text_places;
pub mod tool_stage;
pub mod try_out;
mod undo_live;
mod waking;
mod wall_check;
pub mod wall_says;
pub mod widget_publish;
pub mod window_remote;
pub use av_sync::{AvSyncCoordinator, AvSyncPhase, AvSyncStep, ShowAvSyncMode};
pub(crate) use companion_runtime::surface_shape;
pub use music::{Transport, CROSSFADE};
pub use readiness::{CameraFreeFix, CameraFreeIssue, Check, Fix, PlacedReport, Readiness};
pub use selection::SelectionSet;
pub use session::{no_scan_words, GivenUp, NOT_LIVE, PUT_BACK_STEP};
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod ambient_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod beat_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod control_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod cue_edits_tests;
#[cfg(test)]
#[path = "disk_writer_tests.rs"]
mod disk_writer_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod keep_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod music_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod music_transport_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod new_show_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod open_repair_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod perform_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod room_edges_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod save_as_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod two_windows_tests;

/// A scan pattern a projector window has put on its display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanShown {
    /// The projector.
    pub projector: String,
    /// The pattern's [`Editor::scan_generation`].
    pub generation: u64,
    /// Frames the window has drawn it for, filling its display.
    pub frames: u32,
}
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod folder_tests {
    use super::folder_of;
    #[test]
    fn a_show_opened_by_its_bare_name_looks_for_its_content_in_an_absolute_folder() {
        for path in [Some(std::path::Path::new("show.lumap.toml")), None] {
            let base = folder_of(path);
            assert!(base.is_absolute() && base == std::path::absolute(".").unwrap());
        }
        let nested = folder_of(Some(std::path::Path::new("shows/a.lumap.toml")));
        assert!(nested.is_absolute() && nested.ends_with("shows"));
    }
}
