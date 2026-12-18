//! Pure-Rust rasterizers for `masks/<surface_id>.png`, `uv-guide.png`, and
//! `room-backdrop.png` inside the Film & Story Kit.

use super::{FilmKitManifest, FilmSurface};
use crate::scan::ScanData;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::mask::Mask;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::{Warp, WarpKind};
use std::collections::HashMap;

const PALETTE: [[u8; 3]; 6] = [
    [232, 111, 44],
    [66, 189, 248],
    [98, 214, 146],
    [244, 193, 80],
    [199, 134, 247],
    [244, 114, 150],
];

/// Renders a clean white-on-black L8 alpha mask (`out_w * out_h` bytes) for `surface`,
/// honoring its Quad or Bezier warp and all surface masks (holes, windows, feather).
#[must_use]
pub fn render_surface_mask_l8(surface: &Surface, out_w: u32, out_h: u32) -> Vec<u8> {
    let w = out_w.max(1);
    let h = out_h.max(1);
    let mut buf = vec![0u8; (w as usize) * (h as usize)];
    let density = match &surface.warp {
        WarpKind::Quad(_) => 1,
        WarpKind::Bezier(_) => 20,
    };
    let Ok(mesh) = surface.warp.tessellate(density) else {
        return buf;
    };
    let wf = f64::from(w);
    let hf = f64::from(h);
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let p = [
            (mesh.positions[i0].x * wf, mesh.positions[i0].y * hf),
            (mesh.positions[i1].x * wf, mesh.positions[i1].y * hf),
            (mesh.positions[i2].x * wf, mesh.positions[i2].y * hf),
        ];
        let uvq = [mesh.texcoords[i0], mesh.texcoords[i1], mesh.texcoords[i2]];
        rasterize_mask_tri(&mut buf, w, h, p, uvq, &surface.masks);
    }
    buf
}

fn rasterize_mask_tri(
    buf: &mut [u8],
    w: u32,
    h: u32,
    p: [(f64, f64); 3],
    uvq: [[f64; 3]; 3],
    masks: &[Mask],
) {
    let area = edge_fn(p[0], p[1], p[2]);
    if area.abs() < 1e-6 {
        return;
    }
    let min_x = p
        .iter()
        .map(|v| v.0)
        .fold(f64::INFINITY, f64::min)
        .floor()
        .max(0.0) as i32;
    let max_x = p
        .iter()
        .map(|v| v.0)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil()
        .min(f64::from(w - 1)) as i32;
    let min_y = p
        .iter()
        .map(|v| v.1)
        .fold(f64::INFINITY, f64::min)
        .floor()
        .max(0.0) as i32;
    let max_y = p
        .iter()
        .map(|v| v.1)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil()
        .min(f64::from(h - 1)) as i32;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let pt = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let w0 = edge_fn(p[1], p[2], pt) / area;
            let w1 = edge_fn(p[2], p[0], pt) / area;
            let w2 = edge_fn(p[0], p[1], pt) / area;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let alpha = if masks.is_empty() {
                1.0
            } else {
                let q = w0 * uvq[0][2] + w1 * uvq[1][2] + w2 * uvq[2][2];
                if q.abs() < 1e-9 {
                    continue;
                }
                let u = (w0 * uvq[0][0] + w1 * uvq[1][0] + w2 * uvq[2][0]) / q;
                let v = (w0 * uvq[0][1] + w1 * uvq[1][1] + w2 * uvq[2][1]) / q;
                surface_mask_alpha(masks, Vec2::new(u, v))
            };
            let val = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            let idx = (y as u32 * w + x as u32) as usize;
            buf[idx] = buf[idx].max(val);
        }
    }
}

fn edge_fn(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
}

fn surface_mask_alpha(masks: &[Mask], uv: Vec2) -> f64 {
    let mut alpha = 1.0;
    for m in masks {
        alpha *= m.coverage(uv);
    }
    alpha.clamp(0.0, 1.0)
}

