//! Where everything hangs in this room and in no other: which real edges make a picture frame
//! or a door, where the wall is bare enough for a tree, and the lines the lights follow.

use super::canvas::hash;
use super::thicket::{width_at, CHANNELS};
use crate::room_fields::{Rail, RoomFields};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The most lights on the strings, so that a very full room costs no more than another.
pub(super) const MOST_BULBS: usize = 440;
/// The most ledges, frames and doors that are dressed, and uprights that stand alone.
const MOST_LEDGES: usize = 7;
const MOST_FRAMES: usize = 4;
const MOST_UPRIGHTS: usize = 3;
/// The most icicles in the room.
const MOST_ICE: usize = 150;
/// How much of a tree's place may be taken by edges and things to keep dark.
const NOT_BARE: f32 = 0.06;

/// A place in the frame, in its pixels.
pub(super) type P2 = [f32; 2];

/// Something with four sides, or a door, which has none at the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub(super) x0: f32,
    pub(super) y0: f32,
    pub(super) x1: f32,
    pub(super) y1: f32,
    pub(super) door: bool,
}

impl Frame {
    /// Whether `p` is inside it, `by` pixels in from its sides.
    pub(super) fn holds(&self, p: P2, by: f32) -> bool {
        p[0] > self.x0 + by && p[0] < self.x1 - by && p[1] > self.y0 + by && p[1] < self.y1 - by
    }

    fn meets(&self, o: &Self) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }

    /// Whether the level rail `r` is one of its own sides.
    fn owns(&self, r: &Rail, u: f32) -> bool {
        let y = f32::midpoint(r.a[1], r.b[1]);
        let on = (y - self.y0).abs() < 9.0 * u || (y - self.y1).abs() < 9.0 * u;
        on && r.a[0] < self.x1 && r.b[0] > self.x0
    }
}

/// Where the tree stands: its tip, how tall it is and how wide each way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub(super) x: f32,
    pub(super) top: f32,
    pub(super) tall: f32,
    pub(super) half: f32,
}

/// One light on a string.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bulb {
    pub(super) at: P2,
    pub(super) channel: usize,
    pub(super) size: f32,
    /// How far the light travels to it from the star, along the string.
    pub(super) far: f32,
    /// How bright its string is beside the others.
    pub(super) share: f32,
    /// On a real edge, in front of the snow; else it hangs behind the tree.
    pub(super) edge: bool,
}

/// A line of wire.
#[derive(Debug, Clone)]
pub(super) struct Wire {
    pub(super) line: Vec<P2>,
    pub(super) share: f32,
}

/// An icicle: where it hangs, how long and wide it is, and its own number from 0 to 1.
#[derive(Debug, Clone, Copy)]
pub(super) struct Icicle {
    pub(super) at: P2,
    pub(super) long: f32,
    pub(super) wide: f32,
    pub(super) own: f32,
}

/// A line of needles: a garland, or a wreath.
#[derive(Debug, Clone)]
pub(super) struct Green {
    pub(super) line: Vec<P2>,
    pub(super) thick: f32,
    pub(super) gap: f32,
}

/// Everything that hangs in the room.
#[derive(Debug, Clone, Default)]
pub(super) struct Plan {
    pub(super) frames: Vec<Frame>,
    pub(super) spot: Option<Spot>,
    pub(super) bulbs: Vec<Bulb>,
    pub(super) wires: Vec<Wire>,
    pub(super) greens: Vec<Green>,
    pub(super) ice: Vec<Icicle>,
    /// The bow of each wreath: its knot, and the wreath's radius.
    pub(super) bows: Vec<(P2, f32)>,
    /// What snow lies on, from left to right, where the light of the star is not in the way.
    pub(super) ledges: Vec<[P2; 2]>,
    /// Where the light starts from: the star, or the middle of the ceiling.
    pub(super) heart: P2,
}

/// How a string is hung.
#[derive(Debug, Clone, Copy)]
struct Hung {
    share: f32,
    size: f32,
    gap: f32,
    edge: bool,
}

/// Along a real edge, and through the air between two pins.
const EDGE: Hung = Hung {
    share: 1.0,
    size: 1.0,
    gap: 11.0,
    edge: true,
};
const AIR: Hung = Hung {
    edge: false,
    ..EDGE
};

