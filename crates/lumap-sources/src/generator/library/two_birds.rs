//! *Two birds on a wire*: a thin wire sags between the picture's two top corners with a small
//! bird on it at each side. They look about and preen, one at a time and with long pauses. Now
//! and then one of them shuffles a little nearer, stops, and pretends to look at something
//! else. At the end of the evening they touch, the wire sags a little more, and the shy one
//! falls asleep on the other, who later leans down and comes up with a twig.
//!
//! Everything is in the timing. The look's clock is cut into slots of [`SLOT`] seconds and a
//! slot holds at most one thing, done by one bird, so two things never happen at once. A pose
//! is eased into and out of inside its slot, and a shuffle only ever closes the gap.
//!
//! Dark birds do not show on black, so a bird is a lit rim, a pale breast and a faint body. The
//! light on them never changes with the music: a song makes them bob on the wire (the shy one
//! late), it does not make them brighter.
//!
//! What it costs: the wire is a few pixels a column and each bird only the pixels round it; the
//! rest of the picture is black.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::hash;
use super::super::scratch;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// How long the evening lasts at speed 1 unless its dial says, in minutes: from far apart to
/// touching.
const MINUTES: f64 = 30.0;
/// One thing happens in this many seconds, or nothing does.
const SLOT: f64 = 8.0;
/// How many shuffles bring the birds together, the shy one first and last.
const SHUFFLES: i64 = 7;
/// The bird on the left, and the one on the right who falls asleep.
const BOLD: usize = 0;
const SHY: usize = 1;
/// How many of the [`SHUFFLES`] each bird makes.
const STEPS_EACH: [f64; 2] = [3.0, 4.0];
/// How far apart the birds' feet are once they touch, in bird sizes.
const TOUCH: f64 = 1.04;
/// How many slots after they touch the twig is fetched.
const TWIG_SLOT: i64 = 4;
/// How late on the beat the shy one bobs, as a share of a beat.
const LATE: f64 = 0.12;
/// Where the drawing of a bird is centred over its feet, in bird sizes.
const MIDDLE: f64 = 0.85;

/// How bright each part is before the tint. None is near full light.
const WIRE: f64 = 0.45;
const BODY: f64 = 0.1;
const RIM: f64 = 0.75;
const BREAST: f64 = 0.78;
const LEG: f64 = 0.4;
const EYE: f64 = 0.85;

/// How a bird holds itself.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    /// Which way it faces: 1 towards the other bird, 0 out of the wall, -1 away.
    face: f64,
    /// How high its head is held: 0 at rest, below for a head that is down.
    up: f64,
    /// How far its head reaches towards the other bird (below 0: away from it).
    reach: f64,
    /// How far its feathers are fluffed up, 0 to 1.
    puff: f64,
    /// How open its eyes are, 0 to 1.
    eye: f64,
}

/// How a bird sits while nothing happens, and once the other sits against it.
const REST: Pose = pose(0.45, 0.0, 0.0, 0.0, 1.0);
const CLOSE: Pose = pose(0.2, 0.0, 0.0, 0.3, 1.0);
/// The six things a bird does: a look at the other, a look away (nothing to see here), a look
/// up, a preen, the lean down for the twig, and falling asleep.
const AT_OTHER: Pose = pose(1.0, 0.3, 0.3, 0.0, 1.0);
const AWAY: Pose = pose(-0.9, 0.5, 0.0, 0.0, 1.0);
const LOOK_UP: Pose = pose(0.3, 1.0, -0.2, 0.0, 1.0);
const PREEN: Pose = pose(-0.5, -1.6, -0.2, 0.5, 0.3);
const LEAN: Pose = pose(-1.0, -4.0, -1.4, 0.0, 1.0);
const ASLEEP: Pose = pose(0.3, -0.9, 1.1, 0.8, 0.0);

/// A [`Pose`], its parts in the order they are declared.
const fn pose(face: f64, up: f64, reach: f64, puff: f64, eye: f64) -> Pose {
    Pose {
        face,
        up,
        reach,
        puff,
        eye,
    }
}

impl Pose {
    /// The pose `k` of the way (0 to 1) from this one to `to`.
    fn towards(self, to: Self, k: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * k;
        pose(
            mix(self.face, to.face),
            mix(self.up, to.up),
            mix(self.reach, to.reach),
            mix(self.puff, to.puff),
            mix(self.eye, to.eye),
        )
    }
}

/// Where the evening has got to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Evening {
    /// How much of its way to the other each bird has shuffled, 0 to 1.
    gone: [f64; 2],
    /// How far the two have settled against each other, 0 to 1.
    settled: f64,
    /// How fast asleep the shy one is, 0 to 1.
    asleep: f64,
    /// How much of the twig there is to see, 0 to 1.
    twig: f64,
    pose: [Pose; 2],
}

