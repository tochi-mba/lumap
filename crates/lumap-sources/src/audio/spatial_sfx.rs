//! Procedural 48 kHz stereo spatial SFX, horology/chimes, safe custom audio decoding,
//! room-safe gating, and real-time velocity-reactive gyroscope pointer audio synthesis.

use crate::audio::mixer::{decode_ffmpeg, PcmClip, BLOCK_FRAMES, CHANNELS, SAMPLE_RATE};
use crate::video::Tools;
use lumap_core::piece_audio::{
    ChimeBellStyle, ClockTickStyle, MinuteCueStyle, PieceAudioConfig, PieceSoundEvent,
    WIND_DOWN_AUDIO_SCALE,
};
use lumap_core::project::ambient_sound::hearing;
use lumap_core::spatial_grab::{
    GrabConfig, GrabSoundPack, GyroAudioConfig, GyroAudioStyle, SpatialSoundEvent,
};
use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::sync::Arc;

/// Maximum duration cap (seconds) for rapid tick/hover/detent custom sound files.
pub const MAX_TICK_CUSTOM_SECS: f32 = 1.5;
/// Maximum duration cap (seconds) for custom chime/bell files.
pub const MAX_CHIME_CUSTOM_SECS: f32 = 8.0;
/// Maximum fade-out time (seconds) to exact `0.0` when gyro pointer rests still or releases.
pub const GYRO_REST_FADE_SECS: f32 = 0.22;
/// Angular speed threshold below which the gyro pointer is treated as resting still.
pub const GYRO_REST_SPEED_THRESHOLD: f64 = 0.02;

const PAD_HARMONY_RATIOS: [f32; 8] = [1.0, 1.25, 1.5, 1.125, 1.333_333_4, 1.666_666_6, 1.875, 2.0];

/// Room-level state governing automatic attenuation and muting of ambient/spatial SFX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct EffectiveAudioEnv {
    /// Evening wind-down is active (auto-attenuated to `0.45x`).
    pub wind_down_active: bool,
    /// Room settled into sleep blackout (`0.0` gain).
    pub room_asleep: bool,
    /// Focus / Do Not Disturb mode is active.
    pub focus_active: bool,
    /// A live Cue show or wall game has the room (`0.0` gain).
    pub show_running: bool,
}

impl EffectiveAudioEnv {
    /// Multiplier (`0.0`, `0.45`, or `1.0`) applied to spatial SFX and piece audio.
    #[must_use]
    pub const fn room_gain_scale(&self, mute_in_focus: bool) -> f32 {
        if self.room_asleep || self.show_running || (mute_in_focus && self.focus_active) {
            0.0
        } else if self.wind_down_active {
            WIND_DOWN_AUDIO_SCALE
        } else {
            1.0
        }
    }
}

fn silent_clip(frames: usize) -> PcmClip {
    PcmClip {
        samples: Arc::new(vec![0.0; frames.max(1) * CHANNELS]),
    }
}

fn mono_to_stereo_clip(mono: &[f32]) -> PcmClip {
    let mut stereo = Vec::with_capacity(mono.len() * CHANNELS);
    for &s in mono {
        let clamped = s.clamp(-1.0, 1.0);
        stereo.push(clamped);
        stereo.push(clamped);
    }
    if stereo.is_empty() {
        return silent_clip(1);
    }
    PcmClip {
        samples: Arc::new(stereo),
    }
}

fn smooth_envelope(idx: usize, total: usize, attack_ms: f32, release_ms: f32) -> f32 {
    let sr = SAMPLE_RATE as f32;
    let attack = (attack_ms * 0.001 * sr).max(1.0);
    let release = (release_ms * 0.001 * sr).max(1.0);
    let a = ((idx as f32) / attack).clamp(0.0, 1.0);
    let rem = total.saturating_sub(idx) as f32;
    let r = (rem / release).clamp(0.0, 1.0);
    a * r
}

fn synth_tone_burst(
    dur_ms: f32,
    freq0: f32,
    freq1: f32,
    partials: &[(f32, f32, f32)],
    amp: f32,
) -> PcmClip {
    let sr = SAMPLE_RATE as f32;
    let frames = ((dur_ms * 0.001 * sr).round() as usize).max(16);
    let mut mono = Vec::with_capacity(frames);
    let mut phase = 0.0_f32;
    for i in 0..frames {
        let u = i as f32 / frames as f32;
        let t = i as f32 / sr;
        let freq = freq0 + (freq1 - freq0) * u;
        phase = (phase + TAU * freq / sr) % TAU;
        let mut sum = 0.0_f32;
        for &(ratio, weight, decay) in partials {
            let p_env = (-decay * t).exp();
            sum += (phase * ratio).sin() * weight * p_env;
        }
        let env = smooth_envelope(i, frames, 2.0, (dur_ms * 0.25).max(4.0));
        mono.push((sum * amp * env).clamp(-0.95, 0.95));
    }
    mono_to_stereo_clip(&mono)
}

