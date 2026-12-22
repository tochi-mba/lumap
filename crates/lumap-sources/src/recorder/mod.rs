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
//! Other cameras chosen to film the show film each take beside the show's camera, each into a
//! file of its own and on a thread of its own ([`angles`]), lined up with it afterwards.
//!
//! A recording is not part of the show: it is not saved with it, not in its cues and not
//! undone. Controllers start and stop it the way they fire a cue ([`Ask`]).

#[cfg(test)]
mod angle_tests;
pub mod angles;
pub mod beats;
pub mod card_film;
pub mod cut_music;
pub mod exposure;
pub mod files;
pub mod finish;
#[cfg(test)]
mod finish_tests;
pub mod montage;
pub mod multicam;
mod progress;
mod room;
pub mod sound;
#[cfg(test)]
mod sound_tests;
pub mod takes;
#[cfg(test)]
mod tests;
pub mod trouble;
mod writer;

pub use card_film::{CardTarget, PullStage};
pub use room::Room;
pub use sound::{Music, Sound};
pub use trouble::{Mark, Trouble};
pub use writer::{clock, Late, Outcome, Refused};

use crate::live_input::camera::CameraStream;
use crate::record::{Encoders, Ffmpeg, Halt, FPS};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use writer::{lock, Report, Shared, Writer};

/// How long after it was told to stop a recording may go on writing before its encoder is
/// ended by force: a disk that stopped answering leaves the writer stuck in a write.
const HANG: Duration = Duration::from_secs(15);
/// The recording goes on this long after it is asked to stop when nobody measured the
/// camera's lag: what the camera shows is what the wall showed a moment ago.
pub const TAIL: Duration = Duration::from_millis(2500);
/// A film that begins at least this long after its show says so: a camera that was ready takes
/// a moment too, and nobody misses that.
const LATE: Duration = Duration::from_secs(3);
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
            Self::NoCamera => "There is no camera. Connect one and choose it in Rig.",
            Self::NoFfmpeg => "lumap cannot find ffmpeg, which writes the video (Settings).",
        }
    }
}

/// What the panels show of the recorder.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // each says one thing of the recorder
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
    /// The other cameras whose films of the take are being written.
    pub angles: usize,
    /// The action camera card being pulled, or pulled last: its camera and where it stands.
    pub card: Option<(String, PullStage)>,
    /// What is wrong with the picture now: with the film's while one is made, else with the
    /// camera's while the go-live check holds it open.
    pub trouble: Option<Trouble>,
    /// A show is on that is to be recorded and is not yet: it starts by itself as soon as it
    /// can.
    pub wanted: bool,
    /// The camera is there and the film is being started: an encoder may be tried first.
    pub preparing: bool,
    /// The show's camera is a phone, which may have to be woken.
    pub phone: bool,
    /// The setlist has shows that are recorded by themselves.
    pub ticked: bool,
    /// Where the next film would go, while the check before a show is up.
    pub room: Option<Room>,
    /// Why a show that was to be recorded by itself was not, until somebody has read it.
    pub missed: Option<String>,
}

impl View {
    /// What a recording that was asked for and does not film yet waits for.
    pub fn waiting(&self) -> &'static str {
        if self.preparing {
            GETTING_READY
        } else if self.phone {
            WAKE_THE_PHONE
        } else {
            NO_PICTURE_YET
        }
    }

    /// True when going live may lead to a recording nobody pressed Record for.
    pub fn by_itself(&self) -> bool {
        self.every_show || self.ticked
    }

    /// True from the asking until the file is finished.
    pub fn active(&self) -> bool {
        self.phase != Phase::Off
    }

    /// True while the show's recording waits for a camera that is not there.
    pub fn waits(&self) -> bool {
        self.wanted && !self.active()
    }

    /// True when the pill says that something is wrong, not only that it records.
    pub fn warns(&self) -> bool {
        match self.phase {
            Phase::Off => self.waits() || self.missed.is_some(),
            Phase::Waiting => !self.preparing,
            Phase::Recording => self.trouble.is_some() || self.low_space.is_some(),
            Phase::Finishing => false,
        }
    }

    /// What is wrong and what helps, for the pill's tip and the card, while it warns.
    pub fn warning(&self) -> Option<&'static str> {
        match self.phase {
            Phase::Off if self.waits() => Some(NO_CAMERA_YET),
            Phase::Recording => self.trouble.map(Trouble::says).or_else(|| {
                self.low_space
                    .map(|_| "The disk is filling up. The recording stops before it is full.")
            }),
            _ => None,
        }
    }

    /// What the pill in the top bar and on the show-mode screen says, when there is one.
    pub fn pill(&self) -> Option<String> {
        match self.phase {
            Phase::Off if self.waits() => Some("REC waiting: no camera".into()),
            Phase::Off => self.missed.is_some().then(|| "Show not recorded".into()),
            Phase::Waiting if self.preparing => Some("REC getting ready".into()),
            Phase::Waiting => Some("REC waiting for the camera".into()),
            Phase::Recording => {
                let time = clock(self.seconds);
                Some(match (self.trouble, self.low_space) {
                    (Some(trouble), _) => format!("REC {time}, {}", trouble.pill()),
                    (None, Some(_)) => format!("REC {time}, disk filling up"),
                    (None, None) => format!("REC {time}"),
                })
            }
            Phase::Finishing if self.sounding => Some("REC adding the music".into()),
            Phase::Finishing => Some("REC finishing".into()),
        }
    }
}

