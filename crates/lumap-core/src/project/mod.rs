//! The project file: everything a show needs, as plain, diffable TOML.
//!
//! A project is a set of **sources** (where pixels come from), **outputs** (physical
//! projectors with their blend and colour settings) and **surfaces** (a warp that places a
//! source onto an output). Files carry a `schema_version`; [`Project::load`] migrates older
//! versions forward so a show saved years ago still opens.

use crate::geom::Vec2;
use crate::mask::Mask;
use crate::params::ParamValue;
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

pub use generators::GeneratorCategory;

/// The schema version written by this build.
pub const SCHEMA_VERSION: u32 = 2;

/// Errors from loading, saving or editing a project.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// File system error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// TOML could not be parsed or did not match the schema.
    #[error("parse error: {0}")]
    Parse(String),
    /// The file was written by a newer lumap.
    #[error("project schema {found} is newer than this build supports ({supported})")]
    TooNew {
        /// Version in the file.
        found: u32,
        /// Version this build writes.
        supported: u32,
    },
    /// A parameter address did not resolve.
    #[error("unknown parameter {0}")]
    UnknownParam(String),
    /// A parameter received a value of the wrong type.
    #[error("parameter {0} cannot take value {1:?}")]
    BadValue(String, ParamValue),
}

/// Where a surface's pixels come from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceKind {
    /// Built-in calibration pattern.
    TestPattern {
        /// Pattern name.
        pattern: TestPattern,
    },
    /// Flat colour, RGBA in `[0,1]`.
    Solid {
        /// Colour.
        color: [f32; 4],
    },
    /// Still image file, relative to the project file when not absolute.
    Image {
        /// Path to a PNG or JPEG.
        path: String,
    },
    /// Live texture from a Spout sender (Windows only).
    Spout {
        /// Sender name; empty means the active sender.
        #[serde(default)]
        sender: String,
    },
    /// A video file decoded through `ffmpeg`.
    Video {
        /// Path, relative to the project file when not absolute.
        path: String,
        /// Transport settings.
        #[serde(default)]
        playback: Playback,
    },
    /// A folder of numbered image frames, or an animated GIF.
    Sequence {
        /// Folder or `.gif` path, relative to the project file when not absolute.
        path: String,
        /// Frames per second for folders (GIFs carry their own timing).
        #[serde(default = "default_fps")]
        fps: f64,
        /// Transport settings.
        #[serde(default)]
        playback: Playback,
    },
    /// A live camera.
    Camera {
        /// The device as the camera list names it; empty means the show's camera.
        #[serde(default)]
        device: String,
    },
    /// An effect drawn from a projector's scan of the room and the live camera.
    Room {
        /// The projector whose scan it draws from.
        projector: String,
        /// Which effect.
        effect: RoomEffect,
        /// Tint colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// Animation speed multiplier.
        #[serde(default = "default_one_f32")]
        speed: f32,
    },
    /// Strokes painted on the wall with a light or a hand, seen through the camera.
    Paint {
        /// The projector whose wall is painted on.
        projector: String,
        /// What draws.
        #[serde(default)]
        input: PaintInput,
        /// How strokes look.
        #[serde(default)]
        brush: Brush,
        /// Stroke colour, RGBA in `[0,1]` (the rainbow brush ignores it).
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// Stroke width in projector pixels.
        #[serde(default = "default_brush_size")]
        size: f32,
        /// Seconds a stroke takes to fade away; `0` keeps strokes until cleared.
        #[serde(default)]
        fade_seconds: f32,
    },
    /// Content laid out on the room as the camera sees it. Its content source is stretched
    /// over the camera's whole picture of the room; every projector whose output has a scan
    /// shows its own share, warped through the scan's camera-to-projector map. A surface that
    /// shows a room view draws through that map instead of its own corners.
    RoomView {
        /// The source shown, in camera space (any kind but another room view).
        content: String,
    },
    /// The edges of the room, found in a projector's scan photo of the room with the projector
    /// dark (`black.png`), in camera space: content for a room view. A soft light runs along
    /// them.
    RoomEdges {
        /// The projector whose scan photo the edges are found in.
        projector: String,
        /// Line colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// How fast the light runs along the edges; `0` holds them still.
        #[serde(default = "default_one_f32")]
        speed: f32,
    },
    /// A procedural animated pattern.
    Generator {
        /// Which pattern.
        pattern: GeneratorKind,
        /// Animation speed multiplier.
        #[serde(default = "default_one_f32")]
        speed: f32,
        /// Tint colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
    },
    /// The time of day, drawn as a clock. Clear where nothing is drawn.
    Clock {
        /// Hands or digits.
        #[serde(default)]
        face: ClockFace,
        /// Whether seconds are shown.
        #[serde(default = "default_true")]
        seconds: bool,
        /// Twenty-four hour digits; otherwise 1 to 12.
        #[serde(default = "default_true")]
        hours24: bool,
        /// Colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// A soft halo of the same colour round every stroke, 0 (none) to 1: a lit sign
        /// rather than a printed one.
        #[serde(default, skip_serializing_if = "clockface::no_glow")]
        glow: f32,
        /// Digits drawn three times as wide as tall, filling a wide place (a shelf, the
        /// space under a counter) instead of a square; hands ignore it.
        #[serde(default, skip_serializing_if = "clockface::not")]
        wide: bool,
    },
    /// The computer's own notifications as they arrive, scrolling across in large letters on
    /// a dark band. Clear while there is nothing new to show.
    Notifications {
        /// How fast the words go by, in band heights a second.
        #[serde(default = "notice::default_notice_speed")]
        speed: f32,
        /// The letters' colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// How many times each notification goes across.
        #[serde(default = "notice::default_notice_passes")]
        passes: u32,
        /// How many times as wide as tall the band is: the shape of the place it sits (a door's
        /// top rail is long and thin), so the letters keep their own shape.
        #[serde(default = "notice::default_notice_wide")]
        wide: f32,
        /// Show the picture a notification carries (a message's photo or GIF) as a rounded
        /// thumbnail ahead of its words. Off keeps pictures off the wall, for privacy.
        #[serde(default = "default_true", skip_serializing_if = "notice::is_true")]
        images: bool,
        /// The brightest a picture gets, 0 to 1 of the letters' colour, so a white photo cannot
        /// flood the room.
        #[serde(
            default = "notice::default_notice_image_peak",
            skip_serializing_if = "notice::is_notice_image_peak"
        )]
        image_peak: f32,
        /// The picture's size, frame, frame colour rule and whether the words take the frame's
        /// colour: `picture_scale`, `frame`, `frame_harmony`, `text_follows_frame`.
        #[serde(flatten)]
        picture: PictureFrame,
        /// How the words are drawn: `style`, `entrance`, `plate`, `app_colours`.
        #[serde(flatten)]
        banner: BannerLook,
    },
    /// No words, only light, for a far-off or out-of-focus place: each notification swells from
    /// the centre in rings, breathes while the banner scrolls it, then fades. Clear while idle.
    /// `speed`, `passes` and `wide` are the banner's, so the two keep time.
    NoticeGlow {
        /// The light's colour, RGBA in `[0,1]`; the banner's warm amber when not given.
        #[serde(default = "notice::default_notice_amber")]
        color: [f32; 4],
        /// The brightest it gets, 0 to 1, so it never floods the room.
        #[serde(default = "notice::default_notice_peak")]
        peak: f32,
        /// The banner's speed, in band heights a second.
        #[serde(default = "notice::default_notice_speed")]
        speed: f32,
        /// The banner's passes.
        #[serde(default = "notice::default_notice_passes")]
        passes: u32,
        /// The banner's width over its height.
        #[serde(default = "notice::default_notice_wide")]
        wide: f32,
        /// Whether the banner shows pictures (they make its words take longer to cross).
        #[serde(default = "default_true", skip_serializing_if = "notice::is_true")]
        images: bool,
        /// The banner's style (a plain line is wider or narrower than a rich one).
        #[serde(default, skip_serializing_if = "BannerStyle::is_rich")]
        style: BannerStyle,
    },
    /// The laptop's battery, its Wi-Fi and the phone's battery, drawn live as icons.
    DeviceStatus(DeviceStatus),
    /// Currently playing track, spectrum visualizer, and system speaker volume.
    NowPlaying(NowPlaying),
    /// Built-in procedural room pet (Mote) animated along a feature path.
    Pet(crate::pet::PetConfig),
    /// Live 3D illusion object (`Globe`, `BoxHole`, `Sprite3d`) rendered for a viewpoint.
    Illusion(crate::illusion::IllusionConfig),
    /// Live ambient wall widget (timer, countdown, moon/sun, photo frame, quote, to-do, board, weather).
    Widget(WidgetConfig),
}

