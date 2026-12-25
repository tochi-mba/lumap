//! Exact-edge, surface-sized mask rasterisation shared by the software and GPU renderers.

use lumap_core::geom::Vec2;
use lumap_core::mask::{segment_distance, Mask};
use lumap_core::warp::WarpMesh;
use std::sync::{Arc, OnceLock};

/// Default fallback mask resolution when a surface mesh is degenerate.
pub const MASK_RESOLUTION: u32 = 256;
/// Minimum width or height of a surface mask raster, in texels.
pub const MIN_MASK_RESOLUTION: u32 = 64;
/// Maximum width or height of a surface mask raster, in texels.
pub const MAX_MASK_RESOLUTION: u32 = 2048;
/// Maximum mask side while interactively dragging a mask or corner handle.
pub const MASK_DRAG_RESOLUTION: u32 = 512;
/// Total mask raster byte budget across an output's surfaces (64 MiB).
pub const MASK_BUDGET_BYTES: usize = 64 * 1024 * 1024;

/// Coverage of a surface's masks, rasterised in surface space so both renderers sample the
/// same texels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskRaster {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// Row-major coverage, `255` is fully visible.
    pub data: Vec<u8>,
}

impl MaskRaster {
    /// Square fully visible raster of `size × size`.
    pub fn full(size: u32) -> Self {
        Self::full_sized(size, size)
    }

    /// Fully visible raster of `width × height`.
    pub fn full_sized(width: u32, height: u32) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        Self {
            width: w,
            height: h,
            data: vec![255; w as usize * h as usize],
        }
    }

    /// Rasterises `masks` into a square `size × size` grid.
    pub fn from_masks(masks: &[Mask], size: u32) -> Self {
        Self::from_masks_sized(masks, size, size)
    }

    /// Rasterises `masks` into a `width × height` grid: 4-scanline exact covered width for
    /// hard edges (`feather <= 0`) and banded signed distance for feathered edges.
    pub fn from_masks_sized(masks: &[Mask], width: u32, height: u32) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        if masks.is_empty() || masks.iter().all(|m| !m.is_valid()) {
            return Self::full_sized(w, h);
        }
        let wu = w as usize;
        let mut data = vec![255u8; wu * h as usize];
        let mut scratch = RasterScratch::new(wu);
        let fw = f64::from(w);
        let fh = f64::from(h);

        for iy in 0..h {
            scratch.row_vis.fill(1.0);
            for m in masks {
                if !m.is_valid() {
                    continue;
                }
                if m.feather <= 0.0 {
                    raster_hard_row(m, iy, w, fw, fh, &mut scratch);
                } else {
                    raster_feathered_row(m, iy, w, fw, fh, &mut scratch);
                }
                if scratch.row_vis.iter().all(|&v| v <= 0.0) {
                    break;
                }
            }
            let row_start = iy as usize * wu;
            for (dst, &vis) in data[row_start..row_start + wu]
                .iter_mut()
                .zip(&scratch.row_vis)
            {
                *dst = (vis.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }

        Self {
            width: w,
            height: h,
            data,
        }
    }

    /// Bilinear sample at normalised `(u, v)`, in `[0,1]`.
    pub fn sample(&self, u: f64, v: f64) -> f64 {
        let fw = f64::from(self.width);
        let fh = f64::from(self.height);
        let fx = u.clamp(0.0, 1.0) * fw - 0.5;
        let fy = v.clamp(0.0, 1.0) * fh - 0.5;
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f64, y: f64| {
            let xi = (x.max(0.0) as u32).min(self.width - 1);
            let yi = (y.max(0.0) as u32).min(self.height - 1);
            f64::from(self.data[(yi * self.width + xi) as usize]) / 255.0
        };
        let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1.0, y0) * tx;
        let bottom = at(x0, y0 + 1.0) * (1.0 - tx) + at(x0 + 1.0, y0 + 1.0) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// True when no texel hides anything.
    pub fn is_full(&self) -> bool {
        self.data.iter().all(|&v| v == 255)
    }

    /// Size of the backing buffer in bytes.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.data.len()
    }

    /// Shared 1×1 fully visible raster used by unmasked surfaces and overlays.
    #[must_use]
    pub fn shared_unit_full() -> Arc<Self> {
        static UNIT: OnceLock<Arc<MaskRaster>> = OnceLock::new();
        Arc::clone(UNIT.get_or_init(|| Arc::new(Self::full_sized(1, 1))))
    }
}

