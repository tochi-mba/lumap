//! Real-time beat, tempo, and spectrum ear for live system audio (`SystemSound`).
//!
//! [`LiveEar`] consumes mono `f32` PCM chunks, steps through 1 024-sample Hann-windowed FFT
//! frames with ~10 ms hops, extracts 16 perceptual frequency bands ([`crate::bands::Bands`]) plus
//! 4 onset band groups (`kick`, `low`, `mid`, `high`), computes SuperFlux-style maximum-filtered
//! spectral flux rises, and runs a 6-second predominant-local-pulse (PLP) tempogram to track
//! tempo and beat phase. A predictive phase oscillator advances smoothly between beats and gently
//! steers toward the PLP phase so looks land on the beat rather than behind it.
//!
//! Outputs [`SongPlace`] (`known = true` once 8 beats in a row agree), 16-band spectrum, 4-band
//! energies, instantaneous peak, bar energy, and decaying beat hit.

use crate::bands::{band_centre, Bands, BANDS};
use crate::song_lock::SongPlace;
use std::collections::VecDeque;
use std::f64::consts::TAU;

/// FFT window length in samples (~21.3 ms at 48 kHz).
pub const WIN: usize = 1024;
/// Nominal hop duration in seconds (~10 ms).
const HOP_SECS: f64 = 0.010;
/// Seconds of onset history examined by the local-pulse tracker.
const PLP_WINDOW_SECS: f64 = 6.0;
/// Number of consecutive agreeing beats required before `known` turns `true`.
pub const AGREEING_BEATS_FOR_KNOWN: u32 = 8;
/// Number of log-spaced bands used for `SuperFlux` onset detection.
const FLUX_BANDS: usize = 64;
/// Decibel dynamic range for the 16-band spectrum (matches [`crate::bands`]).
const FLOOR_DB: f64 = 48.0;
/// Minimum BPM candidate tracked by the local-pulse tempogram.
const MIN_BPM: f64 = 75.0;
/// Maximum BPM candidate tracked by the local-pulse tempogram.
const MAX_BPM: f64 = 195.0;
/// Minimum periodicity clarity required to lock or steer phase.
const MIN_CLARITY: f64 = 0.20;
/// Seconds of silence before beat lock resets (`known = false`).
const SILENCE_RESET_SECS: f64 = 0.40;
/// Decay time constant for `beat_hit` in seconds (matches `signals::BEAT_TAU`).
const BEAT_TAU: f64 = 0.15;
/// RMS threshold below which a frame counts as silent.
const SILENT_RMS: f64 = 0.004;

/// Snapshot of everything [`LiveEar`] currently hears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveEarSnapshot {
    /// Current beat counter and tempo in the same [`SongPlace`] format used by made shows.
    pub place: SongPlace,
    /// `true` only once [`AGREEING_BEATS_FOR_KNOWN`] (8) beats in a row agreed while playing.
    pub known: bool,
    /// Sixteen frequency bands from 40 Hz to 12 kHz in `0.0..=1.0`.
    pub bands: Bands,
    /// Four broad bands (`[kick, low, mid, high]`) in `0.0..=1.0`.
    pub four_bands: [f32; 4],
    /// Current audio envelope in `0.0..=1.0`.
    pub peak: f32,
    /// Bar-scale loudness relative to recent ceiling in `0.0..=1.0`.
    pub bar_energy: f32,
    /// Predicted beat pulse (`1.0` on a beat, decaying over ~0.15 s).
    pub beat_hit: f32,
    /// Predicted fraction through the current beat in `0.0..1.0`.
    pub beat_phase: f32,
    /// Current stream clock in seconds of processed audio.
    pub time_s: f64,
}

impl Default for LiveEarSnapshot {
    fn default() -> Self {
        Self {
            place: SongPlace {
                beats: 0.0,
                bpm: 120.0,
            },
            known: false,
            bands: [0.0; BANDS],
            four_bands: [0.0; 4],
            peak: 0.0,
            bar_energy: 0.0,
            beat_hit: 0.0,
            beat_phase: 0.0,
            time_s: 0.0,
        }
    }
}

