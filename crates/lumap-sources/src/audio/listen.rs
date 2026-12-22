//! Listening to a song: its tempo, where its beats and bars fall, its metre (3/4 or 4/4),
//! and how loud each bar is. That is what a show needs to move with the music, and no more:
//! this is not a transcription.
//!
//! Samples at any rate are turned into a 128-band log-magnitude spectrum and a 12-note chroma
//! profile (a scaled version of Beat This!'s 50 Hz frame grid: 1024-sample window and 441-sample
//! hop at 22 050 Hz). From those, four perceptual band groups give an onset envelope, a Viterbi
//! tempo path tracks steady or drifting tempos across time (55..=210 BPM), dynamic programming
//! places the beats along that path, and chord changes, kick weight, and section loudness choose
//! 3 or 4 beats per bar and the starting "one". When a non-silent song has no clear beat, `bpm`
//! is `0` and loudness windows still fill `bars` and `energy` so shows can move with its swells.
//! What each bar holds then goes to `super::parts`, which finds the parts of the song.
//!
//! Pure arithmetic on samples: decoding is [`super::decode`]'s business.

use super::parts::{self, Bar, BANDS, STRUCK};
use lumap_core::song_parts::SongPart;
use std::f64::consts::TAU;

const TARGET_FPS: f64 = 50.0;
const MEL_BANDS: usize = 128;
const CHROMA_BINS: usize = 12;
/// Mel bands in one of the bands the parts of a song are told by.
const PER_BAND: usize = MEL_BANDS / BANDS;
const SLOWEST: f64 = 55.0;
const FASTEST: f64 = 210.0;
const BPM_BINS: usize = 96;
const PREFERRED: f64 = 120.0;
const TIGHTNESS: f64 = 80.0;
const MIN_SECONDS: f64 = 3.5;
const NO_BEAT_WINDOW: f64 = 2.5;
const CLEAR_BEAT_MIN: f64 = 0.28;

/// What listening found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Heard {
    /// Tempo in beats per minute; `0` when the song has no clear beat.
    pub bpm: f64,
    /// When every beat falls, in seconds from the start of the song.
    pub beats: Vec<f64>,
    /// When every bar starts (or loudness window starts when `bpm == 0`), in seconds.
    pub bars: Vec<f64>,
    /// How loud each bar (or loudness window) is, `0..=1` against the song's loud passages.
    pub energy: Vec<f64>,
}

/// Detailed listening output, including detected metre and beat confidence (`sure`).
#[derive(Debug, Clone, PartialEq)]
pub struct HeardDetail {
    /// Core beat, bar, and loudness data.
    pub heard: Heard,
    /// Beats per bar (`3` for 3/4, `4` for 4/4).
    pub per_bar: u8,
    /// Confidence in `0..=1` that the song has a clear beat and downbeat placement.
    pub sure: f64,
    /// The parts of the song, one after another from its start to its end (a song that never
    /// changes is one part). Empty when nothing was heard.
    pub parts: Vec<SongPart>,
    /// How loud its loud bars are, in decibels under full scale; `None` when nothing was heard.
    pub loudness: Option<f64>,
}

impl Default for HeardDetail {
    fn default() -> Self {
        Self {
            heard: Heard::default(),
            per_bar: 4,
            sure: 0.0,
            parts: Vec::new(),
            loudness: None,
        }
    }
}

struct Features {
    fps: f64,
    full_rms: Vec<f64>,
    low_rms: Vec<f64>,
    onsets: Vec<f64>,
    kick_flux: Vec<f64>,
    mid_flux: Vec<f64>,
    chroma: Vec<[f64; CHROMA_BINS]>,
    /// Power in each of the bands the parts of a song are told by.
    bands: Vec<[f32; BANDS]>,
    /// How much begins to sound in each group of bands, the kick's first.
    struck: Vec<[f32; STRUCK]>,
}

