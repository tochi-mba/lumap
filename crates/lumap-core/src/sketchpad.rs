//! Live Phone Wall Sketchpad & ephemeral Laser Ink model.
//!
//! Strokes live purely in clamped surface-local UV coordinates `[0.0..=1.0] x [0.0..=1.0]`
//! so they project perspective-true onto angled or curved walls regardless of projector
//! resolution. Persistent `KeepSketch` and `Eraser` layers store cleanly in
//! [`Project::extra`] without bumping `SCHEMA_VERSION`, while `LaserInk` stays ephemeral and
//! fades smoothly to zero over `4.0 s`.

use crate::arcade::player_rgb;
use crate::geom::Vec2;
use crate::project::{Output, Project, Surface};
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Duration (seconds) over which an ephemeral Laser Ink stroke fades to zero.
pub const LASER_INK_TTL_SECS: f64 = 4.0;
/// Maximum decimated UV vertices retained per stroke so rapid scribbling never stalls 60 fps.
pub const MAX_POINTS_PER_STROKE: usize = 128;
/// Maximum persistent `KeepSketch` / `Eraser` strokes retained per wall surface.
pub const MAX_STROKES_PER_WALL: usize = 64;
/// Longest stroke id or phone `client_id` kept, in characters. A page's ids are a counter or a
/// UUID (36 characters); a phone that sends a longer one has it cut here, so a kept stroke
/// cannot carry a megabyte of id into the project file.
pub const MAX_STROKE_ID_CHARS: usize = 64;
/// Key under [`Project::extra`] where persistent wall sketches and guest permissions live.
pub const SKETCHPAD_EXTRA_KEY: &str = "sketchpad";
/// Default Ramer-Douglas-Peucker simplification tolerance in normalised UV units.
pub const DEFAULT_DECIMATE_EPSILON: f64 = 0.0025;

/// High-contrast projector palette offered on the Phone Remote sketchpad.
pub const PROJECTOR_PALETTE: [[u8; 3]; 6] = [
    [215, 255, 63],  // Signal lime
    [56, 189, 248],  // Cyan
    [255, 188, 110], // Warm amber
    [255, 119, 77],  // Coral
    [217, 70, 239],  // Violet
    [242, 245, 238], // Pure ice
];

/// Sketch brush mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SketchBrush {
    /// Ephemeral high-contrast laser pointer ink fading over ~4 seconds.
    #[default]
    LaserInk,
    /// Persistent undoable wall sketch stroke stored via `Project::extra`.
    KeepSketch,
    /// Persistent undoable eraser stroke clearing earlier `KeepSketch` ink on that wall.
    Eraser,
}

impl SketchBrush {
    /// Plain-English label for Phone Remote controls.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LaserInk => "Laser Ink",
            Self::KeepSketch => "Keep Sketch",
            Self::Eraser => "Eraser",
        }
    }

    /// True when strokes with this brush persist on the wall and enter undo history.
    #[must_use]
    pub const fn is_persistent(self) -> bool {
        matches!(self, Self::KeepSketch | Self::Eraser)
    }

    /// Parses a wire/UI brush slug.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "laser_ink" | "laser" => Some(Self::LaserInk),
            "keep_sketch" | "keep" | "sketch" => Some(Self::KeepSketch),
            "eraser" | "erase" => Some(Self::Eraser),
            _ => None,
        }
    }
}

/// Stroke thickness preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SketchThickness {
    /// Crisp fine pen (`0.0045` UV radius).
    Fine,
    /// Balanced medium nib (`0.009` UV radius).
    #[default]
    Medium,
    /// Bold wall marker (`0.018` UV radius).
    Marker,
}

impl SketchThickness {
    /// Plain-English label for Phone Remote controls.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fine => "Fine",
            Self::Medium => "Medium",
            Self::Marker => "Marker",
        }
    }

    /// Brush half-width expressed relative to the shorter surface UV dimension.
    #[must_use]
    pub const fn radius_uv(self) -> f64 {
        match self {
            Self::Fine => 0.0045,
            Self::Medium => 0.009,
            Self::Marker => 0.018,
        }
    }

    /// Parses a wire/UI thickness slug.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fine" => Some(Self::Fine),
            "medium" => Some(Self::Medium),
            "marker" => Some(Self::Marker),
            _ => None,
        }
    }
}

