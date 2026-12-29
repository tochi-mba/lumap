//! Peekaboo: something lives behind the things in the room. Glowing creatures, each its own
//! kind, size and colour, rise from behind a real shelf, the side of a real cupboard or out
//! of the shadow behind a real object. Only the part over its edge shows, with paws curled
//! over it; they look round (at the controller once it is located, else at each other),
//! blink, and duck back down.
//!
//! Every so often, and on a trigger, one starts and the rest follow: they come up from every
//! hiding place in a wave across the room. A sound out of a silence startles them all out of
//! sight, and while music plays they bob along to it. They look at a controller from far off,
//! and duck from one held close; with the camera's reaction on, from a hand or a person too.
//!
//! The hiding places are worked out once per scan: along the top of each shelf the scan
//! named, along the sides of its upright edges, round the rims of the projector's cast
//! shadows, and over the tops of what stands proudest of the wall.

mod creature;

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, unit, Drive, Rng};
use super::wonder_kit::{ease, finish, finish_glowing_faded, Due, Moments, Wonder};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use creature::{Creature, Pose};

/// The most hiding places kept.
pub const PLACES: usize = 24;
/// How many peek at once, normally.
const AT_ONCE: usize = 3;
/// How long the whole room peeks after a trigger, in seconds.
const CROWD: f32 = 6.0;
/// Seconds the crowd's wave takes to cross the room.
const WAVE: f32 = 0.9;
/// Seconds to rise, and to duck.
const RISE: f32 = 0.7;
const DUCK: f32 = 0.35;
/// Seconds eyes watch one controller before they look at the next.
const WATCH: f32 = 3.0;
/// Seconds without a beat after which the next one startles them.
const SILENCE: f32 = 5.0;
/// How near a controller must come for them to duck, in heads.
const CLOSE: f32 = 4.0;

/// A hiding place: a point on a real edge and the way out from behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// A point on the edge, in pixels.
    pub at: [f32; 2],
    /// The way out from behind the edge (unit length, y down): eyes rise this way.
    pub out: [f32; 2],
}

/// What one peeker is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Doing {
    /// Hidden, for this many more seconds.
    Waiting(f32),
    /// Out at a place, for this long so far, staying this long in all.
    Peeking { place: usize, age: f32, stay: f32 },
    /// Ducking back down at a place from how far out it was (0 to 1), for this long so far.
    Ducking { place: usize, from: f32, age: f32 },
}

/// Eyes that peek from behind a room's real edges. Made once per scan.
#[derive(Debug, Clone)]
pub struct Peekaboo {
    width: u32,
    height: u32,
    places: Vec<Place>,
    /// Wall relief just in front of each hiding place (parallel to `places`).
    wall_relief: Vec<f32>,
    /// Who lives at each, and how far something close has it ducking, 0 to 1.
    creatures: Vec<Creature>,
    ducked: Vec<f32>,
    peekers: [Doing; AT_ONCE],
    /// Seconds left of the whole room peeking.
    crowd: f32,
    /// The peekers' own clock, for blinking and looking about.
    clock: f32,
    /// Seconds since the last beat.
    quiet: f32,
    /// How far a beat has them bobbing, dying away.
    bob: f32,
    rng: Rng,
    due: Due,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
}

/// The way off a shelf, an upright edge or a lip: the scan's, else up.
fn way_out(normal: [f32; 2]) -> [f32; 2] {
    if normal == [0.0, 0.0] {
        [0.0, -1.0]
    } else {
        normal
    }
}

/// True when `p` has unobstructed, reachable projection headroom on its `+out` side.
fn has_headroom(fields: &RoomFields, p: Place, r: f32) -> bool {
    let (w, h) = (fields.width as f32, fields.height as f32);
    if !fits(fields, fields.width, fields.height) {
        return true;
    }
    let has_unreached = !fields.unreached_mask.data.is_empty();
    for mult in [0.55_f32, 1.15, 1.75, 2.2] {
        let x = p.at[0] + p.out[0] * r * mult;
        let y = p.at[1] + p.out[1] * r * mult;
        if x < 0.0 || y < 0.0 || x >= w || y >= h {
            return false;
        }
        if has_unreached && fields.unreached_mask.sample(x, y) >= 0.5 {
            return false;
        }
        if fields.projectable_at(x, y, true) <= 0.25 {
            return false;
        }
    }
    true
}

