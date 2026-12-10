//! Pure-black RGBA software renderer for [`RoomBreaker`].

use super::{bilerp_quad, PowerKind, RoomBreaker, BALL_RADIUS, PADDLE_HALF_H, PADDLE_Y};

impl RoomBreaker {
    /// Renders the full game frame into `out` (`width * height * 4` RGBA8 bytes) over pure
    /// `#000000` black so unlit projector pixels never wash out the room.
    #[allow(clippy::too_many_lines)]
    pub fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        let w = width.max(1);
        let h = height.max(1);
        if out.len() < (w * h * 4) as usize {
            return;
        }
        for px in out.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 255;
        }
        let hf = h as f32;
        let pulse = 0.5 + 0.5 * (self.clock * 4.5).sin();
        let bricks_left = self.bricks.iter().filter(|b| b.alive).count();
        let door_unlocked = bricks_left == 0;
        let scale = if w >= 1000 { 3 } else { 2 };

        self.render_zones(out, w, h, pulse, door_unlocked, bricks_left, scale);
        self.render_entities(out, w, h);

        let hud = format!(
            "SCORE {}   WAVE {}   LIVES {}",
            self.score, self.wave, self.lives
        );
        let hud_y = ((0.048 * hf) as i32).max(16);
        draw_pill_text(
            out,
            w,
            h,
            (w / 2) as i32,
            hud_y,
            &hud,
            scale,
            [242, 245, 248, 255],
            [232, 111, 44, 190],
        );

        if self.game_over {
            draw_pill_text(
                out,
                w,
                h,
                (w / 2) as i32,
                (h / 2) as i32,
                "GAME OVER - PRESS R",
                scale,
                [232, 111, 44, 255],
                [232, 111, 44, 230],
            );
        } else if self.balls.iter().any(|b| b.stuck) {
            draw_pill_text(
                out,
                w,
                h,
                (w / 2) as i32,
                ((PADDLE_Y - 0.068) * hf) as i32,
                "SPACE TO LAUNCH",
                scale,
                [250, 204, 21, 255],
                [250, 204, 21, 180],
            );
        } else if door_unlocked && !self.doors.is_empty() {
            draw_pill_text(
                out,
                w,
                h,
                (w / 2) as i32,
                ((0.105 * hf) as i32).max(38),
                "DOOR UNLOCKED - HIT DOOR",
                scale,
                [250, 204, 21, 255],
                [250, 204, 21, 220],
            );
        }
    }

    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    fn render_zones(
        &self,
        out: &mut [u8],
        w: u32,
        h: u32,
        pulse: f32,
        door_unlocked: bool,
        bricks_left: usize,
        scale: i32,
    ) {
        let wf = w as f32;
        let hf = h as f32;
        let total_bricks = self.bricks.len().max(1);
        let progress = 1.0 - (bricks_left as f32 / total_bricks as f32);

        for bank in &self.banks {
            let boost = (bank.flash * 145.0) as u8;
            let border = [
                105u8.saturating_add(boost),
                165u8.saturating_add(boost / 2),
                225u8.saturating_add(boost / 4),
                225,
            ];
            let pts = bank.corners.map(|c| (c[0] * wf, c[1] * hf));
            fill_quad_px(
                out,
                w,
                h,
                pts,
                [
                    border[0],
                    border[1],
                    border[2],
                    14u8.saturating_add(boost / 6),
                ],
            );
            draw_quad_outline_thick(out, w, h, bank.corners, border, 2.0);
            draw_quad_corner_ticks(out, w, h, bank.corners, [232, 111, 44, 235]);
        }

        for (i, portal) in self.portals.iter().enumerate() {
            let base = if i.is_multiple_of(2) {
                [56, 189, 248, 255]
            } else {
                [244, 114, 182, 255]
            };
            let alt = if i.is_multiple_of(2) {
                [168, 85, 247, 230]
            } else {
                [56, 189, 248, 230]
            };
            let pts = portal.corners.map(|c| (c[0] * wf, c[1] * hf));
            let flash_a = (portal.flash * 90.0) as u8;
            fill_quad_px(
                out,
                w,
                h,
                pts,
                [base[0], base[1], base[2], 32u8.saturating_add(flash_a)],
            );
            draw_quad_outline_thick(out, w, h, portal.corners, base, 2.2);
            draw_quad_corner_ticks(out, w, h, portal.corners, [255, 255, 255, 235]);

            let spin = self.clock * if i.is_multiple_of(2) { 2.6 } else { -2.6 };
            for (ring_idx, &(rad, col)) in [(0.38, base), (0.25, alt), (0.12, [255, 255, 255, 235])]
                .iter()
                .enumerate()
            {
                let r = rad * (0.92 + 0.10 * (pulse + ring_idx as f32 * 0.4).sin());
                let segs = 24;
                for s in 0..segs {
                    let a0 = spin + (s as f32 / segs as f32) * std::f32::consts::TAU;
                    let a1 = spin + ((s + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                    if ring_idx == 1 && s % 3 == 0 {
                        continue;
                    }
                    let q0 = bilerp_quad(portal.corners, 0.5 + r * a0.cos(), 0.5 + r * a0.sin());
                    let q1 = bilerp_quad(portal.corners, 0.5 + r * a1.cos(), 0.5 + r * a1.sin());
                    draw_line_px(
                        out,
                        w,
                        h,
                        (q0[0] * wf, q0[1] * hf),
                        (q1[0] * wf, q1[1] * hf),
                        col,
                    );
                    draw_line_px(
                        out,
                        w,
                        h,
                        (q0[0] * wf + 1.0, q0[1] * hf),
                        (q1[0] * wf + 1.0, q1[1] * hf),
                        col,
                    );
                }
            }
        }

        for door in &self.doors {
            let col = if door_unlocked {
                [250, 204, (20 + (pulse * 120.0) as u8), 255]
            } else {
                [168, 182, 198, 240]
            };
            let pts = door.corners.map(|c| (c[0] * wf, c[1] * hf));
            let flash_a = (door.flash * 75.0) as u8;
            let fill_a = if door_unlocked { 52 } else { 24 };
            fill_quad_px(out, w, h, pts, [col[0], col[1], col[2], fill_a + flash_a]);
            draw_quad_outline_thick(out, w, h, door.corners, col, 2.2);
            draw_quad_corner_ticks(out, w, h, door.corners, col);

            if !door_unlocked {
                let d0 = bilerp_quad(door.corners, 0.14, 0.14);
                let d1 = bilerp_quad(door.corners, 0.86, 0.86);
                let d2 = bilerp_quad(door.corners, 0.86, 0.14);
                let d3 = bilerp_quad(door.corners, 0.14, 0.86);
                let bar_col = [col[0], col[1], col[2], 125];
                draw_line_px(
                    out,
                    w,
                    h,
                    (d0[0] * wf, d0[1] * hf),
                    (d1[0] * wf, d1[1] * hf),
                    bar_col,
                );
                draw_line_px(
                    out,
                    w,
                    h,
                    (d2[0] * wf, d2[1] * hf),
                    (d3[0] * wf, d3[1] * hf),
                    bar_col,
                );
            }

            // Perspective progress bar along the lower sill of the Boss Vault Door.
            let bar_bg = [
                bilerp_quad(door.corners, 0.10, 0.80),
                bilerp_quad(door.corners, 0.90, 0.80),
                bilerp_quad(door.corners, 0.90, 0.89),
                bilerp_quad(door.corners, 0.10, 0.89),
            ]
            .map(|c| (c[0] * wf, c[1] * hf));
            fill_quad_px(out, w, h, bar_bg, [10, 14, 20, 220]);
            let fill_u = 0.10 + 0.80 * progress.clamp(0.0, 1.0);
            if fill_u > 0.11 {
                let bar_fg = [
                    bilerp_quad(door.corners, 0.10, 0.80),
                    bilerp_quad(door.corners, fill_u, 0.80),
                    bilerp_quad(door.corners, fill_u, 0.89),
                    bilerp_quad(door.corners, 0.10, 0.89),
                ]
                .map(|c| (c[0] * wf, c[1] * hf));
                let fg_col = if door_unlocked {
                    [250, 204, 21, 255]
                } else {
                    [56, 189, 248, 235]
                };
                fill_quad_px(out, w, h, bar_fg, fg_col);
            }

            let center = bilerp_quad(door.corners, 0.5, 0.45);
            let tag = if door_unlocked { "OPEN" } else { "LOCK" };
            let badge_scale = (scale - 1).max(2);
            draw_pill_text(
                out,
                w,
                h,
                (center[0] * wf) as i32,
                (center[1] * hf) as i32,
                tag,
                badge_scale,
                col,
                col,
            );
        }
    }

    #[allow(clippy::too_many_lines)]
    fn render_entities(&self, out: &mut [u8], w: u32, h: u32) {
        let wf = w as f32;
        let hf = h as f32;
        for b in &self.bricks {
            if !b.alive {
                continue;
            }
            let pts = b.corners.map(|c| (c[0] * wf, c[1] * hf));
            let fill_col = [b.color[0], b.color[1], b.color[2], 242];
            fill_quad_px(out, w, h, pts, fill_col);

            // Top specular bevel and subtle lower shade bevel aligned to brick perspective.
            let hi0 = bilerp_quad(b.corners, 0.08, 0.14);
            let hi1 = bilerp_quad(b.corners, 0.92, 0.14);
            draw_line_px(
                out,
                w,
                h,
                (hi0[0] * wf, hi0[1] * hf),
                (hi1[0] * wf, hi1[1] * hf),
                [255, 255, 255, 165],
            );
            let lo0 = bilerp_quad(b.corners, 0.08, 0.88);
            let lo1 = bilerp_quad(b.corners, 0.92, 0.88);
            draw_line_px(
                out,
                w,
                h,
                (lo0[0] * wf, lo0[1] * hf),
                (lo1[0] * wf, lo1[1] * hf),
                [0, 0, 0, 120],
            );

            if b.hp > 1 {
                let inner = [
                    bilerp_quad(b.corners, 0.14, 0.16),
                    bilerp_quad(b.corners, 0.86, 0.16),
                    bilerp_quad(b.corners, 0.86, 0.84),
                    bilerp_quad(b.corners, 0.14, 0.84),
                ];
                draw_quad_outline_thick(out, w, h, inner, [255, 255, 255, 235], 1.5);
            }
        }

        for c in &self.capsules {
            let (col, letter) = match c.kind {
                PowerKind::Wide => ([74, 222, 128, 255], "W"),
                PowerKind::Multi => ([56, 189, 248, 255], "M"),
                PowerKind::Slow => ([250, 204, 21, 255], "S"),
            };
            let cr = (0.013 * wf).max(5.0);
            fill_circle(
                out,
                w,
                h,
                c.x * wf,
                c.y * hf,
                cr * 1.45,
                [col[0], col[1], col[2], 70],
            );
            fill_circle(out, w, h, c.x * wf, c.y * hf, cr, col);
            draw_text(
                out,
                w,
                h,
                (c.x * wf) as i32,
                (c.y * hf) as i32,
                letter,
                1,
                [10, 14, 20, 255],
            );
        }

        for p in &self.particles {
            let frac = (p.life / p.max_life).clamp(0.0, 1.0);
            let a = (frac * 255.0) as u8;
            fill_circle(
                out,
                w,
                h,
                p.x * wf,
                p.y * hf,
                (3.2 * frac).max(1.5),
                [p.color[0], p.color[1], p.color[2], a],
            );
        }

        let pad_col = if self.wide_timer > 0.0 {
            [74, 222, 128, 255]
        } else {
            [232, 111, 44, 255]
        };
        let glow_rect = [
            self.paddle_x - self.paddle_w * 0.5 - 0.010,
            PADDLE_Y - PADDLE_HALF_H - 0.008,
            self.paddle_w + 0.020,
            PADDLE_HALF_H * 2.0 + 0.016,
        ];
        fill_norm_rect(
            out,
            w,
            h,
            glow_rect,
            [pad_col[0], pad_col[1], pad_col[2], 55],
        );
        let pad_rect = [
            self.paddle_x - self.paddle_w * 0.5,
            PADDLE_Y - PADDLE_HALF_H,
            self.paddle_w,
            PADDLE_HALF_H * 2.0,
        ];
        fill_norm_rect(out, w, h, pad_rect, pad_col);
        let highlight_rect = [
            pad_rect[0] + 0.006,
            pad_rect[1] + 0.002,
            (pad_rect[2] - 0.012).max(0.004),
            0.004,
        ];
        fill_norm_rect(out, w, h, highlight_rect, [255, 255, 255, 190]);
        draw_norm_rect_outline(out, w, h, pad_rect, [255, 255, 255, 235]);

        let r_px = (BALL_RADIUS * wf).max(5.0);
        for b in &self.balls {
            for (ti, &(tx, ty)) in b.trail[..b.trail_len].iter().enumerate() {
                let a = (175usize.saturating_sub(ti * 28)) as u8;
                let tr = (r_px * (0.95 - ti as f32 * 0.13)).max(2.0);
                fill_circle(out, w, h, tx * wf, ty * hf, tr, [232, 111, 44, a]);
            }
            fill_circle(
                out,
                w,
                h,
                b.x * wf,
                b.y * hf,
                r_px * 1.65,
                [232, 111, 44, 95],
            );
            fill_circle(out, w, h, b.x * wf, b.y * hf, r_px, [255, 255, 255, 255]);
        }
    }
}

fn put_pixel(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgba: [u8; 4]) {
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

fn fill_px_rect(buf: &mut [u8], w: u32, h: u32, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
    let min_x = x0.max(0);
    let min_y = y0.max(0);
    let max_x = x1.min(w as i32 - 1);
    let max_y = y1.min(h as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            put_pixel(buf, w, h, x, y, rgba);
        }
    }
}

fn fill_norm_rect(buf: &mut [u8], w: u32, h: u32, r: [f32; 4], rgba: [u8; 4]) {
    let x0 = (r[0] * w as f32).round() as i32;
    let y0 = (r[1] * h as f32).round() as i32;
    let x1 = ((r[0] + r[2]) * w as f32).round() as i32;
    let y1 = ((r[1] + r[3]) * h as f32).round() as i32;
    fill_px_rect(buf, w, h, x0, y0, x1, y1, rgba);
}

fn draw_norm_rect_outline(buf: &mut [u8], w: u32, h: u32, r: [f32; 4], rgba: [u8; 4]) {
    let pts = [
        [r[0], r[1]],
        [r[0] + r[2], r[1]],
        [r[0] + r[2], r[1] + r[3]],
        [r[0], r[1] + r[3]],
    ];
    draw_quad_outline_thick(buf, w, h, pts, rgba, 1.5);
}

fn draw_line_px(buf: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), rgba: [u8; 4]) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = (a.0 + dx * t).round() as i32;
        let y = (a.1 + dy * t).round() as i32;
        put_pixel(buf, w, h, x, y, rgba);
    }
}