/// Said while a recording waits for a phone.
pub const WAKE_THE_PHONE: &str = "Wake your phone and open its camera app";
/// Said while a film is being started.
pub const GETTING_READY: &str = "Getting ready to record...";
/// Said while a recording waits for any other camera.
pub const NO_PICTURE_YET: &str = "The camera has not sent a picture yet";

/// Said while a show that is to be recorded has no camera.
pub const NO_CAMERA_YET: &str =
    "The show is not being recorded: there is no camera. Connect one and the recording starts \
     by itself.";

/// A recording under way.
struct Job {
    by: By,
    /// When the show it films began, and what kept the film from beginning with it.
    since: Option<(Instant, Late)>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    /// When it stops, once asked to.
    stop_at: Option<Instant>,
    /// Its encoder was ended by force.
    killed: bool,
    /// How the filming ended, once it has and while the music is laid under the film.
    film: Option<Outcome>,
    /// The thread that finishes the take once its films are written (lays the music under
    /// them and keeps their syncs and beat maps beside them), and what gives the music up.
    finishing: Option<Finishing>,
    /// Where it goes, for the other cameras' films of the take.
    plan: files::Plan,
    /// The other cameras filming the take.
    angles: Vec<angles::AngleJob>,
    /// How many other cameras were asked to film it.
    wanted: usize,
    /// The projectors' sync flash: asked for at, then shown at.
    flash: Flash,
}

/// The thread that finishes a take whose films are written ([`finish::Finish::run`]).
struct Finishing {
    thread: JoinHandle<finish::Finished>,
    /// Gives the music up.
    halt: Halt,
    /// It lays music under a film (and is not only keeping the small files beside them).
    music: bool,
}

/// The projectors' sync flash at the start of a take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Flash {
    /// Not asked for.
    #[default]
    No,
    /// Asked for at this moment: shown once every camera films.
    Asked(Instant),
    /// Shown at this moment.
    Shown(Instant),
}

/// How long an asked-for sync flash waits for every camera to film before it is shown anyway.
pub const FLASH_WAIT: Duration = Duration::from_secs(5);

/// Records the show through the camera: one recording at a time.
pub struct Recorder {
    encoders: Arc<dyn Encoders>,
    job: Option<Job>,
    last: Option<Outcome>,
    /// The action camera card being pulled.
    card: Option<card_film::CardPull>,
    /// How the last card pull ended: its camera and its end.
    card_last: Option<(String, PullStage)>,
    /// The port action cameras' cards answer on.
    card_port: u16,
    /// Writes the small files kept beside a take's films, on the thread that finishes it.
    keep: finish::Keep,
    /// The folder the last film could not go to, until the app has heard of it.
    refused: Option<Refused>,
    /// Where the next film would go.
    look: room::Look,
    /// How far finishing the film is, once somebody asked.
    progress: Option<progress::Progress>,
}

/// How long a card pull waits for the camera at any one step.
const CARD_PATIENCE: Duration = Duration::from_secs(30);

impl Recorder {
    /// A recorder that writes with `encoders`.
    pub fn new(encoders: Arc<dyn Encoders>) -> Self {
        Self {
            encoders,
            job: None,
            last: None,
            card: None,
            card_last: None,
            card_port: crate::live_input::camera::actioncam::ACTIONCAM_GPSOCKET_PORT,
            keep: finish::on_disk(),
            refused: None,
            look: room::Look::default(),
            progress: None,
        }
    }