/// Callback or record of a predicted beat timestamp in seconds of stream time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PredictedBeat {
    /// Stream time in seconds when the beat crossed `0.0`.
    pub time_s: f64,
    /// Active tempo at the beat.
    pub bpm: f64,
    /// `true` once 8 agreeing beats in a row have occurred.
    pub known: bool,
}

/// Real-time 1 024-sample `SuperFlux` + 6-second PLP beat and spectrum ear.
#[derive(Debug, Clone)]
pub struct LiveEar {
    rate: u32,
    hop: usize,
    fps: f64,
    dt: f64,
    hann: Vec<f64>,
    twiddles: Vec<(f64, f64)>,
    bins_16: [(usize, usize); BANDS],
    flux_weights: Vec<Vec<(usize, f64)>>,
    flux_group_ends: [usize; 4],
    re: Vec<f64>,
    im: Vec<f64>,
    power: Vec<f64>,
    sample_buf: VecDeque<f32>,
    prev_logs: [[f64; FLUX_BANDS]; 3],
    mean_energy: f64,
    group_flux_mean: [f64; 4],
    warmup_frames: u32,
    onset_ring: VecDeque<(f64, f64)>,
    kick_ring: VecDeque<(f64, f64)>,
    frame_idx: u64,
    time_s: f64,
    quiet_secs: f64,
    was_stopped: bool,
    peak: f32,
    bar_rms: f64,
    ceiling_rms: f64,
    bands: Bands,
    four_bands: [f32; 4],
    locked: bool,
    bpm: f64,
    phase: f64,
    beats: f64,
    last_beat_at: Option<f64>,
    last_plp: Option<(f64, f64, f64)>,
    candidate_bpm: Option<(f64, u32)>,
    agreeing_beats: u32,
    known: bool,
    recent_beats: VecDeque<PredictedBeat>,
}