impl SourceKind {
    /// Transport settings, for the kinds that play.
    pub fn playback(&self) -> Option<&Playback> {
        match self {
            Self::Video { playback, .. } | Self::Sequence { playback, .. } => Some(playback),
            _ => None,
        }
    }

    /// Mutable transport settings.
    pub fn playback_mut(&mut self) -> Option<&mut Playback> {
        match self {
            Self::Video { playback, .. } | Self::Sequence { playback, .. } => Some(playback),
            _ => None,
        }
    }

    /// The file or folder path, for file-backed kinds.
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Image { path } | Self::Video { path, .. } | Self::Sequence { path, .. } => {
                Some(path)
            }
            _ => None,
        }
    }

    /// Short human label for the kind.
    pub fn label(&self) -> &'static str {
        match self {
            Self::TestPattern { .. } => "pattern",
            Self::Solid { .. } => "solid",
            Self::Image { .. } => "image",
            Self::Spout { .. } => "spout",
            Self::Camera { .. } => "camera",
            Self::Room { .. } => "room",
            Self::Paint { .. } => "paint",
            Self::RoomView { .. } => "room-view",
            Self::RoomEdges { .. } => "room-edges",
            Self::Video { .. } => "video",
            Self::Sequence { .. } => "sequence",
            Self::Generator { .. } => "generator",
            Self::Clock { .. } => "clock",
            Self::Notifications { .. } => "notifications",
            Self::NoticeGlow { .. } => "notice-glow",
            Self::DeviceStatus(_) => "device-status",
            Self::NowPlaying(_) => "now-playing",
            Self::Pet(_) => "pet",
            Self::Illusion(_) => "illusion",
            Self::Widget(_) => "widget",
        }
    }

    /// True when this source renders text or crisp panel UI that a full-wall backdrop must stay
    /// dim underneath (`Clock`, `Notifications`, `DeviceStatus`, `NowPlaying`, `Widget`).
    #[must_use]
    pub const fn is_text_bearing(&self) -> bool {
        matches!(
            self,
            Self::Clock { .. }
                | Self::Notifications { .. }
                | Self::DeviceStatus(_)
                | Self::NowPlaying(_)
                | Self::Widget(_)
        )
    }
}