struct RasterScratch {
    row_vis: Vec<f64>,
    mask_inside: Vec<f64>,
    inside_buf: Vec<u8>,
    crossings: Vec<f64>,
    active_edges: Vec<(Vec2, Vec2, f64, f64)>,
    bands: Vec<(usize, usize)>,
}

impl RasterScratch {
    fn new(width: usize) -> Self {
        Self {
            row_vis: vec![1.0; width],
            mask_inside: vec![0.0; width],
            inside_buf: vec![0; width],
            crossings: Vec::with_capacity(16),
            active_edges: Vec::with_capacity(16),
            bands: Vec::with_capacity(16),
        }
    }
}

/// Accumulates 4 sub-scanlines for a hard-edged polygon on row `iy`.
fn raster_hard_row(m: &Mask, iy: u32, w: u32, fw: f64, fh: f64, scratch: &mut RasterScratch) {
    let wu = w as usize;
    let mut touched_min = wu;
    let mut touched_max = 0usize;

    for s in 0..4 {
        let y = (f64::from(iy) + (f64::from(s) + 0.5) * 0.25) / fh;
        m.row_crossings(y, &mut scratch.crossings);
        for span in scratch.crossings.chunks_exact(2) {
            let sx0 = (span[0] * fw).clamp(0.0, fw);
            let sx1 = (span[1] * fw).clamp(0.0, fw);
            if sx1 <= sx0 {
                continue;
            }
            let ix_start = (sx0.floor() as usize).min(wu);
            let ix_end = (sx1.ceil() as usize).min(wu);
            if ix_start >= ix_end {
                continue;
            }
            touched_min = touched_min.min(ix_start);
            touched_max = touched_max.max(ix_end);
            for ix in ix_start..ix_end {
                if ix > ix_start && ix + 1 < ix_end {
                    scratch.mask_inside[ix] += 0.25;
                } else {
                    let lo = sx0.max(ix as f64);
                    let hi = sx1.min((ix + 1) as f64);
                    if hi > lo {
                        scratch.mask_inside[ix] += (hi - lo) * 0.25;
                    }
                }
            }
        }
    }

    if m.subtract {
        if touched_min < touched_max {
            for ix in touched_min..touched_max {
                scratch.row_vis[ix] *= (1.0 - scratch.mask_inside[ix]).clamp(0.0, 1.0);
                scratch.mask_inside[ix] = 0.0;
            }
        }
    } else if touched_min >= touched_max {
        scratch.row_vis.fill(0.0);
    } else {
        scratch.row_vis[..touched_min].fill(0.0);
        for ix in touched_min..touched_max {
            scratch.row_vis[ix] *= scratch.mask_inside[ix].clamp(0.0, 1.0);
            scratch.mask_inside[ix] = 0.0;
        }
        scratch.row_vis[touched_max..].fill(0.0);
    }
}

