//! Live, non-repeating, multi-speaker soundscape generation.
//!
//! Each speaker runs its own decorrelated random stream for the bed (rain hiss, wind, rumble,
//! air hum), slow travelling swells move across speakers in 4 to 9 seconds, and discrete events
//! (drips, crackles, crickets, answering birds, distant thunder) sit at fixed or moving speaker
//! positions with drawn intervals so nothing loops. Loudness tracks the 12-second loop target
//! ([`super::LOUDNESS`]) within 1 dB, with a 3 % single-core CPU budget helper for falling back
//! to the baked WAV loops on busy machines.

use super::{sine, Noise, Smooth, Soundscape, CEILING, LOUDNESS, RATE, STRINGS};
use std::f32::consts::{PI, TAU};

/// Maximum speaker count for the live bed CPU cap calculation.
pub const MAX_SPEAKERS: usize = 6;
/// Share of one CPU core budgeted for a six-speaker live bed.
pub const CPU_CAP_FRACTION: f64 = 0.03;
/// Speed-of-sound delay for thunder: seconds per kilometre of distance.
pub const THUNDER_SECS_PER_KM: f32 = 3.0;
/// Shortest gap between two thunder events (seconds). Far below the 3 Hz flash limit.
pub const MIN_THUNDER_GAP_SECS: f32 = 18.0;
/// Shortest travelling swell duration across speakers (seconds).
pub const SWELL_MIN_SECS: f32 = 4.0;
/// Longest travelling swell duration across speakers (seconds).
pub const SWELL_MAX_SECS: f32 = 9.0;
/// Maximum soft wall-flash brightness accompanying thunder (never harsh white).
pub const THUNDER_FLASH_MAX: f32 = 0.45;
/// Decimated RMS target window in seconds (gentle stabilization without pumping).
const AGC_TAU_SECS: f32 = 3.0;

/// Where a soundscape is heard from in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HeardMode {
    /// Tied to the piece on the wall.
    #[default]
    FromPicture,
    /// Decorrelated bed wrapping around all speakers.
    AllRound,
    /// Placed manually at a chosen room position.
    FromHere,
}

impl HeardMode {
    /// Default spatial mode for `scape`: all round for Rain, Wind, and Night.
    #[must_use]
    pub const fn default_for(scape: Soundscape) -> Self {
        match scape {
            Soundscape::Rain | Soundscape::MorningWind | Soundscape::Night => Self::AllRound,
            Soundscape::Hearth | Soundscape::Focus | Soundscape::Tanpura => Self::FromPicture,
        }
    }
}

/// Which playback engine is currently active for a built-in soundscape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundscapeEngine {
    /// Real-time decorrelated per-speaker synthesis.
    Live,
    /// Fallback to the baked 12-second WAV loop.
    LoopFallback,
}

/// A queued thunder event delayed by distance (`3 s/km`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThunderEvent {
    /// Sample index when the soft wall flash peaks.
    pub flash_sample: u64,
    /// Sample index when the rumble begins arriving.
    pub start_sample: u64,
    /// Distance from listener to lightning in kilometres.
    pub distance_km: f32,
    /// Speaker index where the picture flashed.
    pub origin_speaker: usize,
    /// Soft eased wall-flash peak (`0.0..=THUNDER_FLASH_MAX`).
    pub flash_peak: f32,
}

/// `SplitMix64` hash so every speaker gets an independent, well-mixed seed.
fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Initial calibrated gain per soundscape so RMS begins close to [`LOUDNESS`].
const fn base_gain(scape: Soundscape) -> f32 {
    match scape {
        Soundscape::Hearth => 0.68,
        Soundscape::Rain => 0.65,
        Soundscape::Night => 0.63,
        Soundscape::Focus => 1.38,
        Soundscape::MorningWind => 0.44,
        Soundscape::Tanpura => 0.82,
    }
}

/// Per-speaker independent bed filter and noise state.
struct SpeakerState {
    noise: Noise,
    low: Smooth,
    mid: Smooth,
    high: Smooth,
    detune: f32,
    phase: f32,
}

