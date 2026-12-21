//! Kintsugi ("Architectural kintsugi"): the room's seams (every edge the scan found, and every
//! depth step it measured) are veins of gold, and waves of molten metal run along them from
//! a point (each lamp in turn, once located, else one anchor after another), white-hot at the
//! crest and cooling through gold and orange behind it, as gold glows when it is poured.
//!
//! A wave runs along the seams, not through the air: the time it reaches a seam pixel is the
//! length of the shortest way there along the seams, from wherever the wave can first leap
//! onto them (leaping through the air costs [`AIR`] times as much a pixel). That is worked
//! out once per wave (a Dijkstra over the seam pixels only), so a frame only reads it.

use super::light_kit::{allowed, blackbody, fits, tinted, unit, Drive, Rng};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How much a pixel of air costs a wave to cross, against 1 for a pixel of seam.
pub const AIR: f32 = 3.0;
/// Pixels within this of an edge the scan found are seam.
const SEAM_REACH: f32 = 1.5;
/// How hot a seam glows with no wave on it, 0 to 1.
const RESTING: f32 = 0.22;
/// No seam pixel: in the frame's index.
const NONE: u32 = u32::MAX;

/// Gold seams and the waves along them. Made once per scan; a frame allocates nothing (the
/// first wave sizes the queue every later one reuses).
#[derive(Debug, Clone)]
pub struct Kintsugi {
    width: u32,
    height: u32,
    /// The seam pixels, as indices into the frame.
    seams: Vec<u32>,
    /// How much of each seam pixel is seam, 0 to 1.
    weight: Vec<f32>,
    /// The frame's pixels' places in `seams`, or [`NONE`].
    index: Vec<u32>,
    /// When the current wave reaches each seam pixel, in pixels of seam.
    arrival: Vec<f32>,
    /// The latest arrival of the current wave.
    last_arrival: f32,
    queue: BinaryHeap<Reverse<(u32, u32)>>,
    /// The current wave's origin and how long it has run, in seconds.
    wave: Option<([f32; 2], f32)>,
    /// Which lamp, or with none which anchor, the next wave starts from.
    next_anchor: usize,
    rng: Rng,
    /// The trigger was down last frame.
    trigger_down: bool,
}

