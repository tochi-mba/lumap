//! Unified dispatch and photosafety harness across the five generative room effects:
//! 1. [`super::wind_tunnel::WindTunnel`]
//! 2. [`super::slime_roads::SlimeRoads`]
//! 3. [`super::turing_skin::TuringSkin`]
//! 4. [`super::coral_edge::CoralEdge`]
//! 5. [`super::room_bends::RoomBends`]
//!
//! Performs zero heap allocations inside [`GenerativeEffect::render`] once constructed and enforces
//! the shared wall invariants uniformly across all five effects:
//! - Exact `[0, 0, 0, 0]` on the outermost 1-pixel projector border.
//! - Exact `[0, 0, 0, 0]` on keep-dark clutter when `respect_clutter` is enabled.
//! - Exact `[0, 0, 0, 0]` wherever a person mask is non-zero.
//! - Per-channel peak ceiling (`<= 2/3` dark/mid walls, `<= 1/3` pale walls).
//! - Uniform `set_active(bool)` fade and immediate [`GenerativeEffect::cut_black`] blackout.

use super::coral_edge::{CoralEdge, CoralLook};
use super::light_kit::Drive as LightDrive;
use super::nature::Drive as NatureDrive;
use super::room_bends::{RoomBends, RoomBendsConfig, NO_DEPTH_MESSAGE};
use super::slime_roads::{SlimeLook, SlimeRoads};
use super::turing_skin::TuringSkin;
use super::wind_tunnel::{WindLook, WindTunnel};
use super::Lamps;
use crate::image::{Gray, Rgba};
use crate::room_fields::RoomFields;

/// Per-channel peak ceiling on dark or mid-tone walls (`2/3`).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;

/// Per-channel peak ceiling on pale walls (`1/3`).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;

/// Mean wall albedo above which the pale-wall ceiling applies.
pub const PALE_WALL_LUMA: f32 = 0.62;

/// Plain-English message shown when no room scan exists yet.
pub const NEEDS_SCAN_MESSAGE: &str = "Needs a room scan";

/// Button label shown beside [`NEEDS_SCAN_MESSAGE`].
pub const SCAN_BUTTON_LABEL: &str = "Scan the room";

/// Selector for the five generative room effects, in implementation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GenerativeKind {
    /// Flow-field smoke streaks parting around real room edges and obstacles.
    WindTunnel,
    /// Slime-mould agents linking objects and corners with glowing paths.
    SlimeRoads,
    /// Gray-Scott reaction-diffusion coat isolated per face.
    TuringSkin,
    /// Differential-growth ribbon folding along real edges without self-crossing.
    CoralEdge,
    /// Depth-driven slow shading swell, stretch, or flatten illusion.
    RoomBends,
}

impl GenerativeKind {
    /// All five effects in the todo's split order.
    pub const ALL: [Self; 5] = [
        Self::WindTunnel,
        Self::SlimeRoads,
        Self::TuringSkin,
        Self::CoralEdge,
        Self::RoomBends,
    ];

    /// Plain-English tile name shown under Library -> Room FX.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WindTunnel => "Wind Tunnel",
            Self::SlimeRoads => "Slime Roads",
            Self::TuringSkin => "Turing Skin",
            Self::CoralEdge => "Coral Edge",
            Self::RoomBends => "The Room Bends",
        }
    }

    /// Hover "Moment" line for each tile.
    #[must_use]
    pub const fn moment(self) -> &'static str {
        match self {
            Self::WindTunnel => "You see the wake behind your own lamp.",
            Self::SlimeRoads => {
                "It has drawn the map of your room without being told where anything is."
            }
            Self::TuringSkin => "The shelf is a zebra and the wall behind it a leopard.",
            Self::CoralEdge => "It reaches the picture frame and folds round it.",
            Self::RoomBends => "A wall you know is flat is breathing.",
        }
    }

    /// Whether this effect requires depth / relief from the room scan.
    #[must_use]
    pub const fn needs_depth(self) -> bool {
        matches!(self, Self::RoomBends)
    }

    /// Evaluates whether the effect may be offered given the current scan state.
    #[must_use]
    pub const fn availability(self, has_scan: bool, has_depth: bool) -> Availability {
        if !has_scan {
            return Availability::NeedsScan {
                message: NEEDS_SCAN_MESSAGE,
                action_label: SCAN_BUTTON_LABEL,
            };
        }
        if self.needs_depth() && !has_depth {
            return Availability::NeedsDepth {
                message: NO_DEPTH_MESSAGE,
            };
        }
        Availability::Ready
    }
}

