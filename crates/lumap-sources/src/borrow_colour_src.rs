//! Spilled-paint dual-colour flood source for Borrow a Colour.
//!
//! Uses `RoomFields::edge_dt` (when scanned) so borrowed colour spreads outward from the
//! waiting ring like spilled paint, flows around door frames, and reaches the edges last.
//! Without a scan, it falls back cleanly to a radial flood. A second object introduces a
//! second colour meeting along a draggable `seam`, and when left alone it drifts calmly
//! between the kept colours.

use crate::{Frame, FrameSource};
use lumap_core::borrow_colour::{read_borrow_colour_state, RingPlacement};
use lumap_core::project::{Playback, Project, SourceKind};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::Arc;

/// Key under [`Project::extra`] listing source ids driven by Borrow a Colour.
pub const BORROW_COLOUR_SOURCES_EXTRA_KEY: &str = "borrow_colour_sources";

/// Maximum animation rate while spilling or drifting, in frames per second.
const FPS: f64 = 30.0;
/// Width of the soft leading flood meniscus in normalised arrival space.
const FLOOD_MENISCUS: f32 = 0.08;
/// Width of the soft feather across the dual-colour seam.
const SEAM_FEATHER: f32 = 0.14;
/// Default duration for a fresh colour spill to reach across the room.
pub const DEFAULT_FLOOD_SECS: f64 = 2.4;
/// Default idle delay before calm solo drifting between `keeps` colours begins.
pub const DEFAULT_DRIFT_AFTER_SECS: f64 = 12.0;
/// Default seconds per step when drifting smoothly between `keeps` colours.
pub const DEFAULT_DRIFT_STEP_SECS: f64 = 8.0;

/// Distance-to-nearest-edge map extracted from `RoomFields::edge_dt`.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeDistanceMap {
    /// Width of the field in pixels.
    pub width: u32,
    /// Height of the field in pixels.
    pub height: u32,
    /// Distance in pixels from the nearest scan edge (`0.0` right on an edge/door frame).
    pub edge_dt: Vec<f32>,
}

/// Configuration for [`BorrowColourSource`].
#[derive(Debug, Clone, PartialEq)]
pub struct BorrowColourSourceConfig {
    /// Normalised `[x, y]` origin of the spilled paint in `0.0..=1.0`.
    pub ring_center: [f32; 2],
    /// Primary borrowed colour (RGBA `0.0..=1.0`).
    pub primary: [f32; 4],
    /// Optional second object's colour meeting `primary` along `seam`.
    pub secondary: Option<[f32; 4]>,
    /// Draggable boundary between `primary` and `secondary` (`0.0..=1.0`, default `0.5`).
    pub seam: f32,
    /// Kept colours (`1..=5`) used to drift calmly when alone.
    pub keeps: Vec<[f32; 4]>,
    /// Seconds for the flood to cross the room.
    pub flood_duration_secs: f64,
    /// Seconds alone before drifting through `keeps`.
    pub idle_drift_after_secs: f64,
    /// Seconds per colour leg while drifting through `keeps`.
    pub drift_step_secs: f64,
}

impl Default for BorrowColourSourceConfig {
    fn default() -> Self {
        Self {
            ring_center: [0.86, 0.50],
            primary: [0.95, 0.88, 0.12, 1.0],
            secondary: None,
            seam: 0.5,
            keeps: Vec::new(),
            flood_duration_secs: DEFAULT_FLOOD_SECS,
            idle_drift_after_secs: DEFAULT_DRIFT_AFTER_SECS,
            drift_step_secs: DEFAULT_DRIFT_STEP_SECS,
        }
    }
}

/// Live procedural frame source rendering the spilled-paint flood and calm solo drift.
pub struct BorrowColourSource {
    width: u32,
    height: u32,
    config: BorrowColourSourceConfig,
    edge_map: Option<EdgeDistanceMap>,
    /// Normalised `0.0..=1.0` arrival time per pixel from `ring_center`.
    arrival: Vec<f32>,
    /// Normalised `0.0..=1.0` coordinate along the dual-colour meeting axis.
    seam_coord: Vec<f32>,
    flood_start_t: Option<f64>,
    last_render_t: Option<f64>,
    settled: bool,
    frame: Arc<Frame>,
}

