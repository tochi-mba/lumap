//! Frame source for the Last Light scenery effect.
//!
//! What Last Light shows at an hour is decided in one place, [`lumap_core::last_light`]. This
//! source asks it at the hour of the show ([`ShowHour`]: the room's local time from the editor's
//! room clock, never UTC), lets it move no faster than a sleeper may meet
//! ([`lumap_core::last_light::Settle`]: it starts dark, and takes a minute to all the light),
//! and puts the answer on a frame. Told no hour (a render, a preview), it draws the hour it is
//! asked for at once.
//!
//! What it reads of the room comes in one [`LastLightRoom`] that the editor hands every source
//! each frame ([`SourceSet::set_last_light_room`]): how many whole minutes nobody has been seen,
//! which starts the sunset early in an empty room, the scan of the projector each Last Light
//! source is shown on, whose ledges hold the light longest, and what the room's night does to
//! the wall.

use crate::{Frame, FrameSource, ShowHour, SourceSet};
use lumap_core::last_light::{
    Bedtime, LastLightConfig, LastLightMoment, LastLightScan, LedgeSpan, NightOver, Settle,
    DEFAULT_NIGHT_GLOW_PCT,
};
use lumap_core::pet::{PetMood, PetPose};
use lumap_core::project::Project;
use lumap_core::sun::SunLocation;
use std::collections::HashMap;
use std::sync::Arc;

/// Key under [`Project::extra`] listing source ids that run Last Light.
pub const LAST_LIGHT_SOURCES_EXTRA_KEY: &str = "last_light_sources";
/// Key under [`Project::extra`] storing Last Light settings.
pub use lumap_core::last_light::LAST_LIGHT_EXTRA_KEY;

const FRAME_BASE_SIZE: u32 = 288;
/// Seconds between two pictures while the light moves at its own pace, and while it catches up.
const REDRAW_SECS: f64 = 0.25;
const REDRAW_CATCHING_UP_SECS: f64 = 0.1;
/// The smallest change of darkness worth a new picture: well under one step of a byte.
const SEEN_CHANGE: f32 = 0.000_4;

/// Ledge span in normalised `[0, 1]^2` coordinates (derived from `RoomFields::anchors.ledges`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LastLightLedge {
    /// Start endpoint in `[0, 1]^2`.
    pub a: [f32; 2],
    /// End endpoint in `[0, 1]^2`.
    pub b: [f32; 2],
}

/// Last Light runtime settings read from `Project::extra["last_light"]`.
#[derive(Debug, Clone, PartialEq)]
pub struct LastLightParams {
    /// Use real local sunset instead of fixed clock bedtime.
    pub real_sunset: bool,
    /// Fixed bedtime hour (`0..=23`, default `23`).
    pub bedtime_hour: u8,
    /// Fixed bedtime minute (`0..=59`, default `0`).
    pub bedtime_minute: u8,
    /// Transition duration in minutes (`5..=90`, default `30`).
    pub takes_minutes: u32,
    /// Optional morning wake time `(hour, minute)`.
    pub wake_me: Option<(u8, u8)>,
    /// Night glow percentage (`0..=15`, default `12`).
    pub night_glow_pct: f32,
    /// Normalised `[x, y]` position of the low amber night glow.
    pub night_glow_pos: [f32; 2],
    /// Optional location for `sun.rs` sunset calculation.
    pub location: Option<SunLocation>,
}

impl Default for LastLightParams {
    fn default() -> Self {
        Self {
            real_sunset: false,
            bedtime_hour: 23,
            bedtime_minute: 0,
            takes_minutes: 30,
            wake_me: None,
            night_glow_pct: DEFAULT_NIGHT_GLOW_PCT,
            night_glow_pos: [0.5, 0.90],
            location: None,
        }
    }
}