/// Availability outcome for a generative room effect tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Scan requirements are met; one click puts the effect on the wall.
    Ready,
    /// No room scan exists yet.
    NeedsScan {
        /// Plain status text.
        message: &'static str,
        /// Button label linking to Rig scan.
        action_label: &'static str,
    },
    /// Scan exists, but lacks the depth data required by The Room Bends.
    NeedsDepth {
        /// Plain refusal message explaining how to scan again.
        message: &'static str,
    },
}

/// Combined per-effect tuning settings passed through the unified harness.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GenerativeSettings {
    /// Settings used when running [`GenerativeKind::WindTunnel`].
    pub wind: WindLook,
    /// Settings used when running [`GenerativeKind::SlimeRoads`].
    pub slime: SlimeLook,
    /// Settings used when running [`GenerativeKind::CoralEdge`].
    pub coral: CoralLook,
    /// Settings used when running [`GenerativeKind::RoomBends`].
    pub bends: RoomBendsConfig,
}

/// Unified per-frame input handed to [`GenerativeEffect::render`].
#[derive(Debug, Clone, Copy)]
pub struct GenerativeInput<'a> {
    /// Scan fields at the frame's exact size.
    pub fields: &'a RoomFields,
    /// People shadow mask at the frame's exact size (zero/empty when no camera watches).
    pub people: &'a Gray,
    /// Straight RGBA tint (`0.0..=1.0`).
    pub color: [f32; 4],
    /// Effect intensity (`0.0..=1.0`).
    pub intensity: f32,
    /// Audio level / energy (`0.0..=1.0`).
    pub audio: f32,
    /// Beat trigger pulse (`0.0..=1.0`).
    pub beat: f32,
    /// Monotonic clock time in seconds.
    pub clock_s: f64,
    /// Frame step delta in seconds.
    pub dt: f32,
    /// Whether keep-dark clutter zones stay strictly black.
    pub respect_clutter: bool,
    /// Located lamps/controllers in the frame.
    pub lamps: Lamps,
}

/// Active simulation instance for any one of the five generative room effects.
#[derive(Debug, Clone)]
pub struct GenerativeEffect {
    inner: EffectInner,
    wall_luma: f32,
}

#[derive(Debug, Clone)]
enum EffectInner {
    Wind(WindTunnel),
    Slime(SlimeRoads),
    Turing(TuringSkin),
    Coral(CoralEdge),
    Bends(RoomBends),
}

impl GenerativeEffect {
    /// Constructs a new effect instance sized to `fields` with deterministic `seed`.
    #[must_use]
    pub fn new(
        kind: GenerativeKind,
        fields: &RoomFields,
        seed: u64,
        settings: &GenerativeSettings,
    ) -> Self {
        let mut bends = settings.bends;
        bends.seed = seed;
        let inner = match kind {
            GenerativeKind::WindTunnel => EffectInner::Wind(WindTunnel::new(fields, seed)),
            GenerativeKind::SlimeRoads => EffectInner::Slime(SlimeRoads::new(fields, seed)),
            GenerativeKind::TuringSkin => EffectInner::Turing(TuringSkin::new(fields, seed)),
            GenerativeKind::CoralEdge => EffectInner::Coral(CoralEdge::new(fields, seed)),
            GenerativeKind::RoomBends => EffectInner::Bends(RoomBends::new(fields, bends)),
        };
        Self {
            inner,
            wall_luma: mean_wall_luma(fields),
        }
    }

    /// Which of the five generative effects this instance runs.
    #[must_use]
    pub const fn kind(&self) -> GenerativeKind {
        match &self.inner {
            EffectInner::Wind(_) => GenerativeKind::WindTunnel,
            EffectInner::Slime(_) => GenerativeKind::SlimeRoads,
            EffectInner::Turing(_) => GenerativeKind::TuringSkin,
            EffectInner::Coral(_) => GenerativeKind::CoralEdge,
            EffectInner::Bends(_) => GenerativeKind::RoomBends,
        }
    }

