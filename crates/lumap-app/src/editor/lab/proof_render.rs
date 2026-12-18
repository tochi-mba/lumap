//! Visual proof sheet rendering: side-by-side "meant" vs "camera saw" panels with colour-coded
//! surface outlines and worst-first marks drawn via [`lumap_vision::letters::glyph`].

use super::proof::{ProofMarkKind, SceneCapture, SurfaceMark};
use lumap_core::geom::Vec2;
use lumap_vision::Rgba;

const BG: [u8; 4] = [14, 17, 23, 255];
const CARD_BG: [u8; 4] = [22, 26, 35, 255];
const BORDER: [u8; 4] = [48, 56, 72, 255];
const ACCENT: [u8; 4] = [215, 255, 63, 255];
const TEXT: [u8; 4] = [236, 240, 248, 255];
const MUTED: [u8; 4] = [152, 162, 182, 255];
const RED: [u8; 4] = [235, 78, 78, 255];
const AMBER: [u8; 4] = [245, 182, 56, 255];
const GREEN: [u8; 4] = [78, 212, 126, 255];
const CYAN: [u8; 4] = [96, 210, 245, 255];

const PANEL_W: u32 = 320;
const PANEL_H: u32 = 180;
const MARKS_W: u32 = 340;
const PAD: u32 = 16;
const HEADER_H: u32 = 58;
const SCENE_HDR_H: u32 = 28;
const ROW_GAP: u32 = 14;

/// Renders all captured scenes into a single visual proof sheet [`Rgba`] image.
#[must_use]
pub fn render_proof_sheet(
    captures: &[SceneCapture],
    warnings: &[String],
    mode_label: &str,
) -> Rgba {
    let sheet_w = PAD * 4 + PANEL_W * 2 + MARKS_W;
    let warn_h = if warnings.is_empty() { 0 } else { 26 };
    let row_h = SCENE_HDR_H + PANEL_H + PAD * 2;
    let rows = captures.len().max(1) as u32;
    let sheet_h = HEADER_H + warn_h + rows * (row_h + ROW_GAP) + PAD;
    let mut img = Rgba::from_fn(sheet_w, sheet_h, |_, _| BG);

    // Header bar.
    fill_rect(&mut img, 0, 0, sheet_w, HEADER_H, CARD_BG);
    fill_rect(&mut img, 0, 0, 6, HEADER_H, ACCENT);
    draw_text(&mut img, 18, 12, 2, "LUMAP PROOF SHEET", TEXT);
    let issues: usize = captures
        .iter()
        .flat_map(|c| &c.marks)
        .filter(|m| m.mark != ProofMarkKind::Ok)
        .count();
    let verdict = if issues == 0 {
        format!(
            "{} SCENE{} - {} - ALL GOOD",
            captures.len(),
            if captures.len() == 1 { "" } else { "S" },
            mode_label
        )
    } else {
        format!(
            "{} SCENE{} - {} - {} ISSUE{}",
            captures.len(),
            if captures.len() == 1 { "" } else { "S" },
            mode_label,
            issues,
            if issues == 1 { "" } else { "S" }
        )
    };
    let verdict_col = if issues == 0 { GREEN } else { AMBER };
    draw_text(&mut img, 18, 34, 1, &verdict, verdict_col);

    if let Some(first_warn) = warnings.first() {
        let y = HEADER_H + 6;
        draw_text(&mut img, PAD, y, 1, first_warn, AMBER);
    }

    for (idx, cap) in captures.iter().enumerate() {
        let y0 = HEADER_H + warn_h + PAD + idx as u32 * (row_h + ROW_GAP);
        draw_scene_row(&mut img, PAD, y0, sheet_w - PAD * 2, row_h, cap);
    }
    if captures.is_empty() {
        draw_text(
            &mut img,
            PAD + 8,
            HEADER_H + 24,
            2,
            "NO SCENES CAPTURED",
            MUTED,
        );
    }
    img
}

