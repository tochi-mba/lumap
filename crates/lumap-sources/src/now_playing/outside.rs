//! Outside-lumap audio hearing: combines the live [`SystemSound`] stream analyzed by
//! [`LiveEar`] with the [`MediaFeed`] metadata/meter fallback.
//!
//! When the real system audio stream is active, [`OutsideMeter`] reports real 16-band
//! spectrum levels, predicted beats, and a [`SongPlace`] once 8 beats agree. If an app
//! blocks loopback capture (`SoundState::Refused`) or produces silent loopback samples while
//! the system peak meter continues moving, it surfaces [`PROTECTED_STREAM_NOTICE`] and falls
//! back to the peak meter level.

use super::outside_level;
use crate::audio::live_ear::{LiveEar, LiveEarSnapshot};
use crate::bands::Bands;
use crate::live_input::now_playing::{MediaFeed, MediaReading, SystemMediaFeed};
use crate::live_input::system_sound::{self, SoundState, SystemSound};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Plain-English notice shown when an app prevents loopback capture of its audio.
pub const PROTECTED_STREAM_NOTICE: &str = "This app does not let its sound be heard";

/// Idle timeout before the shared outside-audio thread closes its stream.
const IDLE: Duration = Duration::from_mins(1);
/// How long a moving old meter with silent loopback samples triggers the protected-stream notice.
const PROTECTED_HOLD: Duration = Duration::from_millis(500);

/// Combined snapshot of audio played by other apps on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OutsideHearing {
    /// Loudness level (`0..=1`), or `None` when closed or speakers are muted.
    pub level: Option<f32>,
    /// Sixteen frequency bands (`40 Hz .. 12 kHz`) when live audio samples are heard.
    pub bands: Option<Bands>,
    /// Live beat, tempo, and spectrum analysis when [`LiveEar`] is hearing audio.
    pub live_ear: Option<LiveEarSnapshot>,
    /// `true` when the playing app blocks loopback capture while the system meter moves.
    pub protected_stream: bool,
}

impl OutsideHearing {
    /// Plain-English status notice when capture is blocked by a protected stream.
    #[must_use]
    pub const fn notice(&self) -> Option<&'static str> {
        if self.protected_stream {
            Some(PROTECTED_STREAM_NOTICE)
        } else {
            None
        }
    }
}

/// Detects protected streams whose loopback samples stay silent while the peak meter moves.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProtectedDetector {
    quiet_meter_since: Option<Instant>,
    protected: bool,
}

impl ProtectedDetector {
    /// Updates protected-stream detection at `now`.
    pub fn update(
        &mut self,
        state: SoundState,
        old_meter: Option<f32>,
        muted: bool,
        now: Instant,
    ) -> bool {
        if muted {
            self.quiet_meter_since = None;
            self.protected = false;
            return false;
        }
        match state {
            SoundState::Refused => {
                self.protected = true;
            }
            SoundState::Playing => {
                self.quiet_meter_since = None;
                self.protected = false;
            }
            SoundState::Silent => {
                if old_meter.is_some_and(|p| p > 0.03) {
                    let since = *self.quiet_meter_since.get_or_insert(now);
                    if now.saturating_duration_since(since) >= PROTECTED_HOLD {
                        self.protected = true;
                    }
                } else if old_meter.is_none_or(|p| p <= 0.01) {
                    self.quiet_meter_since = None;
                    self.protected = false;
                }
            }
            SoundState::NoDevice => {
                self.quiet_meter_since = None;
                self.protected = false;
            }
        }
        self.protected
    }
}

struct WorkerShared {
    snapshot: LiveEarSnapshot,
    state: SoundState,
    last_asked: Instant,
    running: bool,
}

fn worker_shared() -> &'static Mutex<WorkerShared> {
    static STATE: OnceLock<Mutex<WorkerShared>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(WorkerShared {
            snapshot: LiveEarSnapshot::default(),
            state: SoundState::Silent,
            last_asked: Instant::now(),
            running: false,
        })
    })
}

