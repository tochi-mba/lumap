//! Eight photorealistic Odyssey architectural, deep-sea, cosmic, and prismatic projection scenes.

use super::scenes::{
    scale_rgba, smoothstep, uv_at, EmbeddedTex, CYAN_GLOW, GOLD_BRIGHT, GOLD_WARM,
};
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::OnceLock;

fn abyssal_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/abyssal_hallway.jpg"),
            1.14,
        )
    })
}

fn airlock_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/orbital_airlock.jpg"),
            1.12,
        )
    })
}

fn escher_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/escher_stairwell.jpg"),
            1.14,
        )
    })
}

fn jelly_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/biolum_jellyfish.jpg"),
            1.08,
        )
    })
}

fn rift_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/monolith_rift.jpg"),
            1.12,
        )
    })
}

fn saturn_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/floating_saturn.jpg"),
            1.08,
        )
    })
}

fn alley_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/nocturnal_alley.jpg"),
            1.14,
        )
    })
}

fn tesseract_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/tesseract_prism.jpg"),
            1.10,
        )
    })
}

fn ghibli_workshop_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/ghibli_workshop.jpg"),
            1.10,
        )
    })
}

fn neon_subway_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/neon_subway.jpg"),
            1.10,
        )
    })
}

fn paper_forest_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/paper_forest.jpg"),
            1.10,
        )
    })
}

fn ukiyoe_storm_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/ukiyoe_storm.jpg"),
            1.10,
        )
    })
}

fn stained_glass_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/stained_glass_waltz.jpg"),
            1.10,
        )
    })
}

fn stopmotion_village_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/stopmotion_village.jpg"),
            1.10,
        )
    })
}