/// A named pixel source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// Unique id, used by surfaces and parameter addresses.
    pub id: String,
    /// What it is.
    #[serde(flatten)]
    pub kind: SourceKind,
}

mod output;
pub use output::{ColorAdjust, Output, Overlay, Placement};

fn default_true() -> bool {
    true
}

/// How a surface composites over what is already on its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    /// Source over.
    #[default]
    Normal,
    /// Additive.
    Add,
    /// Multiply.
    Multiply,
    /// Screen.
    Screen,
}

/// A region of the source to sample, in normalised source coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }
}

/// A source placed on an output through a warp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    /// Unique id.
    pub id: String,
    /// Output this surface draws on.
    pub output: String,
    /// Source it samples.
    pub source: String,
    /// Draw order within the output; lower draws first.
    #[serde(default)]
    pub z: i32,
    /// Shown at all.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Opacity in `[0,1]`.
    #[serde(default = "default_one")]
    pub opacity: f64,
    /// How bright its content is drawn, 0 to 1: its colour is scaled by this. A pale object
    /// reflects far more of the projector's light than dark furniture beside it and glares
    /// flat white at the same level; "Balance levels" sets this from the scan.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub level: f64,
    /// Where its corners (top-left, top-right, bottom-right, bottom-left) fall in its source,
    /// 0 to 1, in place of `crop`: the picture between them is drawn in perspective. Set by
    /// "Across the room" and "Share one picture", so one picture runs on across surfaces the
    /// way the camera sees the room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_quad: Option<[Vec2; 4]>,
    /// Compositing mode.
    #[serde(default)]
    pub blend_mode: BlendMode,
    /// Which part of the source to use.
    #[serde(default)]
    pub crop: Crop,
    /// Geometry.
    #[serde(default)]
    pub warp: WarpKind,
    /// Masks in surface space.
    #[serde(default)]
    pub masks: Vec<Mask>,
    /// Locked surfaces show no handles and ignore drags, so a finished calibration stays put.
    #[serde(default)]
    pub locked: bool,
    /// Named points on the object ("nose", "keyhole"), in the surface's own 0..1 space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<Pin>,
    /// Physical room face anchor used by Ambient Follows Projector to re-fit after bumps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_anchor: Option<FaceAnchor>,
}