fn draw_scene_row(img: &mut Rgba, x0: u32, y0: u32, w: u32, h: u32, cap: &SceneCapture) {
    fill_rect(img, x0, y0, w, h, CARD_BG);
    stroke_rect(img, x0, y0, w, h, BORDER);

    let title = format!(
        "SCENE {}: {} ({})",
        cap.index + 1,
        cap.cue_name,
        cap.projector
    );
    draw_text(img, x0 + 12, y0 + 8, 1, &title, TEXT);
    let scan_tag = if cap.scan_available {
        "SCANNED"
    } else {
        "PHOTOS ONLY"
    };
    draw_text(
        img,
        x0 + w.saturating_sub(110),
        y0 + 8,
        1,
        scan_tag,
        if cap.scan_available { CYAN } else { AMBER },
    );

    let py = y0 + SCENE_HDR_H;
    let meant_x = x0 + 10;
    let cam_x = meant_x + PANEL_W + PAD;
    let marks_x = cam_x + PANEL_W + PAD;

    draw_text(img, meant_x, py, 1, "MEANT", MUTED);
    draw_text(img, cam_x, py, 1, "CAMERA SAW", MUTED);
    draw_text(img, marks_x, py, 1, "MARKS (WORST FIRST)", MUTED);

    let img_y = py + 12;
    blit_scaled(img, meant_x, img_y, PANEL_W, PANEL_H, &cap.meant_image);
    blit_scaled(img, cam_x, img_y, PANEL_W, PANEL_H, &cap.captured_image);
    stroke_rect(img, meant_x, img_y, PANEL_W, PANEL_H, BORDER);
    stroke_rect(img, cam_x, img_y, PANEL_W, PANEL_H, BORDER);

    // Draw surface outlines on both panels.
    let (cw, ch) = (
        f64::from(cap.captured_image.width.max(1)),
        f64::from(cap.captured_image.height.max(1)),
    );
    for mark in &cap.marks {
        if mark.camera_outline.len() >= 3 {
            let colour = mark_colour(mark.mark);
            let pts_meant: Vec<Vec2> = mark
                .camera_outline
                .iter()
                .map(|[x, y]| {
                    Vec2::new(
                        f64::from(meant_x) + (*x / cw) * f64::from(PANEL_W),
                        f64::from(img_y) + (*y / ch) * f64::from(PANEL_H),
                    )
                })
                .collect();
            let pts_cam: Vec<Vec2> = mark
                .camera_outline
                .iter()
                .map(|[x, y]| {
                    Vec2::new(
                        f64::from(cam_x) + (*x / cw) * f64::from(PANEL_W),
                        f64::from(img_y) + (*y / ch) * f64::from(PANEL_H),
                    )
                })
                .collect();
            draw_polyline(img, &pts_meant, true, CYAN);
            draw_polyline(img, &pts_cam, true, colour);
        }
    }

    draw_marks_list(img, marks_x, img_y, MARKS_W - 12, PANEL_H, &cap.marks);
}

fn draw_marks_list(img: &mut Rgba, x0: u32, y0: u32, w: u32, h: u32, marks: &[SurfaceMark]) {
    fill_rect(img, x0, y0, w, h, BG);
    stroke_rect(img, x0, y0, w, h, BORDER);
    if marks.is_empty() {
        draw_text(img, x0 + 8, y0 + 10, 1, "NO SURFACES ON PROJECTOR", MUTED);
        return;
    }
    let row_step = 34u32;
    let max_rows = (h / row_step).max(1) as usize;
    for (i, mark) in marks.iter().take(max_rows).enumerate() {
        let ry = y0 + 6 + i as u32 * row_step;
        let col = mark_colour(mark.mark);
        fill_rect(img, x0 + 6, ry + 2, 6, 22, col);
        let headline = format!("{} - {}", mark.surface, mark.mark.short_label());
        draw_text(img, x0 + 18, ry + 2, 1, &headline, col);
        draw_text(img, x0 + 18, ry + 14, 1, &mark.summary, TEXT);
    }
}

fn mark_colour(kind: ProofMarkKind) -> [u8; 4] {
    match kind {
        ProofMarkKind::NothingArrived | ProofMarkKind::CutOff => RED,
        ProofMarkKind::OffEdge | ProofMarkKind::TooBright | ProofMarkKind::TooDim => AMBER,
        ProofMarkKind::Ok => GREEN,
    }
}