impl Kintsugi {
    /// The seams of `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let mut seams = Vec::new();
        let mut weight = Vec::new();
        let mut index = vec![NONE; n];
        if fits(fields, w, h) {
            for (i, slot) in index.iter_mut().enumerate() {
                let edge = 1.0 - fields.edge_dt.data[i] / SEAM_REACH;
                let step = fields.steps_proj.data[i];
                let k = unit(edge.max(step));
                if k > 0.0 {
                    *slot = seams.len() as u32;
                    seams.push(i as u32);
                    weight.push(k);
                }
            }
        }
        let count = seams.len();
        Self {
            width: w,
            height: h,
            seams,
            weight,
            index,
            arrival: vec![f32::MAX; count],
            last_arrival: 0.0,
            queue: BinaryHeap::new(),
            wave: None,
            next_anchor: 0,
            rng: Rng::new(seed),
            trigger_down: false,
        }
    }

    /// How many seam pixels there are.
    #[must_use]
    pub fn seam_count(&self) -> usize {
        self.seams.len()
    }

    /// When the current wave reaches pixel `(x, y)`, in pixels of seam; `None` off the seams
    /// or with no wave yet.
    #[must_use]
    pub fn arrival_at(&self, x: u32, y: u32) -> Option<f32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let s = *self.index.get((y * self.width + x) as usize)?;
        (s != NONE && self.wave.is_some()).then(|| self.arrival[s as usize])
    }

    /// How fast a wave runs, in pixels of seam a second: three fifths of the frame's shorter
    /// side.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.width.min(self.height).max(1) as f32 * 0.6
    }

    /// How far the current wave's crest has run, in pixels of seam (0 with no wave).
    #[must_use]
    pub fn crest(&self) -> f32 {
        self.wave.map_or(0.0, |(_, t)| t * self.speed())
    }

    /// Starts a wave from `origin` (in pixels): works out when it reaches every seam pixel.
    pub fn start_wave(&mut self, origin: [f32; 2]) {
        let w = self.width as usize;
        self.queue.clear();
        for (s, &i) in self.seams.iter().enumerate() {
            let (x, y) = ((i as usize % w) as f32 + 0.5, (i as usize / w) as f32 + 0.5);
            let leap = AIR * (x - origin[0]).hypot(y - origin[1]);
            self.arrival[s] = leap;
            self.queue.push(Reverse((leap.to_bits(), s as u32)));
        }
        let (wi, hi) = (i64::from(self.width), i64::from(self.height));
        while let Some(Reverse((bits, s))) = self.queue.pop() {
            let d = f32::from_bits(bits);
            if d > self.arrival[s as usize] {
                continue;
            }
            let i = self.seams[s as usize] as usize;
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for (dx, dy, cost) in [
                (1, 0, 1.0),
                (-1, 0, 1.0),
                (0, 1, 1.0),
                (0, -1, 1.0),
                (1, 1, std::f32::consts::SQRT_2),
                (1, -1, std::f32::consts::SQRT_2),
                (-1, 1, std::f32::consts::SQRT_2),
                (-1, -1, std::f32::consts::SQRT_2),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= wi || ny >= hi {
                    continue;
                }
                let t = self.index[(ny * wi + nx) as usize];
                if t == NONE {
                    continue;
                }
                let nd = d + cost;
                if nd < self.arrival[t as usize] {
                    self.arrival[t as usize] = nd;
                    self.queue.push(Reverse((nd.to_bits(), t)));
                }
            }
        }
        self.last_arrival = self.arrival.iter().copied().fold(0.0, f32::max);
        self.wave = Some((origin, 0.0));
    }

    /// Where the next wave starts: the lamps in the frame in turn (one whose trigger was just
    /// pulled first), else the next of the scan's anchors, else a seam pixel picked at random.
    fn next_origin(&mut self, fields: &RoomFields, drive: &Drive<'_>) -> Option<[f32; 2]> {
        let lamps = drive.lamps.within(self.width, self.height);
        if let Some(lamp) = lamps.whose_turn(self.next_anchor) {
            self.next_anchor = self.next_anchor.wrapping_add(1);
            return Some(lamp.pos);
        }
        let count = fields.anchors.points().count();
        if count > 0 {
            let k = self.next_anchor % count;
            self.next_anchor = self.next_anchor.wrapping_add(1);
            return fields.anchors.points().nth(k);
        }
        if self.seams.is_empty() {
            return None;
        }
        let i = self.seams[self.rng.below(self.seams.len())] as usize;
        let w = self.width as usize;
        Some([(i % w) as f32 + 0.5, (i / w) as f32 + 0.5])
    }

    /// Moves one frame on and draws it into `out`. A new wave starts when the last one has
    /// cooled, on a strong beat, or when a trigger is pulled.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.seams.is_empty() {
            light::finish(out);
            return;
        }
        let short = w.min(h) as f32;
        let cool = short * 0.5;
        let audio = unit(drive.audio);
        let pulled = drive.trigger > 0.9;
        let fresh_pull = pulled && !self.trigger_down;
        self.trigger_down = pulled;
        let done = self.wave.is_none_or(|(_, t)| {
            t * self.speed() > self.last_arrival + cool * 2.0
                || (drive.hit() > 0.7 && t > 2.0)
                || fresh_pull
        });
        if done {
            if let Some(origin) = self.next_origin(fields, drive) {
                self.start_wave(origin);
            }
        } else if let Some((_, t)) = &mut self.wave {
            *t += drive.step();
        }
        let crest = self.crest();
        let width = (short * 0.04).max(2.0);
        let strength = drive.strength();
        let rgb = drive.rgb();
        let people = drive.people_at(w, h);
        for (s, &i) in self.seams.iter().enumerate() {
            let behind = crest - self.arrival[s];
            let peak = (-(behind / width) * (behind / width)).exp();
            let afterglow = if behind > 0.0 {
                0.7 * (-behind / cool).exp()
            } else {
                0.0
            };
            let mut heat = RESTING.max(peak).max(afterglow) + audio * 0.2;
            if people.is_some_and(|p| p.data[i as usize] > 0) {
                // A hand on a seam melts it.
                heat = heat.max(0.9);
            }
            let heat = unit(heat);
            let (x, y) = (i % w, i / w);
            let a = strength
                * self.weight[s]
                * (0.35 + 0.65 * heat)
                * allowed(fields, x, y, drive.respect_clutter);
            let colour = tinted(blackbody(heat), rgb, 0.35);
            light::blend(out, i64::from(x), i64::from(y), light::tint(colour, a, 0.0));
        }
        light::finish(out);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::Lamps;
    use super::*;
    use crate::image::Gray;
    use crate::room_fields::{Field, Layers};

    /// The fields of a scan whose edges are `edges` and whose depth steps are `steps`.
    fn scan(edges: &Gray, steps: &Gray) -> RoomFields {
        let size = (edges.width, edges.height);
        RoomFields::compute(&Layers {
            size,
            edges,
            off_wall: &Field::new(size.0, size.1),
            steps,
            unreached: &Gray::new(size.0, size.1),
            features: &[],
            photo: &Rgba::default(),
            blur: None,
            projector_per_px: 1.0,
            reach: None,
        })
    }

    /// One edge along row 20 from x 10 to 109 of a 120 by 40 frame.
    fn line() -> RoomFields {
        let mut edges = Gray::new(120, 40);
        for x in 10..110 {
            edges.set(x, 20, 255);
        }
        scan(&edges, &Gray::new(120, 40))
    }

    #[test]
    fn a_wave_runs_along_the_seam_not_through_the_air() {
        let fields = line();
        let mut k = Kintsugi::new(&fields, 1);
        // Row 20 (on the edge) and the rows either side (a pixel off it) are seam, and so is
        // everything within a pixel and a half of its ends: one beyond each end and the two
        // diagonals there.
        assert_eq!(k.seam_count(), 300 + 6);
        assert!(k.arrival_at(60, 20).is_none(), "no wave yet");
        k.start_wave([10.5, 20.5]);
        assert_eq!(k.arrival_at(10, 20), Some(0.0));
        let along = k.arrival_at(60, 20).unwrap();
        assert!((along - 50.0).abs() < 0.01, "50 px of seam, not {along}");
        assert!(along < AIR * 50.0, "far less than leaping there");
        // Later along the seam is later for the wave.
        let row: Vec<f32> = (10..110).map(|x| k.arrival_at(x, 20).unwrap()).collect();
        assert!(row.windows(2).all(|p| p[1] > p[0]));
        assert!(k.arrival_at(60, 5).is_none(), "off the seam");
        assert!(k.arrival_at(999, 5).is_none());
    }

    #[test]
    fn the_crest_moves_along_the_seam_white_hot_and_leaves_it_cooling() {
        let fields = line();
        let mut k = Kintsugi::new(&fields, 1);
        let mut out = Rgba::default();
        // The first frame starts a wave from the only place it can: a seam pixel. Start our own.
        k.render(&mut out, &fields, &Drive::default());
        k.start_wave([10.5, 20.5]);
        assert!((k.speed() - 24.0).abs() < 1e-3);
        let brightest = |out: &Rgba| {
            (0..120)
                .max_by_key(|x| (out.get(*x, 20)[3], Reverse(*x)))
                .unwrap()
        };
        let mut crests = Vec::new();
        for _ in 0..2 {
            // 1 s on (the longest step a frame may take): the crest has run 24 px of seam.
            k.render(
                &mut out,
                &fields,
                &Drive {
                    dt: 1.0,
                    ..Drive::default()
                },
            );
            crests.push((k.crest(), brightest(&out)));
        }
        assert!((crests[0].0 - 24.0).abs() < 1e-3, "{crests:?}");
        assert!((crests[1].0 - 48.0).abs() < 1e-3, "{crests:?}");
        assert!((crests[0].1 as i32 - 34).abs() <= 1, "{crests:?}");
        assert!((crests[1].1 as i32 - 58).abs() <= 1, "{crests:?}");
        // Ahead of the crest the gold only rests; behind it, it is still warm.
        let at = |x: u32| out.get(x, 20)[3];
        assert!(at(100) < at(58));
        assert!(at(50) > at(100), "cooling behind, resting ahead");
        // Off the seams, true black.
        assert_eq!(out.get(60, 5), [0, 0, 0, 0]);
        // The crest is white-hot: more blue in it than in the resting gold.
        assert!(out.get(58, 20)[2] > out.get(100, 20)[2]);
    }

    #[test]
    fn depth_steps_are_seams_and_the_controller_starts_the_wave() {
        let mut steps = Gray::new(60, 30);
        for y in 0..30 {
            steps.set(40, y, 255);
        }
        let fields = scan(&Gray::new(60, 30), &steps);
        let mut k = Kintsugi::new(&fields, 2);
        assert_eq!(k.seam_count(), 30, "one column of depth step");
        let mut out = Rgba::default();
        let drive = Drive {
            lamps: Lamps::one([40.5, 0.5], [0.0; 3]),
            dt: 0.1,
            ..Drive::default()
        };
        k.render(&mut out, &fields, &drive);
        assert_eq!(k.arrival_at(40, 0), Some(0.0), "from the controller");
        assert_eq!(k.arrival_at(40, 29), Some(29.0));
        assert!(out.get(40, 15)[3] > 0 && out.get(39, 15)[3] == 0);
        // Clutter over the seam keeps it dark.
        let mut kept = fields.clone();
        kept.clutter_keep = Field::new(60, 30);
        k.render(&mut out, &kept, &drive);
        assert!(out.data.chunks_exact(4).all(|p| p[3] == 0));
        // A trigger pulled starts a new wave; a hand on the seam melts it.
        let mut people = Gray::new(60, 30);
        people.set(40, 20, 255);
        let pulled = Drive {
            lamps: Lamps::one([40.5, 29.5], [0.0; 3]),
            trigger: 1.0,
            people: Some(&people),
            ..drive
        };
        k.render(&mut out, &fields, &pulled);
        assert_eq!(
            k.arrival_at(40, 29),
            Some(0.0),
            "the new wave starts at the controller"
        );
        assert!(out.get(40, 20)[3] > out.get(40, 10)[3]);
        // Nothing to draw on: nothing drawn.
        let empty = scan(&Gray::new(20, 10), &Gray::new(20, 10));
        let mut none = Kintsugi::new(&empty, 1);
        none.render(&mut out, &empty, &drive);
        assert_eq!(none.seam_count(), 0);
        assert!(out.data.iter().all(|v| *v == 0));
        assert_eq!(none.crest(), 0.0);
    }
}
