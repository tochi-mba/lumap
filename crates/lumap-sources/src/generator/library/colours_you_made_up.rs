//! *Colours you made up*: a picture in strong, wrong colours with a dot to stare at, then the
//! same picture in greys, which tired eyes fill with the true colours for a few seconds.
//!
//! One round: the dot and the words "Look at the dot" are there first, the picture comes up
//! round them, holds for the staring time while the words fade away, turns to grey, fades out,
//! and after a dark rest the next of four pictures comes: balloons, poppies, beach huts, fruit.
//!
//! Each picture is painted once in its true colours, and both the pictures shown are worked
//! out from that one pixel by pixel, so their outlines are in exactly the same place. In linear
//! light a colour is a brightness and what it has besides, its tint. The first picture keeps
//! one brightness all over ([`EVEN`]) with every tint turned round; the grey keeps the true
//! brightness and no tint.
//!
//! Light and people: the change to grey takes [`TURN`] seconds and comes once a round, and the
//! shortest round is over 30 seconds at speed 1, so at the fastest speed there is (10) no place
//! gets brighter more than three times in three seconds. The rest comes and goes in
//! fades. Nothing is brighter than [`PALE`] or the grey of white ([`GREY_LIGHT`]).
//!
//! What it costs: a look-up a pixel. The pictures are painted once for a size and kept, and the
//! next one is painted during the dark rest.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::status::canvas::{Canvas as Light, Ink};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::PI;
use std::sync::{Arc, Mutex, PoisonError};

/// How long the picture is stared at once it is all there, in seconds at speed 1, where the
/// dial has not said otherwise.
const STARE: f64 = 20.0;
/// How long the picture takes to come up.
const FADE_IN: f64 = 2.0;
/// How long the change from colour to grey takes: at once, to anyone staring, without being
/// a cut.
const TURN: f64 = 0.25;
/// How long the grey picture stays, the change to it included, and how long it takes to go.
const GREY: f64 = 5.0;
const FADE_OUT: f64 = 1.5;
/// The dark rest for the eyes, and how long before its end the dot and the words come back.
const REST: f64 = 10.0;
const LEAD: f64 = 3.0;
/// How much of the staring time has gone when the words start to fade, and how long they take:
/// they are gone well before the grey, so that they leave no ghost of their own in it.
const WORDS_STAY: f64 = 0.6;
const WORDS_FADE: f64 = 1.0;

/// How many pictures there are.
const SCENES: i64 = 4;

/// How bright the coloured picture is all over, in linear light (0 to 1).
const EVEN: f64 = 0.25;
/// The most red, green or blue the coloured picture has, in linear light.
const MOST: f64 = 0.7;
/// How many times its true tint a colour is given when it is turned round, where the projector
/// has room for that: strong colours tire the eye soonest.
const STRENGTH: f64 = 1.6;
/// How much light of the true picture the grey one keeps, in linear light: a true white is
/// shown at 78 % of the projector's range.
const GREY_LIGHT: f64 = 0.57;

/// The dot: a pale disc with a dark middle, so that it shows on any colour. In units of the
/// picture's short side.
const DOT: f64 = 0.03;
const PUPIL: f64 = 0.012;
/// The soft light round the dot while there is no picture yet: how far, and how bright.
const GLOW: f64 = 0.1;
const GLOW_LIGHT: f64 = 0.16;
/// How bright the pale of the dot and the words is.
const PALE: f64 = 0.8;

/// What is written under the dot.
const WORDS: &str = "Look at the dot";
/// How wide the words are and how far under the dot, in units of the picture's short side.
const WORDS_WIDE: f32 = 0.8;
const WORDS_BELOW: f32 = 0.24;
/// The short side, in pixels, from which the words can be read: a tile in the Library is
/// smaller, and goes without.
const WORDS_FROM: u32 = 120;
/// The strength the words are written at: under the knee of the light canvas, so what it says
/// is still how much of a pixel a letter covers.
const WRITTEN: f32 = 0.75;

/// How many painted pictures are kept. A few surfaces of different shapes may show the look
/// at once, and each needs its own.
const KEEP: usize = 6;

/// Draws the look `t` seconds in, its staring time set at `dial` (0 to 1; `None` is the
/// look's own). It takes no notice of the music, on purpose: the eyes need the picture to hold
/// still.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    _pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let stare = GeneratorKind::ColoursYouMadeUp
        .dial()
        .map_or(STARE, |d| d.value(dial));
    timed(t, c, color, stare)
}