/// Physical room face anchor captured in camera space when an ambient piece is placed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceAnchor {
    /// Human/scan face identifier (e.g. `"door-panel"`, `"wall-left"`).
    pub name: String,
    /// Anchor quad in normalised camera space `[0, 1]^2`.
    pub camera_quad: [Vec2; 4],
    /// Relative normalised face area used when ranking redesign candidates.
    pub area: f64,
}

/// A named point on a surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    /// Its name, one to a name on a surface.
    pub name: String,
    /// Where, in the surface's own 0..1 space (so it moves with the surface).
    pub at: Vec2,
}

fn default_one() -> f64 {
    1.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_one(v: &f64) -> bool {
    (*v - 1.0).abs() < 1e-12
}

/// A complete show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// File format version.
    pub schema_version: u32,
    /// Human name.
    #[serde(default)]
    pub name: String,
    /// Global blackout: every output renders black when true.
    #[serde(default)]
    pub blackout: bool,
    /// Master brightness multiplier applied to all outputs.
    #[serde(default = "default_one")]
    pub master: f64,
    /// Sources.
    #[serde(default)]
    pub sources: Vec<Source>,
    /// Outputs.
    #[serde(default)]
    pub outputs: Vec<Output>,
    /// Surfaces.
    #[serde(default)]
    pub surfaces: Vec<Surface>,
    /// Cues, in GO order.
    #[serde(default)]
    pub cues: Vec<crate::cues::Cue>,
    /// MIDI controller mappings.
    #[serde(default)]
    pub midi: crate::midimap::MidiMap,
    /// The camera, its zones and what they drive.
    #[serde(default, skip_serializing_if = "CameraSetup::is_empty")]
    pub camera: CameraSetup,
    /// The music the show plays along its cue list.
    #[serde(
        default,
        skip_serializing_if = "crate::soundtrack::Soundtrack::is_empty"
    )]
    pub soundtrack: crate::soundtrack::Soundtrack,
    /// What the room shows when no show is running.
    #[serde(default, skip_serializing_if = "Ambient::is_empty")]
    pub ambient: Ambient,
    /// Game Mode settings (live Spout mapping, focus guard, and vision OSC bridge).
    #[serde(default, skip_serializing_if = "crate::game::GameConfig::is_empty")]
    pub game: crate::game::GameConfig,
    /// User IFTTT (`When -> Then`) automation rules for notifications, haptics, lamp, and cues.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<crate::rules::Rule>,
    /// Spatial AI Companion configuration (avatar, safe zones, camera following, SDK).
    #[serde(
        default,
        skip_serializing_if = "crate::companion::CompanionConfig::is_empty"
    )]
    pub companion: crate::companion::CompanionConfig,
    /// Optional pre-show countdown shown on outputs before the first GO fires.
    #[serde(default, skip_serializing_if = "crate::cues::ShowCountdown::is_empty")]
    pub countdown: crate::cues::ShowCountdown,
    /// Named audience viewpoints storing camera<->projector pairs for live 3D illusions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewpoints: Vec<crate::illusion::IllusionViewpoint>,
    /// Preserved top-level fields unknown to this build so load -> save never drops data.
    #[serde(flatten, default, skip_serializing_if = "toml::Table::is_empty")]
    pub extra: toml::Table,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: String::new(),
            blackout: false,
            master: 1.0,
            sources: Vec::new(),
            outputs: Vec::new(),
            surfaces: Vec::new(),
            cues: Vec::new(),
            midi: crate::midimap::MidiMap::default(),
            camera: CameraSetup::default(),
            soundtrack: crate::soundtrack::Soundtrack::default(),
            ambient: Ambient::default(),
            game: crate::game::GameConfig::default(),
            rules: Vec::new(),
            companion: crate::companion::CompanionConfig::default(),
            countdown: crate::cues::ShowCountdown::default(),
            viewpoints: Vec::new(),
            extra: toml::Table::new(),
        }
    }
}

