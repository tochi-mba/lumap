//! The room comes apart: the real room is drawn as thousands of points of light exactly on
//! top of itself; they let go, swirl, are gathered into a shape that bursts, and every one of
//! them falls back onto the place it came from, to the pixel.
//!
//! Where the points live is chosen once from the photo of the wall (`points`), what happens
//! when is the story (`story`), how they move is `motion` and how they look is `draw`. It
//! moves in ticks of a thirtieth of a second and draws between two of them, so the same
//! clock always gives the same frame whatever the pace of the frames.

#![allow(clippy::float_cmp)]
mod draw;
mod motion;
mod points;
mod story;

use super::fx_kit::{ease_out, swell};
use super::nature::{apply_clutter_mask, share};
use super::{LightDrive as Drive, MAX_LAMPS};
use crate::image::Rgba;
use crate::physics::rng::mix;
use crate::room_fields::RoomFields;
use draw::{Dot, Light};
use motion::{Tick, World};
use points::{Point, State};
use story::{Act, Plan, Story, Way};

/// The most points there are.
pub const MOST_POINTS: usize = 40_000;
/// The fewest a person can ask for.
const LEAST_POINTS: usize = 3_000;
/// Seconds a tick takes.
const TICK: f32 = 1.0 / 30.0;
/// The most ticks one frame catches up on.
const CATCH_UP: u32 = 5;
/// How long the version after a scan lasts, in seconds.
pub const SHORT_SECONDS: f32 = 6.0;
/// How long after a beat music is still taken to play, in seconds.
const MUSIC_KEEPS: f32 = 2.0;

/// What a person can set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApartLook {
    /// How wild the flow is, 0 to 1.
    pub wild: f32,
    /// How many points, 0 (a few thousand) to 1 ([`MOST_POINTS`]).
    pub amount: f32,
    /// The room's own colours; else the tint and `second`.
    pub own_colours: bool,
    /// The second of two chosen colours.
    pub second: [f32; 3],
    /// How long the room stays apart, in seconds.
    pub apart: f32,
}

impl Default for ApartLook {
    fn default() -> Self {
        Self {
            wild: 0.5,
            amount: 0.6,
            own_colours: true,
            second: [1.0, 0.35, 0.75],
            apart: 16.0,
        }
    }
}

/// A line of the room, for the flash: a pixel, and how strong the edge is there.
type Edge = (u32, f32);

/// How the points are looked at in one frame.
struct View {
    /// Seconds into the act, and into the round.
    at: f32,
    now: f32,
    /// A pixel of a 960 by 540 frame, and how wide the smallest dot is.
    unit: f32,
    one: f32,
    count: usize,
    heart: [f32; 2],
    middle: [f32; 2],
    /// Looking round a little: what is out in front slides over what is behind.
    sway: [f32; 2],
    /// How far this frame’s wave of light has travelled.
    wave: f32,
    shiver: f32,
    tint: [f32; 3],
    /// Fewer points are each a little brighter, so the room does not go dark.
    few: f32,
    /// Gathered close they would be one white patch: each gives less, and the shape shows.
    crowd: f32,
}

/// The effect: the points of one room, and where in its story it is.
#[derive(Debug, Clone)]
pub struct RoomApart {
    size: (u32, u32),
    seed: u64,
    points: Vec<Point>,
    edges: Vec<Edge>,
    /// The colours of the air, out of the room's own.
    air: [[f32; 3]; points::AIR],
    /// How much more light they give, by how dark the wall is.
    against: f32,
    world: World,
    story: Story,
    plan: Plan,
    light: Light,
    /// Seconds into the round, at the last tick.
    now: f32,
    /// How far into the next tick the frame is, 0 to 1.
    ahead: f32,
    beat: bool,
    since_beat: f32,
    loud: f32,
    /// The points that landed near each controller lately.
    landed: [f32; MAX_LAMPS],
    /// How far the short version has been played, in seconds.
    played: f32,
    /// Seconds since the last frame was drawn, and whether none was.
    passed: f32,
    fresh: bool,
    /// Latched when somebody presses the big moment (`"Come apart now"` / `E`).
    moment_pending: bool,
}

