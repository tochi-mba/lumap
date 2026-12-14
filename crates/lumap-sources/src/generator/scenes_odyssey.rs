//! Fourteen photorealistic Odyssey architectural, deep-sea, cosmic, and prismatic projection
//! scenes. Each is drawn at its photograph's own shape, ends softly at its border, throws
//! nothing where the photograph is dark, and closes its 12 s loop with no seam: whatever moves
//! through it goes round a whole number of times and is never seen to arrive or to vanish.

use super::canvas::{cover, off_line, smoothstep, Canvas};
use super::scenes::{come_and_go, settle, EmbeddedTex, CYAN_GLOW, GOLD_BRIGHT, GOLD_WARM};
use super::{hash, hsv_to_rgb};
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::{Arc, OnceLock};

/// How many streaks of rain fall in the alley at once, one to a column of the picture.
const RAIN: usize = 30;
/// How many paper cranes rise through the paper forest.
const CRANES: usize = 6;
/// How many stars glint in the stained glass.
const GLINTS: usize = 24;
/// How long each arm of a glint is, in the square measure.
const GLINT_ARM: f64 = 0.035;
/// How many fireflies rise over the village.
const FIREFLIES: usize = 14;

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

/// Where the point is on a square picture shown whole in the middle of the canvas (`0..1`
/// across and down it; outside that off the picture), and how much of the picture's light is
/// kept there: none on its outermost pixels and beyond, all of it 0.06 further in.
fn square_fit(c: &Canvas, u: f64, v: f64) -> (f64, f64, f64) {
    let (sx, sy) = c.sq(u, v);
    let (pu, pv) = (sx + 0.5, sy + 0.5);
    let border = pu.min(1.0 - pu).min(pv).min(1.0 - pv);
    let lip = 0.5 * c.px;
    (pu, pv, smoothstep(lip, lip + 0.06, border))
}

/// How much of a paper crane covers the point `(x, y)`, measured in half wingspans from its
/// body with `y` down: two tapering wings, raised or lowered by `flap` (`-1..=1`), a neck
/// ahead of it and a tail behind. `soft` is one pixel in the same measure. The left wing is
/// the brighter fold of the paper.
fn crane(x: f64, y: f64, flap: f64, soft: f64) -> f64 {
    let tip = -0.15 - 0.5 * flap;
    let wing = |side: f64, fold: f64| {
        let along = ((x * side + y * tip) / (1.0 + tip * tip)).clamp(0.0, 1.0);
        let off = (x - side * along).hypot(y - tip * along);
        fold * cover(0.17 * (1.0 - 0.85 * along) - off, soft)
    };
    let body = 0.85 * cover(0.055 - off_line(x, y, (0.0, -0.45), (0.0, 0.3)), soft);
    wing(-1.0, 1.0).max(wing(1.0, 0.7)).max(body)
}

/// A four-pointed glint at `(dx, dy)` from its middle (square measure): a bright core and two
/// thin arms. `thin` is how wide an arm is.
fn glint(dx: f64, dy: f64, thin: f64) -> f64 {
    if dx.abs() >= GLINT_ARM || dy.abs() >= GLINT_ARM {
        return 0.0;
    }
    let arm = |along: f64, across: f64| {
        (1.0 - along.abs() / GLINT_ARM).powi(2) * (-(across / thin).powi(2)).exp()
    };
    (-(dx * dx + dy * dy) / (0.006 * 0.006)).exp() + 0.7 * arm(dx, dy) + 0.7 * arm(dy, dx)
}

