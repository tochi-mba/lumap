//! Shove Up: a row of round little birds perched on a real shelf with no room for the last one.
//!
//! One bird squeezes in at the left end, the shove passes down the row at 100 ms a bird (inside
//! the 80 to 120 ms comic-timing window), and the bird on the far end teeters for half a second
//! before tumbling off, flapping around the shelf, and squeezing back in at the start.
//!
//! Safety and room-effect kit guarantees:
//! - Bird count is fixed (`3..=12`, default `7`) and never drifts over long runs.
//! - Shared 2 s fade-in and fade-out via [`FadeEnvelope`]; [`ShoveUp::cut_black`] sets
//!   `active = false` and clears immediately on blackout.
//! - Beaks hold through fast notes (`BEAK_HOLD_SECS = 0.40`, under 3 cycles/s) and scatters
//!   rate-limit to once every [`SCATTER_COOLDOWN_SECS`] seconds so holding a trigger cannot strobe.
//! - Peak RGB channel is capped at [`MAX_CHANNEL`] (zero pure white `[255, 255, 255]`).
//! - Exact `[0, 0, 0, 0]` on frame borders, keep-dark clutter, people masks, and after
//!   `drive.fields.reach.fade_rgba`.
//! - Zero heap allocations in `step` or `render`.

use super::fx_kit::FadeEnvelope;
use super::nature::{share, Drive};
use crate::image::Rgba;
use crate::room_fields::anchors::Rail;
use crate::room_fields::RoomFields;

/// Fewest birds allowed on the shelf.
pub const MIN_BIRDS: usize = 3;
/// Most birds allowed on the shelf.
pub const MAX_BIRDS: usize = 12;
/// Default bird count matching the Shove Up Library tile.
pub const DEFAULT_BIRDS: usize = 7;
/// Delay between consecutive birds receiving a shove (seconds, inside 80..=120 ms).
pub const SHOVE_DELAY_SECS: f32 = 0.10;
/// How long the end bird teeters before tipping off the shelf (seconds).
pub const TEETER_SECS: f32 = 0.50;
/// Minimum rest between hand or trigger scatters (seconds) to avoid wing strobing.
pub const SCATTER_COOLDOWN_SECS: f32 = 4.0;
/// Minimum time a beak holds its open or closed state (seconds, <= 2.5 cycles/s < 3 Hz).
pub const BEAK_HOLD_SECS: f32 = 0.40;
/// Maximum RGB channel emitted by any pixel so phone/wall highlights never clip to pure white.
pub const MAX_CHANNEL: u8 = 235;
/// Maximum frequency-band count supported for per-bird singing.
pub const MAX_BANDS: usize = 16;

/// Soft warm-to-cool body palette, all strictly below [`MAX_CHANNEL`].
const BODY_PALETTE: [[u8; 3]; 6] = [
    [198, 128, 92],
    [118, 158, 178],
    [186, 162, 102],
    [138, 168, 124],
    [176, 118, 134],
    [126, 136, 178],
];

/// User-facing settings for Shove Up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoveUpSettings {
    /// Number of birds on the shelf (`3..=12`).
    pub bird_count: usize,
    /// Calm (`0.0`) to pushy (`1.0`). Controls how often shoves start.
    pub temper: f32,
    /// How strongly birds sing with music (`0.0` off to `1.0` full).
    pub sings_with_music: f32,
    /// Optional index into level shelf rails; `None` picks the longest level rail.
    pub shelf_index: Option<usize>,
    /// Dusk tuck-in factor (`0.0` awake, `1.0` heads tucked asleep).
    pub dusk_amount: f32,
}

impl Default for ShoveUpSettings {
    fn default() -> Self {
        Self {
            bird_count: DEFAULT_BIRDS,
            temper: 0.5,
            sings_with_music: 0.7,
            shelf_index: None,
            dusk_amount: 0.0,
        }
    }
}

/// Behavioural state of one bird in the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BirdState {
    /// Sitting quietly on the shelf.
    Perched,
    /// Nudged sideways by the neighbour on its left.
    Shoved,
    /// Tipping off the far end of the shelf before falling.
    Teetering,
    /// Falling and flapping down past the shelf edge.
    Falling,
    /// Flying back around to squeeze in at the left end.
    Returning,
    /// Startled upward by a trigger or close hand.
    Scattering,
    /// Head tucked down asleep at dusk.
    Tucked,
}

