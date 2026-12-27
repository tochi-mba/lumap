//! *Sing to the door*: pale grains of light gather into Chladni plate figures for a sung or
//! played note, bursting into motion (never a brightness flash) when the note changes.
//!
//! Privacy boundary: only [`NoteReading`] values (pitch, loudness, tonality, onset flag) enter
//! this module. Raw audio samples never touch the simulation or renderer.
//!
//! Photosafety:
//! - Grains are pale, never full white, capped at [`MAX_GRAIN_VALUE`], on pure black.
//! - The outermost 1-pixel border stays pure black for projection surfaces.
//! - Mode changes enforce [`MIN_HOLD_SECS`] (over one third of a second) regardless of the
//!   sensitivity dial so vocal wobble or rapid speech can never flicker.
//! - Note changes burst grain movement while keeping frame brightness nearly flat.

use crate::{AudioPulse, Frame};
use std::f64::consts::PI;

/// Default grain count for crisp nodal lines within a modest CPU budget.
pub const DEFAULT_GRAINS: usize = 4_096;
/// Lowest allowed grain count when configuring a simulation.
pub const MIN_GRAINS: usize = 64;
/// Highest allowed grain count when configuring a simulation.
pub const MAX_GRAINS: usize = 32_768;
/// Maximum grain channel intensity (pale sand, never full white).
pub const MAX_GRAIN_VALUE: f32 = 0.84;
/// Minimum time a Chladni figure must stay locked before another note may replace it,
/// guaranteeing fewer than 3 transitions per second for photosensitive safety.
pub const MIN_HOLD_SECS: f64 = 0.35;
/// Seconds of continuous silence before the editor may prompt "Sing louder or come closer".
pub const QUIET_HINT_SECS: f64 = 10.0;
/// Seconds between gentle mode changes when autonomous tile preview drift is enabled.
pub const AUTONOMOUS_HOLD_SECS: f64 = 4.0;

const MIN_FREQ_HZ: f32 = 80.0;
const MAX_FREQ_HZ: f32 = 1_200.0;
const PITCH_RING_LEN: usize = 16;
const SAND_TINT: [f32; 3] = [1.0, 0.96, 0.88];
const MAX_MODE_INDEX: u8 = 9;
const MAX_ASPECT: f64 = 4.0;

/// A single privacy-safe note summary produced by a future mic reader or a test harness.
///
/// Contains no audio samples: only detected fundamental frequency, loudness, harmonicity
/// (tonality), and whether a sharp onset transient occurred.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteReading {
    /// Detected pitch in Hz, or `None` when unvoiced or silent.
    pub freq_hz: Option<f32>,
    /// Normalised loudness in `0.0..=1.0`.
    pub level: f32,
    /// Harmonic clarity / periodicity in `0.0..=1.0` (low for speech fricatives and slams).
    pub tonality: f32,
    /// True when the detector observed a sudden broadband energy spike (e.g. a door slam).
    pub is_onset: bool,
}

impl NoteReading {
    /// A completely silent reading.
    pub const SILENT: Self = Self {
        freq_hz: None,
        level: 0.0,
        tonality: 0.0,
        is_onset: false,
    };

    /// Constructs a clean sustained pitched reading with high tonality.
    #[must_use]
    pub const fn pitched(freq_hz: f32, level: f32) -> Self {
        Self {
            freq_hz: Some(freq_hz),
            level,
            tonality: 0.92,
            is_onset: false,
        }
    }

    /// Returns a sanitised copy with non-finite values replaced by silence.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let level = sanitize_unit(self.level);
        let tonality = sanitize_unit(self.tonality);
        let freq_hz = self
            .freq_hz
            .filter(|f| f.is_finite() && *f > 20.0 && *f < 8_000.0);
        Self {
            freq_hz,
            level,
            tonality,
            is_onset: self.is_onset,
        }
    }
}

/// Mode pair `(n, m)` defining one Chladni plate figure.
///
/// Always satisfies `1 <= n < m <= 9` so the nodal equation is never identically zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChladniMode {
    /// First modal index.
    pub n: u8,
    /// Second modal index (strictly greater than `n`).
    pub m: u8,
}

impl ChladniMode {
    /// Default calm starting figure.
    pub const DEFAULT: Self = Self { n: 1, m: 2 };

