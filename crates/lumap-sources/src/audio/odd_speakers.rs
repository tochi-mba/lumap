//! Multi-output ambient room audio: routes separate named outputs (TV, sound bar, Bluetooth
//! speaker, laptop) at once with ambient delay alignment, +-0.1 % clock-drift stretching,
//! near-only point sounds when delays are unknown, per-output knock, and 0.5 s vanish failover.
//!
//! Uses [`PcmSink::played`] to track each output's real playback clock relative to the slowest
//! healthy output, holding faster ambient outputs back up to [`MAX_HOLD_MS`] while letting
//! interactive (game and companion) sound stay on the fast outputs.

use super::mixer::{CHANNELS, SAMPLE_RATE};
use super::sink::{synthesize_knock_mono, PcmSink};
use std::collections::HashSet;

/// Maximum ambient hold-back delay applied to faster outputs (milliseconds).
pub const MAX_HOLD_MS: f64 = 300.0;
/// Maximum allowed clock-drift correction ratio delta (`+-0.1 %`).
pub const MAX_DRIFT_RATIO_DELTA: f64 = 0.001;
/// Target clock tolerance between healthy outputs (milliseconds).
pub const DRIFT_TOLERANCE_MS: f64 = 10.0;
/// Gap threshold above which a quiet moment snaps the delay buffer directly (milliseconds).
pub const QUIET_SNAP_GAP_MS: f64 = 25.0;
/// RMS level below which a block counts as quiet enough to snap a large clock gap.
pub const QUIET_RMS_THRESHOLD: f32 = 0.005;
/// Outputs slower than this delay (milliseconds) are treated as late for clicks/games.
pub const LATE_OUTPUT_MS: f64 = 40.0;
/// Fade duration when an output vanishes and its share moves to a neighbour (seconds).
pub const VANISH_FADE_SECS: f64 = 0.5;
/// Proportional gain converting clock error (seconds) into a ratio correction.
const DRIFT_KP: f64 = 0.2;
/// Integral gain trimming steady clock-rate mismatch (e.g. +-0.05 % crystal offset).
const DRIFT_KI: f64 = 0.01;
/// Plain-English warning for a duplicate device listing.
pub const DUPLICATE_DEVICE_TEXT: &str = "Same one as before";
/// Plain-English warning for a Bluetooth headset switched into hands-free call profile.
pub const BT_TELEPHONE_TEXT: &str =
    "This headset drops to telephone quality while its microphone is open";
/// Plain-English message when every output is unticked.
pub const ALL_UNTICKED_TEXT: &str =
    "All speakers unticked. Sound plays from Windows' default output.";
/// Plain-English note when songs stay on the front speaker.
pub const SONGS_FRONT_ONLY_TEXT: &str =
    "Songs play from the front speaker. Measure every speaker's delay to play them all round.";

/// Kind of audio message deciding whether it waits for late speakers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundClass {
    /// Background weather, beds, and room atmosphere (waits up to [`MAX_HOLD_MS`]).
    Ambient,
    /// Games, companion replies, and low-latency clicks (uses fast outputs only).
    Interactive,
}

/// Where an output stands in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpeakerZone {
    /// Front of the room (TV, sound bar, primary output).
    Front,
    /// Behind the sofa.
    Back,
    /// Left side of the room.
    Left,
    /// Right side of the room.
    Right,
}

impl SpeakerZone {
    /// Plain words for the row status line.
    #[must_use]
    pub const fn playing_label(self) -> &'static str {
        match self {
            Self::Front => "Playing the front of the room",
            Self::Back => "Playing the back of the room",
            Self::Left => "Playing the left side of the room",
            Self::Right => "Playing the right side of the room",
        }
    }

    /// Short lowercase noun used in failover messages.
    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Back => "back",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// Link profile of an output device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputLink {
    /// Wired, HDMI, USB, or built-in speakers.
    Wired,
    /// Bluetooth A2DP stereo speaker.
    Bluetooth,
    /// Bluetooth headset whose microphone is open (HFP telephone quality).
    BluetoothHandsFree,
}

