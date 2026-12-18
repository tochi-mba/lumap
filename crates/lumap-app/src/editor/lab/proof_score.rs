//! Surface scoring for the proof sheet: projects meant images through the scan's
//! correspondence map and evaluates `outline_check` (edges), `glare_check` + `lint` (light),
//! and meant-vs-captured diff ("nothing arrived"), ordered worst surface first.

use super::proof::{ProofMarkKind, ProofStep, SurfaceMark};
use crate::editor::scan::ScanData;
use crate::editor::LumapApp;
use lumap_control::lab::Action;
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_core::warp::WarpKind;
use lumap_session::lab::lint::{lint_surface, source_is_text_or_clock};
use lumap_vision::align::outline_of;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::glare::{self, GlareSettings};
use lumap_vision::outline::{self, on_frame, snap_outline, Step};
use lumap_vision::wall_lint::{check_wall_frame, WallLintInput};
use lumap_vision::{Gray, Rgba};
use serde_json::json;

/// Sorts marks worst-first by severity, then surface id, then scene index.
pub(crate) fn sort_marks_worst_first(marks: &mut [SurfaceMark]) {
    marks.sort_by(|a, b| {
        b.severity
            .total_cmp(&a.severity)
            .then_with(|| a.surface.cmp(&b.surface))
            .then_with(|| a.scene_index.cmp(&b.scene_index))
    });
}

