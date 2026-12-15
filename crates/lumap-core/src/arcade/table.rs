//! What the games steered over the room's surfaces share: which surfaces they are played on
//! ([`places`], whatever the room offers), the players' cursors, a seeded generator, the queues
//! of sound and rumble, and the counters the editor reads. A game holds a [`Table`] and adds
//! its own rules; [`table_game`] gives it the rest of [`super::RoomGame`].

use super::geom;
use super::players::PLAYER_COLOURS;
use super::render::{depth_in, hud_scale, turn_of, Canvas};
use super::types::SurfaceZone;
use super::{picture_shape, ArcadeInput, ArcadeSfx, Difficulty, FRAME_HEIGHT, SURE_OF_PLAYER};
use crate::game::{RumblePulse, StageKit};

/// The longest stretch of time one step plays.
pub(super) const MAX_STEP: f32 = 0.05;
/// How fast keys or a full stick move a cursor, in stage heights a second.
pub(super) const CURSOR_SPEED: f32 = 0.75;
/// How fast a cursor follows a pointer, at most, in stage heights a second.
pub(super) const POINTER_SPEED: f32 = 2.4;
/// How far a cursor stays from the picture's edges.
pub(super) const EDGE: f32 = 0.01;
/// How far beside a surface a cursor still counts as on it, in stage heights.
const NEAR: f32 = 0.025;
/// A surface thinner than this many stage heights is left out while there are bigger ones.
const LEAST_SIDE: f32 = 0.06;
/// How much of a split surface is left dark between its halves.
const SPLIT_GAP: f32 = 0.03;
/// The surfaces a game lays for itself when the room offers none: three panels across.
pub(super) const OWN_PANELS: [[f32; 4]; 3] = [
    [0.08, 0.18, 0.24, 0.46],
    [0.38, 0.12, 0.24, 0.46],
    [0.68, 0.18, 0.24, 0.46],
];
/// Where the generator starts.
const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

pub(super) const WHITE: [u8; 3] = [255, 255, 255];
pub(super) const GOLD: [u8; 3] = [250, 204, 21];
/// Player 1's colour.
pub(super) const P1: [u8; 3] = PLAYER_COLOURS[0];
/// Player 2's colour.
pub(super) const P2: [u8; 3] = PLAYER_COLOURS[1];
/// The score's letters.
const LETTERS: [u8; 3] = [236, 240, 245];

/// The point at `u` across and `v` down the quad `corners`.
pub(super) fn point_in(corners: &[[f32; 2]; 4], u: f32, v: f32) -> [f32; 2] {
    let lerp =
        |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let top = lerp(corners[0], corners[1], u);
    let bottom = lerp(corners[3], corners[2], u);
    lerp(top, bottom, v)
}

/// `quad` in stage heights both ways.
fn in_heights(quad: &[[f32; 2]; 4], aspect: f32) -> [[f32; 2]; 4] {
    quad.map(|c| [c[0] * aspect, c[1]])
}

/// How much wall `quad` covers, in stage heights squared.
pub(super) fn area(quad: &[[f32; 2]; 4], aspect: f32) -> f32 {
    let q = in_heights(quad, aspect);
    let twice: f32 = (0..4)
        .map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1])
        .sum();
    twice.abs() * 0.5
}

/// How wide and how tall `quad` is, in stage heights (the means of its opposite sides).
pub(super) fn sides(quad: &[[f32; 2]; 4], aspect: f32) -> [f32; 2] {
    let far = |a: usize, b: usize| geom::apart(quad[a], quad[b], aspect);
    [(far(0, 1) + far(3, 2)) * 0.5, (far(0, 3) + far(1, 2)) * 0.5]
}

/// The surfaces a game is played on, and what the players are told about them.
#[derive(Debug, Clone)]
pub(super) struct Places {
    pub zones: Vec<SurfaceZone>,
    pub notice: Option<String>,
}

