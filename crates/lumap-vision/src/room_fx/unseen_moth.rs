//! The Moth You Never See: only a moth's projected shadow circles a warm projected lamp pool.
//!
//! Pure-Rust fixed-size simulation with zero heap allocations inside [`UnseenMoth::step`] or
//! [`UnseenMoth::render`]. No scan is required, only a pin placed on the lamp.
//!
//! Safety guarantees:
//! - True perspective shadow projection from bulb through moth onto the wall: near the bulb the
//!   shadow is large, soft, and fast; near the wall it is small, sharp, and slow.
//! - Shadow attenuation is capped strictly at one third of the pool's light (`<= 1/3`).
//! - Pool crossings and wingbeat flashes stay strictly under `3 Hz` even at max restlessness
//!   and fast music.
//! - Warm pool brightness is capped at `2/3` on dark walls and `1/3` on pale walls.
//! - Smooth `2 s` fade in/out (and `2 s` pool dim when leaving for a controller) plus immediate
//!   [`UnseenMoth::cut_black`] setting `active = false`.
//! - Exact `[0, 0, 0, 0]` on the outer frame border, clutter (`apply_clutter_mask`), and people
//!   mask, followed by `fields.reach.fade_rgba`.

use super::nature::apply_clutter_mask;
use crate::image::{Gray, Rgba};
use crate::room_fields::RoomFields;
use std::f32::consts::{PI, TAU};

/// Minimum number of moths.
pub const MIN_MOTHS: usize = 1;
/// Maximum number of moths (fixed stack array avoids runtime allocations).
pub const MAX_MOTHS: usize = 5;
/// Default number of moths.
pub const DEFAULT_MOTHS: usize = 1;
/// Smallest glow pool radius in frame widths.
pub const MIN_GLOW_WIDTHS: f32 = 0.1;
/// Largest glow pool radius in frame widths.
pub const MAX_GLOW_WIDTHS: f32 = 0.6;
/// Default glow pool radius in frame widths.
pub const DEFAULT_GLOW_WIDTHS: f32 = 0.3;
/// Default restlessness (`0.0` calm to `1.0` restless).
pub const DEFAULT_RESTLESSNESS: f32 = 0.5;
/// Duration of fade in, fade out, and lamp hand-off dim (seconds).
pub const FADE_SECS: f32 = 2.0;
/// Peak RGB cap on a dark wall (`2/3`).
pub const DARK_WALL_CAP: f32 = 2.0 / 3.0;
/// Peak RGB cap on a pale wall (`1/3`).
pub const PALE_WALL_CAP: f32 = 1.0 / 3.0;
/// Hard cap on light lost to moth shadows as a fraction of the pool (`1/3`).
pub const MAX_SHADOW_LOSS_SHARE: f32 = 1.0 / 3.0;
/// Minimum interval (seconds) between pool crossings to stay strictly below `3 Hz`.
pub const MIN_CROSSING_INTERVAL_SECS: f32 = 1.0 / 3.0;
/// Maximum safe wingbeat frequency (cycles per second, safely under `3 Hz`).
pub const MAX_FLAP_HZ: f32 = 2.4;
/// Normalized bulb distance from the wall used by the perspective shadow equations.
pub const BULB_DEPTH: f32 = 1.0;
/// Warm tungsten-amber lamp colour before luminance capping.
pub const WARM_LAMP_RGB: [f32; 3] = [1.0, 0.72, 0.42];
/// First-run prompt when a room scan photo is available.
pub const PIN_PROMPT_WITH_PHOTO: &str = "Click your lamp in the picture.";
/// First-run prompt when no room scan photo is available yet.
pub const PIN_PROMPT_NO_PHOTO: &str = "Click where your lamp is on the canvas.";
/// Required plain-English instruction shown on the card.
pub const REAL_LAMP_OFF_NOTE: &str = "Leave the real lamp off. lumap makes its glow.";
/// Quiet line shown when no room scan exists yet.
pub const NO_SCAN_QUIET_LINE: &str = "Scan the room and it will walk your real shelves.";

/// Computed shadow projection geometry for one moth distance between wall and bulb.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowGeometry {
    /// Perspective magnification from bulb through moth onto the wall (`>= 1.0`).
    pub scale: f32,
    /// Projected shadow wingspan on the wall (pixels).
    pub projected_span_px: f32,
    /// Soft penumbra width on the wall (pixels).
    pub penumbra_px: f32,
    /// Apparent wall-space speed multiplier (`== scale`).
    pub speed_mult: f32,
}

