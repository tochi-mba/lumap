//! Light round people's shadows: a rim of slowly moving colour, or eyes and teeth beside them.
//!
//! The light that falls in somebody's shadow falls on them, so nothing here is drawn in one: the
//! tricks go beside a shadow and where one was, and never at the height of a face. `keep_out`
//! holds that rule and is the only place that decides it.
//!
//! A shadow is found by comparing what the camera sees with what the projector should be
//! putting on the wall, and what these effects draw must never count in that sum: light that
//! changes what a shadow is expected to look like switches itself off, the shadow comes back,
//! and the room strobes. So the pictures made here keep two promises.
//!
//! * In a shadow, and wherever there is no trick, they show the backlight and nothing else: a
//!   faint wash over whatever part of the backdrop is too dark to throw a shadow at all
//!   ([`wash`]), or that wash in a pool that fades to pure black well before every edge of the
//!   frame ([`pool`], for a [`ShadowPlay::pooled`] one), which depends on the backdrop alone and
//!   is what the camera is told to expect.
//! * A trick is never darker than that lit wall, so it never reads as a shadow itself.
//!
//! The mask that comes from the camera is hard-edged and noisy. [`ShadowPlay`] follows each
//! shadow from frame to frame, so a monster's eyes glide instead of jumping, a frame the camera
//! drops does not blank the room, and every monster blinks in its own time.

mod keep_out;

use crate::features;
use crate::paint::light;
use crate::physics::rng::hash01;
use crate::{Gray, Rgba};
use keep_out::{heads_end, KeepOut, Sighting};
use lumap_core::geom::Vec2;

/// The backlight: how bright (0 to 1) a shadow effect makes a wall the rest of the show
/// leaves darker than this, so there is light for somebody to stand in.
pub const WASH: f32 = 0.3;
/// Seconds the silhouette takes to follow the mask.
const SETTLE: f64 = 0.12;
/// Seconds a monster's face takes to follow its shadow.
const FOLLOW: f64 = 0.15;
/// Seconds a monster takes to appear on a new shadow.
const APPEAR: f64 = 0.25;
/// Seconds it takes to fade once its shadow is gone.
const VANISH: f64 = 0.35;
/// The smallest shadow that grows a face, as a share of the frame.
const SMALLEST: f64 = 0.004;
/// The smallest shadow light stays under, as a share of the frame: a child's head on a picture
/// 5 m wide.
const HEADS: f64 = 0.001;
/// The share of its size a shadow has to keep to be in one piece. With less, the camera may
/// have lost a part of somebody.
const WHOLE: f64 = 0.6;
/// Seconds before a shadow that vanished, or how big one was, is forgotten.
const FORGET: f64 = 3.0;
/// How bright the brightest part of a monster's eye is, 0 to 1.
const EYE: f32 = 0.8;
/// How bright a lit wall has to be, as a share of the backlight, before a trick is drawn on it,
/// and to draw it in full: on a darker one the camera could not see somebody's shadow.
const SURE: (f64, f64) = (0.5, 0.8);
/// How long a blink lasts, in seconds.
const BLINK: f64 = 0.16;
/// The silhouette's soft edge: the coverage at which it starts and at which it is whole.
const EDGE: (f64, f64) = (0.2, 0.8);
/// How far the mask is blurred into a silhouette, in pixels.
const SOFT: f64 = 1.6;
/// Inner normalised radius where the steady backlight pool holds full strength.
const POOL_INNER: f64 = 0.48;
/// Outer normalised radius by which the pool has faded to pure black on all sides.
const POOL_OUTER: f64 = 0.88;

/// How opaque white has to be over a backdrop of brightness `b` (0 to 1) to bring it up to
/// the backlight.
fn wash_over(b: f32) -> f32 {
    if b.is_nan() || b >= WASH {
        0.0
    } else {
        (WASH - b.max(0.0)) / (1.0 - b.max(0.0))
    }
}

