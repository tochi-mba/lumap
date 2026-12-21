//! Last Light: a scenery light that follows the hour, climbs real scanned ledges at sunset,
//! holds a small low amber night glow, and runs backwards from the highest edge at wake time.

use crate::project::{Hours, Project};
use crate::sun::{SunLocation, SunTimes};
use serde::{Deserialize, Serialize};

/// Key under [`Project::extra`] storing [`LastLightConfig`] without bumping `SCHEMA_VERSION`.
pub const LAST_LIGHT_EXTRA_KEY: &str = "last_light";
/// Minimum sunset/sunrise transition length in minutes.
pub const MIN_TAKES_MINUTES: u32 = 5;
/// Maximum sunset/sunrise transition length in minutes.
pub const MAX_TAKES_MINUTES: u32 = 90;
/// Default sunset/sunrise transition length in minutes.
pub const DEFAULT_TAKES_MINUTES: u32 = 30;
/// Maximum night glow percentage (`0..=15`).
pub const MAX_NIGHT_GLOW_PCT: f32 = 15.0;
/// Default night glow percentage.
pub const DEFAULT_NIGHT_GLOW_PCT: f32 = 5.0;
/// Default room-empty minutes before sunset starts early via `presence.rs`.
pub const DEFAULT_EARLY_EMPTY_MINUTES: u32 = 30;

/// How long the night lasts after bedtime when no `Wake me` time is set, in hours.
const NIGHT_HOURS: f64 = 7.5;

const EDGE_SOFT_BAND: f32 = 0.025;
const LEDGE_HALF_THICKNESS: f32 = 0.028;
const NIGHT_GLOW_RADIUS: f32 = 0.075;

/// Local wall-clock time (`HH:MM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockTime {
    /// Hour (`0..=23`).
    pub hour: u8,
    /// Minute (`0..=59`).
    pub minute: u8,
}

impl Default for ClockTime {
    fn default() -> Self {
        Self {
            hour: 23,
            minute: 0,
        }
    }
}

impl ClockTime {
    /// Constructs a clamped [`ClockTime`].
    #[must_use]
    pub fn new(hour: u8, minute: u8) -> Self {
        Self {
            hour: hour.min(23),
            minute: minute.min(59),
        }
    }

    /// Returns decimal hours in `0.0..24.0`.
    #[must_use]
    pub fn decimal_hour(self) -> f64 {
        let c = self.sanitised();
        f64::from(c.hour) + f64::from(c.minute) / 60.0
    }

    /// Clamps `hour` and `minute` to valid clock bounds.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self::new(self.hour, self.minute)
    }

    /// Formats as `HH:MM`.
    #[must_use]
    pub fn format_hhmm(self) -> String {
        let c = self.sanitised();
        format!("{:02}:{:02}", c.hour, c.minute)
    }
}

/// How Last Light determines when bedtime arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Bedtime {
    /// Fixed local clock time (default `23:00`).
    Clock(ClockTime),
    /// Follow today's real local sunset from [`crate::sun`].
    RealSunset,
}

impl Default for Bedtime {
    fn default() -> Self {
        Self::Clock(ClockTime::default())
    }
}

fn default_takes_minutes() -> u32 {
    DEFAULT_TAKES_MINUTES
}

fn default_night_glow_pct() -> f32 {
    DEFAULT_NIGHT_GLOW_PCT
}

fn default_early_empty_minutes() -> u32 {
    DEFAULT_EARLY_EMPTY_MINUTES
}

fn default_night_glow_pos() -> [f32; 2] {
    [0.5, 0.90]
}

