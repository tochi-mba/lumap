//! Scan-aware Room FX layers, 16x16 obstacle-aware sharpness grids, and scan-based initial
//! surface quads for ambient atmospheres.

use super::super::ambient_recipes::{AmbientPreset, Backdrop, When, PIECE_IDS};
use crate::scan::ScanData;
use lumap_core::ambient::zones::Sharpness;
use lumap_core::geom::Vec2;
use lumap_core::project::{
    BlendMode, PieceLayer, Project, RoomTuning, Source, SourceKind, Surface, OWN_SOURCE,
};
use lumap_vision::room_features::FeatureKind;
use lumap_vision::screen::Cell;
use std::collections::HashSet;

/// Layer id used for scan-aware Room FX blended over an atmosphere backdrop.
pub const ROOM_FX_LAYER: &str = "room-fx";

/// Attaches subtle scan-aware `SourceKind::Room` layers to backdrop pieces whose projector has a
/// ready scan. Unscanned rooms are left untouched so their 2D fallback remains unchanged.
pub fn attach_room_fx_layers(
    p: &mut Project,
    preset: AmbientPreset,
    when: When,
    ready_projectors: &HashSet<String>,
) {
    if ready_projectors.is_empty() {
        return;
    }
    let recipe = preset.recipe();
    let count = recipe.backdrop.pieces();
    for (i, &piece_id) in PIECE_IDS.iter().enumerate().take(count) {
        let effect = match (preset, recipe.backdrop, i) {
            (AmbientPreset::SeasonalHearth, _, _) => Some(when.season.room_fx()),
            (_, Backdrop::DayNight { .. }, 1) => recipe.night_room_fx,
            _ => recipe.room_fx,
        };
        let Some(effect) = effect else {
            continue;
        };
        let Some(surface_id) = p.ambient.piece(piece_id).map(|q| q.surface.clone()) else {
            continue;
        };
        let Some(projector) = p.surface(&surface_id).map(|s| s.output.clone()) else {
            continue;
        };
        if !ready_projectors.contains(&projector) {
            continue;
        }
        let source_id = format!("{OWN_SOURCE}{piece_id}-{ROOM_FX_LAYER}");
        p.sources.retain(|s| s.id != source_id);
        p.sources.push(Source {
            id: source_id.clone(),
            kind: SourceKind::Room {
                projector,
                effect,
                color: [1.0; 4],
                speed: 0.6,
                text: String::new(),
                tuning: RoomTuning {
                    intensity: 0.45,
                    audio_react: 0.3,
                    respect_clutter: true,
                    camera_react: false,
                    ..RoomTuning::default()
                },
            },
        });
        if let Some(piece) = p.ambient.pieces.iter_mut().find(|q| q.id == piece_id) {
            piece.layers.retain(|l| l.id != ROOM_FX_LAYER);
            piece.layers.push(PieceLayer {
                opacity: 0.55,
                blend_mode: BlendMode::Screen,
                ..PieceLayer::new(ROOM_FX_LAYER, &source_id)
            });
        }
    }
}

/// Computes a 16x16 obstacle-aware sharpness grid for `surface` using `scan`. Cells overlapping
/// `unreached` shadows, `keep_dark` features, sure `Ledge`/`Lip`/`Upright` features, or `creases`
/// are forced to `0.0` (never floored to `SOFT`) so widgets avoid them cleanly.
#[must_use]
pub fn scan_surface_sharpness(scan: &ScanData, surface: &Surface) -> Sharpness {
    const ACROSS: usize = 16;
    let share = |i: usize| (i as f64 + 0.5) / ACROSS as f64;
    let reads = crate::scan::text_bands::readability(scan);
    let pw = f64::from(scan.map.proj_w);
    let ph = f64::from(scan.map.proj_h);
    let mask = &scan.unreached.mask;
    let has_mask =
        mask.width > 0 && mask.height > 0 && mask.is_consistent() && pw > 0.0 && ph > 0.0;
    let crease_tol = if pw > 0.0 && ph > 0.0 {
        (pw / ACROSS as f64).max(ph / ACROSS as f64) as f32 * 0.6
    } else {
        0.0
    };
    let mut cells = Vec::with_capacity(ACROSS * ACROSS);
    for i in 0..ACROSS * ACROSS {
        let uv = Vec2::new(share(i % ACROSS), share(i / ACROSS));
        let out_pt = surface.warp.uv_to_output(uv);
        let mut blocked = false;
        if has_mask {
            let px = ((out_pt.x.clamp(0.0, 1.0) * pw) as u32).min(scan.map.proj_w - 1);
            let py = ((out_pt.y.clamp(0.0, 1.0) * ph) as u32).min(scan.map.proj_h - 1);
            if let Some(cam) = scan.map.get(px, py) {
                let cx = cam.x.round() as i64;
                let cy = cam.y.round() as i64;
                if cx >= 0
                    && cy >= 0
                    && cx < i64::from(mask.width)
                    && cy < i64::from(mask.height)
                    && mask.get(cx as u32, cy as u32) > 0
                {
                    blocked = true;
                }
            }
        }
        if !blocked {
            blocked = scan.features.iter().any(|f| {
                let obstacle = f.keep_dark
                    || (f.sure
                        && matches!(
                            f.kind,
                            FeatureKind::Ledge | FeatureKind::Lip | FeatureKind::Upright
                        ));
                obstacle && f.covers(out_pt)
            });
        }
        if !blocked && crease_tol > 0.0 {
            let p_px = [(out_pt.x * pw) as f32, (out_pt.y * ph) as f32];
            blocked = scan
                .creases
                .iter()
                .any(|c| point_to_segment_dist(p_px, c.a, c.b) <= crease_tol);
        }
        if blocked {
            cells.push(0.0);
        } else if let Some(ref read_fn) = reads {
            cells.push(read_fn(out_pt).clamp(0.0, 1.0));
        } else {
            cells.push(1.0);
        }
    }
    Sharpness::new(ACROSS, ACROSS, cells)
}