/// How opaque (0 to 1) the backlight's white is over a backdrop pixel of luma `backdrop`:
/// enough to bring a darker one up to [`WASH`], and nothing over a brighter one.
pub fn wash_alpha(backdrop: u8) -> f32 {
    wash_over(f32::from(backdrop) / 255.0)
}

/// Smooth oval falloff (`0.0..=1.0`) for the steady backlight pool at pixel `(x, y)` of a
/// `w` by `h` frame: `1.0` in the middle, fading to `0.0` well before all four edges so no
/// rectangle ever shows on the wall.
#[must_use]
pub fn pool_falloff(x: u32, y: u32, w: u32, h: u32) -> f32 {
    if w == 0 || h == 0 || x >= w || y >= h {
        return 0.0;
    }
    if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
        return 0.0;
    }
    let dx = ((f64::from(x) + 0.5) / f64::from(w) - 0.5) * 2.0;
    let dy = ((f64::from(y) + 0.5) / f64::from(h) - 0.5) * 2.0;
    let r = dx.hypot(dy);
    (1.0 - light::smoothstep(POOL_INNER, POOL_OUTER, r)) as f32
}

/// How bright (0 to 1) a wall of brightness `b` is under a backlight laid `share` as strong
/// as the full wash: `b` brought up toward [`WASH`], all the way at a share of 1.
fn lit_wall(b: f32, share: f32) -> f32 {
    if share >= 1.0 {
        b.max(WASH)
    } else {
        let b0 = if b.is_nan() { 0.0 } else { b.max(0.0) };
        b0 + (1.0 - b0) * wash_over(b) * share.max(0.0)
    }
}

/// Backlight pool opacity (`0.0..=1.0`) over a backdrop luma `backdrop` at `(x, y)` in `size`.
#[must_use]
pub fn pool_alpha(backdrop: u8, (x, y): (u32, u32), (w, h): (u32, u32)) -> f32 {
    wash_alpha(backdrop) * pool_falloff(x, y, w, h)
}

/// Steady pool of backlight over `backdrop`, fading cleanly to pure black (`[0, 0, 0, 0]`) on
/// all four sides well before the frame ends.
pub fn pool(out: &mut Rgba, backdrop: &Gray) {
    out.clear_resize(backdrop.width, backdrop.height);
    let (w, h) = (backdrop.width, backdrop.height);
    for y in 0..h {
        for x in 0..w {
            let i = y as usize * w as usize + x as usize;
            let a = (pool_alpha(backdrop.data[i], (x, y), (w, h)) * 255.0).round() as u8;
            if a > 0 {
                out.data[i * 4..i * 4 + 4].copy_from_slice(&[255, 255, 255, a]);
            }
        }
    }
}

/// The backlight alone, pixel for pixel over `backdrop` (the luma of what the projector shows
/// behind the effect): what a shadow effect shows where there is no shadow.
pub fn wash(out: &mut Rgba, backdrop: &Gray) {
    out.clear_resize(backdrop.width, backdrop.height);
    for (px, &b) in out.data.chunks_exact_mut(4).zip(&backdrop.data) {
        let a = (wash_alpha(b) * 255.0).round() as u8;
        if a > 0 {
            px.copy_from_slice(&[255, 255, 255, a]);
        }
    }
}

/// The backdrop's brightness (0 to 1) behind pixel `(x, y)` of a frame `w` by `h`.
fn behind(backdrop: &Gray, (x, y): (u32, u32), (w, h): (u32, u32)) -> f32 {
    let fx = (f64::from(x) + 0.5) / f64::from(w.max(1)) * f64::from(backdrop.width) - 0.5;
    let fy = (f64::from(y) + 0.5) / f64::from(h.max(1)) * f64::from(backdrop.height) - 0.5;
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = ((fx - x0) as f32, (fy - y0) as f32);
    let at = |dx: i64, dy: i64| f32::from(backdrop.at(x0 as i64 + dx, y0 as i64 + dy));
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    (top + (bottom - top) * ty) / 255.0
}