/// Per-bird simulation state (pre-allocated in a fixed-capacity buffer).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bird {
    /// Slot index from left (`0`) to right (`count - 1`).
    pub slot: usize,
    /// Current screen-space position (pixel centres).
    pub pos: [f32; 2],
    /// Current body radius in source pixels.
    pub radius: f32,
    /// Current state in the shove/fall/scatter cycle.
    pub state: BirdState,
    /// Countdown timer for the current state transition (seconds).
    pub state_timer: f32,
    /// Progress along a falling, returning, or scattering arc (`0.0..=1.0`).
    pub flight_t: f32,
    /// Current tilt angle in radians (used for teetering and tumbling).
    pub tilt: f32,
    /// Whether the beak is currently open.
    pub beak_open: bool,
    /// Cooldown preventing beak changes faster than [`BEAK_HOLD_SECS`].
    pub beak_cooldown: f32,
    /// Horizontal look direction toward a nearby person (`-1.0..=1.0`).
    pub look_x: f32,
    /// Palette index for this bird's feathers.
    pub color_idx: usize,
}

/// Fixed-size simulation and renderer for Shove Up.
#[derive(Debug, Clone)]
pub struct ShoveUp {
    size: (u32, u32),
    settings: ShoveUpSettings,
    active: bool,
    envelope: FadeEnvelope,
    shelf: Rail,
    birds: Vec<Bird>,
    shove_wave_active: bool,
    shove_next_slot: usize,
    shove_wave_timer: f32,
    shove_cooldown: f32,
    scatter_cooldown: f32,
    elapsed_secs: f32,
    fall_count: u64,
    shove_count: u64,
    scatter_count: u64,
}

impl ShoveUp {
    /// Builds a new Shove Up simulation sized for `(width, height)` using `fields` to pick a
    /// level shelf (or the top edge of the frame when no level rail exists).
    #[must_use]
    pub fn new(size: (u32, u32), fields: &RoomFields, settings: ShoveUpSettings) -> Self {
        let clamped = ShoveUpSettings {
            bird_count: settings.bird_count.clamp(MIN_BIRDS, MAX_BIRDS),
            temper: share(settings.temper),
            sings_with_music: share(settings.sings_with_music),
            shelf_index: settings.shelf_index,
            dusk_amount: share(settings.dusk_amount),
        };
        let shelf = pick_shelf_rail(size, fields, clamped.shelf_index);
        let mut birds = Vec::with_capacity(MAX_BIRDS);
        init_birds(&mut birds, size, shelf, clamped.bird_count);
        Self {
            size,
            settings: clamped,
            active: true,
            envelope: FadeEnvelope::new(),
            shelf,
            birds,
            shove_wave_active: false,
            shove_next_slot: 0,
            shove_wave_timer: 0.0,
            shove_cooldown: 1.2,
            scatter_cooldown: 0.0,
            elapsed_secs: 0.0,
            fall_count: 0,
            shove_count: 0,
            scatter_count: 0,
        }
    }

