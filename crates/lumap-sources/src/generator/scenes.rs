//! Curated architectural projection scenes: photorealistic embedded chambers, 3D rotating
//! sphere maps, cove moldings, water caustics, and cartographic instruments. A scene painted
//! from a photograph is drawn at the photograph's own shape (see `native_size`), ends softly
//! instead of at a hard edge, and throws nothing where the photograph is dark.

use super::canvas::{cover, smoothstep, Canvas};
use super::hash;
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::{Arc, OnceLock};

/// A painted pixel dimmer than this is thrown as nothing at all: the dark of a photograph is
/// never quite black, and a projector shows that as a grey haze over the whole surface.
pub(super) const DARK_FLOOR: f64 = 0.02;

/// Maximum aspect-ratio mismatch before a fixed-aspect scene stops cropping and instead
/// shows the picture whole with soft mirrored side fills.
#[cfg(test)]
pub(super) const ASPECT_CROP_LIMIT: f64 = 1.35;

/// How a fixed-aspect scene is fitted onto a surface of a different shape.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AspectFit {
    /// Shapes are within [`ASPECT_CROP_LIMIT`]: fill the surface by cropping evenly.
    Crop,
    /// Shapes differ by more than [`ASPECT_CROP_LIMIT`]: show the picture whole and fill
    /// the remaining margins with a soft, dimmed mirror of its edges.
    MirrorSides,
}

/// Chooses [`AspectFit::Crop`] when the two aspect ratios are within [`ASPECT_CROP_LIMIT`],
/// and [`AspectFit::MirrorSides`] otherwise.
#[cfg(test)]
pub(super) fn aspect_fit(src_aspect: f64, dst_aspect: f64) -> AspectFit {
    if !src_aspect.is_finite() || !dst_aspect.is_finite() || src_aspect <= 0.0 || dst_aspect <= 0.0
    {
        return AspectFit::Crop;
    }
    let ratio = (src_aspect / dst_aspect).max(dst_aspect / src_aspect);
    if ratio <= ASPECT_CROP_LIMIT {
        AspectFit::Crop
    } else {
        AspectFit::MirrorSides
    }
}

/// Triangle-wave reflection mapping any real coordinate smoothly into `0..=1`.
#[cfg(test)]
#[inline]
fn mirror_coord(t: f64) -> f64 {
    let p = t.rem_euclid(2.0);
    if p <= 1.0 {
        p
    } else {
        2.0 - p
    }
}

/// Samples a softly blurred mirrored version of `src` at `(su, sv)` using a 5x5 tent kernel.
#[cfg(test)]
fn sample_soft_mirror(src: &Frame, su: f64, sv: f64) -> [f64; 4] {
    const WEIGHTS: [f64; 5] = [1.0, 2.0, 3.0, 2.0, 1.0];
    let step_u = 2.0 / f64::from(src.width.max(1));
    let step_v = 2.0 / f64::from(src.height.max(1));
    let mut acc = [0.0; 4];
    let mut total = 0.0;
    for (oy, &wy) in WEIGHTS.iter().enumerate() {
        let v = mirror_coord(sv + (oy as f64 - 2.0) * step_v);
        for (ox, &wx) in WEIGHTS.iter().enumerate() {
            let u = mirror_coord(su + (ox as f64 - 2.0) * step_u);
            let w = wx * wy;
            let s = src.sample_bilinear(u, v);
            for ch in 0..4 {
                acc[ch] += s[ch] * w;
            }
            total += w;
        }
    }
    let inv = 1.0 / total;
    [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv]
}

/// Zeroes RGB on the outermost 1-pixel border while preserving alpha.
#[cfg(test)]
pub(super) fn zero_rgb_border(frame: &mut Frame) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w == 0 || h == 0 || !frame.is_consistent() {
        return;
    }
    for x in 0..w {
        for y in [0, h - 1] {
            let i = (y * w + x) * 4;
            frame.rgba[i] = 0;
            frame.rgba[i + 1] = 0;
            frame.rgba[i + 2] = 0;
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            let i = (y * w + x) * 4;
            frame.rgba[i] = 0;
            frame.rgba[i + 1] = 0;
            frame.rgba[i + 2] = 0;
        }
    }
}