/// Health state of one output sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputHealth {
    /// Active and taking blocks.
    Playing,
    /// Lost mid-playback; its share moved to the named neighbour zone.
    Gone(SpeakerZone),
}

/// Configuration for one ticked speaker output.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputRoute {
    /// Operating system device name (or empty for the default output).
    pub name: String,
    /// Where this speaker stands in the room.
    pub zone: SpeakerZone,
    /// Measured delay in milliseconds (`None` if not yet measured).
    pub delay_ms: Option<f64>,
    /// Link profile (wired, Bluetooth, or Bluetooth headset with mic open).
    pub link: OutputLink,
    /// Whether this entry matched an already listed physical device.
    pub duplicate: bool,
}

impl OutputRoute {
    /// Creates a healthy wired route with unknown delay.
    #[must_use]
    pub fn wired(name: impl Into<String>, zone: SpeakerZone) -> Self {
        Self {
            name: name.into(),
            zone,
            delay_ms: None,
            link: OutputLink::Wired,
            duplicate: false,
        }
    }

    /// Plain-English accessible label for this row's knock button.
    #[must_use]
    pub fn knock_label(&self) -> String {
        format!("Knock on {}", self.name)
    }

    /// Plain-English status notes shown on the row (never colour alone).
    #[must_use]
    pub fn status_lines(&self, health: OutputHealth) -> Vec<String> {
        let mut lines = Vec::new();
        if let OutputHealth::Gone(fallback) = health {
            lines.push(format!("Gone: its sounds moved to the {}", fallback.noun()));
            return lines;
        }
        lines.push(self.zone.playing_label().to_string());
        if self.duplicate {
            lines.push(DUPLICATE_DEVICE_TEXT.to_string());
        }
        if self.link == OutputLink::BluetoothHandsFree {
            lines.push(BT_TELEPHONE_TEXT.to_string());
        }
        if let Some(ms) = self.delay_ms.filter(|d| *d >= LATE_OUTPUT_MS) {
            let rounded = ms.round();
            if self.link == OutputLink::Wired {
                lines.push(format!(
                    "Late by {rounded:.0} ms: fine for rain and wind, not used for clicks"
                ));
            } else {
                lines.push(format!(
                    "Late by {rounded:.0} ms (Bluetooth): fine for rain and wind, not used for clicks"
                ));
            }
        }
        lines
    }
}

/// Marks duplicate output entries by normalized name (the second and later copies get
/// `duplicate = true` so the Speakers card can say *"Same one as before"*).
pub fn mark_duplicates(routes: &mut [OutputRoute]) {
    let mut seen = HashSet::new();
    for route in routes {
        let key = route.name.trim().to_ascii_lowercase();
        route.duplicate = !key.is_empty() && !seen.insert(key);
    }
}

/// Computes the ambient hold-back delay (in milliseconds) per output so fast outputs wait for
/// the slowest measured output, capped at [`MAX_HOLD_MS`].
///
/// For [`SoundClass::Interactive`] every output gets `0.0` (games and companion never wait).
#[must_use]
pub fn compute_hold_delays_ms(routes: &[OutputRoute], class: SoundClass) -> Vec<f64> {
    if class == SoundClass::Interactive {
        return vec![0.0; routes.len()];
    }
    let slowest = routes
        .iter()
        .filter_map(|r| r.delay_ms)
        .filter(|d| d.is_finite() && *d >= 0.0)
        .fold(0.0_f64, f64::max)
        .min(MAX_HOLD_MS);
    routes
        .iter()
        .map(|r| {
            let own = r.delay_ms.unwrap_or(0.0).clamp(0.0, MAX_HOLD_MS);
            (slowest - own).clamp(0.0, MAX_HOLD_MS)
        })
        .collect()
}