/// Applies room spatialization (`hearing(x, depth, hidden)`) and [`EffectiveAudioEnv`] gating
/// to interleaved stereo (or mono-fallback) PCM samples at `48 kHz`.
#[must_use]
pub fn spatialize_stereo_samples(
    stereo_samples: &[f32],
    x: f64,
    depth: f64,
    hidden: bool,
    env: &EffectiveAudioEnv,
) -> Vec<f32> {
    spatialize_stereo_samples_with_focus(stereo_samples, x, depth, hidden, env, true)
}

/// Like [`spatialize_stereo_samples`], allowing callers to pass `mute_in_focus`.
#[must_use]
pub fn spatialize_stereo_samples_with_focus(
    stereo_samples: &[f32],
    x: f64,
    depth: f64,
    hidden: bool,
    env: &EffectiveAudioEnv,
    mute_in_focus: bool,
) -> Vec<f32> {
    let scale = env.room_gain_scale(mute_in_focus);
    if scale <= 1e-6 || stereo_samples.is_empty() {
        return vec![0.0; stereo_samples.len()];
    }
    let h = hearing(x, depth, hidden);
    let gain = (h.gain as f32) * scale;
    let pan = (h.pan as f32).clamp(-1.0, 1.0);
    let l_gain = ((1.0 - pan) * 0.5).sqrt() * gain;
    let r_gain = ((1.0 + pan) * 0.5).sqrt() * gain;

    let dt = 1.0 / SAMPLE_RATE as f32;
    let cutoff = (h.lowpass_hz as f32).clamp(80.0, 20_000.0);
    let rc = 1.0 / (TAU * cutoff);
    let alpha = dt / (rc + dt);

    let mut lp_l = 0.0_f32;
    let mut lp_r = 0.0_f32;
    let mut out = Vec::with_capacity(stereo_samples.len());
    for pair in stereo_samples.chunks_exact(CHANNELS) {
        lp_l += alpha * (pair[0] - lp_l);
        lp_r += alpha * (pair[1] - lp_r);
        out.push((lp_l * l_gain).clamp(-1.0, 1.0));
        out.push((lp_r * r_gain).clamp(-1.0, 1.0));
    }
    if stereo_samples.len() % CHANNELS == 1 {
        let s = stereo_samples[stereo_samples.len() - 1];
        lp_l += alpha * (s - lp_l);
        out.push((lp_l * l_gain).clamp(-1.0, 1.0));
    }
    out
}

/// Spatializes a [`PcmClip`] using [`spatialize_stereo_samples`].
#[must_use]
pub fn spatialize_clip(
    clip: &PcmClip,
    x: f64,
    depth: f64,
    hidden: bool,
    env: &EffectiveAudioEnv,
) -> PcmClip {
    PcmClip {
        samples: Arc::new(spatialize_stereo_samples(
            &clip.samples,
            x,
            depth,
            hidden,
            env,
        )),
    }
}

/// Synthesizes a clean 48 kHz stereo [`PcmClip`] for a [`GrabSoundPack`] and [`SpatialSoundEvent`].
#[must_use]
pub fn synthesize_grab_sfx(pack: GrabSoundPack, event: SpatialSoundEvent) -> PcmClip {
    if pack == GrabSoundPack::Off {
        return silent_clip(16);
    }
    let effective = if pack == GrabSoundPack::Custom {
        GrabSoundPack::SoftClick
    } else {
        pack
    };
    let (f0, f1, dur) = match event {
        SpatialSoundEvent::Grab => (520.0, 680.0, 48.0),
        SpatialSoundEvent::Snap => (740.0, 880.0, 36.0),
        SpatialSoundEvent::Drop => (340.0, 180.0, 85.0),
        SpatialSoundEvent::Cancel => (460.0, 260.0, 75.0),
        SpatialSoundEvent::WallButton => (660.0, 660.0, 32.0),
        SpatialSoundEvent::LayoutRecall => (523.25, 783.99, 140.0),
        SpatialSoundEvent::MenuOpen => (440.0, 660.0, 65.0),
        SpatialSoundEvent::MenuHover => (880.0, 920.0, 24.0),
        SpatialSoundEvent::DwellTick => (600.0, 620.0, 20.0),
        SpatialSoundEvent::MenuSelect => (659.25, 987.77, 80.0),
    };
    match effective {
        GrabSoundPack::Off => silent_clip(16),
        GrabSoundPack::SoftClick | GrabSoundPack::Custom => {
            synth_tone_burst(dur, f0, f1, &[(1.0, 0.85, 28.0), (2.0, 0.25, 45.0)], 0.34)
        }
        GrabSoundPack::WoodTick => synth_tone_burst(
            dur * 1.15,
            f0 * 0.85,
            f1 * 0.82,
            &[(1.0, 0.8, 32.0), (2.756, 0.42, 55.0), (5.4, 0.14, 80.0)],
            0.36,
        ),
        GrabSoundPack::GlassChime => synth_tone_burst(
            dur * 1.8,
            f0 * 1.35,
            f1 * 1.35,
            &[(1.0, 0.75, 11.0), (2.0, 0.35, 18.0), (3.01, 0.18, 25.0)],
            0.32,
        ),
    }
}