impl SpeakerState {
    fn new(seed: u64, index: usize) -> Self {
        let mut s = mix64(
            seed ^ ((index as u64)
                .wrapping_add(1)
                .wrapping_mul(0xD6E8_FEB8_6659_FD93)),
        );
        if s == 0 {
            s = 0x5A5A_A5A5_1234_5678;
        }
        Self {
            noise: Noise(s),
            low: Smooth::new(0.012),
            mid: Smooth::new(0.08),
            high: Smooth::new(0.35),
            detune: 1.0 + 0.0012 * ((index % 4) as f32 - 1.5),
            phase: (index as f32 * 2.399_963) % TAU,
        }
    }

    fn configure_for(&mut self, scape: Soundscape) {
        match scape {
            Soundscape::Hearth => {
                self.low = Smooth::new(0.012);
                self.mid = Smooth::new(0.25);
                self.high = Smooth::new(0.5);
            }
            Soundscape::Rain => {
                self.low = Smooth::new(0.04);
                self.mid = Smooth::new(0.35);
                self.high = Smooth::new(0.18);
            }
            Soundscape::Night => {
                self.low = Smooth::new(0.02);
                self.mid = Smooth::new(0.08);
                self.high = Smooth::new(0.25);
            }
            Soundscape::Focus => {
                self.low = Smooth::new(0.03);
                self.mid = Smooth::new(0.08);
                self.high = Smooth::new(0.2);
            }
            Soundscape::MorningWind => {
                self.low = Smooth::new(0.008);
                self.mid = Smooth::new(0.08);
                self.high = Smooth::new(0.6);
            }
            Soundscape::Tanpura => {
                self.low = Smooth::new(0.02);
                self.mid = Smooth::new(0.08);
                self.high = Smooth::new(0.2);
            }
        }
    }
}

/// Slow travelling swell moving from one speaker to another in 4 to 9 seconds.
struct SwellState {
    from: usize,
    to: usize,
    elapsed: f32,
    duration: f32,
}

impl SwellState {
    fn next(rng: &mut Noise, speakers: usize) -> Self {
        let from = (rng.unit() * speakers as f32) as usize % speakers.max(1);
        let mut to = (rng.unit() * speakers as f32) as usize % speakers.max(1);
        if speakers > 1 && to == from {
            to = (from + 1 + (rng.unit() * (speakers - 1) as f32) as usize) % speakers;
        }
        let duration = SWELL_MIN_SECS + (SWELL_MAX_SECS - SWELL_MIN_SECS) * rng.unit();
        Self {
            from,
            to,
            elapsed: 0.0,
            duration,
        }
    }

    fn advance(&mut self, dt: f32, rng: &mut Noise, speakers: usize) {
        self.elapsed += dt;
        if self.elapsed >= self.duration {
            *self = Self::next(rng, speakers);
        }
    }

    /// Swell multiplier for speaker `idx` (smooth equal-power travelling bump).
    fn gain_for(&self, idx: usize) -> f32 {
        let u = (self.elapsed / self.duration.max(0.1)).clamp(0.0, 1.0);
        let arch = (PI * u).sin();
        if self.from == self.to {
            return 0.72 + 0.38 * arch;
        }
        if idx == self.from {
            0.72 + 0.38 * (1.0 - u) * arch
        } else if idx == self.to {
            0.72 + 0.38 * u * arch
        } else {
            0.72
        }
    }
}

struct DripState {
    spots: [usize; 2],
    active_speaker: usize,
    env: f32,
    pitch: f32,
    age: f32,
    wait: f32,
}

struct CrackleState {
    env: f32,
    wait: f32,
    snap: Smooth,
}

struct BirdState {
    speaker: usize,
    last_speaker: usize,
    chirps_left: u32,
    age: f32,
    pitch: f32,
    loud: f32,
    wait: f32,
}

struct CricketState {
    speakers: [usize; 2],
    pitches: [f32; 2],
    phases: [f32; 2],
    gain: f32,
}

struct ThunderState {
    pending: Option<ThunderEvent>,
    rumble_age: f32,
    rumble_len: f32,
    last_sample: Option<u64>,
    filter: Smooth,
    noise: Noise,
    flash_out: Option<f32>,
}