impl LiveEar {
    /// Creates a new [`LiveEar`] configured for sample rate `rate` Hz.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(8_000);
        let hop = (f64::from(rate) * HOP_SECS).round().max(1.0) as usize;
        let fps = f64::from(rate) / hop as f64;
        let dt = 1.0 / fps;
        let n = WIN as f64;
        let hann = (0..WIN)
            .map(|k| 0.5 - 0.5 * (TAU * k as f64 / n).cos())
            .collect();
        let twiddles = (0..WIN / 2)
            .map(|k| {
                let a = -TAU * k as f64 / n;
                (a.cos(), a.sin())
            })
            .collect();
        let (flux_weights, flux_group_ends) = build_flux_filterbank(rate);
        Self {
            rate,
            hop,
            fps,
            dt,
            hann,
            twiddles,
            bins_16: band_bins_16(rate),
            flux_weights,
            flux_group_ends,
            re: vec![0.0; WIN],
            im: vec![0.0; WIN],
            power: vec![0.0; WIN / 2 + 1],
            sample_buf: VecDeque::with_capacity(WIN * 4),
            prev_logs: [[0.0; FLUX_BANDS]; 3],
            mean_energy: 0.0,
            group_flux_mean: [0.0; 4],
            warmup_frames: 0,
            onset_ring: VecDeque::with_capacity((PLP_WINDOW_SECS * fps).ceil() as usize + 8),
            kick_ring: VecDeque::with_capacity((PLP_WINDOW_SECS * fps).ceil() as usize + 8),
            frame_idx: 0,
            time_s: (WIN.saturating_sub(hop)) as f64 / f64::from(rate),
            quiet_secs: 0.0,
            was_stopped: true,
            peak: 0.0,
            bar_rms: 0.0,
            ceiling_rms: 1e-4,
            bands: [0.0; BANDS],
            four_bands: [0.0; 4],
            locked: false,
            bpm: 120.0,
            phase: 0.0,
            beats: 0.0,
            last_beat_at: None,
            last_plp: None,
            candidate_bpm: None,
            agreeing_beats: 0,
            known: false,
            recent_beats: VecDeque::with_capacity(32),
        }
    }

    /// Configured sample rate in Hz.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// Reconfigures the sample rate when the output device changes format, resetting STFT state.
    pub fn set_sample_rate(&mut self, rate: u32) {
        let rate = rate.max(8_000);
        if rate != self.rate {
            *self = Self::new(rate);
        }
    }

    /// Feeds mono `f32` PCM samples and processes any complete 1 024-sample windows (~10 ms hops).
    pub fn push(&mut self, samples: &[f32]) {
        for &s in samples {
            self.sample_buf
                .push_back(if s.is_finite() { s } else { 0.0 });
        }
        while self.sample_buf.len() >= WIN {
            self.step_window();
            for _ in 0..self.hop {
                self.sample_buf.pop_front();
            }
        }
    }

    /// Notifies the ear of silence when no packets arrive for `elapsed_s` seconds.
    pub fn note_silence(&mut self, elapsed_s: f64) {
        if !elapsed_s.is_finite() || elapsed_s <= 0.0 {
            return;
        }
        self.quiet_secs += elapsed_s;
        self.peak *= (-elapsed_s / 0.12).exp() as f32;
        if self.peak < 0.002 {
            self.peak = 0.0;
        }
        for b in &mut self.bands {
            *b *= (-elapsed_s / 0.12).exp() as f32;
        }
        for b in &mut self.four_bands {
            *b *= (-elapsed_s / 0.12).exp() as f32;
        }
        if self.quiet_secs >= SILENCE_RESET_SECS {
            self.reset_lock();
            self.was_stopped = true;
        }
    }

    /// Current [`SongPlace`] only when 8 beats in a row have agreed (`known == true`).
    #[must_use]
    pub fn song_place(&self) -> Option<SongPlace> {
        self.known.then_some(SongPlace {
            beats: self.beats,
            bpm: self.bpm,
        })
    }

    /// Drains predicted beat events emitted since the last call (useful in tests).
    pub fn take_predicted_beats(&mut self) -> Vec<PredictedBeat> {
        self.recent_beats.drain(..).collect()
    }

    /// Returns the latest snapshot of everything heard.
    #[must_use]
    pub fn snapshot(&self) -> LiveEarSnapshot {
        let beat_hit = self.last_beat_at.map_or(0.0, |at| {
            let since = (self.time_s - at).max(0.0);
            ((-since / BEAT_TAU).exp() as f32).clamp(0.0, 1.0)
        });
        let bar_energy = if self.ceiling_rms <= 1e-5 {
            0.0
        } else {
            (self.bar_rms / self.ceiling_rms).clamp(0.0, 1.0) as f32
        };
        LiveEarSnapshot {
            place: SongPlace {
                beats: self.beats,
                bpm: self.bpm,
            },
            known: self.known,
            bands: self.bands,
            four_bands: self.four_bands,
            peak: self.peak,
            bar_energy,
            beat_hit,
            beat_phase: (self.phase as f32).clamp(0.0, 1.0 - f32::EPSILON),
            time_s: self.time_s,
        }
    }

    fn reset_lock(&mut self) {
        self.locked = false;
        self.known = false;
        self.agreeing_beats = 0;
        self.last_plp = None;
        self.candidate_bpm = None;
        self.last_beat_at = None;
    }

    fn reset_after_stop(&mut self) {
        self.reset_lock();
        self.onset_ring.clear();
        self.kick_ring.clear();
        self.prev_logs = [[0.0; FLUX_BANDS]; 3];
        self.mean_energy = 0.0;
        self.group_flux_mean = [0.0; 4];
        self.warmup_frames = 0;
        self.was_stopped = false;
    }

    #[allow(clippy::too_many_lines)]
    fn step_window(&mut self) {
        let mut sq = 0.0;
        let mut max_abs = 0.0_f32;
        for i in 0..WIN {
            let s = self.sample_buf[i];
            let x = f64::from(s);
            sq += x * x;
            max_abs = max_abs.max(s.abs());
            self.re[i] = x * self.hann[i];
            self.im[i] = 0.0;
        }
        let rms = (sq / WIN as f64).sqrt();
        self.time_s += self.dt;
        self.frame_idx += 1;

        let target_peak = max_abs.clamp(0.0, 1.0);
        let k_pk = if target_peak > self.peak { 0.65 } else { 0.14 };
        self.peak += (target_peak - self.peak) * k_pk;
        if self.peak < 0.002 && rms < SILENT_RMS {
            self.peak = 0.0;
        }

        let bar_alpha = 1.0 - (-self.dt / 2.0).exp();
        self.bar_rms += (rms - self.bar_rms) * bar_alpha;
        self.ceiling_rms = rms.max(self.ceiling_rms * (-self.dt / 20.0).exp());

        if rms < SILENT_RMS {
            self.quiet_secs += self.dt;
            for b in &mut self.bands {
                *b *= 0.85;
            }
            for b in &mut self.four_bands {
                *b *= 0.85;
            }
            if self.quiet_secs >= SILENCE_RESET_SECS {
                self.reset_lock();
                self.was_stopped = true;
            }
            return;
        }
        if self.was_stopped {
            self.reset_after_stop();
        }
        self.quiet_secs = 0.0;

        fft_in_place(&mut self.re, &mut self.im, &self.twiddles);
        for k in 0..self.power.len() {
            self.power[k] = self.re[k] * self.re[k] + self.im[k] * self.im[k];
        }

        // Update 16-band spectrum (`40 Hz .. 12 kHz`).
        for (slot, &(lo, hi)) in self.bands.iter_mut().zip(&self.bins_16) {
            let pwr: f64 = (lo..=hi).map(|k| self.power[k]).sum();
            let target = loudness(pwr);
            let k = if target > *slot { 0.72 } else { 0.25 };
            *slot += (target - *slot) * k;
        }

        // Compute 32-band log-magnitude spectrum and SuperFlux rises across 4 groups.
        let mut flux_raw = [0.0; FLUX_BANDS];
        let mut frame_energy = 0.0;
        for (b, weights) in self.flux_weights.iter().enumerate() {
            let e: f64 = weights.iter().map(|&(k, w)| self.power[k] * w).sum();
            flux_raw[b] = e;
            frame_energy += e;
        }
        let avg_band_energy = (frame_energy / FLUX_BANDS as f64).max(1e-9);
        self.warmup_frames = self.warmup_frames.saturating_add(1);
        if self.warmup_frames == 1 {
            self.mean_energy = avg_band_energy;
        } else {
            let energy_alpha = 1.0 - (-self.dt / 2.0).exp();
            self.mean_energy += (avg_band_energy - self.mean_energy) * energy_alpha;
        }
        let norm_ref = self.mean_energy.max(1e-9);

        let mut log_mag = [0.0; FLUX_BANDS];
        let mut group_power = [0.0; 4];
        let mut group_flux = [0.0; 4];
        let mut g = 0;
        for b in 0..FLUX_BANDS {
            while b >= self.flux_group_ends[g] && g < 3 {
                g += 1;
            }
            group_power[g] += flux_raw[b];
            let lv = (1.0 + 40.0 * flux_raw[b] / norm_ref).ln();
            log_mag[b] = lv;
            let lo = b.saturating_sub(2);
            let hi = (b + 2).min(FLUX_BANDS - 1);
            let mut ref_max = 0.0_f64;
            for frame in &self.prev_logs {
                for &v in &frame[lo..=hi] {
                    ref_max = ref_max.max(v);
                }
            }
            group_flux[g] += (lv - ref_max).max(0.0);
        }
        self.prev_logs[2] = self.prev_logs[1];
        self.prev_logs[1] = self.prev_logs[0];
        self.prev_logs[0] = log_mag;

        for (i, slot) in self.four_bands.iter_mut().enumerate() {
            let target = loudness(group_power[i]);
            let k = if target > *slot { 0.72 } else { 0.25 };
            *slot += (target - *slot) * k;
        }

        if self.warmup_frames <= 3 {
            return;
        }

        let counts = [0, 1, 2, 3].map(|idx| {
            let lo = if idx == 0 {
                0
            } else {
                self.flux_group_ends[idx - 1]
            };
            (self.flux_group_ends[idx] - lo).max(1) as f64
        });
        let mean_alpha = 1.0 - (-self.dt / 0.45).exp();
        let mut group_excess = [0.0; 4];
        for i in 0..4 {
            let raw_g = group_flux[i] / counts[i];
            self.group_flux_mean[i] += (raw_g - self.group_flux_mean[i]) * mean_alpha;
            group_excess[i] = (raw_g - 1.35 * self.group_flux_mean[i] - 0.01).max(0.0);
        }
        let onset = 1.8 * group_excess[0]
            + 1.0 * group_excess[1]
            + 0.7 * group_excess[2]
            + 0.4 * group_excess[3];
        let kick_onset = group_excess[0];

        // Causal 1024-sample Hann window peaks ~20 ms after transient onset.
        let onset_t = self.time_s - (WIN as f64 / f64::from(self.rate)) * 0.9;
        self.onset_ring.push_back((onset_t, onset));
        self.kick_ring.push_back((onset_t, kick_onset));
        let max_len = (PLP_WINDOW_SECS * self.fps).round() as usize;
        while self.onset_ring.len() > max_len {
            self.onset_ring.pop_front();
        }
        while self.kick_ring.len() > max_len {
            self.kick_ring.pop_front();
        }

        if self.frame_idx.is_multiple_of(5) {
            self.update_plp();
        }
        self.advance_oscillator();
    }

    #[allow(clippy::too_many_lines)]
    fn update_plp(&mut self) {
        let len = self.onset_ring.len();
        let min_frames = (2.2 * self.fps).round() as usize;
        if len < min_frames {
            return;
        }
        let sum_onset: f64 = self.onset_ring.iter().map(|&(_, v)| v).sum();
        if sum_onset <= 1e-6 {
            return;
        }

        let onsets = normalize_zero_mean_unit(self.onset_ring.iter().map(|&(_, v)| v));
        let kicks = normalize_zero_mean_unit(self.kick_ring.iter().map(|&(_, v)| v));
        let n_bpms = (MAX_BPM - MIN_BPM) as usize + 1;
        let mut raw_acf = Vec::with_capacity(n_bpms);
        let mut best_idx = 0usize;
        let mut best_score = f64::NEG_INFINITY;
        for idx in 0..n_bpms {
            let bpm = MIN_BPM + idx as f64;
            let lag = self.fps * 60.0 / bpm;
            let a1 = acf_lag(&onsets, lag);
            let a2 = acf_lag(&onsets, lag * 2.0);
            let k1 = acf_lag(&kicks, lag);
            let k2 = acf_lag(&kicks, lag * 2.0);
            let oct = (bpm / 120.0).log2();
            let prior = (-0.5 * (oct / 1.15).powi(2)).exp();
            let raw = 0.7 * (a1 + 0.35 * a2) + 1.6 * (k1 + 0.35 * k2);
            raw_acf.push(raw);
            let score = raw * prior;
            if score > best_score {
                best_score = score;
                best_idx = idx;
            }
        }
        if best_score <= 1e-9 {
            return;
        }

        // Disambiguate octave pairs (e.g. 90 vs 180 or 87 vs 174):
        let mut chosen_bpm = MIN_BPM + best_idx as f64;
        if chosen_bpm >= 150.0 {
            let half_bpm = chosen_bpm * 0.5;
            if half_bpm >= MIN_BPM {
                let lag_h = self.fps * 60.0 / half_bpm;
                let lag_f = self.fps * 60.0 / chosen_bpm;
                let kh = acf_lag(&kicks, lag_h);
                let kf = acf_lag(&kicks, lag_f);
                let ah = acf_lag(&onsets, lag_h);
                let af = acf_lag(&onsets, lag_f);
                if kh > kf * 1.15 && ah >= af * 0.80 {
                    chosen_bpm = half_bpm;
                }
            }
        }
        if chosen_bpm <= 98.0 {
            let dbl_bpm = chosen_bpm * 2.0;
            if dbl_bpm <= MAX_BPM {
                let lag_d = self.fps * 60.0 / dbl_bpm;
                let lag_l = self.fps * 60.0 / chosen_bpm;
                let kd = acf_lag(&kicks, lag_d);
                let kl = acf_lag(&kicks, lag_l);
                let ad = acf_lag(&onsets, lag_d);
                let al = acf_lag(&onsets, lag_l);
                // Alternating accents can cancel the broadband onset correlation even
                // when the kick train is strong at both tempos.
                let steady_kicks = kd > 0.55 && kd >= kl * 0.75;
                if steady_kicks || (kd > 0.15 && kd >= kl * 0.65 && ad >= al * 0.65) {
                    chosen_bpm = dbl_bpm;
                }
            }
        }

        // Recency-weighted local-pulse phase extraction (kick-weighted so off-beat hats do not
        // cancel the fundamental phase, and recent beats anchor `t_now` tightly).
        let windowed: Vec<(f64, f64)> = self
            .onset_ring
            .iter()
            .zip(self.kick_ring.iter())
            .enumerate()
            .map(|(i, (&(t, o), &(_, k)))| {
                let recency = 0.25 + 0.75 * (i as f64 / (len.saturating_sub(1)).max(1) as f64);
                let w = tukey_weight(i, len, 0.25) * recency;
                let v = 0.35 * o + 0.65 * k;
                (t - self.time_s, v * w)
            })
            .collect();

        // Fine BPM search around `chosen_bpm` using multi-harmonic ACF (+/- 1.5 BPM in 0.1 BPM steps).
        let mut fine_bpm = chosen_bpm;
        let mut fine_acf = f64::NEG_INFINITY;
        for step in -15..=15 {
            let b = (chosen_bpm + f64::from(step) * 0.1).clamp(MIN_BPM, MAX_BPM);
            let lag = self.fps * 60.0 / b;
            let s = 0.7
                * (acf_lag(&onsets, lag)
                    + 0.5 * acf_lag(&onsets, lag * 2.0)
                    + 0.25 * acf_lag(&onsets, lag * 3.0))
                + 1.6
                    * (acf_lag(&kicks, lag)
                        + 0.5 * acf_lag(&kicks, lag * 2.0)
                        + 0.25 * acf_lag(&kicks, lag * 3.0));
            if s > fine_acf {
                fine_acf = s;
                fine_bpm = b;
            }
        }
        let fine_coeff = plp_coeff(&windowed, fine_bpm);

        let mut sorted = raw_acf;
        sorted.sort_by(f64::total_cmp);
        let median = sorted[sorted.len() / 2].max(1e-9);
        let peak_acf = sorted.last().copied().unwrap_or(0.0).max(1e-9);
        let clarity = ((peak_acf - median.max(0.0)) / peak_acf.max(1e-6)).clamp(0.0, 1.0);
        let phase = (fine_coeff.1.atan2(fine_coeff.0) / TAU).rem_euclid(1.0);
        self.last_plp = Some((fine_bpm, phase, clarity));

        if !self.locked && clarity >= MIN_CLARITY {
            self.bpm = fine_bpm;
            self.phase = phase;
            let base = self.beats.floor();
            let candidate = base + phase;
            self.beats = if candidate >= self.beats {
                candidate
            } else {
                base + 1.0 + phase
            };
            self.locked = true;
            self.agreeing_beats = 1;
            self.candidate_bpm = None;
        }
    }

    fn advance_oscillator(&mut self) {
        if !self.locked {
            return;
        }
        let base_step = self.dt * self.bpm / 60.0;
        let mut step = base_step;
        if let Some((plp_bpm, plp_phase, clarity)) = self.last_plp {
            if clarity >= MIN_CLARITY {
                let rel_diff = (plp_bpm - self.bpm).abs() / self.bpm.max(1.0);
                if rel_diff <= 0.08 {
                    self.candidate_bpm = None;
                    self.bpm += (plp_bpm - self.bpm) * (self.dt * 2.0).min(0.25);
                    let err = wrap_half(plp_phase - self.phase);
                    let corr = self.dt * err / 0.25;
                    step = (base_step + corr).clamp(0.82 * base_step, 1.18 * base_step);
                } else {
                    // Require consistent new tempo for ~0.5 s before snapping to avoid false jumps.
                    let count = match self.candidate_bpm {
                        Some((prev, n)) if (prev - plp_bpm).abs() <= 4.0 => n + 1,
                        _ => 1,
                    };
                    if count >= 50 {
                        self.bpm = plp_bpm;
                        self.phase = plp_phase;
                        self.agreeing_beats = 1;
                        self.known = false;
                        self.candidate_bpm = None;
                        return;
                    }
                    self.candidate_bpm = Some((plp_bpm, count));
                }
            }
        }

        let prev_phase = self.phase;
        let next_phase = prev_phase + step;
        self.beats += step;
        if next_phase >= 1.0 {
            self.phase = next_phase - next_phase.floor();
            let frac_past = self.phase / step.max(1e-9);
            let beat_time = self.time_s - frac_past.clamp(0.0, 1.0) * self.dt;
            self.last_beat_at = Some(beat_time);

            let agrees = self.last_plp.is_some_and(|(plp_bpm, plp_phase, clarity)| {
                clarity >= MIN_CLARITY
                    && (plp_bpm - self.bpm).abs() / self.bpm.max(1.0) <= 0.06
                    && wrap_half(plp_phase - self.phase).abs() <= 0.12
            });
            if agrees {
                self.agreeing_beats = self.agreeing_beats.saturating_add(1);
            } else {
                self.agreeing_beats = 0;
            }
            self.known = self.agreeing_beats >= AGREEING_BEATS_FOR_KNOWN;
            if self.recent_beats.len() >= 128 {
                self.recent_beats.pop_front();
            }
            self.recent_beats.push_back(PredictedBeat {
                time_s: beat_time,
                bpm: self.bpm,
                known: self.known,
            });
        } else {
            self.phase = next_phase;
        }
    }
}

