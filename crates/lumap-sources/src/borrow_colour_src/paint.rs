//! The pictures of Borrow a Colour, drawn in linear light: the ring that waits, the colour that
//! runs out of it with a bright thin lip, and the soft pools it settles into.
//!
//! Lengths are in short sides of the wall with 0 in its middle, so a circle is round on a wall of
//! any shape. Every light is out before the border: no picture here has a corner. What is black
//! stays exactly black; everything else is dithered, so a slow fall of light has no steps in it.

use super::spill::{arrival, ease, from_edges, noise};
use super::{EdgeDistanceMap, RingShown};
use lumap_core::borrow_colour::colour::{through_hue, to_linear, to_srgb};
use lumap_core::borrow_colour::{RING_DISC, RING_RADIUS};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Seconds the front takes to cross the wall.
pub(super) const SPILL_SECS: f32 = 3.6;
/// How much it slows down on the way: it bursts out of the ring and arrives gently.
const SLOWS: f32 = 1.9;
/// How far past the last spot the front runs, so its lip leaves the wall.
const PAST: f32 = 1.12;
/// The lip's half width, of the way across the wall: about 3 % of it in all.
const LIP: f32 = 0.013;
/// Seconds after the front that a spot starts to settle, and that settling takes.
const REST_AFTER: f32 = 0.5;
const REST_SECS: f32 = 4.2;
/// Seconds from the start of a spill until every spot has settled.
pub(super) const SETTLED_SECS: f32 = SPILL_SECS + REST_AFTER + REST_SECS;
/// Seconds the wall takes to go dark when its colour is taken away.
const LEAVES_SECS: f32 = 1.6;
/// How wide the meeting of two colours is, of the way across the wall.
const MEETING: f32 = 0.62;
/// Steps of the blend between the two.
const STEPS: usize = 64;

/// One wall's fixed fields, a value for each pixel.
pub(super) struct Wall {
    w: usize,
    h: usize,
    /// The ring's middle.
    ring: [f32; 2],
    /// From the ring's side of the wall to the other, and how far it is from the middle to the
    /// border that way.
    along: [f32; 2],
    reach: f32,
    seam: f32,
    /// When the front reaches it (`spill::arrival`), and that in seconds.
    arrival: Vec<f32>,
    passed: Vec<f32>,
    /// How near a real edge it is, 1 on one.
    gather: Vec<f32>,
    /// What keeps a full wall of light off its border.
    inside: Vec<f32>,
    /// Which of two colours it has, 0 the ring's.
    side: Vec<f32>,
    /// The light at rest, for one colour and for two.
    one: Vec<f32>,
    two: Vec<f32>,
}

/// Where pixel `i` of a `w` by `h` picture is.
fn spot(i: usize, w: usize, h: usize) -> [f32; 2] {
    let short = w.min(h) as f32;
    [
        ((i % w) as f32 + 0.5 - 0.5 * w as f32) / short,
        ((i / w) as f32 + 0.5 - 0.5 * h as f32) / short,
    ]
}

/// The half sizes of the wall.
fn half(w: usize, h: usize) -> [f32; 2] {
    let short = w.min(h) as f32;
    [0.5 * w as f32 / short, 0.5 * h as f32 / short]
}

