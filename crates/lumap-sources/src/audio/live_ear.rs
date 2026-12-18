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
/// Number of log-spaced bands used for SuperFlux onset detection.
const FLUX_BANDS: usize = 32;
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

/// Real-time 1 024-sample SuperFlux + 6-second PLP beat and spectrum ear.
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
    prev_log_1: [f64; FLUX_BANDS],
    prev_log_2: [f64; FLUX_BANDS],
    mean_energy: f64,
    onset_mean: f64,
    kick_mean: f64,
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
            prev_log_1: [0.0; FLUX_BANDS],
            prev_log_2: [0.0; FLUX_BANDS],
            mean_energy: 1e-6,
            onset_mean: 0.0,
            kick_mean: 0.0,
            onset_ring: VecDeque::with_capacity((PLP_WINDOW_SECS * fps).ceil() as usize + 8),
            kick_ring: VecDeque::with_capacity((PLP_WINDOW_SECS * fps).ceil() as usize + 8),
            frame_idx: 0,
            time_s: 0.0,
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
        self.prev_log_1.fill(0.0);
        self.prev_log_2.fill(0.0);
        self.onset_mean = 0.0;
        self.kick_mean = 0.0;
        self.was_stopped = false;
    }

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
        let energy_alpha = 1.0 - (-self.dt / 2.0).exp();
        self.mean_energy += (avg_band_energy - self.mean_energy) * energy_alpha;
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
            let lo = b.saturating_sub(1);
            let hi = (b + 1).min(FLUX_BANDS - 1);
            let ref_max = self.prev_log_2[lo..=hi].iter().copied().fold(0.0, f64::max);
            group_flux[g] += (lv - ref_max).max(0.0);
        }
        self.prev_log_2 = self.prev_log_1;
        self.prev_log_1 = log_mag;

        for (i, slot) in self.four_bands.iter_mut().enumerate() {
            let target = loudness(group_power[i]);
            let k = if target > *slot { 0.72 } else { 0.25 };
            *slot += (target - *slot) * k;
        }

        let counts = [0, 1, 2, 3].map(|idx| {
            let lo = if idx == 0 {
                0
            } else {
                self.flux_group_ends[idx - 1]
            };
            (self.flux_group_ends[idx] - lo).max(1) as f64
        });
        let fk = group_flux[0] / counts[0];
        let fl = group_flux[1] / counts[1];
        let fm = group_flux[2] / counts[2];
        let fh = group_flux[3] / counts[3];
        let raw_onset = 1.6 * fk + 1.1 * fl + 0.8 * fm + 0.5 * fh;

        let mean_alpha = 1.0 - (-self.dt / 0.45).exp();
        self.onset_mean += (raw_onset - self.onset_mean) * mean_alpha;
        self.kick_mean += (fk - self.kick_mean) * mean_alpha;

        let onset = (raw_onset - 1.05 * self.onset_mean - 0.012).max(0.0);
        let kick_onset = (fk - 1.05 * self.kick_mean - 0.008).max(0.0);

        // Causal 1024-sample window center lags `time_s` by roughly half a window (~10 ms);
        // use `time_s - 0.005` as the effective onset timestamp for tight zero-lag alignment.
        let onset_t = self.time_s - 0.5 * self.dt;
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

        let onsets: Vec<f64> = self.onset_ring.iter().map(|&(_, v)| v).collect();
        let kicks: Vec<f64> = self.kick_ring.iter().map(|&(_, v)| v).collect();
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
            let prior = (-0.5 * (oct / 1.05).powi(2)).exp();
            let raw = (a1 + 0.35 * a2) + 0.8 * (k1 + 0.35 * k2);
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
                if ad > al * 1.12 && kd >= kl * 0.85 {
                    chosen_bpm = dbl_bpm;
                }
            }
        }

        // Tukey-windowed local-pulse phase extraction (kick-weighted so off-beat hats do not
        // cancel the fundamental phase).
        let windowed: Vec<(f64, f64)> = self
            .onset_ring
            .iter()
            .zip(self.kick_ring.iter())
            .enumerate()
            .map(|(i, (&(t, o), &(_, k)))| {
                let w = tukey_weight(i, len, 0.35);
                let v = 0.35 * o + 0.65 * k;
                (t - self.time_s, v * w)
            })
            .collect();

        // Fine BPM search around `chosen_bpm` (+/- 2.0 BPM in 0.25 BPM steps).
        let mut fine_bpm = chosen_bpm;
        let mut fine_coeff = plp_coeff(&windowed, chosen_bpm);
        let mut fine_mag = fine_coeff.0.hypot(fine_coeff.1);
        for step in -8..=8 {
            let b = (chosen_bpm + f64::from(step) * 0.25).clamp(MIN_BPM, MAX_BPM);
            let c = plp_coeff(&windowed, b);
            let m = c.0.hypot(c.1);
            if m > fine_mag {
                fine_mag = m;
                fine_bpm = b;
                fine_coeff = c;
            }
        }

        let mut sorted = raw_acf;
        sorted.sort_by(f64::total_cmp);
        let median = sorted[sorted.len() / 2].max(1e-9);
        let peak_acf = sorted.last().copied().unwrap_or(0.0).max(1e-9);
        let clarity = ((peak_acf - median) / peak_acf).clamp(0.0, 1.0);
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
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Synthesizes a realistic recorded-shape song chunk: punchy pitch-swept kick on every beat,
    /// warm bass line, mid-range voice/chord swell, and off-beat hi-hats.
    fn synth_music(bpm: f64, duration_s: f64, start_phase_beats: f64) -> (Vec<f32>, Vec<f64>) {
        let total = (duration_s * f64::from(RATE)).round() as usize;
        let beat_period = 60.0 / bpm;
        let mut pcm = Vec::with_capacity(total);
        let mut true_beats = Vec::new();
        let first_beat_t =
            ((1.0 - start_phase_beats.rem_euclid(1.0)).rem_euclid(1.0)) * beat_period;
        let mut bt = first_beat_t;
        while bt < duration_s {
            true_beats.push(bt);
            bt += beat_period;
        }
        let mut noise_state: u64 = 0x1234_5678_9ABC_DEF0;
        let mut next_noise = || -> f64 {
            noise_state = noise_state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((noise_state >> 32) as i32 as f64) / f64::from(i32::MAX)
        };
        let mut prev_hat = 0.0_f64;
        for i in 0..total {
            let t = i as f64 / f64::from(RATE);
            let beat_pos = (t / beat_period + start_phase_beats).rem_euclid(1.0);
            let since_beat = beat_pos * beat_period;
            // Kick: swept sine 135 Hz -> 48 Hz over 120 ms
            let kick_env = (-since_beat * 22.0).exp();
            let kick_hz = 48.0 + 87.0 * (-since_beat * 35.0).exp();
            let kick = 0.55 * kick_env * (TAU * kick_hz * since_beat).sin();
            // Bass: 98 Hz with slight sidechain ducking on the kick
            let duck = 1.0 - 0.6 * (-since_beat * 14.0).exp();
            let bass = 0.20 * duck * (TAU * 98.0 * t).sin();
            // Voice / mid pad: vibrato 440 + 660 Hz
            let vib = 1.0 + 0.008 * (TAU * 5.2 * t).sin();
            let voice =
                0.14 * (0.6 * (TAU * 440.0 * vib * t).sin() + 0.4 * (TAU * 660.0 * vib * t).sin());
            // Hi-hat on off-beats (beat_pos ~ 0.5)
            let since_hat = (beat_pos - 0.5).rem_euclid(1.0) * beat_period;
            let hat_env = (-since_hat * 55.0).exp();
            let raw_n = next_noise();
            let hp = raw_n - prev_hat;
            prev_hat = raw_n;
            let hat = 0.16 * hat_env * hp;
            pcm.push((kick + bass + voice + hat).clamp(-1.0, 1.0) as f32);
        }
        (pcm, true_beats)
    }

    fn nearest_beat_error_ms(detected: f64, truths: &[f64]) -> f64 {
        truths
            .iter()
            .map(|&tb| (detected - tb).abs() * 1000.0)
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn tracks_beats_within_35ms_across_90_128_174_bpm_and_stop_start() {
        for bpm in [90.0, 128.0, 174.0] {
            let mut ear = LiveEar::new(RATE);
            let (pcm, truths) = synth_music(bpm, 14.0, 0.2);
            for chunk in pcm.chunks(480) {
                ear.push(chunk);
            }
            let beats = ear.take_predicted_beats();
            let late_beats: Vec<_> = beats.iter().filter(|b| b.time_s >= 5.0).collect();
            assert!(
                late_beats.len() >= 8,
                "bpm={bpm}: expected >= 8 beats after 5s, got {}",
                late_beats.len()
            );
            for b in &late_beats {
                let err = nearest_beat_error_ms(b.time_s, &truths);
                assert!(
                    err <= 35.0,
                    "bpm={bpm}: beat at {:.3}s (detected bpm={:.2}, plp={:?}) off by {err:.1} ms (> 35 ms); beats={:?}",
                    b.time_s,
                    b.bpm,
                    ear.last_plp,
                    beats.iter().map(|x| (x.time_s, x.bpm)).collect::<Vec<_>>()
                );
            }
            assert!(
                ear.snapshot().known,
                "bpm={bpm}: known should be true after 8 agreeing beats"
            );
            assert!(ear.song_place().is_some());
        }

        // Stop and start test: 120 BPM -> 1.5s silence -> 132 BPM with shifted phase.
        let mut ear = LiveEar::new(RATE);
        let (part1, _) = synth_music(120.0, 8.0, 0.0);
        for chunk in part1.chunks(480) {
            ear.push(chunk);
        }
        assert!(ear.snapshot().known);
        let _ = ear.take_predicted_beats();

        // 1.5 s silence resets lock and clears `known`.
        let silence = vec![0.0_f32; (1.5 * f64::from(RATE)) as usize];
        for chunk in silence.chunks(480) {
            ear.push(chunk);
        }
        assert!(!ear.snapshot().known, "silence must clear known");
        assert!(ear.song_place().is_none());
        let _ = ear.take_predicted_beats();

        // Start again at 132 BPM, shifted start phase.
        let restart_t = ear.snapshot().time_s;
        let (part2, rel_truths) = synth_music(132.0, 12.0, 0.43);
        let truths2: Vec<f64> = rel_truths.into_iter().map(|t| t + restart_t).collect();
        for chunk in part2.chunks(480) {
            ear.push(chunk);
        }
        let beats2 = ear.take_predicted_beats();
        let after_5s: Vec<_> = beats2
            .iter()
            .filter(|b| b.time_s >= restart_t + 5.0)
            .collect();
        assert!(after_5s.len() >= 8, "restarted beats: {}", after_5s.len());
        for b in &after_5s {
            let err = nearest_beat_error_ms(b.time_s, &truths2);
            assert!(
                err <= 35.0,
                "restart beat at {:.3}s off by {err:.1} ms",
                b.time_s
            );
        }
        assert!(ear.snapshot().known);
    }

    #[test]
    fn separates_kick_and_hi_hat_into_distinct_bands() {
        let mut ear_kick = LiveEar::new(RATE);
        let kick: Vec<f32> = (0..WIN * 4)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                (0.7 * (TAU * 65.0 * t).sin()) as f32
            })
            .collect();
        ear_kick.push(&kick);
        let snap_kick = ear_kick.snapshot();
        let low_max = snap_kick.bands[0..4]
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        let high_max = snap_kick.bands[11..16]
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        assert!(
            low_max > 0.7 && high_max < 0.05,
            "kick should light low bands only: bands={:?}",
            snap_kick.bands
        );
        assert!(
            snap_kick.four_bands[0] > 0.5 && snap_kick.four_bands[3] < 0.05,
            "four_bands kick vs high: {:?}",
            snap_kick.four_bands
        );

        let mut ear_hat = LiveEar::new(RATE);
        let hat: Vec<f32> = (0..WIN * 4)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                (0.6 * (TAU * 7_500.0 * t).sin()) as f32
            })
            .collect();
        ear_hat.push(&hat);
        let snap_hat = ear_hat.snapshot();
        let low_max_h = snap_hat.bands[0..5].iter().copied().fold(0.0_f32, f32::max);
        let high_max_h = snap_hat.bands[11..16]
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        assert!(
            high_max_h > 0.7 && low_max_h < 0.05,
            "hi-hat should light high bands only: bands={:?}",
            snap_hat.bands
        );
        assert!(
            snap_hat.four_bands[3] > 0.5 && snap_hat.four_bands[0] < 0.05,
            "four_bands high vs kick: {:?}",
            snap_hat.four_bands
        );
    }

    #[test]
    fn known_stays_false_until_eight_agreeing_beats() {
        let mut ear = LiveEar::new(RATE);
        // 3 seconds at 120 BPM is only 6 beats: known must still be false.
        let (short_pcm, _) = synth_music(120.0, 3.0, 0.0);
        for chunk in short_pcm.chunks(480) {
            ear.push(chunk);
        }
        assert!(!ear.snapshot().known);
        assert!(ear.song_place().is_none());
    }
}