/// Computes exact perspective shadow size, penumbra softness, and speed multiplier.
///
/// `moth_z` is normalized distance from the wall (`0.0` on wall, `< bulb_z` toward bulb).
/// Near the bulb the shadow grows huge, soft, and fast; near the wall it is small, sharp, slow.
#[must_use]
pub fn shadow_geometry(
    bulb_z: f32,
    moth_z: f32,
    wing_span_px: f32,
    bulb_radius_px: f32,
) -> ShadowGeometry {
    let bz = if bulb_z.is_finite() && bulb_z > 0.05 {
        bulb_z
    } else {
        BULB_DEPTH
    };
    let z = if moth_z.is_finite() {
        moth_z.clamp(0.0, bz * 0.85)
    } else {
        0.0
    };
    let gap = (bz - z).max(0.05 * bz);
    let scale = bz / gap;
    let span = if wing_span_px.is_finite() {
        wing_span_px.max(1.0)
    } else {
        1.0
    };
    let radius = if bulb_radius_px.is_finite() {
        bulb_radius_px.max(0.5)
    } else {
        1.0
    };
    ShadowGeometry {
        scale,
        projected_span_px: span * scale,
        penumbra_px: radius * (z / gap),
        speed_mult: scale,
    }
}

/// Configuration for [`UnseenMoth`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The flags describe independent conditions."
)]
pub struct UnseenMothConfig {
    /// Lamp pin in normalized frame coordinates (`0..=1`). `None` draws nothing.
    pub lamp_pos: Option<[f32; 2]>,
    /// Number of moths (`1..=5`).
    pub moth_count: usize,
    /// Glow pool radius in frame widths (`0.1..=0.6`).
    pub glow_radius: f32,
    /// Calm (`0.0`) to restless (`1.0`).
    pub restlessness: f32,
    /// True on pale walls (caps brightness at `1/3` instead of `2/3`).
    pub pale_wall: bool,
    /// Keep light off scanned clutter masks.
    pub respect_clutter: bool,
    /// Rest flat on the wall by midnight (`00:00..05:00`).
    pub use_night_rest: bool,
    /// True when this projector owns drawing the lamp pool (prevents doubling on 2 projectors).
    pub projector_owner: bool,
}

impl Default for UnseenMothConfig {
    fn default() -> Self {
        Self {
            lamp_pos: None,
            moth_count: DEFAULT_MOTHS,
            glow_radius: DEFAULT_GLOW_WIDTHS,
            restlessness: DEFAULT_RESTLESSNESS,
            pale_wall: false,
            respect_clutter: true,
            use_night_rest: true,
            projector_owner: true,
        }
    }
}

impl UnseenMothConfig {
    /// Clamps every numeric setting to its valid safe range.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let lamp_pos = self.lamp_pos.and_then(|p| {
            (p[0].is_finite() && p[1].is_finite())
                .then_some([p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
        });
        let glow_radius = if self.glow_radius.is_finite() {
            self.glow_radius.clamp(MIN_GLOW_WIDTHS, MAX_GLOW_WIDTHS)
        } else {
            DEFAULT_GLOW_WIDTHS
        };
        let restlessness = if self.restlessness.is_finite() {
            self.restlessness.clamp(0.0, 1.0)
        } else {
            DEFAULT_RESTLESSNESS
        };
        Self {
            lamp_pos,
            moth_count: self.moth_count.clamp(MIN_MOTHS, MAX_MOTHS),
            glow_radius,
            restlessness,
            pale_wall: self.pale_wall,
            respect_clutter: self.respect_clutter,
            use_night_rest: self.use_night_rest,
            projector_owner: self.projector_owner,
        }
    }

    /// Plain-English first-run instruction when no lamp pin is placed yet.
    #[must_use]
    pub const fn pin_prompt(has_scan_photo: bool) -> &'static str {
        if has_scan_photo {
            PIN_PROMPT_WITH_PHOTO
        } else {
            PIN_PROMPT_NO_PHOTO
        }
    }

    /// Peak RGB brightness cap for this wall surface.
    #[must_use]
    pub const fn peak_cap(self) -> f32 {
        if self.pale_wall {
            PALE_WALL_CAP
        } else {
            DARK_WALL_CAP
        }
    }
}

/// Which light source a moth is currently circling or flying toward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightTarget {
    /// Pinned room lamp.
    Lamp,
    /// Controller's held light across the room.
    Controller,
}

