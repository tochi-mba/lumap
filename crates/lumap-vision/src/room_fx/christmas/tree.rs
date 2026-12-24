//! The tree, the garlands and the wreath: needles with lights wound through them, and baubles
//! on the ends of the branches.

use super::super::light_kit::Rng;
use super::canvas::{hash, Canvas};
use super::decor::SHINES;
use super::plan::{along, length, route, Bulb, Green, Spot, P2};
use super::thicket::{garland, spruce, width_at, Among, Needles, Thicket, Tip, CHANNELS, TILT};
use std::f32::consts::TAU;

/// The most baubles on the tree.
const MOST_BAUBLES: usize = 18;

/// A light among needles.
#[derive(Debug, Clone, Copy)]
pub(super) struct Nested {
    pub(super) bulb: Bulb,
    /// How far it stands out toward the room, and how much of it shows.
    pub(super) z: f32,
    pub(super) shows: f32,
}

/// A bauble on the tree and the lights it sees.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bauble {
    pub(super) at: [f32; 3],
    pub(super) r: f32,
    pub(super) kind: usize,
    pub(super) sees: [usize; SHINES],
}

/// Needles with lights in them.
#[derive(Debug, Clone, Default)]
pub(super) struct Dressed {
    pub(super) needles: Needles,
    pub(super) lights: Vec<Nested>,
    pub(super) baubles: Vec<Bauble>,
    pub(super) berries: Vec<P2>,
}

/// Bulbs with no share seen yet, as the needles want them.
fn among(lights: &[Nested]) -> Vec<Among> {
    let one = |n: &Nested| Among {
        at: [n.bulb.at[0], n.bulb.at[1], n.z],
        channel: n.bulb.channel,
    };
    lights.iter().map(one).collect()
}

fn seen(mut lights: Vec<Nested>, shows: &[f32]) -> Vec<Nested> {
    for (l, s) in lights.iter_mut().zip(shows) {
        l.shows = *s;
    }
    lights
}

impl Dressed {
    /// A garland or a wreath along `green`; its lights come on after those nearer `heart`.
    pub(super) fn garland(on: &Canvas, rng: &mut Rng, green: &Green, heart: P2) -> Self {
        let (line, thick, u) = (&green.line, green.thick, on.u);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in line {
            for c in 0..2 {
                lo[c] = lo[c].min(p[c] - 1.7 * thick);
                hi[c] = hi[c].max(p[c] + 1.7 * thick);
            }
        }
        let mut heap = Thicket::new(on, lo, hi);
        garland(&mut heap, rng, line, thick, u);
        let long = length(line);
        let n = (long / green.gap).round().max(3.0) as usize;
        let (near, back) = route(line, heart);
        let lights: Vec<Nested> = (0..n)
            .map(|k| {
                let far = (k as f32 + 0.5) / n as f32 * long;
                let ([x, y], _) = along(line, far);
                let turn = k as f32 * 2.4;
                Nested {
                    bulb: Bulb {
                        at: [x, y + thick * 0.55 * turn.sin()],
                        channel: (k * 5 + k / 7) % CHANNELS,
                        size: 0.8 + 0.3 * hash(k as u32, 7),
                        far: near + if back { long - far } else { far },
                        share: 1.0,
                        edge: true,
                    },
                    z: thick * (0.75 * turn.cos() + 0.25),
                    shows: 1.0,
                }
            })
            .collect();
        let mut berries = Vec::new();
        let (mut far, mut k) = (15.0 * u, 0);
        while far < long {
            let ([x, y], _) = along(line, far);
            berries.push([x, y + thick * 0.25]);
            far += 26.0 * u * (0.8 + 0.5 * hash(k, 31));
            k += 1;
        }
        let (needles, shows) = heap.finish(&among(&lights), thick * 0.85, None);
        Self {
            needles,
            lights: seen(lights, &shows),
            baubles: Vec::new(),
            berries,
        }
    }

