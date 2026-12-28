//! Behind the Switch: a light switch opens like a front door, and a hooded figure with a
//! lantern squeezes out along the room's shelves, with a cuckoo clock on the hour.
//!
//! Pure-Rust fixed-state simulation with zero heap allocations inside [`BehindSwitch::render`].
//! Enforces bedroom-wall safety:
//! - Dim warm light leak strictly on the switch plate's edge (never glare).
//! - Flash rate capped at `<= 3 Hz` (music knocks have at least `1/3 s` cooldown).
//! - Peak brightness capped at `2/3` on dark walls and `1/3` on pale walls.
//! - Smooth `2 s` fade in/out and immediate [`BehindSwitch::cut_black`] setting `active = false`.
//! - Exact `[0, 0, 0, 0]` on the outer frame border, clutter (`apply_clutter_mask`), and people,
//!   followed by `fields.reach.fade_rgba`.

use super::nature::apply_clutter_mask;
use crate::image::{Gray, Rgba};
use crate::room_fields::RoomFields;

/// Default creature size relative to the switch plate height.
pub const DEFAULT_SIZE_MULT: f32 = 1.5;
/// Default shyness setting (`0.0` bold to `1.0` shy).
pub const DEFAULT_SHYNESS: f32 = 0.5;
/// Default evening hour when the creature leaves its doorway (dusk).
pub const DEFAULT_DUSK_HOUR: f32 = 19.0;
/// Default hour when the creature comes home (23:30).
pub const DEFAULT_HOME_BY_HOUR: f32 = 23.5;
/// Minutes after coming home before the edge light switches off (5 min).
pub const LEAK_OFF_DELAY_HOURS: f32 = 5.0 / 60.0;
/// Maximum angle the open plate swings out (degrees).
pub const OPEN_ANGLE_DEG: f32 = 36.0;
/// Duration of smooth fade-in and fade-out (seconds).
pub const FADE_SECS: f32 = 2.0;
/// Peak RGB cap on a dark wall (`2/3`).
pub const DARK_WALL_CAP: f32 = 2.0 / 3.0;
/// Peak RGB cap on a pale wall (`1/3`).
pub const PALE_WALL_CAP: f32 = 1.0 / 3.0;
/// Step up in ambient room light (outside projector reach) that freezes the creature.
pub const ROOM_LIGHT_JUMP_THRESHOLD: f32 = 0.20;
/// Minimum interval (seconds) between knock flashes to guarantee `<= 3 Hz`.
pub const MIN_KNOCK_INTERVAL_SECS: f32 = 1.0 / 3.0;
/// Duration (seconds) the large cuckoo hour number stays beside the switch.
pub const CUCKOO_HOUR_SHOW_SECS: f32 = 4.0;
/// First-run plain-English prompt asking for the switch position.
pub const PLACE_SWITCH_PROMPT: &str = "Click your light switch in the picture.";
/// Prompt shown after placing the four-corner frame on the switch photo.
pub const FRAME_SWITCH_PROMPT: &str =
    "Is the frame on the switch? Nudge it with the arrow keys, then press That is it.";
/// Quiet line shown when no room scan is available yet.
pub const NO_SCAN_QUIET_LINE: &str = "Scan the room and it will walk your real shelves.";

/// Switch plate geometry (either pinned to a real switch or fallback door on a ledge).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchPlate {
    /// Centre `[x, y]` in effect pixels.
    pub center: [f32; 2],
    /// Half-width in pixels.
    pub half_w: f32,
    /// Half-height in pixels.
    pub half_h: f32,
    /// Four corners ordered `[top-left, top-right, bottom-right, bottom-left]`.
    pub corners: [[f32; 2]; 4],
    /// True when placed by a real switch pin (false for no-scan fallback or unpinned cuckoo).
    pub has_pin: bool,
}

impl SwitchPlate {
    /// Creates a rectangular plate centred at `center` from a pin click.
    #[must_use]
    pub fn from_pin(center: [f32; 2], half_w: f32, half_h: f32) -> Self {
        let hw = half_w.max(2.0);
        let hh = half_h.max(3.0);
        let (cx, cy) = (center[0], center[1]);
        Self {
            center: [cx, cy],
            half_w: hw,
            half_h: hh,
            corners: [
                [cx - hw, cy - hh],
                [cx + hw, cy - hh],
                [cx + hw, cy + hh],
                [cx - hw, cy + hh],
            ],
            has_pin: true,
        }
    }