/// Renders `uv-guide.png` (`width, height, rgba`) with `0:TL 1:TR 2:BR 3:BL` corner markers,
/// interior perspective grids, and rectified flat texture dimensions per surface.
#[must_use]
pub fn render_uv_guide_rgba(project: &Project, manifest: &FilmKitManifest) -> (u32, u32, Vec<u8>) {
    let (w, h) = guide_canvas_size(manifest);
    let mut buf = solid_rgba(w, h, [10, 13, 19, 255]);
    draw_stage_grid(&mut buf, w, h, [24, 30, 42, 255]);

    for (idx, surf) in manifest.surfaces.iter().enumerate() {
        let rgb = PALETTE[idx % PALETTE.len()];
        let proj_surf = project.surface(&surf.id);
        draw_surface_uv_guide(&mut buf, w, h, surf, proj_surf, rgb);
    }
    (w, h, buf)
}

fn guide_canvas_size(manifest: &FilmKitManifest) -> (u32, u32) {
    let cw = f64::from(manifest.canvas_width.max(1));
    let ch = f64::from(manifest.canvas_height.max(1));
    let scale = (1920.0 / cw).min(1080.0 / ch).min(1.0);
    let w = (cw * scale).round().clamp(640.0, 1920.0) as u32;
    let h = (ch * scale).round().clamp(360.0, 1080.0) as u32;
    (w, h)
}

fn solid_rgba(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
    let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&color);
    }
    buf
}

fn draw_stage_grid(buf: &mut [u8], w: u32, h: u32, col: [u8; 4]) {
    for i in 1..8 {
        let gx = (w * i) / 8;
        let gy = (h * i) / 8;
        draw_line(buf, w, h, (gx as f32, 0.0), (gx as f32, h as f32), col);
        draw_line(buf, w, h, (0.0, gy as f32), (w as f32, gy as f32), col);
    }
    draw_line(buf, w, h, (0.0, 0.0), (w as f32 - 1.0, 0.0), col);
    draw_line(
        buf,
        w,
        h,
        (0.0, h as f32 - 1.0),
        (w as f32 - 1.0, h as f32 - 1.0),
        col,
    );
    draw_line(buf, w, h, (0.0, 0.0), (0.0, h as f32 - 1.0), col);
    draw_line(
        buf,
        w,
        h,
        (w as f32 - 1.0, 0.0),
        (w as f32 - 1.0, h as f32 - 1.0),
        col,
    );
}

fn draw_surface_uv_guide(
    buf: &mut [u8],
    w: u32,
    h: u32,
    surf: &FilmSurface,
    proj_surf: Option<&Surface>,
    rgb: [u8; 3],
) {
    let wf = w as f32;
    let hf = h as f32;
    let pts = surf.stage_corners_norm.map(|c| (c[0] * wf, c[1] * hf));
    fill_quad(buf, w, h, pts, [rgb[0], rgb[1], rgb[2], 32]);

    let grid_col = [rgb[0], rgb[1], rgb[2], 115];
    draw_perspective_grid(buf, w, h, surf, proj_surf, grid_col);

    let border = [rgb[0], rgb[1], rgb[2], 245];
    for i in 0..4 {
        let a = pts[i];
        let b = pts[(i + 1) % 4];
        draw_thick_line(buf, w, h, a, b, border);
        draw_dot(buf, w, h, a.0, a.1, 5, border);
    }

    let corner_tags = ["0:TL", "1:TR", "2:BR", "3:BL"];
    let cx = pts.iter().map(|p| p.0).sum::<f32>() * 0.25;
    let cy = pts.iter().map(|p| p.1).sum::<f32>() * 0.25;
    for (pt, tag) in pts.iter().zip(corner_tags) {
        let dx = cx - pt.0;
        let dy = cy - pt.1;
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let lx = (pt.0 + dx / len * 24.0).round() as i32;
        let ly = (pt.1 + dy / len * 14.0).round() as i32;
        draw_label_pill(buf, w, h, lx, ly, tag, border, [12, 16, 24, 220]);
    }

    let title = format!(
        "{} ({}x{})",
        surf.id, surf.recommended_tex_size[0], surf.recommended_tex_size[1]
    );
    draw_label_pill(
        buf,
        w,
        h,
        cx.round() as i32,
        cy.round() as i32,
        &title,
        [240, 244, 248, 255],
        [12, 16, 24, 225],
    );
}