/// Current behavior state of one moth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MothBehavior {
    /// Orbiting around the active light pool.
    Circling,
    /// Perched on the lampshade rim as a tiny walking dark silhouette.
    PerchedOnShade,
    /// Darting upward after a hand enters the light.
    Shooed,
    /// Crossing the dark unseen between lamp and controller (not drawn).
    FlyingUnseen,
    /// Resting flat on the wall near midnight.
    RestingFlat,
}

/// Per-frame inputs driving [`UnseenMoth::step`] and [`UnseenMoth::render`].
#[derive(Debug, Clone, Copy)]
pub struct MothInput<'a> {
    /// Scan fields supplying clutter mask and reach fade.
    pub fields: &'a RoomFields,
    /// People/hand mask (`> 0` where occupied).
    pub people: &'a Gray,
    /// Frame delta time in seconds.
    pub dt: f32,
    /// Music energy (`0.0..=1.0`) quickening wingbeats gently.
    pub music_energy: f32,
    /// Local hour (`0.0..24.0`), used for midnight rest.
    pub local_hour: Option<f32>,
    /// Controller position in normalized frame coordinates (`0..=1`), if present.
    pub controller_pos: Option<[f32; 2]>,
    /// True while the controller trigger holds its brighter light on.
    pub trigger_held: bool,
    /// Master show visibility flag (`false` fades out over 2 s).
    pub visible: bool,
}

#[derive(Debug, Clone, Copy)]
struct Moth {
    orbit_angle: f32,
    depth_phase: f32,
    flap_phase: f32,
    behavior: MothBehavior,
    state_timer: f32,
    flight_progress: f32,
    flight_duration: f32,
    target: LightTarget,
    last_crossing_time: f32,
    in_core: bool,
}

impl Moth {
    const fn seeded(index: usize) -> Self {
        let f = index as f32;
        Self {
            orbit_angle: f * 1.37,
            depth_phase: f * 1.91,
            flap_phase: f * 0.83,
            behavior: MothBehavior::Circling,
            state_timer: 0.0,
            flight_progress: 0.0,
            flight_duration: 1.5,
            target: LightTarget::Lamp,
            last_crossing_time: -10.0,
            in_core: false,
        }
    }
}

/// Fixed-size runtime state for The Moth You Never See.
#[derive(Debug, Clone)]
pub struct UnseenMoth {
    config: UnseenMothConfig,
    moths: [Moth; MAX_MOTHS],
    active: bool,
    fade: f32,
    lamp_pool_mix: f32,
    controller_pool_mix: f32,
    last_controller_pos: [f32; 2],
    clock: f32,
    crossing_count: u32,
}

impl UnseenMoth {
    /// Creates a new effect instance with the provided configuration.
    #[must_use]
    pub fn new(config: UnseenMothConfig) -> Self {
        Self {
            config: config.sanitised(),
            moths: [
                Moth::seeded(0),
                Moth::seeded(1),
                Moth::seeded(2),
                Moth::seeded(3),
                Moth::seeded(4),
            ],
            active: true,
            fade: 0.0,
            lamp_pool_mix: 1.0,
            controller_pool_mix: 0.0,
            last_controller_pos: [0.5, 0.5],
            clock: 0.0,
            crossing_count: 0,
        }
    }

    /// Updates configuration cleanly while preserving running moth motion.
    pub fn set_config(&mut self, config: UnseenMothConfig) {
        self.config = config.sanitised();
    }

    /// Returns the active sanitized configuration.
    #[must_use]
    pub const fn config(&self) -> UnseenMothConfig {
        self.config
    }

    /// True while the effect is enabled (cleared immediately by [`Self::cut_black`]).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Current global fade envelope (`0.0..=1.0`).
    #[must_use]
    pub const fn fade(&self) -> f32 {
        self.fade
    }

    /// Current lamp pool multiplier (`0.0..=1.0`, dims over 2 s when moth departs).
    #[must_use]
    pub const fn lamp_pool_mix(&self) -> f32 {
        self.lamp_pool_mix
    }

    /// Current controller pool multiplier (`0.0..=1.0`).
    #[must_use]
    pub const fn controller_pool_mix(&self) -> f32 {
        self.controller_pool_mix
    }

    /// Total rate-limited pool crossings recorded since creation.
    #[must_use]
    pub const fn crossing_count(&self) -> u32 {
        self.crossing_count
    }

    /// Current behavior of moth `index` (clamped inside active range).
    #[must_use]
    pub fn moth_behavior(&self, index: usize) -> Option<MothBehavior> {
        (index < self.config.moth_count).then_some(self.moths[index].behavior)
    }