/// True when `fields` carries real-scan photo contrast (so flat-wall rails can be rejected).
fn has_real_scan_detail(fields: &RoomFields) -> bool {
    if fields.albedo_luma.data.is_empty() {
        return false;
    }
    let (lo, hi) = fields
        .albedo_luma
        .data
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    hi - lo > 0.08
}

/// Finds hiding places along protruding peak edges that show a real relief drop.
fn peak_places(fields: &RoomFields, r: f32) -> Vec<(f32, Place)> {
    let (w, h) = (fields.width, fields.height);
    let max_walk = (r * 3.5).ceil() as u32;
    let half_span = r * 1.15;
    let span_depth = (r * 0.45).max(3.0);
    let mut out = Vec::new();
    for peak in &fields.anchors.peaks {
        for dir in [[0.0_f32, -1.0], [-1.0, 0.0], [1.0, 0.0]] {
            let (mut x, mut y) = (peak.at[0], peak.at[1]);
            let mut found = false;
            for _ in 0..max_walk {
                x += dir[0];
                y += dir[1];
                if x < 1.0 || y < 1.0 || x >= w as f32 - 1.0 || y >= h as f32 - 1.0 {
                    break;
                }
                if fields.edge_dt.sample(x, y) <= 0.75 {
                    found = true;
                    break;
                }
            }
            if !found {
                continue;
            }
            let r_behind = fields.relief.sample(x - dir[0] * 3.0, y - dir[1] * 3.0);
            let r_front = fields.relief.sample(x + dir[0] * 5.0, y + dir[1] * 5.0);
            if r_behind - r_front >= 0.06
                && fields.occluder_span_ok([x, y], dir, half_span, span_depth)
            {
                out.push((
                    60.0 + peak.height * 15.0,
                    Place {
                        at: [x, y],
                        out: dir,
                    },
                ));
            }
        }
    }
    out
}

/// Finds hiding places along unreached shadow rims with verified outward normals, tangent rim
/// continuity, and deep backing.
fn unreached_rim_places(fields: &RoomFields, r: f32) -> Vec<(f32, Place)> {
    let (w, h) = (fields.width, fields.height);
    let (wf, hf) = (w as f32, h as f32);
    let short = w.min(h) as f32;
    let step = ((short / 40.0) as usize).max(2);
    let deep = (r * 0.9).max(5.0);
    let tangent = 0.7 * r;
    let has_dt = !fields.unreached_dt.data.is_empty();
    let rim: Vec<usize> = (0..fields.unreached_edges.data.len())
        .filter(|i| fields.unreached_edges.data[*i] > 0.5)
        .collect();
    let mut out = Vec::new();
    for &i in rim.iter().step_by(step) {
        let (x, y) = ((i % w as usize) as f32 + 0.5, (i / w as usize) as f32 + 0.5);
        let Some(out_way) = fields.unreached_outward(x, y) else {
            continue;
        };
        if has_dt {
            let side = [-out_way[1], out_way[0]];
            let (px, py) = (x + side[0] * tangent, y + side[1] * tangent);
            let (nx, ny) = (x - side[0] * tangent, y - side[1] * tangent);
            if px < 0.0 || py < 0.0 || px >= wf || py >= hf {
                continue;
            }
            if nx < 0.0 || ny < 0.0 || nx >= wf || ny >= hf {
                continue;
            }
            if fields.unreached_dt.sample(px, py) > 2.5 || fields.unreached_dt.sample(nx, ny) > 2.5
            {
                continue;
            }
        }
        let near_u = fields
            .unreached_mask
            .sample(x - out_way[0] * 2.0, y - out_way[1] * 2.0);
        let deep_u = fields
            .unreached_mask
            .sample(x - out_way[0] * deep, y - out_way[1] * deep);
        if near_u >= 0.5 && deep_u >= 0.5 {
            out.push((
                40.0,
                Place {
                    at: [x, y],
                    out: out_way,
                },
            ));
        }
    }
    out
}

