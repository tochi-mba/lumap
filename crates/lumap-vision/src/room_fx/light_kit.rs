//! What the light and relief room effects ([`super::Topography`], [`super::RoomArcs`],
//! [`super::Kintsugi`], [`super::ShadowPortals`]) share: what drives a frame of one, a small
//! seeded random source, and the colours of heat and of the abyss.
//!
//! Each of those effects reads a scan's [`RoomFields`] (worked out once per scan) and a
//! [`Drive`] each frame, keeps every buffer it needs from one frame to the next, and draws
//! light on true black: a pixel it does not light is transparent black.

#![allow(dead_code)]
use super::fx_kit::CALLED;
use super::Lamps;
use crate::image::Gray;
use crate::room_fields::RoomFields;

/// What drives one frame of a light or relief effect: the show's tuning, what is happening in
/// the room, and the effect's own clock.
#[derive(Debug, Clone, Copy)]
pub struct Drive<'a> {
    /// The tint, straight RGBA from 0 to 1.
    pub color: [f32; 4],
    /// How strong the effect is, 0 to 1 (`intensity`).
    pub intensity: f32,
    /// How hard the room's sound drives it this frame, 0 to 1, already scaled by how much the
    /// show lets sound move it.
    pub audio: f32,
    /// The beat itself: 1 the moment it lands, dying away after, whatever the show's
    /// `audio_react` (0 only when that is 0, or nothing plays). It says *when* something
    /// happens; `audio` says how big it is. [`CALLED`] on the frame somebody asked for the big
    /// moment. Read it through [`Drive::hit`].
    pub raw_beat: f32,
    /// Keep the light off the clutter the scan marked to keep dark.
    pub respect_clutter: bool,
    /// The lamps standing in the picture.
    pub lamps: Lamps,
    /// A trigger was pulled on any of them: 1 the moment it is, dying away after.
    pub trigger: f32,
    /// People's shadows from the live camera, at the frame's size, while the show lets the
    /// camera add to the effect; `None` otherwise.
    pub people: Option<&'a Gray>,
    /// The effect's own clock, in seconds.
    pub t: f64,
    /// Seconds since the last frame, on the effect's own clock.
    pub dt: f64,
    /// Seconds since the last frame on the clock on the wall, whatever the show's speed for the
    /// effect: what follows real people goes by this. `None` where the two are the same.
    pub real_dt: Option<f64>,
}

impl Default for Drive<'_> {
    fn default() -> Self {
        Self {
            color: [1.0; 4],
            intensity: 0.75,
            audio: 0.0,
            raw_beat: 0.0,
            respect_clutter: true,
            lamps: Lamps::default(),
            trigger: 0.0,
            people: None,
            t: 0.0,
            dt: 0.0,
            real_dt: None,
        }
    }
}

impl Drive<'_> {
    /// How freshly a beat landed, 0 to 1: what a big moment waits for (`hit() > 0.7`). The
    /// raw beat, or the sound's own size where that is all a caller gives. On the one frame
    /// somebody asked for the big moment it is [`CALLED`], a little over 1.
    #[must_use]
    pub fn hit(&self) -> f32 {
        if self.raw_beat > 1.0 {
            return CALLED;
        }
        unit(self.raw_beat).max(unit(self.audio))
    }

    /// How much of the effect's light shows, from its intensity and its tint's alpha: never
    /// quite nothing while the tint is opaque, so an effect at 0 is barely there, not gone.
    pub(crate) fn strength(&self) -> f32 {
        unit(self.color[3]) * (0.3 + 0.7 * unit(self.intensity))
    }

    /// The seconds a limit for the eye is counted in: real ones where the effect runs fast,
    /// its own where it runs slow. The shorter of the two, and 0 when either is not a number,
    /// so a clock that is wrong holds a flash back and never brings one.
    pub(crate) fn real_step(&self) -> f32 {
        let real = self.real_dt.unwrap_or(self.dt);
        if real.is_finite() {
            self.step().min(real.clamp(0.0, 1.0) as f32)
        } else {
            0.0
        }
    }

    /// The tint's colour, each channel 0 to 1.
    pub(crate) fn rgb(&self) -> [f32; 3] {
        [
            unit(self.color[0]),
            unit(self.color[1]),
            unit(self.color[2]),
        ]
    }

    /// Seconds since the last frame, never negative and never more than a second.
    pub(crate) fn step(&self) -> f32 {
        seconds(self.dt)
    }

    /// Real seconds since the last frame, for what follows people whatever the effect's speed;
    /// clamped as [`Drive::step`] is.
    pub(crate) fn people_step(&self) -> f32 {
        seconds(self.real_dt.unwrap_or(self.dt))
    }

    /// The clock, 0 when it is not a number.
    pub(crate) fn clock(&self) -> f64 {
        if self.t.is_finite() {
            self.t
        } else {
            0.0
        }
    }

    /// The live shadows, when they are the frame's size.
    pub(crate) fn people_at(&self, w: u32, h: u32) -> Option<&Gray> {
        self.people
            .filter(|p| p.width == w && p.height == h && p.is_consistent())
    }
}