/// How many slots an evening of `minutes` has: never so few that a shuffle and the look away
/// after it would run into the next shuffle.
fn slots_in(minutes: f64) -> i64 {
    ((minutes * 60.0 / SLOT).floor() as i64).max(2 * SHUFFLES)
}

/// The slot of an evening of `slots` that shuffle `k` is in. The last is the evening's last.
fn shuffle_slot(k: i64, slots: i64) -> i64 {
    (k + 1) * slots / SHUFFLES - 1
}

/// Which bird makes shuffle `k`: they take turns, the shy one first.
fn mover(k: i64) -> usize {
    if k % 2 == 0 {
        SHY
    } else {
        BOLD
    }
}

/// How much of a shuffle is done `x` slots after it starts: three little sidesteps, each eased,
/// never one back.
fn sidestep(x: f64) -> f64 {
    let steps = (x / 0.6).clamp(0.0, 1.0) * 3.0;
    (steps.floor() + smoothstep(0.0, 1.0, steps.fract())) / 3.0
}

/// The pose slot `n` of an evening of `slots` holds, and whose it is. `None` while nobody poses:
/// a pause, a shuffle, or the two settling down at the end.
fn act(n: i64, slots: i64) -> Option<(usize, Pose)> {
    for k in 0..SHUFFLES {
        let at = shuffle_slot(k, slots);
        if n == at {
            return None;
        }
        if n == at + 1 && k + 1 < SHUFFLES {
            return Some((mover(k), AWAY));
        }
    }
    let pick = hash(n, 223, 2);
    if n >= slots {
        // They touch, and the shy one falls asleep: from here on only the other moves.
        return match n - slots {
            0 | 1 => None,
            TWIG_SLOT => Some((BOLD, LEAN)),
            _ if hash(n, 211, 1) < 0.5 => None,
            _ => Some((BOLD, if pick < 0.5 { LOOK_UP } else { AWAY })),
        };
    }
    if hash(n, 211, 1) < 0.35 {
        return None;
    }
    let who = if hash(n, 227, 3) < 0.5 { BOLD } else { SHY };
    let what = match (pick * 4.0) as u32 {
        0 => AT_OTHER,
        1 => AWAY,
        2 => LOOK_UP,
        _ => PREEN,
    };
    Some((who, what))
}

/// Where an evening of `minutes` has got to `t` seconds in.
fn evening(t: f64, minutes: f64) -> Evening {
    let slots = slots_in(minutes);
    let now = t.max(0.0) / SLOT;
    let mut gone = [0.0_f64; 2];
    for k in 0..SHUFFLES {
        let who = mover(k);
        gone[who] += sidestep(now - shuffle_slot(k, slots) as f64) / STEPS_EACH[who];
    }
    let after = now - slots as f64;
    let settled = smoothstep(0.0, 0.6, after);
    let asleep = smoothstep(1.0, 1.8, after);
    let rest = REST.towards(CLOSE, settled);
    let mut pose = [rest, rest.towards(ASLEEP, asleep)];
    if let Some((who, what)) = act(now.floor() as i64, slots) {
        let part = now.fract();
        let k = smoothstep(0.04, 0.2, part) * (1.0 - smoothstep(0.6, 0.8, part));
        pose[who] = pose[who].towards(what, k);
    }
    Evening {
        gone: gone.map(|g| g.min(1.0)),
        settled,
        asleep,
        // It is picked up while the head is right down.
        twig: smoothstep(0.35, 0.5, after - TWIG_SLOT as f64),
        pose,
    }
}

/// The wire and the birds' places on it, in the square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    /// How big a bird is: its body is about this wide.
    size: f64,
    /// Half the wire's span, and how high up its two ends are.
    half: f64,
    top: f64,
    /// How far its middle hangs under its ends.
    sag: f64,
    /// Where across each bird stands.
    x: [f64; 2],
}

impl Place {
    /// Where everything is on canvas `c` at `e`. On a small picture (a tile in the Library) the
    /// birds are drawn larger, so they are still birds.
    fn on(c: &Canvas, e: &Evening) -> Self {
        let size = (7.0 * c.px).clamp(0.08, 0.16);
        let half = 0.5 * c.ax;
        let far = half - (0.18 * c.ax).max(1.3 * size);
        let near = 0.5 * TOUCH * size;
        let from_middle = |gone: f64| far - (far - near) * gone;
        // Low enough that a bird near the wire's end is all in the picture.
        let hang = (2.8 * size).max(0.24);
        let closer = 0.5 * (e.gone[BOLD] + e.gone[SHY]);
        Self {
            size,
            half,
            top: -0.5 * c.ay,
            sag: hang * (1.0 + 0.04 * closer + 0.15 * e.settled),
            x: [-from_middle(e.gone[BOLD]), from_middle(e.gone[SHY])],
        }
    }