    /// True when the effect has all scan data it needs (`RoomBends` checks usable depth).
    #[must_use]
    pub const fn is_available(&self) -> bool {
        match &self.inner {
            EffectInner::Bends(b) => b.has_depth(),
            EffectInner::Wind(_)
            | EffectInner::Slime(_)
            | EffectInner::Turing(_)
            | EffectInner::Coral(_) => true,
        }
    }

    /// Maximum per-channel brightness allowed for this wall's albedo (`2/3` dark, `1/3` pale).
    #[must_use]
    pub fn peak_cap(&self) -> f32 {
        peak_cap_for_luma(self.wall_luma)
    }

    /// Enables or disables the active effect (triggers the 2 s fade in/out).
    pub fn set_active(&mut self, active: bool) {
        match &mut self.inner {
            EffectInner::Wind(e) => e.set_active(active),
            EffectInner::Slime(e) => e.set_active(active),
            EffectInner::Turing(e) => e.set_active(active),
            EffectInner::Coral(e) => e.set_active(active),
            EffectInner::Bends(e) => e.set_active(active),
        }
    }

    /// Immediately cuts output and simulation state to black (for blackout / panic stop).
    ///
    /// Also marks the effect inactive across all five implementations so subsequent frames stay
    /// black until [`Self::set_active`] is called with `true`.
    pub fn cut_black(&mut self) {
        self.set_active(false);
        match &mut self.inner {
            EffectInner::Wind(e) => e.cut_black(),
            EffectInner::Slime(e) => e.cut_black(),
            EffectInner::Turing(e) => e.cut_black(),
            EffectInner::Coral(e) => e.cut_black(),
            EffectInner::Bends(e) => e.cut_black(),
        }
    }

    /// Advances the active effect and renders a safety-clamped frame into pre-sized `out`.
    ///
    /// Performs zero heap allocations when `out` matches `input.fields`'s dimensions.
    pub fn render(
        &mut self,
        input: &GenerativeInput<'_>,
        settings: &GenerativeSettings,
        out: &mut Rgba,
    ) {
        let (w, h) = (input.fields.width, input.fields.height);
        let n = (w as usize).saturating_mul(h as usize);
        if w == 0 || h == 0 || out.width != w || out.height != h || out.data.len() != n * 4 {
            return;
        }
        let dt = clean_dt(input.dt);
        let nature_drive = NatureDrive {
            fields: input.fields,
            people: input.people,
            lamps: input.lamps,
            trigger: 0.0,
            audio: unit(input.audio),
            beat: unit(input.beat),
            raw_beat: unit(input.beat),
            intensity: unit(input.intensity),
            respect_clutter: input.respect_clutter,
            real_dt: Some(dt),
        };
        let people_opt =
            (input.people.width == w && input.people.height == h).then_some(input.people);
        match &mut self.inner {
            EffectInner::Wind(e) => e.render(out, &nature_drive, &settings.wind, dt),
            EffectInner::Slime(e) => e.render(out, &nature_drive, &settings.slime, dt),
            EffectInner::Coral(e) => e.render(out, &nature_drive, &settings.coral, dt),
            EffectInner::Turing(e) => {
                let drive = LightDrive {
                    color: input.color,
                    intensity: unit(input.intensity),
                    audio: unit(input.audio),
                    raw_beat: unit(input.beat),
                    respect_clutter: input.respect_clutter,
                    lamps: input.lamps,
                    trigger: 0.0,
                    people: people_opt,
                    t: if input.clock_s.is_finite() {
                        input.clock_s.max(0.0)
                    } else {
                        0.0
                    },
                    dt: f64::from(dt),
                    real_dt: Some(f64::from(dt)),
                };
                e.render(input.fields, &drive, out);
            }
            EffectInner::Bends(e) => {
                let was_active = e.config().active;
                let mut cfg = settings.bends;
                cfg.active = was_active;
                e.set_config(cfg);
                if input.beat > 0.65 && input.clock_s.is_finite() {
                    let _ = e.notify_beat(input.clock_s.max(0.0) as f32);
                }
                e.render(dt, people_opt, out);
            }
        }
        enforce_shared_safety(
            out,
            input.fields,
            people_opt,
            input.respect_clutter,
            self.peak_cap(),
        );
    }
}

