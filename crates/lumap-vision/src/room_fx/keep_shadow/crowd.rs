//! Everybody [`super::KeepShadow`] has kept: when each one gets up, where they walk, and the
//! line they stand in along the room's longest ledges.

use super::super::fx_kit::{ease_out, overshoot};
use super::figures::{
    draw_body, draw_mark, draw_outline, facing, outline, walking, Bounds, Ink, Outline, Pose,
    Stance, SPRITE,
};
use super::paint::Glow;
use crate::image::Rgba;
use crate::paint::light::smoothstep;
use crate::physics::rng::hash01;
use crate::room_fields::{Rail, RoomFields};

/// The most people the line keeps; the first to come are the first to go home.
pub(super) const MOST_KEPT: usize = 30;
/// The most people taken in one pose.
pub(super) const MOST_POSED: usize = 12;
/// Seconds a shape stands as it was taken before the first of them stirs.
pub(super) const STANDS: f32 = 9.0;
/// Seconds between one and the next.
pub(super) const APART: f32 = 0.9;
/// Seconds somebody scratches their head, and seconds they walk.
const SCRATCHES: f32 = 3.6;
const WALKS: f32 = 5.6;
/// Seconds somebody takes to walk off when the line is full.
const LEAVES: f32 = 3.0;
/// How tall they stand in line, as a share of how tall they were taken.
const SMALL: f32 = 0.2;
/// The most ledges they stand on.
const RAILS: usize = 3;

/// One of them.
#[derive(Debug, Clone, Copy)]
struct Figure {
    outline: Outline,
    /// Which of the kept outlines is theirs.
    sprite: usize,
    /// Seconds since they stirred; less than nothing while they stand.
    age: f32,
    /// How tall in line.
    small: f32,
    /// Where they stand in line now, and where they are to stand.
    slot: [f32; 2],
    home: [f32; 2],
    /// Their place from the middle of their ledge outward.
    rank: usize,
    seed: u64,
    /// Seconds since they set off home.
    leaving: Option<f32>,
}

/// How a frame's figures are drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct Show {
    /// How much of them shows (the flood of light washes them out).
    pub dark: f32,
    pub hot: [f32; 3],
    /// Seconds since the last beat, and how high it makes them hop, 0 to 1.
    pub beat: f32,
    pub hop: f32,
}

/// Everybody kept, and their outlines. Nothing here is a picture of anybody.
#[derive(Debug, Clone)]
pub(super) struct Crowd {
    figures: Vec<Figure>,
    outlines: Vec<u8>,
    far: Vec<[f32; 2]>,
    rails: Vec<Rail>,
    /// The light behind the line on the grid, and how far it is up.
    pub stage: Vec<f32>,
    pub lit: f32,
    size: [f32; 2],
    clock: f32,
    born: u64,
}

/// The gentle step from `a` to `b` at `v`.
fn step(a: f32, b: f32, v: f32) -> f32 {
    smoothstep(f64::from(a), f64::from(b), f64::from(v)) as f32
}