fn draw_quad_outline_thick(
    buf: &mut [u8],
    w: u32,
    h: u32,
    corners: [[f32; 2]; 4],
    rgba: [u8; 4],
    thickness: f32,
) {
    let wf = w as f32;
    let hf = h as f32;
    let extra = i32::from(thickness >= 2.0);
    for i in 0..4 {
        let a = (corners[i][0] * wf, corners[i][1] * hf);
        let b = (corners[(i + 1) % 4][0] * wf, corners[(i + 1) % 4][1] * hf);
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let x = (a.0 + dx * t).round() as i32;
            let y = (a.1 + dy * t).round() as i32;
            for oy in -extra..=extra {
                for ox in -extra..=extra {
                    if ox.abs() + oy.abs() <= extra {
                        put_pixel(buf, w, h, x + ox, y + oy, rgba);
                    }
                }
            }
        }
    }
}

fn draw_quad_corner_ticks(buf: &mut [u8], w: u32, h: u32, corners: [[f32; 2]; 4], rgba: [u8; 4]) {
    let wf = w as f32;
    let hf = h as f32;
    let frac = 0.12_f32;
    for i in 0..4 {
        let c = corners[i];
        let prev = corners[(i + 3) % 4];
        let next = corners[(i + 1) % 4];
        let tp = (
            (c[0] + (prev[0] - c[0]) * frac) * wf,
            (c[1] + (prev[1] - c[1]) * frac) * hf,
        );
        let tn = (
            (c[0] + (next[0] - c[0]) * frac) * wf,
            (c[1] + (next[1] - c[1]) * frac) * hf,
        );
        let p = (c[0] * wf, c[1] * hf);
        draw_line_px(buf, w, h, p, tp, rgba);
        draw_line_px(buf, w, h, p, tn, rgba);
    }
}