/// Returns indices of outputs suitable for low-latency interactive sound (games/companion).
#[must_use]
pub fn fast_outputs(routes: &[OutputRoute]) -> Vec<usize> {
    let fast: Vec<usize> = routes
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.link == OutputLink::Wired && r.delay_ms.is_none_or(|ms| ms < LATE_OUTPUT_MS)
        })
        .map(|(i, _)| i)
        .collect();
    if fast.is_empty() && !routes.is_empty() {
        vec![0]
    } else {
        fast
    }
}

/// True when songs may play on every ticked output (every delay has been measured).
#[must_use]
pub fn songs_can_play_all_round(routes: &[OutputRoute]) -> bool {
    !routes.is_empty()
        && routes
            .iter()
            .all(|r| r.delay_ms.is_some_and(|d| d.is_finite() && d >= 0.0))
}

/// Returns the output indices that should carry a song right now (front only until every
/// output delay is measured).
#[must_use]
pub fn song_output_indices(routes: &[OutputRoute]) -> Vec<usize> {
    if routes.is_empty() {
        return Vec::new();
    }
    if songs_can_play_all_round(routes) {
        return (0..routes.len()).collect();
    }
    let front = routes
        .iter()
        .position(|r| r.zone == SpeakerZone::Front)
        .unwrap_or(0);
    vec![front]
}

/// Chooses output gains for a point sound between two outputs `a` and `b` with pan `t` in
/// `0.0..=1.0` (`0.0` = on `a`, `1.0` = on `b`).
///
/// When either output's delay is unknown, routes strictly to the nearer output to avoid a
/// doubled click.
#[must_use]
pub fn point_sound_gains(a: &OutputRoute, b: &OutputRoute, t: f64) -> (f64, f64) {
    let t = t.clamp(0.0, 1.0);
    if a.delay_ms.is_none() || b.delay_ms.is_none() {
        return if t <= 0.5 { (1.0, 0.0) } else { (0.0, 1.0) };
    }
    let angle = t * std::f64::consts::FRAC_PI_2;
    (angle.cos(), angle.sin())
}

/// Selects the effective output list, guaranteeing we never spawn a second player for the
/// default output when named outputs are active.
#[must_use]
pub fn resolve_active_routes(ticked: &[OutputRoute]) -> Vec<OutputRoute> {
    let named: Vec<OutputRoute> = ticked
        .iter()
        .filter(|r| !r.name.trim().is_empty())
        .cloned()
        .collect();
    if named.is_empty() {
        return vec![OutputRoute::wired("", SpeakerZone::Front)];
    }
    let mut out = named;
    mark_duplicates(&mut out);
    out
}

/// Per-output PI clock-drift controller clamped to `+-0.1 %`.
#[derive(Debug, Clone)]
pub struct DriftController {
    ratio: f64,
    integral: f64,
    max_abs_err_ms: f64,
}

impl Default for DriftController {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            integral: 0.0,
            max_abs_err_ms: 0.0,
        }
    }
}

impl DriftController {
    /// Current resampling ratio (`0.999..=1.001`).
    #[must_use]
    pub const fn ratio(&self) -> f64 {
        self.ratio
    }

    /// Largest absolute error observed so far (milliseconds).
    #[must_use]
    pub const fn max_abs_err_ms(&self) -> f64 {
        self.max_abs_err_ms
    }

    /// Updates the ratio from `error_secs = target_played - actual_played` over `dt_secs`.
    /// Returns `true` when the gap is large enough to snap inside a quiet moment.
    pub fn update(&mut self, error_secs: f64, dt_secs: f64) -> bool {
        if !error_secs.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return false;
        }
        let err_ms = error_secs.abs() * 1000.0;
        self.max_abs_err_ms = self.max_abs_err_ms.max(err_ms);
        self.integral = (self.integral + error_secs * dt_secs).clamp(-0.5, 0.5);
        // When actual playback is ahead of target (error < 0), lower the ratio slightly
        // (< 1.0 consumes input slower) to pull it back in step with the reference clock.
        let delta = (DRIFT_KP * error_secs + DRIFT_KI * self.integral)
            .clamp(-MAX_DRIFT_RATIO_DELTA, MAX_DRIFT_RATIO_DELTA);
        self.ratio = 1.0 + delta;
        err_ms > QUIET_SNAP_GAP_MS
    }
}