#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, n: u32, color: [f32; 4]) -> Option<Frame> {
    let s = f64::from(n);
    let cycle = (t / 12.0).rem_euclid(1.0);
    let phase = cycle * TAU;
    let breathe = 0.5 + 0.5 * phase.sin();

    let frame = match kind {
        GeneratorKind::AbyssalHallway => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = abyssal_tex();
            let rays_u = 0.5 + 0.18 * phase.sin();
            let drops: [(f64, f64, f64); 18] = std::array::from_fn(|idx| {
                let k = idx as i32;
                let fk = f64::from(k);
                let bx = 0.18 + 0.64 * (0.5 + 0.5 * (fk * 1.93 + 0.7).sin());
                let by = (fk / 18.0 - cycle * (1.0 + f64::from(k % 2))).rem_euclid(1.0);
                let br = 0.004 + 0.002 * f64::from(k % 3);
                (bx, by, br)
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.02, 0.96, 0.02, 0.96], n, (x, y), (u, v));
                let ray =
                    (-(u - rays_u - (v - 0.1) * 0.25).powi(2) / 0.035).exp() * (1.0 - v).max(0.0);
                let shimmer =
                    0.85 + 0.15 * (u * 14.0 - v * 9.0 + phase).sin() * (u * 11.0 + v * 13.0).cos();
                let mut bub = 0.0;
                for (bx, by, br) in drops {
                    let dx = u - bx;
                    let dy = v - by;
                    let lim = br * 2.5;
                    if dx.abs() < lim && dy.abs() < lim {
                        let d2 = dx * dx + dy * dy;
                        if d2 < lim * lim {
                            bub += (-d2 / (br * br)).exp() * 0.45;
                        }
                    }
                }
                let rgb = [
                    base[0] * shimmer + CYAN_GLOW[0] * (ray * 0.22 + bub),
                    base[1] * shimmer + CYAN_GLOW[1] * (ray * 0.28 + bub),
                    base[2] * shimmer + CYAN_GLOW[2] * (ray * 0.34 + bub),
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::OrbitalAirlock => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = airlock_tex();
            let sun_u = 0.48 + 0.24 * phase.cos();
            let stars: [(f64, f64, f64); 22] = std::array::from_fn(|idx| {
                let k = idx as i32;
                let fk = f64::from(k);
                let sx = 0.22 + 0.56 * (0.5 + 0.5 * (fk * 2.13 + 0.3).sin());
                let sy = 0.18 + 0.42 * (0.5 + 0.5 * (fk * 3.07 + 1.1).cos());
                let tw = 0.4 + 0.6 * (phase * 2.0 + fk * 1.4).sin();
                (sx, sy, tw)
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.02, 0.96, 0.02, 0.96], n, (x, y), (u, v));
                let flare = (-((u - sun_u) / 0.24).powi(2) - ((v - 0.58) / 0.14).powi(2)).exp();
                let mut st = 0.0;
                for (sx, sy, tw) in stars {
                    let dx = u - sx;
                    let dy = v - sy;
                    if dx.abs() < 0.015 && dy.abs() < 0.015 {
                        let d2 = dx * dx + dy * dy;
                        if d2 < 0.015 * 0.015 {
                            st += (-d2 / (0.004 * 0.004)).exp() * tw * 0.45;
                        }
                    }
                }
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let tint = 0.90 + 0.18 * flare * smoothstep(0.08, 0.45, lum);
                let rgb = [
                    base[0] * tint + GOLD_BRIGHT[0] * flare * 0.14 + st,
                    base[1] * tint + GOLD_BRIGHT[1] * flare * 0.12 + st,
                    base[2] * tint + CYAN_GLOW[2] * flare * 0.10 + st,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::EscherStairwell => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = escher_tex();
            let lx = 0.5 + 0.25 * phase.sin();
            let ly = 0.5 + 0.28 * (phase * 2.0).cos();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.0, 1.0, 0.0, 1.0], n, (x, y), (u, v));
                let torch = (-((u - lx) / 0.28).powi(2) - ((v - ly) / 0.28).powi(2)).exp();
                let boost = 0.84 + 0.44 * torch + 0.08 * breathe;
                let rgb = [
                    base[0] * boost + GOLD_WARM[0] * torch * 0.10,
                    base[1] * boost + GOLD_WARM[1] * torch * 0.08,
                    base[2] * boost + GOLD_WARM[2] * torch * 0.05,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::BiolumJellyfish => {
            let tex = jelly_tex();
            let bob = 0.028 * phase.sin();
            let stretch = 1.0 + 0.055 * (phase - 0.8).cos();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let su = (u - 0.5) / stretch + 0.5;
                let sv = (v - 0.5 - bob) * (1.0 / (2.0 - stretch)) + 0.5;
                let base = if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
                    tex.sample(su, sv, false)
                } else {
                    [0.0; 3]
                };
                let pulse = 0.85 + 0.28 * (0.5 + 0.5 * (phase * 2.0 - v * 5.0).sin());
                let rgb = [base[0] * pulse, base[1] * pulse, base[2] * pulse];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::MonolithRift => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = rift_tex();
            let pulse = 0.88 + 0.26 * (0.5 + 0.5 * (phase * 3.0).sin());
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.0, 1.0, 0.0, 1.0], n, (x, y), (u, v));
                let seam = (-((u - 0.5) / 0.14).powi(2)).exp();
                let surge = 0.5 + 0.5 * (v * 10.0 - phase * 2.0).sin();
                let boost = pulse + 0.35 * seam * surge;
                let rgb = [
                    base[0] * boost + GOLD_BRIGHT[0] * seam * surge * 0.14,
                    base[1] * boost + GOLD_BRIGHT[1] * seam * surge * 0.10,
                    base[2] * boost + CYAN_GLOW[2] * seam * (1.0 - surge) * 0.12,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::FloatingSaturn => {
            let tex = saturn_tex();
            let bob = 0.018 * phase.sin();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample(u, (v - bob).clamp(0.0, 1.0), false);
                let ring_zone = (-((v - 0.52 - bob) / 0.12).powi(2)).exp();
                let glints = (0.5 + 0.5 * (u * 36.0 + v * 18.0 + phase * 2.0).sin()).powi(6);
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let shimmer =
                    1.0 + 0.14 * breathe + 0.35 * ring_zone * glints * smoothstep(0.08, 0.35, lum);
                let rgb = [base[0] * shimmer, base[1] * shimmer, base[2] * shimmer];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::NocturnalAlley => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = alley_tex();
            let car = (0.5 + 0.5 * phase.sin()).powf(1.8);
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.02, 0.96, 0.02, 0.96], n, (x, y), (u, v));
                let mist = (-((u - 0.5) / 0.26).powi(2) - ((v - 0.55) / 0.24).powi(2)).exp();
                let wet_glint = 0.90 + 0.15 * smoothstep(0.45, 0.95, v) * (phase + u * 18.0).sin();
                let rgb = [
                    base[0] * wet_glint + GOLD_BRIGHT[0] * mist * car * 0.24,
                    base[1] * wet_glint + GOLD_BRIGHT[1] * mist * car * 0.18,
                    base[2] * wet_glint + CYAN_GLOW[2] * mist * 0.06,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::TesseractPrism => {
            let tex = tesseract_tex();
            let bob = 0.018 * (phase * 2.0).sin();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample(u, (v - bob).clamp(0.0, 1.0), false);
                let ang = (v - 0.5).atan2(u - 0.5);
                let r = (u - 0.5).hypot(v - 0.5);
                let spec = 0.5 + 0.5 * (ang * 4.0 + phase).sin();
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let disp = smoothstep(0.12, 0.55, lum) * smoothstep(0.55, 0.05, r);
                let rgb = [
                    base[0] * (0.92 + 0.22 * spec) + GOLD_BRIGHT[0] * disp * spec * 0.14,
                    base[1] * (0.92 + 0.22 * breathe) + GOLD_BRIGHT[1] * disp * 0.08,
                    base[2] * (0.92 + 0.22 * (1.0 - spec))
                        + CYAN_GLOW[2] * disp * (1.0 - spec) * 0.16,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::GhibliWorkshop => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = ghibli_workshop_tex();
            let glow = 0.88 + 0.22 * breathe;
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.0, 1.0, 0.0, 1.0], n, (x, y), (u, v));
                let lantern = (-((u - 0.64) / 0.24).powi(2) - ((v - 0.56) / 0.24).powi(2)).exp();
                let rgb = [
                    base[0] * (glow + 0.26 * lantern) + GOLD_BRIGHT[0] * lantern * 0.14,
                    base[1] * (glow + 0.22 * lantern) + GOLD_WARM[1] * lantern * 0.10,
                    base[2] * glow,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::NeonSubway => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = neon_subway_tex();
            let ring_v = cycle;
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.0, 1.0, 0.0, 1.0], n, (x, y), (u, v));
                let sweep = (-(((v - ring_v).abs()) / 0.12).powi(2)).exp();
                let rgb = [
                    base[0] * 0.94 + GOLD_BRIGHT[0] * sweep * 0.14,
                    base[1] * 0.94 + CYAN_GLOW[1] * sweep * 0.18,
                    base[2] * 0.96 + CYAN_GLOW[2] * sweep * 0.22,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::PaperForest => {
            let tex = paper_forest_tex();
            let sway = 0.008 * phase.sin();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample((u + sway * (1.0 - v)).clamp(0.0, 1.0), v, false);
                let core = (-((u - 0.5) / 0.26).powi(2) - ((v - 0.55) / 0.30).powi(2)).exp();
                let warmth = 0.88 + 0.22 * breathe + 0.16 * core;
                let rgb = [
                    base[0] * warmth + GOLD_WARM[0] * core * 0.08,
                    base[1] * warmth + GOLD_WARM[1] * core * 0.06,
                    base[2] * (0.90 + 0.14 * breathe),
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::UkiyoeStorm => {
            let tex = ukiyoe_storm_tex();
            let flash = (-((cycle - 0.35).abs() / 0.04).powi(2)).exp();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let su = (u + 0.012 * (phase + v * 6.0).sin()).clamp(0.0, 1.0);
                let base = tex.sample(su, v, false);
                let rgb = [
                    base[0] * (0.92 + 0.28 * flash) + GOLD_BRIGHT[0] * flash * 0.14,
                    base[1] * (0.92 + 0.26 * flash) + GOLD_BRIGHT[1] * flash * 0.12,
                    base[2] * (0.94 + 0.24 * flash) + CYAN_GLOW[2] * flash * 0.10,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::StainedGlassWaltz => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = stained_glass_tex();
            let sweep_u = 0.5 + 0.35 * phase.sin();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.0, 1.0, 0.0, 1.0], n, (x, y), (u, v));
                let ray = (-((u - sweep_u) / 0.18).powi(2)).exp() * (0.6 + 0.4 * (v * 5.0).sin());
                let boost = 0.90 + 0.24 * ray + 0.10 * breathe;
                let rgb = [
                    base[0] * boost + GOLD_BRIGHT[0] * ray * 0.10,
                    base[1] * boost,
                    base[2] * boost + CYAN_GLOW[2] * ray * 0.08,
                ];
                scale_rgba(rgb, color)
            })
        }
        GeneratorKind::StopmotionVillage => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let tex = stopmotion_village_tex();
            let ff = 0.5 + 0.5 * (phase * 2.0).sin();
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let base = tex.sample_static(&GRID, [0.0, 1.0, 0.0, 1.0], n, (x, y), (u, v));
                let warm = (-((u - 0.35) / 0.22).powi(2) - ((v - 0.58) / 0.22).powi(2)).exp();
                let rgb = [
                    base[0] * (0.90 + 0.22 * warm + 0.08 * ff) + GOLD_WARM[0] * warm * 0.08,
                    base[1] * (0.90 + 0.18 * warm + 0.06 * ff) + GOLD_WARM[1] * warm * 0.05,
                    base[2] * (0.90 + 0.08 * breathe),
                ];
                scale_rgba(rgb, color)
            })
        }
        _ => return None,
    };
    Some(frame)
}