/// Evaluates a feathered polygon on row `iy`, computing segment distances only within `feather/2`.
fn raster_feathered_row(m: &Mask, iy: u32, w: u32, fw: f64, fh: f64, scratch: &mut RasterScratch) {
    let wu = w as usize;
    let half = m.feather * 0.5;
    let y = (f64::from(iy) + 0.5) / fh;

    scratch.active_edges.clear();
    let n = m.points.len();
    for i in 0..n {
        let a = m.points[i];
        let b = m.points[(i + 1) % n];
        if y >= a.y.min(b.y) - half && y <= a.y.max(b.y) + half {
            scratch
                .active_edges
                .push((a, b, a.x.min(b.x) - half, a.x.max(b.x) + half));
        }
    }

    m.row_crossings(y, &mut scratch.crossings);
    if scratch.crossings.is_empty() && scratch.active_edges.is_empty() {
        if !m.subtract {
            scratch.row_vis.fill(0.0);
        }
        return;
    }

    scratch.inside_buf.fill(0);
    for span in scratch.crossings.chunks_exact(2) {
        let (x0, x1) = (span[0], span[1]);
        let mut start = ((x0 * fw - 0.5).floor() as i64).clamp(0, wu as i64) as usize;
        while start < wu && (start as f64 + 0.5) / fw < x0 {
            start += 1;
        }
        while start > 0 && ((start - 1) as f64 + 0.5) / fw >= x0 {
            start -= 1;
        }
        let mut end = ((x1 * fw - 0.5).ceil() as i64).clamp(0, wu as i64) as usize;
        while end < wu && (end as f64 + 0.5) / fw < x1 {
            end += 1;
        }
        while end > 0 && ((end - 1) as f64 + 0.5) / fw >= x1 {
            end -= 1;
        }
        if start < end {
            scratch.inside_buf[start..end].fill(1);
        }
    }

    collect_feathered_bands(scratch, wu, fw);

    let mut cursor = 0usize;
    for &(bx0, bx1) in &scratch.bands {
        apply_flat_span(
            &mut scratch.row_vis[cursor..bx0],
            &scratch.inside_buf[cursor..bx0],
            m.subtract,
        );
        for ix in bx0..bx1 {
            let px = (ix as f64 + 0.5) / fw;
            let p = Vec2::new(px, y);
            let mut best = f64::INFINITY;
            for &(a, b, ex0, ex1) in &scratch.active_edges {
                if px >= ex0 && px <= ex1 {
                    best = best.min(segment_distance(p, a, b));
                }
            }
            let inside = scratch.inside_buf[ix] != 0;
            let inside_amount = if best >= half {
                if inside {
                    1.0
                } else {
                    0.0
                }
            } else {
                let signed = if inside { best } else { -best };
                ((signed / m.feather) + 0.5).clamp(0.0, 1.0)
            };
            let cov = if m.subtract {
                1.0 - inside_amount
            } else {
                inside_amount
            };
            scratch.row_vis[ix] *= cov;
        }
        cursor = bx1;
    }
    apply_flat_span(
        &mut scratch.row_vis[cursor..wu],
        &scratch.inside_buf[cursor..wu],
        m.subtract,
    );
}

fn collect_feathered_bands(scratch: &mut RasterScratch, wu: usize, fw: f64) {
    scratch.bands.clear();
    for &(_, _, ex0, ex1) in &scratch.active_edges {
        let bx0 = ((ex0 * fw - 0.5).floor() as i64).clamp(0, wu as i64) as usize;
        let bx1 = ((ex1 * fw - 0.5).ceil() as i64 + 1).clamp(0, wu as i64) as usize;
        if bx0 < bx1 {
            scratch.bands.push((bx0, bx1));
        }
    }
    scratch.bands.sort_unstable_by_key(|b| b.0);
    let mut merged = 0usize;
    for i in 0..scratch.bands.len() {
        let b = scratch.bands[i];
        if merged > 0 && b.0 <= scratch.bands[merged - 1].1 {
            scratch.bands[merged - 1].1 = scratch.bands[merged - 1].1.max(b.1);
        } else {
            scratch.bands[merged] = b;
            merged += 1;
        }
    }
    scratch.bands.truncate(merged);
}