    /// This recorder with the small files beside a take's films written by `keep` (a test's
    /// stand-in for the disk).
    #[must_use]
    pub fn with_keep(mut self, keep: finish::Keep) -> Self {
        self.keep = keep;
        self
    }

    /// This recorder with action cameras' cards reached on `port` (a test's own card).
    #[must_use]
    pub fn with_card_port(mut self, port: u16) -> Self {
        self.card_port = port;
        self
    }

    /// The port action cameras' cards answer on.
    pub fn card_port(&self) -> u16 {
        self.card_port
    }

    /// Starts pulling the newest clip off an action camera's card into a take's folder, on a
    /// thread (see [`card_film::pull`]). Refused while a recording is under way (the pull stops
    /// the camera's live picture) and while another pull is.
    pub fn pull_card(&mut self, target: CardTarget) -> Result<(), String> {
        if self.job.is_some() {
            return Err("a recording is under way".into());
        }
        if self.card.is_some() {
            return Err("another card is being pulled".into());
        }
        let pull = card_film::CardPull::start(self.encoders(), target, CARD_PATIENCE)
            .map_err(|e| format!("lumap could not start a thread for it ({e})"))?;
        self.card_last = None;
        self.card = Some(pull);
        Ok(())
    }

    /// Looks after the card pull under way. Returns how it ended, once, when it has.
    pub fn poll_card(&mut self) -> Option<PullStage> {
        if !self.card.as_ref()?.over() {
            return None;
        }
        let pull = self.card.take()?;
        let stage = match pull.stage() {
            stage if stage.over() => stage,
            _ => PullStage::Failed("its thread stopped unexpectedly".into()),
        };
        self.card_last = Some((pull.camera.clone(), stage.clone()));
        Some(stage)
    }