/// Settings for the Last Light scenery effect (`Bedtime`, `Takes`, `Wake me`, `Night glow`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastLightConfig {
    /// Bedtime anchor (`23:00` default or real local sunset).
    pub bedtime: Bedtime,
    /// Duration of the climbing sunset (and morning wake) in minutes (`5..=90`, default `30`).
    #[serde(default = "default_takes_minutes")]
    pub takes_minutes: u32,
    /// Optional morning wake time (`None` = off). Runs sunset backwards from highest edge down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_me: Option<ClockTime>,
    /// Residual low amber night glow percentage (`0..=15`, default `5`).
    #[serde(default = "default_night_glow_pct")]
    pub night_glow_pct: f32,
    /// Minutes of empty room from `presence.rs` that starts sunset early (default `30`).
    #[serde(default = "default_early_empty_minutes")]
    pub early_empty_minutes: u32,
    /// Normalised `[x, y]` position for the small low amber night glow (or mapped light switch).
    #[serde(default = "default_night_glow_pos")]
    pub night_glow_pos: [f32; 2],
    /// Optional geographic location for real-sunset calculations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<SunLocation>,
}

impl Default for LastLightConfig {
    fn default() -> Self {
        Self {
            bedtime: Bedtime::default(),
            takes_minutes: DEFAULT_TAKES_MINUTES,
            wake_me: None,
            night_glow_pct: DEFAULT_NIGHT_GLOW_PCT,
            early_empty_minutes: DEFAULT_EARLY_EMPTY_MINUTES,
            night_glow_pos: default_night_glow_pos(),
            location: None,
        }
    }
}

