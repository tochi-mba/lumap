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

pub use flashing::{
    BARBER_STRIPES_PER_SECOND, DISCO_BEATS_PER_SECOND, PHOTOSAFE_FLASHES_PER_SECOND,
    SHAFT_FRAMES_PER_SECOND, STROBE_FLASHES_PER_SECOND, WATERFALL_RADIANS_PER_SECOND,
};
pub use generators::{Dial, GeneratorCategory};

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
    /// A live change to a widget setting that names a file, a folder or a place
    /// ([`widget::owner_only`]): refused whoever sends it, the lab's `set_param` included.
    #[error("{}", widget::owner_only_refusal(.0))]
    OwnerOnly(String),
}

mod room_edge;
pub use room_edge::{EdgeLook, RoomEdge, TakenOff};
mod shape_guess;
pub use shape_guess::{GuessedShape, ShapeGuess};

mod source_def;
pub use source_def::{ScreenShare, ScreenShows, Source, SourceKind};

pub mod turns;
pub use turns::Turns;

mod output;
pub use display_mark::{same_shape, DisplayIdentity, DisplayMark, Standing};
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
    /// flat white at the same level; "Even out bright and pale" sets this from the scan.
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
    /// How a picture that is not this surface's shape sits on it. Stretched when a file does
    /// not say, as every show was before there was a choice.
    #[serde(default, skip_serializing_if = "Fit::is_default")]
    pub fit: Fit,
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
    /// What the people in the room call it ("the shelf", "over the sofa"), so the companion's
    /// AI and the Co-Pilot can be told a place by name with no camera.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nicknames: Vec<String>,
    /// The edge of the room it was made to light, when lumap made it for one: what a list of
    /// the room's edges tells from that the light is on (see [`RoomEdge`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_edge: Option<RoomEdge>,
    /// The room face this surface was made from and its original corners, so a rescan recognises
    /// untouched and hand-changed surfaces cleanly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_from: Option<MadeFrom>,
    /// Set when lumap could only guess the shape of the outline the surface was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guessed: Option<GuessedShape>,
}

/// The room face a surface was made from and the corners it had when made (normalised projector
/// coordinates `[0, 1]^2`: top-left, top-right, bottom-right, bottom-left).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MadeFrom {
    /// Id of the room face in `room.toml`.
    pub face_id: String,
    /// Corners in normalised projector coordinates when made or last moved from a scan.
    pub corners: [Vec2; 4],
    /// True when the last scan was taken in without placing it ([`Surface::leave_behind`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_seen: bool,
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

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_no_guard(v: &f64) -> bool {
    v.abs() < 1e-12
}

/// The GO guard a new show starts with, in seconds: a key that bounces cannot skip a cue.
pub const NEW_SHOW_GO_GUARD: f64 = 0.3;

