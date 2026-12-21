//! Tesla arcs ("Tesla architecture"): forked-looking lightning that jumps between the room's
//! corners, the ends of its ledges and lips, and the peaks of what stands off the wall, with
//! every lamp as a beacon the bolts reach for and, while the camera watches, the highest
//! point of anyone standing in the light (a raised hand). Each bolt is a midpoint-displaced
//! fractal five levels deep, burnt into a phosphor buffer that fades over a fifth of a second,
//! so the arcs flicker and leave an afterglow.
//!
//! The places it jumps between are joined once per scan into one connected web (each joined
//! to its nearest neighbours, and the groups that leaves joined at their closest), so a bolt
//! only ever runs between two places that are next to each other. A room the scan named
//! nothing in falls back on points along its edges, and a room without edges on a ring.

use super::light_kit::{allowed, fits, tinted, unit, Drive, Rng};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;

/// The most places the web joins.
const MOST_NODES: usize = 24;
/// Places closer than this, in pixels, are one place.
const SAME_PLACE: f32 = 4.0;
/// How many levels deep a bolt's midpoints are displaced.
pub const DEPTH: usize = 5;
/// The points along a bolt.
const POINTS: usize = (1 << DEPTH) + 1;
/// How far the first midpoint may stray, as a share of the bolt's length; each level after
/// strays half as far as the one before.
pub const ROUGH: f32 = 0.18;
/// How long the phosphor takes to fall to a third of itself, in seconds.
const TAU: f32 = 0.18;
/// Phosphor under this is gone.
const GONE: f32 = 1.0 / 255.0;
/// The most bolts struck in one frame.
const MOST_PER_FRAME: usize = 6;

/// Lightning between a scan's anchors. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct RoomArcs {
    width: u32,
    height: u32,
    nodes: Vec<[f32; 2]>,
    links: Vec<(usize, usize)>,
    phosphor: Vec<f32>,
    bolt: [[f32; 2]; POINTS],
    rng: Rng,
    /// Seconds until the next bolt.
    wait: f32,
    /// The lamps struck since they were last taken, a bit each.
    strikes: u32,
    /// Whose turn it is to be struck.
    turn: usize,
}

