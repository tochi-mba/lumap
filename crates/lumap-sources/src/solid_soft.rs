//! Soft-edged, colour-temperature-warmed solid light sources.
//!
//! A plain projector rectangle draws a sharp frame edge on the wall. Light solids add
//! **Warmth** (`1800` to `6500` K, default `3000` K) and **Soft edge** (`0` to `40` % of the
//! short side, default `15` %) so White and coloured lights feather smoothly to `#000000` before
//! reaching the surface or projector border.

use crate::borrow_colour_src::{
    is_borrow_colour_source, BorrowColourSource, BorrowColourSourceConfig,
};
use crate::last_light_src::{is_last_light_source, LastLightSource};
use crate::{Frame, FrameSource};
use lumap_core::project::{Project, SourceKind};
use std::sync::Arc;

/// Minimum colour temperature in Kelvin (deep candlelight).
pub const MIN_WARMTH_K: f32 = 1800.0;
/// Maximum colour temperature in Kelvin (neutral daylight).
pub const MAX_WARMTH_K: f32 = 6500.0;
/// Default colour temperature in Kelvin (`3000` K warm white).
pub const DEFAULT_WARMTH_K: f32 = 3000.0;
/// Minimum edge feather percentage (`0` = hard edge).
pub const MIN_SOFT_EDGE_PCT: f32 = 0.0;
/// Maximum edge feather percentage (`40` % of the shorter side).
pub const MAX_SOFT_EDGE_PCT: f32 = 40.0;
/// Default edge feather percentage (`15` % of the shorter side).
pub const DEFAULT_SOFT_EDGE_PCT: f32 = 15.0;
/// Key under [`Project::extra`] storing per-source solid light settings.
pub const SOLID_LIGHT_EXTRA_KEY: &str = "solid_light";

const LIGHT_BASE_SIZE: u32 = 256;

/// Per-source Warmth and Soft edge settings for Light solids.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolidLightSettings {
    /// Colour temperature in Kelvin (`1800..=6500`, default `3000`).
    pub warmth_k: f32,
    /// Soft edge width as a percentage of the shorter side (`0..=40`, default `15`).
    pub soft_edge_pct: f32,
}

impl Default for SolidLightSettings {
    fn default() -> Self {
        Self {
            warmth_k: DEFAULT_WARMTH_K,
            soft_edge_pct: DEFAULT_SOFT_EDGE_PCT,
        }
    }
}

impl SolidLightSettings {
    /// Neutral un-feathered settings matching legacy flat solids.
    #[must_use]
    pub const fn flat() -> Self {
        Self {
            warmth_k: MAX_WARMTH_K,
            soft_edge_pct: 0.0,
        }
    }

    /// Clamps `warmth_k` and `soft_edge_pct` to valid ranges.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let warmth_k = if self.warmth_k.is_finite() {
            self.warmth_k.clamp(MIN_WARMTH_K, MAX_WARMTH_K)
        } else {
            DEFAULT_WARMTH_K
        };
        let soft_edge_pct = if self.soft_edge_pct.is_finite() {
            self.soft_edge_pct
                .clamp(MIN_SOFT_EDGE_PCT, MAX_SOFT_EDGE_PCT)
        } else {
            DEFAULT_SOFT_EDGE_PCT
        };
        Self {
            warmth_k,
            soft_edge_pct,
        }
    }

    /// Reads [`SolidLightSettings`] for `source_id` from `project.extra`, if configured.
    #[must_use]
    pub fn read_from_project(project: &Project, source_id: &str) -> Option<Self> {
        let table = project.extra.get(SOLID_LIGHT_EXTRA_KEY)?.as_table()?;
        let entry = table.get(source_id)?.as_table()?;
        let warmth_k = entry
            .get("warmth_k")
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
            .map_or(DEFAULT_WARMTH_K, |v| v as f32);
        let soft_edge_pct = entry
            .get("soft_edge_pct")
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
            .map_or(DEFAULT_SOFT_EDGE_PCT, |v| v as f32);
        Some(
            Self {
                warmth_k,
                soft_edge_pct,
            }
            .sanitised(),
        )
    }

    /// Writes [`SolidLightSettings`] for `source_id` into `project.extra`.
    pub fn write_to_project(project: &mut Project, source_id: &str, settings: Self) {
        let clean = settings.sanitised();
        let mut map = project
            .extra
            .get(SOLID_LIGHT_EXTRA_KEY)
            .and_then(|v| serde_json::to_value(v).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        map.insert(
            source_id.to_string(),
            serde_json::json!({
                "warmth_k": f64::from(clean.warmth_k),
                "soft_edge_pct": f64::from(clean.soft_edge_pct),
            }),
        );
        if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
            project.extra.insert(SOLID_LIGHT_EXTRA_KEY.to_string(), val);
        }
    }
}

