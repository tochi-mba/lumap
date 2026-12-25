//! Who comes by now and then: a sleigh far off behind the shelves, a robin that lands on a
//! real one, and a present that jumps.

use super::super::light_kit::Rng;
use super::canvas::{hash, scaled, smooth, Canvas, Rgb};
use super::decor::{speck, stroke};
use super::plan::{Frame, P2};
use std::f32::consts::PI;

/// Seconds until the first comes, and between one and the next, at the least and the most.
const FIRST: (f32, f32) = (22.0, 45.0);
const BETWEEN: (f32, f32) = (90.0, 240.0);
/// How long each stays, in seconds.
const SLEIGH: f32 = 24.0;
const ROBIN: f32 = 26.0;
const PRESENT: f32 = 3.0;
/// How long the robin takes to land or to leave.
const FLIES: f32 = 2.2;
const GOLD: Rgb = [1.0, 0.76, 0.34];
/// Specks in the sleigh's trail.
const TRAIL: u32 = 170;

/// One visitor.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Guest {
    /// Which way it goes: 1 to the right, -1 to the left.
    Sleigh(f32),
    /// Where the robin lands, and the side it comes from.
    Robin(P2, f32),
    Present,
}

/// The visitors: at most one at a time.
#[derive(Debug, Clone)]
pub(super) struct Guests {
    now: Option<(Guest, f32)>,
    next: f32,
    turn: usize,
    rng: Rng,
}

impl Guests {
    pub(super) fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            now: None,
            next: FIRST.0 + (FIRST.1 - FIRST.0) * rng.unit(),
            turn: 0,
            rng,
        }
    }

    /// Moves them on by `dt` seconds; a new one comes only when it `may`. `ledges` is where the
    /// robin can land, `tree` whether there is a present to jump.
    pub(super) fn step(&mut self, dt: f32, may: bool, ledges: &[[P2; 2]], tree: bool, u: f32) {
        if let Some((who, since)) = &mut self.now {
            *since += dt;
            let stays = match who {
                Guest::Sleigh(_) => SLEIGH,
                Guest::Robin(..) => ROBIN,
                Guest::Present => PRESENT,
            };
            if *since > stays {
                self.now = None;
            }
            return;
        }
        self.next -= dt;
        if self.next > 0.0 || !may {
            return;
        }
        self.next = BETWEEN.0 + (BETWEEN.1 - BETWEEN.0) * self.rng.unit();
        let side = if self.rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let turn = self.turn % 3;
        self.turn += 1;
        let who = match turn {
            1 if !ledges.is_empty() => {
                let [a, b] = ledges[self.rng.below(ledges.len())];
                let t = 0.15 + 0.7 * self.rng.unit();
                let y = a[1] + (b[1] - a[1]) * t - 3.5 * u;
                Guest::Robin([a[0] + (b[0] - a[0]) * t, y], side)
            }
            2 if tree => Guest::Present,
            _ => Guest::Sleigh(side),
        };
        self.now = Some((who, 0.0));
    }

    /// Somebody touched the room at `p`: a robin near there flies off.
    pub(super) fn startle(&mut self, p: P2, reach: f32) {
        if let Some((Guest::Robin(at, _), since)) = &mut self.now {
            if (at[0] - p[0]).hypot(at[1] - p[1]) < reach {
                *since = since.max(ROBIN - FLIES);
            }
        }
    }

    /// How high the present is off the floor, in pixels.
    pub(super) fn hop(&self, u: f32) -> f32 {
        match self.now {
            Some((Guest::Present, s)) => {
                let up = (s * 5.2).sin().abs() * smooth(PRESENT, 0.4, s).powi(2);
                20.0 * u * up * smooth(0.0, 0.1, s)
            }
            _ => 0.0,
        }
    }

    /// Draws the sleigh, if it is out: only in the air between `frames` and `ledges`.
    pub(super) fn far(&self, on: &mut Canvas, frames: &[Frame], ledges: &[[P2; 2]], t: f64) {
        let Some((Guest::Sleigh(way), since)) = self.now else {
            return;
        };
        let u = on.u;
        let shown = |p: P2| {
            let behind = |[a, b]: &[P2; 2]| {
                p[0] > a[0] && p[0] < b[0] && p[1] > a[1] - 5.0 * u && p[1] < a[1] + 15.0 * u
            };
            !frames.iter().any(|f| f.holds(p, 0.0)) && !ledges.iter().any(behind)
        };
        sleigh(on, way, since / SLEIGH, t, &shown);
    }

    /// Draws the robin, if it is here.
    pub(super) fn near(&self, on: &mut Canvas, own: f32) {
        let Some((Guest::Robin(at, side), s)) = self.now else {
            return;
        };
        let u = on.u;
        let gone = (1.0 - s / FLIES)
            .max((s - (ROBIN - FLIES)) / FLIES)
            .clamp(0.0, 1.0);
        if gone > 0.0 {
            // In over the ledge in a curve, and away again on the other side.
            let from = if s < FLIES { -side } else { side };
            let k = gone * gone * (3.0 - 2.0 * gone);
            let p = [
                at[0] + from * 150.0 * u * gone,
                at[1] - 95.0 * u * k - 10.0 * u * (gone * PI).sin(),
            ];
            let bird = Robin {
                at: p,
                look: side,
                flap: (s * 38.0).sin(),
                stands: false,
            };
            bird.draw(on, own * smooth(1.0, 0.8, gone));
            return;
        }
        // It hops along a little, and looks one way and the other.
        let rests = s - FLIES;
        let step = (rests / 3.1).floor();
        let into = (rests / 3.1).fract() * 3.1;
        let hops = |k: f32| 7.0 * u * (hash(k as u32, 17) - 0.5) * 2.0;
        let slide = smooth(0.0, 0.32, into);
        let x = at[0] + hops(step) + (hops(step + 1.0) - hops(step)) * slide;
        let up = if into < 0.32 {
            (into / 0.32 * PI).sin() * 6.0 * u
        } else {
            0.0
        };
        let look = if hash(step as u32, 23) < 0.5 {
            1.0
        } else {
            -1.0
        };
        let bird = Robin {
            at: [x, at[1] - up],
            look,
            flap: 0.0,
            stands: true,
        };
        bird.draw(on, own);
    }

    /// Whether somebody is here.
    #[cfg(test)]
    pub(super) fn any(&self) -> bool {
        self.now.is_some()
    }
}