impl Crowd {
    pub fn new(fields: &RoomFields, glow: &Glow) -> Self {
        let size = [fields.width as f32, fields.height as f32];
        let [w, h] = size;
        let anchors = &fields.anchors;
        let good = |r: &&Rail| {
            let high = r.a[1].min(r.b[1]);
            r.is_level() && r.length() > 0.12 * w && high > 0.16 * h && high < 0.95 * h
        };
        let mut rails: Vec<Rail> = anchors
            .ledges
            .iter()
            .chain(&anchors.lips)
            .filter(good)
            .copied()
            .collect();
        rails.sort_by(|a, b| b.length().total_cmp(&a.length()));
        rails.truncate(RAILS);
        if rails.is_empty() {
            // No ledge: they stand along the foot of the wall.
            rails.push(Rail {
                a: [0.12 * w, 0.92 * h],
                b: [0.88 * w, 0.92 * h],
                normal: [0.0, -1.0],
                score: 0.0,
                sure: false,
            });
        }
        let room = MOST_KEPT + MOST_POSED;
        Self {
            figures: Vec::with_capacity(room),
            outlines: vec![0; SPRITE.0 * SPRITE.1 * room],
            far: vec![[0.0; 2]; SPRITE.0 * SPRITE.1],
            rails,
            stage: vec![0.0; glow.held.len()],
            lit: 0.0,
            size,
            clock: 0.0,
            born: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.figures.len()
    }

    /// How many stand in line, not walking and not going home.
    pub fn in_line(&self) -> usize {
        let there = |f: &&Figure| f.age > SCRATCHES + WALKS && f.leaving.is_none();
        self.figures.iter().filter(there).count()
    }

    /// Everybody still standing where they were taken stirs now: the wall is about to be lit
    /// again.
    pub fn stir(&mut self) {
        for f in &mut self.figures {
            f.age = f.age.max(0.0);
        }
    }

    /// Somebody taken in `bounds` joins them, and stirs in `waits` seconds.
    pub fn join(
        &mut self,
        bounds: &Bounds,
        dark: impl Fn(usize, usize) -> bool,
        waits: f32,
        glow: &Glow,
    ) {
        if self.figures.len() >= MOST_KEPT + MOST_POSED {
            self.figures.remove(0);
        }
        let taken = |s: usize| self.figures.iter().any(|f| f.sprite == s);
        let Some(sprite) = (0..MOST_KEPT + MOST_POSED).find(|s| !taken(*s)) else {
            return;
        };
        let n = SPRITE.0 * SPRITE.1;
        let outline = outline(
            bounds,
            dark,
            &mut self.outlines[sprite * n..(sprite + 1) * n],
            &mut self.far,
        );
        self.born += 1;
        self.figures.push(Figure {
            outline,
            sprite,
            age: -waits,
            small: (SMALL * outline.tall).clamp(0.085 * self.size[1], 0.16 * self.size[1]),
            slot: [f32::NAN; 2],
            home: [0.0; 2],
            rank: 0,
            seed: self.born,
            leaving: None,
        });
        let staying = self.figures.iter().filter(|f| f.leaving.is_none()).count();
        let over = staying.saturating_sub(MOST_KEPT);
        let first = self.figures.iter_mut().filter(|f| f.leaving.is_none());
        for f in first.take(over) {
            f.leaving = Some(0.0);
        }
        self.arrange(glow);
    }

    /// Gives everybody their place: on the longest ledge first, from its middle outward,
    /// closer together as more come.
    fn arrange(&mut self, glow: &Glow) {
        let [w, h] = self.size;
        let count = self.figures.iter().filter(|f| f.leaving.is_none()).count();
        let roomy = 0.055 * w;
        let fits = |r: &Rail| ((r.length() - 0.03 * w) / roomy).max(1.0);
        let space: f32 = self.rails.iter().map(fits).sum();
        let tight = (count as f32 / space).max(1.0);
        let mut staying = self.figures.iter_mut().filter(|f| f.leaving.is_none());
        let mut left = count;
        self.stage.fill(0.0);
        for (n, rail) in self.rails.iter().enumerate() {
            let last = n + 1 == self.rails.len();
            let most = (fits(rail) * tight).ceil() as usize;
            let here = if last { left } else { most.min(left) };
            if here == 0 {
                break;
            }
            left -= here;
            let long = rail.length().max(1.0);
            let apart = (0.075 * w).min((long - 0.03 * w).max(1.0) / here as f32);
            let shift = if here.is_multiple_of(2) { -0.5 } else { 0.0 };
            for rank in 0..here {
                let Some(f) = staying.next() else {
                    break;
                };
                let out = rank.div_ceil(2) as f32;
                let side = if rank.is_multiple_of(2) { -out } else { out };
                f.home = rail.at(0.5 + (side + shift) * apart / long);
                f.home[1] -= 1.0;
                f.rank = rank;
                if f.slot[0].is_nan() {
                    f.slot = f.home;
                }
            }
            // A soft light stands up behind them from the ledge.
            for cy in 0..glow.rows {
                for cx in 0..glow.cols {
                    let [x, y] = glow.middle(cx, cy);
                    let t = ((x - rail.a[0]) / (rail.b[0] - rail.a[0]).max(1.0)).clamp(0.0, 1.0);
                    let up = rail.at(t)[1] - y;
                    let beyond = (rail.a[0] + 0.03 * w - x).max(x - rail.b[0] + 0.03 * w);
                    let tall = if up > 0.0 { 0.19 * h } else { 0.03 * h };
                    let far = (up / tall).powi(2) + (beyond.max(0.0) / (0.05 * w)).powi(2);
                    let s = &mut self.stage[cy * glow.cols + cx];
                    *s = s.max((-far).exp());
                }
            }
        }
    }

    /// Moves everybody on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.clock = (self.clock + dt) % 3600.0;
        let near = 1.0 - (-dt / 0.45).exp();
        for f in &mut self.figures {
            f.age += dt;
            if let Some(t) = &mut f.leaving {
                *t += dt;
            } else if f.age > 0.0 {
                for (s, home) in f.slot.iter_mut().zip(f.home) {
                    *s += (home - *s) * near;
                }
            }
        }
        self.figures
            .retain(|f| f.leaving.is_none_or(|t| t < LEAVES));
        let want = (self.in_line() as f32 * 0.5).min(1.0);
        self.lit += (want - self.lit) * (1.0 - (-dt / 1.2).exp());
    }