fn normalize_zero_mean_unit(vals: impl Iterator<Item = f64>) -> Vec<f64> {
    let raw: Vec<f64> = vals.collect();
    let v: Vec<f64> = (0..raw.len())
        .map(|i| {
            let prev = if i > 0 { raw[i - 1] } else { raw[i] };
            let next = if i + 1 < raw.len() {
                raw[i + 1]
            } else {
                raw[i]
            };
            0.25 * prev + 0.5 * raw[i] + 0.25 * next
        })
        .collect();
    let n = v.len().max(1) as f64;
    let mean = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let std = var.sqrt();
    if std < 1e-9 {
        return vec![0.0; v.len()];
    }
    v.into_iter().map(|x| (x - mean) / std).collect()
}

fn acf_lag(x: &[f64], lag: f64) -> f64 {
    let lag_i = lag.floor() as usize;
    let frac = lag - lag_i as f64;
    if lag_i < 2 || lag_i + 1 >= x.len() {
        return 0.0;
    }
    let n = x.len() - lag_i - 1;
    let sum: f64 = (0..n)
        .map(|i| x[i] * (x[i + lag_i] + frac * (x[i + lag_i + 1] - x[i + lag_i])))
        .sum();
    sum / n as f64
}

fn tukey_weight(i: usize, len: usize, alpha: f64) -> f64 {
    if len <= 1 || alpha <= 0.0 {
        return 1.0;
    }
    let x = i as f64 / (len - 1) as f64;
    let half = alpha * 0.5;
    if x < half {
        0.5 * (1.0 - (TAU * x / alpha).cos())
    } else if x > 1.0 - half {
        0.5 * (1.0 - (TAU * (1.0 - x) / alpha).cos())
    } else {
        1.0
    }
}