/// Where in the room a game that needs at least `least` places and can use at most `most` is
/// played. A surface covering the whole stage is the backdrop, not a place. The biggest
/// surfaces are taken when there are too many, slivers are left out while there is anything
/// bigger, and when there are too few the biggest are split in two until there are enough: a
/// room with one mapped surface still has a game on it. `notice` says so whenever the places
/// are not simply the room's surfaces.
pub(super) fn places(kit: &StageKit, aspect: f32, least: usize, most: usize) -> Places {
    let zone = |corners: [[f32; 2]; 4], bounds: [f32; 4]| SurfaceZone {
        bounds,
        corners,
        flash: 0.0,
    };
    let room: Vec<SurfaceZone> = kit
        .surfaces
        .iter()
        .filter(|s| !(s.bounds[2] >= 0.92 && s.bounds[3] >= 0.92))
        .filter(|s| s.corners.iter().flatten().all(|v| v.is_finite()))
        .filter(|s| area(&s.corners, aspect) > 1e-6)
        .map(|s| zone(s.corners, s.bounds))
        .collect();
    let found = room.len();
    let thin = |z: &SurfaceZone| {
        let [w, h] = sides(&z.corners, aspect);
        w.min(h) < LEAST_SIDE
    };
    let mut zones: Vec<SurfaceZone> = room.iter().filter(|z| !thin(z)).cloned().collect();
    if zones.is_empty() {
        zones = room;
    }
    if zones.is_empty() {
        zones = OWN_PANELS
            .iter()
            .map(|&b| SurfaceZone::upright(b))
            .collect();
    }
    let size = |z: &SurfaceZone| area(&z.corners, aspect);
    if zones.len() > most {
        let mut order: Vec<usize> = (0..zones.len()).collect();
        order.sort_by(|&a, &b| size(&zones[b]).total_cmp(&size(&zones[a])));
        order.truncate(most);
        order.sort_unstable();
        zones = order.into_iter().map(|i| zones[i].clone()).collect();
    }
    let taken = zones.len();
    while zones.len() < least {
        let Some(big) =
            (0..zones.len()).max_by(|&a, &b| size(&zones[a]).total_cmp(&size(&zones[b])))
        else {
            break;
        };
        let q = zones[big].corners;
        let [w, h] = sides(&q, aspect);
        let (lo, hi) = (0.5 - SPLIT_GAP, 0.5 + SPLIT_GAP);
        let halves = if w >= h {
            [[0.0, 0.0, lo, 1.0], [hi, 0.0, 1.0, 1.0]]
        } else {
            [[0.0, 0.0, 1.0, lo], [0.0, hi, 1.0, 1.0]]
        }
        .map(|[u0, v0, u1, v1]| {
            let corners = [
                point_in(&q, u0, v0),
                point_in(&q, u1, v0),
                point_in(&q, u1, v1),
                point_in(&q, u0, v1),
            ];
            zone(corners, geom::bounds(&corners))
        });
        zones.splice(big..=big, halves);
    }
    let many = |n: usize| if n == 1 { "surface" } else { "surfaces" };
    let notice = if found == 0 {
        Some("no mapped surfaces yet, so it lays panels of its own".to_string())
    } else if taken < least {
        Some(format!(
            "{taken} mapped {} split into {} places: map {least} or more to play on real things",
            many(taken),
            zones.len()
        ))
    } else if taken < found {
        Some(format!("on the {taken} biggest of your {found} surfaces"))
    } else {
        None
    };
    Places { zones, notice }
}

/// Where the player is along the picture, 0 to 1: where the controller was found in the room,
/// or the middle.
pub(super) fn home_of(kit: &StageKit) -> f32 {
    kit.controller_location
        .as_ref()
        .filter(|at| at.confidence >= SURE_OF_PLAYER && at.stage_pos[0].is_finite())
        .map_or(0.5, |at| at.stage_pos[0] as f32)
        .clamp(0.1, 0.9)
}

/// The size in pixels to draw a picture of this shape at: 540 tall, square pixels.
pub(super) fn frame_of(aspect: f32) -> (u32, u32) {
    let width = (FRAME_HEIGHT as f32 * aspect).round() as u32;
    (
        width.clamp(FRAME_HEIGHT / 2, FRAME_HEIGHT * 4) & !1,
        FRAME_HEIGHT,
    )
}

/// Keeps a cursor on the picture.
pub(super) fn held_in(at: [f32; 2]) -> [f32; 2] {
    at.map(|v| v.clamp(EDGE, 1.0 - EDGE))
}

/// Moves `at` by a stick (`y` positive up), `reach` stage heights at full push.
pub(super) fn push_cursor(at: &mut [f32; 2], stick: [f32; 2], reach: f32, aspect: f32) {
    at[0] += stick[0].clamp(-1.0, 1.0) * reach / aspect;
    at[1] -= stick[1].clamp(-1.0, 1.0) * reach;
    *at = held_in(*at);
}

/// Moves Player 1's cursor `at`: by keys, else the stick, else towards a pointer.
pub(super) fn steer_cursor(at: &mut [f32; 2], input: &ArcadeInput, dt: f32, aspect: f32) {
    let reach = CURSOR_SPEED * dt;
    let held = |on: bool| f32::from(u8::from(on));
    let keys = [
        held(input.right) - held(input.left),
        held(input.up) - held(input.down),
    ];
    if keys != [0.0, 0.0] {
        let len = keys[0].hypot(keys[1]);
        push_cursor(at, keys.map(|k| k / len), reach, aspect);
    } else if input.axis_x.abs() > 0.01 || input.axis_y.abs() > 0.01 {
        push_cursor(at, [input.axis_x, input.axis_y], reach, aspect);
    } else if let Some(want) = pointed(input, *at) {
        let far = geom::apart(*at, want, aspect);
        let most = POINTER_SPEED * dt;
        let k = if far > most { most / far } else { 1.0 };
        *at = held_in([at[0] + (want[0] - at[0]) * k, at[1] + (want[1] - at[1]) * k]);
    }
}

