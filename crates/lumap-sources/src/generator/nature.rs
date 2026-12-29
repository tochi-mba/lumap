//! Water, fire, candlelight and sky. Each lights only what it draws: the water between the
//! rings, the air above the flames and the sky between the stars are true black, so a projector
//! throws nothing there.

use super::canvas::{smoothstep, Canvas};
use super::{hash, Lattice};
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// The square of a star's radius, in the square measure (the picture's short side is 1).
const STAR_REACH: f64 = 0.0002;

/// How many stars the night sky has unless its dial says otherwise.
pub(super) const STARS: usize = 120;

/// The first `count` stars of the night sky: where each is (`0..1` across and down), how fast
/// it twinkles and where in its twinkle it starts. A star is the same whatever the count, so
/// more stars add to the sky and fewer take some away.
fn stars(count: usize) -> impl Iterator<Item = (f64, f64, f64, f64)> {
    (0..count).map(|i| {
        let k = i as i64;
        (
            hash(k, 21, 1),
            hash(k, 23, 2),
            0.5 + hash(k, 29, 3) * 3.0,
            hash(k, 31, 4) * TAU,
        )
    })
}

/// How bright the star at `(sx, sy)` makes the point `(u, v)` of a sky that has drifted
/// sideways by `drift`: `0` outside its disc, `1` in its middle. The sky wraps around
/// sideways, and a star is a round disc whatever the shape of the picture.
fn starlight(c: &Canvas, u: f64, v: f64, sx: f64, sy: f64, drift: f64) -> f64 {
    let dx = (((u - sx - drift).rem_euclid(1.0) + 0.5).rem_euclid(1.0) - 0.5) * c.ax;
    let dy = (v - sy) * c.ay;
    let d2 = dx * dx + dy * dy;
    if d2 < STAR_REACH {
        1.0 - d2 / STAR_REACH
    } else {
        0.0
    }
}

/// The brightness of every pixel of the night sky at time `t`, row by row. Each star is drawn
/// into the pixels around it. Asking every pixel about every star gives the same picture a
/// hundred times slower, and a look is drawn again on every frame of a show.
fn night_sky(t: f64, c: &Canvas, count: usize) -> Vec<f64> {
    let (fw, fh) = (f64::from(c.w), f64::from(c.h));
    let (wide, last) = (c.w as usize, i64::from(c.h) - 1);
    let drift = t * 0.004;
    // How many pixels a star's disc reaches from the pixel its middle is in, and two to spare.
    let reach = (STAR_REACH.sqrt() / c.px).ceil() as i64 + 2;
    let mut sky = c.layer();
    for (sx, sy, rate, phase) in stars(count) {
        let twinkle = (t * rate + phase).sin().mul_add(0.4, 0.6);
        let (cx, cy) = (((sx + drift).rem_euclid(1.0) * fw) as i64, (sy * fh) as i64);
        for y in (cy - reach).max(0)..=(cy + reach).min(last) {
            let v = (y as f64 + 0.5) / fh;
            for across in -reach..=reach {
                let x = (cx + across).rem_euclid(i64::from(c.w));
                let u = (x as f64 + 0.5) / fw;
                let slot = &mut sky[y as usize * wide + x as usize];
                *slot = slot.max(starlight(c, u, v, sx, sy, drift) * twinkle);
            }
        }
    }
    sky
}

/// The colour of something glowing at `heat`, 0 cold and black to 1 white hot: it reddens
/// first, then yellows, then whitens, the way a coal or a flame does.
pub(super) fn blackbody(heat: f64) -> [f64; 3] {
    let h = heat.clamp(0.0, 1.0);
    [
        smoothstep(0.0, 0.5, h),
        smoothstep(0.15, 0.85, h),
        smoothstep(0.5, 1.0, h),
    ]
}

/// One hump: 1 at 0, falling smoothly to 0 at 1 either side and staying there.
#[inline]
fn bump(x: f64) -> f64 {
    let k = 1.0 - x * x;
    if k > 0.0 {
        k * k
    } else {
        0.0
    }
}

/// How many drops ripple the water at once.
const DROPS: usize = 7;
/// How many raindrops slide down the glass at once.
const GLASS_DROPS: usize = 18;
/// How many distinct flame tongues dance in the campfire.
const FIRE_TONGUES: usize = 7;
/// How many sparks rise above the campfire flames.
const FIRE_SPARKS: usize = 24;
/// Soft brightness ceiling for the northern lights so they never clip to flat white blobs.
const AURORA_CEILING: f64 = 0.86;