impl RoomArcs {
    /// The web of `fields`' anchors (see the module's notes), seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let nodes = places(fields);
        let links = web(&nodes);
        Self {
            width: w,
            height: h,
            nodes,
            links,
            phosphor: vec![0.0; w as usize * h as usize],
            bolt: [[0.0; 2]; POINTS],
            rng: Rng::new(seed),
            wait: 0.0,
            strikes: 0,
            turn: 0,
        }
    }

    /// The places the web joins, in pixels.
    #[must_use]
    pub fn nodes(&self) -> &[[f32; 2]] {
        &self.nodes
    }

    /// The web's links, as pairs of indices into [`RoomArcs::nodes`].
    #[must_use]
    pub fn links(&self) -> &[(usize, usize)] {
        &self.links
    }

    /// The brightest the phosphor is anywhere, 0 to 1.
    #[must_use]
    pub fn glow(&self) -> f32 {
        self.phosphor.iter().copied().fold(0.0, f32::max)
    }

    /// Which lamps bolts struck since this was last asked, cleared by asking: bit `n` is the
    /// lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// The highest point of anyone standing in the light: the first marked pixel from the top.
    fn hand(drive: &Drive<'_>, w: u32, h: u32) -> Option<[f32; 2]> {
        let people = drive.people_at(w, h)?;
        let i = people.data.iter().position(|v| *v > 0)?;
        let w = w as usize;
        Some([(i % w) as f32 + 0.5, (i / w) as f32 + 0.5])
    }

    /// The node nearest `p`.
    fn nearest(&self, p: [f32; 2]) -> Option<usize> {
        (0..self.nodes.len())
            .min_by(|a, b| dist(self.nodes[*a], p).total_cmp(&dist(self.nodes[*b], p)))
    }

    /// Strikes one bolt: along a link of the web, or from a lamp or a raised hand to the node
    /// nearest it. With any lamp in the picture, near half the bolts go to one: the lamps take
    /// turns, and one whose trigger was just pulled goes first ([`Lamps::whose_turn`]).
    fn strike(&mut self, lamps: &Lamps, hand: Option<[f32; 2]>) {
        let pick = self.rng.unit();
        let lamp = lamps.whose_turn(self.turn).filter(|_| pick < 0.45);
        let (a, b, struck) = match (lamp, hand) {
            (Some(l), _) => match self.nearest(l.pos) {
                Some(n) => (l.pos, self.nodes[n], Some(l.number)),
                None => return,
            },
            (_, Some(p)) if pick > 0.6 => match self.nearest(p) {
                Some(n) => (p, self.nodes[n], None),
                None => return,
            },
            _ => {
                if self.links.is_empty() {
                    return;
                }
                let (i, j) = self.links[self.rng.below(self.links.len())];
                if self.rng.unit() < 0.5 {
                    (self.nodes[i], self.nodes[j], None)
                } else {
                    (self.nodes[j], self.nodes[i], None)
                }
            }
        };
        let energy = 0.65 + 0.35 * self.rng.unit();
        self.displace(a, b);
        self.burn(energy);
        if let Some(number) = struck {
            self.strikes |= 1u32.checked_shl(u32::from(number)).unwrap_or(0);
            self.turn = self.turn.wrapping_add(1);
        }
    }

    /// Lays a bolt from `a` to `b` into `self.bolt`: midpoints displaced across the line,
    /// each level half as far as the last.
    fn displace(&mut self, a: [f32; 2], b: [f32; 2]) {
        let len = dist(a, b);
        let across = if len > 1e-6 {
            [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]
        } else {
            [0.0, 0.0]
        };
        self.bolt[0] = a;
        self.bolt[POINTS - 1] = b;
        let mut step = POINTS - 1;
        let mut reach = ROUGH * len;
        while step > 1 {
            let half = step / 2;
            let mut i = half;
            while i < POINTS {
                let (l, r) = (self.bolt[i - half], self.bolt[i + half]);
                let off = self.rng.signed() * reach;
                self.bolt[i] = [
                    (l[0] + r[0]) * 0.5 + across[0] * off,
                    (l[1] + r[1]) * 0.5 + across[1] * off,
                ];
                i += step;
            }
            step = half;
            reach *= 0.5;
        }
    }

    /// Burns the bolt into the phosphor at `energy`, a bright core with a dimmer fringe.
    fn burn(&mut self, energy: f32) {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        for seg in 0..POINTS - 1 {
            let (a, b) = (self.bolt[seg], self.bolt[seg + 1]);
            let steps = (dist(a, b) * 2.0).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                let (px, py) = (x.floor() as i64, y.floor() as i64);
                for (dx, dy, k) in [
                    (0, 0, 1.0),
                    (1, 0, 0.4),
                    (-1, 0, 0.4),
                    (0, 1, 0.4),
                    (0, -1, 0.4),
                ] {
                    let (qx, qy) = (px + dx, py + dy);
                    if qx >= 0 && qy >= 0 && qx < w && qy < h {
                        let i = (qy * w + qx) as usize;
                        let v = energy * k;
                        if v > self.phosphor[i] {
                            self.phosphor[i] = v;
                        }
                    }
                }
            }
        }
    }

    /// Moves one frame on: the phosphor fades, new bolts strike (more of them the stronger
    /// the effect, the louder the room and the harder a trigger is pulled; none at all at
    /// intensity 0 in a silent room), and the frame is drawn into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.phosphor.len() != w as usize * h as usize || w == 0 || h == 0 {
            return;
        }
        let dt = drive.step();
        let fade = (-dt / TAU).exp();
        for p in &mut self.phosphor {
            *p = if *p * fade < GONE { 0.0 } else { *p * fade };
        }
        let audio = unit(drive.audio);
        let rate = 7.0 * unit(drive.intensity) * (1.0 + 2.0 * audio) + 10.0 * unit(drive.trigger);
        if rate > 0.0 && dt > 0.0 {
            let lamps = drive.lamps.within(w, h);
            let hand = Self::hand(drive, w, h);
            self.wait -= dt;
            let mut struck = 0;
            while self.wait <= 0.0 && struck < MOST_PER_FRAME {
                self.strike(&lamps, hand);
                struck += 1;
                // Waits between bolts are random, as lightning's are: a mean of 1 / rate.
                let u = self.rng.unit().max(1e-3);
                self.wait += -u.ln() / rate;
            }
            self.wait = self.wait.max(0.0);
        } else {
            self.wait = self.wait.max(0.0);
        }
        let base = tinted([0.62, 0.78, 1.0], drive.rgb(), 0.6);
        let strength = drive.strength();
        let respect = drive.respect_clutter && fits(fields, w, h);
        for y in 0..h {
            for x in 0..w {
                let p = self.phosphor[(y * w + x) as usize];
                if p <= 0.0 {
                    continue;
                }
                let a = strength * p * allowed(fields, x, y, respect);
                light::blend(out, i64::from(x), i64::from(y), light::tint(base, a, p * p));
            }
        }
        light::finish(out);
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The places a bolt may jump between: the scan's anchors in the frame, or points on its
/// edges, or a ring round the middle.
fn places(fields: &RoomFields) -> Vec<[f32; 2]> {
    let (w, h) = (fields.width as f32, fields.height as f32);
    let inside = |p: &[f32; 2]| {
        p[0].is_finite() && p[1].is_finite() && (0.0..w).contains(&p[0]) && (0.0..h).contains(&p[1])
    };
    let mut out: Vec<[f32; 2]> = Vec::new();
    let add = |p: [f32; 2], out: &mut Vec<[f32; 2]>| {
        if out.len() < MOST_NODES && inside(&p) && out.iter().all(|q| dist(*q, p) >= SAME_PLACE) {
            out.push(p);
        }
    };
    for p in fields.anchors.points() {
        add(p, &mut out);
    }
    if out.len() < 2 && fits(fields, fields.width, fields.height) {
        // Points on the edges: in each cell of a coarse grid, the edge nearest its middle.
        let cell = (w.min(h) / 4.0).max(4.0);
        let (cols, rows) = ((w / cell).ceil() as u32, (h / cell).ceil() as u32);
        for r in 0..rows {
            for c in 0..cols {
                let mid = [(c as f32 + 0.5) * cell, (r as f32 + 0.5) * cell];
                if let Some((at, d)) = fields.nearest_edge(mid) {
                    if d <= cell * 0.75 {
                        add(at, &mut out);
                    }
                }
            }
        }
    }
    if out.len() < 2 {
        let r = w.min(h) * 0.3;
        for k in 0..6 {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            add([w / 2.0 + r * a.cos(), h / 2.0 + r * a.sin()], &mut out);
        }
    }
    out
}