    /// Current target light of moth `index`.
    #[must_use]
    pub fn moth_target(&self, index: usize) -> Option<LightTarget> {
        (index < self.config.moth_count).then_some(self.moths[index].target)
    }

    /// Immediately cuts output to true black and sets `active = false`.
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
    }

    /// Restores active output so the effect fades smoothly back in over [`FADE_SECS`].
    pub fn resume(&mut self) {
        self.active = true;
    }

    /// Advances simulation by one frame with zero heap allocations.
    pub fn step(&mut self, input: &MothInput<'_>) {
        let dt = if input.dt.is_finite() {
            input.dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let target_fade = if self.active && input.visible && self.config.lamp_pos.is_some() {
            1.0
        } else {
            0.0
        };
        self.fade = step_linear(self.fade, target_fade, dt / FADE_SECS);
        if !self.active || dt <= 0.0 {
            return;
        }
        self.clock += dt;

        let Some(lamp_norm) = self.config.lamp_pos else {
            return;
        };
        let ctrl_active = input.trigger_held
            && input
                .controller_pos
                .is_some_and(|p| p[0].is_finite() && p[1].is_finite());
        if let Some(p) = input
            .controller_pos
            .filter(|p| p[0].is_finite() && p[1].is_finite())
        {
            self.last_controller_pos = [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)];
        }
        let desired_target = if ctrl_active {
            LightTarget::Controller
        } else {
            LightTarget::Lamp
        };

        let is_midnight_rest = self.config.use_night_rest
            && input
                .local_hour
                .is_some_and(|h| h.is_finite() && !(5.0..23.5).contains(&h.rem_euclid(24.0)));
        let music = if input.music_energy.is_finite() {
            input.music_energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let hand_at_lamp = person_near_norm(input.people, lamp_norm, self.config.glow_radius * 0.5);
        let dist = hypot2(lamp_norm, self.last_controller_pos);
        let flight_secs = (0.8 + dist * 2.2).clamp(0.8, 3.0);
        let count = self.config.moth_count;

        for idx in 0..count {
            self.step_one_moth(
                idx,
                dt,
                music,
                desired_target,
                is_midnight_rest,
                hand_at_lamp,
                flight_secs,
            );
        }

        let any_at_lamp = (0..count).any(|i| {
            self.moths[i].target == LightTarget::Lamp
                && self.moths[i].behavior != MothBehavior::FlyingUnseen
        });
        let any_at_ctrl = ctrl_active
            || (0..count).any(|i| {
                self.moths[i].target == LightTarget::Controller
                    && self.moths[i].behavior != MothBehavior::FlyingUnseen
            });
        // Lamp dims smoothly over 2 s once moths leave for the controller.
        self.lamp_pool_mix = step_linear(
            self.lamp_pool_mix,
            if any_at_lamp { 1.0 } else { 0.0 },
            dt / FADE_SECS,
        );
        self.controller_pool_mix = step_linear(
            self.controller_pool_mix,
            if any_at_ctrl { 1.0 } else { 0.0 },
            dt / FADE_SECS,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_one_moth(
        &mut self,
        idx: usize,
        dt: f32,
        music: f32,
        desired_target: LightTarget,
        midnight_rest: bool,
        hand_at_lamp: bool,
        flight_secs: f32,
    ) {
        let rest = self.config.restlessness;
        let m = &mut self.moths[idx];
        m.state_timer += dt;

        if m.target != desired_target && m.behavior != MothBehavior::FlyingUnseen {
            m.behavior = MothBehavior::FlyingUnseen;
            m.target = desired_target;
            m.flight_progress = 0.0;
            m.flight_duration = flight_secs;
            m.state_timer = 0.0;
            return;
        }

        if m.behavior == MothBehavior::FlyingUnseen {
            m.flight_progress += dt / m.flight_duration.max(0.2);
            if m.flight_progress >= 1.0 {
                m.behavior = MothBehavior::Circling;
                m.state_timer = 0.0;
            }
            return;
        }

        if hand_at_lamp && m.target == LightTarget::Lamp && m.behavior != MothBehavior::Shooed {
            m.behavior = MothBehavior::Shooed;
            m.state_timer = 0.0;
            return;
        }

        if midnight_rest && m.behavior != MothBehavior::Shooed {
            m.behavior = MothBehavior::RestingFlat;
            m.flap_phase = 0.0;
            return;
        }

        match m.behavior {
            MothBehavior::Shooed => {
                m.orbit_angle = (m.orbit_angle + dt * 2.2).rem_euclid(TAU);
                if m.state_timer >= 1.6 {
                    m.behavior = MothBehavior::Circling;
                    m.state_timer = 0.0;
                }
            }
            MothBehavior::PerchedOnShade => {
                m.orbit_angle = (m.orbit_angle + dt * 0.22).rem_euclid(TAU);
                m.flap_phase = (m.flap_phase + dt * 0.4).rem_euclid(TAU);
                if m.state_timer >= 5.0 || music > 0.65 {
                    m.behavior = MothBehavior::Circling;
                    m.state_timer = 0.0;
                }
            }
            MothBehavior::RestingFlat => {
                m.behavior = MothBehavior::Circling;
                m.state_timer = 0.0;
            }
            MothBehavior::Circling => {
                // Keep crossings safely under 3 Hz at maximum restlessness and music.
                let angular_speed = (0.55 + rest * 1.15 + music * 0.45).min(2.6);
                let flap_hz = (0.85 + rest * 0.85 + music * 0.70).min(MAX_FLAP_HZ);
                m.orbit_angle = (m.orbit_angle + dt * angular_speed).rem_euclid(TAU);
                m.depth_phase = (m.depth_phase + dt * (0.28 + rest * 0.35)).rem_euclid(TAU);
                m.flap_phase = (m.flap_phase + dt * flap_hz * TAU).rem_euclid(TAU);

                let in_core = m.orbit_angle.cos().abs() < 0.35 && m.orbit_angle.sin() > -0.2;
                if in_core
                    && !m.in_core
                    && self.clock - m.last_crossing_time >= MIN_CROSSING_INTERVAL_SECS
                {
                    self.crossing_count = self.crossing_count.saturating_add(1);
                    m.last_crossing_time = self.clock;
                }
                m.in_core = in_core;

                if m.state_timer > 14.0 && rest < 0.75 && music < 0.35 {
                    m.behavior = MothBehavior::PerchedOnShade;
                    m.state_timer = 0.0;
                }
            }
            MothBehavior::FlyingUnseen => {}
        }
    }

    /// Renders the warm light pool and moth shadows into `out` with zero heap allocations.
    pub fn render(&self, input: &MothInput<'_>, out: &mut Rgba) {
        let n = out.width as usize * out.height as usize;
        if out.data.len() != n * 4 || n == 0 {
            return;
        }
        out.data.fill(0);
        if !self.active || self.fade <= 1e-4 || !self.config.projector_owner {
            return;
        }
        let Some(lamp_norm) = self.config.lamp_pos else {
            return;
        };
        let (w, h) = (out.width, out.height);
        let wf = w as f32;
        let hf = h as f32;
        let pool_r = (self.config.glow_radius * wf).max(8.0);
        let peak = self.config.peak_cap() * self.fade;
        let lamp_px = [lamp_norm[0] * wf, lamp_norm[1] * hf];
        let ctrl_px = [
            self.last_controller_pos[0] * wf,
            self.last_controller_pos[1] * hf,
        ];
        let has_people = input.people.width == w && input.people.height == h;

        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                if has_people && input.people.get(x, y) > 0 {
                    continue;
                }
                let px = [x as f32 + 0.5, y as f32 + 0.5];
                let d_lamp = hypot2(px, lamp_px) / pool_r;
                let g_lamp = radial_pool(d_lamp) * self.lamp_pool_mix;
                let d_ctrl = hypot2(px, ctrl_px) / pool_r;
                let g_ctrl = radial_pool(d_ctrl) * self.controller_pool_mix;
                let base_glow = (g_lamp + g_ctrl).clamp(0.0, 1.0);
                if base_glow <= 1e-4 {
                    continue;
                }

                let raw_loss = self.shadow_atten_at(px, lamp_px, ctrl_px, pool_r);
                let capped_loss = raw_loss.clamp(0.0, MAX_SHADOW_LOSS_SHARE);

                let lum =
                    (base_glow * (1.0 - capped_loss) * peak).clamp(0.0, self.config.peak_cap());
                if lum <= 1e-4 {
                    continue;
                }
                let idx = (y as usize * w as usize + x as usize) * 4;
                out.data[idx] = (WARM_LAMP_RGB[0] * lum * 255.0).round() as u8;
                out.data[idx + 1] = (WARM_LAMP_RGB[1] * lum * 255.0).round() as u8;
                out.data[idx + 2] = (WARM_LAMP_RGB[2] * lum * 255.0).round() as u8;
                out.data[idx + 3] = (lum * 255.0).round().clamp(1.0, 255.0) as u8;
            }
        }

        apply_clutter_mask(out, input.fields, self.config.respect_clutter);
        input.fields.reach.fade_rgba(&mut out.data);
        for px in out.data.chunks_exact_mut(4) {
            if px[3] == 0 {
                px.fill(0);
            }
        }
    }

    fn shadow_atten_at(
        &self,
        px: [f32; 2],
        lamp_px: [f32; 2],
        ctrl_px: [f32; 2],
        pool_r: f32,
    ) -> f32 {
        let mut atten = 0.0_f32;
        for idx in 0..self.config.moth_count {
            let m = self.moths[idx];
            if m.behavior == MothBehavior::FlyingUnseen {
                continue;
            }
            let center = match m.target {
                LightTarget::Lamp => lamp_px,
                LightTarget::Controller => ctrl_px,
            };
            let (moth_px, geom, wing_fold) = moth_wall_pose(&m, center, pool_r);
            let s = moth_silhouette_mask(px, moth_px, m.orbit_angle + PI * 0.5, geom, wing_fold);
            // Closer to the wall is darker & sharper; closer to the bulb is softer & fainter.
            let depth_darkness = (0.34 / geom.scale.max(1.0)).clamp(0.10, MAX_SHADOW_LOSS_SHARE);
            atten = (atten + s * depth_darkness).min(MAX_SHADOW_LOSS_SHARE);
        }
        atten
    }
}