/// A validation finding. Errors make a project unrenderable; warnings are advisory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// True for errors.
    pub error: bool,
    /// Human description.
    pub message: String,
}

impl Issue {
    fn err(message: impl Into<String>) -> Self {
        Self {
            error: true,
            message: message.into(),
        }
    }
    fn warn(message: impl Into<String>) -> Self {
        Self {
            error: false,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}",
            if self.error { "error" } else { "warning" },
            self.message
        )
    }
}

impl Project {
    /// Parses TOML text, migrating older schemas.
    pub fn from_toml(text: &str) -> Result<Self, ProjectError> {
        let mut doc: toml::Table =
            toml::from_str(text).map_err(|e| ProjectError::Parse(e.to_string()))?;
        migrate(&mut doc)?;
        let project: Self = doc
            .try_into()
            .map_err(|e: toml::de::Error| ProjectError::Parse(e.to_string()))?;
        Ok(project)
    }

    /// Serialises to TOML text with the current schema version, preserving any unknown fields in `extra`.
    pub fn to_toml(&self) -> Result<String, ProjectError> {
        let mut copy = self.clone();
        copy.schema_version = SCHEMA_VERSION;
        let extra = std::mem::take(&mut copy.extra);
        let base = toml::to_string_pretty(&copy).map_err(|e| ProjectError::Parse(e.to_string()))?;
        if extra.is_empty() {
            return Ok(base);
        }
        let mut scalars = toml::Table::new();
        let mut tables = toml::Table::new();
        for (k, v) in extra {
            let is_table = matches!(&v, toml::Value::Table(_))
                || matches!(&v, toml::Value::Array(arr) if arr.iter().any(|item| matches!(item, toml::Value::Table(_))));
            if is_table {
                tables.insert(k, v);
            } else {
                scalars.insert(k, v);
            }
        }
        let (first, rest) = base.split_once('\n').unwrap_or((base.as_str(), ""));
        let mut out = String::with_capacity(base.len() + 64);
        out.push_str(first);
        out.push('\n');
        if !scalars.is_empty() {
            let s =
                toml::to_string_pretty(&scalars).map_err(|e| ProjectError::Parse(e.to_string()))?;
            out.push_str(&s);
        }
        if !rest.is_empty() {
            out.push_str(rest);
        }
        if !tables.is_empty() {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            let t =
                toml::to_string_pretty(&tables).map_err(|e| ProjectError::Parse(e.to_string()))?;
            out.push_str(&t);
        }
        Ok(out)
    }

