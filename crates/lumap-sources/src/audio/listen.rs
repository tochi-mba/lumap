//! Listening to a song: its tempo, where its beats and bars fall, and how loud each bar is.
//! That is what a show needs to move with the music, and no more: this is not a transcription.
//!
//! The method is the classic one. The song is cut into short frames; how much the energy rises
//! from one frame to the next (in the bass, where the kick drum is, and overall) says where
//! something starts. The tempo is the spacing at which those rises repeat most strongly, with a
//! mild preference for tempos people dance to. The beats are the evenly spaced run of frames
//! that collects the most rises (dynamic programming, after Ellis 2007), and the first beat of
//! the bar is the one in four where the song most often changes and the kick lands hardest.
//!
//! Pure arithmetic on samples: decoding is [`super::decode`]'s business.

/// Samples per analysis frame.
const HOP: usize = 128;
/// The slowest and fastest tempo looked for, in beats per minute.
const SLOWEST: f64 = 60.0;
const FASTEST: f64 = 180.0;
/// The tempo preferred when the song fits several (half or double time).
const PREFERRED: f64 = 108.0;
/// How strongly beats are held to an even spacing (Ellis's tightness).
const TIGHTNESS: f64 = 100.0;

/// What listening found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Heard {
    /// Tempo in beats per minute; `0` when the song has no beat that could be found.
    pub bpm: f64,
    /// When every beat falls, in seconds from the start of the song.
    pub beats: Vec<f64>,
    /// When every bar starts (every fourth beat), in seconds.
    pub bars: Vec<f64>,
    /// How loud each bar is, `0..=1` against the song's loud passages; one per bar.
    pub energy: Vec<f64>,
}

/// Per-frame energy, overall and in the bass.
struct Bands {
    full: Vec<f64>,
    low: Vec<f64>,
}