impl LastLightParams {
    /// Reads parameters from `project.extra["last_light"]` and `project.ambient.location`,
    /// through [`LastLightConfig::from_project_extra`]: the one reader of those settings, so
    /// the design panel shows what the light itself plays.
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        Self::from_config(
            &LastLightConfig::from_project_extra(project),
            project.ambient.location,
        )
    }

    /// The panel's view of `config` (already sanitised), with the room's `location`.
    /// Under a real-sunset bedtime the clock bedtime shows its default, `23:00`.
    #[must_use]
    pub fn from_config(config: &LastLightConfig, location: Option<SunLocation>) -> Self {
        let defaults = Self::default();
        let (real_sunset, bedtime_hour, bedtime_minute) = match config.bedtime {
            Bedtime::Clock(t) => (false, t.hour, t.minute),
            Bedtime::RealSunset => (true, defaults.bedtime_hour, defaults.bedtime_minute),
        };
        Self {
            real_sunset,
            bedtime_hour,
            bedtime_minute,
            takes_minutes: config.takes_minutes,
            wake_me: config.wake_me.map(|t| (t.hour, t.minute)),
            night_glow_pct: config.night_glow_pct,
            night_glow_pos: config.night_glow_pos,
            location,
        }
    }

    /// Writes these Last Light parameters into `project.extra` without touching `SCHEMA_VERSION`,
    /// preserving any sibling keys such as `early_empty_minutes`, `night_glow_pos`, and `location`.
    pub fn write_to_project(&self, project: &mut Project) {
        let mut obj = project
            .extra
            .get(LAST_LIGHT_EXTRA_KEY)
            .and_then(|v| serde_json::to_value(v).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        obj.insert(
            "bedtime".to_string(),
            serde_json::json!({
                "mode": if self.real_sunset { "real_sunset" } else { "clock" },
                "hour": self.bedtime_hour,
                "minute": self.bedtime_minute,
            }),
        );
        obj.insert(
            "takes_minutes".to_string(),
            serde_json::json!(self.takes_minutes.clamp(5, 90)),
        );
        obj.insert(
            "night_glow_pct".to_string(),
            serde_json::json!(self.night_glow_pct.clamp(0.0, 15.0)),
        );
        match self.wake_me {
            Some((wh, wm)) => {
                obj.insert(
                    "wake_me".to_string(),
                    serde_json::json!({ "hour": wh, "minute": wm }),
                );
            }
            None => {
                obj.remove("wake_me");
            }
        }
        if let Ok(val) = serde_json::from_value(serde_json::Value::Object(obj)) {
            project.extra.insert(LAST_LIGHT_EXTRA_KEY.to_string(), val);
        }
    }
}

/// What Last Light reads of the room, handed to every source by
/// [`SourceSet::set_last_light_room`]. The editor makes a new one only when something in it
/// changes, so a source tells a new room from the one it has by its pointer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LastLightRoom {
    /// Whole minutes the room has been seen empty (0 while someone is there, or while no
    /// camera watches it).
    pub empty_minutes: u32,
    /// True while the computer has not said its time zone yet: the hour may be another one, so
    /// the light stays dark.
    pub clock_waits: bool,
    /// True while the room sleeps under Evening wind-down, which keeps the wall black: the light
    /// waits too, so that what comes back is never a wall already bright.
    pub asleep: bool,
    /// What the room's night does to the picture after it is drawn.
    pub over: NightOver,
    /// The scan each Last Light source is drawn over, by source id, in the source's own
    /// `[0, 1]^2`; a source missing here draws on a plain wall.
    pub scans: HashMap<String, Arc<LastLightScan>>,
    /// What each Borrow a Colour is told, by source id. It has the same way from the editor to
    /// the thread that draws as the rest of this.
    pub borrow: HashMap<String, crate::borrow_colour_src::BorrowTold>,
    /// The pose and mood each Mote that follows the room wears in place of its own, by source
    /// id; one missing here wears its own. It goes the same way as `borrow`.
    pub pets: HashMap<String, (PetPose, PetMood)>,
}

impl SourceSet {
    /// Tells every source what Last Light reads of the room, before it is polled; a source
    /// put in later is told too.
    pub fn set_last_light_room(&mut self, room: LastLightRoom) {
        if *self.core.last_light_room == room {
            return;
        }
        let room = Arc::new(room);
        self.core.last_light_room = Arc::clone(&room);
        for src in self.core.sources.values_mut() {
            src.set_last_light_room(&room);
        }
    }

