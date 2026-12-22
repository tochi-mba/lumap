//! A glow for the notifications banner's far-off, out-of-focus places (doors seen down a
//! hallway): no words, only light. When a notification arrives the whole surface flashes twice,
//! quickly and brightly (to the cap, [`FLASH_GAP`] apart: under three flashes a second), so it is
//! noticed from across the room; then a soft swell blooms from the surface's centre and two or
//! three rings ripple outward from it; then the surface breathes with a gentle heartbeat for as
//! long as the banner takes to scroll the words across, and fades out over a second and a half.
//! Another notification mid-glow flashes and swells again from wherever the light already is:
//! every change is a ramp, never a hard step. Clear and black while there is nothing to show.
//!
//! Its clock agrees with the banner's: it hears each notification on the same frame, and the
//! time it stays lit is the banner's own sum, the band and the words at the banner's speed, for
//! as many passes as the banner gives each (see [`banner::crossing`]), a picture's width
//! included when the banner shows pictures (`images`, which must be the banner's too), framed
//! at the banner's default size (`picture_scale` and `frame` left at their defaults), laid out
//! in the banner's `style`. When the project has a notifications banner, the glow keeps time
//! with that banner's own settings instead (its speed, passes, width, pictures and framing), so
//! the two cannot drift apart when only one of them is changed.

use crate::banner::{self, Look as Scroll};
use crate::live_input::notices::{self, Notice};
use crate::{Frame, FrameSource};
use lumap_core::project::{BannerLook, Project, SourceKind};
use std::collections::VecDeque;
use std::f64::consts::PI;
use std::sync::Arc;

/// The picture's side in pixels: the places it lights are soft, so little is needed.
pub const SIZE: u32 = 128;
/// When a swell is at its brightest, in seconds after its notification.
const SWELL: f64 = 0.45;
/// A swell is let go once this many [`SWELL`]s have passed (by then under 1/500 of its peak).
const SWELL_GONE: f64 = 10.0;
/// How quickly the breathing comes up, in seconds.
const RISE: f64 = 0.5;
/// How long the last of it takes to go, in seconds.
pub const FADE_OUT: f64 = 1.5;
/// The heartbeat's natural period, in seconds; each pass of the words is fitted with a whole
/// number of beats near it.
const BEAT: f64 = 1.6;
/// The first beat comes this long after the notification, once the swell has settled.
const FIRST_BEAT: f64 = 1.0;
/// How long a ring takes to reach the edge, in seconds.
const RING_TIME: f64 = 1.8;
/// Each ring's delay after the one before it, and its strength.
const RINGS: [(f64, f64); 3] = [(0.0, 0.75), (0.22, 0.5), (0.44, 0.3)];
/// The most notifications waiting, as for the banner.
const WAITING: usize = 6;
/// The most swells kept at once: a flood only swells the newest.
const SWELLS: usize = 4;
/// Each flash's length, in seconds: up and down again, a smooth bell.
pub const FLASH: f64 = 0.24;
/// From one flash's start to the next's: 2.4 a second, under the 3 a second that is the limit
/// for flashing light.
pub const FLASH_GAP: f64 = 0.42;
/// How many flashes a notification brings.
pub const FLASHES: u32 = 2;
/// When the swell and its rings begin, after the notification: once the flashes are over, and
/// late enough that the swell's rise is not a third flash within a second of the first.
pub const AFTER_FLASHES: f64 = 1.2;

/// How the glow looks and how long it lasts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The light's colour, RGBA in `[0,1]`.
    pub color: [f32; 4],
    /// The brightest it ever gets, 0 to 1.
    pub peak: f32,
    /// The banner it keeps time with.
    pub scroll: Scroll,
}

impl Default for Look {
    /// A project's glow when it says nothing: the project format's defaults.
    fn default() -> Self {
        Self {
            color: [1.0, 0.82, 0.55, 1.0],
            peak: 0.6,
            scroll: Scroll::default(),
        }
    }
}