    /// Fallback small door at the end of a ledge line when no pin or scan exists.
    #[must_use]
    pub fn fallback_at_ledge(ledge_x: f32, ledge_y: f32) -> Self {
        let mut p = Self::from_pin([ledge_x, ledge_y], 8.0, 12.0);
        p.has_pin = false;
        p
    }

    /// Nudges the switch plate and all four corners by `(dx, dy)` pixels.
    pub fn nudge(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.center[0] += dx;
        self.center[1] += dy;
        for c in &mut self.corners {
            c[0] += dx;
            c[1] += dy;
        }
    }
}

/// User-facing settings for **Behind the Switch** and its hourly cuckoo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchSettings {
    /// Hour of day when the creature comes out (default dusk, `19.0`).
    pub out_from_hour: f32,
    /// Hour of day when the creature returns home (default `23.5`).
    pub home_by_hour: f32,
    /// Creature height relative to the switch plate (`1.0..=2.5`).
    pub size_mult: f32,
    /// Shyness (`0.0` bold to `1.0` shy).
    pub shyness: f32,
    /// Whether the cuckoo calls the hour.
    pub calls_hour: bool,
    /// When true, the cuckoo wears a nightcap and only nods during night hours.
    pub quiet_at_night: bool,
}

impl Default for SwitchSettings {
    fn default() -> Self {
        Self {
            out_from_hour: DEFAULT_DUSK_HOUR,
            home_by_hour: DEFAULT_HOME_BY_HOUR,
            size_mult: DEFAULT_SIZE_MULT,
            shyness: DEFAULT_SHYNESS,
            calls_hour: true,
            quiet_at_night: true,
        }
    }
}

/// Daily state of the hooded creature living behind the switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchPhase {
    /// Home by day with a soft dim light leaking round the plate edge.
    InsideLit,
    /// Home late at night after the edge light goes out.
    InsideOff,
    /// Squeezing through the open plate in stages like a cat through a fence.
    Emerging,
    /// Walking along the ledge carrying a warm lantern.
    OutWalking,
    /// Walking back toward the plate around the home-by hour.
    Returning,
    /// Frozen in place covering its eyes because the real room light turned on.
    CaughtFrozen,
}

/// Hourly cuckoo state sharing the same switch plate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CuckooState {
    /// Remaining bows for the current hour (1..=12 on the hour, 1 on the half hour).
    pub bows_remaining: u32,
    /// Total bows triggered by the most recent chime.
    pub last_bow_count: u32,
    /// True when the bird is out in a nightcap and only nods quietly.
    pub nightcap: bool,
    /// Hour number displayed beside the bird for [`CUCKOO_HOUR_SHOW_SECS`].
    pub display_hour: Option<u8>,
    /// Remaining seconds for the hour number display.
    pub display_secs_left: f32,
    /// Right pine-cone sink progress (`0.0` at `:00` to `1.0` near `:59`).
    pub right_cone_sink: f32,
}

/// Per-frame inputs passed to [`BehindSwitch::render`].
pub struct BehindSwitchInput<'a> {
    /// Scan fields providing clutter keep-dark mask and projector reach.
    pub fields: &'a RoomFields,
    /// Live camera people shadow mask (empty when no camera watches).
    pub people: &'a Gray,
    /// Local hour of day (`0.0..24.0`).
    pub clock_hour: f32,
    /// Optional ambient room light outside `ScanData::lit` or phone sensor (`0.0..=1.0`).
    pub room_light_level: Option<f32>,
    /// Audio beat strength (`0.0..=1.0`).
    pub audio_beat: f32,
    /// Whether clutter marked keep-dark stays exact `[0, 0, 0, 0]`.
    pub respect_clutter: bool,
    /// True on a pale wall (lowers peak brightness cap to `1/3`).
    pub wall_is_pale: bool,
    /// Seconds elapsed since the previous frame.
    pub dt_secs: f32,
}

