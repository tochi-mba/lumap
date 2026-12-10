//! Pure-black RGBA software renderer for [`RoomBreaker`].

use super::{PowerKind, RoomBreaker, BALL_RADIUS, PADDLE_HALF_H, PADDLE_Y};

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
        let wf = w as f32;
        let hf = h as f32;
        let pulse = 0.5 + 0.5 * (self.clock * 4.5).sin();
        let bricks_left = self.bricks.iter().filter(|b| b.alive).count();
        let door_unlocked = bricks_left == 0;

        self.render_zones(out, w, h, pulse, door_unlocked);
        self.render_entities(out, w, h);

        let hud = format!(
            "SCORE {}   WAVE {}   LIVES {}",
            self.score, self.wave, self.lives
        );
        draw_text(out, w, h, (w / 2) as i32, 16, &hud, [236, 240, 245, 255]);
        if self.game_over {
            draw_text(
                out,
                w,
                h,
                (w / 2) as i32,
                (h / 2) as i32,
                "GAME OVER - PRESS R",
                [232, 111, 44, 255],
            );
        } else if self.balls.iter().any(|b| b.stuck) {
            draw_text(
                out,
                w,
                h,
                (w / 2) as i32,
                ((PADDLE_Y - 0.08) * hf) as i32,
                "SPACE TO LAUNCH",
                [250, 204, 21, 255],
            );
        } else if door_unlocked && !self.doors.is_empty() {
            draw_text(
                out,
                w,
                h,
                (w / 2) as i32,
                34,
                "DOOR UNLOCKED - HIT DOOR",
                [250, 204, 21, 255],
            );
        }
        let _ = (wf, &self.kit);
    }

    fn render_zones(&self, out: &mut [u8], w: u32, h: u32, pulse: f32, door_unlocked: bool) {
        let wf = w as f32;
        let hf = h as f32;
        for bank in &self.banks {
            let boost = (bank.flash * 140.0) as u8;
            let col = [
                70u8.saturating_add(boost),
                110u8.saturating_add(boost),
                160u8.saturating_add(boost / 2),
                210,
            ];
            draw_quad_outline(out, w, h, bank.corners, col);
        }
        for (i, portal) in self.portals.iter().enumerate() {
            let base = if i.is_multiple_of(2) {
                [56, 189, 248, 255]
            } else {
                [244, 114, 182, 255]
            };
            draw_quad_outline(out, w, h, portal.corners, base);
            let cx = (portal.bounds[0] + portal.bounds[2] * 0.5) * wf;
            let cy = (portal.bounds[1] + portal.bounds[3] * 0.5) * hf;
            let r = (portal.bounds[2].min(portal.bounds[3]) * wf * (0.28 + 0.08 * pulse)).max(6.0);
            draw_ring(out, w, h, cx, cy, r, base);
            draw_ring(out, w, h, cx, cy, (r * 0.55).max(3.0), [255, 255, 255, 220]);
        }
        for door in &self.doors {
            let col = if door_unlocked {
                [250, 204, (20 + (pulse * 120.0) as u8), 255]
            } else {
                [148, 163, 184, 220]
            };
            draw_quad_outline(out, w, h, door.corners, col);
            let cx = ((door.bounds[0] + door.bounds[2] * 0.5) * wf) as i32;
            let cy = ((door.bounds[1] + door.bounds[3] * 0.5) * hf) as i32;
            let tag = if door_unlocked { "OPEN" } else { "LOCK" };
            draw_text(out, w, h, cx, cy, tag, col);
        }
    }

    fn render_entities(&self, out: &mut [u8], w: u32, h: u32) {
        let wf = w as f32;
        let hf = h as f32;
        for b in &self.bricks {
            if !b.alive {
                continue;
            }
            let alpha = if b.hp > 1 { 255 } else { 225 };
            let col = [b.color[0], b.color[1], b.color[2], alpha];
            fill_norm_rect(out, w, h, b.rect, col);
            if b.hp > 1 {
                let inner = [
                    b.rect[0] + 0.002,
                    b.rect[1] + 0.002,
                    (b.rect[2] - 0.004).max(0.001),
                    (b.rect[3] - 0.004).max(0.001),
                ];
                draw_norm_rect_outline(out, w, h, inner, [255, 255, 255, 200]);
            }
        }
        for c in &self.capsules {
            let col = match c.kind {
                PowerKind::Wide => [74, 222, 128, 255],
                PowerKind::Multi => [56, 189, 248, 255],
                PowerKind::Slow => [250, 204, 21, 255],
            };
            fill_circle(out, w, h, c.x * wf, c.y * hf, (0.011 * wf).max(4.0), col);
        }
        for p in &self.particles {
            let a = ((p.life / p.max_life) * 255.0).clamp(0.0, 255.0) as u8;
            fill_circle(
                out,
                w,
                h,
                p.x * wf,
                p.y * hf,
                2.5,
                [p.color[0], p.color[1], p.color[2], a],
            );
        }
        let pad_col = if self.wide_timer > 0.0 {
            [74, 222, 128, 255]
        } else {
            [232, 111, 44, 255]
        };
        let pad_rect = [
            self.paddle_x - self.paddle_w * 0.5,
            PADDLE_Y - PADDLE_HALF_H,
            self.paddle_w,
            PADDLE_HALF_H * 2.0,
        ];
        fill_norm_rect(out, w, h, pad_rect, pad_col);
        draw_norm_rect_outline(out, w, h, pad_rect, [255, 255, 255, 220]);

        let r_px = (BALL_RADIUS * wf).max(4.0);
        for b in &self.balls {
            for (ti, &(tx, ty)) in b.trail[..b.trail_len].iter().enumerate() {
                let a = (150usize.saturating_sub(ti * 24)) as u8;
                let tr = (r_px * (1.0 - ti as f32 * 0.12)).max(2.0);
                fill_circle(out, w, h, tx * wf, ty * hf, tr, [232, 111, 44, a]);
            }
            fill_circle(
                out,
                w,
                h,
                b.x * wf,
                b.y * hf,
                r_px * 1.4,
                [232, 111, 44, 110],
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

fn fill_norm_rect(buf: &mut [u8], w: u32, h: u32, r: [f32; 4], rgba: [u8; 4]) {
    let x0 = (r[0] * w as f32).round().max(0.0) as i32;
    let y0 = (r[1] * h as f32).round().max(0.0) as i32;
    let x1 = ((r[0] + r[2]) * w as f32).round().min(w as f32 - 1.0) as i32;
    let y1 = ((r[1] + r[3]) * h as f32).round().min(h as f32 - 1.0) as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            put_pixel(buf, w, h, x, y, rgba);
        }
    }
}

fn draw_norm_rect_outline(buf: &mut [u8], w: u32, h: u32, r: [f32; 4], rgba: [u8; 4]) {
    let pts = [
        [r[0], r[1]],
        [r[0] + r[2], r[1]],
        [r[0] + r[2], r[1] + r[3]],
        [r[0], r[1] + r[3]],
    ];
    draw_quad_outline(buf, w, h, pts, rgba);
}

fn draw_quad_outline(buf: &mut [u8], w: u32, h: u32, corners: [[f32; 2]; 4], rgba: [u8; 4]) {
    let wf = w as f32;
    let hf = h as f32;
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
            put_pixel(buf, w, h, x, y, rgba);
            put_pixel(buf, w, h, x + 1, y, rgba);
        }
    }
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

fn draw_ring(buf: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
    let steps = (r * 6.0).ceil().clamp(16.0, 96.0) as i32;
    for s in 0..steps {
        let a = (s as f32 / steps as f32) * std::f32::consts::TAU;
        let x = (cx + a.cos() * r).round() as i32;
        let y = (cy + a.sin() * r).round() as i32;
        put_pixel(buf, w, h, x, y, rgba);
        put_pixel(buf, w, h, x + 1, y, rgba);
    }
}

fn draw_text(buf: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, text: &str, rgba: [u8; 4]) {
    let scale = 2;
    let char_w = 4 * scale;
    let total_w = (text.chars().count() as i32) * char_w;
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
