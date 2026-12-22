//! *Christmas fireside*: a stone hearth with a fire of logs in it, dressed for the day. The flames throw their light over the
//! stones round them, and it leans and breathes as they do, so the wall itself seems to be lit
//! by a real fire. A garland hangs along the mantel shelf; a tall surface has candles on it and a
//! wreath over it, a long shelf a wide hearth. At the big moment the logs settle: a rush of sparks, and the fire leaps up.

use super::greenery::Greenery;
use super::sheet::{add, chance, edge, lay, shown, step, swing, turn, At, Cloth, Rgb, Sheet};
use super::winter_window::flame;
use super::{kept, Canvas, Scene};
use crate::Frame;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

/// How wide the ring of stones round the opening is.
const RING: f32 = 0.105;
/// How red the thick of a flame is.
const RED: f32 = 1.15;
/// How often the logs settle by themselves, and how long that is seen, in seconds.
const SETTLE: (f64, f64) = (130.0, 7.0);

/// Where the hearth is on a surface: an opening with an arch, and a mantel shelf over it.
#[derive(Debug, Clone, Copy)]
struct Hearth {
    ax: f32,
    ay: f32,
    /// The middle of the opening, half its width and where its floor is.
    middle: f32,
    half: f32,
    floor: f32,
    /// How high its sides are before the arch, and how much the arch adds.
    sides: f32,
    arch: f32,
    /// Where the mantel shelf is.
    mantel: f32,
}

impl Hearth {
    fn of(c: &Canvas) -> Self {
        let (ax, ay) = (c.ax as f32, c.ay as f32);
        // A tall surface has a taller opening, so that the fire fills it from three metres.
        let taller = (ay - 1.35).clamp(0.0, 1.0) * 0.30;
        let (half, floor, sides, arch) = if ay > 1.35 {
            (0.355, ay - 0.10, 0.50 + taller, 0.17)
        } else if ax < 1.35 {
            (0.375 * ax, ay - 0.09, 0.43, 0.17)
        } else if ax < 2.6 {
            (0.60 * ax / 1.78, ay - 0.085, 0.43, 0.17)
        } else {
            (ax * 0.5 - 0.30, ay - 0.075, 0.48, 0.12)
        };
        let over = floor - sides - arch - RING - 0.075;
        Self {
            ax,
            ay,
            middle: ax * 0.5,
            half,
            floor,
            sides,
            arch,
            mantel: over.max(0.06),
        }
    }

    /// Half the length of the mantel shelf.
    fn shelf(&self) -> f32 {
        (self.ax * 0.5 - 0.03).min(self.half + 0.20)
    }

    /// The candles on the mantel shelf, where there is wall enough over it: the foot of each
    /// and how tall it is.
    fn candles(&self) -> Vec<(At, f32)> {
        let foot = self.mantel - 0.036;
        let end = self.shelf();
        [(-0.86, 0.17), (-0.70, 0.11), (0.70, 0.13), (0.86, 0.19)]
            .into_iter()
            .filter(|_| self.mantel > 0.45)
            .map(|(along, tall)| ((self.middle + end * along, foot), tall))
            .collect()
    }

    /// How many piles of logs burn side by side.
    fn piles(&self) -> usize {
        ((self.half / 0.42).round() as usize).max(1)
    }

    /// How far below the arch a place is, straight up from it.
    fn under_arch(&self, x: f32, y: f32) -> f32 {
        let u = (x - self.middle) / self.half;
        y - (self.floor - self.sides - self.arch * (1.0 - u * u).max(0.0).sqrt())
    }

    /// How far inside the opening a place is.
    fn inside(&self, x: f32, y: f32) -> f32 {
        let across = x - self.middle;
        let up = (self.floor - self.sides - y).max(0.0);
        let (u, v) = (across / self.half, up / self.arch);
        // How far a place is from an ellipse, near enough: how far past it, by how fast that
        // grows there.
        let k = u.hypot(v);
        let grows = (u / self.half).hypot(v / self.arch).max(1e-4);
        (k * (1.0 - k) / grows).min(self.floor - y)
    }