/// How far something that follows with time constant `tau` gets in `dt` seconds, 0 to 1.
fn follow(dt: f64, tau: f64) -> f64 {
    if dt.is_finite() && dt > 0.0 {
        1.0 - (-dt / tau).exp()
    } else {
        0.0
    }
}

/// Whether `v` is a number above zero.
fn positive(v: f64) -> bool {
    v > 0.0
}

/// How much of a pixel the silhouette covers, from its settled coverage.
fn edge(cover: f32) -> f32 {
    light::smoothstep(EDGE.0, EDGE.1, f64::from(cover)) as f32
}

/// Whether monster `id` has its eyes shut at time `t`: now and then, for [`BLINK`] seconds,
/// each to its own beat.
fn blinking(id: u64, t: f64) -> bool {
    let every = 2.4 + 2.0 * hash01(id, 1);
    (t / every + hash01(id, 2)).rem_euclid(1.0) < BLINK / every
}

/// How an effect is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    /// The tint, straight RGBA in `0..=1`; its alpha is the effect's opacity.
    pub color: [f32; 4],
    /// The luma of what the projector shows behind the effect, at any size, while a camera is
    /// watching for shadows. With it the backlight is drawn and no trick is darker than
    /// the lit wall; without it there is no camera to keep steady and neither is done.
    pub backdrop: Option<&'a Gray>,
}

/// One shadow big enough for a face, followed from frame to frame.
#[derive(Debug, Clone)]
struct Monster {
    id: u64,
    /// The corners of its box, eased toward the shadow's.
    lo: Vec2,
    hi: Vec2,
    /// How far it has appeared, 0 to 1.
    shown: f64,
    /// Whether this frame's mask had its shadow.
    seen: bool,
    /// How big its shadow is, or was a moment ago, in pixels.
    area: f64,
    /// Whether its face is on the left of the shadow and not the right.
    left: bool,
}

/// Where a monster's face goes.
#[derive(Debug, Clone, Copy)]
struct Face {
    /// Midway between the eyes.
    at: Vec2,
    /// An eye's radius.
    r: f64,
}

/// How far a face reaches to each side of its middle, and down from its eyes, in eye radii.
const FACE: (f64, f64) = (2.8, 3.5);

impl Monster {
    /// Where its face goes in a frame `w` by `h` pixels: `beside` pixels off its shadow and
    /// under row `below`. It changes sides, and appears anew, when it no longer fits where it
    /// is. `None` when it fits nowhere.
    fn stand(&mut self, (w, h): (f64, f64), (beside, below): (f64, f64)) -> Option<Face> {
        let (lo, hi) = (self.lo, self.hi);
        let r = ((hi.x - lo.x).min(hi.y - lo.y) * 0.09)
            .min(w * 0.03)
            .max(2.0);
        let half = r * FACE.0;
        let middle = |left: bool| {
            if left {
                lo.x - beside - half
            } else {
                hi.x + beside + half
            }
        };
        let fits = |left: bool| middle(left) >= half && middle(left) + half <= w;
        if !fits(self.left) {
            if !fits(!self.left) {
                return None;
            }
            self.left = !self.left;
            self.shown = 0.0;
        }
        let at = Vec2::new(middle(self.left), below + r);
        (at.is_finite() && at.y + r * FACE.1 <= h).then_some(Face { at, r })
    }
}

/// The shadows in a frame, followed over time, and what is drawn round them.
#[derive(Debug, Clone)]
pub struct ShadowPlay {
    w: u32,
    h: u32,
    /// How much of each pixel is in shadow, 0 to 1, settled over time (for [`Self::pool`]).
    cover: Vec<f32>,
    /// Whether any of `cover` is above zero.
    any: bool,
    monsters: Vec<Monster>,
    born: u64,
    /// Seconds until a shadow that vanished is forgotten.
    unsure: f64,
    keep_out: KeepOut,
    /// Whether the backlight is a pool that fades to pure black before every edge, rather
    /// than a wash over the whole frame.
    pooled: bool,
}

