//! Peekaboo: something lives behind the things in the room. Now and then a pair of eyes rises
//! from behind a real shelf, the side of a real cupboard or out of the shadow behind a real
//! object, only the part above its edge showing, four fingertips curled over it; they look
//! round (at the controller once it is located, else at each other), blink, and duck back
//! down. A sound out of a silence startles
//! them all out of sight, and while music plays they bob along to it; a trigger brings them up from every
//! hiding place at once. With the camera's reaction on, they duck when someone comes near.
//!
//! The hiding places are worked out once per scan: along the top of each shelf the scan
//! named, along the sides of its upright edges, round the rims of the projector's cast
//! shadows, and over the tops of what stands proudest of the wall.

use super::light_kit::{fits, tinted, unit, Drive, Rng};
use super::wonder_kit::{finish, Moments, Wonder};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;

/// The most hiding places kept.
pub const PLACES: usize = 24;
/// How many peek at once, normally.
const AT_ONCE: usize = 2;
/// How long the whole room peeks after a trigger, in seconds.
const CROWD: f32 = 5.0;
/// Seconds to rise, and to duck.
const RISE: f32 = 0.7;
const DUCK: f32 = 0.35;
/// Seconds eyes watch one controller before they look at the next.
const WATCH: f32 = 3.0;
/// Seconds without a beat after which the next one startles them.
const SILENCE: f32 = 5.0;
/// The colour of the eyes.
const EYES: [f32; 3] = [0.92, 0.98, 0.85];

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
    moments: Moments,
}

/// The way off a shelf, an upright edge or a lip: the scan's, else up.
fn way_out(normal: [f32; 2]) -> [f32; 2] {
    if normal == [0.0, 0.0] {
        [0.0, -1.0]
    } else {
        normal
    }
}

/// Where things can hide in `fields` (see the module's notes), at most [`PLACES`].
fn places(fields: &RoomFields) -> Vec<Place> {
    let (w, h) = (fields.width, fields.height);
    let short = w.min(h) as f32;
    let mut out = Vec::new();
    for rail in fields.anchors.rails() {
        let ts: &[f32] = if rail.length() > short * 0.6 {
            &[0.2, 0.5, 0.8]
        } else if rail.length() > short * 0.15 {
            &[0.5]
        } else {
            &[]
        };
        out.extend(ts.iter().map(|t| Place {
            at: rail.at(*t),
            out: way_out(rail.normal),
        }));
    }
    if fits(fields, w, h) {
        // Over the top of what stands proudest of the wall: up from its peak to its edge.
        for peak in &fields.anchors.peaks {
            let (x, mut y) = (peak.at[0], peak.at[1]);
            while y > 1.0 && fields.edge_dt.sample(x, y) > 0.75 {
                y -= 1.0;
            }
            if y > 1.0 {
                out.push(Place {
                    at: [x, y],
                    out: [0.0, -1.0],
                });
            }
        }
        // Out of the projector's shadows: a few points round each rim, the way out of it.
        let step = ((short / 40.0) as usize).max(2);
        let rim: Vec<usize> = (0..fields.unreached_edges.data.len())
            .filter(|i| fields.unreached_edges.data[*i] > 0.5)
            .collect();
        for &i in rim.iter().step_by(step) {
            let (x, y) = ((i % w as usize) as f32 + 0.5, (i / w as usize) as f32 + 0.5);
            // Two pixels out of the shadow, on whichever side that is, the way out is known.
            let out_way = [(0.0, -2.0), (2.0, 0.0), (-2.0, 0.0), (0.0, 2.0)]
                .iter()
                .map(|(dx, dy)| fields.unreached_grad.sample(x + dx, y + dy))
                .find(|g| g[0].hypot(g[1]) > 0.5)
                .unwrap_or([0.0, 0.0]);
            if out_way != [0.0, 0.0] {
                out.push(Place {
                    at: [x, y],
                    out: out_way,
                });
            }
        }
    }
    // Room for each pair: none where another would show in front of it.
    let apart = eye_radius(w, h) * 6.0;
    let mut kept: Vec<Place> = Vec::new();
    for p in out {
        let clear = |q: &Place| (q.at[0] - p.at[0]).hypot(q.at[1] - p.at[1]) >= apart;
        if kept.len() < PLACES && kept.iter().all(clear) {
            kept.push(p);
        }
    }
    kept
}