    /// How far along the rim of the opening a place `u` from its middle is, from its top.
    fn along(&self, u: f32, y: f32) -> f32 {
        const PARTS: u8 = 16;
        let up = self.floor - self.sides - y;
        let turn = if up > 0.0 {
            (u.abs() / self.half).atan2(up / self.arch)
        } else {
            FRAC_PI_2
        };
        let part = turn / f32::from(PARTS);
        let round: f32 = (0..PARTS)
            .map(|i| {
                let (sin, cos) = ((f32::from(i) + 0.5) * part).sin_cos();
                (self.half * cos).hypot(self.arch * sin) * part
            })
            .sum();
        (round + (-up).max(0.0)).copysign(u)
    }
}

/// What stands still at one pixel: what it reflects, how much of the fire's light reaches it,
/// how much it glows by itself, and how much of the flames it hides.
#[derive(Debug, Clone, Copy, Default)]
struct Still {
    stone: Rgb,
    lit: f32,
    ember: f32,
    front: f32,
}

/// Which block of a course or a ring a place is in, how far it is from the block's edge, and
/// where in the block it is (each way, -0.5 to 0.5).
struct Block {
    which: i64,
    from_edge: f32,
    at: At,
}

impl Block {
    /// The block of a wall of courses `high`, each `wide` long and set `shift` blocks along.
    fn of(x: f32, y: f32, wide: f32, high: f32, shift: f32) -> Self {
        let (across, down) = (x / wide + shift, y / high);
        let (i, j) = (across.floor(), down.floor());
        let at = (across - i - 0.5, down - j - 0.5);
        Self {
            which: i as i64 * 17 + j as i64 * 5,
            from_edge: ((0.5 - at.0.abs()) * wide).min((0.5 - at.1.abs()) * high),
            at,
        }
    }
}

/// The hearth and the wall round it at one place, without the logs.
fn masonry(h: &Hearth, cloth: &Cloth, x: f32, y: f32) -> Still {
    let out = -h.inside(x, y);
    let u = x - h.middle;
    if out <= 0.0 {
        // The back of the hearth: brick black with soot.
        let up = h.floor - y;
        let odd = ((up / 0.062).floor() * 0.5).fract();
        let b = Block::of(x, up, 0.135, 0.062, odd.abs());
        let g = (0.20 + 0.80 * step(0.002, 0.007, b.from_edge))
            * (0.16 + 0.10 * chance(4, b.which, 4))
            * (0.6 + 0.8 * cloth.at(x * 6.0, y * 6.0));
        return Still {
            stone: [g, g * 0.50, g * 0.32],
            lit: (-up * 1.9).exp() * (-(u / h.half).powi(2) * 0.8).exp() * 1.5,
            ..Still::default()
        };
    }
    if y > h.floor {
        // The hearth stone in front: long slabs with a lit lip.
        let v = (y - h.floor) / (h.ay - h.floor).max(0.001);
        let b = Block::of(x, 0.5, 0.42, 1.0, 0.3);
        let joint = (0.5 - b.at.0.abs()) * 0.42;
        let lip = if v < 0.12 { 1.35 } else { 1.0 };
        let g = (0.52 + 0.10 * chance(5, b.which, 5))
            * (0.7 + 0.6 * cloth.at(x * 4.0, y * 9.0))
            * step(0.0015, 0.006, joint)
            * lip;
        return Still {
            stone: [g, g * 0.80, g * 0.66],
            lit: 1.25 * (-v * 1.5).exp() * (-(u / (h.half * 1.25)).powi(2) * 1.3).exp(),
            ..Still::default()
        };
    }
    let b = if out < RING {
        wedge(h, u, y, out)
    } else {
        let row = (y / 0.108).floor() as i64;
        let wide = 0.17 + 0.09 * chance(6, row, 3);
        let mut b = Block::of(x, y, wide, 0.108, chance(6, row, 4));
        b.from_edge = b.from_edge.min(out - RING);
        b
    };
    let rough = cloth.at(x * 5.0 + (b.which % 64) as f32 * 0.37, y * 5.0);
    let grain = cloth.at(x * 17.0, y * 17.0);
    // Rounded blocks: the side that looks at the fire is the bright one.
    let to = (h.floor - 0.20 - y).atan2(-u);
    let facing = b.at.0 * to.cos() + b.at.1 * to.sin();
    let round = 1.0 + 1.05 * facing * (1.0 - step(0.0, 0.05, b.from_edge) * 0.55);
    let g = (0.42 + 0.22 * chance(7, b.which, 6))
        * (0.55 + 0.55 * rough + 0.45 * (grain - 0.45))
        * (0.10 + 0.90 * step(0.0025, 0.013, b.from_edge))
        * round.max(0.0);
    let hue = chance(8, b.which, 6);
    let far = out / 0.36;
    Still {
        stone: [g * 0.98, g * (0.80 + 0.06 * hue), g * (0.64 + 0.14 * hue)],
        lit: 0.72 / (1.0 + far * far) * (0.55 + 0.45 * step(-0.1, h.floor, y)),
        ..Still::default()
    }
}