fn plp_coeff(windowed: &[(f64, f64)], bpm: f64) -> (f64, f64) {
    let freq = bpm / 60.0;
    let mut re = 0.0;
    let mut im = 0.0;
    for &(rel_t, w_val) in windowed {
        let angle = -TAU * freq * rel_t;
        re += w_val * angle.cos();
        im += w_val * angle.sin();
    }
    (re, im)
}

fn wrap_half(delta: f64) -> f64 {
    (delta + 0.5).rem_euclid(1.0) - 0.5
}

fn loudness(power: f64) -> f32 {
    let amplitude = (power / 1.5).sqrt() * 4.0 / WIN as f64;
    if amplitude.is_nan() || amplitude <= 1e-9 {
        return 0.0;
    }
    let db = 20.0 * amplitude.log10();
    ((db + FLOOR_DB) / FLOOR_DB).clamp(0.0, 1.0) as f32
}

fn band_bins_16(rate: u32) -> [(usize, usize); BANDS] {
    let width = f64::from(rate.max(1)) / WIN as f64;
    let half_step = ((12_000.0 / 40.0_f64).ln() / (BANDS - 1) as f64 / 2.0).exp();
    let top = WIN / 2 - 1;
    let mut out = [(0, 0); BANDS];
    for (i, slot) in out.iter_mut().enumerate() {
        let centre = band_centre(i);
        let lo = ((centre / half_step) / width).ceil() as usize;
        let hi = ((centre * half_step) / width).floor() as usize;
        let (lo, hi) = if hi < lo {
            let near = (centre / width).round() as usize;
            (near, near)
        } else {
            (lo, hi)
        };
        *slot = (lo.clamp(1, top), hi.clamp(1, top));
    }
    out
}

