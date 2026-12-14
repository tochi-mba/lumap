//! Recording the show through the camera.
//!
//! The show's camera films the wall into a video file beside the show. The camera is the one
//! everything else uses (scans, camera content, the vision worker): the recorder is handed its
//! stream each frame and never opens a second one. A thread of its own writes the film
//! (`writer`), so nothing a recording does can hold up a frame of the show, and the file is
//! one that plays however the recording ends ([`crate::record`]).
//!
//! The camera has no microphone lumap uses: when the film is written, the music the show played
//! meanwhile is laid under it ([`sound`]), on another thread, before the recording is finished.
//!
//! A recording is not part of the show: it is not saved with it, not in its cues and not
//! undone. Controllers start and stop it the way they fire a cue ([`Ask`]).

pub mod beats;
pub mod card_film;
pub mod cut_music;
pub mod files;
pub mod montage;
pub mod multicam;
pub mod sound;
#[cfg(test)]
mod sound_tests;
pub mod takes;
#[cfg(test)]
mod tests;
mod writer;

pub use sound::{Music, Sound};
pub use writer::{clock, Outcome};

use crate::live_input::camera::CameraStream;
use crate::record::{Encoders, Ffmpeg, Halt, FPS};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use writer::{lock, Shared, Writer};

/// How long after it was told to stop a recording may go on writing before its encoder is
/// ended by force: a disk that stopped answering leaves the writer stuck in a write.
const HANG: Duration = Duration::from_secs(15);
/// The recording goes on this long after it is asked to stop when nobody measured the
/// camera's lag: what the camera shows is what the wall showed a moment ago.
pub const TAIL: Duration = Duration::from_millis(2500);
/// The longest it goes on for a camera that lags.
pub const LONGEST_TAIL: Duration = Duration::from_secs(10);

/// How long to go on recording after a stop, for a camera measured `lag` behind: the lag and
/// a second more, so the end of the show is in the film.
pub fn tail(lag: Option<Duration>) -> Duration {
    lag.map_or(TAIL, |lag| (lag + Duration::from_secs(1)).min(LONGEST_TAIL))
}

/// What a controller, a key or a button asks of the recorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Start recording, if it is not.
    Start,
    /// Stop recording, if it is.
    Stop,
    /// Whichever applies.
    Toggle,
}

/// Who started a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// Someone asked: it runs until someone stops it.
    Hand,
    /// "Record every show": it started with the show and ends with it.
    Show,
}

/// What the recorder is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Nothing.
    #[default]
    Off,
    /// Asked to record; the camera has sent no picture of the room yet.
    Waiting,
    /// Recording.
    Recording,
    /// Told to stop: filming the last moments and finishing the file.
    Finishing,
}

/// Why no recording can start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// The list of cameras is still being read.
    Looking,
    /// No camera is connected or chosen.
    NoCamera,
    /// ffmpeg, which writes the video, was not found.
    NoFfmpeg,
}

impl Blocked {
    /// The reason, in a sentence.
    pub fn text(self) -> &'static str {
        match self {
            Self::Looking => "Still looking for cameras.",
            Self::NoCamera => "There is no camera. Connect one and choose it in Setup.",
            Self::NoFfmpeg => "lumap cannot find ffmpeg, which writes the video (Settings).",
        }
    }
}

/// What the panels show of the recorder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    /// What it is doing.
    pub phase: Phase,
    /// Seconds of film so far.
    pub seconds: f64,
    /// The file being written.
    pub file: Option<PathBuf>,
    /// Free bytes on the recording's disk, when that is getting low.
    pub low_space: Option<u64>,
    /// How the last recording ended.
    pub last: Option<Outcome>,
    /// Why no recording can start now, when none can.
    pub blocked: Option<Blocked>,
    /// "Record every show" is on.
    pub every_show: bool,
    /// The camera is sending a picture of the room (known while the recorder holds it open).
    pub camera_ready: bool,
    /// The film is written and the show's music is being laid under it.
    pub sounding: bool,
}

impl View {
    /// True from the asking until the file is finished.
    pub fn active(&self) -> bool {
        self.phase != Phase::Off
    }

    /// What the pill in the top bar and on the show-mode screen says, when there is one.
    pub fn pill(&self) -> Option<String> {
        match self.phase {
            Phase::Off => None,
            Phase::Waiting => Some("REC waiting for the camera".into()),
            Phase::Recording => Some(format!("REC {}", clock(self.seconds))),
            Phase::Finishing if self.sounding => Some("REC adding the music".into()),
            Phase::Finishing => Some("REC finishing".into()),
        }
    }
}