impl Wall {
    /// The fields of a `w` by `h` picture with its ring at `ring`, `0..=1` across and down.
    pub(super) fn new(
        (w, h): (u32, u32),
        ring: [f32; 2],
        seam: f32,
        edges: Option<&EdgeDistanceMap>,
    ) -> Self {
        let (w, h) = (w.max(2) as usize, h.max(2) as usize);
        let [hx, hy] = half(w, h);
        let ring = [(ring[0] * 2.0 - 1.0) * hx, (ring[1] * 2.0 - 1.0) * hy];
        let off = ring[0].hypot(ring[1]);
        // A ring in the middle has no far side: the colours meet left and right of it.
        let along = if off > 0.1 {
            [-ring[0] / off, -ring[1] / off]
        } else {
            [-1.0, 0.0]
        };
        let edge = from_edges(w, h, edges);
        let arrival = arrival(w, h, ring, &edge);
        let passed = arrival
            .iter()
            .map(|a| SPILL_SECS * (1.0 - (1.0 - (a / PAST).min(1.0)).powf(1.0 / SLOWS)))
            .collect();
        let inside = |i: usize| {
            const MARGIN: f32 = 0.24;
            let [x, y] = spot(i, w, h);
            let u = ((x.abs() - (hx - MARGIN)) / MARGIN).max(0.0);
            let v = ((y.abs() - (hy - MARGIN)) / MARGIN).max(0.0);
            // A little less than all the way out, so the border's own pixels have none at all.
            ease(0.98 - u.hypot(v))
        };
        let mut wall = Self {
            w,
            h,
            ring,
            along,
            reach: along[0].abs() * hx + along[1].abs() * hy,
            seam: 0.5,
            arrival,
            passed,
            gather: edge.iter().map(|d| (-(d / 0.013).powi(2)).exp()).collect(),
            inside: (0..w * h).map(inside).collect(),
            side: Vec::new(),
            one: Vec::new(),
            two: Vec::new(),
        };
        wall.set_seam(seam);
        wall
    }

    /// Moves where the two colours meet, `0..=1` from the ring's side.
    pub(super) fn set_seam(&mut self, seam: f32) {
        self.seam = seam;
        let (w, h, n) = (self.w, self.h, self.along);
        let [hx, hy] = half(w, h);
        // At rest the light is out along the oval that touches the four sides.
        let oval = |x: f32, y: f32| {
            (0.98 - (x / hx).powi(2) - (y / hy).powi(2))
                .max(0.0)
                .powi(2)
        };
        let pool = |x: f32, y: f32, at: [f32; 2], wide: f32| {
            let d = (x - at[0]).powi(2) + (1.15 * (y - at[1])).powi(2);
            (1.0 + d / (wide * wide)).powf(-1.5)
        };
        let shift = (seam - 0.5) * self.reach;
        let at = |k: f32| [0, 1].map(|c| n[c] * (shift + k * self.reach));
        let (near, far) = (at(-0.44), at(0.44));
        let lone = self.ring.map(|c| 0.4 * c);
        let count = w * h;
        let (mut side, mut one, mut two) = (
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
        );
        for i in 0..count {
            let [x, y] = spot(i, w, h);
            let light = oval(x, y) * (1.0 + 0.6 * self.gather[i]);
            one.push((pool(x, y, lone, 0.62) * light).min(1.0));
            let both = 1.0 - (1.0 - pool(x, y, near, 0.46)) * (1.0 - pool(x, y, far, 0.46));
            two.push((both * light).min(1.0));
            let wavers = 0.12 * (noise(x * 2.0 + 5.0, y * 2.0 + 3.0, 3) - 0.5);
            let across = 0.5 * (x * n[0] + y * n[1]) / self.reach + 0.5 + wavers;
            side.push(ease((across - seam) / MEETING + 0.5));
        }
        (self.side, self.one, self.two) = (side, one, two);
    }

    pub(super) fn seam(&self) -> f32 {
        self.seam
    }

    /// The front's time at `(u, v)`, `0..=1` across and down.
    #[cfg(test)]
    pub(super) fn arrival_at(&self, u: f32, v: f32) -> f32 {
        let x = ((u * self.w as f32) as usize).min(self.w - 1);
        let y = ((v * self.h as f32) as usize).min(self.h - 1);
        self.arrival[y * self.w + x]
    }
}

/// The light a wall has: the colour at the ring, and the one it meets on the other side.
#[derive(Debug, Clone)]
pub(super) struct Lights {
    /// From the first colour to the second, round the hue circle; one entry when there is one.
    blend: Vec<[f32; 3]>,
}

impl Lights {
    /// `None` when there is no light at all.
    pub(super) fn new(colours: [Option<[f32; 3]>; 2]) -> Option<Self> {
        let blend = match colours {
            [None, None] => return None,
            [Some(a), None] | [None, Some(a)] => vec![a],
            [Some(a), Some(b)] => (0..=STEPS)
                .map(|i| through_hue(a, b, i as f32 / STEPS as f32))
                .collect(),
        };
        Some(Self { blend })
    }

