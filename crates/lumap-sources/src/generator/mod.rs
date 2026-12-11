//! Procedural animated sources, rendered on the CPU so the oracle can test them.

mod illusions;
mod looks;
mod scenes;
mod scenes_odyssey;

use crate::{Frame, FrameSource};
use lumap_core::project::{GeneratorKind, Playback, SourceKind};
use std::sync::Arc;

/// Side length of generated frames.
pub const GENERATOR_SIZE: u32 = 256;

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[inline]
fn tint_px(v: f64, color: [f32; 4]) -> [u8; 4] {
    let v = v.clamp(0.0, 1.0);
    [
        (v * f64::from(color[0].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (v * f64::from(color[1].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (v * f64::from(color[2].clamp(0.0, 1.0)) * 255.0).round() as u8,
        (f64::from(color[3].clamp(0.0, 1.0)) * 255.0).round() as u8,
    ]
}

/// Renders a pattern at time `t` (seconds, already scaled by speed) tinted with `color`.
pub fn render(kind: GeneratorKind, t: f64, color: [f32; 4], size: u32) -> Frame {
    let n = size.max(2);
    let fsize = f64::from(n);
    if let Some(frame) = looks::render(kind, t, n, color) {
        return frame;
    }
    match kind {
        GeneratorKind::Plasma => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = (f64::from(x) / fsize, f64::from(y) / fsize);
            let s = (u * 8.0 + t).sin()
                + (v * 6.0 - t * 1.3).sin()
                + ((u + v) * 5.0 + t * 0.7).sin()
                + ((u * u + v * v).sqrt() * 9.0 - t * 2.0).sin();
            tint_px(s.mul_add(0.125, 0.5), color)
        }),
        GeneratorKind::Noise => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = (f64::from(x) / fsize * 6.0, f64::from(y) / fsize * 6.0);
            tint_px(value_noise(u, v, t * 0.8), color)
        }),
        GeneratorKind::ColorCycle => Frame::from_fn_shared(n, n, move |x, y| {
            let hue = (f64::from(x) / fsize + t * 0.1).rem_euclid(1.0);
            let [r, g, b] = hsv_to_rgb(hue, 1.0, 1.0);
            let a = (f64::from(color[3].clamp(0.0, 1.0)) * 255.0).round() as u8;
            let _ = y;
            [
                (r * f64::from(color[0].clamp(0.0, 1.0)) * 255.0).round() as u8,
                (g * f64::from(color[1].clamp(0.0, 1.0)) * 255.0).round() as u8,
                (b * f64::from(color[2].clamp(0.0, 1.0)) * 255.0).round() as u8,
                a,
            ]
        }),
        GeneratorKind::Strobe => {
            let on = (t * 4.0).fract() < 0.5;
            Frame::solid(2, 2, tint_px(if on { 1.0 } else { 0.0 }, color))
        }
        GeneratorKind::Radar => {
            let sweep = (t * 1.5).rem_euclid(std::f64::consts::TAU);
            Frame::from_fn_shared(n, n, move |x, y| {
                let (dx, dy) = (f64::from(x) / fsize - 0.5, f64::from(y) / fsize - 0.5);
                let angle = dy.atan2(dx).rem_euclid(std::f64::consts::TAU);
                let behind =
                    (sweep - angle).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
                let r = (dx * dx + dy * dy).sqrt();
                let ring = if (r * 10.0).fract() < 0.08 { 0.25 } else { 0.0 };
                let v = if r > 0.5 {
                    0.0
                } else {
                    (1.0 - behind).powi(3) * 0.9 + ring
                };
                tint_px(v, color)
            })
        }
        GeneratorKind::GridPulse => {
            let cell = (n / 8).max(1);
            let pulse = (t * 2.0).sin().mul_add(0.5, 0.5);
            Frame::from_fn_shared(n, n, move |x, y| {
                let (cx, cy) = (x % cell, y % cell);
                let line = cx < 2 || cy < 2;
                tint_px(
                    if line {
                        0.6 + 0.4 * pulse
                    } else {
                        0.05 * pulse
                    },
                    color,
                )
            })
        }
        // Drawn by `looks::render` above.
        _ => Frame::solid(2, 2, tint_px(0.0, color)),
    }
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match (i as i64).rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn hash(x: i64, y: i64, z: i64) -> f64 {
    let mut h = (x.wrapping_mul(374_761_393)
        ^ y.wrapping_mul(668_265_263)
        ^ z.wrapping_mul(2_147_483_647)) as u64;
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h % 10_000) as f64 / 10_000.0
}

