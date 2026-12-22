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
//! `docs/developers/lab.md` documents every endpoint; `scripts/lab/lab.py` is the client.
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

mod actions;
pub mod alias;
mod errors;
mod routes;
mod server;

#[cfg(test)]
mod route_action_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod route_wire_tests;
#[cfg(test)]
mod tests;

pub use errors::{brief_state, catalog, classify_error, nearest_names, RefusalDetail, RefusalSpec};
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
        /// Optional camera slot id, role (`main`, `second_view`, ...), or device name (`camera=<id>`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        camera: Option<String>,
    },
    /// `GET /lab/camera.json`: the camera's size, frame rate and brightness.
    CameraInfo,
    /// `GET /lab/cameras.json`: all configured camera roles, slots, live statuses, and busy flags.
    Cameras,
    /// `GET /lab/rig`: who currently holds the camera/projector rig, camera stream state, and
    /// when a camera hold expires.
    Rig,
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
    /// `GET /lab/scan/<id>/features.json`: the room's edges worth lighting and places to keep dark (ledges, lips,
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
    /// `POST /lab/locate_controller`: flash each lamp's light bar in turn to locate it in the
    /// camera view, scanned projectors, and Stage Kit (body `{"pad": "Shelf"}` for one).
    LocateController {
        /// One controller, by its name, its id or its lamp number; every lamp when left out.
        pad: Option<String>,
    },
    /// `POST /lab/preview`: shows a PNG on `projector`, waits for the camera photo, clears
    /// it, and replies with the camera photo (queued one at a time).
    Preview {
        /// Projector id.
        projector: String,
        /// Raw PNG bytes.
        png: Vec<u8>,
        /// Seconds to settle before photographing.
        seconds: f64,
    },
    /// `GET /lab/vision/<name>.png`: a debug image from the vision code (edges, facets, ...).
    Vision {
        /// Debug image name.
        name: String,
    },
    /// `POST /lab/vision/to_projector`: maps camera points onto a scanned projector.
    VisionToProjector {
        /// Scanned projector id.
        projector: String,
        /// Camera `(x, y)` points (pixels unless `normalized` is true).
        points: Vec<[f64; 2]>,
        /// True when `points` are normalised `0..=1` instead of camera pixels.
        normalized: bool,
    },
    /// `POST /lab/vision/snap`: snaps a rough projector-pixel outline to room edges in the scan.
    VisionSnap {
        /// Scanned projector id.
        projector: String,
        /// Rough projector-pixel outline `[[x, y], ...]` (at least 3 points).
        points: Vec<[f64; 2]>,
        /// Edge search reach in pixels (defaults to `8.0`).
        reach: Option<f64>,
        /// Edge polarity: `"either"`, `"darker"`, or `"brighter"`.
        step: String,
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
    /// `GET /lab/why?run=`: how a run of lumap ended and why, read from its JSON log: the
    /// verdict as JSON, and the same in words. Without `run`, the last run of the app before
    /// this one (see `docs/developers/logs.md`).
    Why {
        /// The run's id, or the end of it; none for the last run before this one.
        run: Option<String>,
    },
    /// `GET /lab/activity?since=N`: recent lab actions, client name, and pause state.
    Activity {
        /// Only entries with sequence number strictly greater than `since`.
        since: Option<u64>,
    },
    /// `POST /lab/ambient/lint`: check an ambient surface (or uploaded PNG) for border bleed,
    /// brightness caps, or ledge smear against scanned room features.
    AmbientLint {
        /// Target surface id.
        surface: String,
        /// Optional raw PNG bytes to lint before uploading to `surface`.
        png: Option<Vec<u8>>,
    },
    /// `POST /lab/lint`: inspect a candidate projector PNG frame against edge blends, depth steps,
    /// room edges, pale paint overdrive, and focus sharpness.
    LintFrame {
        /// Target projector id.
        projector: String,
        /// Candidate PNG frame bytes.
        png: Vec<u8>,
    },
    /// `POST /lab/glare_check`: inspect a projector's output for `80x80` glare hotspots, pale
    /// overdrive, and stray light landing outside mapped surfaces.
    GlareCheck {
        /// Target projector id.
        projector: String,
        /// Project a white test field instead of measuring the current show frames.
        white_field: bool,
    },
    /// `POST /lab/preview/schedule`: a dark-hour wall preview for a local hour (`0..=23`). Not
    /// run yet: the editor answers `501`, so a caller is never told a preview it will not get.
    SchedulePreview {
        /// Target projector id.
        projector: String,
        /// Local hour (`0..=23`) when the preview becomes due.
        hour: u8,
        /// Lock camera exposure before capturing the scheduled frame.
        lock_exposure: bool,
        /// Seconds to settle on the wall before capture.
        seconds: f64,
    },
    /// `POST /lab/preview_clip`: show a source on `projector` for `seconds` and return 3 to 5
    /// fresh photos spread over the duration (`motion-preview`).
    PreviewClip {
        /// Target projector id.
        projector: String,
        /// Source id to preview on the projector.
        source: String,
        /// Total clip duration in seconds (`0.5..=15.0`).
        seconds: f64,
        /// Number of fresh snapshots to capture across the clip (`3..=5`).
        frames: u8,
    },
    /// `POST /lab/proof`: step through cues or surfaces, wait out fades, photograph through the
    /// camera, project the meant look via the scan map, and score every surface worst-first
    /// with actionable `fix` payloads.
    Proof {
        /// Which cues to capture (`"all"`, `"current"`, or a list of cue ids/names).
        cues: ProofCues,
        /// Optional surface ids to restrict scoring to (empty checks every surface).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        surfaces: Vec<String>,
    },
}