/// Smooth asymptotic limiter: rises linearly from 0 and stays strictly below `ceiling`.
#[inline]
fn soft_limit(x: f64, ceiling: f64) -> f64 {
    let x = x.max(0.0);
    ceiling * (x / (x + ceiling * 0.65))
}

/// Where sliding raindrop `k` is at time `t`: `(head_uv, radius, trail_len, brightness)`.
/// Each drop glides smoothly downward with a slight horizontal wobble and wraps off-screen.
fn glass_drop(k: usize, t: f64) -> ((f64, f64), f64, f64, f64) {
    let idx = k as i64;
    let speed = 0.09 + 0.13 * hash(idx, 131, 1);
    let span = 1.44;
    let phase = hash(idx, 137, 2) + t * speed / span;
    let nth = phase.floor() as i64;
    let frac = phase - phase.floor();
    let v = -0.22 + frac * span;
    let base_u = 0.06 + 0.88 * hash(idx, 139, nth);
    let wobble = 0.014 * (v * 9.0 + hash(idx, 149, nth) * TAU).sin();
    let radius = 0.0085 + 0.0065 * hash(idx, 151, nth);
    let trail_len = 0.09 + 0.14 * hash(idx, 157, nth);
    let bright = 0.72 + 0.24 * hash(idx, 163, nth);
    ((base_u + wobble, v), radius, trail_len, bright)
}

/// The drops rippling the water at time `t`: where each fell (square measure), how far through
/// its life it is (0 as it lands, 1 as its ring dies) and how strong its ring is now. A drop's
/// ring fades to nothing before the next one falls somewhere else, so nothing jumps.
fn drops(t: f64, c: &Canvas) -> [(f64, f64, f64, f64); DROPS] {
    std::array::from_fn(|i| {
        let k = i as i64;
        let turn = t / (2.6 + 1.8 * hash(k, 17, 3)) + hash(k, 19, 4);
        let born = turn.floor();
        let life = turn - born;
        let nth = born as i64;
        let strength = (1.0 - life).powi(2) * (life / 0.06).min(1.0);
        (
            (hash(k, 11, nth) - 0.5) * 0.84 * c.ax,
            (hash(k, 13, nth) - 0.5) * 0.84 * c.ay,
            life,
            strength,
        )
    })
}

/// A candle's flame at time `t`: how tall it stands, how far its tip leans, and how bright it
/// burns, each wavering a little.
fn flicker(t: f64) -> (f64, f64, f64) {
    let tall = 0.46 * (1.0 + 0.05 * (t * 2.3).sin() + 0.03 * (t * 5.9 + 1.3).sin());
    let lean = 0.030 * (t * 1.7).sin() + 0.012 * (t * 4.3 + 0.7).sin();
    let burn = 0.90 + 0.06 * (t * 3.1 + 0.4).sin() + 0.04 * (t * 7.7 + 2.0).sin();
    (tall, lean, burn)
}

/// The night sky at time `t` with `count` stars, tinted with `color`.
pub(super) fn starry(t: f64, c: &Canvas, color: [f32; 4], count: usize) -> Frame {
    let sky = Arc::new(night_sky(t, c, count));
    let wide = c.w as usize;
    let drawn = {
        let sky = Arc::clone(&sky);
        c.shade(color, move |x, y| sky[y as usize * wide + x as usize])
    };
    super::scratch::give_layer(sky);
    drawn
}

/// Renders one of the nature generators, or `None` for a kind this module does not draw.
pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let frame = match kind {
        GeneratorKind::Water => render_water(t, c, color),
        GeneratorKind::Fire => render_fire(t, c, color),
        GeneratorKind::Candle => render_candle(t, c, color),
        GeneratorKind::Aurora => render_aurora(t, c, color),
        GeneratorKind::Stars => starry(t, &c, color, STARS),
        _ => return None,
    };
    Some(frame)
}

