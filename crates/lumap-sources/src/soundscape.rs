//! Built-in soundscapes: room sounds made in code, so an Atmosphere can bring its sound without
//! a file to ship, download or license.
//!
//! A piece's sound names one as `soundscape:<name>` where a file's path would be. The first
//! time it is wanted its loop is computed (noise, slow swells and small events from a fixed
//! seed, so it is the same on every machine and every run) and written as a WAV into the
//! ambient sounds' cache folder; from there it is placed in the room like any other sound.
//! Each loop folds its last second over its first, so it repeats without a click.

#[path = "soundscape_live.rs"]
pub mod live;

use std::path::{Path, PathBuf};

/// Samples a second. Room tone has nothing above what this carries.
pub const RATE: u32 = 24_000;
/// How long a loop is, in seconds.
pub const SECONDS: u32 = 12;
/// What a piece's sound path starts with when it names a built-in soundscape.
pub const SCHEME: &str = "soundscape:";
/// Changes when a recipe does, so a cached loop of an older version is made again.
const VERSION: u32 = 1;
/// Frames folded over the seam.
const FOLD: usize = RATE as usize;
/// Frames in a loop.
const FRAMES: usize = (RATE * SECONDS) as usize;
/// How loud a loop is on the whole, as a fraction of full scale (about -18 dB).
const LOUDNESS: f32 = 0.125;
/// The highest a sample goes, as a fraction of full scale.
const CEILING: f32 = 0.9;

/// A room sound made in code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Soundscape {
    /// A low fire: a warm rumble and the odd crackle.
    Hearth,
    /// Rain on the window, with a drip now and then.
    Rain,
    /// A still night: far wind and crickets.
    Night,
    /// A soft steady hum to work to.
    Focus,
    /// Morning air: a breeze that gusts and settles, and birds now and then.
    MorningWind,
    /// A tanpura: four strings plucked in turn, each ringing into the next, for a drone to
    /// breathe to.
    Tanpura,
}

impl Soundscape {
    /// Every soundscape, in menu order.
    pub const ALL: [Self; 6] = [
        Self::Hearth,
        Self::Rain,
        Self::Night,
        Self::Focus,
        Self::MorningWind,
        Self::Tanpura,
    ];

    /// Its name in a show file (`soundscape:<name>`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hearth => "hearth",
            Self::Rain => "rain",
            Self::Night => "night",
            Self::Focus => "focus",
            Self::MorningWind => "morning",
            Self::Tanpura => "tanpura",
        }
    }

    /// Its name in a menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hearth => "Hearth",
            Self::Rain => "Rain on the window",
            Self::Night => "Night garden",
            Self::Focus => "Focus hum",
            Self::MorningWind => "Morning wind",
            Self::Tanpura => "Tanpura drone",
        }
    }

    /// The soundscape called `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name.trim()))
    }

    /// What a piece's sound path is when it plays this soundscape.
    #[must_use]
    pub fn path(self) -> PathBuf {
        PathBuf::from(format!("{SCHEME}{}", self.name()))
    }

    /// The soundscape a piece's sound path names, if it names one.
    #[must_use]
    pub fn of(path: &Path) -> Option<Self> {
        Self::parse(path.to_str()?.strip_prefix(SCHEME)?)
    }

    /// The name of its loop's file in the cache folder.
    #[must_use]
    pub fn file_name(self) -> String {
        format!("soundscape-{}-v{VERSION}.wav", self.name())
    }

    /// Its loop: [`SECONDS`] of stereo frames at [`RATE`], each sample within -1 to 1, the
    /// same every time.
    #[must_use]
    pub fn frames(self) -> Vec<[f32; 2]> {
        let raw = match self {
            Self::Hearth => hearth(),
            Self::Rain => rain(),
            Self::Night => night(),
            Self::Focus => focus(),
            Self::MorningWind => morning(),
            Self::Tanpura => tanpura(),
        };
        level(folded(&raw))
    }

    /// Its loop as a WAV file: 16-bit stereo.
    #[must_use]
    pub fn wav(self) -> Vec<u8> {
        let frames = self.frames();
        let data = (frames.len() * 4) as u32;
        let mut wav = Vec::with_capacity(44 + data as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
        wav.extend_from_slice(&RATE.to_le_bytes());
        wav.extend_from_slice(&(RATE * 4).to_le_bytes()); // bytes a second
        wav.extend_from_slice(&4u16.to_le_bytes()); // bytes a frame
        wav.extend_from_slice(&16u16.to_le_bytes()); // bits a sample
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data.to_le_bytes());
        for frame in frames {
            for sample in frame {
                let v = (sample * f32::from(i16::MAX)).round() as i16;
                wav.extend_from_slice(&v.to_le_bytes());
            }
        }
        wav
    }

    /// Writes its loop to `path` unless a whole one is already there. It is written beside
    /// and moved into place, so nothing ever reads half a file.
    pub fn write_to(self, path: &Path) -> Result<(), String> {
        let whole = 44 + FRAMES as u64 * 4;
        if std::fs::metadata(path).is_ok_and(|m| m.len() == whole) {
            return Ok(());
        }
        let why = |e: std::io::Error| format!("the {} soundscape: {e}", self.label());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(why)?;
        }
        let beside = path.with_extension(format!("{}.part", std::process::id()));
        std::fs::write(&beside, self.wav()).map_err(why)?;
        std::fs::rename(&beside, path).map_err(|e| {
            let _ = std::fs::remove_file(&beside);
            why(e)
        })
    }
}

