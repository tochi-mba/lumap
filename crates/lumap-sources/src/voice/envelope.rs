//! The mouth: 20 ms loudness steps read from a synthesized WAV, and the test WAV writer.

use super::MOUTH_STEP_SECS;
use std::path::Path;

/// 20 ms RMS mouth-openness envelope extracted from a synthesized WAV file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MouthEnvelope {
    /// Duration of each step in seconds ([`MOUTH_STEP_SECS`]).
    pub step_secs: f64,
    /// Normalized mouth openness (`0.0..=1.0`) per 20 ms step.
    pub levels: Vec<f32>,
    /// Total audio duration in seconds.
    pub duration_secs: f64,
}

impl MouthEnvelope {
    /// Parses a RIFF/WAVE file and computes 20 ms RMS loudness steps (`0.0` in silence).
    pub fn from_wav_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err("not a RIFF/WAVE file".into());
        }
        let (mut pos, mut fmt, mut data_slice) = (12usize, None, None);
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let size = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            let body_start = pos + 8;
            let body_end = body_start.saturating_add(size).min(bytes.len());
            if id == b"fmt " && body_end - body_start >= 16 {
                let b = &bytes[body_start..body_end];
                fmt = Some((
                    u16::from_le_bytes([b[0], b[1]]),
                    u16::from_le_bytes([b[2], b[3]]),
                    u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
                    u16::from_le_bytes([b[14], b[15]]),
                ));
            } else if id == b"data" {
                data_slice = Some(&bytes[body_start..body_end]);
            }
            pos = body_start.saturating_add(size + (size & 1));
        }
        let (audio_fmt, channels, sample_rate, bits) =
            fmt.ok_or_else(|| "WAV missing fmt chunk".to_string())?;
        let data = data_slice.ok_or_else(|| "WAV missing data chunk".to_string())?;
        if channels == 0 || sample_rate == 0 {
            return Err("WAV has invalid channel or sample rate".into());
        }
        let mono = decode_pcm_mono(data, audio_fmt, channels as usize, bits)?;
        let step_frames = ((f64::from(sample_rate) * MOUTH_STEP_SECS).round() as usize).max(1);
        let levels = mono
            .chunks(step_frames)
            .map(|chunk| {
                let sum_sq: f64 = chunk.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
                let rms = (sum_sq / chunk.len() as f64).sqrt() as f32;
                if rms < 0.012 {
                    0.0
                } else {
                    (rms * 4.5).clamp(0.0, 1.0)
                }
            })
            .collect();
        Ok(Self {
            step_secs: MOUTH_STEP_SECS,
            levels,
            duration_secs: mono.len() as f64 / f64::from(sample_rate),
        })
    }

    /// Reads mouth openness (`0.0..=1.0`) at playback position `elapsed_secs`.
    #[must_use]
    pub fn level_at(&self, elapsed_secs: f64) -> f32 {
        if !elapsed_secs.is_finite() || elapsed_secs < 0.0 || self.levels.is_empty() {
            return 0.0;
        }
        let idx = (elapsed_secs / self.step_secs.max(0.001)).floor() as usize;
        self.levels.get(idx).copied().unwrap_or(0.0)
    }
}

fn decode_pcm_mono(
    data: &[u8],
    audio_fmt: u16,
    channels: usize,
    bits: u16,
) -> Result<Vec<f32>, String> {
    let bytes_per_sample = usize::from(bits / 8);
    if bytes_per_sample == 0 {
        return Err("unsupported WAV bit depth 0".into());
    }
    let frame_bytes = bytes_per_sample * channels;
    let mut out = Vec::with_capacity(data.len() / frame_bytes.max(1));
    for frame in data.chunks_exact(frame_bytes) {
        let mut acc = 0.0f32;
        for ch in 0..channels {
            let s = &frame[ch * bytes_per_sample..(ch + 1) * bytes_per_sample];
            let sample = match (audio_fmt, bits) {
                (1, 8) => (f32::from(s[0]) - 128.0) / 128.0,
                (1, 16) => f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0,
                (1, 24) => {
                    let sign = if s[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                    i32::from_le_bytes([s[0], s[1], s[2], sign]) as f32 / 8_388_608.0
                }
                (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
                (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                _ => return Err(format!("unsupported WAV format {audio_fmt} ({bits}-bit)")),
            };
            acc += sample;
        }
        out.push((acc / channels as f32).clamp(-1.0, 1.0));
    }
    Ok(out)
}

/// Writes a valid 16-bit mono PCM WAV file (used by [`FakeSpeaker`](super::FakeSpeaker) and tests).
pub fn write_test_wav(path: &Path, sample_rate: u32, samples: &[i16]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let data_len = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_len as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&36u32.saturating_add(data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    for v in [
        16u32,
        0x0001_0001,
        sample_rate,
        sample_rate * 2,
        0x0010_0002,
    ] {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, buf)
}
