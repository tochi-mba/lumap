//! Hold still: flowers open round whoever holds still, on the real edges next to them, and fly
//! off as petals when they move.
//!
//! The longer somebody is still the more grows: the first buds within a second, a garden after
//! twenty. Breathing scatters nothing; a wave takes the flowers it passes, from where the hand
//! went. The petals tumble down onto the room's real ledges, lie there and fade.
//!
//! Every person and every lamp held still has flowers of its own. A lamp's take its colour, and
//! moving, shaking or pulling its trigger lets them go. With nobody and no lamp the room keeps
//! a quiet garden along its edges, and the music's beat opens it.
//!
//! In files of its own: `blossom` models the flowers, `paint` colours and lays them, `watch`
//! tells who is still and what moved, `garden` grows and scatters.

mod blossom;
mod garden;
mod paint;
mod watch;

use super::fx_kit::{light_edges_near, Afterglow, BigMoments, CALL_REST};
use super::nature::{share, Drive};
use super::MAX_LAMPS;
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use blossom::{smooth, Blossoms};
use garden::{Bed, Flower, Garden, Grower, Petal, FADES, FLOWERS, LAMPS_FROM, OWNERS, ROOM};
use paint::{colours, lay, Colours, Laid, LEAF};
use std::f64::consts::TAU;
use watch::{ease, Watch, PEOPLE};

/// What the camera that watches for people shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sight {
    /// No camera watches, or the show does not let it add to the effect.
    #[default]
    Blind,
    /// Its picture is new.
    Live,
    /// Its picture has stopped: a frozen picture is not somebody standing still.
    Frozen,
}

/// How far round the wheel each person's flowers are from the show's colour.
const TURNS: [f32; PEOPLE] = [0.0, 0.10, -0.13, 0.20, -0.24, 0.34];
/// The flowers all the people and lamps share out between them.
const SHARED: usize = 180;
/// The flowers of a room nobody is in and no camera watches.
const OWN: usize = 46;
/// The buds that sway while a camera watches an empty room, and how open they are.
const BUDS: usize = 9;
const BUD: f32 = 1.0 / 3.0;
/// How long a watched room is empty before it grows a small garden of its own, in seconds, and
/// how big that is.
const EMPTY: f32 = 25.0;
const EMPTY_GROWS: usize = 30;
/// A camera's picture may stand still this long before the flowers begin to close, and this
/// long before the room goes on without the camera, in seconds.
const FROZEN: f32 = 4.0;
const GIVEN_UP: f32 = 30.0;
/// How fast a lamp moves when it is no longer held still, in 540-line pixels a second.
const CARRIED: f32 = 140.0;
/// How long a big moment holds every flower open before they let go, in seconds.
const HOLDS: f32 = 0.75;
/// How many flowers a big moment opens at least.
const MOMENT: usize = 110;
/// How long after the last beat the music is over, in seconds.
const MUSIC_KEEPS: f32 = 2.0;

/// One lamp, followed from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
struct Held {
    here: bool,
    at: [f32; 2],
    /// How it moves, in pixels a second, over a fifth of a second.
    drift: [f32; 2],
    still: f32,
    pulled: bool,
    shaken: bool,
}

/// The effect. Everything it keeps is made once, for one size of picture.
#[derive(Debug, Clone)]
pub struct Stillness {
    size: (u32, u32),
    watch: Watch,
    /// Where each person last moved, in pixels, and how long ago.
    swept: [([f32; 2], f32); PEOPLE],
    lamps: [Held; MAX_LAMPS],
    garden: Garden,
    /// Who had flowers of their own a frame ago.
    known: [bool; OWNERS],
    moments: BigMoments,
    /// Somebody asked for the big moment and it has not come yet.
    wanted: bool,
    /// How long ago the last one came, and how far into one we are.
    since: f32,
    moment: Option<f32>,
    frozen: f32,
    empty: f32,
    on_beat: bool,
    since_beat: f32,
    clock: f64,
    /// Seconds moved on since the last picture.
    passed: f32,
    glow: Afterglow,
    /// Whose turn it is to light the edges beside it.
    next: usize,
    bloom: Bloom,
}