impl BorrowColourSource {
    /// Creates a new spilled-paint source at `(width, height)`.
    #[must_use]
    pub fn new(width: u32, height: u32, config: BorrowColourSourceConfig) -> Self {
        let w = width.max(2);
        let h = height.max(2);
        let mut src = Self {
            width: w,
            height: h,
            config: sanitize_config(config),
            edge_map: None,
            arrival: Vec::new(),
            seam_coord: Vec::new(),
            flood_start_t: None,
            last_render_t: None,
            settled: false,
            frame: Arc::new(Frame::solid(w, h, [0, 0, 0, 0])),
        };
        src.rebuild_fields();
        src
    }

    /// Attaches or clears the scan's `RoomFields::edge_dt` map and recomputes flood routing.
    pub fn set_edge_dt(&mut self, map: Option<EdgeDistanceMap>) {
        self.edge_map = map.filter(|m| {
            m.width > 0
                && m.height > 0
                && m.edge_dt.len() >= (m.width as usize) * (m.height as usize)
        });
        self.rebuild_fields();
        self.last_render_t = None;
        self.settled = false;
    }

    /// Draws at another size, keeping the colours, the edge map and where the spill has got to.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(2), height.max(2));
        if (w, h) == (self.width, self.height) {
            return;
        }
        (self.width, self.height) = (w, h);
        self.rebuild_fields();
        // Due at once, without forgetting what time it is: a colour borrowed next still spills.
        self.last_render_t = self.last_render_t.map(|t| t - 1.0 / FPS);
        self.settled = false;
    }

    /// Updates borrowed colours/settings at clock time `t` and restarts the spill if colours changed.
    pub fn set_config(&mut self, config: BorrowColourSourceConfig, t: f64) {
        let clean = sanitize_config(config);
        let ring_moved = (clean.ring_center[0] - self.config.ring_center[0]).abs() > 1e-4
            || (clean.ring_center[1] - self.config.ring_center[1]).abs() > 1e-4;
        let color_changed = rgba_changed(clean.primary, self.config.primary)
            || opt_rgba_changed(clean.secondary, self.config.secondary);
        self.config = clean;
        if ring_moved {
            self.rebuild_fields();
        }
        if color_changed {
            self.flood_start_t = Some(t);
        }
        self.last_render_t = None;
        self.settled = false;
    }

    /// Moves the dual-colour meeting seam (`0.0..=1.0`) immediately without restarting the spill.
    pub fn set_seam(&mut self, seam: f32) {
        self.config.seam = if seam.is_finite() {
            seam.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.last_render_t = None;
        self.settled = false;
    }

    /// Updates [`BorrowColourSourceConfig`] from [`Project::extra`] (`borrow_colour` state).
    pub fn configure_project(&mut self, project: &Project) {
        let cfg = config_from_project(project);
        let t = self.last_render_t.unwrap_or(0.0);
        let seam_only = !rgba_changed(cfg.primary, self.config.primary)
            && !opt_rgba_changed(cfg.secondary, self.config.secondary)
            && (cfg.ring_center[0] - self.config.ring_center[0]).abs() <= 1e-4
            && (cfg.ring_center[1] - self.config.ring_center[1]).abs() <= 1e-4
            && cfg.keeps == self.config.keeps;
        if seam_only {
            if (cfg.seam - self.config.seam).abs() > 1e-5 {
                self.set_seam(cfg.seam);
            }
        } else {
            self.set_config(cfg, t);
        }
    }

    /// Reads the precomputed normalised arrival time (`0.0..=1.0`) at normalised `(u, v)`.
    #[must_use]
    pub fn arrival_at(&self, u: f32, v: f32) -> f32 {
        let x = ((u.clamp(0.0, 1.0)) * (self.width - 1) as f32).round() as usize;
        let y = ((v.clamp(0.0, 1.0)) * (self.height - 1) as f32).round() as usize;
        self.arrival
            .get(y * (self.width as usize) + x)
            .copied()
            .unwrap_or(1.0)
    }

    fn rebuild_fields(&mut self) {
        let w = self.width as usize;
        let h = self.height as usize;
        let n = w * h;
        self.arrival = match &self.edge_map {
            Some(map) => geodesic_arrival(self.width, self.height, self.config.ring_center, map),
            None => radial_arrival(self.width, self.height, self.config.ring_center),
        };
        self.seam_coord = Vec::with_capacity(n);
        let cx = self.config.ring_center[0];
        let cy = self.config.ring_center[1];
        let dir_x = 0.5 - cx;
        let dir_y = 0.5 - cy;
        let dir_len = dir_x.hypot(dir_y).max(0.1);
        let nx = dir_x / dir_len;
        let ny = dir_y / dir_len;
        for y in 0..h {
            for x in 0..w {
                let u = (x as f32 + 0.5) / self.width as f32;
                let v = (y as f32 + 0.5) / self.height as f32;
                let proj = ((u - cx) * nx + (v - cy) * ny) * 0.5 + 0.5;
                let arr = self.arrival[y * w + x];
                // Blend planar progress with edge-routed arrival so the seam bends gently around frames.
                let coord = (0.65 * proj + 0.35 * arr).clamp(0.0, 1.0);
                self.seam_coord.push(coord);
            }
        }
    }

    fn active_colours(&self, elapsed: f64) -> ([f32; 4], Option<[f32; 4]>) {
        if self.config.keeps.len() >= 2 && elapsed > self.config.idle_drift_after_secs {
            let drift_t = (elapsed - self.config.idle_drift_after_secs)
                / self.config.drift_step_secs.max(0.5);
            let len = self.config.keeps.len();
            let idx_a = (drift_t.floor() as usize) % len;
            let idx_b = (idx_a + 1) % len;
            let frac = smoothstep01(drift_t.fract() as f32);
            let primary = lerp_rgba(self.config.keeps[idx_a], self.config.keeps[idx_b], frac);
            let secondary = self.config.secondary.map(|_| {
                let s_a = (idx_a + 1) % len;
                let s_b = (s_a + 1) % len;
                lerp_rgba(self.config.keeps[s_a], self.config.keeps[s_b], frac)
            });
            return (primary, secondary);
        }
        (self.config.primary, self.config.secondary)
    }

    fn draw(&mut self, t: f64) {
        let start = *self.flood_start_t.get_or_insert(t);
        let elapsed = (t - start).max(0.0);
        let progress = smoothstep01((elapsed / self.config.flood_duration_secs.max(0.05)) as f32);
        let (primary, secondary) = self.active_colours(elapsed);
        let seam = self.config.seam;
        let frame = Arc::make_mut(&mut self.frame);
        let count = (self.width as usize) * (self.height as usize);
        for i in 0..count {
            let arr = self.arrival[i];
            let cover = flood_cover(arr, progress);
            let base = if let Some(sec) = secondary {
                let mix = seam_mix(self.seam_coord[i], seam);
                lerp_rgba(primary, sec, mix)
            } else {
                primary
            };
            let px = &mut frame.rgba[i * 4..i * 4 + 4];
            px[0] = (base[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            px[1] = (base[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            px[2] = (base[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            px[3] = ((base[3].clamp(0.0, 1.0) * cover) * 255.0).round() as u8;
        }
        self.settled = progress >= 1.0 && self.config.keeps.len() < 2;
    }
}

impl FrameSource for BorrowColourSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let due = match self.last_render_t {
            None => true,
            Some(last) => !self.settled && (t - last).abs() >= 1.0 / FPS,
        };
        if due {
            self.draw(t);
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

    fn set_playback(&mut self, _playback: &Playback) {}

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Solid { color } = kind {
            let mut next = self.config.clone();
            next.primary = *color;
            let now = self.last_render_t.unwrap_or(0.0);
            self.set_config(next, now);
        }
    }
}

fn sanitize_config(mut cfg: BorrowColourSourceConfig) -> BorrowColourSourceConfig {
    cfg.ring_center = [
        if cfg.ring_center[0].is_finite() {
            cfg.ring_center[0].clamp(0.0, 1.0)
        } else {
            0.86
        },
        if cfg.ring_center[1].is_finite() {
            cfg.ring_center[1].clamp(0.0, 1.0)
        } else {
            0.50
        },
    ];
    cfg.seam = if cfg.seam.is_finite() {
        cfg.seam.clamp(0.0, 1.0)
    } else {
        0.5
    };
    cfg.keeps.truncate(5);
    if !cfg.flood_duration_secs.is_finite() || cfg.flood_duration_secs <= 0.0 {
        cfg.flood_duration_secs = DEFAULT_FLOOD_SECS;
    }
    if !cfg.idle_drift_after_secs.is_finite() || cfg.idle_drift_after_secs < 0.0 {
        cfg.idle_drift_after_secs = DEFAULT_DRIFT_AFTER_SECS;
    }
    if !cfg.drift_step_secs.is_finite() || cfg.drift_step_secs <= 0.1 {
        cfg.drift_step_secs = DEFAULT_DRIFT_STEP_SECS;
    }
    cfg
}

fn radial_arrival(w: u32, h: u32, center: [f32; 2]) -> Vec<f32> {
    let cx = center[0] * w as f32;
    let cy = center[1] * h as f32;
    let max_d = [
        cx.hypot(cy),
        (w as f32 - cx).hypot(cy),
        cx.hypot(h as f32 - cy),
        (w as f32 - cx).hypot(h as f32 - cy),
    ]
    .into_iter()
    .fold(1.0_f32, f32::max);
    let mut out = Vec::with_capacity((w as usize) * (h as usize));
    for y in 0..h {
        for x in 0..w {
            let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            out.push((d / max_d).clamp(0.0, 1.0));
        }
    }
    out
}

#[derive(Copy, Clone)]
struct HeapNode {
    cost: f32,
    idx: usize,
}

impl PartialEq for HeapNode {
    fn eq(&self, other: &Self) -> bool {
        self.cost.to_bits() == other.cost.to_bits() && self.idx == other.idx
    }
}

impl Eq for HeapNode {}

impl Ord for HeapNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| self.idx.cmp(&other.idx))
    }
}

impl PartialOrd for HeapNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn sample_edge_dt(map: &EdgeDistanceMap, x: u32, y: u32, w: u32, h: u32) -> f32 {
    let sx = (((x as f32 + 0.5) / w as f32) * map.width as f32)
        .floor()
        .clamp(0.0, (map.width - 1) as f32) as usize;
    let sy = (((y as f32 + 0.5) / h as f32) * map.height as f32)
        .floor()
        .clamp(0.0, (map.height - 1) as f32) as usize;
    map.edge_dt
        .get(sy * (map.width as usize) + sx)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(10.0)
        .max(0.0)
}

/// Returns `true` when `source_id` is registered as a Borrow a Colour source in `project.extra`.
#[must_use]
pub fn is_borrow_colour_source(project: &Project, source_id: &str) -> bool {
    project
        .extra
        .get(BORROW_COLOUR_SOURCES_EXTRA_KEY)
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(source_id)))
}