/// Scores every surface on `projector` against `scan` and `captured_cam`, returning the
/// camera-projected meant image and surface marks sorted worst-first.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(crate) fn score_scanned_scene(
    app: &LumapApp,
    scene_index: usize,
    step: &ProofStep,
    projector: &str,
    meant_proj: &Rgba,
    scan: &ScanData,
    captured_cam: &Rgba,
    surface_filter: &[String],
) -> (Rgba, Vec<SurfaceMark>) {
    let (cw, ch) = (scan.corr.cam_w.max(1), scan.corr.cam_h.max(1));
    let meant_cam = project_meant_to_camera(&scan.corr, meant_proj);
    let captured_scaled = resize_rgba(captured_cam, cw, ch);
    let dark_gray = resize_gray(&scan.black, cw, ch);
    let captured_gray = Gray::from_rgba(&captured_scaled);

    let surfaces: Vec<&Surface> = app
        .editor
        .project
        .surfaces_for_output(projector)
        .into_iter()
        .filter(|s| surface_filter.is_empty() || surface_filter.iter().any(|id| id == &s.id))
        .collect();

    let surface_quads: Vec<(String, [Vec2; 4])> = surfaces
        .iter()
        .map(|s| {
            let q = match &s.warp {
                WarpKind::Quad(q) => q.corners,
                WarpKind::Bezier(b) => b.outer_quad().corners,
            };
            (s.id.clone(), q)
        })
        .collect();

    let glare_report = glare::analyze(
        projector,
        &captured_gray,
        &dark_gray,
        &scan.corr,
        &surface_quads,
        GlareSettings::default(),
    );

    let blend = app
        .editor
        .project
        .output(projector)
        .map_or_else(Default::default, |o| o.blend);
    let wall_findings = check_wall_frame(&WallLintInput {
        frame: meant_proj,
        blend,
        map: Some(&scan.map),
        steps: Some(&scan.steps),
        edges: Some(&scan.edges),
        white: Some(&scan.white),
        sharp: Some(&scan.sharp),
    });
    let wall_has_occlusion = wall_findings.iter().any(|f| f.code == "occlusion_gap");

    let mut marks = Vec::with_capacity(surfaces.len());
    for surf in surfaces {
        let mark = score_one_surface(
            app,
            scene_index,
            step,
            projector,
            surf,
            meant_proj,
            &meant_cam,
            &captured_scaled,
            &captured_gray,
            &dark_gray,
            scan,
            &glare_report,
            wall_has_occlusion,
        );
        marks.push(mark);
    }
    sort_marks_worst_first(&mut marks);
    (meant_cam, marks)
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn score_one_surface(
    app: &LumapApp,
    scene_index: usize,
    step: &ProofStep,
    projector: &str,
    surf: &Surface,
    meant_proj: &Rgba,
    meant_cam: &Rgba,
    captured_cam: &Rgba,
    captured_gray: &Gray,
    dark_gray: &Gray,
    scan: &ScanData,
    glare_report: &glare::GlareReport,
    wall_has_occlusion: bool,
) -> SurfaceMark {
    let (cw, ch) = (scan.corr.cam_w.max(1), scan.corr.cam_h.max(1));
    let (pw, ph) = (scan.corr.proj_w.max(1), scan.corr.proj_h.max(1));
    let quad = match &surf.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => b.outer_quad().corners,
    };

    let proj_outline: Vec<Vec2> = outline_of(surf, (pw, ph)).map_or_else(
        || {
            quad.iter()
                .map(|p| Vec2::new(p.x * f64::from(pw), p.y * f64::from(ph)))
                .collect()
        },
        |o| o.ring(),
    );
    let cam_outline: Vec<Vec2> = proj_outline
        .iter()
        .filter_map(|p| scan.map.sample(*p))
        .collect();

    let (meant_luma, captured_luma, captured_lift) =
        surface_camera_luma(&scan.corr, &quad, meant_cam, captured_gray, dark_gray);
    let meant_proj_luma = meant_proj_quad_luma(meant_proj, &quad);
    let meant_level = meant_luma.max(meant_proj_luma);

    let on_frame_share = on_frame(&proj_outline, (pw, ph), 2.0);
    let missing_map_share = missing_map_fraction(&scan.map, &quad, cw, ch);
    let outside_norm = quad
        .iter()
        .any(|p| p.x < -0.01 || p.y < -0.01 || p.x > 1.01 || p.y > 1.01);

    let crop = crop_surface_frame(meant_proj, &quad);
    let mut lint_codes = Vec::new();
    let mut lint_bright = false;
    let mut lint_dim = false;
    let mut lint_cut = false;
    if let Ok(findings) = lint_surface(&app.editor, &surf.id, None, Some(crop)) {
        for f in findings {
            if matches!(
                f.code.as_str(),
                "pale_cap" | "ledge_cap" | "clutter_cap" | "bright_cap"
            ) {
                lint_bright = true;
            }
            if f.code == "digit_band" {
                lint_dim = true;
            }
            if f.code == "border_bleed"
                && f.severity == lumap_vision::ambient_lint::LintSeverity::Error
            {
                lint_cut = true;
            }
            lint_codes.push(f.code);
        }
    }
    if wall_has_occlusion && missing_map_share > 0.1 {
        lint_codes.push("occlusion_gap".into());
        lint_cut = true;
    }
    let is_text = app
        .editor
        .project
        .source(&surf.source)
        .is_some_and(|s| source_is_text_or_clock(&s.kind));

    let glare_spot = glare_report
        .spots
        .iter()
        .filter(|s| s.surface_id.as_deref() == Some(&surf.id))
        .max_by(|a, b| a.peak_luma.total_cmp(&b.peak_luma));
    let glare_peak = glare_spot.map(|s| s.peak_luma);
    if glare_spot.is_some() {
        lint_bright = true;
    }

    let nothing_arrived = meant_level > 0.08
        && (captured_lift < 0.04 || captured_luma < 0.03 || captured_lift < meant_level * 0.12);

    let edge_offset_px = if !nothing_arrived && meant_level > 0.08 && cam_outline.len() >= 3 {
        measure_edge_offset(meant_cam, captured_cam, dark_gray, &cam_outline)
    } else {
        None
    };

    let cut_off = !nothing_arrived
        // A solid fill is supposed to extend to the edges of its own crop.
        && (on_frame_share > 0.25 || missing_map_share > 0.25 || outside_norm
            || (lint_cut && is_text) || (wall_has_occlusion && missing_map_share > 0.1));
    let off_edge = edge_offset_px.filter(|px| *px > 2.5);
    let too_bright = !nothing_arrived && lint_bright;
    let too_dim = !nothing_arrived
        && ((meant_level > 0.12 && captured_lift < meant_level * 0.35) || lint_dim);

    let (mark, severity, summary, fix) = if nothing_arrived {
        let sev = 100.0 + meant_level * 20.0;
        let fix = fix_for_nothing_arrived(app, surf, projector, true);
        let msg = format!(
            "Nothing arrived (meant {:.0}%, camera saw {:.0}%)",
            meant_level * 100.0,
            captured_lift * 100.0
        );
        (ProofMarkKind::NothingArrived, sev, msg, Some(fix))
    } else if let Some(px) = off_edge {
        let sev = 50.0 + px * 2.0;
        let msg = format!("{px:.1} px off its edge");
        let fix = Action::AlignCheck {
            surfaces: vec![surf.id.clone()],
            apply: true,
            auto: false,
            tolerance: None,
        };
        (ProofMarkKind::OffEdge, sev, msg, Some(fix))
    } else if cut_off {
        let msg = if missing_map_share > 0.25 {
            format!(
                "Cut off ({:.0}% unseen by camera)",
                missing_map_share * 100.0
            )
        } else {
            "Cut off at projector edge".to_string()
        };
        let fix = Action::SnapEdges {
            surface: surf.id.clone(),
            reach: Some(8.0),
        };
        (ProofMarkKind::CutOff, 60.0, msg, Some(fix))
    } else if too_bright {
        let peak = glare_peak.unwrap_or(0.85);
        let sev = 30.0 + f64::from(peak) * 30.0;
        let next_level = ((surf.level * 0.75).max(0.10) * 100.0).round() / 100.0;
        let msg = format!("Too bright (glare at {:.0}%)", f64::from(peak) * 100.0);
        let fix = Action::Param {
            address: format!("/surface/{}/level", surf.id),
            value: json!(next_level),
        };
        (ProofMarkKind::TooBright, sev, msg, Some(fix))
    } else if too_dim {
        let sev = 20.0 + (meant_level - captured_lift).max(0.0) * 20.0;
        let next_level = ((surf.level + 0.25).min(1.0) * 100.0).round() / 100.0;
        let msg = format!(
            "Too dim (camera saw {:.0}% vs meant {:.0}%)",
            captured_lift * 100.0,
            meant_level * 100.0
        );
        let fix = if surf.level < 0.99 {
            Action::Param {
                address: format!("/surface/{}/level", surf.id),
                value: json!(next_level),
            }
        } else {
            Action::Param {
                address: "/show/master".into(),
                value: json!(1.0),
            }
        };
        (ProofMarkKind::TooDim, sev, msg, Some(fix))
    } else {
        let msg = if meant_level <= 0.08 {
            "Unlit in this cue".to_string()
        } else {
            "Good".to_string()
        };
        (ProofMarkKind::Ok, 0.0, msg, None)
    };

    SurfaceMark {
        scene_index,
        cue_id: step.cue_id.clone(),
        cue_name: step.cue_name.clone(),
        surface: surf.id.clone(),
        projector: projector.to_string(),
        mark,
        severity,
        summary,
        edge_offset_px,
        meant_luma: meant_level,
        captured_luma: captured_lift,
        glare_peak,
        lint_codes,
        fix,
        camera_outline: cam_outline.iter().map(|p| [p.x, p.y]).collect(),
    }
}