struct Filterbank {
    mel_weights: Vec<Vec<(usize, f64)>>,
    chroma_map: Vec<Vec<(usize, f64)>>,
    low_bins: usize,
    group_ends: [usize; 4],
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

fn mean_var(vals: impl Fn(usize) -> f64, len: usize) -> (f64, f64) {
    let n = len.max(1) as f64;
    let avg = (0..len).map(&vals).sum::<f64>() / n;
    let var = (0..len).map(|i| (vals(i) - avg).powi(2)).sum::<f64>() / n;
    (avg, var)
}

pub(super) fn quantile(values: &[f64], q: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
        .get(((sorted.len().saturating_sub(1)) as f64 * q).round() as usize)
        .copied()
        .unwrap_or(0.0)
}

fn fft_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -TAU / len as f64;
        let (ws_re, ws_im) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut w_re, mut w_im) = (1.0, 0.0);
            for k in 0..half {
                let (e, o) = (start + k, start + k + half);
                let (tr, ti) = (w_re * re[o] - w_im * im[o], w_re * im[o] + w_im * re[o]);
                re[o] = re[e] - tr;
                im[o] = im[e] - ti;
                re[e] += tr;
                im[e] += ti;
                let nr = w_re * ws_re - w_im * ws_im;
                w_im = w_re * ws_im + w_im * ws_re;
                w_re = nr;
            }
        }
        len <<= 1;
    }
}

fn build_filterbank(win: usize, rate: u32) -> Filterbank {
    let bins = win / 2 + 1;
    let max_hz = (f64::from(rate) * 0.5).clamp(200.0, 11_000.0);
    let m_lo = 2595.0 * (1.0 + 30.0f64.min(max_hz * 0.25) / 700.0).log10();
    let m_hi = 2595.0 * (1.0 + max_hz / 700.0).log10();
    let centers: Vec<f64> = (0..MEL_BANDS + 2)
        .map(|m| {
            700.0
                * (10.0f64
                    .powf((m_lo + (m as f64 / (MEL_BANDS + 1) as f64) * (m_hi - m_lo)) / 2595.0)
                    - 1.0)
        })
        .collect();
    let hz_per_bin = f64::from(rate) / win as f64;
    let mut mel_weights = vec![Vec::new(); MEL_BANDS];
    for b in 0..MEL_BANDS {
        let (lo, mid, hi) = (centers[b], centers[b + 1], centers[b + 2]);
        let (k0, k1) = (
            (lo / hz_per_bin).floor().max(1.0) as usize,
            ((hi / hz_per_bin).ceil() as usize).min(bins - 1),
        );
        for k in k0..=k1 {
            let hz = k as f64 * hz_per_bin;
            let w = if hz <= mid {
                (hz - lo) / (mid - lo).max(1e-9)
            } else {
                (hi - hz) / (hi - mid).max(1e-9)
            };
            if w > 0.0 {
                mel_weights[b].push((k, w));
            }
        }
    }
    let band_at = |hz: f64| {
        centers[1..=MEL_BANDS]
            .partition_point(|&c| c < hz)
            .clamp(1, MEL_BANDS)
    };
    let g0 = band_at(180.0);
    let g1 = band_at(750.0).max(g0 + 1).min(MEL_BANDS);
    let g2 = band_at(2600.0).max(g1 + 1).min(MEL_BANDS);
    let mut chroma_map = vec![Vec::new(); CHROMA_BINS];
    for k in 1..bins {
        let hz = k as f64 * hz_per_bin;
        if (65.0..=2000.0).contains(&hz) {
            let pc = (69.0 + 12.0 * (hz / 440.0).log2()).rem_euclid(12.0);
            let (lo, frac) = (pc.floor() as usize % CHROMA_BINS, pc - pc.floor());
            chroma_map[lo].push((k, 1.0 - frac));
            chroma_map[(lo + 1) % CHROMA_BINS].push((k, frac));
        }
    }
    for bin in &mut chroma_map {
        let s: f64 = bin.iter().map(|&(_, w)| w).sum();
        for (_, w) in bin {
            *w /= s.max(1e-12);
        }
    }
    Filterbank {
        mel_weights,
        chroma_map,
        low_bins: ((180.0 / hz_per_bin).ceil() as usize).clamp(1, bins - 1),
        group_ends: [g0, g1, g2, MEL_BANDS],
    }
}

fn subtract_local_mean_and_norm(raw: &[f64], half: usize, min_spread: f64) -> Vec<f64> {
    let mut prefix = vec![0.0; raw.len() + 1];
    for (i, v) in raw.iter().enumerate() {
        prefix[i + 1] = prefix[i] + v;
    }
    let mut out: Vec<f64> = (0..raw.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(half), (i + half + 1).min(raw.len()));
            (raw[i] - (prefix[hi] - prefix[lo]) / (hi - lo) as f64).max(0.0)
        })
        .collect();
    let (_, var) = mean_var(|i| out[i], out.len());
    let spread = var.sqrt();
    if spread < min_spread {
        return vec![0.0; out.len()];
    }
    for x in &mut out {
        *x /= spread;
    }
    out
}