/// Applies border-black, clutter-keep, people-mask, and peak-cap invariants in place.
///
/// Performs zero heap allocations.
pub fn enforce_shared_safety(
    out: &mut Rgba,
    fields: &RoomFields,
    people: Option<&Gray>,
    respect_clutter: bool,
    peak_cap: f32,
) {
    let (w, h) = (out.width as usize, out.height as usize);
    let n = w.saturating_mul(h);
    if w == 0 || h == 0 || out.data.len() != n.saturating_mul(4) {
        return;
    }
    let cap_u8 = (unit(peak_cap) * 255.0).round() as u8;
    let has_clutter = respect_clutter && fields.clutter_keep.data.len() == n;
    let has_people =
        people.is_some_and(|p| p.width == out.width && p.height == out.height && p.data.len() == n);

    for y in 0..h {
        let on_y_border = y == 0 || y + 1 == h;
        for x in 0..w {
            let idx = y * w + x;
            let off = idx * 4;
            let border = on_y_border || x == 0 || x + 1 == w;
            let clutter_blocked = has_clutter && fields.clutter_keep.data[idx] <= 0.0;
            let person_blocked = has_people && people.is_some_and(|p| p.data[idx] > 0);
            if border || clutter_blocked || person_blocked {
                out.data[off] = 0;
                out.data[off + 1] = 0;
                out.data[off + 2] = 0;
                out.data[off + 3] = 0;
            } else {
                out.data[off] = out.data[off].min(cap_u8);
                out.data[off + 1] = out.data[off + 1].min(cap_u8);
                out.data[off + 2] = out.data[off + 2].min(cap_u8);
            }
        }
    }
}

/// Computes the per-channel ceiling (`2/3` dark/mid walls, `1/3` pale walls).
#[must_use]
pub fn peak_cap_for_luma(mean_luma: f32) -> f32 {
    if mean_luma.is_finite() && mean_luma >= PALE_WALL_LUMA {
        MAX_PEAK_PALE
    } else {
        MAX_PEAK_DARK
    }
}

fn mean_wall_luma(fields: &RoomFields) -> f32 {
    if fields.albedo_luma.data.is_empty() {
        return 0.35;
    }
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    for &v in &fields.albedo_luma.data {
        if v.is_finite() {
            sum += f64::from(v.clamp(0.0, 1.0));
            count += 1;
        }
    }
    if count == 0 {
        0.35
    } else {
        (sum / count as f64) as f32
    }
}

#[inline]
fn clean_dt(dt: f32) -> f32 {
    if dt.is_finite() && dt > 0.0 {
        dt.min(0.25)
    } else {
        0.0
    }
}

