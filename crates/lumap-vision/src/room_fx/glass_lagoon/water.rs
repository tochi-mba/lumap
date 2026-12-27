//! Calm underwater aqua wash, original cellular caustic net, uneven slanted sun rays,
//! bright swelling meniscus, and wet-ledge / dewy-grass shoreline accents.
//!
//! Written completely from scratch with no reuse of any existing generator, ripple grid, or look.

use super::sky::{smoothstep, SUN_POS};
use crate::room_fields::RoomFields;

/// Computes the gentle level water line (in pixels, y down), rising calmly from the lower edge
/// toward about one third up the wall and drifting gently over a five-minute cycle.
pub(super) fn level_at(h: f32, time: f32) -> f32 {
    let settle = 1.0 - (-time.max(0.0) * 0.06).exp();
    let base = h * (0.90 - 0.24 * settle);
    let swell = h * (0.018 * (time * 0.021).sin() + 0.009 * (time * 0.053 + 1.1).cos());
    (base + swell).clamp(h * 0.56, h * 0.92)
}

/// Meniscus height offset at horizontal share `u` (at most two broad gentle swells).
pub(super) fn meniscus_y(water_y: f32, h: f32, u: f32, time: f32) -> f32 {
    let amp = (h * 0.009).max(1.5);
    let wave = 0.62 * (u * 5.2 + time * 0.65).sin() + 0.38 * (u * 8.1 - time * 0.42 + 0.9).cos();
    water_y + amp * wave
}

/// Draws the underwater aqua body, meniscus crest, cellular caustic web, and uneven sun rays.
pub(super) fn draw(buf: &mut [[f32; 3]], w: u32, h: u32, water_y: f32, time: f32, strength: f32) {
    if w == 0 || h == 0 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let meniscus_thick = (hf * 0.014).max(2.0);
    let aspect = wf / hf.max(1.0);

    for x in 0..w {
        let u = (x as f32 + 0.5) / wf;
        let top_y = meniscus_y(water_y, hf, u, time);
        let y_start = (top_y - meniscus_thick * 2.5).floor().max(0.0) as u32;
        let edge_fade = smoothstep(0.0, 0.12, u) * smoothstep(0.0, 0.12, 1.0 - u);

        for y in y_start..h {
            let yf = y as f32 + 0.5;
            let idx = (y as usize) * (w as usize) + x as usize;
            let d = yf - top_y;
            if d < 0.0 {
                // Soft bright glow just above the meniscus crest.
                let halo = (-(d * d) / (meniscus_thick * meniscus_thick * 1.4)).exp() * 0.14;
                buf[idx][0] += halo * 0.32 * edge_fade * strength;
                buf[idx][1] += halo * 0.92 * edge_fade * strength;
                buf[idx][2] += halo * 0.88 * edge_fade * strength;
                continue;
            }
            let depth = (d / (hf - top_y).max(1.0)).clamp(0.0, 1.0);
            let floor_fade = 1.0 - smoothstep(0.42, 0.98, depth);
            let caustic = caustic_net(u * aspect * 3.8, d / hf * 4.4, time) * floor_fade * 0.14;
            let ray = sun_rays(u, depth, time) * floor_fade * 0.10;
            let aqua = 0.22 * floor_fade * (1.0 - 0.55 * depth);
            let crest = (-(d * d) / (meniscus_thick * meniscus_thick * 0.65)).exp() * 0.34;

            let r = (aqua * 0.08 + caustic * 0.22 + ray * 0.16 + crest * 0.36) * edge_fade;
            let g = (aqua * 0.72 + caustic * 0.88 + ray * 0.84 + crest * 0.95) * edge_fade;
            let b = (aqua * 0.88 + caustic * 0.82 + ray * 0.92 + crest * 0.94) * edge_fade;
            buf[idx] = [r * strength, g * strength, b * strength];
        }
    }
}