    /// Enables or disables the effect (drives the shared 2 s fade-in and fade-out).
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.envelope.set_active(active);
    }

    /// Whether the effect is currently targeted on.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Whether the effect is turned off and completely dark.
    #[must_use]
    pub fn is_dark(&self) -> bool {
        !self.active && self.envelope.is_dark()
    }

    /// Instant blackout bypass: sets `active = false` and drops the fade envelope to zero.
    pub fn cut_black(&mut self) {
        self.active = false;
        self.envelope.cut_black();
    }

    /// Current active bird count (always equal to `settings.bird_count`).
    #[must_use]
    pub fn bird_count(&self) -> usize {
        self.birds.len()
    }

    /// Read-only view of the active shelf rail.
    #[must_use]
    pub const fn shelf_rail(&self) -> Rail {
        self.shelf
    }

    /// Current settings.
    #[must_use]
    pub const fn settings(&self) -> ShoveUpSettings {
        self.settings
    }

    /// Updates settings without changing allocated buffer capacity.
    pub fn set_settings(&mut self, fields: &RoomFields, settings: ShoveUpSettings) {
        let count = settings.bird_count.clamp(MIN_BIRDS, MAX_BIRDS);
        let shelf_changed = settings.shelf_index != self.settings.shelf_index;
        let count_changed = count != self.settings.bird_count;
        self.settings = ShoveUpSettings {
            bird_count: count,
            temper: share(settings.temper),
            sings_with_music: share(settings.sings_with_music),
            shelf_index: settings.shelf_index,
            dusk_amount: share(settings.dusk_amount),
        };
        if shelf_changed {
            self.shelf = pick_shelf_rail(self.size, fields, self.settings.shelf_index);
        }
        if shelf_changed || count_changed {
            init_birds(&mut self.birds, self.size, self.shelf, count);
            self.shove_wave_active = false;
            self.shove_next_slot = 0;
        }
    }

    /// Read-only view of the birds.
    #[must_use]
    pub fn birds(&self) -> &[Bird] {
        &self.birds
    }

    /// Total number of completed tip-off falls.
    #[must_use]
    pub const fn fall_count(&self) -> u64 {
        self.fall_count
    }

    /// Total number of shove impulses propagated down the row.
    #[must_use]
    pub const fn shove_count(&self) -> u64 {
        self.shove_count
    }

    /// Total number of scatter events triggered.
    #[must_use]
    pub const fn scatter_count(&self) -> u64 {
        self.scatter_count
    }

    /// Advances the simulation by `dt` seconds with no external frequency-band slice (birds
    /// sing together using `drive.audio`).
    pub fn step(&mut self, dt: f32, drive: &Drive<'_>) {
        self.step_with_bands(dt, drive, None);
    }

    /// Advances the simulation by `dt` seconds. When `bands` is `Some`, each bird maps to its
    /// own slice of up to 16 bands (low on the left, high on the right); when `None`, they all
    /// sing together from `drive.audio`.
    pub fn step_with_bands(&mut self, dt: f32, drive: &Drive<'_>, bands: Option<&[f32]>) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let _ = self.envelope.step(dt, self.active);
        if dt <= 0.0 || self.is_dark() {
            return;
        }
        self.elapsed_secs += dt;
        self.scatter_cooldown = (self.scatter_cooldown - dt).max(0.0);

        if drive.trigger > 0.5 && self.scatter_cooldown <= 0.0 && self.settings.dusk_amount < 0.8 {
            self.trigger_scatter();
        }

        self.step_shove_wave(dt);
        self.step_birds(dt, drive, bands);
    }

    fn trigger_scatter(&mut self) {
        self.scatter_cooldown = SCATTER_COOLDOWN_SECS;
        self.scatter_count += 1;
        self.shove_wave_active = false;
        for bird in &mut self.birds {
            bird.state = BirdState::Scattering;
            bird.flight_t = 0.0;
            bird.state_timer = 1.4;
        }
    }

    fn step_shove_wave(&mut self, dt: f32) {
        if self.settings.dusk_amount >= 0.8 {
            self.shove_wave_active = false;
            return;
        }
        if !self.shove_wave_active {
            self.shove_cooldown -= dt;
            if self.shove_cooldown <= 0.0 {
                self.shove_wave_active = true;
                self.shove_next_slot = 0;
                self.shove_wave_timer = 0.0;
                let base_wait = 3.5 - 2.2 * self.settings.temper;
                self.shove_cooldown = base_wait.max(1.1);
            }
            return;
        }
        self.shove_wave_timer -= dt;
        if self.shove_wave_timer > 0.0 {
            return;
        }
        let n = self.birds.len();
        if self.shove_next_slot < n {
            let slot = self.shove_next_slot;
            if self.birds[slot].state == BirdState::Perched {
                self.shove_count += 1;
                if slot + 1 == n {
                    self.birds[slot].state = BirdState::Teetering;
                    self.birds[slot].state_timer = TEETER_SECS;
                } else {
                    self.birds[slot].state = BirdState::Shoved;
                    self.birds[slot].state_timer = SHOVE_DELAY_SECS * 1.5;
                }
            }
            self.shove_next_slot += 1;
            self.shove_wave_timer = SHOVE_DELAY_SECS;
        } else {
            self.shove_wave_active = false;
        }
    }

    fn step_birds(&mut self, dt: f32, drive: &Drive<'_>, bands: Option<&[f32]>) {
        let count = self.birds.len();
        let look_bias = find_people_bias(drive, self.shelf);
        let h = self.size.1.max(1) as f32;
        let dusk = self.settings.dusk_amount;

        for idx in 0..count {
            let target = perch_pos(self.shelf, idx, count, self.birds[idx].radius);
            let bird = &mut self.birds[idx];
            bird.look_x += (look_bias - bird.look_x) * (dt * 6.0).min(1.0);

            let want_open = wants_beak_open(
                idx,
                count,
                drive.audio,
                self.settings.sings_with_music,
                bands,
                dusk,
            );
            bird.beak_cooldown = (bird.beak_cooldown - dt).max(0.0);
            if bird.beak_cooldown <= 0.0 && want_open != bird.beak_open {
                bird.beak_open = want_open;
                bird.beak_cooldown = BEAK_HOLD_SECS;
            }

            match bird.state {
                BirdState::Perched | BirdState::Tucked => {
                    bird.pos[0] += (target[0] - bird.pos[0]) * (dt * 8.0).min(1.0);
                    bird.pos[1] += (target[1] - bird.pos[1]) * (dt * 8.0).min(1.0);
                    bird.tilt *= (1.0 - dt * 6.0).clamp(0.0, 1.0);
                    let wake_threshold = 0.72 - 0.15 * (idx as f32 / count.max(1) as f32);
                    bird.state = if dusk >= wake_threshold {
                        BirdState::Tucked
                    } else {
                        BirdState::Perched
                    };
                }
                BirdState::Shoved => {
                    bird.state_timer -= dt;
                    bird.pos[0] +=
                        (target[0] + bird.radius * 0.28 - bird.pos[0]) * (dt * 14.0).min(1.0);
                    bird.pos[1] += (target[1] - bird.pos[1]) * (dt * 10.0).min(1.0);
                    bird.tilt = 0.18;
                    if bird.state_timer <= 0.0 {
                        bird.state = BirdState::Perched;
                    }
                }
                BirdState::Teetering => {
                    bird.state_timer -= dt;
                    let phase = (1.0 - (bird.state_timer / TEETER_SECS).clamp(0.0, 1.0))
                        * std::f32::consts::PI;
                    bird.tilt = 0.25 + 0.45 * phase.sin();
                    bird.pos[0] = target[0] + bird.radius * 0.35;
                    bird.pos[1] = target[1] - bird.radius * 0.08 * phase.sin();
                    if bird.state_timer <= 0.0 {
                        bird.state = BirdState::Falling;
                        bird.flight_t = 0.0;
                        self.fall_count += 1;
                    }
                }
                BirdState::Falling => {
                    bird.flight_t += dt * 1.1;
                    let t = bird.flight_t.clamp(0.0, 1.0);
                    bird.pos[0] = target[0] + bird.radius * (0.4 + 0.9 * t);
                    bird.pos[1] = target[1] + (h * 0.25).min(60.0) * t * t;
                    bird.tilt = 0.6 + 0.8 * t;
                    if bird.flight_t >= 1.0 {
                        bird.state = BirdState::Returning;
                        bird.flight_t = 0.0;
                    }
                }
                BirdState::Returning => {
                    bird.flight_t += dt * 0.75;
                    let t = bird.flight_t.clamp(0.0, 1.0);
                    let start = perch_pos(self.shelf, 0, count, bird.radius);
                    let arc_lift = (h * 0.28).min(55.0) * (t * std::f32::consts::PI).sin();
                    bird.pos[0] = target[0] + (start[0] - target[0]) * t;
                    bird.pos[1] = target[1] + (start[1] - target[1]) * t - arc_lift;
                    bird.tilt = (1.0 - t) * 0.4;
                    if bird.flight_t >= 1.0 {
                        bird.state = BirdState::Perched;
                        bird.tilt = 0.0;
                    }
                }
                BirdState::Scattering => {
                    bird.flight_t += dt * 0.7;
                    let t = bird.flight_t.clamp(0.0, 1.0);
                    let lift = (h * 0.30).min(52.0) * (t * std::f32::consts::PI).sin();
                    bird.pos[0] = target[0]
                        + (idx as f32 - count as f32 * 0.5)
                            * 3.0
                            * (t * std::f32::consts::PI).sin();
                    bird.pos[1] = target[1] - lift;
                    bird.tilt = 0.25 * (t * std::f32::consts::TAU).sin();
                    if bird.flight_t >= 1.0 {
                        bird.state = BirdState::Perched;
                        bird.tilt = 0.0;
                    }
                }
            }
        }
    }

    /// Renders the birds into `out` with zero heap allocations when `out` matches `self.size`.
    ///
    /// Clears border, keep-dark clutter, and people pixels to exact `[0, 0, 0, 0]`, caps peak
    /// RGB at [`MAX_CHANNEL`], applies the 2 s [`FadeEnvelope`], and finishes with
    /// `drive.fields.reach.fade_rgba`.
    pub fn render(&self, out: &mut Rgba, drive: &Drive<'_>) {
        let (w, h) = (self.size.0, self.size.1);
        let expected = w as usize * h as usize * 4;
        if out.width != w || out.height != h || out.data.len() != expected {
            return;
        }
        out.data.fill(0);
        let env = share(self.envelope.level());
        if env <= 0.0 || !self.active && self.envelope.is_dark() {
            return;
        }

        let dusk_dim = 1.0 - 0.55 * share(self.settings.dusk_amount);
        let strength = (0.45 + 0.55 * drive.strength()) * env * dusk_dim;

        for bird in &self.birds {
            draw_bird(out, bird, strength);
        }

        mask_and_cap(out, drive);
    }
}

