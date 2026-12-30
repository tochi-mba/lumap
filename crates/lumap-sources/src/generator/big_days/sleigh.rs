//! The sleigh that crosses the moon in the *Winter window*: four deer galloping, a sleigh with
//! somebody in it, and gold dust left behind. It is gold against the night, and dark while it
//! passes in front of the moon.

use super::sheet::{chance, edge, step, swing, At, Rgb, Sheet};

/// The sky it crosses.
pub(super) struct Sky<'a> {
    /// How many short sides across the window is.
    pub ax: f32,
    /// Where the moon is, and its radius.
    pub moon: At,
    pub moon_r: f32,
    /// What is behind a pixel of the sky.
    pub behind: &'a dyn Fn(usize) -> Rgb,
}

/// A piece of the picture turned and sized as the deer or the sleigh it belongs to is.
#[derive(Clone, Copy)]
struct Body {
    at: At,
    size: f32,
    cos: f32,
    sin: f32,
}

impl Body {
    /// Where `(u, v)` of the body is: along it and up from it, in its own size.
    fn at(&self, u: f32, v: f32) -> At {
        (
            self.at.0 + (u * self.cos + v * self.sin) * self.size,
            self.at.1 + (u * self.sin - v * self.cos) * self.size,
        )
    }

    fn lean(&self) -> f32 {
        self.sin.atan2(self.cos)
    }
}

/// What it is drawn with.
struct Brush<'a> {
    air: &'a mut Sheet<Rgb>,
    sky: &'a Sky<'a>,
}

impl Brush<'_> {
    /// An oval, `r` across and down it before it is turned by `lean`.
    fn oval(&mut self, at: At, r: At, lean: f32) {
        let px = self.air.px();
        let reach = r.0.max(r.1) + 1.5 * px;
        let (cos, sin) = (lean.cos(), lean.sin());
        let behind = self.sky.behind;
        let (from, to) = ((at.0 - reach, at.1 - reach), (at.0 + reach, at.1 + reach));
        self.air.each_of(from, to, |p, i, x, y| {
            let (dx, dy) = (x - at.0, y - at.1);
            let d = ((dx * cos + dy * sin) / r.0).hypot((-dx * sin + dy * cos) / r.1);
            let share = edge((1.0 - d) * r.0.min(r.1), px);
            if share > 0.0 {
                let sky = behind(i);
                let gold = if sky[0] > 0.4 { 0.0 } else { 1.0 };
                for ((v, sky), g) in p.iter_mut().zip(sky).zip([1.0, 0.74, 0.34]) {
                    *v += (0.02 + g * gold - sky - *v) * share;
                }
            }
        });
    }

    /// A limb from `a` to `b`, half `r` thick.
    fn limb(&mut self, a: At, b: At, r: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let middle = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        self.oval(middle, (dx.hypot(dy) * 0.5 + r * 0.6, r), dy.atan2(dx));
    }

    /// A deer at its gallop, `stride` radians into it.
    fn deer(&mut self, b: Body, stride: f32) {
        let z = b.size;
        self.oval(b.at, (0.30 * z, 0.115 * z), b.lean());
        for (hip, from) in [(0.22, 0.0), (0.17, 2.0), (-0.20, 3.4), (-0.25, 5.2)] {
            let g = (stride + from).sin();
            let knee = b.at(hip + 0.12 * g, -0.22);
            self.limb(b.at(hip, -0.05), knee, 0.035 * z);
            let hoof = b.at(hip + 0.22 * g - 0.05, -0.38 + 0.05 * g);
            self.limb(knee, hoof, 0.024 * z);
        }
        let head = b.at(0.40, 0.27);
        self.limb(b.at(0.24, 0.05), head, 0.06 * z);
        self.limb(head, b.at(0.52, 0.25), 0.045 * z);
        for u in [0.0, 0.07] {
            let fork = b.at(0.30 + u, 0.46);
            self.limb(b.at(0.38 + u, 0.30), fork, 0.016 * z);
            self.limb(fork, b.at(0.36 + u, 0.60), 0.014 * z);
            self.limb(fork, b.at(0.44 + u, 0.47), 0.013 * z);
        }
    }

    /// The sleigh, the sack and whoever drives it; `rein` is where the last deer is.
    fn sleigh(&mut self, b: Body, rein: At) {
        let (z, lean) = (b.size, b.lean());
        let ovals = [
            ((0.0, 0.0), (0.42, 0.16), 0.0),
            ((-0.36, 0.18), (0.12, 0.24), 0.0),
            ((0.38, 0.10), (0.07, 0.15), -0.4),
            ((-0.18, 0.27), (0.20, 0.20), 0.0),
            ((0.10, 0.28), (0.13, 0.19), 0.0),
            ((0.12, 0.53), (0.085, 0.085), 0.0),
            ((0.05, 0.64), (0.10, 0.05), -0.7),
        ];
        for ((u, v), r, more) in ovals {
            self.oval(b.at(u, v), (r.0 * z, r.1 * z), lean + more);
        }
        let front = b.at(0.42, -0.24);
        self.limb(b.at(-0.45, -0.24), front, 0.022 * z);
        self.limb(front, b.at(0.56, -0.08), 0.022 * z);
        for u in [-0.2, 0.2] {
            self.limb(b.at(u, -0.10), b.at(u, -0.24), 0.02 * z);
        }
        self.limb(b.at(0.36, 0.10), rein, 0.010 * z);
    }
}