/// The stone of the arch a place `out` of the opening is in; `u` is how far it is from the
/// middle.
fn wedge(h: &Hearth, u: f32, y: f32, out: f32) -> Block {
    const LONG: f32 = 0.118;
    let along = h.along(u, y) / LONG;
    let which = (along + 0.5).floor();
    let part = along - which;
    Block {
        which: which as i64 * 3 + 77,
        from_edge: ((0.5 - part.abs()) * LONG).min((out - 0.002).min(RING - out)),
        at: (part, out / RING - 0.5),
    }
}

/// Lays the mantel shelf, and the shadow it throws, on the wall.
fn mantel(h: &Hearth, cloth: &Cloth, px: f32, still: &mut Still, x: f32, y: f32) {
    let v = y - h.mantel;
    let along = h.shelf() - (x - h.middle).abs();
    let share = edge(along, px) * edge(0.036 - v.abs(), px);
    if share > 0.0 {
        let grain = 0.60 + 0.55 * cloth.at(x * 1.6, y * 26.0);
        let lip = if (v + 0.030).abs() < 0.006 { 1.35 } else { 1.0 };
        let shade = if v > 0.004 { 0.42 } else { 0.62 };
        let l = shade * grain * lip;
        lay(&mut still.stone, [l * 0.80, l * 0.44, l * 0.22], share);
        let lit = if v > 0.0 { 0.55 } else { 0.30 };
        still.lit += (lit - still.lit) * share;
    } else if v > 0.036 && along > 0.0 {
        still.lit *= 0.45 + 0.55 * step(0.036, 0.075, v);
    }
}

/// A log from `a` to `b`, half `r` thick: bark, its cut end, and the cracks it glows in.
fn log(all: &mut Sheet<Still>, cloth: &Cloth, a: At, b: At, r: f32, seed: f32) {
    let px = all.px();
    let long = (b.0 - a.0).hypot(b.1 - a.1);
    let (cos, sin) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
    let m = r * 1.3;
    let from = (a.0.min(b.0) - m, a.1.min(b.1) - m);
    let to = (a.0.max(b.0) + m, a.1.max(b.1) + m);
    all.each(from, to, |p, x, y| {
        let (dx, dy) = (x - a.0, y - a.1);
        let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        let thick = r * (1.0 + 0.20 * (cloth.at(u * 4.0 + seed, 1.0) - 0.5));
        let end = 1.0 - (u / (r * 0.42)).hypot(v / thick);
        if end > 0.0 {
            let ring = 0.30 + 0.16 * (0.5 + 0.5 * ((1.0 - end) * 26.0).sin());
            let share = edge(end * r * 0.42, px);
            lay(&mut p.stone, [ring * 0.95, ring * 0.60, ring * 0.32], share);
            p.ember *= 1.0 - share;
            p.front += (0.80 - p.front) * share;
            return;
        }
        let share = edge(thick - v.abs(), px) * edge(u, px) * edge(long - u, px);
        if share <= 0.0 {
            return;
        }
        let q = v / thick;
        let round = (1.0 - q * q).max(0.0).sqrt();
        let bark = cloth.at(u * 3.0 + seed, q * 2.2 + seed * 2.0);
        let split = cloth.at(u * 9.0 + seed * 3.0, q * 3.5 + 5.0);
        let g =
            (0.10 + 0.34 * bark) * (0.25 + 0.75 * round) * (0.55 + 0.45 * step(0.32, 0.5, split));
        lay(&mut p.stone, [g * 0.80, g * 0.48, g * 0.30], share);
        let glow = step(0.44, 0.33, split) * step(-0.75, 0.4, q)
            + 0.55 * step(0.35, 1.0, q) * step(0.38, 0.6, bark);
        p.ember += (glow - p.ember) * share;
        // The flames lick over it here and there.
        p.front += (0.62 + 0.36 * bark - p.front) * share;
    });
}