fn pick_shelf_rail(size: (u32, u32), fields: &RoomFields, shelf_index: Option<usize>) -> Rail {
    let mut best: Option<Rail> = None;
    let mut level_idx = 0_usize;
    for rail in fields
        .anchors
        .ledges
        .iter()
        .chain(fields.anchors.lips.iter())
    {
        if !rail.is_level() || rail.length() < 12.0 {
            continue;
        }
        if shelf_index == Some(level_idx) {
            return *rail;
        }
        level_idx += 1;
        if best.is_none_or(|b| rail.length() > b.length()) {
            best = Some(*rail);
        }
    }
    if let Some(rail) = best {
        return rail;
    }
    // No ledge scanned: sit along the top of the surface, safely inside border black.
    let w = size.0.max(8) as f32;
    let h = size.1.max(8) as f32;
    let y = (h * 0.22).clamp(8.0, h - 8.0);
    Rail {
        a: [w * 0.14, y],
        b: [w * 0.86, y],
        normal: [0.0, -1.0],
        score: 0.5,
        sure: false,
    }
}

fn init_birds(birds: &mut Vec<Bird>, size: (u32, u32), shelf: Rail, count: usize) {
    birds.clear();
    let max_span = shelf.length().max(16.0);
    let base_r = (max_span / (count.max(1) as f32 * 1.9)).clamp(4.0, (size.1.max(8) as f32) * 0.11);
    for slot in 0..count {
        // Fat low birds on the left, slightly smaller high birds on the right.
        let share_x = if count <= 1 {
            0.0
        } else {
            slot as f32 / (count - 1) as f32
        };
        let radius = base_r * (1.12 - 0.24 * share_x);
        let pos = perch_pos(shelf, slot, count, radius);
        birds.push(Bird {
            slot,
            pos,
            radius,
            state: BirdState::Perched,
            state_timer: 0.0,
            flight_t: 0.0,
            tilt: 0.0,
            beak_open: false,
            beak_cooldown: 0.0,
            look_x: 0.0,
            color_idx: slot % BODY_PALETTE.len(),
        });
    }
}