fn fix_for_nothing_arrived(
    app: &LumapApp,
    surf: &Surface,
    projector: &str,
    has_scan: bool,
) -> Action {
    if app.editor.project.blackout {
        return Action::Param {
            address: "/show/blackout".into(),
            value: json!(false),
        };
    }
    if !app.editor.open_outputs.iter().any(|o| o == projector) {
        return Action::OpenWindow {
            projector: projector.to_string(),
        };
    }
    if !surf.visible {
        return Action::Param {
            address: format!("/surface/{}/visible", surf.id),
            value: json!(true),
        };
    }
    if surf.opacity < 0.1 {
        return Action::Param {
            address: format!("/surface/{}/opacity", surf.id),
            value: json!(1.0),
        };
    }
    if surf.level < 0.1 {
        return Action::Param {
            address: format!("/surface/{}/level", surf.id),
            value: json!(1.0),
        };
    }
    if has_scan {
        Action::ScanCloser {
            surface: Some(surf.id.clone()),
            area: None,
            projector: None,
        }
    } else {
        Action::Select {
            what: "surface".into(),
            id: Some(surf.id.clone()),
        }
    }
}

/// Projects `meant_proj` into camera pixels using `corr`.
#[must_use]
pub fn project_meant_to_camera(corr: &Correspondence, meant_proj: &Rgba) -> Rgba {
    let (cw, ch) = (corr.cam_w.max(1), corr.cam_h.max(1));
    let (pw, ph) = (f64::from(corr.proj_w.max(1)), f64::from(corr.proj_h.max(1)));
    let (mw, mh) = (
        f64::from(meant_proj.width.max(1)),
        f64::from(meant_proj.height.max(1)),
    );
    let mut out = Rgba::new(cw, ch);
    for cy in 0..ch {
        for cx in 0..cw {
            let px = match corr.get(cx, cy) {
                Some(p) => {
                    let sx = ((p.x / pw) * mw).floor().clamp(0.0, mw - 1.0) as u32;
                    let sy = ((p.y / ph) * mh).floor().clamp(0.0, mh - 1.0) as u32;
                    let c = meant_proj.get(sx, sy);
                    [c[0], c[1], c[2], 255]
                }
                None => [0, 0, 0, 255],
            };
            out.set(cx, cy, px);
        }
    }
    out
}

