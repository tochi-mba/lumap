//! Renders the live aiming wall image: swapping patchwork squares with steady signal-colored
//! dots on seen squares, empty rings on unseen/dark squares, a large camera-perspective arrow
//! with at most four words, a signal border on **Got it**, or the large prompt when nothing is
//! seen.

use super::aim::{AimArrow, AimGuide, AimKind, RING_RGBA, SIGNAL_RGBA};
use super::{Patchwork, Square, COLS, ROWS, SQUARES};
use crate::letters::glyph;
use crate::Rgba;

const DARK_BACK: [u8; 4] = [10, 14, 11, 235];
const DARK_EDGE: [u8; 4] = [14, 18, 15, 255];
const TEXT_WHITE: [u8; 4] = [244, 247, 240, 255];

/// Renders the patchwork at `state` and `level` (`0..=255`) with `guide` overlaid for the wall.
#[must_use]
pub fn render_aim(
    patchwork: &Patchwork,
    state: f64,
    level: u8,
    guide: Option<&AimGuide>,
    width: u32,
    height: u32,
) -> Rgba {
    let w = width.max(1);
    let h = height.max(1);
    let grey = patchwork.render(state, level, w, h);
    let mut out = Rgba::new(w, h);
    for (i, &g) in grey.data.iter().enumerate() {
        let idx = i * 4;
        out.data[idx..idx + 4].copy_from_slice(&[g, g, g, 255]);
    }
    let Some(guide) = guide else {
        return out;
    };
    if let Some(squares) = guide.squares {
        draw_square_markers(&mut out, &squares);
    }
    if guide.border_signal {
        let thick = ((w.min(h) as f32 * 0.035).round() as u32).clamp(4, 24);
        draw_border(&mut out, thick, SIGNAL_RGBA);
    }
    match guide.kind {
        AimKind::Searching => {}
        AimKind::NoSignal => draw_no_signal_banner(&mut out),
        AimKind::GotIt => draw_banner(&mut out, guide.arrow, &guide.words, SIGNAL_RGBA),
        AimKind::Moving | AimKind::Guided | AimKind::Unsure => {
            draw_banner(&mut out, guide.arrow, &guide.words, TEXT_WHITE);
        }
    }
    out
}

fn draw_square_markers(out: &mut Rgba, squares: &[Square; SQUARES]) {
    let (w, h) = (f32::from(out.width as u16), f32::from(out.height as u16));
    let cell_w = w / COLS as f32;
    let cell_h = h / ROWS as f32;
    let cell_min = cell_w.min(cell_h);
    let r_dot = (cell_min * 0.16).max(4.0);
    let r_ring_out = (cell_min * 0.19).max(5.0);
    let r_ring_in = (cell_min * 0.11).max(2.5);
    for (idx, &sq) in squares.iter().enumerate() {
        let col = (idx % COLS) as f32 + 0.5;
        let row = (idx / COLS) as f32 + 0.5;
        let (cx, cy) = (col * cell_w, row * cell_h);
        match sq {
            Square::Seen => {
                fill_circle(out, (cx, cy), r_dot + 2.0, DARK_EDGE);
                fill_circle(out, (cx, cy), r_dot, SIGNAL_RGBA);
            }
            Square::OutOfView | Square::Dark => {
                stroke_ring(out, (cx, cy), r_ring_in - 1.5, r_ring_out + 1.5, DARK_EDGE);
                stroke_ring(out, (cx, cy), r_ring_in, r_ring_out, RING_RGBA);
            }
        }
    }
}

fn draw_no_signal_banner(out: &mut Rgba) {
    let (w, h) = (out.width as i32, out.height as i32);
    let box_w = (w * 78 / 100).max(80);
    let box_h = (h * 34 / 100).max(40);
    let x0 = (w - box_w) / 2;
    let y0 = (h - box_h) / 2;
    fill_rect(out, x0, y0, box_w, box_h, DARK_BACK);
    stroke_rect(out, x0, y0, box_w, box_h, 3, TEXT_WHITE);
    let l1 = "CAN YOU READ THIS?";
    let l2 = "THEN TURN THE CAMERA TOWARDS IT.";
    let scale = ((box_w / (l2.len() as i32 * 6)).min(box_h / 20)).clamp(1, 8);
    draw_centered_text(out, l1, w / 2, y0 + box_h * 34 / 100, scale, SIGNAL_RGBA);
    draw_centered_text(out, l2, w / 2, y0 + box_h * 68 / 100, scale, TEXT_WHITE);
}