/// Where things can hide in `fields` (see the module's notes), at most [`PLACES`].
/// Candidates are oriented outward, snapped onto verified edges, gated for real occluders &
/// unobstructed headroom, and paired with the wall relief just in front of each hiding spot.
fn places_with_relief(fields: &RoomFields) -> Vec<(Place, f32)> {
    let (w, h) = (fields.width, fields.height);
    let short = w.min(h) as f32;
    let r = head(w, h);
    let real_detail = has_real_scan_detail(fields);
    let snap_max = (r * 0.45).clamp(3.0, 8.0);
    let half_span = r * 1.15;
    let span_depth = (r * 0.45).max(3.0);
    let mut out: Vec<(f32, Place)> = Vec::new();
    for rail in fields.anchors.rails() {
        let len = rail.length();
        let ts: &[f32] = if len > short * 0.6 {
            &[0.2, 0.5, 0.8]
        } else if len > short * 0.15 {
            &[0.5]
        } else {
            &[]
        };
        let score = 100.0 + rail.score * 20.0 + (len / short.max(1.0)).min(1.0) * 15.0;
        for &t in ts {
            let raw = rail.at(t);
            let (out_dir, _) = fields.orient_outward(raw, way_out(rail.normal), r * 1.4);
            let at = fields.snap_to_edge(raw, out_dir, snap_max);
            if real_detail
                && (!fields.has_occluder_behind(at, out_dir, r * 1.3)
                    || !fields.occluder_span_ok(at, out_dir, half_span, span_depth))
            {
                continue;
            }
            out.push((score, Place { at, out: out_dir }));
        }
    }
    if fits(fields, w, h) {
        for (score, p) in peak_places(fields, r)
            .into_iter()
            .chain(unreached_rim_places(fields, r))
        {
            let at = fields.snap_to_edge(p.at, p.out, snap_max);
            if fields.occluder_span_ok(at, p.out, half_span, span_depth) {
                out.push((score, Place { at, out: p.out }));
            }
        }
    }
    // Prefer the strongest real shelves/edges, then require clear headroom and spacing.
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    let apart = r * 4.6;
    let mut kept: Vec<(Place, f32)> = Vec::new();
    for (_, p) in out {
        let clear = |(q, _): &(Place, f32)| (q.at[0] - p.at[0]).hypot(q.at[1] - p.at[1]) >= apart;
        if kept.len() < PLACES && kept.iter().all(clear) && has_headroom(fields, p, r) {
            let wr = if fields.relief.data.is_empty() {
                0.0
            } else {
                fields
                    .relief
                    .sample(p.at[0] + p.out[0] * 3.0, p.at[1] + p.out[1] * 3.0)
            };
            kept.push((p, wr));
        }
    }
    kept
}

/// Half the height of the smallest creature's head in a frame of `w` by `h`, in pixels.
fn head(w: u32, h: u32) -> f32 {
    (w.min(h) as f32 * 0.048).clamp(3.0, 36.0)
}

