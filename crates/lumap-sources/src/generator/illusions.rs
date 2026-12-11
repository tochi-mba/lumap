//! View-independent optical illusions that hold their effect from anywhere in the room.
//! Contrast is capped and motion stays smooth (< 3 flashes/s) for comfortable wall viewing.

use super::hash;
use super::scenes::scale_rgba;
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

const WHITE: [f64; 3] = [0.92, 0.91, 0.88];
const PERI: [f64; 3] = [0.47, 0.55, 1.00];
const AMBER: [f64; 3] = [1.00, 0.69, 0.33];
const ROSE: [f64; 3] = [0.93, 0.54, 0.66];

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn uv_at(x: u32, y: u32, s: f64) -> (f64, f64) {
    ((f64::from(x) + 0.5) / s, (f64::from(y) + 0.5) / s)
}

#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, n: u32, color: [f32; 4]) -> Option<Frame> {
    let s = f64::from(n);
    let frame = match kind {
        GeneratorKind::CafeWall => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let rows = 8.0;
            let row = (v * rows).floor();
            let fv = (v * rows).fract();
            if fv < 0.08 {
                return scale_rgba([0.50, 0.50, 0.50], color);
            }
            let dir = if row as i64 % 2 == 0 { 1.0 } else { -1.0 };
            let shift = 0.09 * (t * 1.3 + row * 0.0).sin() * dir;
            let tile = (((u + shift) * 4.0).floor() as i64).rem_euclid(2) as f64;
            let lvl = tile * 0.92;
            scale_rgba([WHITE[0] * lvl, WHITE[1] * lvl, WHITE[2] * lvl], color)
        }),
        GeneratorKind::BarberPole => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let phase = (u * 3.0 + v * 6.0 + t * 1.1).rem_euclid(1.0);
            let lvl = smooth(0.42, 0.58, (phase - 0.5).abs() * 2.0);
            let seam = ((phase + 0.25).rem_euclid(1.0) - 0.5).abs() < 0.04;
            let rgb = if seam {
                [AMBER[0] * 0.9, AMBER[1] * 0.9, AMBER[2] * 0.9]
            } else {
                [PERI[0] * lvl, PERI[1] * lvl, PERI[2] * lvl]
            };
            scale_rgba(rgb, color)
        }),
        GeneratorKind::InfiniteTunnel => {
            let inv_ln = 1.0 / 1.6_f64.ln();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let du = ((u - 0.5) * 2.0).abs();
                let dv = ((v - 0.5) * 2.0).abs();
                let d = du.max(dv).max(1e-3);
                let z = d.ln() * inv_ln + t * 0.8;
                let fz = z.rem_euclid(1.0);
                let ring = smooth(0.55, 0.75, fz) * (1.0 - smooth(0.90, 1.0, fz));
                let fog = (d * 1.6).clamp(0.0, 1.0);
                let col = if (z.floor() as i64).rem_euclid(2) == 0 {
                    PERI
                } else {
                    AMBER
                };
                scale_rgba(
                    [
                        col[0] * ring * fog,
                        col[1] * ring * fog,
                        col[2] * ring * fog,
                    ],
                    color,
                )
            })
        }
        GeneratorKind::KineticColumn => {
            let side = n as usize;
            let mut rgb_buf = vec![[0.0_f64; 3]; side * side];
            let r_dot = ((s * 0.012).ceil() as i64).clamp(1, 3);
            for i in 0..320 {
                let k = i64::from(i);
                let ang = hash(k, 71, 1) * TAU + t * 0.9;
                let v_pos = (hash(k, 73, 2) - 0.5) * 0.84 + 0.5;
                let u_pos = 0.5 + ang.sin() * 0.36;
                let front = ang.cos();
                let col = if front >= 0.0 { PERI } else { AMBER };
                let gain = if front >= 0.0 { 0.95 } else { 0.58 };
                let cx = (u_pos * s) as i64;
                let cy = (v_pos * s) as i64;
                for dy in -r_dot..=r_dot {
                    let py = cy + dy;
                    if py < 0 || py >= i64::from(n) {
                        continue;
                    }
                    for dx in -r_dot..=r_dot {
                        let px = cx + dx;
                        if px < 0 || px >= i64::from(n) {
                            continue;
                        }
                        let slot = &mut rgb_buf[py as usize * side + px as usize];
                        slot[0] = slot[0].max(col[0] * gain);
                        slot[1] = slot[1].max(col[1] * gain);
                        slot[2] = slot[2].max(col[2] * gain);
                    }
                }
            }
            let rgb_buf = Arc::new(rgb_buf);
            Frame::from_fn_shared(n, n, move |x, y| {
                scale_rgba(rgb_buf[y as usize * side + x as usize], color)
            })
        }
        GeneratorKind::SteppingFeet => {
            let cy_a = 1.0 - (t * 0.14).rem_euclid(1.2) + 0.1;
            let cy_b = cy_a;
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let in_a = (u - 0.32).abs() < 0.13 && (v - cy_a).abs() < 0.085;
                let in_b = (u - 0.68).abs() < 0.13 && (v - cy_b).abs() < 0.085;
                let rgb = if in_a {
                    AMBER
                } else if in_b {
                    PERI
                } else {
                    let stripe = ((v * 20.0).floor() as i64).rem_euclid(2) as f64 * 0.90;
                    [WHITE[0] * stripe, WHITE[1] * stripe, WHITE[2] * stripe]
                };
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::LilacChaser => {
            const COUNT: usize = 10;
            let gone = ((t * 2.5).floor() as usize) % COUNT;
            let dots: [(f64, f64); COUNT] = std::array::from_fn(|k| {
                let a = TAU * (k as f64) / (COUNT as f64);
                (0.5 + a.sin() * 0.33, 0.5 - a.cos() * 0.33)
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let mut rgb = [0.27, 0.29, 0.36];
                for (k, &(cx, cy)) in dots.iter().enumerate() {
                    if k == gone {
                        continue;
                    }
                    let d2 = (u - cx) * (u - cx) + (v - cy) * (v - cy);
                    if d2 > 0.06 {
                        continue;
                    }
                    let w = (-d2 / (0.065 * 0.065)).exp();
                    for c in 0..3 {
                        rgb[c] = rgb[c] * (1.0 - w) + ROSE[c] * w;
                    }
                }
                let cross = ((u - 0.5).abs() < 0.032 && (v - 0.5).abs() < 0.008)
                    || ((v - 0.5).abs() < 0.032 && (u - 0.5).abs() < 0.008);
                if cross {
                    rgb = [0.08, 0.08, 0.08];
                }
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::Waterfall => {
            let cycle_t = t.rem_euclid(12.0);
            let flow = cycle_t.min(9.0);
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let wave = (v * 14.0 - flow * 3.8 + 0.8 * (u * 6.0).sin()).sin() * 0.5 + 0.5;
                let lvl = wave.powf(1.5);
                let mut rgb = [
                    PERI[0] * 0.88 * lvl,
                    PERI[1] * 0.88 * lvl,
                    PERI[2] * 0.88 * lvl,
                ];
                if cycle_t > 9.0 && (u - 0.5).hypot(v - 0.5) < 0.035 {
                    rgb = AMBER;
                }
                scale_rgba(rgb, color)
            })
        }
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_illusion_renders_and_honors_tint() {
        for kind in GeneratorKind::ALL
            .into_iter()
            .filter(|k| k.category() == lumap_core::project::GeneratorCategory::Illusions)
        {
            let f = render(kind, 1.25, 48, [1.0, 1.0, 1.0, 1.0]).unwrap();
            assert_eq!((f.width, f.height), (48, 48));
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 40), "{kind:?}");
            let tinted = render(kind, 1.25, 16, [0.0, 1.0, 0.0, 0.5]).unwrap();
            assert!(tinted
                .rgba
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[3] == 128));
        }
    }
}