impl Look {
    /// The look a source kind asks for, if it is a notice glow.
    #[must_use]
    pub fn of(kind: &SourceKind) -> Option<Self> {
        match kind {
            SourceKind::NoticeGlow {
                color,
                peak,
                speed,
                passes,
                wide,
                images,
                style,
            } => Some(Self {
                color: *color,
                peak: *peak,
                scroll: Scroll {
                    speed: *speed,
                    color: [1.0; 4],
                    passes: *passes,
                    wide: *wide,
                    images: *images,
                    image_peak: lumap_core::project::NOTICE_IMAGE_PEAK,
                    picture: lumap_core::project::PictureFrame::default(),
                    banner: BannerLook {
                        style: *style,
                        ..BannerLook::default()
                    },
                },
            }),
            _ => None,
        }
    }
}

/// One swell: when it came and how strong it still is (a swell caught by a fade is kept at the
/// strength the fade had left it, so a new notification brings nothing back with a jump).
#[derive(Debug, Clone, Copy)]
struct Swell {
    at: f64,
    strength: f64,
}

/// What the banner is scrolling, as far as the glow needs to know: one notification's pass.
#[derive(Debug, Clone, Copy)]
struct Pass {
    started: f64,
    crossing: f64,
    left: u32,
}

/// The glow source.
pub struct NoticeGlowSource {
    look: Look,
    /// The project's notifications banner, when it has one: the glow keeps its time.
    follows: Option<Scroll>,
    seen: u64,
    /// The newest notification taken off the walls that it knows of.
    gone: u64,
    fonts: Option<banner::Fonts>,
    /// The banner's schedule: what it shows now and the crossings still waiting.
    showing: Option<Pass>,
    waiting: VecDeque<f64>,
    /// The time it is lit until (the banner's last pass ends), and when this lit spell began.
    lit_until: f64,
    lit_from: f64,
    /// How much breathing there already was when this spell began.
    lit_base: f64,
    /// When the heartbeat began and its period: kept through a spell that starts while the
    /// last one is still fading, so the beat carries on rather than skipping.
    beat_from: f64,
    beat: f64,
    swells: VecDeque<Swell>,
    empty: Arc<Frame>,
}

fn radial_map() -> &'static [(u16, f64)] {
    static RADIAL_MAP: std::sync::OnceLock<Vec<(u16, f64)>> = std::sync::OnceLock::new();
    RADIAL_MAP.get_or_init(|| {
        let n = SIZE as usize;
        let half = f64::from(SIZE) / 2.0;
        let max_d = std::f64::consts::SQRT_2;
        let mut m = Vec::with_capacity(n * n);
        for y in 0..n {
            #[allow(clippy::cast_precision_loss)]
            let dy = (y as f64 + 0.5 - half) / half;
            for x in 0..n {
                #[allow(clippy::cast_precision_loss)]
                let dx = (x as f64 + 0.5 - half) / half;
                let pos = (dx.hypot(dy) / max_d * 256.0).clamp(0.0, 255.999_9);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let idx = pos.floor() as u16;
                m.push((idx, pos - f64::from(idx)));
            }
        }
        m
    })
}

impl NoticeGlowSource {
    /// A glow that answers notifications from now on.
    #[must_use]
    pub fn new(look: Look) -> Self {
        Self {
            look,
            follows: None,
            seen: notices::newest(),
            gone: notices::withdrawn(),
            fonts: banner::fonts(),
            showing: None,
            waiting: VecDeque::new(),
            lit_until: f64::NEG_INFINITY,
            lit_from: f64::NEG_INFINITY,
            lit_base: 0.0,
            beat_from: 0.0,
            beat: BEAT,
            swells: VecDeque::new(),
            empty: Arc::new(Frame {
                width: SIZE,
                height: SIZE,
                rgba: vec![0; (SIZE * SIZE * 4) as usize],
            }),
        }
    }

    /// Goes dark by its own fade when something up to number `gone` was taken off the walls
    /// since it last looked: it holds no words, so nothing has to vanish.
    fn drop_up_to(&mut self, gone: u64, t: f64) {
        if gone > self.gone {
            self.gone = gone;
            self.seen = self.seen.max(gone);
            self.waiting.clear();
            self.showing = None;
            self.lit_until = self.lit_until.min(t);
        }
    }