/// Fractional linear resampler for interleaved stereo `f32` audio.
#[derive(Debug, Clone, Default)]
pub struct StereoResampler {
    pos: f64,
    prev: [f32; CHANNELS],
}

impl StereoResampler {
    /// Resamples `input` stereo frames into `out_frames` stereo frames at `ratio`
    /// (`1.0` = unity, `> 1.0` plays faster, `< 1.0` plays slower).
    pub fn process(&mut self, input: &[f32], out_frames: usize, ratio: f64, out: &mut Vec<f32>) {
        let in_frames = input.len() / CHANNELS;
        out.clear();
        out.reserve(out_frames * CHANNELS);
        let step = ratio.clamp(1.0 - MAX_DRIFT_RATIO_DELTA, 1.0 + MAX_DRIFT_RATIO_DELTA);
        if in_frames == 0 {
            out.resize(out_frames * CHANNELS, 0.0);
            return;
        }
        let last = in_frames.saturating_sub(1);
        for _ in 0..out_frames {
            let idx = self.pos.floor() as isize;
            let frac = (self.pos - idx as f64) as f32;
            let sample = |frame_idx: isize, ch: usize| -> f32 {
                if frame_idx < 0 {
                    self.prev[ch]
                } else {
                    let clamped = (frame_idx as usize).min(last);
                    input[clamped * CHANNELS + ch]
                }
            };
            for ch in 0..CHANNELS {
                let a = sample(idx, ch);
                let b = sample(idx + 1, ch);
                out.push(a + (b - a) * frac);
            }
            self.pos += step;
        }
        self.prev = [
            input[last * CHANNELS],
            input[last * CHANNELS + 1],
        ];
        self.pos = (self.pos - in_frames as f64).clamp(-1.0, 1.0);
    }
}

/// Stereo ring buffer implementing ambient hold-back delay up to [`MAX_HOLD_MS`].
#[derive(Debug, Clone)]
pub struct DelayLine {
    buf: Vec<f32>,
    write: usize,
    delay_frames: usize,
}

impl DelayLine {
    /// Creates a delay line holding back `delay_ms` (clamped to `0..=MAX_HOLD_MS`).
    #[must_use]
    pub fn new(delay_ms: f64) -> Self {
        let frames = ((delay_ms.clamp(0.0, MAX_HOLD_MS) / 1000.0) * f64::from(SAMPLE_RATE))
            .round() as usize;
        let cap = (frames + 1).max(1);
        Self {
            buf: vec![0.0; cap * CHANNELS],
            write: 0,
            delay_frames: frames,
        }
    }

    /// Configured delay in frames.
    #[must_use]
    pub const fn delay_frames(&self) -> usize {
        self.delay_frames
    }

    /// Pushes interleaved stereo `input` and writes the delayed stereo samples into `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        out.clear();
        if self.delay_frames == 0 {
            out.extend_from_slice(input);
            return;
        }
        let cap = self.buf.len() / CHANNELS;
        let frames = input.len() / CHANNELS;
        out.reserve(frames * CHANNELS);
        for f in 0..frames {
            let read = (self.write + cap - self.delay_frames) % cap;
            for ch in 0..CHANNELS {
                out.push(self.buf[read * CHANNELS + ch]);
                self.buf[self.write * CHANNELS + ch] = input[f * CHANNELS + ch];
            }
            self.write = (self.write + 1) % cap;
        }
    }
}

/// Returns RMS amplitude of interleaved stereo `f32` samples.
#[must_use]
pub fn stereo_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// Smooth crossfade state moving a vanished output's share to a surviving neighbour over 0.5 s.
#[derive(Debug, Clone)]
pub struct FailoverFade {
    remaining_frames: usize,
    total_frames: usize,
    /// Surviving output receiving the vanished output's audio.
    pub target: usize,
}

