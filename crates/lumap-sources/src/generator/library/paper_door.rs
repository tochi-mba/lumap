//! *The paper door*: a door of warm lamplit paper in a dark wooden lattice, and a cat that walks
//! past behind it, stops, turns its head to look at you and walks on.
//!
//! What sells it is the rule of a real shadow. One lamp stands behind the paper. Something close
//! to the paper throws a small sharp shadow; close to the lamp, a large soft one ([`Cat::grown`],
//! [`Cat::soft`]). The cat walks at one depth for a whole visit, so a paw that is down in the
//! room is still on the paper too.
//!
//! Safe by how it is drawn, at any speed up to the ten times an address may ask for: the paper
//! never passes [`PAPER`] of full light and never stirs; music changes nothing; the cat comes in
//! and leaves beyond the picture's edge. The one thing that darkens a place and lights it again
//! is the cat, and it crosses a place in half a second at ten times. So at no height may more
//! than two parts of it be dark one behind the other: the tail is carried lower than the ears,
//! and the four legs are too pale ([`legs_dark`]) for a tenth of full light. It goes level, its
//! tail only ever goes forward, and it stands long enough that turning its head is not a third.
//!
//! What it costs: the paper is worked out once for a size and kept; a frame draws each part of
//! the cat into the pixels round it, and one multiplication a pixel for the rest.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::{hash, scratch, value_noise};
use crate::Frame;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, PoisonError};

/// How bright the paper is at its brightest, of full light: a large lit area at eye height.
/// It also sets how much light a leg may take ([`LEGS`]).
const PAPER: f64 = 0.5;
/// Panes of paper to one short side of the picture, across and down.
const PANES: (f64, f64) = (3.0, 3.5);
/// Half the width of a bar of the lattice, and the width of the frame round it all, in the
/// square measure.
const BAR: f64 = 0.007;
const FRAME: f64 = 0.02;
/// How many sizes of paper are kept: a room of doors and panels, each of its own shape, and the
/// tile in the Library. With fewer than are up at once each would be worked out every frame.
const KEPT_SIZES: usize = 12;

/// How far the cat is from the paper on the way to the lamp (0 the paper, 1 the lamp): the
/// nearest and the furthest it walks.
const NEAR: f64 = 0.04;
const FAR: f64 = 0.4;
/// How wide the lamp is, and how high it stands over the floor, in the square measure.
const LAMP_WIDE: f64 = 0.09;
const LAMP_HIGH: f64 = 0.06;
/// How high the floor is over the picture's bottom edge.
const SILL: f64 = 0.04;

/// How fast the cat walks at speed 1, in the square measure a second.
const WALK: f64 = 0.12;
/// How long it takes to stop or to set off, and how long it stands. Its head turned away, its
/// nose and then its tail light one place three times: with a shorter stand all three would come
/// within ten seconds, which is one second at the fastest speed.
const RAMP: f64 = 0.8;
const PAUSE: f64 = 8.0;
/// The least time nobody is there between one visit and the next.
const REST: f64 = 10.0;
/// How much of [`REST`] a visit may start late, so they do not come by the clock.
const LATE: f64 = 0.6;
/// How far the cat, nose or tail, and the softness round it reach from its middle.
const REACH: f64 = 0.4;

/// How far one whole step of all four feet carries the cat, the share of it a foot stands
/// still, and how high a foot is lifted for the rest.
const STRIDE: f64 = 0.26;
const PLANTED: f64 = 0.75;
const LIFT: f64 = 0.03;
/// Where the fore and the hind feet belong, from the cat's middle.
const FORE: f64 = 0.13;
const HIND: f64 = -0.13;
/// Each foot's place and its share of the step: one foot is off the floor at a time, in the
/// order a cat walks (hind left, fore left, hind right, fore right).
const FEET: [(f64, f64); 4] = [(HIND, 0.0), (FORE, 0.25), (HIND, 0.5), (FORE, 0.75)];
/// How dark the legs' shadow is near the floor, of what the body's is, and between which heights
/// it goes over into the body's: the lit floor throws light round them. Four legs pass a place
/// one behind the other, so each may take only a little light: this much of [`PAPER`] is under
/// seven hundredths of full light.
const LEGS: f64 = 0.17;
const PALE: (f64, f64) = (0.12, 0.17);
/// How far the tail's tip sways each way as the cat walks, and how far the cat goes in one sway.
/// It sways back slower than the cat goes forward, so it passes a place once.
const TAIL_SWAY: f64 = 0.01;
const SWAY: f64 = 0.4;

/// A tapering bar with round ends: every part of the cat is made of these.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bone {
    a: (f64, f64),
    b: (f64, f64),
    /// How thick it is (half its width) at `a` and at `b`.
    ra: f64,
    rb: f64,
}