/// Calibrated physical wall dimensions `(width, height)` in consistent units (e.g. metres
/// or camera-baseline units from a `Room3d` stereo scan).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhysicalSize {
    /// Physical surface width.
    pub width: f64,
    /// Physical surface height.
    pub height: f64,
}

impl PhysicalSize {
    /// Returns the physical width-over-height ratio when both dimensions are positive and finite.
    #[must_use]
    pub fn aspect(self) -> Option<f64> {
        if self.width.is_finite()
            && self.height.is_finite()
            && self.width > 1e-6
            && self.height > 1e-6
        {
            Some((self.width / self.height).clamp(0.1, 10.0))
        } else {
            None
        }
    }
}

/// A single surface-local stroke in clamped UV coordinates `[0.0..=1.0]^2`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchStroke {
    /// Unique stroke identifier.
    pub id: String,
    /// Target mapped surface identifier.
    pub surface_id: String,
    /// Brush mode (`LaserInk`, `KeepSketch`, or `Eraser`).
    #[serde(default)]
    pub brush: SketchBrush,
    /// Line thickness preset.
    #[serde(default)]
    pub thickness: SketchThickness,
    /// sRGB colour `[r, g, b]` used for `LaserInk` and `KeepSketch`.
    #[serde(default = "default_stroke_color")]
    pub color: [u8; 3],
    /// Decimated polyline vertices in clamped `[0.0..=1.0] x [0.0..=1.0]` surface UV space.
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
    /// Originating Phone Remote `client_id`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub client_id: String,
    /// Session timestamp (seconds) when the stroke was emitted (`LaserInk` fade reference).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub created_at_s: f64,
}

/// `raw` trimmed and cut to [`MAX_STROKE_ID_CHARS`] characters.
#[must_use]
pub fn short_id(raw: &str) -> String {
    raw.trim().chars().take(MAX_STROKE_ID_CHARS).collect()
}

fn default_stroke_color() -> [u8; 3] {
    PROJECTOR_PALETTE[0]
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_f64(v: &f64) -> bool {
    v.abs() < 1e-12
}

impl SketchStroke {
    /// Creates a clamped, decimated [`SketchStroke`].
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        surface_id: impl Into<String>,
        brush: SketchBrush,
        thickness: SketchThickness,
        color: [u8; 3],
        points: Vec<[f64; 2]>,
        client_id: impl Into<String>,
        created_at_s: f64,
    ) -> Self {
        Self {
            id: id.into(),
            surface_id: surface_id.into(),
            brush,
            thickness,
            color,
            points,
            client_id: client_id.into(),
            created_at_s: if created_at_s.is_finite() {
                created_at_s.max(0.0)
            } else {
                0.0
            },
        }
        .sanitised()
    }

    /// Returns a copy with all vertices clamped to `[0.0..=1.0]^2` and decimated to
    /// [`MAX_POINTS_PER_STROKE`].
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let points = decimate_stroke_points(
            &self.points,
            DEFAULT_DECIMATE_EPSILON,
            MAX_POINTS_PER_STROKE,
        );
        Self {
            id: short_id(&self.id),
            surface_id: self.surface_id.trim().to_string(),
            brush: self.brush,
            thickness: self.thickness,
            color: self.color,
            points,
            client_id: short_id(&self.client_id),
            created_at_s: if self.created_at_s.is_finite() {
                self.created_at_s.max(0.0)
            } else {
                0.0
            },
        }
    }

    /// Returns stroke vertices as [`Vec2`] values in `[0.0..=1.0]^2`.
    #[must_use]
    pub fn points_vec2(&self) -> Vec<Vec2> {
        self.points
            .iter()
            .map(|p| {
                let c = clamp_uv(*p);
                Vec2::new(c[0], c[1])
            })
            .collect()
    }

    /// Opacity multiplier (`0.0..=1.0`) at session timestamp `now_s`.
    ///
    /// Persistent brushes always return `1.0`. `LaserInk` holds crisp visibility initially,
    /// then fades smoothly to exact `0.0` at [`LASER_INK_TTL_SECS`] (`4.0 s`).
    #[must_use]
    pub fn laser_opacity(&self, now_s: f64) -> f64 {
        if self.brush != SketchBrush::LaserInk {
            return 1.0;
        }
        if !now_s.is_finite() || !self.created_at_s.is_finite() {
            return 0.0;
        }
        let age = (now_s - self.created_at_s).max(0.0);
        if age >= LASER_INK_TTL_SECS {
            return 0.0;
        }
        let hold = LASER_INK_TTL_SECS * 0.25;
        if age <= hold {
            return 1.0;
        }
        let t = ((age - hold) / (LASER_INK_TTL_SECS - hold)).clamp(0.0, 1.0);
        // Smoothstep fade down to exact zero.
        let fade = t * t * (3.0 - 2.0 * t);
        (1.0 - fade).clamp(0.0, 1.0)
    }

    /// True once an ephemeral `LaserInk` stroke has faded completely to zero.
    #[must_use]
    pub fn is_expired(&self, now_s: f64) -> bool {
        self.brush == SketchBrush::LaserInk && self.laser_opacity(now_s) <= 1e-6
    }
}