/// Numbers from -1 to 1 that look random and are the same every run.
struct Noise(u64);

impl Noise {
    fn sample(&mut self) -> f32 {
        // xorshift64*: plenty for noise, and no dependency.
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32;
        bits / 8_388_608.0 - 1.0
    }

    /// From 0 to 1.
    fn unit(&mut self) -> f32 {
        f32::midpoint(self.sample(), 1.0)
    }
}

/// A smoothing filter: follows its input slowly (`rate` near 0) or quickly (near 1).
struct Smooth {
    rate: f32,
    at: f32,
}

impl Smooth {
    fn new(rate: f32) -> Self {
        Self { rate, at: 0.0 }
    }

    fn low(&mut self, x: f32) -> f32 {
        self.at += self.rate * (x - self.at);
        self.at
    }

    /// What the smoothing leaves out: the quick part.
    fn high(&mut self, x: f32) -> f32 {
        x - self.low(x)
    }
}

/// Seconds at frame `i`.
fn seconds(i: usize) -> f32 {
    i as f32 / RATE as f32
}

/// A sine of `hz` at `t` seconds, from -1 to 1.
fn sine(hz: f32, t: f32) -> f32 {
    (std::f32::consts::TAU * hz * t).sin()
}

/// One side of the fire: a rumble that breathes, with crackles.
fn hearth() -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; FRAMES + FOLD];
    for side in 0..2 {
        let mut noise = Noise(0x4845_4152_5448 + side as u64);
        let mut rumble = Smooth::new(0.012);
        let mut hiss = Smooth::new(0.25);
        let (mut crackle, mut snap) = (0.0_f32, Smooth::new(0.5));
        for (i, frame) in out.iter_mut().enumerate() {
            let t = seconds(i);
            let breath = 0.8 + 0.2 * sine(0.13 + 0.02 * side as f32, t);
            let bed = rumble.low(noise.sample()) * 6.0 * breath;
            let air = hiss.high(noise.sample()) * 0.04;
            // About three crackles a second on each side, each a few milliseconds long.
            if noise.unit() < 3.0 / RATE as f32 {
                crackle = 0.25 + 0.35 * noise.unit();
            }
            crackle *= 0.995;
            frame[side] = bed + air + snap.high(noise.sample()) * crackle;
        }
    }
    out
}

/// Rain: a steady hiss, a little different in each ear, and drips.
fn rain() -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; FRAMES + FOLD];
    for side in 0..2 {
        let mut noise = Noise(0x5241_494E + 77 * side as u64);
        let (mut body, mut edge) = (Smooth::new(0.35), Smooth::new(0.04));
        let (mut drip, mut pitch, mut age) = (0.0_f32, 900.0_f32, 0.0_f32);
        for (i, frame) in out.iter_mut().enumerate() {
            let t = seconds(i);
            let gust = 0.85 + 0.15 * sine(0.09 + 0.03 * side as f32, t + 1.7 * side as f32);
            let hiss = edge.high(body.low(noise.sample())) * gust;
            // A drip every second or so: a short falling note.
            if noise.unit() < 0.8 / RATE as f32 {
                drip = 0.3 + 0.3 * noise.unit();
                pitch = 700.0 + 900.0 * noise.unit();
                age = 0.0;
            }
            age += 1.0 / RATE as f32;
            drip *= 0.9993;
            frame[side] = hiss + drip * sine(pitch * (1.0 - 0.6 * age.min(0.5)), age) * 0.5;
        }
    }
    out
}