/// A [`Bone`] from `a` to `b`.
const fn bone(a: (f64, f64), b: (f64, f64), ra: f64, rb: f64) -> Bone {
    Bone { a, b, ra, rb }
}

impl Bone {
    /// How much of the lamp's light it keeps from the point `p`, with an edge `soft` wide. A
    /// part thinner than its own soft edge never quite darkens the paper.
    #[inline]
    fn covers(&self, p: (f64, f64), soft: f64) -> f64 {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let (px, py) = (p.0 - self.a.0, p.1 - self.a.1);
        let len2 = dx * dx + dy * dy;
        let along = if len2 > 0.0 {
            ((px * dx + py * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let r = self.ra + (self.rb - self.ra) * along;
        let (ox, oy) = (px - dx * along, py - dy * along);
        let off = (ox * ox + oy * oy).sqrt();
        cover(r - off, soft) * (2.0 * r / soft).min(1.0)
    }
}

/// How dark the legs' shadow is `up` over the floor, of what the body's is.
fn legs_dark(up: f64) -> f64 {
    LEGS + (1.0 - LEGS) * smoothstep(PALE.0, PALE.1, up)
}

/// The cat, as it is at one moment of a visit.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cat {
    /// How far along its way it is: 0 when it is in front of the lamp.
    along: f64,
    /// Which way it walks: 1 to the right, -1 to the left.
    way: f64,
    /// How far it is from the paper ([`NEAR`] to [`FAR`]).
    depth: f64,
    /// How far its head is turned to look at you, 0 to 1.
    look: f64,
}

/// How long one visit and the quiet after it last on a picture `ax` times its short side wide.
fn every(ax: f64) -> f64 {
    (ax + 2.0 * REACH) / WALK + RAMP + PAUSE + REST
}

/// How far the cat has walked `since` seconds after it set out, when it stops for a while after
/// `to_stop`, and how long it has been standing there (negative: not yet).
fn walked(since: f64, to_stop: f64) -> (f64, f64) {
    let arrive = to_stop / WALK + 0.5 * RAMP;
    let leave = arrive + PAUSE;
    let far = if since < arrive - RAMP {
        WALK * since
    } else if since < arrive {
        to_stop - WALK * (arrive - since).powi(2) / (2.0 * RAMP)
    } else if since < leave {
        to_stop
    } else if since < leave + RAMP {
        to_stop + WALK * (since - leave).powi(2) / (2.0 * RAMP)
    } else {
        to_stop + WALK * (since - leave - 0.5 * RAMP)
    };
    (far, since - arrive)
}

/// The cat at `t` on a picture `ax` times its short side wide, if it is about.
fn visit(t: f64, ax: f64) -> Option<Cat> {
    let slot = (t / every(ax)).floor() as i64;
    let roll = |n: i64| hash(slot, 211, n);
    // The first visit starts at once, close to the paper and through the middle: it is what a
    // tile in the Library and a picture of the look show.
    let (late, way, depth, stop) = if slot == 0 {
        (0.0, 1.0, NEAR, 0.0)
    } else {
        (
            LATE * REST * roll(1),
            if roll(2) < 0.5 { 1.0 } else { -1.0 },
            NEAR + (FAR - NEAR) * roll(3),
            0.4 * (roll(4) - 0.5),
        )
    };
    let grown = 1.0 / (1.0 - depth);
    // It sets out and ends where all of its shadow is past the picture's edge, and stops where
    // all four feet are down.
    let off = 0.5 * ax / grown + REACH;
    let quarter = 0.25 * STRIDE;
    let stop = (stop * ax / grown / quarter).round() * quarter;
    let since = t - slot as f64 * every(ax) - late;
    if !(0.0..2.0 * off / WALK + RAMP + PAUSE).contains(&since) {
        return None;
    }
    let (far, stood) = walked(since, off + stop);
    let turned = smoothstep(0.3, 0.8, stood);
    let back = smoothstep(PAUSE - 0.6, PAUSE - 0.1, stood);
    Some(Cat {
        along: far - off,
        way,
        depth,
        look: turned * (1.0 - back),
    })
}

impl Cat {
    /// How many times its own size its shadow is.
    fn grown(&self) -> f64 {
        1.0 / (1.0 - self.depth)
    }

    /// How wide the soft edge of its shadow is, in the square measure.
    fn soft(&self) -> f64 {
        LAMP_WIDE * self.depth * self.grown()
    }

    /// How much of the paper's light its shadow takes: less far off, where the lamp's light
    /// finds its way round.
    fn dark(&self) -> f64 {
        0.94 - 0.6 * self.depth
    }

    /// Where foot `(home, share)` of [`FEET`] is: how far along the room, and how high off the
    /// floor. It stands still while the body goes on over it, then swings forward to its next
    /// place. It hangs on how far the cat has walked and not on the time, so it never slides,
    /// however the cat slows down.
    fn paw(&self, (home, share): (f64, f64)) -> (f64, f64) {
        let steps = self.along / STRIDE + share;
        let (nth, into) = (steps.floor(), steps - steps.floor());
        let place = home + (nth + 0.5 * PLANTED - share) * STRIDE;
        if into < PLANTED {
            return (place, 0.0);
        }
        let swing = (into - PLANTED) / (1.0 - PLANTED);
        (
            place + STRIDE * smoothstep(0.0, 1.0, swing),
            LIFT * (PI * swing).sin(),
        )
    }

    /// One leg down to its paw, across from the cat's middle and up from the floor.
    fn leg(&self, foot: (f64, f64)) -> [Bone; 4] {
        let (at, up) = self.paw(foot);
        let x = at - self.along;
        // A hind leg is set further back and bends at the hock; a fore leg is all but straight.
        let (top, bend, thick) = if foot.0 < 0.0 {
            ((HIND, 0.18), -0.022, 0.034)
        } else {
            ((FORE - 0.01, 0.17), -0.008, 0.026)
        };
        let joint = (0.5 * (top.0 + x) + bend, 0.085 + 0.5 * up);
        let heel = (x, 0.013 + up);
        [
            bone(top, joint, thick, 0.017),
            bone(joint, heel, 0.017, 0.013),
            bone(heel, (x + 0.02, 0.012 + up), 0.013, 0.012),
            bone(top, top, thick, thick),
        ]
    }

    /// The body, the neck and the head with its ears. Turned to look at you the muzzle goes in
    /// front of the head. The ears never move: they would light the paper beside them.
    fn body(&self) -> [Bone; 7] {
        let head = (0.215, 0.285);
        let muzzle = (0.255 - 0.04 * self.look, 0.27);
        [
            bone((HIND, 0.19), (0.12, 0.195), 0.062, 0.056),
            bone((0.13, 0.21), (0.19, 0.275), 0.05, 0.038),
            bone(head, head, 0.048, 0.048),
            bone(head, muzzle, 0.03, 0.022),
            bone((0.196, 0.318), (0.184, 0.374), 0.016, 0.003),
            bone((0.234, 0.318), (0.243, 0.371), 0.016, 0.003),
            // The belly, a little lower than the back is straight.
            bone((-0.06, 0.175), (0.06, 0.175), 0.05, 0.05),
        ]
    }

    /// The tail, in short pieces along a curve. Its tip stays lower than the gap between the
    /// ears: tail and two ears would be three dark parts at one height.
    fn tail(&self) -> [Bone; 6] {
        let sway = TAIL_SWAY * (TAU * self.along / SWAY).sin();
        let (root, bend, tip) = (
            (-0.18, 0.215),
            (-0.3 + 0.3 * sway, 0.19),
            (-0.27 + sway, 0.3),
        );
        let at = |s: f64| {
            let (p, q, r) = ((1.0 - s) * (1.0 - s), 2.0 * s * (1.0 - s), s * s);
            (
                p * root.0 + q * bend.0 + r * tip.0,
                p * root.1 + q * bend.1 + r * tip.1,
            )
        };
        let thick = |s: f64| 0.017 - 0.006 * s;
        std::array::from_fn(|i| {
            let (from, to) = (i as f64 / 6.0, (i + 1) as f64 / 6.0);
            bone(at(from), at(to), thick(from), thick(to))
        })
    }

    /// How much of each pixel of canvas `c` its shadow covers, 0 to 1, row by row.
    fn shadow(&self, c: &Canvas) -> Vec<f64> {
        let mut layer = c.layer();
        self.cast(c, &self.body(), &mut layer, |_| 1.0);
        self.cast(c, &self.tail(), &mut layer, |_| 1.0);
        // All four together: where two cross, the shadow is no darker than one.
        let legs: Vec<Bone> = FEET.into_iter().flat_map(|foot| self.leg(foot)).collect();
        self.cast(c, &legs, &mut layer, legs_dark);
        layer
    }

    /// Throws one part of it on the paper: the lamp's rays run on past it, so its shadow is as
    /// much larger, and as much further from the lamp's own place, as the cat is far from the
    /// paper. `dark` is how much of the light they take where they cover it wholly, by how high
    /// over the floor that is.
    fn cast(&self, c: &Canvas, bones: &[Bone], layer: &mut [f64], dark: impl Fn(f64) -> f64) {
        let grown = self.grown();
        let soft = self.soft().max(c.px);
        let thrown = |p: (f64, f64)| {
            (
                self.way * (self.along + p.0) * grown,
                0.5 * c.ay - SILL - LAMP_HIGH - (p.1 - LAMP_HIGH) * grown,
            )
        };
        let bones: Vec<Bone> = bones
            .iter()
            .map(|b| bone(thrown(b.a), thrown(b.b), b.ra * grown, b.rb * grown))
            .collect();
        // The box round them all.
        let (mut low, mut high) = (
            (f64::INFINITY, f64::INFINITY),
            (f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for (p, r) in bones.iter().flat_map(|b| [(b.a, b.ra), (b.b, b.rb)]) {
            low = (low.0.min(p.0 - r), low.1.min(p.1 - r));
            high = (high.0.max(p.0 + r), high.1.max(p.1 + r));
        }
        let mid = (0.5 * (low.0 + high.0), 0.5 * (low.1 + high.1));
        let reach = (0.5 * (high.0 - low.0) + soft, 0.5 * (high.1 - low.1) + soft);
        let at = (mid.0 / c.ax + 0.5, mid.1 / c.ay + 0.5);
        c.around(at, reach, |i, dx, dy| {
            let p = (mid.0 + dx, mid.1 + dy);
            let up = LAMP_HIGH + (0.5 * c.ay - SILL - LAMP_HIGH - p.1) / grown;
            let k = dark(up) * bones.iter().map(|b| b.covers(p, soft)).fold(0.0, f64::max);
            layer[i] += k * (1.0 - layer[i]);
        });
    }
}

/// The empty paper in its lattice, worked out for one size: how bright each pixel is, row by
/// row.
struct Sheet {
    w: u32,
    h: u32,
    lum: Vec<f32>,
}

impl Sheet {
    /// Works the paper out for canvas `c`: brightest in front of the lamp, a little grain in
    /// it, and true black for the wood.
    fn new(c: &Canvas) -> Self {
        let panes = (
            (PANES.0 * c.ax).round().max(2.0),
            (PANES.1 * c.ay).round().max(2.0),
        );
        // Never thinner than the pixels can show.
        let (bar, frame) = (BAR.max(0.6 * c.px), FRAME.max(c.px));
        let from_bar =
            |p: f64, n: f64, span: f64| ((p * n + 0.5).rem_euclid(1.0) - 0.5).abs() / n * span;
        let mut lum = Vec::with_capacity(c.w as usize * c.h as usize);
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                let open = cover(from_bar(u, panes.0, c.ax) - bar, c.px)
                    .min(cover(from_bar(v, panes.1, c.ay) - bar, c.px))
                    .min(cover(c.border(u, v) - frame, c.px));
                let (gx, gy) = (px / (0.6 * c.ax), (py - 0.08) / (0.6 * c.ay));
                let glow = 0.66 + 0.34 * (-(gx * gx + gy * gy)).exp();
                // Long fibres across, and a fine tooth.
                let grain = 0.5 * value_noise(px * 9.0, py * 40.0, 0.5)
                    + 0.5 * value_noise(px * 90.0, py * 90.0, 3.5);
                lum.push((PAPER * open * glow * (0.93 + 0.07 * grain)) as f32);
            }
        }
        Self {
            w: c.w,
            h: c.h,
            lum,
        }
    }

    /// The paper for canvas `c`, worked out only the first time a size is asked for. A few
    /// sizes are kept: a door on the wall and its tile in the Library are drawn in turn.
    fn kept(c: &Canvas) -> Arc<Self> {
        static KEPT: Mutex<Vec<Arc<Sheet>>> = Mutex::new(Vec::new());
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(sheet) = kept.iter().find(|s| (s.w, s.h) == (c.w, c.h)) {
            return Arc::clone(sheet);
        }
        if kept.len() >= KEPT_SIZES {
            kept.remove(0);
        }
        let sheet = Arc::new(Self::new(c));
        kept.push(Arc::clone(&sheet));
        sheet
    }
}

/// Draws the paper door at `t` (seconds on the look's own clock), its lamp tinted `color`.
///
/// It is not given the music. A picture is drawn from one moment's pulse, and that falls to
/// nothing between two notes with silence between them: whatever moved by it would jump there
/// and back at every note, and light the paper round it more than three times a second.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let sheet = Sheet::kept(&c);
    let cat = visit(t, c.ax);
    let dark = cat.map_or(0.0, |cat| cat.dark());
    let shadow = Arc::new(cat.map_or_else(|| c.layer(), |cat| cat.shadow(&c)));
    let wide = c.w as usize;
    let drawn = {
        let shadow = Arc::clone(&shadow);
        c.paint(color, move |x, y| {
            let i = y as usize * wide + x as usize;
            let v = f64::from(sheet.lum[i]) * (1.0 - dark * shadow[i]);
            // Paper goes amber where less light comes through it.
            let full = v / PAPER;
            [v, v * (0.86 + 0.14 * full), v * (0.7 + 0.3 * full)]
        })
    };
    scratch::give_layer(shadow);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "paper_door_tests.rs"]
mod tests;