/// Fits a fixed-aspect frame `src` onto `dst_w` by `dst_h` without stretching:
/// crops evenly when shapes are within [`ASPECT_CROP_LIMIT`], or shows `src` whole
/// with soft mirrored, dimmed sides otherwise. Preserves alpha and keeps the outer
/// 1-pixel border RGB black in [`AspectFit::MirrorSides`] mode.
#[cfg(test)]
pub(super) fn fit_frame(src: &Frame, dst_w: u32, dst_h: u32) -> Frame {
    let (dst_w, dst_h) = (dst_w.max(2), dst_h.max(2));
    if (src.width, src.height) == (dst_w, dst_h) {
        return src.clone();
    }
    let src_aspect = f64::from(src.width.max(1)) / f64::from(src.height.max(1));
    let dst_aspect = f64::from(dst_w) / f64::from(dst_h);
    let to_byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;

    match aspect_fit(src_aspect, dst_aspect) {
        AspectFit::Crop => {
            let (u_span, v_span) = if dst_aspect >= src_aspect {
                (1.0, src_aspect / dst_aspect)
            } else {
                (dst_aspect / src_aspect, 1.0)
            };
            let (u0, v0) = (0.5 * (1.0 - u_span), 0.5 * (1.0 - v_span));
            Frame::from_fn(dst_w, dst_h, |x, y| {
                let u = (f64::from(x) + 0.5) / f64::from(dst_w);
                let v = (f64::from(y) + 0.5) / f64::from(dst_h);
                let s = src.sample_bilinear(u0 + u * u_span, v0 + v * v_span);
                [to_byte(s[0]), to_byte(s[1]), to_byte(s[2]), to_byte(s[3])]
            })
        }
        AspectFit::MirrorSides => {
            let (inner_u, inner_v) = if dst_aspect >= src_aspect {
                (src_aspect / dst_aspect, 1.0)
            } else {
                (1.0, dst_aspect / src_aspect)
            };
            let (u0, v0) = (0.5 * (1.0 - inner_u), 0.5 * (1.0 - inner_v));
            let mut out = Frame::from_fn(dst_w, dst_h, |x, y| {
                let u = (f64::from(x) + 0.5) / f64::from(dst_w);
                let v = (f64::from(y) + 0.5) / f64::from(dst_h);
                let su = (u - u0) / inner_u;
                let sv = (v - v0) / inner_v;
                if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
                    let s = src.sample_bilinear(su, sv);
                    [to_byte(s[0]), to_byte(s[1]), to_byte(s[2]), to_byte(s[3])]
                } else {
                    let du = if su < 0.0 {
                        (0.0 - su) * inner_u / u0.max(1e-6)
                    } else if su > 1.0 {
                        (su - 1.0) * inner_u / u0.max(1e-6)
                    } else {
                        0.0
                    };
                    let dv = if sv < 0.0 {
                        (0.0 - sv) * inner_v / v0.max(1e-6)
                    } else if sv > 1.0 {
                        (sv - 1.0) * inner_v / v0.max(1e-6)
                    } else {
                        0.0
                    };
                    let dist = du.max(dv).clamp(0.0, 1.0);
                    let gain = 0.45 * (1.0 - 0.65 * smoothstep(0.0, 1.0, dist));
                    let s = sample_soft_mirror(src, su, sv);
                    [
                        to_byte(s[0] * gain),
                        to_byte(s[1] * gain),
                        to_byte(s[2] * gain),
                        to_byte(s[3]),
                    ]
                }
            });
            zero_rgb_border(&mut out);
            out
        }
    }
}

pub(super) struct EmbeddedTex {
    width: usize,
    height: usize,
    /// Normalized linear-friendly `[r, g, b]` in `0..=1`, row-major.
    rgb: Vec<[f32; 3]>,
}

/// A photograph cut to the part a scene shows, ready to be read at every pixel of one canvas.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(super) struct Still {
    tex: &'static EmbeddedTex,
    /// The cut sampled once for all at the canvas's size, when that is the scene's own size.
    grid: Option<&'static [[f32; 3]]>,
    /// `[u0, u_span, v0, v_span]` of the cut in the photograph.
    bounds: [f64; 4],
    wide: usize,
}