    /// Creates a valid mode pair, clamping and ordering indices so `1 <= n < m <= 9`.
    #[must_use]
    pub fn new(n: u8, m: u8) -> Self {
        let a = n.clamp(1, MAX_MODE_INDEX);
        let b = m.clamp(1, MAX_MODE_INDEX);
        if a < b {
            Self { n: a, m: b }
        } else if b < a {
            Self { n: b, m: a }
        } else if a < MAX_MODE_INDEX {
            Self { n: a, m: a + 1 }
        } else {
            Self { n: a - 1, m: a }
        }
    }
}

/// What [`NoteGate::update`] reports for the current step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateOutput {
    /// Currently locked pitched note in Hz, or `None` while silent.
    pub active_freq_hz: Option<f32>,
    /// Currently locked Chladni mode for the active surface aspect ratio.
    pub active_mode: ChladniMode,
    /// True on the single step where a newly confirmed note changed the locked mode.
    pub changed: bool,
    /// True once silence has lasted at least [`QUIET_HINT_SECS`].
    pub quiet_hint: bool,
    /// Whether the current reading was judged to be sustained singing/playing.
    pub accepted_sample: bool,
}

/// Tuned thresholds derived from the "How easily it answers" sensitivity dial (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct GateThresholds {
    min_level: f32,
    min_tonality: f32,
    max_drift_cents: f32,
    confirm_secs: f64,
}

impl GateThresholds {
    fn from_sensitivity(sensitivity: f32) -> Self {
        let s = if sensitivity.is_finite() {
            sensitivity.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let lerp = |lo: f32, hi: f32| lo + (hi - lo) * s;
        Self {
            min_level: lerp(0.16, 0.03),
            min_tonality: lerp(0.78, 0.52),
            max_drift_cents: lerp(28.0, 65.0),
            confirm_secs: f64::from(lerp(0.26, 0.10)),
        }
    }
}

/// Pitch-stability and harmonicity gate that rejects speech, door slams, and silence.
///
/// Uses only fixed-size stack state (zero heap allocations).
#[derive(Debug, Clone)]
pub struct NoteGate {
    thresholds: GateThresholds,
    aspect: f64,
    ring_semitones: [f32; PITCH_RING_LEN],
    ring_len: usize,
    ring_head: usize,
    candidate_secs: f64,
    hold_elapsed: f64,
    silence_secs: f64,
    active_freq_hz: Option<f32>,
    active_mode: ChladniMode,
    accepted_transitions: u64,
    rejected_samples: u64,
}

impl NoteGate {
    /// Creates a new gate for a surface with width-to-height ratio `aspect` and sensitivity
    /// dial in `0.0..=1.0` (`0.5` is the default).
    #[must_use]
    pub fn new(aspect: f64, sensitivity: f32) -> Self {
        Self {
            thresholds: GateThresholds::from_sensitivity(sensitivity),
            aspect: clamp_aspect(aspect),
            ring_semitones: [0.0; PITCH_RING_LEN],
            ring_len: 0,
            ring_head: 0,
            candidate_secs: 0.0,
            hold_elapsed: MIN_HOLD_SECS,
            silence_secs: 0.0,
            active_freq_hz: None,
            active_mode: ChladniMode::DEFAULT,
            accepted_transitions: 0,
            rejected_samples: 0,
        }
    }

    /// Updates the "How easily it answers" dial (`0.0..=1.0`). Never lowers [`MIN_HOLD_SECS`].
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        self.thresholds = GateThresholds::from_sensitivity(sensitivity);
    }

    /// Updates the surface width-to-height ratio used when mapping pitch to a [`ChladniMode`].
    pub fn set_aspect(&mut self, aspect: f64) {
        self.aspect = clamp_aspect(aspect);
        if let Some(hz) = self.active_freq_hz {
            self.active_mode = note_to_mode(hz, self.aspect);
        }
    }

    /// Total number of confirmed mode transitions accepted so far.
    #[must_use]
    pub const fn accepted_transitions(&self) -> u64 {
        self.accepted_transitions
    }

    /// Total number of non-silent samples rejected as speech, slam, or unstable pitch.
    #[must_use]
    pub const fn rejected_samples(&self) -> u64 {
        self.rejected_samples
    }

    /// Seconds of continuous silence seen since the last accepted sustained reading.
    #[must_use]
    pub const fn silence_secs(&self) -> f64 {
        self.silence_secs
    }