impl RoomApart {
    /// The points of the room in `fields`, coloured from `photo` (what the projector sees, at
    /// any size). `openings` are the doorways and frames of the room in the frame's pixels
    /// (left, top, right, bottom), which can swallow it. With no photo, a drawn room stands in.
    #[must_use]
    pub fn new(fields: &RoomFields, photo: &Rgba, openings: &[[f32; 4]], seed: u64) -> Self {
        let size = (fields.width, fields.height);
        let points = points::choose(fields, photo, MOST_POINTS, seed);
        let (w, h) = (size.0 as f32, size.1 as f32);
        // The biggest one well inside the picture that is not most of it.
        let door = openings
            .iter()
            .filter(|o| o.iter().all(|v| v.is_finite()))
            .map(|o| {
                (
                    [f32::midpoint(o[0], o[2]), f32::midpoint(o[1], o[3])],
                    o[2] - o[0],
                    o[3] - o[1],
                )
            })
            .filter(|(at, ow, oh)| {
                let inside = at[0] > w * 0.08 && at[0] < w * 0.92 && at[1] > h * 0.08;
                inside && *ow > h * 0.12 && *oh > h * 0.12 && *ow < w * 0.45 && *oh < h * 0.97
            })
            .max_by(|a, b| (a.1 * a.2).total_cmp(&(b.1 * b.2)))
            .map(|(at, ow, oh)| (at, ow.min(oh) / 2.0));
        let n = size.0 as usize * size.1 as usize;
        let edges = if fields.edge_dt.data.len() == n {
            let near = fields.edge_dt.data.iter().enumerate();
            near.filter(|(_, d)| **d < 1.5)
                .map(|(i, d)| (i as u32, 1.0 - d * 0.55))
                .collect()
        } else {
            Vec::new()
        };
        let air = points::air_colours(&points);
        let mut out = Self {
            size,
            air,
            against: points::against(photo),
            passed: 0.0,
            fresh: true,
            moment_pending: false,
            seed,
            points,
            edges,
            world: World::new(size, &fields.anchors.ledges, door),
            story: Story::new(seed),
            plan: Plan::whole(16.0),
            light: Light::new(size.0, size.1),
            now: 0.0,
            ahead: 0.0,
            beat: false,
            since_beat: 1.0e6,
            loud: 0.0,
            landed: [0.0; MAX_LAMPS],
            played: f32::INFINITY,
        };
        out.begin();
        out
    }

    /// Back to the first tick, every point home.
    fn begin(&mut self) {
        self.story = Story::new(self.seed);
        self.fresh = true;
        self.moment_pending = false;
        (self.now, self.ahead, self.since_beat) = (0.0, 0.0, 1.0e6);
        for p in &mut self.points {
            p.p = [p.home[0], p.home[1], 0.0];
            (p.was, p.v, p.state) = (p.p, [0.0; 3], State::Home);
            (p.spark, p.lent_by, p.aired) = (0.0, 0.0, 0.0);
        }
    }

    /// How many points `amount` asks for.
    fn count(&self, amount: f32) -> usize {
        let more = (MOST_POINTS - LEAST_POINTS) as f32 * share(amount);
        (LEAST_POINTS + more as usize).min(self.points.len())
    }

    /// Switches the 2 s way-in / way-out envelope without jumping.
    pub fn set_active(&mut self, active: bool) {
        self.light.set_active(active);
    }

    /// Instant bypass for Blackout: drops the output to dark immediately.
    pub fn cut_black(&mut self) {
        self.light.cut_black();
    }

    /// Moves on by `drive.dt` and draws the frame into `out`.
    pub fn render(
        &mut self,
        out: &mut Rgba,
        fields: &RoomFields,
        drive: &Drive<'_>,
        look: &ApartLook,
    ) {
        self.plan = Plan::whole(look.apart);
        self.step(drive.step(), drive, look);
        self.draw(out, drive, look);
        apply_clutter_mask(out, fields, drive.respect_clutter);
    }

    /// The version for the moment after a scan, about [`SHORT_SECONDS`] long: the room is
    /// traced, comes off the wall, turns once and lands. `progress` is how far through it is, 0
    /// to 1, and may skip ahead or start again; at 1 every point is home and stays lit. `lamps`
    /// are the controllers in the frame's pixels. The same progress in the same steps gives the
    /// same frame. It takes the room's own colours, and leaves the clutter dark.
    pub fn short(
        &mut self,
        out: &mut Rgba,
        fields: &RoomFields,
        progress: f32,
        lamps: &super::Lamps,
    ) {
        let to = share(progress) * SHORT_SECONDS;
        if to < self.played {
            self.begin();
            self.played = 0.0;
        }
        self.plan = Plan::SHORT;
        let look = ApartLook {
            wild: 0.6,
            ..ApartLook::default()
        };
        let drive = Drive {
            intensity: 0.9,
            lamps: *lamps,
            ..Drive::default()
        };
        // A jump ahead is played through, so it lands where it would have.
        while self.played < to {
            let dt = (to - self.played).min(TICK);
            self.step(dt, &drive, &look);
            self.played += dt;
            if dt < TICK {
                break;
            }
        }
        self.draw(out, &drive, &look);
        apply_clutter_mask(out, fields, true);
    }

