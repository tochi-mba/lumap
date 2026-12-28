//! Surface-outline cover masks and soft radial light pools for room creatures.
//!
//! Because a projector cannot darken a wall, a creature that casts a shadow carries a gentle
//! patch of light around itself that fades smoothly to nothing over at least
//! [`DEFAULT_POOL_RADIUS_PX`] (120 projector px) and stops at depth steps. Mapped surface
//! outlines and `clutter_keep` act as occluding cover so creatures walk naturally behind real
//! shelves and boxes with smooth anti-aliased edges.

use crate::image::Rgba;
use crate::room_fields::RoomFields;
use std::f32::consts::PI;

/// Minimum recommended soft falloff radius for a creature's light pool (projector pixels).
pub const DEFAULT_POOL_RADIUS_PX: f32 = 120.0;
/// Maximum allowed brightness peak for the light pool (`0.0..=1.0`, avoids pure-white spikes).
pub const MAX_POOL_PEAK: f32 = 0.85;
/// Default edge feathering width (pixels) for cover polygon outlines.
pub const DEFAULT_FEATHER_PX: f32 = 2.0;
/// Depth-step threshold in `RoomFields::steps_proj` that stops the light pool.
pub const DEFAULT_STEP_THRESHOLD: f32 = 0.5;

/// Closed polygon outline (pixel coordinates) representing a mapped shelf, box, or surface.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoverPolygon {
    /// Ordered vertices `[x, y]` in pixel space.
    pub points: Vec<[f32; 2]>,
}

/// Per-pixel visibility mask where `1.0` is open and `0.0` is hidden behind cover.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoverMask {
    /// Mask width in pixels.
    pub width: u32,
    /// Mask height in pixels.
    pub height: u32,
    /// Visibility values (`0.0..=1.0`), row-major.
    pub visible: Vec<f32>,
}

impl CoverMask {
    /// Visibility at integer pixel `(x, y)` (`0.0` when out of bounds).
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> f32 {
        if x >= self.width || y >= self.height {
            return 0.0;
        }
        self.visible
            .get(y as usize * self.width as usize + x as usize)
            .copied()
            .unwrap_or(0.0)
    }

    /// Fraction of pixels mostly occluded (`visible < 0.5`).
    #[must_use]
    pub fn covered_share(&self) -> f32 {
        if self.visible.is_empty() {
            return 0.0;
        }
        let hidden = self.visible.iter().filter(|&&v| v < 0.5).count();
        hidden as f32 / self.visible.len() as f32
    }
}

/// Soft radial patch of light carried by a creature so its shadow reads on a dark wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightPool {
    /// Pool center `[x, y]` in pixels.
    pub center: [f32; 2],
    /// Radius over which light falls smoothly to zero (pixels).
    pub radius_px: f32,
    /// Peak brightness (`0.0..=MAX_POOL_PEAK`).
    pub peak: f32,
    /// Linear RGB tint (`0.0..=1.0`).
    pub tint: [f32; 3],
}