impl ShadowPlay {
    /// For frames `w` by `h` pixels.
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            cover: vec![0.0; w as usize * h as usize],
            any: false,
            monsters: Vec::new(),
            born: 0,
            unsure: 0.0,
            keep_out: KeepOut::new(w, h),
            pooled: false,
        }
    }

    /// The same, with the backlight laid as a pool ([`pool_falloff`]) that is pure black at
    /// every edge of the frame, so a dark wall shows no lit rectangle round the picture.
    #[must_use]
    pub fn pooled(mut self) -> Self {
        self.pooled = true;
        self
    }

    /// How strong (0 to 1) the backlight is at pixel `(x, y)`: everywhere whole for a wash,
    /// fading to nothing before the edges for a pool.
    fn reach(&self, x: u32, y: u32) -> f32 {
        if self.pooled {
            pool_falloff(x, y, self.w, self.h)
        } else {
            1.0
        }
    }

    /// Whether `mask` is a mask of this frame.
    fn fits(&self, mask: &Gray) -> bool {
        mask.width == self.w && mask.height == self.h && mask.is_consistent()
    }

    /// Eases the silhouette toward this frame's `mask`, `dt` seconds after the last.
    fn settle(&mut self, mask: &Gray, dt: f64) {
        let shadow = self.fits(mask) && mask.data.iter().any(|&v| v > 0);
        if !shadow && !self.any {
            return;
        }
        let k = follow(dt, SETTLE) as f32;
        if shadow {
            let soft = features::blur(mask, SOFT);
            for (c, &m) in self.cover.iter_mut().zip(&soft.data) {
                *c += (f32::from(m) / 255.0 - *c) * k;
            }
        } else {
            for c in &mut self.cover {
                *c -= *c * k;
            }
        }
        self.any = false;
        for c in &mut self.cover {
            if *c < 1e-3 {
                *c = 0.0;
            } else {
                self.any = true;
            }
        }
    }

    /// Matches this frame's shadows to the monsters already here, eases each face toward its
    /// shadow, and lets monsters appear on new shadows and fade from lost ones. Says what it
    /// made of the people in the frame.
    fn track(&mut self, mask: &Gray, dt: f64) -> Sighting {
        let mut now = Sighting {
            whole: true,
            moving: 0.0,
            heads: 0.0,
        };
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        for m in &mut self.monsters {
            m.seen = false;
        }
        if self.fits(mask) {
            let frame = f64::from(self.w) * f64::from(self.h);
            let k = follow(dt, FOLLOW);
            for blob in features::contours(mask) {
                let area = features::polygon_area(&blob).abs();
                if area < frame * HEADS {
                    continue;
                }
                let (mut lo, mut hi) =
                    (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
                for p in &blob {
                    lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                    hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
                }
                now.heads = now.heads.max(heads_end(lo.y, hi.y, f64::from(self.w)));
                if area < frame * SMALLEST {
                    continue;
                }
                let centre = lo.lerp(hi, 0.5);
                let reach = (hi.x - lo.x).max(hi.y - lo.y) * 0.6;
                let near = self
                    .monsters
                    .iter_mut()
                    .filter(|m| !m.seen)
                    .map(|m| (m.lo.lerp(m.hi, 0.5).distance(centre), m))
                    .filter(|(d, _)| *d <= reach)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, m)) = near {
                    now.moving = now.moving.max(m.lo.distance(lo)).max(m.hi.distance(hi));
                    m.area = area.max(m.area * (-dt / FORGET).exp());
                    now.whole &= area >= m.area * WHOLE;
                    m.lo = m.lo.lerp(lo, k);
                    m.hi = m.hi.lerp(hi, k);
                    m.seen = true;
                } else {
                    self.born += 1;
                    self.monsters.push(Monster {
                        id: self.born,
                        lo,
                        hi,
                        shown: 0.0,
                        seen: true,
                        area,
                        left: f64::from(self.w) - hi.x < lo.x,
                    });
                }
            }
        }
        for m in &mut self.monsters {
            m.shown = if m.seen {
                (m.shown + dt / APPEAR).min(1.0)
            } else {
                (m.shown - dt / VANISH).max(0.0)
            };
        }
        now.whole &= !self.monsters.is_empty() && self.monsters.iter().all(|m| m.seen);
        let before = self.monsters.len();
        self.monsters.retain(|m| m.seen || m.shown > 0.0);
        self.unsure = if self.monsters.len() < before {
            FORGET
        } else {
            (self.unsure - dt).max(0.0)
        };
        now.whole &= self.unsure <= 0.0;
        now
    }

    /// Follows the shadows of this frame's `mask` and works out where light may go.
    fn watch(&mut self, mask: &Gray, dt: f64) {
        let now = self.track(mask, dt);
        let shadow = self.fits(mask) && mask.data.iter().any(|&v| v > 0);
        self.keep_out.update(shadow.then_some(mask), &now, dt);
    }

    /// The wall at pixel `(x, y)` under `look`'s backlight: how opaque the backlight is there,
    /// how bright the wall is with it, and how surely the camera would see a shadow on it.
    fn wall(&self, look: &Look<'_>, x: u32, y: u32) -> (f32, f32, f32) {
        let Some(backdrop) = look.backdrop else {
            // No camera watches: the shadow is the Simulated Wall's.
            return (0.0, 0.0, 1.0);
        };
        let share = self.reach(x, y);
        let b = behind(backdrop, (x, y), (self.w, self.h));
        let lit = lit_wall(b, share);
        let sure = light::smoothstep(SURE.0, SURE.1, f64::from(lit / WASH)) as f32;
        (wash_over(b) * share, lit, sure)
    }

    /// Shadow fill: `out` (resized to the frame and cleared) gets, over the backlight, a rim of
    /// slowly moving colour round every shadow of `mask` (255 = shadow, the size of the frame)
    /// that stands still, and the same colour where a shadow was a moment ago, as opaque as the
    /// tint. Nothing is drawn in a shadow, near one, or at the height of a head. `dt` is the
    /// seconds since the last frame and `t` the effect's own time.
    pub fn fill(&mut self, out: &mut Rgba, mask: &Gray, look: &Look<'_>, dt: f64, t: f64) {
        self.watch(mask, dt);
        out.clear_resize(self.w, self.h);
        let lit = self.keep_out.any();
        if !lit && look.backdrop.is_none() {
            return;
        }
        let (rgb, alpha) = light::split(look.color);
        let t = if t.is_finite() { t } else { 0.0 };
        for y in 0..self.h {
            for x in 0..self.w {
                let (back, least, sure) = self.wall(look, x, y);
                let open = if lit { self.keep_out.open(x, y) } else { 0.0 };
                let front = if open > 0.0 {
                    alpha * sure * open * self.keep_out.colour(x, y, t)
                } else {
                    0.0
                };
                let a = front + back * (1.0 - front);
                if a <= 0.0 {
                    continue;
                }
                let wave = if front > 0.0 {
                    let swell = (f64::from(x) * 0.045 + t * 1.7).sin()
                        * (f64::from(y) * 0.05 - t * 1.3).cos();
                    (0.65 + 0.35 * swell) as f32
                } else {
                    0.0
                };
                let i = y as usize * self.w as usize + x as usize;
                let px = &mut out.data[i * 4..i * 4 + 4];
                for (dst, c) in px.iter_mut().zip(rgb) {
                    // Never darker than the wall the backlight has lit.
                    let v = ((c * wave).max(least) * front + back * (1.0 - front)) / a;
                    *dst = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                px[3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }

    /// Shadow monsters: `out` (resized to the frame and cleared) gets, over the backlight, two
    /// blinking eyes and a row of teeth in the tint beside every big enough shadow of `mask`
    /// that stands still, below the height of a head and never in a shadow or near one. `dt` is
    /// the seconds since the last frame and `t` the effect's own time.
    pub fn monsters(&mut self, out: &mut Rgba, mask: &Gray, look: &Look<'_>, dt: f64, t: f64) {
        self.watch(mask, dt);
        light::begin(out, self.w, self.h);
        if look.backdrop.is_some() {
            for y in 0..self.h {
                for x in 0..self.w {
                    let (back, _, _) = self.wall(look, x, y);
                    if back > 0.0 {
                        let i = (y as usize * self.w as usize + x as usize) * 4;
                        out.data[i..i + 4].fill((back * 255.0).round() as u8);
                    }
                }
            }
        }
        if self.keep_out.any() {
            let (rgb, alpha) = light::split(look.color);
            let alpha = alpha * self.keep_out.still();
            let t = if t.is_finite() { t } else { 0.0 };
            let size = (f64::from(self.w), f64::from(self.h));
            let place = (self.keep_out.beside(), self.keep_out.below());
            let faces: Vec<(Monster, Face)> = self
                .monsters
                .iter_mut()
                .filter_map(|m| m.stand(size, place).map(|f| (m.clone(), f)))
                .collect();
            let spot = |x: u32, y: u32| {
                let (_, least, sure) = self.wall(look, x, y);
                (sure * self.keep_out.open(x, y), least)
            };
            for (m, f) in &faces {
                face(out, &spot, m, f, (rgb, alpha), t);
            }
        }
        light::finish(out);
    }

    /// Steady pool of backlight around any settled shadow in `mask`: fades to pure black
    /// (`[0, 0, 0, 0]`) on all four edges well before the frame ends and leaves the shadow
    /// itself unlit so no light falls on the person inside it.
    pub fn pool(&mut self, out: &mut Rgba, mask: &Gray, look: &Look<'_>, dt: f64) {
        self.settle(mask, dt);
        out.clear_resize(self.w, self.h);
        let Some(backdrop) = look.backdrop else {
            return;
        };
        let size = (self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y as usize * self.w as usize + x as usize;
                let wall = behind(backdrop, (x, y), size);
                let steady = wash_over(wall) * pool_falloff(x, y, self.w, self.h);
                let a = steady * (1.0 - edge(self.cover[i]));
                let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
                if alpha > 0 {
                    out.data[i * 4..i * 4 + 4].copy_from_slice(&[255, 255, 255, alpha]);
                }
            }
        }
    }

    /// How many shadows have a face.
    pub fn monsters_seen(&self) -> usize {
        self.monsters.len()
    }
}

/// How much light may go on a pixel (0 to 1), and how bright the wall is there already.
type Spot<'a> = dyn Fn(u32, u32) -> (f32, f32) + 'a;

/// Lays `rgb` at opacity `a` over the premultiplied pixel at `(x, y)`, as far as light may go
/// there, and never darker than the wall.
fn over(out: &mut Rgba, spot: &Spot<'_>, (x, y): (i64, i64), rgb: [f32; 3], a: f32) {
    if x < 0 || y < 0 || x >= i64::from(out.width) || y >= i64::from(out.height) {
        return;
    }
    let (open, least) = spot(x as u32, y as u32);
    let a = (a * open).clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let i = y as usize * out.width as usize + x as usize;
    let Some(px) = out.data.get_mut(i * 4..i * 4 + 4) else {
        return;
    };
    let [r, g, b] = rgb.map(|c| c.max(least));
    for (dst, src) in px.iter_mut().zip([r, g, b, 1.0]) {
        let v = src * a * 255.0 + f32::from(*dst) * (1.0 - a);
        *dst = v.round().clamp(0.0, 255.0) as u8;
    }
}

/// A filled ellipse with a soft rim (`squash` below 1 flattens it, for a blink).
fn ellipse(
    out: &mut Rgba,
    spot: &Spot<'_>,
    c: Vec2,
    (r, squash): (f64, f64),
    rgb: [f32; 3],
    a: f32,
) {
    if !c.is_finite() || !positive(r) {
        return;
    }
    let ry = (r * squash).max(0.5);
    let thin = r.min(ry);
    let (x0, x1) = (
        (c.x - r - 1.0).floor() as i64,
        (c.x + r + 1.0).ceil() as i64,
    );
    let (y0, y1) = (
        (c.y - ry - 1.0).floor() as i64,
        (c.y + ry + 1.0).ceil() as i64,
    );
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = ((x as f64 + 0.5 - c.x) / r, (y as f64 + 0.5 - c.y) / ry);
            let k = ((1.0 - (dx * dx + dy * dy).sqrt()) * thin + 0.5).clamp(0.0, 1.0);
            if k > 0.0 {
                over(out, spot, (x, y), rgb, a * k as f32);
            }
        }
    }
}