    /// The controllers a crowd of points has just landed round, a bit each by its number, and
    /// forgets them: what their rumble answers to.
    pub fn take_landings(&mut self) -> u32 {
        let crowd = self.points.len() as f32 * 0.012;
        let mut out = 0;
        for (i, n) in self.landed.iter_mut().enumerate() {
            if *n > crowd {
                out |= 1 << i;
                *n = 0.0;
            }
        }
        out
    }

    /// The pixels the last frame wrote and the bytes it all takes: what it costs, whatever
    /// the clock says.
    #[must_use]
    pub fn cost(&self) -> (usize, usize) {
        let points = self.points.capacity() * size_of::<Point>();
        let edges = self.edges.capacity() * size_of::<Edge>();
        (self.light.touched, points + edges + self.light.holds())
    }

    /// How many points are off their place, and the furthest any is, in pixels.
    #[must_use]
    pub fn astray(&self) -> (usize, f32) {
        self.points.iter().fold((0, 0.0), |(n, far), p| {
            let d = (p.p[0] - p.home[0]).hypot(p.p[1] - p.home[1]) + p.p[2].abs();
            (n + usize::from(d > 0.0), d.max(far))
        })
    }

    fn step(&mut self, dt: f32, drive: &Drive<'_>, look: &ApartLook) {
        if drive.raw_beat > 1.0 {
            self.moment_pending = true;
        }
        self.passed += dt;
        let due = self.ahead + dt / TICK;
        let ticks = (due.floor().max(0.0) as u32).min(CATCH_UP);
        self.ahead = share(due - due.floor());
        for _ in 0..ticks {
            self.tick(drive, look);
        }
    }

    fn tick(&mut self, drive: &Drive<'_>, look: &ApartLook) {
        let over = drive.hit() > 0.6;
        let beat = over && !self.beat;
        self.beat = over;
        self.since_beat = if beat { 0.0 } else { self.since_beat + TICK };
        self.loud += (share(drive.audio) - self.loud) * 0.25;
        self.now += TICK;
        let home = self.points.iter().all(|p| p.state == State::Home);
        let ground = (self.world.door.is_some(), self.world.has_shelves());
        let music = self.since_beat < MUSIC_KEEPS;
        let called = std::mem::take(&mut self.moment_pending);
        if (called && self.story.trigger_moment())
            || self.story.step(&self.plan, TICK, beat, music, home, ground)
        {
            self.turn_the_page(look);
        }
        let tick = Tick {
            now: self.now,
            dt: TICK,
            wild: share(look.wild),
            loud: self.loud,
            kick: if beat {
                0.25 + 0.9 * share(drive.audio)
            } else {
                0.0
            },
            people: drive.people_at(self.size.0, self.size.1),
            hold: (self.plan.apart * 0.3).clamp(1.8, 5.5),
        };
        self.world.hear(&drive.lamps);
        self.world.turn(&self.story, &tick);
        for p in &mut self.points {
            self.world.carry(p, &self.story, &tick);
        }
        let numbers = drive.lamps.iter().map(|l| usize::from(l.number));
        for (number, n) in numbers.zip(self.world.landed) {
            let kept = &mut self.landed[number % MAX_LAMPS];
            *kept = *kept * 0.85 + n as f32;
        }
    }

