//! What the room wonders share (Rising tide, Blueprint, Laser sweep, Creeping frost, Window
//! light, Hanging lanterns, Peekaboo, Corner cobwebs, Black hole, Thunderstorm): the one call
//! every one of them answers, a hash and a smooth noise that the same seed always gives
//! the same way, the rising edge of a beat or a trigger, and the shadows the room's real
//! relief casts from a light.
//!
//! Each wonder reads a scan's [`RoomFields`] (worked out once per scan) and the
//! [`Drive`] of the light and relief effects each frame, and draws light on true black.

use super::fx_kit::{BigMoments, FadeEnvelope};
use super::light_kit::{unit, Drive};
use super::nature::apply_clutter_mask;
use super::{Lamp, Lamps, MAX_LAMPS};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields};
use lumap_core::geom::Vec2;

/// How high a level ledge or lip stands off the wall for the shadows it casts, on the scan's
/// 0 to 1 scale of relief: the scan names it as something that stands out, not how far.
pub const LEDGE_HEIGHT: f32 = 0.35;
/// The most steps a shadow ray takes toward its light.
const SHADOW_STEPS: u32 = 160;
/// How hard a ray that passes under the relief is shadowed: a ray this far under (in relief)
/// is in full shadow, so the shadow's edge is soft.
const SHADOW_SOFT: f32 = 12.0;

/// One of the room wonders: it moves one frame on and draws it into `out`.
pub trait Wonder: Send {
    /// Moves the effect one frame on (by `drive.dt`) and draws it into `out`, at the size of
    /// `fields`.
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>);

    /// How many real seconds have passed since the last frame, told before each `render`: the
    /// drive's own time runs at the show's speed, and what must keep to the real clock (how
    /// often a whole wall may flash) counts these.
    fn real_time(&mut self, _seconds: f32) {}
}

/// 32 well-mixed bits from two numbers and a seed: the same three give the same bits.
#[inline]
pub(crate) fn hash(a: u32, b: u32, seed: u32) -> u32 {
    let mut h = a.wrapping_mul(0x8da6_b343)
        ^ b.wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f).rotate_left(7);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

/// A number from 0 up to (not including) 1 from two numbers and a seed.
#[inline]
pub(crate) fn hash01(a: u32, b: u32, seed: u32) -> f32 {
    (hash(a, b, seed) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise from 0 to 1 at `(x, y)`, one cell per unit: the same seed gives the
/// same hills everywhere.
#[inline]
pub(crate) fn noise(x: f32, y: f32, seed: u32) -> f32 {
    if !x.is_finite() || !y.is_finite() {
        return 0.5;
    }
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32 as u32, fy as i32 as u32);
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let at = |dx: u32, dy: u32| hash01(ix.wrapping_add(dx), iy.wrapping_add(dy), seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    top + (bottom - top) * sy
}

/// Smooth step from 0 at `e0` to 1 at `e1`.
#[inline]
pub(crate) fn ease(e0: f32, e1: f32, x: f32) -> f32 {
    let span = e1 - e0;
    if span.abs() < 1e-9 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = unit((x - e0) / span);
    t * t * (3.0 - 2.0 * t)
}

/// The moment something goes over a mark: a trigger being pulled.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Rising {
    over: bool,
}

impl Rising {
    /// True the first frame `level` is over `mark`, false while it stays over.
    pub(crate) fn hit(&mut self, level: f32, mark: f32) -> bool {
        let over = level > mark;
        let fresh = over && !self.over;
        self.over = over;
        fresh
    }
}

/// How far the sound must jump for a beat. At the default audio reactivity a beat is worth
/// 0.3 of the drive, so this hears one well below that too.
const BEAT_JUMP: f32 = 0.1;
/// The drive over which a beat counts as a loud one: at the default audio reactivity (where
/// the most it reads is 0.5), a beat in a full passage of a song.
const LOUD: f32 = 0.4;

/// What just happened, this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Moment {
    /// A beat landed.
    pub beat: bool,
    /// It was a loud one.
    pub loud: bool,
    /// A controller's trigger was pulled.
    pub pulled: bool,
}

/// Hears the beats and the trigger pulls in the drive. A beat is a jump up from the lowest the
/// sound has been since the last one, so it is heard over a loud passage's steady level too.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Moments {
    low: f32,
    trigger: Rising,
}