    /// Loads from a file.
    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_toml(&text)
    }

    /// Saves atomically: writes a sibling temp file, flushes, then renames over the target so a
    /// crash mid-write can never leave a truncated project behind.
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        let text = self.to_toml()?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tmp = dir.join(format!(".{file_name}.tmp-{}", std::process::id()));
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
        }
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }

    /// Finds a source by id.
    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// True when a surface shows source `id`, or a room view shows it as its content: removing
    /// it would leave them nothing to show.
    pub fn source_in_use(&self, id: &str) -> bool {
        self.surfaces.iter().any(|s| s.source == id)
            || self
                .sources
                .iter()
                .any(|s| matches!(&s.kind, SourceKind::RoomView { content } if content == id))
    }

    /// Finds an output by id.
    pub fn output(&self, id: &str) -> Option<&Output> {
        self.outputs.iter().find(|o| o.id == id)
    }

    /// Renames a surface and every cross-reference to it. Fails when invalid or taken.
    pub fn rename_surface(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        self.rewrite_id(IdKind::Surface, old, new)
    }

    /// Renames an output and every surface, source, companion, or parameter referencing it.
    pub fn rename_output(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        self.rewrite_id(IdKind::Output, old, new)
    }

    /// Renames a source and every surface, ambient layer, room view, or parameter referencing it.
    pub fn rename_source(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        self.rewrite_id(IdKind::Source, old, new)
    }

    /// Renames a cue and every rule or `/cue/<id>/...` address referencing it.
    pub fn rename_cue(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        self.rewrite_id(IdKind::Cue, old, new)
    }

    /// Renames a camera zone and every camera mapping or rule referencing it.
    pub fn rename_zone(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        self.rewrite_id(IdKind::Zone, old, new)
    }

    /// Renames a 3D illusion viewpoint and every illusion source referencing it.
    pub fn rename_viewpoint(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        self.rewrite_id(IdKind::Viewpoint, old, new)
    }

    /// True when any source, output or surface has this id.
    pub fn id_in_use(&self, id: &str) -> bool {
        self.sources.iter().any(|s| s.id == id)
            || self.outputs.iter().any(|o| o.id == id)
            || self.surfaces.iter().any(|s| s.id == id)
    }

    /// A free id derived from `prefix` (`prefix`, `prefix-2`, `prefix-3`, ...).
    pub fn fresh_id(&self, prefix: &str) -> String {
        let base: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let base = if base.is_empty() {
            "item".to_string()
        } else {
            base
        };
        if !self.id_in_use(&base) {
            return base;
        }
        let limit = self.sources.len() + self.outputs.len() + self.surfaces.len() + 3;
        (2..limit)
            .map(|n| format!("{base}-{n}"))
            .find(|id| !self.id_in_use(id))
            .unwrap_or(base)
    }

    /// Copies a surface under a fresh id, placed just above the original in draw order.
    /// Returns the new id.
    pub fn duplicate_surface(&mut self, id: &str) -> Option<String> {
        let original = self.surface(id)?.clone();
        let new_id = self.fresh_id(&format!("{id}-copy"));
        let mut copy = original;
        copy.id.clone_from(&new_id);
        copy.z += 1;
        copy.locked = false;
        self.surfaces.push(copy);
        Some(new_id)
    }

    /// Finds a surface by id.
    pub fn surface(&self, id: &str) -> Option<&Surface> {
        self.surfaces.iter().find(|s| s.id == id)
    }

    /// Finds a surface mutably.
    pub fn surface_mut(&mut self, id: &str) -> Option<&mut Surface> {
        self.surfaces.iter_mut().find(|s| s.id == id)
    }

    /// Finds an output mutably.
    pub fn output_mut(&mut self, id: &str) -> Option<&mut Output> {
        self.outputs.iter_mut().find(|o| o.id == id)
    }

    /// Placed outputs as desktop rectangles, with their index in `outputs`.
    pub fn placed_rects(&self) -> Vec<(usize, crate::blend::PlacedRect)> {
        self.outputs
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                let p = o.placement.as_ref()?;
                Some((
                    i,
                    crate::blend::PlacedRect {
                        x: i64::from(p.x),
                        y: i64::from(p.y),
                        width: i64::from(o.width),
                        height: i64::from(o.height),
                    },
                ))
            })
            .collect()
    }

    /// Sets blend widths from the overlap of placed outputs; returns how many edges changed.
    /// Outputs without a placement, or that overlap nothing, are left alone.
    pub fn suggest_blends(&mut self) -> usize {
        let mut n = 0;
        for (i, edge, width) in crate::blend::suggest_all(&self.placed_rects()) {
            let e = self.outputs[i].blend.edge_mut(edge);
            if (e.width - width).abs() > 1e-9 {
                e.width = width;
                n += 1;
            }
        }
        n
    }

    /// Surfaces drawn on `output`, in draw order.
    pub fn surfaces_for_output(&self, output: &str) -> Vec<&Surface> {
        let mut v: Vec<&Surface> = self
            .surfaces
            .iter()
            .filter(|s| s.output == output)
            .collect();
        v.sort_by_key(|s| s.z);
        v
    }

    /// Returns a display copy with the floating AI Companion overlay injected on `output`.
    #[must_use]
    pub fn with_companion(&self, output: &str, center: [f32; 2], size: [f32; 2]) -> Self {
        let mut surfaces = Vec::with_capacity(self.surfaces.len() + 1);
        surfaces.extend(self.surfaces.iter().cloned());
        let hw = f64::from(size[0].clamp(0.06, 0.8)) * 0.5;
        let hh = f64::from(size[1].clamp(0.06, 0.8)) * 0.5;
        let cx = f64::from(center[0]).clamp(hw, 1.0 - hw);
        let cy = f64::from(center[1]).clamp(hh, 1.0 - hh);
        let z = surfaces
            .iter()
            .map(|s| s.z)
            .max()
            .unwrap_or(0)
            .saturating_add(50);
        surfaces.push(Surface {
            id: crate::companion::COMPANION_SURFACE_ID.into(),
            output: output.into(),
            source: crate::companion::COMPANION_SOURCE_ID.into(),
            z,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            warp: WarpKind::Quad(crate::warp::Quad {
                corners: [
                    Vec2::new(cx - hw, cy - hh),
                    Vec2::new(cx + hw, cy - hh),
                    Vec2::new(cx + hw, cy + hh),
                    Vec2::new(cx - hw, cy + hh),
                ],
            }),
            masks: Vec::new(),
            locked: true,
            pins: Vec::new(),
            face_anchor: None,
        });
        Self {
            schema_version: self.schema_version,
            name: self.name.clone(),
            outputs: self.outputs.clone(),
            surfaces,
            sources: self.sources.clone(),
            blackout: self.blackout,
            master: self.master,
            ..Self::default()
        }
    }
}