/// Draws the look with a staring time of `stare` seconds.
fn timed(t: f64, c: Canvas, color: [f32; 4], stare: f64) -> Frame {
    let m = moment(t, stare);
    if m.level <= 0.0 && m.dot <= 0.0 {
        return c.shade(color, |_, _| 0.0);
    }
    let still = kept(&c, m.scene);
    let wide = c.w as usize;
    let glow = GLOW_LIGHT * m.dot * (1.0 - m.level) * (1.0 - m.turned);
    c.paint(color, move |x, y| {
        let i = y as usize * wide + x as usize;
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let away = px.hypot(py);
        let mut rgb = [0.0; 3];
        if m.level > 0.0 {
            let grey = f64::from(still.grey[i]);
            rgb = mix(still.opposite[i].map(f64::from), [grey; 3], m.turned).map(|p| p * m.level);
        }
        if glow > 0.0 {
            let lit = glow * (-(away * away) / (GLOW * GLOW)).exp();
            rgb = rgb.map(|p| p + lit);
        }
        if m.words > 0.0 {
            if let Some(&[shade, letter]) = still.words.get(i) {
                let share =
                    |b: u8| (f64::from(b) / (255.0 * f64::from(WRITTEN))).min(1.0) * m.words;
                rgb = mix(rgb, [0.0; 3], 0.85 * share(shade));
                rgb = mix(rgb, [PALE; 3], share(letter));
            }
        }
        rgb = mix(rgb, [PALE; 3], m.dot * cover(DOT - away, c.px));
        mix(rgb, [0.02; 3], m.dot * cover(PUPIL - away, c.px))
    })
}

/// What is on the wall at one moment, each part 0 (not there) to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    /// Which picture: the one shown, or in the rest the one that comes next.
    scene: usize,
    /// How much of the picture is there.
    level: f64,
    /// How far it has turned from colour to grey.
    turned: f64,
    /// The words under the dot.
    words: f64,
    /// The dot.
    dot: f64,
}

/// How long one picture and its rest take, in seconds, for a staring time.
fn round(stare: f64) -> f64 {
    FADE_IN + stare + GREY + FADE_OUT + REST
}

/// What is on the wall `t` seconds in, for a staring time of `stare` seconds.
fn moment(t: f64, stare: f64) -> Moment {
    let whole = round(stare);
    let at = t.rem_euclid(whole);
    let nth = (t / whole).floor() as i64;
    let turn = FADE_IN + stare;
    let leave = turn + GREY;
    let dark = leave + FADE_OUT;
    let scene = |n: i64| n.rem_euclid(SCENES) as usize;
    if at >= dark {
        let back = smoothstep(whole - LEAD, whole, at);
        return Moment {
            scene: scene(nth + 1),
            level: 0.0,
            turned: 0.0,
            words: back,
            dot: back,
        };
    }
    let stays = 1.0 - smoothstep(leave, dark, at);
    let words_go = FADE_IN + WORDS_STAY * stare;
    Moment {
        scene: scene(nth),
        level: smoothstep(0.0, FADE_IN, at) * stays,
        turned: smoothstep(turn, turn + TURN, at),
        words: 1.0 - smoothstep(words_go, words_go + WORDS_FADE, at),
        dot: stays,
    }
}

/// One colour blended towards another: exactly `a` at 0 and exactly `b` at 1, so a grey is
/// grey to the last bit.
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t)
}