fn apply_flat_span(row_vis: &mut [f64], inside_buf: &[u8], subtract: bool) {
    if subtract {
        for (vis, &ins) in row_vis.iter_mut().zip(inside_buf) {
            if ins != 0 {
                *vis = 0.0;
            }
        }
    } else {
        for (vis, &ins) in row_vis.iter_mut().zip(inside_buf) {
            if ins == 0 {
                *vis = 0.0;
            }
        }
    }
}

fn round_up_64(px: f64) -> u32 {
    let n = (px.ceil().max(1.0) as u32).div_ceil(64).saturating_mul(64);
    n.clamp(MIN_MASK_RESOLUTION, MAX_MASK_RESOLUTION)
}

/// Computes the mask raster `(width, height)` for a warped surface on an `output_width ×
/// output_height` output: the longest side of the warped surface along surface `u` and `v` in
/// output pixels, each rounded up to a multiple of 64 between 64 and 2048.
#[must_use]
pub fn surface_mask_size(mesh: &WarpMesh, output_width: u32, output_height: u32) -> (u32, u32) {
    let ow = f64::from(output_width.max(1));
    let oh = f64::from(output_height.max(1));
    let mut max_w = 0.0f64;
    let mut max_h = 0.0f64;

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (Some(&p0n), Some(&p1n), Some(&p2n)) = (
            mesh.positions.get(i0),
            mesh.positions.get(i1),
            mesh.positions.get(i2),
        ) else {
            continue;
        };
        let (Some(&t0), Some(&t1), Some(&t2)) = (
            mesh.texcoords.get(i0),
            mesh.texcoords.get(i1),
            mesh.texcoords.get(i2),
        ) else {
            continue;
        };
        if t0[2].abs() < 1e-12 || t1[2].abs() < 1e-12 || t2[2].abs() < 1e-12 {
            continue;
        }
        let p0 = Vec2::new(p0n.x * ow, p0n.y * oh);
        let p1 = Vec2::new(p1n.x * ow, p1n.y * oh);
        let p2 = Vec2::new(p2n.x * ow, p2n.y * oh);
        let (u0, v0) = (t0[0] / t0[2], t0[1] / t0[2]);
        let (u1, v1) = (t1[0] / t1[2], t1[1] / t1[2]);
        let (u2, v2) = (t2[0] / t2[2], t2[1] / t2[2]);
        let (du1, dv1) = (u1 - u0, v1 - v0);
        let (du2, dv2) = (u2 - u0, v2 - v0);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() <= 1e-12 {
            continue;
        }
        let dp1 = p1 - p0;
        let dp2 = p2 - p0;
        let dp_du = (dp1.scale(dv2) - dp2.scale(dv1)).scale(1.0 / det);
        let dp_dv = (dp2.scale(du1) - dp1.scale(du2)).scale(1.0 / det);
        let len_u = dp_du.x.hypot(dp_du.y);
        let len_v = dp_dv.x.hypot(dp_dv.y);
        if len_u.is_finite() {
            max_w = max_w.max(len_u);
        }
        if len_v.is_finite() {
            max_h = max_h.max(len_v);
        }
    }

    if max_w <= 0.0 || max_h <= 0.0 {
        return (MASK_RESOLUTION, MASK_RESOLUTION);
    }
    (round_up_64(max_w), round_up_64(max_h))
}

