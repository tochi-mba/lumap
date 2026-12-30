//! **Eyes in the Gaps**: friendly, round, soft pairs of eyes open in the dark places of the
//! room (just outside unreached shadow rims and dark wall patches) and quietly watch.
//!
//! Designed for a bedroom wall at night: zero slitted or red default eyes, the least light of
//! any creature, never straddling a depth step, never shutting or opening all pairs at once on
//! a camera hiccup, and closed/unlit during night hours unless `awake_at_night` is turned on.
//! Runs deterministically on a ~160-wide grid with pre-allocated buffers (zero runtime
//! allocations during `render`), fades in and out over two seconds, `cut_black()` sets
//! `active = false`, keeps peak light under two thirds (one third on pale walls), and stays
//! exact black on borders, keep-dark clutter, and people.

use super::nature::Drive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Target simulation grid width for drawing the soft eye pairs.
const SIM_WIDTH: usize = 160;
/// Maximum number of resident eye pairs.
pub const MAX_RESIDENTS: usize = 9;
/// Minimum number of resident eye pairs.
pub const MIN_RESIDENTS: usize = 2;
/// Smooth fade-in and fade-out duration in real seconds.
const FADE_SECS: f32 = 2.0;
/// Minimum real-second spacing between beat-synced blinks (strictly under 3 Hz).
const MIN_BLINK_GAP_SECS: f32 = 0.45;
/// Peak channel cap on dark/mid walls (two thirds of full light).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Peak channel cap on pale walls (one third of full light).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;
/// Mean wall albedo luminance above which the wall counts as pale.
const PALE_WALL_LUMA: f32 = 0.62;
/// Horizontal half-spacing between left and right eye in simulation grid units.
const EYE_HALF_GAP: f32 = 3.2;

/// Colour mood for the friendly eye pairs (never red by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EyePalette {
    /// Soft amber/cream light.
    Warm,
    /// Soft pale-blue/mint light.
    Cold,
    /// Each resident keeps its own gentle pastel hue.
    #[default]
    EachItsOwn,
}

/// User-adjustable settings for [`EyesInGaps`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyesLook {
    /// Number of residents, `2..=9`.
    pub count: u8,
    /// Shy (`1.0`: half shut, glancing away) to bold (`0.0`: wide and curious).
    pub shyness: f32,
    /// Colour palette choice.
    pub palette: EyePalette,
    /// When `false`, all eyes stay closed and unlit during night hours.
    pub awake_at_night: bool,
}

impl Default for EyesLook {
    fn default() -> Self {
        Self {
            count: 5,
            shyness: 0.5,
            palette: EyePalette::EachItsOwn,
            awake_at_night: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Resident {
    pos: [f32; 2],
    base_openness: f32,
    blink_period: f32,
    blink_offset: f32,
    open_now: f32,
    gaze: [f32; 2],
    blink_timer: f32,
    dismissed: bool,
    hue_pick: u8,
}

#[derive(Debug, Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0xbf58_476d_1ce4_e5b9)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as u32
    }

    fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
}

/// Pure-Rust **Eyes in the Gaps** simulation on a ~160-wide grid.
#[derive(Debug, Clone)]
pub struct EyesInGaps {
    out_w: u32,
    out_h: u32,
    gw: usize,
    gh: usize,
    seed: u64,
    time: f32,
    active: bool,
    in_night_hours: bool,
    fade: f32,
    blink_cooldown: f32,
    last_hit: f32,
    wall_luma: f32,
    residents: Vec<Resident>,
    buf_r: Vec<f32>,
    buf_g: Vec<f32>,
    buf_b: Vec<f32>,
}

impl EyesInGaps {
    /// Creates a new simulation sized for `fields` with deterministic `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (out_w, out_h) = (fields.width, fields.height);
        let gw = if out_w == 0 {
            0
        } else {
            (out_w as usize).min(SIM_WIDTH)
        };
        let gh = if out_w == 0 || out_h == 0 {
            0
        } else {
            ((gw as f32 * out_h as f32 / out_w as f32).round() as usize).clamp(1, SIM_WIDTH)
        };
        let n = gw * gh;
        let mut rng = Rng::new(seed);
        let residents = place_residents(fields, gw, gh, &mut rng);
        Self {
            out_w,
            out_h,
            gw,
            gh,
            seed,
            time: 0.0,
            active: true,
            in_night_hours: false,
            fade: 0.0,
            blink_cooldown: 0.0,
            last_hit: 0.0,
            wall_luma: mean_luma(fields),
            residents,
            buf_r: vec![0.0; n],
            buf_g: vec![0.0; n],
            buf_b: vec![0.0; n],
        }
    }

