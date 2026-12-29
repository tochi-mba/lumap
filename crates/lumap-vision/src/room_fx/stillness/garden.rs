//! The garden of Hold still: where flowers grow, how they open, and how they let go and come
//! down as petals. All of it in pools made once.

use super::blossom::KINDS;
use super::paint::SHADES;
use super::watch::{ease, Watch, PEOPLE};
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use crate::room_fx::MAX_LAMPS;
use std::f32::consts::TAU;

/// The most flowers and the most loose petals there ever are.
pub(super) const FLOWERS: usize = 200;
pub(super) const PETALS: usize = 800;
/// The most gusts in the air at once.
const GUSTS: usize = 32;
/// The most places on the room's edges a flower may take.
const SPOTS: usize = 1600;
/// How fast a gust runs, in heights of a 540 line picture's pixels a second.
const RUNS: f32 = 950.0;
/// Whose a flower is: one of the people, one of the lamps, or the room's own.
pub(super) const LAMPS_FROM: usize = PEOPLE;
pub(super) const ROOM: usize = PEOPLE + MAX_LAMPS;
pub(super) const OWNERS: usize = ROOM + 1;
/// How many petals each kind lets go of.
const LETS_GO: [usize; KINDS] = [5, 13, 10, 8];
/// What a flower gives at least at a big moment, however many there are.
const FEWEST: usize = 2;

/// A seeded source of the odds and ends of a garden.
#[derive(Debug, Clone)]
pub(super) struct Dice(Rng);

impl Dice {
    pub(super) fn new(seed: u64) -> Self {
        Self(Rng::new(seed))
    }

    pub(super) fn unit(&mut self) -> f32 {
        self.0.unit() as f32
    }

    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }

    /// One of `n`, 0 when there is none.
    fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }

    fn one_of<T: Copy, const N: usize>(&mut self, all: [T; N]) -> T {
        all[self.below(N)]
    }
}

/// What a flower and its petals are coloured by: a lamp's own light or the show's tint, how
/// far round the wheel from it, and which of the plant's shades.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Dye {
    pub lamp: Option<[f32; 3]>,
    pub turn: f32,
    pub shade: usize,
    /// How much paler, for a dark wall.
    pub paler: f32,
}

/// One flower.
#[derive(Debug, Clone, Copy)]
pub(super) struct Flower {
    pub at: [f32; 2],
    pub radius: f32,
    pub kind: usize,
    pub dye: Dye,
    pub owner: usize,
    /// How open it is, how open it gets and how much of that a second.
    pub open: f32,
    pub full: f32,
    rate: f32,
    /// How near it is, 0 to 1: the nearer covers the farther.
    pub depth: f32,
    pub lean: usize,
    pub turn: f32,
    pub phase: f32,
    pub leaves: usize,
    pub leaf_turn: f32,
    /// Seconds until it is over and lets go by itself.
    left: f32,
}

/// One loose petal.
#[derive(Debug, Clone, Copy)]
pub(super) struct Petal {
    pub at: [f32; 2],
    speed: [f32; 2],
    pub radius: f32,
    pub dye: Dye,
    pub turn: f32,
    spin: f32,
    /// Where it is in its tumble, and how fast it tumbles.
    pub tumble: f32,
    tumbles: f32,
    falls: f32,
    pub depth: f32,
    /// Seconds it has lain on something real, and how many it stays.
    pub lies: Option<f32>,
    pub stays: f32,
}

/// Seconds a petal takes to fade once it has lain long enough.
pub(super) const FADES: f32 = 1.4;

/// Air on the move: it runs out from `at` and takes what it passes along.
#[derive(Debug, Clone, Copy)]
struct Gust {
    at: [f32; 2],
    /// The way it blows, 0 long when it blows outward only.
    way: [f32; 2],
    reach: f32,
    force: f32,
    age: f32,
    /// Whose flowers it takes; everybody's when `None`. It moves every loose petal.
    only: Option<usize>,
}

