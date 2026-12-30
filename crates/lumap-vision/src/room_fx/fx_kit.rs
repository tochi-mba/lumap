//! What any room effect may use to look its best: light on the room's real edges round a
//! point, an afterglow that lasts the same at any frame rate, easing, the clock of an effect's
//! big moments, a scan's fields without the ledges the scan doubts, and people's shadows
//! steadied over time ([`SteadyMask`]: read that, never the camera's mask as it comes).
//!
//! Bloom, and light that adds up where it crosses, are in `paint::light` (`Bloom`, `add`,
//! `radial_add`). Nothing here allocates once it runs.
//!
//! A frame of an effect that uses all of it goes: `afterglow.fade`, `moments.step`, draw with
//! `light::add`, `light_edges_near(&mut afterglow, ..)`, `afterglow.draw`, `bloom.finish`, and
//! last `nature::apply_clutter_mask` (the glow and the edges do not know the clutter).

use super::nature::share;
use crate::image::Rgba;
use crate::paint::light;
pub use crate::paint::light::Bloom;
use crate::physics::rng::Rng;
use crate::room_features::{FeatureKind, RoomFeature};
use crate::room_fields::{RoomAnchors, RoomFields};
use std::sync::Arc;

pub use super::steady_mask::SteadyMask;

/// Something light can be put on: the frame itself, or an [`Afterglow`].
pub trait Canvas {
    /// Puts premultiplied `light` on the pixel at `(x, y)`; outside the frame is ignored.
    fn shine(&mut self, x: i64, y: i64, light: [f32; 4]);
}

impl Canvas for Rgba {
    /// Adds up with what is there, toward white (the frame is premultiplied until it is
    /// finished).
    fn shine(&mut self, x: i64, y: i64, light: [f32; 4]) {
        light::add(self, x, y, light);
    }
}

/// The pixels of a scan's real edges (its edges and depth steps), row by row, so lighting the
/// ones near a point looks at them alone. Make one when the effect is made.
#[derive(Debug, Clone, Default)]
pub struct RoomEdges {
    /// Where each row's pixels start in `pixels`, one more than there are rows.
    starts: Vec<usize>,
    /// How far across each is, and how much of it is edge: 1 on it, less on those beside it.
    pixels: Vec<(u32, f32)>,
}

impl RoomEdges {
    /// The edges in `fields`.
    #[must_use]
    pub fn new(fields: &RoomFields) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let mut out = Self::default();
        if n == 0 || fields.edge_dt.data.len() != n {
            return out;
        }
        let steps = (fields.steps_proj.data.len() == n).then_some(&fields.steps_proj);
        let unreached = (fields.unreached_mask.data.len() == n).then_some(&fields.unreached_mask);
        let unreached_edges =
            (fields.unreached_edges.data.len() == n).then_some(&fields.unreached_edges);
        let reach = (fields.reach.fade.data.len() == n).then_some(&fields.reach.fade);
        out.starts.push(0);
        for y in 0..h {
            for x in 0..w {
                let inside_unreached = unreached.is_some_and(|m| m.get(x, y) >= 0.5)
                    && unreached_edges.is_none_or(|e| e.get(x, y) < 0.5);
                let outside_reach = reach.is_some_and(|r| r.get(x, y) <= 0.25);
                if inside_unreached || outside_reach {
                    continue;
                }
                let step = steps.map_or(0.0, |s| s.get(x, y));
                let edge = share(1.6 - fields.edge_dt.get(x, y)).max(share(step));
                if edge > 0.0 {
                    out.pixels.push((x, edge));
                }
            }
            out.starts.push(out.pixels.len());
        }
        out
    }

    /// The edge pixels from `from` up to `to` across in row `y`.
    fn row(&self, y: usize, from: f32, to: f32) -> &[(u32, f32)] {
        let row = &self.pixels[self.starts[y]..self.starts[y + 1]];
        let first = row.partition_point(|(x, _)| (*x as f32) < from);
        let last = row.partition_point(|(x, _)| *x as f32 <= to);
        &row[first..last.max(first)]
    }
}

/// Hard ceiling on output RGB channel (0..=255) so additive crossings never hit pure white.
pub(crate) const MAX_OUT_RGB: u8 = 236;