/// A part of a colour as light (sRGB's curve taken off).
fn to_light(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Light as a part of a colour (sRGB's curve put on).
fn from_light(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// How bright a colour of light is (WCAG's relative luminance).
fn brightness(light: [f64; 3]) -> f64 {
    0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
}

/// The colour that tires the eye for `rgb`: its tint turned round, as strong as the projector
/// has room for up to [`STRENGTH`], at the brightness every other colour here has. A tint adds
/// no brightness, so however strong it is made the picture stays even.
fn opposite(rgb: [f64; 3]) -> [f64; 3] {
    let light = rgb.map(to_light);
    let grey = brightness(light);
    let turned = light.map(|v| grey - v);
    let mut strength = STRENGTH;
    for part in turned {
        if part > 0.0 {
            strength = strength.min((MOST - EVEN) / part);
        } else if part < 0.0 {
            strength = strength.min(EVEN / -part);
        }
    }
    turned.map(|part| from_light(EVEN + strength * part))
}

/// `rgb` with no colour: its own brightness, held under full white.
fn grey_of(rgb: [f64; 3]) -> f64 {
    from_light(GREY_LIGHT * brightness(rgb.map(to_light)))
}

/// One picture worked out for one size: what the eye stares at, what it is shown next, and the
/// words.
struct Still {
    size: (u32, u32),
    scene: usize,
    /// The even picture in opposite colours, row by row.
    opposite: Vec<[f32; 3]>,
    /// The same picture in greys.
    grey: Vec<f32>,
    /// How dark the shade behind the words is and how much of a letter covers each pixel;
    /// empty on a picture too small to read them on.
    words: Vec<[u8; 2]>,
}

/// The pictures worked out so far, the one used last at the end.
static KEPT: Mutex<Vec<Arc<Still>>> = Mutex::new(Vec::new());

/// Picture `scene` for canvas `c`, worked out only if it is not kept.
fn kept(c: &Canvas, scene: usize) -> Arc<Still> {
    let mut all = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let found = all
        .iter()
        .position(|s| s.size == (c.w, c.h) && s.scene == scene);
    let still = match found {
        Some(i) => all.remove(i),
        None => Arc::new(still(c, scene)),
    };
    all.push(Arc::clone(&still));
    if all.len() > KEEP {
        all.remove(0);
    }
    still
}

/// Works picture `scene` out for canvas `c`.
fn still(c: &Canvas, scene: usize) -> Still {
    let truth = match scene {
        0 => balloons(*c),
        1 => poppies(*c),
        2 => beach_huts(*c),
        _ => fruit(*c),
    };
    let mut both = Still {
        size: (c.w, c.h),
        scene,
        opposite: Vec::with_capacity(truth.len()),
        grey: Vec::with_capacity(truth.len()),
        words: lettering(c),
    };
    let places = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y)));
    for ((x, y), rgb) in places.zip(truth) {
        let (u, v) = c.uv(x, y);
        let edge = c.vignette(u, v);
        both.opposite
            .push(opposite(rgb).map(|part| (part * edge) as f32));
        both.grey.push((grey_of(rgb) * edge) as f32);
    }
    both
}

/// The words for canvas `c`: for each pixel, how dark the shade behind them is and how much of
/// a letter covers it, as [`WRITTEN`] writes them. Empty when they could not be read.
fn lettering(c: &Canvas) -> Vec<[u8; 2]> {
    let short = c.w.min(c.h);
    if short < WORDS_FROM {
        return Vec::new();
    }
    let Some(font) = crate::banner::layout::font() else {
        return Vec::new();
    };
    let short = short as f32;
    let size = 100.0 * WORDS_WIDE * short / Light::measure(&font, WORDS, 100.0, 0.0).max(1.0);
    let at = (0.5 * c.w as f32, (0.5 * c.h as f32) + (WORDS_BELOW * short));
    let written = |ink: Ink| {
        let mut light = Light::new(c.w, c.h);
        light.text(&font, WORDS, at, size, 0.5, 0.0, ink);
        light.into_frame(1.0).rgba
    };
    let ink = Ink::new([1.0; 3], WRITTEN);
    let letters = written(ink);
    let shade = written(ink.glow(1.0, 0.03 * short));
    shade
        .chunks_exact(4)
        .zip(letters.chunks_exact(4))
        .map(|(s, l)| [s[3], l[3]])
        .collect()
}

/// A picture being painted in its true colours, one shape over another.
struct Painting {
    c: Canvas,
    dots: Vec<[f64; 3]>,
}

impl Painting {
    /// Starts with what is behind everything: `colour` of every place, 0 to 1 across and down.
    fn new(c: Canvas, colour: impl Fn(f64, f64) -> [f64; 3]) -> Self {
        let mut dots = Vec::with_capacity(c.w as usize * c.h as usize);
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                dots.push(colour(u, v));
            }
        }
        Self { c, dots }
    }

    /// Paints a shape whose middle is at `at` (0 to 1 across and down) and that goes `reach`
    /// from it. `inside` says how far a point is inside its edge and `colour` what colour it is
    /// there, both given how far the point is from the middle, in the square measure.
    fn shape(
        &mut self,
        at: (f64, f64),
        reach: (f64, f64),
        inside: impl Fn(f64, f64) -> f64,
        colour: impl Fn(f64, f64) -> [f64; 3],
    ) {
        let px = self.c.px;
        let dots = &mut self.dots;
        self.c
            .around(at, (reach.0 + px, reach.1 + px), |i, dx, dy| {
                let there = cover(inside(dx, dy), px);
                if there > 0.0 {
                    dots[i] = mix(dots[i], colour(dx, dy), there);
                }
            });
    }

    /// Paints an upright box of one colour, `half` its width and height.
    fn block(&mut self, at: (f64, f64), half: (f64, f64), rgb: [f64; 3]) {
        self.shape(
            at,
            half,
            |dx, dy| (half.0 - dx.abs()).min(half.1 - dy.abs()),
            |_, _| rgb,
        );
    }

    /// Paints a ball lit from the upper left, `r` half its width and height.
    fn ball(&mut self, at: (f64, f64), r: (f64, f64), rgb: [f64; 3]) {
        self.shape(
            at,
            r,
            |dx, dy| (1.0 - (dx / r.0).hypot(dy / r.1)) * r.0.min(r.1),
            |dx, dy| lit(rgb, 0.92 - 0.2 * (dx / r.0 + dy / r.1)),
        );
    }
}

