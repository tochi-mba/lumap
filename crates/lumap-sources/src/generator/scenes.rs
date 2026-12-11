//! Curated architectural projection scenes: photorealistic embedded chambers, 3D rotating
//! sphere maps, cove moldings, water caustics, and cartographic instruments.

use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

pub(super) struct EmbeddedTex {
    width: usize,
    height: usize,
    /// Normalized linear-friendly `[r, g, b]` in `0..=1`, row-major.
    rgb: Vec<[f32; 3]>,
}

impl EmbeddedTex {
    pub(super) fn from_jpeg(bytes: &[u8], gamma: f32) -> Self {
        let img = image::load_from_memory(bytes).map_or_else(
            |_| image::RgbImage::new(2, 2),
            image::DynamicImage::into_rgb8,
        );
        let width = img.width().max(1) as usize;
        let height = img.height().max(1) as usize;
        let lut: [f32; 256] = std::array::from_fn(|i| (i as f32 / 255.0).powf(gamma));
        let rgb = img
            .pixels()
            .map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]])
            .collect();
        Self { width, height, rgb }
    }

    /// Returns a lazily-populated `256x256` presampled grid (`GENERATOR_SIZE`) for static-UV scenes.
    pub(super) fn grid_256(
        &self,
        cache: &'static OnceLock<Vec<[f32; 3]>>,
        u0: f64,
        u_span: f64,
        v0: f64,
        v_span: f64,
    ) -> &'static [[f32; 3]] {
        cache.get_or_init(|| {
            let n = super::GENERATOR_SIZE;
            let s = f64::from(n);
            let mut out = Vec::with_capacity((n * n) as usize);
            for y in 0..n {
                let v = v0 + v_span * ((f64::from(y) + 0.5) / s);
                for x in 0..n {
                    let u = u0 + u_span * ((f64::from(x) + 0.5) / s);
                    let c = self.sample(u, v, false);
                    out.push([c[0] as f32, c[1] as f32, c[2] as f32]);
                }
            }
            out
        })
    }

    pub(super) fn sample_static(
        &self,
        cache: &'static OnceLock<Vec<[f32; 3]>>,
        bounds: [f64; 4],
        n: u32,
        px: (u32, u32),
        uv: (f64, f64),
    ) -> [f64; 3] {
        let [u0, u_span, v0, v_span] = bounds;
        if n == super::GENERATOR_SIZE {
            let grid = self.grid_256(cache, u0, u_span, v0, v_span);
            let c = grid[px.1 as usize * super::GENERATOR_SIZE as usize + px.0 as usize];
            [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
        } else {
            self.sample(u0 + u_span * uv.0, v0 + v_span * uv.1, false)
        }
    }

    pub(super) fn sample(&self, u: f64, v: f64, wrap_u: bool) -> [f64; 3] {
        let uc = if wrap_u {
            u.rem_euclid(1.0)
        } else {
            u.clamp(0.0, 1.0)
        };
        let vc = v.clamp(0.0, 1.0);
        let fx = uc * (self.width - 1) as f64;
        let fy = vc * (self.height - 1) as f64;
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = if wrap_u {
            (x0 + 1) % self.width
        } else {
            (x0 + 1).min(self.width - 1)
        };
        let y1 = (y0 + 1).min(self.height - 1);
        let wx = fx - x0 as f64;
        let wy = fy - y0 as f64;
        let c00 = self.rgb[y0 * self.width + x0];
        let c10 = self.rgb[y0 * self.width + x1];
        let c01 = self.rgb[y1 * self.width + x0];
        let c11 = self.rgb[y1 * self.width + x1];
        let mut out = [0.0; 3];
        for i in 0..3 {
            let top = f64::from(c00[i]) * (1.0 - wx) + f64::from(c10[i]) * wx;
            let bot = f64::from(c01[i]) * (1.0 - wx) + f64::from(c11[i]) * wx;
            out[i] = top * (1.0 - wy) + bot * wy;
        }
        out
    }
}

fn vault_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/astrolabe_vault.jpg"),
            1.16,
        )
    })
}

fn window_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/kyoto_window.jpg"),
            1.12,
        )
    })
}

fn corridor_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/cathedral_corridor.jpg"),
            1.14,
        )
    })
}

fn planet_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/kintsugi_moon.jpg"),
            1.10,
        )
    })
}

