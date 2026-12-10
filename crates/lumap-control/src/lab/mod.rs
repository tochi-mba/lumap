//! The lab: a local automation API (`lumap --lab`) that lets a script drive lumap, look
//! through the camera and see what every projector shows, for testing on real hardware.
//!
//! [`LabServer::bind`] listens on `127.0.0.1` only. Every request needs the session token in an
//! `X-Lumap-Lab` header, a `Host` of `127.0.0.1:<port>` or `localhost:<port>` and no `Origin`
//! header, so a web page open in a browser can never reach it (CSRF and DNS rebinding).
//! [`route`] turns an authorised request into a [`LabRequest`]; the app takes those with
//! [`LabServer::drain`] once per frame and answers each [`Pending`] with a [`Reply`], in that
//! frame or a later one. A server thread waits for the answer (30 s, or 15 minutes for scans,
//! recordings and re-aligns) and writes it back as JSON or PNG. `GET /lab/ping` is answered by
//! the server itself, so it works while the app is busy or frozen.
//!
//! `docs/lab.md` documents every endpoint; `scripts/lab/lab.py` is the client.
//!
//! ```no_run
//! use lumap_control::lab::{session_dir, LabRequest, LabServer, Reply, DEFAULT_PORT};
//!
//! let lab = LabServer::bind(DEFAULT_PORT)?;
//! if let Some(dir) = session_dir() {
//!     lab.write_session(&dir)?;
//! }
//! // Once per frame:
//! for pending in lab.drain() {
//!     let reply = match &pending.request {
//!         LabRequest::State => Reply::Json(serde_json::json!({ "step": 1 })),
//!         _ => Reply::Error(501, "not built yet".into()),
//!     };
//!     pending.reply(reply);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub mod alias;
mod routes;
mod server;

#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod tests;

pub use routes::route;
pub use server::{session_dir, LabServer, DEFAULT_PORT};

use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Reads a field that may be told to be nothing: left out is `None`, `null` is `Some(None)`.
#[allow(clippy::option_option)] // left out and `null` say different things
fn told<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
/// The longest `POST /lab/record` the app makes, in seconds: a PNG for every frame of a
/// camera adds up fast.
pub const MAX_RECORD_SECONDS: f64 = 120.0;