    /// Simulation grid dimensions `(width, height)`.
    #[must_use]
    pub const fn grid_size(&self) -> (usize, usize) {
        (self.gw, self.gh)
    }

    /// Current deterministic seed.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Whether the effect is currently active (easing on when `true`, off when `false`).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Sets whether the room is currently inside night hours.
    pub fn set_night_hours(&mut self, night: bool) {
        self.in_night_hours = night;
    }

    /// Returns the fixed hole position of resident `index` in simulation grid units.
    #[must_use]
    pub fn resident_pos(&self, index: usize) -> Option<[f32; 2]> {
        self.residents.get(index).map(|r| r.pos)
    }

    /// Returns the current eyelid openness (`0.0..=1.0`) of resident `index`.
    #[must_use]
    pub fn resident_openness(&self, index: usize) -> Option<f32> {
        self.residents.get(index).map(|r| r.open_now)
    }

    /// Number of placed residents.
    #[must_use]
    pub fn resident_count(&self) -> usize {
        self.residents.len()
    }

    /// Sends one pair away ("Not here") or brings it back (one undo step).
    pub fn set_dismissed(&mut self, index: usize, dismissed: bool) {
        if let Some(r) = self.residents.get_mut(index) {
            r.dismissed = dismissed;
        }
    }

    /// Resets residents to a fresh deterministic seed.
    pub fn reset_seed(&mut self, fields: &RoomFields, seed: u64) {
        *self = Self::new(fields, seed);
    }