fn draw_perspective_grid(
    buf: &mut [u8],
    w: u32,
    h: u32,
    surf: &FilmSurface,
    proj_surf: Option<&Surface>,
    col: [u8; 4],
) {
    let wf = f64::from(w);
    let hf = f64::from(h);
    let stage_pts = surf
        .stage_corners_norm
        .map(|c| Vec2::new(f64::from(c[0]), f64::from(c[1])));
    let homography = Homography::unit_square_to(stage_pts).ok();
    let eval_stage = |u: f64, v: f64| -> (f32, f32) {
        if let (Some(b), Some(out_rect)) = (
            proj_surf.and_then(|s| match &s.warp {
                WarpKind::Bezier(b) => Some(b),
                WarpKind::Quad(_) => None,
            }),
            surf.bezier.as_ref().map(|_| ()),
        ) {
            let () = out_rect;
            let p = b.evaluate(u, v);
            let mapped = if let Some(hg) = &homography {
                // Use corner homography fallback if no direct rect; Bezier stage points:
                let _ = hg;
                eval_bezier_stage(surf, u, v).unwrap_or(p)
            } else {
                p
            };
            return ((mapped.x * wf) as f32, (mapped.y * hf) as f32);
        }
        if let Some(hg) = &homography {
            if let Some(p) = hg.map(Vec2::new(u, v)) {
                return ((p.x * wf) as f32, (p.y * hf) as f32);
            }
        }
        let top_x = stage_pts[0].x + (stage_pts[1].x - stage_pts[0].x) * u;
        let top_y = stage_pts[0].y + (stage_pts[1].y - stage_pts[0].y) * u;
        let bot_x = stage_pts[3].x + (stage_pts[2].x - stage_pts[3].x) * u;
        let bot_y = stage_pts[3].y + (stage_pts[2].y - stage_pts[3].y) * u;
        (
            ((top_x + (bot_x - top_x) * v) * wf) as f32,
            ((top_y + (bot_y - top_y) * v) * hf) as f32,
        )
    };

    let subs = 8;
    let segs = 16;
    for i in 1..subs {
        let f = f64::from(i) / f64::from(subs);
        for s in 0..segs {
            let t0 = f64::from(s) / f64::from(segs);
            let t1 = f64::from(s + 1) / f64::from(segs);
            draw_line(buf, w, h, eval_stage(f, t0), eval_stage(f, t1), col);
            draw_line(buf, w, h, eval_stage(t0, f), eval_stage(t1, f), col);
        }
    }
}

fn eval_bezier_stage(surf: &FilmSurface, u: f64, v: f64) -> Option<Vec2> {
    let bz = surf.bezier.as_ref()?;
    let gw = (3 * bz.cols + 1) as usize;
    let gh = (3 * bz.rows + 1) as usize;
    if bz.stage_control_points_norm.len() != gw * gh || bz.cols == 0 || bz.rows == 0 {
        return None;
    }
    let u = u.clamp(0.0, 1.0) * f64::from(bz.cols);
    let v = v.clamp(0.0, 1.0) * f64::from(bz.rows);
    let ci = (u.floor() as u32).min(bz.cols - 1);
    let rj = (v.floor() as u32).min(bz.rows - 1);
    let lu = u - f64::from(ci);
    let lv = v - f64::from(rj);
    let bu = bernstein3(lu);
    let bv = bernstein3(lv);
    let mut sum = Vec2::new(0.0, 0.0);
    for (dj, wv) in bv.iter().enumerate() {
        for (di, wu) in bu.iter().enumerate() {
            let gx = (3 * ci as usize) + di;
            let gy = (3 * rj as usize) + dj;
            let pt = bz.stage_control_points_norm[gy * gw + gx];
            let weight = wu * wv;
            sum.x += f64::from(pt[0]) * weight;
            sum.y += f64::from(pt[1]) * weight;
        }
    }
    Some(sum)
}

