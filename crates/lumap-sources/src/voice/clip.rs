//! One clip of the companion's voice: its WAV read, its mouth worked out and its sound started.
//!
//! The speech helper answers a line with a WAV file. Reading that file whole and starting it
//! (which, when lumap's mixer cannot open the sound card, spawns an `ffplay` process) used to
//! happen on the thread that ticks the player, which is the frame loop: a slow disk, a virus
//! scanner holding the file, or a process slow to start held up the picture.
//!
//! A player that starts lines aside ([`super::VoicePlayer::starting_aside`], as the system one
//! does) does that work on a thread of its own for each clip, the shape the mixer uses to decode
//! a clip (`audio/mixer_aside.rs`): the clip exists at once, the player calls it speaking, and it
//! sounds when the thread has read and started it. Until then the mouth stays shut (no level, no
//! length, no position: there are no samples to follow yet). The same thread waits for the clip
//! to end, then stops its sound and deletes its file, so neither ever holds up the caller either.
//! A clip that cannot be read or started is said in the log and skipped; one that is not
//! sounding after [`LATE`] is skipped too, because a line heard late is worse than one not heard.
//! Stopping or dropping a clip never waits for its thread: the thread sees it was let go and
//! plays nothing, or stops what it had just started.

use super::{lock_unpoisoned, MouthEnvelope};
use crate::audio::player::{AudioOut, Play, Voice};
use lumap_core::room_sound::Place;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Reads a whole WAV file the speech helper wrote (the system one is [`std::fs::read`]).
pub type ClipReader = Arc<dyn Fn(&Path) -> std::io::Result<Vec<u8>> + Send + Sync>;

/// A line that has not started sounding this long after it was ready to play is skipped.
pub const LATE: Duration = Duration::from_secs(10);

/// Where a clip's thread has got to, as the player sees it.
enum Stage {
    /// Being read and started.
    Reading,
    /// Sounding: the player has not taken it yet.
    Ready(Box<dyn Voice>, MouthEnvelope),
    /// The player has taken it.
    Taken,
    /// It could not be read or started.
    Failed,
    /// The player let it go: whatever the thread still makes is stopped and deleted.
    Cancelled,
}

type Slot = Arc<Mutex<Stage>>;

/// What starting one clip needs.
pub(super) struct ClipJob {
    pub(super) path: PathBuf,
    pub(super) out: Arc<dyn AudioOut>,
    pub(super) read: ClipReader,
}

/// What a clip is doing this frame.
pub(super) enum ClipNow {
    /// Still being read or started: silent, mouth shut.
    Loading,
    /// It started sounding this frame.
    Started,
    /// Sounding.
    Playing,
    /// It played out (`failed: false`), was skipped as late (`failed: false`), or could not be
    /// read or started (`failed: true`).
    Ended { failed: bool },
}

/// One line the player is saying.
pub(super) struct Clip {
    slot: Slot,
    voice: Option<Box<dyn Voice>>,
    envelope: Option<MouthEnvelope>,
    /// When it was handed over, then when it started sounding.
    since: Instant,
    wav_path: PathBuf,
    /// Hands the sound back to the clip's thread to be stopped there (`None`: started inline).
    ender: Option<Sender<Box<dyn Voice>>>,
}

impl Clip {
    /// Reads and starts the clip right here (`aside: false`) or on a thread of its own.
    pub(super) fn start(job: ClipJob, aside: bool) -> Self {
        let wav_path = job.path.clone();
        if !aside {
            let stage = match read_mouth(&job) {
                Some(envelope) => match start_voice(&job, &envelope) {
                    Some(voice) => Stage::Ready(voice, envelope),
                    None => Stage::Failed,
                },
                None => Stage::Failed,
            };
            return Self::new(Arc::new(Mutex::new(stage)), wav_path, None);
        }
        let slot: Slot = Arc::new(Mutex::new(Stage::Reading));
        let (tx, rx) = channel();
        let thread_slot = Arc::clone(&slot);
        let spawned = std::thread::Builder::new()
            .name("lumap-voice-clip".into())
            .spawn(move || load(&job, &thread_slot, &rx));
        if let Err(e) = spawned {
            log::warn!("A line of the companion's voice was skipped: no thread for it ({e}).");
            *lock_unpoisoned(&slot) = Stage::Failed;
            return Self::new(slot, wav_path, None);
        }
        Self::new(slot, wav_path, Some(tx))
    }

    fn new(slot: Slot, wav_path: PathBuf, ender: Option<Sender<Box<dyn Voice>>>) -> Self {
        Self {
            slot,
            voice: None,
            envelope: None,
            since: Instant::now(),
            wav_path,
            ender,
        }
    }