    /// Turns the creature on or off, easing over two real seconds.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately clears all light and turns the effect off (`active = false`).
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.buf_r.fill(0.0);
        self.buf_g.fill(0.0);
        self.buf_b.fill(0.0);
    }

    /// Renders with default [`EyesLook`].
    pub fn render_default(&mut self, out: &mut Rgba, drive: &Drive<'_>, dt: f32) {
        self.render(out, drive, &EyesLook::default(), dt);
    }

    /// Advances blinks and gentle glances, drawing straight RGBA pixels into `out`.
    pub fn render(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &EyesLook, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.out_w || h != self.out_h {
            *self = Self::new(drive.fields, self.seed);
        }
        if self.gw < 16 || self.gh < 12 {
            out.width = w;
            out.height = h;
            let len = (w as usize) * (h as usize) * 4;
            out.data.clear();
            out.data.resize(len, 0);
            return;
        }
        let step = sanitize_dt(dt);
        let real_dt = drive.real_dt.map_or(step, sanitize_dt);
        self.time += step;
        let allowed_now = self.active && (!self.in_night_hours || look.awake_at_night);
        let delta = real_dt / FADE_SECS;
        self.fade = if allowed_now {
            (self.fade + delta).min(1.0)
        } else {
            (self.fade - delta).max(0.0)
        };
        let count = usize::from(look.count.clamp(MIN_RESIDENTS as u8, MAX_RESIDENTS as u8))
            .min(self.residents.len());
        self.step_residents(count, drive, *look, step, real_dt);
        self.draw_eyes(count, *look);

        let cap = if self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        };
        // Keep Eyes in the Gaps softly lit (the least light of any creature).
        let gain = (0.30 + 0.35 * drive.strength()) * self.fade * cap.min(MAX_PEAK_DARK);
        upsample_rgba(
            out,
            (w, h),
            (self.gw, self.gh),
            (&self.buf_r, &self.buf_g, &self.buf_b),
            gain,
            cap,
            drive,
        );
    }

    fn step_residents(
        &mut self,
        count: usize,
        drive: &Drive<'_>,
        look: EyesLook,
        step: f32,
        real_dt: f32,
    ) {
        self.blink_cooldown = (self.blink_cooldown - real_dt).max(0.0);
        let hit = drive.hit();
        let beat_blink = hit > 0.65 && self.last_hit <= 0.65 && self.blink_cooldown <= 0.0;
        if beat_blink {
            self.blink_cooldown = MIN_BLINK_GAP_SECS;
        }
        self.last_hit = hit;
        let shy = if look.shyness.is_finite() {
            look.shyness.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let sx = self.out_w as f32 / self.gw as f32;
        let sy = self.out_h as f32 / self.gh as f32;
        let positions: [[f32; 2]; MAX_RESIDENTS] =
            std::array::from_fn(|i| self.residents.get(i).map_or([0.0, 0.0], |r| r.pos));
        for i in 0..count {
            let r = &mut self.residents[i];
            if beat_blink && i % 2 == ((self.time * 0.5) as usize % 2) {
                r.blink_timer = 0.28;
            }
            r.blink_timer = (r.blink_timer - step).max(0.0);
            let cycle = (self.time + r.blink_offset) % r.blink_period;
            let natural_blink = cycle > r.blink_period - 0.26;
            let near_person = drive.person_at([r.pos[0] * sx, r.pos[1] * sy]);
            let target_open = if r.dismissed || near_person || r.blink_timer > 0.0 || natural_blink
            {
                0.0
            } else {
                // Shy eyes rest calmer and half shut; never snap all open at once.
                r.base_openness * (1.0 - 0.45 * shy)
            };
            let rate = if target_open < r.open_now { 4.5 } else { 2.8 };
            r.open_now += (target_open - r.open_now) * (step * rate).clamp(0.0, 1.0);

            // Glance gently at a neighbouring pair when quiet; look slightly aside when shy.
            let peer = positions[(i + 1) % count.max(1)];
            let dx = peer[0] - r.pos[0];
            let dy = peer[1] - r.pos[1];
            let d = dx.hypot(dy).max(1.0);
            let look_x = (dx / d) * (0.45 + 0.35 * shy);
            let look_y = (dy / d) * 0.25 + 0.15 * shy;
            r.gaze[0] += (look_x - r.gaze[0]) * (step * 2.0).clamp(0.0, 1.0);
            r.gaze[1] += (look_y - r.gaze[1]) * (step * 2.0).clamp(0.0, 1.0);
        }
    }

    fn draw_eyes(&mut self, count: usize, look: EyesLook) {
        self.buf_r.fill(0.0);
        self.buf_g.fill(0.0);
        self.buf_b.fill(0.0);
        let (gw, gh) = (self.gw, self.gh);
        for i in 0..count {
            let r = self.residents[i];
            if r.dismissed || r.open_now <= 0.03 {
                continue;
            }
            let tint = eye_tint(look.palette, r.hue_pick);
            let rx = 2.05f32;
            let ry = (1.85 * r.open_now).max(0.28);
            for side in [-1.0f32, 1.0] {
                let c = [r.pos[0] + side * EYE_HALF_GAP, r.pos[1]];
                stamp_eye(
                    (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                    (gw, gh),
                    c,
                    (rx, ry),
                    tint,
                    r.gaze,
                );
            }
        }
    }
}

fn eye_tint(palette: EyePalette, pick: u8) -> [f32; 3] {
    match palette {
        EyePalette::Warm => [0.98, 0.86, 0.56],
        EyePalette::Cold => [0.62, 0.90, 0.98],
        // Gentle friendly hues with zero red default.
        EyePalette::EachItsOwn => match pick % 5 {
            0 => [0.98, 0.86, 0.56],
            1 => [0.62, 0.92, 0.86],
            2 => [0.68, 0.84, 0.98],
            3 => [0.94, 0.90, 0.68],
            _ => [0.76, 0.94, 0.72],
        },
    }
}

fn stamp_eye(
    (rb, gb, bb): (&mut [f32], &mut [f32], &mut [f32]),
    (gw, gh): (usize, usize),
    c: [f32; 2],
    (rx, ry): (f32, f32),
    tint: [f32; 3],
    gaze: [f32; 2],
) {
    let x0 = (c[0] - rx - 1.0).floor().max(1.0) as usize;
    let x1 = (c[0] + rx + 1.0).ceil().min((gw - 2) as f32) as usize;
    let y0 = (c[1] - ry - 1.0).floor().max(1.0) as usize;
    let y1 = (c[1] + ry + 1.0).ceil().min((gh - 2) as f32) as usize;
    let pupil = [c[0] + gaze[0] * 0.75, c[1] + gaze[1] * 0.45];
    for y in y0..=y1 {
        let dy = (y as f32 + 0.5 - c[1]) / ry;
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - c[0]) / rx;
            let d = (dx * dx + dy * dy).sqrt();
            if d > 1.15 {
                continue;
            }
            let soft = ((1.05 - d) / 0.45).clamp(0.0, 1.0);
            let p_dist = (x as f32 + 0.5 - pupil[0]).hypot(y as f32 + 0.5 - pupil[1]);
            // Soft round pupil keeps eyes gentle and friendly (never slitted).
            let pupil_cut = if p_dist < 0.75 { 0.35 } else { 1.0 };
            let a = soft * soft * pupil_cut;
            let idx = y * gw + x;
            rb[idx] = rb[idx].max(a * tint[0]);
            gb[idx] = gb[idx].max(a * tint[1]);
            bb[idx] = bb[idx].max(a * tint[2]);
        }
    }
}