/// Where the pointer (the touchpad, the canvas, a hand or a light the camera follows) is, if
/// there is one; a pointer that only says how far across keeps the height of `at`.
pub(super) fn pointed(input: &ArcadeInput, at: [f32; 2]) -> Option<[f32; 2]> {
    let finite = |v: Option<f32>| v.filter(|v| v.is_finite());
    let (x, y) = (finite(input.pointer_x), finite(input.pointer_y));
    (x.is_some() || y.is_some()).then(|| held_in([x.unwrap_or(at[0]), y.unwrap_or(at[1])]))
}

/// What a game played over the room's surfaces carries besides its own rules.
#[derive(Debug, Clone)]
pub(super) struct Table {
    /// The picture's width over its height, on the wall.
    pub aspect: f32,
    pub home: f32,
    pub zones: Vec<SurfaceZone>,
    pub notice: Option<String>,
    /// The two players' cursors.
    pub hands: [[f32; 2]; 2],
    pub clock: f32,
    pub difficulty: Difficulty,
    pub steps: u64,
    pub revision: u64,
    pub rumble: [Option<RumblePulse>; 2],
    pub sfx: Vec<ArcadeSfx>,
    rng: u64,
}

impl Table {
    /// A table on the room in `kit`, for a game of `least` to `most` places.
    pub fn new(kit: &StageKit, least: usize, most: usize) -> Self {
        let aspect = picture_shape(kit);
        let Places { zones, notice } = places(kit, aspect, least, most);
        let mut table = Self {
            aspect,
            home: home_of(kit),
            zones,
            notice,
            hands: [[0.5, 0.8]; 2],
            clock: 0.0,
            difficulty: Difficulty::Normal,
            steps: 0,
            revision: 0,
            rumble: [None, None],
            sfx: Vec::new(),
            rng: SEED,
        };
        table.clear();
        table
    }

    /// Begins again: the cursors home and nothing left to hear or feel.
    pub fn clear(&mut self) {
        self.revision += 1;
        self.rumble = [None, None];
        self.sfx.clear();
        let rival = if self.home <= 0.5 { 0.2 } else { -0.2 };
        self.hands = [[self.home, 0.8], [self.home + rival, 0.8]];
        for z in &mut self.zones {
            z.flash = 0.0;
        }
    }

    /// Counts a step of `dt` seconds, held to [`MAX_STEP`], and returns the time it plays.
    pub fn begin(&mut self, dt: f32) -> f32 {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        self.steps += 1;
        self.revision += 1;
        self.clock += dt;
        for z in &mut self.zones {
            z.flash = (z.flash - dt * 3.0).max(0.0);
        }
        dt
    }

    /// Moves both cursors. Pressing while pointing puts Player 1's where it points first, so a
    /// click lands on what was clicked.
    pub fn steer(&mut self, input: &ArcadeInput, dt: f32) {
        let at = &mut self.hands[0];
        match pointed(input, *at).filter(|_| input.launch) {
            Some(want) => *at = want,
            None => steer_cursor(at, input, dt, self.aspect),
        }
        if let Some(aim) = input.player2 {
            push_cursor(
                &mut self.hands[1],
                [aim.axis_x, aim.axis_y],
                CURSOR_SPEED * dt,
                self.aspect,
            );
        }
    }

    /// The place under `at`: the smallest one it is inside, else the nearest within reach.
    pub fn under(&self, at: [f32; 2]) -> Option<usize> {
        let p = [at[0] * self.aspect, at[1]];
        let depth = |z: &SurfaceZone| {
            let quad = in_heights(&z.corners, self.aspect);
            depth_in(&quad, turn_of(&quad), p)
        };
        let deep: Vec<f32> = self.zones.iter().map(depth).collect();
        let size = |i: usize| area(&self.zones[i].corners, self.aspect);
        (0..deep.len())
            .filter(|&i| deep[i] >= 0.0)
            .min_by(|&a, &b| size(a).total_cmp(&size(b)))
            .or_else(|| {
                (0..deep.len())
                    .filter(|&i| deep[i] >= -NEAR)
                    .max_by(|&a, &b| deep[a].total_cmp(&deep[b]))
            })
    }

