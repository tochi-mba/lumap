//! What the games steered over the room's surfaces share: which surfaces they are played on
//! ([`places`], whatever the room offers), the players' cursors, a seeded generator, the queues
//! of sound and rumble, and the counters the editor reads. A game holds a [`Table`] and adds
//! its own rules; [`table_game`] gives it the rest of [`super::RoomGame`].

use super::geom;
use super::players::{colour, draw_mark, seated, MAX_PLAYERS};
use super::render::{depth_in, hud_scale, turn_of, Canvas};
use super::types::SurfaceZone;
use super::{
    picture_shape, room, ArcadeInput, Difficulty, GameSound, Held, FRAME_HEIGHT, SURE_OF_PLAYER,
};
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
pub(super) const P1: [u8; 3] = super::PLAYER_COLOURS[0];
/// Player 2's colour.
#[cfg(test)]
pub(super) const P2: [u8; 3] = super::PLAYER_COLOURS[1];
/// The score's letters.
pub(super) const LETTERS: [u8; 3] = [236, 240, 245];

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
    let mapped: Vec<SurfaceZone> = kit
        .surfaces
        .iter()
        .filter(|s| !(s.bounds[2] >= 0.92 && s.bounds[3] >= 0.92))
        .filter(|s| s.corners.iter().flatten().all(|v| v.is_finite()))
        .filter(|s| area(&s.corners, aspect) > 1e-6)
        .map(|s| zone(s.corners, s.bounds))
        .collect();
    let found = mapped.len();
    let thin = |z: &SurfaceZone| {
        let [w, h] = sides(&z.corners, aspect);
        w.min(h) < LEAST_SIDE
    };
    let mut zones: Vec<SurfaceZone> = mapped.iter().filter(|z| !thin(z)).cloned().collect();
    if zones.is_empty() {
        zones = mapped;
    }
    let clear = if zones.is_empty() {
        room::good_places(kit)
    } else {
        Vec::new()
    };
    if zones.is_empty() {
        let panels = if clear.is_empty() {
            &OWN_PANELS[..]
        } else {
            &clear[..]
        };
        zones = panels.iter().map(|&b| SurfaceZone::upright(b)).collect();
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
    let notice = if !clear.is_empty() {
        Some("no mapped surfaces yet, so it uses the clearest places on your wall".to_string())
    } else if found == 0 {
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

/// What part of the stage's width the words are kept inside: the picture of the projector in
/// front of the player, for a line over two of them is cut where they meet or leave a gap.
/// The whole width when the game has one surface to itself.
pub(super) fn words_span(kit: &StageKit) -> [f32; 2] {
    let home = home_of(kit);
    let off = |r: &&[f32; 4]| (r[0] + 0.5 * r[2] - home).abs();
    // The words are along the top, so a projector that starts further down does not show them.
    let there = kit.projectors.iter().filter(|r| r[1] <= 0.02 && r[2] > 0.0);
    there
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .map_or([0.0, 1.0], |r| [r[0].max(0.0), (r[0] + r[2]).min(1.0)])
}

/// The widest part of `span` without clutter between `top` and `bottom` down the stage: nothing
/// is lit there, so words would have a hole.
pub(super) fn clear_span(kit: &StageKit, span: [f32; 2], top: f32, bottom: f32) -> [f32; 2] {
    let dark = kit.room_features.iter().filter(|f| f.keep_dark);
    let mut gaps = vec![span];
    for feature in dark {
        let ends = |k: usize| {
            let along = feature.outline_flat.iter().skip(k).step_by(2);
            along.fold([1.0_f32, 0.0_f32], |[lo, hi], &v| [lo.min(v), hi.max(v)])
        };
        let ([x0, x1], [y0, y1]) = (ends(0), ends(1));
        if y0 < bottom && y1 > top {
            gaps = gaps
                .iter()
                .flat_map(|&[lo, hi]| [[lo, hi.min(x0)], [lo.max(x1), hi]])
                .filter(|[lo, hi]| hi > lo)
                .collect();
        }
    }
    let wide = |g: &[f32; 2]| g[1] - g[0];
    let widest = gaps.into_iter().max_by(|a, b| wide(a).total_cmp(&wide(b)));
    // With next to nothing left, words with a hole are better than words nobody can read.
    widest
        .filter(|g| wide(g) >= 0.25 * wide(&span))
        .unwrap_or(span)
}

/// Where nothing is lit, `[left, top, right, bottom]`: the clutter, and the band of the scores,
/// which no ring covers.
pub(super) fn dark_boxes(kit: &StageKit) -> Vec<[f32; 4]> {
    let dark = kit.room_features.iter().filter(|f| f.keep_dark);
    let clutter = dark.filter(|f| f.outline_flat.len() >= 6).map(|f| {
        let low = |k: usize| {
            let along = f.outline_flat.iter().skip(k).step_by(2);
            along.fold(1.0_f32, |a, &v| a.min(v))
        };
        let high = |k: usize| {
            let along = f.outline_flat.iter().skip(k).step_by(2);
            along.fold(0.0_f32, |a, &v| a.max(v))
        };
        [low(0), low(1), high(0), high(1)]
    });
    let [left, right] = words_span(kit);
    clutter.chain([[left, -1.0, right, SCORE_BAND]]).collect()
}

/// How far down the scores reach, in stage heights.
const SCORE_BAND: f32 = 0.1;
/// How far from the dark a ring is kept, in stage heights: its own size.
const RING: f32 = 0.03;

/// Where the ring of a player who is at `at` is drawn: there, or at the nearest lit place when
/// that is in one of the `dark` boxes, so nobody loses sight of themselves. Where they are for
/// the game does not change.
pub(super) fn in_sight(dark: &[[f32; 4]], at: [f32; 2], aspect: f32) -> [f32; 2] {
    let grow = [RING / aspect, RING];
    let mut seen = at;
    // A way out of one box may lead into the next.
    for _ in 0..4 {
        let inside = |[x0, y0, x1, y1]: &&[f32; 4]| {
            (x0 - grow[0]..x1 + grow[0]).contains(&seen[0])
                && (y0 - grow[1]..y1 + grow[1]).contains(&seen[1])
        };
        let Some(&[x0, y0, x1, y1]) = dark.iter().find(inside) else {
            return seen;
        };
        let ways = [
            [x0 - 1.01 * grow[0], seen[1]],
            [x1 + 1.01 * grow[0], seen[1]],
            [seen[0], y0 - 1.01 * grow[1]],
            [seen[0], y1 + 1.01 * grow[1]],
        ];
        let on_stage = |p: &[f32; 2]| p.iter().all(|v| (0.0..=1.0).contains(v));
        let far = |p: &[f32; 2]| geom::apart(*p, at, aspect);
        let ways = ways.into_iter().filter(on_stage);
        match ways.min_by(|a, b| far(a).total_cmp(&far(b))) {
            Some(way) => seen = way,
            None => return at,
        }
    }
    seen
}

/// Where a line in the middle of the picture goes.
pub(super) fn middle_span(kit: &StageKit) -> [f32; 2] {
    clear_span(kit, words_span(kit), 0.44, 0.56)
}

/// `home`, moved so that `half` to either side of it is inside `span`; its middle when that is
/// too narrow.
fn kept_in(span: [f32; 2], home: f32, half: f32) -> f32 {
    let (lo, hi) = (span[0] + half, span[1] - half);
    if lo < hi {
        home.clamp(lo, hi)
    } else {
        0.5 * (span[0] + span[1])
    }
}

/// How much wall one player takes up beside another, in stage heights either way.
const ELBOW_ROOM: f32 = 0.22;

/// How many can play on the surfaces in `kit` without standing on each other: never fewer than
/// two, who need not be in one place at once.
#[must_use]
pub fn room_for(kit: &StageKit) -> u8 {
    let aspect = picture_shape(kit);
    let zones = places(kit, aspect, 1, 12).zones;
    let each = zones.iter().map(|z| {
        let [w, h] = sides(&z.corners, aspect).map(|s| (s / ELBOW_ROOM).floor().max(1.0));
        (w * h) as usize
    });
    each.sum::<usize>().clamp(2, MAX_PLAYERS) as u8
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

/// How fast Player 1's cursor follows a pointer: faster than a stick alone, as fast as one in a
/// race, so nobody has the better controller.
pub(super) fn pointer_speed(input: &ArcadeInput) -> f32 {
    if input.alone() {
        POINTER_SPEED
    } else {
        CURSOR_SPEED
    }
}

/// Moves Player 1's cursor `at`: by keys, else the stick, else towards a pointer at
/// `pointing` stage heights a second.
pub(super) fn steer_cursor(
    at: &mut [f32; 2],
    input: &ArcadeInput,
    dt: f32,
    aspect: f32,
    pointing: f32,
) {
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
        let most = pointing * dt;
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

/// Where everybody's cursor begins, with Player 1's at `home` across: Player 2 beside them, the
/// others in a row below.
pub(super) fn starts(home: f32) -> [[f32; 2]; MAX_PLAYERS] {
    let beside = if home <= 0.5 { home + 0.2 } else { home - 0.2 };
    let row = 0.84 / (MAX_PLAYERS - 3) as f32;
    std::array::from_fn(|p| match p {
        0 => [home, 0.8],
        1 => [beside, 0.8],
        _ => [0.08 + row * (p - 2) as f32, 0.9],
    })
}

/// A line of `parts` along the top, in front of the player at `home` across, each in its own
/// colour, a player's after their shape where there is room for it. Nothing shines through it.
/// The letters are smaller when there are too many to fit. Every score has room for `digits`
/// digits, so neither the size nor the places change while the scores do.
pub(super) fn draw_line(
    canvas: &mut Canvas<'_>,
    home: f32,
    digits: usize,
    parts: &[([u8; 3], String)],
) {
    let w = canvas.w as f32;
    let span = canvas.span;
    let Line {
        scale,
        marked,
        total,
        slots,
    } = line_of((span[1] - span[0]) * w, canvas.h, digits, parts);
    let half = 0.5 * (total * scale) as f32;
    let margin = half + 4.0 * scale as f32;
    let middle = kept_in(span, home, margin / w) * w;
    let mut x = middle - half;
    canvas.clip = None;
    let (s, top) = (scale as f32, 0.03 * canvas.h as f32);
    let [x0, y0] = [x - 2.0 * s, top - 2.0 * s];
    let [x1, y1] = [middle + half + 2.0 * s, top + 9.0 * s];
    canvas.quad([[x0, y0], [x1, y0], [x1, y1], [x0, y1]], 0.5, [0; 3], 1.0);
    for ((rgb, words), slot) in parts.iter().zip(slots) {
        if let Some(player) = player_of(*rgb).filter(|_| marked) {
            draw_mark(canvas, player, [x + 3.5 * s, top + 3.5 * s], [2.6 * s; 2]);
            x += MARK as f32 * s;
        }
        let long = (super::hud_font::layout(words).1 * scale) as f32;
        canvas.text(x + 0.5 * long, top, scale, words, *rgb);
        x += ((slot + GAP) * scale) as f32;
    }
}

/// Between two parts of the line along the top, in cells.
const GAP: i32 = 9;
/// A player's shape before their score, with the gap after it, in cells.
const MARK: i32 = 11;

/// Whose colour `rgb` is.
fn player_of(rgb: [u8; 3]) -> Option<usize> {
    (0..MAX_PLAYERS).find(|&p| colour(p) == rgb)
}

/// How the line along the top is laid: pixels a cell, whether the players' shapes are in it,
/// and how many cells all of it and each part take.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Line {
    scale: i32,
    marked: bool,
    total: i32,
    slots: Vec<i32>,
}

/// Lays `parts` out on `room` pixels of a picture `height` tall, each as wide as it can get
/// with `digits` digits to a score.
pub(super) fn line_of(room: f32, height: u32, digits: usize, parts: &[([u8; 3], String)]) -> Line {
    let slots: Vec<i32> = parts
        .iter()
        .map(|(rgb, words)| {
            // What has no player's colour is the line of one alone, where there is room.
            let digits = if player_of(*rgb).is_some() { digits } else { 2 };
            super::hud_font::layout(&widest(words, digits)).1
        })
        .collect();
    let total = slots.iter().map(|slot| slot + GAP).sum::<i32>() - GAP;
    let marks = parts.iter().filter(|(rgb, _)| player_of(*rgb).is_some());
    let marks = marks.count() as i32;
    let sized = |total: i32| {
        let fits = room as i32 / (total + 8).max(1);
        hud_scale(height).min(fits).max(1)
    };
    // The shapes may cost the letters one size, no more.
    let marked = marks > 0 && sized(total + marks * MARK) + 1 >= sized(total);
    let total = total + if marked { marks * MARK } else { 0 };
    Line {
        scale: sized(total),
        marked,
        total,
        slots,
    }
}

/// `words` with every number as wide as it gets: at least `digits` digits, all of the widest.
/// A player's name stays as it is, and a clock as long as it is.
fn widest(words: &str, digits: usize) -> String {
    let each = words.split(' ').map(|word| {
        let count = word.chars().filter(char::is_ascii_digit).count();
        if count == 0 || word.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return word.to_string();
        }
        let wide = word.replace(|c: char| c.is_ascii_digit(), "8");
        if word.contains(':') {
            return wide;
        }
        "8".repeat(digits.saturating_sub(count)) + &wide
    });
    each.collect::<Vec<_>>().join(" ")
}

/// What a game played over the room's surfaces carries besides its own rules.
#[derive(Debug, Clone)]
pub(super) struct Table {
    /// The picture's width over its height, on the wall.
    pub aspect: f32,
    pub home: f32,
    /// What part of the stage's width the words keep to ([`words_span`]).
    pub span: [f32; 2],
    /// The same for the line in the middle, beside the clutter there.
    pub middle: [f32; 2],
    /// Where nothing is lit ([`dark_boxes`]).
    pub dark: Vec<[f32; 4]>,
    /// What somebody last pressed something on.
    pub held: Held,
    /// How many digits a player's score can have: the line along the top has room for them.
    pub digits: usize,
    pub zones: Vec<SurfaceZone>,
    pub notice: Option<String>,
    /// The players' cursors.
    pub hands: [[f32; 2]; MAX_PLAYERS],
    /// Who plays.
    pub here: [bool; MAX_PLAYERS],
    pub clock: f32,
    pub difficulty: Difficulty,
    pub steps: u64,
    pub revision: u64,
    pub rumble: [Option<RumblePulse>; MAX_PLAYERS],
    pub sfx: Vec<GameSound>,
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
            span: words_span(kit),
            middle: middle_span(kit),
            dark: dark_boxes(kit),
            held: Held::Keys,
            digits: 2,
            zones,
            notice,
            hands: starts(0.5),
            here: std::array::from_fn(|p| p == 0),
            clock: 0.0,
            difficulty: Difficulty::Normal,
            steps: 0,
            revision: 0,
            rumble: [None; MAX_PLAYERS],
            sfx: Vec::new(),
            rng: SEED,
        };
        table.clear();
        table
    }

    /// Begins again: the cursors home and nothing left to hear or feel.
    pub fn clear(&mut self) {
        self.revision += 1;
        self.rumble = [None; MAX_PLAYERS];
        self.sfx.clear();
        self.hands = starts(self.home);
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

    /// Seats everybody who plays now.
    pub fn seat(&mut self, input: &ArcadeInput) {
        self.here = std::array::from_fn(|p| input.plays(p));
    }

    /// Whoever plays no longer is out of the game; nobody comes in.
    pub fn leave(&mut self, input: &ArcadeInput) {
        for p in 0..MAX_PLAYERS {
            self.here[p] &= input.plays(p);
        }
    }

    /// How many play.
    pub fn crowd(&self) -> usize {
        seated(self.here).count()
    }

    /// Moves the cursors of a game that is a race. Alone, pressing while pointing puts Player
    /// 1's where it points first, so a click lands on what was clicked; against others nobody
    /// jumps.
    pub fn steer(&mut self, input: &ArcadeInput, dt: f32) {
        self.steer_at(input, dt, input.alone());
    }

    /// Moves the cursors of a game played in turns: a pointer is quick and a click lands,
    /// however many play.
    pub fn steer_in_turn(&mut self, input: &ArcadeInput, dt: f32) {
        self.steer_at(input, dt, true);
    }

    fn steer_at(&mut self, input: &ArcadeInput, dt: f32, jumps: bool) {
        let at = &mut self.hands[0];
        if let Some(want) = pointed(input, *at).filter(|_| input.launch && jumps) {
            *at = want;
        } else {
            let pointing = if jumps { POINTER_SPEED } else { CURSOR_SPEED };
            steer_cursor(at, input, dt, self.aspect, pointing);
        }
        for p in 1..MAX_PLAYERS {
            if let Some(aim) = input.aim(p) {
                let stick = [aim.axis_x, aim.axis_y];
                push_cursor(&mut self.hands[p], stick, CURSOR_SPEED * dt, self.aspect);
            }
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

    pub fn play_sfx(&mut self, sfx: impl Into<GameSound>) {
        if self.sfx.len() < 32 {
            self.sfx.push(sfx.into());
        }
    }

    pub fn buzz(&mut self, player: usize, pulse: RumblePulse) {
        if let Some(slot) = self.rumble.get_mut(player) {
            *slot = Some(slot.map_or(pulse, |prev| prev.merge(pulse)));
        }
    }

    /// The same for everybody who plays.
    pub fn buzz_all(&mut self, pulse: RumblePulse) {
        for p in seated(self.here) {
            self.buzz(p, pulse);
        }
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

    /// Where the ring of player `n` is drawn ([`in_sight`]).
    pub fn seen(&self, n: usize) -> [f32; 2] {
        in_sight(&self.dark, self.hands[n], self.aspect)
    }

    /// A ring in `rgb` with player `n`'s own mark in it, where they are.
    pub fn draw_hand(&self, canvas: &mut Canvas<'_>, n: usize, radius: f32, rgb: [u8; 3]) {
        canvas.clip = None;
        let at = canvas.at(self.seen(n));
        let ring = self.round(canvas, radius);
        let half = 1.8 * canvas.unit();
        canvas.ring(at, ring, half, rgb, 0.9);
        draw_mark(canvas, n, at, self.round(canvas, 0.009));
    }

    /// Along the top: what `says` gives for everybody who plays, each in their colour, and
    /// then `last`.
    pub fn draw_everybody(
        &self,
        canvas: &mut Canvas<'_>,
        says: impl Fn(usize) -> String,
        last: Option<String>,
    ) {
        let mut parts: Vec<_> = seated(self.here).map(|p| (colour(p), says(p))).collect();
        parts.extend(last.map(|words| (LETTERS, words)));
        self.draw_parts(canvas, &parts);
    }

    /// `parts` along the top, each in its colour, on one projector.
    pub fn draw_parts(&self, canvas: &mut Canvas<'_>, parts: &[([u8; 3], String)]) {
        canvas.span = self.span;
        draw_line(canvas, self.home, self.digits, parts);
    }

    /// The middle of something `half` wide to either side, in front of the player and on one
    /// projector.
    pub fn beside(&self, half: f32) -> f32 {
        kept_in(self.span, self.home, half)
    }

    /// The middle and half the width of the bar under the words that is `left` (0 to 1) long.
    pub fn bar(&self, left: f32) -> (f32, f32) {
        let most = (0.4 * (self.span[1] - self.span[0])).min(0.1);
        (self.beside(most + 0.02 * most / 0.1), most * left)
    }

    /// The line along the top in front of the player, and (if any) the one in the middle.
    pub fn draw_words(&self, canvas: &mut Canvas<'_>, top: &str, middle: Option<&str>) {
        self.draw_parts(canvas, &[(LETTERS, top.to_string())]);
        self.draw_middle(canvas, middle);
    }

    /// The line in the middle, if any, over everything else.
    pub fn draw_middle(&self, canvas: &mut Canvas<'_>, middle: Option<&str>) {
        canvas.span = self.middle;
        canvas.held = self.held;
        let scale = hud_scale(canvas.h);
        let cx = self.home * canvas.w as f32;
        if let Some(words) = middle {
            let y = 0.5 * canvas.h as f32 - 3.5 * scale as f32;
            canvas.told(cx, y, scale, words, GOLD);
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
                self.table.held = input.held;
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
            fn take_player_rumble(&mut self, player: usize) -> Option<$crate::game::RumblePulse> {
                self.table.rumble.get_mut(player)?.take()
            }
            fn take_sounds(&mut self) -> Vec<$crate::arcade::GameSound> {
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