/// Draws the sleigh into `air`, `along` (0 to 1) of its way over the sky.
pub(super) fn cross(air: &mut Sheet<Rgb>, sky: &Sky<'_>, along: f32, t: f64) {
    let z = (sky.moon_r * 0.62).max(0.055);
    let way = sky.ax + z * 12.0;
    // It climbs to the moon and levels off; far from it the path is flat, so that on a wide
    // shelf it stays above the trees.
    let path = |q: f32| {
        let bow = 0.10 * (q * q).min(0.5) * if q < 0.0 { 1.0 } else { -0.4 };
        let climb = 0.10 * q.clamp(-0.7, 0.7);
        (sky.moon.0 + q, sky.moon.1 + sky.moon_r * 0.15 + bow - climb)
    };
    let body = |q: f32| {
        let (a, b) = (path(q), path(q + 0.01));
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        Body {
            at: a,
            size: z,
            cos: (b.0 - a.0) / long,
            sin: (b.1 - a.1) / long,
        }
    };
    let head = along * way - sky.moon.0 - z * 6.0;
    // Dust first: the sleigh is in front of it.
    for i in 0..90 {
        let age = chance(i, 3, 3) * 2.6;
        let from = path(head - 4.4 * z - age * way / 7.0 * 0.62);
        let at = (
            from.0 + (chance(i, 6, 3) - 0.5) * z * 0.6,
            from.1 + 0.03 * age * age + (chance(i, 5, 3) - 0.5) * z * (0.5 + age),
        );
        let glint = 0.5 + 0.5 * swing(t, 5.0 + 4.0 * f64::from(chance(i, 7, 3)), i as f32);
        // The last of it is gone when the sleigh is.
        let light = (1.0 - age / 2.6) * glint * step(1.0, 0.88, along);
        let r = 0.005 + 0.012 * glint * chance(i, 8, 3);
        air.light(at, r, [light, light * 0.75, light * 0.35]);
    }
    let mut brush = Brush { air, sky };
    let gap = 0.80 * z;
    for i in 0..4_u8 {
        let b = body(head - f32::from(i) * gap);
        brush.deer(b, 9.0 * (along * 7.5) + f32::from(i) * 1.3);
        if i > 0 {
            brush.limb(b.at, path(head - f32::from(i - 1) * gap), 0.012 * z);
        }
    }
    brush.sleigh(body(head - 4.0 * z), path(head - 3.0 * gap));
}