impl Moments {
    /// What just happened.
    pub(crate) fn read(&mut self, drive: &Drive<'_>) -> Moment {
        let level = drive.hit();
        self.low = self.low.min(level);
        let beat = level - self.low > BEAT_JUMP;
        if beat {
            self.low = level;
        }
        Moment {
            beat,
            loud: beat && unit(drive.audio) > LOUD,
            pulled: self.trigger.hit(unit(drive.trigger), 0.9),
        }
    }
}

/// Hears each located controller's own trigger, told apart by its number.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Pulls([Rising; MAX_LAMPS]);

impl Pulls {
    /// Those of `lamps` whose trigger was pulled this frame.
    pub(crate) fn fresh(&mut self, lamps: &Lamps) -> Lamps {
        let mut fired = [false; MAX_LAMPS];
        for (i, (rising, fired)) in self.0.iter_mut().zip(&mut fired).enumerate() {
            let level = lamps
                .iter()
                .filter(|l| usize::from(l.number) % MAX_LAMPS == i)
                .map(|l| unit(l.trigger))
                .fold(0.0, f32::max);
            *fired = rising.hit(level, 0.9);
        }
        lamps
            .iter()
            .filter(|l| fired[usize::from(l.number) % MAX_LAMPS])
            .copied()
            .collect()
    }
}

/// The colour of `lamp`'s light bar at full brightness; `None` when it is dark.
pub(crate) fn bar_colour(lamp: &Lamp) -> Option<[f32; 3]> {
    let most = lamp.rgb.iter().copied().fold(0.0, f32::max);
    (most > 0.05).then(|| lamp.rgb.map(|v| unit(v / most)))
}

/// Finishes a wonder's frame: straight alpha, and nothing on the scan's clutter where the
/// show keeps it dark.
pub(crate) fn finish(out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
    light::finish(out);
    apply_clutter_mask(out, fields, drive.respect_clutter);
}

/// How thick a shelf is taken to be for its shadow in a frame of `w` by `h`, in pixels.
fn shelf_band(w: u32, h: u32) -> u32 {
    (w.min(h) as f32 * 0.02).max(2.0).ceil() as u32
}

/// How high each pixel stands off the wall for the shadows it casts: the scan's relief, a thin
/// band along every vouched level and upright rail, geometric creases, and unreached-patch rims.
pub(crate) fn occluders(fields: &RoomFields) -> Field {
    let (w, h) = (fields.width, fields.height);
    let n = w as usize * h as usize;
    let mut occ = if fields.relief.data.len() == n {
        fields.relief.clone()
    } else {
        Field::new(w, h)
    };
    if n == 0 {
        return occ;
    }
    let band = i64::from(shelf_band(w, h));
    let half = (band / 2).max(1);
    for rail in fields.anchors.rails() {
        let steps = (rail.length().ceil() as u32).max(1);
        let level = rail.is_level();
        for k in 0..=steps {
            let p = rail.at(k as f32 / steps as f32);
            let (x, y) = (p[0].floor() as i64, p[1].floor() as i64);
            if level {
                for dy in 0..band {
                    let yy = y + dy;
                    if (0..i64::from(w)).contains(&x) && (0..i64::from(h)).contains(&yy) {
                        let i = yy as usize * w as usize + x as usize;
                        occ.data[i] = occ.data[i].max(LEDGE_HEIGHT);
                    }
                }
            } else {
                for dx in -half..=half {
                    let xx = x + dx;
                    if (0..i64::from(w)).contains(&xx) && (0..i64::from(h)).contains(&y) {
                        let i = y as usize * w as usize + xx as usize;
                        occ.data[i] = occ.data[i].max(LEDGE_HEIGHT * 0.85);
                    }
                }
            }
        }
    }
    if fields.crease_dt.data.len() == n {
        for (o, &d) in occ.data.iter_mut().zip(&fields.crease_dt.data) {
            if d.is_finite() && d <= 1.2 {
                *o = o.max(LEDGE_HEIGHT * 0.8);
            }
        }
    }
    if fields.unreached_edges.data.len() == n {
        for (o, &u) in occ.data.iter_mut().zip(&fields.unreached_edges.data) {
            if u > 0.5 {
                *o = o.max(LEDGE_HEIGHT * 0.9);
            }
        }
    }
    occ
}