impl Peekaboo {
    /// The peekers of `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (places, wall_relief): (Vec<Place>, Vec<f32>) =
            places_with_relief(fields).into_iter().unzip();
        Self {
            width: fields.width,
            height: fields.height,
            creatures: (0..places.len()).map(|n| Creature::new(n, seed)).collect(),
            ducked: vec![0.0; places.len()],
            places,
            wall_relief,
            peekers: [1.0, 2.6, 5.0].map(Doing::Waiting),
            crowd: 0.0,
            clock: 0.0,
            quiet: SILENCE + 1.0,
            bob: 0.0,
            rng: Rng::new(seed),
            due: Due::new(seed, 8.0, 15.0, 32.0),
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
        }
    }

    /// Where things hide.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// How many creatures are out now.
    #[must_use]
    pub fn peeking(&self) -> usize {
        if self.crowd > 0.0 {
            return self.places.len();
        }
        self.peekers
            .iter()
            .filter(|d| !matches!(d, Doing::Waiting(_)))
            .count()
    }

    /// Moves every peeker on by `dt`: out, about, and back down.
    fn live(&mut self, dt: f32, startled: bool) {
        let n = self.places.len();
        for k in 0..AT_ONCE {
            let busy: [Option<usize>; AT_ONCE] = std::array::from_fn(|j| match self.peekers[j] {
                Doing::Peeking { place, .. } | Doing::Ducking { place, .. } if j != k => {
                    Some(place)
                }
                _ => None,
            });
            self.peekers[k] = match self.peekers[k] {
                Doing::Waiting(left) if left - dt <= 0.0 && n > 0 && !startled => {
                    let mut place = self.rng.below(n);
                    // Not where another already is, nor right beside a controller.
                    for _ in 0..n {
                        if !busy.contains(&Some(place)) && self.ducked[place] <= 0.0 {
                            break;
                        }
                        place = (place + 1) % n;
                    }
                    let stay = 3.0 + 3.5 * self.rng.unit();
                    Doing::Peeking {
                        place,
                        age: 0.0,
                        stay,
                    }
                }
                Doing::Waiting(left) => Doing::Waiting((left - dt).max(0.0)),
                Doing::Peeking { place, age, stay } => {
                    if startled || age + dt > stay || self.ducked[place] >= 1.0 {
                        Doing::Ducking {
                            place,
                            from: unit(age / RISE),
                            age: 0.0,
                        }
                    } else {
                        Doing::Peeking {
                            place,
                            age: age + dt,
                            stay,
                        }
                    }
                }
                Doing::Ducking { place, from, age } => {
                    if age + dt > DUCK {
                        Doing::Waiting(0.8 + 4.0 * self.rng.unit())
                    } else {
                        Doing::Ducking {
                            place,
                            from,
                            age: age + dt,
                        }
                    }
                }
            };
        }
    }

    /// Has the ones with a controller, a hand or a person close to them duck, and come back
    /// up once it has gone.
    fn shy_away(&mut self, drive: &Drive<'_>, dt: f32) {
        let reach = head(self.width, self.height) * CLOSE;
        let lamps = drive.lamps.within(self.width, self.height);
        let people = drive.people_at(self.width, self.height);
        for (place, ducked) in self.places.iter().zip(&mut self.ducked) {
            let at = place.at;
            let lamp = lamps
                .nearest(at)
                .is_some_and(|l| (l.pos[0] - at[0]).hypot(l.pos[1] - at[1]) < reach);
            let someone = people.is_some_and(|p| {
                let (x, y, wide) = (at[0] as i64, at[1] as i64, reach as i64);
                (-wide..=wide)
                    .step_by(3)
                    .any(|dy| (-wide..=wide).step_by(3).any(|dx| p.at(x + dx, y + dy) > 0))
            });
            *ducked = if lamp || someone {
                (*ducked + dt / DUCK).min(1.0)
            } else {
                (*ducked - dt / (3.0 * RISE)).max(0.0)
            };
        }
    }

    /// How far out the creature at hiding place `i` is, 0 to a little over 1 as it pops up,
    /// and the place of another it can look at.
    fn out_by(&self, i: usize) -> (f32, Option<usize>) {
        // Up a little too far and back.
        let rising = |age: f32| {
            let k = unit(age / RISE);
            ease(0.0, 1.0, k) + 0.12 * (k * std::f32::consts::PI).sin()
        };
        let mut up = 0.0f32;
        let mut other = None;
        for doing in &self.peekers {
            match *doing {
                Doing::Peeking { place, age, .. } if place == i => up = up.max(rising(age)),
                Doing::Ducking { place, from, age } if place == i => {
                    up = up.max(from * (1.0 - unit(age / DUCK)));
                }
                Doing::Peeking { place, .. } => other = Some(place),
                _ => {}
            }
        }
        if self.crowd > 0.0 {
            let late = WAVE * self.places[i].at[0] / self.width.max(1) as f32;
            let age = CROWD - self.crowd - late;
            up = up.max(rising(age).min(unit(self.crowd / DUCK)));
        }
        (up, other)
    }

    /// Where eyes number `who` at `at` look: at a located controller, each at another one and
    /// moving on to the next every few seconds, all at one whose trigger was just pulled; with
    /// none, about the room.
    fn look_at(&self, drive: &Drive<'_>, who: usize, at: [f32; 2], wander: f32) -> [f32; 2] {
        let turn = who + (self.clock / WATCH) as usize;
        if let Some(l) = drive.lamps.within(self.width, self.height).whose_turn(turn) {
            return l.pos;
        }
        let r = head(self.width, self.height) * 9.0;
        [at[0] + r * wander.sin(), at[1] + r * (wander * 0.7).cos()]
    }
}