/// Encodes an [`Rgba`] buffer into PNG bytes.
pub fn encode_png(img: &Rgba) -> Result<Vec<u8>, String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};
    let expected = img.width as usize * img.height as usize * 4;
    if img.width == 0 || img.height == 0 || img.data.len() != expected {
        return Err("proof sheet image has invalid dimensions".into());
    }
    let mut bytes = Vec::with_capacity(expected / 3 + 512);
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Sub)
        .write_image(&img.data, img.width, img.height, ExtendedColorType::Rgba8)
        .map_err(|e| format!("failed to encode proof sheet PNG: {e}"))?;
    Ok(bytes)
}

fn blit_scaled(dst: &mut Rgba, x0: u32, y0: u32, w: u32, h: u32, src: &Rgba) {
    if src.width == 0 || src.height == 0 {
        fill_rect(dst, x0, y0, w, h, [0, 0, 0, 255]);
        return;
    }
    for dy in 0..h {
        let sy = ((u64::from(dy) * u64::from(src.height)) / u64::from(h.max(1)))
            .min(u64::from(src.height - 1)) as u32;
        for dx in 0..w {
            let sx = ((u64::from(dx) * u64::from(src.width)) / u64::from(w.max(1)))
                .min(u64::from(src.width - 1)) as u32;
            let px = src.get(sx, sy);
            let tx = x0 + dx;
            let ty = y0 + dy;
            if tx < dst.width && ty < dst.height {
                dst.set(tx, ty, [px[0], px[1], px[2], 255]);
            }
        }
    }
}

fn fill_rect(img: &mut Rgba, x0: u32, y0: u32, w: u32, h: u32, c: [u8; 4]) {
    let x1 = (x0 + w).min(img.width);
    let y1 = (y0 + h).min(img.height);
    for y in y0.min(img.height)..y1 {
        for x in x0.min(img.width)..x1 {
            img.set(x, y, c);
        }
    }
}

fn stroke_rect(img: &mut Rgba, x0: u32, y0: u32, w: u32, h: u32, c: [u8; 4]) {
    if w == 0 || h == 0 {
        return;
    }
    let x1 = (x0 + w - 1).min(img.width.saturating_sub(1));
    let y1 = (y0 + h - 1).min(img.height.saturating_sub(1));
    for x in x0.min(img.width)..=x1 {
        if y0 < img.height {
            img.set(x, y0, c);
        }
        if y1 < img.height {
            img.set(x, y1, c);
        }
    }
    for y in y0.min(img.height)..=y1 {
        if x0 < img.width {
            img.set(x0, y, c);
        }
        if x1 < img.width {
            img.set(x1, y, c);
        }
    }
}

fn draw_polyline(img: &mut Rgba, points: &[Vec2], closed: bool, c: [u8; 4]) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let steps = (a.distance(b).ceil() as usize).max(1);
        for k in 0..=steps {
            let p = a.lerp(b, k as f64 / steps as f64);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
                let x = p.x.round() as i64 + dx;
                let y = p.y.round() as i64 + dy;
                if x >= 0 && y >= 0 && (x as u32) < img.width && (y as u32) < img.height {
                    img.set(x as u32, y as u32, c);
                }
            }
        }
    }
}

fn draw_text(img: &mut Rgba, x0: u32, y0: u32, scale: u32, text: &str, c: [u8; 4]) {
    let scale = scale.max(1);
    let mut cx = x0;
    for ch in text.chars().take(48) {
        if let Some(rows) = lumap_vision::letters::glyph(ch) {
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..5u32 {
                    if (bits & (16 >> rx)) != 0 {
                        fill_rect(
                            img,
                            cx + rx * scale,
                            y0 + ry as u32 * scale,
                            scale,
                            scale,
                            c,
                        );
                    }
                }
            }
        }
        cx += 6 * scale;
        if cx + 6 * scale >= img.width {
            break;
        }
    }
}