/// One connected web over `nodes`: each joined to its two nearest, then the groups that
/// leaves joined at their two closest nodes until there is one.
fn web(nodes: &[[f32; 2]]) -> Vec<(usize, usize)> {
    let n = nodes.len();
    let mut links: Vec<(usize, usize)> = Vec::new();
    let join = |a: usize, b: usize, links: &mut Vec<(usize, usize)>| {
        let pair = (a.min(b), a.max(b));
        if a != b && !links.contains(&pair) {
            links.push(pair);
        }
    };
    for i in 0..n {
        let mut order: Vec<usize> = (0..n).filter(|j| *j != i).collect();
        order.sort_by(|a, b| dist(nodes[i], nodes[*a]).total_cmp(&dist(nodes[i], nodes[*b])));
        for j in order.into_iter().take(2) {
            join(i, j, &mut links);
        }
    }
    // Groups, by following links; join the closest pair across any two until one is left.
    let mut group: Vec<usize> = (0..n).collect();
    let find = |group: &mut Vec<usize>, mut i: usize| {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    };
    for &(a, b) in &links {
        let (ra, rb) = (find(&mut group, a), find(&mut group, b));
        group[ra] = rb;
    }
    loop {
        let mut best: Option<(f32, usize, usize)> = None;
        for a in 0..n {
            for b in a + 1..n {
                if find(&mut group, a) != find(&mut group, b) {
                    let d = dist(nodes[a], nodes[b]);
                    if best.is_none_or(|(bd, _, _)| d < bd) {
                        best = Some((d, a, b));
                    }
                }
            }
        }
        let Some((_, a, b)) = best else {
            break;
        };
        join(a, b, &mut links);
        let (ra, rb) = (find(&mut group, a), find(&mut group, b));
        group[ra] = rb;
    }
    links
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::Lamp;
    use super::*;
    use crate::image::Gray;
    use crate::room_fields::{Anchor, Field, Peak, RoomAnchors, VecField};

    fn fields(w: u32, h: u32, anchors: RoomAnchors) -> RoomFields {
        let far = (w + h) as f32;
        RoomFields {
            width: w,
            height: h,
            edge_dt: Field::filled(w, h, far),
            edge_grad: VecField::new(w, h),
            relief: Field::new(w, h),
            relief_grad: VecField::new(w, h),
            steps_proj: Field::new(w, h),
            unreached_mask: Field::new(w, h),
            unreached_edges: Field::new(w, h),
            unreached_dt: Field::filled(w, h, far),
            unreached_grad: VecField::new(w, h),
            clutter_keep: Field::filled(w, h, 1.0),
            albedo_luma: Field::filled(w, h, 0.5),
            darkness_pref: Field::filled(w, h, 0.5),
            blur_px: Field::new(w, h),
            anchors,
            reach: crate::reach::Reach::whole(w, h),
        }
    }

    fn corner(x: f32, y: f32) -> Anchor {
        Anchor {
            at: [x, y],
            normal: [0.0, -1.0],
            score: 1.0,
        }
    }

    /// Two far-apart clusters of corners and a peak: nearest-neighbour links alone would leave
    /// them apart.
    fn room() -> RoomFields {
        let anchors = RoomAnchors {
            corners: vec![
                corner(10.0, 10.0),
                corner(20.0, 12.0),
                corner(14.0, 22.0),
                corner(150.0, 70.0),
                corner(140.0, 78.0),
            ],
            peaks: vec![Peak {
                at: [146.0, 60.0],
                height: 0.5,
            }],
            ..RoomAnchors::default()
        };
        fields(160, 90, anchors)
    }

    /// Distance from `p` to the segment `a`-`b`.
    fn off_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
        let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
        let len2 = abx * abx + aby * aby;
        let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
        (p[0] - a[0] - abx * t).hypot(p[1] - a[1] - aby * t)
    }

    fn connected(n: usize, links: &[(usize, usize)]) -> bool {
        let mut seen = vec![false; n];
        let mut todo = vec![0];
        seen[0] = true;
        while let Some(i) = todo.pop() {
            for &(a, b) in links {
                let next = if a == i {
                    b
                } else if b == i {
                    a
                } else {
                    continue;
                };
                if !seen[next] {
                    seen[next] = true;
                    todo.push(next);
                }
            }
        }
        seen.iter().all(|s| *s)
    }

    #[test]
    fn the_web_joins_every_anchor_and_bolts_run_only_along_it() {
        let fields = room();
        let mut arcs = RoomArcs::new(&fields, 3);
        assert_eq!(arcs.nodes().len(), 6, "five corners and a peak");
        assert!(connected(arcs.nodes().len(), arcs.links()), "one web");
        for &(a, b) in arcs.links() {
            assert!(a < b && b < arcs.nodes().len());
        }
        let mut out = Rgba::default();
        let drive = Drive {
            intensity: 1.0,
            dt: 1.0 / 30.0,
            ..Drive::default()
        };
        let mut lit_frames = 0;
        for _ in 0..60 {
            arcs.render(&mut out, &fields, &drive);
            let mut any = false;
            for y in 0..out.height {
                for x in 0..out.width {
                    if out.get(x, y)[3] == 0 {
                        continue;
                    }
                    any = true;
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    // A bolt strays at most ROUGH * (1 + 1/2 + ...) < 2 ROUGH of its length
                    // from its link, and its fringe is a pixel wide.
                    let near = arcs.links().iter().any(|&(a, b)| {
                        let (na, nb) = (arcs.nodes()[a], arcs.nodes()[b]);
                        off_segment(p, na, nb) <= 2.0 * ROUGH * dist(na, nb) + 2.5
                    });
                    assert!(near, "({x}, {y}) is off every link");
                }
            }
            if any {
                lit_frames += 1;
            }
            assert!(arcs.glow() <= 1.0);
        }
        assert!(lit_frames > 40, "it keeps striking ({lit_frames} of 60)");
        // True black where no bolt can reach: far below the left cluster.
        assert_eq!(out.get(12, 85), [0, 0, 0, 0]);
    }

    #[test]
    fn the_afterglow_fades_away_and_never_brightens_on_its_own() {
        let fields = room();
        let mut arcs = RoomArcs::new(&fields, 9);
        let mut out = Rgba::default();
        // Seventeen bolts a second: the last is never long gone.
        let busy = Drive {
            intensity: 1.0,
            trigger: 1.0,
            dt: 1.0 / 30.0,
            ..Drive::default()
        };
        for _ in 0..20 {
            arcs.render(&mut out, &fields, &busy);
        }
        assert!(arcs.glow() > 0.0);
        // At intensity 0 in a silent room nothing more strikes: the phosphor only fades.
        let calm = Drive {
            intensity: 0.0,
            trigger: 0.0,
            ..busy
        };
        let mut last = arcs.glow();
        for _ in 0..60 {
            arcs.render(&mut out, &fields, &calm);
            let now = arcs.glow();
            assert!(now <= last, "{now} > {last}");
            last = now;
        }
        assert_eq!(last, 0.0, "gone after two seconds");
        assert!(out.data.chunks_exact(4).all(|p| p == [0, 0, 0, 0]));
    }

    #[test]
    fn every_lamp_is_struck_in_its_turn() {
        let fields = room();
        let mut arcs = RoomArcs::new(&fields, 5);
        let mut out = Rgba::default();
        let at = |number: u8, x: f32| Lamp {
            number,
            pos: [x, 45.0],
            ..Lamp::default()
        };
        let mut drive = Drive {
            intensity: 1.0,
            dt: 1.0 / 30.0,
            // Lamp 2 stands on another wall: out of this picture, never struck.
            lamps: [at(0, 20.0), at(2, 900.0), at(5, 140.0)]
                .into_iter()
                .collect(),
            ..Drive::default()
        };
        for _ in 0..240 {
            arcs.render(&mut out, &fields, &drive);
        }
        assert_eq!(arcs.take_strikes(), 0b10_0001);
        assert_eq!(arcs.take_strikes(), 0, "taken");
        // While one's trigger is pulled, the bolts go to it.
        let pulled = Lamp {
            trigger: 1.0,
            ..at(5, 140.0)
        };
        drive.lamps = [at(0, 20.0), pulled].into_iter().collect();
        for _ in 0..240 {
            arcs.render(&mut out, &fields, &drive);
        }
        assert_eq!(arcs.take_strikes(), 0b10_0000);
    }

    #[test]
    fn the_controller_draws_bolts_and_a_hand_joins_in() {
        let fields = room();
        let mut arcs = RoomArcs::new(&fields, 5);
        let mut out = Rgba::default();
        let drive = Drive {
            intensity: 1.0,
            dt: 1.0 / 30.0,
            lamps: Lamps::one([80.0, 45.0], [0.0; 3]),
            ..Drive::default()
        };
        for _ in 0..90 {
            arcs.render(&mut out, &fields, &drive);
        }
        assert!(arcs.take_strikes() == 1, "bolts reached for the controller");
        assert_eq!(arcs.take_strikes(), 0, "taken");
        // A raised hand at the top of a shadow in the middle of the frame.
        let mut people = Gray::new(160, 90);
        for y in 40..90 {
            for x in 70..90 {
                people.set(x, y, 255);
            }
        }
        let hand = Drive {
            people: Some(&people),
            lamps: Lamps::default(),
            ..drive
        };
        assert_eq!(RoomArcs::hand(&hand, 160, 90), Some([70.5, 40.5]));
        let mut reached = false;
        for _ in 0..90 {
            arcs.render(&mut out, &fields, &hand);
            reached |= (68..73).any(|x| (38..43).any(|y| out.get(x, y)[3] > 0));
        }
        assert!(reached, "a bolt struck the hand");
        // A trigger alone strikes, even at intensity 0.
        let pulled = Drive {
            intensity: 0.0,
            trigger: 1.0,
            people: None,
            ..drive
        };
        let mut quiet = RoomArcs::new(&fields, 5);
        for _ in 0..10 {
            quiet.render(&mut out, &fields, &pulled);
        }
        assert!(quiet.glow() > 0.0);
    }

    #[test]
    fn a_room_with_nothing_named_falls_back_on_its_edges_then_a_ring() {
        let mut bare = fields(120, 60, RoomAnchors::default());
        let ring = RoomArcs::new(&bare, 1);
        assert_eq!(ring.nodes().len(), 6);
        assert!(connected(6, ring.links()));
        // An edge along row 30: points on it.
        bare.edge_dt = Field::from_fn(120, 60, |_, y| (y as f32 + 0.5 - 30.5).abs());
        bare.edge_grad = VecField {
            width: 120,
            height: 60,
            data: (0..60)
                .flat_map(|y| {
                    let g = match y.cmp(&30) {
                        std::cmp::Ordering::Less => [0.0, -1.0],
                        std::cmp::Ordering::Greater => [0.0, 1.0],
                        std::cmp::Ordering::Equal => [0.0, 0.0],
                    };
                    std::iter::repeat_n(g, 120)
                })
                .collect(),
        };
        let edged = RoomArcs::new(&bare, 1);
        assert!(edged.nodes().len() >= 2);
        for p in edged.nodes() {
            assert!((p[1] - 30.5).abs() < 1.0, "{p:?} is on the edge");
        }
        assert!(connected(edged.nodes().len(), edged.links()));
        // An empty frame draws nothing and never panics.
        let mut none = RoomArcs::new(&RoomFields::default(), 1);
        let mut out = Rgba::default();
        none.render(&mut out, &RoomFields::default(), &Drive::default());
        assert!(out.data.is_empty());
        assert_eq!(none.glow(), 0.0);
    }
}
