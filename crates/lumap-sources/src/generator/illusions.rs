//! View-independent optical illusions that hold their effect from anywhere in the room.
//! Contrast is capped and motion stays smooth (< 3 flashes/s) for comfortable wall viewing:
//! nothing in them pops on or off, every hard edge is one pixel soft, and what loops comes
//! round with no jump. Each look is shaded with architectural depth, soft halos, and natural
//! lighting falloff so it reads like a luminous wall installation rather than a flat chart.

use super::canvas::{cover, Canvas};
use super::hash;
use crate::Frame;
use lumap_core::project::{
    GeneratorKind, BARBER_STRIPES_PER_SECOND, SHAFT_FRAMES_PER_SECOND, WATERFALL_RADIANS_PER_SECOND,
};
use std::f64::consts::TAU;
use std::sync::Arc;

const WHITE: [f64; 3] = [0.92, 0.91, 0.88];
const DARK_SLATE: [f64; 3] = [0.05, 0.06, 0.09];
const PERI: [f64; 3] = [0.47, 0.55, 1.00];
const DEEP_BLUE: [f64; 3] = [0.04, 0.07, 0.19];
const AMBER: [f64; 3] = [1.00, 0.69, 0.33];
const ROSE: [f64; 3] = [0.93, 0.54, 0.66];
const MINT_GHOST: [f64; 3] = [0.30, 0.84, 0.72];

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One colour blended towards another: all `a` at 0, all `b` at 1.
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Stripes of 0 and 1, each 1 wide along `g`, the first (from 0 to 1) a 0. `px` is one pixel
/// in the same measure: the edge between two stripes is that soft, not a step.
fn stripes(g: f64, px: f64) -> f64 {
    let cell = g.floor();
    let into = g - cell;
    let inside = cover(into.min(1.0 - into), px);
    if (cell as i64).rem_euclid(2) == 0 {
        1.0 - inside
    } else {
        inside
    }
}

/// How far along its row the tiles of row `row` of the cafe wall are pushed at time `t`, in
/// shares of the picture's width (at the classic 4-tile measure, so multiplying by 4 yields
/// the phase shift in tiles). Neighbouring rows are pushed opposite ways, and are always
/// between a seventh and six sevenths of a tile apart: never in line (when the wall is plain
/// stripes and the illusion is gone) and never a whole tile apart (a chequerboard), so the
/// mortar lines always look as if they slope.
fn cafe_shift(row: f64, t: f64) -> f64 {
    let dir = if row as i64 % 2 == 0 { 1.0 } else { -1.0 };
    dir * (0.0625 + 0.045 * (t * 1.3).sin())
}

/// How much of each of the ten discs of the lilac chaser is there at time `t`. The gap goes
/// round the ring in four seconds; a disc fades out as the gap reaches it and back in as it
/// leaves, so nothing blinks.
fn lilac_discs(t: f64) -> [f64; 10] {
    let gap = (t * 2.5).rem_euclid(10.0);
    std::array::from_fn(|k| {
        let from_gap = ((gap - (k as f64 + 0.5) + 5.0).rem_euclid(10.0) - 5.0).abs();
        smooth(0.3, 0.7, from_gap)
    })
}

/// How far the water of the waterfall has run by time `t`. It runs for nine seconds and holds
/// still for three, then runs on from where it stopped: it never jumps back.
fn waterfall_flow(t: f64) -> f64 {
    (t / 12.0).floor() * 9.0 + t.rem_euclid(12.0).min(9.0)
}

/// How much of the waterfall's amber focal lantern is there at time `t`: it fades in as the
/// water stops, stays while it is still, and fades out before the water runs again.
fn waterfall_dot(t: f64) -> f64 {
    let held = t.rem_euclid(12.0);
    smooth(9.0, 9.4, held) * (1.0 - smooth(11.6, 12.0, held))
}

/// Draws a round dot, a pixel soft at its edge, into `dots` (a picture `wide` pixels across,
/// row by row): `at` is its middle and `radius` its size, in pixels. Where dots overlap the
/// brighter shows.
fn stamp(dots: &mut [[f64; 3]], wide: i64, at: (f64, f64), radius: f64, col: [f64; 3]) {
    let tall = dots.len() as i64 / wide;
    let reach = radius.ceil() as i64 + 1;
    let (px, py) = (at.0.floor() as i64, at.1.floor() as i64);
    for y in (py - reach).max(0)..=(py + reach).min(tall - 1) {
        for x in (px - reach).max(0)..=(px + reach).min(wide - 1) {
            let away = (x as f64 + 0.5 - at.0).hypot(y as f64 + 0.5 - at.1);
            let disc = cover(radius - away, 1.0);
            if disc > 0.0 {
                let slot = &mut dots[(y * wide + x) as usize];
                for (part, lit) in slot.iter_mut().zip(col) {
                    *part = part.max(lit * disc);
                }
            }
        }
    }
}