fn value_noise(x: f64, y: f64, z: f64) -> f64 {
    noise_with(x, y, z, hash)
}

/// Value noise at a point, its lattice corners from `corner`.
fn noise_with(x: f64, y: f64, z: f64, corner: impl Fn(i64, i64, i64) -> f64) -> f64 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (x - xi, y - yi, z - zi);
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    let (sx, sy, sz) = (smooth(fx), smooth(fy), smooth(fz));
    let (xi, yi, zi) = (xi as i64, yi as i64, zi as i64);
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let c = |dx: i64, dy: i64, dz: i64| corner(xi + dx, yi + dy, zi + dz);
    let x0 = lerp(
        lerp(c(0, 0, 0), c(1, 0, 0), sx),
        lerp(c(0, 1, 0), c(1, 1, 0), sx),
        sy,
    );
    let x1 = lerp(
        lerp(c(0, 0, 1), c(1, 0, 1), sx),
        lerp(c(0, 1, 1), c(1, 1, 1), sx),
        sy,
    );
    lerp(x0, x1, sz)
}

/// The lattice of [`value_noise`] over one box, hashed once for a whole frame: a generator
/// that asks for noise at every pixel pays for a few dozen hashes instead of eight a pixel,
/// and gets exactly the same values (a point outside the box is hashed as before).
struct Lattice {
    from: (i64, i64, i64),
    size: (i64, i64),
    corners: Vec<f64>,
}

impl Lattice {
    /// The lattice under every point with `x` and `y` in the given ranges and depth `z`.
    fn over(x: (f64, f64), y: (f64, f64), z: f64) -> Self {
        let from = (x.0.floor() as i64, y.0.floor() as i64, z.floor() as i64);
        let size = (
            x.1.floor() as i64 - from.0 + 2,
            y.1.floor() as i64 - from.1 + 2,
        );
        let mut corners = Vec::with_capacity((size.0 * size.1 * 2).max(0) as usize);
        for dz in 0..2 {
            for dy in 0..size.1 {
                for dx in 0..size.0 {
                    corners.push(hash(from.0 + dx, from.1 + dy, from.2 + dz));
                }
            }
        }
        Self {
            from,
            size,
            corners,
        }
    }

    fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
        let (dx, dy, dz) = (
            xi as i64 - self.from.0,
            yi as i64 - self.from.1,
            zi as i64 - self.from.2,
        );
        if dx >= 0 && dx + 1 < self.size.0 && dy >= 0 && dy + 1 < self.size.1 && dz == 0 {
            let (fx, fy, fz) = (x - xi, y - yi, z - zi);
            let sx = fx * fx * (3.0 - 2.0 * fx);
            let sy = fy * fy * (3.0 - 2.0 * fy);
            let sz = fz * fz * (3.0 - 2.0 * fz);
            let w = self.size.0 as usize;
            let plane = (self.size.0 * self.size.1) as usize;
            let i00 = dy as usize * w + dx as usize;
            let i01 = i00 + w;
            let c = &self.corners;
            let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
            let x0 = lerp(
                lerp(c[i00], c[i00 + 1], sx),
                lerp(c[i01], c[i01 + 1], sx),
                sy,
            );
            let x1 = lerp(
                lerp(c[plane + i00], c[plane + i00 + 1], sx),
                lerp(c[plane + i01], c[plane + i01 + 1], sx),
                sy,
            );
            lerp(x0, x1, sz)
        } else {
            noise_with(x, y, z, |cx, cy, cz| {
                let (dx, dy, dz) = (cx - self.from.0, cy - self.from.1, cz - self.from.2);
                if (0..self.size.0).contains(&dx)
                    && (0..self.size.1).contains(&dy)
                    && (0..2).contains(&dz)
                {
                    self.corners[((dz * self.size.1 + dy) * self.size.0 + dx) as usize]
                } else {
                    hash(cx, cy, cz)
                }
            })
        }
    }
}