/// Night: far wind that comes and goes, and crickets in bursts.
fn night() -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; FRAMES + FOLD];
    for side in 0..2 {
        let mut noise = Noise(0x004E_4947_4854 + 131 * side as u64);
        let mut wind = Smooth::new(0.02);
        let hz = 4100.0 + 260.0 * side as f32;
        for (i, frame) in out.iter_mut().enumerate() {
            let t = seconds(i);
            let swell = 0.55 + 0.45 * sine(0.07, t + 3.0 * side as f32);
            let air = wind.low(noise.sample()) * 4.0 * swell;
            // A cricket sings for a bit over half of each 1.5 s, in pulses, each ear its own.
            let phase = (t / 1.5 + 0.5 * side as f32).fract();
            let singing = if phase < 0.55 { 1.0 } else { 0.0 };
            let pulse = (0.5 + 0.5 * sine(31.0, t)).powi(4);
            frame[side] = air + sine(hz, t) * pulse * singing * 0.09;
        }
    }
    out
}

/// Focus: three low notes that drift against each other, over a breath of noise.
fn focus() -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; FRAMES + FOLD];
    for side in 0..2 {
        let mut noise = Noise(0x0046_4F43_5553 + 19 * side as u64);
        let mut air = Smooth::new(0.03);
        let drift = 0.35 * side as f32;
        for (i, frame) in out.iter_mut().enumerate() {
            let t = seconds(i);
            let notes = sine(110.0 + drift, t) * 0.5
                + sine(165.0 - drift, t) * 0.3 * (0.7 + 0.3 * sine(0.11, t))
                + sine(220.3 + drift, t) * 0.2 * (0.6 + 0.4 * sine(0.05, t + 2.0));
            frame[side] = notes * 0.2 + air.low(noise.sample()) * 0.6;
        }
    }
    out
}

/// Morning: a breeze in two layers (a low body and a brighter rustle) that gusts and settles,
/// and a bird every few seconds: a quick run of falling chirps, nearer one ear than the other.
fn morning() -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; FRAMES + FOLD];
    for side in 0..2 {
        let mut noise = Noise(0x4D4F_524E + 53 * side as u64);
        let (mut body, mut leaves, mut rustle) =
            (Smooth::new(0.008), Smooth::new(0.08), Smooth::new(0.6));
        // The bird: chirps left in its run, how far into this chirp, its pitch and loudness.
        let (mut chirps, mut age, mut pitch, mut loud) = (0_u32, 0.0_f32, 3000.0_f32, 0.0_f32);
        for (i, frame) in out.iter_mut().enumerate() {
            let t = seconds(i);
            // Gusts: two slow swells against each other, never quite still.
            let gust = 0.45
                + 0.35 * (0.5 + 0.5 * sine(0.061 + 0.013 * side as f32, t))
                + 0.2 * (0.5 + 0.5 * sine(0.17, t + 2.3 * side as f32));
            let air = body.low(noise.sample()) * 9.0 * gust;
            let hiss = rustle.high(leaves.low(noise.sample())) * 1.6 * gust * gust;
            // A run of three to six chirps about every four seconds.
            if chirps == 0 && noise.unit() < 0.25 / RATE as f32 {
                chirps = 3 + (noise.unit() * 4.0) as u32;
                age = 0.0;
                pitch = 2600.0 + 1400.0 * noise.unit();
                loud = if side == 0 { 0.5 } else { 0.25 } * (0.6 + 0.4 * noise.unit());
            }
            let mut bird = 0.0;
            if chirps > 0 {
                age += 1.0 / RATE as f32;
                // Each chirp is 60 ms falling about a fifth, then 70 ms of rest.
                let fall = 1.0 - 0.33 * (age / 0.06).min(1.0);
                let shape = if age < 0.06 {
                    (std::f32::consts::PI * age / 0.06).sin()
                } else {
                    0.0
                };
                bird = sine(pitch * fall, age) * shape * loud;
                if age >= 0.13 {
                    chirps -= 1;
                    age = 0.0;
                    pitch *= 0.97;
                }
            }
            frame[side] = air + hiss + bird;
        }
    }
    out
}

/// The tanpura's strings in the order they are plucked (Pa, Sa, Sa, low Sa), in hertz.
const STRINGS: [f32; 4] = [98.0, 130.81, 130.81, 65.41];
/// Seconds between plucks.
const PLUCK_EVERY: f32 = 1.5;