/// Caps every visible pixel's RGB channels with uniform scaling so hue stays intact and no
/// pixel blows out to pure white. Transparent pixels remain strictly black.
pub(crate) fn cap_out_rgb(out: &mut Rgba) {
    for px in out.data.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let hi = px[0].max(px[1]).max(px[2]);
        if hi > MAX_OUT_RGB {
            let s = f32::from(MAX_OUT_RGB) / f32::from(hi);
            px[0] = (f32::from(px[0]) * s) as u8;
            px[1] = (f32::from(px[1]) * s) as u8;
            px[2] = (f32::from(px[2]) * s) as u8;
        }
    }
}

/// Masks rendered light out of solid unreached occluder pixels (`1.0 - unreached_mask`).
pub(crate) fn mask_unreached(out: &mut Rgba, fields: &RoomFields) {
    let n = out.width as usize * out.height as usize;
    if n == 0 || (out.width, out.height) != (fields.width, fields.height) {
        return;
    }
    if fields.unreached_mask.data.len() != n || out.data.len() != n * 4 {
        return;
    }
    for (px, &u) in out
        .data
        .chunks_exact_mut(4)
        .zip(&fields.unreached_mask.data)
    {
        if px[3] == 0 || !u.is_finite() || u <= 0.0 {
            continue;
        }
        let a = (f32::from(px[3]) * (1.0 - u).clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            px.fill(0);
        } else {
            px[3] = a;
        }
    }
}

/// Clips rendered light against solid unreached occluder interiors (TV screens, curtains,
/// cabinets) via [`RoomFields::projectable_at`], so glows and bloom never bleed inside them.
/// Performs zero heap allocations.
pub fn clip_unreached(out: &mut Rgba, fields: &RoomFields, respect_clutter: bool) {
    let (w, h) = (out.width, out.height);
    let n = w as usize * h as usize;
    if n == 0
        || fields.width != w
        || fields.height != h
        || out.data.len() != n * 4
        || fields.unreached_mask.data.len() != n
    {
        return;
    }
    for y in 0..h {
        let fy = y as f32 + 0.5;
        for x in 0..w {
            let i = y as usize * w as usize + x as usize;
            let px = &mut out.data[i * 4..i * 4 + 4];
            if px[3] == 0 || fields.unreached_mask.data[i] < 0.5 {
                continue;
            }
            let keep = fields.projectable_at(x as f32 + 0.5, fy, respect_clutter);
            if keep <= 1e-4 {
                px.fill(0);
            } else if keep < 1.0 {
                for c in px.iter_mut() {
                    *c = (f32::from(*c) * keep).round() as u8;
                }
            }
        }
    }
}

/// Something the room's real edges can be read from: a [`RoomEdges`] made once, or the scan's
/// [`RoomFields`] themselves (read afresh each time, so slower).
pub trait EdgesOf {
    /// The edges, borrowed when they are already made.
    fn edges_of(&self) -> std::borrow::Cow<'_, RoomEdges>;
}

impl EdgesOf for RoomEdges {
    fn edges_of(&self) -> std::borrow::Cow<'_, RoomEdges> {
        std::borrow::Cow::Borrowed(self)
    }
}

impl EdgesOf for RoomFields {
    fn edges_of(&self) -> std::borrow::Cow<'_, RoomEdges> {
        std::borrow::Cow::Owned(RoomEdges::new(self))
    }
}