/// Pure-Rust creature effect for **Behind the Switch** (plus its hourly cuckoo).
#[derive(Debug, Clone, PartialEq)]
pub struct BehindSwitch {
    width: u32,
    height: u32,
    plate: SwitchPlate,
    settings: SwitchSettings,
    active: bool,
    fade: f32,
    phase: SwitchPhase,
    door_open: f32,
    emerge_progress: f32,
    creature_x: f32,
    creature_y: f32,
    travel_dir: f32,
    prev_room_light: Option<f32>,
    room_light_on: bool,
    knock_cooldown: f32,
    knock_glow: f32,
    wave_done: bool,
    wave_timer: f32,
    last_hour_chime: Option<u8>,
    last_half_chime: Option<u8>,
    cuckoo: CuckooState,
}

impl BehindSwitch {
    /// Creates a new **Behind the Switch** effect sized to `(width, height)`.
    #[must_use]
    pub fn new(width: u32, height: u32, plate: SwitchPlate, settings: SwitchSettings) -> Self {
        let clamped = SwitchSettings {
            size_mult: settings.size_mult.clamp(1.0, 2.5),
            shyness: settings.shyness.clamp(0.0, 1.0),
            ..settings
        };
        Self {
            width,
            height,
            plate,
            settings: clamped,
            active: true,
            fade: 0.0,
            phase: SwitchPhase::InsideLit,
            door_open: 0.0,
            emerge_progress: 0.0,
            creature_x: plate.center[0],
            creature_y: plate.center[1] + plate.half_h,
            travel_dir: 1.0,
            prev_room_light: None,
            room_light_on: false,
            knock_cooldown: 0.0,
            knock_glow: 0.0,
            wave_done: false,
            wave_timer: 0.0,
            last_hour_chime: None,
            last_half_chime: None,
            cuckoo: CuckooState::default(),
        }
    }