/// Somebody or something flowers grow round.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Grower {
    pub owner: usize,
    /// Where a lamp stands; people are found through the [`Watch`].
    pub at: [f32; 2],
    /// How long it has been still, in seconds.
    pub still: f32,
    /// The colours its flowers take.
    pub lamp: Option<[f32; 3]>,
    pub turn: f32,
    /// How many flowers it may have, how many it grows a second, and how open they get.
    pub most: usize,
    pub rate: f32,
    pub open: f32,
}

/// What a garden grows in.
#[derive(Clone, Copy)]
pub(super) struct Bed<'a> {
    pub fields: &'a RoomFields,
    pub watch: &'a Watch,
    pub respect_clutter: bool,
}

/// The flowers, the petals and the air.
#[derive(Debug, Clone)]
pub(super) struct Garden {
    w: f32,
    h: f32,
    /// How big a pixel of a 540 line picture is here.
    pub px: f32,
    pub flowers: Vec<Flower>,
    pub petals: Vec<Petal>,
    gusts: Vec<Gust>,
    spots: Vec<[f32; 2]>,
    /// The tops of real things petals come to rest on.
    rails: Vec<[[f32; 2]; 2]>,
    owed: [f32; OWNERS],
    dice: Dice,
}

impl Garden {
    pub(super) fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut dice = Dice::new(seed);
        let mut spots = Vec::with_capacity(SPOTS);
        let real = fields.edge_dt.data.len() == w as usize * h as usize;
        let mut met = 0usize;
        for y in 0..h {
            for x in 0..w {
                if !real || fields.edge_dt.get(x, y) > 0.5 {
                    continue;
                }
                // A fair pick of so many out of however many there turn out to be.
                met += 1;
                let at = [x as f32 + 0.5, y as f32 + 0.5];
                if spots.len() < SPOTS {
                    spots.push(at);
                } else {
                    let i = dice.below(met);
                    if let Some(spot) = spots.get_mut(i) {
                        *spot = at;
                    }
                }
            }
        }
        let ledges = fields
            .anchors
            .ledges
            .iter()
            .filter(|r| r.is_level())
            .map(|r| {
                if r.a[0] <= r.b[0] {
                    [r.a, r.b]
                } else {
                    [r.b, r.a]
                }
            });
        Self {
            w: w as f32,
            h: h as f32,
            px: h as f32 / 540.0,
            flowers: Vec::with_capacity(FLOWERS),
            petals: Vec::with_capacity(PETALS),
            gusts: Vec::with_capacity(GUSTS),
            spots,
            rails: ledges.collect(),
            owed: [0.0; OWNERS],
            dice,
        }
    }

    /// How many flowers `owner` has.
    pub(super) fn count(&self, owner: usize) -> usize {
        self.flowers.iter().filter(|f| f.owner == owner).count()
    }

    /// Lets air go at `at`: it reaches `reach` pixels, blowing `way`, `force` strong, and takes
    /// the flowers of `only`, or everybody's.
    pub(super) fn blow(
        &mut self,
        at: [f32; 2],
        way: [f32; 2],
        (reach, force): (f32, f32),
        only: Option<usize>,
    ) {
        if self.gusts.len() < GUSTS {
            self.gusts.push(Gust {
                at,
                way,
                reach,
                force,
                age: 0.0,
                only,
            });
        }
    }

    /// Gives `n` more flowers to `owner` as soon as it may have them.
    pub(super) fn owe(&mut self, owner: usize, n: f32) {
        self.owed[owner] += n;
    }

    /// Everything `owner` grew is the room's from now on.
    pub(super) fn leave(&mut self, owner: usize) {
        for f in self.flowers.iter_mut().filter(|f| f.owner == owner) {
            f.owner = ROOM;
        }
        self.owed[owner] = 0.0;
    }

    /// Grows what `g` is owed after `dt` seconds more.
    pub(super) fn grow(&mut self, g: &Grower, bed: &Bed<'_>, dt: f32) {
        let have = self.count(g.owner);
        self.owed[g.owner] = (self.owed[g.owner] + g.rate * dt).min(6.0);
        if have > g.most + 3 && self.dice.unit() < dt * 1.5 {
            self.shed(g.owner);
        }
        let mut room = g.most.saturating_sub(have);
        while self.owed[g.owner] >= 1.0 {
            self.owed[g.owner] -= 1.0;
            if room == 0 {
                continue;
            }
            room -= usize::from(self.plant(g, bed));
        }
    }

    /// Has the oldest flower of `owner` let go.
    pub(super) fn shed(&mut self, owner: usize) {
        let own = self.flowers.iter_mut().filter(|f| f.owner == owner);
        if let Some(f) = own.min_by(|a, b| a.left.total_cmp(&b.left)) {
            f.left = 0.0;
        }
    }

    /// Fills the garden at once, up to `total` flowers, for a big moment.
    pub(super) fn fill(&mut self, growers: &[Grower], bed: &Bed<'_>, total: usize) {
        for i in 0..total * 2 {
            if self.flowers.len() >= total.min(FLOWERS) || growers.is_empty() {
                return;
            }
            let mut g = growers[i % growers.len()];
            g.still = g.still.max(14.0);
            g.open = 1.0;
            self.plant(&g, bed);
        }
    }

    /// Plants one flower for `g` where one belongs; false when no place was found.
    fn plant(&mut self, g: &Grower, bed: &Bed<'_>) -> bool {
        for _ in 0..8 {
            let u = self.dice.unit();
            let kind = self.dice.one_of([0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3]);
            let size = [
                8.0 + 7.0 * u,
                14.0 + 22.0 * u * u,
                14.0 + 14.0 * u,
                10.0 + 11.0 * u,
            ];
            let size = size[kind] * self.px * 1.1;
            let Some((at, scale)) = self.place(g, bed, size) else {
                continue;
            };
            let blur = bed.fields.blur_px.sample(at[0], at[1]);
            let blur = if blur.is_finite() { blur * 1.5 } else { 0.0 };
            let radius = (size * scale).max(7.0 * self.px).max(blur).max(2.0);
            let shade = self.dice.one_of([0, 0, 0, 1, 1, 2, 2, 3, 4, 4, 5]) % SHADES;
            if !self.put(g, bed, at, radius, kind, shade) {
                continue;
            }
            if kind == 0 {
                // Cherry blossom comes in threes.
                for _ in 0..2 {
                    let (s, c) = (self.dice.unit() * TAU).sin_cos();
                    let by = [at[0] + c * radius * 1.5, at[1] + s * radius * 1.5];
                    let radius = radius * self.dice.range(0.7, 1.0);
                    self.put(g, bed, by, radius, kind, shade);
                }
            }
            return true;
        }
        false
    }

    /// A place for a flower of `size` round `g`, and how much of its size it gets there.
    fn place(&mut self, g: &Grower, bed: &Bed<'_>, size: f32) -> Option<([f32; 2], f32)> {
        if g.owner == ROOM {
            return Some(self.place_in_room());
        }
        let person = g.owner < PEOPLE;
        // Close round first; the longer, the more goes to the room's own edges.
        let close = self.dice.unit() < if g.still < 8.0 { 0.66 } else { 0.36 };
        if close || self.spots.is_empty() {
            let gap = (14.0 + (g.still * 2.4).min(60.0)) * self.px;
            if !person {
                let (s, c) = (self.dice.unit() * TAU).sin_cos();
                let far = size + (24.0 * self.px) + gap * self.dice.unit();
                return Some(([g.at[0] + c * far, g.at[1] + s * far], 1.0));
            }
            for _ in 0..40 {
                let (pick, off) = (self.dice.unit(), [self.dice.unit(), self.dice.unit()]);
                let at = Watch::somewhere(pick, off);
                let near = bed.watch.nearest(at).filter(|(who, _)| *who == g.owner);
                let Some((_, far)) = near else { continue };
                if far > 0.0 && far * self.h < size * 0.9 + gap * self.dice.unit() {
                    return Some(([at[0] * self.w, at[1] * self.h], 1.0));
                }
            }
            return None;
        }
        // The nearest of a handful of places on real edges, a little shuffled.
        let reach = (36.0 + g.still * 18.0) * self.px;
        let mut best = None;
        let mut least = f32::INFINITY;
        // At first the very nearest; the longer, the wider they spread along the room's edges.
        let tries = (26.0 - 1.4 * g.still).max(3.0) as usize;
        // Later ones often come up beside another, so what grows far off grows in drifts.
        let drift = g.still > 8.0 && !self.flowers.is_empty() && self.dice.unit() < 0.55;
        for _ in 0..tries {
            let spot = if drift {
                let by = self.flowers[self.dice.below(self.flowers.len())].at;
                self.spot_near(by)
            } else {
                self.spots[self.dice.below(self.spots.len())]
            };
            let far = if person {
                let near = bed.watch.nearest([spot[0] / self.w, spot[1] / self.h]);
                near.filter(|(who, _)| *who == g.owner)
                    .map_or(f32::INFINITY, |(_, far)| far * self.h)
            } else {
                (spot[0] - g.at[0]).hypot(spot[1] - g.at[1])
            };
            let cost = far + self.dice.unit() * 70.0 * self.px;
            if far < reach && cost < least {
                (best, least) = (Some((spot, far)), cost);
            }
        }
        let (spot, far) = best?;
        let scale = (1.05 - far / (520.0 * self.px)).clamp(0.5, 1.0);
        Some((self.beside(spot, size * scale), scale))
    }

    /// A flower of `radius` sits on an edge rather than across it.
    fn beside(&mut self, spot: [f32; 2], radius: f32) -> [f32; 2] {
        let x = spot[0] + self.dice.signed() * 3.0 * self.px;
        [x, spot[1] - radius * 0.3]
    }

    /// A place for one of the room's own: near another, so they grow in drifts.
    fn place_in_room(&mut self) -> ([f32; 2], f32) {
        let by = (self.flowers.len() > 4 && self.dice.unit() < 0.8)
            .then(|| self.flowers[self.dice.below(self.flowers.len())].at);
        let scale = self.dice.range(0.65, 1.0);
        if self.spots.is_empty() {
            let Some(by) = by else {
                let low = self.dice.unit().sqrt();
                return ([self.dice.unit() * self.w, low * self.h], scale);
            };
            let (s, c) = (self.dice.unit() * TAU).sin_cos();
            let far = self.dice.range(18.0, 75.0) * self.px;
            return ([by[0] + c * far, by[1] + s * far], scale);
        }
        let spot = match by {
            Some(by) => self.spot_near(by),
            None => self.spots[self.dice.below(self.spots.len())],
        };
        (self.beside(spot, 14.0 * self.px * scale), scale)
    }

    /// The nearest to `by` of a handful of places on the room's edges.
    fn spot_near(&mut self, by: [f32; 2]) -> [f32; 2] {
        let far = |p: [f32; 2]| (p[0] - by[0]).hypot(p[1] - by[1]);
        let mut best = self.spots[self.dice.below(self.spots.len())];
        for _ in 0..24 {
            let spot = self.spots[self.dice.below(self.spots.len())];
            if far(spot) < far(best) {
                best = spot;
            }
        }
        best
    }

    /// Puts one flower at `at` unless something is in the way.
    fn put(
        &mut self,
        g: &Grower,
        bed: &Bed<'_>,
        at: [f32; 2],
        radius: f32,
        kind: usize,
        shade: usize,
    ) -> bool {
        let edge = radius * 0.7 + 4.0 * self.px;
        let inside = at[0] > edge && at[1] > edge && at[0] < self.w - edge && at[1] < self.h - edge;
        if !inside || self.flowers.len() >= FLOWERS {
            return false;
        }
        // Not on somebody, not on what is kept dark, not on another flower.
        if bed.watch.covered([at[0] / self.w, at[1] / self.h]) > 0.45
            || bed.fields.light_allowed(at, bed.respect_clutter) < 0.6
        {
            return false;
        }
        let crowds = |f: &Flower| {
            let big = f.radius.min(radius) > 12.0 * self.px;
            let least = (f.radius + radius) * if big { 0.62 } else { 0.52 };
            (f.at[0] - at[0]).hypot(f.at[1] - at[1]) < least
        };
        if self.flowers.iter().any(crowds) {
            return false;
        }
        let wall = bed.fields.albedo_luma.sample(at[0], at[1]);
        let paler = if wall.is_finite() {
            ((0.35 - wall) * 1.2).clamp(0.0, 0.35)
        } else {
            0.0
        };
        let dice = &mut self.dice;
        let flower = Flower {
            at,
            radius,
            kind,
            dye: Dye {
                lamp: g.lamp,
                turn: g.turn,
                shade,
                paler,
            },
            owner: g.owner,
            open: 0.0,
            full: dice.one_of([1.0, 1.0, 1.0, 1.0, 5.0 / 6.0, 0.5]) * g.open,
            rate: 1.0 / dice.range(1.5, 2.8) * if g.still < 3.0 { 1.6 } else { 1.0 },
            depth: dice.unit(),
            lean: dice.one_of([0, 0, 1, 1, 1, 2]),
            turn: dice.unit() * TAU,
            phase: dice.unit() * TAU,
            leaves: dice.below(4),
            leaf_turn: dice.unit() * TAU,
            left: dice.range(60.0, 170.0),
        };
        let to = self.flowers.partition_point(|f| f.depth <= flower.depth);
        self.flowers.insert(to, flower);
        true
    }

    /// Moves everything on by `dt` seconds. `closed` is how far the flowers of people are to
    /// close (0 not at all, 1 to a bud) while the camera's picture stands still; `rush` opens
    /// every flower at once.
    pub(super) fn step(&mut self, dt: f32, closed: f32, rush: bool) {
        for f in &mut self.flowers {
            let to = if rush {
                1.0
            } else if f.owner < PEOPLE {
                f.full * (1.0 - 0.85 * closed)
            } else {
                f.full
            };
            let by = if rush { 4.0 } else { f.rate } * dt;
            f.open += (to - f.open).clamp(-by * 0.3, by);
            f.left -= dt;
        }
        for g in &mut self.gusts {
            g.age += dt;
        }
        self.scatter(dt);
        let run = RUNS * self.px;
        self.gusts.retain(|g| g.age * run < g.reach);
        self.fall(dt);
    }

    /// The push a gust gives at `at` in the frame its front passes there, to a flower of
    /// `owner` or to a loose petal.
    fn push(&mut self, at: [f32; 2], owner: Option<usize>, dt: f32) -> Option<[f32; 2]> {
        let run = RUNS * self.px;
        for g in &self.gusts {
            if owner.is_some() && g.only.is_some() && g.only != owner {
                continue;
            }
            let off = [at[0] - g.at[0], at[1] - g.at[1]];
            let far = off[0].hypot(off[1]);
            let front = g.age * run;
            let passes = far < g.reach && far <= front && far > front - dt * run - 1.0;
            let near = 1.0 - 0.56 * far / g.reach.max(1.0);
            if passes && self.dice.unit() < g.force * 1.25 * near {
                let hard = 230.0 * self.px * near;
                let out = (60.0
                    + if g.way[0].hypot(g.way[1]) < 0.5 {
                        170.0
                    } else {
                        0.0
                    })
                    * self.px;
                let by = out / (far + 1.0);
                return Some([g.way[0] * hard + off[0] * by, g.way[1] * hard + off[1] * by]);
            }
        }
        None
    }

    /// Lets go of the flowers a gust passes and of those that are over.
    fn scatter(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.flowers.len() {
            let f = self.flowers[i];
            let wind = if self.gusts.is_empty() {
                None
            } else {
                self.push(f.at, Some(f.owner), dt)
            };
            let over = (f.left <= 0.0).then_some([0.0; 2]);
            if let Some(wind) = wind.or(over) {
                self.flowers.remove(i);
                self.let_go(&f, wind, usize::MAX);
            } else {
                i += 1;
            }
        }
    }

    /// Every flower lets go at once: the big moment.
    pub(super) fn let_all_go(&mut self) {
        let mut left = self.flowers.len();
        while let Some(f) = self.flowers.pop() {
            let each = (PETALS - self.petals.len()) / left.max(1);
            left = left.saturating_sub(1);
            let across = self.dice.signed() * 120.0;
            let up = -self.dice.range(70.0, 270.0);
            self.let_go(&f, [across * self.px, up * self.px], each.max(FEWEST));
        }
    }

    /// Turns flower `f` into at most `most` petals on a `wind`.
    fn let_go(&mut self, f: &Flower, wind: [f32; 2], most: usize) {
        let n = LETS_GO[f.kind % KINDS].min(most);
        let (px, dice) = (self.px, &mut self.dice);
        for i in 0..n {
            if self.petals.len() >= PETALS {
                return;
            }
            let round = TAU * i as f32 / n as f32 + f.turn;
            let (s, c) = round.sin_cos();
            let (out, share) = (dice.range(15.0, 75.0) * px, dice.range(0.5, 1.15));
            let from = f.radius * 0.5 * f.open;
            let small = if f.kind == 1 { 0.8 } else { 1.0 };
            self.petals.push(Petal {
                at: [f.at[0] + c * from, f.at[1] + s * from],
                speed: [
                    wind[0] * share + c * out,
                    wind[1] * share + s * out - dice.range(10.0, 70.0) * px,
                ],
                radius: f.radius * dice.range(0.32, 0.48) * small * f.open.max(0.5) + 1.6 * px,
                dye: f.dye,
                turn: round + TAU / 4.0,
                spin: dice.signed() * 3.0,
                tumble: dice.unit() * TAU,
                tumbles: dice.range(2.4, 5.5),
                falls: dice.range(36.0, 70.0) * px,
                depth: dice.unit(),
                lies: None,
                stays: dice.range(3.0, 8.0),
            });
        }
    }

    /// Tumbles the petals down, onto what is really there; a gust picks up those that lie.
    fn fall(&mut self, dt: f32) {
        let (px, slow) = (self.px, ease(dt, 0.55));
        let windy = !self.gusts.is_empty();
        let mut i = 0;
        while i < self.petals.len() {
            let mut p = self.petals[i];
            if let Some(wind) = windy.then(|| self.push(p.at, None, dt)).flatten() {
                p.speed[0] += wind[0] * 0.7;
                p.speed[1] += wind[1] * 0.7;
                if p.lies.take().is_some() {
                    p.speed[1] -= (60.0 + 90.0 * p.depth) * px;
                }
            }
            let gone = if let Some(lies) = &mut p.lies {
                *lies += dt;
                *lies > p.stays + FADES
            } else {
                p.tumble += p.tumbles * dt;
                let drift = 26.0 * px * (p.tumble * 0.6 + p.depth * 6.0).sin();
                let sink = p.falls * (0.75 + 0.4 * p.tumble.sin());
                p.speed[0] += (drift - p.speed[0]) * slow;
                p.speed[1] += (sink - p.speed[1]) * slow;
                let was = p.at;
                p.at = [was[0] + p.speed[0] * dt, was[1] + p.speed[1] * dt];
                let fast = p.speed[0].hypot(p.speed[1]) / (90.0 * px);
                p.turn += p.spin * dt * (0.4 + fast.min(1.5));
                if let Some(top) = self.rests_on(was, &p) {
                    p.at[1] = top;
                    p.lies = Some(0.0);
                }
                p.at[1] > self.h + p.radius
            };
            if gone {
                self.petals.swap_remove(i);
            } else {
                self.petals[i] = p;
                i += 1;
            }
        }
    }

    /// Where `p`, which was at `was` a frame ago, comes to lie on a real ledge it crossed.
    fn rests_on(&self, was: [f32; 2], p: &Petal) -> Option<f32> {
        // One in five blows past a ledge, never past the lowest.
        let low = self.h * 0.9;
        self.rails.iter().find_map(|[a, b]| {
            let along = (p.at[0] - a[0]) / (b[0] - a[0]).max(1e-3);
            if !(0.0..=1.0).contains(&along) {
                return None;
            }
            let top = a[1] + (b[1] - a[1]) * along;
            let lies = top - (2.0 + 2.0 * p.depth) * self.px;
            let crossed = was[1] < lies && p.at[1] >= lies;
            (crossed && (p.depth < 0.8 || top > low)).then_some(lies)
        })
    }

    /// The things its pools have room for: unchanged once made.
    pub(super) fn capacity(&self) -> usize {
        self.flowers.capacity() + self.petals.capacity() + self.gusts.capacity()
    }
}
