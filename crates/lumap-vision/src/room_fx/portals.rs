//! Shadow portals ("Abyssal shadow leaks"): the rims of the projector's cast shadows (where
//! its light never reached, behind whatever stands in front of the wall) burn with a moving
//! plasma of deep violet and cold teal that leaks into the shadow, and embers rise off them.
//!
//! A scan that found no cast shadows lends the rims of its depth steps instead, and one with
//! neither the edges it found. While the show lets the camera add to it, the borders of the
//! shadows people cast burn too, and shed embers of their own.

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

    /// The borders of the shadows people cast this frame, into `self.live`.
    fn find_live(&mut self, people: Option<&Gray>) {
        self.live.clear();
        let Some(p) = people else {
            return;
        };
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
        let t = drive.clock() as f32;
        let audio = unit(drive.audio);
        let strength = drive.strength();
        let rgb = drive.rgb();
        let reach = Self::reach(w.min(h));
        let respect = drive.respect_clutter;
        self.find_live(drive.people_at(w, h));
        let plasma = |x: f32, y: f32| {
            let s = (x * 0.21 + t * 1.7).sin()
                + (y * 0.17 - t * 1.3).sin()
                + ((x + y) * 0.11 + t * 0.9).sin()
                + ((x - y) * 0.13 - t * 2.1).sin();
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
}