/// Draws the sleigh a share `p` of the way across, its trail behind it.
fn sleigh(on: &mut Canvas, way: f32, p: f32, t: f64, shown: &impl Fn(P2) -> bool) {
    let u = on.u;
    let (w, h) = (on.w as f32, on.h as f32);
    let s = 2.0 * u;
    let went = p * (w + 200.0 * u) - 70.0 * u;
    // Up across the room in a long bow, breathing a little.
    let path = |x: f32| {
        let k = x / w;
        let bow = (k.clamp(0.0, 1.0) * PI).sin() * h * 0.05;
        h * (0.50 - 0.33 * k.clamp(-0.1, 1.1)) - bow + (x / (70.0 * u)).sin() * 2.0 * u
    };
    let screen = |x: f32| if way > 0.0 { x } else { w - x };
    for i in 0..TRAIL {
        let own = hash(i, 900);
        let age = i as f32 / TRAIL as f32;
        let x = went - 14.0 * s - age * 230.0 * u;
        let falls = age * age * 34.0 * u * (0.3 + hash(i, 901));
        let at = [screen(x), path(x) + (own - 0.5) * 4.0 * u + falls];
        if !shown(at) {
            continue;
        }
        let winks = ((t * 3.0 + f64::from(i) * 2.4).sin() as f32).max(0.0);
        let much = (1.0 - age).powf(1.5) * (0.25 + 0.6 * winks);
        speck(on, at, 0.8 * u, scaled(GOLD, much));
    }
    let at = |dx: f32, dy: f32| {
        let x = went + dx * s;
        [screen(x), path(x) + dy * s]
    };
    for (a, b, wide, much) in SLED {
        let line = (at(a[0], a[1]), at(b[0], b[1]));
        stroke(on, line, wide * s, scaled(GOLD, much), shown);
    }
    for k in 0..3u8 {
        let o = 12.0 + 9.0 * f32::from(k);
        let j = (t * 7.0 + f64::from(k) * 1.7).sin() as f32;
        let y = -1.2 + j * 0.5;
        for (a, b, wide, much) in DEER {
            let line = (at(o + a[0], y + a[1]), at(o + b[0], y + b[1]));
            stroke(on, line, wide * s, scaled(GOLD, much), shown);
        }
        for (x, step) in [(0.2, 1.0), (1.0, -1.0), (3.8, -1.0), (4.6, 1.0)] {
            let line = (at(o + x, y + 0.6), at(o + x + step * j * 1.9, y + 3.9));
            stroke(on, line, 0.28 * s, scaled(GOLD, 0.6), shown);
        }
        if k < 2 {
            let line = (at(o + 6.0, y - 1.0), at(o + 9.0, y - 1.0));
            stroke(on, line, 0.2 * s, scaled(GOLD, 0.4), shown);
        }
    }
}

/// A line of the drawing: from, to, half its width and how bright.
type Line = (P2, P2, f32, f32);