/// The longest GO guard, in seconds.
pub const MAX_GO_GUARD: f64 = 5.0;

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
    /// How loud the show's songs play, 0 to 1 (`/music/volume`).
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub music_volume: f64,
    /// Move the audio-reactive looks with music played in other apps (Spotify, a browser) as
    /// the computer's sound meter hears it, even with no Now Playing widget on the wall
    /// (`/music/outside`). Off by default: on Windows the meter runs a hidden PowerShell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside_music: bool,
    /// Seconds a second GO is ignored after one, so a doubled press cannot skip a cue
    /// (`/show/go_guard`). 0 switches the guard off.
    #[serde(default, skip_serializing_if = "is_no_guard")]
    pub go_guard: f64,
    /// Where the walkaround photos are when not in `<show>.scan/walkaround`, as scans are named
    /// (from the show's folder): Save As puts its copy beside another show's photos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walkaround: Option<String>,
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
    /// What was heard in the songs (tempo, bars, loudness) and what the made show was built
    /// from, so the show can be made again without listening and says when it is out of date.
    #[serde(default, skip_serializing_if = "crate::beatmap::Beatmap::is_empty")]
    pub beatmap: crate::beatmap::Beatmap,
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
    /// Named collapsible surface groups for the hierarchical Scene Outliner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<SurfaceGroup>,
    /// Named logical follower slots and per-zone surface layout overrides.
    #[serde(
        default,
        skip_serializing_if = "crate::follower::FollowerConfig::is_empty"
    )]
    pub followers: crate::follower::FollowerConfig,
    /// Evening wind-down and projector-friendly sleep configuration.
    #[serde(
        default,
        skip_serializing_if = "crate::night::NightModeConfig::is_empty"
    )]
    pub night_mode: crate::night::NightModeConfig,
    /// Strictly LAN-local smart home bridge targets and inbound webhooks.
    #[serde(
        default,
        skip_serializing_if = "crate::smart_home::SmartHomeConfig::is_empty"
    )]
    pub smart_home: crate::smart_home::SmartHomeConfig,
    /// Wall-anchored spatial memory pins, reminders, and timers.
    #[serde(
        default,
        skip_serializing_if = "crate::memory_pins::MemoryPinsConfig::is_empty"
    )]
    pub memory_pins: crate::memory_pins::MemoryPinsConfig,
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
            music_volume: 1.0,
            outside_music: false,
            go_guard: 0.0,
            walkaround: None,
            sources: Vec::new(),
            outputs: Vec::new(),
            surfaces: Vec::new(),
            cues: Vec::new(),
            midi: crate::midimap::MidiMap::default(),
            camera: CameraSetup::default(),
            soundtrack: crate::soundtrack::Soundtrack::default(),
            beatmap: crate::beatmap::Beatmap::default(),
            ambient: Ambient::default(),
            game: crate::game::GameConfig::default(),
            rules: Vec::new(),
            companion: crate::companion::CompanionConfig::default(),
            countdown: crate::cues::ShowCountdown::default(),
            viewpoints: Vec::new(),
            groups: Vec::new(),
            followers: crate::follower::FollowerConfig::default(),
            night_mode: crate::night::NightModeConfig::default(),
            smart_home: crate::smart_home::SmartHomeConfig::default(),
            memory_pins: crate::memory_pins::MemoryPinsConfig::default(),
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
    /// An empty show as the app makes one: [`Project::default`] with the GO guard at
    /// [`NEW_SHOW_GO_GUARD`]. A file without a guard still loads with none, as it was saved.
    #[must_use]
    pub fn new_show() -> Self {
        Self {
            go_guard: NEW_SHOW_GO_GUARD,
            ..Self::default()
        }
    }

    /// Parses TOML text, migrating older schemas. Every number the app trusts is held to its range ([`Project::repair`]); use
    /// [`Project::from_toml_repaired`] to hear what was put right.
    pub fn from_toml(text: &str) -> Result<Self, ProjectError> {
        Self::from_toml_repaired(text).map(|(project, _)| project)
    }

    /// Serialises to TOML text with the current schema version, preserving any unknown fields in `extra`.
    pub fn to_toml(&self) -> Result<String, ProjectError> {
        let mut copy = self.clone();
        copy.schema_version = SCHEMA_VERSION;
        copy.take_private();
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

    /// True when a surface shows source `id`, or another source shows it as its content
    /// ([`SourceKind::shows`]): removing it would leave them nothing to show.
    pub fn source_in_use(&self, id: &str) -> bool {
        self.surfaces.iter().any(|s| s.source == id)
            || self.sources.iter().any(|s| s.kind.shows(id))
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
        // Never the made show's prefix, on any candidate: Make the show and Clear would take
        // it for theirs (a second `show` would otherwise be `show-2`).
        let own = crate::autoshow::own_id;
        let first = own(&base);
        if !self.id_in_use(&first) {
            return first;
        }
        let limit = self.sources.len() + self.outputs.len() + self.surfaces.len() + 3;
        (2..limit)
            .map(|n| own(&format!("{base}-{n}")))
            .find(|id| !self.id_in_use(id))
            .unwrap_or(first)
    }

    /// Copies a surface under a fresh id, placed just above the original in draw order with
    /// gapless integer `z` ordering on its output. Returns the new id.
    pub fn duplicate_surface(&mut self, id: &str) -> Option<String> {
        let original = self.surface(id)?.clone();
        let output = original.output.clone();
        let new_id = self.fresh_id(&format!("{id}-copy"));
        let mut ordered: Vec<String> = self
            .surfaces_for_output(&output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let insert_at = ordered
            .iter()
            .position(|sid| sid == id)
            .map_or(ordered.len(), |i| i + 1);
        ordered.insert(insert_at, new_id.clone());

        let mut copy = original;
        copy.id.clone_from(&new_id);
        copy.locked = false;
        self.surfaces.push(copy);
        for (z, sid) in ordered.iter().enumerate() {
            if let Some(s) = self.surface_mut(sid) {
                s.z = z as i32;
            }
        }
        if let Some(group_idx) = self
            .groups
            .iter()
            .position(|g| g.members.iter().any(|m| m == id))
        {
            self.groups[group_idx].members.push(new_id.clone());
        }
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

    /// Sets blend widths from overlapping placed outputs, or defaults to 12% facing edges when
    /// extended OS monitors are adjacent (`<= 32` px gap); returns how many edges changed.
    pub fn suggest_blends(&mut self) -> usize {
        const ADJACENT_OPTICAL_BLEND: f64 = 0.12;
        const ADJACENT_GAP_PX: i64 = 32;
        let mut n = 0;
        for (i, edge, width) in crate::blend::suggest_all(&self.placed_rects()) {
            let e = self.outputs[i].blend.edge_mut(edge);
            if (e.width - width).abs() > 1e-9 {
                e.width = width;
                n += 1;
            }
        }
        if n > 0 {
            return n;
        }
        let rects = self.placed_rects();
        for (idx, &(ia, a)) in rects.iter().enumerate() {
            if !self.outputs[ia].enabled {
                continue;
            }
            for &(ib, b) in &rects[idx + 1..] {
                if !self.outputs[ib].enabled {
                    continue;
                }
                let oy = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
                let ox = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
                let h_adj = if (a.x + a.width - b.x).abs() <= ADJACENT_GAP_PX && oy > 0 {
                    Some((crate::blend::Edge::Right, crate::blend::Edge::Left))
                } else if (b.x + b.width - a.x).abs() <= ADJACENT_GAP_PX && oy > 0 {
                    Some((crate::blend::Edge::Left, crate::blend::Edge::Right))
                } else {
                    None
                };
                let edges = h_adj.or_else(|| {
                    if (a.y + a.height - b.y).abs() <= ADJACENT_GAP_PX && ox > 0 {
                        Some((crate::blend::Edge::Bottom, crate::blend::Edge::Top))
                    } else if (b.y + b.height - a.y).abs() <= ADJACENT_GAP_PX && ox > 0 {
                        Some((crate::blend::Edge::Top, crate::blend::Edge::Bottom))
                    } else {
                        None
                    }
                });
                if let Some((edge_a, edge_b)) = edges {
                    let ea = self.outputs[ia].blend.edge_mut(edge_a);
                    if ea.width <= 0.0 {
                        ea.width = ADJACENT_OPTICAL_BLEND;
                        n += 1;
                    }
                    let eb = self.outputs[ib].blend.edge_mut(edge_b);
                    if eb.width <= 0.0 {
                        eb.width = ADJACENT_OPTICAL_BLEND;
                        n += 1;
                    }
                }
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
        let (proj_w, proj_h) = self.output(output).map_or((16.0, 9.0), |o| {
            (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
        });
        let size = size.map(|v| crate::companion::finite_or(v, 0.24));
        let mut w_norm = f64::from(size[0].clamp(0.06, 0.8));
        let mut h_norm = if (size[0] - size[1]).abs() > 1e-4 {
            f64::from(size[1].clamp(0.06, 0.8))
        } else {
            w_norm * (proj_w / proj_h)
        };
        if h_norm > 0.8 {
            w_norm *= 0.8 / h_norm;
            h_norm = 0.8;
        }
        let hw = w_norm * 0.5;
        let hh = h_norm * 0.5;
        let center = center.map(|v| f64::from(crate::companion::finite_or(v, 0.5)));
        let (cx, cy) = (center[0].clamp(hw, 1.0 - hw), center[1].clamp(hh, 1.0 - hh));
        self.with_overlay_quad(
            output,
            crate::companion::COMPANION_SURFACE_ID,
            crate::companion::COMPANION_SOURCE_ID,
            [cx - hw, cy - hh, cx + hw, cy + hh],
            50,
        )
    }

    /// Returns a display copy with the floating AI Companion overlay sized from `width` and
    /// `wall_aspect` (`dx / dy` from scan correspondence) on `output` so circles stay round
    /// even on tilted walls.
    #[must_use]
    pub fn with_companion_aspect(
        &self,
        output: &str,
        center: [f32; 2],
        width: f32,
        wall_aspect: f32,
    ) -> Self {
        let (proj_w, proj_h) = self.output(output).map_or((16.0, 9.0), |o| {
            (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
        });
        let aspect = if wall_aspect.is_finite() {
            f64::from(wall_aspect.clamp(0.5, 2.0))
        } else {
            1.0
        };
        let mut w_norm = f64::from(crate::companion::finite_or(width, 0.24).clamp(0.06, 0.8));
        let mut h_norm = w_norm * (proj_w / proj_h) * aspect;
        if h_norm > 0.8 {
            w_norm *= 0.8 / h_norm;
            h_norm = 0.8;
        }
        let hw = w_norm * 0.5;
        let hh = h_norm * 0.5;
        let center = center.map(|v| f64::from(crate::companion::finite_or(v, 0.5)));
        let (cx, cy) = (center[0].clamp(hw, 1.0 - hw), center[1].clamp(hh, 1.0 - hh));
        self.with_overlay_quad(
            output,
            crate::companion::COMPANION_SURFACE_ID,
            crate::companion::COMPANION_SOURCE_ID,
            [cx - hw, cy - hh, cx + hw, cy + hh],
            50,
        )
    }

    /// Returns a display copy with the wide companion speech-bubble overlay at normalised `[x, y, w, h]`.
    #[must_use]
    pub fn with_companion_bubble(&self, output: &str, rect: [f32; 4]) -> Self {
        let rect = rect.map(|v| crate::companion::finite_or(v, 0.0));
        let x0 = f64::from(rect[0].clamp(0.0, 0.94));
        let y0 = f64::from(rect[1].clamp(0.0, 0.94));
        let x1 = (f64::from(rect[0]) + f64::from(rect[2].clamp(0.06, 1.0))).clamp(x0 + 0.06, 1.0);
        let y1 = (f64::from(rect[1]) + f64::from(rect[3].clamp(0.04, 0.8))).clamp(y0 + 0.04, 1.0);
        self.with_overlay_quad(
            output,
            crate::companion::COMPANION_BUBBLE_SURFACE_ID,
            crate::companion::COMPANION_BUBBLE_SOURCE_ID,
            [x0, y0, x1, y1],
            51,
        )
    }

    fn with_overlay_quad(
        &self,
        output: &str,
        surface_id: &str,
        source_id: &str,
        bounds: [f64; 4],
        z_offset: i32,
    ) -> Self {
        let mut surfaces = Vec::with_capacity(self.surfaces.len() + 1);
        surfaces.extend(self.surfaces.iter().cloned());
        let z = surfaces
            .iter()
            .map(|s| s.z)
            .max()
            .unwrap_or(0)
            .saturating_add(z_offset);
        let [x0, y0, x1, y1] = bounds;
        surfaces.push(Surface {
            id: surface_id.into(),
            output: output.into(),
            source: source_id.into(),
            z,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            fit: Fit::default(),
            warp: WarpKind::Quad(crate::warp::Quad {
                corners: [
                    Vec2::new(x0, y0),
                    Vec2::new(x1, y0),
                    Vec2::new(x1, y1),
                    Vec2::new(x0, y1),
                ],
            }),
            masks: Vec::new(),
            locked: true,
            pins: Vec::new(),
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        });
        Self {
            schema_version: self.schema_version,
            name: self.name.clone(),
            outputs: self.outputs.clone(),
            surfaces,
            sources: self.sources.clone(),
            blackout: self.blackout,
            master: self.master,
            // The scene reads Night mode's warm, dim filter from the project it is given.
            night_mode: self.night_mode.clone(),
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
mod ambient_ops;
pub mod ambient_sound;
mod camera;
mod camera_looks;
mod camera_slot;
mod clockface;
mod colour_params;
mod demo;
mod device;
pub(crate) mod display_mark;
pub mod fit;
mod flashing;
mod forget;
mod generators;
mod groups;
mod migrate;
mod notice;
mod now_playing;
mod params;
mod repair;
mod repair_walk;
mod rewrite;
mod rewrite_extra;
mod room_moment;
mod room_tuning;
mod source_types;
mod unknown;
mod validate;
pub mod widget;

pub use ambient::{
    day_part, day_part_at, Ambient, DayPart, Hours, Piece, PieceLayer, DAY_PARTS, FASTEST_LEAVE,
    OWN_SOURCE,
};
pub use camera::{
    redact_url, strip_url_credentials, Brush, CameraKind, CameraRole, CameraSetup, CameraSlot,
    PaintInput, RoomEffect, ScanLayer, WifiCamProtocol, Zone, ACTIONCAM_ADDRESS, EXPOSURE_LIMIT,
};
pub use camera_looks::LooksAt;
pub use clockface::ClockFace;
pub use colour_params::{colour_paths, SourceColour, COLOUR_PARTS};
pub use demo::demo_project;
pub use device::{DeviceStatus, StatusLayout, StatusStyle, STATUS_PEAK, STATUS_WIDE};
pub use fit::{Crop, Fit, FitMode, PictureEdge};
pub use groups::SurfaceGroup;
pub use migrate::migrate;
pub use notice::{
    BannerEntrance, BannerLook, BannerStyle, FrameHarmony, PictureFrame, NOTICE_IMAGE_PEAK,
    PICTURE_SCALE, PICTURE_SCALE_RANGE,
};
pub use now_playing::{
    NowPlaying, NowPlayingStyle, NOW_PLAYING_PEAK, NOW_PLAYING_WIDE, NOW_PLAYING_WIDE_RANGE,
};
pub use rewrite::IdKind;
pub use room_tuning::{RoomTuning, ROOM_AUDIO_REACT, ROOM_INTENSITY};
pub use source_types::{GeneratorKind, Playback, TestPattern};
pub use unknown::parts_lost;
pub use widget::{
    is_date, mode_label, owner_only_address, owner_only_refusal, WidgetConfig, WidgetKind,
    WidgetStyle, MAX_CHECKINS, MAX_TILES,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::too_many_lines)]
mod forget_extra_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::too_many_lines)]
mod rewrite_extra_tests;
#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used, clippy::too_many_lines)]
mod rewrite_tests;
#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used, clippy::too_many_lines)]
mod tests;
#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used, clippy::too_many_lines)]
mod tests_features;

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod companion_shape_tests {
    use super::*;

    #[test]
    fn with_companion_respects_scanned_wall_aspect_and_preserves_width() {
        let mut p = demo_project();
        p.outputs[0].width = 1920;
        p.outputs[0].height = 1080;
        let out_id = p.outputs[0].id.clone();

        // When a scan gives a tilted-wall aspect (e.g., 1.25), height follows width * proj * aspect.
        let tilted = p.with_companion_aspect(&out_id, [0.5, 0.5], 0.24, 1.25);
        let s = tilted
            .surface(crate::companion::COMPANION_SURFACE_ID)
            .unwrap();
        let WarpKind::Quad(q) = &s.warp else {
            panic!("companion surface should be a quad");
        };
        let w_norm = q.corners[1].x - q.corners[0].x;
        let h_norm = q.corners[2].y - q.corners[0].y;
        assert!((w_norm - 0.24).abs() < 1e-6);
        let expected_h = 0.24 * (1920.0 / 1080.0) * 1.25;
        assert!((h_norm - expected_h).abs() < 1e-6);

        // Passing the aspect-corrected [w_norm, h_norm] to with_companion preserves it.
        let kept = p.with_companion(&out_id, [0.5, 0.5], [w_norm as f32, h_norm as f32]);
        let ks = kept
            .surface(crate::companion::COMPANION_SURFACE_ID)
            .unwrap();
        let WarpKind::Quad(kq) = &ks.warp else {
            panic!("companion surface should be a quad");
        };
        assert!(((kq.corners[2].y - kq.corners[0].y) - expected_h).abs() < 1e-5);
    }
}