fn draw_banner(out: &mut Rgba, arrow: AimArrow, words: &str, accent: [u8; 4]) {
    if words.is_empty() && arrow == AimArrow::None {
        return;
    }
    let (w, h) = (out.width as i32, out.height as i32);
    let box_w = (w * 52 / 100).max(64);
    let box_h = if arrow == AimArrow::None {
        (h * 18 / 100).max(28)
    } else {
        (h * 28 / 100).max(44)
    };
    let x0 = (w - box_w) / 2;
    let y0 = (h - box_h) / 2;
    fill_rect(out, x0, y0, box_w, box_h, DARK_BACK);
    stroke_rect(out, x0, y0, box_w, box_h, 3, accent);
    let text_y = if arrow == AimArrow::None {
        y0 + box_h / 2
    } else {
        let arrow_r = (box_h * 24 / 100).max(8) as f32;
        draw_arrow(
            out,
            (w as f32 * 0.5, y0 as f32 + box_h as f32 * 0.36),
            arrow_r,
            arrow,
            accent,
        );
        y0 + box_h * 76 / 100
    };
    let upper = words.to_ascii_uppercase();
    let max_chars = upper.len().max(1) as i32;
    let scale = ((box_w * 85 / 100 / (max_chars * 6)).min(box_h / 12)).clamp(1, 8);
    draw_centered_text(out, &upper, w / 2, text_y, scale, accent);
}

fn draw_arrow(out: &mut Rgba, center: (f32, f32), r: f32, arrow: AimArrow, color: [u8; 4]) {
    let (cx, cy) = center;
    let stroke = (r * 0.24).max(2.0);
    match arrow {
        AimArrow::None => {}
        AimArrow::Left => {
            draw_thick_line(out, (cx + r, cy), (cx - r * 0.55, cy), stroke, color);
            fill_triangle(
                out,
                (cx - r, cy),
                (cx - r * 0.2, cy - r * 0.72),
                (cx - r * 0.2, cy + r * 0.72),
                color,
            );
        }
        AimArrow::Right => {
            draw_thick_line(out, (cx - r, cy), (cx + r * 0.55, cy), stroke, color);
            fill_triangle(
                out,
                (cx + r, cy),
                (cx + r * 0.2, cy - r * 0.72),
                (cx + r * 0.2, cy + r * 0.72),
                color,
            );
        }
        AimArrow::Up => {
            draw_thick_line(out, (cx, cy + r), (cx, cy - r * 0.55), stroke, color);
            fill_triangle(
                out,
                (cx, cy - r),
                (cx - r * 0.72, cy - r * 0.2),
                (cx + r * 0.72, cy - r * 0.2),
                color,
            );
        }
        AimArrow::Down => {
            draw_thick_line(out, (cx, cy - r), (cx, cy + r * 0.55), stroke, color);
            fill_triangle(
                out,
                (cx, cy + r),
                (cx - r * 0.72, cy + r * 0.2),
                (cx + r * 0.72, cy + r * 0.2),
                color,
            );
        }
        AimArrow::Back => {
            let gap = r * 0.35;
            draw_thick_line(out, (cx - gap, cy), (cx - r, cy), stroke * 0.85, color);
            fill_triangle(
                out,
                (cx - r * 1.15, cy),
                (cx - r * 0.65, cy - r * 0.45),
                (cx - r * 0.65, cy + r * 0.45),
                color,
            );
            draw_thick_line(out, (cx + gap, cy), (cx + r, cy), stroke * 0.85, color);
            fill_triangle(
                out,
                (cx + r * 1.15, cy),
                (cx + r * 0.65, cy - r * 0.45),
                (cx + r * 0.65, cy + r * 0.45),
                color,
            );
        }
    }
}