/// Where a light that throws the room's shadows is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Sun {
    /// Far away, toward `dir` (a unit vector in the frame, y down), rising `rise` of relief a
    /// pixel: the sun, or a flash of lightning.
    Toward {
        /// The way to the light across the wall.
        dir: [f32; 2],
        /// How steeply the light comes down, in relief per pixel.
        rise: f32,
    },
    /// Near, at `at` (pixels) and `height` (relief) off the wall: a lantern.
    At {
        /// Where across the wall.
        at: [f32; 2],
        /// How far off the wall, in relief.
        height: f32,
    },
}

/// How much of `sun`'s light reaches each cell of `cell` pixels square, from 0 (in the
/// shadow of what stands off the wall, by `occ`) to 1, into `out` (sized to fit). A shadow
/// ray from a faraway light runs at most `reach` pixels, and no further than the tallest thing
/// can shade; a near light reaches no further than `reach`, and past it cells are left at 0.
pub(crate) fn lit_map(occ: &Field, sun: Sun, cell: u32, reach: f32, out: &mut Field) {
    lit_start(occ, cell, out);
    lit_rows(occ, sun, cell, reach, 0..out.height, out);
}

/// Sizes `out` for a [`lit_map`] of `occ` in cells of `cell` pixels, all of it lit.
pub(crate) fn lit_start(occ: &Field, cell: u32, out: &mut Field) {
    let cell = cell.max(1);
    out.width = occ.width.div_ceil(cell);
    out.height = occ.height.div_ceil(cell);
    out.data.clear();
    out.data
        .resize(out.width as usize * out.height as usize, 1.0);
}

/// The rows `rows` of a [`lit_map`] into `out`, sized by [`lit_start`]: a map can be worked out
/// a few rows a frame.
pub(crate) fn lit_rows(
    occ: &Field,
    sun: Sun,
    cell: u32,
    reach: f32,
    rows: std::ops::Range<u32>,
    out: &mut Field,
) {
    let cell = cell.max(1);
    let (w, h) = (occ.width, occ.height);
    let (cw, ch) = (out.width, out.height);
    if occ.data.len() != w as usize * h as usize || w == 0 || h == 0 {
        return;
    }
    let size = cell as f32;
    let tallest = occ.max();
    // Never a step so long that a ray passes over a shelf without meeting it.
    let stride = shelf_band(w, h) as f32 * 0.8;
    for cy in rows.start..rows.end.min(ch) {
        for cx in 0..cw {
            let p = [(cx as f32 + 0.5) * size, (cy as f32 + 0.5) * size];
            let base = occ.sample(p[0], p[1]);
            let (v, top, length) = match sun {
                Sun::Toward { dir, rise } => {
                    let far = ((tallest - base) / rise.max(1e-4) + size).min(reach);
                    ([dir[0] * far, dir[1] * far], base + rise * far, far)
                }
                Sun::At { at, height } => {
                    let v = [at[0] - p[0], at[1] - p[1]];
                    (v, height, v[0].hypot(v[1]))
                }
            };
            if !length.is_finite() || length < 1.0 {
                continue;
            }
            if matches!(sun, Sun::At { .. }) && length > reach {
                out.data[(cy * cw + cx) as usize] = 0.0;
                continue;
            }
            let mut lit = 1.0f32;
            let steps = ((length / stride).ceil() as u32).clamp(4, SHADOW_STEPS);
            for s in 1..=steps {
                let k = s as f32 / steps as f32;
                let q = [p[0] + v[0] * k, p[1] + v[1] * k];
                if q[0] < 0.0 || q[1] < 0.0 || q[0] >= w as f32 || q[1] >= h as f32 {
                    break;
                }
                let ray = base + (top - base) * k;
                lit = lit.min(1.0 - unit((occ.sample(q[0], q[1]) - ray) * SHADOW_SOFT));
                if lit <= 0.0 {
                    break;
                }
            }
            out.data[(cy * cw + cx) as usize] = lit;
        }
    }
}

/// The light a [`lit_map`] of `cell` pixels lets reach pixel `(x, y)`, blended between cells.
#[inline]
pub(crate) fn lit_at(map: &Field, cell: u32, x: u32, y: u32) -> f32 {
    if map.data.is_empty() {
        return 1.0;
    }
    let size = cell.max(1) as f32;
    unit(map.sample((x as f32 + 0.5) / size, (y as f32 + 0.5) / size))
}