fn perch_pos(shelf: Rail, slot: usize, count: usize, radius: f32) -> [f32; 2] {
    let t = if count <= 1 {
        0.5
    } else {
        0.08 + 0.84 * (slot as f32 / (count - 1) as f32)
    };
    let p = shelf.at(t);
    [p[0], p[1] - radius]
}

fn wants_beak_open(
    idx: usize,
    count: usize,
    audio: f32,
    sings: f32,
    bands: Option<&[f32]>,
    dusk: f32,
) -> bool {
    if sings <= 0.05 || dusk >= 0.8 {
        return false;
    }
    let level = match bands {
        Some(slice) if !slice.is_empty() => {
            let n = slice.len().min(MAX_BANDS);
            let bi = (idx * n / count.max(1)).min(n - 1);
            share(slice[bi])
        }
        _ => share(audio),
    };
    level * sings >= 0.32
}

fn find_people_bias(drive: &Drive<'_>, shelf: Rail) -> f32 {
    if !drive.people.is_consistent() || drive.people.width == 0 || drive.people.height == 0 {
        return 0.0;
    }
    let mid_x = (shelf.a[0] + shelf.b[0]) * 0.5;
    let w = drive.people.width as usize;
    let mut sum_x = 0.0_f32;
    let mut hits = 0_usize;
    let step = (drive.people.width / 16).max(1) as usize;
    for y in (0..drive.people.height as usize).step_by(step) {
        for x in (0..w).step_by(step) {
            if drive.people.data[y * w + x] > 0 {
                sum_x += x as f32;
                hits += 1;
            }
        }
    }
    if hits == 0 {
        return 0.0;
    }
    ((sum_x / hits as f32) - mid_x).signum()
}

