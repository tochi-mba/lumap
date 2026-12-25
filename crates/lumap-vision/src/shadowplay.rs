//! Light for people's shadows: a window onto a sky of slowly moving colour, or a monster's face.
//!
//! A shadow is found by comparing what the camera sees with what the projector should be
//! putting on the wall, and what these effects draw must never count in that sum: a fill that
//! changes what a shadow is expected to look like switches itself off, the shadow comes back,
//! and the room strobes. So the pictures made here keep two promises.
//!
//! * Where there is no shadow the wall is never darker than the backlight makes it: a faint
//!   wash over whatever part of the backdrop is too dark to throw a shadow at all ([`wash`]),
//!   or that wash in a pool that fades to pure black well before every edge of the frame
//!   ([`pool`], for a [`ShadowPlay::pooled`] one), which depends on the backdrop alone and is
//!   what the camera is told to expect. The backlight takes its colour from the tint and its
//!   colours drift, but how bright it reads to a camera never changes; what is drawn over it
//!   (a ring of light, a dancer) only ever makes the wall brighter.
//! * Inside a shadow nothing is darker than that lit wall, so light that spills past a
//!   shadow's edge, or stays behind when somebody moves, never reads as a shadow itself.
//!
//! The mask that comes from the camera is hard-edged, noisy and a tenth of a second late.
//! `ShadowPlay` settles it on a grid of cells a few pixels wide into a soft silhouette that
//! reaches a little ahead of somebody who walks and trails behind them like smoke, so the light
//! looks as if it streams off them and not as if it came late. A frame the camera drops does
//! not blank the room.
//!
//! With nobody there the effects play by themselves: dancers of light, or a small choir of
//! monsters. Each lamp has a dancer, or a monster, of its own colour.

mod body;
mod dancer;
mod face;
mod fill;
mod monsters;

use crate::paint::light;
use crate::room_fx::fx_kit::BigMoments;
use crate::room_fx::play_kit::{blend_row, family, flow, Cells};
use crate::room_fx::{LightDrive as Drive, MAX_LAMPS};
use crate::{Gray, Rgba};
use body::Body;

/// The backlight: how bright (0 to 1) a shadow effect makes a wall the rest of the show
/// leaves darker than this, so there is light for somebody to stand in.
pub const WASH: f32 = 0.3;
/// Seconds the silhouette takes to follow a shadow that comes, and one that goes: quick to
/// arrive, and a trail as it leaves.
const ARRIVE: f32 = 0.06;
const LEAVE: f32 = 0.26;
/// The silhouette's soft edge: the coverage at which it starts and at which it is whole.
const EDGE: (f32, f32) = (0.2, 0.8);
/// How long nobody has to be there before the effect plays by itself, in seconds.
const ALONE: f32 = 1.5;
/// How long after a beat the music is taken to go on, in seconds.
const MUSIC_KEEPS: f32 = 2.0;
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