    /// Feeds one [`NoteReading`] over elapsed time `dt` (seconds).
    pub fn update(&mut self, raw: NoteReading, dt: f64) -> GateOutput {
        let dt = sanitize_dt(dt);
        let reading = raw.sanitized();
        self.hold_elapsed = (self.hold_elapsed + dt).min(3_600.0);

        if reading.level < self.thresholds.min_level {
            self.reset_candidate();
            self.silence_secs = (self.silence_secs + dt).min(3_600.0);
            return self.output(false, false);
        }

        // Reject sharp broadband onsets (door slams) and unvoiced/noisy frames (speech noise).
        let Some(freq_hz) = reading.freq_hz else {
            self.reject(dt);
            return self.output(false, false);
        };
        if reading.is_onset || reading.tonality < self.thresholds.min_tonality {
            self.reject(dt);
            return self.output(false, false);
        }

        let semi = hz_to_semitones(freq_hz);
        if !self.push_candidate(semi, dt) {
            self.reject(dt);
            return self.output(false, false);
        }

        // Only consider locking once the candidate stayed steady for `confirm_secs`.
        if self.candidate_secs < self.thresholds.confirm_secs {
            return self.output(false, true);
        }

        self.silence_secs = 0.0;
        let median_hz = semitones_to_hz(self.candidate_mean());
        let next_mode = note_to_mode(median_hz, self.aspect);

        let is_first = self.active_freq_hz.is_none();
        let mode_differs = next_mode != self.active_mode;
        let can_switch = self.hold_elapsed >= MIN_HOLD_SECS;

        if (is_first || mode_differs) && can_switch {
            self.active_freq_hz = Some(median_hz);
            self.active_mode = next_mode;
            self.hold_elapsed = 0.0;
            self.accepted_transitions = self.accepted_transitions.saturating_add(1);
            return self.output(true, true);
        }

        if !mode_differs {
            self.active_freq_hz = Some(median_hz);
        }
        self.output(false, true)
    }

    fn reject(&mut self, dt: f64) {
        self.rejected_samples = self.rejected_samples.saturating_add(1);
        self.reset_candidate();
        self.silence_secs = (self.silence_secs + dt).min(3_600.0);
    }

    fn reset_candidate(&mut self) {
        self.ring_len = 0;
        self.ring_head = 0;
        self.candidate_secs = 0.0;
    }

    /// Pushes `semi` into the stability window; returns `false` if pitch spread exceeds threshold.
    fn push_candidate(&mut self, semi: f32, dt: f64) -> bool {
        if self.ring_len > 0 {
            let mut min_s = semi;
            let mut max_s = semi;
            for i in 0..self.ring_len {
                let s = self.ring_semitones[i];
                min_s = min_s.min(s);
                max_s = max_s.max(s);
            }
            let spread_cents = (max_s - min_s) * 100.0;
            if spread_cents > self.thresholds.max_drift_cents {
                // Start a fresh candidate at the new pitch so a genuine sustained jump can lock.
                self.reset_candidate();
                self.ring_semitones[0] = semi;
                self.ring_len = 1;
                self.ring_head = 1;
                self.candidate_secs = dt;
                return false;
            }
        }
        self.ring_semitones[self.ring_head] = semi;
        self.ring_head = (self.ring_head + 1) % PITCH_RING_LEN;
        if self.ring_len < PITCH_RING_LEN {
            self.ring_len += 1;
        }
        self.candidate_secs = (self.candidate_secs + dt).min(10.0);
        true
    }

    fn candidate_mean(&self) -> f32 {
        if self.ring_len == 0 {
            return 0.0;
        }
        let mut sum = 0.0_f32;
        for i in 0..self.ring_len {
            sum += self.ring_semitones[i];
        }
        sum / self.ring_len as f32
    }

    const fn output(&self, changed: bool, accepted_sample: bool) -> GateOutput {
        GateOutput {
            active_freq_hz: self.active_freq_hz,
            active_mode: self.active_mode,
            changed,
            quiet_hint: self.silence_secs >= QUIET_HINT_SECS,
            accepted_sample,
        }
    }
}

/// Maps a frequency in Hz and surface width-to-height ratio to a distinct [`ChladniMode`].
///
/// Low notes choose broad low-order nodal lines; high notes choose fine high-order nets.
/// Mode pairs are ranked by rectangular plate eigenfrequency `(n / aspect)^2 + m^2` so a tall
/// door and a wide panel answer the same note with different figures.
#[must_use]
pub fn note_to_mode(freq_hz: f32, aspect: f64) -> ChladniMode {
    if !freq_hz.is_finite() {
        return ChladniMode::DEFAULT;
    }
    let hz = f64::from(freq_hz.clamp(MIN_FREQ_HZ, MAX_FREQ_HZ));
    let t =
        (hz / f64::from(MIN_FREQ_HZ)).ln() / (f64::from(MAX_FREQ_HZ) / f64::from(MIN_FREQ_HZ)).ln();
    let a = clamp_aspect(aspect);
    let min_eigen = 5.0_f64;
    let max_eigen = 110.0_f64;
    let target = min_eigen + t * (max_eigen - min_eigen);
    let mut best = ChladniMode::DEFAULT;
    let mut best_err = f64::INFINITY;
    for n in 1..MAX_MODE_INDEX {
        for m in (n + 1)..=MAX_MODE_INDEX {
            let nf = f64::from(n) / a;
            let mf = f64::from(m);
            let eigen = nf * nf + mf * mf;
            let err = (eigen - target).abs();
            if err < best_err {
                best_err = err;
                best = ChladniMode { n, m };
            }
        }
    }
    best
}