    /// The tree at `spot`: its lights wind down it from the star.
    pub(super) fn tree(on: &Canvas, rng: &mut Rng, spot: &Spot) -> Self {
        let u = on.u;
        let Spot { x, top, tall, half } = *spot;
        let mut heap = Thicket::new(
            on,
            [x - half * 1.3, top - 3.0 * u],
            [x + half * 1.3, top + tall * 1.08 + 6.0 * u],
        );
        let tips = spruce(&mut heap, rng, (x, top), (tall, half), u);
        let n = (tall / (2.6 * u)).round().clamp(40.0, 130.0) as usize;
        let turns = (tall / (36.0 * u)).clamp(4.5, 9.0);
        let lights: Vec<Nested> = (0..n)
            .map(|i| {
                let k = i as u32;
                let down = ((i as f32 + 0.7) / n as f32).powf(0.62);
                let wound = turns * ((i as f32 + 0.5) / n as f32).powf(0.8);
                let turn = TAU * wound + 0.3 * hash(k, 3);
                let deep = if i % 6 == 0 { 0.45 } else { 1.0 };
                let r = width_at(half, down) * (0.80 + 0.16 * hash(k, 1)) * deep;
                let y = top + tall * (0.05 + 0.80 * down) + r * 0.25 + turn.sin() * r * TILT;
                Nested {
                    bulb: Bulb {
                        at: [x + r * turn.cos(), y],
                        channel: (i * 5 + i / 7) % CHANNELS,
                        size: 0.72 + 0.45 * hash(k, 9),
                        far: down,
                        share: 1.0,
                        edge: true,
                    },
                    z: turn.sin() * r,
                    shows: 1.0,
                }
            })
            .collect();
        let (needles, shows) = heap.finish(&among(&lights), 0.036 * tall, Some([x, top]));
        let baubles = hang(tips, rng, spot, &lights, u);
        Self {
            needles,
            lights: seen(lights, &shows),
            baubles,
            berries: Vec::new(),
        }
    }
}

/// Hangs baubles from the ends of branches that come toward the room, none touching another.
fn hang(tips: Vec<Tip>, rng: &mut Rng, spot: &Spot, lights: &[Nested], u: f32) -> Vec<Bauble> {
    let mut front: Vec<Tip> = tips
        .into_iter()
        .filter(|t| t.front > 0.02 && t.down > 0.10)
        .collect();
    for i in (1..front.len()).rev() {
        front.swap(i, rng.below(i + 1));
    }
    let scale = 0.55 + 0.45 * spot.tall / (300.0 * u);
    let floor = spot.top + spot.tall + 2.0 * u;
    let mut out: Vec<Bauble> = Vec::new();
    for tip in front {
        if out.len() >= MOST_BAUBLES {
            break;
        }
        let r = (4.4 + 3.0 * hash(out.len() as u32, 21) + 1.6 * tip.down) * u * scale;
        let at = [
            tip.at[0] * 0.9 + spot.x * 0.1,
            tip.at[1] + r * 0.75,
            tip.at[2],
        ];
        let clear = |b: &Bauble| (at[0] - b.at[0]).hypot(at[1] - b.at[1]) > (r + b.r) * 2.2;
        if at[1] + r < floor && out.iter().all(clear) {
            out.push(Bauble {
                at,
                r,
                kind: out.len() % 4,
                sees: nearest(lights.iter().map(|l| l.bulb.at), [at[0], at[1]]),
            });
        }
    }
    out
}

/// The lights nearest `p`, by their number. The first again where there are fewer.
pub(super) fn nearest(lights: impl Iterator<Item = P2>, p: P2) -> [usize; SHINES] {
    let mut best = [(f32::INFINITY, 0); SHINES];
    for (i, at) in lights.enumerate() {
        let far = (at[0] - p[0]).hypot(at[1] - p[1]);
        if let Some(k) = best.iter().position(|(b, _)| far < *b) {
            best[k..].rotate_right(1);
            best[k] = (far, i);
        }
    }
    best.map(|(_, i)| i)
}