/// Tanpura: each string plucked in turn and left to ring under the next ones, its upper
/// partials blooming and fading as they do on a real one (the buzz of its bridge). The four
/// plucks take 6 s, so the loop holds two whole rounds.
fn tanpura() -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; FRAMES + FOLD];
    let cycle = PLUCK_EVERY * STRINGS.len() as f32;
    for side in 0..2 {
        // The two ears hear the strings a hair apart, as from two sides of the body.
        let detune = 1.0 + 0.0012 * side as f32;
        let mut noise = Noise(0x5441_4E50 + 7 * side as u64);
        let mut air = Smooth::new(0.02);
        for (i, frame) in out.iter_mut().enumerate() {
            let t = seconds(i);
            let mut v = 0.0;
            for (s, hz) in STRINGS.iter().enumerate() {
                let since = (t - s as f32 * PLUCK_EVERY).rem_euclid(cycle);
                // This string's last pluck, and the one before it still ringing: that one
                // tapers to nothing by the time it would be dropped, so no step is heard.
                for age in [since, since + cycle] {
                    let taper = 1.0 - (age / (2.0 * cycle)).powi(2);
                    let ring = (-age / 2.8).exp() * (1.0 - (-age * 60.0).exp()) * taper;
                    let mut tone = 0.0;
                    for k in 1..=8_u32 {
                        let kf = k as f32;
                        let bloom = if k > 2 {
                            (age * (0.6 + 0.15 * kf)).min(1.0) * (-age * 0.12 * kf).exp()
                        } else {
                            1.0
                        };
                        tone += sine(hz * detune * kf, age) * bloom / kf;
                    }
                    v += tone * ring;
                }
            }
            frame[side] = v * 0.25 + air.low(noise.sample()) * 0.3;
        }
    }
    out
}

/// A loop of `FRAMES` out of a little more: the last `FOLD` frames fade out over the
/// first ones fading in, so the end runs into the start as the sound itself went on.
fn folded(raw: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = raw.len().saturating_sub(FOLD);
    let mut out = raw[..n].to_vec();
    for i in 0..FOLD.min(n) {
        let rise = i as f32 / FOLD as f32;
        // Equal power, so the noise is as loud through the seam as anywhere else.
        let (a, b) = (rise.sqrt(), (1.0 - rise).sqrt());
        for side in 0..2 {
            out[i][side] = raw[i][side] * a + raw[n + i][side] * b;
        }
    }
    out
}