fn extract_features(samples: &[f32], rate: u32) -> Option<Features> {
    let hop = (f64::from(rate) / TARGET_FPS).round().max(1.0) as usize;
    let fps = f64::from(rate) / hop as f64;
    let win = ((f64::from(rate) * 1024.0 / 22_050.0).round() as usize)
        .next_power_of_two()
        .clamp(256, 2048);
    let frames = samples.len().saturating_sub(win) / hop + 1;
    if frames < 16 {
        return None;
    }
    let hann: Vec<f64> = (0..win)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / win as f64).cos()))
        .collect();
    let fb = build_filterbank(win, rate);
    let mut mel_raw = vec![0.0f32; frames * MEL_BANDS];
    let (mut full_rms, mut low_rms, mut chroma) = (Vec::new(), Vec::new(), Vec::new());
    let (mut re, mut im, mut power) = (vec![0.0; win], vec![0.0; win], vec![0.0; win / 2 + 1]);
    for (t, mel_t) in mel_raw.chunks_exact_mut(MEL_BANDS).enumerate() {
        let mut sq = 0.0;
        for i in 0..win {
            let s = samples.get(t * hop + i).copied().unwrap_or(0.0);
            let x = if s.is_finite() { f64::from(s) } else { 0.0 };
            sq += x * x;
            re[i] = x * hann[i];
            im[i] = 0.0;
        }
        full_rms.push((sq / win as f64).sqrt());
        fft_in_place(&mut re, &mut im);
        for k in 0..power.len() {
            power[k] = re[k] * re[k] + im[k] * im[k];
        }
        low_rms.push((power[1..=fb.low_bins].iter().sum::<f64>() / (win * win) as f64).sqrt());
        for (b, w) in fb.mel_weights.iter().enumerate() {
            mel_t[b] = w.iter().map(|&(k, wt)| power[k] * wt).sum::<f64>() as f32;
        }
        let mut cv = [0.0; CHROMA_BINS];
        for (c, bw) in fb.chroma_map.iter().enumerate() {
            cv[c] = bw.iter().map(|&(k, wt)| power[k].sqrt() * wt).sum();
        }
        chroma.push(cv);
    }
    let (onsets, kick, mid, struck) = band_flux_curves(&mel_raw, &fb.group_ends);
    let bands = mel_raw
        .chunks_exact(MEL_BANDS)
        .map(|mel| std::array::from_fn(|b| mel[b * PER_BAND..(b + 1) * PER_BAND].iter().sum()))
        .collect();
    let half = (fps * 0.5).round() as usize;
    Some(Features {
        fps,
        full_rms,
        low_rms,
        onsets: subtract_local_mean_and_norm(&onsets, half, 0.015),
        kick_flux: subtract_local_mean_and_norm(&kick, half, 1e-9),
        mid_flux: subtract_local_mean_and_norm(&mid, half, 1e-9),
        chroma,
        bands,
        struck,
    })
}

/// The onset envelope, the kick's and the middle's, and what they are made of: how much begins
/// to sound in each of the four groups of bands.
type Flux = (Vec<f64>, Vec<f64>, Vec<f64>, Vec<[f32; STRUCK]>);

fn band_flux_curves(mel_raw: &[f32], ends: &[usize; STRUCK]) -> Flux {
    let frames = mel_raw.len() / MEL_BANDS;
    let total: f64 = mel_raw.iter().map(|&v| f64::from(v)).sum();
    let mean_band = (total / mel_raw.len().max(1) as f64).max(1e-12);
    let mut prev = vec![0.0; MEL_BANDS];
    let (mut onsets, mut kick, mut mid) = (vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]);
    let mut struck = vec![[0.0; STRUCK]; frames];
    let counts = [0, 1, 2, 3].map(|g| {
        let lo = if g == 0 { 0 } else { ends[g - 1] };
        (ends[g] - lo).max(1) as f64
    });
    for t in 0..frames {
        let (mut g, mut fg) = (0, [0.0; 4]);
        for b in 0..MEL_BANDS {
            while b >= ends[g] && g < 3 {
                g += 1;
            }
            let log_v = (1.0 + 50.0 * f64::from(mel_raw[t * MEL_BANDS + b]) / mean_band).ln();
            if t > 0 {
                fg[g] += (log_v - prev[b]).max(0.0) / counts[g];
            }
            prev[b] = log_v;
        }
        onsets[t] = 1.4 * fg[0] + fg[1] + 0.7 * fg[2] + 0.5 * fg[3];
        kick[t] = fg[0] + 0.35 * fg[1];
        mid[t] = fg[1] + fg[2];
        struck[t] = fg.map(|v| v as f32);
    }
    (onsets, kick, mid, struck)
}