/// Registers `source_id` as a Borrow a Colour procedural flood source in `project.extra`.
pub fn mark_borrow_colour_source(project: &mut Project, source_id: &str) {
    let mut ids: Vec<String> = project
        .extra
        .get(BORROW_COLOUR_SOURCES_EXTRA_KEY)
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
            .insert(BORROW_COLOUR_SOURCES_EXTRA_KEY.to_string(), val);
    }
}

fn config_from_project(project: &Project) -> BorrowColourSourceConfig {
    let st = read_borrow_colour_state(project);
    let ring_center = match &st.ring {
        RingPlacement::Left => [0.14, 0.50],
        RingPlacement::Right => [0.86, 0.50],
        RingPlacement::Surface(id) => project.surface(id).map_or([0.50, 0.50], |_| [0.50, 0.50]),
    };
    let boost = (st.boost_pct / 100.0).clamp(0.0, 1.0) * 0.20;
    let boost_rgba = |c: [f32; 4]| -> [f32; 4] {
        [
            (c[0] + boost * (1.0 - c[0])).clamp(0.0, 1.0),
            (c[1] + boost * (1.0 - c[1])).clamp(0.0, 1.0),
            (c[2] + boost * (1.0 - c[2])).clamp(0.0, 1.0),
            c[3],
        ]
    };
    let primary = boost_rgba(st.primary_rgba().unwrap_or([0.95, 0.88, 0.12, 1.0]));
    let secondary = st.secondary_rgba().map(boost_rgba);
    let keeps = st
        .history
        .iter()
        .map(|s| boost_rgba([s.rgb[0], s.rgb[1], s.rgb[2], 1.0]))
        .collect();
    BorrowColourSourceConfig {
        ring_center,
        primary,
        secondary,
        seam: st.seam,
        keeps,
        ..BorrowColourSourceConfig::default()
    }
}