fn point_to_segment_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    if len2 <= 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0);
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    (p[0] - q[0]).hypot(p[1] - q[1])
}

/// Returns a normalised `[0, 1]^2` surface quad from `scan.wall` or the top `scan.found` quad,
/// falling back to `None` when the scan lacks a usable plane or quad.
#[must_use]
pub fn preferred_scan_surface_quad(scan: &ScanData) -> Option<[Vec2; 4]> {
    let pw = f64::from(scan.map.proj_w);
    let ph = f64::from(scan.map.proj_h);
    if pw <= 0.0 || ph <= 0.0 {
        return None;
    }
    let norm = |p: Vec2| Vec2::new((p.x / pw).clamp(0.0, 1.0), (p.y / ph).clamp(0.0, 1.0));
    if let Some(wall) = &scan.wall {
        let (gw, gh) = wall.size;
        let mut bounds: Option<[usize; 4]> = None;
        for gy in 0..gh {
            for gx in 0..gw {
                if wall.cells.get(gy * gw + gx) == Some(&Cell::Wall) {
                    bounds = Some(match bounds {
                        None => [gx, gy, gx, gy],
                        Some([x0, y0, x1, y1]) => [x0.min(gx), y0.min(gy), x1.max(gx), y1.max(gy)],
                    });
                }
            }
        }
        if let Some([x0, y0, x1, y1]) = bounds {
            let step = f64::from(wall.step);
            let pts = [
                wall.to_projector(Vec2::new(x0 as f64 * step, y0 as f64 * step)),
                wall.to_projector(Vec2::new((x1 + 1) as f64 * step, y0 as f64 * step)),
                wall.to_projector(Vec2::new((x1 + 1) as f64 * step, (y1 + 1) as f64 * step)),
                wall.to_projector(Vec2::new(x0 as f64 * step, (y1 + 1) as f64 * step)),
            ];
            if let [Some(tl), Some(tr), Some(br), Some(bl)] = pts {
                let quad = [norm(tl), norm(tr), norm(br), norm(bl)];
                if quad_area(&quad) > 0.01 {
                    return Some(quad);
                }
            }
        }
    }
    for found in &scan.found {
        if found.points.len() == 4 {
            let quad = [
                norm(found.points[0]),
                norm(found.points[1]),
                norm(found.points[2]),
                norm(found.points[3]),
            ];
            if quad_area(&quad) > 0.01 {
                return Some(quad);
            }
        }
    }
    None
}

fn quad_area(q: &[Vec2; 4]) -> f64 {
    let mut sum = 0.0;
    for i in 0..4 {
        let j = (i + 1) % 4;
        sum += q[i].x * q[j].y - q[j].x * q[i].y;
    }
    (sum * 0.5).abs()
}

/// Gives an empty show one projector and one surface showing a grid, so an atmosphere has
/// somewhere to go. Prefers `scan_quad` (from the target projector's scan) over blind full-frame.
pub(super) fn ensure_a_surface(p: &mut Project, scan_quad: Option<[Vec2; 4]>) {
    if p.outputs.is_empty() {
        let id = p.fresh_id("output");
        p.outputs.push(lumap_core::project::Output {
            id,
            width: 1920,
            height: 1080,
            enabled: true,
            blend: lumap_core::blend::EdgeBlend::none(),
            color: lumap_core::project::ColorAdjust::default(),
            placement: None,
            overlay: None,
            scan: None,
            display: None,
        });
    }
    if !p.surfaces.is_empty() {
        return;
    }
    let Some(output) = p.outputs.first().map(|o| o.id.clone()) else {
        return;
    };
    if p.sources.is_empty() {
        let grid = SourceKind::TestPattern {
            pattern: lumap_core::project::TestPattern::Grid,
        };
        let id = p.fresh_id(grid.label());
        p.sources.push(Source { id, kind: grid });
    }
    let Some(source) = p.sources.first().map(|s| s.id.clone()) else {
        return;
    };
    let warp = scan_quad.map_or_else(lumap_core::warp::WarpKind::default, |corners| {
        lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad { corners })
    });
    let id = p.fresh_id("surface");
    p.surfaces.push(Surface {
        id,
        output,
        source,
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: BlendMode::Normal,
        crop: lumap_core::project::Crop::default(),
        fit: lumap_core::project::Fit::default(),
        warp,
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
}