impl FailoverFade {
    /// Starts a [`VANISH_FADE_SECS`] fade into output `target`.
    #[must_use]
    pub fn start(target: usize) -> Self {
        let total = (VANISH_FADE_SECS * f64::from(SAMPLE_RATE)).round().max(1.0) as usize;
        Self {
            remaining_frames: total,
            total_frames: total,
            target,
        }
    }

    /// True once the fade completed and the neighbour carries 100 % of the vanished share.
    #[must_use]
    pub const fn done(&self) -> bool {
        self.remaining_frames == 0
    }

    /// Current fraction (`0.0..=1.0`) of the vanished output mixed into `target`.
    #[must_use]
    pub fn gain(&self) -> f32 {
        let elapsed = self.total_frames.saturating_sub(self.remaining_frames);
        (elapsed as f32 / self.total_frames as f32).clamp(0.0, 1.0)
    }

    /// Advances the fade by `frames` stereo frames.
    pub fn advance(&mut self, frames: usize) {
        self.remaining_frames = self.remaining_frames.saturating_sub(frames);
    }
}

struct SinkSlot {
    route: OutputRoute,
    sink: Option<Box<dyn PcmSink>>,
    health: OutputHealth,
    delay: DelayLine,
    drift: DriftController,
    resampler: StereoResampler,
    fade: Option<FailoverFade>,
}

/// Multi-output PCM dispatcher owning one sink per ticked output, drift correction, ambient
/// hold-back alignment, per-output knock, and click-free vanish failover.
pub struct MultiOutputDispatcher {
    slots: Vec<SinkSlot>,
    written_frames: u64,
    notices: Vec<String>,
}

impl MultiOutputDispatcher {
    /// Builds a dispatcher from `(route, sink)` pairs, aligning ambient delays to the slowest
    /// measured output (capped at [`MAX_HOLD_MS`]).
    #[must_use]
    pub fn new(items: Vec<(OutputRoute, Box<dyn PcmSink>)>, class: SoundClass) -> Self {
        let mut routes: Vec<OutputRoute> = items.iter().map(|(r, _)| r.clone()).collect();
        mark_duplicates(&mut routes);
        let holds = compute_hold_delays_ms(&routes, class);
        let slots = items
            .into_iter()
            .zip(routes)
            .zip(holds)
            .map(|(((_, sink), route), hold_ms)| SinkSlot {
                route,
                sink: Some(sink),
                health: OutputHealth::Playing,
                delay: DelayLine::new(hold_ms),
                drift: DriftController::default(),
                resampler: StereoResampler::default(),
                fade: None,
            })
            .collect();
        Self {
            slots,
            written_frames: 0,
            notices: Vec::new(),
        }
    }

    /// Current health of slot `index`.
    #[must_use]
    pub fn health(&self, index: usize) -> Option<OutputHealth> {
        self.slots.get(index).map(|s| s.health)
    }

    /// Configured status lines for slot `index`.
    #[must_use]
    pub fn status_lines(&self, index: usize) -> Vec<String> {
        self.slots
            .get(index)
            .map(|s| s.route.status_lines(s.health))
            .unwrap_or_default()
    }

    /// Takes any failover notices generated since the previous call.
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// Current drift controller for slot `index`.
    #[must_use]
    pub fn drift(&self, index: usize) -> Option<&DriftController> {
        self.slots.get(index).map(|s| &s.drift)
    }

    /// Total stereo frames dispatched so far.
    #[must_use]
    pub const fn written_frames(&self) -> u64 {
        self.written_frames
    }

    /// Plays the three-knock clip exclusively on slot `target` (other sinks receive silence).
    pub fn knock_only(&mut self, target: usize, gain: f32) -> Result<(), String> {
        let mono = synthesize_knock_mono(SAMPLE_RATE, gain);
        let mut knock_bytes = Vec::with_capacity(mono.len() * CHANNELS * 2);
        for s in &mono {
            let sample = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            knock_bytes.extend_from_slice(&sample.to_le_bytes());
            knock_bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let silence = vec![0u8; knock_bytes.len()];
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Some(sink) = slot.sink.as_mut() else {
                continue;
            };
            let payload = if i == target { &knock_bytes } else { &silence };
            sink.write_s16(payload)?;
        }
        Ok(())
    }