/// Synthesizes an alternating `tick` (`tock == false`) or `tock` (`tock == true`) clock beat.
#[must_use]
pub fn synthesize_clock_tick(style: ClockTickStyle, tock: bool) -> PcmClip {
    let shift = if tock { 0.84 } else { 1.0 };
    match style {
        ClockTickStyle::Off => silent_clip(16),
        ClockTickStyle::QuartzClick | ClockTickStyle::CustomFile => synth_tone_burst(
            24.0,
            2100.0 * shift,
            1550.0 * shift,
            &[(1.0, 0.8, 95.0), (2.3, 0.35, 140.0)],
            0.22,
        ),
        ClockTickStyle::MechanicalEscapement => synth_tone_burst(
            36.0,
            1480.0 * shift,
            1180.0 * shift,
            &[(1.0, 0.7, 70.0), (1.92, 0.45, 95.0), (3.4, 0.25, 130.0)],
            0.25,
        ),
        ClockTickStyle::GrandfatherPendulum => synth_tone_burst(
            78.0,
            420.0 * shift,
            310.0 * shift,
            &[(1.0, 0.85, 28.0), (2.1, 0.35, 48.0)],
            0.30,
        ),
        ClockTickStyle::StudioWood => synth_tone_burst(
            44.0,
            960.0 * shift,
            820.0 * shift,
            &[(1.0, 0.8, 52.0), (2.756, 0.38, 85.0)],
            0.26,
        ),
        ClockTickStyle::SoftPulse => synth_tone_burst(
            42.0,
            520.0 * shift,
            480.0 * shift,
            &[(1.0, 0.9, 45.0)],
            0.16,
        ),
    }
}

/// Synthesizes a gentle minute-hand transition cue.
#[must_use]
pub fn synthesize_minute_cue(style: MinuteCueStyle) -> PcmClip {
    match style {
        MinuteCueStyle::Off => silent_clip(16),
        MinuteCueStyle::SoftClick | MinuteCueStyle::CustomFile => {
            synth_tone_burst(45.0, 880.0, 740.0, &[(1.0, 0.8, 40.0)], 0.22)
        }
        MinuteCueStyle::BrassDetent => synth_tone_burst(
            75.0,
            1120.0,
            980.0,
            &[(1.0, 0.7, 24.0), (2.42, 0.35, 38.0), (4.1, 0.15, 55.0)],
            0.25,
        ),
        MinuteCueStyle::SubtlePing => synth_tone_burst(
            130.0,
            1046.5,
            1046.5,
            &[(1.0, 0.8, 14.0), (2.0, 0.25, 22.0)],
            0.20,
        ),
    }
}

/// Synthesizes a rich multi-partial bell chime or Westminster melody at 48 kHz stereo.
#[must_use]
pub fn synthesize_chime_bell(style: ChimeBellStyle, toll_index: u8, total_tolls: u8) -> PcmClip {
    match style {
        ChimeBellStyle::Off => silent_clip(16),
        ChimeBellStyle::ChurchBell => synth_additive_bell(293.66, 1.25, 0.42, false),
        ChimeBellStyle::CathedralToll => synth_additive_bell(196.0, 1.55, 0.45, false),
        ChimeBellStyle::Westminster => synth_westminster(toll_index, total_tolls),
        ChimeBellStyle::GrandfatherChime => synth_tone_burst(
            1100.0,
            392.0,
            392.0,
            &[(1.0, 0.8, 2.5), (2.76, 0.35, 4.5), (5.40, 0.14, 7.0)],
            0.40,
        ),
        ChimeBellStyle::TempleBowl => synth_additive_bell(256.0, 1.65, 0.38, true),
        ChimeBellStyle::MinimalTone | ChimeBellStyle::CustomFile => synth_tone_burst(
            550.0,
            523.25,
            523.25,
            &[(1.0, 0.85, 5.0), (2.0, 0.25, 9.0)],
            0.34,
        ),
    }
}