fn acf_window(x: &[f64], start: usize, end: usize, lag: f64) -> f64 {
    let lag_i = lag.floor() as usize;
    let frac = lag - lag_i as f64;
    let len = end.saturating_sub(start);
    if lag_i < 2 || lag_i + 1 >= len {
        return 0.0;
    }
    let n = len - lag_i - 1;
    let sum: f64 = (0..n)
        .map(|i| {
            x[start + i]
                * (x[start + i + lag_i] + frac * (x[start + i + lag_i + 1] - x[start + i + lag_i]))
        })
        .sum();
    sum / n as f64
}

fn window_tempo_scores(feat: &Features, bpms: &[f64], start: usize, end: usize) -> Vec<f64> {
    bpms.iter()
        .map(|&bpm| {
            let lag = feat.fps * 60.0 / bpm;
            let a1 = acf_window(&feat.onsets, start, end, lag);
            let a2 = acf_window(&feat.onsets, start, end, lag * 2.0);
            let bar_harm = (0.25 * acf_window(&feat.onsets, start, end, lag * 3.0))
                .max(0.25 * acf_window(&feat.onsets, start, end, lag * 4.0));
            let oct = (bpm / PREFERRED).log2();
            let prior = (-0.5 * (oct / 1.05) * (oct / 1.05)).exp();
            let mut s = (a1 + 0.45 * a2 + bar_harm) * prior;
            if bpm > 130.0 {
                let k1 = acf_window(&feat.kick_flux, start, end, lag).max(0.0);
                let k2 = acf_window(&feat.kick_flux, start, end, lag * 2.0).max(1e-9);
                let ratio = k1 / k2;
                if ratio >= 0.48 {
                    s *= 1.25;
                } else if ratio < 0.25 {
                    s *= 0.65;
                }
            }
            s.max(0.0)
        })
        .collect()
}

fn tempo_path(feat: &Features) -> Option<(Vec<f64>, f64)> {
    let n = feat.onsets.len();
    if feat.onsets.iter().all(|&v| v == 0.0) {
        return None;
    }
    let bpms: Vec<f64> = (0..BPM_BINS)
        .map(|i| SLOWEST * (FASTEST / SLOWEST).powf(i as f64 / (BPM_BINS - 1) as f64))
        .collect();
    let win_len = ((8.0 * feat.fps).round() as usize).clamp(32, n);
    let step = ((2.0 * feat.fps).round() as usize).max(1);
    let windows: Vec<(usize, usize)> = (0..n)
        .step_by(step)
        .map(|p| (p, (p + win_len).min(n)))
        .take_while(|&(p, e)| p == 0 || e < n || p < n.saturating_sub(win_len) + step)
        .collect();
    let w_count = windows.len();
    let all_scores: Vec<Vec<f64>> = windows
        .iter()
        .map(|&(s, e)| window_tempo_scores(feat, &bpms, s, e))
        .collect();
    let (mut prev_dp, mut back) = (all_scores[0].clone(), vec![vec![0; BPM_BINS]; w_count]);
    let mut cur_dp = vec![0.0; BPM_BINS];
    for w in 1..w_count {
        for curr in 0..BPM_BINS {
            let mut best = (0, f64::NEG_INFINITY);
            for prev in 0..BPM_BINS {
                let d = (bpms[curr] / bpms[prev]).log2();
                let v = prev_dp[prev] - 18.0 * d * d;
                if v > best.1 {
                    best = (prev, v);
                }
            }
            cur_dp[curr] = all_scores[w][curr] + best.1;
            back[w][curr] = best.0;
        }
        std::mem::swap(&mut prev_dp, &mut cur_dp);
    }
    let (mut idx, _) = prev_dp
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    let mut bins_path = vec![0usize; w_count];
    for w in (0..w_count).rev() {
        bins_path[w] = idx;
        idx = back[w][idx];
    }
    interpolate_tempo_path(n, &windows, &bins_path, &all_scores, &bpms, feat.fps)
}