#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let cycle = (t / 12.0).rem_euclid(1.0);
    let phase = cycle * TAU;
    let breathe = 0.5 + 0.5 * phase.sin();

    let frame = match kind {
        GeneratorKind::AbyssalHallway => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = abyssal_tex().still(&GRID, [0.02, 0.96, 0.02, 0.96], &c, kind);
            let rays_u = 0.5 + 0.18 * phase.sin();
            // Bubbles rising: each is born near the floor and gone before the ceiling.
            let mut bubbles = c.layer();
            for k in 0..18 {
                let fk = f64::from(k);
                let bx = 0.18 + 0.64 * (0.5 + 0.5 * (fk * 1.93 + 0.7).sin());
                let by = (fk / 18.0 - cycle * (1.0 + f64::from(k % 2))).rem_euclid(1.0);
                let br = 0.004 + 0.002 * f64::from(k % 3);
                c.light(&mut bubbles, (bx, by), br, 0.45 * come_and_go(by, 0.1));
            }
            let bubbles = Arc::new(bubbles);
            let kept = Arc::clone(&bubbles);
            let wide = c.w as usize;
            let drawn = c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let ray =
                    (-(u - rays_u - (v - 0.1) * 0.25).powi(2) / 0.035).exp() * (1.0 - v).max(0.0);
                let shimmer =
                    0.85 + 0.15 * (u * 14.0 - v * 9.0 + phase).sin() * (u * 11.0 + v * 13.0).cos();
                let bub = bubbles[y as usize * wide + x as usize];
                settle(
                    [
                        base[0] * shimmer + CYAN_GLOW[0] * (ray * 0.22 + bub),
                        base[1] * shimmer + CYAN_GLOW[1] * (ray * 0.28 + bub),
                        base[2] * shimmer + CYAN_GLOW[2] * (ray * 0.34 + bub),
                    ],
                    c.vignette(u, v),
                )
            });
            super::scratch::give_layer(kept);
            drawn
        }
        GeneratorKind::OrbitalAirlock => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = airlock_tex().still(&GRID, [0.02, 0.96, 0.02, 0.96], &c, kind);
            let sun_u = 0.48 + 0.24 * phase.cos();
            let mut stars = c.layer();
            for k in 0..22 {
                let fk = f64::from(k);
                let sx = 0.22 + 0.56 * (0.5 + 0.5 * (fk * 2.13 + 0.3).sin());
                let sy = 0.18 + 0.42 * (0.5 + 0.5 * (fk * 3.07 + 1.1).cos());
                let tw = (0.4 + 0.6 * (phase * 2.0 + fk * 1.4).sin()).max(0.0);
                c.light(&mut stars, (sx, sy), 0.004, tw * 0.45);
            }
            let stars = Arc::new(stars);
            let kept = Arc::clone(&stars);
            let wide = c.w as usize;
            let drawn = c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let flare = (-((u - sun_u) / 0.24).powi(2) - ((v - 0.58) / 0.14).powi(2)).exp();
                let st = stars[y as usize * wide + x as usize];
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let tint = 0.90 + 0.18 * flare * smoothstep(0.08, 0.45, lum);
                settle(
                    [
                        base[0] * tint + GOLD_BRIGHT[0] * flare * 0.14 + st,
                        base[1] * tint + GOLD_BRIGHT[1] * flare * 0.12 + st,
                        base[2] * tint + CYAN_GLOW[2] * flare * 0.10 + st,
                    ],
                    c.vignette(u, v),
                )
            });
            super::scratch::give_layer(kept);
            drawn
        }
        GeneratorKind::EscherStairwell => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = escher_tex().still(&GRID, [0.0, 1.0, 0.0, 1.0], &c, kind);
            let lx = 0.5 + 0.25 * phase.sin();
            let ly = 0.5 + 0.28 * (phase * 2.0).cos();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let torch = (-((u - lx) / 0.28).powi(2) - ((v - ly) / 0.28).powi(2)).exp();
                let boost = 0.84 + 0.44 * torch + 0.08 * breathe;
                settle(
                    [
                        base[0] * boost + GOLD_WARM[0] * torch * 0.10,
                        base[1] * boost + GOLD_WARM[1] * torch * 0.08,
                        base[2] * boost + GOLD_WARM[2] * torch * 0.05,
                    ],
                    c.vignette(u, v),
                )
            })
        }
        GeneratorKind::BiolumJellyfish => {
            let tex = jelly_tex();
            let bob = 0.028 * phase.sin();
            let stretch = 1.0 + 0.055 * (phase - 0.8).cos();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (pu, pv, edge) = square_fit(&c, u, v);
                if edge <= 0.0 {
                    return [0.0; 3];
                }
                let su = (pu - 0.5) / stretch + 0.5;
                let sv = (pv - 0.5 - bob) * (1.0 / (2.0 - stretch)) + 0.5;
                let base = if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
                    tex.sample(su, sv, false)
                } else {
                    [0.0; 3]
                };
                let pulse = 0.85 + 0.28 * (0.5 + 0.5 * (phase * 2.0 - pv * 5.0).sin());
                settle([base[0] * pulse, base[1] * pulse, base[2] * pulse], edge)
            })
        }
        GeneratorKind::MonolithRift => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = rift_tex().still(&GRID, [0.0, 1.0, 0.0, 1.0], &c, kind);
            let pulse = 0.88 + 0.26 * (0.5 + 0.5 * (phase * 3.0).sin());
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let seam = (-((u - 0.5) / 0.14).powi(2)).exp();
                let surge = 0.5 + 0.5 * (v * 10.0 - phase * 2.0).sin();
                let boost = pulse + 0.35 * seam * surge;
                settle(
                    [
                        base[0] * boost + GOLD_BRIGHT[0] * seam * surge * 0.14,
                        base[1] * boost + GOLD_BRIGHT[1] * seam * surge * 0.10,
                        base[2] * boost + CYAN_GLOW[2] * seam * (1.0 - surge) * 0.12,
                    ],
                    c.vignette(u, v),
                )
            })
        }
        GeneratorKind::FloatingSaturn => {
            let tex = saturn_tex();
            let bob = 0.018 * phase.sin();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (pu, pv, edge) = square_fit(&c, u, v);
                if edge <= 0.0 {
                    return [0.0; 3];
                }
                let base = tex.sample(pu, (pv - bob).clamp(0.0, 1.0), false);
                let ring_zone = (-((pv - 0.52 - bob) / 0.12).powi(2)).exp();
                let glints = (0.5 + 0.5 * (pu * 36.0 + pv * 18.0 + phase * 2.0).sin()).powi(6);
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let shimmer =
                    1.0 + 0.14 * breathe + 0.35 * ring_zone * glints * smoothstep(0.08, 0.35, lum);
                settle(
                    [base[0] * shimmer, base[1] * shimmer, base[2] * shimmer],
                    edge,
                )
            })
        }
        GeneratorKind::NocturnalAlley => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = alley_tex().still(&GRID, [0.02, 0.96, 0.02, 0.96], &c, kind);
            let car = (0.5 + 0.5 * phase.sin()).powf(1.8);
            // Rain: one streak to a column, each falling from above the picture to below it a
            // whole number of times a loop, at its own pace.
            let rain: [(f64, f64, f64); RAIN] = std::array::from_fn(|i| {
                let k = i as i64;
                let at = (i as f64 + 0.25 + 0.5 * hash(k, 83, 1)) / RAIN as f64;
                let falls = 9.0 + (hash(k, 89, 2) * 7.0).floor();
                let head = (falls * cycle + hash(k, 97, 3)).rem_euclid(1.0) * 1.3 - 0.15;
                (at, head, 0.45 + 0.55 * hash(k, 101, 4))
            });
            let thin = 0.0035_f64.max(c.px);
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let mist = (-((u - 0.5) / 0.26).powi(2) - ((v - 0.55) / 0.24).powi(2)).exp();
                let wet_glint = 0.90 + 0.15 * smoothstep(0.45, 0.95, v) * (phase + u * 18.0).sin();
                let (at, head, weight) = rain[((u * RAIN as f64) as usize).min(RAIN - 1)];
                // How far above the streak's head the point is: the streak trails up from it.
                let above = (head - v) * c.ay;
                let fall = if above > -c.px && above < 0.09 {
                    let aside = ((u - at) * c.ax - 0.04 * above).abs();
                    weight
                        * (1.0 - aside / thin).max(0.0)
                        * cover(above, c.px)
                        * (1.0 - above / 0.09)
                } else {
                    0.0
                };
                // The rain shows most where the lamps light the mist.
                let wet = fall * (0.20 + 0.30 * mist);
                settle(
                    [
                        base[0] * wet_glint + GOLD_BRIGHT[0] * mist * car * 0.24 + 0.62 * wet,
                        base[1] * wet_glint + GOLD_BRIGHT[1] * mist * car * 0.18 + 0.74 * wet,
                        base[2] * wet_glint + CYAN_GLOW[2] * mist * 0.06 + 0.95 * wet,
                    ],
                    c.vignette(u, v),
                )
            })
        }
        GeneratorKind::TesseractPrism => {
            let tex = tesseract_tex();
            let bob = 0.018 * (phase * 2.0).sin();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (pu, pv, edge) = square_fit(&c, u, v);
                if edge <= 0.0 {
                    return [0.0; 3];
                }
                let base = tex.sample(pu, (pv - bob).clamp(0.0, 1.0), false);
                let ang = (pv - 0.5).atan2(pu - 0.5);
                let r = (pu - 0.5).hypot(pv - 0.5);
                let spec = 0.5 + 0.5 * (ang * 4.0 + phase).sin();
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let disp = smoothstep(0.12, 0.55, lum) * smoothstep(0.55, 0.05, r);
                settle(
                    [
                        base[0] * (0.92 + 0.22 * spec) + GOLD_BRIGHT[0] * disp * spec * 0.14,
                        base[1] * (0.92 + 0.22 * breathe) + GOLD_BRIGHT[1] * disp * 0.08,
                        base[2] * (0.92 + 0.22 * (1.0 - spec))
                            + CYAN_GLOW[2] * disp * (1.0 - spec) * 0.16,
                    ],
                    edge,
                )
            })
        }
        GeneratorKind::GhibliWorkshop => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = ghibli_workshop_tex().still(&GRID, [0.0, 1.0, 0.0, 1.0], &c, kind);
            let glow = 0.88 + 0.22 * breathe;
            // The lantern's flame wavers: three slow ripples that each come round a whole
            // number of times a loop. It dims and brightens a little; it never flashes.
            let flicker = 1.0
                + 0.10 * (phase * 17.0 + 0.6).sin()
                + 0.06 * (phase * 29.0 + 2.1).sin()
                + 0.04 * (phase * 43.0).sin();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let lantern =
                    flicker * (-((u - 0.64) / 0.24).powi(2) - ((v - 0.56) / 0.24).powi(2)).exp();
                settle(
                    [
                        base[0] * (glow + 0.26 * lantern) + GOLD_BRIGHT[0] * lantern * 0.14,
                        base[1] * (glow + 0.22 * lantern) + GOLD_WARM[1] * lantern * 0.10,
                        base[2] * glow,
                    ],
                    c.vignette(u, v),
                )
            })
        }
        GeneratorKind::NeonSubway => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = neon_subway_tex().still(&GRID, [0.0, 1.0, 0.0, 1.0], &c, kind);
            // The band of light comes in from above the picture and leaves below it, so the
            // loop starts and ends with it out of sight.
            let ring_v = 1.6 * cycle - 0.3;
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let sweep = (-(((v - ring_v).abs()) / 0.12).powi(2)).exp();
                settle(
                    [
                        base[0] * 0.94 + GOLD_BRIGHT[0] * sweep * 0.14,
                        base[1] * 0.94 + CYAN_GLOW[1] * sweep * 0.18,
                        base[2] * 0.96 + CYAN_GLOW[2] * sweep * 0.22,
                    ],
                    c.vignette(u, v),
                )
            })
        }
        GeneratorKind::PaperForest => {
            let tex = paper_forest_tex();
            let sway = 0.008 * phase.sin();
            // Golden paper cranes rising between the trees, each with its own wingspan and
            // wingbeat: how much of every pixel is paper.
            let mut paper = c.layer();
            for k in 0..CRANES {
                let k = k as i64;
                let rises = 1.0 + (hash(k, 103, 1) * 2.0).floor();
                let life = (rises * cycle + hash(k, 107, 2)).rem_euclid(1.0);
                let drift = (phase * (1.0 + rises) + TAU * hash(k, 113, 4)).sin();
                let beats = 16.0 + (hash(k, 131, 6) * 9.0).floor();
                let at = (
                    0.14 + 0.72 * hash(k, 109, 3) + 0.05 * drift,
                    1.10 - 1.20 * life,
                );
                // Half its wingspan, in the square measure.
                let span = 0.030 + 0.022 * hash(k, 127, 5);
                let flap = (phase * beats + TAU * hash(k, 137, 7)).sin();
                let there = 0.9 * come_and_go(life, 0.08);
                c.around(at, (1.3 * span, 1.3 * span), |i, dx, dy| {
                    let covered = there * crane(dx / span, dy / span, flap, c.px / span);
                    paper[i] = 1.0 - (1.0 - paper[i]) * (1.0 - covered);
                });
            }
            let paper = Arc::new(paper);
            let kept = Arc::clone(&paper);
            let wide = c.w as usize;
            let drawn = c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = tex.sample((u + sway * (1.0 - v)).clamp(0.0, 1.0), v, false);
                let core = (-((u - 0.5) / 0.26).powi(2) - ((v - 0.55) / 0.30).powi(2)).exp();
                let warmth = 0.88 + 0.22 * breathe + 0.16 * core;
                let mut rgb = [
                    base[0] * warmth + GOLD_WARM[0] * core * 0.08,
                    base[1] * warmth + GOLD_WARM[1] * core * 0.06,
                    base[2] * (0.90 + 0.14 * breathe),
                ];
                let folded = paper[y as usize * wide + x as usize];
                for (part, gold) in rgb.iter_mut().zip(GOLD_BRIGHT) {
                    *part += (gold - *part) * folded;
                }
                settle(rgb, c.vignette(u, v))
            });
            super::scratch::give_layer(kept);
            drawn
        }
        GeneratorKind::UkiyoeStorm => {
            let tex = ukiyoe_storm_tex();
            let flash = (-((cycle - 0.35).abs() / 0.04).powi(2)).exp();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let su = (u + 0.012 * (phase + v * 6.0).sin()).clamp(0.0, 1.0);
                let base = tex.sample(su, v, false);
                settle(
                    [
                        base[0] * (0.92 + 0.28 * flash) + GOLD_BRIGHT[0] * flash * 0.14,
                        base[1] * (0.92 + 0.26 * flash) + GOLD_BRIGHT[1] * flash * 0.12,
                        base[2] * (0.94 + 0.24 * flash) + CYAN_GLOW[2] * flash * 0.10,
                    ],
                    c.vignette(u, v),
                )
            })
        }
        GeneratorKind::StainedGlassWaltz => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = stained_glass_tex().still(&GRID, [0.0, 1.0, 0.0, 1.0], &c, kind);
            let sweep_u = 0.5 + 0.35 * phase.sin();
            // Stars in the glass, each its own colour, twinkling at its own pace and brightest
            // as the ray of light passes over it.
            let thin = 0.0022_f64.max(0.6 * c.px);
            let mut stars = vec![[0.0_f32; 3]; c.w as usize * c.h as usize];
            for k in 0..GLINTS {
                let k = k as i64;
                let su = 0.10 + 0.80 * hash(k, 139, 1);
                let sv = 0.08 + 0.84 * hash(k, 149, 2);
                let beats = 3.0 + (hash(k, 157, 4) * 5.0).floor();
                let twinkle = (phase * beats + TAU * hash(k, 163, 5))
                    .sin()
                    .max(0.0)
                    .powi(3);
                let in_ray = (-((su - sweep_u) / 0.18).powi(2)).exp();
                let lit = 0.8 * twinkle * (0.25 + 0.75 * in_ray);
                if lit <= 0.0 {
                    continue;
                }
                let hue = hsv_to_rgb(hash(k, 151, 3), 0.55, 1.0);
                c.around((su, sv), (GLINT_ARM, GLINT_ARM), |i, dx, dy| {
                    let shine = lit * glint(dx, dy, thin);
                    for (part, tone) in stars[i].iter_mut().zip(hue) {
                        *part += (tone * shine) as f32;
                    }
                });
            }
            let stars = Arc::new(stars);
            let wide = c.w as usize;
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let ray = (-((u - sweep_u) / 0.18).powi(2)).exp() * (0.6 + 0.4 * (v * 5.0).sin());
                let boost = 0.90 + 0.24 * ray + 0.10 * breathe;
                let mut rgb = [
                    base[0] * boost + GOLD_BRIGHT[0] * ray * 0.10,
                    base[1] * boost,
                    base[2] * boost + CYAN_GLOW[2] * ray * 0.08,
                ];
                for (part, shine) in rgb.iter_mut().zip(stars[y as usize * wide + x as usize]) {
                    *part += f64::from(shine);
                }
                settle(rgb, c.vignette(u, v))
            })
        }
        GeneratorKind::StopmotionVillage => {
            static GRID: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
            let still = stopmotion_village_tex().still(&GRID, [0.0, 1.0, 0.0, 1.0], &c, kind);
            let ff = 0.5 + 0.5 * (phase * 2.0).sin();
            // Fireflies rising from the ground, wandering and blinking, each lit up out of
            // the dark and gone again before it has climbed out of the picture: a bright
            // middle in a wider, fainter halo.
            let mut flies = c.layer();
            for k in 0..FIREFLIES {
                let k = k as i64;
                let rises = 1.0 + (hash(k, 167, 1) * 2.0).floor();
                let life = (rises * cycle + hash(k, 173, 2)).rem_euclid(1.0);
                let wander = (phase * (2.0 + rises) + TAU * hash(k, 179, 3)).sin();
                let blinks = 5.0 + (hash(k, 191, 5) * 7.0).floor();
                let blink = (0.5 + 0.5 * (phase * blinks + TAU * hash(k, 193, 6)).sin()).powi(2);
                let at = (
                    0.10 + 0.80 * hash(k, 181, 4) + 0.035 * wander,
                    0.94 - 0.70 * life,
                );
                let r = 0.005 + 0.004 * hash(k, 197, 7);
                let lit = (0.25 + 0.75 * blink) * come_and_go(life, 0.15);
                c.light(&mut flies, at, 3.0 * r, 0.25 * lit);
                c.light(&mut flies, at, r, lit);
            }
            let flies = Arc::new(flies);
            let kept = Arc::clone(&flies);
            let wide = c.w as usize;
            let drawn = c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = still.at((x, y), (u, v));
                let warm = (-((u - 0.35) / 0.22).powi(2) - ((v - 0.58) / 0.22).powi(2)).exp();
                let fly = flies[y as usize * wide + x as usize];
                settle(
                    [
                        base[0] * (0.90 + 0.22 * warm + 0.08 * ff)
                            + GOLD_WARM[0] * warm * 0.08
                            + fly,
                        base[1] * (0.90 + 0.18 * warm + 0.06 * ff)
                            + GOLD_WARM[1] * warm * 0.05
                            + 0.93 * fly,
                        base[2] * (0.90 + 0.08 * breathe) + 0.45 * fly,
                    ],
                    c.vignette(u, v),
                )
            });
            super::scratch::give_layer(kept);
            drawn
        }
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_square_picture_is_shown_whole_in_the_middle_of_any_canvas() {
        let square = Canvas::new(128, 128);
        assert_eq!(
            square_fit(&square, 0.25, 0.75),
            (0.25, 0.75, 1.0),
            "a square canvas is the picture"
        );
        assert!(
            square_fit(&square, 0.5, 0.5 / 128.0).2 < 1e-9,
            "black on its last pixels"
        );
        // On a wide canvas it keeps its shape in the middle, and the sides are off it.
        let wide = Canvas::new(256, 128);
        assert_eq!(square_fit(&wide, 0.5, 0.5), (0.5, 0.5, 1.0));
        let (pu, _, edge) = square_fit(&wide, 0.25, 0.5);
        assert_eq!(
            (pu, edge),
            (0.0, 0.0),
            "a quarter in is the picture's left edge"
        );
        let (pu, _, edge) = square_fit(&wide, 0.1, 0.5);
        assert!(pu < 0.0 && edge == 0.0, "and further out is off it");
        let tall = Canvas::new(128, 256);
        assert_eq!(square_fit(&tall, 0.5, 0.75).1, 1.0);
        assert_eq!(square_fit(&tall, 0.5, 0.9).2, 0.0);
    }

    #[test]
    fn a_crane_has_two_wings_a_neck_and_a_tail() {
        let soft = 0.05;
        assert_eq!(crane(0.0, 0.0, 0.0, soft), 1.0, "where the wings meet");
        // Half way along each wing, on its middle line: the left is the brighter fold.
        let (left, right) = (
            crane(-0.5, -0.075, 0.0, soft),
            crane(0.5, -0.075, 0.0, soft),
        );
        assert_eq!((left, right), (1.0, 0.7));
        assert_eq!(crane(0.0, -0.4, 0.0, soft), 0.85, "the neck ahead");
        assert_eq!(crane(0.0, 0.25, 0.0, soft), 0.85, "the tail behind");
        // Wings up, wings down: the tip moves and the paper with it.
        assert!(crane(-0.9, -0.585, 1.0, soft) > 0.5, "raised");
        assert_eq!(crane(-0.9, -0.585, -1.0, soft), 0.0);
        assert!(crane(-0.9, 0.315, -1.0, soft) > 0.5, "lowered");
        // Nothing beyond the wing tips or far from the body.
        assert_eq!(crane(1.25, 0.0, 0.0, soft), 0.0);
        assert_eq!(crane(0.6, 0.9, 0.0, soft), 0.0);
    }

    #[test]
    fn a_glint_is_a_core_with_four_thin_arms() {
        let thin = 0.0022;
        assert!(
            (glint(0.0, 0.0, thin) - 2.4).abs() < 1e-12,
            "core and both arms"
        );
        assert!(glint(0.02, 0.0, thin) > 0.1, "along an arm");
        assert!(glint(0.0, -0.02, thin) > 0.1, "and the other");
        assert!(glint(0.02, 0.02, thin) < 1e-9, "dark between the arms");
        assert_eq!(glint(0.035, 0.0, thin), 0.0, "and it ends");
        assert_eq!(glint(0.0, 0.05, thin), 0.0);
    }

    /// The outermost ring of pixels.
    fn ring(f: &Frame) -> Vec<[u8; 4]> {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        let mut out = Vec::new();
        for x in 0..w {
            out.push(f.pixel(x, 0));
            out.push(f.pixel(x, h - 1));
        }
        for y in 0..h {
            out.push(f.pixel(0, y));
            out.push(f.pixel(w - 1, y));
        }
        out
    }

    /// The scenes this file draws.
    const ODYSSEY: [GeneratorKind; 14] = [
        GeneratorKind::AbyssalHallway,
        GeneratorKind::OrbitalAirlock,
        GeneratorKind::EscherStairwell,
        GeneratorKind::BiolumJellyfish,
        GeneratorKind::MonolithRift,
        GeneratorKind::FloatingSaturn,
        GeneratorKind::NocturnalAlley,
        GeneratorKind::TesseractPrism,
        GeneratorKind::GhibliWorkshop,
        GeneratorKind::NeonSubway,
        GeneratorKind::PaperForest,
        GeneratorKind::UkiyoeStorm,
        GeneratorKind::StainedGlassWaltz,
        GeneratorKind::StopmotionVillage,
    ];

    #[test]
    fn every_odyssey_scene_ends_in_black_and_shows_its_picture() {
        for kind in ODYSSEY {
            let own = crate::generator::native_size(kind);
            // Its own size, a small square, and a wide and a tall canvas.
            for (w, h) in [own, (48, 48), (96, 54), (54, 96)] {
                for t in [0.0, 4.2, 11.99] {
                    let f = render(kind, t, Canvas::new(w, h), [1.0; 4]).unwrap();
                    assert_eq!((f.width, f.height), (w, h), "{kind:?}");
                    assert!(
                        ring(&f).iter().all(|p| *p == [0, 0, 0, 255]),
                        "{kind:?} at {w}x{h}, {t} s: the border is black"
                    );
                    assert!(
                        f.rgba.chunks_exact(4).any(|p| p[0] > 40 || p[2] > 40),
                        "{kind:?} at {w}x{h}, {t} s shows something"
                    );
                }
            }
        }
        // And it draws nothing that is not its own.
        assert!(render(GeneratorKind::Plasma, 0.0, Canvas::new(8, 8), [1.0; 4]).is_none());
    }

    #[test]
    fn rain_falls_through_the_alley_and_the_loop_closes() {
        let c = Canvas::new(96, 170);
        let start = render(GeneratorKind::NocturnalAlley, 0.0, c, [1.0; 4]).unwrap();
        let end = render(GeneratorKind::NocturnalAlley, 12.0, c, [1.0; 4]).unwrap();
        assert_eq!(start.rgba, end.rgba, "the loop closes");
        let a = render(GeneratorKind::NocturnalAlley, 3.0, c, [1.0; 4]).unwrap();
        let b = render(GeneratorKind::NocturnalAlley, 3.1, c, [1.0; 4]).unwrap();
        let moved = a
            .rgba
            .chunks_exact(4)
            .zip(b.rgba.chunks_exact(4))
            .filter(|(p, q)| p[2].abs_diff(q[2]) > 6)
            .count();
        assert!(moved > 20, "{moved} pixels changed as the rain fell");
    }
}