/// Something a lab client asked the app for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabRequest {
    /// `GET /lab/state`: the editor's state as JSON.
    State,
    /// `POST /lab/act`: run these actions in order.
    Act(Vec<Action>),
    /// `GET /lab/camera.png`: a camera photo, the median of `frames` frames taken after waiting
    /// `settle_ms` for the projector and the camera's exposure to settle. Omitted values default
    /// from the measured camera lag.
    Camera {
        /// Milliseconds to wait before the first frame, or `None` to use the camera-lag default.
        settle_ms: Option<u64>,
        /// Frames to take the per-pixel median of, or `None` to use the camera-lag default.
        frames: Option<u32>,
    },
    /// `GET /lab/camera.json`: the camera's size, frame rate and brightness.
    CameraInfo,
    /// `GET /lab/camera/drift`: how far the camera has moved since each projector's scan,
    /// from a fresh picture compared with the scan's photo of the room.
    CameraDrift,
    /// `GET /lab/projector/<id>.png`: the exact frame a projector shows.
    Projector {
        /// Projector (output) id.
        id: String,
    },
    /// `GET /lab/ui.png`: a screenshot of the editor window.
    Ui,
    /// `GET /lab/ui/tree`: the editor's widgets (role, label, value, rectangle) as JSON.
    UiTree,
    /// `POST /lab/ui`: one input event, injected as real input at the start of a frame.
    UiInput(UiEvent),
    /// `POST /lab/record`: camera frames saved as a PNG sequence, for test fixtures.
    Record {
        /// How long to record, more than 0 and at most [`MAX_RECORD_SECONDS`].
        seconds: f64,
    },
    /// `POST /lab/scan`: a structured-light scan of one projector, or of every projector.
    Scan {
        /// Projector id, or `None` for all of them.
        projector: Option<String>,
        /// Scan carefully (slower, for daylight) whatever the room.
        careful: bool,
        /// Read the places the scan is unsure of again close up afterwards (when the editor's
        /// setting allows); `false` leaves them out for this scan.
        closeups: bool,
    },
    /// `POST /lab/closeup`: a close-up scan of one box of a projector's picture, read into
    /// its room scan.
    Closeup {
        /// Projector id.
        projector: String,
        /// The box in projector pixels: left, top, width, height.
        area: [u32; 4],
        /// Bright and dark stripe levels; measured from a grey photo when `None`.
        levels: Option<(u8, u8)>,
        /// The finest stripe pair shown, as a bit (2 = 4 px stripes); the default when `None`.
        finest: Option<u32>,
        /// Read slowly, for an area daylight washes out: full-brightness stripes, each photo
        /// the median of many frames, and a lower floor. Several minutes.
        #[serde(default)]
        slow: bool,
    },
    /// `POST /lab/projector_check`: puts the projector white then black, and says whether its
    /// light still lands where its scan saw it land (a knocked, re-zoomed or keystoned
    /// projector), the camera's own move taken out.
    ProjectorCheck {
        /// Projector id.
        projector: String,
    },
    /// `POST /lab/outline_check`: draws an outline on the wall as a thin line, photographs it
    /// and measures it against the object's edge, all the way round.
    OutlineCheck {
        /// Projector id.
        projector: String,
        /// The outlines in projector pixels, three points at least each. Outlines that share
        /// an edge are checked in different photos.
        outlines: Vec<Vec<[f64; 2]>>,
        /// Several were sent (`outlines`), so the answer is a list; one (`points`) is answered
        /// on its own.
        many: bool,
        /// The way brightness steps leaving the object: `either`, `darker` or `brighter`.
        step: String,
        /// How far the edge is looked for round the outline, in camera pixels.
        reach: Option<f64>,
    },
    /// `GET /lab/scan/<id>/<which>.png`: an image from a projector's last scan.
    ScanImage {
        /// Projector id.
        projector: String,
        /// Which image.
        which: ScanImage,
    },
    /// `GET /lab/scan/<id>/features.json`: detected physical room features (ledges, lips,
    /// corners, clutter) from the projector's scan.
    ScanFeatures {
        /// Projector id.
        projector: String,
    },
    /// `GET /lab/found/<id>`: the surfaces found on a projector's part of the wall, as JSON.
    Found {
        /// Projector id.
        projector: String,
    },
    /// `GET /lab/surface/<id>/pins`: a surface's named pins, in its own space, the output's,
    /// the projector's pixels and the camera's.
    Pins {
        /// Surface id.
        surface: String,
    },
    /// `POST /lab/realign`: check the rig for drift and re-align the projectors.
    Realign,
    /// `POST /lab/locate_controller`: flash the controller's optical lightbar beacon to
    /// locate it in the camera view, scanned projectors, and Stage Kit.
    LocateController,
    /// `GET /lab/vision/<name>.png`: a debug image from the vision code (edges, facets, ...).
    Vision {
        /// Debug image name.
        name: String,
    },
    /// `GET /lab/companion/view.png`: simulated wall / masked visual feed for the AI companion.
    CompanionView {
        /// Optional per-request overrides applied when `allow_ai_vision_override` is true.
        patch: Box<lumap_core::companion::CompanionVisionPatch>,
    },
    /// `GET /lab/companion/zones.json`: spatial legibility grid summary, surface policies, and
    /// blurry/shadow/dead-zone rects for the AI companion.
    CompanionZones,
    /// `GET /lab/companion/events.json?since=`: reactive AI companion event stream since `since`.
    CompanionEvents {
        /// Return only events with `seq > since` (`0` returns all buffered events).
        since: u64,
    },
    /// `GET /lab/logs?lines=&level=&grep=`: the app's most recent log lines as JSON, with the
    /// path of this run's log file.
    Logs {
        /// How many lines at most, 1 to 5000.
        lines: u32,
        /// The least severe level included: `error`, `warn`, `info`, `debug` or `trace`.
        level: LogLevel,
        /// Only lines containing this text (ignoring case).
        grep: Option<String>,
    },
}

/// A log level the lab can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Errors only.
    Error,
    /// Warnings and errors.
    Warn,
    /// Information and up.
    Info,
    /// Debugging detail and up.
    Debug,
    /// Everything.
    Trace,
}

impl LogLevel {
    /// The `log` crate's level.
    pub fn to_log(self) -> log::Level {
        match self {
            Self::Error => log::Level::Error,
            Self::Warn => log::Level::Warn,
            Self::Info => log::Level::Info,
            Self::Debug => log::Level::Debug,
            Self::Trace => log::Level::Trace,
        }
    }
}