impl LightPool {
    /// Creates a sanitised light pool enforcing `radius_px >= DEFAULT_POOL_RADIUS_PX` and
    /// `peak <= MAX_POOL_PEAK`.
    #[must_use]
    pub fn new(center: [f32; 2], radius_px: f32, peak: f32, tint: [f32; 3]) -> Self {
        let radius = if radius_px.is_finite() {
            radius_px.max(DEFAULT_POOL_RADIUS_PX)
        } else {
            DEFAULT_POOL_RADIUS_PX
        };
        let cap = if peak.is_finite() {
            peak.clamp(0.0, MAX_POOL_PEAK)
        } else {
            0.0
        };
        let clean_tint = tint.map(|c| {
            if c.is_finite() {
                c.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        let cx = if center[0].is_finite() {
            center[0]
        } else {
            0.0
        };
        let cy = if center[1].is_finite() {
            center[1]
        } else {
            0.0
        };
        Self {
            center: [cx, cy],
            radius_px: radius,
            peak: cap,
            tint: clean_tint,
        }
    }

    /// Smooth raised-cosine brightness at `(x, y)`: `peak` at center, strictly `0.0` at and
    /// beyond `radius_px`.
    #[must_use]
    pub fn falloff_at(&self, x: f32, y: f32) -> f32 {
        if !x.is_finite() || !y.is_finite() || self.radius_px <= 0.0 || self.peak <= 0.0 {
            return 0.0;
        }
        let d = (x - self.center[0]).hypot(y - self.center[1]);
        if d >= self.radius_px {
            return 0.0;
        }
        let cos_bell = 0.5 * (1.0 + (PI * d / self.radius_px).cos());
        (cos_bell * self.peak).clamp(0.0, MAX_POOL_PEAK)
    }
}

fn point_in_polygon(x: f32, y: f32, pts: &[[f32; 2]]) -> bool {
    if pts.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let [xi, yi] = pts[i];
        let [xj, yj] = pts[j];
        let crosses = (yi > y) != (yj > y);
        if crosses && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn dist_to_segment(px: f32, py: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return (px - a[0]).hypot(py - a[1]);
    }
    let t = (((px - a[0]) * dx + (py - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    (px - (a[0] + t * dx)).hypot(py - (a[1] + t * dy))
}

fn min_dist_to_polygon(x: f32, y: f32, pts: &[[f32; 2]]) -> f32 {
    let mut best = f32::INFINITY;
    for i in 0..pts.len() {
        let next = (i + 1) % pts.len();
        best = best.min(dist_to_segment(x, y, pts[i], pts[next]));
    }
    best
}

fn smooth01(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

/// Builds a [`CoverMask`] from mapped surface outlines and `fields.clutter_keep`.
///
/// Pixels inside a surface polygon are hidden (`0.0`), transitioning smoothly to `1.0` across
/// `feather_px` outside the polygon edge. The outermost 1-pixel border is always `0.0`.
#[must_use]
pub fn build_cover_mask(
    fields: &RoomFields,
    surfaces: &[CoverPolygon],
    feather_px: f32,
) -> CoverMask {
    let (w, h) = (fields.width, fields.height);
    let expected = w as usize * h as usize;
    if expected == 0 {
        return CoverMask::default();
    }
    let feather = if feather_px.is_finite() {
        feather_px.max(0.0)
    } else {
        DEFAULT_FEATHER_PX
    };
    let has_clutter = fields.clutter_keep.data.len() == expected;
    let mut visible = vec![1.0_f32; expected];

    for y in 0..h {
        let fy = y as f32 + 0.5;
        let on_y = y == 0 || y + 1 == h;
        for x in 0..w {
            let idx = y as usize * w as usize + x as usize;
            if on_y || x == 0 || x + 1 == w {
                visible[idx] = 0.0;
                continue;
            }
            let fx = x as f32 + 0.5;
            let mut v = if has_clutter {
                let k = fields.clutter_keep.get(x, y);
                if k.is_finite() {
                    k.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            } else {
                1.0
            };
            for poly in surfaces {
                if poly.points.len() < 3 {
                    continue;
                }
                if point_in_polygon(fx, fy, &poly.points) {
                    v = 0.0;
                    break;
                }
                if feather > 0.0 {
                    let d = min_dist_to_polygon(fx, fy, &poly.points);
                    if d < feather {
                        v = v.min(smooth01(d / feather));
                    }
                }
            }
            visible[idx] = v;
        }
    }

    CoverMask {
        width: w,
        height: h,
        visible,
    }
}

/// Composites a creature frame and its soft [`LightPool`] through `cover` into `out`.
///
/// The light pool stops cleanly at depth steps (`RoomFields::steps_proj`) and clutter zones,
/// never exceeds [`MAX_POOL_PEAK`], and keeps the outer 1-pixel border strictly `[0, 0, 0, 0]`.
pub fn apply_cover_and_pool(
    cover: &CoverMask,
    fields: &RoomFields,
    pool: &LightPool,
    creature: &Rgba,
    out: &mut Rgba,
) {
    let (w, h) = (cover.width, cover.height);
    let n = w as usize * h as usize;
    if n == 0
        || fields.width != w
        || fields.height != h
        || creature.width != w
        || creature.height != h
        || out.width != w
        || out.height != h
        || cover.visible.len() < n
        || creature.data.len() < n * 4
        || out.data.len() < n * 4
    {
        return;
    }
    let has_steps = fields.steps_proj.data.len() == n;
    for y in 0..h {
        let fy = y as f32 + 0.5;
        let on_y = y == 0 || y + 1 == h;
        for x in 0..w {
            let idx = y as usize * w as usize + x as usize;
            let o = idx * 4;
            if on_y || x == 0 || x + 1 == w {
                out.data[o] = 0;
                out.data[o + 1] = 0;
                out.data[o + 2] = 0;
                out.data[o + 3] = 0;
                continue;
            }
            let vis = cover.visible[idx].clamp(0.0, 1.0);
            let at_step = has_steps && fields.steps_proj.get(x, y) >= DEFAULT_STEP_THRESHOLD;
            let pool_luma = if at_step {
                0.0
            } else {
                pool.falloff_at(x as f32 + 0.5, fy) * vis
            };
            let pr = (pool_luma * pool.tint[0]).clamp(0.0, MAX_POOL_PEAK);
            let pg = (pool_luma * pool.tint[1]).clamp(0.0, MAX_POOL_PEAK);
            let pb = (pool_luma * pool.tint[2]).clamp(0.0, MAX_POOL_PEAK);
            let ca = (f32::from(creature.data[o + 3]) / 255.0) * vis;
            let cr = f32::from(creature.data[o]) / 255.0;
            let cg = f32::from(creature.data[o + 1]) / 255.0;
            let cb = f32::from(creature.data[o + 2]) / 255.0;
            let r = (pr * (1.0 - ca) + cr * ca).clamp(0.0, 1.0);
            let g = (pg * (1.0 - ca) + cg * ca).clamp(0.0, 1.0);
            let b = (pb * (1.0 - ca) + cb * ca).clamp(0.0, 1.0);
            let a = (pool_luma.max(ca)).clamp(0.0, 1.0);
            out.data[o] = (r * 255.0).round() as u8;
            out.data[o + 1] = (g * 255.0).round() as u8;
            out.data[o + 2] = (b * 255.0).round() as u8;
            out.data[o + 3] = (a * 255.0).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fields::Field;

    fn fields(w: u32, h: u32) -> RoomFields {
        RoomFields {
            width: w,
            height: h,
            clutter_keep: Field::filled(w, h, 1.0),
            steps_proj: Field::new(w, h),
            ..RoomFields::default()
        }
    }

    fn blank(w: u32, h: u32) -> Rgba {
        Rgba {
            width: w,
            height: h,
            data: vec![0; w as usize * h as usize * 4],
        }
    }

    fn px(img: &Rgba, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * img.width as usize + x as usize) * 4;
        [
            img.data[i],
            img.data[i + 1],
            img.data[i + 2],
            img.data[i + 3],
        ]
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn creature_behind_shelf_cover_is_masked_out_and_in_front_draws_full() {
        let rf = fields(320, 280);
        let shelf = CoverPolygon {
            points: vec![[80.0, 100.0], [180.0, 100.0], [180.0, 180.0], [80.0, 180.0]],
        };
        let cover = build_cover_mask(&rf, &[shelf], DEFAULT_FEATHER_PX);
        assert_eq!(cover.get(120, 140), 0.0);
        assert_eq!(cover.get(220, 140), 1.0);
        assert!(cover.covered_share() > 0.05);

        let mut creature = blank(320, 280);
        for (x, y) in [(120u32, 140u32), (220, 140)] {
            let i = (y as usize * 320 + x as usize) * 4;
            creature.data[i..i + 4].copy_from_slice(&[240, 160, 80, 255]);
        }
        let pool = LightPool::new([160.0, 140.0], DEFAULT_POOL_RADIUS_PX, 0.0, [1.0; 3]);
        let mut out = blank(320, 280);
        apply_cover_and_pool(&cover, &rf, &pool, &creature, &mut out);
        assert_eq!(px(&out, 120, 140), [0, 0, 0, 0]);
        assert_eq!(px(&out, 220, 140), [240, 160, 80, 255]);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn soft_light_pool_respects_radius_peak_cap_and_black_border() {
        let rf = fields(320, 320);
        let cover = build_cover_mask(&rf, &[], 0.0);
        let pool = LightPool::new([160.0, 160.0], 50.0, 1.5, [1.0, 0.9, 0.8]);
        assert_eq!(pool.radius_px, DEFAULT_POOL_RADIUS_PX);
        assert_eq!(pool.peak, MAX_POOL_PEAK);
        assert_eq!(pool.falloff_at(160.0 + DEFAULT_POOL_RADIUS_PX, 160.0), 0.0);
        assert!(pool.falloff_at(160.0, 160.0) <= MAX_POOL_PEAK);

        let creature = blank(320, 320);
        let mut out = blank(320, 320);
        apply_cover_and_pool(&cover, &rf, &pool, &creature, &mut out);
        let center = px(&out, 160, 160);
        assert!(center[0] > 180 && center[0] <= (MAX_POOL_PEAK * 255.0).ceil() as u8);
        assert_eq!(px(&out, 285, 160), [0, 0, 0, 0]);
        for x in 0..320 {
            assert_eq!(px(&out, x, 0), [0, 0, 0, 0]);
            assert_eq!(px(&out, x, 319), [0, 0, 0, 0]);
        }
    }

    #[test]
    fn light_pool_stops_at_depth_steps_and_cover_edges_feather_smoothly() {
        let mut rf = fields(300, 300);
        rf.steps_proj = Field::from_fn(300, 300, |x, _| if x == 180 { 1.0 } else { 0.0 });
        let shelf = CoverPolygon {
            points: vec![[60.0, 60.0], [100.0, 60.0], [100.0, 100.0], [60.0, 100.0]],
        };
        let cover = build_cover_mask(&rf, &[shelf], 4.0);
        let edge_vis = cover.get(101, 80);
        assert!(
            edge_vis > 0.0 && edge_vis < 1.0,
            "expected feather, got {edge_vis}"
        );

        let pool = LightPool::new([160.0, 150.0], DEFAULT_POOL_RADIUS_PX, 0.7, [1.0; 3]);
        let creature = blank(300, 300);
        let mut out = blank(300, 300);
        apply_cover_and_pool(&cover, &rf, &pool, &creature, &mut out);
        assert_eq!(px(&out, 180, 150), [0, 0, 0, 0]);
        assert!(px(&out, 175, 150)[0] > 0);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn clutter_keep_occludes_creature_even_without_polygons() {
        let mut rf = fields(64, 64);
        rf.clutter_keep = Field::from_fn(64, 64, |x, y| {
            if (20..40).contains(&x) && (20..40).contains(&y) {
                0.0
            } else {
                1.0
            }
        });
        let cover = build_cover_mask(&rf, &[], 0.0);
        assert_eq!(cover.get(30, 30), 0.0);
        assert_eq!(cover.get(10, 10), 1.0);
    }
}