/// The sleigh: runners, struts, the seat and its load, somebody in it, and the reins.
const SLED: [Line; 11] = [
    ([-13.0, 3.6], [4.0, 3.6], 0.45, 0.8),
    ([4.0, 3.6], [6.5, 1.6], 0.45, 0.8),
    ([-10.0, 3.6], [-9.0, 1.0], 0.35, 0.6),
    ([1.0, 3.6], [1.0, 1.0], 0.35, 0.6),
    ([-11.0, -3.6], [-10.0, 0.4], 0.9, 0.62),
    ([-10.0, 0.4], [2.0, 0.6], 1.3, 0.62),
    ([2.0, 0.6], [4.5, -2.2], 0.7, 0.62),
    ([-8.0, -3.2], [-6.0, -1.2], 2.4, 0.62),
    ([-2.0, -3.4], [-2.0, -0.6], 1.35, 0.62),
    ([-2.0, -5.6], [-2.0, -5.2], 1.0, 0.62),
    ([4.0, -1.0], [12.0, -1.6], 0.22, 0.45),
];

/// A reindeer, but for its legs.
const DEER: [Line; 5] = [
    ([0.0, 0.0], [4.6, -0.2], 0.95, 0.72),
    ([4.6, -0.4], [6.0, -3.0], 0.55, 0.70),
    ([6.0, -3.2], [7.4, -2.8], 0.5, 0.72),
    ([5.9, -3.6], [5.2, -6.0], 0.22, 0.60),
    ([5.5, -5.0], [6.7, -6.1], 0.2, 0.55),
];

/// The robin: where its feet are, which way it looks, how its wing stands, whether it stands.
#[derive(Debug, Clone, Copy)]
struct Robin {
    at: P2,
    look: f32,
    flap: f32,
    stands: bool,
}

const BROWN: Rgb = [0.42, 0.30, 0.18];
const RED: Rgb = [1.0, 0.26, 0.05];
const WHITE: Rgb = [0.82, 0.78, 0.70];

impl Robin {
    /// Draws it by the light round it, `own` of a little light it always has.
    fn draw(&self, on: &mut Canvas, own: f32) {
        let u = on.u;
        let s = 1.8 * u;
        let [x, feet] = self.at;
        let y = feet - 3.2 * s;
        let light = on
            .light_at(x, feet - 5.0 * u)
            .map(|v| (0.10 * own + v * 2.6) * 2.2);
        if self.stands {
            for k in [-0.7, 0.9] {
                let line = ([x + k * s, y + 2.6 * s], [x + k * s, feet]);
                let c = [light[0] * 0.27, light[1] * 0.18, light[2] * 0.13];
                stroke(on, line, 0.3 * s, c, &|_| true);
            }
        }
        // Tail, back, belly, breast, head, face.
        let mut parts = [
            ([-4.9, 0.6], [2.6, 0.8], BROWN, 0.8),
            ([-0.2, 0.0], [3.6, 3.3], BROWN, 1.0),
            ([0.6, 1.2], [2.9, 2.3], WHITE, 0.8),
            ([1.4, -0.5], [2.5, 2.5], RED, 1.15),
            ([1.2, -3.1], [2.3, 2.1], BROWN, 1.0),
            ([2.0, -2.6], [1.7, 1.7], RED, 1.2),
            ([-1.6, 0.2], [2.4, 1.7], BROWN, 0.62),
            ([4.0, -2.9], [0.95, 0.42], [0.5, 0.38, 0.2], 1.0),
            ([2.1, -3.5], [0.55, 0.55], [0.01; 3], 0.2),
        ];
        if !self.stands {
            let wing = [3.0, 1.2 + self.flap.abs()];
            parts[6] = ([-1.4, -2.4 * self.flap], wing, BROWN, 1.1);
        }
        for ([cx, cy], [rx, ry], c, shade) in parts {
            let at = [x + cx * s * self.look, y + cy * s];
            let (rx, ry) = (rx * s, ry * s);
            on.each(at, rx + 1.0, ry + 1.0, |on, dx, dy, i| {
                let e = (dx / rx).hypot(dy / ry);
                let cover = ((1.0 - e) * rx.min(ry) + 0.5).clamp(0.0, 1.0) * own.min(1.0);
                if cover > 0.0 {
                    let round = (1.15 - 0.55 * dy / ry - 0.25 * e * e) * shade;
                    let c = std::array::from_fn(|k| (c[k] * round * light[k]).clamp(0.0, 1.0));
                    on.over(i, cover, c);
                }
            });
        }
        let eye = [x + 2.3 * s * self.look, y - 3.75 * s];
        speck(on, eye, 0.35 * s, scaled([0.45, 0.45, 0.42], own));
    }
}