    fn take_new(&mut self, t: f64) {
        self.drop_up_to(notices::withdrawn(), t);
        for n in notices::since(self.seen) {
            self.seen = self.seen.max(n.seq);
            self.arrive(t, &n);
        }
    }

    /// Lights up as if `n` arrived at `t`, without it going through the notification queue:
    /// for a sample picture of the glow at work.
    pub fn arrive_at(&mut self, t: f64, n: &Notice) {
        self.arrive(t, n);
    }

    /// The banner it keeps time with: the project's own, or the one its settings describe.
    fn scroll(&self) -> &Scroll {
        self.follows.as_ref().unwrap_or(&self.look.scroll)
    }

    /// A notification arrives at `t`.
    fn arrive(&mut self, t: f64, n: &Notice) {
        let crossing = banner::crossing(self.scroll(), self.fonts.as_ref(), n);
        self.arrive_crossing(t, crossing);
    }

    /// A notification that takes `crossing` seconds to go across once arrives at `t`.
    fn arrive_crossing(&mut self, t: f64, crossing: f64) {
        self.advance(t);
        let lit = t < self.lit_until;
        if !lit {
            // A new spell: the breathing carries on from where the fade has it, and the swells
            // still fading keep the strength the fade left them.
            let f = self.fade(t);
            for s in &mut self.swells {
                s.strength *= f;
            }
            if self.idle(t) {
                let beats = (crossing / BEAT).round().max(1.0);
                self.beat = (crossing / beats).clamp(1.1, 2.2);
                self.beat_from = t;
            }
            self.lit_base = self.breath(t);
            self.lit_from = t;
        }
        self.waiting.push_back(crossing.max(0.05));
        while self.waiting.len() > WAITING {
            self.waiting.pop_front();
        }
        if self.showing.is_none() {
            self.start_next(t);
        }
        self.lit_until = self.ends();
        self.swells.push_back(Swell {
            at: t,
            strength: 1.0,
        });
        while self.swells.len() > SWELLS {
            self.swells.pop_front();
        }
    }

    fn start_next(&mut self, at: f64) {
        self.showing = self.waiting.pop_front().map(|crossing| Pass {
            started: at,
            crossing,
            left: self.scroll().passes.max(1),
        });
    }

    /// Moves the banner's schedule on to `t`, the way the banner does: a pass that ends with
    /// another notification waiting is its last.
    fn advance(&mut self, t: f64) {
        while let Some(p) = self.showing {
            let end = p.started + p.crossing;
            if t < end {
                break;
            }
            if p.left > 1 && self.waiting.is_empty() {
                self.showing = Some(Pass {
                    started: end,
                    left: p.left - 1,
                    ..p
                });
            } else {
                self.showing = None;
                self.start_next(end);
            }
        }
    }

    /// When the banner will have finished everything it has now.
    fn ends(&self) -> f64 {
        let Some(p) = self.showing else {
            return f64::NEG_INFINITY;
        };
        let passes = f64::from(self.scroll().passes.max(1));
        match self.waiting.len() {
            0 => p.started + p.crossing * f64::from(p.left),
            n => {
                let between: f64 = self.waiting.iter().take(n - 1).sum();
                let last = self.waiting.back().copied().unwrap_or(0.0);
                p.started + p.crossing + between + last * passes
            }
        }
    }

    /// The fade: 1 while lit, easing to 0 over [`FADE_OUT`] once the banner is done.
    fn fade(&self, t: f64) -> f64 {
        if t < self.lit_until {
            return 1.0;
        }
        let x = ((t - self.lit_until) / FADE_OUT).clamp(0.0, 1.0);
        0.5 * (1.0 + (PI * x).cos())
    }

    /// How much the breathing is up, 0 to 1: rising from where it was when the spell began,
    /// then faded with everything else.
    fn breath(&self, t: f64) -> f64 {
        if !self.lit_from.is_finite() {
            return 0.0;
        }
        let rise = |at: f64| 1.0 - (1.0 - self.lit_base) * (-(at - self.lit_from) / RISE).exp();
        if t < self.lit_until {
            rise(t)
        } else {
            rise(self.lit_until) * self.fade(t)
        }
    }