/// Evaluates the Chladni standing-wave amplitude at normalised plate coordinate `(u, v) in [0, 1]`.
///
/// Returns a value in `-2.0..=2.0`. Nodal lines where sand comes to rest satisfy `amplitude == 0.0`.
#[must_use]
pub fn chladni_amplitude(u: f64, v: f64, mode: ChladniMode) -> f64 {
    let n = f64::from(mode.n) * PI;
    let m = f64::from(mode.m) * PI;
    (n * u).cos() * (m * v).cos() - (m * u).cos() * (n * v).cos()
}

/// Evaluates `(amplitude, df/du, df/dv)` analytically for gradient-descent grain motion.
#[must_use]
pub fn chladni_amplitude_and_grad(u: f64, v: f64, mode: ChladniMode) -> (f64, f64, f64) {
    let n = f64::from(mode.n) * PI;
    let m = f64::from(mode.m) * PI;
    let (snu, cnu) = (n * u).sin_cos();
    let (smu, cmu) = (m * u).sin_cos();
    let (snv, cnv) = (n * v).sin_cos();
    let (smv, cmv) = (m * v).sin_cos();

    let f = cnu * cmv - cmu * cnv;
    let df_du = -n * snu * cmv + m * smu * cnv;
    let df_dv = -m * cnu * smv + n * cmu * snv;
    (f, df_du, df_dv)
}

/// Snapshot of simulation metrics useful for tests and editor diagnostics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimStats {
    /// Active Chladni mode being drawn.
    pub mode: ChladniMode,
    /// Mean `|chladni_amplitude|` across all grains (small once a figure has formed).
    pub mean_nodal_error: f64,
    /// Whether the editor should show "Sing louder or come closer".
    pub quiet_hint: bool,
    /// Total mode changes triggered so far.
    pub mode_changes: u64,
}

/// Pre-allocated CPU particle simulation for *Sing to the door*.
///
/// Allocates its grain buffers once in [`Self::new`]; [`Self::step`] and [`Self::render_into`]
/// perform zero heap allocations.
#[derive(Debug, Clone)]
pub struct SingDoorSim {
    count: usize,
    aspect: f64,
    x: Vec<f32>,
    y: Vec<f32>,
    vx: Vec<f32>,
    vy: Vec<f32>,
    rng: u64,
    gate: NoteGate,
    mode: ChladniMode,
    mode_changes: u64,
    fallback_hold: f64,
    autonomous_drift: bool,
    autonomous_index: usize,
    quiet_settled: bool,
}

impl SingDoorSim {
    /// Creates a new scattered grain simulation with deterministic `seed`.
    #[must_use]
    pub fn new(grain_count: usize, aspect: f64, sensitivity: f32, seed: u64) -> Self {
        let count = grain_count.clamp(MIN_GRAINS, MAX_GRAINS);
        let aspect = clamp_aspect(aspect);
        let mut rng = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        let mut x = Vec::with_capacity(count);
        let mut y = Vec::with_capacity(count);
        for _ in 0..count {
            x.push(0.03 + 0.94 * next_unit_f32(&mut rng));
            y.push(0.03 + 0.94 * next_unit_f32(&mut rng));
        }
        Self {
            count,
            aspect,
            x,
            y,
            vx: vec![0.0; count],
            vy: vec![0.0; count],
            rng,
            gate: NoteGate::new(aspect, sensitivity),
            mode: ChladniMode::DEFAULT,
            mode_changes: 0,
            fallback_hold: 0.0,
            autonomous_drift: false,
            autonomous_index: 0,
            quiet_settled: true,
        }
    }

    /// Creates a simulation using [`DEFAULT_GRAINS`] and default sensitivity (`0.5`).
    #[must_use]
    pub fn with_defaults(aspect: f64, seed: u64) -> Self {
        Self::new(DEFAULT_GRAINS, aspect, 0.5, seed)
    }

