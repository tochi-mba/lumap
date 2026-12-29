//! In-process multi-channel PCM mixer behind [`AudioOut`]: decodes clips with `ffmpeg`,
//! spatializes placed voices live across any [`Layout`], mixes looping ambient tracks with
//! sample-accurate 20 ms gain/pan ramps and per-voice one-pole distance low-pass filtering,
//! and feeds one continuous output sink (`ffplay` or an in-memory sink in tests).
//!
//! It plays a show's songs too ([`MixedAudioOut::open_system_songs`]), keeping songs on the
//! front stereo L/R pair. A song comes a piece at a time from a [`PcmFeed`], starts where it
//! is asked to, fades in and out by its place in the file, and can be held, let go and moved
//! while it plays.

use super::feed::{frames_at, probe_audio_channels, ClipFeed, PcmFeed, SongOpener};
use super::player::{AudioOut, Play, Voice};
use super::sink::{synthesize_knock_mono, MixedVoice, SurroundBus};
use crate::video::Tools;
use lumap_core::room_sound::{Layout, Place, SpeakerSetup, SpeakerTopology};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

#[path = "mixer_aside.rs"]
pub mod aside;
#[path = "mixer_spatial.rs"]
mod spatial;
#[path = "mixer_sync.rs"]
mod sync;
use spatial::{step_towards, SpatialState};

pub use super::sink::{decode_ffmpeg, CaptureSink, FfplaySink, PcmClip, PcmSink};

/// Output sample rate for the mixer (48 kHz).
pub const SAMPLE_RATE: u32 = 48_000;
/// Stereo channel count used for decoded [`PcmClip`]s and front-stereo feeds.
pub const CHANNELS: usize = 2;
/// Frames rendered per mixer block (~10.6 ms at 48 kHz).
pub const BLOCK_FRAMES: usize = 512;
/// Maximum simultaneous active placed voices before the quietest voice is preempted.
pub const MAX_PLACED_VOICES: usize = 24;

/// 20 ms ramp length in frames at 48 kHz (used for song holds and live spatial gain glides).
const FLOW_FRAMES: f32 = 960.0;

struct Song {
    feed: Box<dyn PcmFeed>,
    end: usize,
    fade_in: usize,
    fade_out: usize,
    paused: bool,
    flow: f32,
    ramp_frames: f32,
    underrun: bool,
    mixed: usize,
}

impl Song {
    fn envelope(&self, cursor: usize) -> f32 {
        let mut level = if cursor < self.fade_in {
            cursor as f32 / self.fade_in as f32
        } else {
            1.0
        };
        let left = self.end.saturating_sub(cursor);
        if left < self.fade_out {
            level *= left as f32 / self.fade_out as f32;
        }
        level
    }
}

struct MixerChannel {
    id: u64,
    clip: PcmClip,
    cursor: usize,
    looping: bool,
    gain: f32,
    target_gain: f32,
    step_per_frame: f32,
    remove_when_silent: bool,
    finished: bool,
    song: Option<Song>,
    live_feed: Option<Box<dyn PcmFeed>>,
    spatial: Option<SpatialState>,
    direct_channel: Option<usize>,
}

impl MixerChannel {
    fn new(id: u64, clip: PcmClip, gain: f32, target_gain: f32, step_per_frame: f32) -> Self {
        Self {
            id,
            clip,
            cursor: 0,
            looping: false,
            gain,
            target_gain,
            step_per_frame,
            remove_when_silent: false,
            finished: false,
            song: None,
            live_feed: None,
            spatial: None,
            direct_channel: None,
        }
    }