/// The bed of coals the logs lie on.
fn coals(all: &mut Sheet<Still>, h: &Hearth) {
    let px = all.px();
    for i in 0..(h.half * 100.0) as usize {
        let u = (chance(i, 1, 12) * 2.0 - 1.0) * 0.86;
        let r = 0.011 + 0.013 * chance(i, 2, 12);
        let at = (
            h.middle + h.half * u,
            h.floor - r * 0.6 - 0.030 * chance(i, 3, 12) * (1.0 - u * u),
        );
        let hot = 0.30 + 0.70 * chance(i, 4, 12);
        all.near(at, r, |p, x, y| {
            let (u, v) = ((x - at.0) / r, (y - at.1) / r);
            let d = 1.0 - (u * u + v * v * 1.3).sqrt();
            let share = edge(d * r, px);
            if share > 0.0 {
                lay(&mut p.stone, [0.05 + 0.06 * (-v).max(0.0); 3], share);
                p.ember += (hot * (0.55 + 0.45 * v + 0.2 * d) - p.ember) * share;
            }
        });
    }
}

/// Everything that stands still, and the cloth the flames are cut from.
struct Room {
    hearth: Hearth,
    still: Sheet<Still>,
    cloth: Cloth,
    greenery: Greenery,
}

/// Lays the wax of a candle on `foot`, `tall` high, over what is there.
fn wax(on: &mut Sheet<Rgb>, foot: At, tall: f32) {
    const R: f32 = 0.019;
    let px = on.px();
    let from = (foot.0 - R * 1.2, foot.1 - tall - 0.02);
    on.each(from, (foot.0 + R * 1.2, foot.1 + px), |p, x, y| {
        let u = (x - foot.0) / R;
        let rim = foot.1 - tall + 0.2 * R * (u * 2.0).cos();
        let share = edge((1.0 - u.abs()) * R, px) * edge(y - rim, px) * edge(foot.1 - y, px);
        let l = 0.35 + 0.65 * (1.0 - u * u).max(0.0).sqrt();
        lay(p, [l * 0.95, l * 0.80, l * 0.60], share);
    });
}

fn room(c: &Canvas) -> Room {
    let h = Hearth::of(c);
    let cloth = Cloth::woven();
    let px = 1.0 / c.w.min(c.h) as f32;
    let mut still = Sheet::made(c, Still::default(), |(x, y)| {
        let mut s = masonry(&h, &cloth, x, y);
        mantel(&h, &cloth, px, &mut s, x, y);
        // The wall ends in black before the picture does, so that the light has no box.
        let rim = x.min(h.ax - x).min(y).min(h.ay - y);
        s.lit *= step(px * 0.5, 0.05, rim);
        s
    });
    coals(&mut still, &h);
    // What hangs on the wall and stands on the shelf is drawn on what the stone reflects.
    let mut wall = Sheet::filled(c, [0.0; 3]);
    for (w, s) in wall.at.iter_mut().zip(&still.at) {
        *w = s.stone;
    }
    for (foot, tall) in h.candles() {
        wax(&mut wall, foot, tall);
    }
    let (from, to) = (h.middle - h.shelf() + 0.02, h.middle + h.shelf() - 0.02);
    let greenery = Greenery::hung(&mut wall, from, to, h.mantel, h.mantel - 0.036);
    for (s, w) in still.at.iter_mut().zip(&wall.at) {
        s.stone = *w;
    }
    let piles = h.piles();
    let q = h.half.min(0.42);
    for i in 0..piles {
        let n = i as f32;
        let x = h.middle + (n - (piles as f32 - 1.0) * 0.5) * h.half * 2.0 / piles as f32;
        let logs = [
            ((-0.62, 0.055), (0.66, 0.075), 0.045, 1.0),
            ((-0.50, 0.150), (0.42, 0.115), 0.038, 4.0),
            ((0.52, 0.045), (-0.12, 0.190), 0.036, 7.0),
        ];
        for (a, b, r, seed) in logs {
            let end = |(u, up): At| (x + q * u, h.floor - up);
            log(&mut still, &cloth, end(a), end(b), r, seed + n);
        }
    }
    Room {
        hearth: h,
        still,
        cloth,
        greenery,
    }
}

