//! Shadow portals ("Abyssal shadow leaks"): the rims of the projector's cast shadows (where
//! its light never reached, behind whatever stands in front of the wall) burn with a moving
//! plasma of deep violet and cold teal that leaks into the shadow, and embers rise off them.
//!
//! A scan that found no cast shadows lends the rims of its depth steps instead, and one with
//! neither the edges it found. While the show lets the camera add to it, the borders of the
//! shadows people cast burn too, and shed embers of their own (read from a mask steadied over
//! time, so the outline round someone standing still does not fizz with the camera's noise).

use super::fx_kit::SteadyMask;
use super::light_kit::{abyss, allowed, fits, tinted, unit, Drive, Rng};
use crate::image::{Gray, Rgba};
use crate::paint::light;
use crate::room_fields::{distance, RoomFields};
use lumap_core::geom::Vec2;

/// The most embers in the air in a frame of 640 by 360; fewer in a smaller one.
const MOST_EMBERS: usize = 750;
/// The fewest embers a frame of any size may hold.
const LEAST_EMBERS: usize = 32;
/// The longest an ember lives, in seconds.
pub const EMBER_LIFE: f32 = 2.4;
/// The fastest an ember rises, as a share of the frame's shorter side a second.
pub const EMBER_RISE: f32 = 0.3;
/// How far an ember sways side to side, at most, in pixels.
pub const EMBER_SWAY: f32 = 3.0;

/// How fast each of the plasma's four waves runs, in radians a second.
const PLASMA_PACE: [f64; 4] = [1.7, 1.3, 0.9, 2.1];

/// The angle `a` wrapped into one turn, as an `f32`.
fn turn(a: f64) -> f32 {
    a.rem_euclid(std::f64::consts::TAU) as f32
}

/// What the rims are made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rims {
    /// The rims of the projector's cast shadows.
    Shadows,
    /// The rims of the depth steps, with no cast shadows.
    Steps,
    /// The scan's edges, with neither.
    Edges,
    /// Nothing at all.
    Nothing,
}

#[derive(Debug, Clone, Copy, Default)]
struct Ember {
    x: f32,
    y: f32,
    rise: f32,
    sway: f32,
    phase: f32,
    age: f32,
    life: f32,
}

/// Burning rims and rising embers. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct ShadowPortals {
    width: u32,
    height: u32,
    from: Rims,
    /// Pixels near a rim: index into the frame, how far the rim is, and how much the glow
    /// leaks there (more on the shadow's side).
    band: Vec<(u32, f32, f32)>,
    /// The rim pixels embers rise from.
    rim: Vec<u32>,
    /// People's shadows, steadied over time.
    steady: SteadyMask,
    /// The borders of people's shadows this frame (kept, so finding them never allocates).
    live: Vec<u32>,
    /// The most border pixels `live` keeps.
    live_room: usize,
    embers: Vec<Ember>,
    /// The most embers in the air at once.
    room: usize,
    rng: Rng,
    /// Embers owed to the next frame.
    owed: f32,
}

impl ShadowPortals {
    /// How far the glow reaches from a rim in a frame `short` pixels on its shorter side.
    #[must_use]
    pub fn reach(short: u32) -> f32 {
        (short as f32 * 0.03).max(3.0)
    }