    /// How far down the wire is at `x`: steep by its ends and nearly flat along the middle, as
    /// a light wire hangs with weights on it.
    fn wire(&self, x: f64) -> f64 {
        self.top + self.sag * (1.0 - (x / self.half).abs().powi(3))
    }

    /// How steep the wire is at `x`.
    fn slope(&self, x: f64) -> f64 {
        -3.0 * self.sag * (x / self.half) * (x / self.half).abs() / self.half
    }

    /// Where the two feet of bird `who` hold the wire.
    fn feet(&self, who: usize) -> [(f64, f64); 2] {
        [-0.16, 0.16].map(|o| {
            let x = self.x[who] + o * self.size;
            (x, self.wire(x))
        })
    }
}

/// How far each bird dips with the music, in bird sizes: lowest on the beat, the shy one a
/// little late, and half as far in its sleep. Nothing while nothing plays. It follows the
/// beat's phase, which comes round smoothly, so nobody ever jumps.
fn bob(pulse: AudioPulse, asleep: f64) -> [f64; 2] {
    let level = 0.05 * smoothstep(0.02, 0.3, f64::from(pulse.bass));
    let beat = f64::from(pulse.beat_phase);
    let dip = |late: f64| level * (0.5 + 0.5 * (TAU * (beat - late)).cos());
    [dip(0.0), dip(LATE) * (1.0 - 0.5 * asleep)]
}

/// Lays `ink` over `d`, covering `a` of it.
#[inline]
fn over(d: &mut f64, ink: f64, a: f64) {
    *d += (ink - *d) * a.clamp(0.0, 1.0);
}

/// Draws the wire: a few pixels in each column.
fn draw_wire(layer: &mut [f64], c: &Canvas, place: &Place) {
    let thick = 0.0035_f64.max(0.75 * c.px);
    for x in 0..c.w {
        let (px, _) = c.sq(c.uv(x, 0).0, 0.0);
        let (at, slope) = (place.wire(px), place.slope(px));
        let steep = slope.hypot(1.0);
        let reach = (thick + c.px) * steep;
        let row = |y: f64| ((y - place.top) / c.px).max(0.0);
        let from = row(at - reach).floor() as u32;
        let to = (row(at + reach).ceil() as u32).min(c.h);
        for y in from..to {
            let (_, py) = c.sq(0.0, c.uv(x, y).1);
            let lit = cover(thick - (py - at).abs() / steep, c.px);
            layer[y as usize * c.w as usize + x as usize] = WIRE * lit;
        }
    }
}

/// One bird as it is drawn: all in bird sizes, across towards the other bird and up from the
/// wire under it.
struct Bird {
    pose: Pose,
    /// 1 when the other bird is to its right, -1 to its left.
    toward: f64,
    feet: [(f64, f64); 2],
    /// The middle of its body and of its head, and how wide and high its body is.
    body: (f64, f64),
    head: (f64, f64),
    round: (f64, f64),
    /// How much of the twig in its beak shows.
    twig: f64,
    /// One pixel.
    px: f64,
}

impl Bird {
    /// The point of its beak, and where it starts.
    fn beak(&self) -> ((f64, f64), (f64, f64)) {
        let (hx, hy) = self.head;
        let down = (-0.15 + 0.25 * self.pose.up).clamp(-0.8, 0.3);
        let out = |far: f64| (hx + far * self.pose.face, hy + far * down);
        (out(0.46), out(0.2))
    }

    /// How brightly the rim of a round part is lit where its surface faces `(nx, ny)`: the moon
    /// is up and to the left of the picture.
    #[inline]
    fn rim(&self, nx: f64, ny: f64, out: f64) -> f64 {
        let facing = (0.86 * ny - 0.5 * nx * self.toward).max(0.0);
        let edge = smoothstep(0.62, 0.95, out);
        BODY + (RIM - BODY) * edge * (0.3 + 0.7 * facing)
    }