/// Persistent wall sketch state and guest permission settings stored in [`Project::extra`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SketchConfig {
    /// Host toggle permitting `Guest` phone links to sketch on allowed walls.
    pub allow_guest_sketch: bool,
    /// Optional whitelist of `surface_id`s guests may draw on (empty = all walls when allowed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_surfaces: Vec<String>,
    /// Persistent `KeepSketch` and `Eraser` strokes across walls.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<SketchStroke>,
}

impl SketchConfig {
    /// True when guest sketching is off, no whitelist is set, and no persistent strokes exist.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.allow_guest_sketch && self.allowed_surfaces.is_empty() && self.strokes.is_empty()
    }

    /// Returns a clean copy dropping any ephemeral `LaserInk` strokes, empty strokes, and
    /// enforcing [`MAX_STROKES_PER_WALL`] per wall surface.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let mut allowed_surfaces: Vec<String> = self
            .allowed_surfaces
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        allowed_surfaces.sort();
        allowed_surfaces.dedup();

        let mut per_wall: HashMap<String, Vec<SketchStroke>> = HashMap::new();
        let mut wall_order: Vec<String> = Vec::new();
        for raw in &self.strokes {
            if !raw.brush.is_persistent() {
                continue;
            }
            let clean = raw.sanitised();
            if clean.surface_id.is_empty() || clean.points.is_empty() {
                continue;
            }
            let bucket = per_wall.entry(clean.surface_id.clone()).or_insert_with(|| {
                wall_order.push(clean.surface_id.clone());
                Vec::new()
            });
            bucket.push(clean);
        }

        let mut strokes = Vec::new();
        for wall in wall_order {
            if let Some(mut bucket) = per_wall.remove(&wall) {
                if bucket.len() > MAX_STROKES_PER_WALL {
                    let drop_n = bucket.len() - MAX_STROKES_PER_WALL;
                    bucket.drain(..drop_n);
                }
                strokes.extend(bucket);
            }
        }

        Self {
            allow_guest_sketch: self.allow_guest_sketch,
            allowed_surfaces,
            strokes,
        }
    }

    /// Persistent strokes belonging to `surface_id`, in draw order.
    #[must_use]
    pub fn wall_strokes(&self, surface_id: &str) -> Vec<&SketchStroke> {
        self.strokes
            .iter()
            .filter(|s| s.surface_id == surface_id)
            .collect()
    }

    /// Appends a persistent stroke, ignoring `LaserInk` and capping that wall at
    /// [`MAX_STROKES_PER_WALL`]. Returns `true` if stored.
    pub fn push_stroke(&mut self, stroke: &SketchStroke) -> bool {
        if !stroke.brush.is_persistent() {
            return false;
        }
        let clean = stroke.sanitised();
        if clean.surface_id.is_empty() || clean.points.is_empty() {
            return false;
        }
        let wall_id = clean.surface_id.clone();
        self.strokes.push(clean);
        let wall_count = self
            .strokes
            .iter()
            .filter(|s| s.surface_id == wall_id)
            .count();
        if wall_count > MAX_STROKES_PER_WALL {
            let mut to_drop = wall_count - MAX_STROKES_PER_WALL;
            self.strokes.retain(|s| {
                if s.surface_id == wall_id && to_drop > 0 {
                    to_drop -= 1;
                    false
                } else {
                    true
                }
            });
        }
        true
    }

    /// Removes and returns the newest persistent stroke on `surface_id`.
    pub fn undo_wall_stroke(&mut self, surface_id: &str) -> Option<SketchStroke> {
        let idx = self
            .strokes
            .iter()
            .rposition(|s| s.surface_id == surface_id)?;
        Some(self.strokes.remove(idx))
    }

    /// Removes all persistent strokes on `surface_id`, returning how many were removed.
    pub fn clear_wall(&mut self, surface_id: &str) -> usize {
        let before = self.strokes.len();
        self.strokes.retain(|s| s.surface_id != surface_id);
        before - self.strokes.len()
    }

    /// True when a `Guest` remote is permitted to sketch on `surface_id`.
    #[must_use]
    pub fn guest_may_sketch(&self, surface_id: &str) -> bool {
        self.allow_guest_sketch
            && (self.allowed_surfaces.is_empty()
                || self.allowed_surfaces.iter().any(|id| id == surface_id))
    }
}