    fn mix_sample(
        &mut self,
        l: f32,
        r: f32,
        dst: &mut [f32],
        out_ch: usize,
        surround: &SurroundBus,
    ) {
        if let Some(dc) = self.direct_channel {
            let idx = if dc < dst.len() { dc } else { 0 };
            if let Some(m) = dst.get_mut(idx) {
                *m += 0.5 * (l + r) * self.gain;
            }
        } else if let Some(sp) = self.spatial.as_mut() {
            if surround.setup.is_some() {
                let dir_len = sp.gains.len().min(8);
                let mut tmp = [0.0_f32; 8];
                sp.mix_frame(l, r, self.gain, &mut tmp[..dir_len], dir_len);
                surround.mix_placed_frame(dst, &tmp[..dir_len]);
            } else {
                sp.mix_frame(l, r, self.gain, dst, out_ch);
            }
        } else if dst.len() >= 2 {
            dst[0] += l * self.gain;
            dst[1] += r * self.gain;
        } else if let Some(m) = dst.first_mut() {
            *m += 0.5 * (l + r) * self.gain;
        }
        step_towards(&mut self.gain, self.target_gain, &mut self.step_per_frame);
    }

    fn render_song(
        &mut self,
        frames: usize,
        out_ch: usize,
        accum: &mut [f32],
        scratch: &mut Vec<f32>,
        surround: &mut SurroundBus,
    ) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        if song.paused && song.flow <= 0.0 {
            self.finished = self.remove_when_silent;
            return;
        }
        let mut want = frames.min(song.end.saturating_sub(self.cursor));
        if song.paused {
            want = want.min((song.flow * song.ramp_frames).ceil() as usize);
        }
        let feed_ch = song.feed.channels().max(1);
        scratch.clear();
        scratch.resize(want * feed_ch, 0.0);
        let fed = song.feed.read_channels(scratch);
        if !song.paused {
            song.underrun = fed.frames < want && !fed.ended;
        }
        for f in 0..fed.frames {
            let Some(song) = self.song.as_mut() else {
                return;
            };
            let level = self.gain * song.envelope(self.cursor) * song.flow;
            let dst = &mut accum[f * out_ch..(f + 1) * out_ch];
            surround.mix_song_frame(
                dst,
                &scratch[f * feed_ch..(f + 1) * feed_ch],
                feed_ch,
                level,
            );
            let step = 1.0 / song.ramp_frames.max(1.0);
            song.flow = (song.flow + if song.paused { -step } else { step }).clamp(0.0, 1.0);
            song.mixed += 1;
            self.cursor += 1;
            step_towards(&mut self.gain, self.target_gain, &mut self.step_per_frame);
        }
        if let Some(song) = self
            .song
            .as_mut()
            .filter(|s| s.paused && s.flow * s.ramp_frames < 0.5)
        {
            song.flow = 0.0;
        }
        let over = self.song.as_ref().is_some_and(|s| self.cursor >= s.end);
        if over || (fed.frames < want && fed.ended) || (fed.frames == 0 && self.remove_when_silent)
        {
            self.finished = true;
        }
    }

    fn render_live_feed(
        &mut self,
        frames: usize,
        out_ch: usize,
        accum: &mut [f32],
        scratch: &mut Vec<f32>,
        surround: &SurroundBus,
    ) {
        let Some(feed) = self.live_feed.as_mut() else {
            return;
        };
        scratch.clear();
        scratch.resize(frames * CHANNELS, 0.0);
        let fed = feed.read(scratch);
        for f in 0..fed.frames {
            let (l, r) = (scratch[f * CHANNELS], scratch[f * CHANNELS + 1]);
            self.mix_sample(
                l,
                r,
                &mut accum[f * out_ch..(f + 1) * out_ch],
                out_ch,
                surround,
            );
            self.cursor += 1;
        }
        if fed.ended || self.silent_done() {
            self.finished = true;
        }
    }

    fn render_clip(
        &mut self,
        frames: usize,
        out_ch: usize,
        accum: &mut [f32],
        surround: &SurroundBus,
    ) {
        let clip_frames = self.clip.frames();
        if clip_frames == 0 || self.finished {
            // A clip still being decoded waits silently, unless nobody wants it any more.
            self.finished |= self.remove_when_silent;
            return;
        }
        for f in 0..frames {
            if !self.looping && self.cursor >= clip_frames {
                self.finished = true;
                break;
            }
            let base = (self.cursor % clip_frames) * CHANNELS;
            self.mix_sample(
                self.clip.samples[base],
                self.clip.samples[base + 1],
                &mut accum[f * out_ch..(f + 1) * out_ch],
                out_ch,
                surround,
            );
            self.cursor += 1;
            if self.looping && self.cursor >= clip_frames {
                self.cursor = 0;
            }
        }
        if self.silent_done() {
            self.finished = true;
        }
    }

    fn silent_done(&self) -> bool {
        self.remove_when_silent && self.gain <= 1e-4 && self.target_gain <= 1e-4
    }
}