/// Lights the room's real edges (the scan's edges and depth steps) within `radius` pixels of
/// `point`, in `colour` (straight RGBA, its alpha how strong), falling to about a third every
/// `decay` pixels and white-hot close by. Use it where something touches the room: a landing,
/// a strike, a wave, a lamp held near a shelf. Put it on an [`Afterglow`] to have the edge
/// cool down after, on the frame to light it now. Nothing is drawn where there is no edge.
pub fn light_edges_near(
    onto: &mut impl Canvas,
    edges: &impl EdgesOf,
    point: [f32; 2],
    colour: [f32; 4],
    radius: f32,
    decay: f32,
) {
    let edges = &*edges.edges_of();
    let (rgb, alpha) = light::split(colour);
    let sane = point.iter().chain([&radius, &decay]).all(|v| v.is_finite());
    if !sane || radius <= 0.0 || alpha <= 0.0 {
        return;
    }
    let rows = edges.starts.len().saturating_sub(1);
    let from = (point[1] - radius).floor().max(0.0) as usize;
    let to = ((point[1] + radius).ceil().max(0.0) as usize).min(rows);
    let reach = 1.0 / decay.max(0.5);
    for y in from..to {
        let dy = y as f32 + 0.5 - point[1];
        for (x, edge) in edges.row(y, point[0] - radius - 1.0, point[0] + radius) {
            let dx = *x as f32 + 0.5 - point[0];
            let d2 = dx * dx + dy * dy;
            if d2 >= radius * radius {
                continue;
            }
            // The last factor takes it to nothing at the radius, with no rim.
            let near = (-d2.sqrt() * reach).exp() * (1.0 - d2 / (radius * radius));
            let lit = light::tint(rgb, alpha * edge * near, 0.6 * near * near);
            onto.shine(i64::from(*x), y as i64, lit);
        }
    }
}

/// Lights every real edge of the room that a wave from `centre` is passing: those between
/// `reach` and `reach - width` pixels from it, brightest at the front, in `colour` (straight
/// RGBA, its alpha how strong). For a big moment that takes in the whole room: put it on an
/// [`Afterglow`], and every shelf and frame flares in turn and cools down behind it.
pub fn light_edges_passed(
    onto: &mut impl Canvas,
    edges: &impl EdgesOf,
    centre: [f32; 2],
    colour: [f32; 4],
    reach: f32,
    width: f32,
) {
    let edges = &*edges.edges_of();
    let (rgb, alpha) = light::split(colour);
    let sane = centre.iter().chain([&reach, &width]).all(|v| v.is_finite());
    if !sane || reach <= 0.0 || width <= 0.0 || alpha <= 0.0 {
        return;
    }
    let back = (reach - width).max(0.0);
    for y in 0..edges.starts.len().saturating_sub(1) {
        let dy = y as f32 + 0.5 - centre[1];
        if dy.abs() >= reach {
            continue;
        }
        for (x, edge) in edges.row(y, centre[0] - reach - 1.0, centre[0] + reach) {
            let dx = *x as f32 + 0.5 - centre[0];
            let d2 = dx * dx + dy * dy;
            if d2 >= reach * reach || d2 < back * back {
                continue;
            }
            let near = share(1.0 - (reach - d2.sqrt()) / width);
            let lit = light::tint(rgb, alpha * edge * near, 0.7 * near * near);
            onto.shine(i64::from(*x), y as i64, lit);
        }
    }
}

/// Light that lingers: what is put on it dies away over seconds, the same at any frame rate.
/// Keep one in the effect. Where light is put twice the brighter stays, so something that
/// shines every frame is no brighter at 60 frames a second than at 30.
#[derive(Debug, Clone, Default)]
pub struct Afterglow {
    width: u32,
    height: u32,
    light: Vec<[f32; 4]>,
    /// The pixels that still glow, each once: all that a frame has to look at.
    warm: Vec<u32>,
}

/// The least light an [`Afterglow`] keeps: well under what 8 bits can show.
const COLD: f32 = 0.001;

impl Afterglow {
    /// A dark one for a frame of `width` by `height`.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let n = width as usize * height as usize;
        Self {
            width,
            height,
            light: vec![[0.0; 4]; n],
            warm: Vec::with_capacity(n),
        }
    }

    /// Moves it on by `dt` seconds; a light falls to about a third in `seconds`. Call it once
    /// a frame, before this frame's light is put on it.
    pub fn fade(&mut self, dt: f32, seconds: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let keep = if seconds > 0.0 {
            (-dt / seconds).exp()
        } else {
            0.0
        };
        let light = &mut self.light;
        self.warm.retain(|i| {
            let px = &mut light[*i as usize];
            let glows = px[3] * keep >= COLD;
            *px = if glows {
                px.map(|v| v * keep)
            } else {
                [0.0; 4]
            };
            glows
        });
    }

    /// Lays what still glows into the premultiplied frame `out` (the brighter wins), before
    /// it is finished. Does nothing to a frame of another size.
    pub fn draw(&self, out: &mut Rgba) {
        let same = (out.width, out.height) == (self.width, self.height);
        if !same || out.data.len() != self.light.len() * 4 {
            return;
        }
        for i in &self.warm {
            let i = *i as usize;
            light::brighter(&mut out.data[i * 4..i * 4 + 4], self.light[i]);
        }
    }

    /// The light at `(x, y)`, premultiplied; dark outside.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> [f32; 4] {
        if x >= self.width || y >= self.height {
            return [0.0; 4];
        }
        self.light[y as usize * self.width as usize + x as usize]
    }

    /// How many pixels it has room for: unchanged once made.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.light.capacity() + self.warm.capacity()
    }
}