fn rgba_changed(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-5)
}

fn opt_rgba_changed(a: Option<[f32; 4]>, b: Option<[f32; 4]>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => rgba_changed(x, y),
        (None, None) => false,
        _ => true,
    }
}

const BORROW_DIRS: [(i32, i32, f32); 8] = [
    (-1, 0, 1.0),
    (1, 0, 1.0),
    (0, -1, 1.0),
    (0, 1, 1.0),
    (-1, -1, std::f32::consts::SQRT_2),
    (1, -1, std::f32::consts::SQRT_2),
    (-1, 1, std::f32::consts::SQRT_2),
    (1, 1, std::f32::consts::SQRT_2),
];

fn geodesic_arrival(w: u32, h: u32, center: [f32; 2], map: &EdgeDistanceMap) -> Vec<f32> {
    let wi = w as usize;
    let hi = h as usize;
    let n = wi * hi;
    let mut dist = vec![f32::INFINITY; n];
    let mut resistance = Vec::with_capacity(n);
    for y in 0..h {
        for x in 0..w {
            let dt = sample_edge_dt(map, x, y, w, h);
            // Door frames / edges (`dt` near 0) resist the paint so it flows around them first
            // and creeps onto the frames last.
            let res = if dt < 3.0 {
                1.0 + 18.0 / (dt + 0.25)
            } else {
                1.0
            };
            resistance.push(res);
        }
    }
    let sx = (center[0] * (w - 1) as f32)
        .round()
        .clamp(0.0, (w - 1) as f32) as usize;
    let sy = (center[1] * (h - 1) as f32)
        .round()
        .clamp(0.0, (h - 1) as f32) as usize;
    let seed = sy * wi + sx;
    dist[seed] = 0.0;
    let mut heap = BinaryHeap::new();
    heap.push(HeapNode {
        cost: 0.0,
        idx: seed,
    });
    while let Some(HeapNode { cost, idx }) = heap.pop() {
        if cost > dist[idx] {
            continue;
        }
        let x = (idx % wi) as i32;
        let y = (idx / wi) as i32;
        for &(dx, dy, step) in &BORROW_DIRS {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let nidx = (ny as usize) * wi + (nx as usize);
            let next_cost = cost + step * 0.5 * (resistance[idx] + resistance[nidx]);
            if next_cost < dist[nidx] {
                dist[nidx] = next_cost;
                heap.push(HeapNode {
                    cost: next_cost,
                    idx: nidx,
                });
            }
        }
    }
    // Scale against open-wall peak (95th percentile) so edge-pixel barriers finish cleanly at 1.0
    // without squeezing the whole room flood into the first 10%.
    let mut finite: Vec<f32> = dist.iter().copied().filter(|d| d.is_finite()).collect();
    finite.sort_by(f32::total_cmp);
    let norm = finite
        .get((finite.len() * 98 / 100).min(finite.len().saturating_sub(1)))
        .copied()
        .unwrap_or(1.0)
        .max(1.0);
    dist.into_iter()
        .map(|d| (d / norm).clamp(0.0, 1.0))
        .collect()
}