/// True for ids that are safe in parameter addresses and file names.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Brings a raw TOML document up to [`SCHEMA_VERSION`] in place.
///
/// Each step is a pure function on the table; add a new arm when the schema changes and leave
fn default_fps() -> f64 {
    25.0
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_brush_size() -> f32 {
    12.0
}

fn default_white() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

mod ambient;
pub mod ambient_sound;
mod camera;
mod clockface;
mod demo;
mod device;
mod generators;
mod migrate;
mod notice;
mod now_playing;
mod params;
mod rewrite;
mod source_types;
mod validate;
pub mod widget;

pub use ambient::{
    day_part, day_part_at, Ambient, DayPart, Hours, Piece, DAY_PARTS, FASTEST_LEAVE, OWN_SOURCE,
};
pub use camera::{
    Brush, CameraKind, CameraRole, CameraSetup, CameraSlot, PaintInput, RoomEffect, Zone,
};
pub use clockface::ClockFace;
pub use demo::demo_project;
pub use device::{DeviceStatus, StatusLayout, StatusStyle, STATUS_PEAK, STATUS_WIDE};
pub use migrate::migrate;
pub use notice::{
    BannerEntrance, BannerLook, BannerStyle, FrameHarmony, PictureFrame, NOTICE_IMAGE_PEAK,
    PICTURE_SCALE, PICTURE_SCALE_RANGE,
};
pub use now_playing::{
    NowPlaying, NowPlayingStyle, NOW_PLAYING_PEAK, NOW_PLAYING_WIDE, NOW_PLAYING_WIDE_RANGE,
};
pub use rewrite::IdKind;
pub use source_types::{GeneratorKind, Playback, TestPattern};
pub use widget::{WidgetConfig, WidgetKind, WidgetStyle};

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used, clippy::too_many_lines)]
mod rewrite_tests;
#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used, clippy::too_many_lines)]
mod tests;