/// The dots of the kinetic column at time `t`, as a picture of `c`'s size, row by row.
/// Dots are depth-sorted back-to-front with perspective foreshortening, curved row ellipses,
/// and depth-scaled radius and brightness so the column unmistakably reads in 3D.
fn column_dots(t: f64, c: &Canvas) -> Vec<[f64; 3]> {
    let mut dots = c.dots();
    // Base radius is 0.0125 of the picture's short side, and never under a pixel.
    let base_radius = (0.0125 / c.px).max(1.0);
    let mut order: [(f64, f64, f64); 360] = std::array::from_fn(|i| {
        let k = i as i64;
        let ang = hash(k, 71, 1) * TAU + t * 0.9;
        let row = hash(k, 73, 2) - 0.5;
        (ang.cos(), ang, row)
    });
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for (cos_a, ang, row) in order {
        let depth = (cos_a + 1.0) * 0.5;
        let persp = 1.0 / (1.0 - 0.22 * cos_a);
        let x = 0.5 + ang.sin() * 0.30 * persp;
        let y = 0.5 + row * 0.74 * (1.0 + 0.09 * cos_a);
        let at = (x * f64::from(c.w), y * f64::from(c.h));
        let radius = (base_radius * (0.55 + 0.65 * depth)).max(1.0);
        // Dim amber drifting around the back, calm pearl-periwinkle sweeping across the front
        // so even at speed 10 no region swings past three flashes a second.
        let front = smooth(-0.18, 0.22, cos_a);
        let far_col = AMBER.map(|part| part * (0.42 + 0.22 * depth));
        let near_col =
            mix(PERI, WHITE, 0.15 * front * front).map(|part| part * (0.55 + 0.32 * depth));
        let col = mix(far_col, near_col, front);
        stamp(&mut dots, i64::from(c.w), at, radius, col);
    }
    dots
}

/// Subtle translucent cylinder body glow behind the dots of the spinning column.
fn column_backdrop(u: f64, v: f64) -> [f64; 3] {
    let nx = (u - 0.5) / 0.34;
    if nx.abs() >= 1.0 {
        return [0.0; 3];
    }
    let nz = (1.0 - nx * nx).max(0.0).sqrt();
    let band = smooth(0.05, 0.14, v) * (1.0 - smooth(0.86, 0.95, v));
    let rim = (1.0 - nz).powf(2.4);
    let sheen = ((nx * -0.35 + nz * 0.93).max(0.0)).powf(6.0);
    let body = mix(
        DEEP_BLUE.map(|p| p * 0.45),
        PERI.map(|p| p * 0.16),
        rim * 0.7 + sheen * 0.45,
    );
    body.map(|p| p * band)
}

/// Cafe wall: 16 rows by 10 tiles across so the horizontal slant reads unmistakably on a wall,
/// with crisp straight grey mortar, subtle bevel light on each tile, and gentle radial falloff.
fn cafe_wall_pixel(u: f64, v: f64, t: f64, c: Canvas) -> [f64; 3] {
    let rows = 16.0;
    let cols = 10.0;
    let mortar_h = 0.06;
    let gv = v * rows;
    let row = gv.floor();
    let fv = gv - row;
    let tiles = |r: f64| stripes(u * cols + cafe_shift(r, t) * 4.0, cols * c.du);
    let pixel = rows * c.dv;
    let mortar_rgb = [0.45, 0.44, 0.42];
    let tile_rgb = |lvl: f64, local_v: f64| {
        let bevel = 0.90 + 0.10 * (1.0 - local_v);
        mix(DARK_SLATE, WHITE, lvl).map(|p| p * bevel)
    };
    let raw = if fv < mortar_h {
        let half = mortar_h * 0.5;
        let (inside, beyond) = if fv < half {
            (fv, row - 1.0)
        } else {
            (mortar_h - fv, row)
        };
        let m = cover(inside, pixel);
        mix(tile_rgb(tiles(beyond), 0.5), mortar_rgb, m)
    } else {
        let local_v = ((fv - mortar_h) / (1.0 - mortar_h)).clamp(0.0, 1.0);
        let tile = cover((fv - mortar_h).min(1.0 - fv), pixel);
        mix(mortar_rgb, tile_rgb(tiles(row), local_v), tile)
    };
    let dist = (u - 0.5).hypot(v - 0.5);
    let vignette = (0.98 - 0.28 * dist * dist).clamp(0.76, 1.0);
    raw.map(|p| p * vignette)
}