/// One step of `POST /lab/act`, mirroring an editor command. On the wire it is an object named
/// by `do` in snake case, for example `{"do": "step", "step": 2}`; unknown fields are refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Open a show file.
    Open {
        /// Path of the show file.
        path: String,
    },
    /// Open the demo show.
    Demo,
    /// Start a new, empty show.
    New {
        /// `"outputs"` keeps the projectors (and their open windows, their scans and the
        /// camera) so a new show can be made on a rig already set up.
        #[serde(default)]
        keep: Option<Keep>,
    },
    /// Save the show.
    Save {
        /// Where to save; the show's own file when `None`.
        path: Option<String>,
    },
    /// Go to a step: 1 Setup, 2 Map, 3 Content, 4 Show.
    Step {
        /// The step, 1 to 4.
        step: u8,
    },
    /// Select something, or clear the selection.
    Select {
        /// `projector`, `surface`, `source`, `cue` or `none`.
        what: String,
        /// Its id.
        id: Option<String>,
    },
    /// Add a surface to a projector, optionally named and placed at `corners`.
    AddSurface {
        /// Projector id.
        projector: String,
        /// Starting name for the surface (`surface` when `None`).
        #[serde(default)]
        name: Option<String>,
        /// Optional four quad corners `[x, y]` (top-left, top-right, bottom-right, bottom-left)
        /// in normalised output coordinates (0..1).
        #[serde(default)]
        corners: Option<[[f64; 2]; 4]>,
    },
    /// Rename a surface (keeps ambient pieces, cues, and selection attached).
    RenameSurface {
        /// Existing surface id.
        surface: String,
        /// New surface id (letters, digits, `-`, `_`).
        name: String,
    },
    /// Add the biggest straight screen a projector's scan allows: a surface that looks upright
    /// and rectangular from where the camera stood.
    StraightScreen {
        /// Projector id.
        projector: String,
        /// Keep to wall with nothing standing in front of it (default: the whole picture).
        #[serde(default)]
        clear: bool,
    },
    /// Add a surface for an outline of any shape: a surface over its bounding box, showing
    /// only inside the outline.
    OutlineSurface {
        /// Projector id.
        projector: String,
        /// The outline's corners in order, in normalised output coordinates (0..1, origin
        /// top-left); three at least.
        points: Vec<[f64; 2]>,
        /// What to call the surface (`outline` when `None`).
        #[serde(default)]
        name: Option<String>,
        /// How far, in projector pixels, sides that run along a step back in the room are
        /// pulled in (4 when `None`; 0 keeps the outline as given).
        #[serde(default)]
        guard: Option<f64>,
    },
    /// Set every surface's level from the scans: pale surfaces, which send back far more of
    /// the projector's light than dark ones beside them, are brought down. One undo step.
    BalanceLevels,
    /// Shift every scan by a camera move, so the scans fit where the camera stands now (as
    /// `GET /lab/camera/drift` measured it): nothing is projected.
    FollowCamera {
        /// Across, in camera pixels: what was at x in the scan's photo is at x + dx now.
        dx: f64,
        /// Down, in camera pixels.
        dy: f64,
    },
    /// Square a four-corner surface to the face it lies on: its corners moved so its picture
    /// is a rectangle there as the camera sees it, from the projector's scan. One undo step.
    SquareSurface {
        /// Surface id.
        surface: String,
        /// Put a checkerboard on it too, in the same step.
        #[serde(default)]
        checker: bool,
    },
    /// Put a moment of a film on the wall: its playhead to `seconds`.
    /// Pause it first (`/source/<id>/play` false) to hold that frame.
    Seek {
        /// Source id.
        source: String,
        /// Where, in seconds from the start of the file.
        seconds: f64,
    },
    /// The alignment check: each surface's outline is projected as thin lines and photographed,
    /// and every side measured against the real edge it was mapped to. Answers per-side offsets
    /// in camera pixels (`+` = the line landed outside the object), or why a side was not
    /// measured. Takes the projectors for a few seconds per projector.
    AlignCheck {
        /// The surfaces (every visible surface when empty).
        #[serde(default)]
        surfaces: Vec<String>,
        /// Move the surfaces by the corrections measured, as one undo step.
        #[serde(default)]
        apply: bool,
        /// Apply and check again until every side is within the tolerance, three rounds at
        /// most.
        #[serde(default)]
        auto: bool,
        /// Within this many camera pixels a side counts as aligned (1 when not given).
        #[serde(default)]
        tolerance: Option<f64>,
    },
    /// Read one surface, or one box of a projector's picture, again close up: stripes only
    /// there, with settings chosen for what the room scan read there (dimmer for glare, all the
    /// light for dark, finer at edges), merged into the room scan. About a minute. Answers what
    /// was read and merged.
    ScanCloser {
        /// The surface.
        #[serde(default)]
        surface: Option<String>,
        /// Or a box, projector pixels: left, top, right, bottom.
        #[serde(default, rename = "box")]
        area: Option<[u32; 4]>,
        /// The box's projector (the first one with a scan when not given).
        #[serde(default)]
        projector: Option<String>,
    },
    /// Lay one picture across the room: each surface shows the part of its source that falls
    /// where it stands in the camera's view. One undo step.
    AcrossRoom {
        /// The surfaces (every surface on a scanned projector when empty).
        #[serde(default)]
        surfaces: Vec<String>,
        /// Make this the source of every one of them.
        #[serde(default)]
        source: Option<String>,
    },
    /// Lay one picture across a group of surfaces: the smallest box round them, as the camera
    /// sees them, is the whole picture. One undo step.
    SharePicture {
        /// The surfaces.
        surfaces: Vec<String>,
        /// Make this the source of every one of them.
        #[serde(default)]
        source: Option<String>,
    },
    /// Give surfaces a picture of their own again (every surface when empty).
    OwnPicture {
        /// The surfaces.
        #[serde(default)]
        surfaces: Vec<String>,
    },
    /// Put a named pin on a four-corner surface (or move the one of that name). One undo step.
    Pin {
        /// Surface id.
        surface: String,
        /// The pin's name.
        name: String,
        /// Where, in normalised output coordinates.
        at: [f64; 2],
    },
    /// Take a named pin off a surface.
    Unpin {
        /// Surface id.
        surface: String,
        /// The pin's name.
        name: String,
    },
    /// Move a surface's corner pins.
    SetCorners {
        /// Surface id.
        surface: String,
        /// Top-left, top-right, bottom-right, bottom-left, in normalised output coordinates
        /// (0..1, origin top-left) like lumap's quad corners.
        corners: [[f64; 2]; 4],
    },
    /// Apply a look from the library.
    ApplyLook {
        /// Look name.
        look: String,
        /// Surface id; the selected surface when `None`.
        surface: Option<String>,
    },
    /// Set a parameter, the way OSC does.
    Param {
        /// Parameter address, for example `/show/master`.
        address: String,
        /// Number, bool or text.
        value: serde_json::Value,
    },
    /// Store the current look of the show as a cue.
    StoreCue {
        /// Cue name.
        name: String,
        /// Fade time in seconds, not negative.
        fade: f64,
    },
    /// GO a cue.
    Go {
        /// Cue id; the next cue when `None`.
        cue: Option<String>,
    },
    /// Stop the show where it is: the fade, the cues that follow on by themselves and the
    /// music.
    StopShow,
    /// Add songs to the show's music. They are read in the background: `music.songs` in
    /// `/lab/state` grows when that is done.
    AddSongs {
        /// Paths of the audio files, in playing order.
        paths: Vec<String>,
    },
    /// Make the show: looks on every surface and a cue list that runs itself, to the music
    /// when there is some. With music it is listened to first, in the background: `music.making`
    /// in `/lab/state` says what is going on, and is `null` when the show is made.
    MakeShow {
        /// How long, in minutes; as long as the music (ten minutes without any) when `None`.
        minutes: Option<f64>,
    },
    /// Take the made show out again.
    ClearShow,
    /// Show every projector's name on its output (Identify).
    Identify,
    /// Set or clear a projector's calibration overlay.
    Overlay {
        /// Projector id.
        projector: String,
        /// `grid`, `crosshair`, `bars`, `grey_steps` or `blend_check`; `None` clears it.
        overlay: Option<String>,
    },
    /// Show a test pattern full-screen on a projector, over the show.
    ShowPattern {
        /// Projector id.
        projector: String,
        /// What to show.
        pattern: Pattern,
    },
    /// Open a projector's output window on its display (nothing when it is open already).
    OpenWindow {
        /// Projector id.
        projector: String,
    },
    /// Close a projector's output window.
    CloseWindow {
        /// Projector id.
        projector: String,
    },
    /// Go live (show mode).
    GoLive,
    /// Leave show mode.
    LeaveLive,
    /// Undo the last edit.
    Undo,
    /// Redo the last undone edit.
    Redo,
    /// Pause between actions; the waits of one request may add up to 20 s at most.
    Wait {
        /// Milliseconds.
        ms: u64,
    },
    /// Use a camera, keep it open, or both.
    Camera {
        /// Device name, as `GET /lab/camera.json` lists them, or its alias there
        /// (`camera 2`). Leave it out to keep the camera in use.
        #[serde(default)]
        device: Option<String>,
        /// Keep the camera open between photos: `true` (30 minutes), a number of seconds, or
        /// `false` to let it close when nothing else uses it. Reopening a phone's camera can
        /// frame the room a little differently, which a scan does not survive.
        #[serde(default)]
        hold: Option<Hold>,
        /// `true` holds the camera off (the phone is taking a call, say): it closes, and
        /// everything that would use it answers at once that it is busy, until `false`.
        #[serde(default)]
        busy: Option<bool>,
    },
    /// Set the camera's picture upright: turned `degrees` clockwise (0, 90, 180 or 270), from
    /// the picture as the camera sends it. The black bars a phone on its side sends are found
    /// and cut off at the same time. Scans taken another way are not used until the projectors
    /// are scanned again.
    CameraRotation {
        /// Clockwise quarter turns, in degrees: 0, 90, 180 or 270.
        degrees: i32,
        /// Flip the picture left to right too; left out keeps the flip as it is.
        #[serde(default)]
        mirror: Option<bool>,
    },
    /// Start or stop recording the show through the camera.
    Recording {
        /// True starts, false stops.
        on: bool,
        /// What to call the recording's file (letters, numbers, spaces and dashes are kept),
        /// in place of the time it started.
        #[serde(default)]
        name: Option<String>,
    },
    /// The ambient scene (what the room shows between shows): its settings, and showing it or
    /// sending it away now. Every field is optional; only those given change. Works while live.
    Ambient {
        /// Switch it on or off in the show: on, it comes by itself whenever the room is quiet.
        #[serde(default)]
        enabled: Option<bool>,
        /// Show it now (true) or send it away (false; it comes back by itself after the wait).
        #[serde(default)]
        on: Option<bool>,
        /// Hold it off until released with false.
        #[serde(default)]
        hold: Option<bool>,
        /// Quiet seconds after a show before it comes back.
        #[serde(default)]
        after: Option<f64>,
        /// Seconds it takes to fade in.
        #[serde(default)]
        fade: Option<f64>,
        /// Its own brightness, 0 to 1.
        #[serde(default)]
        level: Option<f64>,
        /// Hold an hour of the day (0 to 24) in place of the clock's, to look at the pieces
        /// of that part of the day now; `null` follows the clock again.
        #[serde(default, deserialize_with = "told")]
        hour: Option<Option<f64>>,
        /// Hear its pieces' sounds (true) or mute them (false).
        #[serde(default)]
        sound: Option<bool>,
        /// How loud its sounds are, 0 to 1.
        #[serde(default)]
        sound_level: Option<f64>,
    },
    /// Put one piece of the ambient scene on a surface: a new piece, or in place of the piece
    /// with the same id. Every other piece stays as it is. Give exactly one of `source`, `look`
    /// and `content`. Works while live.
    AmbientPut {
        /// The piece's id (one is made from the surface's name when `None`).
        #[serde(default)]
        id: Option<String>,
        /// The surface it sits on: it borrows that surface's shape, masks and level.
        surface: String,
        /// Show a source the show already has.
        #[serde(default)]
        source: Option<String>,
        /// Show a look from the library, by name.
        #[serde(default)]
        look: Option<String>,
        /// Show something made for this piece, as a show file writes a source:
        /// `{"kind": "clock", "face": "analog"}`.
        #[serde(default)]
        content: Option<lumap_core::project::SourceKind>,
        /// Opacity, 0 to 1 (1, or what the replaced piece had, when `None`).
        #[serde(default)]
        opacity: Option<f64>,
        /// `normal`, `add`, `multiply` or `screen`.
        #[serde(default)]
        blend: Option<lumap_core::project::BlendMode>,
        /// The part of the day it shows in, by name: `always`, `dawn`, `morning`, `midday`,
        /// `afternoon`, `golden`, `dusk`, `evening` or `night` (what the replaced piece had,
        /// or always, when `None`).
        #[serde(default)]
        when: Option<String>,
        /// Or its own hours (0 to 24, both together): the hour it comes,
        #[serde(default)]
        from: Option<f64>,
        /// and the hour it goes, which may be past midnight.
        #[serde(default)]
        until: Option<f64>,
        /// The sound it makes, heard from where it is: `{"path": "birds.ogg", "level": 0.6,
        /// "depth": 0.3, "track": "track.json", "loop_seconds": 48}`; `null` takes it away,
        /// and without it the replaced piece's sound stays.
        #[serde(default, deserialize_with = "told")]
        sound: Option<Option<Box<lumap_core::project::ambient_sound::PieceSound>>>,
    },
    /// Take one piece out of the ambient scene.
    AmbientRemove {
        /// The piece's id.
        id: String,
    },
    /// Take every piece out of the ambient scene.
    AmbientClear,
    /// Show a notification on every notifications banner (and light every notifications
    /// glow), as if the computer had just had it: how a banner is checked on the wall without
    /// waiting for a real one.
    Notice {
        /// The app it is from (`lumap` when `None`).
        #[serde(default)]
        app: Option<String>,
        /// Its first line.
        title: String,
        /// The rest.
        #[serde(default)]
        body: Option<String>,
        /// A picture file (PNG, JPEG or GIF) it carries, as a message's photo would be: read
        /// in the background, so the notice comes once it has been.
        #[serde(default)]
        image: Option<String>,
    },
    /// Make the ambient scene what is on the wall now: one piece for every lit surface.
    AmbientKeepWall,
    /// Add a piece of content to the show without touching what is playing.
    AddSource {
        /// Its id (one is made from its kind when `None`).
        #[serde(default)]
        id: Option<String>,
        /// The content, as a show file writes a source: `{"kind": "video", "path": "a.mp4"}`.
        content: lumap_core::project::SourceKind,
    },
    /// Choose what a surface shows.
    SetContent {
        /// Surface id.
        surface: String,
        /// Source id.
        source: String,
    },
    /// Save the show's current projector calibration, surface geometry and camera scans as a
    /// reusable named room spot (`mappings/<slug>.lumap-map.toml`).
    SaveMapping {
        /// Human name for this projector spot (e.g. `"Desk shelf"`).
        name: String,
        /// Optional placement reminder note.
        #[serde(default)]
        note: String,
        /// Copy projector camera scans into the bundle (defaults to `true`).
        #[serde(default = "default_true_bool")]
        include_scans: bool,
    },
    /// Apply a saved room spot (by name, slug, or file path) onto the current show, keeping
    /// existing content assignments where surface ids match.
    ApplyMapping {
        /// Saved spot name/slug or path to `.lumap-map.toml`.
        spot: String,
    },
    /// Export the show's projector & surface calibration (with companion scans) to a chosen path.
    ExportMapping {
        /// Destination path (`.lumap-map.toml` is appended if missing).
        path: String,
        /// Optional spot name written inside the file.
        #[serde(default)]
        name: String,
        /// Optional placement note.
        #[serde(default)]
        note: String,
        /// Copy projector camera scans into `<stem>.scan/` (defaults to `true`).
        #[serde(default = "default_true_bool")]
        include_scans: bool,
    },
    /// Import a `.lumap-map.toml` mapping file onto the current show.
    ImportMapping {
        /// Source `.lumap-map.toml` path.
        path: String,
    },
    /// Remove a saved room spot from the user library by name or slug.
    DeleteMapping {
        /// Saved spot name or slug.
        spot: String,
    },
    /// Game Mode controls: built-in Room Breaker arcade game, Spout sender, Stage Kit export,
    /// and controller rumble trigger. Every field is optional; only given fields change.
    Game {
        /// Enable (`true`) or disable (`false`) external Spout Game Mode.
        #[serde(default)]
        enabled: Option<bool>,
        /// Start (`true`) or stop (`false`) the built-in Room Breaker arcade game.
        #[serde(default)]
        builtin: Option<bool>,
        /// Restart the running Room Breaker wave (`true`).
        #[serde(default)]
        restart: Option<bool>,
        /// Spout sender name expected by Game Mode.
        #[serde(default)]
        sender: Option<String>,
        /// Directory path to export `stage.json` and `stage_template.png` into.
        #[serde(default)]
        export: Option<String>,
        /// Trigger a rumble preset or custom `l,r,ms[,hz]` pulse immediately.
        #[serde(default)]
        rumble: Option<String>,
    },
    /// Controller Room Lamp controls: priority mode, animated effect, ambient behaviour,
    /// brightness, RGB colour, and game reactivity.
    Lamp {
        /// Lamp priority owner: `show`, `ambient`, `manual`, or `off`.
        #[serde(default)]
        mode: Option<String>,
        /// Lamp animation effect: `solid`, `breathe`, `candle`, or `pulse`.
        #[serde(default)]
        effect: Option<String>,
        /// Ambient lamp mode: `off`, `fixed`, `day_cycle`, or `light_bridge`.
        #[serde(default)]
        ambient: Option<String>,
        /// Master dimmer percent (`0..=100`).
        #[serde(default)]
        brightness: Option<u8>,
        /// Manual/Show base RGB colour (`[r, g, b]`).
        #[serde(default)]
        rgb: Option<[u8; 3]>,
        /// Ambient fixed-shade RGB colour (`[r, g, b]`).
        #[serde(default)]
        ambient_rgb: Option<[u8; 3]>,
        /// Hardware blink timing `[on, off]` (`[0, 0]` = solid).
        #[serde(default)]
        flash: Option<[u8; 2]>,
        /// Mirror game hits onto the controller lightbar.
        #[serde(default)]
        reactive: Option<bool>,
    },
    /// Send a notification into lumap's IFTTT automation engine (can trigger rumble, LED flash,
    /// wall toast, cues, or ambient mode).
    Notify {
        /// Notification topic (`"alert"`, `"doorbell"`, `"notice"`, …).
        #[serde(default)]
        topic: Option<String>,
        /// Notification title.
        #[serde(default)]
        title: Option<String>,
        /// Optional message body.
        #[serde(default)]
        body: Option<String>,
        /// Optional RGB colour accent.
        #[serde(default)]
        color: Option<[u8; 3]>,
    },
    /// Manage or test IFTTT (`When -> Then`) automation rules.
    Rule {
        /// Add a starter recipe preset by id (`"notification_rumble"`, `"urgent_alert"`, `"doorbell"`, …).
        #[serde(default)]
        preset: Option<String>,
        /// Add a custom [`lumap_core::rules::Rule`].
        #[serde(default)]
        rule: Option<lumap_core::rules::Rule>,
        /// Remove a rule by id.
        #[serde(default)]
        remove: Option<String>,
        /// Enable a rule by id.
        #[serde(default)]
        enable: Option<String>,
        /// Disable a rule by id.
        #[serde(default)]
        disable: Option<String>,
        /// Immediately test a rule by id (bypassing cooldown).
        #[serde(default)]
        test: Option<String>,
    },
    /// Configure or drive the spatial AI Companion (`lumap.companion.v1`). Every field is
    /// optional; only supplied fields are applied. Works both offline and while live.
    Companion {
        /// Turn the AI Companion on or off.
        #[serde(default)]
        enabled: Option<bool>,
        /// Display name on speech bubbles.
        #[serde(default)]
        name: Option<String>,
        /// Uploaded face image path (empty restores procedural face).
        #[serde(default)]
        avatar: Option<String>,
        /// Move X (`0..=1` in projector space).
        #[serde(default)]
        x: Option<f32>,
        /// Move Y (`0..=1` in projector space).
        #[serde(default)]
        y: Option<f32>,
        /// Move onto a named mapped surface's cleanest legible spot.
        #[serde(default)]
        surface: Option<String>,
        /// Floating screen `[width, height]` (`0.08..=0.65`).
        #[serde(default)]
        size: Option<[f32; 2]>,
        /// Speak text in a bubble (and OS TTS if `speak` / `speak_audio` is enabled).
        #[serde(default)]
        say: Option<String>,
        /// Expression mood (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`).
        #[serde(default)]
        mood: Option<String>,
        /// Structured info card title.
        #[serde(default)]
        card_title: Option<String>,
        /// Structured info card body.
        #[serde(default)]
        card_body: Option<String>,
        /// Clear the structured card.
        #[serde(default)]
        clear_card: Option<bool>,
        /// Override audio TTS on `say`.
        #[serde(default)]
        speak: Option<bool>,
        /// Camera follow mode (`off`, `beside_user`, `toward_user`).
        #[serde(default)]
        follow_camera: Option<String>,
        /// Add a dead zone `{ label, rect: [x, y, w, h], reason? }`.
        #[serde(default)]
        add_dead_zone: Option<DeadZoneInput>,
        /// Remove a dead zone by id.
        #[serde(default)]
        remove_dead_zone: Option<String>,
        /// Maximum blur radius (px) before auto-blocking an area as unreadable.
        #[serde(default)]
        max_blur_px: Option<f32>,
        /// Enable or disable automatic blurry-zone avoidance.
        #[serde(default)]
        auto_avoid_blur: Option<bool>,
        /// Enable or disable automatic shadow-zone avoidance.
        #[serde(default)]
        auto_avoid_shadows: Option<bool>,
        /// Directory path to export the drop-in Companion SDK bundle into.
        #[serde(default)]
        export_sdk: Option<String>,
        /// Granular vision/masking settings patch (`CompanionVisionPatch`).
        #[serde(default)]
        vision: Option<Box<lumap_core::companion::CompanionVisionPatch>>,
        /// Replace `allowed_surfaces` (empty allows every mapped surface).
        #[serde(default)]
        allow_surfaces: Option<Vec<String>>,
        /// Replace `blocked_surfaces`.
        #[serde(default)]
        block_surfaces: Option<Vec<String>>,
        /// Clear both `allowed_surfaces` and `blocked_surfaces`.
        #[serde(default)]
        clear_surface_filters: Option<bool>,
        /// Privacy flag allowing `LiveCamera` view mode for external AI agents.
        #[serde(default)]
        allow_camera_view: Option<bool>,
        /// Allow external HTTP/Lab requests to pass temporary per-request vision overrides.
        #[serde(default)]
        allow_ai_vision_override: Option<bool>,
        /// Automatically pause/hide companion output while a timeline cue or show is actively running.
        #[serde(default)]
        pause_during_show: Option<bool>,
        /// Seconds of inactivity before transitioning mood to `Sleepy` (`0` disables).
        #[serde(default)]
        idle_sleep_seconds: Option<f32>,
        /// Automatically avoid scanned high-clutter keep-dark zones when resolving safe spots.
        #[serde(default)]
        auto_avoid_clutter: Option<bool>,
        /// Automatically enlarge speech bubble font slightly on softer walls (`legibility < 0.75`).
        #[serde(default)]
        adaptive_text_scale: Option<bool>,
    },
    /// Snap a quad surface's sides onto the strongest scanned camera edges within `reach` pixels.
    SnapEdges {
        /// Surface id.
        surface: String,
        /// Search distance each way in camera pixels (defaults to `10`).
        #[serde(default)]
        reach: Option<f64>,
    },
    /// Square a quad surface to real horizontal and vertical on its scanned wall.
    MakeLevel {
        /// Surface id.
        surface: String,
    },
}