    /// What a new act begins with.
    fn turn_the_page(&mut self, look: &ApartLook) {
        match self.story.act {
            Act::Trace => {
                // The round's own clock starts again, so it never grows.
                for p in &mut self.points {
                    p.when -= self.now;
                }
                self.now = 0.0;
            }
            Act::Leave => {
                for p in &mut self.points {
                    p.when = self.now + self.world.leaves(p, &self.story) * self.plan.leave;
                    p.state = match p.state {
                        State::Home | State::Back => State::Waiting,
                        _ => State::Out,
                    };
                    if p.state == State::Waiting {
                        p.p = [p.home[0], p.home[1], 0.0];
                    }
                }
            }
            Act::Burst => self
                .world
                .burst(&mut self.points, &self.story, share(look.wild)),
            Act::Home => {
                for p in &mut self.points {
                    // The far wall first, then what stands in front of it.
                    let order = 0.55 * p.near + 0.45 * p.dice[1];
                    if matches!(p.state, State::Out | State::Taken | State::Waiting) {
                        p.when = self.now + order * self.plan.home;
                        p.takes = self.plan.flight * (0.6 + 0.4 * p.dice[0]);
                        p.state = State::Out;
                    }
                }
            }
            _ => {}
        }
    }

    /// How bright a point at home is at `d` pixels from the heart of the round, on this act.
    fn glow(&self, d: f32, at: f32, wave: f32) -> f32 {
        const STILL: f32 = 0.8;
        const LOW: f32 = 0.22;
        let far = self.size.0 as f32;
        match self.story.act {
            Act::Trace => {
                let low = if self.story.round == 0 { 0.0 } else { LOW };
                let r = far * 1.1 * wave;
                let offset = (d - r).abs() / (far * 0.035);
                let crest = if offset < 3.0 {
                    (-offset.powi(2)).exp()
                } else {
                    0.0
                };
                low + (STILL - low) * share((r - d) / (far * 0.05)) + 1.3 * crest
            }
            Act::Lock => {
                let r = far * 1.2 * wave;
                let since = share((r - d) / (far * 0.03)) * (-(at * 1.5)).exp();
                STILL + 2.2 * since
            }
            Act::Rest => {
                let left = self.plan.rest - at;
                LOW + (STILL - LOW) * share(left / 1.5)
            }
            _ => STILL,
        }
    }

    /// How the points are looked at in this frame.
    fn view(&self, drive: &Drive<'_>, look: &ApartLook) -> View {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let at = self.story.at + self.ahead * TICK;
        let now = self.now + self.ahead * TICK;
        let unit = (h / 540.0).max(0.35);
        let count = self.count(look.amount);
        View {
            at,
            now,
            unit,
            one: (0.62 * unit).max(0.46),
            count,
            heart: [self.story.heart[0] * w, self.story.heart[1] * h],
            middle: match (self.story.way, self.world.door) {
                (Way::Swallow, Some((door, _))) => door,
                _ => [w * 0.5, h * 0.5],
            },
            sway: [
                (now * 0.37).sin() * h * 0.07,
                (now * 0.29).cos() * h * 0.035,
            ],
            wave: match self.story.act {
                Act::Trace => share(at / self.plan.trace).powf(1.3),
                Act::Lock => ease_out(at / 1.1),
                _ => 0.0,
            },
            shiver: if self.story.act == Act::Shiver {
                unit * 1.6 * share(at / self.plan.shiver).powi(2)
            } else {
                0.0
            },
            tint: [drive.color[0], drive.color[1], drive.color[2]].map(share),
            few: (MOST_POINTS as f32 / count.max(1) as f32).powf(0.35) * self.against,
            crowd: match self.story.act {
                Act::Gather => 1.0 - 0.52 * share(at),
                Act::Burst => 0.48 + 0.52 * share(at / 0.8),
                _ => 1.0,
            },
        }
    }