struct TanpuraState {
    /// Age in seconds since each string's last two plucks.
    ages: [[f32; 2]; 4],
    next_string: usize,
    wait: f32,
}

/// Real-time decorrelated multi-speaker soundscape synthesizer.
pub struct LiveSoundscape {
    scape: Soundscape,
    speakers: usize,
    sample_index: u64,
    rng: Noise,
    beds: Vec<SpeakerState>,
    swell: SwellState,
    anchor_speaker: usize,
    presence_nearby: bool,
    drips: DripState,
    crackle: CrackleState,
    bird: BirdState,
    crickets: CricketState,
    thunder: ThunderState,
    tanpura: TanpuraState,
    ms_est: f32,
    gain: f32,
    engine: SoundscapeEngine,
}

impl LiveSoundscape {
    /// Creates a live soundscape for `scape` across `speakers` (`1..=MAX_SPEAKERS`) using `seed`.
    #[must_use]
    pub fn new(scape: Soundscape, speakers: usize, seed: u64) -> Self {
        let speakers = speakers.clamp(1, MAX_SPEAKERS);
        let rng_seed = mix64(seed ^ u64::from(scape as u8).wrapping_mul(0x9E37_79B9));
        let mut rng = Noise(if rng_seed == 0 { 1 } else { rng_seed });
        let mut beds = Vec::with_capacity(speakers);
        for i in 0..speakers {
            let mut st = SpeakerState::new(rng_seed, i);
            st.configure_for(scape);
            beds.push(st);
        }
        let swell = SwellState::next(&mut rng, speakers);
        let spot_b = usize::from(speakers > 1);
        let initial_gain = base_gain(scape);
        let drip_wait = 0.6 + 1.4 * rng.unit();
        let crackle_wait = 0.2 + 0.6 * rng.unit();
        let bird_wait = 1.5 + 3.0 * rng.unit();
        Self {
            scape,
            speakers,
            sample_index: 0,
            rng,
            beds,
            swell,
            anchor_speaker: 0,
            presence_nearby: false,
            drips: DripState {
                spots: [0, spot_b],
                active_speaker: 0,
                env: 0.0,
                pitch: 900.0,
                age: 0.0,
                wait: drip_wait,
            },
            crackle: CrackleState {
                env: 0.0,
                wait: crackle_wait,
                snap: Smooth::new(0.5),
            },
            bird: BirdState {
                speaker: 0,
                last_speaker: 0,
                chirps_left: 0,
                age: 0.0,
                pitch: 3000.0,
                loud: 0.4,
                wait: bird_wait,
            },
            crickets: CricketState {
                speakers: [0, spot_b],
                pitches: [4100.0, 4360.0],
                phases: [0.0, 0.45],
                gain: 1.0,
            },
            thunder: ThunderState {
                pending: None,
                rumble_age: -1.0,
                rumble_len: 4.5,
                last_sample: None,
                filter: Smooth::new(0.014),
                noise: Noise(mix64(rng_seed ^ 0x0074_6875_6E64_6572)),
                flash_out: None,
            },
            tanpura: TanpuraState {
                ages: [[10.0; 2]; 4],
                next_string: 0,
                wait: 0.05,
            },
            ms_est: (LOUDNESS / initial_gain).powi(2),
            gain: initial_gain,
            engine: SoundscapeEngine::Live,
        }
    }

    /// Number of interleaved speaker channels emitted per frame.
    #[must_use]
    pub const fn speakers(&self) -> usize {
        self.speakers
    }

    /// Which soundscape this instance renders.
    #[must_use]
    pub const fn soundscape(&self) -> Soundscape {
        self.scape
    }

    /// Currently active engine (`Live` unless marked `LoopFallback`).
    #[must_use]
    pub const fn engine(&self) -> SoundscapeEngine {
        self.engine
    }

    /// Switches engine mode (for example to [`SoundscapeEngine::LoopFallback`] when over budget).
    pub fn set_engine(&mut self, engine: SoundscapeEngine) {
        self.engine = engine;
    }