/// How the flames stand at one moment: everything about them that is the same all over.
#[derive(Debug, Clone, Copy)]
struct Blaze {
    /// How high they reach, and how big the fire is, about 0 to 1.25.
    tall: f32,
    big: f32,
    /// How bright the fire is now, and which way its light leans.
    flicker: f32,
    lean: f32,
    /// How far the cloth has climbed: the slow bend, the tongues and the fine tears.
    climbed: [f32; 3],
    /// Slow swings that run along the fire: its swell, where its tongues stand, and the ripple
    /// of its light.
    along: [f32; 3],
    /// How hot the coals are, and how far their glow has crept.
    coals: f32,
    crept: (f32, f32),
}

impl Blaze {
    fn of(s: &Scene, h: &Hearth, big: f32) -> Self {
        let (t, bass) = (s.t, s.pulse.bass);
        let round = |rate: f64| (t * rate).rem_euclid(std::f64::consts::TAU) as f32;
        Self {
            tall: (h.sides + h.arch) * (0.50 + 0.40 * big) * (1.0 + 0.12 * s.pulse.env),
            big,
            flicker: 1.0
                + 0.08 * swing(t, 5.1, 0.0)
                + 0.06 * swing(t, 8.3, 1.0)
                + 0.04 * swing(t, 12.9, 2.0)
                + 0.18 * bass,
            lean: 0.22 * swing(t, 1.7, 0.0) + 0.12 * swing(t, 3.9, 1.0),
            climbed: [
                Cloth::moved(t, 0.85),
                Cloth::moved(t, 1.55),
                Cloth::moved(t, 2.7),
            ],
            along: [round(0.9), 1.6 * swing(t, 0.45, 0.0), round(2.7)],
            coals: 0.9 + 0.3 * bass,
            crept: (Cloth::moved(t, 0.05), Cloth::moved(t, -0.12)),
        }
    }

    /// How high the flames stand over each pixel along a sheet `wide` pixels wide with `short`
    /// to a short side, as a share of how high they reach.
    fn ridge(&self, h: &Hearth, wide: usize, short: f32) -> Vec<f32> {
        (0..wide)
            .map(|i| {
                let x = (i as f32 + 0.5) / short;
                let u = (x - h.middle) / h.half;
                if u.abs() >= 1.0 {
                    return 0.0;
                }
                // Highest over the middle of each pile of logs.
                let pile = ((u * 0.5 + 0.5) * h.piles() as f32).fract() * 2.0 - 1.0;
                let swell = 0.88 + 0.16 * (self.along[0] + x * 4.0).sin();
                let tongues = 0.80 + 0.42 * (x * 13.0 + self.along[1]).cos().powi(2);
                (1.0 - u.abs().powf(3.2)) * (0.80 + 0.20 * (pile * PI).cos()) * swell * tongues
            })
            .collect()
    }

    /// The light of the flames at `(x, y)`, where they stand `ridge` high: tongues that climb,
    /// bend what is above them and are torn at the top, dark red at the rim and nearly white
    /// at the heart.
    #[inline]
    fn at(&self, h: &Hearth, cloth: &Cloth, ridge: f32, x: f32, y: f32) -> Rgb {
        let v = (h.floor - 0.036 - y) / self.tall;
        let roof = h.under_arch(x, y);
        if ridge <= 0.0 || roof <= 0.02 || !(-0.06..2.1).contains(&v) {
            return [0.0; 3];
        }
        let up = v.max(0.0);
        let bend = (cloth.at(x * 2.0 + 3.0, y * 1.5 + self.climbed[0]) - 0.5) * (0.06 + 0.50 * up);
        let tongue = cloth.at((x + bend) * 4.2, y * 1.25 + self.climbed[1]);
        let tear = cloth.at((x + bend * 1.5) * 9.5 + 7.0, y * 2.7 + self.climbed[2]);
        let rough = (tongue * 0.66 + tear * 0.34 - 0.48) * 2.7;
        let f = ridge * 1.02 - v + rough * (0.16 + 0.62 * up.min(0.8));
        if f <= 0.0 {
            return [0.0; 3];
        }
        let side = h.half - (x - h.middle).abs();
        let f = f
            * step(-0.06, 0.10, v + 0.05 * (tongue - 0.5))
            * step(-0.01, 0.05, side)
            * step(0.02, 0.24, roof);
        let hot = f * (0.62 + 0.95 * tear) * (1.0 - 0.12 * up);
        let body = step(0.0, 0.30, f);
        let l = 0.90 + 0.10 * self.flicker;
        [
            RED * step(0.0, 0.34, f) * l,
            (0.62 * step(0.10, 0.80, hot) + 0.10 * body + 0.16 * step(0.75, 1.2, hot)) * l,
            (0.05 * body + 0.40 * step(0.62, 1.25, hot)) * l,
        ]
    }