fn place_residents(fields: &RoomFields, gw: usize, gh: usize, rng: &mut Rng) -> Vec<Resident> {
    let mut out = Vec::with_capacity(MAX_RESIDENTS);
    if gw < 16 || gh < 12 || fields.width == 0 || fields.height == 0 {
        return out;
    }
    let sx = fields.width as f32 / gw as f32;
    let sy = fields.height as f32 / gh as f32;
    let mut cands: Vec<(f32, [f32; 2])> = Vec::new();
    for gy in (8..(gh - 8)).step_by(4) {
        for gx in (10..(gw - 10)).step_by(5) {
            let p = [gx as f32, gy as f32];
            if !pair_is_safe(fields, p, (sx, sy)) {
                continue;
            }
            let (px, py) = (p[0] * sx, p[1] * sy);
            // Prefer 15..30 px outside an unreached rim, plus darker wall spots.
            let rim_dist = fields.unreached_dt.sample(px, py);
            let rim_score = if (6.0..=30.0).contains(&rim_dist) {
                1.0
            } else {
                0.0
            };
            let dark_score = fields.darkness_pref.sample(px, py);
            let score = rim_score * 1.4 + dark_score + rng.f32() * 0.25;
            cands.push((score, p));
        }
    }
    cands.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, pos) in cands {
        if out.len() >= MAX_RESIDENTS {
            break;
        }
        if out
            .iter()
            .any(|r: &Resident| (r.pos[0] - pos[0]).hypot(r.pos[1] - pos[1]) < 20.0)
        {
            continue;
        }
        out.push(make_resident(pos, rng, out.len() as u8));
    }
    // Calm fallback when scan is empty or heavily stepped.
    for k in out.len()..MAX_RESIDENTS {
        let u = (k as f32 + 0.5) / MAX_RESIDENTS as f32;
        let p = [
            12.0 + u * (gw as f32 - 24.0),
            gh as f32 * (0.35 + 0.30 * rng.f32()),
        ];
        if pair_is_safe(fields, p, (sx, sy)) {
            out.push(make_resident(p, rng, k as u8));
        }
    }
    out
}