    /// Sets the speaker index anchored to the visual piece (hearth crackles, rain near drops).
    pub fn set_anchor_speaker(&mut self, speaker: usize) {
        let s = speaker % self.speakers;
        self.anchor_speaker = s;
        self.drips.spots[0] = s;
    }

    /// Tells the night crickets whether somebody is walking past (smoothly silences them).
    pub fn set_presence(&mut self, person_nearby: bool) {
        self.presence_nearby = person_nearby;
    }

    /// Queues a thunder event at `distance_km` from `origin_speaker`. Respects
    /// [`MIN_THUNDER_GAP_SECS`] and delays arrival by [`THUNDER_SECS_PER_KM`] (`3 s/km`).
    pub fn trigger_thunder(
        &mut self,
        distance_km: f32,
        origin_speaker: usize,
    ) -> Option<ThunderEvent> {
        let dist = distance_km.clamp(0.2, 8.0);
        let min_gap = (MIN_THUNDER_GAP_SECS * RATE as f32) as u64;
        if let Some(last) = self.thunder.last_sample {
            if self.sample_index.saturating_sub(last) < min_gap {
                return None;
            }
        }
        let delay_samples = (dist * THUNDER_SECS_PER_KM * RATE as f32).round() as u64;
        let flash_peak = (THUNDER_FLASH_MAX / (1.0 + 0.25 * dist)).clamp(0.08, THUNDER_FLASH_MAX);
        let event = ThunderEvent {
            flash_sample: self.sample_index,
            start_sample: self.sample_index.saturating_add(delay_samples),
            distance_km: dist,
            origin_speaker: origin_speaker % self.speakers,
            flash_peak,
        };
        self.thunder.pending = Some(event);
        self.thunder.last_sample = Some(self.sample_index);
        self.thunder.flash_out = Some(flash_peak);
        self.thunder.rumble_age = -1.0;
        self.thunder.rumble_len = 3.5 + 0.6 * dist;
        Some(event)
    }

    /// Takes the pending soft wall-flash peak (`0.0..=THUNDER_FLASH_MAX`) once when triggered.
    pub fn take_thunder_flash(&mut self) -> Option<f32> {
        self.thunder.flash_out.take()
    }

    /// Returns true if rendering `frames` in `elapsed_secs` exceeds the 3 % single-core budget.
    #[must_use]
    pub fn cpu_over_budget(elapsed_secs: f64, frames: usize) -> bool {
        if frames == 0 || !elapsed_secs.is_finite() {
            return false;
        }
        let audio_secs = frames as f64 / f64::from(RATE);
        elapsed_secs > audio_secs * CPU_CAP_FRACTION
    }