/// A recording under way.
struct Job {
    by: By,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    /// When it stops, once asked to.
    stop_at: Option<Instant>,
    /// Its encoder was ended by force.
    killed: bool,
    /// How the filming ended, once it has and while the music is laid under the film.
    film: Option<Outcome>,
    /// The thread that lays the music under the film, and what gives it up.
    sound: Option<(JoinHandle<Sound>, Halt)>,
    /// The beat map of each film that heard music, kept beside it when the recording ends.
    beats: Vec<(PathBuf, beats::BeatMap)>,
}

/// Records the show through the camera: one recording at a time.
pub struct Recorder {
    encoders: Arc<dyn Encoders>,
    job: Option<Job>,
    last: Option<Outcome>,
}

impl Recorder {
    /// A recorder that writes with `encoders`.
    pub fn new(encoders: Arc<dyn Encoders>) -> Self {
        Self {
            encoders,
            job: None,
            last: None,
        }
    }

    /// The real one: ffmpeg, found the way video finds it.
    pub fn platform() -> Self {
        Self::new(Arc::new(Ffmpeg::default()))
    }

    /// What it writes video files with: a beat cut of a take is made with the same.
    pub fn encoders(&self) -> Arc<dyn Encoders> {
        Arc::clone(&self.encoders)
    }

    /// What it is doing.
    pub fn phase(&self) -> Phase {
        match &self.job {
            None => Phase::Off,
            Some(job) if job.stop_at.is_some() || job.film.is_some() => Phase::Finishing,
            Some(job) if lock(&job.shared.report).file.is_some() => Phase::Recording,
            Some(_) => Phase::Waiting,
        }
    }

    /// True from the asking until the file is finished.
    pub fn active(&self) -> bool {
        self.job.is_some()
    }