/// How long `line` is.
pub(super) fn length(line: &[P2]) -> f32 {
    line.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// The place `far` along `line`, and the way it runs there.
pub(super) fn along(line: &[P2], far: f32) -> (P2, P2) {
    let mut left = far;
    for (i, w) in line.windows(2).enumerate() {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let long = d[0].hypot(d[1]);
        if (left <= long || i + 2 == line.len()) && long > 0.0 {
            let t = (left / long).clamp(0.0, 1.0);
            let at = [w[0][0] + d[0] * t, w[0][1] + d[1] * t];
            return (at, [d[0] / long, d[1] / long]);
        }
        left -= long;
    }
    (line.first().copied().unwrap_or_default(), [1.0, 0.0])
}

/// How far the light travels from `heart` to the near end of `line`, and whether that end is
/// its last point.
pub(super) fn route(line: &[P2], heart: P2) -> (f32, bool) {
    let far = |p: Option<&P2>| p.map_or(0.0, |p| (p[0] - heart[0]).hypot(p[1] - heart[1]));
    let (a, b) = (far(line.first()), far(line.last()));
    (a.min(b), b < a)
}

/// The rails with a lip beside a ledge left out: one shelf is dressed once.
fn rails(fields: &RoomFields, u: f32) -> Vec<Rail> {
    let mut out: Vec<Rail> = Vec::new();
    let sound = |r: &&Rail| r.a.iter().chain(&r.b).all(|v| v.is_finite());
    for r in fields.anchors.rails().filter(sound) {
        let twin = |o: &Rail| {
            let (i, j) = if r.is_level() { (0, 1) } else { (1, 0) };
            let near = ((o.a[j] + o.b[j]) - (r.a[j] + r.b[j])).abs() < 24.0 * u;
            let shared = o.b[i].min(r.b[i]) - o.a[i].max(r.a[i]);
            o.is_level() == r.is_level() && near && shared > 0.5 * (r.b[i] - r.a[i]).abs()
        };
        if !out.iter().any(twin) {
            out.push(*r);
        }
    }
    out
}

/// The picture frames and doors that `rails` close.
fn frames(rails: &[Rail], w: f32, h: f32, u: f32) -> Vec<Frame> {
    let mut out: Vec<Frame> = Vec::new();
    for l in rails.iter().filter(|r| !r.is_level()) {
        for r in rails.iter().filter(|r| !r.is_level()) {
            let wide = r.a[0] - l.a[0];
            if wide < 18.0 * u || wide > 0.45 * w || (l.a[1] - r.a[1]).abs() > 12.0 * u {
                continue;
            }
            let (top, low) = (f32::midpoint(l.a[1], r.a[1]), f32::midpoint(l.b[1], r.b[1]));
            let joined = |y: f32| {
                rails.iter().filter(|v| v.is_level()).any(|v| {
                    let on = (f32::midpoint(v.a[1], v.b[1]) - y).abs() < 9.0 * u;
                    let over = v.b[0].min(r.a[0]) - v.a[0].max(l.a[0]) > 0.6 * wide;
                    on && over && v.b[0] - v.a[0] < wide + 30.0 * u
                })
            };
            let door = !joined(low) && low - top > 1.2 * wide && low - top > 0.35 * h;
            if !joined(top) || !(joined(low) || door) {
                continue;
            }
            let frame = Frame {
                x0: f32::midpoint(l.a[0], l.b[0]),
                y0: top,
                x1: f32::midpoint(r.a[0], r.b[0]),
                y1: low,
                door,
            };
            if out.len() < MOST_FRAMES && !out.iter().any(|f| f.meets(&frame)) {
                out.push(frame);
            }
        }
    }
    out
}

/// How much is in the way in any box of the frame: a running sum over its pixels.
struct Taken {
    w: usize,
    h: usize,
    sum: Vec<u32>,
}

impl Taken {
    fn new(fields: &RoomFields, respect_clutter: bool) -> Self {
        let (w, h) = (fields.width as usize, fields.height as usize);
        let n = w * h;
        let whole = |d: &[f32]| d.len() == n;
        let edges = whole(&fields.edge_dt.data);
        let keep = respect_clutter && whole(&fields.clutter_keep.data);
        let blind = whole(&fields.unreached_mask.data);
        let mut sum = vec![0u32; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                let i = y * w + x;
                if edges && fields.edge_dt.data[i] < 0.5 {
                    row += 3;
                }
                if (keep && fields.clutter_keep.data[i] < 0.5)
                    || (blind && fields.unreached_mask.data[i] > 0.5)
                {
                    row += 4;
                }
                sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
            }
        }
        Self { w, h, sum }
    }

    fn within(&self, lo: P2, hi: P2) -> f32 {
        let x = |v: f32| v.round().clamp(0.0, self.w as f32) as usize;
        let y = |v: f32| v.round().clamp(0.0, self.h as f32) as usize;
        let at = |x: usize, y: usize| self.sum[y * (self.w + 1) + x] as f32;
        let (x0, y0, x1, y1) = (x(lo[0]), y(lo[1]), x(hi[0]), y(hi[1]));
        at(x1, y1) - at(x0, y1) - at(x1, y0) + at(x0, y0)
    }

    /// How much is in the way of a tree at `spot`, 0 to 1; `None` when it does not fit.
    fn in_the_way(&self, spot: &Spot, u: f32) -> Option<f32> {
        let (mut bad, mut all) = (0.0, 0.0);
        for k in 0..5u8 {
            let k = f32::from(k);
            // The star needs room above the tip.
            let from = spot.top + spot.tall * k / 5.0 - if k < 0.5 { 18.0 * u } else { 0.0 };
            let to = spot.top + spot.tall * (k + 1.0) / 5.0 - if k > 3.5 { 3.0 * u } else { 0.0 };
            let wide = width_at(spot.half, (k + 0.8) / 5.0) * 1.03 + 3.0 * u;
            let here = self.within([spot.x - wide, from], [spot.x + wide, to]);
            let area = 2.0 * wide * (to - from);
            if here / area > NOT_BARE {
                return None;
            }
            bad += here;
            all += area;
        }
        Some(bad / all)
    }
}