    /// Lays the bird over the light `d` at `(x, y)`.
    #[inline]
    fn lay(&self, d: &mut f64, x: f64, y: f64) {
        let face = self.pose.face;
        let (bx, by) = self.body;
        // The tail, behind it.
        let tail = off_line(
            x,
            y,
            (bx - 0.45 * face, by - 0.1),
            (bx - 1.1 * face, by - 0.42),
        );
        over(d, 0.3, cover(0.09 - tail, self.px));
        for foot in self.feet {
            let leg = off_line(x, y, foot, (0.7 * foot.0, by - 0.3));
            over(d, LEG, cover(0.03_f64.max(0.6 * self.px) - leg, self.px));
        }
        // The body, tipped up towards the way it faces.
        let (s, co) = (0.35 * face).sin_cos();
        let (ox, oy) = (x - bx, y - by);
        let (nx, ny) = (
            (ox * co + oy * s) / self.round.0,
            (oy * co - ox * s) / self.round.1,
        );
        let out = nx.hypot(ny);
        let body = cover((1.0 - out) * self.round.1, self.px);
        if body > 0.0 {
            over(d, self.rim(nx, ny, out), body);
            let breast = ((ox - 0.2 * face) / 0.36).hypot((oy + 0.06) / 0.38);
            over(d, BREAST, body * smoothstep(1.0, 0.4, breast));
        }
        let (ox, oy) = ((x - self.head.0) / 0.32, (y - self.head.1) / 0.32);
        let out = ox.hypot(oy);
        let head = cover((1.0 - out) * 0.32, self.px);
        if head > 0.0 {
            over(d, self.rim(ox, oy, out), head);
            // Seen from the front it has two eyes, from the side one.
            let apart = 0.35 * (1.0 - face.abs());
            for side in [-apart, apart] {
                let eye = 0.32 * (ox - 0.42 * face - side).hypot(oy - 0.18);
                over(
                    d,
                    EYE,
                    head * self.pose.eye * cover(0.05_f64.max(0.5 * self.px) - eye, self.px),
                );
            }
        }
        let (tip, root) = self.beak();
        let beak = off_line(x, y, root, tip);
        over(d, 0.6, cover(0.05 - beak, self.px));
        if self.twig > 0.0 {
            let twig = off_line(
                x,
                y,
                (tip.0 - 0.15, tip.1 - 0.23),
                (tip.0 + 0.15, tip.1 + 0.23),
            );
            over(
                d,
                0.5,
                self.twig * cover(0.03_f64.max(0.6 * self.px) - twig, self.px),
            );
        }
    }
}

/// Draws bird `who`, dipped `dip` bird sizes with the music, `t` seconds into the evening `e`.
fn draw_bird(
    layer: &mut [f64],
    c: &Canvas,
    place: &Place,
    e: &Evening,
    who: usize,
    dip: f64,
    t: f64,
) {
    let (size, pose) = (place.size, e.pose[who]);
    let toward = if who == BOLD { 1.0 } else { -1.0 };
    let (x, y) = (place.x[who], place.wire(place.x[who]));
    // It breathes, a little deeper asleep: slow, and the two never together.
    let deep = if who == SHY { 1.0 + e.asleep } else { 1.0 };
    let breath = 0.012 * deep * (1.1 * t + 2.0 * who as f64).sin();
    let puff = 0.05 * pose.puff + breath;
    let body = (0.0, 0.7 - dip);
    let bird = Bird {
        pose,
        toward,
        feet: place
            .feet(who)
            .map(|(fx, fy)| ((fx - x) / size * toward, (y - fy) / size)),
        body,
        head: (
            0.4 * pose.face + 0.22 * pose.reach,
            body.1 + 0.54 + 0.13 * pose.up,
        ),
        round: (0.5 + 0.12 * pose.face.abs() + puff, 0.5 + puff),
        twig: if who == BOLD { e.twig } else { 0.0 },
        px: c.px / size,
    };
    let at = (x / c.ax + 0.5, (y - MIDDLE * size) / c.ay + 0.5);
    c.around(at, (1.35 * size, 1.2 * size), |i, dx, dy| {
        bird.lay(&mut layer[i], dx / size * toward, MIDDLE - dy / size);
    });
}

/// Draws the look at `t` (seconds on its own clock) tinted `color`, for an evening as long as
/// its dial says (`None`: the usual one).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let minutes = GeneratorKind::TwoBirds
        .dial()
        .map_or(MINUTES, |d| d.value(dial));
    draw_over(t, c, color, pulse, minutes)
}

/// Draws the look at `t` for an evening `minutes` long.
fn draw_over(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, minutes: f64) -> Frame {
    let e = evening(t, minutes);
    let place = Place::on(&c, &e);
    let dips = bob(pulse.clamped(), e.asleep);
    let mut layer = c.layer();
    draw_wire(&mut layer, &c, &place);
    // The sleeper last: its head lies on the other's.
    for who in [BOLD, SHY] {
        draw_bird(&mut layer, &c, &place, &e, who, dips[who], t);
    }
    // It comes up out of the dusk. Not from nothing: a picture of its first moment (a tile, a
    // render) has to show what it is.
    let dusk = 0.35 + 0.65 * smoothstep(0.0, 4.0, t);
    let layer = Arc::new(layer);
    let wide = c.w as usize;
    let drawn = {
        let layer = Arc::clone(&layer);
        c.shade(color, move |x, y| {
            let lit = layer[y as usize * wide + x as usize];
            if lit <= 0.0 {
                return 0.0;
            }
            let (u, v) = c.uv(x, y);
            lit * dusk * c.vignette(u, v)
        })
    };
    scratch::give_layer(layer);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "two_birds_tests.rs"]
mod tests;