/// Softens a [`lit_map`] by a cell each way (`spare` is scratch, reused): a shadow's edge is a
/// slope with no stairs in it.
pub(crate) fn soften(map: &mut Field, spare: &mut Vec<f32>) {
    let (w, h) = (map.width as usize, map.height as usize);
    if w < 2 || h < 2 || map.data.len() != w * h {
        return;
    }
    spare.clear();
    for row in map.data.chunks_exact(w) {
        for x in 0..w {
            let (l, r) = (row[x.saturating_sub(1)], row[(x + 1).min(w - 1)]);
            spare.push((l + 2.0 * row[x] + r) * 0.25);
        }
    }
    for y in 0..h {
        let (up, down) = (y.saturating_sub(1) * w, (y + 1).min(h - 1) * w);
        for x in 0..w {
            let sum = spare[up + x] + 2.0 * spare[y * w + x] + spare[down + x];
            map.data[y * w + x] = sum * 0.25;
        }
    }
}

/// When a wonder's moment comes by itself: the first soon after it starts, so nobody waits to
/// see what it does, then the kit's big moments.
#[derive(Debug, Clone)]
pub(crate) struct Due {
    first: f32,
    moments: BigMoments,
}

impl Due {
    /// The first after `first` seconds, the rest `least` to `most` seconds apart.
    pub(crate) fn new(seed: u32, first: f32, least: f32, most: f32) -> Self {
        Self {
            first,
            moments: BigMoments::new(u64::from(seed), least, most),
        }
    }

    /// Moves on by `dt` seconds; true on the one frame a moment comes.
    pub(crate) fn step(&mut self, dt: f32, drive: &Drive<'_>) -> bool {
        if self.first > 0.0 {
            self.first -= dt;
            return self.first <= 0.0;
        }
        self.moments.step(dt, drive.hit())
    }
}

/// A place in the frame, as the light helpers take it.
#[inline]
pub(crate) fn v2(p: [f32; 2]) -> Vec2 {
    Vec2::new(f64::from(p[0]), f64::from(p[1]))
}

/// The point `k` of the way from `a` to `b`.
#[inline]
pub(crate) fn between(a: [f32; 2], b: [f32; 2], k: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}

/// `a` to `b` by `k`, each channel.
#[inline]
pub(crate) fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// How a hot line is drawn: the radius of its white core and the width of the glow round it,
/// in pixels, and how bright it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hot {
    pub core: f32,
    pub halo: f32,
    pub light: f32,
}

/// A line of light from `a` to `b`: white-hot in its core, `rgb` round it.
pub(crate) fn hot_line(out: &mut Rgba, a: [f32; 2], b: [f32; 2], rgb: [f32; 3], hot: Hot) {
    let light = unit(hot.light);
    if light < 0.01 {
        return;
    }
    let (core, halo) = (f64::from(hot.core), f64::from(hot.halo.max(0.1)));
    light::segment(out, v2(a), v2(b), core + 2.2 * halo, true, |d, _| {
        let middle = light::disc(d, core);
        let round = 0.45 * light::glow(d, halo);
        light::tint(rgb, light * middle.max(round), 0.75 * middle)
    });
}

/// Hard ceiling on output RGB channel (0..=255) for faded wonder finishes so additive
/// crossings never hit pure white.
const MAX_OUT: u8 = 236;

/// Caps every visible pixel's RGB channels with uniform scaling so hue stays intact and no
/// pixel blows out to pure white. Transparent pixels remain strictly black.
pub(crate) fn cap_out_rgb(out: &mut Rgba) {
    for px in out.data.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let hi = px[0].max(px[1]).max(px[2]);
        if hi > MAX_OUT {
            let s = f32::from(MAX_OUT) / f32::from(hi);
            px[0] = (f32::from(px[0]) * s) as u8;
            px[1] = (f32::from(px[1]) * s) as u8;
            px[2] = (f32::from(px[2]) * s) as u8;
        }
    }
}

/// Finishes a frame as [`finish`] does, with a glow of `amount` round its light.
pub(crate) fn finish_glowing(
    out: &mut Rgba,
    fields: &RoomFields,
    drive: &Drive<'_>,
    bloom: &mut Bloom,
    amount: f32,
) {
    bloom.finish(out, amount);
    apply_clutter_mask(out, fields, drive.respect_clutter);
}

