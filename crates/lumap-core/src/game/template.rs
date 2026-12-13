//! Stage reference template PNG/RGBA rasterizer.

use super::StageKit;

/// Renders a dark blueprint preview image (`width`, `height`, RGBA8 bytes) of `kit` so game
/// developers can import `stage_template.png` as a level-design overlay.
#[must_use]
pub fn render_stage_template_rgba(kit: &StageKit) -> (u32, u32, Vec<u8>) {
    let target_w = kit.canvas_width.clamp(640, 1920);
    let aspect = f64::from(kit.canvas_height.max(1)) / f64::from(kit.canvas_width.max(1));
    let target_h = ((f64::from(target_w) * aspect).round() as u32).clamp(360, 1280);
    let mut buf = vec![0u8; (target_w * target_h * 4) as usize];
    // Background: #0E1117.
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&[14, 17, 23, 255]);
    }
    // Subtle 8x8 grid: #1C222D.
    let grid_col = [28, 34, 45, 255];
    for i in 1..8 {
        let gx = (target_w * i) / 8;
        let gy = (target_h * i) / 8;
        draw_line(
            &mut buf,
            target_w,
            target_h,
            (gx as f32, 0.0),
            (gx as f32, target_h as f32),
            grid_col,
        );
        draw_line(
            &mut buf,
            target_w,
            target_h,
            (0.0, gy as f32),
            (target_w as f32, gy as f32),
            grid_col,
        );
    }
    let wf = target_w as f32;
    let hf = target_h as f32;
    let signal = [232, 111, 44, 255];
    let fill = [232, 111, 44, 38];
    let text_col = [236, 240, 245, 255];
    for s in &kit.surfaces {
        let pts = s.corners.map(|c| (c[0] * wf, c[1] * hf));
        fill_quad(&mut buf, target_w, target_h, pts, fill);
        for i in 0..4 {
            let a = pts[i];
            let b = pts[(i + 1) % 4];
            draw_line(&mut buf, target_w, target_h, a, b, signal);
            draw_line(
                &mut buf,
                target_w,
                target_h,
                (a.0 + 1.0, a.1),
                (b.0 + 1.0, b.1),
                signal,
            );
            draw_dot(&mut buf, target_w, target_h, a.0, a.1, 4, signal);
        }
        let cx = ((s.bounds[0] + s.bounds[2] * 0.5) * wf) as i32;
        let cy = ((s.bounds[1] + s.bounds[3] * 0.5) * hf) as i32;
        let label = format!("{} ({:.2}:1)", s.id, s.aspect_ratio);
        draw_text_centered(&mut buf, target_w, target_h, cx, cy, &label, text_col);
    }
    (target_w, target_h, buf)
}

fn blend_pixel(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let idx = ((y as u32 * w + x as u32) * 4) as usize;
    let a = f32::from(rgba[3]) / 255.0;
    let inv = 1.0 - a;
    for c in 0..3 {
        let dst = f32::from(buf[idx + c]);
        let src = f32::from(rgba[c]);
        buf[idx + c] = (dst * inv + src * a).round().clamp(0.0, 255.0) as u8;
    }
    buf[idx + 3] = 255;
}

fn draw_line(buf: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), rgba: [u8; 4]) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = (a.0 + dx * t).round() as i32;
        let y = (a.1 + dy * t).round() as i32;
        blend_pixel(buf, w, h, x, y, rgba);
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
        .floor() as i32;
    let max_x = pts
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    let min_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::INFINITY, f32::min)
        .floor() as i32;
    let max_y = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    let min_x = min_x.max(0);
    let min_y = min_y.max(0);
    let max_x = max_x.min(w as i32 - 1);
    let max_y = max_y.min(h as i32 - 1);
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
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

fn draw_text_centered(buf: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, text: &str, rgba: [u8; 4]) {
    let scale = 2;
    let char_w = 4 * scale;
    let total_w = (text.chars().count() as i32) * char_w;
    let start_x = cx - total_w / 2;
    let start_y = cy - (5 * scale) / 2;
    for (idx, ch) in text.chars().enumerate() {
        let gx = start_x + (idx as i32) * char_w;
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
                                start_y + (row as i32) * scale + sy,
                                rgba,
                            );
                        }
                    }
                }
            }
        }
    }
}

pub(crate) const fn glyph_3x5(ch: char) -> [u8; 5] {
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