impl LastLightConfig {
    /// Clamps every setting to its documented safe bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let bedtime = match self.bedtime {
            Bedtime::Clock(t) => Bedtime::Clock(t.sanitised()),
            Bedtime::RealSunset => Bedtime::RealSunset,
        };
        let night_glow_pct = if self.night_glow_pct.is_finite() {
            self.night_glow_pct.clamp(0.0, MAX_NIGHT_GLOW_PCT)
        } else {
            DEFAULT_NIGHT_GLOW_PCT
        };
        let px = if self.night_glow_pos[0].is_finite() {
            self.night_glow_pos[0].clamp(0.05, 0.95)
        } else {
            0.5
        };
        let py = if self.night_glow_pos[1].is_finite() {
            self.night_glow_pos[1].clamp(0.05, 0.95)
        } else {
            0.90
        };
        Self {
            bedtime,
            takes_minutes: self
                .takes_minutes
                .clamp(MIN_TAKES_MINUTES, MAX_TAKES_MINUTES),
            wake_me: self.wake_me.map(ClockTime::sanitised),
            night_glow_pct,
            early_empty_minutes: self.early_empty_minutes.clamp(5, 180),
            night_glow_pos: [px, py],
            location: self.location,
        }
    }

    /// Reads [`LastLightConfig`] from `project.extra`, falling back to defaults.
    #[must_use]
    pub fn from_project_extra(project: &Project) -> Self {
        let Some(val) = project.extra.get(LAST_LIGHT_EXTRA_KEY) else {
            return Self::default();
        };
        val.clone()
            .try_into::<Self>()
            .map(|c| c.sanitised())
            .unwrap_or_default()
    }

    /// Persists [`LastLightConfig`] into `project.extra` without touching `SCHEMA_VERSION`.
    pub fn save_to_project_extra(&self, project: &mut Project) {
        let clean = self.sanitised();
        if let Ok(toml::Value::Table(tbl)) = toml::Value::try_from(clean) {
            project
                .extra
                .insert(LAST_LIGHT_EXTRA_KEY.to_string(), toml::Value::Table(tbl));
        }
    }

    /// Resolves the bedtime decimal hour (`0.0..24.0`), using `sun` when [`Bedtime::RealSunset`].
    #[must_use]
    pub fn resolve_bedtime_hour(&self, sun: Option<SunTimes>) -> f64 {
        match self.bedtime {
            Bedtime::Clock(t) => t.decimal_hour(),
            Bedtime::RealSunset => sun.map_or(18.0, |s| s.sunset.rem_euclid(24.0)),
        }
    }

    /// Returns active sunset-to-wake [`Hours`] for ambient scheduling integration.
    #[must_use]
    pub fn active_hours(&self, sun: Option<SunTimes>) -> Hours {
        let s = self.sanitised();
        let bed = s.resolve_bedtime_hour(sun);
        let start = (bed - f64::from(s.takes_minutes) / 60.0).rem_euclid(24.0);
        Hours {
            from: start,
            until: s.night_end(bed),
        }
    }

    /// When the night ends for a bedtime at decimal hour `bed`: the `Wake me` time, or
    /// [`NIGHT_HOURS`] after bedtime. The one rule both [`Self::active_hours`] and
    /// [`Self::evaluate_at`] keep.
    fn night_end(&self, bed: f64) -> f64 {
        self.wake_me.map_or_else(
            || (bed + NIGHT_HOURS).rem_euclid(24.0),
            ClockTime::decimal_hour,
        )
    }

    /// Evaluates the Last Light moment at local `hour` (`0.0..24.0`), optional solar times, and
    /// continuous room-empty duration from `presence.rs`.
    #[must_use]
    pub fn evaluate_at(
        &self,
        hour: f64,
        sun: Option<SunTimes>,
        presence_empty_minutes: u32,
    ) -> LastLightMoment {
        let cfg = self.sanitised();
        let h = if hour.is_finite() {
            hour.rem_euclid(24.0)
        } else {
            12.0
        };
        let dur_h = f64::from(cfg.takes_minutes) / 60.0;
        let bed = cfg.resolve_bedtime_hour(sun);
        let early_shift = if presence_empty_minutes >= cfg.early_empty_minutes {
            f64::from(presence_empty_minutes - cfg.early_empty_minutes + 15) / 60.0
        } else {
            0.0
        };
        let effective_bed = (bed - early_shift).rem_euclid(24.0);
        let sunset_start = (effective_bed - dur_h).rem_euclid(24.0);
        let wake_hour = cfg.wake_me.map(ClockTime::decimal_hour);
        let night_end = cfg.night_end(bed);

        // 1. Morning wake ramp (runs backwards from highest edge downward).
        if let Some(wake) = wake_hour {
            let wake_start = (wake - dur_h).rem_euclid(24.0);
            if (Hours {
                from: wake_start,
                until: wake,
            })
            .holds(h)
            {
                let elapsed = (h - wake_start).rem_euclid(24.0);
                let wake_frac = (elapsed / dur_h).clamp(0.0, 1.0) as f32;
                let progress = (1.0 - wake_frac).clamp(0.0, 1.0);
                return LastLightMoment {
                    phase: LastLightPhase::MorningWake { progress },
                    progress,
                    wash_rgb: sunset_palette(progress),
                    night_glow_level: (cfg.night_glow_pct / 100.0) * (1.0 - wake_frac),
                    night_glow_pos: cfg.night_glow_pos,
                };
            }
        }

        // 2. Evening climbing sunset.
        if (Hours {
            from: sunset_start,
            until: effective_bed,
        })
        .holds(h)
        {
            let elapsed = (h - sunset_start).rem_euclid(24.0);
            let progress = (elapsed / dur_h).clamp(0.0, 1.0) as f32;
            return LastLightMoment {
                phase: LastLightPhase::EveningSunset { progress },
                progress,
                wash_rgb: sunset_palette(progress),
                night_glow_level: cfg.night_glow_pct / 100.0,
                night_glow_pos: cfg.night_glow_pos,
            };
        }

        // 3. Night glow window.
        let night_span = Hours {
            from: effective_bed,
            until: night_end,
        };
        if night_span.holds(h) {
            return LastLightMoment {
                phase: LastLightPhase::NightGlow,
                progress: 1.0,
                wash_rgb: [0.0, 0.0, 0.0],
                night_glow_level: cfg.night_glow_pct / 100.0,
                night_glow_pos: cfg.night_glow_pos,
            };
        }

        // 4. Daylight soft wash: cooler around solar noon, warmer toward golden hour.
        LastLightMoment {
            phase: LastLightPhase::Daylight,
            progress: 0.0,
            wash_rgb: daylight_palette(h, sun),
            night_glow_level: 0.0,
            night_glow_pos: cfg.night_glow_pos,
        }
    }
}