#[inline]
fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fields::Field;

    fn test_room(w: u32, h: u32, albedo: f32, with_depth: bool) -> RoomFields {
        let n = (w * h) as usize;
        let relief_data: Vec<f32> = if with_depth {
            (0..n)
                .map(|i| ((i % w as usize) as f32 / w.max(1) as f32) * 0.8)
                .collect()
        } else {
            vec![0.0; n]
        };
        let mut clutter = vec![1.0_f32; n];
        if w >= 12 && h >= 12 {
            for y in 4..8 {
                for x in 4..8 {
                    clutter[y * w as usize + x] = 0.0;
                }
            }
        }
        RoomFields {
            width: w,
            height: h,
            edge_dt: Field {
                width: w,
                height: h,
                data: vec![4.0; n],
            },
            relief: Field {
                width: w,
                height: h,
                data: relief_data,
            },
            clutter_keep: Field {
                width: w,
                height: h,
                data: clutter,
            },
            albedo_luma: Field {
                width: w,
                height: h,
                data: vec![albedo; n],
            },
            ..RoomFields::default()
        }
    }

    fn person_mask(w: u32, h: u32) -> Gray {
        let mut data = vec![0_u8; (w * h) as usize];
        if w >= 20 && h >= 12 {
            for y in 5..9 {
                for x in 14..18 {
                    data[y * w as usize + x] = 255;
                }
            }
        }
        Gray {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn availability_gates_missing_scan_and_flat_depth_for_room_bends() {
        assert!(matches!(
            GenerativeKind::WindTunnel.availability(false, false),
            Availability::NeedsScan {
                message: "Needs a room scan",
                ..
            }
        ));
        assert_eq!(
            GenerativeKind::WindTunnel.availability(true, false),
            Availability::Ready
        );
        assert!(matches!(
            GenerativeKind::RoomBends.availability(true, false),
            Availability::NeedsDepth { message } if message == NO_DEPTH_MESSAGE
        ));
        assert_eq!(
            GenerativeKind::RoomBends.availability(true, true),
            Availability::Ready
        );
    }

    #[test]
    fn all_five_respect_border_clutter_people_peak_cap_and_cut_black() {
        let (w, h) = (32_u32, 24_u32);
        let room = test_room(w, h, 0.85, true);
        let people = person_mask(w, h);
        let settings = GenerativeSettings::default();
        let cap_u8 = (MAX_PEAK_PALE * 255.0).round() as u8;

        for kind in GenerativeKind::ALL {
            let mut fx = GenerativeEffect::new(kind, &room, 123, &settings);
            let mut out = Rgba::new(w, h);
            for step in 0..8 {
                let input = GenerativeInput {
                    fields: &room,
                    people: &people,
                    color: [1.0, 1.0, 1.0, 1.0],
                    intensity: 1.0,
                    audio: 0.7,
                    beat: if step % 4 == 0 { 1.0 } else { 0.0 },
                    clock_s: f64::from(step) * (1.0 / 30.0),
                    dt: 1.0 / 30.0,
                    respect_clutter: true,
                    lamps: Lamps::default(),
                };
                fx.render(&input, &settings, &mut out);
            }
            for y in 0..h {
                for x in 0..w {
                    let off = ((y * w + x) * 4) as usize;
                    let border = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
                    let clutter = room.clutter_keep.get(x, y) <= 0.0;
                    let person = people.get(x, y) > 0;
                    if border || clutter || person {
                        assert_eq!(
                            &out.data[off..off + 4],
                            &[0, 0, 0, 0],
                            "{kind:?} at ({x},{y})"
                        );
                    } else {
                        assert!(
                            out.data[off] <= cap_u8
                                && out.data[off + 1] <= cap_u8
                                && out.data[off + 2] <= cap_u8
                        );
                    }
                }
            }
            fx.cut_black();
            let quiet = GenerativeInput {
                fields: &room,
                people: &people,
                color: [1.0, 1.0, 1.0, 1.0],
                intensity: 1.0,
                audio: 0.0,
                beat: 0.0,
                clock_s: 1.0,
                dt: 1.0 / 30.0,
                respect_clutter: true,
                lamps: Lamps::default(),
            };
            fx.render(&quiet, &settings, &mut out);
            assert!(
                out.data.iter().all(|&b| b == 0),
                "{kind:?} did not stay black after cut_black"
            );
        }
    }

    #[test]
    fn determinism_same_seed_produces_identical_frames_across_all_five() {
        let (w, h) = (32_u32, 24_u32);
        let room = test_room(w, h, 0.3, true);
        let people = Gray::new(w, h);
        let settings = GenerativeSettings::default();
        for kind in GenerativeKind::ALL {
            let mut a = GenerativeEffect::new(kind, &room, 77, &settings);
            let mut b = GenerativeEffect::new(kind, &room, 77, &settings);
            let mut fa = Rgba::new(w, h);
            let mut fb = Rgba::new(w, h);
            for step in 0..5 {
                let input = GenerativeInput {
                    fields: &room,
                    people: &people,
                    color: [0.8, 0.9, 1.0, 1.0],
                    intensity: 0.9,
                    audio: 0.5,
                    beat: 0.0,
                    clock_s: f64::from(step) * (1.0 / 30.0),
                    dt: 1.0 / 30.0,
                    respect_clutter: true,
                    lamps: Lamps::default(),
                };
                a.render(&input, &settings, &mut fa);
                b.render(&input, &settings, &mut fb);
            }
            assert_eq!(fa, fb, "{kind:?} diverged for identical seed");
        }
    }
}