/// The barest part of the wall that has room for a tree: the tallest one that covers next to
/// nothing, on the floor of the picture or on a real ledge. `None` in a room that is too full.
fn barest(taken: &Taken, rails: &[Rail], u: f32) -> Option<Spot> {
    let (w, h) = (taken.w as f32, taken.h as f32);
    let ledges = rails.iter().filter(|r| r.is_level());
    // The picture fades out at its border: the tree keeps clear of it.
    let floor = (h * 0.965, 0.03 * w, 0.97 * w, 1.05);
    let stands = ledges.map(|r| (f32::midpoint(r.a[1], r.b[1]) - u, r.a[0], r.b[0], 0.6));
    let mut best: Option<(f32, Spot)> = None;
    for (base, left, right, room) in std::iter::once(floor).chain(stands) {
        for step in 0..15u8 {
            let share = 0.86 - 0.04 * f32::from(step);
            let tall = share * h;
            let (half, top) = (0.30 * tall, base - tall);
            let mut x = left + half * room;
            while top >= 20.0 * u && x <= right - half * room {
                let spot = Spot { x, top, tall, half };
                if let Some(bad) = taken.in_the_way(&spot, u) {
                    let score = share * (1.0 - 6.0 * bad) - 0.14 * (x / w - 0.5).abs();
                    if best.as_ref().is_none_or(|(s, _)| score > *s) {
                        best = Some((score, spot));
                    }
                }
                x += 8.0 * u;
            }
        }
    }
    best.map(|(_, s)| s)
}

/// A line that hangs from `a` to `b`, `sag` deep.
fn swag(a: P2, b: P2, sag: f32) -> Vec<P2> {
    let point = |i: u8| {
        let t = f32::from(i) / 24.0;
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t + 4.0 * sag * t * (1.0 - t),
        ]
    };
    (0..=24).map(point).collect()
}

impl Plan {
    /// Dresses the room in `fields`, with a tree if one is asked for and there is a place.
    pub(super) fn new(fields: &RoomFields, tree: bool, respect_clutter: bool) -> Self {
        let (w, h) = (fields.width as f32, fields.height as f32);
        let u = (h / 360.0).max(0.1);
        let rails = rails(fields, u);
        let taken = Taken::new(fields, respect_clutter);
        let spot = tree.then(|| barest(&taken, &rails, u)).flatten();
        let mut out = Self {
            frames: frames(&rails, w, h, u),
            spot,
            heart: spot.map_or([w / 2.0, 0.0], |s| [s.x, s.top - 4.0 * u]),
            ..Self::default()
        };
        out.dress_ledges(&rails, u);
        out.dress_frames(u);
        out.dress_uprights(&rails, u);
        out.hang_from_the_ceiling(w, h, u);
        out
    }