/// Draws wet specular highlights along submerged ledges and short irregular grass with dew on
/// ledges above the water line.
pub(super) fn draw_ledges(
    buf: &mut [[f32; 3]],
    w: u32,
    h: u32,
    fields: &RoomFields,
    water_y: f32,
    time: f32,
    strength: f32,
) {
    if w == 0 || h == 0 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let blade_max = (hf * 0.026).clamp(3.0, 9.0);
    for (r_idx, rail) in fields.anchors.ledges.iter().enumerate() {
        if !rail.sure || !rail.is_level() {
            continue;
        }
        let len = rail.length();
        if len < 8.0 {
            continue;
        }
        let steps = (len / 2.0).ceil().min(220.0) as usize;
        for s in 0..=steps {
            let t = s as f32 / steps.max(1) as f32;
            let p = rail.at(t);
            if p[0] < 1.0 || p[1] < 1.0 || p[0] >= wf - 1.0 || p[1] >= hf - 1.0 {
                continue;
            }
            let u = p[0] / wf;
            let surface = meniscus_y(water_y, hf, u, time);
            if p[1] >= surface {
                // Wet specular aqua highlight on submerged ledge.
                let shimmer = 0.72 + 0.28 * (p[0] * 0.11 + time * 0.9).sin();
                add_soft_dot(
                    buf,
                    w,
                    h,
                    p[0],
                    p[1],
                    1.6,
                    [0.16, 0.44, 0.48],
                    0.34 * shimmer * strength,
                );
                continue;
            }
            // Above water: irregular clumps of short grass (never evenly spaced marching stripes).
            let h_val = hash1(r_idx as u32, s as u32);
            if h_val > 0.34 {
                continue;
            }
            let sway = (time * 0.9 + p[0] * 0.07).sin() * 1.1;
            let height = blade_max * (0.45 + 0.55 * hash1(r_idx as u32 + 19, s as u32));
            let segs = 4;
            for k in 1..=segs {
                let f = k as f32 / segs as f32;
                let gx = p[0] + sway * f * f;
                let gy = p[1] - height * f;
                add_soft_dot(
                    buf,
                    w,
                    h,
                    gx,
                    gy,
                    1.0,
                    [0.12, 0.42, 0.18],
                    (0.30 + 0.16 * f) * strength,
                );
            }
            if h_val < 0.08 {
                let tip_x = p[0] + sway;
                let tip_y = p[1] - height;
                add_soft_dot(
                    buf,
                    w,
                    h,
                    tip_x,
                    tip_y,
                    1.2,
                    [0.36, 0.56, 0.52],
                    0.42 * strength,
                );
            }
        }
    }
}

/// Original dual-scale cellular caustic web computed from deterministic point distances.
fn caustic_net(x: f32, y: f32, t: f32) -> f32 {
    let a = cell_ridge(x + t * 0.11, y - t * 0.07);
    let b = cell_ridge(x * 1.43 - t * 0.09 + 4.7, y * 1.37 + t * 0.08 + 2.3);
    (0.58 * a + 0.42 * b).clamp(0.0, 1.0)
}

fn cell_ridge(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let (mut d1, mut d2) = (9.0_f32, 9.0_f32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let ox = cx as f32 + hash2(cx, cy, 11);
            let oy = cy as f32 + hash2(cx, cy, 29);
            let dist = (x - ox).hypot(y - oy);
            if dist < d1 {
                d2 = d1;
                d1 = dist;
            } else if dist < d2 {
                d2 = dist;
            }
        }
    }
    let gap = (d2 - d1).max(0.0);
    (-gap * gap * 26.0).exp()
}

/// Three uneven slanted sun rays descending from the upper-left light source.
fn sun_rays(u: f32, depth: f32, t: f32) -> f32 {
    let slant = u - SUN_POS[0] - depth * 0.24;
    let r0 = (-((slant - 0.03 * (t * 0.15).sin()) / 0.055).powi(2)).exp();
    let r1 = (-((slant - 0.26 + 0.02 * (t * 0.11).cos()) / 0.085).powi(2)).exp() * 0.72;
    let r2 = (-((slant - 0.56 - 0.03 * (t * 0.13).sin()) / 0.068).powi(2)).exp() * 0.52;
    (r0 + r1 + r2) * (1.0 - 0.45 * depth)
}

#[allow(clippy::too_many_arguments)]
fn add_soft_dot(
    buf: &mut [[f32; 3]],
    w: u32,
    h: u32,
    px: f32,
    py: f32,
    radius: f32,
    rgb: [f32; 3],
    gain: f32,
) {
    let rad = radius.ceil().max(1.0) as i32;
    let (cx, cy) = (px.floor() as i32, py.floor() as i32);
    let r2 = (radius * radius).max(0.5);
    for dy in -rad..=rad {
        let y = cy + dy;
        if y < 0 || y >= h as i32 {
            continue;
        }
        for dx in -rad..=rad {
            let x = cx + dx;
            if x < 0 || x >= w as i32 {
                continue;
            }
            let d2 = (x as f32 + 0.5 - px).powi(2) + (y as f32 + 0.5 - py).powi(2);
            if d2 <= r2 * 2.2 {
                let fall = (-d2 / r2).exp() * gain;
                let idx = (y as usize) * (w as usize) + x as usize;
                buf[idx][0] += rgb[0] * fall;
                buf[idx][1] += rgb[1] * fall;
                buf[idx][2] += rgb[2] * fall;
            }
        }
    }
}

fn hash1(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn hash2(cx: i32, cy: i32, salt: i32) -> f32 {
    let x = cx
        .wrapping_mul(374_761_393)
        .wrapping_add(cy.wrapping_mul(668_265_263))
        .wrapping_add(salt.wrapping_mul(144_269_504)) as u32;
    hash1(x, salt as u32) * 0.8 + 0.1
}