    /// The heartbeat, about 0.4 to 0.75: a lub and a softer dub, then a rest.
    fn heartbeat(&self, t: f64) -> f64 {
        let phase = ((t - self.beat_from - FIRST_BEAT) / self.beat).rem_euclid(1.0);
        let bump = |at: f64, height: f64| {
            let d = (phase - at).abs();
            let d = d.min(1.0 - d);
            height * (-0.5 * (d / 0.06).powi(2)).exp()
        };
        0.42 + 0.33 * (bump(0.0, 1.0) + bump(0.22, 0.55))
    }

    /// True when nothing shows at `t` and nothing will until the next notification.
    fn idle(&self, t: f64) -> bool {
        t >= self.lit_until + FADE_OUT
    }

    /// How bright the light is at `t` at distance `d` from the centre (1 at the middle of an
    /// edge), before the peak: 0 to 1.
    fn level(&self, t: f64, d: f64) -> f64 {
        let fade = self.fade(t);
        let fill = self.breath(t) * self.heartbeat(t) * (0.5 + 0.5 * (-(d / 0.8).powi(2)).exp());
        let mut dark = 1.0 - fill;
        for s in &self.swells {
            let age = t - s.at;
            if age < 0.0 {
                continue;
            }
            let k = s.strength * fade;
            // The double flash: the whole surface, a little less at the edges.
            dark *= 1.0 - (k * flashes(age) * (1.0 - 0.12 * d.min(1.5))).clamp(0.0, 1.0);
            let age = age - AFTER_FLASHES;
            if age < 0.0 {
                continue;
            }
            let x = age / SWELL;
            let swell = x * (1.0 - x).exp();
            let reach = 0.4 + 0.7 * (1.0 - (-age / 0.5).exp());
            dark *= 1.0 - (k * swell * (-(d / reach).powi(2)).exp()).clamp(0.0, 1.0);
            dark *= 1.0 - (k * rings(age, d)).clamp(0.0, 1.0);
        }
        (1.0 - dark).clamp(0.0, 1.0)
    }

    fn draw(&mut self, t: f64) -> Arc<Frame> {
        self.advance(t);
        if self.idle(t) {
            self.swells.clear();
            return self.empty.clone();
        }
        while self
            .swells
            .front()
            .is_some_and(|s| t - s.at > AFTER_FLASHES + (SWELL * SWELL_GONE).max(RING_TIME + 0.5))
        {
            self.swells.pop_front();
        }
        let peak = f64::from(self.look.peak.clamp(0.0, 1.0))
            * f64::from(self.look.color[3].clamp(0.0, 1.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rgb = self
            .look
            .color
            .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        let n = SIZE as usize;
        let map = radial_map();
        let mut lut = [0.0_f64; 257];
        for (i, slot) in lut.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let d = (i as f64 / 256.0) * std::f64::consts::SQRT_2;
            *slot = self.level(t, d) * peak;
        }
        let mut rgba = vec![0u8; n * n * 4];
        for (px, &(idx, frac)) in rgba.chunks_exact_mut(4).zip(map.iter()) {
            let i = usize::from(idx);
            let v = lut[i] + (lut[i + 1] - lut[i]) * frac;
            px[0..3].copy_from_slice(&rgb[..3]);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                px[3] = (v * 255.0).round() as u8;
            }
        }
        Arc::new(Frame {
            width: SIZE,
            height: SIZE,
            rgba,
        })
    }
}

/// The flashes `age` seconds after a notification, 0 to 1: [`FLASHES`] smooth bells, each
/// [`FLASH`] long, [`FLASH_GAP`] apart.
fn flashes(age: f64) -> f64 {
    (0..FLASHES)
        .map(|i| {
            let p = (age - f64::from(i) * FLASH_GAP) / FLASH;
            if (0.0..1.0).contains(&p) {
                (PI * p).sin().powi(2)
            } else {
                0.0
            }
        })
        .sum::<f64>()
        .min(1.0)
}