fn draw_bird(out: &mut Rgba, bird: &Bird, strength: f32) {
    let base = BODY_PALETTE[bird.color_idx % BODY_PALETTE.len()];
    let r = bird.radius.max(3.0);
    let (cx, cy) = (bird.pos[0], bird.pos[1]);

    // Two thick legs below the round body.
    let leg_y0 = cy + r * 0.65;
    let leg_y1 = cy + r * 1.05;
    let leg_col = scale_rgb([162, 118, 72], strength);
    draw_rect(out, cx - r * 0.36, leg_y0, cx - r * 0.16, leg_y1, leg_col);
    draw_rect(out, cx + r * 0.16, leg_y0, cx + r * 0.36, leg_y1, leg_col);

    // Round body.
    let body_col = scale_rgb(base, strength);
    draw_disc(out, cx, cy, r, body_col);

    // Wing patch slightly darker.
    let wing_col = scale_rgb(
        [base[0] / 2 + 12, base[1] / 2 + 12, base[2] / 2 + 12],
        strength,
    );
    draw_disc(out, cx - r * 0.22, cy + r * 0.12, r * 0.45, wing_col);

    if bird.state == BirdState::Tucked {
        return;
    }

    // Dot eye shifted softly toward any nearby person.
    let eye_x = cx + r * (0.28 + 0.14 * bird.look_x);
    let eye_y = cy - r * 0.26;
    draw_disc(
        out,
        eye_x,
        eye_y,
        (r * 0.16).max(1.0),
        scale_rgb([24, 24, 28], strength),
    );

    // Small beak (opens gently when singing, never bright white).
    let beak_col = scale_rgb([224, 154, 62], strength);
    let beak_x0 = cx + r * 0.58;
    let beak_y0 = cy - r * 0.14;
    let beak_h = if bird.beak_open { r * 0.34 } else { r * 0.18 };
    draw_rect(
        out,
        beak_x0,
        beak_y0,
        beak_x0 + r * 0.42,
        beak_y0 + beak_h,
        beak_col,
    );
}

fn scale_rgb(rgb: [u8; 3], factor: f32) -> [u8; 3] {
    let f = if factor.is_finite() {
        factor.clamp(0.0, 1.0)
    } else {
        0.0
    };
    [
        ((f32::from(rgb[0]) * f).round() as u32).min(u32::from(MAX_CHANNEL)) as u8,
        ((f32::from(rgb[1]) * f).round() as u32).min(u32::from(MAX_CHANNEL)) as u8,
        ((f32::from(rgb[2]) * f).round() as u32).min(u32::from(MAX_CHANNEL)) as u8,
    ]
}