    /// Enables or disables the effect (fades smoothly over [`FADE_SECS`]).
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately blacks out the effect and sets `active = false`.
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.knock_glow = 0.0;
        self.wave_timer = 0.0;
        self.cuckoo.bows_remaining = 0;
        self.cuckoo.display_secs_left = 0.0;
        self.cuckoo.display_hour = None;
    }

    /// Current creature phase.
    #[must_use]
    pub const fn phase(&self) -> SwitchPhase {
        self.phase
    }

    /// Current smooth fade level (`0.0..=1.0`).
    #[must_use]
    pub const fn fade(&self) -> f32 {
        self.fade
    }

    /// Whether the effect is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Current door opening fraction (`0.0..=1.0`, representing up to [`OPEN_ANGLE_DEG`]).
    #[must_use]
    pub const fn door_open(&self) -> f32 {
        self.door_open
    }

    /// Current creature world position `[x, y]` in effect pixels.
    #[must_use]
    pub const fn creature_pos(&self) -> [f32; 2] {
        [self.creature_x, self.creature_y]
    }

    /// Read-only view of the hourly cuckoo state.
    #[must_use]
    pub const fn cuckoo(&self) -> &CuckooState {
        &self.cuckoo
    }

    fn update_room_light(&mut self, room_light: Option<f32>) {
        let Some(level) = room_light.filter(|v| v.is_finite()) else {
            self.room_light_on = false;
            self.prev_room_light = None;
            return;
        };
        let level = level.clamp(0.0, 1.0);
        if let Some(prev) = self.prev_room_light {
            if level - prev >= ROOM_LIGHT_JUMP_THRESHOLD {
                self.room_light_on = true;
            } else if prev - level >= ROOM_LIGHT_JUMP_THRESHOLD {
                self.room_light_on = false;
            }
        }
        self.prev_room_light = Some(level);
    }

    fn update_cuckoo(&mut self, hour_24: f32, dt: f32) {
        if !self.settings.calls_hour || !self.plate.has_pin {
            return;
        }
        let wrapped = hour_24.rem_euclid(24.0);
        let whole_hour = floor_u8(wrapped, 23);
        let frac = wrapped - f32::from(whole_hour);
        self.cuckoo.right_cone_sink = frac.clamp(0.0, 1.0);
        let is_night = !(7..22).contains(&whole_hour);
        let display_12 = match whole_hour % 12 {
            0 => 12u8,
            h => h,
        };
        if frac < 0.02 && self.last_hour_chime != Some(whole_hour) {
            self.last_hour_chime = Some(whole_hour);
            self.cuckoo.nightcap = self.settings.quiet_at_night && is_night;
            let bows = if self.cuckoo.nightcap {
                1
            } else {
                u32::from(display_12)
            };
            self.cuckoo.bows_remaining = bows;
            self.cuckoo.last_bow_count = bows;
            self.cuckoo.display_hour = Some(display_12);
            self.cuckoo.display_secs_left = CUCKOO_HOUR_SHOW_SECS;
        } else if (0.50..0.52).contains(&frac) && self.last_half_chime != Some(whole_hour) {
            self.last_half_chime = Some(whole_hour);
            self.cuckoo.nightcap = self.settings.quiet_at_night && is_night;
            self.cuckoo.bows_remaining = 1;
            self.cuckoo.last_bow_count = 1;
            self.cuckoo.display_hour = None;
            self.cuckoo.display_secs_left = 0.0;
        }
        if self.cuckoo.display_secs_left > 0.0 {
            self.cuckoo.display_secs_left = (self.cuckoo.display_secs_left - dt).max(0.0);
            if self.cuckoo.display_secs_left == 0.0 {
                self.cuckoo.display_hour = None;
            }
        }
    }

    /// Advances the creature schedule, room-light freeze, knocks, wave, and cuckoo clock.
    pub fn step_state(
        &mut self,
        clock_hour: f32,
        room_light: Option<f32>,
        audio_beat: f32,
        someone_present: bool,
        dt_secs: f32,
    ) {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, 0.5)
        } else {
            0.0
        };
        let target_fade = if self.active { 1.0 } else { 0.0 };
        let max_df = dt / FADE_SECS;
        if (target_fade - self.fade).abs() <= max_df {
            self.fade = target_fade;
        } else {
            self.fade += (target_fade - self.fade).signum() * max_df;
        }
        self.update_room_light(room_light);
        let h = clock_hour.rem_euclid(24.0);
        let out_window = h >= self.settings.out_from_hour && h < self.settings.home_by_hour;
        let light_off_window = h >= (self.settings.home_by_hour + LEAK_OFF_DELAY_HOURS) || h < 6.5;

        self.knock_cooldown = (self.knock_cooldown - dt).max(0.0);
        self.knock_glow = (self.knock_glow - dt * 4.0).max(0.0);
        self.wave_timer = (self.wave_timer - dt).max(0.0);
        self.update_cuckoo(h, dt);

        if out_window {
            if self.room_light_on
                && matches!(
                    self.phase,
                    SwitchPhase::OutWalking | SwitchPhase::Emerging | SwitchPhase::CaughtFrozen
                )
            {
                self.phase = SwitchPhase::CaughtFrozen;
                return;
            }
            if !self.wave_done && someone_present && matches!(self.phase, SwitchPhase::OutWalking) {
                self.wave_done = true;
                self.wave_timer = 1.2;
            }
            if matches!(self.phase, SwitchPhase::InsideLit | SwitchPhase::InsideOff) {
                self.phase = SwitchPhase::Emerging;
            }
            if self.phase == SwitchPhase::Emerging {
                self.door_open = (self.door_open + dt * 0.8).min(1.0);
                self.emerge_progress = (self.emerge_progress + dt * 0.6).min(1.0);
                if self.emerge_progress >= 1.0 {
                    self.phase = SwitchPhase::OutWalking;
                }
            } else {
                self.phase = SwitchPhase::OutWalking;
                self.door_open = 1.0;
                let max_x = (f32_from_u32(self.width) - self.plate.half_w * 2.0).max(0.0);
                let min_x = (self.plate.half_w * 2.0).min(max_x);
                let speed = 18.0 * (1.0 - self.settings.shyness * 0.35);
                self.creature_x += self.travel_dir * speed * dt;
                if self.creature_x >= max_x {
                    self.creature_x = max_x;
                    self.travel_dir = -1.0;
                } else if self.creature_x <= min_x {
                    self.creature_x = min_x;
                    self.travel_dir = 1.0;
                }
            }
        } else {
            self.wave_done = false;
            if (self.creature_x - self.plate.center[0]).abs() > 2.0 {
                self.phase = SwitchPhase::Returning;
                let dir = (self.plate.center[0] - self.creature_x).signum();
                self.creature_x += dir * 24.0 * dt;
                if (self.creature_x - self.plate.center[0]).abs() <= 2.0 {
                    self.creature_x = self.plate.center[0];
                }
            } else {
                self.creature_x = self.plate.center[0];
                self.emerge_progress = (self.emerge_progress - dt * 0.9).max(0.0);
                self.door_open = (self.door_open - dt * 0.9).max(0.0);
                self.phase = if light_off_window {
                    SwitchPhase::InsideOff
                } else {
                    SwitchPhase::InsideLit
                };
                if audio_beat > 0.6 && self.knock_cooldown <= 0.0 {
                    self.knock_cooldown = MIN_KNOCK_INTERVAL_SECS;
                    self.knock_glow = 0.6;
                }
            }
        }
    }

    /// Draws the switch plate leak, hooded figure, lantern glow, and pine cones with zero allocs.
    pub fn render(&mut self, out: &mut Rgba, input: &BehindSwitchInput<'_>) {
        if out.width != self.width || out.height != self.height {
            return;
        }
        out.data.fill(0);
        let someone = input.people.data.iter().any(|&v| v > 0);
        self.step_state(
            input.clock_hour,
            input.room_light_level,
            input.audio_beat,
            someone,
            input.dt_secs,
        );
        if self.fade <= 0.0 || (!self.plate.has_pin && matches!(self.phase, SwitchPhase::InsideOff))
        {
            return;
        }
        let cap = if input.wall_is_pale {
            PALE_WALL_CAP
        } else {
            DARK_WALL_CAP
        };
        let scale = cap * self.fade;
        let show_leak = !matches!(self.phase, SwitchPhase::InsideOff);
        let show_creature = matches!(
            self.phase,
            SwitchPhase::Emerging
                | SwitchPhase::OutWalking
                | SwitchPhase::Returning
                | SwitchPhase::CaughtFrozen
        );
        let (w, h) = (self.width, self.height);
        let body_r = self.plate.half_h * self.settings.size_mult * 0.45;
        let lantern_r = body_r * 3.0;
        let lantern_x = self.creature_x + self.travel_dir * body_r * 0.9;
        let lantern_y = self.creature_y - body_r * 0.6;

        for y in 1..h.saturating_sub(1) {
            let fy = f32_from_u32(y) + 0.5;
            for x in 1..w.saturating_sub(1) {
                if input.people.get(x, y) > 0 {
                    continue;
                }
                let fx = f32_from_u32(x) + 0.5;
                let mut r_acc = 0.0_f32;
                let mut g_acc = 0.0_f32;
                let mut b_acc = 0.0_f32;
                if show_leak {
                    let dx = (fx - self.plate.center[0]).abs() - self.plate.half_w;
                    let dy = (fy - self.plate.center[1]).abs() - self.plate.half_h;
                    let rim_dist = dx.max(dy).abs();
                    if rim_dist <= 3.0 && dx <= 3.0 && dy <= 3.0 {
                        let glow = (1.0 - rim_dist / 3.0) * (0.28 + self.knock_glow * 0.3);
                        r_acc += glow;
                        g_acc += glow * 0.72;
                        b_acc += glow * 0.36;
                    }
                }
                if show_creature {
                    let d_body = (fx - self.creature_x).hypot(fy - (self.creature_y - body_r));
                    if d_body < body_r {
                        let s = (1.0 - d_body / body_r) * 0.55;
                        r_acc += s * 0.75;
                        g_acc += s * 0.68;
                        b_acc += s * 0.55;
                    }
                    let d_lantern = (fx - lantern_x).hypot(fy - lantern_y);
                    if d_lantern < lantern_r {
                        let l = (1.0 - d_lantern / lantern_r).powi(2) * 0.65;
                        r_acc += l;
                        g_acc += l * 0.78;
                        b_acc += l * 0.42;
                    }
                }
                let mut peak = r_acc.max(g_acc).max(b_acc);
                if peak > 0.002 {
                    if peak > 1.0 {
                        let inv = 1.0 / peak;
                        r_acc *= inv;
                        g_acc *= inv;
                        b_acc *= inv;
                        peak = 1.0;
                    }
                    let rr = to_u8(r_acc * scale);
                    let gg = to_u8(g_acc * scale);
                    let bb = to_u8(b_acc * scale);
                    let aa = to_u8(peak * scale);
                    out.set(x, y, [rr, gg, bb, aa]);
                }
            }
        }
        apply_clutter_mask(out, input.fields, input.respect_clutter);
        input.fields.reach.fade_rgba(&mut out.data);
    }
}