    /// Draws everybody who has stirred onto a finished (straight) picture.
    pub fn draw(&self, out: &mut Rgba, show: &Show) {
        if show.dark <= 0.01 {
            return;
        }
        for f in &self.figures {
            if let Some(t) = f.leaving {
                self.draw_leaving(out, f, t, show);
            } else if f.age >= SCRATCHES + WALKS {
                self.draw_in_line(out, f, show);
            } else if f.age >= SCRATCHES {
                draw_walk(out, f, show);
            } else if f.age > 0.0 {
                self.draw_scratching(out, f, show);
            }
        }
    }

    fn kept(&self, f: &Figure) -> &[u8] {
        let n = SPRITE.0 * SPRITE.1;
        &self.outlines[f.sprite * n..(f.sprite + 1) * n]
    }

    /// The pose melts into somebody who stands and looks about, scratches their head, and
    /// turns to go.
    fn draw_scratching(&self, out: &mut Rgba, f: &Figure, show: &Show) {
        let (o, k) = (&f.outline, f.age);
        let way = f.way();
        let there = step(0.0, 0.4, k);
        let sway = 0.02 * (k * 2.6).sin() * there;
        let tilt = 0.035 * (k.min(3.0) * 2.1).sin() * there;
        let wide = 1.0 - 0.93 * step(3.0, 3.6, k);
        let shaped = step(0.35, 1.0, k);
        let ink = Ink {
            dark: there * show.dark,
            rim: 0.55 * there,
            hot: show.hot,
        };
        if shaped < 1.0 {
            let pose = Pose {
                at: o.at,
                tall: o.tall,
                wide: 1.0,
                sway,
                tilt: 0.0,
                worn: 0.13 * shaped,
                under: true,
            };
            draw_outline(out, o, self.kept(f), &pose, &ink);
        }
        let (at, tall) = f.body();
        let hand = step(1.0, 1.5, k) * (1.0 - step(2.6, 3.0, k));
        if shaped > 0.05 {
            let body = facing(&Stance {
                at,
                tall,
                wide,
                flesh: 0.72 + 0.28 * shaped,
                sway,
                tilt,
                hand,
                side: -way,
                scratch: 0.016 * (k * 21.0).sin(),
            });
            let ink = Ink {
                dark: show.dark * step(0.0, 0.4, shaped),
                rim: 0.9 * shaped,
                ..ink
            };
            draw_body(out, &body, &ink);
        }
        if hand > 0.9 {
            // The little strokes a comic draws there.
            let head = [at[0] + (tilt - way * 0.03) * tall, at[1] - 0.95 * tall];
            for j in 0..3u8 {
                let j = f32::from(j);
                let angle = -std::f32::consts::FRAC_PI_2 - way * (0.45 + 0.38 * j);
                let on = (0.5 + 0.5 * (k * 21.0 + j * 2.0).sin() - 0.25).max(0.0) * show.dark;
                let to = |r: f32| {
                    [
                        head[0] + angle.cos() * r * tall,
                        head[1] + angle.sin() * r * tall,
                    ]
                };
                draw_mark(
                    out,
                    to(0.13),
                    to(0.19),
                    0.007 * tall,
                    show.hot.map(|c| c * on),
                );
            }
        }
    }