fn synth_additive_bell(fundamental: f32, dur_secs: f32, amp: f32, bowl_beating: bool) -> PcmClip {
    let sr = SAMPLE_RATE as f32;
    let frames = ((dur_secs * sr).round() as usize).max(64);
    let partials: &[(f32, f32, f32)] = if bowl_beating {
        &[
            (1.0, 0.65, 1.4),
            (1.0085, 0.45, 1.5),
            (2.76, 0.32, 2.4),
            (2.774, 0.22, 2.6),
            (5.40, 0.10, 4.5),
        ]
    } else {
        &[
            (0.5, 0.35, 1.2),
            (1.0, 0.70, 1.8),
            (1.189, 0.42, 2.4),
            (1.498, 0.32, 3.0),
            (2.0, 0.45, 3.8),
            (2.996, 0.18, 6.0),
        ]
    };
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / sr;
        let mut sum = 0.0_f32;
        for &(ratio, weight, decay) in partials {
            sum += (TAU * fundamental * ratio * t).sin() * weight * (-decay * t).exp();
        }
        let env = smooth_envelope(i, frames, 4.0, 80.0);
        mono.push((sum * amp * env).clamp(-0.95, 0.95));
    }
    mono_to_stereo_clip(&mono)
}

fn synth_westminster(toll_index: u8, total_tolls: u8) -> PcmClip {
    // Authentic E-major Westminster notes: E4, F#4, G#4, B3.
    const E4: f32 = 329.63;
    const FS4: f32 = 369.99;
    const GS4: f32 = 415.30;
    const B3: f32 = 246.94;
    // Play the 4-note quarter phrase on the first strike (or single strike), and deep E3/E4 toll
    // on subsequent hour tolls.
    if toll_index > 1 || (total_tolls > 1 && toll_index == 1) {
        if toll_index == 1 {
            return synth_sequence(&[GS4, FS4, E4, B3], 0.32, 0.36);
        }
        return synth_additive_bell(164.81, 1.0, 0.42, false);
    }
    synth_sequence(&[E4, GS4, FS4, B3], 0.30, 0.34)
}

fn synth_sequence(notes: &[f32], note_secs: f32, amp: f32) -> PcmClip {
    let sr = SAMPLE_RATE as f32;
    let note_frames = ((note_secs * sr).round() as usize).max(32);
    let total_frames = note_frames * notes.len();
    let mut mono = vec![0.0_f32; total_frames];
    for (idx, &freq) in notes.iter().enumerate() {
        let start = idx * note_frames;
        let tail_frames = (note_frames * 2).min(total_frames - start);
        for i in 0..tail_frames {
            let t = i as f32 / sr;
            let s = (TAU * freq * t).sin() * 0.75 * (-4.5 * t).exp()
                + (TAU * freq * 2.0 * t).sin() * 0.25 * (-7.5 * t).exp();
            let env = smooth_envelope(i, tail_frames, 3.0, 40.0);
            mono[start + i] = (mono[start + i] + s * amp * env).clamp(-0.95, 0.95);
        }
    }
    mono_to_stereo_clip(&mono)
}

/// Synthesizes a soft timer final-10-second tick.
#[must_use]
pub fn synthesize_timer_tick() -> PcmClip {
    synth_tone_burst(32.0, 1280.0, 1020.0, &[(1.0, 0.85, 65.0)], 0.22)
}

/// Synthesizes a distinct timer completion chime (`is_break == false` ascending, `true` descending).
#[must_use]
pub fn synthesize_timer_complete(is_break: bool) -> PcmClip {
    let notes: &[f32] = if is_break {
        &[659.25, 523.25]
    } else {
        &[523.25, 659.25, 783.99]
    };
    synth_sequence(notes, 0.22, 0.34)
}

/// Resolves and returns the 48 kHz stereo clip for a [`PieceSoundEvent`], loading custom files
/// safely with duration cap and procedural fallback on error.
#[must_use]
pub fn resolve_piece_event_clip(
    tools: Option<&Tools>,
    cfg: &PieceAudioConfig,
    event: &PieceSoundEvent,
) -> PcmClip {
    match event {
        PieceSoundEvent::SecondTick { tock } => {
            let fallback = synthesize_clock_tick(cfg.tick_style, *tock);
            let custom = if *tock {
                cfg.custom_tock_path
                    .as_deref()
                    .or(cfg.custom_tick_path.as_deref())
            } else {
                cfg.custom_tick_path.as_deref()
            };
            if cfg.tick_style == ClockTickStyle::CustomFile {
                if let Some(p) = custom {
                    return load_custom_sfx(tools, Path::new(p), MAX_TICK_CUSTOM_SECS, fallback);
                }
            }
            fallback
        }
        PieceSoundEvent::MinuteDetent => {
            let fallback = synthesize_minute_cue(cfg.minute_cue);
            if cfg.minute_cue == MinuteCueStyle::CustomFile {
                if let Some(p) = cfg.custom_minute_path.as_deref() {
                    return load_custom_sfx(tools, Path::new(p), MAX_TICK_CUSTOM_SECS, fallback);
                }
            }
            fallback
        }
        PieceSoundEvent::ChimeStrike {
            bell,
            toll_index,
            total_tolls,
            ..
        } => {
            let fallback = synthesize_chime_bell(*bell, *toll_index, *total_tolls);
            if *bell == ChimeBellStyle::CustomFile {
                if let Some(p) = cfg.custom_chime_path.as_deref() {
                    return load_custom_sfx(tools, Path::new(p), MAX_CHIME_CUSTOM_SECS, fallback);
                }
            }
            fallback
        }
        PieceSoundEvent::TimerTick { .. } => synthesize_timer_tick(),
        PieceSoundEvent::TimerComplete { is_break } => synthesize_timer_complete(*is_break),
    }
}