/// Rain on glass: sliding rounded droplets with thin wet trails over faint spreading rings.
fn render_water(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let mut streaks = c.layer();
    let wide = c.w as usize;
    for k in 0..GLASS_DROPS {
        let ((hu, hv), radius, trail_len, bright) = glass_drop(k, t);
        let rx = (radius / c.px).ceil() as i64 + 2;
        let head_x = (hu * f64::from(c.w)) as i64;
        let head_y = (hv * f64::from(c.h)) as i64;
        let trail_px = (trail_len * f64::from(c.h)).ceil() as i64;
        let y_min = (head_y - trail_px).max(0);
        let y_max = (head_y + rx).min(i64::from(c.h) - 1);
        let x_min = (head_x - rx).max(0);
        let x_max = (head_x + rx).min(i64::from(c.w) - 1);
        for y in y_min..=y_max {
            let v = (y as f64 + 0.5) / f64::from(c.h);
            let dy = (v - hv) * c.ay;
            for x in x_min..=x_max {
                let u = (x as f64 + 0.5) / f64::from(c.w);
                let dx = (u - hu) * c.ax;
                let mut lum = 0.0_f64;
                // Elongated droplet head with a bright lower-edge glint.
                let el = (dx / radius).powi(2) + (dy / (radius * 1.25)).powi(2);
                if el < 1.0 {
                    let r = el.sqrt();
                    let body = 0.30 * (1.0 - r * r);
                    let glint = (smoothstep(-0.1, 0.75, dy / radius)
                        * (1.0 - (r - 0.65).abs() * 3.0))
                        .max(0.0);
                    lum = (body + 0.70 * glint) * bright;
                } else if dy < 0.0 && -dy <= trail_len * c.ay {
                    let along = (-dy) / (trail_len * c.ay);
                    let half_w = radius * (0.34 - 0.20 * along);
                    let off = (dx / half_w.max(1e-6)).abs();
                    if off < 1.0 {
                        lum = 0.26 * bright * (1.0 - off * off) * (1.0 - along).powi(2);
                    }
                }
                if lum > 0.0 {
                    let slot = &mut streaks[y as usize * wide + x as usize];
                    *slot = (*slot + lum).min(0.96);
                }
            }
        }
    }
    let streaks = Arc::new(streaks);
    let drops = drops(t, &c);
    let drawn = {
        let streaks = Arc::clone(&streaks);
        c.shade(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            let mut lum = streaks[y as usize * wide + x as usize];
            for (cx, cy, life, strength) in drops {
                let r = (px - cx).hypot(py - cy);
                let front = 0.03 + 0.36 * life;
                if r > front + 0.04 {
                    continue;
                }
                let width = (0.009 + 0.020 * life).max(c.px);
                let ring = bump((r - front) / width) + 0.42 * bump((r - front * 0.6) / width);
                lum += 0.45 * strength * ring;
            }
            lum.min(0.98)
        })
    };
    super::scratch::give_layer(streaks);
    drawn
}

