//! Perspective-true UV sketch overlay rasterizer & scene compositor.
//!
//! Rasterizes surface-local `KeepSketch`, `Eraser`, and ephemeral `LaserInk` strokes in
//! clamped `[0.0..=1.0]^2` UV space onto an aspect-matched [`Frame`] and appends a
//! [`SurfaceDraw`] that shares the target surface's exact `Quad` homography or `Bezier`
//! mesh warp and masks. Because both the CPU oracle and GPU renderer warp [`SurfaceDraw`]
//! meshes perspective-correctly, flat strokes drawn on a phone stay geometrically flat
//! and true on angled or curved walls.

use crate::mask_raster::surface_mask_size;
use crate::scene::{MaskCache, Scene, SurfaceDraw};
use lumap_core::geom::Vec2;
use lumap_core::project::{BlendMode, Crop, Output, Project, Surface};
use lumap_core::sketchpad::{
    aspect_for_surface, smooth_catmull_rom, PhysicalSize, SketchBrush, SketchStroke,
};
use lumap_core::warp::WarpKind;
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::Arc;

/// Maximum pixel dimension along the longer edge of a per-surface UV sketch canvas.
pub const SKETCH_CANVAS_MAX_EDGE: u32 = 512;
const SKETCH_CANVAS_MIN_EDGE: u32 = 64;

/// Computes the UV raster dimensions `(width, height)` matched to the surface's physical
/// aspect ratio (`width / height`), keeping the longer edge at [`SKETCH_CANVAS_MAX_EDGE`].
#[must_use]
pub fn sketch_canvas_size(
    surface: &Surface,
    output: Option<&Output>,
    physical: Option<PhysicalSize>,
) -> (u32, u32) {
    let aspect = aspect_for_surface(surface, output, physical).clamp(0.1, 10.0);
    let max_f = f64::from(SKETCH_CANVAS_MAX_EDGE);
    let min_f = f64::from(SKETCH_CANVAS_MIN_EDGE);
    if aspect >= 1.0 {
        let h = (max_f / aspect).round().clamp(min_f, max_f) as u32;
        (SKETCH_CANVAS_MAX_EDGE, h)
    } else {
        let w = (max_f * aspect).round().clamp(min_f, max_f) as u32;
        (w, SKETCH_CANVAS_MAX_EDGE)
    }
}

/// Maps a clamped surface-local UV coordinate `[0.0..=1.0]^2` through `warp` into
/// normalised output space `[0.0..=1.0]^2`.
#[must_use]
pub fn sample_uv_through_warp(warp: &WarpKind, uv: Vec2) -> Vec2 {
    warp.uv_to_output(Vec2::new(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0)))
}

fn dist_sq_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-9 {
        let ex = px - ax;
        let ey = py - ay;
        return ex * ex + ey * ey;
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / len_sq).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    let ex = px - cx;
    let ey = py - cy;
    ex * ex + ey * ey
}

struct PaintTarget<'a> {
    buf: &'a mut [f64],
    width: u32,
    height: u32,
    radius_px: f64,
    rgb: [f64; 3],
    opacity: f64,
    erase: bool,
}

fn paint_segment_rgba(target: &mut PaintTarget<'_>, start: [f64; 2], end: [f64; 2]) {
    let pad = target.radius_px + 1.5;
    let min_x = (start[0].min(end[0]) - pad).floor().max(0.0) as u32;
    let max_x =
        ((start[0].max(end[0]) + pad).ceil() as i64).clamp(0, i64::from(target.width)) as u32;
    let min_y = (start[1].min(end[1]) - pad).floor().max(0.0) as u32;
    let max_y =
        ((start[1].max(end[1]) + pad).ceil() as i64).clamp(0, i64::from(target.height)) as u32;
    let feather = 1.25;
    for py in min_y..max_y {
        let cy = f64::from(py) + 0.5;
        for px in min_x..max_x {
            let cx = f64::from(px) + 0.5;
            let dist = dist_sq_to_segment(cx, cy, start[0], start[1], end[0], end[1]).sqrt();
            let cov = ((target.radius_px + feather * 0.5 - dist) / feather).clamp(0.0, 1.0)
                * target.opacity;
            if cov <= 1e-4 {
                continue;
            }
            let idx = ((py * target.width + px) as usize) * 4;
            if target.erase {
                target.buf[idx + 3] *= 1.0 - cov;
            } else {
                let dst_a = target.buf[idx + 3];
                let out_a = cov + dst_a * (1.0 - cov);
                if out_a > 1e-6 {
                    for ch in 0..3 {
                        target.buf[idx + ch] = (target.rgb[ch] * cov
                            + target.buf[idx + ch] * dst_a * (1.0 - cov))
                            / out_a;
                    }
                    target.buf[idx + 3] = out_a;
                }
            }
        }
    }
}

