//! Frame source for the Last Light scenery effect.
//!
//! Renders daylight cool-to-warm wash from [`lumap_core::sun`], an evening sunset shadow line
//! climbing from the floor toward upper scanned ledges (`anchors.ledges` + `relief`, or plain
//! wall fallback) by shrinking lit area rather than muddying deep red, a small low amber night
//! glow (`0..=15` %), and reverse morning wake from the highest edge downward.

use crate::{Frame, FrameSource};
use lumap_core::project::{Hours, Project};
use lumap_core::sun::{sun_times_unix, SunLocation, SunTimes};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Key under [`Project::extra`] listing source ids that run Last Light.
pub const LAST_LIGHT_SOURCES_EXTRA_KEY: &str = "last_light_sources";
/// Key under [`Project::extra`] storing Last Light settings.
pub const LAST_LIGHT_EXTRA_KEY: &str = "last_light";

const FRAME_BASE_SIZE: u32 = 192;
const LEDGE_HALF_THICKNESS: f32 = 0.028;
const EDGE_SOFT_BAND: f32 = 0.025;
const NIGHT_GLOW_RADIUS: f32 = 0.075;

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
    params: LastLightParams,
    ledges: Vec<LastLightLedge>,
    relief: Option<(u32, u32, Vec<f32>)>,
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
            params: LastLightParams::default(),
            ledges: Vec::new(),
            relief: None,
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
        self.ledges = ledges;
        self.relief = relief;
        self.last_render_t = None;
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

    /// Updates parameters directly (for tests or preview rendering).
    pub fn set_params(&mut self, params: LastLightParams) {
        if self.params != params {
            self.params = params;
            self.last_render_t = None;
        }
    }

    fn current_hour_and_sun(&self) -> (f64, Option<SunTimes>) {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0_i64, |d| d.as_secs() as i64);
        let sun = self
            .params
            .location
            .and_then(|loc| sun_times_unix(loc, secs, 0));
        let hour = self.hour_override.unwrap_or_else(|| {
            let day_secs = secs.rem_euclid(86_400) as f64;
            day_secs / 3600.0
        });
        (hour, sun)
    }

    fn stay_score(&self, nx: f32, ny: f32) -> f32 {
        let wall_stay = (1.0 - ny.clamp(0.0, 1.0)) * 0.48 + 0.02;
        let relief_boost = self.sample_relief(nx, ny) * 0.04;
        let mut best = (wall_stay + relief_boost).min(0.53);
        for ledge in &self.ledges {
            let d = point_to_segment_dist([nx, ny], ledge.a, ledge.b);
            if d < LEDGE_HALF_THICKNESS {
                let mid_y = ((ledge.a[1] + ledge.b[1]) * 0.5).clamp(0.0, 1.0);
                let falloff = smoothstep(1.0 - d / LEDGE_HALF_THICKNESS);
                let peak = 0.56 + (1.0 - mid_y) * 0.42;
                best = best.max(wall_stay + (peak - wall_stay) * falloff);
            }
        }
        best.clamp(0.01, 0.99)
    }

    fn sample_relief(&self, nx: f32, ny: f32) -> f32 {
        let Some((w, h, data)) = &self.relief else {
            return 0.0;
        };
        if *w == 0 || *h == 0 || data.len() != (*w as usize) * (*h as usize) {
            return 0.0;
        }
        let ix = ((nx.clamp(0.0, 1.0) * (*w as f32 - 1.0)).round() as usize).min(*w as usize - 1);
        let iy = ((ny.clamp(0.0, 1.0) * (*h as f32 - 1.0)).round() as usize).min(*h as usize - 1);
        data[iy * (*w as usize) + ix].clamp(0.0, 1.0)
    }

    fn render_now(&self) -> Frame {
        let (hour, sun) = self.current_hour_and_sun();
        let (progress, wash_rgb, glow_level, is_daylight) =
            evaluate_moment(&self.params, hour, sun, self.empty_minutes);
        let (w, h) = match self.aspect {
            Some(a) if a.is_finite() && a > 0.0 => crate::size_at_aspect(a, FRAME_BASE_SIZE),
            _ => (FRAME_BASE_SIZE, FRAME_BASE_SIZE),
        };
        let (wf, hf) = (w as f32, h as f32);
        Frame::from_fn_scoped(w, h, |x, y| {
            let nx = (x as f32 + 0.5) / wf;
            let ny = (y as f32 + 0.5) / hf;
            if is_daylight {
                return [
                    (wash_rgb[0] * 255.0).round() as u8,
                    (wash_rgb[1] * 255.0).round() as u8,
                    (wash_rgb[2] * 255.0).round() as u8,
                    255,
                ];
            }
            let glow = night_glow_rgb(glow_level, self.params.night_glow_pos, nx, ny);
            let stay = self.stay_score(nx, ny);
            let rgb = if progress >= 1.0 || stay <= progress {
                glow
            } else {
                let m = smoothstep(((stay - progress) / EDGE_SOFT_BAND).clamp(0.0, 1.0));
                [
                    (wash_rgb[0] * m).max(glow[0]),
                    (wash_rgb[1] * m).max(glow[1]),
                    (wash_rgb[2] * m).max(glow[2]),
                ]
            };
            [
                (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                255,
            ]
        })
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
        let next = LastLightParams::from_project(project);
        self.set_params(next);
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

fn evaluate_moment(
    p: &LastLightParams,
    hour: f64,
    sun: Option<SunTimes>,
    empty_minutes: u32,
) -> (f32, [f32; 3], f32, bool) {
    let h = if hour.is_finite() {
        hour.rem_euclid(24.0)
    } else {
        12.0
    };
    let dur_h = f64::from(p.takes_minutes.clamp(5, 90)) / 60.0;
    let bed = if p.real_sunset {
        sun.map_or(18.0, |s| s.sunset.rem_euclid(24.0))
    } else {
        f64::from(p.bedtime_hour.min(23)) + f64::from(p.bedtime_minute.min(59)) / 60.0
    };
    let early = if empty_minutes >= 30 {
        f64::from(empty_minutes - 15) / 60.0
    } else {
        0.0
    };
    let eff_bed = (bed - early).rem_euclid(24.0);
    let sunset_start = (eff_bed - dur_h).rem_euclid(24.0);
    let wake_h = p
        .wake_me
        .map(|(wh, wm)| f64::from(wh.min(23)) + f64::from(wm.min(59)) / 60.0);
    let night_end = wake_h.unwrap_or_else(|| (bed + 7.5).rem_euclid(24.0));
    let glow_level = (p.night_glow_pct.clamp(0.0, 15.0)) / 100.0;

    if let Some(wake) = wake_h {
        let wake_start = (wake - dur_h).rem_euclid(24.0);
        if (Hours {
            from: wake_start,
            until: wake,
        })
        .holds(h)
        {
            let frac = ((h - wake_start).rem_euclid(24.0) / dur_h).clamp(0.0, 1.0) as f32;
            let prog = (1.0 - frac).clamp(0.0, 1.0);
            return (prog, sunset_palette(prog), glow_level * (1.0 - frac), false);
        }
    }
    if (Hours {
        from: sunset_start,
        until: eff_bed,
    })
    .holds(h)
    {
        let prog = ((h - sunset_start).rem_euclid(24.0) / dur_h).clamp(0.0, 1.0) as f32;
        return (prog, sunset_palette(prog), glow_level, false);
    }
    if (Hours {
        from: eff_bed,
        until: night_end,
    })
    .holds(h)
    {
        return (1.0, [0.0, 0.0, 0.0], glow_level, false);
    }
    let dist = ((h - 12.5).rem_euclid(24.0)).min((12.5 - h).rem_euclid(24.0));
    let warm_t = (dist / 7.0).clamp(0.0, 1.0) as f32;
    (
        0.0,
        lerp_rgb([0.86, 0.93, 1.0], [1.0, 0.82, 0.62], warm_t),
        0.0,
        true,
    )
}

fn sunset_palette(p: f32) -> [f32; 3] {
    let gold = [1.0, 0.80, 0.34];
    let rose = [1.0, 0.42, 0.34];
    let ember = [1.0, 0.28, 0.06];
    if p < 0.5 {
        lerp_rgb(gold, rose, p * 2.0)
    } else {
        lerp_rgb(rose, ember, (p - 0.5) * 2.0)
    }
}

fn night_glow_rgb(level: f32, pos: [f32; 2], nx: f32, ny: f32) -> [f32; 3] {
    if level <= 1e-4 {
        return [0.0, 0.0, 0.0];
    }
    let d = (nx - pos[0]).hypot(ny - pos[1]);
    if d >= NIGHT_GLOW_RADIUS {
        return [0.0, 0.0, 0.0];
    }
    let s = level.clamp(0.0, 0.15) * smoothstep(1.0 - d / NIGHT_GLOW_RADIUS);
    [s, s * 0.48, 0.0]
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn point_to_segment_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-8 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    (p[0] - (a[0] + dx * t)).hypot(p[1] - (a[1] + dy * t))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn last_light_source_shrinks_monotonically_to_night_glow() {
        let mut src = LastLightSource::new();
        src.set_scan(
            vec![
                LastLightLedge {
                    a: [0.2, 0.70],
                    b: [0.8, 0.70],
                },
                LastLightLedge {
                    a: [0.2, 0.22],
                    b: [0.8, 0.22],
                },
            ],
            None,
        );
        src.set_hour_override(Some(22.90));
        let late = src.frame(0.0).unwrap();
        let upper = late.pixel(
            i64::from(late.width / 2),
            (0.22 * late.height as f32) as i64,
        );
        let lower = late.pixel(
            i64::from(late.width / 2),
            (0.70 * late.height as f32) as i64,
        );
        assert!(upper[0] > 180, "upper ledge bright: {upper:?}");
        assert_eq!(lower, [0, 0, 0, 255], "lower ledge already dark");

        src.set_hour_override(Some(23.50));
        let night = src.frame(2.0).unwrap();
        assert_eq!(
            night.pixel(
                i64::from(night.width / 2),
                (0.22 * night.height as f32) as i64
            ),
            [0, 0, 0, 255]
        );
        let glow = night.pixel(
            i64::from(night.width / 2),
            (0.90 * night.height as f32) as i64,
        );
        assert!(glow[0] > 0 && glow[2] == 0);
    }
}