    /// Writes one stereo `f32` block per output (indexed by slot), updating drift correction,
    /// applying hold-back delay and failover crossfades.
    pub fn write_block(&mut self, per_output: &[Vec<f32>]) {
        let frames = per_output
            .first()
            .map_or(0, |b| b.len() / CHANNELS);
        let dt_secs = frames as f64 / f64::from(SAMPLE_RATE);
        let ref_played = self.reference_played();
        let mut mix = vec![vec![0.0_f32; frames * CHANNELS]; self.slots.len()];

        for (i, src) in per_output.iter().enumerate().take(self.slots.len()) {
            let Some(slot) = self.slots.get_mut(i) else {
                continue;
            };
            if let Some(fade) = slot.fade.as_mut() {
                let g = fade.gain();
                let dst_idx = fade.target;
                if let Some(dst) = mix.get_mut(dst_idx) {
                    for (out_s, &in_s) in dst.iter_mut().zip(src.iter()) {
                        *out_s += in_s * g;
                    }
                }
                fade.advance(frames);
                continue;
            }
            if let Some(dst) = mix.get_mut(i) {
                for (out_s, &in_s) in dst.iter_mut().zip(src.iter()) {
                    *out_s += in_s;
                }
            }
        }

        let mut delayed = Vec::new();
        let mut resampled = Vec::new();
        let mut bytes = Vec::with_capacity(frames * CHANNELS * 2);
        let mut failed = Vec::new();

        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.sink.is_none() {
                continue;
            }
            if let (Some(target), Some(actual)) = (
                ref_played,
                slot.sink.as_ref().and_then(|s| s.played()),
            ) {
                let need_snap = slot.drift.update(target - actual, dt_secs);
                if need_snap && stereo_rms(&mix[i]) < QUIET_RMS_THRESHOLD {
                    slot.drift.integral = 0.0;
                }
            }
            slot.delay.process(&mix[i], &mut delayed);
            slot.resampler
                .process(&delayed, frames, slot.drift.ratio(), &mut resampled);
            encode_s16(&resampled, &mut bytes);
            if let Some(sink) = slot.sink.as_mut() {
                if let Err(why) = sink.write_s16(&bytes) {
                    failed.push((i, why));
                }
            }
        }
        self.written_frames += frames as u64;
        for (i, why) in failed {
            self.mark_gone(i, &why);
        }
    }

    fn reference_played(&self) -> Option<f64> {
        let mut times: Vec<f64> = self
            .slots
            .iter()
            .filter_map(|s| s.sink.as_ref()?.played())
            .collect();
        if times.is_empty() {
            return None;
        }
        let mid = times.len() / 2;
        Some(*times.select_nth_unstable_by(mid, f64::total_cmp).1)
    }

    fn mark_gone(&mut self, index: usize, why: &str) {
        let neighbour = self
            .slots
            .iter()
            .enumerate()
            .find(|(i, s)| *i != index && s.sink.is_some())
            .map(|(i, s)| (i, s.route.zone));
        if let Some(slot) = self.slots.get_mut(index) {
            slot.sink = None;
            let name = slot.route.name.clone();
            if let Some((target, zone)) = neighbour {
                slot.health = OutputHealth::Gone(zone);
                slot.fade = Some(FailoverFade::start(target));
                self.notices.push(format!(
                    "{name} vanished ({why}); its sounds moved to the {} over 0.5 s.",
                    zone.noun()
                ));
            } else {
                slot.health = OutputHealth::Gone(SpeakerZone::Front);
                self.notices
                    .push(format!("{name} vanished ({why}); no speakers left."));
            }
        }
    }
}

fn encode_s16(samples: &[f32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(samples.len() * 2);
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
}

#[cfg(test)]
#[path = "odd_speakers_tests.rs"]
mod tests;