/// Phase of the Last Light cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LastLightPhase {
    /// Daytime soft wash (cooler at noon, warmer late afternoon).
    Daylight,
    /// Evening sunset climbing from floor toward highest ledges (`progress` `0.0 -> 1.0`).
    EveningSunset {
        /// Sunset progression (`0.0` = start, `1.0` = bedtime).
        progress: f32,
    },
    /// Bedtime/night: full black except the small low amber night glow.
    NightGlow,
    /// Morning `Wake me` reverse climb (`progress` `1.0 -> 0.0` from top edge down).
    MorningWake {
        /// Remaining darkness fraction (`1.0` = dark, `0.0` = full light).
        progress: f32,
    },
}

/// Evaluated Last Light colour and progress snapshot for rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LastLightMoment {
    /// Current phase.
    pub phase: LastLightPhase,
    /// Lit-cutoff progress (`0.0` = full wall lit, `1.0` = only night glow).
    pub progress: f32,
    /// Active lit pixel RGB (`0.0..=1.0`).
    pub wash_rgb: [f32; 3],
    /// Night glow intensity (`0.0..=0.15`).
    pub night_glow_level: f32,
    /// Normalised `[x, y]` centre for the night glow spot.
    pub night_glow_pos: [f32; 2],
}

/// Normalised ledge/rail span derived from `RoomFields::anchors.ledges`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LedgeSpan {
    /// Start endpoint in normalised `[0, 1]^2` wall coordinates.
    pub a: [f32; 2],
    /// End endpoint in normalised `[0, 1]^2` wall coordinates.
    pub b: [f32; 2],
    /// Scan confidence score (`0..=1`).
    pub score: f32,
}

/// Scan geometry distilled for Last Light (ledges + optional relief grid). Falls back cleanly to a
/// plain rising wall when empty/unscanned.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LastLightScan {
    /// Normalised ledge/edge spans (`RoomFields::anchors.ledges` divided by frame size).
    pub ledges: Vec<LedgeSpan>,
    /// Optional normalised relief grid `(width, height, data in 0..=1)` from `RoomFields::relief`.
    pub relief: Option<(u32, u32, Vec<f32>)>,
}

impl LastLightScan {
    /// Plain unscanned wall fallback.
    #[must_use]
    pub fn plain() -> Self {
        Self::default()
    }