fn build_flux_filterbank(rate: u32) -> (Vec<Vec<(usize, f64)>>, [usize; 4]) {
    let bins = WIN / 2 + 1;
    let max_hz = (f64::from(rate) * 0.5).clamp(200.0, 12_000.0);
    let min_hz = 35.0_f64.min(max_hz * 0.2);
    let m_lo = 2595.0 * (1.0 + min_hz / 700.0).log10();
    let m_hi = 2595.0 * (1.0 + max_hz / 700.0).log10();
    let centers: Vec<f64> = (0..FLUX_BANDS + 2)
        .map(|m| {
            700.0
                * (10.0_f64
                    .powf((m_lo + (m as f64 / (FLUX_BANDS + 1) as f64) * (m_hi - m_lo)) / 2595.0)
                    - 1.0)
        })
        .collect();
    let hz_per_bin = f64::from(rate) / WIN as f64;
    let mut weights = vec![Vec::new(); FLUX_BANDS];
    for b in 0..FLUX_BANDS {
        let (lo, mid, hi) = (centers[b], centers[b + 1], centers[b + 2]);
        let k0 = (lo / hz_per_bin).floor().max(1.0) as usize;
        let k1 = ((hi / hz_per_bin).ceil() as usize).min(bins - 1);
        for k in k0..=k1 {
            let hz = k as f64 * hz_per_bin;
            let w = if hz <= mid {
                (hz - lo) / (mid - lo).max(1e-9)
            } else {
                (hi - hz) / (hi - mid).max(1e-9)
            };
            if w > 0.0 {
                weights[b].push((k, w));
            }
        }
        if weights[b].is_empty() {
            let near = ((mid / hz_per_bin).round() as usize).clamp(1, bins - 1);
            weights[b].push((near, 1.0));
        }
    }
    let band_at = |hz: f64| {
        centers[1..=FLUX_BANDS]
            .partition_point(|&c| c < hz)
            .clamp(1, FLUX_BANDS)
    };
    let g0 = band_at(180.0);
    let g1 = band_at(750.0).max(g0 + 1).min(FLUX_BANDS);
    let g2 = band_at(2_600.0).max(g1 + 1).min(FLUX_BANDS);
    (weights, [g0, g1, g2, FLUX_BANDS])
}

fn fft_in_place(re: &mut [f64], im: &mut [f64], twiddles: &[(f64, f64)]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let stride = n / len;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = twiddles[k * stride];
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
#[path = "live_ear_tests.rs"]
mod tests;