/// Clamps a UV point into `[0.0..=1.0] x [0.0..=1.0]`, replacing non-finite values with `0.5`.
#[must_use]
pub fn clamp_uv(pt: [f64; 2]) -> [f64; 2] {
    let u = if pt[0].is_finite() {
        pt[0].clamp(0.0, 1.0)
    } else {
        0.5
    };
    let v = if pt[1].is_finite() {
        pt[1].clamp(0.0, 1.0)
    } else {
        0.5
    };
    [u, v]
}

/// Computes the physical surface aspect ratio (`width / height`), clamped to `[0.1, 10.0]`.
///
/// Uses calibrated `Room3d` [`PhysicalSize`] when provided; otherwise computes the average
/// horizontal-to-vertical edge-length ratio of `surface.warp` scaled by `output` aspect
/// (defaulting to `16:9` if `output` is `None`).
#[must_use]
pub fn aspect_for_surface(
    surface: &Surface,
    output: Option<&Output>,
    physical: Option<PhysicalSize>,
) -> f64 {
    if let Some(aspect) = physical.and_then(PhysicalSize::aspect) {
        return aspect;
    }
    let out_aspect = output
        .filter(|o| o.width > 0 && o.height > 0)
        .map_or(16.0 / 9.0, |o| f64::from(o.width) / f64::from(o.height));
    let scale = |p: Vec2| Vec2::new(p.x * out_aspect, p.y);
    match &surface.warp {
        WarpKind::Quad(q) => {
            let [tl, tr, br, bl] = q.corners.map(scale);
            let w_avg = 0.5 * (tl.distance(tr) + bl.distance(br));
            let h_avg = 0.5 * (tl.distance(bl) + tr.distance(br));
            (w_avg / h_avg.max(1e-6)).clamp(0.1, 10.0)
        }
        WarpKind::Bezier(b) => {
            let steps = 8usize;
            let arc = |eval: &dyn Fn(f64) -> Vec2| -> f64 {
                let mut total = 0.0;
                let mut prev = scale(eval(0.0));
                for i in 1..=steps {
                    let t = i as f64 / steps as f64;
                    let cur = scale(eval(t));
                    total += prev.distance(cur);
                    prev = cur;
                }
                total
            };
            let w_avg = 0.5 * (arc(&|u| b.evaluate(u, 0.0)) + arc(&|u| b.evaluate(u, 1.0)));
            let h_avg = 0.5 * (arc(&|v| b.evaluate(0.0, v)) + arc(&|v| b.evaluate(1.0, v)));
            (w_avg / h_avg.max(1e-6)).clamp(0.1, 10.0)
        }
    }
}

fn perp_distance(pt: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return (pt[0] - a[0]).hypot(pt[1] - a[1]);
    }
    let cross = ((pt[0] - a[0]) * dy - (pt[1] - a[1]) * dx).abs();
    cross / len_sq.sqrt()
}

fn rdp_recurse(pts: &[[f64; 2]], eps: f64, keep: &mut [bool], start: usize, end: usize) {
    if end <= start + 1 {
        return;
    }
    let (mut best_idx, mut best_dist) = (start, 0.0);
    for (offset, pt) in pts[start + 1..end].iter().enumerate() {
        let d = perp_distance(*pt, pts[start], pts[end]);
        if d > best_dist {
            best_dist = d;
            best_idx = start + 1 + offset;
        }
    }
    if best_dist > eps {
        keep[best_idx] = true;
        rdp_recurse(pts, eps, keep, start, best_idx);
        rdp_recurse(pts, eps, keep, best_idx, end);
    }
}