    /// Enables or disables slow autonomous figures when neither mic nor music is active.
    #[must_use]
    pub const fn with_autonomous_drift(mut self, enabled: bool) -> Self {
        self.autonomous_drift = enabled;
        self
    }

    /// Sets the "How easily it answers" sensitivity dial (`0.0..=1.0`).
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        self.gate.set_sensitivity(sensitivity);
    }

    /// Updates the surface aspect ratio (`width / height`).
    pub fn set_aspect(&mut self, aspect: f64) {
        self.aspect = clamp_aspect(aspect);
        self.gate.set_aspect(self.aspect);
    }

    /// Number of simulated sand grains.
    #[must_use]
    pub const fn grain_count(&self) -> usize {
        self.count
    }

    /// Current Chladni mode.
    #[must_use]
    pub const fn mode(&self) -> ChladniMode {
        self.mode
    }

    /// Direct read-only access to the embedded [`NoteGate`].
    #[must_use]
    pub const fn gate(&self) -> &NoteGate {
        &self.gate
    }

    /// True when the simulation is coasting calmly into rest (neither mic nor music exciting it).
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.quiet_settled
    }

    /// Current simulation metrics for tests and editor status.
    #[must_use]
    pub fn stats(&self) -> SimStats {
        let mut err_sum = 0.0_f64;
        for i in 0..self.count {
            err_sum +=
                chladni_amplitude(f64::from(self.x[i]), f64::from(self.y[i]), self.mode).abs();
        }
        SimStats {
            mode: self.mode,
            mean_nodal_error: err_sum / self.count as f64,
            quiet_hint: self.gate.silence_secs() >= QUIET_HINT_SECS,
            mode_changes: self.mode_changes,
        }
    }

    /// Advances the simulation by `dt` seconds with a mic [`NoteReading`] and show [`AudioPulse`].
    ///
    /// Performs zero heap allocations.
    pub fn step(&mut self, dt: f64, reading: NoteReading, pulse: AudioPulse) {
        let dt = sanitize_dt(dt);
        if dt == 0.0 {
            return;
        }
        let pulse = pulse.clamped();
        let gate_out = self.gate.update(reading, dt);
        self.fallback_hold = (self.fallback_hold + dt).min(3_600.0);

        let mut excited = gate_out.accepted_sample;
        let mut burst = false;

        if gate_out.changed && gate_out.active_mode != self.mode {
            self.mode = gate_out.active_mode;
            self.mode_changes = self.mode_changes.saturating_add(1);
            self.fallback_hold = 0.0;
            burst = true;
        } else if gate_out.active_freq_hz.is_none() || self.gate.silence_secs() > 0.4 {
            if let Some(next_mode) = self.fallback_mode(pulse) {
                if next_mode != self.mode {
                    self.mode = next_mode;
                    self.mode_changes = self.mode_changes.saturating_add(1);
                    self.fallback_hold = 0.0;
                    burst = true;
                }
                excited = pulse.bass > 0.05 || self.autonomous_drift;
            }
        }

        if burst {
            self.apply_burst();
        }

        self.quiet_settled = !excited;
        self.integrate_grains(dt, excited);
    }

    /// Renders the current grain state into a caller-owned RGBA8 buffer (`width * height * 4`).
    ///
    /// Performs zero heap allocations. Keeps the outer 1-pixel border true black and caps grain
    /// brightness at [`MAX_GRAIN_VALUE`] (never full white).
    pub fn render_into(&self, rgba: &mut [u8], width: u32, height: u32, color: [f32; 4]) {
        let (w, h) = (width as usize, height as usize);
        let needed = w.saturating_mul(h).saturating_mul(4);
        if w < 3 || h < 3 || rgba.len() < needed {
            return;
        }
        let alpha = (sanitize_unit(color[3]) * 255.0).round() as u8;
        let tint = [
            sanitize_unit(color[0]) * SAND_TINT[0] * MAX_GRAIN_VALUE,
            sanitize_unit(color[1]) * SAND_TINT[1] * MAX_GRAIN_VALUE,
            sanitize_unit(color[2]) * SAND_TINT[2] * MAX_GRAIN_VALUE,
        ];
        let max_rgb = [
            (tint[0] * 255.0).round() as u8,
            (tint[1] * 255.0).round() as u8,
            (tint[2] * 255.0).round() as u8,
        ];

        // Clear to black with constant frame alpha so the outer 1-pixel border stays pure black.
        for px in rgba[..needed].chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = alpha;
        }

        // Scale per-grain step gently with pixel density so tiny test frames do not saturate flat
        // while 960x540 frames display crisp pale sand dots.
        let area = (w * h) as f32;
        let density_step = (area / (self.count as f32 * 4.5)).clamp(0.14, 0.55);
        let add_r = (tint[0] * density_step * 255.0).round().max(1.0) as u8;
        let add_g = (tint[1] * density_step * 255.0).round().max(1.0) as u8;
        let add_b = (tint[2] * density_step * 255.0).round().max(1.0) as u8;

        let inner_w = (w - 3) as f32;
        let inner_h = (h - 3) as f32;
        for i in 0..self.count {
            let px = (1.0 + self.x[i].clamp(0.0, 1.0) * inner_w).round() as usize;
            let py = (1.0 + self.y[i].clamp(0.0, 1.0) * inner_h).round() as usize;
            let off = (py * w + px) * 4;
            rgba[off] = rgba[off].saturating_add(add_r).min(max_rgb[0]);
            rgba[off + 1] = rgba[off + 1].saturating_add(add_g).min(max_rgb[1]);
            rgba[off + 2] = rgba[off + 2].saturating_add(add_b).min(max_rgb[2]);
        }
    }

    /// Convenience wrapper allocating a fresh [`Frame`] and calling [`Self::render_into`].
    #[must_use]
    pub fn render_frame(&self, width: u32, height: u32, color: [f32; 4]) -> Frame {
        let (w, h) = (width.max(3), height.max(3));
        let mut rgba = vec![0_u8; (w as usize) * (h as usize) * 4];
        self.render_into(&mut rgba, w, h, color);
        Frame {
            width: w,
            height: h,
            rgba,
        }
    }

    fn fallback_mode(&mut self, pulse: AudioPulse) -> Option<ChladniMode> {
        if pulse.bass > 0.05 && self.fallback_hold >= MIN_HOLD_SECS {
            let freq = MIN_FREQ_HZ
                + (MAX_FREQ_HZ - MIN_FREQ_HZ) * (0.15 + 0.75 * pulse.bass.clamp(0.0, 1.0));
            return Some(note_to_mode(freq, self.aspect));
        }
        if self.autonomous_drift && self.fallback_hold >= AUTONOMOUS_HOLD_SECS {
            const DRIFT_FREQS: [f32; 6] = [130.8, 196.0, 261.6, 392.0, 523.3, 329.6];
            let freq = DRIFT_FREQS[self.autonomous_index % DRIFT_FREQS.len()];
            self.autonomous_index = self.autonomous_index.wrapping_add(1);
            return Some(note_to_mode(freq, self.aspect));
        }
        None
    }

    fn apply_burst(&mut self) {
        for i in 0..self.count {
            let dx = self.x[i] - 0.5;
            let dy = self.y[i] - 0.5;
            let len = dx.hypot(dy).max(0.02);
            let radial = 0.28 + 0.35 * next_unit_f32(&mut self.rng);
            let swirl = (next_unit_f32(&mut self.rng) - 0.5) * 0.45;
            self.vx[i] += (dx / len) * radial - (dy / len) * swirl;
            self.vy[i] += (dy / len) * radial + (dx / len) * swirl;
        }
    }

    fn integrate_grains(&mut self, dt: f64, excited: bool) {
        let dt_f = dt as f32;
        let mode = self.mode;
        let (pull_gain, damping, jitter) = if excited {
            (18.0_f64, (-7.5 * dt).exp() as f32, 0.35_f32)
        } else {
            // In silence the last figure settles smoothly and stays put.
            (3.5_f64, (-9.5 * dt).exp() as f32, 0.0_f32)
        };

        for i in 0..self.count {
            let ux = f64::from(self.x[i]);
            let vy = f64::from(self.y[i]);
            let (f, df_du, df_dv) = chladni_amplitude_and_grad(ux, vy, mode);
            let mag = df_du.hypot(df_dv).max(0.25);
            // Softly cap effective spring stiffness on high-order modes so grains settle cleanly
            // onto fine nodal nets without oscillating across them.
            let pull = pull_gain * f / (1.0 + 0.25 * mag);

            let ax = (-pull * (df_du / mag)) as f32;
            let ay = (-pull * (df_dv / mag)) as f32;

            let jx = if jitter > 0.0 {
                (next_unit_f32(&mut self.rng) - 0.5) * jitter * (f.abs() as f32)
            } else {
                0.0
            };
            let jy = if jitter > 0.0 {
                (next_unit_f32(&mut self.rng) - 0.5) * jitter * (f.abs() as f32)
            } else {
                0.0
            };

            let mut vx = (self.vx[i] + ax * dt_f + jx * dt_f.sqrt()) * damping;
            let mut vy_vel = (self.vy[i] + ay * dt_f + jy * dt_f.sqrt()) * damping;

            let mut nx = self.x[i] + vx * dt_f;
            let mut ny = self.y[i] + vy_vel * dt_f;

            if nx < 0.01 {
                nx = 0.01 + (0.01 - nx).min(0.05);
                vx = -vx * 0.4;
            } else if nx > 0.99 {
                nx = 0.99 - (nx - 0.99).min(0.05);
                vx = -vx * 0.4;
            }
            if ny < 0.01 {
                ny = 0.01 + (0.01 - ny).min(0.05);
                vy_vel = -vy_vel * 0.4;
            } else if ny > 0.99 {
                ny = 0.99 - (ny - 0.99).min(0.05);
                vy_vel = -vy_vel * 0.4;
            }

            (self.x[i], self.y[i], self.vx[i], self.vy[i]) = (nx, ny, vx, vy_vel);
        }
    }
}