/// A frame's `dt` as 0 to 1 seconds, not-a-number as 0.
fn seconds(dt: f64) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// `v` clamped to 0..=1, not-a-number as 0.
#[inline]
pub(crate) fn unit(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// How much light pixel `(x, y)` may take: the scan's clutter keep there when the show keeps
/// clutter dark and the field is the frame's size, else 1.
#[inline]
pub(crate) fn allowed(fields: &RoomFields, x: u32, y: u32, respect: bool) -> f32 {
    let keep = &fields.clutter_keep;
    if respect
        && x < keep.width
        && y < keep.height
        && keep.data.len() == keep.width as usize * keep.height as usize
    {
        unit(keep.get(x, y))
    } else {
        1.0
    }
}

/// True when `fields` is `w` by `h` all through (what an effect relies on before it reads a
/// field pixel by pixel).
pub(crate) fn fits(fields: &RoomFields, w: u32, h: u32) -> bool {
    let n = w as usize * h as usize;
    fields.width == w
        && fields.height == h
        && fields.edge_dt.data.len() == n
        && fields.edge_grad.data.len() == n
        && fields.relief.data.len() == n
        && fields.steps_proj.data.len() == n
        && fields.unreached_mask.data.len() == n
        && fields.unreached_edges.data.len() == n
        && fields.unreached_dt.data.len() == n
        && fields.blur_px.data.len() == n
}

/// A small seeded random source (xorshift): the same seed gives the same show.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rng(u32);

impl Rng {
    /// A source seeded with `seed` (0 is moved off, xorshift never leaves it).
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    /// The next 32 random bits.
    pub(crate) fn bits(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// A number from 0 up to (not including) 1.
    pub(crate) fn unit(&mut self) -> f32 {
        (self.bits() >> 8) as f32 / (1u32 << 24) as f32
    }

    /// A number from -1 to 1.
    pub(crate) fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// A whole number from 0 up to (not including) `n`; 0 when `n` is 0.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            self.bits() as usize % n
        }
    }
}

/// The colour of something heated to `heat` (0 to 1): a dull red, orange, gold and at last
/// white, as metal glows.
pub(crate) fn blackbody(heat: f32) -> [f32; 3] {
    const STOPS: [(f32, [f32; 3]); 5] = [
        (0.0, [0.45, 0.04, 0.0]),
        (0.3, [1.0, 0.32, 0.02]),
        (0.6, [1.0, 0.68, 0.16]),
        (0.85, [1.0, 0.86, 0.5]),
        (1.0, [1.0, 0.97, 0.9]),
    ];
    let h = unit(heat);
    for pair in STOPS.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if h <= b {
            let k = (h - a) / (b - a);
            return std::array::from_fn(|i| ca[i] + (cb[i] - ca[i]) * k);
        }
    }
    STOPS[4].1
}

/// The colours of the abyss, deep violet (0) to cold teal (1).
pub(crate) fn abyss(k: f32) -> [f32; 3] {
    let k = unit(k);
    let (a, b) = ([0.42, 0.08, 0.95], [0.08, 0.88, 0.82]);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// `base` tinted by the show's `rgb`: white leaves it alone, a colour pulls it that way by
/// `share`.
pub(crate) fn tinted(base: [f32; 3], rgb: [f32; 3], share: f32) -> [f32; 3] {
    let s = unit(share);
    std::array::from_fn(|i| base[i] * (1.0 - s + s * rgb[i]))
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_clamps_seeds_and_glows() {
        let d = Drive::default();
        assert!((d.strength() - 0.825).abs() < 1e-6);
        let off = Drive {
            color: [1.0, 1.0, 1.0, 0.0],
            ..Drive::default()
        };
        assert_eq!(off.strength(), 0.0);
        let odd = Drive {
            dt: f64::NAN,
            t: f64::INFINITY,
            ..Drive::default()
        };
        assert_eq!(odd.step(), 0.0);
        assert_eq!(odd.clock(), 0.0);
        assert_eq!(odd.real_step(), 0.0);
        let real = |dt: f64, real_dt: Option<f64>| {
            let drive = Drive {
                dt,
                real_dt,
                ..Drive::default()
            };
            drive.real_step()
        };
        assert_eq!(real(2.0, Some(0.5)), 0.5, "sped up: the clock on the wall");
        assert_eq!(real(0.25, Some(0.5)), 0.25, "slowed down: its own");
        assert_eq!(real(0.25, None), 0.25);
        assert_eq!(real(0.0, Some(0.5)), 0.0, "paused");
        assert_eq!(real(0.25, Some(-3.0)), 0.0, "a clock put back");
        assert_eq!(real(0.25, Some(f64::NAN)), 0.0);
        assert_eq!(real(900.0, Some(900.0)), 1.0, "after a sleep");
        assert_eq!(unit(f32::NAN), 0.0);
        assert_eq!(unit(4.0), 1.0);
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..50 {
            let v = a.unit();
            assert_eq!(v, b.unit());
            assert!((0.0..1.0).contains(&v));
        }
        assert_eq!(Rng::new(0).bits(), Rng::new(1).bits());
        assert_eq!(a.below(0), 0);
        assert!(a.below(3) < 3);
        assert!((-1.0..=1.0).contains(&a.signed()));
        // Heat runs dull red to white, brighter all the way.
        let sum = |c: [f32; 3]| c[0] + c[1] + c[2];
        let mut last = 0.0;
        for i in 0..=20 {
            let s = sum(blackbody(i as f32 / 20.0));
            assert!(s >= last);
            last = s;
        }
        assert_eq!(blackbody(2.0), blackbody(1.0));
        assert_eq!(abyss(0.0), [0.42, 0.08, 0.95]);
        assert_eq!(tinted([1.0, 0.5, 0.2], [1.0; 3], 0.4), [1.0, 0.5, 0.2]);
        assert_eq!(tinted([1.0, 1.0, 1.0], [0.0; 3], 1.0), [0.0; 3]);
        let fields = RoomFields::default();
        assert!(fits(&fields, 0, 0));
        assert!(!fits(&fields, 2, 2));
        assert_eq!(allowed(&fields, 0, 0, true), 1.0);
    }
}