fn moth_wall_pose(m: &Moth, center: [f32; 2], pool_r: f32) -> ([f32; 2], ShadowGeometry, f32) {
    let base_span = (pool_r * 0.14).max(4.0);
    let bulb_radius = (pool_r * 0.09).max(2.0);
    match m.behavior {
        MothBehavior::PerchedOnShade => {
            let r = pool_r * 0.18;
            let pos = [
                center[0] + m.orbit_angle.cos() * r,
                center[1] + m.orbit_angle.sin() * r,
            ];
            let geom = shadow_geometry(BULB_DEPTH, 0.04, base_span * 0.55, bulb_radius);
            (pos, geom, 0.85)
        }
        MothBehavior::RestingFlat => {
            let r = pool_r * 0.52;
            let pos = [
                center[0] + m.orbit_angle.cos() * r,
                center[1] + m.orbit_angle.sin() * r,
            ];
            let geom = shadow_geometry(BULB_DEPTH, 0.02, base_span * 0.72, bulb_radius);
            (pos, geom, 1.0)
        }
        MothBehavior::Shooed => {
            let z = 0.62;
            let r = pool_r * 0.65;
            let pos = [center[0] + m.orbit_angle.cos() * r, center[1] - r * 0.6];
            let geom = shadow_geometry(BULB_DEPTH, z, base_span, bulb_radius);
            let fold = 0.45 + 0.55 * m.flap_phase.cos().abs();
            (pos, geom, fold)
        }
        MothBehavior::Circling | MothBehavior::FlyingUnseen => {
            let z = 0.18 + 0.50 * (0.5 + 0.5 * m.depth_phase.sin());
            let geom = shadow_geometry(BULB_DEPTH, z, base_span, bulb_radius);
            let r = pool_r * (0.28 + 0.22 * (m.depth_phase * 0.5).cos().abs());
            let pos = [
                center[0] + m.orbit_angle.cos() * r,
                center[1] + m.orbit_angle.sin() * r * 0.72,
            ];
            let fold = 0.40 + 0.60 * m.flap_phase.cos().abs();
            (pos, geom, fold)
        }
    }
}