fn surface_camera_luma(
    corr: &Correspondence,
    quad: &[Vec2; 4],
    meant_cam: &Rgba,
    captured_gray: &Gray,
    dark_gray: &Gray,
) -> (f64, f64, f64) {
    let (pw, ph) = (f64::from(corr.proj_w.max(1)), f64::from(corr.proj_h.max(1)));
    let mut count = 0usize;
    let (mut sum_meant, mut sum_cap, mut sum_lift) = (0.0, 0.0, 0.0);
    for cy in 0..corr.cam_h {
        for cx in 0..corr.cam_w {
            let Some(p) = corr.get(cx, cy) else { continue };
            let pn = Vec2::new(p.x / pw, p.y / ph);
            if !point_in_quad(pn, quad) {
                continue;
            }
            count += 1;
            let m = px_luma(meant_cam, cx, cy);
            let c = f64::from(captured_gray.get(cx, cy)) / 255.0;
            let d = f64::from(dark_gray.get(cx, cy)) / 255.0;
            let lift = (c - d).max(0.0);
            sum_meant += m;
            sum_cap += c;
            sum_lift += lift;
        }
    }
    if count == 0 {
        return (0.0, 0.0, 0.0);
    }
    let n = count as f64;
    (sum_meant / n, sum_cap / n, sum_lift / n)
}