fn draw_disc(out: &mut Rgba, cx: f32, cy: f32, r: f32, rgb: [u8; 3]) {
    let (w, h) = (out.width as i32, out.height as i32);
    let x0 = ((cx - r).floor() as i32).max(1);
    let x1 = ((cx + r).ceil() as i32).min(w - 2);
    let y0 = ((cy - r).floor() as i32).max(1);
    let y1 = ((cy + r).ceil() as i32).min(h - 2);
    let r2 = r * r;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            if dx * dx + dy * dy <= r2 {
                let off = (y as usize * out.width as usize + x as usize) * 4;
                out.data[off..off + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
}

fn draw_rect(out: &mut Rgba, x0: f32, y0: f32, x1: f32, y1: f32, rgb: [u8; 3]) {
    let (w, h) = (out.width as i32, out.height as i32);
    let ix0 = (x0.floor() as i32).max(1);
    let ix1 = (x1.ceil() as i32).min(w - 2);
    let iy0 = (y0.floor() as i32).max(1);
    let iy1 = (y1.ceil() as i32).min(h - 2);
    for y in iy0..=iy1 {
        for x in ix0..=ix1 {
            let off = (y as usize * out.width as usize + x as usize) * 4;
            out.data[off..off + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
}

fn mask_and_cap(out: &mut Rgba, drive: &Drive<'_>) {
    let (w, h) = (out.width as usize, out.height as usize);
    let people_ok = drive.people.width == out.width
        && drive.people.height == out.height
        && drive.people.is_consistent();
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == out.width
        && drive.fields.clutter_keep.height == out.height
        && drive.fields.clutter_keep.data.len() == w * h;

    for y in 0..h {
        for x in 0..w {
            let off = (y * w + x) * 4;
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            if people_ok && drive.people.data[y * w + x] > 0 {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            if clutter_ok && drive.fields.clutter_keep.data[y * w + x] <= 0.0 {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            if out.data[off + 3] > 0 {
                out.data[off] = out.data[off].min(MAX_CHANNEL);
                out.data[off + 1] = out.data[off + 1].min(MAX_CHANNEL);
                out.data[off + 2] = out.data[off + 2].min(MAX_CHANNEL);
            }
        }
    }
    drive.fields.reach.fade_rgba(&mut out.data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Gray;
    use crate::room_features::FeatureKind;
    use crate::room_fx::nature::fixture;

    const SIZE: (u32, u32) = (160, 90);

    fn shelf_fields() -> RoomFields {
        let shelf = fixture::feature(FeatureKind::Ledge, 0.1, 0.55, 0.9, 0.58);
        fixture::fields(SIZE, None, None, None, &[shelf])
    }

    #[test]
    fn one_hour_sim_preserves_exact_bird_count_and_causes_falls() {
        let fields = shelf_fields();
        let people = Gray::new(SIZE.0, SIZE.1);
        let mut fx = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default());
        let mut drive = Drive::quiet(&fields, &people, 1.0);
        let bands = [0.6_f32; 16];

        // 3600 seconds at 10 Hz steps = 36,000 ticks (simulated hour).
        for tick in 0..36_000_usize {
            drive.audio = if (tick / 5).is_multiple_of(2) {
                0.8
            } else {
                0.1
            };
            drive.trigger = if tick.is_multiple_of(600) { 1.0 } else { 0.0 };
            fx.step_with_bands(0.1, &drive, Some(&bands));
            assert_eq!(fx.bird_count(), DEFAULT_BIRDS);
        }
        assert!(
            fx.fall_count() > 50,
            "expected repeated falls, got {}",
            fx.fall_count()
        );
        assert!(fx.shove_count() > fx.fall_count());
    }

    #[test]
    fn shove_propagates_at_80_to_120_ms_per_bird_and_teeters_half_second() {
        let fields = shelf_fields();
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default());

        // Advance until wave begins (first bird shoved).
        let mut started = false;
        for _ in 0..50 {
            fx.step(0.05, &drive);
            if fx.shove_count() >= 1 {
                started = true;
                break;
            }
        }
        assert!(started);
        // Step SHOVE_DELAY_SECS * (DEFAULT_BIRDS - 1): last bird should enter Teetering.
        for _ in 0..(DEFAULT_BIRDS - 1) {
            fx.step(SHOVE_DELAY_SECS, &drive);
        }
        assert_eq!(fx.birds()[DEFAULT_BIRDS - 1].state, BirdState::Teetering);
        // Still teetering slightly before TEETER_SECS completes.
        fx.step(TEETER_SECS * 0.5, &drive);
        assert_eq!(fx.birds()[DEFAULT_BIRDS - 1].state, BirdState::Teetering);
        fx.step(TEETER_SECS * 0.6, &drive);
        assert_eq!(fx.birds()[DEFAULT_BIRDS - 1].state, BirdState::Falling);
    }

    #[test]
    fn no_ledge_falls_back_to_top_edge_and_shared_loudness_sings_together() {
        let fields = fixture::fields(SIZE, None, None, None, &[]);
        let people = Gray::new(SIZE.0, SIZE.1);
        let mut drive = Drive::quiet(&fields, &people, 1.0);
        drive.audio = 0.9;
        let mut fx = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default());
        assert!(fx.shelf_rail().a[1] < SIZE.1 as f32 * 0.35);

        // No bands supplied: every bird opens its beak together.
        fx.step(0.1, &drive);
        assert!(fx.birds().iter().all(|b| b.beak_open));
    }

    #[test]
    fn beak_cooldown_and_scatter_cooldown_prevent_strobing() {
        let fields = shelf_fields();
        let people = Gray::new(SIZE.0, SIZE.1);
        let mut drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default());

        // Rapid alternating trigger/audio for 2 seconds.
        let mut beak_flips = 0_usize;
        let mut prev_open = fx.birds()[0].beak_open;
        for i in 0..40 {
            drive.trigger = 1.0;
            drive.audio = if i.is_multiple_of(2) { 1.0 } else { 0.0 };
            fx.step(0.05, &drive);
            if fx.birds()[0].beak_open != prev_open {
                beak_flips += 1;
                prev_open = fx.birds()[0].beak_open;
            }
        }
        assert_eq!(
            fx.scatter_count(),
            1,
            "cooldown must block rapid re-scatter"
        );
        assert!(
            beak_flips <= 6,
            "beak transitions exceeded 3 Hz cap: {beak_flips}"
        );
    }

    #[test]
    fn fade_in_out_and_cut_black_zero_frame_immediately() {
        let fields = shelf_fields();
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default());
        let mut frame = Rgba::new(SIZE.0, SIZE.1);

        fx.step(2.0, &drive);
        fx.render(&mut frame, &drive);
        assert!(frame.data.iter().any(|&b| b > 0));

        fx.cut_black();
        assert!(!fx.is_active());
        assert!(fx.is_dark());
        fx.render(&mut frame, &drive);
        assert!(frame.data.iter().all(|&b| b == 0));

        // Re-enable and fade out over 2 s.
        fx.set_active(true);
        fx.step(2.0, &drive);
        fx.set_active(false);
        fx.step(2.0, &drive);
        assert!(fx.is_dark());
    }

    #[test]
    fn borders_clutter_people_and_peak_cap_stay_clean() {
        let mut fields = shelf_fields();
        let b0 = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default()).birds()[0].pos;
        let (bx, by) = (b0[0] as u32, b0[1] as u32);
        let mut people = Gray::new(SIZE.0, SIZE.1);
        people.set(bx, by, 255);
        fields.clutter_keep.data[(by as usize) * SIZE.0 as usize + (bx + 2) as usize] = 0.0;

        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = ShoveUp::new(SIZE, &fields, ShoveUpSettings::default());
        let mut frame = Rgba::new(SIZE.0, SIZE.1);
        fx.step(2.0, &drive);
        fx.render(&mut frame, &drive);

        assert_eq!(
            frame.get(bx, by),
            [0, 0, 0, 0],
            "people pixel must stay black"
        );
        assert_eq!(
            frame.get(bx + 2, by),
            [0, 0, 0, 0],
            "clutter pixel must stay black"
        );
        for x in 0..SIZE.0 {
            assert_eq!(frame.get(x, 0), [0, 0, 0, 0]);
            assert_eq!(frame.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
        }
        for px in frame.data.chunks_exact(4) {
            if px[3] > 0 {
                assert!(px[0] <= MAX_CHANNEL && px[1] <= MAX_CHANNEL && px[2] <= MAX_CHANNEL);
                assert!(!(px[0] == 255 && px[1] == 255 && px[2] == 255));
            }
        }
    }

    #[test]
    fn dusk_tucks_heads_and_dawn_wakes_the_row() {
        let fields = shelf_fields();
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = ShoveUp::new(
            SIZE,
            &fields,
            ShoveUpSettings {
                dusk_amount: 1.0,
                ..ShoveUpSettings::default()
            },
        );
        fx.step(0.5, &drive);
        assert!(fx.birds().iter().all(|b| b.state == BirdState::Tucked));

        fx.set_settings(&fields, ShoveUpSettings::default());
        fx.step(0.5, &drive);
        assert!(fx.birds().iter().all(|b| b.state == BirdState::Perched));
    }
}
