//! Upper-wall sky wash, slow drifting cyan-to-leaf ribbons, and soft upper-left sun glow.
//!
//! All lighting originates from one calm upper-left direction and fades to pure black at the top
//! so most of the room stays quiet. Zero saturated red anywhere in the palette.

/// Normalized position of the single light source (upper wall, slightly left).
pub(super) const SUN_POS: [f32; 2] = [0.22, 0.24];

/// Draws the upper sky gradient, soft sun glow, and three uneven cyan-to-leaf ribbons above
/// `water_y`. Writes directly into `buf` (replacing previous frame content).
pub(super) fn draw(
    buf: &mut [[f32; 3]],
    w: u32,
    h: u32,
    water_y: f32,
    time: f32,
    ribbon_boost: f32,
    strength: f32,
) {
    if w == 0 || h == 0 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let wy = water_y.clamp(hf * 0.25, hf);
    let boost = 1.0 + ribbon_boost.clamp(0.0, 0.35);

    for y in 0..h {
        let yf = y as f32 + 0.5;
        let v = yf / hf;
        if yf >= wy {
            let row = (y as usize) * (w as usize);
            for rgb in &mut buf[row..row + w as usize] {
                *rgb = [0.0, 0.0, 0.0];
            }
            continue;
        }
        let sky_share = (yf / wy).clamp(0.0, 1.0);
        // Deep calm blue fading cleanly to black near the ceiling so the wall stays restful.
        let top_fade = smoothstep(0.03, 0.34, sky_share);
        let horizon_glow = smoothstep(0.55, 1.0, sky_share);
        let row = (y as usize) * (w as usize);
        for x in 0..w {
            let xf = x as f32 + 0.5;
            let u = xf / wf;
            let edge_fade = smoothstep(0.0, 0.14, u) * smoothstep(0.0, 0.14, 1.0 - u);

            let base_l = top_fade * (0.04 + 0.12 * horizon_glow) * edge_fade;
            let mut r = base_l * 0.18;
            let mut g = base_l * (0.58 + 0.18 * horizon_glow);
            let mut b = base_l * (1.15 - 0.18 * horizon_glow);

            // Single soft sun halo above and slightly left.
            let dx = (u - SUN_POS[0]) * (wf / hf.max(1.0));
            let dy = v - SUN_POS[1];
            let dist2 = dx * dx + dy * dy;
            let sun = (-dist2 * 10.5).exp() * top_fade * 0.24;
            r += sun * 0.30;
            g += sun * 0.78;
            b += sun * 0.96;

            // Three uneven ribbons of cyan into leaf green (slow, never marching stripes).
            let rib = ribbon_light(u, sky_share, time) * top_fade * edge_fade * boost;
            r += rib * 0.14;
            g += rib * 0.74;
            b += rib * 0.62;

            buf[row + x as usize] = [r * strength, g * strength, b * strength];
        }
    }
}

fn ribbon_light(u: f32, sky_share: f32, t: f32) -> f32 {
    let p0 = 0.26 + 0.06 * (u * 3.1 + t * 0.09).sin() + 0.03 * (u * 1.9 - t * 0.06).cos();
    let p1 = 0.51 + 0.08 * (u * 2.4 - t * 0.07 + 1.3).sin() + 0.03 * (u * 4.0 + t * 0.04).sin();
    let p2 = 0.74 + 0.05 * (u * 2.9 + t * 0.05 + 2.7).cos() + 0.02 * (u * 1.3 - t * 0.08).sin();
    let r0 = (-(sky_share - p0).powi(2) / 0.0085).exp() * 0.085;
    let r1 = (-(sky_share - p1).powi(2) / 0.0130).exp() * 0.105;
    let r2 = (-(sky_share - p2).powi(2) / 0.0070).exp() * 0.065;
    (r0 + r1 + r2) * (0.65 + 0.35 * (u * 2.1 + t * 0.04).sin())
}

pub(super) fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