fn meant_proj_quad_luma(meant_proj: &Rgba, quad: &[Vec2; 4]) -> f64 {
    let (mut x0, mut y0, mut x1, mut y1) = (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
    for p in quad {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let w = meant_proj.width.max(1);
    let h = meant_proj.height.max(1);
    let px0 = (x0.clamp(0.0, 1.0) * f64::from(w)).floor() as u32;
    let py0 = (y0.clamp(0.0, 1.0) * f64::from(h)).floor() as u32;
    let px1 = ((x1.clamp(0.0, 1.0) * f64::from(w)).ceil() as u32).min(w);
    let py1 = ((y1.clamp(0.0, 1.0) * f64::from(h)).ceil() as u32).min(h);
    let (mut sum, mut n) = (0.0, 0usize);
    for y in py0..py1 {
        for x in px0..px1 {
            let pn = Vec2::new(
                (f64::from(x) + 0.5) / f64::from(w),
                (f64::from(y) + 0.5) / f64::from(h),
            );
            if point_in_quad(pn, quad) {
                sum += px_luma(meant_proj, x, y);
                n += 1;
            }
        }
    }
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

fn missing_map_fraction(
    map: &lumap_vision::correspondence::ProjectorMap,
    quad: &[Vec2; 4],
    cam_w: u32,
    cam_h: u32,
) -> f64 {
    let steps = 10;
    let (mut total, mut missing) = (0usize, 0usize);
    for iy in 0..steps {
        let v = (f64::from(iy) + 0.5) / f64::from(steps);
        let left = quad[0].lerp(quad[3], v);
        let right = quad[1].lerp(quad[2], v);
        for ix in 0..steps {
            let u = (f64::from(ix) + 0.5) / f64::from(steps);
            let n = left.lerp(right, u);
            total += 1;
            let p = Vec2::new(n.x * f64::from(map.proj_w), n.y * f64::from(map.proj_h));
            match map.sample(p) {
                Some(c)
                    if c.x >= 0.0
                        && c.y >= 0.0
                        && c.x < f64::from(cam_w)
                        && c.y < f64::from(cam_h) => {}
                _ => missing += 1,
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        missing as f64 / total as f64
    }
}

fn measure_edge_offset(
    meant_cam: &Rgba,
    captured_cam: &Rgba,
    dark_gray: &Gray,
    cam_outline: &[Vec2],
) -> Option<f64> {
    let dense = outline::densify(cam_outline, outline::SPACING);
    if dense.len() < 4 {
        return None;
    }
    let normals = outline::outward_normals(&dense);
    let cap_gray = Gray::from_rgba(captured_cam);
    let use_dark = dark_gray.width == cap_gray.width
        && dark_gray.height == cap_gray.height
        && mean_gray(dark_gray) < 80.0;
    let lift = Gray::from_fn(cap_gray.width, cap_gray.height, |x, y| {
        let c = cap_gray.get(x, y);
        if use_dark {
            c.saturating_sub(dark_gray.get(x, y))
        } else {
            c
        }
    });
    let meant_gray = Gray::from_rgba(meant_cam);

    let mut active: Vec<(usize, f64)> = Vec::new();
    let has_meant_edges = dense.iter().zip(&normals).any(|(p, n)| {
        let inside = meant_gray.sample((p.x - n.x * 2.0).max(0.0), (p.y - n.y * 2.0).max(0.0));
        let outside = meant_gray.sample((p.x + n.x * 2.0).max(0.0), (p.y + n.y * 2.0).max(0.0));
        inside - outside >= 12.0
    });

    for (idx, (p, n)) in dense.iter().zip(&normals).enumerate() {
        if n.x == 0.0 && n.y == 0.0 {
            continue;
        }
        if has_meant_edges {
            let inside = meant_gray.sample((p.x - n.x * 2.0).max(0.0), (p.y - n.y * 2.0).max(0.0));
            let outside = meant_gray.sample((p.x + n.x * 2.0).max(0.0), (p.y + n.y * 2.0).max(0.0));
            if inside - outside < 12.0 {
                continue;
            }
        }
        let mut best_o = None;
        let mut best_g = 12.0_f64;
        for step_i in -40..=40_i32 {
            let o = f64::from(step_i) * 0.5;
            let q = *p + *n * o;
            let a = sample_gray_clamped(&lift, q - *n * 1.5);
            let b = sample_gray_clamped(&lift, q + *n * 1.5);
            let g = a - b;
            let better = g > best_g + 1e-6
                || ((g - best_g).abs() <= 1e-6
                    && best_o.is_some_and(|prev: f64| o.abs() < prev.abs()));
            if better {
                best_g = g;
                best_o = Some(o);
            }
        }
        if let Some(o) = best_o {
            active.push((idx, o.abs()));
        }
    }

    if active.len() >= 4 {
        let chunks = 4usize;
        let chunk_len = dense.len().div_ceil(chunks).max(1);
        let mut worst_side = 0.0_f64;
        for c in 0..chunks {
            let lo = c * chunk_len;
            let hi = (c + 1) * chunk_len;
            let mut vals: Vec<f64> = active
                .iter()
                .filter(|(idx, _)| *idx >= lo && *idx < hi)
                .map(|(_, v)| *v)
                .collect();
            if !vals.is_empty() {
                vals.sort_by(f64::total_cmp);
                worst_side = worst_side.max(vals[vals.len() / 2]);
            }
        }
        return Some(worst_side);
    }

    let snapped = snap_outline(captured_cam, cam_outline, outline::FARTHEST, Step::Either);
    (snapped.found >= 3).then_some(snapped.moved)
}

fn sample_gray_clamped(g: &Gray, p: Vec2) -> f64 {
    if g.width == 0 || g.height == 0 {
        return 0.0;
    }
    let x = p.x.clamp(0.0, f64::from(g.width - 1));
    let y = p.y.clamp(0.0, f64::from(g.height - 1));
    g.sample(x, y)
}

fn mean_gray(g: &Gray) -> f64 {
    if g.data.is_empty() {
        return 0.0;
    }
    let sum: u64 = g.data.iter().map(|&v| u64::from(v)).sum();
    sum as f64 / g.data.len() as f64
}

fn px_luma(img: &Rgba, x: u32, y: u32) -> f64 {
    let px = img.get(x, y);
    let a = f64::from(px[3]) / 255.0;
    let r = f64::from(px[0]) / 255.0;
    let g = f64::from(px[1]) / 255.0;
    let b = f64::from(px[2]) / 255.0;
    (0.2126 * r + 0.7152 * g + 0.0722 * b) * a
}

fn point_in_quad(p: Vec2, q: &[Vec2; 4]) -> bool {
    let mut inside = false;
    let mut j = 3;
    for i in 0..4 {
        let yi = q[i].y;
        let yj = q[j].y;
        if (yi > p.y) != (yj > p.y) {
            let x_cross = (q[j].x - q[i].x) * (p.y - yi) / (yj - yi) + q[i].x;
            if p.x < x_cross {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn crop_surface_frame(meant_proj: &Rgba, quad: &[Vec2; 4]) -> Rgba {
    let (mut x0, mut y0, mut x1, mut y1) = (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
    for p in quad {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let w = meant_proj.width.max(1);
    let h = meant_proj.height.max(1);
    let px0 = (x0.clamp(0.0, 1.0) * f64::from(w)).floor() as u32;
    let py0 = (y0.clamp(0.0, 1.0) * f64::from(h)).floor() as u32;
    let px1 = ((x1.clamp(0.0, 1.0) * f64::from(w)).ceil() as u32)
        .max(px0 + 1)
        .min(w);
    let py1 = ((y1.clamp(0.0, 1.0) * f64::from(h)).ceil() as u32)
        .max(py0 + 1)
        .min(h);
    let cw = (px1 - px0).max(1);
    let ch = (py1 - py0).max(1);
    Rgba::from_fn(cw, ch, |x, y| meant_proj.get(px0 + x, py0 + y))
}

fn resize_rgba(src: &Rgba, w: u32, h: u32) -> Rgba {
    if src.width == w && src.height == h {
        return src.clone();
    }
    if src.width == 0 || src.height == 0 {
        return Rgba::new(w, h);
    }
    Rgba::from_fn(w, h, |x, y| {
        let sx = ((u64::from(x) * u64::from(src.width)) / u64::from(w.max(1)))
            .min(u64::from(src.width - 1)) as u32;
        let sy = ((u64::from(y) * u64::from(src.height)) / u64::from(h.max(1)))
            .min(u64::from(src.height - 1)) as u32;
        src.get(sx, sy)
    })
}

fn resize_gray(src: &Gray, w: u32, h: u32) -> Gray {
    if src.width == w && src.height == h {
        return src.clone();
    }
    if src.width == 0 || src.height == 0 {
        return Gray::new(w, h);
    }
    Gray::from_fn(w, h, |x, y| {
        let sx = ((u64::from(x) * u64::from(src.width)) / u64::from(w.max(1)))
            .min(u64::from(src.width - 1)) as u32;
        let sy = ((u64::from(y) * u64::from(src.height)) / u64::from(h.max(1)))
            .min(u64::from(src.height - 1)) as u32;
        src.get(sx, sy)
    })
}