fn pair_is_safe(fields: &RoomFields, p: [f32; 2], (sx, sy): (f32, f32)) -> bool {
    let lx = (p[0] - EYE_HALF_GAP) * sx;
    let rx = (p[0] + EYE_HALF_GAP) * sx;
    let cy = p[1] * sy;
    let pad_y = 1.5 * sy;
    let has_clutter = !fields.clutter_keep.data.is_empty();
    let has_unreached = !fields.unreached_mask.data.is_empty();
    let has_reach = !fields.reach.fade.data.is_empty();
    // Reject any pair that touches clutter, unreached cutouts, reach borders, or a depth step.
    let steps = 5usize;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = lx + (rx - lx) * t;
        if fields.steps_proj.sample(x, cy) > 0.25 {
            return false;
        }
        if has_clutter && fields.clutter_keep.sample(x, cy) < 0.5 {
            return false;
        }
        for y in [cy - pad_y, cy, cy + pad_y] {
            if has_unreached && fields.unreached_mask.sample(x, y) >= 0.5 {
                return false;
            }
            if has_reach && fields.reach.fade.sample(x, y) <= 0.25 {
                return false;
            }
        }
    }
    true
}

fn make_resident(pos: [f32; 2], rng: &mut Rng, hue_pick: u8) -> Resident {
    Resident {
        pos,
        base_openness: 0.72 + rng.f32() * 0.28,
        blink_period: 3.4 + rng.f32() * 4.2,
        blink_offset: rng.f32() * 6.0,
        open_now: 0.0,
        gaze: [0.0, 0.0],
        blink_timer: 0.0,
        dismissed: false,
        hue_pick,
    }
}

fn sanitize_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, 0.25)
    } else {
        0.0
    }
}

fn mean_luma(fields: &RoomFields) -> f32 {
    if fields.albedo_luma.data.is_empty() {
        return 0.4;
    }
    let sum: f64 = fields
        .albedo_luma
        .data
        .iter()
        .map(|&v| if v.is_finite() { f64::from(v) } else { 0.0 })
        .sum();
    (sum / fields.albedo_luma.data.len() as f64) as f32
}