fn bands(samples: &[f32], rate: u32) -> Bands {
    let a = 1.0 - (-std::f64::consts::TAU * 160.0 / f64::from(rate.max(1))).exp();
    let (mut l1, mut l2) = (0.0, 0.0);
    let mut out = Bands {
        full: Vec::with_capacity(samples.len() / HOP + 1),
        low: Vec::with_capacity(samples.len() / HOP + 1),
    };
    for chunk in samples.chunks(HOP) {
        let (mut full, mut low) = (0.0, 0.0);
        for &s in chunk {
            let x = if s.is_finite() { f64::from(s) } else { 0.0 };
            l1 += a * (x - l1);
            l2 += a * (l1 - l2);
            full += x * x;
            low += l2 * l2;
        }
        out.full.push(full / chunk.len() as f64);
        out.low.push(low / chunk.len() as f64);
    }
    out
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// How much the (compressed) energy rises into each frame.
fn rises(energy: &[f64]) -> Vec<f64> {
    let scale = mean(energy).max(1e-12);
    let level = |v: f64| (1.0 + 20.0 * v / scale).ln();
    let mut out = vec![0.0; energy.len()];
    for i in 1..energy.len() {
        out[i] = (level(energy[i]) - level(energy[i - 1])).max(0.0);
    }
    out
}

/// Where things start: the rises in the bass and overall, with the local average taken away
/// (a busy passage does not drown a sparse one) and scaled to unit spread. Empty for silence.
fn onsets(b: &Bands, fps: f64) -> Vec<f64> {
    let (low, full) = (rises(&b.low), rises(&b.full));
    let raw: Vec<f64> = low.iter().zip(&full).map(|(l, f)| l + 0.6 * f).collect();
    let half = (fps / 2.0).round() as usize;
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
    let m = mean(&out);
    let spread =
        (out.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / out.len().max(1) as f64).sqrt();
    if spread < 1e-9 {
        return Vec::new();
    }
    for v in &mut out {
        *v /= spread;
    }
    out
}

/// The beat period in frames: the spacing at which the onsets repeat most strongly, counting
/// the spacings two and four times as long (a beat's bar repeats too), weighted towards the
/// preferred tempo.
fn period(onsets: &[f64], fps: f64) -> Option<f64> {
    let (lo, hi) = (
        (fps * 60.0 / FASTEST).floor() as usize,
        (fps * 60.0 / SLOWEST).ceil() as usize,
    );
    if lo < 2 || onsets.len() < hi * 8 {
        return None;
    }
    let acf = |lag: usize| -> f64 {
        if lag >= onsets.len() {
            return 0.0;
        }
        let n = onsets.len() - lag;
        onsets[..n]
            .iter()
            .zip(&onsets[lag..])
            .map(|(a, b)| a * b)
            .sum::<f64>()
            / n as f64
    };
    let score = |lag: usize| -> f64 {
        let bpm = fps * 60.0 / lag as f64;
        let octaves = (bpm / PREFERRED).log2();
        let prior = (-0.5 * (octaves / 0.6) * (octaves / 0.6)).exp();
        (acf(lag) + 0.5 * acf(lag * 2) + 0.25 * acf(lag * 4)) * prior
    };
    let scores: Vec<f64> = (lo..=hi).map(score).collect();
    let (best, top) = scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if *top <= 0.0 {
        return None;
    }
    // A parabola through the peak and its neighbours places it between whole frames.
    let shift = if best > 0 && best + 1 < scores.len() {
        let (l, c, r) = (scores[best - 1], scores[best], scores[best + 1]);
        let bend = l - 2.0 * c + r;
        if bend < 0.0 {
            (0.5 * (l - r) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        }
    } else {
        0.0
    };
    Some((lo + best) as f64 + shift)
}

/// The frames the beats fall on: the run of frames about one period apart that collects the
/// most onset strength.
fn track(onsets: &[f64], period: f64) -> Vec<usize> {
    let n = onsets.len();
    let (near, far) = (
        (period / 2.0).round().max(1.0) as usize,
        (period * 2.0).round() as usize,
    );
    let mut best = vec![0.0f64; n];
    let mut back: Vec<Option<usize>> = vec![None; n];
    for t in 0..n {
        let mut link: Option<(f64, usize)> = None;
        if t >= near {
            let from = t.saturating_sub(far);
            for (prev, &before) in best.iter().enumerate().take(t - near + 1).skip(from) {
                let gap = ((t - prev) as f64 / period).ln();
                let s = before - TIGHTNESS * gap * gap;
                if link.is_none_or(|(top, _)| s > top) {
                    link = Some((s, prev));
                }
            }
        }
        match link {
            Some((s, prev)) if s > 0.0 => {
                best[t] = onsets[t] + s;
                back[t] = Some(prev);
            }
            _ => best[t] = onsets[t],
        }
    }
    let tail = n.saturating_sub(period.round() as usize);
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

/// Which of the first four beats starts the bar: the one in four on which the song most often
/// changes, from the four beats before to the four after (sections start on a bar), with the
/// weight of the kick landing there as a second opinion.
fn downbeat(beats: &[usize], b: &Bands) -> usize {
    let level = |e: &[f64], k: usize| -> f64 {
        let (from, to) = (beats[k], beats.get(k + 1).copied().unwrap_or(e.len()));
        let to = to.clamp(from + 1, e.len().max(from + 1));
        (1.0 + mean(e.get(from..to).unwrap_or(&[])) * 1e3).ln()
    };
    let (full, low): (Vec<f64>, Vec<f64>) = (0..beats.len())
        .map(|k| (level(&b.full, k), level(&b.low, k)))
        .unzip();
    let kicks = rises(&b.low);
    let kick = |k: usize| -> f64 {
        let (from, to) = (beats[k].saturating_sub(2), (beats[k] + 3).min(kicks.len()));
        kicks
            .get(from..to)
            .unwrap_or(&[])
            .iter()
            .fold(0.0, |a: f64, v| a.max(*v))
    };
    let step = |k: usize| -> f64 {
        if k < 4 || k + 4 > beats.len() {
            return 0.0;
        }
        (mean(&full[k..k + 4]) - mean(&full[k - 4..k])).abs()
            + (mean(&low[k..k + 4]) - mean(&low[k - 4..k])).abs()
    };
    let steps: Vec<f64> = (0..beats.len()).map(step).collect();
    let hits: Vec<f64> = (0..beats.len()).map(kick).collect();
    let changing: Vec<f64> = steps.iter().copied().filter(|s| *s > 0.0).collect();
    let (step_scale, hit_scale) = (mean(&changing).max(1e-9), mean(&hits).max(1e-9));
    // A change counts once, on the beat where it is sharpest, and no single change (the
    // silence after the last note, say) outvotes the rest.
    let change = |k: usize| -> f64 {
        let inside = k >= 5 && k + 5 <= beats.len();
        if inside && steps[k] >= steps[k - 1] && steps[k] > steps[k + 1] {
            (steps[k] / step_scale).min(3.0)
        } else {
            0.0
        }
    };
    (0..4usize.min(beats.len()))
        .map(|phase| {
            let total: f64 = (phase..beats.len())
                .step_by(4)
                .map(|k| 2.0 * change(k) + hits[k] / hit_scale)
                .sum();
            (phase, total)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(phase, _)| phase)
}

/// A value below which `q` of the values lie.
fn quantile(values: &[f64], q: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let i = ((sorted.len().saturating_sub(1)) as f64 * q).round() as usize;
    sorted.get(i).copied().unwrap_or(0.0)
}

/// Listens to a song given as mono samples at `rate`. A song too short or too quiet to find a
/// beat in comes back empty, with a tempo of `0`.
#[must_use]
pub fn listen(samples: &[f32], rate: u32) -> Heard {
    let fps = f64::from(rate.max(1)) / HOP as f64;
    let b = bands(samples, rate);
    let onsets = onsets(&b, fps);
    let Some(period) = period(&onsets, fps) else {
        return Heard::default();
    };
    let frames = track(&onsets, period);
    if frames.len() < 8 {
        return Heard::default();
    }
    let seconds = |frame: usize| frame as f64 / fps;
    let mut gaps: Vec<f64> = frames
        .windows(2)
        .map(|w| seconds(w[1]) - seconds(w[0]))
        .collect();
    gaps.sort_by(f64::total_cmp);
    // Beats sit on analysis frames, so one gap is only right to a frame; the mean of the steady
    // ones (near the median) is right to a small part of one.
    let median = gaps[gaps.len() / 2];
    let steady: Vec<f64> = gaps
        .iter()
        .copied()
        .filter(|g| (g - median).abs() <= median * 0.1)
        .collect();
    // Never empty: the median is one of them.
    let beat = mean(&steady);
    let phase = downbeat(&frames, &b);
    let bar_frames: Vec<usize> = frames.iter().skip(phase).step_by(4).copied().collect();
    let loud = |e: &[f64]| -> Vec<f64> {
        let per_bar: Vec<f64> = bar_frames
            .iter()
            .enumerate()
            .map(|(j, &from)| {
                let to = bar_frames
                    .get(j + 1)
                    .copied()
                    .unwrap_or(e.len())
                    .clamp(from + 1, e.len().max(from + 1));
                mean(e.get(from..to).unwrap_or(&[])).sqrt()
            })
            .collect();
        let top = quantile(&per_bar, 0.9).max(1e-9);
        per_bar.iter().map(|v| (v / top).min(1.0)).collect()
    };
    let (full, low) = (loud(&b.full), loud(&b.low));
    Heard {
        bpm: 60.0 / beat,
        beats: frames.iter().map(|&f| seconds(f)).collect(),
        bars: bar_frames.iter().map(|&f| seconds(f)).collect(),
        energy: full
            .iter()
            .zip(&low)
            .map(|(f, l)| 0.6 * f + 0.4 * l)
            .collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const RATE: u32 = 11_025;

    /// A drum pattern at `bpm`: a kick on every beat (harder on the first of the bar), a snare
    /// of noise on two and four, hats between. The first `quiet_bars` bars have hats and a
    /// soft kick only; `lead` seconds of silence come first.
    fn drums(bpm: f64, bars: usize, quiet_bars: usize, lead: f64) -> (Vec<f32>, Vec<f64>) {
        let beat = 60.0 / bpm;
        let total = lead + bars as f64 * 4.0 * beat + 0.5;
        let n = (total * f64::from(RATE)) as usize;
        let mut out = vec![0.0f32; n];
        let mut seed = 12_345u32;
        let mut noise = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0
        };
        let mut downbeats = Vec::new();
        for k in 0..bars * 4 {
            let at = lead + k as f64 * beat;
            let (bar, in_bar) = (k / 4, k % 4);
            if in_bar == 0 {
                downbeats.push(at);
            }
            let quiet = bar < quiet_bars;
            let kick = match (quiet, in_bar) {
                (true, _) => 0.15,
                (false, 0) => 0.9,
                (false, _) => 0.6,
            };
            let start = (at * f64::from(RATE)) as usize;
            for i in 0..(0.25 * f64::from(RATE)) as usize {
                let t = i as f64 / f64::from(RATE);
                let Some(s) = out.get_mut(start + i) else {
                    break;
                };
                *s += (kick * (t * 62.0 * std::f64::consts::TAU).sin() * (-t * 18.0).exp()) as f32;
                if !quiet && in_bar % 2 == 1 {
                    *s += (0.35 * noise() * (-t * 30.0).exp()) as f32;
                }
            }
            let hat = ((at + beat / 2.0) * f64::from(RATE)) as usize;
            for i in 0..(0.04 * f64::from(RATE)) as usize {
                let t = i as f64 / f64::from(RATE);
                if let Some(s) = out.get_mut(hat + i) {
                    *s += (0.12 * noise() * (-t * 90.0).exp()) as f32;
                }
            }
        }
        (out, downbeats)
    }

    fn close(found: &[f64], truth: &[f64], within: f64) -> usize {
        truth
            .iter()
            .filter(|t| found.iter().any(|f| (f - **t).abs() <= within))
            .count()
    }

    #[test]
    fn tempo_beats_bars_and_loudness_of_a_drum_pattern() {
        for bpm in [96.0, 104.0, 128.0] {
            let (samples, downbeats) = drums(bpm, 24, 8, 0.37);
            let heard = listen(&samples, RATE);
            assert!(
                (heard.bpm - bpm).abs() < bpm * 0.015,
                "{bpm}: heard {}",
                heard.bpm
            );
            let beat = 60.0 / bpm;
            let truth: Vec<f64> = (0..24 * 4).map(|k| 0.37 + f64::from(k) * beat).collect();
            let hit = close(&heard.beats, &truth, 0.04);
            assert!(hit >= 90, "{bpm}: {hit} of 96 beats found");
            let on_one = close(&heard.bars, &downbeats, 0.05);
            assert!(on_one >= 20, "{bpm}: {on_one} of 24 bars start on the one");
            assert_eq!(heard.bars.len(), heard.energy.len());
            // The quiet opening reads quieter than the full pattern.
            let level = |from: f64, to: f64| {
                let picked: Vec<f64> = heard
                    .bars
                    .iter()
                    .zip(&heard.energy)
                    .filter(|(t, _)| **t >= from && **t < to)
                    .map(|(_, e)| *e)
                    .collect();
                mean(&picked)
            };
            let (quiet, loud) = (
                level(1.0, downbeats[6]),
                level(downbeats[10], downbeats[22]),
            );
            assert!(
                quiet < 0.5 && loud > 0.8,
                "{bpm}: quiet {quiet}, loud {loud}"
            );
        }
    }

    #[test]
    fn silence_noise_and_scraps_have_no_beat() {
        assert_eq!(listen(&[], RATE), Heard::default());
        assert_eq!(
            listen(&vec![0.0; RATE as usize * 20], RATE),
            Heard::default()
        );
        let (short, _) = drums(120.0, 1, 0, 0.0);
        assert_eq!(listen(&short, RATE), Heard::default(), "too short to tell");
        assert_eq!(listen(&[f32::NAN; 4000], RATE), Heard::default());
        assert_eq!(listen(&[0.5; 64], 0).bpm, 0.0, "a rate of zero is survived");
    }

    #[test]
    fn the_helpers_hold_at_their_edges() {
        assert_eq!(mean(&[]), 0.0);
        assert_eq!(quantile(&[], 0.5), 0.0);
        assert_eq!(quantile(&[3.0, 1.0, 2.0], 0.5), 2.0);
        assert_eq!(quantile(&[3.0, 1.0, 2.0], 1.0), 3.0);
        assert!(track(&[], 40.0).is_empty());
        // Onsets that never repeat give no tempo; a flat score has no peak to refine.
        let mut lone = vec![0.0; 2000];
        lone[700] = 5.0;
        assert_eq!(period(&lone, 86.0), None);
        assert_eq!(period(&[1.0; 100], 86.0), None, "too little to listen to");
        let even = vec![1.0; 2000];
        assert!(period(&even, 86.0).is_some());
    }
}