fn flood_cover(arrival: f32, progress: f32) -> f32 {
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let head = progress * (1.0 + FLOOD_MENISCUS);
    smoothstep01((head - arrival) / FLOOD_MENISCUS)
}

fn seam_mix(coord: f32, seam: f32) -> f32 {
    if seam <= 0.001 {
        return 1.0;
    }
    if seam >= 0.999 {
        return 0.0;
    }
    smoothstep01((coord - (seam - SEAM_FEATHER * 0.5)) / SEAM_FEATHER)
}

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_rgba(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn radial_fallback_floods_outward_from_ring_without_scan() {
        let mut src = BorrowColourSource::new(
            64,
            36,
            BorrowColourSourceConfig {
                ring_center: [0.85, 0.5],
                primary: [1.0, 0.85, 0.1, 1.0],
                flood_duration_secs: 2.0,
                ..BorrowColourSourceConfig::default()
            },
        );
        assert!(src.is_live() && src.rests());
        let _ = src.frame(0.0).unwrap();
        let early = src.frame(0.5).unwrap();
        let near_ring = early.pixel(54, 18);
        let far_left = early.pixel(4, 18);
        assert!(
            near_ring[3] > far_left[3],
            "near={near_ring:?} far={far_left:?}"
        );

        let done = src.frame(2.5).unwrap();
        assert_eq!(done.pixel(4, 18)[3], 255);
    }

    #[test]
    fn edge_dt_flows_around_door_frame_and_reaches_frame_last() {
        let (w, h) = (64_u32, 36_u32);
        let mut edge_dt = vec![8.0_f32; (w * h) as usize];
        // Vertical door frame column at x = 36, leaving open wall above y < 8 and below y > 28.
        for y in 8..=28 {
            for x in 0..w {
                let dx = (x as f32 - 36.0).abs();
                let idx = (y * w + x) as usize;
                edge_dt[idx] = edge_dt[idx].min(dx);
            }
        }
        let mut src = BorrowColourSource::new(
            w,
            h,
            BorrowColourSourceConfig {
                ring_center: [0.85, 0.5],
                ..BorrowColourSourceConfig::default()
            },
        );
        src.set_edge_dt(Some(EdgeDistanceMap {
            width: w,
            height: h,
            edge_dt,
        }));
        let open_path_around = src.arrival_at(36.0 / 64.0, 4.0 / 36.0);
        let on_door_frame = src.arrival_at(36.0 / 64.0, 18.0 / 36.0);
        assert!(
            open_path_around < on_door_frame,
            "paint must flow around door frame ({open_path_around}) before reaching frame ({on_door_frame})"
        );
    }

    #[test]
    fn dual_colour_seam_drags_between_primary_and_secondary() {
        let mut src = BorrowColourSource::new(
            64,
            36,
            BorrowColourSourceConfig {
                ring_center: [0.9, 0.5],
                primary: [1.0, 0.9, 0.0, 1.0],
                secondary: Some([0.1, 0.4, 0.95, 1.0]),
                seam: 0.5,
                flood_duration_secs: 0.5,
                ..BorrowColourSourceConfig::default()
            },
        );
        let _ = src.frame(0.0).unwrap();
        let mid = src.frame(1.0).unwrap();
        assert_eq!(mid.pixel(60, 18)[3], 255);
        // Right side near ring is primary (yellow), left side is secondary (blue).
        assert!(mid.pixel(60, 18)[0] > 200 && mid.pixel(60, 18)[2] < 40);
        assert!(mid.pixel(4, 18)[2] > 200 && mid.pixel(4, 18)[0] < 40);

        // Dragging seam to 0.05 fills almost the whole wall with secondary colour.
        src.set_seam(0.05);
        let shifted = src.frame(1.1).unwrap();
        assert!(shifted.pixel(32, 18)[2] > 200);

        // Dragging seam to 0.95 fills almost the whole wall with primary colour.
        src.set_seam(0.95);
        let shifted2 = src.frame(1.2).unwrap();
        assert!(shifted2.pixel(32, 18)[0] > 200);
    }

    #[test]
    fn drifts_calmly_between_keeps_colours_when_alone() {
        let mut src = BorrowColourSource::new(
            32,
            18,
            BorrowColourSourceConfig {
                primary: [1.0, 0.0, 0.0, 1.0],
                keeps: vec![[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]],
                flood_duration_secs: 0.5,
                idle_drift_after_secs: 5.0,
                drift_step_secs: 4.0,
                ..BorrowColourSourceConfig::default()
            },
        );
        let _ = src.frame(0.0).unwrap();
        let initial = src.frame(1.0).unwrap().pixel(16, 9);
        assert!(initial[0] > 230 && initial[2] < 20 && initial[3] == 255);
        let drifted = src.frame(9.0).unwrap().pixel(16, 9);
        assert!(drifted[2] > 230 && drifted[0] < 20, "drifted={drifted:?}");
    }
}