/// `rgb` in more or less light.
fn lit(rgb: [f64; 3], light: f64) -> [f64; 3] {
    rgb.map(|part| (part * light).clamp(0.0, 1.0))
}

const RED: [f64; 3] = [0.92, 0.12, 0.08];
const ORANGE: [f64; 3] = [0.97, 0.5, 0.08];
const YELLOW: [f64; 3] = [0.98, 0.82, 0.14];
const GREEN: [f64; 3] = [0.3, 0.66, 0.2];
const BLUE: [f64; 3] = [0.14, 0.32, 0.86];
const PURPLE: [f64; 3] = [0.5, 0.2, 0.7];
const PINK: [f64; 3] = [0.96, 0.45, 0.65];
const CREAM: [f64; 3] = [0.97, 0.94, 0.86];
const WOOD: [f64; 3] = [0.62, 0.38, 0.18];

/// The sky, paler towards the ground.
fn sky(v: f64) -> [f64; 3] {
    mix([0.3, 0.58, 0.94], [0.62, 0.82, 0.97], v)
}

/// Half the width of a balloon of size 1 that is `y` under its middle: round above, narrowing
/// to its mouth below.
fn balloon_half(y: f64) -> f64 {
    if y <= 0.5 {
        (1.0 - y * y).max(0.0).sqrt()
    } else {
        0.866 - 0.725 * (y - 0.5)
    }
}

/// Hot-air balloons, striped, over green hills.
fn balloons(c: Canvas) -> Vec<[f64; 3]> {
    let mut p = Painting::new(c, |u, v| {
        let far = cover(v - 0.84 - 0.04 * (u * 7.0).sin(), c.dv);
        let near = cover(v - 0.92 - 0.03 * (u * 5.0 + 2.0).sin(), c.dv);
        let hills = mix(sky(v), [0.45, 0.72, 0.32], far);
        mix(hills, lit(GREEN, 0.8), near)
    });
    // Far ones first, so a near one hides them.
    for (at, r, one, other) in [
        ((0.53, 0.14), 0.07, ORANGE, CREAM),
        ((0.3, 0.7), 0.09, PINK, PURPLE),
        ((0.75, 0.66), 0.11, YELLOW, GREEN),
        ((0.8, 0.22), 0.13, PURPLE, YELLOW),
        ((0.2, 0.28), 0.16, RED, YELLOW),
    ] {
        p.shape(
            at,
            (r, 1.35 * r),
            |dx, dy| {
                let (x, y) = (dx.abs() / r, dy / r);
                let side = if y <= 0.5 {
                    1.0 - x.hypot(y)
                } else {
                    (balloon_half(y) - x).min(1.35 - y)
                };
                side * r
            },
            |dx, dy| {
                let across = dx / r / balloon_half(dy / r).max(0.2);
                let stripe = smoothstep(-0.2, 0.2, (across * 2.5 * PI).cos());
                lit(mix(other, one, stripe), 0.92 - 0.18 * (dx + dy) / r)
            },
        );
        p.block((at.0, at.1 + 1.5 * r / c.ay), (0.17 * r, 0.13 * r), WOOD);
    }
    p.dots
}

