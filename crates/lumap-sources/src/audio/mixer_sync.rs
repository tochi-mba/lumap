//! A/V sync soft-pause and underrun queries on [`super::MixerEngine`].

use super::{MixerEngine, FLOW_FRAMES, SAMPLE_RATE};

impl MixerEngine {
    /// Holds or resumes song `id` with a micro-fade of `fade_secs` (clamped to `5..=100 ms`).
    pub fn set_soft_paused(&mut self, id: u64, paused: bool, fade_secs: f64) -> bool {
        let Some(song) = self
            .channels
            .iter_mut()
            .find(|c| c.id == id && !c.finished)
            .and_then(|c| c.song.as_mut())
        else {
            return false;
        };
        let secs = if fade_secs.is_finite() {
            fade_secs.clamp(0.005, 0.1)
        } else {
            f64::from(FLOW_FRAMES) / f64::from(SAMPLE_RATE)
        };
        song.ramp_frames = (secs * f64::from(SAMPLE_RATE)).round().max(1.0) as f32;
        song.paused = paused;
        true
    }

    /// True when song `id` underrun its feed on the last rendered block while unpaused.
    #[must_use]
    pub fn is_buffering(&self, id: u64) -> bool {
        self.channels
            .iter()
            .find(|c| c.id == id && !c.finished)
            .and_then(|c| c.song.as_ref())
            .is_some_and(|s| !s.paused && s.underrun)
    }
}