/// Resolves the 48 kHz stereo clip for a [`SpatialSoundEvent`] under [`GrabConfig`].
#[must_use]
pub fn resolve_grab_event_clip(
    tools: Option<&Tools>,
    cfg: &GrabConfig,
    event: SpatialSoundEvent,
) -> PcmClip {
    let fallback = synthesize_grab_sfx(cfg.sound_pack, event);
    if cfg.sound_pack == GrabSoundPack::Custom {
        if let Some(p) = cfg.custom_sound_path(event) {
            return load_custom_sfx(tools, Path::new(p), MAX_TICK_CUSTOM_SECS, fallback);
        }
    }
    fallback
}

/// Safely loads a custom `.wav`/`.ogg`/`.mp3` sound file capped to `max_secs`, falling back cleanly
/// to `fallback` whenever the path is missing, unreadable, or invalid.
#[must_use]
pub fn load_custom_sfx(
    tools: Option<&Tools>,
    path: &Path,
    max_secs: f32,
    fallback: PcmClip,
) -> PcmClip {
    try_load_custom_sfx(tools, path, max_secs).unwrap_or(fallback)
}

/// Attempts to decode a custom sound file (`.wav` natively or any format via `ffmpeg`) and cap
/// its length to `max_secs` with a smooth fade-out.
pub fn try_load_custom_sfx(
    tools: Option<&Tools>,
    path: &Path,
    max_secs: f32,
) -> Result<PcmClip, String> {
    // A show names these files; one not on this computer is refused before anything (even a
    // check that it exists) touches it.
    crate::local_path::check_file(path)?;
    if path.as_os_str().is_empty() || !path.is_file() {
        return Err(format!("custom sound file not found: {}", path.display()));
    }
    let clip = if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
    {
        decode_wav_file(path).or_else(|_| match tools {
            Some(t) => decode_ffmpeg(t, path),
            None => Err("invalid wav header".to_string()),
        })?
    } else if let Some(t) = tools {
        decode_ffmpeg(t, path)?
    } else {
        return Err("ffmpeg tools unavailable for non-wav custom sound".to_string());
    };
    Ok(cap_clip_duration(clip, max_secs))
}

fn cap_clip_duration(clip: PcmClip, max_secs: f32) -> PcmClip {
    if !max_secs.is_finite() || max_secs <= 0.0 {
        return clip;
    }
    let max_frames = ((max_secs * SAMPLE_RATE as f32).round() as usize).max(16);
    if clip.frames() <= max_frames {
        return clip;
    }
    let mut trimmed = clip.samples[..max_frames * CHANNELS].to_vec();
    let fade_frames = ((0.015 * SAMPLE_RATE as f32).round() as usize).min(max_frames);
    let fade_start = max_frames - fade_frames;
    for f in 0..fade_frames {
        let g = 1.0 - (f as f32 / fade_frames.max(1) as f32);
        let idx = (fade_start + f) * CHANNELS;
        trimmed[idx] *= g;
        trimmed[idx + 1] *= g;
    }
    PcmClip {
        samples: Arc::new(trimmed),
    }
}