/// A generator as a frame source.
pub struct GeneratorSource {
    kind: GeneratorKind,
    speed: f32,
    color: [f32; 4],
    size: u32,
    last_t: Option<f64>,
    frame: Option<Arc<Frame>>,
}

impl GeneratorSource {
    /// Creates a generator rendering at [`GENERATOR_SIZE`].
    pub fn new(kind: GeneratorKind, speed: f32, color: [f32; 4]) -> Self {
        Self {
            kind,
            speed,
            color,
            size: GENERATOR_SIZE,
            last_t: None,
            frame: None,
        }
    }

    /// Updates the parameters without resetting time.
    pub fn configure(&mut self, speed: f32, color: [f32; 4]) {
        if (speed, color) != (self.speed, self.color) {
            self.speed = speed;
            self.color = color;
            self.last_t = None;
        }
    }
}

impl FrameSource for GeneratorSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if self.speed == 0.0 && self.last_t.is_some() && self.frame.is_some() {
            return self.frame.clone();
        }
        if self.last_t != Some(t) || self.frame.is_none() {
            self.frame = Some(Arc::new(render(
                self.kind,
                t * f64::from(self.speed),
                self.color,
                self.size,
            )));
            self.last_t = Some(t);
        }
        self.frame.clone()
    }
    fn is_live(&self) -> bool {
        true
    }
    fn rests(&self) -> bool {
        true
    }
    fn set_playback(&mut self, _playback: &Playback) {}
    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Generator {
            pattern,
            speed,
            color,
        } = kind
        {
            if *pattern != self.kind {
                self.kind = *pattern;
                self.last_t = None;
            }
            self.configure(*speed, *color);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn every_generator_is_deterministic_and_consistent() {
        for kind in GeneratorKind::ALL {
            let a = render(kind, 1.25, [1.0, 0.5, 0.25, 1.0], 32);
            let b = render(kind, 1.25, [1.0, 0.5, 0.25, 1.0], 32);
            assert_eq!(a, b, "{kind:?} is deterministic");
            assert!(a.is_consistent());
            let later = render(kind, 2.13, [1.0, 0.5, 0.25, 1.0], 32);
            assert_ne!(a, later, "{kind:?} animates");
            assert!(a.rgba.chunks_exact(4).all(|p| p[3] == 255));
            let tinted = render(kind, 1.25, [0.0, 1.0, 0.0, 0.5], 32);
            assert!(
                tinted
                    .rgba
                    .chunks_exact(4)
                    .all(|p| p[0] == 0 && p[3] == 128),
                "{kind:?} honours the tint and alpha"
            );
        }
        assert_eq!(
            render(GeneratorKind::Plasma, 0.0, [1.0; 4], 1).width,
            2,
            "size is clamped to 2"
        );
    }

    /// How long each generator takes to draw one frame at the size the show uses: the best of
    /// a few tries, so a busy computer does not blur it.
    fn costs() -> Vec<(GeneratorKind, std::time::Duration)> {
        GeneratorKind::ALL
            .into_iter()
            .map(|kind| {
                let best = (0..5)
                    .map(|i| {
                        let start = std::time::Instant::now();
                        let frame =
                            render(kind, 1.0 + f64::from(i) * 0.37, [1.0; 4], GENERATOR_SIZE);
                        std::hint::black_box(frame);
                        start.elapsed()
                    })
                    .min()
                    .unwrap();
                (kind, best)
            })
            .collect()
    }

    /// Prints what every generator costs: `cargo test -p lumap-sources -- --ignored
    /// --nocapture generator_costs`.
    #[test]
    #[ignore = "prints timings; run on purpose"]
    #[allow(clippy::print_stderr)]
    fn generator_costs() {
        let mut all = costs();
        all.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
        for (kind, t) in all {
            eprintln!("{:>8.2} ms  {kind:?}", t.as_secs_f64() * 1000.0);
        }
    }

    /// Every lit generator is drawn again on every frame of a show, so one that costs far more
    /// than the rest makes the whole show stutter while it is up. The night sky did: a tenth of
    /// a second a frame, thirty times the others. Compared with the others rather than with a
    /// clock, so a slow computer and an unoptimised build pass alike.
    #[test]
    fn no_generator_costs_many_times_what_the_others_do() {
        let mut all = costs();
        all.sort_by_key(|(_, t)| *t);
        let middle = all[all.len() / 2].1;
        let (slowest, cost) = all[all.len() - 1];
        assert!(
            cost <= middle * 10,
            "{slowest:?} takes {cost:?} a frame; a generator in the middle takes {middle:?}"
        );
    }

    #[test]
    fn a_lattice_gives_exactly_the_noise_it_stands_for() {
        let field = Lattice::over((0.0, 5.0), (1.3, 3.8), 2.7);
        for i in 0..200 {
            let (x, y) = (f64::from(i) * 0.031, 1.3 + f64::from(i % 17) * 0.15);
            assert_eq!(
                field.noise(x, y, 2.7).to_bits(),
                value_noise(x, y, 2.7).to_bits()
            );
        }
        // Outside its box it hashes as before.
        assert_eq!(
            field.noise(-3.2, 9.5, 7.1).to_bits(),
            value_noise(-3.2, 9.5, 7.1).to_bits()
        );
    }

    #[test]
    fn strobe_flashes_and_radar_sweeps() {
        let on = render(GeneratorKind::Strobe, 0.0, [1.0; 4], 4);
        let off = render(GeneratorKind::Strobe, 0.13, [1.0; 4], 4);
        assert_eq!(on.pixel(0, 0)[0], 255);
        assert_eq!(off.pixel(0, 0)[0], 0);
        let r = render(GeneratorKind::Radar, 0.0, [1.0; 4], 64);
        assert_eq!(r.pixel(0, 0), [0, 0, 0, 255], "outside the dish is black");
        assert!(r.pixel(32, 32)[0] > 0);
    }

    #[test]
    fn helpers() {
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]);
        assert_eq!(hsv_to_rgb(1.0 / 3.0, 1.0, 1.0)[1], 1.0);
        assert_eq!(hsv_to_rgb(2.0 / 3.0, 1.0, 1.0)[2], 1.0);
        for h in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let rgb = hsv_to_rgb(h, 1.0, 1.0);
            assert!(rgb.iter().all(|c| (0.0..=1.0).contains(c)));
        }
        let n = value_noise(0.5, 0.5, 0.5);
        assert!((0.0..=1.0).contains(&n));
        assert_eq!(
            value_noise(1.0, 2.0, 3.0),
            hash(1, 2, 3),
            "lattice points hit the hash"
        );
    }

    #[test]
    fn source_caches_per_time_and_reconfigures() {
        let mut g = GeneratorSource::new(GeneratorKind::Noise, 1.0, [1.0; 4]);
        assert!(g.is_live());
        let a = g.frame(1.0).unwrap();
        let b = g.frame(1.0).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "same time, same frame");
        let c = g.frame(1.5).unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
        g.configure(2.0, [1.0; 4]);
        let d = g.frame(1.5).unwrap();
        assert!(!Arc::ptr_eq(&c, &d), "reconfiguring re-renders");
        g.configure(2.0, [1.0; 4]);
        let e = g.frame(1.5).unwrap();
        assert!(Arc::ptr_eq(&d, &e));
        g.set_playback(&Playback::default());
        FrameSource::configure(
            &mut g,
            &SourceKind::Generator {
                pattern: GeneratorKind::Radar,
                speed: 2.0,
                color: [1.0; 4],
            },
        );
        let f = g.frame(1.5).unwrap();
        assert!(!Arc::ptr_eq(&e, &f), "a new pattern re-renders");
        FrameSource::configure(&mut g, &SourceKind::Solid { color: [0.0; 4] });
        assert!(
            Arc::ptr_eq(&f, &g.frame(1.5).unwrap()),
            "foreign kinds are ignored"
        );
    }
}