/// Input payload for adding a dead zone via [`Action::Companion`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeadZoneInput {
    /// Human label shown on the canvas.
    pub label: String,
    /// Normalised `[x, y, width, height]` (`0..1`).
    pub rect: [f32; 4],
    /// Optional reason slug (`user_blocked`, `window`, `private`, ...).
    #[serde(default)]
    pub reason: Option<String>,
}

fn default_true_bool() -> bool {
    true
}

/// What [`Action::New`] keeps of the show it replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// The projectors, their windows and scans, and the camera.
    Outputs,
}

/// How long [`Action::Camera`] keeps the camera open.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Hold {
    /// `true`: the longest hold; `false`: no hold.
    On(bool),
    /// Seconds.
    For(f64),
}

/// A test pattern for [`Action::ShowPattern`], named by `kind`: `{"kind": "checker", "size": 64}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Pattern {
    /// One colour over the whole output.
    Solid {
        /// Red, green and blue, 0 to 255.
        rgb: [u8; 3],
    },
    /// lumap's alignment grid.
    Grid,
    /// A black and white checkerboard.
    Checker {
        /// Square size in output pixels, at least 1.
        size: u32,
    },
    /// A PNG file, stretched over the output.
    Png {
        /// Path of the PNG file.
        path: String,
    },
    /// Take the pattern away and show the show again.
    Clear,
}