/// A tooth pointing down from the middle of its top edge at `top`, with soft sides.
fn tooth(
    out: &mut Rgba,
    spot: &Spot<'_>,
    top: Vec2,
    (half, height): (f64, f64),
    rgb: [f32; 3],
    a: f32,
) {
    if !top.is_finite() || !positive(half) || !positive(height) {
        return;
    }
    let slant = half.hypot(height);
    let (x0, x1) = (
        (top.x - half - 1.0).floor() as i64,
        (top.x + half + 1.0).ceil() as i64,
    );
    let (y0, y1) = (
        (top.y - 1.0).floor() as i64,
        (top.y + height + 1.0).ceil() as i64,
    );
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f64 + 0.5 - top.x, y as f64 + 0.5 - top.y);
            // How far inside the top edge and each slanting side the pixel's centre is.
            let sides = (height * (half - px.abs()) - half * py) / slant;
            let k = (py.min(sides) + 0.5).clamp(0.0, 1.0);
            if k > 0.0 {
                over(out, spot, (x, y), rgb, a * k as f32);
            }
        }
    }
}

/// One monster's eyes and teeth at `f`, in the tint `rgb` as opaque as `alpha`.
fn face(
    out: &mut Rgba,
    spot: &Spot<'_>,
    m: &Monster,
    f: &Face,
    (rgb, alpha): ([f32; 3], f32),
    t: f64,
) {
    let a = alpha * light::smoothstep(0.0, 1.0, m.shown) as f32;
    let (r, at) = (f.r, f.at);
    // Paler than the tint, and never white: it is the brightest thing here.
    let white = rgb.map(|c| (0.5 + 0.5 * c) * EYE);
    let shut = blinking(m.id, t);
    let glance = (t * 0.7 + hash01(m.id, 3) * std::f64::consts::TAU).sin() * r * 0.4;
    for side in [-1.5, 1.5] {
        let eye = at + Vec2::new(side * r, 0.0);
        if shut {
            ellipse(out, spot, eye, (r, 0.25), white, a);
        } else {
            ellipse(out, spot, eye, (r, 1.0), white, a);
            let pupil = eye + Vec2::new(glance, 0.0);
            ellipse(out, spot, pupil, (r * 0.45, 1.0), [0.04; 3], a);
        }
    }
    for i in 0..6 {
        let across = (f64::from(i) / 5.0 - 0.5) * 4.4 * r;
        let top = at + Vec2::new(across, 2.4 * r);
        tooth(out, spot, top, (r * 0.6, r * 1.1), rgb, a);
    }
}

#[cfg(test)]
mod people_tests;
#[cfg(test)]
mod tests;