    /// Puts lights along `line`.
    fn string(&mut self, line: Vec<P2>, how: Hung, u: f32) {
        let long = length(&line);
        let n = (long / (how.gap * u)).round().max(2.0) as usize;
        let id = self.wires.len();
        let (near, back) = route(&line, self.heart);
        for k in 0..n {
            if self.bulbs.len() >= MOST_BULBS {
                break;
            }
            let far = (k as f32 + 0.5) / n as f32 * long;
            let (at, _) = along(&line, far);
            // One in the air hangs a little under its wire.
            let under = if how.edge { 0.0 } else { 1.8 * u };
            self.bulbs.push(Bulb {
                at: [at[0], at[1] + under],
                channel: (k * 5 + id * 2) % CHANNELS,
                size: how.size * (0.85 + 0.3 * hash(k as u32, id as u32)),
                far: near + if back { long - far } else { far },
                share: how.share,
                edge: how.edge,
            });
        }
        self.wires.push(Wire {
            line,
            share: how.share,
        });
    }

    /// Hangs lights from `a` to `b`, less deep where a picture is in the way, and not at all
    /// where they would still cross it.
    fn hang(&mut self, a: P2, b: P2, sag: f32, how: Hung, u: f32) {
        for k in [1.0, 0.6, 0.3, 0.12] {
            let line = swag(a, b, sag * k);
            let crosses = |p: &P2| self.frames.iter().any(|f| f.holds(*p, -1.5 * u));
            if !line.iter().any(crosses) {
                self.string(line, how, u);
                return;
            }
        }
    }

    /// Garlands on the longest ledges, lights on the others, icicles under them all.
    fn dress_ledges(&mut self, rails: &[Rail], u: f32) {
        let free = |r: &&Rail| {
            r.is_level() && r.b[0] - r.a[0] > 34.0 * u && !self.frames.iter().any(|f| f.owns(r, u))
        };
        let mut level: Vec<Rail> = rails.iter().filter(free).copied().collect();
        level.sort_by(|p, q| q.length().total_cmp(&p.length()));
        let longest = level.first().map_or(0.0, Rail::length);
        for (i, r) in level.iter().take(MOST_LEDGES).enumerate() {
            let long = r.b[0] - r.a[0];
            self.ledges.push([r.a, r.b]);
            let decked = i < 2 && long > 90.0 * u && long > 0.75 * longest;
            if decked {
                self.greens.push(Green {
                    line: scallops(r, u),
                    thick: 9.5 * u,
                    gap: 8.0 * u,
                });
            } else {
                let line = vec![
                    [r.a[0] + 2.0 * u, r.a[1] + 1.8 * u],
                    [r.b[0] - 2.0 * u, r.b[1] + 1.8 * u],
                ];
                self.string(line, EDGE, u);
            }
            self.icicles(r, i as u32, decked, u);
        }
    }

    fn icicles(&mut self, r: &Rail, i: u32, decked: bool, u: f32) {
        let long = r.b[0] - r.a[0];
        let n = bows(long, u);
        let (mut x, mut k) = (5.0 * u, 0u32);
        while x < long - 4.0 * u && self.ice.len() < MOST_ICE {
            let t = x / long;
            let f = (t * n).fract();
            let under = if decked {
                13.0 + 36.0 * f * (1.0 - f)
            } else {
                5.0
            };
            let own = hash(k, 41 + i);
            self.ice.push(Icicle {
                at: [r.a[0] + x, r.at(t)[1] + under * u],
                long: (6.0 + 26.0 * own.powf(2.2)) * u,
                wide: (1.1 + 0.9 * own) * u,
                own: hash(k, 77 + i),
            });
            x += (4.0 + 7.0 * hash(k, 51 + i)) * u;
            k += 1;
        }
    }