fn moth_silhouette_mask(
    px: [f32; 2],
    moth_px: [f32; 2],
    heading: f32,
    geom: ShadowGeometry,
    wing_fold: f32,
) -> f32 {
    let dx = px[0] - moth_px[0];
    let dy = px[1] - moth_px[1];
    let c = heading.cos();
    let s = heading.sin();
    let lx = dx * c + dy * s;
    let ly = -dx * s + dy * c;

    let wing_w = (geom.projected_span_px * 0.5 * wing_fold.clamp(0.25, 1.0)).max(2.0);
    let wing_h = (geom.projected_span_px * 0.30).max(1.5);
    let soft = geom.penumbra_px.max(1.2);

    // Two rounded paired wing lobes on either side of a slim body.
    let left_d = ((lx + wing_w * 0.58) / wing_w).hypot((ly + wing_h * 0.12) / wing_h) - 0.56;
    let right_d = ((lx - wing_w * 0.58) / wing_w).hypot((ly + wing_h * 0.12) / wing_h) - 0.56;
    let body_d = (lx / (geom.projected_span_px * 0.12).max(1.0)).hypot(ly / (wing_h * 1.15)) - 0.55;
    let d = left_d.min(right_d).min(body_d) * wing_w;
    if d <= 0.0 {
        1.0
    } else {
        (1.0 - d / soft).clamp(0.0, 1.0)
    }
}

