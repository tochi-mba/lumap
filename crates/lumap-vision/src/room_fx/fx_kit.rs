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

/// Lights the room's real edges (the scan's edges and depth steps) within `radius` pixels of
/// `point`, in `colour` (straight RGBA, its alpha how strong), falling to about a third every
/// `decay` pixels and white-hot close by. Use it where something touches the room: a landing,
/// a strike, a wave, a lamp held near a shelf. Put it on an [`Afterglow`] to have the edge
/// cool down after, on the frame to light it now. Nothing is drawn where there is no edge.
pub fn light_edges_near(
    onto: &mut impl Canvas,
    fields: &RoomFields,
    point: [f32; 2],
    colour: [f32; 4],
    radius: f32,
    decay: f32,
) {
    let (w, h) = (fields.width, fields.height);
    let n = w as usize * h as usize;
    let (rgb, alpha) = light::split(colour);
    let sane = point.iter().chain([&radius, &decay]).all(|v| v.is_finite());
    if !sane || radius <= 0.0 || alpha <= 0.0 || fields.edge_dt.data.len() != n || n == 0 {
        return;
    }
    let steps = (fields.steps_proj.data.len() == n).then_some(&fields.steps_proj);
    let span = |c: f32, size: u32| {
        let from = (c - radius).floor().max(0.0) as u32;
        let to = (c + radius).ceil().clamp(0.0, size as f32) as u32;
        from..to
    };
    for y in span(point[1], h) {
        for x in span(point[0], w) {
            let step = steps.map_or(0.0, |s| s.get(x, y));
            // Full on the edge, soft on the pixels beside it.
            let edge = share(1.6 - fields.edge_dt.get(x, y)).max(share(step));
            if edge <= 0.0 {
                continue;
            }
            let d = (x as f32 + 0.5 - point[0]).hypot(y as f32 + 0.5 - point[1]);
            if d >= radius {
                continue;
            }
            // The last factor takes it to nothing at the radius, with no rim.
            let near = (-d / decay.max(0.5)).exp() * (1.0 - (d / radius).powi(2));
            let lit = light::tint(rgb, alpha * edge * near, 0.6 * near * near);
            onto.shine(i64::from(x), i64::from(y), lit);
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
    /// Whether anything still glows.
    warm: bool,
}

/// The least light an [`Afterglow`] keeps: well under what 8 bits can show.
const COLD: f32 = 0.001;

impl Afterglow {
    /// A dark one for a frame of `width` by `height`.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            light: vec![[0.0; 4]; width as usize * height as usize],
            warm: false,
        }
    }

    /// Moves it on by `dt` seconds; a light falls to about a third in `seconds`. Call it once
    /// a frame, before this frame's light is put on it.
    pub fn fade(&mut self, dt: f32, seconds: f32) {
        if !self.warm || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let keep = if seconds > 0.0 {
            (-dt / seconds).exp()
        } else {
            0.0
        };
        self.warm = false;
        for px in self.light.iter_mut().filter(|px| px[3] > 0.0) {
            if px[3] * keep < COLD {
                *px = [0.0; 4];
            } else {
                *px = px.map(|v| v * keep);
                self.warm = true;
            }
        }
    }

    /// Lays what still glows into the premultiplied frame `out` (the brighter wins), before
    /// it is finished. Does nothing to a frame of another size.
    pub fn draw(&self, out: &mut Rgba) {
        if !self.warm || (out.width, out.height) != (self.width, self.height) {
            return;
        }
        for (i, px) in self.light.iter().enumerate().filter(|(_, px)| px[3] > 0.0) {
            let (x, y) = (i % self.width as usize, i / self.width as usize);
            light::blend(out, x as i64, y as i64, *px);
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
        self.light.capacity()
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
        let px = &mut self.light[y as usize * self.width as usize + x as usize];
        for (kept, v) in px.iter_mut().zip(light) {
            *kept = kept.max(share(v));
        }
        self.warm = true;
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
///
/// With none left an effect falls back on what it does in a room with no ledges: Cascade and
/// pool only rains, Room wave tank drops anywhere, Fireflies perch along corners and edges.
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