/// Red poppies in a green meadow.
fn poppies(c: Canvas) -> Vec<[f64; 3]> {
    const FLOWERS: [((f64, f64), f64); 8] = [
        ((0.1, 0.36), 0.06),
        ((0.64, 0.25), 0.07),
        ((0.34, 0.31), 0.085),
        ((0.86, 0.42), 0.11),
        ((0.15, 0.64), 0.11),
        ((0.9, 0.82), 0.09),
        ((0.33, 0.84), 0.12),
        ((0.68, 0.72), 0.14),
    ];
    let mut p = Painting::new(c, |u, v| {
        let meadow = cover(v - 0.44 - 0.03 * (u * 6.0).sin(), c.dv);
        mix(sky(1.6 * v), lit(GREEN, 1.25 - 0.45 * v), meadow)
    });
    for (at, r) in FLOWERS {
        // The stem, from the flower to the bottom of the picture.
        let down = 0.5 * (1.0 - at.1);
        p.block(
            (at.0, at.1 + down),
            (0.07 * r, down * c.ay),
            lit(GREEN, 0.55),
        );
    }
    for (at, r) in FLOWERS {
        p.shape(
            at,
            (r, r),
            |dx, dy| {
                // Four petals, one to each corner.
                let petal = (dx.abs() - 0.4 * r).hypot(dy.abs() - 0.36 * r);
                (0.55 * r - petal).max(0.4 * r - dx.hypot(dy))
            },
            |dx, dy| lit(RED, 0.72 + 0.3 * dx.hypot(dy) / r),
        );
        p.ball(at, (0.22 * r, 0.22 * r), [0.1, 0.08, 0.1]);
    }
    p.dots
}

/// A row of striped beach huts on the sand, the sea behind them.
fn beach_huts(c: Canvas) -> Vec<[f64; 3]> {
    let mut p = Painting::new(c, |_, v| {
        let sea = mix(sky(1.5 * v), [0.1, 0.45, 0.62], cover(v - 0.44, c.dv));
        mix(sea, [0.93, 0.8, 0.5], cover(v - 0.6, c.dv))
    });
    for (k, rgb) in [RED, BLUE, YELLOW, GREEN, PINK].into_iter().enumerate() {
        let u = (k as f64 + 0.5) / 5.0;
        let (wide, tall) = (0.078 * c.ax, 0.18 * c.ay);
        p.shape(
            (u, 0.62),
            (wide, tall),
            |dx, dy| (wide - dx.abs()).min(tall - dy.abs()),
            |dx, _| {
                let stripe = smoothstep(-0.2, 0.2, (dx / wide * 3.0 * PI).cos());
                mix(CREAM, rgb, stripe)
            },
        );
        p.block(
            (u, 0.7),
            (0.36 * wide, 0.1 * c.ay),
            lit(mix(rgb, WOOD, 0.3), 0.6),
        );
        // The roof: a gable a little wider than the hut.
        let (eave, rise) = (1.2 * wide, 0.085 * c.ay);
        p.shape(
            (u, 0.36),
            (eave, rise),
            |dx, dy| {
                let down = 0.5 * (dy / rise + 1.0);
                (eave * down - dx.abs()).min(rise - dy)
            },
            |_, _| lit(rgb, 0.75),
        );
    }
    p.dots
}

/// Fruit on a wooden table, grapes hanging over it.
fn fruit(c: Canvas) -> Vec<[f64; 3]> {
    let mut p = Painting::new(c, |_, v| {
        mix(
            [0.5, 0.78, 0.76],
            lit(WOOD, 1.35 - 0.4 * v),
            cover(v - 0.62, c.dv),
        )
    });
    // The bunch: rows of four, three, two and one.
    for row in 0..4u32 {
        let many = 4 - row;
        for k in 0..many {
            let along = (f64::from(k) - 0.5 * f64::from(many - 1)) * 0.078;
            let at = (0.5 + along / c.ax, 0.12 + 0.068 * f64::from(row) / c.ay);
            p.ball(at, (0.046, 0.046), PURPLE);
        }
    }
    let leaf = [0.24, 0.55, 0.2];
    p.ball((0.5, 0.05), (0.13, 0.045), leaf);
    p.ball((0.2, 0.58), (0.15, 0.15), ORANGE);
    p.ball((0.82, 0.56), (0.15, 0.15), RED);
    p.block((0.82, 0.56 - 0.16 / c.ay), (0.008, 0.035), lit(WOOD, 0.5));
    p.ball(
        (0.82 + 0.05 / c.ax, 0.56 - 0.17 / c.ay),
        (0.05, 0.022),
        leaf,
    );
    p.ball((0.62, 0.72), (0.12, 0.12), [0.55, 0.8, 0.2]);
    p.ball((0.38, 0.8), (0.14, 0.095), YELLOW);
    p.dots
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "colours_you_made_up_tests.rs"]
mod tests;