fn rdp_simplify(pts: &[[f64; 2]], eps: f64) -> Vec<[f64; 2]> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    rdp_recurse(pts, eps, &mut keep, 0, pts.len() - 1);
    pts.iter()
        .zip(keep)
        .filter_map(|(pt, k)| k.then_some(*pt))
        .collect()
}

/// Clamps, deduplicates, and simplifies UV polyline vertices via Ramer-Douglas-Peucker
/// decimation so each stroke stays within `max_points`.
#[must_use]
pub fn decimate_stroke_points(
    points: &[[f64; 2]],
    epsilon: f64,
    max_points: usize,
) -> Vec<[f64; 2]> {
    let cap = max_points.max(2);
    let mut clean: Vec<[f64; 2]> = Vec::with_capacity(points.len());
    for raw in points {
        if !raw[0].is_finite() || !raw[1].is_finite() {
            continue;
        }
        let pt = clamp_uv(*raw);
        let near_prev = clean
            .last()
            .is_some_and(|p| (p[0] - pt[0]).hypot(p[1] - pt[1]) < 1e-5);
        if !near_prev {
            clean.push(pt);
        }
    }
    if clean.len() <= 2 {
        return clean;
    }
    let mut eps = epsilon.max(0.0);
    let mut simplified = rdp_simplify(&clean, eps);
    for _ in 0..8 {
        if simplified.len() <= cap {
            break;
        }
        eps = (eps * 1.75).max(0.002);
        simplified = rdp_simplify(&simplified, eps);
    }
    if simplified.len() > cap {
        let last = simplified[simplified.len() - 1];
        let step = (simplified.len() - 1) as f64 / (cap - 1) as f64;
        let mut resampled: Vec<[f64; 2]> = (0..cap - 1)
            .map(|i| {
                let idx = ((i as f64) * step).round() as usize;
                simplified[idx.min(simplified.len() - 1)]
            })
            .collect();
        resampled.push(last);
        return resampled;
    }
    simplified
}

/// Evaluates a smooth Catmull-Rom spline through `points`, clamping all vertices to `[0.0..=1.0]^2`.
#[must_use]
pub fn smooth_catmull_rom(points: &[[f64; 2]], subdivisions: usize) -> Vec<[f64; 2]> {
    if points.len() <= 2 || subdivisions <= 1 {
        return points.iter().map(|p| clamp_uv(*p)).collect();
    }
    let n = points.len();
    let get = |idx: isize| -> [f64; 2] {
        if idx < 0 {
            let p0 = points[0];
            let p1 = points[1];
            [2.0 * p0[0] - p1[0], 2.0 * p0[1] - p1[1]]
        } else if (idx as usize) >= n {
            let pn1 = points[n - 2];
            let pn = points[n - 1];
            [2.0 * pn[0] - pn1[0], 2.0 * pn[1] - pn1[1]]
        } else {
            points[idx as usize]
        }
    };
    let mut out = Vec::with_capacity((n - 1) * subdivisions + 1);
    for i in 0..(n - 1) {
        let idx = i.cast_signed();
        let (p0, p1, p2, p3) = (get(idx - 1), get(idx), get(idx + 1), get(idx + 2));
        for s in 0..subdivisions {
            let t = s as f64 / subdivisions as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let interp = |k: usize| -> f64 {
                0.5 * ((2.0 * p1[k])
                    + (-p0[k] + p2[k]) * t
                    + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * t2
                    + (-p0[k] + 3.0 * p1[k] - 3.0 * p2[k] + p3[k]) * t3)
            };
            out.push(clamp_uv([interp(0), interp(1)]));
        }
    }
    out.push(clamp_uv(points[n - 1]));
    out
}