    /// Renders `frames` interleaved multi-speaker frames (`frames * speakers` samples).
    #[must_use]
    pub fn render_frames(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames.saturating_mul(self.speakers)];
        self.read_into(&mut out);
        out
    }

    /// Fills `out` with complete interleaved frames (any trailing partial frame stays zeroed).
    pub fn read_into(&mut self, out: &mut [f32]) {
        for frame in out.chunks_exact_mut(self.speakers) {
            self.next_frame(frame);
        }
    }

    /// Synthesizes one interleaved frame into `out` (`out.len() == self.speakers()`).
    pub fn next_frame(&mut self, out: &mut [f32]) {
        let dt = 1.0 / RATE as f32;
        let t = self.sample_index as f32 * dt;
        self.swell.advance(dt, &mut self.rng, self.speakers);
        let drip_sample = self.step_drips(dt);
        let crackle_sample = self.step_crackle(dt);
        let bird_sample = self.step_bird(dt);
        let thunder_pair = self.step_thunder(dt);
        if self.scape == Soundscape::Tanpura {
            self.step_tanpura(dt);
        }
        let target_cricket = if self.presence_nearby { 0.0 } else { 1.0 };
        self.crickets.gain += 0.002 * (target_cricket - self.crickets.gain);
        let cricket_pair = self.step_crickets(t);

        let mut frame_sq = 0.0_f32;
        let count = out.len().min(self.speakers);
        for (idx, dst) in out.iter_mut().take(count).enumerate() {
            let mut v = self.render_speaker(idx, t);
            if self.scape == Soundscape::Rain {
                if idx == self.drips.active_speaker {
                    v += drip_sample;
                }
                v += thunder_gain(thunder_pair, idx, self.speakers);
            } else if self.scape == Soundscape::Hearth && idx == self.anchor_speaker {
                v += crackle_sample;
            } else if self.scape == Soundscape::MorningWind && idx == self.bird.speaker {
                v += bird_sample;
            } else if self.scape == Soundscape::Night {
                v += cricket_sample(cricket_pair, &self.crickets.speakers, idx);
            }
            frame_sq += v * v;
            *dst = v;
        }
        // Slow loudness stabilizer keeps output RMS within 1 dB of `LOUDNESS` without pumping.
        let frame_ms = frame_sq / count.max(1) as f32;
        let alpha = dt / AGC_TAU_SECS;
        self.ms_est += alpha * (frame_ms - self.ms_est);
        let rms_est = self.ms_est.max(0.0).sqrt();
        let desired = if rms_est > 1e-4 {
            (LOUDNESS / rms_est).clamp(0.3, 4.0)
        } else {
            self.gain
        };
        self.gain += alpha * (desired - self.gain);
        for dst in out.iter_mut().take(count) {
            *dst = (*dst * self.gain / CEILING).tanh() * CEILING;
        }
        self.sample_index = self.sample_index.wrapping_add(1);
    }

    fn render_speaker(&mut self, idx: usize, t: f32) -> f32 {
        let swell = self.swell.gain_for(idx);
        let st = &mut self.beds[idx];
        match self.scape {
            Soundscape::Hearth => {
                let breath = 0.8 + 0.2 * sine(0.11 + 0.02 * idx as f32, t + st.phase);
                let bed = st.low.low(st.noise.sample()) * 6.0 * breath * swell;
                let air = st.mid.high(st.noise.sample()) * 0.04;
                bed + air
            }
            Soundscape::Rain => {
                let hiss = st.low.high(st.mid.low(st.noise.sample())) * swell;
                hiss * 0.9
            }
            Soundscape::Night => st.low.low(st.noise.sample()) * 4.0 * swell,
            Soundscape::Focus => {
                let notes = sine(110.0 * st.detune, t + st.phase) * 0.5
                    + sine(165.0 / st.detune, t + st.phase * 0.7)
                        * 0.3
                        * (0.7 + 0.3 * sine(0.11, t))
                    + sine(220.3 * st.detune, t + st.phase * 0.3)
                        * 0.2
                        * (0.6 + 0.4 * sine(0.05, t + 2.0));
                notes * 0.2 + st.low.low(st.noise.sample()) * 0.65 * swell
            }
            Soundscape::MorningWind => {
                let air = st.low.low(st.noise.sample()) * 9.0 * swell;
                let hiss = st.high.high(st.mid.low(st.noise.sample())) * 1.4 * swell * swell;
                air + hiss
            }
            Soundscape::Tanpura => {
                let mut v = 0.0;
                for (s, hz) in STRINGS.iter().enumerate() {
                    for age in self.tanpura.ages[s] {
                        if age > 8.5 {
                            continue;
                        }
                        let ring = (-age / 2.8).exp() * (1.0 - (-age * 60.0).exp());
                        let mut tone = 0.0;
                        for k in 1..=6_u32 {
                            let kf = k as f32;
                            let bloom = if k > 2 {
                                (age * (0.6 + 0.15 * kf)).min(1.0) * (-age * 0.12 * kf).exp()
                            } else {
                                1.0
                            };
                            tone += sine(hz * st.detune * kf, age + st.phase * 0.01) * bloom / kf;
                        }
                        v += tone * ring;
                    }
                }
                v * 0.22 + st.low.low(st.noise.sample()) * 0.3
            }
        }
    }

    fn step_drips(&mut self, dt: f32) -> f32 {
        if self.scape != Soundscape::Rain {
            return 0.0;
        }
        self.drips.wait -= dt;
        if self.drips.wait <= 0.0 {
            self.drips.active_speaker = if self.rng.unit() < 0.7 {
                self.drips.spots[0]
            } else {
                self.drips.spots[1]
            };
            self.drips.env = 0.28 + 0.32 * self.rng.unit();
            self.drips.pitch = 680.0 + 960.0 * self.rng.unit();
            self.drips.age = 0.0;
            self.drips.wait = 0.45 + 2.4 * self.rng.unit();
        }
        self.drips.age += dt;
        self.drips.env *= 0.9993;
        self.drips.env
            * sine(
                self.drips.pitch * (1.0 - 0.6 * self.drips.age.min(0.5)),
                self.drips.age,
            )
            * 0.5
    }

    fn step_crackle(&mut self, dt: f32) -> f32 {
        if self.scape != Soundscape::Hearth {
            return 0.0;
        }
        self.crackle.wait -= dt;
        if self.crackle.wait <= 0.0 {
            self.crackle.env = 0.25 + 0.45 * self.rng.unit();
            self.crackle.wait = 0.08 + 0.75 * self.rng.unit();
        }
        self.crackle.env *= 0.995;
        self.crackle.snap.high(self.rng.sample()) * self.crackle.env
    }

    fn step_bird(&mut self, dt: f32) -> f32 {
        if self.scape != Soundscape::MorningWind {
            return 0.0;
        }
        if self.bird.chirps_left == 0 {
            self.bird.wait -= dt;
            if self.bird.wait <= 0.0 {
                // Answer from a different speaker side when possible.
                let mut sp = (self.rng.unit() * self.speakers as f32) as usize % self.speakers;
                if self.speakers > 1 && sp == self.bird.last_speaker {
                    sp = (self.bird.last_speaker + 1) % self.speakers;
                }
                self.bird.speaker = sp;
                self.bird.last_speaker = sp;
                self.bird.chirps_left = 3 + (self.rng.unit() * 4.0) as u32;
                self.bird.age = 0.0;
                self.bird.pitch = 2500.0 + 1600.0 * self.rng.unit();
                self.bird.loud = 0.35 + 0.25 * self.rng.unit();
                self.bird.wait = 2.0 + 5.5 * self.rng.unit();
            }
            return 0.0;
        }
        self.bird.age += dt;
        let fall = 1.0 - 0.33 * (self.bird.age / 0.06).min(1.0);
        let shape = if self.bird.age < 0.06 {
            (PI * self.bird.age / 0.06).sin()
        } else {
            0.0
        };
        let out = sine(self.bird.pitch * fall, self.bird.age) * shape * self.bird.loud;
        if self.bird.age >= 0.13 {
            self.bird.chirps_left -= 1;
            self.bird.age = 0.0;
            self.bird.pitch *= 0.97;
        }
        out
    }

    fn step_crickets(&mut self, t: f32) -> [f32; 2] {
        if self.scape != Soundscape::Night || self.crickets.gain <= 1e-4 {
            return [0.0; 2];
        }
        let mut out = [0.0; 2];
        for (i, sample) in out.iter_mut().enumerate() {
            let phase = (t / (1.45 + 0.23 * i as f32) + self.crickets.phases[i]).fract();
            let singing = if phase < 0.55 { 1.0 } else { 0.0 };
            let pulse = (0.5 + 0.5 * sine(31.0, t)).powi(4);
            *sample =
                sine(self.crickets.pitches[i], t) * pulse * singing * 0.09 * self.crickets.gain;
        }
        out
    }

    fn step_thunder(&mut self, dt: f32) -> Option<(f32, usize, f32)> {
        if self.scape != Soundscape::Rain {
            return None;
        }
        let ev = self.thunder.pending?;
        if self.sample_index < ev.start_sample {
            return None;
        }
        if self.thunder.rumble_age < 0.0 {
            self.thunder.rumble_age = 0.0;
        }
        self.thunder.rumble_age += dt;
        if self.thunder.rumble_age >= self.thunder.rumble_len {
            self.thunder.pending = None;
            self.thunder.rumble_age = -1.0;
            return None;
        }
        let u = (self.thunder.rumble_age / self.thunder.rumble_len).clamp(0.0, 1.0);
        let env = (1.0 - (-self.thunder.rumble_age * 5.0).exp()) * (1.0 - u).powi(2);
        let raw = self.thunder.filter.low(self.thunder.noise.sample()) * 7.5;
        let atten = 1.0 / (1.0 + 0.35 * ev.distance_km);
        Some((raw * env * atten, ev.origin_speaker, u))
    }

    fn step_tanpura(&mut self, dt: f32) {
        for pair in &mut self.tanpura.ages {
            for age in pair {
                *age += dt;
            }
        }
        self.tanpura.wait -= dt;
        if self.tanpura.wait <= 0.0 {
            let s = self.tanpura.next_string;
            self.tanpura.ages[s][1] = self.tanpura.ages[s][0];
            self.tanpura.ages[s][0] = 0.0;
            self.tanpura.next_string = (s + 1) % STRINGS.len();
            // Gently varied interval around 1.5 s so the drone never mechanically repeats.
            self.tanpura.wait = 1.3 + 0.4 * self.rng.unit();
        }
    }
}