/// Converts colour temperature `kelvin` (`1800..=6500`) into linear RGB multipliers normalised so
/// `6500` K is `[1.0, 1.0, 1.0]`.
#[must_use]
pub fn kelvin_to_rgb(kelvin: f32) -> [f32; 3] {
    let k = if kelvin.is_finite() {
        kelvin.clamp(MIN_WARMTH_K, MAX_WARMTH_K)
    } else {
        DEFAULT_WARMTH_K
    };
    let temp = k / 100.0;
    let r = if temp <= 66.0 {
        1.0
    } else {
        let x = temp - 60.0;
        (329.698_73 * x.powf(-0.133_204_76) / 255.0).clamp(0.0, 1.0)
    };
    let g = if temp <= 66.0 {
        let x = temp.max(1.0);
        ((99.470_8 * x.ln() - 161.119_57) / 255.0).clamp(0.0, 1.0)
    } else {
        let x = temp - 60.0;
        (288.122_16 * x.powf(-0.075_514_85) / 255.0).clamp(0.0, 1.0)
    };
    let b = if temp >= 65.0 {
        1.0
    } else if temp <= 19.0 {
        ((138.517_73 * (temp - 10.0).max(1.0).ln() - 305.044_8) / 255.0).clamp(0.0, 0.20)
    } else {
        let x = (temp - 10.0).max(1.0);
        ((138.517_73 * x.ln() - 305.044_8) / 255.0).clamp(0.0, 1.0)
    };
    // Normalise against 6500 K so 6500 K maps cleanly to [1.0, 1.0, 1.0].
    let ref_g = ((99.470_8 * 65.0_f32.ln() - 161.119_57) / 255.0).clamp(0.01, 1.0);
    let ref_b = ((138.517_73 * 55.0_f32.ln() - 305.044_8) / 255.0).clamp(0.01, 1.0);
    [
        r.clamp(0.0, 1.0),
        (g / ref_g).clamp(0.0, 1.0),
        (b / ref_b).clamp(0.0, 1.0),
    ]
}