    /// Samples relief `[0.0, 1.0]` at normalised `(nx, ny)`.
    #[must_use]
    pub fn sample_relief(&self, nx: f32, ny: f32) -> f32 {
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

    /// Fixed per-pixel persistence score in `(0.0, 1.0)` determining when a pixel goes dark as
    /// `progress` climbs `0.0 -> 1.0`:
    /// - Plain wall rises smoothly from bottom (`ny = 1.0`) to top (`ny = 0.0`) in `[0.02, 0.50]`.
    /// - Scanned relief boosts proud objects (`+0.0..=0.04`).
    /// - Ledges hold light longer than surrounding wall (`0.56..=0.99`), with upper ledges (`ny`
    ///   smaller) strictly outlasting lower ledges.
    #[must_use]
    pub fn stay_score(&self, nx: f32, ny: f32) -> f32 {
        let x = nx.clamp(0.0, 1.0);
        let y = ny.clamp(0.0, 1.0);
        let wall_stay = (1.0 - y) * 0.48 + 0.02;
        let relief_boost = self.sample_relief(x, y) * 0.04;
        let mut best = (wall_stay + relief_boost).min(0.53);

        for ledge in &self.ledges {
            let dist = point_to_segment_dist([x, y], ledge.a, ledge.b);
            if dist < LEDGE_HALF_THICKNESS {
                let mid_y = ((ledge.a[1] + ledge.b[1]) * 0.5).clamp(0.0, 1.0);
                let band_falloff = 1.0 - (dist / LEDGE_HALF_THICKNESS);
                let peak_stay = 0.56 + (1.0 - mid_y) * 0.42;
                let ledge_stay = wall_stay + (peak_stay - wall_stay) * smoothstep(band_falloff);
                best = best.max(ledge_stay);
            }
        }
        best.clamp(0.01, 0.99)
    }

    /// Renders `moment` into an RGBA8 buffer of `width * height * 4` bytes.
    ///
    /// During sunset/wake, lit area shrinks strictly monotonically as `progress` increases while
    /// keeping lit pixels bright warm gold/rose/orange-red (avoiding muddy dim red). At
    /// `progress >= 1.0`, every pixel is `#000000` except the low amber night glow.
    #[must_use]
    pub fn render_rgba(&self, moment: &LastLightMoment, width: u32, height: u32) -> Vec<u8> {
        let (w, h) = (width.max(1), height.max(1));
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        let wf = w as f32;
        let hf = h as f32;
        for y in 0..h {
            let ny = (y as f32 + 0.5) / hf;
            for x in 0..w {
                let nx = (x as f32 + 0.5) / wf;
                let idx = ((y as usize) * (w as usize) + (x as usize)) * 4;
                let rgb = self.pixel_rgb(moment, nx, ny);
                rgba[idx] = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[idx + 3] = 255;
            }
        }
        rgba
    }

    fn pixel_rgb(&self, moment: &LastLightMoment, nx: f32, ny: f32) -> [f32; 3] {
        let glow = night_glow_rgb(moment.night_glow_level, moment.night_glow_pos, nx, ny);
        if matches!(moment.phase, LastLightPhase::Daylight) {
            return moment.wash_rgb;
        }
        if matches!(moment.phase, LastLightPhase::NightGlow) || moment.progress >= 1.0 {
            return glow;
        }
        let stay = self.stay_score(nx, ny);
        if stay <= moment.progress {
            return glow;
        }
        let mask = smoothstep(((stay - moment.progress) / EDGE_SOFT_BAND).clamp(0.0, 1.0));
        // Keep lit ledges bright warm orange-red rather than dim mud; only blend at the thin edge.
        let lit = [
            moment.wash_rgb[0] * mask,
            moment.wash_rgb[1] * mask,
            moment.wash_rgb[2] * mask,
        ];
        [
            lit[0].max(glow[0]),
            lit[1].max(glow[1]),
            lit[2].max(glow[2]),
        ]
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
    let falloff = smoothstep(1.0 - d / NIGHT_GLOW_RADIUS);
    let strength = level.clamp(0.0, 0.15) * falloff;
    // Warm amber zero-blue night light.
    [strength, strength * 0.48, 0.0]
}

fn daylight_palette(hour: f64, sun: Option<SunTimes>) -> [f32; 3] {
    let noon = sun.map_or(12.5, |s| {
        let mut ss = s.sunset.rem_euclid(24.0);
        let sr = s.sunrise.rem_euclid(24.0);
        if ss <= sr {
            ss += 24.0;
        }
        ((sr + ss) * 0.5).rem_euclid(24.0)
    });
    let dist_from_noon = ((hour - noon).rem_euclid(24.0)).min((noon - hour).rem_euclid(24.0));
    let warm_t = (dist_from_noon / 7.0).clamp(0.0, 1.0) as f32;
    let cool = [0.86, 0.93, 1.0];
    let warm = [1.0, 0.82, 0.62];
    lerp_rgb(cool, warm, warm_t)
}

fn sunset_palette(progress: f32) -> [f32; 3] {
    let p = progress.clamp(0.0, 1.0);
    let gold = [1.0, 0.80, 0.34];
    let rose = [1.0, 0.42, 0.34];
    let ember = [1.0, 0.28, 0.06];
    if p < 0.5 {
        lerp_rgb(gold, rose, p * 2.0)
    } else {
        lerp_rgb(rose, ember, (p - 0.5) * 2.0)
    }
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
    let proj_x = a[0] + dx * t;
    let proj_y = a[1] + dy * t;
    (p[0] - proj_x).hypot(p[1] - proj_y)
}

#[cfg(test)]
#[path = "last_light_tests.rs"]
mod tests;