    fn first(&self) -> [f32; 3] {
        self.blend[0]
    }

    /// The light of a spot `side` of the way to the second colour lit by `light`: deeper in
    /// colour as it gets dim, and a breath of white at its brightest, as a real lamp's.
    fn at(&self, side: f32, light: f32) -> [f32; 3] {
        if light <= 0.0 {
            return [0.0; 3];
        }
        let colour = self.blend[(side * (self.blend.len() - 1) as f32).round() as usize];
        let warm = light.sqrt();
        colour.map(|v| {
            let deep = v * v.sqrt();
            let hot = v + (1.0 - v) * 0.04 * light;
            (deep + (hot - deep) * warm) * light
        })
    }

    fn rest(&self, wall: &Wall, i: usize) -> [f32; 3] {
        self.at(wall.side[i], self.level(wall, i))
    }

    fn level(&self, wall: &Wall, i: usize) -> f32 {
        if self.blend.len() > 1 {
            wall.two[i]
        } else {
            wall.one[i]
        }
    }
}

/// What the wall shows now.
pub(super) struct Shown<'a> {
    /// Its colours.
    pub(super) now: Option<&'a Lights>,
    /// The colours it had, and how many seconds ago they changed; `None` once that is over.
    pub(super) was: Option<(Option<&'a Lights>, f32)>,
    pub(super) ring: Option<&'a RingShown>,
}

/// Draws `shown` into `rgba`, a picture of the wall's size.
pub(super) fn paint(wall: &Wall, shown: &Shown<'_>, rgba: &mut [u8]) {
    let ring = shown.ring.filter(|r| r.open > 0.0).map(Ring::new);
    for (i, px) in rgba.chunks_exact_mut(4).enumerate().take(wall.w * wall.h) {
        let mut light = match (shown.now, shown.was) {
            (Some(now), None) => now.rest(wall, i),
            (Some(now), Some((was, secs))) => {
                let under = was.map_or([0.0; 3], |w| w.rest(wall, i));
                spilling(wall, now, under, secs, i)
            }
            (None, Some((Some(was), secs))) => {
                let left = 1.0 - ease(secs / LEAVES_SECS);
                was.rest(wall, i).map(|v| v * left)
            }
            (None, _) => [0.0; 3],
        };
        if let Some(ring) = &ring {
            light = ring.over(wall, i, light);
        }
        let grain = grain(i % wall.w, i / wall.w);
        for (out, v) in px.iter_mut().zip(light) {
            *out = byte(v, grain);
        }
        px[3] = 255;
    }
}

/// Pixel `i`, `secs` into the spill of `now` over the light `under` it.
fn spilling(wall: &Wall, now: &Lights, under: [f32; 3], secs: f32, i: usize) -> [f32; 3] {
    let part = (secs / SPILL_SECS).min(1.0);
    let front = PAST * (1.0 - (1.0 - part).powf(SLOWS));
    let behind = front - wall.arrival[i];
    if behind < -0.3 {
        return under;
    }
    let ago = secs - wall.passed[i];
    let settled = ease((ago - REST_AFTER) / REST_SECS);
    let covered = ease(behind / 0.03 + 0.5);
    let since = ago.max(0.0);
    // Behind the front it is brightest, with a few slow ripples that die away.
    let ripple = 0.10 * (wall.arrival[i] * 46.0 - secs * 5.0).sin() * (-since / 0.9).exp();
    let deep = (0.5 + 0.5 * (-since / 0.7).exp() + ripple) * (1.0 + 0.35 * wall.gather[i]);
    let full = (deep * wall.inside[i]).clamp(0.0, 1.0);
    let level = full + (now.level(wall, i) - full) * settled;
    // The other colour comes back as it settles, through every hue between.
    let lit = now.at(wall.side[i] * settled, level);
    let leaving = ease((1.0 - part) / 0.25);
    let mut lip = (-((behind - 0.012) / LIP).powi(2)).exp();
    if behind < 0.0 {
        lip += 0.16 * (behind / 0.045).exp();
    }
    lip *= leaving * wall.inside[i];
    let first = now.first();
    [0, 1, 2].map(|c| {
        let bright = first[c] + (1.0 - first[c]) * 0.55;
        under[c] * (1.0 - covered) + lit[c] * covered + bright * lip
    })
}

