//! Stand-in encoders, for testing a recorder without ffmpeg.

use super::{lock, plain, Clip, Encoders, Halt, Killer, Sink, HALTED};
use crate::Frame;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One frame a [`FakeEncoders`] recording was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The part file it went to.
    pub out: PathBuf,
    /// Its size.
    pub size: (u32, u32),
    /// Its top-left pixel.
    pub first: [u8; 4],
    /// The pixel at its centre.
    pub centre: [u8; 4],
}

/// One film a [`FakeEncoders`] was asked to lay sound under.
#[derive(Debug, Clone, PartialEq)]
pub struct Sounded {
    /// The silent film.
    pub film: PathBuf,
    /// What was to be heard in it.
    pub clips: Vec<Clip>,
    /// How long the film is, in seconds.
    pub seconds: f64,
    /// Where the film with sound was written.
    pub out: PathBuf,
}

/// One piece a [`FakeEncoders`] was asked to copy out of a film.
#[derive(Debug, Clone, PartialEq)]
pub struct Trimmed {
    /// The film it was copied from.
    pub film: PathBuf,
    /// Where in the film it starts, in seconds.
    pub from: f64,
    /// Where it ends.
    pub to: f64,
    /// Where the piece was written.
    pub out: PathBuf,
}

/// What a [`FakeEncoders`] adds to a film it lays sound under.
pub const FAKE_SOUND: &[u8] = b"+sound";

#[derive(Default)]
struct FakeState {
    sounded: Mutex<Vec<Sounded>>,
    sound_fails: AtomicBool,
    sound_stalls: AtomicBool,
    trims: Mutex<Vec<Trimmed>>,
    joins: Mutex<Vec<PathBuf>>,
    cut_fails: AtomicBool,
    cut_stalls: AtomicBool,
    written: Mutex<Vec<Written>>,
    starts: Mutex<Vec<PathBuf>>,
    refuse: AtomicUsize,
    start_stalls: AtomicBool,
    doomed: AtomicUsize,
    doomed_after: AtomicUsize,
    stalled: AtomicBool,
    kills: AtomicUsize,
    finished: AtomicUsize,
    tidy_fails: AtomicBool,
    lumas: Mutex<Option<Vec<f64>>>,
}

/// Stand-in encoders for tests: every frame is noted instead of encoded, the part file gets a
/// byte per frame, and a test can make recordings fail the ways real ones do.
#[derive(Clone, Default)]
pub struct FakeEncoders {
    state: Arc<FakeState>,
}

impl FakeEncoders {
    /// What reading the brightness of any film's pictures gives from now on; `None` (as
    /// at first) fails it.
    pub fn read_lumas(&self, lumas: Option<Vec<f64>>) {
        *lock(&self.state.lumas) = lumas;
    }

    /// Every frame written so far, in order, across all recordings.
    #[must_use]
    pub fn written(&self) -> Vec<Written> {
        lock(&self.state.written).clone()
    }

    /// How many frames have been written so far.
    #[must_use]
    pub fn frames(&self) -> usize {
        lock(&self.state.written).len()
    }

    /// The part file of every recording that was started, in order.
    #[must_use]
    pub fn starts(&self) -> Vec<PathBuf> {
        lock(&self.state.starts).clone()
    }

    /// The next `starts` recordings cannot start at all (no usable encoder).
    pub fn refuse(&self, starts: usize) {
        self.state.refuse.store(starts, Ordering::Release);
    }

    /// While set, starting a recording does not come back, as while an encoder is tried.
    pub fn start_stalls(&self, on: bool) {
        self.state.start_stalls.store(on, Ordering::Release);
    }

    /// The next `recordings` to start fail after `frames` frames, as if their disk were full.
    pub fn doom(&self, recordings: usize, frames: usize) {
        self.state.doomed_after.store(frames, Ordering::Release);
        self.state.doomed.store(recordings, Ordering::Release);
    }

    /// While set, writes block, as a pipe does when the encoder or its disk has stopped.
    pub fn stall(&self, on: bool) {
        self.state.stalled.store(on, Ordering::Release);
    }

    /// How many recordings were ended by force.
    #[must_use]
    pub fn kills(&self) -> usize {
        self.state.kills.load(Ordering::Acquire)
    }