/// How much of a pixel the silhouette covers, from its settled coverage.
#[inline]
fn edge(cover: f32) -> f32 {
    let t = ((cover - EDGE.0) / (EDGE.1 - EDGE.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How bright `rgb` reads to a camera, whichever of the two usual ways it weighs the colours:
/// the darker of them.
fn reads(rgb: [f32; 3]) -> f32 {
    let of = |w: [f32; 3]| rgb[0] * w[0] + rgb[1] * w[1] + rgb[2] * w[2];
    of([0.2126, 0.7152, 0.0722]).min(of([0.299, 0.587, 0.114]))
}

/// `rgb` with white let in until it reads at least `least`.
fn lifted(rgb: [f32; 3], least: f32) -> [f32; 3] {
    let now = reads(rgb);
    if now >= least {
        return rgb;
    }
    let k = ((least - now) / (1.0 - now).max(1e-3)).clamp(0.0, 1.0);
    rgb.map(|c| c + (1.0 - c) * k)
}

/// The shadows in a frame, settled over time, and what is drawn in them.
#[derive(Debug, Clone)]
pub struct ShadowPlay {
    w: u32,
    h: u32,
    cells: Cells,
    /// How much of each cell is in shadow this frame, 0 to 1, and settled over time.
    target: Vec<f32>,
    cover: Vec<f32>,
    /// What was in shadow a frame ago, before the players are added.
    before: Vec<f32>,
    /// Whether any of `cover` is above zero.
    any: bool,
    /// Which player each cell was last covered by: 0 a person, or a colour of [`Self::hues`].
    owner: Vec<u8>,
    /// How far each cell is inside the silhouette, and outside it, in pixels.
    inside: Vec<f32>,
    outside: Vec<f32>,
    /// The patch of shadow each cell is in this frame, from 1; 0 for none.
    label: Vec<u16>,
    stack: Vec<u32>,
    patches: Vec<body::Patch>,
    bodies: Vec<Body>,
    born: u64,
    /// The colour of each owner.
    hues: [[f32; 3]; 1 + MAX_LAMPS],
    /// How strong the backlight is on each cell: all of it for a wash, fading to nothing
    /// before the edges for a pool.
    reach: Vec<f32>,
    /// The soft light behind the silhouette and the light in it, premultiplied.
    back: Vec<[f32; 4]>,
    front: Vec<[f32; 4]>,
    /// Rows blended between cells, kept so that a frame allocates nothing.
    rows: (Vec<[f32; 1]>, Vec<[f32; 4]>, Vec<[f32; 4]>),
    /// Seconds since anybody was there, and how far the players have come on, 0 to 1.
    alone: f32,
    playing: f32,
    /// The rings running out from the silhouettes.
    pulses: Vec<fill::Pulse>,
    next_pulse: f32,
    moments: BigMoments,
    /// The dance's own clock, faster with the music.
    groove: f32,
    pulled: [bool; MAX_LAMPS],
    /// Seconds since each lamp's player was set off.
    leapt: [f32; MAX_LAMPS],
    strikes: u32,
    on_beat: bool,
    since_beat: f32,
}

/// What happened this frame.
#[derive(Debug, Clone, Copy, Default)]
struct Now {
    dt: f32,
    beat: bool,
    /// A big moment has come.
    big: bool,
}

impl ShadowPlay {
    /// For frames `w` by `h` pixels.
    #[must_use]
    pub fn new(w: u32, h: u32) -> Self {
        let cells = Cells::of(w, h);
        let n = cells.len();
        Self {
            w,
            h,
            cells,
            target: vec![0.0; n],
            cover: vec![0.0; n],
            before: vec![0.0; n],
            any: false,
            owner: vec![0; n],
            inside: vec![0.0; n],
            outside: vec![f32::MAX; n],
            label: vec![0; n],
            stack: Vec::with_capacity(n),
            patches: Vec::with_capacity(64),
            bodies: Vec::with_capacity(16),
            born: 0,
            hues: [[1.0; 3]; 1 + MAX_LAMPS],
            reach: vec![1.0; n],
            back: vec![[0.0; 4]; n],
            front: vec![[0.0; 4]; n],
            rows: (Vec::new(), Vec::new(), Vec::new()),
            alone: 0.0,
            playing: 0.0,
            pulses: Vec::with_capacity(16),
            next_pulse: 0.0,
            moments: BigMoments::new(0x5ade, 12.0, 20.0),
            groove: 0.0,
            pulled: [false; MAX_LAMPS],
            leapt: [f32::INFINITY; MAX_LAMPS],
            strikes: 0,
            on_beat: false,
            since_beat: f32::INFINITY,
        }
    }

    /// The same, with the backlight laid as a pool ([`pool_falloff`]) that is pure black at
    /// every edge of the frame, so a dark wall shows no lit rectangle round the picture.
    #[must_use]
    pub fn pooled(mut self) -> Self {
        for i in 0..self.cells.len() {
            let [x, y] = self.cells.middle(i);
            self.reach[i] = pool_falloff(x as u32, y as u32, self.w, self.h);
        }
        self
    }

    /// The lamps whose dancer or monster was set off since this was last asked, a bit each.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// How many shadows of people are followed.
    pub fn people(&self) -> usize {
        self.bodies.len()
    }

    /// How much of pixel `(x, y)` the settled silhouette covers, 0 to 1.
    pub fn coverage(&self, x: u32, y: u32) -> f32 {
        if x >= self.w || y >= self.h {
            return 0.0;
        }
        edge(self.cover_at(x as usize, y as usize))
    }

    /// The settled coverage at pixel `(x, y)` of the frame, blended between cells.
    #[inline]
    fn cover_at(&self, x: usize, y: usize) -> f32 {
        let c = self.cells;
        let (x0, x1, kx) = c.between(x, c.cols);
        let (y0, y1, ky) = c.between(y, c.rows);
        let at = |cx: usize, cy: usize| self.cover[cy * c.cols + cx];
        let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * kx;
        let low = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * kx;
        top + (low - top) * ky
    }

    /// Moves the clocks on: the beat, the big moments, the lamps' triggers and whether the
    /// room is empty.
    fn clocks(&mut self, drive: &Drive<'_>) -> Now {
        let dt = drive.step();
        let over = drive.hit() > 0.6;
        let beat = over && !self.on_beat;
        self.on_beat = over;
        self.since_beat = if beat { 0.0 } else { self.since_beat + dt };
        let big = self.moments.step(dt, drive.hit());
        self.groove += dt * (1.0 + 1.3 * drive.audio);
        for since in &mut self.leapt {
            *since += dt;
        }
        self.hues[0] = drive.rgb();
        for (i, lamp) in drive.lamps.iter().enumerate() {
            self.hues[1 + i] = crate::room_fx::play_kit::lamp_light(lamp.rgb);
            let pulled = lamp.trigger > 0.6;
            if pulled && !self.pulled[i] {
                self.leapt[i] = 0.0;
                self.strikes |= 1u32.checked_shl(u32::from(lamp.number)).unwrap_or(0);
            }
            self.pulled[i] = pulled;
        }
        Now { dt, beat, big }
    }

    /// Whether music plays.
    fn music(&self) -> bool {
        self.since_beat < MUSIC_KEEPS
    }

    /// Whether anybody is there, and so how far the players that fill an empty room are on.
    fn notice(&mut self, dt: f32) {
        let somebody = self.bodies.iter().any(|b| b.seen);
        self.alone = if somebody { 0.0 } else { self.alone + dt };
        let to = if self.alone > ALONE { 1.0 } else { 0.0 };
        let step = dt / 0.6;
        self.playing += (to - self.playing).clamp(-step, step);
    }

    /// The backlight on every cell, into `back`: two of the tint's colours that drift through
    /// one another, everywhere as bright to a camera as the plain white one it is told of.
    fn backlight(&mut self, backdrop: Option<&Gray>, t: f32) {
        let Some(backdrop) = backdrop else {
            self.back.fill([0.0; 4]);
            return;
        };
        let ends = [-0.55, 0.6].map(|k| {
            // Never so deep a colour that the light would hide what is behind it.
            lifted(family(self.hues[0], k), 0.42)
        });
        let size = (self.w, self.h);
        let tall = 1.0 / self.h.max(1) as f32;
        for (i, cell) in self.back.iter_mut().enumerate() {
            let share = self.reach[i];
            let [x, y] = self.cells.middle(i);
            let b = behind(backdrop, (x as u32, y as u32), size);
            if share <= 0.0 || b >= WASH || b.is_nan() {
                *cell = [0.0; 4];
                continue;
            }
            let n = flow(x * tall * 0.8, y * tall * 0.8, t * 0.6);
            let k = light::smoothstep(0.2, 0.8, f64::from(n)) as f32;
            let rgb: [f32; 3] = std::array::from_fn(|c| ends[0][c] + (ends[1][c] - ends[0][c]) * k);
            let a = share * (WASH - b) / (reads(rgb) - b);
            *cell = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
        }
    }

    /// How bright the lit wall reads at cell `i`: nothing in a shadow is darker than this.
    fn least(&self, backdrop: Option<&Gray>, i: usize) -> f32 {
        let Some(backdrop) = backdrop else {
            return 0.0;
        };
        let [x, y] = self.cells.middle(i);
        let b = behind(backdrop, (x as u32, y as u32), (self.w, self.h));
        b.max(b + (WASH - b) * self.reach[i])
    }

    /// Lays `front` in the silhouette over `back`, pixel by pixel, into `out` (premultiplied).
    fn lay(&mut self, out: &mut Rgba) {
        light::begin(out, self.w, self.h);
        let c = self.cells;
        if self.w == 0 || self.h == 0 {
            return;
        }
        let (mut cover, mut back, mut front) = std::mem::take(&mut self.rows);
        let stride = self.w as usize * 4;
        for (y, line) in out.data.chunks_exact_mut(stride).enumerate() {
            let as_cells: &[[f32; 1]] = self.cover.as_chunks().0;
            blend_row(c, as_cells, y, &mut cover);
            blend_row(c, &self.back, y, &mut back);
            blend_row(c, &self.front, y, &mut front);
            for col in 0..=c.cols {
                // The pixels from the middle of one cell to the middle of the next.
                let half = c.side as f32 * 0.5 + 0.5;
                let from = (col as f32 * c.side as f32 - half).ceil().max(0.0) as usize;
                let to = ((col as f32 + 1.0) * c.side as f32 - half).ceil() as usize;
                let (a, b) = (col.saturating_sub(1), col.min(c.cols - 1));
                let lit = cover[a][0] > EDGE.0 || cover[b][0] > EDGE.0;
                if !lit && back[a][3] <= 0.0 && back[b][3] <= 0.0 {
                    continue;
                }
                let to = to.min(self.w as usize);
                for x in from..to {
                    let k = c.between(x, c.cols).2 * f32::from(u8::from(a != b));
                    let mut px: [f32; 4] =
                        std::array::from_fn(|v| back[a][v] + (back[b][v] - back[a][v]) * k);
                    if lit {
                        let e = edge(cover[a][0] + (cover[b][0] - cover[a][0]) * k);
                        let f: [f32; 4] =
                            std::array::from_fn(|v| front[a][v] + (front[b][v] - front[a][v]) * k);
                        let through = 1.0 - f[3].min(1.0) * e;
                        px = std::array::from_fn(|v| px[v] * through + f[v] * e);
                    }
                    let dst = &mut line[x * 4..x * 4 + 4];
                    for (d, v) in dst.iter_mut().zip(px) {
                        *d = (v.min(1.0) * 255.0 + 0.5) as u8;
                    }
                }
            }
        }
        self.rows = (cover, back, front);
    }
}

/// Maximum channel value (0..=1) for capped monster eye/tooth whites (never pure 255).
pub const MONSTER_EYE_MAX: f32 = 0.88;
/// Minimum seconds a held mask resists clearing on camera drops, keeping transitions at most
/// 2.5 per second (strictly under the 3 Hz flash limit even when every 6th frame is dropped).
pub const MASK_DROP_HOLD_SECS: f32 = 0.4;

/// Caps and softly tints a bright RGB value so eyes and teeth never blow out to pure white.
#[must_use]
pub fn cap_white_tint(rgb: [f32; 3], max_channel: f32) -> [f32; 3] {
    let cap = if max_channel.is_finite() {
        max_channel.clamp(0.0, 1.0)
    } else {
        MONSTER_EYE_MAX
    };
    let clean = rgb.map(|c| {
        if c.is_finite() {
            c.clamp(0.0, 1.0)
        } else {
            0.0
        }
    });
    let spread = clean[0].max(clean[1]).max(clean[2]) - clean[0].min(clean[1]).min(clean[2]);
    let tinted = if spread < 0.06 && clean[0].max(clean[1]).max(clean[2]) > 0.7 {
        [clean[0] * 0.99, clean[1] * 0.97, clean[2] * 0.90]
    } else {
        clean
    };
    let peak = tinted[0].max(tinted[1]).max(tinted[2]);
    if peak > cap && peak > 0.0 {
        let scale = cap / peak;
        tinted.map(|c| c * scale)
    } else {
        tinted
    }
}

/// Expands every marked pixel of `mask` (`> 0`) by `pad_px` pixels (Euclidean disc) into `out`,
/// producing the forbidden shadow zone (person plus safety margin) where D1 keeps light off.
///
/// NOTE (two projectors): a second projector reaching the same spot may still light inside the
/// first projector's shadow until multi-projector shadow coordination is wired.
pub fn forbid_shadow_margin(mask: &Gray, pad_px: u32, out: &mut Gray) {
    let (w, h) = (mask.width, mask.height);
    if w == 0 || h == 0 || !mask.is_consistent() {
        *out = Gray::new(w, h);
        return;
    }
    if out.width != w || out.height != h || !out.is_consistent() {
        *out = Gray::new(w, h);
    }
    out.data.fill(0);
    let r = i64::from(pad_px);
    let r2 = r * r;
    let wi = i64::from(w);
    let hi = i64::from(h);
    for y in 0..hi {
        for x in 0..wi {
            if mask.data[(y * wi + x) as usize] == 0 {
                continue;
            }
            if r == 0 {
                out.data[(y * wi + x) as usize] = 255;
                continue;
            }
            let y0 = (y - r).max(0);
            let y1 = (y + r).min(hi - 1);
            let x0 = (x - r).max(0);
            let x1 = (x + r).min(wi - 1);
            for ny in y0..=y1 {
                let dy = ny - y;
                let dy2 = dy * dy;
                for nx in x0..=x1 {
                    let dx = nx - x;
                    if dx * dx + dy2 <= r2 {
                        out.data[(ny * wi + nx) as usize] = 255;
                    }
                }
            }
        }
    }
}

/// D1-safe light removal: inside every pixel marked in `forbidden` (`> 0`), removes any effect
/// light so nothing is brighter than the steady `backlight` (or pure black `[0, 0, 0, 0]` when
/// `backlight` is `None`). Never adds light beside people.
pub fn keep_out_of_shadow(out: &mut Rgba, forbidden: &Gray, backlight: Option<&Gray>) {
    let (w, h) = (out.width, out.height);
    if w == 0
        || h == 0
        || !out.is_consistent()
        || forbidden.width != w
        || forbidden.height != h
        || !forbidden.is_consistent()
    {
        return;
    }
    let back = backlight.filter(|b| b.width > 0 && b.height > 0 && b.is_consistent());
    let stride = w as usize * 4;
    for y in 0..h {
        let row_f = &forbidden.data[y as usize * w as usize..(y as usize + 1) * w as usize];
        let row_o = &mut out.data[y as usize * stride..(y as usize + 1) * stride];
        for (x, &mark) in row_f.iter().enumerate() {
            if mark == 0 {
                continue;
            }
            let px = &mut row_o[x * 4..x * 4 + 4];
            if let Some(bg) = back {
                let luma = if bg.width == w && bg.height == h {
                    bg.data[y as usize * w as usize + x]
                } else {
                    (behind(bg, (x as u32, y), (w, h)) * 255.0).round() as u8
                };
                let a = (pool_alpha(luma, (x as u32, y), (w, h)) * 255.0).round() as u8;
                if a == 0 {
                    px.fill(0);
                } else {
                    px.copy_from_slice(&[255, 255, 255, a]);
                }
            } else {
                px.fill(0);
            }
        }
    }
}

/// Holds each pixel of a person's shadow mask across brief camera drops (e.g. a dropped frame
/// every sixth frame, or a child briefly lost while holding a grown-up's hand) so light stays
/// off faces and empty-frame dropouts cannot strobe faster than three switches per second.
#[derive(Debug, Clone, Default)]
pub struct MaskDropGuard {
    held: Gray,
    /// Per-pixel remaining hold time in seconds after the camera stops seeing that pixel.
    hold_left: Vec<f32>,
    /// True while any shadow pixel is currently held.
    active: bool,
}

impl MaskDropGuard {
    /// A blank guard for frames `w` by `h`.
    #[must_use]
    pub fn new(w: u32, h: u32) -> Self {
        let n = w as usize * h as usize;
        Self {
            held: Gray::new(w, h),
            hold_left: vec![0.0; n],
            active: false,
        }
    }

    /// Updates the guard with `incoming` after `dt` seconds and returns the safe shadow mask.
    ///
    /// Seen pixels refresh their hold timer to [`MASK_DROP_HOLD_SECS`]; unseen pixels stay
    /// forbidden until their timer expires. That keeps a lost child or hand dark during brief
    /// dropouts without accumulating permanent ghost trails, and prevents > 3 Hz dropout
    /// switching.
    pub fn update(&mut self, incoming: &Gray, dt: f32) -> &Gray {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let fits = incoming.width == self.held.width
            && incoming.height == self.held.height
            && incoming.is_consistent();
        let mut any = false;
        for (i, (left, h)) in self
            .hold_left
            .iter_mut()
            .zip(self.held.data.iter_mut())
            .enumerate()
        {
            if fits && incoming.data[i] > 0 {
                *left = MASK_DROP_HOLD_SECS;
                *h = 255;
                any = true;
            } else if *left > 0.0 {
                *left = (*left - dt).max(0.0);
                if *left > 0.0 {
                    *h = 255;
                    any = true;
                } else {
                    *h = 0;
                }
            } else {
                *h = 0;
            }
        }
        self.active = any;
        &self.held
    }

    /// True if any shadow pixel is currently held.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod safety_tests {
    use super::*;

    fn luma(px: [u8; 4]) -> f64 {
        let a = f64::from(px[3]) / 255.0;
        (0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2])) * a
    }

    fn drive(t: f64) -> Drive<'static> {
        Drive {
            color: [1.0, 0.5, 0.2, 1.0],
            intensity: 1.0,
            t,
            dt: 1.0 / 30.0,
            ..Drive::default()
        }
    }

    #[test]
    fn a_child_holding_a_hand_whom_the_camera_loses_gets_no_light_on_the_face() {
        let (w, h) = (120u32, 80u32);
        let backdrop = Gray::new(w, h);
        let mut expected_pool = Rgba::default();
        pool(&mut expected_pool, &backdrop);
        // Grown-up on the left, child holding their hand on the right.
        let both = Gray::from_fn(w, h, |x, y| {
            let adult = (25..50).contains(&x) && (12..75).contains(&y);
            let child = (52..72).contains(&x) && (34..75).contains(&y);
            if adult || child {
                255
            } else {
                0
            }
        });
        let adult_only = Gray::from_fn(w, h, |x, y| {
            if (25..50).contains(&x) && (12..75).contains(&y) {
                255
            } else {
                0
            }
        });
        let mut guard = MaskDropGuard::new(w, h);
        let mut forbidden = Gray::new(w, h);
        let mut play = ShadowPlay::new(w, h).pooled();
        let mut out = Rgba::default();

        // First half second: camera sees both adult and child.
        for i in 0..15u32 {
            let safe = guard.update(&both, 1.0 / 30.0);
            forbid_shadow_margin(safe, 3, &mut forbidden);
            play.fill(&mut out, safe, Some(&backdrop), &drive(f64::from(i) / 30.0));
            keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));
        }
        // Camera loses the child for 0.3 s (~9 frames) while keeping the adult.
        for i in 15..24u32 {
            let safe = guard.update(&adult_only, 1.0 / 30.0);
            forbid_shadow_margin(safe, 3, &mut forbidden);
            play.fill(&mut out, safe, Some(&backdrop), &drive(f64::from(i) / 30.0));
            keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));
            // Every pixel on the child's face stays at or below the steady backlight.
            for y in 36..50 {
                for x in 55..69 {
                    let is = luma(out.get(x, y));
                    let max_allowed = luma(expected_pool.get(x, y)) + 0.5;
                    assert!(
                        is <= max_allowed,
                        "frame {i} lit child face at ({x}, {y}): {is} > {max_allowed}"
                    );
                }
            }
        }
    }

    #[test]
    fn dropped_mask_every_sixth_frame_switches_at_most_three_times_per_second() {
        let (w, h) = (64u32, 48u32);
        let person = Gray::from_fn(w, h, |x, y| {
            if (20..44).contains(&x) && (10..42).contains(&y) {
                255
            } else {
                0
            }
        });
        let empty = Gray::new(w, h);
        let mut guard = MaskDropGuard::new(w, h);
        let mut states = Vec::with_capacity(300);
        for frame in 0..300u32 {
            let incoming = if frame % 6 == 5 { &empty } else { &person };
            guard.update(incoming, 1.0 / 30.0);
            states.push(guard.is_active());
        }
        let switches: usize = states.windows(2).filter(|p| p[0] != p[1]).count();
        assert_eq!(
            switches, 0,
            "transient 1-in-6 drops caused {switches} switches"
        );
        // Now verify sustained absence clears cleanly once past MASK_DROP_HOLD_SECS.
        for _ in 0..15 {
            guard.update(&empty, 1.0 / 30.0);
        }
        assert!(!guard.is_active(), "sustained absence clears after hold");
    }

    #[test]
    fn keep_out_of_shadow_removes_light_inside_dilated_margin_for_both_effects() {
        let (w, h) = (120u32, 80u32);
        let backdrop = Gray::new(w, h);
        let mut expected_pool = Rgba::default();
        pool(&mut expected_pool, &backdrop);
        let mask = Gray::from_fn(w, h, |x, y| {
            if (40..80).contains(&x) && (20..60).contains(&y) {
                255
            } else {
                0
            }
        });
        let mut forbidden = Gray::new(w, h);
        forbid_shadow_margin(&mask, 4, &mut forbidden);

        for monsters in [false, true] {
            let mut play = ShadowPlay::new(w, h).pooled();
            let mut out = Rgba::default();
            for age in 0..30u32 {
                let look = drive(f64::from(age) / 30.0);
                if monsters {
                    play.monsters(&mut out, &mask, Some(&backdrop), &look);
                } else {
                    play.fill(&mut out, &mask, Some(&backdrop), &look);
                }
                keep_out_of_shadow(&mut out, &forbidden, Some(&backdrop));
                for y in 0..h {
                    for x in 0..w {
                        if forbidden.get(x, y) > 0 {
                            let is = luma(out.get(x, y));
                            let base = luma(expected_pool.get(x, y));
                            assert!(
                                is <= base + 0.5,
                                "monsters={monsters} age={age} ({x},{y}): {is} > {base}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cap_white_tint_prevents_pure_white_and_blinks_ease_smoothly() {
        let capped = cap_white_tint([1.0, 1.0, 1.0], MONSTER_EYE_MAX);
        assert!(capped.iter().all(|&c| c <= MONSTER_EYE_MAX + 1e-6));
        assert!(
            (capped[0] - capped[2]).abs() > 0.04,
            "capped white stays softly tinted: {capped:?}"
        );
        // Monster blinking in monsters.rs eases smoothly over multiple frames at 30 fps.
        let dt = 1.0 / 30.0;
        let samples: Vec<f32> = (0..600)
            .map(|i| monsters::blinking(1, f64::from(i) * dt))
            .collect();
        let start = (1..samples.len())
            .find(|&i| samples[i] > 0.0 && samples[i - 1] == 0.0)
            .unwrap_or(0);
        assert!(start > 0, "monster blinked at least once in 20 s");
        let len = samples[start..].iter().take_while(|&&v| v > 0.0).count();
        assert!(len >= 4, "blink lasted only {len} frames at 30 fps");
        assert!(
            samples[start..start + len]
                .iter()
                .any(|&v| v > 0.1 && v < 0.9),
            "blink must ease through intermediate values"
        );
    }
}