impl Canvas for Afterglow {
    /// Keeps the brighter of `light` and what still glows there.
    fn shine(&mut self, x: i64, y: i64, light: [f32; 4]) {
        let inside =
            (0..i64::from(self.width)).contains(&x) && (0..i64::from(self.height)).contains(&y);
        if !inside || light[3].is_nan() || light[3] < COLD {
            return;
        }
        let i = y as usize * self.width as usize + x as usize;
        let px = &mut self.light[i];
        if px[3] <= 0.0 {
            self.warm.push(i as u32);
        }
        for (kept, v) in px.iter_mut().zip(light) {
            *kept = kept.max(share(v));
        }
    }
}

/// Starts slow and ends fast, `t` from 0 to 1: something let go of, a fall.
#[must_use]
pub fn ease_in(t: f32) -> f32 {
    share(t).powi(3)
}

/// Starts fast and settles, `t` from 0 to 1: something thrown, a ring running out.
#[must_use]
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - share(t)).powi(3)
}

/// Starts and ends gently, `t` from 0 to 1: something that travels from one place to another.
#[must_use]
pub fn ease_in_out(t: f32) -> f32 {
    let t = share(t);
    if t < 0.5 {
        4.0 * t.powi(3)
    } else {
        1.0 - 4.0 * (1.0 - t).powi(3)
    }
}

/// Runs a tenth past the end and comes back, `t` from 0 to 1: something that pops open.
#[must_use]
pub fn overshoot(t: f32) -> f32 {
    let back = 1.0 - share(t);
    1.0 - back * back * (2.701_58 * back - 1.701_58)
}

/// A flash's brightness `since` seconds after it began: up over `rise` seconds, then dying
/// away, a third left every `fall` seconds. 0 before it began.
#[must_use]
pub fn swell(since: f32, rise: f32, fall: f32) -> f32 {
    if !since.is_finite() || since < 0.0 {
        0.0
    } else if since < rise {
        ease_out(since / rise)
    } else {
        (-(since - rise.max(0.0)) / fall.max(1e-3)).exp()
    }
}

/// How long a room effect takes to come in on the wall, in seconds.
pub const FADE_IN_SECS: f32 = 2.0;
/// How long a room effect takes to leave the wall, in seconds.
pub const FADE_OUT_SECS: f32 = 2.0;

/// Shared 2 s way-in / way-out envelope for room effects.
///
/// The way in eases with [`ease_in_out`] and the way out eases with [`ease_out`] so no effect
/// starts or ends with a cut. Switching direction mid-fade continues from the current level
/// without jumping. Call [`Self::cut_black`] on blackout so the wall goes dark immediately
/// instead of waiting [`FADE_OUT_SECS`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeEnvelope {
    active: bool,
    from: f32,
    elapsed: f32,
    duration: f32,
    level: f32,
    fade_in_secs: f32,
    fade_out_secs: f32,
}

impl Default for FadeEnvelope {
    fn default() -> Self {
        Self::new()
    }
}