/// Decodes a 16-bit PCM or 32-bit float WAV (mono or stereo, any rate) to a [`PcmClip`] in this
/// process, so nothing waits for `ffmpeg`: the companion's speech is decoded this way.
///
/// # Errors
/// Returns a message when the file cannot be read or is not such a WAV.
pub fn decode_wav_file(path: &Path) -> Result<PcmClip, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read wav failed: {e}"))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }
    let mut pos = 12usize;
    let mut channels = 0u16;
    let mut rate = 0u32;
    let mut bits = 0u16;
    let mut format = 0u16;
    let mut data_slice: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(size).min(bytes.len());
        if id == b"fmt " && payload_end >= payload_start + 16 {
            let b = &bytes[payload_start..payload_end];
            format = u16::from_le_bytes([b[0], b[1]]);
            channels = u16::from_le_bytes([b[2], b[3]]);
            rate = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            bits = u16::from_le_bytes([b[14], b[15]]);
        } else if id == b"data" {
            data_slice = Some(&bytes[payload_start..payload_end]);
            break;
        }
        pos = payload_start.saturating_add(size + (size % 2));
    }
    let data = data_slice.ok_or_else(|| "missing wav data chunk".to_string())?;
    if rate == 0 || (channels != 1 && channels != 2) || (format != 1 && format != 3) {
        return Err("unsupported wav format".to_string());
    }
    let mut stereo_src = Vec::new();
    match (format, bits) {
        (1, 16) => {
            let step = usize::from(channels) * 2;
            for frame in data.chunks_exact(step) {
                let l = f32::from(i16::from_le_bytes([frame[0], frame[1]])) / 32768.0;
                let r = if channels == 2 {
                    f32::from(i16::from_le_bytes([frame[2], frame[3]])) / 32768.0
                } else {
                    l
                };
                stereo_src.push(l);
                stereo_src.push(r);
            }
        }
        (3, 32) => {
            let step = usize::from(channels) * 4;
            for frame in data.chunks_exact(step) {
                let l = f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
                let r = if channels == 2 {
                    f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]])
                } else {
                    l
                };
                stereo_src.push(l.clamp(-1.0, 1.0));
                stereo_src.push(r.clamp(-1.0, 1.0));
            }
        }
        _ => return Err("unsupported wav bit depth".to_string()),
    }
    if stereo_src.is_empty() {
        return Err("empty wav data".to_string());
    }
    if rate == SAMPLE_RATE {
        return Ok(PcmClip {
            samples: Arc::new(stereo_src),
        });
    }
    let src_frames = stereo_src.len() / CHANNELS;
    let dst_frames =
        ((src_frames as f64 * f64::from(SAMPLE_RATE) / f64::from(rate)).round() as usize).max(1);
    let mut resampled = Vec::with_capacity(dst_frames * CHANNELS);
    for i in 0..dst_frames {
        let pos_f = (i as f64) * f64::from(rate) / f64::from(SAMPLE_RATE);
        let idx0 = (pos_f.floor() as usize).min(src_frames - 1);
        let idx1 = (idx0 + 1).min(src_frames - 1);
        let frac = (pos_f - idx0 as f64) as f32;
        for ch in 0..CHANNELS {
            let a = stereo_src[idx0 * CHANNELS + ch];
            let b = stereo_src[idx1 * CHANNELS + ch];
            resampled.push(a + (b - a) * frac);
        }
    }
    Ok(PcmClip {
        samples: Arc::new(resampled),
    })
}

/// Live frame telemetry fed into [`GyroAudioSynth::render_block`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GyroAudioInput {
    /// Normalised wall aim position `[x, y]` in `0.0..=1.0`.
    pub aim_xy: [f64; 2],
    /// Controller angular sweep speed (normalised room units/sec or rad/sec).
    pub angular_speed: f64,
    /// True while the user holds trigger/aim active.
    pub trigger_held: bool,
    /// True while carrying a grabbed screen or widget.
    pub holding_grab: bool,
    /// Rising edge flag when crossing a wall edge or hoverable target boundary.
    pub boundary_crossed: bool,
    /// Controller seat index (`0..`) for multi-controller harmonic spacing.
    pub pad_index: usize,
}

impl Default for GyroAudioInput {
    fn default() -> Self {
        Self {
            aim_xy: [0.5, 0.5],
            angular_speed: 0.0,
            trigger_held: false,
            holding_grab: false,
            boundary_crossed: false,
            pad_index: 0,
        }
    }
}

/// Real-time 512-frame procedural spatial audio synthesizer tracking gyro pointer aim.
#[derive(Debug, Clone)]
pub struct GyroAudioSynth {
    phase_main: f32,
    phase_sub: f32,
    phase_lfo: f32,
    loop_cursor: usize,
    envelope: f32,
    cutoff_hz: f32,
    lp_state: [f32; 2],
    detent_env: f32,
    detent_phase: f32,
    custom_loop: Option<PcmClip>,
}

impl Default for GyroAudioSynth {
    fn default() -> Self {
        Self::new()
    }
}