    /// How many recordings were finished properly.
    #[must_use]
    pub fn finished(&self) -> usize {
        self.state.finished.load(Ordering::Acquire)
    }

    /// Whether [`Encoders::tidy`] fails from now on.
    pub fn tidy_fails(&self, on: bool) {
        self.state.tidy_fails.store(on, Ordering::Release);
    }

    /// Every film sound was laid under (or was to be), in order.
    #[must_use]
    pub fn sounded(&self) -> Vec<Sounded> {
        lock(&self.state.sounded).clone()
    }

    /// Whether [`Encoders::sound`] fails from now on, as on a full disk.
    pub fn sound_fails(&self, on: bool) {
        self.state.sound_fails.store(on, Ordering::Release);
    }

    /// While set, [`Encoders::sound`] does not come back until it is halted.
    pub fn sound_stalls(&self, on: bool) {
        self.state.sound_stalls.store(on, Ordering::Release);
    }

    /// Every piece copied out of a film so far, in order.
    #[must_use]
    pub fn trims(&self) -> Vec<Trimmed> {
        lock(&self.state.trims).clone()
    }

    /// The concat list of every join so far, in order.
    #[must_use]
    pub fn joins(&self) -> Vec<PathBuf> {
        lock(&self.state.joins).clone()
    }

    /// Whether [`Encoders::trim`] and [`Encoders::join`] fail from now on.
    pub fn cut_fails(&self, on: bool) {
        self.state.cut_fails.store(on, Ordering::Release);
    }

    /// While set, [`Encoders::trim`] does not come back until it is halted.
    pub fn cut_stalls(&self, on: bool) {
        self.state.cut_stalls.store(on, Ordering::Release);
    }
}

impl FakeEncoders {
    /// Waits out a stall and answers for a halt or a failure, as a cutting run would.
    fn cut_step(&self, halt: &Halt) -> Result<(), String> {
        while self.state.cut_stalls.load(Ordering::Acquire) && !halt.raised() {
            std::thread::sleep(Duration::from_millis(1));
        }
        if halt.raised() {
            return Err(HALTED.into());
        }
        if self.state.cut_fails.load(Ordering::Acquire) {
            return Err(plain("Error writing trailer: No space left on device"));
        }
        Ok(())
    }
}

struct FakeSink {
    state: Arc<FakeState>,
    out: PathBuf,
    file: std::fs::File,
    size: (u32, u32),
    frames: usize,
    /// Fails once it has this many frames.
    breaks_at: Option<usize>,
    killed: Arc<AtomicBool>,
}

impl Sink for FakeSink {
    fn write(&mut self, frame: &Frame) -> Result<(), String> {
        while self.state.stalled.load(Ordering::Acquire) && !self.killed.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.killed.load(Ordering::Acquire) {
            return Err("ffmpeg stopped taking pictures".into());
        }
        if self.breaks_at.is_some_and(|n| self.frames >= n) {
            return Err(plain(
                "av_interleaved_write_frame(): No space left on device",
            ));
        }
        if (frame.width, frame.height) != self.size {
            return Err(format!(
                "a {}x{} picture in a {}x{} recording",
                frame.width, frame.height, self.size.0, self.size.1
            ));
        }
        self.file.write_all(&[1]).map_err(|e| e.to_string())?;
        self.frames += 1;
        let centre = frame.pixel(i64::from(frame.width / 2), i64::from(frame.height / 2));
        lock(&self.state.written).push(Written {
            out: self.out.clone(),
            size: self.size,
            first: frame.pixel(0, 0),
            centre,
        });
        Ok(())
    }