/// Shrinks the largest mask dimensions first until total byte count fits in `budget_bytes`.
pub fn fit_mask_budget(sizes: &mut [(u32, u32)], budget_bytes: usize) {
    loop {
        let total: usize = sizes.iter().map(|&(w, h)| w as usize * h as usize).sum();
        if total <= budget_bytes {
            break;
        }
        let Some((idx, _)) = sizes
            .iter()
            .enumerate()
            .filter(|&(_, &(w, h))| w > MIN_MASK_RESOLUTION || h > MIN_MASK_RESOLUTION)
            .max_by_key(|&(_, &(w, h))| w as usize * h as usize)
        else {
            break;
        };
        let (w, h) = sizes[idx];
        let nw = if w > MIN_MASK_RESOLUTION {
            round_up_64(f64::from(w) * 0.5)
                .min(w - 64)
                .max(MIN_MASK_RESOLUTION)
        } else {
            MIN_MASK_RESOLUTION
        };
        let nh = if h > MIN_MASK_RESOLUTION {
            round_up_64(f64::from(h) * 0.5)
                .min(h - 64)
                .max(MIN_MASK_RESOLUTION)
        } else {
            MIN_MASK_RESOLUTION
        };
        sizes[idx] = (nw, nh);
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::scene::{MaskCache, Scene};
    use lumap_core::mask::combined_coverage;
    use lumap_core::project::{Output, Project, Source, SourceKind, Surface};
    use lumap_core::warp::{Quad, Warp};
    use lumap_sources::SourceSet;
    use std::f64::consts::TAU;
    use std::path::Path;

    #[test]
    fn surface_mask_size_rounds_up_to_64_and_clamps() {
        let full = Quad::full_frame().tessellate(1).unwrap();
        assert_eq!(surface_mask_size(&full, 1920, 1080), (1920, 1088));

        let tiny = Quad {
            corners: [
                Vec2::new(0.1, 0.1),
                Vec2::new(0.11, 0.1),
                Vec2::new(0.11, 0.11),
                Vec2::new(0.1, 0.11),
            ],
        }
        .tessellate(1)
        .unwrap();
        assert_eq!(surface_mask_size(&tiny, 1920, 1080), (64, 64));

        assert_eq!(surface_mask_size(&full, 4096, 3000), (2048, 2048));

        let trapezoid = Quad {
            corners: [
                Vec2::new(0.35, 0.1),
                Vec2::new(0.65, 0.1),
                Vec2::new(0.85, 0.8),
                Vec2::new(0.15, 0.8),
            ],
        }
        .tessellate(1)
        .unwrap();
        // Bottom edge is 0.7 * 1920 = 1344 px; vertical sides ~ 0.7 * 1080 = 756 + slant -> 832 px.
        let (tw, th) = surface_mask_size(&trapezoid, 1920, 1080);
        assert_eq!(tw, 1344);
        assert!(th >= 768 && th % 64 == 0);

        let rotated = Quad {
            corners: [
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(0.0, 0.0),
            ],
        }
        .tessellate(1)
        .unwrap();
        assert_eq!(surface_mask_size(&rotated, 1920, 1080), (1088, 1920));

        assert_eq!(
            surface_mask_size(&WarpMesh::default(), 1920, 1080),
            (256, 256)
        );
    }

    fn half_crossing_x(raster: &MaskRaster, y: f64) -> f64 {
        let mut prev = raster.sample(0.5 / f64::from(raster.width), y);
        for ix in 1..raster.width {
            let cur = raster.sample((f64::from(ix) + 0.5) / f64::from(raster.width), y);
            if (prev - 0.5) * (cur - 0.5) <= 0.0 && (cur - prev).abs() > 1e-9 {
                let t = (0.5 - prev) / (cur - prev);
                return (f64::from(ix - 1) + 0.5) + t;
            }
            prev = cur;
        }
        panic!("no 0.5 crossing found on y={y}");
    }

    #[test]
    fn hard_mask_edge_at_50_random_places_on_1920px_is_within_tenth_of_a_pixel() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next_f64 = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((seed >> 11) as f64) / ((1u64 << 53) as f64)
        };

        for case in 0..50 {
            let x_px = 40.0 + next_f64() * 1840.0;
            let slope_px = (next_f64() - 0.5) * 40.0;
            let u_top = (x_px - 0.5 * slope_px) / 1920.0;
            let u_bot = (x_px + 0.5 * slope_px) / 1920.0;
            let hole = Mask::hole(vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(u_top, 0.0),
                Vec2::new(u_bot, 1.0),
                Vec2::new(0.0, 1.0),
            ]);
            let raster = MaskRaster::from_masks_sized(std::slice::from_ref(&hole), 1920, 64);
            let found = half_crossing_x(&raster, 0.5);
            let err = (found - x_px).abs();
            assert!(
                err < 0.1,
                "case {case}: expected {x_px:.4}, got {found:.4} (err {err:.4} px)"
            );
        }
    }

    fn test_output(id: &str, width: u32, height: u32) -> Output {
        Output {
            id: id.into(),
            width,
            height,
            enabled: true,
            blend: lumap_core::blend::EdgeBlend::none(),
            color: lumap_core::project::ColorAdjust::default(),
            placement: None,
            overlay: None,
            scan: None,
            display: None,
        }
    }

    #[test]
    fn diagonal_cut_on_full_1080p_surface_has_edge_at_most_2_pixels_wide() {
        let mut project = Project::default();
        project.outputs.push(test_output("main", 1920, 1080));
        project.sources.push(Source {
            id: "white".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        project.surfaces.push(Surface {
            id: "wall".into(),
            output: "main".into(),
            source: "white".into(),
            z: 0,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: lumap_core::project::BlendMode::Normal,
            crop: lumap_core::project::Crop::default(),
            fit: lumap_core::project::Fit::default(),
            warp: lumap_core::warp::WarpKind::Quad(Quad::full_frame()),
            masks: vec![Mask::hole(vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(0.25, 0.0),
                Vec2::new(0.75, 1.0),
                Vec2::new(0.0, 1.0),
            ])],
            locked: false,
            pins: Vec::new(),
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        });
        let (mut sources, _) = SourceSet::open(&project, Path::new("."));
        sources.poll();
        let scene = Scene::build(&project, "main", &sources, 1).unwrap();
        let mask = &scene.draws[0].mask;
        assert_eq!((mask.width, mask.height), (1920, 1088));

        let img = crate::software::render(&scene);
        assert_eq!(img.dimensions(), (1920, 1080));
        for y in 16..1064 {
            let mut transition_px = 0u32;
            for x in 0..1920u32 {
                let luma = img.get_pixel(x, y).0[0];
                if (12..=243).contains(&luma) {
                    transition_px += 1;
                }
            }
            assert!(
                transition_px <= 2,
                "row {y}: diagonal transition was {transition_px} px wide"
            );
        }
    }

    #[test]
    fn round_cutout_on_1080p_has_smooth_anti_aliased_edge() {
        let pts: Vec<Vec2> = (0..64)
            .map(|i| {
                let a = TAU * f64::from(i) / 64.0;
                Vec2::new(0.5 + 0.25 * a.cos(), 0.5 + 0.25 * a.sin())
            })
            .collect();
        let circle = Mask::hole(pts);
        let raster = MaskRaster::from_masks_sized(&[circle], 1920, 1088);
        assert_eq!(raster.data[544 * 1920 + 960], 0);
        assert_eq!(raster.data[10 * 1920 + 10], 255);
        // On a horizontal slice near the middle, partial coverage takes at most 2 px per side.
        let mut left_partial = 0u32;
        for x in 460..500 {
            let v = raster.data[544 * 1920 + x];
            if v > 0 && v < 255 {
                left_partial += 1;
            }
        }
        assert!(
            (1..=2).contains(&left_partial),
            "expected smooth 1-2 px circle edge, got {left_partial} partial px"
        );
    }

    #[test]
    fn feathered_mask_raster_matches_exact_coverage_oracle() {
        let mut concave = Mask::window(vec![
            Vec2::new(0.1, 0.1),
            Vec2::new(0.9, 0.1),
            Vec2::new(0.9, 0.35),
            Vec2::new(0.35, 0.35),
            Vec2::new(0.35, 0.65),
            Vec2::new(0.9, 0.65),
            Vec2::new(0.9, 0.9),
            Vec2::new(0.1, 0.9),
        ]);
        concave.feather = 0.08;
        let mut hole = Mask::hole(vec![
            Vec2::new(0.2, 0.2),
            Vec2::new(0.5, 0.2),
            Vec2::new(0.35, 0.5),
        ]);
        hole.feather = 0.06;
        let masks = [concave, hole];
        let (w, h) = (192u32, 128u32);
        let raster = MaskRaster::from_masks_sized(&masks, w, h);
        for iy in 0..h {
            for ix in 0..w {
                let p = Vec2::new(
                    (f64::from(ix) + 0.5) / f64::from(w),
                    (f64::from(iy) + 0.5) / f64::from(h),
                );
                let expected = (combined_coverage(&masks, p).clamp(0.0, 1.0) * 255.0).round() as u8;
                let actual = raster.data[(iy * w + ix) as usize];
                assert!(
                    actual.abs_diff(expected) <= 1,
                    "({ix},{iy}): actual {actual} vs expected {expected}"
                );
            }
        }
    }

    #[test]
    fn dragging_caps_at_512_and_finishes_on_release() {
        let hole = Mask::hole(vec![
            Vec2::new(0.2, 0.2),
            Vec2::new(0.8, 0.2),
            Vec2::new(0.8, 0.8),
            Vec2::new(0.2, 0.8),
        ]);
        let mut cache = MaskCache::default();
        cache.set_dragging(true);
        let drag = cache.get_sized("s", std::slice::from_ref(&hole), (1920, 1088));
        assert_eq!((drag.width, drag.height), (512, 512));

        cache.set_dragging(false);
        let final_mask = cache.get_sized("s", &[hole], (1920, 1088));
        assert_eq!((final_mask.width, final_mask.height), (1920, 1088));
    }

    #[test]
    fn budget_caps_60_masked_surfaces_at_64mb_shrinking_largest_first() {
        let mut project = Project::default();
        project.outputs.push(test_output("main", 1920, 1080));
        project.sources.push(Source {
            id: "white".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        let mask = Mask::hole(vec![
            Vec2::new(0.2, 0.2),
            Vec2::new(0.8, 0.2),
            Vec2::new(0.8, 0.8),
            Vec2::new(0.2, 0.8),
        ]);
        for i in 0..50 {
            project.surfaces.push(Surface {
                id: format!("big-{i}"),
                output: "main".into(),
                source: "white".into(),
                z: i,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: lumap_core::project::Crop::default(),
                fit: lumap_core::project::Fit::default(),
                warp: lumap_core::warp::WarpKind::Quad(Quad::full_frame()),
                masks: vec![mask.clone()],
                locked: false,
                pins: Vec::new(),
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
        }
        for i in 0..10 {
            project.surfaces.push(Surface {
                id: format!("small-{i}"),
                output: "main".into(),
                source: "white".into(),
                z: 50 + i,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: lumap_core::project::Crop::default(),
                fit: lumap_core::project::Fit::default(),
                warp: lumap_core::warp::WarpKind::Quad(Quad {
                    corners: [
                        Vec2::new(0.0, 0.0),
                        Vec2::new(0.05, 0.0),
                        Vec2::new(0.05, 0.05),
                        Vec2::new(0.0, 0.05),
                    ],
                }),
                masks: vec![mask.clone()],
                locked: false,
                pins: Vec::new(),
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
        }
        let (mut sources, _) = SourceSet::open(&project, Path::new("."));
        sources.poll();
        let scene = Scene::build(&project, "main", &sources, 1).unwrap();
        let total_bytes: usize = scene.draws.iter().map(|d| d.mask.byte_len()).sum();
        assert!(
            total_bytes <= MASK_BUDGET_BYTES,
            "total mask bytes {total_bytes} exceeded {MASK_BUDGET_BYTES}"
        );
        for d in scene.draws.iter().filter(|d| d.id.starts_with("small-")) {
            assert_eq!(
                (d.mask.width, d.mask.height),
                (128, 64),
                "{} was shrunk unexpectedly",
                d.id
            );
        }
    }
}