/// Brings a loop to `LOUDNESS` and rounds off what would go over `CEILING`.
fn level(mut frames: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let energy: f64 = frames
        .iter()
        .flatten()
        .map(|s| f64::from(*s) * f64::from(*s))
        .sum();
    let rms = (energy / (frames.len().max(1) * 2) as f64).sqrt() as f32;
    let gain = if rms > 1e-9 { LOUDNESS / rms } else { 0.0 };
    for sample in frames.iter_mut().flatten() {
        *sample = (*sample * gain / CEILING).tanh() * CEILING;
    }
    frames
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_soundscape_is_named_in_a_sound_path_and_found_again() {
        for scape in Soundscape::ALL {
            assert_eq!(Soundscape::of(&scape.path()), Some(scape));
            assert_eq!(Soundscape::parse(scape.name()), Some(scape));
            assert!(scape.file_name().contains(scape.name()));
            assert!(scape.label().is_ascii() && !scape.label().is_empty());
        }
        assert_eq!(Soundscape::parse(" Rain "), Some(Soundscape::Rain));
        assert_eq!(Soundscape::of(Path::new("soundscape:surf")), None);
        assert_eq!(Soundscape::of(Path::new("sounds/rain.wav")), None);
        assert_eq!(
            Soundscape::path(Soundscape::Night),
            PathBuf::from("soundscape:night")
        );
    }

    #[test]
    fn every_loop_is_whole_heard_never_clips_and_is_the_same_each_time() {
        for scape in Soundscape::ALL {
            let frames = scape.frames();
            assert_eq!(frames.len(), FRAMES, "{scape:?}");
            let peak = frames.iter().flatten().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak <= CEILING, "{scape:?} peaks at {peak}");
            let energy: f64 = frames.iter().flatten().map(|s| f64::from(*s).powi(2)).sum();
            let rms = (energy / (FRAMES * 2) as f64).sqrt();
            assert!(rms > 0.04, "{scape:?} is too quiet to hear: {rms}");
            assert!(rms < 0.2, "{scape:?} is too loud for a room: {rms}");
            // Both ears sound, and not the same thing: it has width.
            assert!(
                frames.iter().any(|f| (f[0] - f[1]).abs() > 0.01),
                "{scape:?}"
            );
            assert!(frames.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
            assert_eq!(scape.frames(), frames, "{scape:?} is the same every time");
        }
        assert_ne!(Soundscape::Rain.frames(), Soundscape::Hearth.frames());
    }

    #[test]
    fn every_loop_runs_into_itself_without_a_click() {
        let step = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        for scape in Soundscape::ALL {
            let frames = scape.frames();
            // The step from the last frame back to the first is one the sound takes anyway:
            // no larger than the largest step inside the loop, so the seam is never heard.
            let seam = step(frames[FRAMES - 1], frames[0]);
            let inside = frames
                .windows(2)
                .map(|w| step(w[0], w[1]))
                .fold(0.0_f32, f32::max);
            assert!(seam <= inside, "{scape:?}: seam {seam} over {inside}");
        }
    }

    #[test]
    fn the_tanpura_never_falls_quiet_and_the_morning_is_wide() {
        // A drone sounds all the time: no quarter second of the loop goes quiet.
        let tanpura = Soundscape::Tanpura.frames();
        for chunk in tanpura.chunks(RATE as usize / 4) {
            let energy: f64 = chunk.iter().map(|f| f64::from(f[0]).powi(2)).sum();
            let rms = (energy / chunk.len() as f64).sqrt();
            assert!(rms > 0.01, "the drone dropped out: {rms}");
        }
        // The wind and the birds are their own in each ear.
        let morning = Soundscape::MorningWind.frames();
        assert_ne!(morning, tanpura);
        assert!(morning.iter().any(|f| (f[0] - f[1]).abs() > 0.05));
        // The pluck order is a round of the strings that fits the loop a whole number of times.
        let round = PLUCK_EVERY * STRINGS.len() as f32;
        assert!((SECONDS as f32 / round).fract().abs() < 1e-6);
    }

    #[test]
    fn the_end_of_a_loop_runs_into_its_start() {
        // A ramp shows where every frame came from: the loop starts where the sound would
        // have gone on after its last frame, and is untouched after the fold.
        let raw: Vec<[f32; 2]> = (0..FRAMES + FOLD)
            .map(|i| [i as f32, -(i as f32)])
            .collect();
        let out = folded(&raw);
        assert_eq!(out.len(), FRAMES);
        assert_eq!(out[0], raw[FRAMES]);
        assert_eq!(out[FRAMES - 1], raw[FRAMES - 1]);
        assert_eq!(out[FOLD], raw[FOLD]);
        // Half way through the fold both are in it, the start gaining.
        let mid = out[FOLD / 2][0];
        assert!(mid > raw[FOLD / 2][0] && mid < raw[FRAMES + FOLD / 2][0] * 1.5);
        // Too little to fold is left as nothing rather than read past its end.
        assert!(folded(&raw[..FOLD / 2]).is_empty());
    }

    #[test]
    fn silence_stays_silence_and_loud_is_rounded_off() {
        assert!(level(vec![[0.0; 2]; 8]).iter().flatten().all(|s| *s == 0.0));
        // One loud frame among quiet ones is brought under the ceiling, not clipped at it.
        let mut spiky = vec![[0.01_f32; 2]; 1000];
        spiky[500] = [5.0, -5.0];
        let out = level(spiky);
        assert!(out[500][0] < CEILING && out[500][0] > 0.5);
        assert!(out[500][1] > -CEILING && out[500][1] < -0.5);
    }

    #[test]
    fn the_wav_is_sixteen_bit_stereo_and_is_written_once() {
        let wav = Soundscape::Focus.wav();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2, "stereo");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), RATE);
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16, "bits");
        assert_eq!(&wav[36..40], b"data");
        let data = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
        assert_eq!(data, FRAMES * 4);
        assert_eq!(wav.len(), 44 + data);
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize + 8,
            wav.len()
        );
        assert!(wav[44..].chunks_exact(2).any(|c| c != [0, 0]));

        let dir = std::env::temp_dir().join(format!("lumap-soundscape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("made").join(Soundscape::Focus.file_name());
        Soundscape::Focus.write_to(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), wav);
        // A whole file is left alone; a cut-off one is made again.
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        Soundscape::Focus.write_to(&path).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            written
        );
        std::fs::write(&path, b"RIFF").unwrap();
        Soundscape::Focus.write_to(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap().len(), wav.len());
        // Somewhere that cannot be written says which soundscape could not be made.
        let blocked = path.join("under-a-file").join("x.wav");
        let why = Soundscape::Rain.write_to(&blocked).unwrap_err();
        assert!(why.contains("Rain on the window"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
