//! How loud the sound is in sixteen frequency bands, from the samples lumap's own mixer plays:
//! what the Audio scope draws its spectrum from (see [`crate::SourceSet::set_audio_bands`]).
//!
//! The bands are spaced evenly in pitch from [`LOWEST_HZ`] to [`HIGHEST_HZ`]. A [`BandMeter`]
//! keeps the last [`WINDOW`] samples it was given and, when asked, takes a Hann-windowed
//! Fourier transform of them (a small radix-2 transform written here: no crate for it) and
//! sums the power that falls in each band. Nothing here reads a clock or allocates once made.

/// How many bands.
pub const BANDS: usize = 16;
/// The middle of the lowest band, in hertz.
pub const LOWEST_HZ: f64 = 40.0;
/// The middle of the highest band, in hertz.
pub const HIGHEST_HZ: f64 = 12_000.0;
/// Samples looked at for each reading: about 43 ms at 48 kHz, fine enough to tell 40 Hz from
/// 60 Hz.
pub const WINDOW: usize = 2048;
/// A band this many decibels under full scale, or quieter, reads 0; full scale reads 1.
const FLOOR_DB: f64 = 48.0;

/// The loudness of each band, low to high, every one `0..=1`.
pub type Bands = [f32; BANDS];

/// The middle of band `i` in hertz: [`LOWEST_HZ`] times the same step for each band, up to
/// [`HIGHEST_HZ`].
#[must_use]
pub fn band_centre(i: usize) -> f64 {
    let step = (HIGHEST_HZ / LOWEST_HZ).ln() / (BANDS - 1) as f64;
    LOWEST_HZ * (step * i as f64).exp()
}

/// Keeps the latest samples of a sound and says how loud each band of it is.
#[derive(Debug, Clone)]
pub struct BandMeter {
    /// The latest [`WINDOW`] samples, a ring.
    ring: Vec<f32>,
    /// Where the next sample goes.
    at: usize,
    /// The Hann window.
    hann: Vec<f64>,
    /// The transform's twiddles: `e^(-2 pi i k / WINDOW)` for the first half of `k`.
    twiddles: Vec<(f64, f64)>,
    /// The first and last bin of each band.
    bins: [(usize, usize); BANDS],
    /// Room for the transform.
    re: Vec<f64>,
    im: Vec<f64>,
}

impl BandMeter {
    /// A meter for sound sampled `rate` times a second, silent until it is given samples.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        let n = WINDOW as f64;
        let hann = (0..WINDOW)
            .map(|k| 0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / n).cos())
            .collect();
        let twiddles = (0..WINDOW / 2)
            .map(|k| {
                let a = -std::f64::consts::TAU * k as f64 / n;
                (a.cos(), a.sin())
            })
            .collect();
        Self {
            ring: vec![0.0; WINDOW],
            at: 0,
            hann,
            twiddles,
            bins: band_bins(rate),
            re: vec![0.0; WINDOW],
            im: vec![0.0; WINDOW],
        }
    }

    /// Takes in samples (`-1..=1`, one channel), oldest first.
    pub fn push(&mut self, samples: impl IntoIterator<Item = f32>) {
        for s in samples {
            self.ring[self.at] = if s.is_finite() { s } else { 0.0 };
            self.at = (self.at + 1) % WINDOW;
        }
    }

    /// Forgets every sample: silence.
    pub fn clear(&mut self) {
        self.ring.fill(0.0);
        self.at = 0;
    }

    /// How loud each band of the latest [`WINDOW`] samples is: 1 for a sine at full scale
    /// whose pitch falls in the band, 0 for one [`FLOOR_DB`] under it or quieter, and in
    /// between by its loudness in decibels.
    pub fn bands(&mut self) -> Bands {
        for k in 0..WINDOW {
            let s = self.ring[(self.at + k) % WINDOW];
            self.re[k] = f64::from(s) * self.hann[k];
            self.im[k] = 0.0;
        }
        fft(&mut self.re, &mut self.im, &self.twiddles);
        let mut out = [0.0; BANDS];
        for (v, &(lo, hi)) in out.iter_mut().zip(&self.bins) {
            let power: f64 = (lo..=hi)
                .map(|k| self.re[k] * self.re[k] + self.im[k] * self.im[k])
                .sum();
            *v = loudness(power);
        }
        out
    }
}