/// Shaded 3D glass barber pole with helical stripes wrapped by `asin`, key diffuse lighting,
/// glossy specular highlight, rim sheen, brushed brass end caps, and a soft cast halo.
fn barber_pole_pixel(u: f64, v: f64, t: f64, c: Canvas) -> [f64; 3] {
    let r_cyl = 0.32;
    let nx = (u - 0.5) / r_cyl;
    let edge = cover(1.0 - nx.abs(), c.du / r_cyl);
    let halo = (-((nx.abs() - 0.95).max(0.0) * 1.9).powi(2)).exp()
        * smooth(0.0, 0.14, v)
        * (1.0 - smooth(0.86, 1.0, v));
    let bg = mix(DEEP_BLUE, PERI, 0.32).map(|p| p * 0.18 * halo);
    if edge <= 0.0 {
        return bg;
    }
    let clamped_nx = nx.clamp(-1.0, 1.0);
    let nz = (1.0 - clamped_nx * clamped_nx).max(0.0).sqrt();
    let theta = clamped_nx.asin();
    // Keep exactly one bright crest per cycle of `t * BARBER_STRIPES_PER_SECOND`.
    let pixel = (c.du / r_cyl * 0.65).hypot(3.2 * c.dv);
    let soft = 0.075_f64.max(pixel);
    let phase = (theta / TAU * 2.0 + v * 3.2 + t * BARBER_STRIPES_PER_SECOND).rem_euclid(1.0);
    let crest = smooth(0.5 - soft, 0.5 + soft, (phase - 0.5).abs() * 2.0);
    // Single amber edge seam sitting on the falling transition slope between crest and trough.
    let off_seam = ((phase + 0.25).rem_euclid(1.0) - 0.5).abs();
    let seam = cover(0.045 - off_seam, pixel);
    let band = mix(
        mix(DEEP_BLUE, mix(PERI, WHITE, 0.48), crest),
        AMBER.map(|p| p * 0.88),
        seam,
    );
    let diffuse = (clamped_nx * -0.45 + nz * 0.89).max(0.0);
    let ambient = 0.16 + 0.84 * diffuse;
    let spec = ((clamped_nx * -0.32 + nz * 0.94).max(0.0)).powf(24.0) * 0.38;
    let rim = (1.0 - nz).powf(2.6) * 0.24 * (0.25 + 0.75 * clamped_nx.max(0.0));
    let glass =
        std::array::from_fn(|i| (band[i] * ambient + spec + PERI[i] * rim).clamp(0.0, 0.94));
    // Brushed metallic amber end caps top and bottom so the cylinder reads as a mounted pole.
    let cap_edge = 0.075;
    let in_cap = cover(cap_edge - v, c.dv).max(cover(v - (1.0 - cap_edge), c.dv));
    let cap_trim = cover(0.012 - (v - cap_edge).abs(), c.dv)
        .max(cover(0.012 - (v - (1.0 - cap_edge)).abs(), c.dv));
    let metal = mix(
        AMBER.map(|p| p * (0.26 + 0.58 * diffuse) + spec * 0.65),
        WHITE.map(|p| p * 0.82),
        cap_trim * 0.45,
    );
    let pole = mix(glass, metal, in_cap);
    mix(bg, pole, edge)
}