    /// The next number from the generator, `0..1` (xorshift64*: the same everywhere).
    pub fn random(&mut self) -> f32 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let out = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (out >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A whole number in `0..n` from the generator (`0` when `n` is nothing).
    pub fn random_below(&mut self, n: usize) -> usize {
        ((self.random() * n as f32) as usize).min(n.saturating_sub(1))
    }

    pub fn play_sfx(&mut self, sfx: ArcadeSfx) {
        if self.sfx.len() < 32 {
            self.sfx.push(sfx);
        }
    }

    pub fn buzz(&mut self, player: usize, pulse: RumblePulse) {
        let slot = &mut self.rumble[player.min(1)];
        *slot = Some(slot.map_or(pulse, |prev| prev.merge(pulse)));
    }

    /// How strongly place `i` may be filled with light: a small one well, a big one faintly, so
    /// no wall floods the room.
    pub fn fill(&self, i: usize) -> f32 {
        let size = self
            .zones
            .get(i)
            .map_or(1.0, |z| area(&z.corners, self.aspect));
        (0.6 - 1.2 * size).clamp(0.22, 0.6)
    }

    /// The radii in pixels of something round, `radius` stage heights across the wall.
    pub fn round(&self, canvas: &Canvas<'_>, radius: f32) -> [f32; 2] {
        [
            (radius / self.aspect * canvas.w as f32).max(1.5),
            (radius * canvas.h as f32).max(1.5),
        ]
    }

    /// A ring with a dot in it where player `n` is, in `rgb`.
    pub fn draw_hand(&self, canvas: &mut Canvas<'_>, n: usize, radius: f32, rgb: [u8; 3]) {
        canvas.clip = None;
        let at = canvas.at(self.hands[n.min(1)]);
        let ring = self.round(canvas, radius);
        let dot = self.round(canvas, 0.009);
        let half = 1.8 * canvas.unit();
        canvas.ring(at, ring, half, rgb, 0.9);
        canvas.disc(at, dot, rgb, 1.0);
    }

    /// The line along the top in front of the player, and (if any) the one in the middle.
    pub fn draw_words(&self, canvas: &mut Canvas<'_>, top: &str, middle: Option<&str>) {
        canvas.clip = None;
        let scale = hud_scale(canvas.h);
        let cx = self.home * canvas.w as f32;
        canvas.text(cx, 0.03 * canvas.h as f32, scale, top, LETTERS);
        if let Some(words) = middle {
            let y = 0.5 * canvas.h as f32 - 3.5 * scale as f32;
            canvas.text(cx, y, scale, words, GOLD);
        }
    }
}

/// Gives a game that holds a [`Table`] in `table`, and has `play(dt, input)`, `begin_again()`,
/// `draw(&mut Canvas)` and `score()`, the whole of [`super::RoomGame`]. Methods of the trait it
/// answers itself follow the kind, after a semicolon.
macro_rules! table_game {
    ($game:ty, $kind:expr $(; $($extra:tt)*)?) => {
        impl $crate::arcade::RoomGame for $game {
            fn kind(&self) -> $crate::arcade::GameKind {
                $kind
            }
            fn step(&mut self, dt: f32, input: $crate::arcade::ArcadeInput) {
                let dt = self.table.begin(dt);
                if input.restart {
                    self.begin_again();
                } else {
                    self.play(dt, &input);
                }
            }
            fn restart(&mut self) {
                self.begin_again();
            }
            fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
                if let Some(mut canvas) =
                    $crate::arcade::render::Canvas::over_black(out, width, height)
                {
                    self.draw(&mut canvas);
                }
            }
            fn frame_size(&self) -> (u32, u32) {
                $crate::arcade::table::frame_of(self.table.aspect)
            }
            fn revision(&self) -> u64 {
                self.table.revision
            }
            fn steps(&self) -> u64 {
                self.table.steps
            }
            fn hud(&self) -> $crate::arcade::ArcadeHud {
                self.score()
            }
            fn take_rumble(&mut self) -> Option<$crate::game::RumblePulse> {
                self.table.rumble[0].take()
            }
            fn take_second_rumble(&mut self) -> Option<$crate::game::RumblePulse> {
                self.table.rumble[1].take()
            }
            fn take_sfx(&mut self) -> Vec<$crate::arcade::ArcadeSfx> {
                std::mem::take(&mut self.table.sfx)
            }
            fn set_difficulty(&mut self, difficulty: $crate::arcade::Difficulty) {
                if difficulty != self.table.difficulty {
                    self.table.difficulty = difficulty;
                    self.begin_again();
                }
            }
            fn difficulty(&self) -> $crate::arcade::Difficulty {
                self.table.difficulty
            }
            fn home_x(&self) -> f32 {
                self.table.home
            }
            fn paddle_x(&self) -> f32 {
                self.table.hands[0][0]
            }
            fn notice(&self) -> Option<String> {
                self.table.notice.clone()
            }
            $($($extra)*)?
        }
    };
}
pub(super) use table_game;

#[cfg(test)]
#[path = "table_tests.rs"]
pub(super) mod tests;