/// A band's power (summed squared magnitudes of its bins) as `0..=1`: a sine of amplitude
/// `a` whose whole main lobe falls in the band sums to `1.5 * (a * WINDOW / 4)^2` under the
/// Hann window.
fn loudness(power: f64) -> f32 {
    let amplitude = (power / 1.5).sqrt() * 4.0 / WINDOW as f64;
    if amplitude.is_nan() || amplitude <= 1e-9 {
        return 0.0;
    }
    let db = 20.0 * amplitude.log10();
    ((db + FLOOR_DB) / FLOOR_DB).clamp(0.0, 1.0) as f32
}

/// The first and last transform bin of each band at sample rate `rate`: the bins between the
/// pitches half a step below and above its middle, or the bin nearest its middle when none
/// is (the low bands are narrower than a bin). Never past the highest bin.
fn band_bins(rate: u32) -> [(usize, usize); BANDS] {
    let width = f64::from(rate.max(1)) / WINDOW as f64;
    let half_step = ((HIGHEST_HZ / LOWEST_HZ).ln() / (BANDS - 1) as f64 / 2.0).exp();
    let top = WINDOW / 2 - 1;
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

/// An in-place radix-2 Fourier transform of `re` and `im` (both [`WINDOW`] long), with
/// `twiddles` from [`BandMeter::new`].
fn fft(re: &mut [f64], im: &mut [f64], twiddles: &[(f64, f64)]) {
    let n = re.len();
    // Bit-reversed order.
    let mut j = 0;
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
    let mut len = 2;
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
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn tone(hz: f64, amplitude: f64) -> impl Iterator<Item = f32> {
        (0..2 * WINDOW).map(move |k| {
            (amplitude * (std::f64::consts::TAU * hz * k as f64 / f64::from(RATE)).sin()) as f32
        })
    }

    fn loudest(bands: &Bands) -> usize {
        (0..BANDS)
            .max_by(|a, b| bands[*a].total_cmp(&bands[*b]))
            .unwrap_or(0)
    }

    #[test]
    fn the_bands_run_from_forty_hertz_to_twelve_kilohertz() {
        assert!((band_centre(0) - 40.0).abs() < 1e-9);
        assert!((band_centre(BANDS - 1) - 12_000.0).abs() < 1e-6);
        let bins = band_bins(RATE);
        for pair in bins.windows(2) {
            assert!(pair[0].0 <= pair[0].1, "{bins:?}");
            assert!(pair[0].1 <= pair[1].0, "{bins:?}");
        }
    }

    #[test]
    fn a_low_tone_lights_the_low_bands() {
        let mut m = BandMeter::new(RATE);
        m.push(tone(80.0, 0.5));
        let b = m.bands();
        assert!(loudest(&b) <= 3, "{b:?}");
        assert!(b[..4].iter().copied().fold(0.0, f32::max) > 0.5, "{b:?}");
        assert!(b[6..].iter().all(|v| *v < 0.05), "{b:?}");
    }

    #[test]
    fn a_high_tone_lights_the_high_bands() {
        let mut m = BandMeter::new(RATE);
        m.push(tone(5_000.0, 0.5));
        let b = m.bands();
        assert!(loudest(&b) >= 12, "{b:?}");
        assert!(b[12..].iter().copied().fold(0.0, f32::max) > 0.5, "{b:?}");
        assert!(b[..9].iter().all(|v| *v < 0.05), "{b:?}");
    }

    #[test]
    fn silence_lights_none_and_nonsense_is_silence() {
        let mut m = BandMeter::new(RATE);
        assert_eq!(m.bands(), [0.0; BANDS]);
        m.push(std::iter::repeat_n(f32::NAN, WINDOW));
        assert_eq!(m.bands(), [0.0; BANDS]);
        m.push(tone(1_000.0, 0.5));
        assert!(m.bands().iter().any(|v| *v > 0.5));
        m.clear();
        assert_eq!(m.bands(), [0.0; BANDS]);
    }
}