    /// Lights round every picture frame and door, and a wreath on a door the tree leaves free.
    fn dress_frames(&mut self, u: f32) {
        for f in self.frames.clone() {
            let o = 3.6 * u;
            let (l, t, r, b) = (f.x0 - o, f.y0 - o, f.x1 + o, f.y1 + o);
            self.ledges.push([[l, t], [r, t]]);
            let how = Hung {
                share: 0.78,
                size: 0.9,
                ..EDGE
            };
            if !f.door {
                self.string(vec![[l, t], [r, t], [r, b], [l, b], [l, t]], how, u);
                continue;
            }
            self.string(vec![[l, f.y1], [l, t], [r, t], [r, f.y1]], how, u);
            if self.spot.is_some_and(|s| s.x > f.x0 && s.x < f.x1) {
                continue;
            }
            let size = ((f.x1 - f.x0) * 0.30).min(30.0 * u);
            let (cx, cy) = (f32::midpoint(f.x0, f.x1), f.y0 + size * 1.9);
            let round = |i: u8| {
                let a = -FRAC_PI_2 + TAU * f32::from(i) / 48.0;
                [cx + size * a.cos(), cy + size * a.sin()]
            };
            self.bows.push(([cx, cy + size], size));
            self.greens.push(Green {
                line: (0..=48).map(round).collect(),
                thick: size * 0.36,
                gap: size * 0.44,
            });
        }
    }

    /// Lights down the uprights that belong to no frame.
    fn dress_uprights(&mut self, rails: &[Rail], u: f32) {
        let free = |r: &&Rail| {
            let beside =
                |f: &Frame| (f.x0 - r.a[0]).abs() < 9.0 * u || (f.x1 - r.a[0]).abs() < 9.0 * u;
            !r.is_level() && r.b[1] - r.a[1] > 50.0 * u && !self.frames.iter().any(beside)
        };
        let alone: Vec<Rail> = rails
            .iter()
            .filter(free)
            .take(MOST_UPRIGHTS)
            .copied()
            .collect();
        for r in alone {
            let line = vec![[r.a[0] - 2.5 * u, r.a[1]], [r.b[0] - 2.5 * u, r.b[1]]];
            self.string(line, EDGE, u);
        }
    }

    /// Two rows across the top: a small far one, and a near one pinned to the corners of real
    /// things and over the star.
    fn hang_from_the_ceiling(&mut self, w: f32, h: f32, u: f32) {
        let far = Hung {
            share: 0.34,
            size: 0.62,
            gap: 9.0,
            edge: false,
        };
        for k in 0..4u8 {
            let at = |by: f32| [w * (f32::from(k) + by) / 3.3, 2.0 * u];
            let sag = (34.0 + 12.0 * hash(u32::from(k), 71)) * u;
            self.hang(at(-0.35), at(0.65), sag, far, u);
        }
        let mut real = vec![[-4.0 * u, 10.0 * u], [w + 4.0 * u, 10.0 * u]];
        for f in &self.frames {
            real.push([f.x0 - 4.0 * u, f.y0 - 5.0 * u]);
            real.push([f.x1 + 4.0 * u, f.y0 - 5.0 * u]);
        }
        if self.spot.is_some() {
            real.push([self.heart[0], (self.heart[1] - 20.0 * u).max(3.0 * u)]);
        }
        real.retain(|p| p[1] < 0.5 * h);
        real.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut pins: Vec<P2> = Vec::new();
        for p in real {
            if let Some(last) = pins.last().copied() {
                let gap = p[0] - last[0];
                let n = if gap > 0.30 * w {
                    (gap / (0.27 * w)).ceil() as u32
                } else {
                    1
                };
                for k in 1..n {
                    let x = last[0] + gap * k as f32 / n as f32;
                    pins.push([x, (4.0 + 5.0 * hash(k, 9)) * u]);
                }
            }
            if pins.last().is_none_or(|l| p[0] - l[0] > 14.0 * u) {
                pins.push(p);
            }
        }
        for pair in pins.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            // Along the top of a frame its own lights run already.
            let over = |f: &Frame| a[0] >= f.x0 - 6.0 * u && b[0] <= f.x1 + 6.0 * u;
            if !self.frames.iter().any(over) {
                self.hang(a, b, (b[0] - a[0]) * 0.13, AIR, u);
            }
        }
    }
}

/// How many bows a garland on a ledge `long` pixels long hangs in.
fn bows(long: f32, u: f32) -> f32 {
    (long / (62.0 * u)).round().max(2.0)
}

/// The line of a garland on `r`: pinned along the ledge, hanging between.
fn scallops(r: &Rail, u: f32) -> Vec<P2> {
    let n = bows(r.b[0] - r.a[0], u) as usize;
    let steps = n * 12;
    let point = |i: usize| {
        let q = i as f32 / steps as f32;
        let t = (i % 12) as f32 / 12.0;
        let at = r.at(q);
        [at[0], at[1] + (2.5 + 36.0 * t * (1.0 - t)) * u]
    };
    (0..=steps).map(point).collect()
}