/// Assigns a deterministic high-contrast accent colour for a connected `client_id` / slot.
#[must_use]
pub fn accent_color_for_client(client_id: &str, slot: usize) -> [u8; 3] {
    if slot < PROJECTOR_PALETTE.len() && client_id.trim().is_empty() {
        return PROJECTOR_PALETTE[slot];
    }
    let seat_base = slot.saturating_add(1);
    if seat_base <= 4 && !client_id.trim().is_empty() {
        // Blend high-contrast palette for first guests, then distinct golden-angle hues.
        return PROJECTOR_PALETTE[slot % PROJECTOR_PALETTE.len()];
    }
    let seat = u8::try_from(seat_base).unwrap_or(u8::MAX);
    player_rgb(seat)
}

/// Reads persisted [`SketchConfig`] from [`Project::extra`], defaulting cleanly when absent.
#[must_use]
pub fn read_sketch_config(project: &Project) -> SketchConfig {
    project
        .extra
        .get(SKETCHPAD_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<SketchConfig>().ok())
        .map(|c| c.sanitised())
        .unwrap_or_default()
}

/// Writes `cfg` into [`Project::extra`], removing the key when empty/default so `.lumap.toml`
/// stays clean and `SCHEMA_VERSION` remains unchanged.
pub fn write_sketch_config(project: &mut Project, cfg: &SketchConfig) {
    let clean = cfg.sanitised();
    if clean.is_empty() {
        project.extra.remove(SKETCHPAD_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project.extra.insert(SKETCHPAD_EXTRA_KEY.into(), v);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::{demo_project, SCHEMA_VERSION};
    use crate::warp::{BezierMesh, Quad};

    #[test]
    fn uv_aspect_calculation_uses_calibrated_room3d_or_warp_edges() {
        let mut p = demo_project();
        let out = p.outputs[0].clone(); // 1920x1080 -> 16:9
        let mut surf = p.surfaces[0].clone();
        surf.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.5, 0.0),
                Vec2::new(0.5, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        });
        // Half width of 16:9 output at full height => (0.5 * 16/9) / 1.0 = 8/9.
        let quad_aspect = aspect_for_surface(&surf, Some(&out), None);
        assert!(
            (quad_aspect - (8.0 / 9.0)).abs() < 1e-6,
            "got {quad_aspect}"
        );

        // Calibrated Room3d PhysicalSize overrides uncalibrated warp edges.
        let calibrated = PhysicalSize {
            width: 2.4,
            height: 1.2,
        };
        let phys_aspect = aspect_for_surface(&surf, Some(&out), Some(calibrated));
        assert!((phys_aspect - 2.0).abs() < 1e-6);

        // Bezier mesh aspect works smoothly too.
        surf.warp = WarpKind::Bezier(BezierMesh::flat(1, 1).unwrap());
        let bez_aspect = aspect_for_surface(&surf, Some(&out), None);
        assert!((bez_aspect - (16.0 / 9.0)).abs() < 1e-6);

        p.surfaces[0] = surf;
        assert_eq!(p.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn decimation_and_catmull_rom_keep_uv_bounded_and_capped() {
        let raw: Vec<[f64; 2]> = (0..500)
            .map(|i| {
                let t = f64::from(i) / 499.0;
                [t * 1.2 - 0.1, 0.5 + 0.35 * (t * 18.0).sin()]
            })
            .collect();
        let stroke = SketchStroke::new(
            "s1",
            "wall-left",
            SketchBrush::KeepSketch,
            SketchThickness::Medium,
            PROJECTOR_PALETTE[0],
            raw,
            "phone-1",
            10.0,
        );
        assert!(stroke.points.len() <= MAX_POINTS_PER_STROKE);
        assert!(stroke.points.len() >= 2);
        for pt in &stroke.points {
            assert!((0.0..=1.0).contains(&pt[0]));
            assert!((0.0..=1.0).contains(&pt[1]));
        }

        let smoothed = smooth_catmull_rom(&stroke.points, 4);
        assert!(smoothed.len() >= stroke.points.len());
        for pt in &smoothed {
            assert!((0.0..=1.0).contains(&pt[0]));
            assert!((0.0..=1.0).contains(&pt[1]));
        }
    }

    #[test]
    fn laser_ink_fades_smoothly_to_zero_at_four_seconds_and_never_persists() {
        let laser = SketchStroke::new(
            "l1",
            "wall-left",
            SketchBrush::LaserInk,
            SketchThickness::Fine,
            PROJECTOR_PALETTE[1],
            vec![[0.1, 0.1], [0.9, 0.9]],
            "phone-a",
            100.0,
        );
        assert_eq!(laser.laser_opacity(100.0), 1.0);
        let mid = laser.laser_opacity(102.5);
        assert!(mid > 0.0 && mid < 1.0, "mid fade was {mid}");
        assert_eq!(laser.laser_opacity(104.0), 0.0);
        assert!(laser.is_expired(104.0));

        let mut cfg = SketchConfig::default();
        assert!(!cfg.push_stroke(&laser));
        assert!(cfg.strokes.is_empty());
    }

    #[test]
    fn keep_sketch_round_trips_in_project_extra_without_schema_bump() {
        let mut p = demo_project();
        let before_schema = p.schema_version;
        let mut cfg = SketchConfig {
            allow_guest_sketch: true,
            allowed_surfaces: vec!["wall-left".into()],
            strokes: Vec::new(),
        };
        let keep = SketchStroke::new(
            "k1",
            "wall-left",
            SketchBrush::KeepSketch,
            SketchThickness::Marker,
            PROJECTOR_PALETTE[2],
            vec![[0.2, 0.2], [0.8, 0.4], [0.6, 0.8]],
            "host",
            12.0,
        );
        assert!(cfg.push_stroke(&keep));
        write_sketch_config(&mut p, &cfg);
        assert_eq!(p.schema_version, before_schema);

        let toml_text = p.to_toml().unwrap();
        let reloaded = Project::from_toml(&toml_text).unwrap();
        assert_eq!(reloaded.schema_version, before_schema);
        let restored = read_sketch_config(&reloaded);
        assert_eq!(restored, cfg);

        // Clearing removes the extra key cleanly.
        let mut cleared = reloaded;
        write_sketch_config(&mut cleared, &SketchConfig::default());
        assert!(!cleared.extra.contains_key(SKETCHPAD_EXTRA_KEY));
    }

    #[test]
    fn caps_persistent_strokes_per_wall_and_checks_guest_whitelist() {
        let mut cfg = SketchConfig {
            allow_guest_sketch: true,
            allowed_surfaces: vec!["wall-left".into()],
            strokes: Vec::new(),
        };
        assert!(cfg.guest_may_sketch("wall-left"));
        assert!(!cfg.guest_may_sketch("wall-right"));

        for i in 0..(MAX_STROKES_PER_WALL + 10) {
            let s = SketchStroke::new(
                format!("k-{i}"),
                "wall-left",
                SketchBrush::KeepSketch,
                SketchThickness::Fine,
                PROJECTOR_PALETTE[0],
                vec![[0.1, 0.1], [0.2, 0.2]],
                "g1",
                i as f64,
            );
            assert!(cfg.push_stroke(&s));
        }
        assert_eq!(cfg.wall_strokes("wall-left").len(), MAX_STROKES_PER_WALL);
        assert_eq!(cfg.wall_strokes("wall-left")[0].id, "k-10");
        assert!(cfg.undo_wall_stroke("wall-left").is_some());
        assert_eq!(cfg.clear_wall("wall-left"), MAX_STROKES_PER_WALL - 1);
    }

    #[test]
    fn a_phone_cannot_store_a_huge_stroke_id_or_client_id() {
        let huge = "x".repeat(100_000);
        let mut cfg = SketchConfig::default();
        let s = SketchStroke::new(
            format!("  {huge}"),
            "wall-left",
            SketchBrush::KeepSketch,
            SketchThickness::Fine,
            PROJECTOR_PALETTE[0],
            vec![[0.1, 0.1], [0.2, 0.2]],
            huge.clone(),
            1.0,
        );
        assert_eq!(s.id.chars().count(), MAX_STROKE_ID_CHARS);
        assert_eq!(s.client_id.chars().count(), MAX_STROKE_ID_CHARS);
        assert!(cfg.push_stroke(&s));
        let text = toml::to_string(&cfg).unwrap();
        assert!(text.len() < 2_000, "the kept sketch grew to {}", text.len());
        // A short id is kept as it was, trimmed; a long one in another script is cut by
        // characters, never in the middle of one.
        assert_eq!(short_id("  sk-12 "), "sk-12");
        assert_eq!(
            short_id(&"é".repeat(70)).chars().count(),
            MAX_STROKE_ID_CHARS
        );
    }
}