#[inline]
fn clamp_aspect(aspect: f64) -> f64 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(1.0 / MAX_ASPECT, MAX_ASPECT)
    } else {
        1.0
    }
}

#[inline]
fn sanitize_dt(dt: f64) -> f64 {
    if dt.is_finite() && dt > 0.0 {
        dt.min(0.1)
    } else {
        0.0
    }
}

#[inline]
fn sanitize_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
fn hz_to_semitones(hz: f32) -> f32 {
    12.0 * (hz / 440.0).log2()
}

#[inline]
fn semitones_to_hz(semi: f32) -> f32 {
    440.0 * (semi / 12.0).exp2()
}

/// Fast deterministic `splitmix64` returning a value in `0.0..1.0`.
#[inline]
fn next_unit_f32(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) * (1.0 / 16_777_216.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    const DT: f64 = 1.0 / 30.0;

    fn frame_mean_wcag(frame: &Frame) -> f64 {
        let lin = |c: u8| {
            let v = f64::from(c) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let mut sum = 0.0_f64;
        let pixels = (frame.width as usize) * (frame.height as usize);
        for px in frame.rgba.chunks_exact(4) {
            sum += 0.2126 * lin(px[0]) + 0.7152 * lin(px[1]) + 0.0722 * lin(px[2]);
        }
        sum / pixels.max(1) as f64
    }

    #[test]
    fn determinism_same_seed_gives_identical_frames() {
        let mut a = SingDoorSim::new(512, 0.5, 0.5, 42);
        let mut b = SingDoorSim::new(512, 0.5, 0.5, 42);
        let note = NoteReading::pitched(261.6, 0.6);
        for _ in 0..30 {
            a.step(DT, note, AudioPulse::QUIET);
            b.step(DT, note, AudioPulse::QUIET);
        }
        assert_eq!(a.render_frame(64, 96, WHITE), b.render_frame(64, 96, WHITE));
    }

    #[test]
    fn low_and_high_notes_and_surface_aspect_produce_distinct_modes() {
        let low = note_to_mode(110.0, 1.0);
        let high = note_to_mode(880.0, 1.0);
        assert!(low.n + low.m < high.n + high.m);

        let door = note_to_mode(293.7, 0.45);
        let wide = note_to_mode(293.7, 2.2);
        assert_ne!(door, wide);
    }

    #[test]
    fn held_note_gathers_grains_onto_nodal_lines_within_one_second() {
        let mut sim = SingDoorSim::new(1_024, 1.0, 0.5, 7);
        let note = NoteReading::pitched(220.0, 0.7);
        // Lock the target mode first, then measure nodal error drop over 1 second.
        for _ in 0..6 {
            sim.step(DT, note, AudioPulse::QUIET);
        }
        let before = sim.stats().mean_nodal_error;
        for _ in 0..30 {
            sim.step(DT, note, AudioPulse::QUIET);
        }
        let after = sim.stats().mean_nodal_error;
        assert!(
            after < before * 0.45,
            "expected nodal error to drop sharply: before={before:.3}, after={after:.3}"
        );
    }

    #[test]
    fn speech_door_slam_and_silence_never_trigger_mode_changes() {
        let mut gate = NoteGate::new(0.5, 0.5);
        // Seed an active figure with one clean held note so we measure false *changes*.
        for _ in 0..10 {
            gate.update(NoteReading::pitched(220.0, 0.65), DT);
        }
        let initial_transitions = gate.accepted_transitions();
        let mut false_changes = 0_usize;

        // 300 frames (10 s) of gliding speech with unvoiced consonant gaps.
        let mut speech_frames = 0_usize;
        for i in 0..300 {
            let phase = i % 9;
            let reading = if phase == 0 || phase == 5 {
                NoteReading {
                    freq_hz: None,
                    level: 0.45,
                    tonality: 0.22,
                    is_onset: false,
                }
            } else {
                speech_frames += 1;
                let glide_hz = 150.0 + ((i as f32) * 37.0).sin().abs() * 140.0;
                NoteReading {
                    freq_hz: Some(glide_hz),
                    level: 0.55,
                    tonality: 0.58,
                    is_onset: phase == 1,
                }
            };
            if gate.update(reading, DT).changed {
                false_changes += 1;
            }
        }
        // Loud broadband door slam burst lasting 0.1 s.
        for j in 0..3 {
            let slam = NoteReading {
                freq_hz: Some(120.0),
                level: 0.98,
                tonality: 0.15,
                is_onset: j == 0,
            };
            if gate.update(slam, DT).changed {
                false_changes += 1;
            }
        }
        assert_eq!(false_changes, 0);
        assert!(speech_frames > 0);
        assert_eq!(gate.accepted_transitions(), initial_transitions);

        // 10+ seconds of silence raises quiet_hint without changing mode.
        let mut last = gate.update(NoteReading::SILENT, DT);
        for _ in 0..320 {
            last = gate.update(NoteReading::SILENT, DT);
        }
        assert!(last.quiet_hint);
        assert!(!last.changed);
    }

    #[test]
    fn rapid_wobble_respects_min_hold_and_keeps_luminance_steady() {
        let mut sim = SingDoorSim::new(1_024, 1.0, 1.0, 99);
        let mut prev_lum = frame_mean_wcag(&sim.render_frame(64, 64, WHITE));
        let mut max_step = 0.0_f64;
        let mut changes = 0_u64;

        // Try to force alternating notes faster than 3 Hz for 2 full seconds.
        for i in 0..60 {
            let hz = if (i / 3) % 2 == 0 { 164.8 } else { 587.3 };
            let prev = sim.stats().mode_changes;
            sim.step(DT, NoteReading::pitched(hz, 0.8), AudioPulse::QUIET);
            changes += sim.stats().mode_changes - prev;
            let lum = frame_mean_wcag(&sim.render_frame(64, 64, WHITE));
            max_step = max_step.max((lum - prev_lum).abs());
            prev_lum = lum;
        }
        assert!(changes <= 5, "too many transitions in 2 s: {changes}");
        assert!(max_step < 0.08, "luminance stepped too far: {max_step:.4}");
    }

    #[test]
    fn pale_ceiling_and_black_outer_border_hold_on_degenerate_inputs() {
        let mut sim = SingDoorSim::new(256, f64::NAN, f32::INFINITY, 0);
        sim.step(
            f64::NAN,
            NoteReading {
                freq_hz: Some(f32::INFINITY),
                level: f32::NAN,
                tonality: f32::NEG_INFINITY,
                is_onset: false,
            },
            AudioPulse::QUIET,
        );
        let frame = sim.render_frame(48, 32, WHITE);
        let max_allowed = (MAX_GRAIN_VALUE * 255.0).round() as u8;
        for y in 0..frame.height {
            for x in 0..frame.width {
                let px = frame.pixel(i64::from(x), i64::from(y));
                if x == 0 || y == 0 || x + 1 == frame.width || y + 1 == frame.height {
                    assert_eq!([px[0], px[1], px[2]], [0, 0, 0]);
                } else {
                    assert!(px[0] <= max_allowed && px[1] <= max_allowed && px[2] <= max_allowed);
                }
            }
        }
    }

    #[test]
    fn silence_settles_without_changing_mode_and_autonomous_mode_drifts_slowly() {
        let mut calm = SingDoorSim::new(256, 1.0, 0.5, 11);
        let note = NoteReading::pitched(329.6, 0.7);
        for _ in 0..10 {
            calm.step(DT, note, AudioPulse::QUIET);
        }
        let locked = calm.mode();
        for _ in 0..90 {
            calm.step(DT, NoteReading::SILENT, AudioPulse::QUIET);
        }
        assert_eq!(calm.mode(), locked);

        let mut tile = SingDoorSim::new(256, 1.0, 0.5, 11).with_autonomous_drift(true);
        let start = tile.mode();
        for _ in 0..150 {
            tile.step(DT, NoteReading::SILENT, AudioPulse::QUIET);
        }
        assert_ne!(tile.mode(), start);
    }
}