/// Sample-accurate click-free multi-channel spatial mixer state.
pub struct MixerEngine {
    next_id: u64,
    channels: Vec<MixerChannel>,
    layout: Layout,
    peaks: [f32; 2],
    latency: usize,
    scratch: Vec<f32>,
    meter: Option<Box<crate::bands::BandMeter>>,
    surround: SurroundBus,
    decode_troubles: aside::DecodeTroubles,
}

impl Default for MixerEngine {
    fn default() -> Self {
        Self::with_layout(Layout::stereo())
    }
}

impl MixerEngine {
    /// Creates a mixer engine configured for `layout`.
    #[must_use]
    pub fn with_layout(layout: Layout) -> Self {
        Self {
            next_id: 0,
            channels: Vec::new(),
            layout,
            peaks: [0.0; 2],
            latency: 0,
            scratch: Vec::new(),
            meter: None,
            surround: SurroundBus::default(),
            decode_troubles: aside::DecodeTroubles::default(),
        }
    }

    /// Configures a calibrated [`SpeakerSetup`] for multi-channel surround output (`None` uses [`Self::layout`]).
    pub fn set_speaker_setup(&mut self, setup: Option<SpeakerSetup>) {
        if let Some(layout) = self.surround.set_setup(setup) {
            self.set_layout(layout);
        }
    }

    /// Sets the target OS playback device name (`None` = system default).
    pub fn set_output_device(&mut self, device: Option<String>) {
        self.surround.device = device.filter(|d| !d.trim().is_empty());
    }

    /// Active output topology (`Stereo` when no [`SpeakerSetup`] is attached).
    #[must_use]
    pub fn output_topology(&self) -> SpeakerTopology {
        self.surround.topology()
    }

    /// Active OS playback device override, if any.
    #[must_use]
    pub fn output_device(&self) -> Option<&str> {
        self.surround.device.as_deref()
    }

    /// Plays a gentle three-knock calibration tone directly on hardware `pcm_channel`.
    pub fn play_channel_knock(&mut self, pcm_channel: usize, gain: f32) -> u64 {
        let mono = synthesize_knock_mono(SAMPLE_RATE, gain);
        let id = self.push_clip(PcmClip::from_mono(&mono), false, 1.0, 0.0, None);
        if let Some(ch) = self.channels.last_mut() {
            ch.direct_channel = Some(pcm_channel);
        }
        id
    }

