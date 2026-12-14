//! Now Playing live widget source: active track metadata, album art, harmonic spectrum
//! visualizer, track timeline progress, and master speaker volume rendered on the CPU with soft
//! projector-safe brightness capping.

pub mod plan;
mod render;
#[cfg(test)]
mod tests;

use crate::live_input::now_playing::{MediaFeed, MediaReading, SystemMediaFeed};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::project::{NowPlaying, SourceKind};
use render::AudioMotion;
use std::sync::Arc;

/// Short side pixel size matching `DeviceStatus`.
pub const SHORT_SIDE: u32 = 288;
const FPS: f64 = 24.0;

/// Computes panel pixel `(width, height)` for aspect ratio `wide`.
#[must_use]
pub fn size(wide: f32, short: u32) -> (u32, u32) {
    let w = if wide.is_finite() {
        wide.clamp(0.4, 4.0)
    } else {
        1.5
    };
    let short = short.max(64);
    if w >= 1.0 {
        (((short as f32) * w).round().max(64.0) as u32, short)
    } else {
        (short, ((short as f32) / w).round().max(64.0) as u32)
    }
}

/// Live [`FrameSource`] for [`NowPlaying`].
pub struct NowPlayingSource {
    look: NowPlaying,
    feed: Box<dyn MediaFeed>,
    reading: MediaReading,
    seen: Option<u64>,
    audio_env: f32,
    levels: [f32; 18],
    last_tick: Option<i64>,
    font: Option<FontRef<'static>>,
    cache: render::DrawCache,
    drawn: Option<(i64, Arc<Frame>)>,
    /// True while it is being drawn (asked for frames since it last rested): only then is its
    /// reading fresh enough to tell the beat bus (see [`FrameSource::outside_peak`]).
    awake: bool,
}

impl NowPlayingSource {
    /// Creates a panel polling the active OS media session and volume.
    #[must_use]
    pub fn new(look: NowPlaying) -> Self {
        Self::with_feed(look, Box::new(SystemMediaFeed::default()))
    }

    /// Creates a panel backed by a custom [`MediaFeed`] (used in tests).
    #[must_use]
    pub fn with_feed(look: NowPlaying, feed: Box<dyn MediaFeed>) -> Self {
        Self {
            look,
            feed,
            reading: MediaReading::default(),
            seen: None,
            audio_env: 0.0,
            levels: [0.0; 18],
            last_tick: None,
            font: crate::banner::font(),
            cache: render::DrawCache::default(),
            drawn: None,
            awake: false,
        }
    }

    fn step_audio(&mut self, tick: i64) {
        if self.last_tick == Some(tick) {
            return;
        }
        self.last_tick = Some(tick);
        let raw = self.reading.peak.clamp(0.0, 1.0);
        let target = if raw > 0.004 {
            raw.powf(0.55).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if target > self.audio_env {
            self.audio_env = self.audio_env * 0.35 + target * 0.65;
        } else {
            self.audio_env *= 0.82;
        }
        if self.audio_env < 0.002 {
            self.audio_env = 0.0;
        }
        self.levels.copy_within(0..17, 1);
        self.levels[0] = self.audio_env;
    }
}

impl FrameSource for NowPlayingSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.awake = true;
        if let Some((gen, reading)) = self.feed.latest(self.look.show_art) {
            if self.seen != Some(gen) {
                self.seen = Some(gen);
                self.reading = reading;
                self.drawn = None;
            }
        }
        let tick = (t * FPS).floor() as i64;
        if let Some((at, frame)) = &self.drawn {
            if *at == tick {
                return Some(frame.clone());
            }
        }
        self.step_audio(tick);
        let motion = AudioMotion {
            env: self.audio_env,
            levels: self.levels,
        };
        let (w, h) = size(self.look.shape(), SHORT_SIDE);
        let mut rgba = Vec::new();
        render::draw_into(
            &mut self.cache,
            &mut rgba,
            &render::DrawInput {
                look: &self.look,
                reading: &self.reading,
                motion,
                t,
                font: self.font.as_ref(),
                width: w,
                height: h,
            },
        );
        let frame = Arc::new(Frame {
            width: w.max(64),
            height: h.max(64),
            rgba,
        });
        self.drawn = Some((tick, Arc::clone(&frame)));
        Some(frame)
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn rest(&mut self, _t: f64) {
        self.awake = false;
    }

    fn outside_peak(&self) -> Option<f32> {
        if !self.awake || self.reading.volume.is_some_and(|v| v.muted) {
            return None;
        }
        let peak = self.reading.peak;
        Some(if peak.is_finite() {
            peak.clamp(0.0, 1.0)
        } else {
            0.0
        })
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::NowPlaying(look) = kind {
            if *look != self.look {
                self.look = look.clone();
                self.drawn = None;
            }
        }
    }
}