/// Infinite rectangular shaft with perspective wall panels, corner AO and edge seams, bounce
/// illumination between ribs, and deep atmospheric mist toward the vanishing point.
fn infinite_shaft_pixel(u: f64, v: f64, t: f64, inv_ln: f64, c: Canvas) -> [f64; 3] {
    let sx = (u - 0.5) * 2.0;
    let sy = (v - 0.5) * 2.0;
    let ax = sx.abs();
    let ay = sy.abs();
    let d = ax.max(ay).max(1e-3);
    let is_side = ax >= ay;
    let wall_u = if is_side { sy / d } else { sx / d };
    let z = d.ln() * inv_ln + t * SHAFT_FRAMES_PER_SECOND;
    let fz = z.rem_euclid(1.0);
    // One bright rib frame per integer step of `z`, with trailing bounce light behind it.
    let ring = smooth(0.55, 0.75, fz) * (1.0 - smooth(0.90, 1.0, fz));
    let bounce = (1.0 - fz).powf(2.4) * 0.28;
    let bay_even = (z.floor() as i64).rem_euclid(2) == 0;
    let rib_col = if bay_even { PERI } else { AMBER };
    // Subtle perspective wall ribs and face-dependent shading.
    let corner_dist = 1.0 - wall_u.abs();
    let corner_ao = 0.48 + 0.52 * smooth(0.0, 0.22, corner_dist);
    let seam = cover(0.032 - corner_dist, 1.5 * c.px / d.max(0.06));
    let panel = 0.86 + 0.14 * (wall_u * 4.0 * TAU).cos();
    let face_gain = if is_side {
        0.78
    } else if sy > 0.0 {
        1.0
    } else {
        0.64
    };
    let wall_col =
        mix(DEEP_BLUE, rib_col, 0.42).map(|p| p * bounce * panel * corner_ao * face_gain);
    let frame_col = rib_col.map(|p| p * ring * (0.85 + 0.15 * corner_ao));
    let strut_col = mix(PERI, WHITE, 0.25).map(|p| p * seam * (0.18 + 0.55 * ring));
    let lit: [f64; 3] =
        std::array::from_fn(|i| (wall_col[i] + frame_col[i] + strut_col[i]).min(0.95));
    // Full visibility on outer walls (`d >= 0.61`) fading into luminous mist at the core.
    let vis = (d * 1.65).clamp(0.0, 1.0).powf(0.85);
    let mist_tint = mix(PERI, AMBER, 0.5 + 0.25 * (t * 0.35).sin());
    let mist = mist_tint.map(|p| p * 0.16 * (1.0 - vis).powf(1.4));
    std::array::from_fn(|i| (lit[i] * vis + mist[i]).min(0.95))
}

/// Sculpted stepping feet: warm amber and cool periwinkle light capsules gliding at the exact
/// same vertical speed over shaded architectural slats, casting soft halos onto the ribs.
fn stepping_feet_pixel(u: f64, v: f64, foot_v: f64, c: Canvas) -> [f64; 3] {
    let slats = 16.0;
    let stripe = stripes(v * slats, slats * c.dv);
    let edge_shade = 0.82 + 0.18 * (1.0 - ((u - 0.5) * 1.6).powi(2)).clamp(0.0, 1.0);
    let ground = mix(DARK_SLATE, WHITE.map(|p| p * 0.94), stripe).map(|p| p * edge_shade);
    let rounded_bar = |cx: f64, cy: f64, hw: f64, hh: f64, r: f64| {
        let qx = (u - cx).abs() - (hw - r);
        let qy = (v - cy).abs() - (hh - r);
        let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
        cover(-dist, c.px.min(c.dv))
    };
    let amber_mask = rounded_bar(0.32, foot_v, 0.13, 0.082, 0.025);
    let peri_mask = rounded_bar(0.68, foot_v, 0.13, 0.082, 0.025);
    let halo = |cx: f64| {
        let d2 = ((u - cx) / 0.18).powi(2) + ((v - foot_v) / 0.14).powi(2);
        (-d2 * 1.6).exp() * 0.24
    };
    let mut rgb = ground;
    rgb = mix(rgb, AMBER, halo(0.32));
    rgb = mix(rgb, PERI, halo(0.68));
    let sheen = (1.0 - (v - foot_v + 0.03).abs() / 0.10).clamp(0.0, 1.0) * 0.22;
    let amber_col = mix(AMBER, WHITE, sheen);
    let peri_col = mix(PERI, WHITE, sheen);
    mix(mix(rgb, amber_col, amber_mask), peri_col, peri_mask)
}