    /// What Last Light was last told of the room.
    #[must_use]
    pub fn last_light_room(&self) -> &LastLightRoom {
        &self.core.last_light_room
    }
}

/// Returns `true` when `source_id` is registered as a Last Light scenery source in `project.extra`.
#[must_use]
pub fn is_last_light_source(project: &Project, source_id: &str) -> bool {
    project
        .extra
        .get(LAST_LIGHT_SOURCES_EXTRA_KEY)
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(source_id)))
}

/// Registers `source_id` as a Last Light scenery source in `project.extra`.
pub fn mark_last_light_source(project: &mut Project, source_id: &str) {
    let mut ids: Vec<String> = project
        .extra
        .get(LAST_LIGHT_SOURCES_EXTRA_KEY)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if !ids.iter().any(|id| id == source_id) {
        ids.push(source_id.to_string());
    }
    if let Ok(val) = serde_json::from_value(serde_json::Value::Array(
        ids.into_iter().map(serde_json::Value::String).collect(),
    )) {
        project
            .extra
            .insert(LAST_LIGHT_SOURCES_EXTRA_KEY.to_string(), val);
    }
}

/// Live [`FrameSource`] rendering Last Light across a whole projector.
pub struct LastLightSource {
    config: LastLightConfig,
    scan: Arc<LastLightScan>,
    told: Option<ShowHour>,
    hour_override: Option<f64>,
    empty_minutes: u32,
    /// When the empty minutes last changed, on the sources' clock; `None` until a frame saw it.
    empty_since: Option<f64>,
    waits: bool,
    over: NightOver,
    settle: Settle,
    aspect: Option<f64>,
    last_frame_t: Option<f64>,
    /// When the picture was drawn, and what it shows; `None` when it has to be drawn again.
    drawn: Option<(f64, LastLightMoment)>,
    frame: Arc<Frame>,
}

impl Default for LastLightSource {
    fn default() -> Self {
        Self::new()
    }
}

impl LastLightSource {
    /// Creates a new Last Light source with default settings and a plain wall.
    #[must_use]
    pub fn new() -> Self {
        Self {
            config: LastLightConfig::default(),
            scan: Arc::new(LastLightScan::plain()),
            told: None,
            hour_override: None,
            empty_minutes: 0,
            empty_since: None,
            waits: false,
            over: NightOver::default(),
            settle: Settle::default(),
            aspect: None,
            last_frame_t: None,
            drawn: None,
            frame: Arc::new(Frame::solid(16, 16, [0, 0, 0, 255])),
        }
    }

    /// Sets explicit scan ledges and optional relief grid in normalised coordinates.
    pub fn set_scan(&mut self, ledges: Vec<LastLightLedge>, relief: Option<(u32, u32, Vec<f32>)>) {
        self.scan = Arc::new(LastLightScan {
            ledges: ledges
                .into_iter()
                .map(|l| LedgeSpan {
                    a: l.a,
                    b: l.b,
                    score: 1.0,
                })
                .collect(),
            relief,
        });
        self.drawn = None;
    }

    /// Takes what it reads of the room for the source `source_id`: the empty minutes, the
    /// room's night and that source's scan (a plain wall when the room has none for it).
    pub fn take_room(&mut self, room: &LastLightRoom, source_id: &str) {
        self.set_presence_empty_minutes(room.empty_minutes);
        self.waits = room.clock_waits || room.asleep;
        self.over = room.over;
        let scan = room
            .scans
            .get(source_id)
            .map_or_else(|| Arc::new(LastLightScan::plain()), Arc::clone);
        if !Arc::ptr_eq(&scan, &self.scan) && *scan != *self.scan {
            self.scan = scan;
            self.drawn = None;
        }
    }

    /// Overrides the local decimal hour (`0.0..24.0`), for previews and tests: drawn at once.
    pub fn set_hour_override(&mut self, hour: Option<f64>) {
        self.hour_override = hour;
    }