impl Wonder for Peekaboo {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.places.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.fade.step(dt, true);
        let now = self.moments.read(drive);
        // Sound out of a silence startles them; once it goes on, they bob along to it.
        let startled = now.beat && self.quiet > SILENCE;
        self.quiet = if now.beat { 0.0 } else { self.quiet + dt };
        if now.beat {
            self.bob = 1.0;
        }
        self.bob = (self.bob - dt * 4.0).max(0.0);
        let due = self.due.step(dt, drive);
        if (now.pulled || due) && !startled && self.crowd <= 0.0 {
            self.crowd = CROWD;
        }
        if startled {
            self.crowd = self.crowd.min(DUCK);
        }
        self.clock += dt;
        self.crowd = (self.crowd - dt).max(0.0);
        self.shy_away(drive, dt);
        self.live(dt, startled);
        let r = head(w, h);
        let ink = (drive.rgb(), unit(drive.strength() * 1.25));
        for (i, place) in self.places.iter().enumerate() {
            let (up, other) = self.out_by(i);
            let up = up * (1.0 - self.ducked[i]);
            if up <= 0.01 {
                continue;
            }
            let look = match other {
                Some(other) if drive.lamps.is_empty() => self.places[other].at,
                _ => self.look_at(drive, i, place.at, self.clock * 0.7 + i as f32 * 2.0),
            };
            let pose = Pose {
                up,
                shut: blink(i, self.clock),
                look,
                bob: self.bob,
                clock: self.clock + i as f32 * 1.7,
            };
            self.creatures[i].draw(
                out,
                fields,
                self.wall_relief[i],
                drive.respect_clutter,
                place,
                r,
                pose,
                ink,
            );
        }
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 0.8, &self.fade);
        apply_unreached_mask(out, fields);
    }
}

/// Clears post-bloom light that bled onto unreached occluders (such as a dark TV or curtain).
fn apply_unreached_mask(out: &mut Rgba, fields: &RoomFields) {
    let pixels = out.width as usize * out.height as usize;
    if pixels == 0 || fields.unreached_mask.data.len() != pixels || out.data.len() != pixels * 4 {
        return;
    }
    for (px, &unreached) in out
        .data
        .chunks_exact_mut(4)
        .zip(&fields.unreached_mask.data)
    {
        if unreached >= 0.5 {
            px.fill(0);
        }
    }
}

/// How far the lids of creature `i` are closed: a quick blink every few seconds, sometimes
/// two.
fn blink(i: usize, clock: f32) -> f32 {
    let own = i as f32 * 0.37;
    let at = |t: f32| {
        let b = (t / 0.2).fract();
        if (0.0..0.2).contains(&t) {
            1.0 - (b * 2.0 - 1.0).abs()
        } else {
            0.0
        }
    };
    let beat = (clock + own * 9.0).rem_euclid(3.1 + own.fract());
    let twice = if i.is_multiple_of(3) {
        at(beat - 0.3)
    } else {
        0.0
    };
    at(beat).max(twice)
}

#[cfg(test)]
#[path = "peekaboo_tests.rs"]
mod tests;