fn draw_centered_text(out: &mut Rgba, text: &str, cx: i32, cy: i32, scale: i32, color: [u8; 4]) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }
    let advance = 6 * scale;
    let total_w = chars.len() as i32 * advance - scale;
    let start_x = cx - total_w / 2;
    let start_y = cy - (7 * scale) / 2;
    for (idx, c) in chars.iter().enumerate() {
        let Some(rows) = glyph(*c) else { continue };
        let gx = start_x + idx as i32 * advance;
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 != 0 {
                    fill_rect(
                        out,
                        gx + col * scale,
                        start_y + row as i32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
    }
}

fn draw_border(out: &mut Rgba, thick: u32, color: [u8; 4]) {
    let (w, h) = (out.width as i32, out.height as i32);
    let t = thick as i32;
    fill_rect(out, 0, 0, w, t, color);
    fill_rect(out, 0, h - t, w, t, color);
    fill_rect(out, 0, 0, t, h, color);
    fill_rect(out, w - t, 0, t, h, color);
}

fn fill_rect(out: &mut Rgba, x0: i32, y0: i32, w: i32, h: i32, color: [u8; 4]) {
    let x_start = x0.max(0) as u32;
    let y_start = y0.max(0) as u32;
    let x_end = (x0 + w).min(out.width as i32).max(0) as u32;
    let y_end = (y0 + h).min(out.height as i32).max(0) as u32;
    for y in y_start..y_end {
        for x in x_start..x_end {
            blend_px(out, x, y, color);
        }
    }
}

fn stroke_rect(out: &mut Rgba, x0: i32, y0: i32, w: i32, h: i32, t: i32, color: [u8; 4]) {
    fill_rect(out, x0, y0, w, t, color);
    fill_rect(out, x0, y0 + h - t, w, t, color);
    fill_rect(out, x0, y0, t, h, color);
    fill_rect(out, x0 + w - t, y0, t, h, color);
}

fn fill_circle(out: &mut Rgba, (cx, cy): (f32, f32), r: f32, color: [u8; 4]) {
    let r2 = r * r;
    let x0 = (cx - r).floor().max(0.0) as u32;
    let y0 = (cy - r).floor().max(0.0) as u32;
    let x1 = ((cx + r).ceil() as u32).min(out.width);
    let y1 = ((cy + r).ceil() as u32).min(out.height);
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= r2 {
                blend_px(out, x, y, color);
            }
        }
    }
}

fn stroke_ring(out: &mut Rgba, (cx, cy): (f32, f32), r_in: f32, r_out: f32, color: [u8; 4]) {
    let (r_in2, r_out2) = (r_in.max(0.0).powi(2), r_out.max(0.0).powi(2));
    let x0 = (cx - r_out).floor().max(0.0) as u32;
    let y0 = (cy - r_out).floor().max(0.0) as u32;
    let x1 = ((cx + r_out).ceil() as u32).min(out.width);
    let y1 = ((cy + r_out).ceil() as u32).min(out.height);
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let d2 = dx * dx + dy * dy;
            if d2 >= r_in2 && d2 <= r_out2 {
                blend_px(out, x, y, color);
            }
        }
    }
}

fn draw_thick_line(
    out: &mut Rgba,
    (x0, y0): (f32, f32),
    (x1, y1): (f32, f32),
    thick: f32,
    color: [u8; 4],
) {
    let half = thick * 0.5;
    let min_x = x0.min(x1) - half;
    let max_x = x0.max(x1) + half;
    let min_y = y0.min(y1) - half;
    let max_y = y0.max(y1) + half;
    let (vx, vy) = (x1 - x0, y1 - y0);
    let len2 = (vx * vx + vy * vy).max(1e-6);
    for y in (min_y.floor().max(0.0) as u32)..((max_y.ceil() as u32).min(out.height)) {
        for x in (min_x.floor().max(0.0) as u32)..((max_x.ceil() as u32).min(out.width)) {
            let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
            let t = ((px * vx + py * vy) / len2).clamp(0.0, 1.0);
            let dist = (px - vx * t).hypot(py - vy * t);
            if dist <= half {
                blend_px(out, x, y, color);
            }
        }
    }
}

fn fill_triangle(out: &mut Rgba, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: [u8; 4]) {
    let min_x = a.0.min(b.0).min(c.0).floor().max(0.0) as u32;
    let min_y = a.1.min(b.1).min(c.1).floor().max(0.0) as u32;
    let max_x = (a.0.max(b.0).max(c.0).ceil() as u32).min(out.width);
    let max_y = (a.1.max(b.1).max(c.1).ceil() as u32).min(out.height);
    let edge = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
        (r.0 - p.0) * (q.1 - p.1) - (r.1 - p.1) * (q.0 - p.0)
    };
    for y in min_y..max_y {
        for x in min_x..max_x {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let (e0, e1, e2) = (edge(a, b, p), edge(b, c, p), edge(c, a, p));
            let pos = e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0;
            let neg = e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0;
            if pos || neg {
                blend_px(out, x, y, color);
            }
        }
    }
}

fn blend_px(out: &mut Rgba, x: u32, y: u32, src: [u8; 4]) {
    let a = u16::from(src[3]);
    if a == 255 {
        out.set(x, y, src);
        return;
    }
    if a == 0 {
        return;
    }
    let dst = out.get(x, y);
    let inv = 255 - a;
    out.set(
        x,
        y,
        [
            ((u16::from(src[0]) * a + u16::from(dst[0]) * inv) / 255) as u8,
            ((u16::from(src[1]) * a + u16::from(dst[1]) * inv) / 255) as u8,
            ((u16::from(src[2]) * a + u16::from(dst[2]) * inv) / 255) as u8,
            255,
        ],
    );
}