#[allow(dead_code)]
impl Still {
    /// The photograph at pixel `px` of the canvas, whose middle is at `uv`.
    pub(super) fn at(&self, px: (u32, u32), uv: (f64, f64)) -> [f64; 3] {
        if let Some(grid) = self.grid {
            let c = grid[px.1 as usize * self.wide + px.0 as usize];
            [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
        } else {
            let [u0, u_span, v0, v_span] = self.bounds;
            self.tex
                .sample(u0 + u_span * uv.0, v0 + v_span * uv.1, false)
        }
    }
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

    /// The part of the photograph inside `bounds` (`[u0, u_span, v0, v_span]`), for the canvas
    /// `c`. When the canvas is the size `kind` is shown at, the cut is sampled once for all
    /// into `cache` and read back from it on every later frame; a canvas of any other size
    /// samples the photograph itself.
    #[allow(dead_code)]
    pub(super) fn still(
        &'static self,
        cache: &'static OnceLock<Vec<[f32; 3]>>,
        bounds: [f64; 4],
        c: &Canvas,
        kind: GeneratorKind,
    ) -> Still {
        let grid = ((c.w, c.h) == super::native_size(kind)).then(|| {
            cache
                .get_or_init(|| {
                    let [u0, u_span, v0, v_span] = bounds;
                    let mut out = Vec::with_capacity(c.w as usize * c.h as usize);
                    for y in 0..c.h {
                        for x in 0..c.w {
                            let (u, v) = c.uv(x, y);
                            let rgb = self.sample(u0 + u_span * u, v0 + v_span * v, false);
                            out.push([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32]);
                        }
                    }
                    out
                })
                .as_slice()
        });
        Still {
            tex: self,
            grid,
            bounds,
            wide: c.w as usize,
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

mod drawn;

/// Makes a painted pixel fit to throw at a wall. `edge` is how much of the picture's light is
/// kept here (0 at its border, see `Canvas::vignette`). What is left under [`DARK_FLOOR`]
/// becomes true black, and the rest is stretched down to meet it so no step shows where the
/// dark begins.
pub(super) fn settle(rgb: [f64; 3], edge: f64) -> [f64; 3] {
    let peak = rgb[0].max(rgb[1]).max(rgb[2]) * edge;
    if peak < DARK_FLOOR {
        return [0.0; 3];
    }
    let keep = edge * (peak - DARK_FLOOR) / ((1.0 - DARK_FLOOR) * peak);
    [rgb[0] * keep, rgb[1] * keep, rgb[2] * keep]
}

/// How much of something that comes and goes is there, `life` of the way through its time
/// (`0..1`): it fades in over the first `fade` of it and out over the last, so it is never
/// seen to appear or to vanish.
pub(super) fn come_and_go(life: f64, fade: f64) -> f64 {
    smoothstep(0.0, fade, life) * smoothstep(1.0, 1.0 - fade, life)
}

pub(super) const GOLD_WARM: [f64; 3] = [0.94, 0.66, 0.32];
pub(super) const GOLD_BRIGHT: [f64; 3] = [1.00, 0.85, 0.56];
pub(super) const CYAN_GLOW: [f64; 3] = [0.36, 0.86, 1.00];
pub(super) const SAPPHIRE: [f64; 3] = [0.11, 0.44, 0.78];

/// One net of the caustics: a lattice of cells, `cells` of them to the picture's short side,
/// each with a point wandering round its middle. Light gathers on the seams between the
/// cells, the way it does on the floor of a pool, and the points go round a whole number of
/// times in a loop of the scene, so the loop has no seam of its own.
struct Net {
    cells: f64,
    from: (i64, i64),
    size: (i64, i64),
    points: Vec<(f64, f64)>,
}

impl Net {
    /// The net over the whole of `c` at `phase` (one turn, `0..TAU`, a loop).
    fn over(c: &Canvas, cells: f64, seed: i64, phase: f64) -> Self {
        let half = (0.5 * c.ax * cells, 0.5 * c.ay * cells);
        // Every cell a pixel can be in, and one more all round for its neighbours.
        let from = ((-half.0).floor() as i64 - 1, (-half.1).floor() as i64 - 1);
        let size = (
            half.0.floor() as i64 - from.0 + 2,
            half.1.floor() as i64 - from.1 + 2,
        );
        let mut points = Vec::with_capacity((size.0 * size.1).max(0) as usize);
        for cy in from.1..from.1 + size.1 {
            for cx in from.0..from.0 + size.0 {
                let turns = if hash(cx, cy, seed + 2) < 0.5 {
                    1.0
                } else {
                    2.0
                };
                let way = if hash(cx, cy, seed + 3) < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                let angle = TAU * hash(cx, cy, seed) + way * turns * phase;
                let reach = 0.16 + 0.20 * hash(cx, cy, seed + 1);
                points.push((
                    cx as f64 + 0.5 + reach * angle.cos(),
                    cy as f64 + 0.5 + reach * angle.sin(),
                ));
            }
        }
        Self {
            cells,
            from,
            size,
            points,
        }
    }

    /// How far the point (square measure) is from a seam, in cells: the distance to the second
    /// nearest wandering point less the distance to the nearest, 0 on a seam.
    fn off_seam(&self, x: f64, y: f64) -> f64 {
        let (gx, gy) = (x * self.cells, y * self.cells);
        let (ix, iy) = (
            gx.floor() as i64 - self.from.0,
            gy.floor() as i64 - self.from.1,
        );
        let (mut nearest, mut second) = (f64::MAX, f64::MAX);
        for cy in (iy - 1).max(0)..(iy + 2).min(self.size.1) {
            for cx in (ix - 1).max(0)..(ix + 2).min(self.size.0) {
                let (px, py) = self.points[(cy * self.size.0 + cx) as usize];
                let d2 = (gx - px) * (gx - px) + (gy - py) * (gy - py);
                if d2 < nearest {
                    second = nearest;
                    nearest = d2;
                } else if d2 < second {
                    second = d2;
                }
            }
        }
        second.sqrt() - nearest.sqrt()
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let cycle = (t / 12.0).rem_euclid(1.0);
    let phase = cycle * TAU;
    let breathe = 0.5 + 0.5 * phase.sin();
    // How many times its height the picture is wide: what is measured against half its width
    // is this much smaller measured against half its height.
    let shape = c.ax / c.ay;

    let frame = match kind {
        GeneratorKind::AstrolabeVault => {
            let spot_u = 0.5 + 0.26 * phase.sin();
            let spot_v = 0.44 + 0.14 * phase.cos();
            // Embers rising through the vault. Each fades in low down and out again high up,
            // so none is ever seen to jump back to where it started. They are measured as the
            // vault is, from its middle with its edges at -1 and 1: twice the picture's own
            // measure down, and as much across.
            let mut embers = c.layer();
            for k in 0..18 {
                let fk = f64::from(k);
                let mx = (fk * 2.399 + 0.4).sin() * 0.62;
                let spd = if k % 3 != 0 { 1.0 } else { 2.0 };
                let life = (fk / 18.0 - spd * cycle).rem_euclid(1.0);
                let my = life * 1.6 - 0.8;
                let tw = (0.45 + 0.55 * (phase * 2.0 + fk * 1.37).sin()) * come_and_go(life, 0.12);
                let sz = 0.0012 + 0.0006 * f64::from(k % 3);
                let reach = c.ay * (4.5 * sz).sqrt();
                c.around(
                    (0.5 + mx / 2.0, 0.5 + my / 2.0),
                    (reach, reach),
                    |i, dx, dy| {
                        let d2 = 4.0 * (dx * dx + dy * dy) / (c.ay * c.ay * sz);
                        if d2 < 18.0 {
                            embers[i] += tw * (-d2).exp();
                        }
                    },
                );
            }
            let embers = Arc::new(embers);
            let kept = Arc::clone(&embers);
            let wide = c.w as usize;
            let drawn = c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = drawn::vault(u, v, shape, phase);
                let lum = (base[0] + base[1] + base[2]) / 3.0;
                let du = (u - spot_u) / 0.34;
                let dv = (v - spot_v) / 0.26;
                let spot = (-(du * du + dv * dv)).exp();
                let boost = 0.88 + 0.14 * breathe + 0.48 * spot * smoothstep(0.10, 0.55, lum);
                let lu = (u - 0.5) * 2.0;
                let lv = (v - 0.5) * 2.0;
                let r_box = lu.abs().max(lv.abs());
                let rad = (lu * shape).hypot(lv);
                let core = (-(rad * rad) / 0.07).exp() * (0.14 + 0.10 * breathe);
                let e_glow = embers[y as usize * wide + x as usize];
                let rim =
                    smoothstep(1.0, 0.92, r_box) * (smoothstep(1.0, 0.80, r_box) * 0.40 + 0.60);
                let gold = core * 0.55 + e_glow * 0.55;
                settle(
                    [
                        base[0] * boost + GOLD_WARM[0] * gold,
                        base[1] * boost + GOLD_WARM[1] * gold + CYAN_GLOW[1] * core * 0.25,
                        base[2] * boost + GOLD_WARM[2] * gold + CYAN_GLOW[2] * core * 0.35,
                    ],
                    rim.min(c.vignette(u, v)),
                )
            });
            super::scratch::give_layer(kept);
            drawn
        }
        GeneratorKind::KyotoWindow => {
            // Rain running down the glass. A streak fades in at the top of the pane and out at
            // the bottom, so none pops back up. Streaks are measured in shares of the picture:
            // long and thin, leaning a little.
            let mut streaks = c.layer();
            for k in 0..24 {
                let fk = f64::from(k);
                let rx = 0.18 + (fk * 0.618_034).rem_euclid(0.64);
                let spd = if k % 3 != 0 { 2.0 } else { 3.0 };
                let life = (fk / 24.0 + spd * cycle).rem_euclid(1.0);
                let ry = 0.16 + 0.64 * life;
                let wt = (0.45 + 0.55 * (f64::from(k % 4) / 3.0)) * come_and_go(life, 0.12);
                c.around((rx, ry), (0.026 * c.ax, 0.12 * c.ay), |i, dx, dy| {
                    let (du, dv) = (dx / c.ax, dy / c.ay);
                    if dv.abs() < 0.12 {
                        let across = du - 0.015 * dv;
                        let d2 = (across / 0.0055).powi(2) + (dv / 0.042).powi(2);
                        if d2 < 18.0 {
                            streaks[i] += (-d2).exp() * wt;
                        }
                    }
                });
            }
            let streaks = Arc::new(streaks);
            let kept = Arc::clone(&streaks);
            let wide = c.w as usize;
            let bokeh_a = 0.65 + 0.35 * (phase + 0.3).sin();
            let bokeh_b = 0.65 + 0.35 * (phase + 0.9).cos();
            let drawn = c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = drawn::rain(u, v, shape, phase);
                let in_glass = smoothstep(0.15, 0.20, u)
                    * smoothstep(0.85, 0.80, u)
                    * smoothstep(0.16, 0.21, v)
                    * smoothstep(0.81, 0.76, v);
                let rain = if in_glass > 0.01 {
                    streaks[y as usize * wide + x as usize]
                } else {
                    0.0
                };
                let l1 = (-(((u - 0.38) / 0.06).powi(2) + ((v - 0.58) / 0.05).powi(2))).exp();
                let l2 = (-(((u - 0.61) / 0.06).powi(2) + ((v - 0.58) / 0.05).powi(2))).exp();
                let bokeh = l1 * bokeh_a + l2 * bokeh_b;
                let r_box = ((u - 0.5) * 2.0).abs().max(((v - 0.5) * 2.0).abs());
                let clip = smoothstep(1.0, 0.95, r_box);
                let lift = 0.90 + 0.10 * breathe;
                let (wet, lamp) = (0.24 * rain * in_glass, 0.32 * bokeh);
                settle(
                    [
                        base[0] * lift + CYAN_GLOW[0] * wet + GOLD_WARM[0] * lamp,
                        base[1] * lift + CYAN_GLOW[1] * wet + GOLD_WARM[1] * lamp,
                        base[2] * lift + CYAN_GLOW[2] * wet + GOLD_WARM[2] * lamp,
                    ],
                    clip.min(c.vignette(u, v)),
                )
            });
            super::scratch::give_layer(kept);
            drawn
        }
        GeneratorKind::CathedralCorridor => {
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let base = drawn::arcade(u, v, shape, phase);
                let lu = (u - 0.5) * 2.0;
                let lv = (v - 0.56) * 2.0;
                let r = lu.abs().max(lv.abs()).max(0.04);
                // Rings of light travelling down the corridor, each the same distance from the
                // last all the way round, so there is no line where one meets the next.
                let port = (2.6 * r.ln() + 2.0 * cycle - 0.10 + 0.5).rem_euclid(1.0) - 0.5;
                let ring = (-(port / 0.055).powi(2)).exp() * smoothstep(0.08, 0.45, r);
                let warm = smoothstep(0.35, 0.92, r);
                let cool = 1.0 - warm;
                let r_box = ((u - 0.5) * 2.0).abs().max(((v - 0.5) * 2.0).abs());
                let clip = smoothstep(1.0, 0.92, r_box);
                let lift = 0.86 + 0.16 * breathe;
                let (cold, gold) = (0.20 * ring * cool, 0.26 * ring * warm);
                settle(
                    [
                        base[0] * lift + CYAN_GLOW[0] * cold + GOLD_WARM[0] * gold,
                        base[1] * lift + CYAN_GLOW[1] * cold + GOLD_WARM[1] * gold,
                        base[2] * lift + CYAN_GLOW[2] * cold + GOLD_WARM[2] * gold,
                    ],
                    clip.min(c.vignette(u, v)),
                )
            })
        }
        GeneratorKind::KintsugiMoon => {
            let lx = 0.65 * phase.cos() - 0.35 * phase.sin();
            let ly = -0.36;
            let lz = 0.64;
            let l_len = (lx * lx + ly * ly + lz * lz).sqrt();
            // The moon's radius is 1 in its own measure, and 2.08 of those span the picture's
            // short side: round on any surface, with black all round it.
            let pixel = 2.08 * c.px;
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (sx, sy) = c.sq(u, v);
                let (ex, ey) = (sx * 2.08, sy * 2.08);
                let er = ex.hypot(ey);
                // The horizon: one clean edge a pixel soft, and nothing at all beyond it.
                let disc = cover(1.0 - er, pixel);
                if disc <= 0.0 {
                    return [0.0; 3];
                }
                // A pixel that straddles the horizon shows the moon's very edge.
                let (ex, ey, er) = if er > 1.0 {
                    (ex / er, ey / er, 1.0)
                } else {
                    (ex, ey, er)
                };
                let ez = (1.0 - ex * ex - ey * ey).max(0.0).sqrt();
                let ndotl = ((ex * lx + ey * ly + ez * lz) / l_len).clamp(0.0, 1.0);
                let lon = ex.atan2(ez) + phase;
                let lat = ey.clamp(-1.0, 1.0).asin();
                let moon = drawn::porcelain(lon, lat);
                let shade = 0.14 + 0.86 * ndotl.powf(1.35);
                // A rim of gold just inside the horizon, darkening into it.
                let corona = (-((er - 0.945) / 0.042).powi(2)).exp();
                let limb = disc * (0.45 + 0.55 * smoothstep(1.0, 0.95, er));
                let night = CYAN_GLOW.map(|part| part * 0.14 * corona * (1.0 - ndotl));
                [
                    (moon[0] * shade * 1.12 + GOLD_WARM[0] * 0.45 * corona) * limb,
                    (moon[1] * shade * 1.12 + GOLD_WARM[1] * 0.45 * corona + night[1]) * limb,
                    (moon[2] * shade * 1.12 + GOLD_WARM[2] * 0.45 * corona + night[2]) * limb,
                ]
            })
        }
        GeneratorKind::MoldingGlow => c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let du = u.min(1.0 - u) * c.ax;
            let dv = v.min(1.0 - v) * c.ay;
            let edge = du.min(dv);
            let outer = smoothstep(0.0, 0.015, edge);
            let band = (-((edge - 0.04) / 0.025).powi(2)).exp() * outer;
            let perim = if dv <= du {
                if v < 0.5 {
                    0.25 * u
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
            [
                lum * (GOLD_WARM[0] * (0.7 + 0.3 * f1) + CYAN_GLOW[0] * 0.20 * f2),
                lum * (GOLD_WARM[1] * (0.7 + 0.3 * f1) + CYAN_GLOW[1] * 0.20 * f2),
                lum * (GOLD_WARM[2] * (0.7 + 0.3 * f1) + CYAN_GLOW[2] * 0.20 * f2),
            ]
        }),
        GeneratorKind::Caustics => {
            // Two nets of light, one wide and one fine, drifting through each other: bright
            // where the water gathers the light on the seams of its cells, and black inside
            // them and beyond the pool.
            let wide = Arc::new(Net::over(&c, 4.5, 61, phase));
            let fine = Arc::new(Net::over(&c, 7.5, 67, phase));
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let pool = smoothstep(0.95, 0.15, ((u - 0.5).hypot(v - 0.5) * 1.4).min(1.0));
                if pool <= 0.0 {
                    return [0.0; 3];
                }
                let (px, py) = c.sq(u, v);
                let a = (1.0 - wide.off_seam(px, py) / 0.2).clamp(0.0, 1.0);
                let b = (1.0 - fine.off_seam(px, py) / 0.2).clamp(0.0, 1.0);
                let lines = a.powi(3) + 0.55 * b.powi(3);
                let glow = 0.5 * (a * a + b * b);
                // Where a seam of one net crosses a seam of the other the light is whitest.
                let cross = 0.45 * (a * b).powi(2);
                [
                    pool * (CYAN_GLOW[0] * lines + SAPPHIRE[0] * glow + GOLD_BRIGHT[0] * cross),
                    pool * (CYAN_GLOW[1] * lines + SAPPHIRE[1] * glow + GOLD_BRIGHT[1] * cross),
                    pool * (CYAN_GLOW[2] * lines + SAPPHIRE[2] * glow + GOLD_BRIGHT[2] * cross),
                ]
            })
        }
        GeneratorKind::CompassRose => c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (sx, sy) = c.sq(u, v);
            let (dx, dy) = (sx * 2.0, sy * 2.0);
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
            [
                lum * GOLD_BRIGHT[0],
                lum * GOLD_BRIGHT[1] + core * 0.12,
                lum * GOLD_BRIGHT[2] + star8 * 0.18,
            ]
        }),
        _ => return super::scenes_odyssey::render(kind, t, c, color),
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn scene_art_is_accounted_for_and_old_names_still_animate() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenes");
        let manifest = std::fs::read_to_string(assets.join("SOURCES.md")).unwrap();
        for entry in std::fs::read_dir(assets).unwrap() {
            let name = entry.unwrap().file_name();
            let name = name.to_str().unwrap();
            if name != "SOURCES.md" {
                assert!(manifest.contains(name), "{name}");
            }
        }
        for name in [
            "astrolabe_vault",
            "kyoto_window",
            "cathedral_corridor",
            "kintsugi_moon",
        ] {
            let kind: GeneratorKind =
                serde_json::from_value(serde_json::Value::String(name.into())).unwrap();
            for (w, h) in [(128, 64), (64, 128)] {
                let frames: Vec<_> = [0.7, 2.3, 4.1]
                    .into_iter()
                    .map(|t| render(kind, t, Canvas::new(w, h), [1.0; 4]).unwrap())
                    .collect();
                assert_ne!(frames[0].rgba, frames[1].rgba);
                assert_ne!(frames[1].rgba, frames[2].rgba);
                for (ti, f) in frames.iter().enumerate() {
                    for x in 0..w {
                        assert_eq!(
                            f.pixel(i64::from(x), 0),
                            [0, 0, 0, 255],
                            "{name} top border at {x} ({w}x{h}, t#{ti})"
                        );
                        assert_eq!(
                            f.pixel(i64::from(x), i64::from(h - 1)),
                            [0, 0, 0, 255],
                            "{name} bottom border at {x} ({w}x{h}, t#{ti})"
                        );
                    }
                    for y in 0..h {
                        assert_eq!(
                            f.pixel(0, i64::from(y)),
                            [0, 0, 0, 255],
                            "{name} left border at {y} ({w}x{h}, t#{ti})"
                        );
                        assert_eq!(
                            f.pixel(i64::from(w - 1), i64::from(y)),
                            [0, 0, 0, 255],
                            "{name} right border at {y} ({w}x{h}, t#{ti})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_scene_renders_cleanly_and_honors_tint() {
        for kind in GeneratorKind::ALL
            .into_iter()
            .filter(|k| k.category() == lumap_core::project::GeneratorCategory::Scenes)
        {
            let f = render(kind, 1.5, Canvas::new(48, 48), [1.0, 1.0, 1.0, 1.0]).unwrap();
            assert_eq!((f.width, f.height), (48, 48));
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 40), "{kind:?}");
            let tinted = render(kind, 1.5, Canvas::new(16, 16), [0.0, 1.0, 0.0, 0.5]).unwrap();
            assert!(tinted
                .rgba
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[3] == 128));
        }
    }

    #[test]
    fn the_dark_of_a_photograph_is_thrown_as_black() {
        // Under the floor: nothing at all, whichever part is the brightest.
        assert_eq!(settle([0.019, 0.0, 0.0], 1.0), [0.0; 3]);
        assert_eq!(settle([0.0, 0.01, 0.019], 1.0), [0.0; 3]);
        assert_eq!(settle([0.5, 0.5, 0.5], 0.0), [0.0; 3], "and at the border");
        assert_eq!(settle([0.5, 0.5, 0.5], 0.03), [0.0; 3], "and near it");
        // At the floor it starts from black, with no step.
        let just = settle([DARK_FLOOR + 1e-6, 0.0, 0.0], 1.0);
        assert!(just[0] > 0.0 && just[0] < 2e-6, "{just:?}");
        // White stays white, and a colour keeps its hue.
        let white = settle([1.0; 3], 1.0);
        assert!(white.iter().all(|part| (part - 1.0).abs() < 1e-12));
        let gold = settle([0.8, 0.4, 0.2], 1.0);
        assert!((gold[0] / gold[1] - 2.0).abs() < 1e-9 && (gold[1] / gold[2] - 2.0).abs() < 1e-9);
        assert!(gold[0] < 0.8 && gold[0] > 0.78, "{gold:?}");
        // Brighter in is never dimmer out, and the border only ever takes light away.
        let mut last = 0.0;
        for i in 0..=200 {
            let out = settle([f64::from(i) / 200.0; 3], 1.0)[0];
            assert!(out >= last);
            last = out;
            assert!(settle([f64::from(i) / 200.0; 3], 0.5)[0] <= out);
        }
    }

    #[test]
    fn what_comes_and_goes_is_never_seen_to_arrive() {
        assert_eq!(come_and_go(0.0, 0.1), 0.0);
        assert_eq!(come_and_go(1.0, 0.1), 0.0);
        assert_eq!(come_and_go(0.5, 0.1), 1.0);
        assert_eq!(come_and_go(0.1, 0.1), 1.0);
        let coming = come_and_go(0.05, 0.1);
        assert!((coming - 0.5).abs() < 1e-12);
        assert!((come_and_go(0.95, 0.1) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn the_nets_of_the_caustics_close_their_loop_and_leave_the_cells_black() {
        for (w, h) in [(64, 64), (96, 54), (54, 96)] {
            let c = Canvas::new(w, h);
            let start = Net::over(&c, 4.5, 61, 0.0);
            let end = Net::over(&c, 4.5, 61, TAU);
            assert_eq!(start.points.len(), end.points.len());
            for (a, b) in start.points.iter().zip(&end.points) {
                assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
            }
            // Every pixel finds two points to measure a seam between.
            let half = Net::over(&c, 4.5, 61, 1.3);
            for y in 0..h {
                for x in 0..w {
                    let (u, v) = c.uv(x, y);
                    let (px, py) = c.sq(u, v);
                    let off = half.off_seam(px, py);
                    assert!((0.0..2.0).contains(&off), "{off} at {x},{y} of {w}x{h}");
                }
            }
        }
        // Lit seams, black cells, black corners.
        let f = render(
            GeneratorKind::Caustics,
            3.0,
            Canvas::new(128, 128),
            [1.0; 4],
        )
        .unwrap();
        let black = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[..3] == [0, 0, 0])
            .count();
        let lit = f.rgba.chunks_exact(4).filter(|p| p[2] > 150).count();
        assert!(black > 128 * 128 / 4, "{black} black");
        assert!(lit > 128 * 128 / 100, "{lit} lit");
        for (x, y) in [(0, 0), (127, 0), (0, 127), (127, 127)] {
            assert_eq!(f.pixel(x, y), [0, 0, 0, 255]);
        }
    }

    #[test]
    fn the_moon_has_a_clean_horizon_and_black_all_round() {
        for (w, h) in [(128, 128), (192, 108), (108, 192)] {
            let f = render(
                GeneratorKind::KintsugiMoon,
                2.0,
                Canvas::new(w, h),
                [1.0; 4],
            )
            .unwrap();
            let c = Canvas::new(w, h);
            let mut lit_inside = 0;
            for y in 0..h {
                for x in 0..w {
                    let (u, v) = c.uv(x, y);
                    let (sx, sy) = c.sq(u, v);
                    let from_middle = sx.hypot(sy) * 2.08;
                    let p = f.pixel(i64::from(x), i64::from(y));
                    if from_middle > 1.0 + 2.08 * c.px {
                        assert_eq!(p, [0, 0, 0, 255], "{x},{y} of {w}x{h} is past the horizon");
                    } else if from_middle < 0.9 && p[0] > 8 {
                        lit_inside += 1;
                    }
                }
            }
            assert!(
                lit_inside > 200,
                "{lit_inside} lit pixels of the moon on {w}x{h}"
            );
        }
    }

    #[test]
    fn the_scenes_with_light_layers_reuse_them_and_draw_the_same() {
        for kind in [
            GeneratorKind::AstrolabeVault,
            GeneratorKind::KyotoWindow,
            GeneratorKind::AbyssalHallway,
            GeneratorKind::OrbitalAirlock,
            GeneratorKind::PaperForest,
            GeneratorKind::StopmotionVillage,
        ] {
            // Small enough to be drawn on this thread alone, so nothing else holds a layer.
            let draw = || render(kind, 2.5, Canvas::new(64, 64), [1.0; 4]).unwrap();
            let first = draw();
            let expected = first.clone();
            super::super::scratch::give_rgba(first.rgba);
            let made = super::super::scratch::made();
            for _ in 0..3 {
                let again = draw();
                assert_eq!(again, expected, "{kind:?}");
                super::super::scratch::give_rgba(again.rgba);
            }
            assert_eq!(
                super::super::scratch::made(),
                made,
                "{kind:?} makes no new buffers"
            );
        }
    }
}