    /// Updates continuous room-empty duration from `presence.rs`.
    pub fn set_presence_empty_minutes(&mut self, empty_minutes: u32) {
        if self.empty_minutes != empty_minutes {
            self.empty_minutes = empty_minutes;
            self.empty_since = None;
        }
    }

    /// Updates the settings directly (for tests or preview rendering).
    pub fn set_config(&mut self, config: &LastLightConfig) {
        self.config = config.sanitised();
    }

    /// The empty minutes with the part of the next one that has passed, so that an early sunset
    /// goes down as smoothly as any other.
    fn empty_minutes_at(&mut self, t: f64) -> f64 {
        let since = *self.empty_since.get_or_insert(t);
        let part = if self.empty_minutes == 0 {
            0.0
        } else {
            ((t - since) / 60.0).clamp(0.0, 1.0)
        };
        f64::from(self.empty_minutes) + part
    }

    /// What to show at `t`, and whether the light is still on its way to where it should be.
    fn moment_at(&mut self, t: f64) -> (LastLightMoment, bool) {
        let dt = self.last_frame_t.map_or(0.0, |before| t - before);
        self.last_frame_t = Some(t);
        let empty = self.empty_minutes_at(t);
        let told = self.told.unwrap_or(ShowHour::UNTOLD);
        let hour = self.hour_override.unwrap_or_else(|| told.hour());
        let mut moment = self.config.evaluate_at(hour, Some(told.sun), empty);
        moment.over = self.over;
        if self.told.is_none() || self.hour_override.is_some() {
            return (moment, false);
        }
        let target = if self.waits { 1.0 } else { moment.progress };
        moment.progress = self.settle.step(target, dt);
        // A Path Light comes and goes in seconds: drawn as often as the light that catches up.
        let hurries = self.over.path_light > 0.0;
        (
            moment,
            hurries || (moment.progress - target).abs() > SEEN_CHANGE,
        )
    }

    fn render(&self, moment: &LastLightMoment) -> Frame {
        let (width, height) = crate::size_at_aspect(self.aspect.unwrap_or(1.0), FRAME_BASE_SIZE);
        Frame {
            width,
            height,
            rgba: self.scan.render_rgba(moment, width, height),
        }
    }
}

/// True when the two would give the same picture, to the eye.
fn looks_the_same(a: &LastLightMoment, b: &LastLightMoment) -> bool {
    let ends = |m: &LastLightMoment| (m.progress <= 0.0, m.progress >= 1.0);
    (a.progress - b.progress).abs() < SEEN_CHANGE
        && ends(a) == ends(b)
        && (0..3).all(|k| (a.day_rgb[k] - b.day_rgb[k]).abs() < 0.002)
        && (a.night_glow_level - b.night_glow_level).abs() < 1e-6
        && (0..2).all(|k| (a.night_glow_pos[k] - b.night_glow_pos[k]).abs() < 1e-6)
        && (a.over.dims_to - b.over.dims_to).abs() < 0.002
        && (a.over.path_light - b.over.path_light).abs() < 0.000_5
}

impl FrameSource for LastLightSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let (moment, catching_up) = self.moment_at(t);
        let every = if self.told.is_none() || self.hour_override.is_some() {
            0.0
        } else if catching_up {
            REDRAW_CATCHING_UP_SECS
        } else {
            REDRAW_SECS
        };
        let stale = self
            .drawn
            .as_ref()
            .is_none_or(|(at, shown)| (t - at).abs() >= every && !looks_the_same(shown, &moment));
        if stale {
            self.frame = Arc::new(self.render(&moment));
            self.drawn = Some((t, moment));
        }
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        // Kept going while a show has its place: a picture kept from the evening would flash up
        // when the show ends in the night.
        false
    }

    fn configure_project(&mut self, project: &Project) {
        self.set_config(&LastLightConfig::from_project_extra(project));
    }

    fn set_hour(&mut self, hour: Option<ShowHour>) {
        self.told = hour;
    }

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        if aspect == self.aspect {
            return false;
        }
        self.aspect = aspect;
        self.drawn = None;
        true
    }
}

#[cfg(test)]
#[path = "last_light_src_tests.rs"]
mod tests;