    /// How brightly the fire lights what stands over each pixel along canvas `c`: the light on
    /// the stones leans the other way from the flames, and ripples.
    fn thrown(&self, h: &Hearth, c: &Canvas) -> Vec<f32> {
        let short = c.w.min(c.h) as f32;
        (0..c.w)
            .map(|i| {
                let x = (i as f32 + 0.5) / short;
                let u = (x - h.middle) / h.half;
                let ripple = 0.12 * (self.along[2] + x * 3.0).sin();
                self.flicker * (1.0 + ripple - 0.22 * u * self.lean) * (0.55 + 0.75 * self.big)
            })
            .collect()
    }

    /// One pixel of the hearth with `thrown` of the fire's light on it and `flame` before it.
    #[inline]
    fn pixel(&self, room: &Room, still: &Still, thrown: f32, flame: Rgb, (x, y): At) -> Rgb {
        let light = still.lit * thrown;
        let mut p = [
            still.stone[0] * light * 1.75,
            still.stone[1] * light * 1.02,
            still.stone[2] * light * 0.55,
        ];
        if still.ember > 0.0 {
            let glow = room
                .cloth
                .at(x * 2.0 + self.crept.0, y * 2.0 + self.crept.1);
            let e = still.ember * (0.45 + 0.75 * glow) * self.coals;
            add(&mut p, [1.25, 0.42, 0.08], e);
        }
        if flame[0] > 0.0 {
            // A log stands dark before the fire behind it.
            let before = 1.0 - still.front;
            let hides = 0.70 * (flame[0] / RED).min(1.0) * before;
            p = std::array::from_fn(|i| p[i] * (1.0 - hides) + flame[i] * before);
        }
        p
    }
}

/// The sparks that rise all the time, and the rush of them `burst` seconds after the logs
/// settled.
fn sparks(air: &mut Sheet<Rgb>, h: &Hearth, t: f64, many: usize, burst: Option<f32>) {
    let top = h.floor - h.sides - h.arch + 0.02;
    for i in 0..many {
        let (f, nth) = turn(t, 1.7 + 1.6 * f64::from(chance(i, 1, 20)), chance(i, 2, 20));
        let n = i as f32;
        let curl = 0.035 * (f * 8.0 + n).sin() + 0.02 * (f * 19.0 + n * 2.0).sin();
        let at = (
            h.middle + h.half * 0.72 * (chance(i, 3, nth) * 2.0 - 1.0) + curl,
            h.floor - 0.10 - (h.floor - top) * f * (0.85 + 0.3 * chance(i, 4, nth)),
        );
        let l = (1.0 - f).powf(1.4) * step(0.0, 0.08, f);
        air.light(at, 0.0055, [l * 1.4, l * 0.72, l * 0.20]);
    }
    let Some(burst) = burst else {
        return;
    };
    for i in 0..260 {
        let since = burst - 0.9 * chance(i, 5, 21).powi(2);
        let life = 1.0 - since / (1.6 + 1.6 * chance(i, 9, 21));
        if since < 0.0 || life <= 0.0 {
            continue;
        }
        let way = (chance(i, 6, 21) * 2.0 - 1.0) * 1.05;
        let speed = 0.35 + 0.75 * chance(i, 7, 21);
        let at = (
            h.middle
                + h.half * 0.35 * (chance(i, 8, 21) * 2.0 - 1.0)
                + way.sin() * speed * 0.55 * (1.0 - (-1.5 * since).exp())
                + 0.03 * (since * 6.0 + i as f32).sin(),
            h.floor - 0.14 - speed * 1.05 * (1.0 - (-1.25 * since).exp()) + 0.02 * since * since,
        );
        let l = life.powf(1.3) * step(0.0, 0.05, since);
        air.light(at, 0.0062, [l * 1.7, l * 0.95, l * 0.30]);
    }
}