    /// The colour of point `p`: its own place's, the air's, or that of who holds it.
    fn colour(&self, p: &Point, view: &View, look: &ApartLook) -> [f32; 3] {
        let blend =
            |a: [f32; 3], b: [f32; 3], k: f32| std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k);
        let mut rgb: [f32; 3] = if look.own_colours {
            p.rgb
        } else {
            blend(view.tint, look.second, p.tone)
        };
        if p.aired > 0.01 {
            let in_air = if look.own_colours {
                self.air[((p.air * points::AIR as f32) as usize).min(points::AIR - 1)]
            } else {
                blend(view.tint, look.second, p.air)
            };
            rgb = blend(rgb, in_air, p.aired * 0.85);
        }
        if p.lent_by > 0.01 {
            // Not one flat colour: some burn nearly white, some keep a little of their own.
            let hot = 0.45 * p.dice[0].powi(3);
            rgb = blend(
                rgb,
                p.lent.map(|c| c + (1.0 - c) * hot),
                p.lent_by.min(0.88),
            );
        }
        rgb
    }

    /// The dot of a point on its own place.
    fn at_home(&self, p: &Point, view: &View, wink: f32) -> Dot {
        let d = (p.home[0] - view.heart[0]).hypot(p.home[1] - view.heart[1]);
        let mut bright = self.glow(d, view.at, view.wave) * wink + 1.4 * p.spark;
        let mut at = p.home;
        if view.shiver > 0.0 {
            let fast = view.now * 46.0 + p.dice[0] * 60.0;
            at[0] += fast.sin() * view.shiver * (0.3 + p.near);
            at[1] += (fast * 1.3).cos() * view.shiver * (0.3 + p.near);
            bright *= 1.0 + 0.4 * (fast * 0.5).sin();
        }
        Dot {
            at,
            came: [0.0; 2],
            rgb: [0.0; 3],
            bright: bright * p.lum * view.few,
            wide: view.one * p.size,
        }
    }

    /// The dot of a point in the air.
    fn in_air(&self, p: &Point, view: &View, wink: f32) -> Dot {
        let k = self.ahead;
        let z = p.was[2] + (p.p[2] - p.was[2]) * k;
        let near = 1.0 / (1.0 - z * 0.4);
        let at = std::array::from_fn(|i| {
            let v = p.was[i] + (p.p[i] - p.was[i]) * k;
            view.middle[i] + (v - view.middle[i] + view.sway[i] * z) * near
        });
        // Out of focus as it leaves the wall, its light spread over the wider dot.
        let soft = near * (1.0 + 0.75 * z.max(0.0) + 0.12 * (-z).max(0.0));
        let one = view.one * p.size;
        let wide = (one * soft).min(view.unit * 7.0);
        let thin = (one / wide).powf(1.15) * view.few * view.crowd;
        Dot {
            at,
            came: [(p.p[0] - p.was[0]) * near, (p.p[1] - p.was[1]) * near],
            rgb: [0.0; 3],
            bright: (1.5 + 0.9 * self.loud + 1.2 * p.spark) * wink * p.lum.max(0.6) * thin,
            wide,
        }
    }

    fn draw(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &ApartLook) {
        self.light.begin(self.passed, self.fresh);
        (self.passed, self.fresh) = (0.0, false);
        let view = self.view(drive, look);
        for p in &self.points[..view.count] {
            let still = matches!(p.state, State::Home | State::Waiting) && p.was == p.p;
            let slow = view.now * (1.5 + 3.0 * p.dice[1]) + p.dice[0] * 40.0;
            let wink = 0.82 + 0.18 * slow.sin();
            let dot = if still {
                self.at_home(p, &view, wink)
            } else {
                self.in_air(p, &view, wink)
            };
            let rgb = self.colour(p, &view, look);
            self.light.dot(&Dot { rgb, ..dot });
        }
        self.flashes(view.heart, view.middle, view.at);
        let glow = 0.75 + 0.5 * self.loud;
        self.light.finish(out, drive.strength(), glow);
    }

    /// The light that is not points: the edges when the room locks, and the burst.
    fn flashes(&mut self, heart: [f32; 2], middle: [f32; 2], at: f32) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let ahead = self.ahead * TICK;
        let flash = swell(self.story.since_burst + ahead, 0.03, 0.28);
        if flash > 0.01 {
            let r = w * 0.5 * ease_out((self.story.since_burst + ahead) / 0.9);
            let rgb = [0.75, 0.85, 1.0].map(|c| c * flash * 0.6);
            self.light.ring(middle, r, h * 0.12, rgb, 0.35);
        }
        if self.story.act != Act::Lock {
            return;
        }
        let r = w * 1.2 * ease_out(at / 1.1);
        let fade = (-at * 1.7).exp();
        let across = self.size.0 as usize;
        for (i, k) in &self.edges {
            let i = *i as usize;
            let d = ((i % across) as f32 - heart[0]).hypot((i / across) as f32 - heart[1]);
            let lit = share((r - d) / (w * 0.03)) * fade * k * 1.5;
            if lit > 0.01 {
                self.light.add(i, [lit, lit * 0.93, lit * 0.8]);
            }
        }
        // The wall itself, for a breath: the real room is there again.
        self.light
            .ring(heart, r, h * 0.1, [0.2, 0.18, 0.15].map(|c| c * fade), 0.6);
    }
}

/// A seed for the room on this projector: the same room always tells the same first story.
#[must_use]
pub fn room_seed(name: &str) -> u64 {
    name.bytes().fold(0x0A9A_47ED, |s, b| mix(s ^ u64::from(b)))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