    /// The card being pulled, or pulled last: its camera and where it stands.
    pub fn card(&self) -> Option<(String, PullStage)> {
        match &self.card {
            Some(pull) => Some((pull.camera.clone(), pull.stage())),
            None => self.card_last.clone(),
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
        self.job
            .as_ref()
            .and_then(|job| job.finishing.as_ref())
            .is_some_and(|f| f.music)
    }

    /// Gives up laying the music under the film (lumap is closing and has waited long
    /// enough): the silent film stays.
    pub fn give_up_sound(&self) {
        if let Some(f) = self.job.as_ref().and_then(|job| job.finishing.as_ref()) {
            f.halt.raise();
        }
    }

    /// The folder the film was to go to and could not, once per film.
    pub fn take_refused(&mut self) -> Option<Refused> {
        let theirs = self
            .job
            .as_ref()
            .and_then(|job| lock(&job.shared.report).refused.take());
        theirs.or_else(|| self.refused.take())
    }

    /// Where the next film would go, as the disk last answered. `plan` is asked for the plan and
    /// the size of the camera's picture when it is time to ask the disk again.
    pub fn room(
        &mut self,
        now: Instant,
        plan: impl FnOnce() -> (files::Plan, (u32, u32)),
    ) -> Option<Room> {
        self.look.ask(now, plan);
        self.look.room()
    }

    /// Forgets the room there was: the next question starts afresh.
    pub fn forget_room(&mut self) {
        self.look = room::Look::default();
    }

    /// How far finishing the film (or laying the music under it) is, in percent.
    pub fn progress(&mut self) -> u8 {
        let Some(job) = &self.job else {
            return 0;
        };
        let copies = match &job.film {
            None => {
                let file = lock(&job.shared.report).file.clone();
                let films = file.into_iter().map(|done| (files::part_of(&done), done));
                films.collect()
            }
            Some(film) => {
                let angles = film.angles.iter().map(|a| &a.file);
                let films = film.files.iter().chain(angles);
                films.map(|f| (f.clone(), files::sound_temp(f))).collect()
            }
        };
        self.progress
            .get_or_insert_with(progress::Progress::start)
            .of(copies)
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
        let kept = plan.clone();
        let writer = Writer::new(Arc::clone(&self.encoders), plan, Arc::clone(&shared));
        match writer::spawn(writer) {
            Ok(thread) => {
                self.job = Some(Job {
                    by,
                    since: None,
                    shared,
                    thread: Some(thread),
                    stop_at: None,
                    killed: false,
                    film: None,
                    finishing: None,
                    plan: kept,
                    angles: Vec::new(),
                    wanted: 0,
                    flash: Flash::No,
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

    /// The recording under way films a show that began at `began`: when its first picture comes
    /// much later, the film says how much of the show it missed, and that it was for `why`.
    pub fn show_began(&mut self, began: Instant, why: Late) {
        if let Some(job) = &mut self.job {
            job.since = Some((began, why));
        }
    }

    /// Whether the show's camera was checked and does not see what the projectors light, as it
    /// is known this frame.
    pub fn note_off_wall(&self, off: bool) {
        if let Some(job) = &self.job {
            job.shared.off_wall.store(off, Ordering::Relaxed);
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
        for angle in &job.angles {
            *lock(&angle.shared.stop_at) = Some(at);
        }
        true
    }

    /// Hands the other cameras chosen to film the take their streams as they are this frame
    /// (`None` while one is down), by name. A camera starts filming once the show's camera has
    /// claimed the take, into `<show> - take NN - <camera>.mp4` beside it; one that joins
    /// after the recording was told to stop does not.
    pub fn feed_angles(&mut self, streams: &[(String, Option<Arc<dyn CameraStream>>)]) {
        let Some(job) = &mut self.job else {
            return;
        };
        job.wanted = job.wanted.max(streams.len());
        let take = lock(&job.shared.report).file.clone().and_then(|file| {
            let name = file.file_name()?.to_string_lossy().into_owned();
            let (number, _) = takes::parse(&name, &files::clean_name(&job.plan.show))?;
            Some((file.parent()?.to_path_buf(), number))
        });
        for (camera, stream) in streams {
            if let Some(angle) = job.angles.iter().find(|a| a.camera == *camera) {
                lock(&angle.shared.stream).clone_from(stream);
                continue;
            }
            let Some((dir, number)) = &take else {
                continue;
            };
            if job.stop_at.is_some() || job.film.is_some() {
                continue;
            }
            let plan = files::Plan {
                folders: vec![dir.clone()],
                crop: None,
                ..job.plan.clone()
            };
            let shared = Arc::new(Shared::default());
            lock(&shared.stream).clone_from(stream);
            let writer = Writer::new(Arc::clone(&self.encoders), plan, Arc::clone(&shared))
                .for_angle(camera, *number);
            let thread = match writer::spawn(writer) {
                Ok(thread) => Some(thread),
                Err(e) => {
                    log::warn!("cannot start the recorder's thread for an extra camera: {e}");
                    lock(&shared.report).outcome = Some(Outcome {
                        problem: Some(format!("lumap could not start a thread for it ({e})")),
                        ..Outcome::default()
                    });
                    None
                }
            };
            job.angles.push(angles::AngleJob {
                camera: camera.clone(),
                shared,
                thread,
            });
        }
    }

    /// True once the show's camera and every other camera asked to film the take are filming.
    pub fn rolling(&self) -> bool {
        self.job.as_ref().is_some_and(|job| {
            lock(&job.shared.report).file.is_some()
                && job.angles.len() >= job.wanted
                && job.angles.iter().all(angles::AngleJob::rolling)
        })
    }

    /// Asks for the projectors' sync flash at the start of the take under way: it is shown
    /// once every camera films, or [`FLASH_WAIT`] after `now` (see [`Recorder::flash_due`]).
    pub fn ask_flash(&mut self, now: Instant) {
        if let Some(job) = &mut self.job {
            if job.flash == Flash::No {
                job.flash = Flash::Asked(now);
            }
        }
    }

    /// Takes back the sync flash when Blackout goes on at `now`, since nothing lights a
    /// blacked-out wall: one asked for and not shown is never shown, and one still on the wall
    /// (shown less than [`angles::FLASH`] ago) is cut short and the films are not lined up by
    /// it, as in a take with no flash. A flash already over is kept. True when there was one to
    /// take back.
    pub fn drop_flash(&mut self, now: Instant) -> bool {
        let Some(job) = &mut self.job else {
            return false;
        };
        let dropped = match job.flash {
            Flash::Asked(_) => true,
            Flash::Shown(at) => now.saturating_duration_since(at) < angles::FLASH,
            Flash::No => false,
        };
        if dropped {
            job.flash = Flash::No;
        }
        dropped
    }

    /// True, once, when the asked-for sync flash is to be shown now: the projectors show
    /// [`multicam::SYNC_FLASH_CODE`] for [`angles::FLASH`] from `now`, and the films are lined
    /// up by it when the take is over.
    pub fn flash_due(&mut self, now: Instant) -> bool {
        let rolling = self.rolling();
        let Some(job) = &mut self.job else {
            return false;
        };
        let Flash::Asked(at) = job.flash else {
            return false;
        };
        if job.stop_at.is_some() || job.film.is_some() {
            job.flash = Flash::No;
            return false;
        }
        let waited = now.saturating_duration_since(at) >= FLASH_WAIT;
        let filming = lock(&job.shared.report).file.is_some();
        if filming && (rolling || waited) {
            job.flash = Flash::Shown(now);
            return true;
        }
        false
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
            return self.finished_take();
        }
        let outcome = lock(&job.shared.report).outcome.clone();
        let ended = job.thread.as_ref().is_none_or(JoinHandle::is_finished);
        let main_over = outcome.is_some() || ended;
        if main_over && job.stop_at.is_none() {
            // The show's camera's film ended by itself: the other cameras' end with it.
            for angle in &job.angles {
                let mut stop = lock(&angle.shared.stop_at);
                if stop.is_none() {
                    *stop = Some(now);
                }
            }
        }
        if !main_over || !job.angles.iter().all(angles::AngleJob::ended) {
            // Still writing long after it was told to stop: its disk has stopped answering.
            // Ending the encoder frees the thread, and the file plays up to there.
            let hung = job.stop_at.is_some_and(|at| now >= at + HANG);
            if hung && !job.killed {
                job.killed = true;
                let shared =
                    std::iter::once(&job.shared).chain(job.angles.iter().map(|a| &a.shared));
                for shared in shared {
                    if let Some(killer) = lock(&shared.killer).as_ref() {
                        log::warn!("the recording does not finish: ending its encoder");
                        killer.kill();
                    }
                }
            }
            return None;
        }
        if let Some(thread) = job.thread.take() {
            let _ = thread.join();
        }
        // Read again now the writer is done: it may have said how it went between the first
        // read and finding its thread ended.
        let outcome = outcome.or_else(|| lock(&job.shared.report).outcome.clone());
        let mut outcome = outcome.unwrap_or_else(|| Outcome {
            problem: Some("the recorder stopped unexpectedly".into()),
            ..Outcome::default()
        });
        if job.killed {
            outcome.problem =
                Some("its disk stopped answering, so the last moments may be missing".into());
        }
        // The film is written, and the other cameras' films beside it, lined up with it.
        let (takes, syncs) = line_up(job, &mut outcome);
        // Music that sounded meanwhile goes under every film, on a thread.
        let mut music = music();
        // What this take's own flash measured is the best there is for its films.
        for (camera, lag) in &outcome.lags {
            match camera {
                None => music.lag = *lag,
                Some(name) => {
                    music.lags.retain(|(known, _)| known != name);
                    music.lags.push((name.clone(), *lag));
                }
            }
        }
        let work = sound::plan(&takes, &music, now);
        let beats = sound::beat_maps(&takes, &music, &work, now);
        let left = finish::Finish { syncs, beats, work };
        if left.is_empty() {
            return Some(self.ended(outcome, finish::Finished::default()));
        }
        if job.killed {
            // The disk that stopped answering is not written to again.
            let skipped = left.skipped();
            return Some(self.ended(outcome, skipped));
        }
        // Everything left touches the take's disk: the thread that finishes the take does it,
        // and this frame only asks how it went.
        let halt = Halt::default();
        let music = left.lays_music();
        let (encoders, keep, theirs) = (
            Arc::clone(&self.encoders),
            Arc::clone(&self.keep),
            halt.clone(),
        );
        let started = left.clone();
        let thread = std::thread::Builder::new()
            .name("lumap-record-finish".into())
            .spawn(move || left.run(&*encoders, &keep, &theirs));
        match thread {
            Ok(thread) => {
                job.finishing = Some(Finishing {
                    thread,
                    halt,
                    music,
                });
                job.film = Some(outcome);
                None
            }
            Err(e) => {
                log::warn!("cannot start the thread that finishes the take: {e}");
                let unstarted = started.unstarted(&e.to_string());
                Some(self.ended(outcome, unstarted))
            }
        }
    }

    /// The take's films are written and the thread that finishes it was started: how it ended,
    /// once that thread has.
    fn finished_take(&mut self) -> Option<Outcome> {
        let job = self.job.as_mut()?;
        if job
            .finishing
            .as_ref()
            .is_some_and(|f| !f.thread.is_finished())
        {
            return None;
        }
        let outcome = job.film.take()?;
        let finished = match job.finishing.take() {
            Some(f) => f.thread.join().unwrap_or_else(|_| finish::Finished {
                sound: if f.music {
                    Sound::Failed("the thread that adds it stopped unexpectedly".into())
                } else {
                    Sound::None
                },
                notes: vec![
                    "lumap may not have kept everything beside the films for a beat \
                             cut: the thread that keeps it stopped unexpectedly."
                        .into(),
                ],
            }),
            None => finish::Finished::default(),
        };
        Some(self.ended(outcome, finished))
    }

    /// The recording is over: how finishing its take went goes into what it says.
    fn ended(&mut self, mut outcome: Outcome, finished: finish::Finished) -> Outcome {
        self.progress = None;
        if let Some(job) = self.job.take() {
            outcome.of_show = job.since.is_some();
            self.refused = lock(&job.shared.report).refused.take();
        }
        outcome.sound = finished.sound;
        outcome.notes.extend(finished.notes);
        self.last = Some(outcome.clone());
        outcome
    }

    /// What the panels show.
    pub fn view(&self) -> View {
        let report = self
            .job
            .as_ref()
            .map(|job| {
                let report = lock(&job.shared.report);
                Report {
                    file: report.file.clone(),
                    frames: report.frames,
                    low_space: report.low_space,
                    trouble: report.trouble,
                    opening: report.opening,
                    ..Report::default()
                }
            })
            .unwrap_or_default();
        View {
            phase: self.phase(),
            trouble: report.trouble,
            wanted: false,
            preparing: report.opening,
            phone: false,
            ticked: false,
            room: None,
            missed: None,
            seconds: report.frames as f64 / f64::from(FPS),
            file: report.file,
            low_space: report.low_space,
            last: self.last.clone(),
            blocked: None,
            every_show: false,
            camera_ready: false,
            sounding: self.sounding(),
            card: self.card(),
            angles: self
                .job
                .as_ref()
                .map_or(0, |job| job.angles.iter().filter(|a| a.rolling()).count()),
        }
    }
}

/// Collects the other cameras' films of the take that is over into `outcome`, each lined up
/// with the show's camera's film. Returns every film written, with the times the music is laid
/// under it by, and the sync to keep beside each film when several filmed the take (kept by
/// the thread that finishes the take, never here: this runs on the frame loop).
fn line_up(
    job: &mut Job,
    outcome: &mut Outcome,
) -> (Vec<sound::Take>, Vec<(PathBuf, angles::Sync)>) {
    let (mut takes, main) = {
        let mut report = lock(&job.shared.report);
        (std::mem::take(&mut report.takes), report.first.take())
    };
    let shown = match job.flash {
        Flash::Shown(at) => Some(at),
        _ => None,
    };
    outcome.late = job.since.zip(main.as_ref()).and_then(|(since, film)| {
        let missed = film.0.saturating_duration_since(since.0);
        (missed >= LATE).then_some((missed.as_secs_f64(), since.1))
    });
    let own = main.as_ref().and_then(|film| angles::lag_of(film, shown));
    outcome.lags.extend(own.map(|lag| (None, lag)));
    for angle in &mut job.angles {
        let (film, theirs) = angle.collect();
        let films = std::mem::take(&mut lock(&angle.shared.report).takes);
        takes.extend(films.into_iter().map(|film| sound::Take {
            camera: Some(angle.camera.clone()),
            ..film
        }));
        if let Some(lag) = film.as_ref().and_then(|(_, f)| angles::lag_of(f, shown)) {
            outcome.lags.push((Some(angle.camera.clone()), lag));
        }
        match film {
            Some((file, first)) => {
                let wrong = theirs.troubles();
                if !wrong.is_empty() {
                    let camera = &angle.camera;
                    outcome.notes.push(format!("The film of {camera}:{wrong}"));
                }
                outcome.angles.push(angles::AngleFilm {
                    camera: angle.camera.clone(),
                    file,
                    sync: angles::sync_of(&first, main.as_ref(), shown),
                });
            }
            None => outcome.notes.push(match theirs.problem {
                Some(why) => format!("{} filmed nothing: {why}.", angle.camera),
                None => format!("{} sent no picture, so it filmed nothing.", angle.camera),
            }),
        }
    }
    let mut syncs = Vec::new();
    if let (false, Some(file), Some(first)) = (
        outcome.angles.is_empty(),
        outcome.files.first(),
        main.as_ref(),
    ) {
        let own = angles::sync_of(first, None, shown);
        syncs.push((file.clone(), own));
        syncs.extend(outcome.angles.iter().map(|a| (a.file.clone(), a.sync)));
    }
    (takes, syncs)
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