/// Which cues `POST /lab/proof` steps through.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ProofCues {
    /// Step through every non-hit cue (or the current wall look if no cues exist).
    #[default]
    All,
    /// Check only the current live wall look without firing cues.
    Current,
    /// Step through these explicit cue ids or names.
    List(Vec<String>),
}

impl Serialize for ProofCues {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::All => serializer.serialize_str("all"),
            Self::Current => serializer.serialize_str("current"),
            Self::List(list) => list.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for ProofCues {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Mode(String),
            List(Vec<String>),
        }
        match Wire::deserialize(deserializer)? {
            Wire::Mode(s) if s.eq_ignore_ascii_case("all") => Ok(Self::All),
            Wire::Mode(s) if s.eq_ignore_ascii_case("current") => Ok(Self::Current),
            Wire::Mode(s) => Err(serde::de::Error::custom(format!(
                "\"cues\" must be \"all\", \"current\", or a list of cue ids, not {s:?}"
            ))),
            Wire::List(list) if list.is_empty() => {
                Err(serde::de::Error::custom("\"cues\" list must not be empty"))
            }
            Wire::List(list) => Ok(Self::List(list)),
        }
    }
}

impl LabRequest {
    /// True when handling this request changes show state, takes over the wall/camera, or
    /// injects UI input.
    #[must_use]
    pub const fn is_mutating(&self) -> bool {
        !matches!(
            self,
            Self::State
                | Self::Camera { .. }
                | Self::CameraInfo
                | Self::Cameras
                | Self::Rig
                | Self::CameraDrift
                | Self::Projector { .. }
                | Self::Ui
                | Self::UiTree
                | Self::ScanImage { .. }
                | Self::ScanFeatures { .. }
                | Self::Found { .. }
                | Self::Pins { .. }
                | Self::Vision { .. }
                | Self::VisionToProjector { .. }
                | Self::VisionSnap { .. }
                | Self::CompanionView { .. }
                | Self::CompanionZones
                | Self::CompanionEvents { .. }
                | Self::Logs { .. }
                | Self::Why { .. }
                | Self::Activity { .. }
                | Self::AmbientLint { .. }
                | Self::LintFrame { .. }
        )
    }