impl FadeEnvelope {
    /// A dark envelope with the standard [`FADE_IN_SECS`] way in and [`FADE_OUT_SECS`] way out.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active: false,
            from: 0.0,
            elapsed: 0.0,
            duration: 0.0,
            level: 0.0,
            fade_in_secs: FADE_IN_SECS,
            fade_out_secs: FADE_OUT_SECS,
        }
    }

    /// An envelope that starts fully on at `1.0`.
    #[must_use]
    pub const fn started() -> Self {
        Self {
            active: true,
            from: 1.0,
            elapsed: 0.0,
            duration: 0.0,
            level: 1.0,
            fade_in_secs: FADE_IN_SECS,
            fade_out_secs: FADE_OUT_SECS,
        }
    }

    /// A dark envelope with custom non-negative fade durations in seconds. Non-finite or
    /// negative durations clamp to `0.0`.
    #[must_use]
    pub fn with_durations(fade_in_secs: f32, fade_out_secs: f32) -> Self {
        let sane = |s: f32| if s.is_finite() { s.max(0.0) } else { 0.0 };
        Self {
            fade_in_secs: sane(fade_in_secs),
            fade_out_secs: sane(fade_out_secs),
            ..Self::new()
        }
    }

    /// Switches the target state without jumping: a reversal mid-fade scales its remaining
    /// duration to match how far the level still has to travel.
    pub fn set_active(&mut self, active: bool) {
        if active == self.active {
            return;
        }
        self.active = active;
        self.from = self.level;
        self.elapsed = 0.0;
        self.duration = if active {
            self.fade_in_secs * (1.0 - self.level)
        } else {
            self.fade_out_secs * self.level
        };
        if self.duration <= 0.0 {
            self.level = if active { 1.0 } else { 0.0 };
        }
    }

    /// Advances the envelope by `dt` seconds toward `active` and returns the new level in
    /// `0.0..=1.0`. Non-finite or negative `dt` holds the current level steady.
    pub fn step(&mut self, dt: f32, active: bool) -> f32 {
        self.set_active(active);
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if self.duration <= 0.0 {
            self.level = if self.active { 1.0 } else { 0.0 };
            return self.level;
        }
        self.elapsed = (self.elapsed + dt).min(self.duration);
        if self.elapsed >= self.duration {
            self.level = if self.active { 1.0 } else { 0.0 };
        } else {
            let t = share(self.elapsed / self.duration);
            self.level = if self.active {
                self.from + (1.0 - self.from) * ease_in_out(t)
            } else {
                self.from * (1.0 - ease_out(t))
            };
        }
        self.level
    }

    /// Instant bypass for Blackout: drops the level to `0.0` on this frame without waiting
    /// [`FADE_OUT_SECS`].
    pub fn cut_black(&mut self) {
        self.active = false;
        self.from = 0.0;
        self.elapsed = 0.0;
        self.duration = 0.0;
        self.level = 0.0;
    }

    /// Current eased brightness multiplier in `0.0..=1.0`.
    #[must_use]
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// Whether the envelope is currently targeted on.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Whether the effect is turned off and completely dark.
    #[must_use]
    pub fn is_dark(&self) -> bool {
        !self.active && self.level <= 0.0
    }

    /// Applies the current envelope level to a finished straight-alpha frame. Leaves pixels
    /// untouched at `1.0`, clears the frame to true black at `0.0`, and keeps clear pixels
    /// black while fading.
    pub fn apply(&self, out: &mut Rgba) {
        let level = share(self.level);
        if level >= 1.0 {
            return;
        }
        if level <= 0.0 {
            out.data.fill(0);
            return;
        }
        for px in out.data.chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            let a = (f32::from(px[3]) * level).round() as u8;
            if a == 0 {
                px.fill(0);
            } else {
                px[3] = a;
            }
        }
    }
}

/// How long after the last beat the music is taken to have stopped, in seconds.
const MUSIC_KEEPS: f32 = 2.0;
/// How long a due moment waits for its bar before it comes anyway, in seconds: a bar at 48
/// beats a minute.
const BAR_WAIT: f32 = 5.0;
/// The beats in a bar, counted from the first one heard.
const BAR: u32 = 4;
/// What `drive.hit()` is on the one frame somebody asked for the big moment: a beat is never
/// more than 1, so this can only be a person's call. An effect that sizes something by the hit
/// may use it as it is.
pub const CALLED: f32 = 1.001;
/// How long after a moment the next one that is called may come, in the effect's own seconds:
/// one called sooner waits until then, so a hammered button never makes a flicker.
pub const CALL_REST: f32 = 3.0;