fn fill_quad_px(buf: &mut [u8], w: u32, h: u32, pts: [(f32, f32); 4], rgba: [u8; 4]) {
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
            if point_in_tri_px(p, pts[0], pts[1], pts[2])
                || point_in_tri_px(p, pts[0], pts[2], pts[3])
            {
                put_pixel(buf, w, h, x, y, rgba);
            }
        }
    }
}

fn point_in_tri_px(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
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

fn fill_circle(buf: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
    let ri = r.ceil() as i32;
    let (ix, iy) = (cx.round() as i32, cy.round() as i32);
    let r2 = r * r;
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            if ((dx * dx + dy * dy) as f32) <= r2 {
                put_pixel(buf, w, h, ix + dx, iy + dy, rgba);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_text(
    buf: &mut [u8],
    w: u32,
    h: u32,
    cx: i32,
    cy: i32,
    text: &str,
    scale: i32,
    text_rgba: [u8; 4],
    border_rgba: [u8; 4],
) {
    let char_w = 4 * scale;
    let text_w = (text.chars().count() as i32) * char_w - scale;
    let text_h = 5 * scale;
    let pad_x = scale * 4;
    let pad_y = scale * 2 + 2;
    let x0 = cx - text_w / 2 - pad_x;
    let x1 = cx + text_w / 2 + pad_x;
    let y0 = cy - text_h / 2 - pad_y;
    let y1 = cy + text_h / 2 + pad_y;
    fill_px_rect(buf, w, h, x0, y0, x1, y1, [8, 10, 14, 232]);
    for x in x0..=x1 {
        put_pixel(buf, w, h, x, y0, border_rgba);
        put_pixel(buf, w, h, x, y1, border_rgba);
    }
    for y in y0..=y1 {
        put_pixel(buf, w, h, x0, y, border_rgba);
        put_pixel(buf, w, h, x1, y, border_rgba);
    }
    draw_text(buf, w, h, cx, cy, text, scale, text_rgba);
}

fn draw_text(
    buf: &mut [u8],
    w: u32,
    h: u32,
    cx: i32,
    cy: i32,
    text: &str,
    scale: i32,
    rgba: [u8; 4],
) {
    let char_w = 4 * scale;
    let total_w = (text.chars().count() as i32) * char_w - scale;
    let start_x = cx - total_w / 2;
    let start_y = cy - (5 * scale) / 2;
    for (idx, ch) in text.chars().enumerate() {
        let gx = start_x + (idx as i32) * char_w;
        let glyph = crate::game::glyph_3x5(ch);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            put_pixel(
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