fn f32_from_u32(v: u32) -> f32 {
    u16::try_from(v).map_or(65_535.0, f32::from)
}

fn floor_u8(v: f32, max: u8) -> u8 {
    let mut i = 0u8;
    while i < max && f32::from(i + 1) <= v {
        i += 1;
    }
    i
}

fn to_u8(v: f32) -> u8 {
    let scaled = (v.clamp(0.0, 1.0) * 255.0).round();
    let mut best = 0u8;
    let mut lo = 0u16;
    let mut hi = 255u16;
    while lo <= hi {
        let mid = u16::midpoint(lo, hi);
        if f32::from(mid) <= scaled {
            best = u8::try_from(mid).unwrap_or(255);
            lo = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fields::{Field, Layers};

    fn test_fields(w: u32, h: u32, clutter_x_end: u32) -> RoomFields {
        let blank = Gray::new(w, h);
        let flat = Field::new(w, h);
        let mut fields = RoomFields::compute(&Layers {
            size: (w, h),
            edges: &blank,
            off_wall: &flat,
            steps: &blank,
            unreached: &blank,
            features: &[],
            photo: &Rgba::new(0, 0),
            blur: None,
            projector_per_px: 1.0,
            reach: None,
        });
        if clutter_x_end > 0 {
            let mut data = Vec::with_capacity(w as usize * h as usize);
            for _y in 0..h {
                for x in 0..w {
                    data.push(if x < clutter_x_end { 0.0 } else { 1.0 });
                }
            }
            fields.clutter_keep = Field {
                width: w,
                height: h,
                data,
            };
        }
        fields
    }

    #[test]
    fn whole_day_keeps_creature_in_one_place_home_at_dawn_and_after_2330() {
        let plate = SwitchPlate::from_pin([40.0, 30.0], 6.0, 10.0);
        let mut fx = BehindSwitch::new(80, 60, plate, SwitchSettings::default());
        fx.step_state(8.0, None, 0.0, false, 0.5);
        assert_eq!(fx.phase(), SwitchPhase::InsideLit);

        for _ in 0..20 {
            fx.step_state(20.0, None, 0.0, false, 0.25);
        }
        assert_eq!(fx.phase(), SwitchPhase::OutWalking);
        let pos = fx.creature_pos();
        assert!(pos[0].is_finite() && pos[1].is_finite());

        for _ in 0..40 {
            fx.step_state(23.6, None, 0.0, false, 0.25);
        }
        assert_eq!(fx.phase(), SwitchPhase::InsideOff);
        assert!((fx.creature_pos()[0] - plate.center[0]).abs() < 1e-3);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn room_light_jump_freezes_creature_and_missing_sensor_does_not_break() {
        let plate = SwitchPlate::from_pin([40.0, 30.0], 6.0, 10.0);
        let mut fx = BehindSwitch::new(80, 60, plate, SwitchSettings::default());
        for _ in 0..20 {
            fx.step_state(20.0, Some(0.1), 0.0, false, 0.25);
        }
        assert_eq!(fx.phase(), SwitchPhase::OutWalking);
        fx.step_state(20.1, Some(0.55), 0.0, false, 0.1);
        assert_eq!(fx.phase(), SwitchPhase::CaughtFrozen);
        let frozen_at = fx.creature_pos();
        fx.step_state(20.2, Some(0.55), 0.0, false, 0.25);
        assert_eq!(fx.creature_pos(), frozen_at);

        // Dark again resumes walking.
        fx.step_state(20.3, Some(0.1), 0.0, false, 0.25);
        assert_eq!(fx.phase(), SwitchPhase::OutWalking);

        // Missing sensor stays safe.
        fx.step_state(20.4, None, 0.0, false, 0.25);
        assert_eq!(fx.phase(), SwitchPhase::OutWalking);
    }

    #[test]
    fn cuckoo_counts_bows_on_hour_one_on_half_and_nightcap_at_night() {
        let plate = SwitchPlate::from_pin([40.0, 30.0], 6.0, 10.0);
        let mut fx = BehindSwitch::new(80, 60, plate, SwitchSettings::default());
        fx.step_state(15.0, None, 0.0, false, 0.1);
        assert_eq!(fx.cuckoo().last_bow_count, 3);
        assert_eq!(fx.cuckoo().display_hour, Some(3));
        assert!(!fx.cuckoo().nightcap);

        fx.step_state(15.51, None, 0.0, false, 0.1);
        assert_eq!(fx.cuckoo().last_bow_count, 1);
        assert_eq!(fx.cuckoo().display_hour, None);

        fx.step_state(23.0, None, 0.0, false, 0.1);
        assert!(fx.cuckoo().nightcap);
        assert_eq!(fx.cuckoo().last_bow_count, 1);
    }

    #[test]
    fn border_clutter_people_stay_exact_zero_and_cut_black_sets_inactive() {
        let (w, h) = (64u32, 48u32);
        let fields = test_fields(w, h, 12);
        let people = Gray::from_fn(w, h, |x, _| if (30..36).contains(&x) { 255 } else { 0 });
        let plate = SwitchPlate::from_pin([32.0, 24.0], 6.0, 9.0);
        let mut fx = BehindSwitch::new(w, h, plate, SwitchSettings::default());
        let mut out = Rgba::new(w, h);
        for _ in 0..10 {
            fx.render(
                &mut out,
                &BehindSwitchInput {
                    fields: &fields,
                    people: &people,
                    clock_hour: 20.0,
                    room_light_level: None,
                    audio_beat: 0.0,
                    respect_clutter: true,
                    wall_is_pale: true,
                    dt_secs: 0.25,
                },
            );
        }
        assert!(out.data.iter().any(|&v| v > 0));
        // Outer border is exact [0, 0, 0, 0].
        for x in 0..w {
            assert_eq!(out.get(x, 0), [0; 4]);
            assert_eq!(out.get(x, h - 1), [0; 4]);
        }
        // People and clutter are exact [0, 0, 0, 0].
        assert_eq!(out.get(32, 24), [0; 4]);
        assert_eq!(out.get(5, 24), [0; 4]);
        // Pale wall cap <= 1/3 (~85).
        let max_rgb = out
            .data
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .max()
            .unwrap_or(0);
        assert!(max_rgb <= 86, "pale wall peak {max_rgb}");

        fx.cut_black();
        assert!(!fx.is_active());
        assert!(fx.fade().abs() < 1e-6);
        fx.render(
            &mut out,
            &BehindSwitchInput {
                fields: &fields,
                people: &people,
                clock_hour: 20.0,
                room_light_level: None,
                audio_beat: 0.0,
                respect_clutter: true,
                wall_is_pale: false,
                dt_secs: 0.1,
            },
        );
        assert!(out.data.iter().all(|&v| v == 0));
    }

    #[test]
    fn nudge_shifts_plate_and_corners_and_copy_has_no_em_dashes() {
        let mut plate = SwitchPlate::from_pin([20.0, 20.0], 5.0, 8.0);
        plate.nudge(2.0, -3.0);
        assert!((plate.center[0] - 22.0).abs() < 1e-6);
        assert!((plate.center[1] - 17.0).abs() < 1e-6);
        assert!((plate.corners[0][0] - 17.0).abs() < 1e-6);
        assert!((plate.corners[0][1] - 9.0).abs() < 1e-6);
        for s in [PLACE_SWITCH_PROMPT, FRAME_SWITCH_PROMPT, NO_SCAN_QUIET_LINE] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