/// Luminous lilac chaser: ten rose-orchid lanterns around a thin astrolabe dial ring, with a
/// soft complementary mint afterglow drifting into the moving gap.
fn lilac_chaser_pixel(u: f64, v: f64, discs: [(f64, f64, f64); 10], c: Canvas) -> [f64; 3] {
    let (px, py) = c.sq(u, v);
    let r = px.hypot(py);
    let vignette = (1.0 - r * 0.95).clamp(0.45, 1.0);
    let ring_glow = (-((r - 0.33) / 0.11).powi(2)).exp() * 0.09;
    let mut rgb = [
        0.16 * vignette + ring_glow * 0.8,
        0.18 * vignette + ring_glow * 0.7,
        0.25 * vignette + ring_glow * 1.2,
    ];
    // Hairline orbital ring connecting the ten lanterns.
    let orbit = cover(0.0045 - (r - 0.33).abs(), c.px) * 0.30;
    rgb = mix(rgb, mix(PERI, WHITE, 0.3), orbit);
    for (cx, cy, there) in discs {
        let d2 = (px - cx) * (px - cx) + (py - cy) * (py - cy);
        if d2 > 0.06 {
            continue;
        }
        let aura = (-d2 / (0.072 * 0.072)).exp();
        let core = (-d2 / (0.036 * 0.036)).exp();
        let orb = mix(ROSE, [0.97, 0.76, 0.88], core * 0.55);
        rgb = mix(rgb, orb, there * aura);
        // Subtle mint ghost fills the empty slot as a disc fades out.
        let ghost = (1.0 - there) * (-d2 / (0.056 * 0.056)).exp() * 0.34;
        rgb = mix(rgb, MINT_GHOST, ghost);
    }
    // Delicate central fixation reticle with soft dark well.
    let well = (-r * r / (0.065 * 0.065)).exp() * 0.35;
    rgb = mix(rgb, [0.05, 0.06, 0.10], well);
    let arm = |along: f64, across: f64| {
        cover(0.034 - along.abs(), c.px) * cover(0.0065 - across.abs(), c.px)
    };
    let cross = arm(px, py).max(arm(py, px));
    mix(rgb, WHITE.map(|p| p * 0.78), cross)
}

/// Cascading waterfall curtain: broad rolling ridges driven by `WATERFALL_RADIANS_PER_SECOND`
/// blended with fine braided water silk, bottom pool mist, and a warm golden focal lantern
/// ripple while the water holds still.
fn waterfall_pixel(u: f64, v: f64, flow: f64, dot: f64, c: Canvas) -> [f64; 3] {
    let bend = 0.75 * (u * 6.0).sin();
    let wave = (v * 14.0 - flow * WATERFALL_RADIANS_PER_SECOND + bend).sin() * 0.5 + 0.5;
    let ridge = wave.powf(1.45);
    // Modest vertical silk threads keep the main wave dominant (one luminance peak per cycle).
    let silk = 0.80 + 0.20 * ((u * 26.0 + (v * 4.5 - flow * 0.6).sin() * 0.9).sin() * 0.5 + 0.5);
    let side_frame = 0.74 + 0.26 * (1.0 - ((u - 0.5) * 1.9).powi(2)).clamp(0.0, 1.0);
    let water = mix(
        DEEP_BLUE.map(|p| p * 0.75),
        mix(PERI, WHITE, 0.45 * ridge).map(|p| p * 0.92),
        ridge * silk,
    );
    let mist = smooth(0.72, 1.0, v) * 0.26;
    let mut rgb = mix(
        water.map(|p| p * side_frame),
        mix(PERI, WHITE, 0.55).map(|p| p * 0.62),
        mist,
    );
    if dot > 0.0 {
        let (px, py) = c.sq(u, v);
        let r = px.hypot(py);
        let ring = cover(0.010 - (r - (0.075 + 0.025 * dot)).abs(), c.px) * 0.55;
        let core = cover(0.036 - r, c.px);
        let halo = (-r * r / (0.09 * 0.09)).exp() * 0.32;
        rgb = mix(rgb, AMBER, dot * halo);
        rgb = mix(rgb, mix(AMBER, WHITE, 0.35), dot * core.max(ring));
    }
    rgb
}

pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let frame = match kind {
        GeneratorKind::CafeWall => c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            cafe_wall_pixel(u, v, t, c)
        }),
        GeneratorKind::BarberPole => c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            barber_pole_pixel(u, v, t, c)
        }),
        GeneratorKind::InfiniteTunnel => {
            let inv_ln = 1.0 / 1.6_f64.ln();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                infinite_shaft_pixel(u, v, t, inv_ln, c)
            })
        }
        GeneratorKind::KineticColumn => {
            let dots = Arc::new(column_dots(t, &c));
            let wide = c.w as usize;
            let drawn = {
                let dots = Arc::clone(&dots);
                c.paint(color, move |x, y| {
                    let (u, v) = c.uv(x, y);
                    let bg = column_backdrop(u, v);
                    let dot = dots[y as usize * wide + x as usize];
                    [bg[0].max(dot[0]), bg[1].max(dot[1]), bg[2].max(dot[2])]
                })
            };
            super::scratch::give_dots(dots);
            drawn
        }
        GeneratorKind::SteppingFeet => {
            // Both feet climb together; against the slats they seem to take turns.
            let foot_v = 1.0 - (t * 0.14).rem_euclid(1.2) + 0.1;
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                stepping_feet_pixel(u, v, foot_v, c)
            })
        }
        GeneratorKind::LilacChaser => {
            let there = lilac_discs(t);
            let discs: [(f64, f64, f64); 10] = std::array::from_fn(|k| {
                let a = TAU * (k as f64) / 10.0;
                (a.sin() * 0.33, -a.cos() * 0.33, there[k])
            });
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                lilac_chaser_pixel(u, v, discs, c)
            })
        }
        GeneratorKind::Waterfall => {
            let flow = waterfall_flow(t);
            let dot = waterfall_dot(t);
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                waterfall_pixel(u, v, flow, dot, c)
            })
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
    fn every_illusion_renders_and_honors_tint() {
        for kind in GeneratorKind::ALL
            .into_iter()
            .filter(|k| k.category() == lumap_core::project::GeneratorCategory::Illusions)
        {
            // Through the door every look is drawn by, so an illusion kept in another file
            // (the Library's folder) is held to the same.
            let f = super::super::render_sized(kind, 1.25, [1.0, 1.0, 1.0, 1.0], 48, 48);
            assert_eq!((f.width, f.height), (48, 48));
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 40), "{kind:?}");
            let tinted = super::super::render_sized(kind, 1.25, [0.0, 1.0, 0.0, 0.5], 16, 16);
            assert!(tinted
                .rgba
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[3] == 128));
        }
    }

    #[test]
    fn stripes_are_a_pixel_soft_where_they_meet() {
        let px = 0.1;
        assert_eq!(stripes(0.5, px), 0.0);
        assert_eq!(stripes(1.5, px), 1.0);
        assert_eq!(stripes(2.5, px), 0.0);
        assert_eq!(stripes(-0.5, px), 1.0, "and on below nought");
        // Half and half on the edge, from either side.
        assert_eq!(stripes(1.0, px), 0.5);
        assert!((stripes(1.0 - 1e-9, px) - 0.5).abs() < 1e-6);
        let (before, after) = (stripes(0.98, px), stripes(1.02, px));
        assert!(before > 0.0 && before < 0.5 && after > 0.5 && after < 1.0);
        assert!((before + after - 1.0).abs() < 1e-12, "the same either side");
        assert_eq!(mix([0.0; 3], [1.0, 0.5, 0.0], 0.5), [0.5, 0.25, 0.0]);
    }

    #[test]
    fn the_rows_of_the_cafe_wall_are_never_in_line() {
        for i in 0..2000 {
            let t = f64::from(i) * 0.013;
            // How far apart two neighbouring rows are pushed, in tiles (a tile is 0.25).
            let apart = (cafe_shift(0.0, t) - cafe_shift(1.0, t)) / 0.25;
            assert!((0.1..0.9).contains(&apart), "{apart} of a tile at {t} s");
            assert_eq!(cafe_shift(2.0, t), cafe_shift(0.0, t));
            assert_eq!(cafe_shift(3.0, t), -cafe_shift(0.0, t));
        }
    }

    #[test]
    fn the_gap_in_the_lilac_chaser_goes_round_without_a_blink() {
        // One disc is gone at a time, its neighbours are whole, and the gap is on the first
        // disc at the start.
        let start = lilac_discs(0.2);
        assert_eq!(start[0], 0.0);
        assert!(start[1..].iter().all(|d| *d == 1.0), "{start:?}");
        // A fifth of a second on it is passing from the first to the second.
        let passing = lilac_discs(0.4);
        assert!((passing[0] - 0.5).abs() < 1e-9 && (passing[1] - 0.5).abs() < 1e-9);
        // Round the ring in 4 s, and nothing ever changes by much in a frame.
        for i in 0..2400 {
            let t = f64::from(i) / 60.0;
            let (now, next) = (lilac_discs(t), lilac_discs(t + 1.0 / 60.0));
            for k in 0..10 {
                assert!((now[k] - next[k]).abs() < 0.2, "disc {k} at {t} s");
            }
            assert!(
                now.iter().sum::<f64>() > 8.9,
                "never more than a disc's worth gone"
            );
            let again = lilac_discs(t + 4.0);
            assert!((0..10).all(|k| (now[k] - again[k]).abs() < 1e-9));
        }
        // Backwards in time it is still a ring with one gap.
        assert!(lilac_discs(-0.2).iter().sum::<f64>() < 9.5);
    }

    #[test]
    fn the_waterfall_never_runs_backwards() {
        let mut last = waterfall_flow(-30.0);
        for i in 1..6000 {
            let t = -30.0 + f64::from(i) * 0.01;
            let flow = waterfall_flow(t);
            assert!(flow >= last - 1e-9, "{flow} after {last} at {t} s");
            assert!(
                flow - last < 0.011,
                "and never jumps: {flow} after {last} at {t} s"
            );
            last = flow;
        }
        assert_eq!(waterfall_flow(5.0), 5.0);
        assert_eq!(waterfall_flow(10.0), 9.0, "still");
        assert_eq!(waterfall_flow(12.0), 9.0, "and on from where it stopped");
        assert_eq!(waterfall_flow(13.5), 10.5);
        // The dot is there only while the water is still, and comes and goes softly.
        assert_eq!(waterfall_dot(4.0), 0.0);
        assert_eq!(waterfall_dot(9.0), 0.0);
        assert_eq!(waterfall_dot(10.5), 1.0);
        assert_eq!(waterfall_dot(12.0), 0.0);
        assert!((waterfall_dot(9.2) - 0.5).abs() < 1e-9);
        assert!((waterfall_dot(11.8) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_dots_of_the_column_are_round() {
        // One dot, in the middle of a pixel: whole in its middle, a pixel soft at its edge,
        // and dark in the corners of the box it would fill if it were a square.
        let mut dots = vec![[0.0_f64; 3]; 21 * 21];
        stamp(&mut dots, 21, (10.5, 10.5), 3.2, [1.0, 0.5, 0.25]);
        let at = |x: usize, y: usize| dots[y * 21 + x];
        assert_eq!(at(10, 10), [1.0, 0.5, 0.25]);
        assert_eq!(at(12, 10), [1.0, 0.5, 0.25]);
        let edge = at(13, 10)[0];
        assert!(edge > 0.5 && edge < 1.0, "{edge}");
        assert_eq!(at(7, 10), at(13, 10));
        assert_eq!(at(10, 13), at(13, 10));
        assert_eq!(at(14, 10), [0.0; 3]);
        assert_eq!(at(13, 13), [0.0; 3], "round, not square");
        assert_eq!(at(7, 7), [0.0; 3]);
        assert_eq!(dots.iter().filter(|d| d[0] > 0.0).count(), 45);
        // The brighter of two dots shows, and one off the picture is no trouble.
        stamp(&mut dots, 21, (10.5, 10.5), 3.2, [0.5, 1.0, 0.0]);
        assert_eq!(dots[10 * 21 + 10], [1.0, 1.0, 0.25]);
        stamp(&mut dots, 21, (0.2, 20.9), 3.2, [1.0; 3]);
        assert_eq!(dots[20 * 21], [1.0; 3]);
        stamp(&mut dots, 21, (-50.0, 300.0), 3.2, [1.0; 3]);

        // The column: nothing outside it, something in it, on a square canvas and a wide one.
        let dots = column_dots(0.0, &Canvas::new(256, 256));
        assert_eq!(dots.len(), 256 * 256);
        assert!((0..256).all(|y| dots[y * 256 + 20] == [0.0; 3]));
        assert!(dots.iter().filter(|d| d[2] > 0.0).count() > 3000);
        let dots = column_dots(1.0, &Canvas::new(200, 100));
        let rows: Vec<usize> = (0..100usize)
            .filter(|y| (0..200).any(|x| dots[y * 200 + x][0] > 0.0))
            .collect();
        let (top, bottom) = (rows[0], rows[rows.len() - 1]);
        assert!(
            top >= 6 && bottom <= 93,
            "inside the column: {top}..{bottom}"
        );
        assert!(bottom - top > 60, "and most of the way up it");
    }

    #[test]
    fn cafe_wall_has_more_cells_with_crisp_mortar() {
        let f = super::super::render_sized(GeneratorKind::CafeWall, 0.5, [1.0; 4], 256, 256);
        // Count horizontal light-to-dark transitions inside a tile row: 10 tiles across.
        let y = 24;
        let transitions = (1..256)
            .filter(|&x| {
                let prev = f.pixel(x - 1, y)[0] > 120;
                let curr = f.pixel(x, y)[0] > 120;
                prev != curr
            })
            .count();
        assert!(
            transitions >= 8,
            "expected dense cafe wall tiles, got {transitions} transitions"
        );
        // Count vertical transitions across mortar lines (16 rows).
        let mortar_hits = (1..255)
            .filter(|&y| {
                let px = f.pixel(128, y);
                px[0] > 80 && px[0] < 130 && px[0].abs_diff(px[2]) < 15
            })
            .count();
        assert!(
            mortar_hits >= 14,
            "expected 16 rows of mortar, got {mortar_hits}"
        );
    }

    #[test]
    fn barber_pole_reads_as_a_shaded_cylinder_with_caps() {
        let f = super::super::render_sized(GeneratorKind::BarberPole, 0.25, [1.0; 4], 256, 256);
        // Far outer corners remain dark backdrop.
        assert!(f.pixel(4, 128)[0] < 15 && f.pixel(251, 128)[0] < 15);
        // Left-front lit surface is brighter than the shaded right edge of the cylinder.
        let lit_mean: u32 = (60..196).map(|y| u32::from(f.pixel(110, y)[2])).sum();
        let shade_mean: u32 = (60..196).map(|y| u32::from(f.pixel(204, y)[2])).sum();
        assert!(
            lit_mean > shade_mean,
            "expected cylindrical shading: lit {lit_mean} vs shade {shade_mean}"
        );
        // Top and bottom brass end caps read warm (amber red > blue).
        let top_cap = f.pixel(115, 8);
        let bot_cap = f.pixel(115, 248);
        assert!(top_cap[0] > top_cap[2], "warm top cap: {top_cap:?}");
        assert!(bot_cap[0] > bot_cap[2], "warm bottom cap: {bot_cap:?}");
    }

    #[test]
    fn infinite_shaft_has_lit_walls_and_vanishing_mist() {
        let f = super::super::render_sized(GeneratorKind::InfiniteTunnel, 0.3, [1.0; 4], 256, 256);
        // Vanishing point holds soft mist rather than a dead black puncture.
        let center = f.pixel(128, 128);
        assert!(
            center[0] > 0 || center[1] > 0 || center[2] > 0,
            "expected vanishing fog at centre: {center:?}"
        );
        // Outer lit shaft walls carry stronger light than the foggy core.
        let outer_max = (0..256)
            .map(|x| f.pixel(x, 12)[0].max(f.pixel(x, 12)[2]))
            .max()
            .unwrap_or(0);
        assert!(outer_max > center[0].max(center[2]), "depth contrast");
    }

    #[test]
    fn kinetic_column_shows_depth_and_faint_cylinder_body() {
        let f = super::super::render_sized(GeneratorKind::KineticColumn, 0.5, [1.0; 4], 256, 256);
        // Outside the column stays pure black.
        assert_eq!(f.pixel(10, 128), [0, 0, 0, 255]);
        // Inside the column contains both dim warm back dots and brighter blue front dots.
        let mut warm = 0usize;
        let mut cool = 0usize;
        for y in 20..236 {
            for x in 48..208 {
                let p = f.pixel(x, y);
                if p[0] > p[2].saturating_add(15) {
                    warm += 1;
                } else if p[2] > p[0].saturating_add(15) {
                    cool += 1;
                }
            }
        }
        assert!(
            warm > 50 && cool > 50,
            "expected front/back depth: warm={warm} cool={cool}"
        );
    }

    #[test]
    fn stepping_feet_lilac_chaser_and_waterfall_render_rebuilt_details() {
        // Stepping feet: both amber and periwinkle bars appear on the same vertical row.
        let feet = super::super::render_sized(GeneratorKind::SteppingFeet, 2.0, [1.0; 4], 256, 256);
        let foot_y = (1.0 - (2.0_f64 * 0.14).rem_euclid(1.2) + 0.1) * 256.0;
        let row = foot_y.round().clamp(0.0, 255.0) as i64;
        let left = feet.pixel((0.32 * 256.0) as i64, row);
        let right = feet.pixel((0.68 * 256.0) as i64, row);
        assert!(
            left[0] > left[2] && right[2] > right[0],
            "{left:?} {right:?}"
        );

        // Lilac chaser: softer dark corners than the glowing ring halo.
        let chaser =
            super::super::render_sized(GeneratorKind::LilacChaser, 0.2, [1.0; 4], 256, 256);
        let corner = chaser.pixel(6, 6);
        let ring = chaser.pixel(128, 212);
        assert!(
            ring[0] > corner[0] + 40,
            "ring {ring:?} vs corner {corner:?}"
        );

        // Waterfall: during the pause at t=10.5 the warm golden focal lantern glows at centre.
        let paused = super::super::render_sized(GeneratorKind::Waterfall, 10.5, [1.0; 4], 256, 256);
        let lantern = paused.pixel(128, 128);
        assert!(lantern[0] > 150 && lantern[0] > lantern[2], "{lantern:?}");
    }
}