    /// The rims of `fields` (see the module's notes), seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let reach = Self::reach(w.min(h));
        let mut band = Vec::new();
        let mut rim = Vec::new();
        let mut from = Rims::Nothing;
        if fits(fields, w, h) && n > 0 {
            if fields.unreached_edges.data.iter().any(|v| *v > 0.5) {
                from = Rims::Shadows;
                for i in 0..n {
                    let d = fields.unreached_dt.data[i];
                    if d < reach {
                        let leak = if fields.unreached_mask.data[i] > 0.5 {
                            1.0
                        } else {
                            0.45
                        };
                        band.push((i as u32, d, leak));
                    }
                    if fields.unreached_edges.data[i] > 0.5 {
                        rim.push(i as u32);
                    }
                }
            } else {
                let steps = fields.steps_proj.data.iter().any(|v| *v > 0.5);
                let mark = Gray::from_fn(w, h, |x, y| {
                    let i = (y * w + x) as usize;
                    let on = if steps {
                        fields.steps_proj.data[i] > 0.5
                    } else {
                        fields.edge_dt.data[i] < 0.5
                    };
                    if on {
                        255
                    } else {
                        0
                    }
                });
                if mark.data.iter().any(|v| *v > 0) {
                    from = if steps { Rims::Steps } else { Rims::Edges };
                    let dt = distance(&mark).dt;
                    for i in 0..n {
                        if dt.data[i] < reach {
                            band.push((i as u32, dt.data[i], 0.8));
                        }
                        if mark.data[i] > 0 {
                            rim.push(i as u32);
                        }
                    }
                }
            }
        }
        let most = (MOST_EMBERS as f32 * n as f32 / (640.0 * 360.0)).round() as usize;
        let room = most.clamp(LEAST_EMBERS, MOST_EMBERS);
        let live_room = n.min(8192);
        Self {
            width: w,
            height: h,
            from,
            band,
            rim,
            steady: SteadyMask::new(w, h),
            live: Vec::with_capacity(live_room),
            live_room,
            embers: Vec::with_capacity(room),
            room,
            rng: Rng::new(seed),
            owed: 0.0,
        }
    }

    /// What the rims were made from.
    #[must_use]
    pub fn rims(&self) -> Rims {
        self.from
    }

    /// How many embers are in the air.
    #[must_use]
    pub fn ember_count(&self) -> usize {
        self.embers.len()
    }

    /// The most embers this frame size holds.
    #[must_use]
    pub fn ember_room(&self) -> usize {
        self.room
    }

    /// Where every ember is, in pixels.
    pub fn embers(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.embers.iter().map(|e| [e.x, e.y])
    }

    /// The borders of the shadows people cast, as the steadied mask has them, into
    /// `self.live`: the camera's own mask this frame (`None` while the show keeps the camera
    /// out of it) is followed over `dt` real seconds first.
    fn find_live(&mut self, people: Option<&Gray>, dt: f32) {
        self.live.clear();
        let Some(raw) = people else {
            self.steady.clear();
            return;
        };
        let p = self.steady.settle(raw, dt);
        let (w, h) = (p.width as usize, p.height as usize);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if p.data[i] == 0 {
                    continue;
                }
                let open = (x > 0 && p.data[i - 1] == 0)
                    || (x + 1 < w && p.data[i + 1] == 0)
                    || (y > 0 && p.data[i - w] == 0)
                    || (y + 1 < h && p.data[i + w] == 0);
                if open && self.live.len() < self.live_room {
                    self.live.push(i as u32);
                }
            }
        }
    }

    /// The borders of people's shadows the last frame drew, as indexes into the frame.
    #[must_use]
    pub fn live_border(&self) -> &[u32] {
        &self.live
    }

    /// Lets the embers rise and burn out, and new ones rise off the rims.
    fn step_embers(&mut self, drive: &Drive<'_>, dt: f32) {
        let short = self.width.min(self.height) as f32;
        self.embers.retain_mut(|e| {
            e.age += dt;
            e.y -= e.rise * dt;
            e.age < e.life && e.y > -2.0
        });
        let room = self.room;
        let wanted = room as f32 * (0.2 + 0.8 * unit(drive.intensity));
        // Enough a second to keep `wanted` in the air, lives being 1.8 s on average.
        let rate = wanted / 1.8 * (1.0 + unit(drive.audio));
        self.owed += rate * dt;
        let sources = self.rim.len() + self.live.len();
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if sources == 0 || self.embers.len() >= room {
                continue;
            }
            let k = self.rng.below(sources);
            let i = (if k < self.rim.len() {
                self.rim[k]
            } else {
                self.live[k - self.rim.len()]
            }) as usize;
            let w = self.width as usize;
            let ember = Ember {
                x: (i % w) as f32 + 0.5,
                y: (i / w) as f32 + 0.5,
                rise: short * EMBER_RISE * (0.5 + 0.5 * self.rng.unit()),
                sway: EMBER_SWAY * self.rng.unit(),
                phase: self.rng.unit() * std::f32::consts::TAU,
                age: 0.0,
                life: EMBER_LIFE * (0.5 + 0.5 * self.rng.unit()),
            };
            self.embers.push(ember);
        }
        self.owed = self.owed.min(room as f32);
    }

    /// Moves one frame on and draws it into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let dt = drive.step();
        let audio = unit(drive.audio);
        let strength = drive.strength();
        let rgb = drive.rgb();
        let reach = Self::reach(w.min(h));
        let respect = drive.respect_clutter;
        self.find_live(drive.people_at(w, h), drive.people_step());
        // Where each of the plasma's four waves is, each wrapped on its own turn while the
        // clock is still an f64: an f32 clock moves in quarter seconds after a month.
        let [t0, t1, t2, t3] = PLASMA_PACE.map(|pace| turn(drive.clock() * pace));
        let plasma = |x: f32, y: f32| {
            let s = (x * 0.21 + t0).sin()
                + (y * 0.17 - t1).sin()
                + ((x + y) * 0.11 + t2).sin()
                + ((x - y) * 0.13 - t3).sin();
            0.5 + 0.5 * (s * 0.8).sin()
        };
        for &(i, d, leak) in &self.band {
            let (x, y) = (i % w, i / w);
            let p = plasma(x as f32, y as f32);
            let fall = d / (reach * 0.5);
            let glow = (-fall * fall).exp() * leak;
            let a =
                strength * glow * (0.4 + 0.6 * p + 0.3 * audio) * allowed(fields, x, y, respect);
            let colour = tinted(abyss(p), rgb, 0.5);
            light::blend(
                out,
                i64::from(x),
                i64::from(y),
                light::tint(colour, a, (1.0 - d / reach).max(0.0) * 0.5),
            );
        }
        for &i in &self.live {
            let (x, y) = (i % w, i / w);
            let p = plasma(x as f32, y as f32);
            let a = strength * (0.5 + 0.5 * p) * allowed(fields, x, y, respect);
            let colour = tinted(abyss(p), rgb, 0.5);
            light::blend(out, i64::from(x), i64::from(y), light::tint(colour, a, 0.4));
        }
        self.step_embers(drive, dt);
        for e in &self.embers {
            let life = 1.0 - e.age / e.life.max(1e-3);
            let x = e.x + e.sway * (e.age * 3.0 + e.phase).sin();
            let (px, py) = (
                (x.floor().max(0.0) as u32).min(w - 1),
                (e.y.floor().max(0.0) as u32).min(h - 1),
            );
            let a0 = strength * life * allowed(fields, px, py, respect);
            let colour = tinted(abyss(life), rgb, 0.5);
            light::radial(out, Vec2::new(f64::from(x), f64::from(e.y)), 1.5, |d, _| {
                let fall = (1.0 - d / 1.5).max(0.0) as f32;
                light::tint(colour, a0 * fall, life)
            });
        }
        light::finish(out);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::room_fields::{Field, Layers};

    fn scan(w: u32, h: u32, edges: &Gray, steps: &Gray, unreached: &Gray) -> RoomFields {
        RoomFields::compute(&Layers {
            size: (w, h),
            edges,
            off_wall: &Field::new(w, h),
            steps,
            unreached,
            features: &[],
            photo: &Rgba::default(),
            blur: None,
            projector_per_px: 1.0,
            reach: None,
        })
    }

    /// A 160 by 90 frame with a cast shadow from x 60 to 99 and y 30 to 59.
    fn shadowed() -> RoomFields {
        let shadow = Gray::from_fn(160, 90, |x, y| {
            if (60..100).contains(&x) && (30..60).contains(&y) {
                255
            } else {
                0
            }
        });
        scan(160, 90, &Gray::new(160, 90), &Gray::new(160, 90), &shadow)
    }

    fn lit(out: &Rgba) -> impl Iterator<Item = (u32, u32)> + '_ {
        (0..out.height)
            .flat_map(move |y| (0..out.width).map(move |x| (x, y)))
            .filter(|(x, y)| out.get(*x, *y)[3] > 0)
    }

    #[test]
    fn the_glow_keeps_to_the_rim_of_the_cast_shadow() {
        let fields = shadowed();
        let mut portals = ShadowPortals::new(&fields, 4);
        assert_eq!(portals.rims(), Rims::Shadows);
        let reach = ShadowPortals::reach(90);
        assert_eq!(reach, 3.0);
        let mut out = Rgba::default();
        // The first frame, no time gone: no embers yet, only the rim's glow.
        portals.render(&mut out, &fields, &Drive::default());
        assert_eq!(portals.ember_count(), 0);
        let mut count = 0;
        for (x, y) in lit(&out) {
            count += 1;
            let d = fields.unreached_dt.get(x, y);
            assert!(d < reach, "({x}, {y}) is {d} px from the rim");
        }
        assert!(count > 100, "the rim is drawn ({count} px)");
        // The rim itself burns; deep in the shadow and far out on the wall is true black.
        assert!(out.get(60, 45)[3] > 0 && out.get(80, 30)[3] > 0);
        assert_eq!(out.get(80, 45), [0, 0, 0, 0]);
        assert_eq!(out.get(10, 10), [0, 0, 0, 0]);
        // The glow leaks into the shadow: brighter a pixel inside the rim than a pixel out.
        let inside: u32 = (35..55).map(|y| u32::from(out.get(61, y)[3])).sum();
        let outside: u32 = (35..55).map(|y| u32::from(out.get(58, y)[3])).sum();
        assert!(inside > outside, "{inside} <= {outside}");
    }

    #[test]
    fn embers_rise_off_the_rim_and_burn_out() {
        let fields = shadowed();
        let mut portals = ShadowPortals::new(&fields, 4);
        // A frame of 160 by 90 holds 750 * 14400 / 230400, about 47 embers.
        assert_eq!(portals.ember_room(), 47);
        let mut out = Rgba::default();
        let drive = Drive {
            intensity: 1.0,
            dt: 1.0 / 30.0,
            ..Drive::default()
        };
        let short = 90.0;
        for _ in 0..120 {
            portals.render(&mut out, &fields, &drive);
            assert!(portals.ember_count() <= portals.ember_room());
            for [x, y] in portals.embers() {
                // Off the rim (x 60 to 99, y 30 to 59) and only ever up.
                assert!((59.0..101.0).contains(&x), "x {x}");
                assert!(y <= 60.0, "y {y}");
                assert!(y >= 30.0 - short * EMBER_RISE * EMBER_LIFE - 1.0, "y {y}");
            }
            for (x, y) in lit(&out) {
                assert!(
                    (55..105).contains(&x) && y < 64,
                    "({x}, {y}) is lit away from the shadow"
                );
            }
        }
        assert!(portals.ember_count() > 10, "{}", portals.ember_count());
        // Some ember has risen clear of the top rim's glow.
        assert!(portals.embers().any(|[_, y]| y < 26.0));
    }

    #[test]
    fn steps_or_edges_stand_in_and_people_s_shadows_burn_too() {
        let mut steps = Gray::new(80, 40);
        for x in 0..80 {
            steps.set(x, 30, 255);
        }
        let none = Gray::new(80, 40);
        let fields = scan(80, 40, &none, &steps, &none);
        let mut out = Rgba::default();
        let mut on_steps = ShadowPortals::new(&fields, 1);
        assert_eq!(on_steps.rims(), Rims::Steps);
        on_steps.render(&mut out, &fields, &Drive::default());
        assert!(lit(&out).all(|(_, y)| (27..34).contains(&y)));
        assert!(out.get(40, 30)[3] > 0);
        let edged = scan(80, 40, &steps, &none, &none);
        assert_eq!(ShadowPortals::new(&edged, 1).rims(), Rims::Edges);
        // An empty room: nothing, until someone stands in the light.
        let bare = scan(80, 40, &none, &none, &none);
        let mut portals = ShadowPortals::new(&bare, 1);
        assert_eq!(portals.rims(), Rims::Nothing);
        portals.render(&mut out, &bare, &Drive::default());
        assert!(out.data.iter().all(|v| *v == 0));
        let person = Gray::from_fn(80, 40, |x, y| {
            if (30..50).contains(&x) && (10..40).contains(&y) {
                255
            } else {
                0
            }
        });
        let watched = Drive {
            people: Some(&person),
            ..Drive::default()
        };
        portals.render(&mut out, &bare, &watched);
        assert!(out.get(30, 20)[3] > 0, "the border of the shadow burns");
        assert_eq!(out.get(40, 25)[3], 0, "not its middle");
        assert!(lit(&out)
            .all(|(x, y)| { person.get(x, y) > 0 && (x == 30 || x == 49 || y == 10 || y == 39) }));
        // The person's border sheds embers once time passes.
        let later = Drive {
            dt: 0.5,
            intensity: 1.0,
            ..watched
        };
        portals.render(&mut out, &bare, &later);
        assert!(portals.ember_count() > 0);
        // A frame of nothing draws nothing.
        let mut empty = ShadowPortals::new(&RoomFields::default(), 1);
        empty.render(&mut out, &RoomFields::default(), &Drive::default());
        assert!(out.data.is_empty());
    }

    /// How much of the picture changes from one frame to the next, on average over a second
    /// at 30 frames a second from clock `from`, with no embers; and the least any frame did.
    fn plasma_motion(from: f64) -> (f64, u64) {
        let fields = shadowed();
        let mut portals = ShadowPortals::new(&fields, 4);
        let (mut was, mut out) = (Rgba::default(), Rgba::default());
        let (mut total, mut least) = (0u64, u64::MAX);
        for f in 0..=30 {
            let drive = Drive {
                t: from + f64::from(f) / 30.0,
                ..Drive::default()
            };
            portals.render(&mut out, &fields, &drive);
            if f > 0 {
                let moved: u64 = out
                    .data
                    .iter()
                    .zip(&was.data)
                    .map(|(a, b)| u64::from(a.abs_diff(*b)))
                    .sum();
                total += moved;
                least = least.min(moved);
            }
            std::mem::swap(&mut was, &mut out);
        }
        (total as f64 / 30.0, least)
    }

    #[test]
    fn the_plasma_moves_after_thirty_days_as_it_does_at_ten_seconds() {
        let (early, early_least) = plasma_motion(10.0);
        let (late, late_least) = plasma_motion(30.0 * 86_400.0);
        assert!(early > 1000.0, "{early}");
        // The same pace (the waves stand elsewhere, so not the same numbers)...
        assert!(
            (0.75..1.33).contains(&(late / early)),
            "{late} a frame after 30 days, {early} at 10 s"
        );
        // ...and in every frame: a clock cut to f32 stands still for seven frames in eight.
        assert!(
            late_least as f64 > early_least as f64 * 0.5 && late_least > 0,
            "the stillest frame moved {late_least} after 30 days, {early_least} at 10 s"
        );
        assert!(
            (turn(30.0 * 86_400.0 * 1.7 + 1.0) - turn(30.0 * 86_400.0 * 1.7) - 1.0).abs() < 1e-3
        );
    }

    #[test]
    fn the_outline_round_someone_standing_still_holds_steady_in_a_noisy_camera() {
        use crate::room_fx::steady_mask::{border, changed, noisy_person};
        let none = Gray::new(160, 90);
        let bare = scan(160, 90, &none, &none, &none);
        let mut portals = ShadowPortals::new(&bare, 1);
        let mut out = Rgba::default();
        let mut frame = |portals: &mut ShadowPortals, f: u64| {
            let raw = noisy_person(160, 90, f);
            let drive = Drive {
                people: Some(&raw),
                dt: 1.0 / 30.0,
                ..Drive::default()
            };
            portals.render(&mut out, &bare, &drive);
            (border(&raw), portals.live_border().to_vec())
        };
        let (mut raw_was, mut drawn_was) = (Vec::new(), Vec::new());
        for f in 0..30 {
            (raw_was, drawn_was) = frame(&mut portals, f);
        }
        assert!(
            drawn_was.len() > 140,
            "an outline is drawn ({})",
            drawn_was.len()
        );
        let (mut raw_moved, mut drawn_moved) = (0, 0);
        for f in 30..90 {
            let (raw, drawn) = frame(&mut portals, f);
            raw_moved += changed(&raw_was, &raw);
            drawn_moved += changed(&drawn_was, &drawn);
            (raw_was, drawn_was) = (raw, drawn);
        }
        // Over two seconds the camera's outline changes by some 250 px a frame (what was
        // drawn before); the outline drawn now by about one.
        assert!(raw_moved > 60 * 100, "{raw_moved}");
        assert!(drawn_moved < 60 * 2, "{drawn_moved}");
        // The show's speed for the effect is no part of it: with the plasma stopped the outline
        // still follows someone out of the light, and run four times as fast it still holds.
        let mut fast_moved = 0;
        for f in 90..150 {
            let raw = noisy_person(160, 90, f);
            let drive = Drive {
                people: Some(&raw),
                dt: 4.0 / 30.0,
                real_dt: Some(1.0 / 30.0),
                ..Drive::default()
            };
            portals.render(&mut out, &bare, &drive);
            fast_moved += changed(&drawn_was, portals.live_border());
            drawn_was = portals.live_border().to_vec();
        }
        assert!(fast_moved < 60 * 2, "{fast_moved}");
        let stopped = Drive {
            people: Some(&none),
            real_dt: Some(1.0 / 30.0),
            ..Drive::default()
        };
        for _ in 0..8 {
            portals.render(&mut out, &bare, &stopped);
        }
        assert!(portals.live_border().is_empty());
        // The camera turned off: the outline goes at once.
        for _ in 0..8 {
            portals.render(
                &mut out,
                &bare,
                &Drive {
                    people: Some(&noisy_person(160, 90, 0)),
                    ..stopped
                },
            );
        }
        assert!(!portals.live_border().is_empty());
        portals.render(&mut out, &bare, &Drive::default());
        assert!(portals.live_border().is_empty());
    }
}