/// Draws one frame of the fire.
pub(super) fn draw(s: &Scene) -> Frame {
    let room = kept("fireside", &s.c, || room(&s.c));
    let h = room.hearth;
    let moment = s.moment_or_own(SETTLE.0, SETTLE.1);
    let leap = moment.map_or(0.0, |m| step(0.3, 1.2, m) * (1.0 - step(3.5, 7.0, m)));
    let big = (s.dial + 0.75 * leap).min(1.25);
    let blaze = Blaze::of(s, &h, big);
    let mut air = Sheet::dark(&s.c);
    let many = 65.0 * h.half * (0.5 + big) + 30.0 * s.pulse.beat_hit;
    sparks(&mut air, &h, s.t, many as usize, moment.map(|m| m - 0.35));
    let mut fire = Sheet::half(&s.c);
    let ridge = blaze.ridge(&h, fire.wide, fire.short);
    let short = fire.short;
    fire.redo(|(x, y), _| blaze.at(&h, &room.cloth, ridge[(x * short) as usize], x, y));
    let mut glow = Sheet::small(&s.c);
    let fires = ((h.half / 0.5).round() as usize).max(1);
    for i in 0..fires {
        let from = i as f32 - (fires as f32 - 1.0) * 0.5;
        let at = (
            h.middle + from * h.half * 2.0 / fires as f32,
            h.floor - 0.18,
        );
        let l = 0.35 * (0.6 + 0.6 * big) * blaze.flicker;
        glow.light(at, 0.60, [0.36 * l, 0.14 * l, 0.02 * l]);
    }
    let beat = s.pulse.beat_hit * s.pulse.env;
    room.greenery.light(&mut glow, &mut air, s.t, beat);
    for (i, (foot, tall)) in h.candles().into_iter().enumerate() {
        let top = (foot.0, foot.1 - tall);
        let l = 1.0 + 0.10 * swing(s.t, 6.1, i as f32 * 1.9) + 0.2 * s.pulse.bass;
        glow.light((top.0, top.1 - 0.03), 0.42, [0.62 * l, 0.34 * l, 0.11 * l]);
        flame(&mut air, top, 0.062, s.t, i as f32 * 2.3);
    }
    if h.candles().len() > 1 {
        // The wreath hangs in the light of the candles on both sides of it.
        glow.light((h.middle, h.mantel - 0.44), 0.56, [0.34, 0.20, 0.09]);
    }
    let thrown = blaze.thrown(&h, &s.c);
    let (air, glow, fire) = (Arc::new(air), Arc::new(glow), Arc::new(fire));
    let drawn = {
        let (air, glow, c) = (Arc::clone(&air), Arc::clone(&glow), s.c);
        let fire = Arc::clone(&fire);
        let short = c.w.min(c.h) as f32;
        c.paint(s.color, move |x, y| {
            let i = y as usize * c.w as usize + x as usize;
            let at = ((x as f32 + 0.5) / short, (y as f32 + 0.5) / short);
            let still = &room.still.at[i];
            let mut p = blaze.pixel(&room, still, thrown[x as usize], fire.soft(x, y), at);
            add(&mut p, air.at[i], 1.0);
            // The small lights light the stone and the fir near them, and a little of the air.
            let near = glow.soft(x, y);
            for ((v, n), stone) in p.iter_mut().zip(near).zip(still.stone) {
                *v += n * (0.10 + 1.15 * stone);
            }
            let (u, v) = c.uv(x, y);
            let ends = step(c.px as f32 * 0.5, 0.03, c.border(u, v) as f32);
            shown(p.map(|v| v * ends))
        })
    };
    Sheet::done(air);
    Sheet::done(glow);
    Sheet::done(fire);
    drawn
}