    /// True for what is refused with `423` while the lab is paused at the editor: whatever
    /// [`Self::is_mutating`], and what opens the camera and looks at the room: the photos, the
    /// moved-camera check and the vision code's camera pictures (those of a scan or of a shadow
    /// do not).
    #[must_use]
    pub fn refused_while_paused(&self) -> bool {
        let looks = match self {
            Self::Camera { .. } | Self::CameraDrift => true,
            Self::Vision { name } => !name.starts_with("edges-") && !name.starts_with("shadow-"),
            _ => false,
        };
        looks || self.is_mutating()
    }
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

/// How long `{"do": "camera", ...}` keeps the camera open.
pub use actions::*;

/// Visible execution pace for lab actions: `instant` (default, scripts & tests), `watch`
/// (about 0.8 s per visible action), or `slow` (announces upcoming action for 1.2 s first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pace {
    /// No artificial pacing delay (default).
    #[default]
    Instant,
    /// ~0.8 s per visible action so a watcher can follow along.
    Watch,
    /// Announces `"Lab is about to: ..."` in the pill for 1.2 s, then runs with watch pacing.
    Slow,
}

impl Pace {
    /// Encodes to a compact `u8` for atomic sharing with server worker threads.
    #[must_use]
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::Instant => 0,
            Self::Watch => 1,
            Self::Slow => 2,
        }
    }

    /// Decodes from a compact `u8` (defaults to [`Self::Instant`] for out-of-range values).
    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Watch,
            2 => Self::Slow,
            _ => Self::Instant,
        }
    }

    /// Extra server HTTP wait allowance per action in a batch (milliseconds).
    #[must_use]
    pub const fn per_action_ms(self) -> u64 {
        match self {
            Self::Instant => 0,
            Self::Watch => 800,
            Self::Slow => 2000,
        }
    }

    /// Human label shown in the Lab pill popover.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Instant => "Instant",
            Self::Watch => "Watch",
            Self::Slow => "Slow",
        }
    }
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
    /// `200` with a camera photo, capture-freshness headers (`X-Lumap-Captured-At`,
    /// `X-Lumap-Frame`), and how far its framing is from each scan's in `X-Lumap-Framing`.
    Photo {
        /// The encoded PNG.
        png: Vec<u8>,
        /// Per projector: `dx`, `dy`, `moved` (camera pixels), `score` and `sure`.
        framing: serde_json::Value,
        /// Unix timestamp in milliseconds when the frame completed capture.
        captured_at_ms: u64,
        /// Camera stream frame counter (`frames_seen`) at capture.
        frame_seq: u64,
    },
    /// An error status and a message, sent as `{"error": message}` (and enriched with `code`,
    /// `because`, `fix` and `retry_after_ms` when the message matches a known refusal).
    Error(u16, String),
    /// An error status with an explicit structured refusal payload:
    /// `{"error", "code", "because", "fix", "retry_after_ms"}`.
    Structured(u16, RefusalDetail),
}

impl Reply {
    /// The HTTP status this reply is sent with: `200` for JSON and PNG, an error's own status
    /// when it is `400` to `599`, else `500`.
    pub fn status(&self) -> u16 {
        match self {
            Self::Json(_) | Self::Png(_) | Self::Photo { .. } => 200,
            Self::Error(status, _) | Self::Structured(status, _)
                if (400..=599).contains(status) =>
            {
                *status
            }
            Self::Error(..) | Self::Structured(..) => 500,
        }
    }
}

/// A request waiting for the app. Answer it with [`Pending::reply`], in this frame or a later
/// one; dropping it unanswered sends the client a `500`.
#[derive(Debug)]
pub struct Pending {
    /// What the client asked for.
    pub request: LabRequest,
    /// Optional client label from `X-Lumap-Lab-Client` (e.g. `"Claude"`).
    pub client: Option<String>,
    /// A person asked for it with a button in the editor, not a program: Pause leaves it alone.
    pub by_person: bool,
    reply: Sender<Reply>,
}

impl Pending {
    /// A pending request and the receiver its reply arrives on. The server makes these; tests
    /// of request handlers use it to read what a handler answered.
    pub fn new(request: LabRequest) -> (Self, Receiver<Reply>) {
        Self::with_client(request, None)
    }

    /// Creates a pending request tagged with an optional client display name.
    pub fn with_client(request: LabRequest, client: Option<String>) -> (Self, Receiver<Reply>) {
        let (reply, answer) = channel();
        (
            Self {
                request,
                client,
                by_person: false,
                reply,
            },
            answer,
        )
    }

    /// Answers the request. Nothing happens when the client already gave up waiting.
    pub fn reply(self, reply: Reply) {
        let _ = self.reply.send(reply);
    }
}