impl GyroAudioSynth {
    /// Creates a silent [`GyroAudioSynth`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            phase_main: 0.0,
            phase_sub: 0.0,
            phase_lfo: 0.0,
            loop_cursor: 0,
            envelope: 0.0,
            cutoff_hz: 600.0,
            lp_state: [0.0; 2],
            detent_env: 0.0,
            detent_phase: 0.0,
            custom_loop: None,
        }
    }

    /// Resets oscillator phases and envelopes cleanly to silence.
    pub fn reset(&mut self) {
        self.envelope = 0.0;
        self.detent_env = 0.0;
        self.lp_state = [0.0; 2];
        self.loop_cursor = 0;
    }

    /// Installs or clears the loopable clip used when `style == GyroAudioStyle::CustomLoop`.
    pub fn set_custom_loop(&mut self, clip: Option<PcmClip>) {
        self.custom_loop = clip;
        self.loop_cursor = 0;
    }

    /// Current smoothed motion envelope (`0.0..=1.0`).
    #[must_use]
    pub fn current_envelope(&self) -> f32 {
        self.envelope
    }

    /// Renders one 512-frame (`BLOCK_FRAMES`) stereo `48 kHz` PCM block reacting to `input` with
    /// horizontal spatial panning baked in.
    pub fn render_block(
        &mut self,
        cfg: &GyroAudioConfig,
        input: &GyroAudioInput,
        env: &EffectiveAudioEnv,
    ) -> Vec<f32> {
        self.render_block_inner(cfg, input, *env, true)
    }

    /// Renders one 512-frame (`BLOCK_FRAMES`) stereo `48 kHz` PCM block without horizontal panning
    /// or distance attenuation so [`crate::audio::mixer::MixedAudioOut::start_placed_feed`] can
    /// apply room spatialization once.
    pub fn render_unpanned_block(
        &mut self,
        cfg: &GyroAudioConfig,
        input: &GyroAudioInput,
        env: &EffectiveAudioEnv,
    ) -> Vec<f32> {
        self.render_block_inner(cfg, input, *env, false)
    }

    fn render_block_inner(
        &mut self,
        cfg: &GyroAudioConfig,
        input: &GyroAudioInput,
        env: EffectiveAudioEnv,
        apply_spatial: bool,
    ) -> Vec<f32> {
        let clean = cfg.sanitised();
        let room_scale = env.room_gain_scale(true);
        if clean.style == GyroAudioStyle::Off || room_scale <= 1e-6 {
            self.envelope = 0.0;
            self.detent_env = 0.0;
            return vec![0.0; BLOCK_FRAMES * CHANNELS];
        }

        let speed = if input.angular_speed.is_finite() {
            input.angular_speed.abs()
        } else {
            0.0
        };
        let active_motion = input.trigger_held && speed >= GYRO_REST_SPEED_THRESHOLD;
        let shimmer_hold = input.holding_grab && clean.grab_shimmer;
        let target_env = if active_motion {
            ((speed as f32) * clean.sensitivity * 0.45).clamp(0.08, 1.0)
        } else if shimmer_hold {
            0.28
        } else {
            0.0
        };

        if input.boundary_crossed && clean.edge_detents && input.trigger_held {
            self.detent_env = 0.55;
            self.detent_phase = 0.0;
        }

        let sr = SAMPLE_RATE as f32;
        let block_secs = BLOCK_FRAMES as f32 / sr;
        let attack_step = block_secs / 0.05;
        let release_step = block_secs / GYRO_REST_FADE_SECS;

        let target_cutoff = (550.0 + target_env * 6500.0).clamp(400.0, 14_000.0);
        self.cutoff_hz += (target_cutoff - self.cutoff_hz) * 0.35;

        let seat_ratio = if clean.multi_pad_harmony {
            PAD_HARMONY_RATIOS[input.pad_index % PAD_HARMONY_RATIOS.len()]
        } else {
            1.0
        };
        let base_hz = style_base_hz(clean.style) * seat_ratio * (1.0 + 0.12 * target_env);

        let (l_gain, r_gain, lp_max) = if apply_spatial {
            let h = hearing(input.aim_xy[0], 0.0, false);
            let spatial_gain = (h.gain as f32) * clean.volume * room_scale;
            let pan = (h.pan as f32).clamp(-1.0, 1.0);
            (
                ((1.0 - pan) * 0.5).sqrt() * spatial_gain,
                ((1.0 + pan) * 0.5).sqrt() * spatial_gain,
                (h.lowpass_hz as f32).max(400.0),
            )
        } else {
            let g = std::f32::consts::FRAC_1_SQRT_2 * clean.volume * room_scale;
            (g, g, 14_000.0)
        };

        let mut out = Vec::with_capacity(BLOCK_FRAMES * CHANNELS);
        let env_step = if target_env > self.envelope {
            attack_step / BLOCK_FRAMES as f32
        } else {
            release_step / BLOCK_FRAMES as f32
        };

        let eff_cutoff = self.cutoff_hz.min(lp_max);
        let alpha = (1.0 / sr) / (1.0 / (TAU * eff_cutoff) + 1.0 / sr);

        for _ in 0..BLOCK_FRAMES {
            if target_env > self.envelope {
                self.envelope = (self.envelope + env_step).min(target_env);
            } else {
                self.envelope = (self.envelope - env_step).max(target_env);
            }

            let (raw_l, raw_r) = self.next_style_sample(clean.style, base_hz, shimmer_hold, sr);
            let mut detent = 0.0_f32;
            if self.detent_env > 1e-4 {
                self.detent_phase = (self.detent_phase + TAU * 1350.0 / sr) % TAU;
                detent = self.detent_phase.sin() * self.detent_env * 0.45;
                self.detent_env *= 0.994;
                if self.detent_env < 1e-4 {
                    self.detent_env = 0.0;
                }
            }

            self.lp_state[0] += alpha * (raw_l * self.envelope - self.lp_state[0]);
            self.lp_state[1] += alpha * (raw_r * self.envelope - self.lp_state[1]);

            let l = ((self.lp_state[0] + detent) * l_gain).clamp(-1.0, 1.0);
            let r = ((self.lp_state[1] + detent) * r_gain).clamp(-1.0, 1.0);
            out.push(l);
            out.push(r);
        }
        out
    }

    fn next_style_sample(
        &mut self,
        style: GyroAudioStyle,
        base_hz: f32,
        shimmer_hold: bool,
        sr: f32,
    ) -> (f32, f32) {
        self.phase_main = (self.phase_main + TAU * base_hz / sr) % TAU;
        self.phase_sub = (self.phase_sub + TAU * (base_hz * 1.5) / sr) % TAU;
        self.phase_lfo = (self.phase_lfo + TAU * 5.2 / sr) % TAU;
        let hold_lift = if shimmer_hold { 0.14 } else { 0.0 };
        match style {
            GyroAudioStyle::Off => (0.0, 0.0),
            GyroAudioStyle::AirShimmer => {
                let s = self.phase_main.sin() * 0.30
                    + (self.phase_main * 2.0).sin() * (0.16 + hold_lift)
                    + self.phase_sub.sin() * 0.12 * (0.5 + 0.5 * self.phase_lfo.sin());
                (s, s * 0.96 + self.phase_sub.cos() * 0.04)
            }
            GyroAudioStyle::LaserHum => {
                let s = self.phase_main.sin() * 0.35
                    + (self.phase_main * 2.0).sin() * 0.15
                    + (self.phase_main * 3.0).sin() * 0.08;
                (s, s)
            }
            GyroAudioStyle::GlassHarp => {
                let s = self.phase_main.sin() * 0.32
                    + (self.phase_main * 2.003).sin() * (0.20 + hold_lift);
                (s, s)
            }
            GyroAudioStyle::WaterRipple => {
                let mod_w = 0.6 + 0.4 * self.phase_lfo.sin();
                let s = (self.phase_main + 0.35 * self.phase_lfo.sin()).sin() * 0.32 * mod_w;
                (s, s)
            }
            GyroAudioStyle::SoftSynth => {
                let s = (self.phase_main.sin() * 0.30 + self.phase_sub.sin() * 0.18)
                    * (0.85 + 0.15 * self.phase_lfo.sin());
                (s, s)
            }
            GyroAudioStyle::CustomLoop => {
                if let Some(clip) = &self.custom_loop {
                    let frames = clip.frames();
                    if frames > 0 {
                        let idx = (self.loop_cursor % frames) * CHANNELS;
                        self.loop_cursor = (self.loop_cursor + 1) % frames;
                        return (clip.samples[idx], clip.samples[idx + 1]);
                    }
                }
                let s = self.phase_main.sin() * 0.25;
                (s, s)
            }
        }
    }
}