/// The ring, ready to draw.
struct Ring<'a> {
    of: &'a RingShown,
    colour: [f32; 3],
}

impl<'a> Ring<'a> {
    fn new(of: &'a RingShown) -> Self {
        Self {
            of,
            colour: of.colour.map_or([1.0; 3], |c| c.map(to_linear)),
        }
    }

    /// The light of pixel `i` with the ring over `light`: the white disc things are held in, a
    /// dark gap, and a thin rim that fills clockwise from the top in the colour seen. The rest of
    /// the wall steps back, so its own light does not colour what the camera looks at.
    fn over(&self, wall: &Wall, i: usize, light: [f32; 3]) -> [f32; 3] {
        let [x, y] = spot(i, wall.w, wall.h);
        let (x, y) = (x - wall.ring[0], y - wall.ring[1]);
        let r = x.hypot(y) / RING_RADIUS;
        let open = self.of.open.clamp(0.0, 1.0);
        let back = 1.0 - open * (1.0 - 0.12 * ease((r - 1.05) / 0.9));
        if r > 3.5 {
            return light.map(|v| v * back);
        }
        let pixel = 1.0 / (RING_RADIUS * wall.w.min(wall.h) as f32);
        let disc = ((RING_DISC - r) / pixel + 0.5).clamp(0.0, 1.0) * self.of.lamp;
        let rim = ease((1.0 - (r - 0.965).abs() / 0.035).clamp(0.0, 1.0) * 1.6);
        let filled = self.of.filled.clamp(0.0, 1.0);
        let round = (x.atan2(-y) / TAU).rem_euclid(1.0);
        let on = if filled <= 0.0 {
            0.0
        } else if filled >= 1.0 {
            1.0
        } else {
            ease((filled - round) / 0.02 + 0.5)
        };
        let glow = if r > 1.0 {
            // Softer at both ends of the arc than the rim is, so its glow has no cut in it.
            let arc = ease((filled - round) / 0.12 + 0.5) * ease(round / 0.10 + 0.15);
            let whole = ease((filled - 0.85) / 0.15);
            let arc = if filled > 0.0 {
                arc + (1.0 - arc) * whole
            } else {
                0.0
            };
            0.5 * arc * (-(r - 1.0) / 0.16).exp() + 0.05 * (-(r - 1.0) / 0.10).exp()
        } else {
            0.0
        };
        let border = wall.inside[i].max(f32::from(r <= 1.0));
        [0, 1, 2].map(|c| {
            let colour = self.colour[c];
            let own = disc
                + 0.3 * rim * (1.0 - on)
                + rim * on * (colour + (1.0 - colour) * 0.25)
                + glow * colour * border;
            light[c] * back + own * open
        })
    }
}

/// An 8 by 8 ordered dither's threshold for a pixel, above 0 and below 1.
fn grain(x: usize, y: usize) -> f32 {
    let (a, b) = (x ^ y, y);
    let mut v = 0;
    for bit in 0..3 {
        v |= ((b >> bit) & 1) << (4 - 2 * bit);
        v |= ((a >> bit) & 1) << (5 - 2 * bit);
    }
    (v as f32 + 0.5) / 64.0
}

/// Linear light as a byte of sRGB, dithered by `grain`. No light is exactly 0.
fn byte(v: f32, grain: f32) -> u8 {
    const LAST: usize = 4095;
    static CURVE: OnceLock<Vec<f32>> = OnceLock::new();
    // Looked up by the square root, which is close to what an eye sees: fine steps in the dark.
    let curve = CURVE.get_or_init(|| {
        (0..=LAST)
            .map(|i| 255.0 * to_srgb((i as f32 / LAST as f32).powi(2)))
            .collect()
    });
    if v <= 0.0 {
        return 0;
    }
    let at = (v.min(1.0).sqrt() * LAST as f32).round() as usize;
    (curve[at] + grain) as u8
}