/// Finishes a wonder's frame with a hue-preserving RGB ceiling and [`FadeEnvelope`] easing.
#[cfg(test)]
pub(crate) fn finish_faded(
    out: &mut Rgba,
    fields: &RoomFields,
    drive: &Drive<'_>,
    fade: &FadeEnvelope,
) {
    finish(out, fields, drive);
    cap_out_rgb(out);
    fade.apply(out);
}

/// Finishes a wonder's frame with bloom, clutter masking, a hue-preserving RGB ceiling, and
/// [`FadeEnvelope`] easing. Existing [`finish_glowing`] callers remain unchanged.
pub(crate) fn finish_glowing_faded(
    out: &mut Rgba,
    fields: &RoomFields,
    drive: &Drive<'_>,
    bloom: &mut Bloom,
    amount: f32,
    fade: &FadeEnvelope,
) {
    finish_glowing(out, fields, drive, bloom, amount);
    cap_out_rgb(out);
    fade.apply(out);
}

/// Small synthetic rooms for the wonders' tests, and the checks every wonder must pass.
#[cfg(test)]
pub(crate) mod fixture {
    use super::Wonder;
    use crate::image::{Gray, Rgba};
    use crate::room_features::FeatureKind;
    use crate::room_fields::{Field, RoomFields};
    use crate::room_fx::light_kit::Drive;
    use crate::room_fx::nature::fixture::{feature, fields};

    /// The frame the rooms are drawn at.
    pub(crate) const SIZE: (u32, u32) = (160, 90);

    /// A room: a box standing off the wall (its outline an edge, its inside relief), a shelf
    /// (a level ledge, its line an edge) and a corner where the shelf meets an upright edge.
    /// `variant` 0 and 1 put them in different places.
    pub(crate) fn room(variant: u32) -> RoomFields {
        let (w, h) = SIZE;
        let (bx, by, bw, bh, sy) = if variant == 0 {
            (100u32, 40u32, 30u32, 30u32, 30u32)
        } else {
            (20, 20, 40, 24, 66)
        };
        let mut edges = Gray::new(w, h);
        for x in bx..bx + bw {
            edges.set(x, by, 255);
            edges.set(x, by + bh - 1, 255);
        }
        for y in by..by + bh {
            edges.set(bx, y, 255);
            edges.set(bx + bw - 1, y, 255);
        }
        let (sx0, sx1) = if variant == 0 { (10, 80) } else { (80, 150) };
        for x in sx0..sx1 {
            edges.set(x, sy, 255);
        }
        // The upright edge the shelf meets.
        for y in sy.saturating_sub(25)..sy {
            edges.set(sx0, y, 255);
        }
        let off = Field::from_fn(w, h, |x, y| {
            let inside = (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y);
            if inside {
                0.7
            } else {
                0.0
            }
        });
        let unreached = Gray::from_fn(w, h, |x, y| {
            let beside = (bx + bw..bx + bw + 6).contains(&x) && (by + 4..by + bh).contains(&y);
            if beside {
                255
            } else {
                0
            }
        });
        let (fw, fh) = (f64::from(w), f64::from(h));
        let shelf = feature(
            FeatureKind::Ledge,
            f64::from(sx0) / fw,
            f64::from(sy) / fh - 0.01,
            f64::from(sx1) / fw,
            f64::from(sy) / fh + 0.01,
        );
        let cx = f64::from(sx0) / fw;
        let cy = f64::from(sy) / fh;
        let corner = feature(FeatureKind::Corner, cx, cy - 0.02, cx + 0.02, cy);
        fields(
            SIZE,
            Some(&edges),
            Some(&off),
            Some(&unreached),
            &[shelf, corner],
        )
    }

    /// The fields of a bare wall: nothing the scan found.
    pub(crate) fn bare() -> RoomFields {
        fields(SIZE, None, None, None, &[])
    }

    /// `frames` frames of a wonder made by `make` with `seed` on `room`, a tenth of a second
    /// each (`audio` the whole time): the last frame drawn, and the most pixels any frame lit.
    pub(crate) fn run<W: Wonder>(
        make: &impl Fn(&RoomFields, u32) -> W,
        room: &RoomFields,
        seed: u32,
        frames: u32,
        audio: f32,
    ) -> (Rgba, usize) {
        let mut fx = make(room, seed);
        let mut out = Rgba::default();
        let mut most = 0;
        for i in 0..frames {
            let drive = Drive {
                audio,
                t: f64::from(i) * 0.1,
                dt: 0.1,
                ..Drive::default()
            };
            fx.render(&mut out, room, &drive);
            most = most.max(lit(&out));
        }
        (out, most)
    }