const fn style_base_hz(style: GyroAudioStyle) -> f32 {
    match style {
        GyroAudioStyle::Off => 0.0,
        GyroAudioStyle::AirShimmer => 392.0,
        GyroAudioStyle::LaserHum => 196.0,
        GyroAudioStyle::GlassHarp => 587.33,
        GyroAudioStyle::WaterRipple => 329.63,
        GyroAudioStyle::SoftSynth => 261.63,
        GyroAudioStyle::CustomLoop => 330.0,
    }
}

/// Generates a ~1.2 s L -> R spatial sweep [`PcmClip`] for the **"Play test sweep (L -> R)"** button.
#[must_use]
pub fn synthesize_test_sweep(cfg: &GyroAudioConfig, env: &EffectiveAudioEnv) -> PcmClip {
    let mut synth = GyroAudioSynth::new();
    let mut eff_cfg = cfg.sanitised();
    if eff_cfg.style == GyroAudioStyle::Off {
        eff_cfg.style = GyroAudioStyle::AirShimmer;
    }
    let blocks = 112usize; // ~1.19 s at 48 kHz / 512
    let mut samples = Vec::with_capacity(blocks * BLOCK_FRAMES * CHANNELS);
    for b in 0..blocks {
        let u = b as f64 / (blocks - 1) as f64;
        let bell_speed = (u * f64::from(PI)).sin() * 2.2 + 0.2;
        let input = GyroAudioInput {
            aim_xy: [u, 0.5],
            angular_speed: bell_speed,
            trigger_held: b + 6 < blocks,
            holding_grab: false,
            boundary_crossed: b == blocks / 2,
            pad_index: 0,
        };
        samples.extend(synth.render_block(&eff_cfg, &input, env));
    }
    PcmClip {
        samples: Arc::new(samples),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "spatial_sfx_tests.rs"]
mod tests;