fn bernstein3(t: f64) -> [f64; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
}

/// Renders `room-backdrop.png` (`width, height, rgba`): darkened projector-space room scan
/// (`photo.png` or `camera_preview` fallback) with subtle architectural outlines and zero
/// camera device metadata.
#[must_use]
pub fn render_room_backdrop_rgba(
    project: &Project,
    manifest: &FilmKitManifest,
    scans: &HashMap<String, &ScanData, impl std::hash::BuildHasher>,
) -> (u32, u32, Vec<u8>) {
    let _ = project;
    let (w, h) = guide_canvas_size(manifest);
    let mut buf = solid_rgba(w, h, [8, 10, 14, 255]);

    for out in &manifest.outputs {
        let Some(scan) = scans.get(&out.id) else {
            continue;
        };
        let src = if !scan.photo.data.is_empty() && scan.photo.width > 0 && scan.photo.height > 0 {
            Some(&scan.photo)
        } else {
            scan.camera_preview.as_deref()
        };
        let Some(img) = src else {
            continue;
        };
        blit_darkened_rect(&mut buf, w, h, out.stage_rect, img, 0.38);
    }

    let wf = w as f32;
    let hf = h as f32;
    for feat in &manifest.room_features {
        let col = if feat.keep_dark {
            [210, 90, 90, 110]
        } else {
            [120, 190, 220, 90]
        };
        let pts: Vec<(f32, f32)> = feat
            .outline_flat
            .chunks_exact(2)
            .map(|c| (c[0] * wf, c[1] * hf))
            .collect();
        for pair in pts.windows(2) {
            draw_line(&mut buf, w, h, pair[0], pair[1], col);
        }
        if pts.len() >= 3 {
            draw_line(&mut buf, w, h, pts[pts.len() - 1], pts[0], col);
        }
    }

    for surf in &manifest.surfaces {
        let pts = surf.stage_corners_norm.map(|c| (c[0] * wf, c[1] * hf));
        for i in 0..4 {
            draw_line(
                &mut buf,
                w,
                h,
                pts[i],
                pts[(i + 1) % 4],
                [180, 200, 220, 95],
            );
        }
    }
    (w, h, buf)
}

fn blit_darkened_rect(
    dst: &mut [u8],
    dst_w: u32,
    dst_h: u32,
    rect: [f32; 4],
    src: &lumap_vision::Rgba,
    gain: f32,
) {
    if src.width == 0 || src.height == 0 || src.data.is_empty() {
        return;
    }
    let x0 = ((rect[0] * dst_w as f32).round() as i32).clamp(0, dst_w as i32);
    let y0 = ((rect[1] * dst_h as f32).round() as i32).clamp(0, dst_h as i32);
    let x1 = (((rect[0] + rect[2]) * dst_w as f32).round() as i32).clamp(0, dst_w as i32);
    let y1 = (((rect[1] + rect[3]) * dst_h as f32).round() as i32).clamp(0, dst_h as i32);
    let rw = (x1 - x0).max(1) as f32;
    let rh = (y1 - y0).max(1) as f32;
    for y in y0..y1 {
        let sy = ((((y - y0) as f32 + 0.5) / rh) * src.height as f32)
            .floor()
            .clamp(0.0, (src.height - 1) as f32) as u32;
        for x in x0..x1 {
            let sx = ((((x - x0) as f32 + 0.5) / rw) * src.width as f32)
                .floor()
                .clamp(0.0, (src.width - 1) as f32) as u32;
            let s_idx = ((sy * src.width + sx) * 4) as usize;
            let d_idx = ((y as u32 * dst_w + x as u32) * 4) as usize;
            if s_idx + 3 < src.data.len() && d_idx + 3 < dst.len() {
                for c in 0..3 {
                    dst[d_idx + c] = (f32::from(src.data[s_idx + c]) * gain)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
                dst[d_idx + 3] = 255;
            }
        }
    }
}

fn draw_thick_line(buf: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), col: [u8; 4]) {
    draw_line(buf, w, h, a, b, col);
    draw_line(buf, w, h, (a.0 + 1.0, a.1), (b.0 + 1.0, b.1), col);
    draw_line(buf, w, h, (a.0, a.1 + 1.0), (b.0, b.1 + 1.0), col);
}

