//! Editor state and every edit operation, kept free of egui so it can be tested headless.

use crate::autosave::{self, Autosave};
use lumap_control::feedback::OscFeedback;
use lumap_control::midi::MidiListener;
use lumap_control::web::RemoteServer;
use lumap_control::OscServer;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Crop, Playback, Project, SourceKind};
use lumap_core::undo::{Command, History, SetValue};
use lumap_core::{
    ambient::Phase,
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
}

impl Command<Project> for SetGeometry {
    fn apply(&self, p: &mut Project) {
        if let Some(s) = p.surface_mut(&self.surface) {
            match &self.after {
                Geometry::Warp(w) => s.warp.clone_from(w),
                Geometry::Masks(m) => s.masks.clone_from(m),
                Geometry::Crop(c) => s.crop = *c,
            }
        }
    }
    fn revert(&self, p: &mut Project) {
        if let Some(s) = p.surface_mut(&self.surface) {
            match &self.before {
                Geometry::Warp(w) => s.warp.clone_from(w),
                Geometry::Masks(m) => s.masks.clone_from(m),
                Geometry::Crop(c) => s.crop = *c,
            }
        }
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

/// Snapshot command for structural edits (add/remove things): stores whole projects.
#[derive(Debug, Clone)]
pub struct Snapshot {
    before: Arc<Project>,
    after: Arc<Project>,
}

/// Replaces one source's kind in place; coalesces slider/colour drags until [`Editor::commit`].
#[derive(Debug, Clone)]
struct SetSourceKind {
    id: String,
    before: SourceKind,
    after: SourceKind,
}

impl Command<Project> for SetSourceKind {
    fn apply(&self, p: &mut Project) {
        if let Some(s) = p.sources.iter_mut().find(|s| s.id == self.id) {
            s.kind.clone_from(&self.after);
        }
    }
    fn revert(&self, p: &mut Project) {
        if let Some(s) = p.sources.iter_mut().find(|s| s.id == self.id) {
            s.kind.clone_from(&self.before);
        }
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(format!("source:{}", self.id))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.id == self.id => {
                self.after.clone_from(&l.after);
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Command<Project> for Snapshot {
    fn apply(&self, p: &mut Project) {
        *p = (*self.after).clone();
    }
    fn revert(&self, p: &mut Project) {
        *p = (*self.before).clone();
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
pub struct Editor {
    /// Current project.
    pub project: Project,
    /// Where it lives, once saved.
    pub path: Option<PathBuf>,
    /// Undo history.
    pub history: History<Project>,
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
    /// Patches received from OSC since the last frame, for display.
    pub last_patch: Option<String>,
    /// An autosave newer than the project, offered for recovery.
    pub recovery: Option<PathBuf>,
    /// Last known outer position (points) of each open output window.
    pub window_positions: std::collections::HashMap<String, (f32, f32)>,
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
    /// A controller, a key or a button asked to start or stop the recording; the app takes it.
    pub record_ask: Option<crate::editor::record::Ask>,
    /// A recording is under way (the app says so each frame), for the phone remote.
    pub recording: bool,
    /// Phone remote server.
    pub remote: Option<RemoteServer>,
    /// Projector scans, loaded in the background.
    pub scans: super::scan::ScanStore,
    /// While a scan runs: the projector showing a pattern, and the pattern. Every other open
    /// projector shows black.
    pub scan_pattern: Option<(String, std::sync::Arc<lumap_sources::Frame>)>,
    /// After a scan lands: the reveal playing on the scanned projectors.
    pub reveal: Option<super::scan::reveal::Reveal>,
    /// Counts the patterns a scan has put up, so a projector window can say which one it drew.
    pub scan_generation: u64,
    /// What the scanned projector's window has drawn on its display: the pattern's generation
    /// and how many frames it has drawn it for, once the window fills its display.
    pub scan_shown: Option<ScanShown>,
    /// Where a tracked hand points on each projector (normalised) and whether it pinches.
    pub hand_cursor: std::collections::HashMap<String, (lumap_core::geom::Vec2, bool)>,
    /// A camera zone or gesture waiting to be learned: the address and the mode.
    pub cam_learn: Option<(String, MidiMode)>,
    /// Bumped whenever every source is reopened, so the app can attach live room content.
    pub sources_epoch: u64,
    /// What the show's room views have been handed (see [`super::room_view`]).
    pub room_views: super::room_view::RoomViews,
    /// The show's music, playing.
    pub jukebox: super::jukebox::Jukebox,
    /// The ambient scene's sounds, playing.
    pub ambient_sound: super::ambient_sound::AmbientSound,
    /// Reads picked songs and listens to the music for a show, in the background.
    pub maker: super::showmaker::ShowMaker,
    /// When the ambient scene plays (the scene itself is in the project).
    pub ambient: lumap_core::ambient::Flow,
    /// Since when the ambient scene has been fully on and nobody has touched anything.
    pub ambient_on_since: Option<f64>,
    /// The hour of the day (0 to 24) the ambient scene is at: `None` while no piece has hours
    /// of its own.
    pub ambient_time: Option<f64>,
    /// An hour held in place of the clock's ("show me the night scene"), until let go.
    pub ambient_hour: Option<f64>,
    /// Projector settings changed while live, on their way to the show file.
    pub kept: keep::Kept,
    /// Game Mode runtime state.
    pub game: game::GameRuntime,
    /// IFTTT rules & incoming notification runtime state.
    pub rules: rules::RuleRuntime,
    /// Spatial AI Companion runtime (`lumap.companion.v1`).
    pub companion: companion::CompanionRuntime,
    /// Latest power & battery status snapshot evaluated against user settings.
    pub power: crate::settings::PowerStatus,
    /// Per-frame rendered scene cache keyed by output id (active during UI render pass only).
    pub frame_scenes:
        Option<std::collections::HashMap<String, std::sync::Arc<lumap_render::Scene>>>,
    /// Show time (`sources.time()`) of the last HTTP remote snapshot publish.
    remote_published_at: Option<f64>,
    /// Bound port of the `RemoteServer` on the last publish (resets throttle if replaced).
    remote_published_port: Option<u16>,
    /// Marks local edits / control changes so `poll_remote` publishes immediately.
    pub(super) remote_dirty: bool,
    /// Fixed wall-clock seconds read once from `LUMAP_CLOCK_TIME`, avoiding per-frame env lookups.
    pub(super) fixed_clock_secs: Option<f64>,
    /// Cache of last solar ephemeris lookup.
    pub(super) sun_cache:
        std::sync::Mutex<Option<(SunCacheKey, Option<lumap_core::sun::SunTimes>)>>,
    /// Measured room luminance from scan black frame, dark camera frame, or phone light sensor.
    pub room_light: Option<lumap_sources::room_light::RoomLightReading>,
    /// Per-piece ambient frame lint findings from `/lab/ambient/lint` and `ambient_put`.
    pub ambient_lint:
        std::collections::HashMap<String, Vec<lumap_vision::ambient_lint::LintFinding>>,
    /// Phone remote assistant snapshot and queued commands.
    pub(crate) remote_assistant: Option<serde_json::Value>,
    pub(crate) pending_phone_assistant: Vec<lumap_control::web::RemoteCommand>,
    /// Active pre-show countdown waiting to fire GO.
    pub countdown: Option<music::ActiveCountdown>,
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
    /// Open this project.
    Open(PathBuf),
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

impl Editor {
    /// Creates an editor around a project.
    pub fn new(project: Project, path: Option<PathBuf>) -> Self {
        Self::with_cameras(project, path, camera::backend())
    }

    /// [`Editor::new`] with camera content reaching its cameras through `cameras`.
    ///
    /// No camera is opened here, however slow: camera content starts its camera on a thread of
    /// its own and is black until the first picture arrives.
    pub fn with_cameras(
        project: Project,
        path: Option<PathBuf>,
        cameras: Arc<dyn CameraBackend>,
    ) -> Self {
        let base = path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let (mut sources, errors) = SourceSet::open_with(&project, &base, &cameras);
        sources.poll();
        let status = if errors.is_empty() {
            String::from("ready")
        } else {
            format!("{} piece(s) of content failed to open", errors.len())
        };
        Self {
            project,
            path,
            history: History::default(),
            selection: Selection::None,
            dirty: false,
            show_mode: false,
            autosave: Autosave::new(autosave::DEFAULT_INTERVAL),
            osc: None,
            status,
            sources: SourceSet::open(&Project::default(), &base).0,
            cameras,
            mask_cache: MaskCache::default(),
            open_outputs: Vec::new(),
            escape_armed: None,
            last_patch: None,
            recovery: None,
            window_positions: std::collections::HashMap::new(),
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
            recording: false,
            remote: None,
            scans: super::scan::ScanStore::default(),
            scan_pattern: None,
            reveal: None,
            scan_generation: 0,
            scan_shown: None,
            hand_cursor: std::collections::HashMap::new(),
            cam_learn: None,
            sources_epoch: 0,
            room_views: super::room_view::RoomViews::default(),
            jukebox: super::jukebox::Jukebox::default(),
            ambient_sound: super::ambient_sound::AmbientSound::default(),
            maker: super::showmaker::ShowMaker::default(),
            ambient: lumap_core::ambient::Flow::new(),
            ambient_on_since: None,
            ambient_time: None,
            ambient_hour: None,
            kept: keep::Kept::default(),
            game: game::GameRuntime::default(),
            rules: rules::RuleRuntime::default(),
            companion: companion::CompanionRuntime::default(),
            power: crate::settings::PowerStatus::default(),
            frame_scenes: None,
            remote_published_at: None,
            remote_published_port: None,
            remote_dirty: true,
            fixed_clock_secs: std::env::var(lumap_sources::timepiece::FIXED_TIME_VAR)
                .ok()
                .as_deref()
                .and_then(lumap_sources::timepiece::parse_time),
            sun_cache: std::sync::Mutex::new(None),
            room_light: None,
            ambient_lint: std::collections::HashMap::new(),
            remote_assistant: None,
            pending_phone_assistant: Vec::new(),
            countdown: None,
        }
        .with_sources(sources)
    }

    fn with_sources(mut self, sources: SourceSet) -> Self {
        self.sources = sources;
        self.sync_game_source();
        self.sync_companion_source();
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
        let project = Project::load(path)?;
        Ok(Self::with_cameras(
            project,
            Some(path.to_path_buf()),
            cameras,
        ))
    }

    /// Clears any per-frame scene cache entries after an edit or action.
    pub fn invalidate_frame_scenes(&mut self) {
        if let Some(m) = &mut self.frame_scenes {
            m.clear();
        }
        self.remote_dirty = true;
    }

    /// Folder relative paths resolve against.
    pub fn base_dir(&self) -> PathBuf {
        self.path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new("."))
            .to_path_buf()
    }

    /// Incrementally updates opened sources (after sources were added, removed or edited).
    /// Unchanged sources (including running cameras, videos, generators, and widgets) keep running.
    pub fn reload_sources(&mut self) {
        let errors = self
            .sources
            .reload_diff(&self.project, &self.base_dir(), &self.cameras);
        self.poll_sources(false);
        self.sources_epoch += 1;
        self.invalidate_frame_scenes();
        self.game.bound_sender = None;
        self.sync_game_source();
        self.jukebox.forget();
        if !errors.is_empty() {
            self.status = format!("{} piece(s) of content failed to open", errors.len());
        }
    }

    /// Draws the content for this frame (or all sources when `everything` is set).
    pub fn poll_sources(&mut self, everything: bool) {
        if everything {
            self.sources.poll();
            return;
        }
        let sun = self.today_sun();
        let mut shown: std::collections::HashSet<&str> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.visible && s.opacity > 0.0)
            .map(|s| s.source.as_str())
            .collect();
        if self.ambient.showing() {
            let pieces = self
                .project
                .ambient_pieces_at_with_sun(self.ambient_time, sun);
            shown.extend(pieces.into_iter().map(|(piece, _)| piece.source.as_str()));
        }
        if self.project.companion.enabled {
            shown.insert(lumap_core::companion::COMPANION_SOURCE_ID);
        }
        if self.project.game.enabled {
            shown.insert(lumap_core::game::GAME_SOURCE_ID);
        }
        match &self.selection {
            Selection::Source(id) => {
                shown.insert(id);
            }
            Selection::Surface { id, .. } => {
                if let Some(s) = self.project.surface(id) {
                    shown.insert(&s.source);
                }
            }
            Selection::None | Selection::Output(_) => {}
        }
        // A room view shows its content.
        for s in &self.project.sources {
            if let SourceKind::RoomView { content } = &s.kind {
                if shown.contains(s.id.as_str()) {
                    shown.insert(content);
                }
            }
        }
        self.sources.poll_shown(|id| shown.contains(id));
    }

    /// True while something moves by itself and needs every frame: a fade, a list that runs
    /// itself, music, or the show maker at work.
    pub fn show_busy(&self) -> bool {
        let companion_moving = self.project.companion.enabled
            && ((self.companion.target[0] - self.companion.position[0]).abs() > 1e-3
                || (self.companion.target[1] - self.companion.position[1]).abs() > 1e-3
                || self.companion.speech.is_some()
                || self.companion.camera_person.is_some());
        self.cues.is_fading()
            || self.show_running()
            || self.countdown.is_some()
            || self.maker.busy()
            || companion_moving
            || self.builtin_game_active()
            || matches!(self.ambient.phase(), Phase::FadingIn | Phase::FadingOut)
    }

    /// Starts (or restarts) the OSC server on `port`; `0` disables.
    pub fn set_osc_port(&mut self, port: u16) {
        self.osc = None;
        if port == 0 {
            return;
        }
        match OscServer::bind(("0.0.0.0", port)) {
            Ok(s) => {
                self.status = format!("OSC on port {}", s.local_addr().port());
                self.osc = Some(s);
            }
            Err(e) => {
                let in_use = matches!(
                    e,
                    lumap_control::ControlError::Bind(_, ref io)
                        if io.kind() == std::io::ErrorKind::AddrInUse
                );
                self.status = if in_use {
                    format!(
                        "OSC port {port} is already in use by another app. Change it in Step 4 → Control."
                    )
                } else {
                    e.to_string()
                };
            }
        }
    }

    /// Applies pending OSC patches directly (no undo: live control is not an edit).
    pub fn poll_osc(&mut self) -> usize {
        let Some(osc) = &self.osc else { return 0 };
        let patches = osc.drain();
        let now = self.sources.time();
        let mut applied = 0;
        for patch in patches {
            if self.handle_control(&patch, now) {
                applied += 1;
            }
        }
        applied
    }

    /// Sets a parameter through the undo history, coalescing drags until [`Editor::commit`].
    pub fn set_param(&mut self, address: &str, value: ParamValue) -> bool {
        if self.show_mode {
            return false;
        }
        let Ok(addr) = ParamAddress::parse(address) else {
            return false;
        };
        let Some(before) = self.project.get_param(&addr) else {
            return false;
        };
        if before == value {
            return true;
        }
        if let Some(fb) = &self.feedback {
            fb.send(&ParamPatch {
                address: addr,
                value: value.clone(),
            });
        }
        self.history.push_named(
            &mut self.project,
            format!("Change {address}"),
            Box::new(SetValue {
                key: address.to_string(),
                before,
                after: value,
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Reads a parameter.
    pub fn get_param(&self, address: &str) -> Option<ParamValue> {
        ParamAddress::parse(address)
            .ok()
            .and_then(|a| self.project.get_param(&a))
    }

    /// Replaces a surface's warp through the history.
    pub fn set_warp(&mut self, surface: &str, warp: WarpKind) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.warp.clone()) else {
            return false;
        };
        if before == warp {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Move corners of {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Warp,
                before: Geometry::Warp(before),
                after: Geometry::Warp(warp),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Replaces a surface's crop through the history (coalesces while dragging).
    pub fn set_crop(&mut self, surface: &str, crop: Crop) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.crop) else {
            return false;
        };
        if before == crop {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Crop {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Crop,
                before: Geometry::Crop(before),
                after: Geometry::Crop(crop),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Edits a source's kind in place (transport, generator settings, paths) as one undo step
    /// and pushes the change into the live source without reopening files where possible.
    pub fn edit_source(&mut self, id: &str, f: impl FnOnce(&mut SourceKind)) -> bool {
        self.edit_source_live(id, true, f)
    }

    /// Edits a source's kind in place, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`]. Ambient-owned sources (`OWN_SOURCE`) can also be restyled while live.
    pub fn edit_source_live(
        &mut self,
        id: &str,
        commit: bool,
        f: impl FnOnce(&mut SourceKind),
    ) -> bool {
        let is_ambient = id.starts_with(lumap_core::project::OWN_SOURCE);
        if self.show_mode && !(is_ambient && self.wall_can_be_borrowed()) {
            return false;
        }
        let Some(before) = self.project.source(id).map(|s| s.kind.clone()) else {
            return false;
        };
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            if commit {
                self.history.commit();
            }
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Edit {id}"),
            Box::new(SetSourceKind {
                id: id.to_string(),
                before: before.clone(),
                after: after.clone(),
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        if is_ambient {
            self.ambient_on_since = None;
        }
        let reopen = before.path() != after.path()
            || std::mem::discriminant(&before) != std::mem::discriminant(&after);
        if reopen {
            self.reload_sources();
        } else {
            self.sources.sync(&self.project);
        }
        if self.show_mode {
            self.autosave_now();
            self.keep_ambient_live();
        }
        true
    }

    /// Replaces a surface's masks through the history.
    pub fn set_masks(&mut self, surface: &str, masks: Vec<Mask>) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.masks.clone()) else {
            return false;
        };
        if before == masks {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Edit masks on {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Masks,
                before: Geometry::Masks(before),
                after: Geometry::Masks(masks),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Applies a structural edit as one undo step.
    pub fn edit(&mut self, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_even_live(false, f)
    }

    /// Applies a structural edit as one named undo step.
    pub fn edit_named(&mut self, label: impl Into<String>, f: impl FnOnce(&mut Project)) -> bool {
        let label = label.into();
        let before = self.history.undo_len();
        let ok = self.edit_even_live(false, f);
        if ok && self.history.undo_len() > before {
            self.history.name_top(label);
        }
        ok
    }

    /// Applies a structural edit as one undo step, optionally while live when no show is running.
    pub(super) fn edit_even_live(
        &mut self,
        allow_live: bool,
        f: impl FnOnce(&mut Project),
    ) -> bool {
        if self.show_mode && (!allow_live || !self.wall_can_be_borrowed()) {
            return false;
        }
        let before = Arc::new(self.project.clone());
        let mut after = (*before).clone();
        f(&mut after);
        // A surface or source that went takes its ambient pieces with it, in the same step.
        after.tidy_ambient();
        if after == *before {
            return true;
        }
        let after = Arc::new(after);
        self.history.commit();
        self.history
            .push(&mut self.project, Box::new(Snapshot { before, after }));
        self.history.commit();
        self.dirty = true;
        self.invalidate_frame_scenes();
        if self.show_mode {
            self.autosave_now();
            self.keep_ambient_live();
        }
        true
    }

    /// Ends a drag so the next edit is a new undo step.
    pub fn commit(&mut self) {
        self.history.commit();
    }

    /// Undo.
    pub fn undo(&mut self) -> bool {
        if self.show_mode {
            return false;
        }
        let did = self.history.undo(&mut self.project);
        if did {
            self.dirty = true;
            self.invalidate_frame_scenes();
        }
        did
    }

    /// Redo.
    pub fn redo(&mut self) -> bool {
        if self.show_mode {
            return false;
        }
        let did = self.history.redo(&mut self.project);
        if did {
            self.dirty = true;
            self.invalidate_frame_scenes();
        }
        did
    }

    /// A fresh id with `prefix` that nothing in the project uses.
    pub fn fresh_id(&self, prefix: &str) -> String {
        self.project.fresh_id(prefix)
    }

    /// White-balance gains from bright unclipped scan pixels.
    pub fn measure_output_color_gain(&mut self, id: &str) -> Result<[f64; 3], String> {
        let scan = self
            .scans
            .get(id)
            .ok_or_else(|| format!("Scan projector {id} first to measure a white photo."))?;
        let gain = measure_white_balance_gain(&scan.photo).ok_or_else(|| {
            format!("Projector {id}'s scan photo has no bright unclipped pixels to measure.")
        })?;
        self.edit(move |p| {
            if let Some(out) = p.output_mut(id) {
                out.color.gain = gain;
            }
        });
        self.history.name_top(format!("Measure colour of {id}"));
        self.status = format!(
            "Measured white balance for {id}: R {:.2} · G {:.2} · B {:.2}",
            gain[0], gain[1], gain[2]
        );
        Ok(gain)
    }
}

/// Computes normalised `[R, G, B]` gains (`0.2..=1.0`) from bright unclipped white-lit pixels.
#[must_use]
pub fn measure_white_balance_gain(photo: &lumap_vision::Rgba) -> Option<[f64; 3]> {
    let pixels: Vec<[u8; 4]> = photo
        .data
        .chunks_exact(4)
        .filter_map(|c| {
            let max_c = c[0].max(c[1]).max(c[2]);
            (c[3] >= 128 && (48..252).contains(&max_c)).then_some([c[0], c[1], c[2], max_c])
        })
        .collect();
    if pixels.is_empty() {
        return None;
    }
    let peak = pixels.iter().map(|p| p[3]).max().unwrap_or(0);
    let floor = (u16::from(peak) / 3).max(48) as u8;
    let (mut sr, mut sg, mut sb, mut n) = (0.0_f64, 0.0_f64, 0.0_f64, 0u64);
    for p in pixels.iter().filter(|p| p[3] >= floor) {
        sr += f64::from(p[0]);
        sg += f64::from(p[1]);
        sb += f64::from(p[2]);
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let (mr, mg, mb) = (sr / n as f64, sg / n as f64, sb / n as f64);
    let min_c = mr.min(mg).min(mb);
    if min_c <= 1.0 {
        return None;
    }
    let round2 = |v: f64| ((v.clamp(0.2, 1.0)) * 100.0).round() / 100.0;
    Some([round2(min_c / mr), round2(min_c / mg), round2(min_c / mb)])
}
pub mod ambient;
pub mod ambient_room;
pub mod companion;
pub mod companion_mic;
pub mod companion_view;
pub mod control;
pub mod game;
pub mod intent;
pub mod keep;
mod music;
mod objects;
mod readiness;
pub mod rules;
mod session;
pub use music::{Transport, CROSSFADE};
pub use readiness::{Check, Fix, PlacedReport, Readiness};
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod ambient_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod control_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod keep_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod music_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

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