/// The radius of an eye in a frame of `w` by `h`, in pixels.
fn eye_radius(w: u32, h: u32) -> f32 {
    (w.min(h) as f32 * 0.022).max(2.5)
}

impl Peekaboo {
    /// The peekers of `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        Self {
            width: fields.width,
            height: fields.height,
            places: places(fields),
            peekers: [Doing::Waiting(1.0), Doing::Waiting(6.0)],
            crowd: 0.0,
            clock: 0.0,
            quiet: SILENCE + 1.0,
            bob: 0.0,
            rng: Rng::new(seed),
            moments: Moments::default(),
        }
    }

    /// Where things hide.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// How many pairs of eyes are out now.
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
    fn live(&mut self, drive: &Drive<'_>, dt: f32, startled: bool) {
        let n = self.places.len();
        let r = self.radius();
        let people = drive.people_at(self.width, self.height);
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
                    if busy.contains(&Some(place)) {
                        place = (place + 1) % n;
                    }
                    let stay = 2.5 + 2.5 * self.rng.unit();
                    Doing::Peeking {
                        place,
                        age: 0.0,
                        stay,
                    }
                }
                Doing::Waiting(left) => Doing::Waiting((left - dt).max(0.0)),
                Doing::Peeking { place, age, stay } => {
                    let near = |p: &crate::image::Gray| {
                        let at = self.places[place].at;
                        let (x, y) = (at[0] as i64, at[1] as i64);
                        let reach = (r * 4.0) as i64;
                        (-reach..=reach).step_by(2).any(|dy| {
                            (-reach..=reach)
                                .step_by(2)
                                .any(|dx| p.at(x + dx, y + dy) > 0)
                        })
                    };
                    if startled || age + dt > stay || people.is_some_and(near) {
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
                        Doing::Waiting(3.0 + 9.0 * self.rng.unit())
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

    /// The radius of an eye, in pixels.
    fn radius(&self) -> f32 {
        eye_radius(self.width, self.height)
    }

    /// Draws a pair of eyes at `place`, risen `up` (0 hidden, 1 all the way out), looking
    /// toward `look`, with the lids `shut` (0 open, 1 closed), clipped at the edge they hide
    /// behind.
    fn draw_eyes(
        &self,
        out: &mut Rgba,
        drive: &Drive<'_>,
        place: &Place,
        (up, shut): (f32, f32),
        look: [f32; 2],
    ) {
        let r = self.radius();
        let o = place.out;
        let side = [-o[1], o[0]];
        let rise = -1.3 * r + up * (2.7 - 0.6 * self.bob) * r;
        let centre = [place.at[0] + o[0] * rise, place.at[1] + o[1] * rise];
        let rgb = tinted(EYES, drive.rgb(), 0.6);
        let a0 = unit(drive.strength() * 1.1);
        // Which way the pupils look, within the eye.
        let to = [look[0] - centre[0], look[1] - centre[1]];
        let len = to[0].hypot(to[1]).max(1e-3);
        let gaze = [to[0] / len * r * 0.38, to[1] / len * r * 0.38];
        for s in [-1.2f32, 1.2] {
            let c = [centre[0] + side[0] * s * r, centre[1] + side[1] * s * r];
            light::radial(
                out,
                Vec2::new(f64::from(c[0]), f64::from(c[1])),
                f64::from(r) + 1.0,
                |d, off| {
                    let p = [c[0] + off.x as f32, c[1] + off.y as f32];
                    // Only what is out from behind the edge shows.
                    let ahead = (p[0] - place.at[0]) * o[0] + (p[1] - place.at[1]) * o[1];
                    if ahead < 0.0 {
                        return [0.0; 4];
                    }
                    // The lids close from both sides, along the way out.
                    let across = off.x as f32 * o[0] + off.y as f32 * o[1];
                    if across.abs() > r * (1.0 - shut) {
                        return [0.0; 4];
                    }
                    let pupil = (off.x as f32 - gaze[0]).hypot(off.y as f32 - gaze[1]);
                    if pupil < r * 0.45 {
                        return [0.0; 4];
                    }
                    light::tint(rgb, a0 * light::disc(d, f64::from(r)), 0.3)
                },
            );
        }
        // Fingertips curled over the edge either side of the eyes, once they are well up.
        if up > 0.6 {
            for f in 0..8 {
                let hand = if f < 4 { -1.0 } else { 1.0 };
                let s = hand * (2.6 + (f % 4) as f32 * 0.55);
                let c = [
                    place.at[0] + side[0] * s * r + o[0] * r * 0.2,
                    place.at[1] + side[1] * s * r + o[1] * r * 0.2,
                ];
                let a = a0 * 0.6;
                light::radial(
                    out,
                    Vec2::new(f64::from(c[0]), f64::from(c[1])),
                    f64::from(r) * 0.4,
                    |d, off| {
                        let ahead = off.x as f32 * o[0] + off.y as f32 * o[1];
                        if ahead < -r * 0.2 {
                            return [0.0; 4];
                        }
                        light::tint(rgb, a * light::disc(d, f64::from(r) * 0.28), 0.0)
                    },
                );
            }
        }
    }

    /// Where eyes number `who` at `at` look: at a located controller, each at another one and
    /// moving on to the next every few seconds, all at one whose trigger was just pulled; with
    /// none, about the room.
    fn look_at(&self, drive: &Drive<'_>, who: usize, at: [f32; 2], wander: f32) -> [f32; 2] {
        let turn = who + (self.clock / WATCH) as usize;
        if let Some(l) = drive.lamps.within(self.width, self.height).whose_turn(turn) {
            return l.pos;
        }
        let r = self.radius() * 10.0;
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
        let now = self.moments.read(drive);
        // Sound out of a silence startles them; once it goes on, they bob along to it.
        let startled = now.beat && self.quiet > SILENCE;
        self.quiet = if now.beat { 0.0 } else { self.quiet + dt };
        if now.beat {
            self.bob = 1.0;
        }
        self.bob = (self.bob - dt * 4.0).max(0.0);
        if now.pulled {
            self.crowd = CROWD;
        }
        self.clock += dt;
        self.crowd = (self.crowd - dt).max(0.0);
        self.live(drive, dt, startled);
        let blink = |seed: f32, clock: f32| {
            let b = ((clock * 0.6 + seed).fract() - 0.95).max(0.0) * 20.0;
            1.0 - (b * 2.0 - 1.0).abs()
        };
        if self.crowd > 0.0 {
            let age = CROWD - self.crowd;
            let up = unit(age / RISE).min(unit(self.crowd / DUCK));
            for (i, place) in self.places.iter().enumerate() {
                let look = self.look_at(drive, i, place.at, self.clock + i as f32);
                let shut = blink(i as f32 * 0.37, self.clock).max(0.0);
                self.draw_eyes(out, drive, place, (up, shut), look);
            }
        } else {
            for (k, doing) in self.peekers.iter().enumerate() {
                let (place, up, shut) = match *doing {
                    Doing::Waiting(_) => continue,
                    Doing::Peeking { place, age, .. } => {
                        (place, unit(age / RISE), blink(k as f32 * 0.5, age))
                    }
                    Doing::Ducking { place, from, age } => {
                        (place, from * (1.0 - unit(age / DUCK)), 0.0)
                    }
                };
                let p = self.places[place];
                let look = match self.peekers[1 - k] {
                    Doing::Peeking { place: other, .. } if drive.lamps.is_empty() => {
                        self.places[other].at
                    }
                    _ => self.look_at(drive, k, p.at, self.clock * 0.5 + k as f32 * 2.0),
                };
                self.draw_eyes(out, drive, &p, (up, shut.max(0.0)), look);
            }
        }
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "peekaboo_tests.rs"]
mod tests;