    /// Updates the speaker [`Layout`] and smoothly glides active placed voices to the new layout.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        for ch in &mut self.channels {
            if let Some(sp) = ch.spatial.as_mut() {
                let place = sp.place;
                let snap = sp.gains.len() != self.layout.channels();
                sp.set_place(place, &self.layout, snap);
            }
        }
    }

    /// Current speaker layout.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Output channel count produced by [`Self::render_frames`].
    #[must_use]
    pub fn output_channels(&self) -> usize {
        self.surround.out_channels(&self.layout)
    }

    /// Adds a song that plays from `feed` on the front stereo L/R channels.
    pub fn add_song(&mut self, feed: Box<dyn PcmFeed>, play: &Play) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let level = (play.volume as f32).clamp(0.0, 1.0);
        let end = if play.end.is_finite() {
            frames_at(play.end)
        } else {
            usize::MAX
        };
        let mut ch = MixerChannel::new(id, PcmClip::from_stereo(Vec::new()), level, level, 0.0);
        ch.cursor = frames_at(play.from);
        ch.song = Some(Song {
            feed,
            end,
            fade_in: frames_at(play.fade_in),
            fade_out: if end == usize::MAX {
                0
            } else {
                frames_at(play.fade_out)
            },
            paused: false,
            flow: 1.0,
            ramp_frames: FLOW_FRAMES,
            underrun: false,
            mixed: 0,
        });
        self.channels.push(ch);
        id
    }

    /// Holds song `id` where it is (`true`) or lets it play on. False when `id` is not a song.
    pub fn set_paused(&mut self, id: u64, paused: bool) -> bool {
        self.set_soft_paused(id, paused, f64::from(FLOW_FRAMES) / f64::from(SAMPLE_RATE))
    }

    /// Moves song `id` to `seconds` into its file. False when `id` is not a song.
    pub fn move_song(&mut self, id: u64, feed: Box<dyn PcmFeed>, seconds: f64) -> bool {
        let Some(ch) = self.channels.iter_mut().find(|c| c.id == id && !c.finished) else {
            return false;
        };
        let Some(song) = ch.song.as_mut() else {
            return false;
        };
        song.feed = feed;
        song.mixed = 0;
        song.flow = 0.0;
        ch.cursor = frames_at(seconds);
        true
    }

    /// Tells the engine how late its blocks are heard, in frames.
    pub fn set_latency(&mut self, frames: usize) {
        self.latency = frames;
    }

    /// How late the mix is heard, in seconds.
    #[must_use]
    pub fn latency(&self) -> f64 {
        self.latency as f64 / f64::from(SAMPLE_RATE)
    }

    /// Adds a front-stereo clip, ramping in over `fade_in_secs` (`0.0` starts at `target_gain`).
    pub fn add_clip(
        &mut self,
        clip: PcmClip,
        looping: bool,
        target_gain: f32,
        fade_in_secs: f64,
    ) -> u64 {
        self.push_clip(clip, looping, target_gain, fade_in_secs, None)
    }

    /// Adds a spatially placed clip with optional explicit low-pass cutoff, enforcing [`MAX_PLACED_VOICES`].
    pub fn add_placed_clip(
        &mut self,
        clip: PcmClip,
        looping: bool,
        place: Place,
        target_gain: f32,
        lowpass_hz: Option<f64>,
        fade_in_secs: f64,
    ) -> u64 {
        let spatial = SpatialState::new(place, &self.layout, lowpass_hz);
        let id = self.push_clip(clip, looping, target_gain, fade_in_secs, Some(spatial));
        self.enforce_placed_cap(Some(id));
        id
    }

    /// Fires a one-shot placed [`PcmClip`] at `place` and `gain`.
    pub fn play_placed_clip(&mut self, clip: &PcmClip, place: Place, gain: f32) -> u64 {
        self.add_placed_clip(clip.clone(), false, place, gain, None, 0.0)
    }

    /// Fires a one-shot placed [`PcmClip`] at `place`, `gain`, and explicit `lowpass_hz`.
    pub fn play_placed_clip_filtered(
        &mut self,
        clip: &PcmClip,
        place: Place,
        gain: f32,
        lowpass_hz: f64,
    ) -> u64 {
        self.add_placed_clip(clip.clone(), false, place, gain, Some(lowpass_hz), 0.0)
    }

    /// Registers a live continuous procedural [`PcmFeed`] voice whose [`Place`] updates frame-by-frame.
    pub fn add_placed_feed(
        &mut self,
        feed: Box<dyn PcmFeed>,
        place: Place,
        target_gain: f32,
        lowpass_hz: Option<f64>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let level = target_gain.clamp(0.0, 1.0);
        let mut ch = MixerChannel::new(id, PcmClip::from_stereo(Vec::new()), level, level, 0.0);
        ch.live_feed = Some(feed);
        ch.spatial = Some(SpatialState::new(place, &self.layout, lowpass_hz));
        self.channels.push(ch);
        self.enforce_placed_cap(Some(id));
        id
    }

    fn push_clip(
        &mut self,
        clip: PcmClip,
        looping: bool,
        target_gain: f32,
        fade_in_secs: f64,
        spatial: Option<SpatialState>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let target = target_gain.clamp(0.0, 1.0);
        let frames = (fade_in_secs.max(0.0) * f64::from(SAMPLE_RATE)).round();
        let (gain, step) = if frames >= 1.0 {
            (0.0, target / frames as f32)
        } else {
            (target, 0.0)
        };
        let mut ch = MixerChannel::new(id, clip, gain, target, step);
        ch.looping = looping;
        ch.spatial = spatial;
        self.channels.push(ch);
        id
    }

    /// Updates a live voice's spatial [`Place`] (gliding gains smoothly over 20 ms).
    pub fn set_place(&mut self, id: u64, place: Place) -> bool {
        let Some(ch) = self
            .channels
            .iter_mut()
            .find(|c| c.id == id && !c.finished && c.song.is_none())
        else {
            return false;
        };
        let snap = ch.cursor == 0;
        let promoted = if let Some(sp) = ch.spatial.as_mut() {
            sp.set_place(place, &self.layout, snap);
            false
        } else {
            ch.spatial = Some(SpatialState::new(place, &self.layout, None));
            true
        };
        if promoted {
            self.enforce_placed_cap(Some(id));
        }
        true
    }

    /// Updates a placed voice's distance low-pass cutoff in Hz.
    pub fn set_lowpass_hz(&mut self, id: u64, hz: f64) -> bool {
        let Some(ch) = self
            .channels
            .iter_mut()
            .find(|c| c.id == id && !c.finished && c.song.is_none())
        else {
            return false;
        };
        let promoted = if let Some(sp) = ch.spatial.as_mut() {
            sp.set_lowpass_hz(hz);
            false
        } else {
            ch.spatial = Some(SpatialState::new(Place::center(), &self.layout, Some(hz)));
            true
        };
        if promoted {
            self.enforce_placed_cap(Some(id));
        }
        true
    }

    fn enforce_placed_cap(&mut self, protect_id: Option<u64>) {
        while self.active_placed_count() > MAX_PLACED_VOICES {
            let victim = self
                .channels
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.finished && c.spatial.is_some() && Some(c.id) != protect_id)
                .min_by(|(_, a), (_, b)| {
                    let la = if a.remove_when_silent {
                        0.0
                    } else {
                        a.gain.max(a.target_gain)
                    };
                    let lb = if b.remove_when_silent {
                        0.0
                    } else {
                        b.gain.max(b.target_gain)
                    };
                    la.total_cmp(&lb).then_with(|| a.id.cmp(&b.id))
                })
                .map(|(idx, _)| idx);
            let Some(idx) = victim else { break };
            self.channels.remove(idx);
        }
    }

    /// Updates a channel's target loudness without interrupting its playback cursor.
    pub fn set_gain(&mut self, id: u64, target_gain: f32, ramp_secs: f64) -> bool {
        let Some(ch) = self.channels.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        let target = target_gain.clamp(0.0, 1.0);
        ch.target_gain = target;
        let frames = (ramp_secs.max(0.005) * f64::from(SAMPLE_RATE)).round() as f32;
        ch.step_per_frame = (target - ch.gain) / frames.max(1.0);
        true
    }

    /// Ramps `id` cleanly to silence over `fade_secs` and drops it once silent.
    pub fn fade_out(&mut self, id: u64, fade_secs: f64) {
        if let Some(ch) = self.channels.iter_mut().find(|c| c.id == id) {
            ch.remove_when_silent = true;
            ch.target_gain = 0.0;
            let frames = (fade_secs.max(0.005) * f64::from(SAMPLE_RATE)).round() as f32;
            ch.step_per_frame = -ch.gain / frames.max(1.0);
        }
    }

    /// Current playback position in seconds for channel `id`.
    #[must_use]
    pub fn position(&self, id: u64) -> Option<f64> {
        let ch = self.channels.iter().find(|c| c.id == id)?;
        let frames = match &ch.song {
            Some(song) if song.mixed == 0 || song.mixed < self.latency => return None,
            Some(_) => ch.cursor.saturating_sub(self.latency),
            None => ch.cursor,
        };
        Some(frames as f64 / f64::from(SAMPLE_RATE))
    }

    /// Current effective gain in `0..=1` for `id`.
    #[must_use]
    pub fn current_gain(&self, id: u64) -> Option<f32> {
        self.channels.iter().find(|c| c.id == id).map(|c| c.gain)
    }

    /// Current per-speaker spatial gains for placed channel `id`, if placed.
    #[must_use]
    pub fn speaker_gains(&self, id: u64) -> Option<&[f32]> {
        self.channels
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.spatial.as_ref())
            .map(|sp| sp.gains.as_slice())
    }

    /// True if channel `id` has finished or been pruned.
    #[must_use]
    pub fn is_finished(&self, id: u64) -> bool {
        self.channels
            .iter()
            .find(|c| c.id == id)
            .is_none_or(|c| c.finished)
    }

    /// Number of active channels currently mixed.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.channels.len()
    }

    /// Number of active placed channels currently mixed (bounded by [`MAX_PLACED_VOICES`]).
    #[must_use]
    pub fn active_placed_count(&self) -> usize {
        self.channels
            .iter()
            .filter(|c| !c.finished && c.spatial.is_some())
            .count()
    }

    /// How loud the mix was in the last rendered block: left and right peaks, `0..=1`.
    #[must_use]
    pub fn peaks(&self) -> [f32; 2] {
        if self.channels.is_empty() {
            [0.0; 2]
        } else {
            self.peaks
        }
    }

    /// How loud each frequency band of the mix is, from its latest samples.
    pub fn bands(&mut self) -> crate::bands::Bands {
        let meter = self
            .meter
            .get_or_insert_with(|| Box::new(crate::bands::BandMeter::new(SAMPLE_RATE)));
        if self.channels.is_empty() {
            meter.clear();
            return [0.0; crate::bands::BANDS];
        }
        meter.bands()
    }

    /// Renders `frames` interleaved `i16` samples across [`Self::output_channels`] into `out`.
    pub fn render_frames(&mut self, frames: usize, out: &mut Vec<i16>) {
        let out_ch = self.output_channels();
        out.clear();
        out.resize(frames * out_ch, 0);
        let mut accum = vec![0.0_f32; frames * out_ch];
        for ch in &mut self.channels {
            if ch.finished {
                continue;
            }
            if ch.song.is_some() {
                ch.render_song(
                    frames,
                    out_ch,
                    &mut accum,
                    &mut self.scratch,
                    &mut self.surround,
                );
                if ch.silent_done() {
                    ch.finished = true;
                }
            } else if ch.live_feed.is_some() {
                ch.render_live_feed(
                    frames,
                    out_ch,
                    &mut accum,
                    &mut self.scratch,
                    &self.surround,
                );
            } else {
                ch.render_clip(frames, out_ch, &mut accum, &self.surround);
            }
        }
        self.channels.retain(|c| !c.finished);
        self.peaks = self
            .surround
            .finalize_block(&mut accum, out_ch, out, self.meter.as_mut());
    }
}