/// Campfire: glowing low ember bed, distinct dancing flame tongues, and rising sparks.
fn render_fire(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let tongues: [(f64, f64, f64, f64, f64); FIRE_TONGUES] = std::array::from_fn(|k| {
        let i = k as i64;
        let base_u =
            0.11 + 0.78 * (k as f64 / (FIRE_TONGUES - 1) as f64) + (hash(i, 173, 1) - 0.5) * 0.06;
        let height = 0.48 + 0.34 * hash(i, 179, 2);
        let width = 0.072 + 0.042 * hash(i, 181, 3);
        let phase = hash(i, 191, 4) * TAU;
        let rate = (1.4 + 1.1 * hash(i, 193, 5)) * 1.8;
        (base_u, height, width, phase, rate)
    });
    let mut sparks = c.dots();
    let spark_r = 0.0065_f64.max(0.75 * c.px);
    for k in 0..FIRE_SPARKS {
        let (at, bright, heat) = super::hearth::spark(k, t, c.ax);
        if bright <= 0.0 {
            continue;
        }
        let g = bright * (0.78 + 0.22 * (t * 4.2 + k as f64).sin());
        let glow = blackbody(heat);
        c.around(at, (3.0 * spark_r, 3.0 * spark_r), |i, dx, dy| {
            let d2 = (dx * dx + dy * dy) / (spark_r * spark_r);
            if d2 < 9.0 {
                let w = g * (-d2).exp();
                for (d, p) in sparks[i].iter_mut().zip(glow) {
                    *d += w * p;
                }
            }
        });
    }
    let sparks = Arc::new(sparks);
    let coarse = Arc::new(Lattice::over(
        (0.0, 5.5),
        (t * 2.66, 3.2 + t * 2.66),
        t * 0.49,
    ));
    let fine = Arc::new(Lattice::over(
        (0.0, 12.0),
        (t * 4.48, 6.5 + t * 4.48),
        t * 0.84,
    ));
    let wide = c.w as usize;
    let drawn = {
        let sparks = Arc::clone(&sparks);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let n1 = coarse.noise(u * 5.5, v * 3.2 + t * 2.66, t * 0.49);
            let n2 = fine.noise(u * 12.0, v * 6.5 + t * 4.48, t * 0.84);
            let mut heat = smoothstep(0.84, 0.99, v) * (0.72 + 0.28 * n1);
            let turb = 0.30 + (0.65 * n1 + 0.35 * n2);
            let s_from_bottom = 1.0 - v;
            for (base_u, height, width, phase, rate) in tongues {
                let breath = 1.0 + 0.30 * (t * rate + phase).sin();
                let h = (height * breath).min(0.90);
                if s_from_bottom > h {
                    continue;
                }
                let up = (s_from_bottom / h).clamp(0.0, 1.0);
                let sway = 0.042 * up * up * (t * rate * 0.9 + phase).sin()
                    + 0.038 * up * (n1 - 0.5)
                    + 0.018 * up * (n2 - 0.5);
                let half_w = width * (1.0 - up).powf(0.68) * (0.45 + 0.55 * (1.0 - up * 0.3));
                let off = (u - (base_u + sway)) / half_w.max(1e-4);
                let profile = (1.0 - off * off).max(0.0);
                if profile > 0.0 {
                    let core = profile.sqrt() * (1.0 - 0.75 * up.powf(1.25));
                    heat = heat.max(core * turb);
                }
            }
            let top_fade = smoothstep(0.03, 0.12, v);
            let flame = blackbody((heat * top_fade).clamp(0.0, 1.0));
            let d = sparks[y as usize * wide + x as usize];
            [
                (flame[0] + d[0] * top_fade).min(1.0),
                (flame[1] + d[1] * top_fade).min(1.0),
                (flame[2] + d[2] * top_fade).min(1.0),
            ]
        })
    };
    super::scratch::give_dots(sparks);
    drawn
}

/// Candlelight: tapered flickering flame with a dark inner wick and a glowing wax pillar below.
fn render_candle(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (tall, lean, burn) = flicker(t);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        // The wick base sits at py = 0.30; `up` runs 0 there to 1 at the tip.
        let up = (0.30 - py) / tall;
        let from_heart = px.hypot(py - 0.30 + 0.4 * tall) / 0.36;
        let halo = 0.22 * burn * (1.0 - from_heart * from_heart).max(0.0).powi(3);
        let mut rgb = [halo, halo * 0.82, halo * 0.55];
        // Translucent wax pillar with a bright melted pool and two soft side drips.
        let wax_top = 0.31 + 0.012 * (px / 0.115).powi(2).min(1.0);
        let wax_fade = smoothstep(0.49, 0.41, py);
        if py >= wax_top && wax_fade > 0.0 {
            let drip_l = 0.045 * (-((px + 0.088) / 0.022).powi(2)).exp();
            let drip_r = 0.032 * (-((px - 0.095) / 0.019).powi(2)).exp();
            let half_wax = 0.112 + 0.008 * smoothstep(wax_top, wax_top + 0.03, py);
            let edge = 1.0 - smoothstep(half_wax - 0.012, half_wax + 0.008, px.abs());
            if edge > 0.0 {
                let depth = (py - wax_top).max(0.0);
                let round = (1.0 - (px / half_wax).powi(2)).max(0.0).sqrt();
                let pool = (-depth / 0.065).exp() * (0.45 + 0.55 * round);
                let drip = (1.0 - smoothstep(0.0, drip_l + drip_r + 0.015, depth))
                    * smoothstep(0.075, 0.105, px.abs());
                let body =
                    (0.18 + 0.62 * pool + 0.22 * drip) * round.max(0.25) * wax_fade * edge * burn;
                let wax = [body * 0.96, body * 0.72, body * 0.38];
                for (part, lit) in rgb.iter_mut().zip(wax) {
                    *part = part.max(lit);
                }
            }
        }
        // Tapered flame body above the wick.
        if (0.0..1.0).contains(&up) {
            let half = 0.19 * up.powf(0.45) * (1.0 - up).powf(0.9);
            let off = (px - lean * up * up) / half.max(1e-6);
            let body = (1.0 - off * off).max(0.0);
            if body > 0.0 {
                let heat = burn * body.sqrt() * (0.55 + 0.45 * (1.0 - up));
                let flame = blackbody(heat);
                for (part, lit) in rgb.iter_mut().zip(flame) {
                    *part = part.max(lit * body.min(1.0).powf(0.35));
                }
            }
        }
        // Dark wick rising from the wax into the lower heart of the flame.
        if (0.205..=0.335).contains(&py) {
            let along = (0.335 - py) / 0.13;
            let wick_x = lean * 0.08 * along * along;
            let wick_half = 0.011;
            let dx = (px - wick_x).abs();
            if dx < wick_half {
                let blend = 1.0 - smoothstep(0.005, wick_half, dx);
                let tip_glow = smoothstep(0.72, 1.0, along) * 0.26;
                let wick = [0.05 + tip_glow, 0.04 + tip_glow * 0.25, 0.03];
                for (part, w) in rgb.iter_mut().zip(wick) {
                    *part = *part * (1.0 - blend) + w * blend;
                }
            }
        }
        rgb
    })
}