fn radial_pool(norm_dist: f32) -> f32 {
    if norm_dist >= 1.0 || !norm_dist.is_finite() {
        return 0.0;
    }
    let x = 1.0 - norm_dist.max(0.0);
    x * x * (3.0 - 2.0 * x)
}

fn step_linear(cur: f32, target: f32, max_delta: f32) -> f32 {
    let diff = target - cur;
    if diff.abs() <= max_delta {
        target
    } else {
        cur + diff.signum() * max_delta
    }
}

fn hypot2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn person_near_norm(people: &Gray, center_norm: [f32; 2], radius_norm: f32) -> bool {
    if people.width == 0 || people.height == 0 || !people.is_consistent() {
        return false;
    }
    let cx = (center_norm[0] * people.width as f32) as i32;
    let cy = (center_norm[1] * people.height as f32) as i32;
    let rx = (radius_norm * people.width as f32).round() as i32;
    let ry = (radius_norm * people.height as f32).round() as i32;
    let step = (rx.max(ry) / 8).max(1);
    let mut y = (cy - ry).max(0);
    let y_end = (cy + ry).min(people.height as i32 - 1);
    let x_start = (cx - rx).max(0);
    let x_end = (cx + rx).min(people.width as i32 - 1);
    while y <= y_end {
        let mut x = x_start;
        while x <= x_end {
            if people.get(x as u32, y as u32) > 0 {
                return true;
            }
            x += step;
        }
        y += step;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fx::nature::fixture;

    fn test_fields(w: u32, h: u32) -> RoomFields {
        fixture::fields((w, h), None, None, None, &[])
    }

    fn base_input<'a>(fields: &'a RoomFields, people: &'a Gray, dt: f32) -> MothInput<'a> {
        MothInput {
            fields,
            people,
            dt,
            music_energy: 0.0,
            local_hour: Some(21.0),
            controller_pos: None,
            trigger_held: false,
            visible: true,
        }
    }

    fn run_frames(fx: &mut UnseenMoth, fields: &RoomFields, people: &Gray, count: usize, dt: f32) {
        let input = base_input(fields, people, dt);
        for _ in 0..count {
            fx.step(&input);
        }
    }

    #[test]
    fn geometry_matches_perspective_at_five_distances() {
        let (mut prev_s, mut prev_p, mut prev_v) = (0.0, 0.0, 0.0);
        for z in [0.1, 0.25, 0.45, 0.65, 0.8] {
            let g = shadow_geometry(BULB_DEPTH, z, 20.0, 10.0);
            assert!((g.scale - BULB_DEPTH / (BULB_DEPTH - z)).abs() < 1e-5);
            assert!(
                g.projected_span_px > prev_s && g.penumbra_px > prev_p && g.speed_mult > prev_v
            );
            (prev_s, prev_p, prev_v) = (g.projected_span_px, g.penumbra_px, g.speed_mult);
        }
    }

    #[test]
    fn unpinned_draws_nothing_and_prompts_clearly() {
        assert_eq!(
            UnseenMothConfig::pin_prompt(true),
            "Click your lamp in the picture."
        );
        assert_eq!(
            UnseenMothConfig::pin_prompt(false),
            "Click where your lamp is on the canvas."
        );
        assert_eq!(
            REAL_LAMP_OFF_NOTE,
            "Leave the real lamp off. lumap makes its glow."
        );
        let (fields, people) = (test_fields(64, 48), Gray::new(64, 48));
        let mut fx = UnseenMoth::new(UnseenMothConfig::default());
        run_frames(&mut fx, &fields, &people, 10, 0.25);
        let mut out = Rgba::new(64, 48);
        fx.render(&base_input(&fields, &people, 0.25), &mut out);
        assert!(out.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn shadow_never_exceeds_one_third_of_pool_and_peak_is_capped() {
        let (fields, people) = (test_fields(96, 72), Gray::new(96, 72));
        let mut fx = UnseenMoth::new(UnseenMothConfig {
            lamp_pos: Some([0.5, 0.5]),
            moth_count: MAX_MOTHS,
            glow_radius: 0.35,
            restlessness: 1.0,
            pale_wall: true,
            ..UnseenMothConfig::default()
        });
        run_frames(&mut fx, &fields, &people, 12, 0.25);
        let mut input = base_input(&fields, &people, 0.05);
        input.music_energy = 1.0;
        let mut out = Rgba::new(96, 72);
        fx.render(&input, &mut out);
        let max_rgb = out
            .data
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .max()
            .unwrap_or(0);
        assert!(max_rgb <= (PALE_WALL_CAP * 255.0).round() as u8 + 1);
        assert!(
            fx.shadow_atten_at([48.0, 36.0], [48.0, 36.0], [48.0, 36.0], 32.0)
                <= MAX_SHADOW_LOSS_SHARE + 1e-6
        );
    }

    #[test]
    fn crossings_stay_strictly_under_three_hz_at_max_restlessness_and_music() {
        let (fields, people) = (test_fields(64, 48), Gray::new(64, 48));
        let mut fx = UnseenMoth::new(UnseenMothConfig {
            lamp_pos: Some([0.5, 0.5]),
            moth_count: 1,
            restlessness: 1.0,
            ..UnseenMothConfig::default()
        });
        let mut input = base_input(&fields, &people, 0.05);
        input.music_energy = 1.0;
        for _ in 0..200 {
            fx.step(&input);
        }
        assert!(
            (fx.crossing_count() as f32) < 30.0,
            "exceeded 3 Hz: {}",
            fx.crossing_count()
        );
    }

    #[test]
    fn border_people_clutter_stay_zero_and_cut_black_sets_inactive() {
        let mut fields = test_fields(48, 36);
        fields.clutter_keep.data[18 * 48 + 24] = 0.0;
        let mut people = Gray::new(48, 36);
        people.set(20, 18, 255);
        let mut fx = UnseenMoth::new(UnseenMothConfig {
            lamp_pos: Some([0.5, 0.5]),
            ..UnseenMothConfig::default()
        });
        run_frames(&mut fx, &fields, &people, 12, 0.25);
        let input = base_input(&fields, &people, 0.05);
        let mut out = Rgba::new(48, 36);
        fx.render(&input, &mut out);
        for x in 0..48 {
            assert_eq!(out.get(x, 0), [0; 4]);
            assert_eq!(out.get(x, 35), [0; 4]);
        }
        for y in 0..36 {
            assert_eq!(out.get(0, y), [0; 4]);
            assert_eq!(out.get(47, y), [0; 4]);
        }
        assert_eq!(out.get(20, 18), [0; 4]);
        assert_eq!(out.get(24, 18), [0; 4]);
        fx.cut_black();
        assert!(!fx.is_active());
        fx.render(&input, &mut out);
        assert!(out.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn controller_flight_dims_lamp_and_second_projector_does_not_double() {
        let (fields, people) = (test_fields(64, 48), Gray::new(64, 48));
        let mut fx = UnseenMoth::new(UnseenMothConfig {
            lamp_pos: Some([0.25, 0.5]),
            ..UnseenMothConfig::default()
        });
        run_frames(&mut fx, &fields, &people, 10, 0.25);
        let mut fly_in = base_input(&fields, &people, 0.25);
        fly_in.controller_pos = Some([0.8, 0.5]);
        fly_in.trigger_held = true;
        fx.step(&fly_in);
        assert_eq!(fx.moth_behavior(0), Some(MothBehavior::FlyingUnseen));
        assert_eq!(fx.moth_target(0), Some(LightTarget::Controller));
        for _ in 0..12 {
            fx.step(&fly_in);
        }
        assert_eq!(fx.moth_behavior(0), Some(MothBehavior::Circling));
        assert!(fx.lamp_pool_mix() < 0.05 && fx.controller_pool_mix() > 0.95);
        let mut secondary = UnseenMoth::new(UnseenMothConfig {
            lamp_pos: Some([0.25, 0.5]),
            projector_owner: false,
            ..UnseenMothConfig::default()
        });
        run_frames(&mut secondary, &fields, &people, 10, 0.25);
        let mut out = Rgba::new(64, 48);
        secondary.render(&fly_in, &mut out);
        assert!(out.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn midnight_rests_flat_on_wall() {
        let (fields, people) = (test_fields(64, 48), Gray::new(64, 48));
        let mut fx = UnseenMoth::new(UnseenMothConfig {
            lamp_pos: Some([0.5, 0.5]),
            ..UnseenMothConfig::default()
        });
        let mut midnight = base_input(&fields, &people, 0.2);
        midnight.local_hour = Some(0.5);
        fx.step(&midnight);
        assert_eq!(fx.moth_behavior(0), Some(MothBehavior::RestingFlat));
    }
}