fn thunder_gain(state: Option<(f32, usize, f32)>, speaker: usize, speakers: usize) -> f32 {
    let Some((sample, origin, u)) = state else {
        return 0.0;
    };
    if speakers == 1 {
        return sample;
    }
    let rear = (origin + speakers / 2) % speakers;
    let w = if speaker == origin {
        1.0 - u
    } else if speaker == rear {
        u
    } else {
        0.35 * (PI * u).sin()
    };
    sample * w
}

fn cricket_sample(pair: [f32; 2], spots: &[usize; 2], speaker: usize) -> f32 {
    let mut sum = 0.0;
    if spots[0] == speaker {
        sum += pair[0];
    }
    if spots[1] == speaker {
        sum += pair[1];
    }
    sum
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn pearson(a: &[f32], b: &[f32]) -> f64 {
        let n = a.len().min(b.len());
        let ma = a[..n].iter().map(|&x| f64::from(x)).sum::<f64>() / n as f64;
        let mb = b[..n].iter().map(|&x| f64::from(x)).sum::<f64>() / n as f64;
        let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
        for (&x, &y) in a[..n].iter().zip(&b[..n]) {
            let (xa, yb) = (f64::from(x) - ma, f64::from(y) - mb);
            num += xa * yb;
            da += xa * xa;
            db += yb * yb;
        }
        let den = (da * db).sqrt();
        if den <= 1e-12 {
            0.0
        } else {
            num / den
        }
    }

    fn rms_db(samples: &[f32]) -> f64 {
        let e: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        let rms = (e / samples.len().max(1) as f64).sqrt().max(1e-9);
        20.0 * rms.log10()
    }

    #[test]
    fn speaker_beds_are_decorrelated_across_six_speakers() {
        for scape in [
            Soundscape::Rain,
            Soundscape::MorningWind,
            Soundscape::Hearth,
        ] {
            let mut live = LiveSoundscape::new(scape, 6, 42);
            let data = live.render_frames(RATE as usize * 8);
            let chans: Vec<Vec<f32>> = (0..6)
                .map(|c| data.iter().skip(c).step_by(6).copied().collect())
                .collect();
            for i in 0..6 {
                for j in (i + 1)..6 {
                    let corr = pearson(&chans[i], &chans[j]).abs();
                    assert!(
                        corr < 0.1,
                        "{scape:?} speakers {i} and {j} correlated: {corr:.4}"
                    );
                }
            }
        }
    }

    #[test]
    fn loudness_matches_legacy_loops_within_one_db() {
        for scape in Soundscape::ALL {
            let legacy: Vec<f32> = scape.frames().into_iter().flatten().collect();
            let legacy_db = rms_db(&legacy);
            let mut live = LiveSoundscape::new(scape, 2, 1234);
            let now = live.render_frames(RATE as usize * 12);
            let now_db = rms_db(&now);
            let diff = (now_db - legacy_db).abs();
            assert!(
                diff <= 1.0,
                "{scape:?} loudness drift {diff:.2} dB (live {now_db:.2} vs legacy {legacy_db:.2})"
            );
        }
    }

    #[test]
    fn rain_never_repeats_any_five_second_window_over_ten_minutes() {
        use std::collections::HashSet;
        let mut live = LiveSoundscape::new(Soundscape::Rain, 2, 7);
        let window_frames = RATE as usize * 5;
        let windows = 120; // 120 * 5 s = 10 minutes
        let mut buf = vec![0.0_f32; window_frames * 2];
        let mut seen = HashSet::with_capacity(windows);
        for w in 0..windows {
            live.read_into(&mut buf);
            let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
            for &s in buf.iter().step_by(64) {
                hash ^= u64::from(s.to_bits());
                hash = hash.wrapping_mul(0x0100_0000_01B3);
            }
            assert!(seen.insert(hash), "repeated 5-second rain window at {w}");
        }
    }

    #[test]
    fn crickets_silence_when_presence_detected_and_birds_alternate_sides() {
        let mut night = LiveSoundscape::new(Soundscape::Night, 2, 99);
        let loud_open = night.render_frames(RATE as usize * 2);
        let open_rms = rms_db(&loud_open);
        night.set_presence(true);
        let _ = night.render_frames(RATE as usize * 2);
        let quiet = night.render_frames(RATE as usize * 2);
        assert!(quiet.iter().all(|s| s.is_finite()));
        assert!(
            rms_db(&quiet) <= open_rms + 1.5,
            "crickets should not grow louder with presence"
        );
        assert!(night.crickets.gain < 0.05);

        let mut wind = LiveSoundscape::new(Soundscape::MorningWind, 4, 55);
        let mut speakers_seen = Vec::new();
        for _ in 0..(RATE as usize * 20) {
            let mut frame = [0.0; 4];
            wind.next_frame(&mut frame);
            if wind.bird.chirps_left > 0 && speakers_seen.last().copied() != Some(wind.bird.speaker)
            {
                speakers_seen.push(wind.bird.speaker);
            }
        }
        assert!(
            speakers_seen.len() >= 2 && speakers_seen.windows(2).all(|w| w[0] != w[1]),
            "birds should answer from different speakers: {speakers_seen:?}"
        );
    }

    #[test]
    fn thunder_delays_by_distance_enforces_gap_and_caps_flash() {
        let mut rain = LiveSoundscape::new(Soundscape::Rain, 4, 321);
        let ev = rain.trigger_thunder(2.0, 0).unwrap();
        assert_eq!(ev.start_sample, ev.flash_sample + u64::from(6 * RATE));
        assert!(ev.flash_peak <= THUNDER_FLASH_MAX);
        assert_eq!(rain.take_thunder_flash(), Some(ev.flash_peak));
        assert_eq!(rain.take_thunder_flash(), None);
        // Second thunder within MIN_THUNDER_GAP_SECS is refused.
        assert!(rain.trigger_thunder(1.0, 2).is_none());
        // Before delay arrives, rumble is inactive.
        assert!(rain.step_thunder(1.0 / RATE as f32).is_none());
        // Advance past the 6 s distance delay.
        let _ = rain.render_frames((6 * RATE) as usize + 10);
        assert!(rain.step_thunder(1.0 / RATE as f32).is_some());
    }

    #[test]
    fn heard_defaults_and_cpu_budget_helper_match_spec() {
        assert_eq!(
            HeardMode::default_for(Soundscape::Rain),
            HeardMode::AllRound
        );
        assert_eq!(
            HeardMode::default_for(Soundscape::MorningWind),
            HeardMode::AllRound
        );
        assert_eq!(
            HeardMode::default_for(Soundscape::Night),
            HeardMode::AllRound
        );
        assert_eq!(
            HeardMode::default_for(Soundscape::Hearth),
            HeardMode::FromPicture
        );
        assert!(!LiveSoundscape::cpu_over_budget(0.02, RATE as usize));
        assert!(LiveSoundscape::cpu_over_budget(0.05, RATE as usize));
    }
}