fn draw_line(buf: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), rgba: [u8; 4]) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        blend_pixel(
            buf,
            w,
            h,
            (a.0 + dx * t).round() as i32,
            (a.1 + dy * t).round() as i32,
            rgba,
        );
    }
}

fn draw_dot(buf: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, r: i32, rgba: [u8; 4]) {
    let (cx, cy) = (cx.round() as i32, cy.round() as i32);
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                blend_pixel(buf, w, h, cx + dx, cy + dy, rgba);
            }
        }
    }
}

fn fill_quad(buf: &mut [u8], w: u32, h: u32, pts: [(f32, f32); 4], rgba: [u8; 4]) {
    let min_x = pts
        .iter()
        .map(|p| p.0)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as i32;
    let max_x = pts
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min((w - 1) as f32) as i32;
    let min_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as i32;
    let max_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min((h - 1) as f32) as i32;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            if point_in_tri(p, pts[0], pts[1], pts[2]) || point_in_tri(p, pts[0], pts[2], pts[3]) {
                blend_pixel(buf, w, h, x, y, rgba);
            }
        }
    }
}

fn point_in_tri(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };
    let d1 = sign(p, a, b);
    let d2 = sign(p, b, c);
    let d3 = sign(p, c, a);
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

fn blend_pixel(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let idx = ((y as u32 * w + x as u32) * 4) as usize;
    let a = f32::from(rgba[3]) / 255.0;
    let inv = 1.0 - a;
    for c in 0..3 {
        buf[idx + c] = (f32::from(buf[idx + c]) * inv + f32::from(rgba[c]) * a)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    buf[idx + 3] = 255;
}

fn draw_label_pill(
    buf: &mut [u8],
    w: u32,
    h: u32,
    cx: i32,
    cy: i32,
    text: &str,
    fg: [u8; 4],
    bg: [u8; 4],
) {
    let scale = 2i32;
    let char_w = 4 * scale;
    let tw = (text.chars().count() as i32) * char_w;
    let th = 5 * scale;
    let pad_x = 5;
    let pad_y = 3;
    let x0 = (cx - tw / 2 - pad_x).clamp(2, (w as i32 - tw - 2 * pad_x - 2).max(2));
    let y0 = (cy - th / 2 - pad_y).clamp(2, (h as i32 - th - 2 * pad_y - 2).max(2));
    for py in y0..=(y0 + th + 2 * pad_y) {
        for px in x0..=(x0 + tw + 2 * pad_x) {
            blend_pixel(buf, w, h, px, py, bg);
        }
    }
    let tx = x0 + pad_x;
    let ty = y0 + pad_y;
    for (idx, ch) in text.chars().enumerate() {
        let gx = tx + (idx as i32) * char_w;
        let glyph = glyph_3x5(ch);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            blend_pixel(
                                buf,
                                w,
                                h,
                                gx + col * scale + sx,
                                ty + (row as i32) * scale + sy,
                                fg,
                            );
                        }
                    }
                }
            }
        }
    }
}

const fn glyph_3x5(ch: char) -> [u8; 5] {
    match ch.to_ascii_uppercase() {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b111, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b110],
        '-' | '_' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '(' => [0b001, 0b010, 0b010, 0b010, 0b001],
        ')' => [0b100, 0b010, 0b010, 0b010, 0b100],
        _ => [0b000; 5],
    }
}