    /// In line: turned toward us in the pose they were taken in, hopping to the beat.
    fn draw_in_line(&self, out: &mut Rgba, f: &Figure, show: &Show) {
        let since = f.age - SCRATCHES - WALKS;
        let lands = (since / 0.55).min(1.0);
        let mut hop = 0.12 * (lands * std::f32::consts::PI).sin().max(0.0);
        // The beat runs along the line from the middle.
        let beat = (show.beat - 0.035 * f.rank as f32) / 0.30;
        if (0.0..1.0).contains(&beat) {
            hop += 0.17 * show.hop * 4.0 * beat * (1.0 - beat);
        }
        // Now and then one of them hops by itself.
        let turn = self.clock / 3.0 + hash01(f.seed, 5) as f32;
        if hash01(f.seed, turn as u64 + 9) > 0.86 {
            let t = (turn.fract() * 6.0).min(1.0);
            hop = hop.max(0.10 * 4.0 * t * (1.0 - t));
        }
        let phase = f.seed as f32 * 2.0;
        let pose = Pose {
            at: [f.slot[0], f.slot[1] - hop * f.small],
            tall: f.small,
            wide: 0.07 + 0.93 * overshoot((since / 0.6).min(1.0)),
            sway: 0.03 * (self.clock * 1.7 + phase).sin(),
            tilt: 0.03 * (self.clock * 1.1 + phase).sin(),
            worn: 0.0,
            under: false,
        };
        let ink = Ink {
            dark: show.dark,
            rim: 0.9,
            hot: show.hot,
        };
        draw_outline(out, &f.outline, self.kept(f), &pose, &ink);
    }

    /// The line is full: off along the ledge, smaller and fainter.
    fn draw_leaving(&self, out: &mut Rgba, f: &Figure, t: f32, show: &Show) {
        let way = if f.slot[0] < 0.5 * self.size[0] {
            -1.0
        } else {
            1.0
        };
        let at = [f.slot[0] + way * t * 0.45 * f.small, f.slot[1]];
        let ink = Ink {
            dark: show.dark * (1.0 - step(LEAVES * 0.5, LEAVES, t)),
            rim: 0.6,
            hot: show.hot,
        };
        draw_body(
            out,
            &walking(at, f.small, t * 2.6, way, step(0.0, 0.4, t)),
            &ink,
        );
    }

    pub fn capacity(&self) -> usize {
        self.figures.capacity() + self.outlines.capacity() + self.far.capacity()
    }
}

impl Figure {
    /// Which way they have to go: 1 to the right, -1 to the left.
    fn way(&self) -> f32 {
        if self.slot[0] > self.outline.at[0] {
            1.0
        } else {
            -1.0
        }
    }

    /// Where the drawn body stands that takes over from the outline, and how tall it is.
    fn body(&self) -> ([f32; 2], f32) {
        let o = &self.outline;
        (
            [o.at[0] + o.body * o.tall, o.at[1]],
            o.tall * (1.0 - o.head),
        )
    }
}

/// Off to stand with the others, smaller and smaller as if into the wall.
fn draw_walk(out: &mut Rgba, f: &Figure, show: &Show) {
    let w = f.age - SCRATCHES;
    let q = step(0.0, 1.0, w / WALKS);
    let (from, tall) = f.body();
    let at = [
        from[0] + (f.slot[0] - from[0]) * q,
        from[1] + (f.slot[1] - from[1]) * q.powf(1.35),
    ];
    let tall = tall + (f.small - tall) * ease_out(w / WALKS);
    let wide = 0.07 + 0.93 * step(0.0, 0.5, w);
    let ink = Ink {
        dark: show.dark,
        rim: 0.9,
        hot: show.hot,
    };
    draw_body(out, &walking(at, tall, w * 2.4, f.way(), wide), &ink);
}