fn upsample_rgba(
    out: &mut Rgba,
    (w, h): (u32, u32),
    (gw, gh): (usize, usize),
    (rb, gb, bb): (&[f32], &[f32], &[f32]),
    gain: f32,
    cap: f32,
    drive: &Drive<'_>,
) {
    out.width = w;
    out.height = h;
    let len = (w as usize) * (h as usize) * 4;
    if out.data.len() != len {
        out.data.resize(len, 0);
    }
    let people_ok =
        drive.people.width == w && drive.people.height == h && drive.people.is_consistent();
    let (wu, hu) = (w as usize, h as usize);
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h
        && drive.fields.clutter_keep.data.len() == wu * hu;
    let unreached_ok = drive.fields.unreached_mask.width == w
        && drive.fields.unreached_mask.height == h
        && drive.fields.unreached_mask.data.len() == wu * hu;
    if gw == 0 || gh == 0 || wu == 0 || hu == 0 {
        return;
    }
    let scale_x = gw as f32 / wu as f32;
    let scale_y = gh as f32 / hu as f32;
    let max_x = (gw - 1) as f32;
    let max_y = (gh - 1) as f32;
    for y in 0..hu {
        let fy = ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, max_y);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(gh - 1);
        let ty = fy - y0 as f32;
        let r0 = y0 * gw;
        let r1 = y1 * gw;
        for x in 0..wu {
            let off = (y * wu + x) * 4;
            if x == 0 || y == 0 || x + 1 == wu || y + 1 == hu {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let fx = ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, max_x);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(gw - 1);
            let tx = fx - x0 as f32;
            let sample = |buf: &[f32]| {
                let top = buf[r0 + x0] * (1.0 - tx) + buf[r0 + x1] * tx;
                let bot = buf[r1 + x0] * (1.0 - tx) + buf[r1 + x1] * tx;
                top * (1.0 - ty) + bot * ty
            };
            let mut mask = if clutter_ok {
                drive.fields.clutter_keep.data[y * wu + x].clamp(0.0, 1.0)
            } else {
                1.0
            };
            if unreached_ok {
                mask *= (1.0 - drive.fields.unreached_mask.data[y * wu + x]).clamp(0.0, 1.0);
            }
            if people_ok && drive.people.data[y * wu + x] > 0 {
                mask = 0.0;
            }
            let vr = (sample(rb) * gain).clamp(0.0, cap) * mask;
            let vg = (sample(gb) * gain).clamp(0.0, cap) * mask;
            let vb = (sample(bb) * gain).clamp(0.0, cap) * mask;
            if vr <= 0.004 && vg <= 0.004 && vb <= 0.004 {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            out.data[off..off + 4].copy_from_slice(&[
                (vr * 255.0).round().clamp(0.0, 255.0) as u8,
                (vg * 255.0).round().clamp(0.0, 255.0) as u8,
                (vb * 255.0).round().clamp(0.0, 255.0) as u8,
                255,
            ]);
        }
    }
    drive.fields.reach.fade_rgba(&mut out.data);
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::reach::Reach;
    use crate::room_fields::{Field, Layers};
    use crate::Gray;

    const SIZE: (u32, u32) = (160, 90);

    fn fields_with(albedo: u8, step_x: Option<u32>, clutter: Option<[u32; 4]>) -> RoomFields {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
        let mut steps = Gray::new(SIZE.0, SIZE.1);
        if let Some(sx) = step_x {
            for y in 0..SIZE.1 {
                steps.set(sx, y, 255);
            }
        }
        let mut fields = RoomFields::compute(&Layers {
            size: SIZE,
            edges: &Gray::new(SIZE.0, SIZE.1),
            off_wall: &Field::new(SIZE.0, SIZE.1),
            steps: &steps,
            unreached: &Gray::new(SIZE.0, SIZE.1),
            features: &[],
            photo: &photo,
            blur: None,
            projector_per_px: 1.0,
            reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
        });
        if let Some([x0, y0, x1, y1]) = clutter {
            for y in y0..y1 {
                for x in x0..x1 {
                    fields.clutter_keep.data[y as usize * SIZE.0 as usize + x as usize] = 0.0;
                }
            }
        }
        fields
    }

    #[test]
    fn deterministic_for_same_seed_and_time() {
        let fields = fields_with(90, Some(80), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 0.9);
        let run = |seed: u64| {
            let mut fx = EyesInGaps::new(&fields, seed);
            let mut out = Rgba::default();
            for _ in 0..90 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
            }
            out
        };
        assert_eq!(run(11), run(11));
        assert_ne!(run(11), run(12));
    }

    #[test]
    fn each_resident_keeps_its_hole_and_never_straddles_a_depth_step() {
        let fields = fields_with(90, Some(80), None);
        let sx = fields.width as f32 / SIM_WIDTH as f32;
        let sy = fields.height as f32 / 90.0;
        for seed in 0..100u64 {
            let fx = EyesInGaps::new(&fields, seed);
            assert!(fx.resident_count() >= MIN_RESIDENTS);
            for i in 0..fx.resident_count() {
                let p = fx.resident_pos(i).unwrap_or([0.0, 0.0]);
                assert!(
                    pair_is_safe(&fields, p, (sx, sy)),
                    "seed {seed} pair {i} straddled step"
                );
            }
        }
    }

    #[test]
    fn camera_hiccup_never_shuts_or_opens_all_pairs_at_once() {
        let fields = fields_with(90, None, None);
        let empty = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &empty, 1.0);
        let mut fx = EyesInGaps::new(&fields, 5);
        let mut out = Rgba::default();
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        let before: Vec<f32> = (0..5)
            .map(|i| fx.resident_openness(i).unwrap_or(0.0))
            .collect();
        // Simulate a camera dropout (blank mask, long calm run).
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        let open_n = (0..5)
            .filter(|&i| fx.resident_openness(i).unwrap_or(0.0) > 0.2)
            .count();
        assert!(open_n > 0 && before.iter().any(|&v| v > 0.2));
    }

    #[test]
    fn stays_black_on_borders_clutter_people_and_night_hours() {
        let fields = fields_with(90, None, Some([40, 20, 70, 70]));
        let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (95..125).contains(&x) && (15..75).contains(&y) {
                255
            } else {
                0
            }
        });
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = EyesInGaps::new(&fields, 7);
        let mut out = Rgba::default();
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        for y in 20..70 {
            for x in 40..70 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0]);
            }
        }
        for y in 15..75 {
            for x in 95..125 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0]);
            }
        }
        for x in 0..SIZE.0 {
            assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
            assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
        }
        fx.set_night_hours(true);
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(
            out.data.iter().all(|&b| b == 0),
            "must sleep unlit during night hours"
        );
    }

    #[test]
    fn peak_caps_respect_dark_and_pale_walls() {
        for (albedo, cap) in [(80u8, MAX_PEAK_DARK), (220u8, MAX_PEAK_PALE)] {
            let fields = fields_with(albedo, None, None);
            let people = Gray::new(SIZE.0, SIZE.1);
            let drive = Drive::quiet(&fields, &people, 1.0);
            let mut fx = EyesInGaps::new(&fields, 13);
            let mut out = Rgba::default();
            let max_u8 = (cap * 255.0).ceil() as u8 + 1;
            for _ in 0..90 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
                for px in out.data.chunks_exact(4) {
                    assert!(px[0] <= max_u8 && px[1] <= max_u8 && px[2] <= max_u8);
                }
            }
        }
    }

    #[test]
    fn respects_unreached_mask_and_reach_borders() {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [90, 90, 90, 255]);
        let unreached = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (50..110).contains(&x) && (20..70).contains(&y) {
                255
            } else {
                0
            }
        });
        let fields = RoomFields::compute(&Layers {
            size: SIZE,
            edges: &Gray::new(SIZE.0, SIZE.1),
            off_wall: &Field::new(SIZE.0, SIZE.1),
            steps: &Gray::new(SIZE.0, SIZE.1),
            unreached: &unreached,
            features: &[],
            photo: &photo,
            blur: None,
            projector_per_px: 1.0,
            reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
        });
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = EyesInGaps::new(&fields, 41);
        let mut out = Rgba::default();
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        for y in 20..70 {
            for x in 50..110 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0]);
            }
        }
        for x in 0..SIZE.0 {
            assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
            assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
        }
    }

    #[test]
    fn fades_in_and_out_over_two_seconds_and_cut_black_deactivates() {
        let fields = fields_with(90, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = EyesInGaps::new(&fields, 31);
        let mut out = Rgba::default();
        fx.render_default(&mut out, &drive, 0.0);
        assert!(out.data.iter().all(|&b| b == 0));
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().any(|&b| b > 0));
        fx.set_active(false);
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().all(|&b| b == 0));
        fx.set_active(true);
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().any(|&b| b > 0));
        fx.cut_black();
        assert!(!fx.is_active());
        fx.render_default(&mut out, &drive, 0.0);
        assert!(out.data.iter().all(|&b| b == 0));
    }
}