fn interpolate_tempo_path(
    n: usize,
    windows: &[(usize, usize)],
    bins_path: &[usize],
    all_scores: &[Vec<f64>],
    bpms: &[f64],
    fps: f64,
) -> Option<(Vec<f64>, f64)> {
    let log_step = (FASTEST / SLOWEST).ln() / (BPM_BINS - 1) as f64;
    let mut centers = Vec::with_capacity(windows.len());
    let mut periods = Vec::with_capacity(windows.len());
    let mut contrasts = Vec::new();
    for (w, &(s, e)) in windows.iter().enumerate() {
        let (b, scores) = (bins_path[w], &all_scores[w]);
        let top = scores[b];
        if top > 0.0 {
            contrasts.push(((top - quantile(scores, 0.5)) / top).clamp(0.0, 1.0));
        }
        let bend = if b > 0 && b + 1 < BPM_BINS {
            scores[b - 1] - 2.0 * top + scores[b + 1]
        } else {
            0.0
        };
        let shift = if bend < 0.0 {
            (0.5 * (scores[b - 1] - scores[b + 1]) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        centers.push((s + e) as f64 * 0.5);
        periods.push(fps * 60.0 / (bpms[b] * (shift * log_step).exp()));
    }
    let clarity = mean(&contrasts);
    if clarity <= 0.01 {
        return None;
    }
    let per_frame = (0..n)
        .map(|t| {
            let tf = t as f64;
            let r = centers.partition_point(|&c| c < tf);
            if r == 0 {
                periods[0]
            } else if r >= centers.len() {
                periods[centers.len() - 1]
            } else {
                let a = (tf - centers[r - 1]) / (centers[r] - centers[r - 1]).max(1e-9);
                periods[r - 1] + a * (periods[r] - periods[r - 1])
            }
        })
        .collect();
    Some((per_frame, clarity))
}

fn track_path(onsets: &[f64], periods: &[f64]) -> Vec<usize> {
    let n = onsets.len();
    if n == 0 || periods.len() != n {
        return Vec::new();
    }
    let (mut best, mut back) = (vec![0.0; n], vec![None; n]);
    for t in 0..n {
        let p = periods[t].max(4.0);
        let (near, far) = (
            (p * 0.5).round().max(1.0) as usize,
            (p * 2.0).round() as usize,
        );
        let mut link: Option<(f64, usize)> = None;
        if t >= near {
            for (prev, &before) in best
                .iter()
                .enumerate()
                .take(t - near + 1)
                .skip(t.saturating_sub(far))
            {
                let s = before - TIGHTNESS * ((t - prev) as f64 / p).ln().powi(2);
                if link.is_none_or(|(top, _)| s > top) {
                    link = Some((s, prev));
                }
            }
        }
        if let Some((s, prev)) = link.filter(|&(s, _)| s > 0.0) {
            best[t] = onsets[t] + s;
            back[t] = Some(prev);
        } else {
            best[t] = onsets[t];
        }
    }
    let tail = n.saturating_sub(periods.last().copied().unwrap_or(25.0).round().max(4.0) as usize);
    let Some((mut at, _)) = best
        .iter()
        .enumerate()
        .skip(tail)
        .max_by(|a, b| a.1.total_cmp(b.1))
    else {
        return Vec::new();
    };
    let mut out = vec![at];
    while let Some(prev) = back[at] {
        out.push(prev);
        at = prev;
    }
    out.reverse();
    out
}

fn beat_clarity(feat: &Features, beats: &[usize], periods: &[f64], path_clarity: f64) -> f64 {
    if beats.len() < 8 {
        return 0.0;
    }
    let all_mean = mean(&feat.onsets).max(1e-9);
    let peaks: Vec<f64> = beats
        .iter()
        .map(|&b| {
            feat.onsets[b.saturating_sub(1)..(b + 2).min(feat.onsets.len())]
                .iter()
                .copied()
                .fold(0.0, f64::max)
        })
        .collect();
    let onset_ratio = ((mean(&peaks) / all_mean - 1.0) / 2.2).clamp(0.0, 1.0);
    if onset_ratio < 0.08 || path_clarity < 0.08 {
        return 0.0;
    }
    let hit_frac =
        peaks.iter().filter(|&&p| p > all_mean * 0.85).count() as f64 / peaks.len() as f64;
    let regular = beats
        .windows(2)
        .filter(|w| {
            let p = periods[w[0]].max(1.0);
            ((w[1] - w[0]) as f64 - p).abs() <= p * 0.25
        })
        .count() as f64
        / beats.len().saturating_sub(1).max(1) as f64;
    (0.40 * path_clarity
        + 0.30 * onset_ratio
        + 0.15 * hit_frac
        + 0.15 * regular * (onset_ratio / 0.35).min(1.0))
    .clamp(0.0, 1.0)
}

struct BeatCue {
    chroma: [f64; CHROMA_BINS],
    chroma_change: f64,
    kick: f64,
    mid: f64,
    lvl: [f64; 2],
}

fn beat_cues(beats: &[usize], feat: &Features) -> Vec<BeatCue> {
    let mut raw_c = Vec::with_capacity(beats.len());
    let mut cues: Vec<BeatCue> = Vec::with_capacity(beats.len());
    for (k, &at) in beats.iter().enumerate() {
        let to = beats
            .get(k + 1)
            .copied()
            .unwrap_or(feat.full_rms.len())
            .clamp(at + 1, feat.full_rms.len().max(at + 1));
        let mut avg = [0.0; CHROMA_BINS];
        for c in &feat.chroma[at..to] {
            for b in 0..CHROMA_BINS {
                avg[b] += c[b];
            }
        }
        raw_c.push((avg, avg.iter().map(|v| v * v).sum::<f64>().sqrt()));
        let (l0, l1) = (at.saturating_sub(1), (at + 3).min(feat.low_rms.len()));
        let (m0, m1) = (at.saturating_sub(2), (at + 3).min(feat.mid_flux.len()));
        let lvl = [
            (1.0 + mean(&feat.full_rms[at..to]) * 1e2).ln(),
            (1.0 + mean(&feat.low_rms[at..to]) * 1e2).ln(),
        ];
        cues.push(BeatCue {
            chroma: [0.0; CHROMA_BINS],
            chroma_change: 0.0,
            kick: feat.low_rms[l0..l1].iter().copied().fold(0.0, f64::max),
            mid: feat.mid_flux[m0..m1].iter().copied().fold(0.0, f64::max),
            lvl,
        });
    }
    let mags: Vec<f64> = raw_c.iter().map(|&(_, m)| m).collect();
    let mag_floor = quantile(&mags, 0.9) * 0.25;
    let mut tonal = Vec::with_capacity(cues.len());
    for ((avg, mag), cue) in raw_c.into_iter().zip(cues.iter_mut()) {
        let div = mag.max(mag_floor).max(1e-9);
        for (dst, &src) in cue.chroma.iter_mut().zip(&avg) {
            *dst = src / div;
        }
        let top = avg.iter().copied().fold(0.0, f64::max);
        let base = quantile(&avg, 0.25);
        tonal.push(if mag < mag_floor || base > 0.35 * top {
            0.0
        } else {
            (top - base) / mag
        });
    }
    for k in 1..cues.len() {
        let tw = ((tonal[k].min(tonal[k - 1]) - 0.18) / 0.20).clamp(0.0, 1.0);
        cues[k].chroma_change = (0..CHROMA_BINS)
            .map(|b| (cues[k].chroma[b] - cues[k - 1].chroma[b]).powi(2))
            .sum::<f64>()
            .sqrt()
            * tw;
    }
    cues
}

fn choose_metre_and_downbeat(beats: &[usize], feat: &Features) -> (u8, usize, f64) {
    let n = beats.len();
    if n < 6 {
        return (4, 0, 0.0);
    }
    let cues = beat_cues(beats, feat);
    let c_sc = (cues.iter().map(|c| c.chroma_change).sum::<f64>() / n as f64).max(0.25);
    let (k_mean, kv) = mean_var(|i| cues[i].kick, n);
    let (m_mean, mv) = mean_var(|i| cues[i].mid, n);
    let k_var = kv.max((k_mean * 0.08).powi(2)).max(1e-9);
    let m_var = mv.max((m_mean * 0.08).powi(2)).max(1e-9);
    let lag_corr = |lag: usize| -> f64 {
        if n <= lag + 2 {
            return 0.0;
        }
        (0..(n - lag))
            .map(|k| {
                let dot: f64 = (0..CHROMA_BINS)
                    .map(|b| cues[k].chroma[b] * cues[k + lag].chroma[b])
                    .sum();
                let ck = (cues[k].kick - k_mean) * (cues[k + lag].kick - k_mean) / k_var;
                let cm = (cues[k].mid - m_mean) * (cues[k + lag].mid - m_mean) / m_var;
                0.5 * dot + 0.45 * ck.clamp(-2.0, 2.0) + 0.35 * cm.clamp(-2.0, 2.0)
            })
            .sum::<f64>()
            / (n - lag) as f64
    };
    let (corr_3, corr_4) = (lag_corr(3), lag_corr(4));
    let mut candidates = Vec::new();
    for (per_bar, bonus) in [
        (3, 0.8 * (corr_3 - corr_4)),
        (4, 0.8 * (corr_4 - corr_3) + 0.04),
    ] {
        score_metre(
            per_bar,
            &cues,
            c_sc,
            k_mean.max(1e-6),
            bonus,
            &mut candidates,
        );
    }
    candidates.sort_by(|a, b| b.2.total_cmp(&a.2));
    let (best, second) = (candidates[0], candidates.get(1).map_or(0.0, |c| c.2));
    (
        best.0,
        best.1,
        ((best.2 - second) / best.2.abs().max(1.0)).clamp(0.0, 1.0),
    )
}

fn score_metre(
    per_bar: usize,
    cues: &[BeatCue],
    c_sc: f64,
    k_sc: f64,
    bonus: f64,
    out: &mut Vec<(u8, usize, f64)>,
) {
    let n = cues.len();
    let steps: Vec<f64> = (0..n)
        .map(|k| {
            if k < per_bar || k + per_bar > n {
                return 0.0;
            }
            let (mut df, mut dl) = (0.0, 0.0);
            for j in 0..per_bar {
                df += cues[k + j].lvl[0] - cues[k - per_bar + j].lvl[0];
                dl += cues[k + j].lvl[1] - cues[k - per_bar + j].lvl[1];
            }
            if df + dl > 0.0 {
                (df + dl) / per_bar as f64
            } else {
                0.0
            }
        })
        .collect();
    let active: Vec<f64> = steps.iter().copied().filter(|&s| s > 0.0).collect();
    let s_sc = mean(&active).max(0.25);
    for phase in 0..per_bar.min(n) {
        let mut sums = [(0.0, 0usize); 2];
        for (k, c) in cues.iter().enumerate() {
            let peak = k > per_bar
                && k + per_bar < n
                && steps[k] >= steps[k - 1]
                && steps[k] > steps[k + 1];
            let sw = if peak {
                (steps[k] / s_sc).min(3.0)
            } else {
                0.0
            };
            let sc =
                2.0 * (c.chroma_change / c_sc).min(3.0) + 1.6 * sw + 2.0 * (c.kick / k_sc).min(3.0);
            let slot = &mut sums[usize::from(k % per_bar != phase)];
            slot.0 += sc;
            slot.1 += 1;
        }
        let d = sums[0].0 / sums[0].1.max(1) as f64 - sums[1].0 / sums[1].1.max(1) as f64 + bonus;
        out.push((per_bar as u8, phase, d));
    }
}

fn segment_energy(feat: &Features, starts: &[usize]) -> Vec<f64> {
    let loud = |e: &[f64]| -> Vec<f64> {
        let per: Vec<f64> = starts
            .iter()
            .enumerate()
            .map(|(j, &from)| {
                let to = starts
                    .get(j + 1)
                    .copied()
                    .unwrap_or(e.len())
                    .clamp(from + 1, e.len().max(from + 1));
                mean(e.get(from..to).unwrap_or(&[]))
            })
            .collect();
        let top = quantile(&per, 0.9).max(1e-9);
        per.iter().map(|v| (v / top).min(1.0)).collect()
    };
    loud(&feat.full_rms)
        .iter()
        .zip(loud(&feat.low_rms))
        .map(|(f, l)| (0.6 * f + 0.4 * l).clamp(0.0, 1.0))
        .collect()
}

/// Adds `share` of a frame to a running mean.
fn add<const N: usize, T: Copy + Into<f64>>(mean: &mut [f64; N], frame: &[T; N], share: f64) {
    for (m, v) in mean.iter_mut().zip(frame) {
        *m += (*v).into() * share;
    }
}

/// What each bar (they begin at `starts`) holds, for finding the parts of the song.
fn bar_means(feat: &Features, starts: &[usize]) -> Vec<Bar> {
    let end = feat.full_rms.len();
    starts
        .iter()
        .enumerate()
        .map(|(i, &from)| {
            let to = starts.get(i + 1).copied().unwrap_or(end).min(end);
            let share = 1.0 / to.saturating_sub(from).max(1) as f64;
            let mut bar = Bar::default();
            for t in from..to {
                add(&mut bar.power, &feat.bands[t], share);
                add(&mut bar.notes, &feat.chroma[t], share);
                add(&mut bar.struck, &feat.struck[t], share);
            }
            bar
        })
        .collect()
}

/// The parts of a song whose bars (or loudness windows, without a `beat`) begin at `starts`,
/// and how loud its loud stretches are.
fn parts_and_loudness(
    feat: &Features,
    starts: &[usize],
    duration: f64,
    beat: bool,
) -> (Vec<SongPart>, Option<f64>) {
    let bars = bar_means(feat, starts);
    let at: Vec<f64> = starts.iter().map(|&f| f as f64 / feat.fps).collect();
    let heard_to = feat.full_rms.len() as f64 / feat.fps;
    let parts = parts::find(&bars, &at, heard_to, duration, beat);
    let loud = quantile(&feat.full_rms, 0.9);
    (parts, (loud > 0.0).then(|| 20.0 * loud.log10()))
}

fn loudness_windows(feat: &Features, duration: f64, sure: f64) -> HeardDetail {
    let step = ((NO_BEAT_WINDOW * feat.fps).round() as usize).max(1);
    let starts: Vec<usize> = (0..feat.full_rms.len()).step_by(step).collect();
    let bars = starts
        .iter()
        .map(|&f| (f as f64 / feat.fps).min(duration))
        .collect();
    let heard = Heard {
        bpm: 0.0,
        beats: Vec::new(),
        bars,
        energy: segment_energy(feat, &starts),
    };
    let (parts, loudness) = parts_and_loudness(feat, &starts, duration, false);
    HeardDetail {
        heard,
        per_bar: 4,
        sure,
        parts,
        loudness,
    }
}

/// Listens to mono samples at `rate`, returning beats, bars, loudness, detected metre, beat
/// confidence and the parts of the song.
#[must_use]
pub fn listen_detail(samples: &[f32], rate: u32) -> HeardDetail {
    if rate == 0 || samples.is_empty() {
        return HeardDetail::default();
    }
    let duration = samples.len() as f64 / f64::from(rate);
    let sq: f64 = samples
        .iter()
        .map(|&s| {
            if s.is_finite() {
                f64::from(s).powi(2)
            } else {
                0.0
            }
        })
        .sum();
    let rms = (sq / samples.len() as f64).sqrt();
    if !duration.is_finite() || duration < MIN_SECONDS || rms < 1e-5 {
        return HeardDetail::default();
    }
    let Some(feat) = extract_features(samples, rate) else {
        return HeardDetail::default();
    };
    let Some((periods, path_clarity)) = tempo_path(&feat) else {
        return loudness_windows(&feat, duration, 0.0);
    };
    let frames = track_path(&feat.onsets, &periods);
    let clarity = beat_clarity(&feat, &frames, &periods, path_clarity);
    if frames.len() < 8 || clarity < CLEAR_BEAT_MIN {
        return loudness_windows(&feat, duration, clarity);
    }
    let seconds = |frame: usize| frame as f64 / feat.fps;
    let mut gaps: Vec<f64> = frames
        .windows(2)
        .map(|w| seconds(w[1]) - seconds(w[0]))
        .collect();
    gaps.sort_by(f64::total_cmp);
    let median = gaps[gaps.len() / 2];
    let steady: Vec<f64> = gaps
        .iter()
        .copied()
        .filter(|g| (g - median).abs() <= median * 0.12)
        .collect();
    let beat = if steady.is_empty() {
        median
    } else {
        mean(&steady)
    };
    if !beat.is_finite() || beat <= 0.0 {
        return loudness_windows(&feat, duration, 0.0);
    }
    let (per_bar, phase, margin) = choose_metre_and_downbeat(&frames, &feat);
    let bar_frames: Vec<usize> = frames
        .iter()
        .skip(phase)
        .step_by(usize::from(per_bar))
        .copied()
        .collect();
    let heard = Heard {
        bpm: 60.0 / beat,
        beats: frames.iter().map(|&f| seconds(f)).collect(),
        bars: bar_frames.iter().map(|&f| seconds(f)).collect(),
        energy: segment_energy(&feat, &bar_frames),
    };
    let (parts, loudness) = parts_and_loudness(&feat, &bar_frames, duration, true);
    HeardDetail {
        heard,
        per_bar,
        sure: (0.75 * clarity + 0.25 * margin).clamp(0.0, 1.0),
        parts,
        loudness,
    }
}

/// Listens to a song given as mono samples at `rate`. A song too short or silent comes back
/// empty; a non-silent song with no clear beat comes back with `bpm = 0` and loudness windows in
/// `bars` and `energy`.
#[must_use]
pub fn listen(samples: &[f32], rate: u32) -> Heard {
    listen_detail(samples, rate).heard
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "listen_tests.rs"]
mod tests;