/// The rings of one swell `age` seconds old at distance `d`: each a soft band that eases out
/// from the centre, widening and dimming as it goes, gone by the time it reaches the corners.
fn rings(age: f64, d: f64) -> f64 {
    RINGS
        .iter()
        .map(|&(delay, strength)| {
            let p = (age - delay) / RING_TIME;
            if !(0.0..1.0).contains(&p) {
                return 0.0;
            }
            let r = ring_radius(p);
            let width = 0.06 + 0.12 * p;
            let come = (p / 0.08).min(1.0);
            let come = come * come * (3.0 - 2.0 * come);
            strength * come * (1.0 - p).powi(2) * (-((d - r) / width).powi(2)).exp()
        })
        .sum()
}

/// A ring's radius at `p` (0 to 1) of its way: eased out, to just past the corners.
fn ring_radius(p: f64) -> f64 {
    1.5 * (1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3))
}

impl FrameSource for NoticeGlowSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.take_new(t);
        Some(self.draw(t))
    }
    fn is_live(&self) -> bool {
        true
    }
    fn rests(&self) -> bool {
        true
    }
    fn rest(&mut self, t: f64) {
        // Keep hearing them, so the glow is where the banner is when it is shown again.
        self.take_new(t);
        self.advance(t);
    }
    fn configure(&mut self, kind: &SourceKind) {
        if let Some(look) = Look::of(kind) {
            self.look = look;
        }
    }
    fn configure_project(&mut self, project: &Project) {
        // The first notifications banner in the project is the one it keeps time with.
        self.follows = project.sources.iter().find_map(|s| Scroll::of(&s.kind));
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_cmp
)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look::of(&SourceKind::NoticeGlow {
            color: [1.0, 0.82, 0.55, 1.0],
            peak: 0.6,
            speed: 2.5,
            passes: 2,
            wide: 4.0,
            images: true,
            style: lumap_core::project::BannerStyle::Rich,
        })
        .unwrap()
    }

    fn centre(f: &Frame) -> u8 {
        let i = ((SIZE / 2 * SIZE + SIZE / 2) * 4 + 3) as usize;
        f.rgba[i]
    }

    fn alpha_sum(f: &Frame) -> u64 {
        f.rgba.chunks(4).map(|p| u64::from(p[3])).sum()
    }

    #[test]
    fn idle_it_is_clear_and_black() {
        let mut g = NoticeGlowSource::new(look());
        for t in [0.0, 1.0, 50.0] {
            let f = g.draw(t);
            assert_eq!(alpha_sum(&f), 0);
            assert!(Arc::ptr_eq(&f, &g.empty), "idle costs one shared frame");
        }
        assert!(g.rests());
    }

    #[test]
    fn the_swell_rises_and_peaks_within_the_cap() {
        let mut g = NoticeGlowSource::new(look());
        g.arrive_crossing(10.0, 4.0);
        let early = centre(&g.draw(10.01));
        let top = centre(&g.draw(10.0 + FLASH / 2.0));
        assert!(top > early, "{early} then {top}");
        let swell = centre(&g.draw(10.0 + AFTER_FLASHES + SWELL));
        let before = centre(&g.draw(10.0 + AFTER_FLASHES - 0.05));
        assert!(swell > before, "then the swell: {before} then {swell}");
        let cap = (0.6f32 * 255.0).round() as u8;
        let brightest = (0..400)
            .map(|i| g.draw(10.0 + f64::from(i) * 0.02))
            .flat_map(|f| f.rgba.chunks(4).map(|p| p[3]).collect::<Vec<_>>())
            .max()
            .unwrap();
        assert!(brightest <= cap, "{brightest} over {cap}");
        assert!(
            brightest >= cap - 10,
            "it does reach near the cap: {brightest}"
        );
        let f = g.draw(10.2);
        assert_eq!(
            &f.rgba[0..3],
            &[255, 209, 140],
            "the colour is the setting's"
        );
    }

    #[test]
    fn a_new_notice_flashes_the_surface_twice_under_three_a_second() {
        const { assert!(1.0 / FLASH_GAP < 3.0 && FLASH < FLASH_GAP) };
        let mut g = NoticeGlowSource::new(look());
        g.arrive_crossing(0.0, 4.0);
        // Up to when the swell has begun: the flashes, and only they, are quick.
        let samples: Vec<(f64, f64)> = (0..2000)
            .map(|i| f64::from(i) / 240.0)
            .take_while(|t| *t < AFTER_FLASHES + 0.05)
            .map(|t| (t, g.level(t, 0.0)))
            .collect();
        let onsets: Vec<f64> = samples
            .windows(2)
            .filter(|w| w[0].1 < 0.75 && w[1].1 >= 0.75)
            .map(|w| w[1].0)
            .collect();
        assert_eq!(onsets.len(), 2, "{onsets:?}");
        assert!(
            (onsets[1] - onsets[0] - FLASH_GAP).abs() < 0.02,
            "{onsets:?}"
        );
        for (i, o) in onsets.iter().enumerate() {
            let within = onsets[i..].iter().filter(|p| **p < o + 1.0).count();
            assert!(
                within <= 2,
                "{within} flashes in a second from {o}: {onsets:?}"
            );
        }
        // Each flash reaches the cap over the whole surface, and dark between them.
        for start in [0.0, FLASH_GAP] {
            assert!(g.level(start + FLASH / 2.0, 0.0) > 0.99);
            assert!(g.level(start + FLASH / 2.0, 1.0) > 0.85, "edge to edge");
        }
        let between = g.level(FLASH + (FLASH_GAP - FLASH) / 2.0, 0.0);
        assert!(between < 0.45, "a dark gap between them: {between}");
        // Then the slower glow: the swell comes after them.
        assert!(g.level(AFTER_FLASHES + SWELL, 0.0) > between);
        assert!(flashes(-0.1).abs() < 1e-12 && flashes(FLASH_GAP + FLASH).abs() < 1e-12);
    }

    #[test]
    fn rings_move_outward() {
        let at = |age: f64| {
            (0..300)
                .map(|i| f64::from(i) / 200.0)
                .max_by(|a, b| rings(age, *a).total_cmp(&rings(age, *b)))
                .unwrap()
        };
        let (a, b, c) = (at(0.3), at(0.8), at(1.4));
        assert!(a < b && b < c, "{a} {b} {c}");
        assert!(rings(RING_TIME + 1.0, 0.5).abs() < 1e-12, "and are gone");
    }

    #[test]
    fn it_glows_while_the_words_cross_then_fades_to_black() {
        let mut g = NoticeGlowSource::new(look());
        g.arrive_crossing(0.0, 4.0);
        // Two passes of four seconds.
        assert!((g.lit_until - 8.0).abs() < 1e-9);
        for t in [3.0, 5.0, 7.9] {
            assert!(centre(&g.draw(t)) > 40, "still breathing at {t}");
        }
        let fading = centre(&g.draw(8.0 + FADE_OUT / 2.0));
        assert!(fading > 0 && fading < centre(&g.draw(7.9)));
        let gone = g.draw(8.0 + FADE_OUT);
        assert_eq!(alpha_sum(&gone), 0);
        assert!(g.idle(8.0 + FADE_OUT));
    }

    #[test]
    fn a_second_notice_swells_again_without_a_jump() {
        let mut g = NoticeGlowSource::new(look());
        g.arrive_crossing(0.0, 4.0);
        let mut h = NoticeGlowSource::new(look());
        h.arrive_crossing(0.0, 4.0);
        let before = h.level(3.5 - 1e-4, 0.0);
        h.arrive_crossing(3.5, 4.0);
        assert!((h.level(3.5 + 1e-4, 0.0) - before).abs() < 0.005);
        let step: f64 = 1.0 / 120.0;
        let mut last = centre(&g.draw(3.0));
        let mut t: f64 = 3.0;
        let mut rose = false;
        while t < 5.0 {
            t += step;
            if (t - 3.5).abs() < step / 2.0 {
                g.arrive_crossing(t, 4.0);
            }
            let now = centre(&g.draw(t));
            // Even a flash ramps: no step from one frame to the next is a jump.
            assert!(now.abs_diff(last) <= 24, "a jump at {t}: {last} to {now}");
            rose |= now > last;
            last = now;
        }
        assert!(rose);
        // The banner shows the first one's pass out then the second twice.
        assert!((g.lit_until - (4.0 + 8.0)).abs() < 1e-9);
    }

    #[test]
    fn a_notice_in_the_fade_comes_back_from_where_it_is() {
        let mut g = NoticeGlowSource::new(look());
        g.arrive_crossing(0.0, 1.0);
        let t = 2.0 + FADE_OUT / 2.0;
        let before = g.level(t - 1e-4, 0.0);
        let beat = (g.beat_from, g.beat);
        g.arrive_crossing(t, 1.0);
        assert_eq!((g.beat_from, g.beat), beat, "the heartbeat carries on");
        let after = g.level(t + 1e-4, 0.0);
        assert!(
            before > 0.0 && (after - before).abs() < 0.005,
            "{before} {after}"
        );
        assert!(g.level(t + FLASH / 2.0, 0.0) > after, "and flashes again");
    }

    #[test]
    fn it_hears_the_notifications_and_follows_its_kind() {
        let mut g = NoticeGlowSource::new(look());
        notices::push("Test", "Glow", "now");
        g.frame(100.0).unwrap();
        assert!(g.lit_until > 100.0);
        g.rest(101.0);
        let mut kind = SourceKind::NoticeGlow {
            color: [0.0, 1.0, 0.0, 1.0],
            peak: 0.3,
            speed: 2.5,
            passes: 2,
            wide: 4.0,
            images: true,
            style: lumap_core::project::BannerStyle::Plain,
        };
        g.configure(&kind);
        assert_eq!(
            g.look.scroll.banner.style,
            lumap_core::project::BannerStyle::Plain,
            "the banner's style, for its crossing"
        );
        assert!((g.look.peak - 0.3).abs() < f32::EPSILON);
        kind = SourceKind::Solid { color: [1.0; 4] };
        g.configure(&kind);
        assert!((g.look.peak - 0.3).abs() < f32::EPSILON);
        assert!(g.is_live());
    }

    #[test]
    fn it_keeps_time_with_the_projects_own_banner() {
        let n = Notice {
            seq: 1,
            app: "Test".into(),
            title: "In step".into(),
            body: "with the banner".into(),
            picture: None,
        };
        // The glow's own settings say one pass; the project's banner gives three, slower.
        let mut project = Project::default();
        project.sources.push(lumap_core::project::Source {
            id: "banner".into(),
            kind: SourceKind::Notifications {
                speed: 1.25,
                color: [1.0; 4],
                passes: 3,
                wide: 4.0,
                images: false,
                image_peak: lumap_core::project::NOTICE_IMAGE_PEAK,
                picture: lumap_core::project::PictureFrame::default(),
                banner: BannerLook::default(),
            },
        });
        let mut g = NoticeGlowSource::new(look());
        g.configure_project(&project);
        let followed = g.follows.unwrap();
        assert_eq!(followed.passes, 3);
        g.arrive(0.0, &n);
        let once = banner::crossing(&followed, g.fonts.as_ref(), &n);
        assert!(
            (g.lit_until - 3.0 * once).abs() < 1e-9,
            "three of the banner's passes"
        );
        // Without a banner in the project it goes back to its own settings.
        g.configure_project(&Project::default());
        assert!(g.follows.is_none());
        assert_eq!(g.scroll().passes, g.look.scroll.passes);
    }

    #[test]
    fn a_picture_keeps_it_lit_as_long_as_the_banner_takes() {
        use crate::live_input::notices::Picture;
        let frame = Arc::new(Frame::solid(200, 100, [255; 4]));
        let pic = Picture::from_clip(crate::sequence::Clip::with_delays(vec![frame], &[1.0]));
        let mut n = Notice {
            seq: 1,
            app: "Test".into(),
            title: "Look".into(),
            body: String::new(),
            picture: None,
        };
        let mut words = NoticeGlowSource::new(look());
        words.arrive(0.0, &n);
        n.picture = Some(pic);
        let mut glow = NoticeGlowSource::new(look());
        glow.arrive(0.0, &n);
        let banner = banner::crossing(&glow.look.scroll, glow.fonts.as_ref(), &n);
        assert!((glow.lit_until - 2.0 * banner).abs() < 1e-9, "two passes");
        assert!(
            glow.lit_until > words.lit_until,
            "the picture takes longer to cross"
        );
    }
}