/// Smooth border feather multiplier (`0.0` at and just inside the border when `soft_edge_pct > 0`,
/// rising smoothly to `1.0` inside).
#[must_use]
pub fn edge_feather(x: u32, y: u32, width: u32, height: u32, soft_edge_pct: f32) -> f32 {
    if !soft_edge_pct.is_finite() || soft_edge_pct <= 0.0 || width < 3 || height < 3 {
        return 1.0;
    }
    let short = width.min(height) as f32;
    let feather_px = (short * (soft_edge_pct.clamp(0.0, MAX_SOFT_EDGE_PCT) / 100.0)).max(1.0);
    let dx = x.min(width - 1 - x) as f32;
    let dy = y.min(height - 1 - y) as f32;
    let dist = dx.min(dy);
    let inset = if feather_px >= 3.0 { 1.0 } else { 0.0 };
    let t = ((dist - inset) / (feather_px - inset).max(1.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Renders a solid light frame with Kelvin warmth and border soft-edge feathering to `#000000`.
#[must_use]
pub fn render_soft_solid(
    color: [f32; 4],
    settings: SolidLightSettings,
    width: u32,
    height: u32,
) -> Frame {
    let clean = settings.sanitised();
    if clean.soft_edge_pct <= 0.0 && (clean.warmth_k - MAX_WARMTH_K).abs() < 1.0 {
        let c = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        return Frame::solid(width.max(1), height.max(1), c);
    }
    let warm = kelvin_to_rgb(clean.warmth_k);
    let base = [
        color[0].clamp(0.0, 1.0) * warm[0],
        color[1].clamp(0.0, 1.0) * warm[1],
        color[2].clamp(0.0, 1.0) * warm[2],
    ];
    let a = (color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    let (w, h) = (width.max(1), height.max(1));
    Frame::from_fn_scoped(w, h, |x, y| {
        let f = edge_feather(x, y, w, h, clean.soft_edge_pct);
        [
            (base[0] * f * 255.0).round() as u8,
            (base[1] * f * 255.0).round() as u8,
            (base[2] * f * 255.0).round() as u8,
            a,
        ]
    })
}

/// Frame source for solids and Light tiles, supporting Warmth, Soft edge, and Last Light delegation.
pub struct SoftSolidSource {
    source_id: String,
    color: [f32; 4],
    settings: SolidLightSettings,
    has_light: bool,
    aspect: Option<f64>,
    frame: Arc<Frame>,
    last_light: Option<LastLightSource>,
    /// What Last Light was last told of the room, for a Last Light made after it.
    room: Arc<crate::last_light_src::LastLightRoom>,
    borrow_colour: Option<BorrowColourSource>,
}

impl SoftSolidSource {
    /// Opens a `SourceKind::Solid` from a project; stays 16x16 flat until `solid_light`,
    /// `last_light_sources`, or `borrow_colour_sources` is configured in `Project::extra`.
    #[must_use]
    pub fn new(source_id: String, color: [f32; 4]) -> Self {
        let flat = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self {
            source_id,
            color,
            settings: SolidLightSettings::flat(),
            has_light: false,
            aspect: None,
            frame: Arc::new(Frame::solid(16, 16, flat)),
            last_light: None,
            room: Arc::default(),
            borrow_colour: None,
        }
    }

    /// Creates a soft-edged warm solid source directly (for Light tiles and tests).
    #[must_use]
    pub fn new_light(source_id: String, color: [f32; 4], settings: SolidLightSettings) -> Self {
        let clean = settings.sanitised();
        let frame = Arc::new(render_soft_solid(
            color,
            clean,
            LIGHT_BASE_SIZE,
            LIGHT_BASE_SIZE,
        ));
        Self {
            source_id,
            color,
            settings: clean,
            has_light: true,
            aspect: None,
            frame,
            last_light: None,
            room: Arc::default(),
            borrow_colour: None,
        }
    }

    fn rebuild(&mut self) {
        if !self.has_light {
            let flat = self
                .color
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            self.frame = Arc::new(Frame::solid(16, 16, flat));
            return;
        }
        let (w, h) = match self.aspect {
            Some(a) if a.is_finite() && a > 0.0 => crate::size_at_aspect(a, LIGHT_BASE_SIZE),
            _ => (LIGHT_BASE_SIZE, LIGHT_BASE_SIZE),
        };
        self.frame = Arc::new(render_soft_solid(self.color, self.settings, w, h));
    }
}

impl FrameSource for SoftSolidSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if let Some(ll) = &mut self.last_light {
            return ll.frame(t);
        }
        if let Some(bc) = &mut self.borrow_colour {
            return bc.frame(t);
        }
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        self.last_light.as_ref().is_some_and(FrameSource::is_live)
            || self
                .borrow_colour
                .as_ref()
                .is_some_and(FrameSource::is_live)
    }

    fn rests(&self) -> bool {
        if let Some(ll) = &self.last_light {
            return ll.rests();
        }
        self.has_light || self.borrow_colour.as_ref().is_some_and(FrameSource::rests)
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let Some(bc) = &mut self.borrow_colour {
            bc.configure(kind);
            return;
        }
        if let SourceKind::Solid { color } = kind {
            if color
                .iter()
                .zip(self.color)
                .any(|(a, b)| (a - b).abs() > 1e-5)
            {
                self.color = *color;
                self.rebuild();
            }
        }
    }

    fn configure_project(&mut self, project: &Project) {
        if is_last_light_source(project, &self.source_id) {
            self.borrow_colour = None;
            let ll = self.last_light.get_or_insert_with(LastLightSource::new);
            ll.take_room(&self.room, &self.source_id);
            ll.configure_project(project);
            let _ = ll.set_shown_aspect(self.aspect);
            return;
        }
        self.last_light = None;
        if is_borrow_colour_source(project, &self.source_id) {
            let (w, h) = match self.aspect {
                Some(a) if a.is_finite() && a > 0.0 => crate::size_at_aspect(a, LIGHT_BASE_SIZE),
                _ => (LIGHT_BASE_SIZE, LIGHT_BASE_SIZE),
            };
            let bc = self.borrow_colour.get_or_insert_with(|| {
                BorrowColourSource::new(w, h, BorrowColourSourceConfig::default())
            });
            bc.configure_project(project);
            return;
        }
        self.borrow_colour = None;
        if let Some(next) = SolidLightSettings::read_from_project(project, &self.source_id) {
            if !self.has_light || next != self.settings {
                self.has_light = true;
                self.settings = next;
                self.rebuild();
            }
        } else if self.has_light {
            self.has_light = false;
            self.settings = SolidLightSettings::flat();
            self.rebuild();
        }
    }

    fn set_hour(&mut self, hour: Option<crate::ShowHour>) {
        if let Some(ll) = &mut self.last_light {
            ll.set_hour(hour);
        }
    }

    fn set_last_light_room(&mut self, room: &Arc<crate::last_light_src::LastLightRoom>) {
        self.room = Arc::clone(room);
        if let Some(ll) = &mut self.last_light {
            ll.take_room(room, &self.source_id);
        }
    }

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        if aspect == self.aspect {
            return false;
        }
        self.aspect = aspect;
        if let Some(ll) = &mut self.last_light {
            return ll.set_shown_aspect(aspect);
        }
        if self.borrow_colour.is_some() {
            let (w, h) = match aspect {
                Some(a) if a.is_finite() && a > 0.0 => crate::size_at_aspect(a, LIGHT_BASE_SIZE),
                _ => (LIGHT_BASE_SIZE, LIGHT_BASE_SIZE),
            };
            self.borrow_colour = Some(BorrowColourSource::new(
                w,
                h,
                BorrowColourSourceConfig::default(),
            ));
            return true;
        }
        if !self.has_light {
            return false;
        }
        self.rebuild();
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::Source;

    #[test]
    fn soft_edge_white_renders_to_black_before_border() {
        let mut src = SoftSolidSource::new_light(
            "white".into(),
            [1.0, 1.0, 1.0, 1.0],
            SolidLightSettings::default(),
        );
        let frame = src.frame(0.0).unwrap();
        assert_eq!(frame.pixel(0, 0), [0, 0, 0, 255]);
        assert_eq!(frame.pixel(1, 1), [0, 0, 0, 255]);
        assert_eq!(frame.pixel(i64::from(frame.width) - 1, 10), [0, 0, 0, 255]);
        let center = frame.pixel(i64::from(frame.width / 2), i64::from(frame.height / 2));
        assert!(center[0] >= 250 && center[1] > 150 && center[2] > 90);
        // Smooth monotonic ramp from border inward.
        let near = frame.pixel(10, i64::from(frame.height / 2));
        assert!(near[0] > 0 && near[0] < center[0]);
    }

    #[test]
    fn warmth_1800k_to_6500k_shifts_monotonically_from_amber_to_neutral() {
        let candle = kelvin_to_rgb(1800.0);
        let warm = kelvin_to_rgb(3000.0);
        let day = kelvin_to_rgb(6500.0);
        assert!(candle[2] < warm[2] && warm[2] < day[2]);
        assert!(candle[1] < warm[1] && warm[1] < day[1]);
        assert!((day[0] - 1.0).abs() < 1e-4 && (day[2] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn solid_light_roundtrips_through_project_extra_and_configures_source() {
        let mut project = Project::default();
        project.sources.push(Source {
            id: "warm-white".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        SolidLightSettings::write_to_project(
            &mut project,
            "warm-white",
            SolidLightSettings {
                warmth_k: 2400.0,
                soft_edge_pct: 20.0,
            },
        );
        let mut src = SoftSolidSource::new("warm-white".into(), [1.0; 4]);
        // Legacy solid before project config stays flat.
        assert_eq!(src.frame(0.0).unwrap().pixel(0, 0), [255, 255, 255, 255]);
        src.configure_project(&project);
        let f = src.frame(0.0).unwrap();
        assert_eq!(f.pixel(0, 0), [0, 0, 0, 255]);
        let center = f.pixel(128, 128);
        assert!(center[0] > center[2]);
    }

    #[test]
    fn borrow_colour_marker_delegates_soft_solid_to_borrow_colour_source() {
        use crate::borrow_colour_src::mark_borrow_colour_source;

        let mut project = Project::default();
        project.sources.push(Source {
            id: "borrow-1".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        mark_borrow_colour_source(&mut project, "borrow-1");
        let mut src = SoftSolidSource::new("borrow-1".into(), [1.0; 4]);
        src.configure_project(&project);
        assert!(src.borrow_colour.is_some());
        assert!(src.frame(0.0).is_some());
    }
}