/// Northern lights: shimmering vertical rays in a meandering curtain with a soft limiter
/// so brightness never clips to flat blobs.
fn render_aurora(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let field = Arc::new(Lattice::over(
        (t * 0.12, 2.8 + t * 0.12),
        (0.0, 1.6),
        t * 0.08,
    ));
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let curtain = field.noise(u * 2.8 + t * 0.12, v * 1.6, t * 0.08);
        let spine = 0.54 + 0.14 * (u * 3.6 + t * 0.18).sin() + 0.10 * (curtain - 0.5);
        let dv = v - spine;
        let reach = if dv < 0.0 {
            (-dv / (0.34 + 0.12 * curtain)).clamp(0.0, 4.0)
        } else {
            (dv / 0.08).clamp(0.0, 4.0)
        };
        let ribbon = (-reach * 1.45).exp();
        let r1 = (u * 26.0 + curtain * 5.2 + t * 0.32)
            .sin()
            .mul_add(0.5, 0.5)
            .powi(3);
        let r2 = (u * 51.0 - curtain * 3.4 - t * 0.20)
            .sin()
            .mul_add(0.5, 0.5)
            .powi(2);
        let rays = 0.20 + 0.80 * (0.65 * r1 + 0.35 * r2);
        let hang = smoothstep(0.05, 0.28, v) * smoothstep(0.95, 0.58, v);
        let raw = ((ribbon * rays - 0.08) * 1.9 * hang).max(0.0);
        let glow = soft_limit(raw, AURORA_CEILING);
        let high = smoothstep(0.48, 0.20, v);
        [
            glow * (0.45 + 0.53 * high),
            glow * (1.0 - 0.70 * high),
            glow * (0.65 + 0.35 * high),
        ]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// The night sky the slow way: every pixel asks every star. On a real show this took a
    /// tenth of a second a frame and the whole show stuttered while the stars were out.
    fn every_pixel_asks_every_star(t: f64, c: &Canvas) -> Vec<f64> {
        let drift = t * 0.004;
        let mut sky = Vec::new();
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let mut best: f64 = 0.0;
                for (sx, sy, rate, phase) in stars(STARS) {
                    let twinkle = (t * rate + phase).sin().mul_add(0.4, 0.6);
                    best = best.max(starlight(c, u, v, sx, sy, drift) * twinkle);
                }
                sky.push(best);
            }
        }
        sky
    }

    #[test]
    fn the_night_sky_drawn_star_by_star_is_the_same_picture() {
        // Small pictures, where a star's reach wraps right round; the size the show uses; wide
        // and tall ones; and times that drift the sky across the seam, backwards too.
        for (w, h) in [
            (2, 2),
            (3, 3),
            (24, 24),
            (64, 64),
            (256, 256),
            (96, 54),
            (54, 96),
        ] {
            let c = Canvas::new(w, h);
            for t in [0.0, 1.0, 37.5, 249.9, 612.3, -80.0, 12_345.6] {
                assert_eq!(
                    night_sky(t, &c, STARS),
                    every_pixel_asks_every_star(t, &c),
                    "{w}x{h} at {t} s"
                );
            }
        }
        let sky = night_sky(1.0, &Canvas::new(256, 256), STARS);
        assert!(sky.iter().any(|v| *v > 0.5), "there are stars");
        assert!(
            sky.iter().filter(|v| **v == 0.0).count() > sky.len() / 2,
            "and most of the sky is dark"
        );
    }

    #[test]
    fn a_star_is_round_on_a_wide_sky() {
        // The same star on a square sky and on one twice as wide: as many pixels down, and
        // twice the share of the width is not lit, so it is as many pixels across too.
        let lit = |c: &Canvas| {
            let (sx, sy) = (0.5, 0.5);
            let mut across = 0;
            let mut down = 0;
            for x in 0..c.w {
                let (u, _) = c.uv(x, 0);
                across += usize::from(starlight(c, u, sy, sx, sy, 0.0) > 0.0);
            }
            for y in 0..c.h {
                let (_, v) = c.uv(0, y);
                down += usize::from(starlight(c, sx, v, sx, sy, 0.0) > 0.0);
            }
            (across, down)
        };
        let (square_across, square_down) = lit(&Canvas::new(200, 200));
        let (wide_across, wide_down) = lit(&Canvas::new(400, 200));
        assert_eq!(square_across, square_down);
        assert_eq!((wide_across, wide_down), (square_across, square_down));
        assert!(square_across >= 4, "{square_across} pixels across");
    }

    #[test]
    fn fire_goes_from_black_through_red_and_yellow_to_white() {
        assert_eq!(blackbody(0.0), [0.0; 3], "cold is black");
        assert_eq!(blackbody(-1.0), [0.0; 3]);
        assert_eq!(blackbody(1.0), [1.0; 3], "white hot");
        assert_eq!(blackbody(2.0), [1.0; 3]);
        let ember = blackbody(0.15);
        assert!(
            ember[0] > 0.1 && ember[1] == 0.0 && ember[2] == 0.0,
            "{ember:?}"
        );
        let flame = blackbody(0.5);
        assert!(
            flame[0] == 1.0 && flame[1] > 0.3 && flame[2] == 0.0,
            "{flame:?}"
        );
        for i in 0..100 {
            let (a, b) = (
                blackbody(f64::from(i) / 100.0),
                blackbody(f64::from(i + 1) / 100.0),
            );
            assert!(
                a[0] >= a[1] && a[1] >= a[2],
                "red leads, blue trails: {a:?}"
            );
            assert!((0..3).all(|k| b[k] >= a[k]), "hotter is never dimmer");
        }
    }

    #[test]
    fn a_ring_is_born_and_dies_at_nothing() {
        let c = Canvas::new(64, 64);
        for i in 0..400 {
            let t = f64::from(i) * 0.173;
            for (cx, cy, life, strength) in drops(t, &c) {
                assert!((0.0..1.0).contains(&life));
                assert!((0.0..=1.0).contains(&strength));
                assert!(cx.abs() <= 0.42 && cy.abs() <= 0.42, "inside the picture");
                if !(0.002..0.995).contains(&life) {
                    assert!(strength < 0.04, "{strength} at {life} of its life");
                }
            }
        }
        assert_eq!(bump(0.0), 1.0);
        assert_eq!(bump(1.0), 0.0);
        assert_eq!(bump(-3.0), 0.0);
        assert!(bump(0.5) > 0.0 && bump(0.5) < 1.0);
    }

    #[test]
    fn a_candle_wavers_but_never_goes_out() {
        for i in 0..500 {
            let (tall, lean, burn) = flicker(f64::from(i) * 0.137);
            assert!((0.40..0.52).contains(&tall), "{tall}");
            assert!(lean.abs() < 0.05, "{lean}");
            assert!((0.78..=1.0).contains(&burn), "{burn}");
        }
        let f = render(GeneratorKind::Candle, 3.0, Canvas::new(96, 96), [1.0; 4]).unwrap();
        // The flame is narrow: lit down the middle, black at the sides and in the corners.
        assert!(f.pixel(48, 60)[0] > 200, "{:?}", f.pixel(48, 60));
        assert_eq!(f.pixel(2, 60), [0, 0, 0, 255]);
        assert_eq!(f.pixel(93, 60), [0, 0, 0, 255]);
        for (x, y) in [(0, 0), (95, 0), (0, 95), (95, 95)] {
            assert_eq!(f.pixel(x, y), [0, 0, 0, 255], "corner {x},{y}");
        }
        // Tapered: narrower near the tip than a third of the way up.
        let lit = |y: i64| (0..96).filter(|&x| f.pixel(x, y)[1] > 150).count();
        assert!(
            lit(62) > lit(42),
            "{} at the belly, {} near the tip",
            lit(62),
            lit(42)
        );
        assert!(lit(42) >= 1);
    }

    #[test]
    fn campfire_has_separate_bright_tongues_and_sparks_above_them() {
        let f = render(GeneratorKind::Fire, 2.5, Canvas::new(128, 128), [1.0; 4]).unwrap();
        // Across the mid-flame band there are multiple separated bright tongues with dark gaps.
        let mut peaks = 0usize;
        let mut in_tongue = false;
        for x in 0..128 {
            let bright = f.pixel(x, 96)[0] > 140;
            if bright && !in_tongue {
                peaks += 1;
            }
            in_tongue = bright;
        }
        assert!(peaks >= 3, "expected separate flame tongues, got {peaks}");
        // Above the main flames, rising sparks light isolated pixels on a mostly black sky.
        let upper_lit = (16..50)
            .flat_map(|y| (0..128).map(move |x| (x, y)))
            .map(|(x, y)| f.pixel(x, y)[0])
            .filter(|&r| r > 40)
            .count();
        assert!(upper_lit > 0, "expected sparks above the flame tongues");
        assert!(
            upper_lit < 128 * 34 / 3,
            "upper sky should stay mostly dark"
        );
    }

    #[test]
    fn northern_lights_rays_never_reach_full_level_in_60_seconds() {
        assert!(soft_limit(1000.0, AURORA_CEILING) < AURORA_CEILING);
        for sec in (0..=60).step_by(5) {
            let f = render(
                GeneratorKind::Aurora,
                f64::from(sec),
                Canvas::new(128, 128),
                [1.0; 4],
            )
            .unwrap();
            let max_ch = f
                .rgba
                .chunks_exact(4)
                .map(|p| p[0].max(p[1]).max(p[2]))
                .max()
                .unwrap();
            assert!(max_ch < 245, "aurora clipped to {max_ch} at {sec} s");
            assert!(max_ch > 90, "aurora too dim ({max_ch}) at {sec} s");
        }
    }

    #[test]
    fn rain_drops_slide_down_the_glass() {
        // Pick a drop well away from wrap seam at t=0.5 and verify it is lower at t=1.5.
        let mut moved_down = 0;
        for k in 0..GLASS_DROPS {
            let ((_, v0), _, _, _) = glass_drop(k, 0.5);
            let ((_, v1), _, _, _) = glass_drop(k, 1.5);
            if (0.05..0.7).contains(&v0) && v1 > v0 + 0.05 {
                moved_down += 1;
            }
        }
        assert!(moved_down >= 5, "expected sliding drops, got {moved_down}");
        let f = render(GeneratorKind::Water, 1.5, Canvas::new(128, 128), [1.0; 4]).unwrap();
        let brightest = f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap();
        assert!(brightest > 140, "drop glint should shine: {brightest}");
    }

    #[test]
    fn candle_has_a_dark_wick_inside_its_flame_and_wax_below() {
        let f = render(GeneratorKind::Candle, 3.0, Canvas::new(256, 256), [1.0; 4]).unwrap();
        // Inside the lower flame, the centre wick is noticeably darker than the flame beside it.
        let wick = f.pixel(128, 198)[0];
        let left = f.pixel(118, 198)[0];
        let right = f.pixel(138, 198)[0];
        assert!(
            wick + 50 < left && wick + 50 < right,
            "expected dark wick ({wick}) between flame walls ({left}, {right})"
        );
        // Below the flame base sits the lit wax candle column, fading before the bottom border.
        assert!(f.pixel(128, 218)[0] > 80, "expected lit wax beneath flame");
        assert_eq!(f.pixel(128, 255), [0, 0, 0, 255], "bottom edge stays black");
    }
}