    /// The number of lit pixels in `out`.
    pub(crate) fn lit(out: &Rgba) -> usize {
        out.data.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    /// What every wonder must do: draw something on a room with edges, at the frame's size,
    /// leave what it does not light true black, draw the same for the same seed and time,
    /// and draw differently on a different room (so it reads the room, not a pattern).
    pub(crate) fn reads_the_room<W: Wonder>(make: impl Fn(&RoomFields, u32) -> W, frames: u32) {
        let (a, b) = (room(0), room(1));
        let (first, most) = run(&make, &a, 7, frames, 0.0);
        assert_eq!((first.width, first.height), SIZE);
        assert!(most > 0, "it draws on a room with edges");
        assert!(
            first
                .data
                .chunks_exact(4)
                .all(|p| p[3] > 0 || p[..3] == [0, 0, 0]),
            "what it does not light is true black"
        );
        let (again, _) = run(&make, &a, 7, frames, 0.0);
        assert_eq!(
            first.data, again.data,
            "the same seed and time draw the same"
        );
        let (other, _) = run(&make, &b, 7, frames, 0.0);
        assert_ne!(first.data, other.data, "another room draws another picture");
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::fixture::room;
    use super::*;

    #[test]
    fn the_kit_hashes_eases_and_catches_the_moment() {
        assert_eq!(hash(1, 2, 3), hash(1, 2, 3));
        assert_ne!(hash(1, 2, 3), hash(2, 1, 3));
        for i in 0..200 {
            let v = hash01(i, i * 7, 9);
            assert!((0.0..1.0).contains(&v));
            let n = noise(i as f32 * 0.37, -(i as f32) * 0.21, 4);
            assert!((0.0..=1.0).contains(&n), "{n}");
        }
        assert_eq!(noise(f32::NAN, 0.0, 1), 0.5);
        // Noise is smooth: close points are close.
        assert!((noise(3.3, 4.4, 2) - noise(3.31, 4.4, 2)).abs() < 0.05);
        assert_eq!(ease(0.0, 1.0, -1.0), 0.0);
        assert_eq!(ease(0.0, 1.0, 2.0), 1.0);
        assert_eq!(ease(1.0, 1.0, 0.5), 0.0);
        let mut r = Rising::default();
        assert!(!r.hit(0.2, 0.5));
        assert!(r.hit(0.8, 0.5));
        assert!(!r.hit(0.9, 0.5), "held is not a new moment");
        assert!(!r.hit(0.1, 0.5));
        assert!(r.hit(0.6, 0.5));
    }

    #[test]
    fn each_controllers_trigger_is_heard_on_its_own() {
        let lamp = |number: u8, trigger: f32| Lamp {
            number,
            trigger,
            ..Lamp::default()
        };
        let mut pulls = Pulls::default();
        let mut hear = |lamps: &[Lamp]| -> Vec<u8> {
            let lamps: Lamps = lamps.iter().copied().collect();
            pulls.fresh(&lamps).iter().map(|l| l.number).collect()
        };
        assert_eq!(hear(&[lamp(0, 1.0), lamp(3, 0.0)]), [0]);
        // The first one's is still dying away: only the second is new.
        assert_eq!(hear(&[lamp(0, 0.95), lamp(3, 1.0)]), [3]);
        assert!(hear(&[lamp(0, 0.5), lamp(3, 0.95)]).is_empty());
        assert_eq!(hear(&[lamp(0, 1.0), lamp(3, 0.2)]), [0]);
        // A dark light bar has no colour; a dim one has its colour at full brightness.
        assert!(bar_colour(&lamp(0, 0.0)).is_none());
        let dim = Lamp {
            rgb: [0.5, 0.25, 0.0],
            ..Lamp::default()
        };
        assert_eq!(bar_colour(&dim), Some([1.0, 0.5, 0.0]));
    }

    #[test]
    fn beats_are_heard_at_the_default_reactivity_and_over_a_loud_passage() {
        let hear = |levels: &[f32]| {
            let mut ear = Moments::default();
            levels
                .iter()
                .map(|audio| {
                    let m = ear.read(&Drive {
                        audio: *audio,
                        ..Drive::default()
                    });
                    (m.beat, m.loud)
                })
                .collect::<Vec<_>>()
        };
        // A quiet song at half reactivity: a beat reads 0.3, dying away between.
        assert_eq!(
            hear(&[0.0, 0.3, 0.2, 0.05, 0.3]),
            [
                (false, false),
                (true, false),
                (false, false),
                (false, false),
                (true, false)
            ]
        );
        // Full reactivity in a loud passage never falls under 0.4, and is still heard.
        let loud = hear(&[1.0, 0.7, 0.4, 1.0, 0.9]);
        assert_eq!(loud.iter().filter(|m| m.1).count(), 2, "{loud:?}");
        assert!(!hear(&[0.3, 0.3, 0.3])[2].0, "held is not a new beat");
        assert!(!hear(&[0.0, 0.0])[1].0, "silence has no beat");
    }

    #[test]
    fn what_stands_off_the_wall_shades_the_side_away_from_the_light() {
        let fields = room(0);
        let occ = occluders(&fields);
        // The box (relief) and a band under the shelf stand out.
        assert!(occ.get(115, 55) > 0.5);
        assert!(occ.get(40, 31) >= LEDGE_HEIGHT);
        assert_eq!(occ.get(40, 10), 0.0);
        // A low light from the left: the wall just right of the box is in its shadow, the
        // wall left of it is lit.
        let mut map = Field::default();
        let sun = Sun::Toward {
            dir: [-1.0, 0.0],
            rise: 0.01,
        };
        lit_map(&occ, sun, 2, 40.0, &mut map);
        assert_eq!((map.width, map.height), (80, 45));
        assert!(lit_at(&map, 2, 136, 55) < 0.2, "in the box's shadow");
        assert!(lit_at(&map, 2, 90, 55) > 0.9, "on the lit side");
        // A lantern hanging just under the shelf lights the wall below it, not above it.
        let lantern = Sun::At {
            at: [40.0, 38.0],
            height: 0.2,
        };
        lit_map(&occ, lantern, 2, 400.0, &mut map);
        assert!(lit_at(&map, 2, 40, 50) > 0.9);
        assert!(lit_at(&map, 2, 40, 18) < 0.3, "the shelf is in the way");
        // From far below, no ray steps over the thin shelf: every row above it is dark.
        let far = Sun::At {
            at: [40.0, 85.0],
            height: 0.2,
        };
        lit_map(&occ, far, 2, 400.0, &mut map);
        for y in 4..26 {
            assert!(lit_at(&map, 2, 40, y) < 0.3, "row {y} is above the shelf");
        }
        assert_eq!(lit_at(&Field::default(), 2, 0, 0), 1.0);
    }

    #[test]
    fn faded_finishes_cap_white_preserve_hue_and_respect_blackout() {
        let fields = room(0);
        let drive = Drive::default();
        let full = FadeEnvelope::started();
        let mut out = Rgba::default();
        light::begin(&mut out, 8, 8);
        light::add(&mut out, 2, 2, [1.0, 0.5, 0.0, 1.0]);
        light::add(&mut out, 3, 3, [1.0, 1.0, 1.0, 1.0]);
        finish_faded(&mut out, &fields, &drive, &full);
        assert_eq!(out.get(2, 2)[0], MAX_OUT);
        assert!(out.get(2, 2)[1] > 100 && out.get(2, 2)[1] < 130);
        assert_eq!(out.get(2, 2)[2], 0);
        assert_eq!(out.get(3, 3), [MAX_OUT, MAX_OUT, MAX_OUT, 255]);
        assert_eq!(out.get(0, 0), [0; 4]);

        let mut bloom = Bloom::default();
        let mut mid = FadeEnvelope::new();
        mid.step(1.0, true);
        let mut glow_out = Rgba::default();
        light::begin(&mut glow_out, 8, 8);
        light::add(&mut glow_out, 4, 4, [1.0, 1.0, 1.0, 1.0]);
        finish_glowing_faded(&mut glow_out, &fields, &drive, &mut bloom, 0.8, &mid);
        let px = glow_out.get(4, 4);
        assert!(px[0] <= MAX_OUT && px[1] <= MAX_OUT && px[2] <= MAX_OUT);
        assert!(px[3] > 0 && px[3] < 255);

        let mut blackout = FadeEnvelope::started();
        blackout.cut_black();
        finish_faded(&mut glow_out, &fields, &drive, &blackout);
        assert!(glow_out.data.iter().all(|&b| b == 0));
    }
}