    fn finish(self: Box<Self>, _patience: Duration) -> Result<(), String> {
        self.state.finished.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    fn killer(&self) -> Killer {
        let (state, killed) = (Arc::clone(&self.state), Arc::clone(&self.killed));
        Killer(Arc::new(move || {
            if !killed.swap(true, Ordering::AcqRel) {
                state.kills.fetch_add(1, Ordering::AcqRel);
            }
        }))
    }
}

impl Encoders for FakeEncoders {
    fn start(&self, size: (u32, u32), _title: &str, out: &Path) -> Result<Box<dyn Sink>, String> {
        while self.state.start_stalls.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let take = |n: &AtomicUsize| {
            n.fetch_update(Ordering::AcqRel, Ordering::Acquire, |v| v.checked_sub(1))
                .is_ok()
        };
        if take(&self.state.refuse) {
            return Err("this ffmpeg cannot write video: it has no H.264 or MPEG-4 encoder".into());
        }
        let file = std::fs::File::create(out).map_err(|e| plain(&e.to_string()))?;
        lock(&self.state.starts).push(out.to_path_buf());
        let breaks_at =
            take(&self.state.doomed).then(|| self.state.doomed_after.load(Ordering::Acquire));
        Ok(Box::new(FakeSink {
            state: Arc::clone(&self.state),
            out: out.to_path_buf(),
            file,
            size,
            frames: 0,
            breaks_at,
            killed: Arc::default(),
        }))
    }

    fn lumas(&self, film: &Path, _seconds: f64) -> Result<Vec<f64>, String> {
        if !film.is_file() {
            return Err(format!("{} is not there", film.display()));
        }
        lock(&self.state.lumas)
            .clone()
            .ok_or_else(|| "the fake reads no pictures".to_string())
    }

    fn tidy(&self, part: &Path, done: &Path) -> Result<(), String> {
        if self.state.tidy_fails.load(Ordering::Acquire) {
            return Err("moov atom not found".into());
        }
        std::fs::copy(part, done)
            .map(|_| ())
            .map_err(|e| plain(&e.to_string()))
    }

    /// The film with [`FAKE_SOUND`] after it.
    fn sound(
        &self,
        film: &Path,
        clips: &[Clip],
        seconds: f64,
        out: &Path,
        halt: &Halt,
    ) -> Result<(), String> {
        lock(&self.state.sounded).push(Sounded {
            film: film.to_path_buf(),
            clips: clips.to_vec(),
            seconds,
            out: out.to_path_buf(),
        });
        while self.state.sound_stalls.load(Ordering::Acquire) && !halt.raised() {
            std::thread::sleep(Duration::from_millis(1));
        }
        if halt.raised() {
            return Err(HALTED.into());
        }
        if self.state.sound_fails.load(Ordering::Acquire) {
            return Err(plain("Error writing trailer: No space left on device"));
        }
        let mut bytes = std::fs::read(film).map_err(|e| plain(&e.to_string()))?;
        bytes.extend_from_slice(FAKE_SOUND);
        std::fs::write(out, bytes).map_err(|e| plain(&e.to_string()))
    }

    /// A line naming the piece, in place of its pictures.
    fn trim(&self, film: &Path, from: f64, to: f64, out: &Path, halt: &Halt) -> Result<(), String> {
        lock(&self.state.trims).push(Trimmed {
            film: film.to_path_buf(),
            from,
            to,
            out: out.to_path_buf(),
        });
        self.cut_step(halt)?;
        if !film.is_file() {
            return Err(plain(&format!(
                "{}: No such file or directory",
                film.display()
            )));
        }
        let name = film.file_name().unwrap_or_default().to_string_lossy();
        let line = format!("{name} {from:.3}-{to:.3}\n");
        std::fs::write(out, line).map_err(|e| plain(&e.to_string()))
    }

    /// The listed files, one after the other.
    fn join(&self, list: &Path, out: &Path, halt: &Halt) -> Result<(), String> {
        lock(&self.state.joins).push(list.to_path_buf());
        self.cut_step(halt)?;
        let text = std::fs::read_to_string(list).map_err(|e| plain(&e.to_string()))?;
        let dir = list.parent().unwrap_or(Path::new("."));
        let mut bytes = Vec::new();
        for line in text.lines() {
            let Some(name) = line
                .strip_prefix("file '")
                .and_then(|rest| rest.strip_suffix('\''))
            else {
                continue;
            };
            let name = name.replace("'\\''", "'");
            let piece = std::fs::read(dir.join(name)).map_err(|e| plain(&e.to_string()))?;
            bytes.extend(piece);
        }
        std::fs::write(out, bytes).map_err(|e| plain(&e.to_string()))
    }
}
