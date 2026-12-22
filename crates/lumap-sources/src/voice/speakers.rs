//! The speakers other than Windows: macOS and Linux, the silent one and the test one.

use super::{drain_rx, lock_unpoisoned, write_test_wav, Speaker, SpeechOutput};
use crate::live_input::os::posix_speech_commands;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// macOS / Linux speech synthesizer passing text solely on standard input (`say -f -` / `espeak --stdin`).
pub struct PosixSpeaker {
    cache_dir: PathBuf,
    tx: Sender<SpeechOutput>,
    rx: Receiver<SpeechOutput>,
    active_id: Arc<Mutex<u64>>,
}

impl std::fmt::Debug for PosixSpeaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PosixSpeaker")
            .field("cache_dir", &self.cache_dir)
            .finish_non_exhaustive()
    }
}

impl PosixSpeaker {
    /// Creates a POSIX speaker writing WAV files into `cache_dir`.
    #[must_use]
    pub fn new(cache_dir: PathBuf) -> Self {
        let (tx, rx) = channel();
        Self {
            cache_dir,
            tx,
            rx,
            active_id: Arc::new(Mutex::new(0)),
        }
    }
}

impl Speaker for PosixSpeaker {
    /// Returns at once: the folder is made and the speech program run on a thread of its own.
    fn say(&mut self, id: u64, text: &str) -> Result<(), String> {
        let dir = self.cache_dir.clone();
        let wav_path = self.cache_dir.join(format!("voice-{id}.wav"));
        *lock_unpoisoned(&self.active_id) = id;
        let (tx, active, owned) = (
            self.tx.clone(),
            Arc::clone(&self.active_id),
            text.to_string(),
        );
        std::thread::Builder::new()
            .name("lumap-posix-voice".into())
            .spawn(move || {
                let _doing = lumap_core::flight::thread(
                    "companion's voice",
                    "waiting for the speech program to say a line",
                );
                let mut ok = false;
                let commands = match std::fs::create_dir_all(&dir) {
                    Ok(()) => posix_speech_commands(&wav_path),
                    Err(e) => {
                        log::warn!("The voice folder {} could not be made: {e}", dir.display());
                        Vec::new()
                    }
                };
                for mut cmd in commands {
                    let Ok(mut child) = cmd.spawn() else { continue };
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(owned.as_bytes());
                    }
                    if child.wait().is_ok_and(|s| s.success()) && wav_path.is_file() {
                        ok = true;
                        break;
                    }
                }
                if *lock_unpoisoned(&active) == id {
                    let result = if ok {
                        Ok(wav_path)
                    } else {
                        Err("system speech synthesis unavailable".into())
                    };
                    let _ = tx.send(SpeechOutput { id, result });
                } else {
                    let _ = std::fs::remove_file(&wav_path);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn stop(&mut self) {
        *lock_unpoisoned(&self.active_id) = 0;
    }

    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        drain_rx(&self.rx)
    }
}

/// Inert speaker used when voice synthesis is disabled in headless test environments.
#[derive(Debug, Default)]
pub struct NoopSpeaker;

impl Speaker for NoopSpeaker {
    fn say(&mut self, _id: u64, _text: &str) -> Result<(), String> {
        Ok(())
    }
    fn stop(&mut self) {}
}

/// Shared inspection log for [`FakeSpeaker`] in unit tests.
#[derive(Debug, Default)]
pub struct FakeSpeakerLog {
    /// Every `(id, text)` submitted to `say`.
    pub spoken: Vec<(u64, String)>,
    /// Number of `start` calls.
    pub starts: usize,
    /// Number of `stop` calls.
    pub stops: usize,
    /// When true, generated WAV files contain all-zero silence (mouth stays shut).
    pub silent_wav: bool,
    /// When true, `say` emits an error output.
    pub fail_say: bool,
    /// Number of upcoming `start` calls that will return `Err`.
    pub fail_starts: usize,
    /// Simulates an exited/dead helper process when true.
    pub dead: bool,
}

/// Deterministic test [`Speaker`] writing real 16 kHz PCM WAV files to a temp directory.
#[derive(Debug)]
pub struct FakeSpeaker {
    cache_dir: PathBuf,
    /// Shared log inspected by tests.
    pub log: Arc<Mutex<FakeSpeakerLog>>,
    ready: Vec<SpeechOutput>,
}

impl FakeSpeaker {
    /// Creates a [`FakeSpeaker`] backed by `cache_dir` and shared `log`.
    #[must_use]
    pub fn new(cache_dir: PathBuf, log: Arc<Mutex<FakeSpeakerLog>>) -> Self {
        Self {
            cache_dir,
            log,
            ready: Vec::new(),
        }
    }
}

impl Speaker for FakeSpeaker {
    fn start(&mut self) -> Result<(), String> {
        let mut log = lock_unpoisoned(&self.log);
        log.starts += 1;
        if log.fail_starts > 0 {
            log.fail_starts -= 1;
            log.dead = true;
            return Err("fake speaker failed to start".into());
        }
        log.dead = false;
        Ok(())
    }

    fn say(&mut self, id: u64, text: &str) -> Result<(), String> {
        let mut log = lock_unpoisoned(&self.log);
        log.spoken.push((id, text.to_string()));
        let result = if log.fail_say {
            Err("fake wav write failed".into())
        } else {
            let path = self.cache_dir.join(format!("fake-voice-{id}.wav"));
            let frames = 8_000usize; // 0.5 s at 16 kHz
            let samples: Vec<i16> = if log.silent_wav {
                vec![0; frames]
            } else {
                (0..frames)
                    .map(|i| ((f64::from(i as u32) * 0.1).sin() * 14_000.0) as i16)
                    .collect()
            };
            write_test_wav(&path, 16_000, &samples)
                .map(|()| path)
                .map_err(|e| e.to_string())
        };
        self.ready.push(SpeechOutput { id, result });
        Ok(())
    }

    fn stop(&mut self) {
        lock_unpoisoned(&self.log).stops += 1;
        self.ready.clear();
    }

    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        std::mem::take(&mut self.ready)
    }

    fn is_alive(&mut self) -> bool {
        !lock_unpoisoned(&self.log).dead
    }
}