/// Decoder seam for [`MixedAudioOut`].
pub type ClipDecoder = Arc<dyn Fn(&Path) -> Result<PcmClip, String> + Send + Sync>;

/// Thread-backed [`AudioOut`] powered by [`MixerEngine`].
pub struct MixedAudioOut {
    engine: Arc<Mutex<MixerEngine>>,
    decoder: ClipDecoder,
    songs: Option<SongOpener>,
    /// The `ffplay` the mix plays through; `None` for a headless mixer, always available.
    ffplay: Option<PathBuf>,
    /// Clips are decoded on a thread of their own (see `mixer_aside.rs`), not by `start`.
    decode_aside: bool,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl MixedAudioOut {
    /// Opens the real persistent `ffplay` mixer output thread when `ffmpeg`/`ffplay` are present.
    #[must_use]
    pub fn open_system() -> Self {
        let tools = Tools::from_env();
        Self::open_system_with(Arc::new(move |path| decode_ffmpeg(&tools, path)))
    }

    /// [`MixedAudioOut::open_system`] with its clips decoded by `decoder`. Never waits: whether
    /// `ffplay` is there is asked aside (see [`super::player_check`]) and the mixer's thread
    /// plays only once it has heard yes.
    #[must_use]
    pub fn open_system_with(decoder: ClipDecoder) -> Self {
        let engine = Arc::new(Mutex::new(MixerEngine::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let tools_bg = Tools::from_env();
        let ffplay = super::ffplay(&tools_bg);
        super::player_check::ask_early(&tools_bg);
        let (eng, stp) = (Arc::clone(&engine), Arc::clone(&stop));
        let worker = std::thread::Builder::new()
            .name("lumap-audio-mixer".into())
            .spawn(move || {
                if super::player_check::answer(&tools_bg) {
                    super::sink::pump_system_sink(&eng, &stp, &tools_bg);
                }
            })
            .ok();
        Self {
            engine,
            decoder,
            songs: None,
            ffplay: Some(ffplay),
            decode_aside: true,
            stop,
            worker,
        }
    }

    /// [`MixedAudioOut::open_system`] for a show's songs decoded via
    /// [`super::feed::FfmpegFeed`]; a surround rig's songs are probed aside (see [`aside`]).
    #[must_use]
    pub fn open_system_songs() -> Self {
        let tools = Tools::from_env();
        let mut out = Self::open_system();
        let probe_tools = tools.clone();
        let probe: aside::ChannelProber =
            Arc::new(move |path: &Path| probe_audio_channels(&probe_tools, path));
        out.songs = Some(aside::songs_opener(tools, Arc::clone(&out.engine), probe));
        out
    }

    /// Creates a headless mixer driven in-process for deterministic tests. Its decoder is
    /// asked by `start` itself, unless [`Self::decoding_aside`].
    #[must_use]
    pub fn headless(decoder: ClipDecoder) -> Self {
        Self {
            engine: Arc::new(Mutex::new(MixerEngine::default())),
            decoder,
            songs: None,
            ffplay: None,
            decode_aside: false,
            stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    /// A headless mixer that plays songs fed from `decoder`.
    #[must_use]
    pub fn headless_songs(decoder: ClipDecoder) -> Self {
        let clips = Arc::clone(&decoder);
        let mut out = Self::headless(decoder);
        out.songs = Some(Arc::new(move |path: &Path, from: f64| {
            Ok(Box::new(ClipFeed::new(clips(path)?, from)) as Box<dyn PcmFeed>)
        }));
        out
    }

    /// Configures the mixer's speaker [`Layout`] on construction.
    #[must_use]
    pub fn with_layout(self, layout: Layout) -> Self {
        self.engine().set_layout(layout);
        self
    }

    /// Configures a calibrated [`SpeakerSetup`] on construction.
    #[must_use]
    pub fn with_speaker_setup(self, setup: SpeakerSetup) -> Self {
        self.engine().set_speaker_setup(Some(setup));
        self
    }

    /// Updates the calibrated [`SpeakerSetup`] live (`None` reverts to [`Layout`] panning).
    pub fn set_speaker_setup(&self, setup: Option<SpeakerSetup>) {
        self.engine().set_speaker_setup(setup);
    }

    /// Sets the target OS playback device name (`None` = system default).
    pub fn set_output_device(&self, device: Option<String>) {
        self.engine().set_output_device(device);
    }

    /// Plays a gentle three-knock calibration tone directly on hardware `pcm_channel`.
    pub fn play_channel_knock(&self, pcm_channel: usize, gain: f32) -> u64 {
        self.engine().play_channel_knock(pcm_channel, gain)
    }

    /// Updates the mixer's speaker [`Layout`] live.
    pub fn set_layout(&self, layout: Layout) {
        self.engine().set_layout(layout);
    }

    /// Returns a snapshot of the current speaker [`Layout`].
    #[must_use]
    pub fn layout(&self) -> Layout {
        self.engine().layout().clone()
    }

    /// Fires a one-shot placed [`PcmClip`] at `place` and `gain`, returning its channel id.
    pub fn play_placed_clip(&self, clip: &PcmClip, place: Place, gain: f32) -> u64 {
        self.engine().play_placed_clip(clip, place, gain)
    }

    /// Fires a one-shot placed [`PcmClip`] at `place`, `gain`, and explicit `lowpass_hz`.
    pub fn play_placed_clip_filtered(
        &self,
        clip: &PcmClip,
        place: Place,
        gain: f32,
        lowpass_hz: f64,
    ) -> u64 {
        self.engine()
            .play_placed_clip_filtered(clip, place, gain, lowpass_hz)
    }

    /// Starts a live-controllable placed [`PcmClip`] voice (dropping the voice fades it out).
    #[must_use]
    pub fn start_placed_clip(
        &self,
        clip: PcmClip,
        looping: bool,
        place: Place,
        gain: f64,
        lowpass_hz: Option<f64>,
    ) -> Box<dyn Voice> {
        let id = self
            .engine()
            .add_placed_clip(clip, looping, place, gain as f32, lowpass_hz, 0.0);
        self.voice_handle(id, None)
    }

    /// Registers a live real-time procedural [`PcmFeed`] voice whose [`Place`] updates frame-by-frame.
    #[must_use]
    pub fn start_placed_feed(
        &self,
        feed: Box<dyn PcmFeed>,
        place: Place,
        gain: f64,
        lowpass_hz: Option<f64>,
    ) -> Box<dyn Voice> {
        let id = self
            .engine()
            .add_placed_feed(feed, place, gain as f32, lowpass_hz);
        self.voice_handle(id, None)
    }

    fn voice_handle(&self, id: u64, song: Option<(SongOpener, PathBuf)>) -> Box<dyn Voice> {
        Box::new(MixedVoice {
            engine: Arc::clone(&self.engine),
            id,
            song,
        })
    }

    /// Renders `frames` synchronously through the underlying [`MixerEngine`] (for tests).
    #[must_use]
    pub fn render_block(&self, frames: usize) -> Vec<i16> {
        let mut out = Vec::new();
        self.engine().render_frames(frames, &mut out);
        out
    }

    /// True when the system mixer output (`ffplay`) is available on this machine. Waits only
    /// when asked before the answer asked at start-up has come.
    #[must_use]
    pub fn available(&self) -> bool {
        self.ffplay
            .as_deref()
            .is_none_or(super::player_check::answer_program)
    }

    /// Number of active channels inside the mixer.
    #[must_use]
    pub fn active_channels(&self) -> usize {
        self.engine().active_count()
    }

    /// Tells a headless mixer how late its sound is heard, in seconds.
    pub fn set_latency(&self, seconds: f64) {
        self.engine().set_latency(frames_at(seconds));
    }

    fn engine(&self) -> std::sync::MutexGuard<'_, MixerEngine> {
        self.engine.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for MixedAudioOut {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // A sink that stopped reading is stopped by its watcher (sink_watch.rs): wait a little.
        let Some(h) = self.worker.take() else { return };
        let give_up = std::time::Instant::now() + std::time::Duration::from_millis(250);
        while !h.is_finished() && std::time::Instant::now() < give_up {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if h.is_finished() {
            let _ = h.join();
        }
    }
}

impl AudioOut for MixedAudioOut {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        if let Some(open) = self.songs.as_ref().filter(|_| !play.looping) {
            let feed = open(path, play.from.max(0.0))?;
            let id = self.engine().add_song(feed, play);
            return Ok(Box::new(MixedVoice {
                engine: Arc::clone(&self.engine),
                id,
                song: Some((Arc::clone(open), path.to_path_buf())),
            }));
        }
        if self.decode_aside {
            return self.start_clip_aside(path, play);
        }
        let clip = (self.decoder)(path)?;
        let id = self
            .engine()
            .add_clip(clip, play.looping, play.volume as f32, play.fade_in);
        Ok(Box::new(MixedVoice {
            engine: Arc::clone(&self.engine),
            id,
            song: None,
        }))
    }

    fn available(&self) -> bool {
        MixedAudioOut::available(self)
    }
    fn available_now(&self) -> bool {
        MixedAudioOut::available_now(self)
    }
    fn take_trouble(&self) -> Option<String> {
        self.take_decode_trouble()
    }
    fn levels(&self) -> Option<[f32; 2]> {
        Some(self.engine().peaks())
    }
    fn bands(&self) -> Option<crate::bands::Bands> {
        Some(self.engine().bands())
    }
    fn live(&self) -> bool {
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "mixer_tests.rs"]
mod tests;