fn rasterize_stroke_onto(
    buf: &mut [f64],
    width: u32,
    height: u32,
    stroke: &SketchStroke,
    opacity: f64,
    radius_px: f64,
    erase: bool,
) {
    let smoothed = smooth_catmull_rom(&stroke.points, 4);
    if smoothed.is_empty() {
        return;
    }
    let to_px = |pt: [f64; 2]| [pt[0] * f64::from(width), pt[1] * f64::from(height)];
    let rgb = [
        f64::from(stroke.color[0]) / 255.0,
        f64::from(stroke.color[1]) / 255.0,
        f64::from(stroke.color[2]) / 255.0,
    ];
    let mut target = PaintTarget {
        buf,
        width,
        height,
        radius_px,
        rgb,
        opacity,
        erase,
    };
    if smoothed.len() == 1 {
        let pt = to_px(smoothed[0]);
        paint_segment_rgba(&mut target, pt, pt);
        return;
    }
    for pair in smoothed.windows(2) {
        paint_segment_rgba(&mut target, to_px(pair[0]), to_px(pair[1]));
    }
}

/// Rasterizes active `KeepSketch`, `Eraser`, and non-expired `LaserInk` strokes for
/// `surface` into a straight-alpha RGBA8 [`Frame`] in surface-local UV space.
///
/// Returns `None` when no visible ink exists for `surface` at `now_s`.
#[must_use]
pub fn rasterize_surface_sketches(
    surface: &Surface,
    output: Option<&Output>,
    physical: Option<PhysicalSize>,
    strokes: &[SketchStroke],
    now_s: f64,
) -> Option<Frame> {
    let relevant: Vec<&SketchStroke> = strokes
        .iter()
        .filter(|s| s.surface_id == surface.id && !s.points.is_empty())
        .filter(|s| s.brush.is_persistent() || !s.is_expired(now_s))
        .collect();
    let has_ink = relevant.iter().any(|s| s.brush != SketchBrush::Eraser);
    if !has_ink {
        return None;
    }
    let (w, h) = sketch_canvas_size(surface, output, physical);
    let mut buf = vec![0.0f64; (w as usize) * (h as usize) * 4];
    let min_dim = f64::from(w.min(h));

    for stroke in relevant.iter().filter(|s| s.brush.is_persistent()) {
        let r = (stroke.thickness.radius_uv() * min_dim).max(1.25);
        let erase = stroke.brush == SketchBrush::Eraser;
        rasterize_stroke_onto(&mut buf, w, h, stroke, 1.0, r, erase);
    }
    for stroke in relevant.iter().filter(|s| s.brush == SketchBrush::LaserInk) {
        let alpha = stroke.laser_opacity(now_s);
        if alpha <= 1e-4 {
            continue;
        }
        let r = (stroke.thickness.radius_uv() * min_dim).max(1.25);
        rasterize_stroke_onto(&mut buf, w, h, stroke, alpha * 0.30, r * 1.9, false);
        rasterize_stroke_onto(&mut buf, w, h, stroke, alpha, r, false);
    }

    let mut any_visible = false;
    let mut rgba = Vec::with_capacity(buf.len());
    for px in buf.chunks_exact(4) {
        let a = (px[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        if a > 0 {
            any_visible = true;
        }
        rgba.push((px[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((px[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((px[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push(a);
    }
    any_visible.then_some(Frame {
        width: w,
        height: h,
        rgba,
    })
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Appends perspective-warped UV sketch overlays onto `scene` for every visible surface on
/// `scene.output_id`, suppressing overlays cleanly when `project.blackout` or
/// `night_asleep` is true.
pub fn append_sketch_overlays(
    scene: &mut Scene,
    project: &Project,
    strokes: &[SketchStroke],
    now_s: f64,
    night_asleep: bool,
    mesh_density: u32,
    cache: &mut MaskCache,
) {
    let empty = HashMap::new();
    append_sketch_overlays_with_sizes(
        scene,
        project,
        strokes,
        now_s,
        night_asleep,
        mesh_density,
        cache,
        &empty,
    );
}

/// Like [`append_sketch_overlays`], using calibrated `physical_sizes` keyed by `surface_id`
/// when available.
#[allow(clippy::too_many_arguments)]
pub fn append_sketch_overlays_with_sizes<S: std::hash::BuildHasher>(
    scene: &mut Scene,
    project: &Project,
    strokes: &[SketchStroke],
    now_s: f64,
    night_asleep: bool,
    mesh_density: u32,
    cache: &mut MaskCache,
    physical_sizes: &HashMap<String, PhysicalSize, S>,
) {
    if project.blackout || night_asleep || strokes.is_empty() {
        return;
    }
    let output = project.output(&scene.output_id);
    for surface in project.surfaces_for_output(&scene.output_id) {
        if !surface.visible || surface.opacity <= 0.0 {
            continue;
        }
        let physical = physical_sizes.get(&surface.id).copied();
        let Some(frame) = rasterize_surface_sketches(surface, output, physical, strokes, now_s)
        else {
            continue;
        };
        let (mesh, mask) = match scene.draws.iter().find(|d| d.id == surface.id) {
            Some(d) => (Arc::clone(&d.mesh), Arc::clone(&d.mask)),
            None => match cache.warp(&surface.id, &surface.warp, mesh_density) {
                Ok(mesh) => {
                    let sz = surface_mask_size(&mesh, scene.width, scene.height);
                    (mesh, cache.get_sized(&surface.id, &surface.masks, sz))
                }
                Err(_) => continue,
            },
        };
        let hash = fnv1a64(&frame.rgba);
        let draw = SurfaceDraw {
            id: format!("sketch:{}", surface.id),
            mesh,
            frame: Arc::new(frame),
            look: None,
            source_id: format!("sketch:{}:{hash:016x}", surface.id),
            opacity: surface.opacity.clamp(0.0, 1.0),
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask,
        };
        let at = scene
            .draws
            .iter()
            .position(|d| d.id.starts_with("overlay:"))
            .unwrap_or(scene.draws.len());
        scene.draws.insert(at, draw);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use crate::software;
    use lumap_core::project::demo_project;
    use lumap_core::sketchpad::{SketchThickness, PROJECTOR_PALETTE};
    use lumap_core::warp::{BezierMesh, Quad};
    use lumap_sources::SourceSet;
    use std::path::Path;

    fn black_demo_scene(w: u32, h: u32, warp: WarpKind) -> (Project, Scene, MaskCache) {
        let mut p = demo_project();
        p.outputs = vec![p.outputs[0].clone()];
        p.outputs[0].id = "out".into();
        p.outputs[0].width = w;
        p.outputs[0].height = h;
        p.surfaces = vec![p.surfaces[0].clone()];
        p.surfaces[0].id = "wall".into();
        p.surfaces[0].output = "out".into();
        p.surfaces[0].source = "ghost".into(); // no base frame; pure overlay inspection
        p.surfaces[0].warp = warp;
        p.surfaces[0].masks.clear();
        let (mut sources, _) = SourceSet::open(&p, Path::new("."));
        sources.poll();
        let mut cache = MaskCache::default();
        let scene = Scene::build_cached(&p, "out", &sources, 8, &mut cache).unwrap();
        (p, scene, cache)
    }

    #[test]
    fn quad_homography_flatness_invariance_projects_without_skew_error() {
        // Strong perspective trapezoid (oblique wall: narrow top, wide bottom).
        let quad = Quad {
            corners: [
                Vec2::new(0.32, 0.12),
                Vec2::new(0.68, 0.12),
                Vec2::new(0.95, 0.88),
                Vec2::new(0.05, 0.88),
            ],
        };
        let h_mat = quad.homography().unwrap();
        let (p, mut scene, mut cache) = black_demo_scene(256, 256, WarpKind::Quad(quad));

        // Phone draws a flat square perimeter & centre cross in UV [0.25..0.75]^2.
        let strokes = vec![
            SketchStroke::new(
                "sq-top",
                "wall",
                SketchBrush::KeepSketch,
                SketchThickness::Marker,
                [0, 255, 128],
                vec![[0.25, 0.25], [0.75, 0.25]],
                "phone",
                0.0,
            ),
            SketchStroke::new(
                "sq-mid-v",
                "wall",
                SketchBrush::KeepSketch,
                SketchThickness::Marker,
                [0, 255, 128],
                vec![[0.5, 0.25], [0.5, 0.75]],
                "phone",
                0.0,
            ),
        ];
        append_sketch_overlays(&mut scene, &p, &strokes, 1.0, false, 8, &mut cache);
        assert_eq!(scene.draws.len(), 1);
        let img = software::render(&scene);

        // Exact homography projection of (0.5, 0.25) and (0.5, 0.5) must be lit, proving
        // projective perspective mapping rather than affine skew.
        for uv in [
            Vec2::new(0.5, 0.25),
            Vec2::new(0.5, 0.5),
            Vec2::new(0.5, 0.75),
        ] {
            let proj = h_mat.map(uv).unwrap();
            let px = (proj.x * 256.0).floor().clamp(0.0, 255.0) as u32;
            let py = (proj.y * 256.0).floor().clamp(0.0, 255.0) as u32;
            let g = img.get_pixel(px, py).0[1];
            assert!(
                g > 180,
                "expected green stroke at uv {uv:?} -> ({px},{py}), got {g}"
            );
        }
    }

    #[test]
    fn bezier_mesh_projects_uv_strokes_onto_curved_surface() {
        let mut bez = BezierMesh::flat(1, 1).unwrap();
        // Bow the centre control points downward to simulate a curved surface.
        bez.set_point(1, 0, Vec2::new(0.35, 0.25));
        bez.set_point(2, 0, Vec2::new(0.65, 0.25));
        let (p, mut scene, mut cache) = black_demo_scene(160, 120, WarpKind::Bezier(bez.clone()));
        let stroke = SketchStroke::new(
            "b1",
            "wall",
            SketchBrush::KeepSketch,
            SketchThickness::Marker,
            PROJECTOR_PALETTE[1],
            vec![[0.2, 0.05], [0.5, 0.05], [0.8, 0.05]],
            "phone",
            0.0,
        );
        append_sketch_overlays(&mut scene, &p, &[stroke], 0.0, false, 8, &mut cache);
        let img = software::render(&scene);
        let target = bez.evaluate(0.5, 0.05);
        let px = (target.x * 160.0).floor().clamp(0.0, 159.0) as u32;
        let py = (target.y * 120.0).floor().clamp(0.0, 119.0) as u32;
        assert!(img.get_pixel(px, py).0[2] > 150);
    }

    #[test]
    fn blackout_night_asleep_and_four_second_laser_decay_suppress_cleanly() {
        let (mut p, mut scene_live, mut cache) =
            black_demo_scene(96, 96, WarpKind::Quad(Quad::full_frame()));
        let laser = SketchStroke::new(
            "l1",
            "wall",
            SketchBrush::LaserInk,
            SketchThickness::Marker,
            [255, 80, 40],
            vec![[0.2, 0.5], [0.8, 0.5]],
            "phone",
            10.0,
        );
        // Visible at t = 10.5
        append_sketch_overlays(
            &mut scene_live,
            &p,
            std::slice::from_ref(&laser),
            10.5,
            false,
            4,
            &mut cache,
        );
        assert_eq!(scene_live.draws.len(), 1);
        let lit = software::render(&scene_live);
        assert!(lit.pixels().any(|px| px.0[0] > 150));

        // Expired at t = 14.0 -> zero draws
        let mut scene_expired = Scene::build_cached(
            &p,
            "out",
            &SourceSet::open(&p, Path::new(".")).0,
            4,
            &mut cache,
        )
        .unwrap();
        append_sketch_overlays(
            &mut scene_expired,
            &p,
            std::slice::from_ref(&laser),
            14.0,
            false,
            4,
            &mut cache,
        );
        assert!(scene_expired.draws.is_empty());

        // NightPhase::Asleep suppresses cleanly
        append_sketch_overlays(
            &mut scene_expired,
            &p,
            std::slice::from_ref(&laser),
            10.5,
            true,
            4,
            &mut cache,
        );
        assert!(scene_expired.draws.is_empty());

        // Project blackout suppresses cleanly
        p.blackout = true;
        append_sketch_overlays(&mut scene_expired, &p, &[laser], 10.5, false, 4, &mut cache);
        assert!(scene_expired.draws.is_empty());
    }
}