    /// Looks at the clip without waiting: takes its sound once it is ready (placing it at
    /// `place` behind `lowpass_hz`), and says when it has ended.
    pub(super) fn poll(&mut self, place: Place, lowpass_hz: f64) -> ClipNow {
        if let Some(voice) = &mut self.voice {
            return if voice.finished() {
                ClipNow::Ended { failed: false }
            } else {
                ClipNow::Playing
            };
        }
        let taken = {
            let mut stage = lock_unpoisoned(&self.slot);
            match std::mem::replace(&mut *stage, Stage::Taken) {
                Stage::Ready(voice, envelope) => Some((voice, envelope)),
                other => {
                    *stage = other;
                    None
                }
            }
        };
        if let Some((mut voice, envelope)) = taken {
            let _ = voice.set_place(place);
            let _ = voice.set_lowpass_hz(lowpass_hz);
            self.voice = Some(voice);
            self.envelope = Some(envelope);
            self.since = Instant::now();
            return ClipNow::Started;
        }
        if matches!(*lock_unpoisoned(&self.slot), Stage::Failed) {
            return ClipNow::Ended { failed: true };
        }
        if self.since.elapsed() >= LATE {
            log::warn!(
                "A line of the companion's voice was skipped: {} was not ready to play after {} s.",
                self.wav_path.display(),
                LATE.as_secs()
            );
            return ClipNow::Ended { failed: false };
        }
        ClipNow::Loading
    }

    /// The sound, once it plays.
    pub(super) fn voice_mut(&mut self) -> Option<&mut Box<dyn Voice>> {
        self.voice.as_mut()
    }

    /// How open the mouth is, the clip's length and how far into it the sound is, once it
    /// plays; `None` while it is still being read (the mouth stays shut).
    pub(super) fn mouth(&self) -> Option<(f32, f64, f64)> {
        let envelope = self.envelope.as_ref()?;
        let elapsed = self
            .voice
            .as_ref()
            .and_then(|v| v.position())
            .unwrap_or_else(|| self.since.elapsed().as_secs_f64());
        Some((envelope.level_at(elapsed), envelope.duration_secs, elapsed))
    }
}

impl Drop for Clip {
    /// Lets the clip go without waiting: its thread stops the sound and deletes the file.
    fn drop(&mut self) {
        let left = std::mem::replace(&mut *lock_unpoisoned(&self.slot), Stage::Cancelled);
        let voice = if let Stage::Ready(voice, _) = left {
            Some(voice)
        } else {
            self.voice.take()
        };
        if let Some(ender) = self.ender.take() {
            if let Some(voice) = voice {
                // The thread waits for it; only a thread that has gone refuses it.
                if let Err(back) = ender.send(voice) {
                    drop(back.0);
                }
            }
        } else {
            drop(voice);
            let _ = std::fs::remove_file(&self.wav_path);
        }
    }
}

/// Reads the clip and works out its mouth. `None` (said in the log, the file deleted) when it
/// cannot be read or is not a WAV.
fn read_mouth(job: &ClipJob) -> Option<MouthEnvelope> {
    let bytes = match (job.read)(&job.path) {
        Ok(bytes) => bytes,
        Err(e) => {
            log::warn!(
                "A line of the companion's voice was skipped: {} could not be read ({e}).",
                job.path.display()
            );
            let _ = std::fs::remove_file(&job.path);
            return None;
        }
    };
    match MouthEnvelope::from_wav_bytes(&bytes) {
        Ok(envelope) => Some(envelope),
        Err(e) => {
            log::warn!(
                "A line of the companion's voice was skipped: {} is not a sound lumap can read ({e}).",
                job.path.display()
            );
            let _ = std::fs::remove_file(&job.path);
            None
        }
    }
}

/// Starts the clip's sound. `None` (said in the log, the file deleted) when it cannot play.
fn start_voice(job: &ClipJob, envelope: &MouthEnvelope) -> Option<Box<dyn Voice>> {
    let play = Play {
        from: 0.0,
        end: envelope.duration_secs.max(0.05),
        fade_in: 0.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    };
    match job.out.start(&job.path, &play) {
        Ok(voice) => Some(voice),
        Err(e) => {
            log::warn!("A line of the companion's voice could not be played: {e}");
            let _ = std::fs::remove_file(&job.path);
            None
        }
    }
}

/// The clip's thread: reads and starts it unless the player let it go meanwhile, then waits
/// for the sound to come back, stops it and deletes the file.
fn load(job: &ClipJob, slot: &Slot, ended: &Receiver<Box<dyn Voice>>) {
    let cancelled = || matches!(*lock_unpoisoned(slot), Stage::Cancelled);
    let Some(envelope) = read_mouth(job) else {
        let mut stage = lock_unpoisoned(slot);
        if !matches!(*stage, Stage::Cancelled) {
            *stage = Stage::Failed;
        }
        return;
    };
    if cancelled() {
        let _ = std::fs::remove_file(&job.path);
        return;
    }
    let started = start_voice(job, &envelope);
    let refused = {
        let mut stage = lock_unpoisoned(slot);
        match started {
            Some(voice) if !matches!(*stage, Stage::Cancelled) => {
                *stage = Stage::Ready(voice, envelope);
                None
            }
            Some(voice) => Some(voice),
            None => {
                if !matches!(*stage, Stage::Cancelled) {
                    *stage = Stage::Failed;
                }
                return;
            }
        }
    };
    match refused {
        // Let go while it was starting: stopped at once, here.
        Some(voice) => drop(voice),
        // Waits for the player to let the sound go (or to go without it).
        None => drop(ended.recv()),
    }
    let _ = std::fs::remove_file(&job.path);
}

#[cfg(test)]
#[path = "clip_tests.rs"]
mod tests;