fn start_worker() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("lumap-outside-ear".into())
        .spawn(move || {
            let mut sound = system_sound::open();
            let mut ear = LiveEar::new(sound.sample_rate());
            let mut buf = Vec::with_capacity(2048);
            loop {
                let idle = worker_shared()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .last_asked
                    .elapsed()
                    > IDLE;
                if idle {
                    let mut g = worker_shared()
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    if g.last_asked.elapsed() > IDLE {
                        g.running = false;
                        g.state = SoundState::Silent;
                        g.snapshot = LiveEarSnapshot::default();
                        STARTED.store(false, Ordering::Release);
                        return;
                    }
                }
                let state = sound.read(&mut buf);
                if sound.sample_rate() != ear.sample_rate() {
                    ear.set_sample_rate(sound.sample_rate());
                }
                match state {
                    SoundState::Playing if !buf.is_empty() => ear.push(&buf),
                    SoundState::Playing => {}
                    SoundState::Silent | SoundState::NoDevice | SoundState::Refused => {
                        ear.note_silence(0.010);
                    }
                }
                let snap = ear.snapshot();
                {
                    let mut g = worker_shared()
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    g.state = state;
                    g.snapshot = snap;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
    if spawned.is_err() {
        let mut g = worker_shared()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        g.running = false;
        STARTED.store(false, Ordering::Release);
    }
}

/// Polls the shared background outside-audio ear, starting it if needed.
pub(crate) fn poll_shared_ear() -> (SoundState, LiveEarSnapshot) {
    let need_start = {
        let mut g = worker_shared()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        g.last_asked = Instant::now();
        let s = !g.running;
        g.running = true;
        s
    };
    if need_start {
        start_worker();
    }
    let g = worker_shared()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    (g.state, g.snapshot)
}

/// Latest 16-band spectrum from the shared background outside-audio ear while playing.
#[must_use]
pub fn shared_live_bands() -> Option<Bands> {
    let (state, snap) = poll_shared_ear();
    (state == SoundState::Playing && snap.bands.iter().any(|&v| v > 0.001)).then_some(snap.bands)
}

enum MeterMode {
    System,
    FeedOnly,
    InlineSound {
        sound: Box<dyn SystemSound>,
        ear: LiveEar,
        buf: Vec<f32>,
    },
}

/// Reads the computer's sound output for a show that reacts to music played in other apps
/// (see [`crate::SourceSet::listen_outside`]).
#[derive(Default)]
pub struct OutsideMeter {
    mode: Option<MeterMode>,
    feed: Option<Box<dyn MediaFeed>>,
    reading: MediaReading,
    has_reading: bool,
    protected: ProtectedDetector,
    last: OutsideHearing,
}

impl OutsideMeter {
    /// Opens the system audio ear and media meter (`on`) when closed, or closes them.
    pub fn set_open(&mut self, on: bool) {
        if !on {
            self.close();
        } else if self.mode.is_none() {
            self.mode = Some(MeterMode::System);
            self.feed = Some(Box::new(SystemMediaFeed::default()));
            self.has_reading = false;
            self.protected = ProtectedDetector::default();
            self.last = OutsideHearing::default();
        }
    }

    /// Opens it on a custom [`MediaFeed`] (legacy peak-only test mode).
    pub fn open_with(&mut self, feed: Box<dyn MediaFeed>) {
        self.mode = Some(MeterMode::FeedOnly);
        self.feed = Some(feed);
        self.reading = MediaReading::default();
        self.has_reading = false;
        self.protected = ProtectedDetector::default();
        self.last = OutsideHearing::default();
    }

    /// Opens it on a custom [`SystemSound`] driven synchronously through [`LiveEar`] (for tests).
    pub fn open_sound(&mut self, sound: Box<dyn SystemSound>) {
        let ear = LiveEar::new(sound.sample_rate());
        self.mode = Some(MeterMode::InlineSound {
            sound,
            ear,
            buf: Vec::with_capacity(2048),
        });
        self.feed = None;
        self.reading = MediaReading::default();
        self.has_reading = false;
        self.protected = ProtectedDetector::default();
        self.last = OutsideHearing::default();
    }

    /// Opens it on a custom [`SystemSound`] paired with a custom [`MediaFeed`] (for tests).
    pub fn open_sound_with_feed(&mut self, sound: Box<dyn SystemSound>, feed: Box<dyn MediaFeed>) {
        self.open_sound(sound);
        self.feed = Some(feed);
    }

    /// Closes it: nothing more is read or remembered.
    pub fn close(&mut self) {
        self.mode = None;
        self.feed = None;
        self.reading = MediaReading::default();
        self.has_reading = false;
        self.protected = ProtectedDetector::default();
        self.last = OutsideHearing::default();
    }

    /// True while it is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.mode.is_some()
    }

    /// Plain-English notice if a protected stream is blocking capture.
    #[must_use]
    pub const fn notice(&self) -> Option<&'static str> {
        self.last.notice()
    }

    /// Reads the latest loudness level (see [`outside_level`]); `None` while closed, before the
    /// first reading in feed-only mode, or while speakers are muted.
    pub fn read(&mut self) -> Option<f32> {
        self.read_detail().level
    }

    /// Reads the full [`OutsideHearing`] snapshot (level, real bands, predicted beat, notice).
    pub fn read_detail(&mut self) -> OutsideHearing {
        let Some(mode) = self.mode.as_mut() else {
            return OutsideHearing::default();
        };
        if let Some(feed) = self.feed.as_mut() {
            if let Some((_, reading)) = feed.latest(false) {
                self.reading = reading;
                self.has_reading = true;
            }
        }
        let muted = self.reading.volume.is_some_and(|v| v.muted);
        match mode {
            MeterMode::FeedOnly => {
                if self.has_reading {
                    self.last = OutsideHearing {
                        level: outside_level(&self.reading),
                        bands: None,
                        live_ear: None,
                        protected_stream: false,
                    };
                }
                self.last
            }
            MeterMode::System | MeterMode::InlineSound { .. } => {
                let (state, snap) = match mode {
                    MeterMode::System => poll_shared_ear(),
                    MeterMode::InlineSound { sound, ear, buf } => {
                        let st = sound.read(buf);
                        if sound.sample_rate() != ear.sample_rate() {
                            ear.set_sample_rate(sound.sample_rate());
                        }
                        match st {
                            SoundState::Playing if !buf.is_empty() => ear.push(buf),
                            SoundState::Playing => {}
                            SoundState::Silent | SoundState::NoDevice | SoundState::Refused => {
                                ear.note_silence(0.010);
                            }
                        }
                        (st, ear.snapshot())
                    }
                    MeterMode::FeedOnly => unreachable!(),
                };
                if muted {
                    self.protected.update(state, None, true, Instant::now());
                    self.last = OutsideHearing::default();
                    return self.last;
                }
                let meter_peak = self
                    .has_reading
                    .then(|| outside_level(&self.reading))
                    .flatten();
                let protected = self.protected.update(
                    state,
                    self.has_reading.then_some(self.reading.peak),
                    false,
                    Instant::now(),
                );
                if state == SoundState::Playing {
                    let has_bands = snap.bands.iter().any(|&v| v > 0.001);
                    self.last = OutsideHearing {
                        level: Some(snap.peak),
                        bands: has_bands.then_some(snap.bands),
                        live_ear: Some(snap),
                        protected_stream: false,
                    };
                } else if protected {
                    self.last = OutsideHearing {
                        level: meter_peak.or(Some(0.0)),
                        bands: None,
                        live_ear: None,
                        protected_stream: true,
                    };
                } else {
                    self.last = OutsideHearing {
                        level: meter_peak.or(Some(0.0)),
                        bands: None,
                        live_ear: None,
                        protected_stream: false,
                    };
                }
                self.last
            }
        }
    }
}

impl crate::SourceSet {
    /// Keeps the computer's sound meter open (`on`) for [`crate::SourceSet::hear_outside`].
    pub fn listen_outside(&mut self, on: bool) {
        self.outside.set_open(on);
    }

    /// Opens the meter [`crate::SourceSet::listen_outside`] keeps on `feed` instead of the
    /// system's.
    pub fn listen_outside_with(&mut self, feed: Box<dyn MediaFeed>) {
        self.outside.open_with(feed);
    }

    /// Opens the outside ear on `sound` instead of the system's audio output (for tests).
    pub fn listen_outside_sound(&mut self, sound: Box<dyn SystemSound>) {
        self.outside.open_sound(sound);
    }

    /// True while the meter [`crate::SourceSet::listen_outside`] keeps is open.
    #[must_use]
    pub const fn listens_outside(&self) -> bool {
        self.outside.is_open()
    }

    /// How loud the computer's sound output is.
    pub fn hear_outside(&mut self) -> Option<f32> {
        self.hear_outside_detail().level
    }

    /// Full outside audio reading (level, 16-band spectrum, predicted beat, protected notice).
    pub fn hear_outside_detail(&mut self) -> OutsideHearing {
        let mut h = self.outside.read_detail();
        if let Some(peak) = self.outside_peak() {
            h.level = Some(h.level.map_or(peak, |cur| cur.max(peak)));
        }
        h
    }

    /// Plain-English notice when a protected stream blocks outside audio capture.
    #[must_use]
    pub const fn outside_notice(&self) -> Option<&'static str> {
        self.outside.notice()
    }
}