pub(super) fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn scale_rgba(rgb: [f64; 3], color: [f32; 4]) -> [u8; 4] {
    [
        (rgb[0].clamp(0.0, 1.0) * f64::from(color[0].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (rgb[1].clamp(0.0, 1.0) * f64::from(color[1].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (rgb[2].clamp(0.0, 1.0) * f64::from(color[2].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (f64::from(color[3].clamp(0.0, 1.0)) * 255.0).round() as u8,
    ]
}

pub(super) const GOLD_WARM: [f64; 3] = [0.94, 0.66, 0.32];
pub(super) const GOLD_BRIGHT: [f64; 3] = [1.00, 0.85, 0.56];
pub(super) const CYAN_GLOW: [f64; 3] = [0.36, 0.86, 1.00];
pub(super) const SAPPHIRE: [f64; 3] = [0.11, 0.44, 0.78];

#[inline]
pub(super) fn uv_at(x: u32, y: u32, s: f64) -> (f64, f64) {
    ((f64::from(x) + 0.5) / s, (f64::from(y) + 0.5) / s)
}

#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, n: u32, color: [f32; 4]) -> Option<Frame> {
    let s = f64::from(n);
    let cycle = (t / 12.0).rem_euclid(1.0);
    let phase = cycle * TAU;
    let breathe = 0.5 + 0.5 * phase.sin();

    let frame = match kind {
        GeneratorKind::AstrolabeVault => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = vault_tex();
            let spot_u = 0.5 + 0.26 * phase.sin();
            let spot_v = 0.44 + 0.14 * phase.cos();
            let embers: [(f64, f64, f64, f64); 18] = std::array::from_fn(|idx| {
                let k = idx as i32;
                let fk = f64::from(k);
                let mx = (fk * 2.399 + 0.4).sin() * 0.62;
                let spd = if k % 3 != 0 { 1.0 } else { 2.0 };
                let my = ((fk / 18.0 - spd * cycle).rem_euclid(1.0)) * 1.6 - 0.8;
                let tw = 0.45 + 0.55 * (phase * 2.0 + fk * 1.37).sin();
                let sz = 0.0012 + 0.0006 * f64::from(k % 3);
                (mx, my, tw, sz)
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.03, 0.94, 0.03, 0.94], n, (x, y), (u, v));
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let du = (u - spot_u) / 0.34;
                let dv = (v - spot_v) / 0.26;
                let spot = (-(du * du + dv * dv)).exp();
                let boost = 0.88 + 0.14 * breathe + 0.48 * spot * smoothstep(0.10, 0.55, lum);
                let lu = (u - 0.5) * 2.0;
                let lv = (v - 0.5) * 2.0;
                let r_box = lu.abs().max(lv.abs());
                let rad = (lu * 0.72).hypot(lv);
                let core = (-(rad * rad) / 0.07).exp() * (0.14 + 0.10 * breathe);
                let mut e_glow = 0.0;
                for (mx, my, tw, sz) in embers {
                    let dx = (lu - mx) * 0.72;
                    let dy = lv - my;
                    let d2 = (dx * dx + dy * dy) / sz;
                    if d2 < 18.0 {
                        e_glow += tw * (-d2).exp();
                    }
                }
                let rim =
                    smoothstep(1.0, 0.92, r_box) * (smoothstep(1.0, 0.80, r_box) * 0.40 + 0.60);
                let rgb = [
                    (base[0] * boost + GOLD_WARM[0] * (core * 0.55 + e_glow * 0.55)) * rim,
                    (base[1] * boost
                        + GOLD_WARM[1] * (core * 0.55 + e_glow * 0.55)
                        + CYAN_GLOW[1] * core * 0.25)
                        * rim,
                    (base[2] * boost
                        + GOLD_WARM[2] * (core * 0.55 + e_glow * 0.55)
                        + CYAN_GLOW[2] * core * 0.35)
                        * rim,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::KyotoWindow => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = window_tex();
            let streaks: [(f64, f64, f64); 24] = std::array::from_fn(|idx| {
                let k = idx as i32;
                let fk = f64::from(k);
                let rx = 0.18 + (fk * 0.618_034).rem_euclid(0.64);
                let spd = if k % 3 != 0 { 2.0 } else { 3.0 };
                let ry = 0.16 + 0.64 * (fk / 24.0 + spd * cycle).rem_euclid(1.0);
                let wt = 0.45 + 0.55 * (f64::from(k % 4) / 3.0);
                (rx, ry, wt)
            });
            let bokeh_a = 0.65 + 0.35 * (phase + 0.3).sin();
            let bokeh_b = 0.65 + 0.35 * (phase + 0.9).cos();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.03, 0.94, 0.03, 0.94], n, (x, y), (u, v));
                let in_glass = smoothstep(0.15, 0.20, u)
                    * smoothstep(0.85, 0.80, u)
                    * smoothstep(0.16, 0.21, v)
                    * smoothstep(0.81, 0.76, v);
                let mut rain = 0.0;
                if in_glass > 0.01 {
                    for (rx, ry, wt) in streaks {
                        let dy = v - ry;
                        if dy.abs() < 0.12 {
                            let dx = u - rx - 0.015 * dy;
                            let d2 = (dx / 0.0055).powi(2) + (dy / 0.042).powi(2);
                            if d2 < 18.0 {
                                rain += (-d2).exp() * wt;
                            }
                        }
                    }
                }
                let l1 = (-(((u - 0.38) / 0.06).powi(2) + ((v - 0.58) / 0.05).powi(2))).exp();
                let l2 = (-(((u - 0.61) / 0.06).powi(2) + ((v - 0.58) / 0.05).powi(2))).exp();
                let bokeh = l1 * bokeh_a + l2 * bokeh_b;
                let r_box = ((u - 0.5) * 2.0).abs().max(((v - 0.5) * 2.0).abs());
                let clip = smoothstep(1.0, 0.95, r_box);
                let rgb = [
                    (base[0] * (0.90 + 0.10 * breathe)
                        + CYAN_GLOW[0] * 0.24 * rain * in_glass
                        + GOLD_WARM[0] * 0.32 * bokeh)
                        * clip,
                    (base[1] * (0.90 + 0.10 * breathe)
                        + CYAN_GLOW[1] * 0.24 * rain * in_glass
                        + GOLD_WARM[1] * 0.32 * bokeh)
                        * clip,
                    (base[2] * (0.90 + 0.10 * breathe)
                        + CYAN_GLOW[2] * 0.24 * rain * in_glass
                        + GOLD_WARM[2] * 0.32 * bokeh)
                        * clip,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::CathedralCorridor => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = corridor_tex();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.08, 0.84, 0.02, 0.96], n, (x, y), (u, v));
                let lu = (u - 0.5) * 2.0;
                let lv = (v - 0.56) * 2.0;
                let r = lu.abs().max(lv.abs()).max(0.04);
                let port = (2.6 * r.ln() + 2.0 * cycle).rem_euclid(1.0);
                let ring = (-((port - 0.10) / 0.055).powi(2)).exp() * smoothstep(0.08, 0.45, r);
                let warm = smoothstep(0.35, 0.92, r);
                let cool = 1.0 - warm;
                let r_box = ((u - 0.5) * 2.0).abs().max(((v - 0.5) * 2.0).abs());
                let clip = smoothstep(1.0, 0.92, r_box);
                let rgb = [
                    (base[0] * (0.86 + 0.16 * breathe)
                        + CYAN_GLOW[0] * 0.20 * ring * cool
                        + GOLD_WARM[0] * 0.26 * ring * warm)
                        * clip,
                    (base[1] * (0.86 + 0.16 * breathe)
                        + CYAN_GLOW[1] * 0.20 * ring * cool
                        + GOLD_WARM[1] * 0.26 * ring * warm)
                        * clip,
                    (base[2] * (0.86 + 0.16 * breathe)
                        + CYAN_GLOW[2] * 0.20 * ring * cool
                        + GOLD_WARM[2] * 0.26 * ring * warm)
                        * clip,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::KintsugiMoon => {
            let tex = planet_tex();
            let lx = 0.65 * phase.cos() - 0.35 * phase.sin();
            let ly = -0.36;
            let lz = 0.64;
            let l_len = (lx * lx + ly * ly + lz * lz).sqrt();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let ex = (u - 0.5) * 2.08;
                let ey = (v - 0.5) * 2.08;
                let er2 = ex * ex + ey * ey;
                if er2 > 1.04 {
                    return scale_rgba([0.0, 0.0, 0.0], color);
                }
                let er = er2.sqrt();
                let ez = (1.0 - er2).max(0.0).sqrt();
                let ndotl = ((ex * lx + ey * ly + ez * lz) / l_len).clamp(0.0, 1.0);
                let lon = ex.atan2(ez.max(1e-3)) + phase;
                let lat = ey.clamp(-1.0, 1.0).asin();
                let moon = tex.sample((lon / TAU).rem_euclid(1.0), 0.5 + lat / PI, true);
                let shade = 0.14 + 0.86 * ndotl.powf(1.35);
                let corona = (-((er - 0.945) / 0.042).powi(2)).exp() * smoothstep(1.02, 0.96, er);
                let mask = smoothstep(1.03, 0.97, er);
                let rgb = [
                    (moon[0] * shade * 1.12 + GOLD_WARM[0] * 0.45 * corona) * mask,
                    (moon[1] * shade * 1.12
                        + GOLD_WARM[1] * 0.45 * corona
                        + CYAN_GLOW[1] * 0.14 * corona * (1.0 - ndotl))
                        * mask,
                    (moon[2] * shade * 1.12
                        + GOLD_WARM[2] * 0.45 * corona
                        + CYAN_GLOW[2] * 0.14 * corona * (1.0 - ndotl))
                        * mask,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::MoldingGlow => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let du = u.min(1.0 - u);
            let dv = v.min(1.0 - v);
            let edge = du.min(dv);
            let outer = smoothstep(0.0, 0.015, edge);
            let band = (-((edge - 0.04) / 0.025).powi(2)).exp() * outer;
            let perim = if (u - dv).abs() < 1e-6 || dv <= du {
                if v < 0.5 {
                    0.0 + 0.25 * u
                } else {
                    0.5 + 0.25 * (1.0 - u)
                }
            } else if u > 0.5 {
                0.25 + 0.25 * v
            } else {
                0.75 + 0.25 * (1.0 - v)
            };
            let d1 = ((perim - cycle + 0.5).rem_euclid(1.0) - 0.5).abs();
            let d2 = ((perim + cycle + 0.5).rem_euclid(1.0) - 0.5).abs();
            let f1 = (-(d1 / 0.065).powi(2)).exp();
            let f2 = (-(d2 / 0.08).powi(2)).exp();
            let lum = band * (0.28 + 0.08 * breathe + 0.55 * f1 + 0.25 * f2);
            let rgb = [
                lum * (GOLD_WARM[0] * (0.7 + 0.3 * f1) + CYAN_GLOW[0] * 0.20 * f2),
                lum * (GOLD_WARM[1] * (0.7 + 0.3 * f1) + CYAN_GLOW[1] * 0.20 * f2),
                lum * (GOLD_WARM[2] * (0.7 + 0.3 * f1) + CYAN_GLOW[2] * 0.20 * f2),
            ];
            scale_rgba(rgb, color)
        }),
        GeneratorKind::Caustics => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let c1 = (u * 18.0 + v * 9.0 + phase).sin() * (u * 13.0 - v * 11.0 - phase).cos();
            let c2 = (u * 23.0 - v * 7.0 - phase).sin() * (u * 9.0 + v * 15.0 + phase).cos();
            let caustic = (0.5 * (c1 + c2)).clamp(0.0, 1.0).powf(1.8);
            let env = smoothstep(0.95, 0.15, ((u - 0.5).hypot(v - 0.5) * 1.4).min(1.0));
            let w = env * (0.22 + 0.78 * caustic);
            let rgb = [
                SAPPHIRE[0] * w
                    + CYAN_GLOW[0] * 0.65 * caustic * env
                    + GOLD_WARM[0] * 0.22 * (1.0 - caustic) * env,
                SAPPHIRE[1] * w
                    + CYAN_GLOW[1] * 0.65 * caustic * env
                    + GOLD_WARM[1] * 0.22 * (1.0 - caustic) * env,
                SAPPHIRE[2] * w
                    + CYAN_GLOW[2] * 0.65 * caustic * env
                    + GOLD_WARM[2] * 0.22 * (1.0 - caustic) * env,
            ];
            scale_rgba(rgb, color)
        }),
        GeneratorKind::CompassRose => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let (dx, dy) = ((u - 0.5) * 2.0, (v - 0.5) * 2.0);
            let r = dx.hypot(dy);
            let ang = dy.atan2(dx) + phase * 0.25;
            let ring_outer = (-((r - 0.82) / 0.025).powi(2)).exp();
            let ring_inner = (-((r - 0.56) / 0.020).powi(2)).exp();
            let ticks = (-((8.0 * ang).sin() / 0.12).powi(2)).exp()
                * smoothstep(0.74, 0.79, r)
                * smoothstep(0.89, 0.84, r);
            let star4 = (2.0 * ang).cos().abs().powf(8.0) * smoothstep(0.76, 0.10, r);
            let star8 = (4.0 * ang).cos().abs().powf(10.0) * smoothstep(0.54, 0.08, r);
            let core = (-(r / 0.12).powi(2)).exp() * (0.65 + 0.35 * breathe);
            let lum = (ring_outer * 0.7
                + ring_inner * 0.55
                + ticks * 0.5
                + star4 * 0.85
                + star8 * 0.5
                + core)
                .clamp(0.0, 1.0);
            let rgb = [
                lum * GOLD_BRIGHT[0],
                lum * GOLD_BRIGHT[1] + core * 0.12,
                lum * GOLD_BRIGHT[2] + star8 * 0.18,
            ];
            scale_rgba(rgb, color)
        }),
        _ => return super::scenes_odyssey::render(kind, t, n, color),
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_renders_cleanly_and_honors_tint() {
        for kind in GeneratorKind::ALL
            .into_iter()
            .filter(|k| k.category() == lumap_core::project::GeneratorCategory::Scenes)
        {
            let f = render(kind, 1.5, 48, [1.0, 1.0, 1.0, 1.0]).unwrap();
            assert_eq!((f.width, f.height), (48, 48));
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 40), "{kind:?}");
            let tinted = render(kind, 1.5, 16, [0.0, 1.0, 0.0, 0.5]).unwrap();
            assert!(tinted
                .rgba
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[3] == 128));
        }
    }
}