/// When an effect's big moment comes: the one thing now and then that makes people look up.
///
/// In silence, every so many seconds (a seeded number between the two it is made with; the
/// same twice for a steady interval). With music, on the first bar after that. Never two
/// closer together than the least interval, and the same seed gives the same moments.
///
/// Somebody can also call for one ([`CALLED`]): it comes on that frame, or as soon as the last
/// one is over ([`CALL_REST`]), and the next one by itself is counted from it.
#[derive(Debug, Clone)]
pub struct BigMoments {
    least: f32,
    most: f32,
    left: f32,
    waited: f32,
    since: f32,
    beats: u32,
    since_beat: f32,
    on_beat: bool,
    called: bool,
    rng: Rng,
}

impl BigMoments {
    /// Moments `least` to `most` seconds apart, the first after `least` to `most` too.
    #[must_use]
    pub fn new(seed: u64, least: f32, most: f32) -> Self {
        let least = if least.is_finite() {
            least.max(1.0)
        } else {
            1.0
        };
        let most = if most.is_finite() {
            most.max(least)
        } else {
            least
        };
        let mut out = Self {
            least,
            most,
            left: 0.0,
            waited: 0.0,
            since: f32::INFINITY,
            beats: 0,
            since_beat: f32::INFINITY,
            on_beat: false,
            called: false,
            rng: Rng::new(seed),
        };
        out.left = out.next();
        out
    }

    /// The seconds until the next one.
    fn next(&mut self) -> f32 {
        self.least + (self.most - self.least) * self.rng.unit() as f32
    }

    /// Moves the clock on by `dt` seconds; `hit` is the frame's beat, or a person's call
    /// (`drive.hit()`). True on the one frame the moment comes.
    pub fn step(&mut self, dt: f32, hit: f32) -> bool {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.since += dt;
        self.since_beat += dt;
        self.left -= dt;
        // A call is no beat of the music: the bars are counted as if it had not come.
        let call = hit > 1.0;
        self.called |= call;
        let over = if call { self.on_beat } else { hit > 0.6 };
        let beat = over && !self.on_beat;
        self.on_beat = over;
        let mut bar = false;
        if beat {
            if self.since_beat > MUSIC_KEEPS {
                self.beats = 0;
            }
            bar = self.beats.is_multiple_of(BAR);
            self.beats = self.beats.wrapping_add(1);
            self.since_beat = 0.0;
        }
        let answers = self.called && self.since >= CALL_REST;
        if self.left > 0.0 && !answers {
            return false;
        }
        self.waited += dt;
        let music = self.since_beat <= MUSIC_KEEPS;
        if music && !bar && !answers && self.waited < BAR_WAIT {
            return false;
        }
        self.left = self.next();
        self.called = false;
        self.waited = 0.0;
        self.since = 0.0;
        true
    }

    /// Seconds since the last moment (infinite before the first): what [`swell`] and the
    /// easing curves are fed.
    #[must_use]
    pub fn since(&self) -> f32 {
        self.since
    }
}

/// `fields` for effects that put weight on ledges: without the ledges, upright edges and lips
/// the scan is not sure of ([`RoomFeature::sure`]), which may be a shadow or paint. `features`
/// are the scan's own. The same fields, not a copy, when it doubts none.
#[must_use]
pub fn sure_only(fields: &Arc<RoomFields>, features: &[RoomFeature]) -> Arc<RoomFields> {
    let doubted = |f: &RoomFeature| {
        let rail = matches!(
            f.kind,
            FeatureKind::Ledge | FeatureKind::Upright | FeatureKind::Lip
        );
        rail && !f.sure
    };
    if !features.iter().any(doubted) {
        return Arc::clone(fields);
    }
    let sure: Vec<RoomFeature> = features.iter().filter(|f| !doubted(f)).cloned().collect();
    let mut anchors = RoomAnchors::from_features(&sure, (fields.width, fields.height));
    anchors.peaks.clone_from(&fields.anchors.peaks);
    Arc::new(RoomFields {
        anchors,
        ..RoomFields::clone(fields)
    })
}

#[cfg(test)]
#[path = "fx_kit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "kit_safety_tests.rs"]
mod kit_safety_tests;

#[cfg(test)]
#[path = "kit_safety_more_tests.rs"]
mod kit_safety_more_tests;