/// One input event for `POST /lab/ui`, named by `kind`. Widgets are found by their accessible
/// label, the names the kittest suite clicks; positions are editor points from the window's
/// top-left corner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UiEvent {
    /// Click a widget.
    Click {
        /// Its label.
        label: String,
        /// Which one when several share the label, from 0; the only one when `None`.
        nth: Option<usize>,
    },
    /// Click a position.
    ClickAt {
        /// Points from the left.
        x: f32,
        /// Points from the top.
        y: f32,
    },
    /// Type text.
    Type {
        /// The field to type into; the focused one when `None`.
        label: Option<String>,
        /// What to type.
        text: String,
    },
    /// Press a key.
    Key {
        /// egui key name, such as `Enter`, `Escape`, `F10` or `A`.
        key: String,
        /// Held modifiers: `ctrl`, `shift`, `alt`, `command`.
        #[serde(default)]
        modifiers: Vec<String>,
    },
    /// Drag with the primary button.
    Drag {
        /// Start position in points.
        from: [f32; 2],
        /// End position in points.
        to: [f32; 2],
    },
    /// Turn the mouse wheel over a position.
    Scroll {
        /// Points from the left.
        x: f32,
        /// Points from the top.
        y: f32,
        /// Points to scroll, positive towards the top, like egui's wheel delta.
        dy: f32,
    },
}

