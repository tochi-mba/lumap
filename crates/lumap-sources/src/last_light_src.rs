//! Frame source for the Last Light scenery effect.
//!
//! What Last Light shows at an hour is decided in one place, [`lumap_core::last_light`]: a
//! daylight cool-to-warm wash, an evening sunset shadow line climbing from the floor toward
//! upper scanned ledges, a small low amber night glow (`0..=15` %), and a reverse morning wake
//! from the highest edge downward. This source only asks it, at the hour of the show
//! ([`ShowHour`]: the room's local time from the editor's room clock, never UTC), and puts the
//! answer on a frame.
//!
//! What it reads of the room comes in one [`LastLightRoom`] that the editor hands every source
//! each frame ([`SourceSet::set_last_light_room`]): how many whole minutes nobody has been seen,
//! which starts the sunset early in an empty room, and the scan of the projector each Last
//! Light source is shown on, whose ledges hold the light longest.

use crate::{Frame, FrameSource, ShowHour, SourceSet};
use lumap_core::last_light::{LastLightConfig, LastLightScan, LedgeSpan};
use lumap_core::project::Project;
use lumap_core::sun::SunLocation;
use std::collections::HashMap;
use std::sync::Arc;

/// Key under [`Project::extra`] listing source ids that run Last Light.
pub const LAST_LIGHT_SOURCES_EXTRA_KEY: &str = "last_light_sources";
/// Key under [`Project::extra`] storing Last Light settings.
pub const LAST_LIGHT_EXTRA_KEY: &str = "last_light";

const FRAME_BASE_SIZE: u32 = 192;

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
    /// Night glow percentage (`0..=15`, default `5`).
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
            night_glow_pct: 5.0,
            night_glow_pos: [0.5, 0.90],
            location: None,
        }
    }
}

impl LastLightParams {
    /// Reads parameters from `project.extra["last_light"]` and `project.ambient.location`.
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        let mut out = Self {
            location: project.ambient.location,
            ..Self::default()
        };
        let Some(tbl) = project
            .extra
            .get(LAST_LIGHT_EXTRA_KEY)
            .and_then(|v| v.as_table())
        else {
            return out;
        };
        #[allow(clippy::redundant_closure_for_method_calls)]
        {
            if let Some(bed) = tbl.get("bedtime").and_then(|v| v.as_table()) {
                out.real_sunset = bed.get("mode").and_then(|v| v.as_str()) == Some("real_sunset");
                if let Some(h) = bed.get("hour").and_then(|v| v.as_integer()) {
                    out.bedtime_hour = h.clamp(0, 23) as u8;
                }
                if let Some(m) = bed.get("minute").and_then(|v| v.as_integer()) {
                    out.bedtime_minute = m.clamp(0, 59) as u8;
                }
            }
            if let Some(t) = tbl.get("takes_minutes").and_then(|v| v.as_integer()) {
                out.takes_minutes = t.clamp(5, 90) as u32;
            }
            if let Some(wake) = tbl.get("wake_me").and_then(|v| v.as_table()) {
                let h = wake
                    .get("hour")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(7)
                    .clamp(0, 23) as u8;
                let m = wake
                    .get("minute")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(0)
                    .clamp(0, 59) as u8;
                out.wake_me = Some((h, m));
            }
        }
        if let Some(g) = tbl
            .get("night_glow_pct")
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
        {
            out.night_glow_pct = (g as f32).clamp(0.0, 15.0);
        }
        out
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
    /// The scan each Last Light source is drawn over, by source id, in the source's own
    /// `[0, 1]^2`; a source missing here draws on a plain wall.
    pub scans: HashMap<String, Arc<LastLightScan>>,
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
    aspect: Option<f64>,
    last_render_t: Option<f64>,
    frame: Arc<Frame>,
}

impl Default for LastLightSource {
    fn default() -> Self {
        Self::new()
    }
}

impl LastLightSource {
    /// Creates a new Last Light source with default settings and plain wall fallback.
    #[must_use]
    pub fn new() -> Self {
        Self {
            config: LastLightConfig::default(),
            scan: Arc::new(LastLightScan::plain()),
            told: None,
            hour_override: None,
            empty_minutes: 0,
            aspect: None,
            last_render_t: None,
            frame: Arc::new(Frame::solid(
                FRAME_BASE_SIZE,
                FRAME_BASE_SIZE,
                [0, 0, 0, 255],
            )),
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
        self.last_render_t = None;
    }

    /// Takes what it reads of the room for the source `source_id`: the empty minutes and that
    /// source's scan (a plain wall when the room has none for it).
    pub fn take_room(&mut self, room: &LastLightRoom, source_id: &str) {
        self.set_presence_empty_minutes(room.empty_minutes);
        let scan = room
            .scans
            .get(source_id)
            .map_or_else(|| Arc::new(LastLightScan::plain()), Arc::clone);
        if !Arc::ptr_eq(&scan, &self.scan) && *scan != *self.scan {
            self.scan = scan;
            self.last_render_t = None;
        }
    }

    /// Overrides the local decimal hour (`0.0..24.0`), useful for previews and tests.
    pub fn set_hour_override(&mut self, hour: Option<f64>) {
        self.hour_override = hour;
        self.last_render_t = None;
    }

    /// Updates continuous room-empty duration from `presence.rs`.
    pub fn set_presence_empty_minutes(&mut self, empty_minutes: u32) {
        if self.empty_minutes != empty_minutes {
            self.empty_minutes = empty_minutes;
            self.last_render_t = None;
        }
    }

    /// Updates the settings directly (for tests or preview rendering).
    pub fn set_config(&mut self, config: &LastLightConfig) {
        let config = config.sanitised();
        if self.config != config {
            self.config = config;
            self.last_render_t = None;
        }
    }

    /// The local hour and today's sun it draws for: an hour overridden for a preview, else the
    /// hour of the show it was told, else [`ShowHour::UNTOLD`] (a render, a preview).
    fn hour_and_sun(&self) -> (f64, lumap_core::sun::SunTimes) {
        let told = self.told.unwrap_or(ShowHour::UNTOLD);
        (self.hour_override.unwrap_or_else(|| told.hour()), told.sun)
    }

    fn render_now(&self) -> Frame {
        let (hour, sun) = self.hour_and_sun();
        let moment = self.config.evaluate_at(hour, Some(sun), self.empty_minutes);
        let (w, h) = match self.aspect {
            Some(a) if a.is_finite() && a > 0.0 => crate::size_at_aspect(a, FRAME_BASE_SIZE),
            _ => (FRAME_BASE_SIZE, FRAME_BASE_SIZE),
        };
        let (width, height) = (w.max(1), h.max(1));
        Frame {
            width,
            height,
            rgba: self.scan.render_rgba(&moment, width, height),
        }
    }
}

impl FrameSource for LastLightSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let refresh = self
            .last_render_t
            .is_none_or(|prev| (t - prev).abs() >= 1.0);
        if refresh {
            self.frame = Arc::new(self.render_now());
            self.last_render_t = Some(t);
        }
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure_project(&mut self, project: &Project) {
        self.set_config(&LastLightConfig::from_project_extra(project));
    }

    fn set_hour(&mut self, hour: Option<ShowHour>) {
        // Drawn afresh within a second, like every other frame: the hour moves on slowly.
        self.told = hour;
    }

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        if aspect == self.aspect {
            return false;
        }
        self.aspect = aspect;
        self.last_render_t = None;
        true
    }
}

#[cfg(test)]
#[path = "last_light_src_tests.rs"]
mod tests;