/// `v` as a step in seconds: never negative, never a jump.
fn seconds(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 0.25)
    } else {
        0.0
    }
}

impl Stillness {
    /// A garden for a picture the size of `fields`; the same seed grows the same one.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        Self {
            size: (fields.width, fields.height),
            watch: Watch::new(),
            swept: [([0.0; 2], f32::INFINITY); PEOPLE],
            lamps: [Held::default(); MAX_LAMPS],
            garden: Garden::new(fields, seed),
            known: [false; OWNERS],
            moments: BigMoments::new(seed ^ 0xB100_0550, 45.0, 70.0),
            wanted: false,
            since: f32::INFINITY,
            moment: None,
            frozen: 0.0,
            empty: 0.0,
            on_beat: false,
            since_beat: f32::INFINITY,
            clock: 0.0,
            passed: 0.0,
            glow: Afterglow::new(fields.width, fields.height),
            next: 0,
            bloom: Bloom::default(),
        }
    }

    /// How many flowers there are now.
    #[must_use]
    pub fn flowers(&self) -> usize {
        self.garden.flowers.len()
    }

    /// How many petals are loose now.
    #[must_use]
    pub fn petals(&self) -> usize {
        self.garden.petals.len()
    }

    /// Moves the garden on: `dt` seconds of its own time, `real` seconds of the room's (what
    /// decides whether somebody moves). `sight` says what the people in `drive` are worth.
    pub fn step(&mut self, drive: &Drive<'_>, sight: Sight, real: f32, dt: f32) {
        let (w, h) = self.size;
        if w == 0 || h == 0 || (drive.fields.width, drive.fields.height) != self.size {
            return;
        }
        let (real, dt) = (seconds(real), seconds(dt));
        self.clock += f64::from(dt);
        self.passed += dt;
        let sight = self.look(drive, sight, real, dt);
        self.feel_lamps(drive, real, dt);
        let beat = self.hear(drive, dt);
        let mut growers = [Grower::default(); OWNERS];
        let n = self.growers(drive, sight, &mut growers);
        let growers = &growers[..n];
        let bed = Bed {
            fields: drive.fields,
            watch: &self.watch,
            respect_clutter: drive.respect_clutter,
        };
        let alone = growers.iter().all(|g| g.owner == ROOM);
        if beat && alone && sight == Sight::Blind {
            // The beat opens two or three; a full garden gives one up for them.
            self.garden.owe(ROOM, 2.0 + share(drive.audio));
            if self.garden.count(ROOM) >= OWN {
                self.garden.shed(ROOM);
            }
        }
        if self.moment.is_none() {
            for g in growers {
                self.garden.grow(g, &bed, dt);
            }
        }
        // Asked for by somebody, or by itself while the garden is the room's own.
        let due = self.moments.step(dt, drive.hit().min(1.0));
        self.wanted |= drive.hit() > 1.0;
        self.since += dt;
        let own = due && alone && sight == Sight::Blind;
        if (self.wanted || own) && self.since >= CALL_REST && self.moment.is_none() {
            (self.wanted, self.since, self.moment) = (false, 0.0, Some(0.0));
            self.garden.fill(growers, &bed, MOMENT);
        }
        let over = self.moment.as_mut().is_some_and(|age| {
            *age += dt;
            *age > HOLDS
        });
        if over {
            self.moment = None;
            self.garden.let_all_go();
        }
        let closed = smooth(FROZEN, FROZEN + 8.0, self.frozen);
        self.garden.step(dt, closed, self.moment.is_some());
    }

    /// Finds the people and what they moved into; what the camera is good for now.
    fn look(&mut self, drive: &Drive<'_>, sight: Sight, real: f32, dt: f32) -> Sight {
        let sight = match sight {
            Sight::Frozen => {
                self.frozen += real;
                if self.frozen > GIVEN_UP {
                    Sight::Blind
                } else {
                    Sight::Frozen
                }
            }
            other => {
                self.frozen = 0.0;
                other
            }
        };
        match sight {
            Sight::Blind => self.watch.clear(),
            Sight::Frozen => self.watch.hold(),
            Sight::Live => self.watch.see(drive.people, real, dt),
        }
        self.empty = if sight == Sight::Live && self.watch.count() == 0 {
            self.empty + dt
        } else {
            0.0
        };
        for (_, age) in &mut self.swept {
            *age += real;
        }
        let px = self.garden.px;
        for (who, m) in self.watch.moves() {
            let at = [m.at[0] * self.size.0 as f32, m.at[1] * self.size.1 as f32];
            let (was, age) = self.swept[who];
            let way = [at[0] - was[0], at[1] - was[1]];
            let far = way[0].hypot(way[1]);
            let way = if age < 0.4 && far > px {
                [way[0] / far, way[1] / far]
            } else {
                [0.0, -0.6]
            };
            self.swept[who] = (at, 0.0);
            // A hand takes what is round it, somebody walking all they pass.
            let reach = (70.0 + 3.2 * m.cells.min(160) as f32) * px;
            let force = (0.4 + m.cells as f32 / 30.0).min(1.0);
            self.garden.blow(at, way, (reach, force), None);
        }
        sight
    }

    /// Follows the lamps: which are held still, and which are carried, shaken or pulled.
    fn feel_lamps(&mut self, drive: &Drive<'_>, real: f32, dt: f32) {
        let px = self.garden.px;
        let mut seen = [false; MAX_LAMPS];
        for lamp in drive.lamps.iter() {
            let i = usize::from(lamp.number) % MAX_LAMPS;
            seen[i] = true;
            let held = &mut self.lamps[i];
            if !held.here {
                *held = Held {
                    here: true,
                    at: lamp.pos,
                    ..Held::default()
                };
            }
            if real > 0.0 {
                let k = ease(real, 0.2);
                for (c, drift) in held.drift.iter_mut().enumerate() {
                    *drift += ((lamp.pos[c] - held.at[c]) / real - *drift) * k;
                }
            }
            held.at = lamp.pos;
            let fast = held.drift[0].hypot(held.drift[1]);
            if fast > CARRIED * px {
                held.still = 0.0;
                let way = [held.drift[0] / fast, held.drift[1] / fast];
                self.garden.blow(lamp.pos, way, (95.0 * px, 0.9), None);
            } else {
                held.still += dt;
            }
            let (pulled, shaken) = (lamp.trigger > 0.7, lamp.shake > 0.7);
            for (now, before, reach) in [(pulled, held.pulled, 300.0), (shaken, held.shaken, 440.0)]
            {
                if now && !before {
                    held.still = 0.0;
                    let own = Some(LAMPS_FROM + i);
                    self.garden.blow(lamp.pos, [0.0; 2], (reach * px, 1.0), own);
                }
            }
            (held.pulled, held.shaken) = (pulled, shaken);
        }
        for (held, seen) in self.lamps.iter_mut().zip(seen) {
            held.here &= seen;
        }
    }

    /// Follows the music: true on the frame a beat lands.
    fn hear(&mut self, drive: &Drive<'_>, dt: f32) -> bool {
        self.since_beat += dt;
        // A call is no beat of the music.
        let over = if drive.hit() > 1.0 {
            self.on_beat
        } else {
            drive.hit() > 0.6
        };
        let beat = over && !self.on_beat;
        self.on_beat = over;
        if beat {
            self.since_beat = 0.0;
        }
        beat
    }

    /// Who flowers grow round now, into `all`; how many there are. What those who left had is
    /// the room's from here on.
    fn growers(&mut self, drive: &Drive<'_>, sight: Sight, all: &mut [Grower; OWNERS]) -> usize {
        let mut n = 0;
        let mut add = |g: Grower| {
            all[n] = g;
            n += 1;
        };
        let lamps = self.lamps.iter().filter(|l| l.here).count();
        let each = SHARED / (self.watch.count() + lamps).max(1);
        // How full the show wants it: the garden as designed at three quarters.
        let full = (0.4 + 0.8 * drive.strength()).min(1.0);
        let round = |still: f32| {
            let most = ((14.0 + still * 9.0) * full) as usize;
            let rate = if still < 0.45 || sight == Sight::Frozen {
                0.0
            } else {
                5.0 + (still * 0.7).min(8.0)
            };
            (most.min(each), rate)
        };
        let mut known = [false; OWNERS];
        for (i, turn) in TURNS.into_iter().enumerate() {
            let Some(still) = self.watch.still(i) else {
                continue;
            };
            known[i] = true;
            let (most, rate) = round(still);
            add(Grower {
                owner: i,
                still,
                turn,
                most,
                rate,
                open: 1.0,
                ..Grower::default()
            });
        }
        for lamp in drive.lamps.iter() {
            let i = usize::from(lamp.number) % MAX_LAMPS;
            if std::mem::replace(&mut known[LAMPS_FROM + i], true) {
                continue;
            }
            let still = self.lamps[i].still;
            let (most, rate) = round(still);
            // A light bar that is off grows the show's own colour.
            let lit = lamp.rgb.iter().copied().fold(0.0, f32::max) > 0.08;
            add(Grower {
                owner: LAMPS_FROM + i,
                at: lamp.pos,
                still,
                lamp: lit.then_some(lamp.rgb),
                most,
                rate,
                open: 1.0,
                ..Grower::default()
            });
        }
        let alone = !known.contains(&true);
        let (most, rate, open) = match sight {
            Sight::Frozen => (BUDS, 0.0, BUD),
            Sight::Live if self.empty < EMPTY => (BUDS, 2.0, BUD),
            Sight::Live => (EMPTY_GROWS, 0.7, 1.0),
            Sight::Blind => {
                let quiet = if self.since_beat < MUSIC_KEEPS {
                    // In step with the music: most in its quiet parts.
                    0.2 + 0.6 * (1.0 - share(drive.audio))
                } else {
                    0.9
                };
                let few = self.garden.count(ROOM) < 14;
                (OWN, if few { 5.0 } else { quiet }, 1.0)
            }
        };
        if alone {
            add(Grower {
                owner: ROOM,
                still: 8.0,
                most: (most as f32 * full) as usize,
                rate,
                open,
                ..Grower::default()
            });
        }
        for (owner, (was, is)) in self.known.into_iter().zip(known).enumerate() {
            if was && !is {
                self.garden.leave(owner);
            }
        }
        self.known = known;
        n
    }

    /// Draws it into `out` in `color`, as straight RGBA on transparent black.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        let (w, h) = self.size;
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let (rgb, alpha) = light::split(color);
        self.light_edges(drive.fields, rgb);
        self.glow.draw(out);
        let beat = 0.07 * (-self.since_beat * 5.0).exp() * share(drive.hit());
        let burst = self.moment.map_or(0.0, |age| 0.3 * smooth(0.0, 0.35, age));
        for f in &self.garden.flowers {
            self.draw_flower(out, f, rgb, 1.0 + burst + beat, beat);
        }
        for p in &self.garden.petals {
            Self::draw_petal(out, p, rgb);
        }
        self.dim(out, alpha * (0.3 + 0.7 * drive.strength()));
        self.bloom.finish(out, 1.0);
        super::wonder_kit::cap_out_rgb(out);
    }

    /// The colours `dye` has in a show whose tint is `rgb`.
    fn dyed(dye: garden::Dye, rgb: [f32; 3]) -> Colours {
        // A lamp's flowers stay close to its colour: that is how it is known.
        let spread = if dye.lamp.is_some() { 0.35 } else { 1.0 };
        let own = dye.lamp.unwrap_or(rgb);
        colours(own, dye.turn, dye.shade, spread, dye.paler)
    }

    /// The flowers throw their light on the real edges beside them, a few flowers a frame.
    fn light_edges(&mut self, fields: &RoomFields, rgb: [f32; 3]) {
        self.glow.fade(std::mem::take(&mut self.passed), 5.0);
        let n = self.garden.flowers.len();
        for _ in 0..n.min(8) {
            self.next = (self.next + 1) % n;
            let f = self.garden.flowers[self.next];
            let [r, g, b] = Self::dyed(f.dye, rgb).mid;
            let (reach, light) = (f.radius * 3.2, [r, g, b, 0.75 * share(f.open)]);
            light_edges_near(
                &mut self.glow,
                &crate::room_fx::fx_kit::RoomEdges::new(fields),
                f.at,
                light,
                reach,
                reach * 0.42,
            );
        }
    }

    /// Where something that sways `rate` radians a second is in its sway.
    fn sway(&self, rate: f64) -> f32 {
        (self.clock * rate).rem_euclid(TAU) as f32
    }

    fn draw_flower(&self, out: &mut Rgba, f: &Flower, rgb: [f32; 3], bright: f32, beat: f32) {
        let far = f.radius / 14.0;
        let at = [
            f.at[0] + (self.sway(0.9) + f.phase).sin() * far,
            f.at[1] + 0.5 * (self.sway(0.7) + f.phase * 1.7).cos() * far,
        ];
        // A bud swells out of nothing, then opens.
        let size = smooth(-0.01, 0.1, f.open) * (0.28 + 0.72 * smooth(0.0, 0.9, f.open));
        let radius = f.radius * size * (1.0 + 0.6 * beat);
        let gain = 0.72 + 0.28 * f.depth;
        let all = Blossoms::get();
        if f.open > 0.12 {
            for i in 0..f.leaves {
                let turn = f.leaf_turn + i as f32 * 2.2;
                let (s, c) = turn.sin_cos();
                let how = Laid {
                    at: [at[0] + c * radius * 0.92, at[1] + s * radius * 0.92],
                    radius: radius * 0.6,
                    turn,
                    gain: 0.72 * gain,
                    shadow: 0.25,
                    flat: 1.0,
                    solid: 1.0,
                };
                lay(out, all.leaf(i, how.radius * 2.0), &how, &LEAF);
            }
        }
        let how = Laid {
            at,
            radius,
            turn: f.turn + 0.06 * (self.sway(0.8) + f.phase).sin(),
            gain: gain * bright,
            shadow: 0.5,
            flat: 1.0,
            solid: 1.0,
        };
        let dyed = Self::dyed(f.dye, rgb);
        let (picture, next) = all.flower(f.kind, f.open, f.lean, radius * 2.0);
        lay(out, picture, &how, &dyed);
        if let Some((picture, solid)) = next {
            let how = Laid {
                shadow: 0.0,
                solid,
                ..how
            };
            lay(out, picture, &how, &dyed);
        }
    }

    fn draw_petal(out: &mut Rgba, p: &Petal, rgb: [f32; 3]) {
        let gone = p.lies.map_or(0.0, |l| smooth(p.stays, p.stays + FADES, l));
        // One that lies is flat on the ledge, and gets smaller as it goes.
        let how = Laid {
            at: p.at,
            radius: p.radius * (1.0 - gone),
            turn: if p.lies.is_some() {
                p.turn.sin() * 0.3
            } else {
                p.turn
            },
            gain: 0.7 + 0.4 * p.depth,
            shadow: 0.0,
            flat: if p.lies.is_some() { 0.45 } else { 1.0 },
            solid: 1.0,
        };
        let picture = Blossoms::get().loose(p.tumble.sin() * 0.5 + 0.5, how.radius * 2.0);
        lay(out, picture, &how, &Self::dyed(p.dye, rgb));
    }

    /// Takes the whole picture down to `strength`, and the light off the people in it.
    fn dim(&self, out: &mut Rgba, strength: f32) {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let anybody = self.watch.count() > 0;
        for (i, px) in out.data.chunks_exact_mut(4).enumerate() {
            if px[3] == 0 {
                continue;
            }
            let mut keep = strength;
            if anybody {
                let at = [
                    ((i % w) as f32 + 0.5) / w as f32,
                    ((i / w) as f32 + 0.5) / h as f32,
                ];
                keep *= 1.0 - 0.97 * smooth(0.4, 0.85, self.watch.covered(at));
            }
            for c in px {
                *c = (f32::from(*c) * keep + 0.5) as u8;
            }
        }
    }

    /// What its pools have room for: the same from the first frame to the last.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.garden.capacity()
            + self.watch.capacity()
            + self.glow.capacity()
            + self.bloom.capacity()
    }

    /// The most flowers it ever has.
    pub const MOST_FLOWERS: usize = FLOWERS;
    /// The most loose petals it ever has.
    pub const MOST_PETALS: usize = garden::PETALS;
}

#[cfg(test)]
mod tests;