/// An image from a projector's last scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanImage {
    /// The wall as the projector sees it: the camera photo warped into projector pixels.
    Photo,
    /// The decoded camera-to-projector map, as a colour image.
    Map,
    /// Where the projector's light lands in the camera's view.
    Footprint,
    /// Where the room steps back, in the camera's view: white along the edges of things that
    /// stand in front of what is behind them.
    Steps,
    /// Camera pixels inside the lit area that received no projector light (shadowed by a nearer
    /// object), with occluding shadow edges highlighted.
    Unreached,
}

impl ScanImage {
    /// Every scan image, in the order the docs list them.
    pub const ALL: [Self; 5] = [
        Self::Photo,
        Self::Map,
        Self::Footprint,
        Self::Steps,
        Self::Unreached,
    ];

    /// The name in URLs: `photo`, `map`, `footprint`, `steps` or `unreached`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Photo => "photo",
            Self::Map => "map",
            Self::Footprint => "footprint",
            Self::Steps => "steps",
            Self::Unreached => "unreached",
        }
    }
}

/// The app's answer to a [`Pending`] request.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// `200` with a JSON body.
    Json(serde_json::Value),
    /// `200` with an encoded PNG.
    Png(Vec<u8>),
    /// `200` with a camera photo, and how far its framing is from each scan's in an
    /// `X-Lumap-Framing` header (compact JSON).
    Photo {
        /// The encoded PNG.
        png: Vec<u8>,
        /// Per projector: `dx`, `dy`, `moved` (camera pixels), `score` and `sure`.
        framing: serde_json::Value,
    },
    /// An error status and a message, sent as `{"error": message}`.
    Error(u16, String),
}

impl Reply {
    /// The HTTP status this reply is sent with: `200` for JSON and PNG, an error's own status
    /// when it is `400` to `599`, else `500`.
    pub fn status(&self) -> u16 {
        match self {
            Self::Json(_) | Self::Png(_) | Self::Photo { .. } => 200,
            Self::Error(status, _) if (400..=599).contains(status) => *status,
            Self::Error(..) => 500,
        }
    }
}

/// A request waiting for the app. Answer it with [`Pending::reply`], in this frame or a later
/// one; dropping it unanswered sends the client a `500`.
#[derive(Debug)]
pub struct Pending {
    /// What the client asked for.
    pub request: LabRequest,
    reply: Sender<Reply>,
}

impl Pending {
    /// A pending request and the receiver its reply arrives on. The server makes these; tests
    /// of request handlers use it to read what a handler answered.
    pub fn new(request: LabRequest) -> (Self, Receiver<Reply>) {
        let (reply, answer) = channel();
        (Self { request, reply }, answer)
    }

    /// Answers the request. Nothing happens when the client already gave up waiting.
    pub fn reply(self, reply: Reply) {
        let _ = self.reply.send(reply);
    }
}