    /// True while it wants the camera's pictures: until the last one is filmed.
    pub fn wants_camera(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.film.is_none())
    }

    /// True while the film is written and the show's music is being laid under it.
    pub fn sounding(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.film.is_some())
    }

    /// Gives up laying the music under the film (lumap is closing and has waited long
    /// enough): the silent film stays.
    pub fn give_up_sound(&self) {
        if let Some((_, halt)) = self.job.as_ref().and_then(|job| job.sound.as_ref()) {
            halt.raise();
        }
    }

    /// Who started the recording under way.
    pub fn by(&self) -> Option<By> {
        self.job.as_ref().map(|j| j.by)
    }

    /// How the last recording ended.
    pub fn last(&self) -> Option<&Outcome> {
        self.last.as_ref()
    }

    /// Starts a recording. False when one is under way, or when its thread cannot be started.
    pub fn start(&mut self, plan: files::Plan, by: By) -> bool {
        if self.job.is_some() {
            return false;
        }
        let shared = Arc::new(Shared::default());
        let writer = Writer::new(Arc::clone(&self.encoders), plan, Arc::clone(&shared));
        match writer::spawn(writer) {
            Ok(thread) => {
                self.job = Some(Job {
                    by,
                    shared,
                    thread: Some(thread),
                    stop_at: None,
                    killed: false,
                    film: None,
                    sound: None,
                    beats: Vec::new(),
                });
                true
            }
            Err(e) => {
                log::warn!("cannot start the recorder's thread: {e}");
                self.last = Some(Outcome {
                    problem: Some(format!("lumap could not start a thread for it ({e})")),
                    ..Outcome::default()
                });
                false
            }
        }
    }

    /// Tells the recording to stop `tail` from `now`. Asking again only ever brings the end
    /// nearer. False when nothing is recording.
    pub fn stop(&mut self, tail: Duration, now: Instant) -> bool {
        let Some(job) = &mut self.job else {
            return false;
        };
        let at = job.stop_at.map_or(now + tail, |was| was.min(now + tail));
        job.stop_at = Some(at);
        *lock(&job.shared.stop_at) = Some(at);
        true
    }

    /// Hands the recording the camera's stream as it is this frame (`None` while the camera is
    /// down).
    pub fn feed(&mut self, stream: Option<Arc<dyn CameraStream>>) {
        if let Some(job) = &self.job {
            *lock(&job.shared.stream) = stream;
        }
    }

    /// Looks after the recording under way. Returns how it ended, once, when it has.
    pub fn poll(&mut self, now: Instant) -> Option<Outcome> {
        self.poll_with(now, Music::default)
    }

    /// [`Recorder::poll`] for a show with music: `music` is asked once, when the film is
    /// written, for what was heard while it was. When that is anything, the recording goes on
    /// finishing while a thread lays it under the film.
    pub fn poll_with(&mut self, now: Instant, music: impl FnOnce() -> Music) -> Option<Outcome> {
        let job = self.job.as_mut()?;
        if job.film.is_some() {
            if job.sound.as_ref().is_some_and(|(t, _)| !t.is_finished()) {
                return None;
            }
            let mut outcome = job.film.take()?;
            outcome.sound = match job.sound.take() {
                Some((thread, _)) => thread.join().unwrap_or_else(|_| {
                    Sound::Failed("the thread that adds it stopped unexpectedly".into())
                }),
                None => Sound::None,
            };
            return Some(self.ended(outcome));
        }
        let outcome = lock(&job.shared.report).outcome.clone();
        let ended = job.thread.as_ref().is_none_or(JoinHandle::is_finished);
        if outcome.is_none() && !ended {
            // Still writing long after it was told to stop: its disk has stopped answering.
            // Ending the encoder frees the thread, and the file plays up to there.
            let hung = job.stop_at.is_some_and(|at| now >= at + HANG);
            if hung && !job.killed {
                job.killed = true;
                if let Some(killer) = lock(&job.shared.killer).as_ref() {
                    log::warn!("the recording does not finish: ending its encoder");
                    killer.kill();
                }
            }
            return None;
        }
        if let Some(thread) = job.thread.take() {
            let _ = thread.join();
        }
        let mut outcome = outcome.unwrap_or_else(|| Outcome {
            problem: Some("the recorder stopped unexpectedly".into()),
            ..Outcome::default()
        });
        if job.killed {
            outcome.problem =
                Some("its disk stopped answering, so the last moments may be missing".into());
        }
        // The film is written. Music that sounded meanwhile goes under it, on a thread.
        let takes = std::mem::take(&mut lock(&job.shared.report).takes);
        let music = music();
        let work = sound::plan(&takes, &music, now);
        job.beats = sound::beat_maps(&takes, &music, &work, now);
        if work.is_empty() {
            return Some(self.ended(outcome));
        }
        if job.killed {
            outcome.sound = Sound::Failed("its disk stopped answering".into());
            return Some(self.ended(outcome));
        }
        let halt = Halt::default();
        let (encoders, theirs) = (Arc::clone(&self.encoders), halt.clone());
        let thread = std::thread::Builder::new()
            .name("lumap-record-sound".into())
            .spawn(move || sound::lay(&*encoders, &work, &theirs));
        match thread {
            Ok(thread) => {
                job.sound = Some((thread, halt));
                job.film = Some(outcome);
                None
            }
            Err(e) => {
                log::warn!("cannot start the thread that adds the music: {e}");
                outcome.sound =
                    Sound::Failed(format!("lumap could not start a thread for it ({e})"));
                Some(self.ended(outcome))
            }
        }
    }

    /// The recording is over.
    fn ended(&mut self, outcome: Outcome) -> Outcome {
        if let Some(job) = self.job.take() {
            // Kept beside each film, so it can be cut to the music later.
            let sound = outcome.sound == Sound::Added;
            for (film, mut map) in job.beats {
                map.sound = sound;
                if let Err(e) = map.write(&film) {
                    log::warn!("cannot keep the beat map of {}: {e}", film.display());
                }
            }
        }
        self.last = Some(outcome.clone());
        outcome
    }

    /// What the panels show.
    pub fn view(&self) -> View {
        let (frames, file, low_space) = self.job.as_ref().map_or((0, None, None), |job| {
            let report = lock(&job.shared.report);
            (report.frames, report.file.clone(), report.low_space)
        });
        View {
            phase: self.phase(),
            seconds: frames as f64 / f64::from(FPS),
            file,
            low_space,
            last: self.last.clone(),
            blocked: None,
            every_show: false,
            camera_ready: false,
            sounding: self.sounding(),
        }
    }
}

impl Drop for Recorder {
    /// lumap is closing: the recording is told to stop now. Its thread and its encoder finish
    /// the file if they are given the time; if not, the file plays up to its last two seconds.
    /// Music that is still being laid under a film is given up, and the silent film stays.
    fn drop(&mut self) {
        self.stop(Duration::ZERO, Instant::now());
        self.give_up_sound();
    }
}
