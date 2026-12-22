//! The thread that writes a recording.
//!
//! It runs on its own clock and never on the app's: a slot of the film is due every thirtieth
//! of a second, and each slot gets the camera's newest picture, repeated when the camera had
//! nothing new. Nothing is queued, so memory stays flat however slow the encoder is, and
//! nothing the app does per frame touches the encoder's pipe, so a slow disk cannot hold up a
//! show. What falling behind costs is counted and said afterwards, not hidden.
//!
//! [`Writer::step`] does one round of that and says how long to sleep, with the time passed
//! in: the tests drive it with a clock of their own, and the thread is a loop around it.

use super::alive::Alive;
use super::exposure::Burn;
use super::files::{self, Plan, FLOOR, LOW};
use super::mark::FileMark;
use super::sound::{Sound, Take};
use super::trouble::{said, Mark, Seen, Trouble, Watch};
use crate::live_input::camera::CameraStream;
use crate::record::{fit, plain, Encoders, Killer, Sink, FPS, TRIAL_PATIENCE};
use crate::Frame;
use lumap_core::words::count;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// How often a recording that waits for its camera looks for a picture.
const LOOK: Duration = Duration::from_millis(20);
/// Slots written in one round when behind: repeats of one picture, which cost an encoder
/// little, so a short stall is made up within a second.
const BURST: u64 = 4;
/// Further behind than this (two seconds), the slots are given up, not made up: an encoder
/// that cannot keep pace would only fall further back, and the film would end up showing a
/// time long past.
const BEHIND: u64 = FPS as u64 * 2;
/// How long an encoder is given to finish its file.
const FINISH: Duration = Duration::from_secs(10);
/// How long starting an encoder may take: the first time, each one ffmpeg has is tried for up
/// to [`TRIAL_PATIENCE`], and one more of those for ffmpeg to list them.
const START: Duration = Duration::from_secs(TRIAL_PATIENCE.as_secs() * 5);
/// The free disk space is read once in this many slots (two seconds).
const SPACE_EVERY: u64 = FPS as u64 * 2;
/// How many slots at the start of a film keep their brightness (twenty seconds), where the
/// projectors' sync flash is looked for when several cameras film a take
/// ([`super::multicam::SYNC_FLASH_CODE`]).
pub(super) const FLASH_SLOTS: usize = FPS as usize * 20;

pub(super) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Minutes and seconds, for a message: `0:07`, `12:30`, `1:02:03`.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Why a film of a show begins later than the show did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Late {
    /// The camera was not there yet.
    Camera,
    /// The film before it was still being finished.
    LastFilm,
}

impl Late {
    /// The reason, as the end of a sentence.
    const fn why(self) -> &'static str {
        match self {
            Self::Camera => "the camera came late",
            Self::LastFilm => "the recording before it was still being finished",
        }
    }
}

/// How a recording ended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// The finished files, in order: one, or two when the recording had to move to another
    /// folder. Empty when nothing was recorded.
    pub files: Vec<PathBuf>,
    /// How much film there is, in seconds.
    pub seconds: f64,
    /// How much is missing because the computer could not keep up, in seconds.
    pub missing: f64,
    /// For how much of it the camera sent no picture of the room, in seconds.
    pub no_picture: f64,
    /// What was wrong with the picture, and where in the film.
    pub marks: Vec<Mark>,
    /// How many seconds of the show's beginning are not in it, and why, when that is worth a
    /// word.
    pub late: Option<(f64, Late)>,
    /// Why it ended, when it was not asked to.
    pub problem: Option<String>,
    /// What else happened on the way.
    pub notes: Vec<String>,
    /// Whether it has the show's music.
    pub sound: Sound,
    /// The other cameras' films of the take, each lined up with the show's camera's.
    pub angles: Vec<super::angles::AngleFilm>,
    /// How far a camera ran behind the projectors, where the sync flash showed it: by the name
    /// its film carries, `None` for the show's own.
    pub lags: Vec<(Option<String>, Duration)>,
}

impl Outcome {
    /// One line for the status bar and the log.
    pub fn summary(&self) -> String {
        let Some(last) = self.files.last() else {
            return match &self.problem {
                Some(why) => format!("Could not record: {why}."),
                None => "Nothing was recorded: the camera sent no picture.".into(),
            };
        };
        let name = last.file_name().map_or_else(
            || last.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let mut line = format!("Recorded {} to {name}", clock(self.seconds));
        if self.files.len() > 1 {
            let _ = write!(
                line,
                " and {files}",
                files = count(self.files.len() - 1, "more file")
            );
        }
        line.push('.');
        match self.angles.len() {
            0 => {}
            1 => line.push_str(" One more camera filmed it too."),
            n => {
                let _ = write!(line, " {n} more cameras filmed it too.");
            }
        }
        if let Some(why) = &self.problem {
            let _ = write!(line, " It stopped early: {why}.");
        }
        if let Some((seconds, why)) = self.late {
            let (long, why) = (clock(seconds), why.why());
            let _ = write!(line, " The first {long} of the show is not in it: {why}.");
        }
        line.push_str(&self.troubles());
        if self.missing >= 1.0 {
            let _ = write!(
                line,
                " {} is missing: the computer was too busy to keep up.",
                clock(self.missing)
            );
        }
        for note in &self.notes {
            line.push(' ');
            line.push_str(note);
        }
        self.add_sound(&mut line);
        line
    }

    /// What was wrong with the picture and where in the film, each in a sentence after a space.
    /// Empty for a good film.
    pub(super) fn troubles(&self) -> String {
        let mut line = String::new();
        for trouble in Trouble::ALL {
            let sentence = said(&self.marks, trouble).or_else(|| {
                // Many short gaps, none of them worth a place of its own.
                let gaps = trouble == Trouble::NoPicture && self.no_picture >= 1.0;
                let long = clock(self.no_picture);
                gaps.then(|| format!("The camera sent no picture for {long} of it."))
            });
            if let Some(sentence) = sentence {
                let _ = write!(line, " {sentence}");
            }
        }
        line
    }

    fn add_sound(&self, line: &mut String) {
        match &self.sound {
            Sound::None => {}
            Sound::Added => line.push_str(" The show's music is in it."),
            Sound::Failed(why) => {
                let _ = write!(
                    line,
                    " The music could not be added ({why}), so the video is silent."
                );
            }
        }
    }
}

/// What the writer says of itself while it runs.
#[derive(Debug, Clone, Default)]
pub(super) struct Report {
    /// The file being written, once there is one.
    pub file: Option<PathBuf>,
    /// Slots written so far.
    pub frames: u64,
    /// Free bytes on the recording's disk, when that is getting low.
    pub low_space: Option<u64>,
    /// What is wrong with the picture now.
    pub trouble: Option<Trouble>,
    /// How it ended, once it has.
    pub outcome: Option<Outcome>,
    /// How it would have ended now, with the file being written among its files under the name
    /// it is written under: what is said of a recording whose writer was given up.
    pub so_far: Outcome,
    /// The file being written, as a film that ends here.
    pub unfinished: Option<Take>,
    /// Every file it finished, with the times the music is laid under it by.
    pub takes: Vec<Take>,
    /// The first file it finished: when its first slot was due, and the brightness of its
    /// first [`FLASH_SLOTS`] slots, where a sync flash is looked for.
    pub first: Option<super::angles::First>,
}

/// What the app and the writer share.
#[derive(Default)]
pub(super) struct Shared {
    /// The camera's stream, handed over by the app every frame: a camera that was opened
    /// afresh is a new stream.
    pub stream: Mutex<Option<Arc<dyn CameraStream>>>,
    /// When to stop, once the recording was asked to: the camera's lag after the asking.
    pub stop_at: Mutex<Option<Instant>>,
    /// The camera was checked and does not see what the projectors light.
    pub off_wall: AtomicBool,
    /// What the writer says of itself.
    pub report: Mutex<Report>,
    /// Ends the encoder when the writer is stuck in it, and when that encoder was started.
    pub killer: Mutex<Option<(Instant, Killer)>>,
    /// The writer's signs of life.
    pub alive: Arc<Alive>,
}

/// The names a file is written and finished under.
struct Claimed {
    part: PathBuf,
    done: PathBuf,
    /// Says the part file is lumap's and is being written, until it is finished.
    mark: Option<FileMark>,
}

/// One file being written.
struct Roll {
    sink: Box<dyn Sink>,
    part: PathBuf,
    done: PathBuf,
    /// See [`Claimed::mark`].
    mark: Option<FileMark>,
    size: (u32, u32),
    /// When its first slot was due.
    t0: Instant,
    /// Slots gone by: written or given up.
    slots: u64,
    /// Slots given up: the slot each run of them began at, and how many.
    gaps: Vec<(u64, u64)>,
    /// The picture the next slot gets.
    held: Arc<Frame>,
    /// The stream and the frame count `held` came from.
    seen: (usize, u64),
    /// `held` is not a picture of the room, or there is no stream.
    dark: bool,
    /// The slot at which the free disk space was last read.
    space_at: u64,
    /// How bright `held` is (`0..=255`), while the first slots' brightness is kept.
    luma: f64,
    /// The brightness of each of the first [`FLASH_SLOTS`] slots.
    lumas: Vec<f64>,
}

impl Roll {
    /// The film as far as it is written, under the name it is written under.
    fn take(&self) -> Take {
        let per = f64::from(FPS);
        let given_up: u64 = self.gaps.iter().map(|(_, n)| n).sum();
        Take {
            file: self.part.clone(),
            camera: None,
            t0: self.t0,
            seconds: self.slots.saturating_sub(given_up) as f64 / per,
            gaps: self
                .gaps
                .iter()
                .map(|(at, n)| (*at as f64 / per, *n as f64 / per))
                .collect(),
        }
    }
}

/// Starting a file that took at least this long moves the start of the film's clock.
const SLOW_START: Duration = Duration::from_millis(100);

/// Writes one recording: waits for the camera's first picture, then fills the film's slots
/// until told to stop.
pub(super) struct Writer {
    encoders: Arc<dyn Encoders>,
    plan: Plan,
    shared: Arc<Shared>,
    roll: Option<Roll>,
    /// The next folder of the plan to try.
    folder: usize,
    /// The recording has already moved on to another folder once.
    moved: bool,
    files: Vec<PathBuf>,
    frames: u64,
    skipped: u64,
    dark: u64,
    /// What is wrong with the picture, from the film's first one on.
    watch: Option<Watch>,
    burn: Option<Burn>,
    trouble: Option<Trouble>,
    notes: Vec<String>,
    over: bool,
    clock: Arc<dyn Fn() -> Instant + Send + Sync>,
    /// The date and time that decides how long a leftover has lain untouched.
    pub(super) today: fn() -> SystemTime,
    /// For another camera's film of a take: its camera's name and the take's number, which the
    /// show's camera claimed (`<show> - take NN - <camera>.mp4`).
    angle: Option<(String, u32)>,
}

impl Writer {
    pub fn new(encoders: Arc<dyn Encoders>, plan: Plan, shared: Arc<Shared>) -> Self {
        Self::with_clock_inner(encoders, plan, shared, Arc::new(Instant::now))
    }

    #[cfg(test)]
    pub(super) fn with_clock(
        encoders: Arc<dyn Encoders>,
        plan: Plan,
        shared: Arc<Shared>,
        clock: Arc<dyn Fn() -> Instant + Send + Sync>,
    ) -> Self {
        Self::with_clock_inner(encoders, plan, shared, clock)
    }

    fn with_clock_inner(
        encoders: Arc<dyn Encoders>,
        plan: Plan,
        shared: Arc<Shared>,
        clock: Arc<dyn Fn() -> Instant + Send + Sync>,
    ) -> Self {
        Self {
            encoders,
            plan,
            shared,
            roll: None,
            folder: 0,
            moved: false,
            files: Vec::new(),
            frames: 0,
            skipped: 0,
            dark: 0,
            watch: None,
            burn: None,
            trouble: None,
            notes: Vec::new(),
            over: false,
            clock,
            today: SystemTime::now,
            angle: None,
        }
    }

    /// This writer films take `take` from the camera called `camera`, beside the show's
    /// camera's film of it, into the plan's first folder only.
    pub fn for_angle(mut self, camera: &str, take: u32) -> Self {
        self.angle = Some((camera.to_string(), take));
        self
    }

    /// One round at `now`. Returns how long to wait before the next, or `None` once the
    /// recording is over (its outcome is then in the shared report).
    pub fn step(&mut self, now: Instant) -> Option<Duration> {
        if self.over || self.shared.alive.given_up() {
            return None;
        }
        let stopping = lock(&self.shared.stop_at).is_some_and(|at| now >= at);
        let stream = lock(&self.shared.stream)
            .clone()
            .filter(|s| s.error().is_none());
        if self.roll.is_none() {
            if stopping {
                return self.end(None);
            }
            // The film starts with the first picture of the room: a phone that is still
            // connecting, or locked, sends a sign on black, and that is not the show.
            let first = stream
                .as_ref()
                .and_then(|s| s.full())
                .filter(|f| !lumap_core::feed::is_dead(f.width, f.height, &f.rgba));
            let Some(first) = first else {
                return Some(LOOK);
            };
            match self.open(&first, now) {
                Ok(roll) => {
                    self.roll = Some(roll);
                    self.publish();
                }
                Err(why) => return self.end(Some(why)),
            }
        }
        self.look(stream.as_ref(), now);
        if let Err(why) = self.fill(now) {
            return self.broke(why, now, stopping);
        }
        if stopping {
            self.close();
            return self.end(None);
        }
        if let Some(why) = self.space_left() {
            return self.broke(why, now, false);
        }
        self.publish();
        let roll = self.roll.as_ref()?;
        let next = roll.t0 + slot_time(roll.slots);
        Some(next.saturating_duration_since(now))
    }

    /// Takes the camera's newest picture, when there is a new one, and says what is wrong with
    /// what the film shows from here on.
    fn look(&mut self, stream: Option<&Arc<dyn CameraStream>>, now: Instant) {
        self.newest(stream, now);
        let Some(roll) = &self.roll else {
            return;
        };
        let burn = self.burn.get_or_insert_with(|| Burn::new(now));
        let seen = Seen {
            gone: stream.is_none(),
            dark: roll.dark && stream.is_some(),
            // A phone's own sign is white on black, and no wall.
            burnt: stream.is_some() && !roll.dark && burn.look(&roll.held, now),
            off_wall: self.shared.off_wall.load(Ordering::Relaxed),
        };
        let watch = self.watch.get_or_insert_with(|| Watch::new(now));
        self.trouble = watch.judge(seen, now, self.frames);
    }

    fn newest(&mut self, stream: Option<&Arc<dyn CameraStream>>, now: Instant) {
        let area = self.plan.crop;
        let Some(roll) = &mut self.roll else {
            return;
        };
        let Some(stream) = stream else {
            // The camera is down: the last picture is held, and the time is counted.
            roll.dark = true;
            return;
        };
        let seen = (
            Arc::as_ptr(stream).cast::<()>() as usize,
            stream.frames_seen(),
        );
        if seen == roll.seen {
            return;
        }
        let pictures = if seen.0 == roll.seen.0 {
            seen.1.saturating_sub(roll.seen.1).max(1)
        } else {
            1
        };
        roll.seen = seen;
        if let Some(frame) = stream.full() {
            roll.dark = lumap_core::feed::is_dead(frame.width, frame.height, &frame.rgba);
            let watch = self.watch.get_or_insert_with(|| Watch::new(now));
            watch.took(&frame, roll.dark, pictures, now, self.frames);
            roll.held = fitted(framed(frame, area), roll.size);
            if roll.lumas.len() < FLASH_SLOTS {
                roll.luma = luma(&roll.held);
            }
        }
    }

    /// Writes the slots that are due at `now`.
    fn fill(&mut self, now: Instant) -> Result<(), String> {
        let Some(roll) = &mut self.roll else {
            return Ok(());
        };
        let elapsed = now.saturating_duration_since(roll.t0).as_micros();
        let due_by_now = u64::try_from(elapsed * u128::from(FPS) / 1_000_000).unwrap_or(u64::MAX);
        let mut due = (due_by_now + 1).saturating_sub(roll.slots);
        if due > BEHIND {
            // Too far behind to make up: the film skips to now.
            let given_up = due - 1;
            roll.gaps.push((roll.slots, given_up));
            roll.slots += given_up;
            self.skipped += given_up;
            due = 1;
            // The brightness stays counted by slot: the skipped ones held the last picture.
            let keep = FLASH_SLOTS.saturating_sub(roll.lumas.len());
            let skipped = usize::try_from(given_up).unwrap_or(usize::MAX).min(keep);
            roll.lumas.extend(std::iter::repeat_n(roll.luma, skipped));
        }
        for _ in 0..due.min(BURST) {
            if self.shared.alive.given_up() {
                break;
            }
            roll.sink.write(&roll.held)?;
            roll.slots += 1;
            self.frames += 1;
            self.dark += u64::from(self.trouble == Some(Trouble::NoPicture));
            if roll.lumas.len() < FLASH_SLOTS {
                roll.lumas.push(roll.luma);
            }
        }
        Ok(())
    }

    /// Reads the free disk space every two seconds of film. Returns why the recording has to
    /// stop, when the disk is all but full.
    fn space_left(&mut self) -> Option<String> {
        let roll = self.roll.as_mut()?;
        if roll.slots < roll.space_at + SPACE_EVERY {
            return None;
        }
        roll.space_at = roll.slots;
        let free = (self.plan.space)(roll.part.parent()?)?;
        lock(&self.shared.report).low_space = (free < LOW).then_some(free);
        (free < FLOOR).then(|| "the disk is almost full".to_string())
    }

    /// Starts a file for a recording whose first picture is `first`, in the first folder of
    /// the plan that takes one.
    fn open(&mut self, first: &Arc<Frame>, now: Instant) -> Result<Roll, String> {
        let first = &framed(Arc::clone(first), self.plan.crop);
        let size = fit((first.width, first.height));
        let name = files::clean_name(&self.plan.show);
        let luma = luma(first);
        let mut why = String::from("there is no folder to record into");
        // Starting a file can take seconds (an encoder tried for the first time, an
        // interrupted recording finished first): the film's clock starts after that, or the
        // wait would count as film the computer was too busy to write.
        let began = (self.clock)();
        while let Some(dir) = self.plan.folders.get(self.folder).cloned() {
            if self.shared.alive.given_up() {
                return Err(files::GIVEN_UP.into());
            }
            self.folder += 1;
            match self.open_in(&dir, &name, size) {
                Ok((sink, Claimed { part, done, mark })) => {
                    log::info!("recording to {}", part.display());
                    *lock(&self.shared.killer) = Some(((self.clock)(), sink.killer()));
                    lock(&self.shared.report).file = Some(done.clone());
                    let open_elapsed = (self.clock)().saturating_duration_since(began);
                    return Ok(Roll {
                        sink,
                        part,
                        done,
                        mark,
                        size,
                        t0: now
                            + Some(open_elapsed)
                                .filter(|d| *d >= SLOW_START)
                                .unwrap_or_default(),
                        slots: 0,
                        gaps: Vec::new(),
                        held: fitted(Arc::clone(first), size),
                        seen: (0, 0),
                        dark: false,
                        space_at: 0,
                        luma,
                        lumas: Vec::new(),
                    });
                }
                Err(e) => {
                    log::warn!("cannot record into {}: {e}", dir.display());
                    why = format!("{e} ({})", dir.display());
                }
            }
        }
        Err(why)
    }

    /// Starts a file in `dir`: room on its disk, interrupted recordings finished, the next
    /// take claimed, the encoder running.
    fn open_in(
        &mut self,
        dir: &Path,
        name: &str,
        size: (u32, u32),
    ) -> Result<(Box<dyn Sink>, Claimed), String> {
        if (self.plan.space)(dir).is_some_and(|free| free < FLOOR) {
            return Err("the disk is almost full".into());
        }
        let alive = Arc::clone(&self.shared.alive);
        let left = files::leftovers(&*self.encoders, &alive, dir, (self.today)());
        if !alive.step() {
            return Err(files::GIVEN_UP.into());
        }
        // Said once a take: the other cameras' films go into the same folder.
        if self.angle.is_none() {
            self.notes.extend(left.note());
        }
        let claimed = match &self.angle {
            Some((camera, take)) => files::claim_angle(dir, &self.plan.show, *take, camera),
            None => files::claim(dir, name),
        };
        let (part, done) = claimed.map_err(|e| plain(&e.to_string()))?;
        // After the claim, which made the part file: a file that was there already is never
        // marked as lumap's.
        let mark = FileMark::put(&part);
        if !alive.step_for(START) {
            return Err(files::GIVEN_UP.into());
        }
        let started = self.encoders.start(size, &self.plan.show, &part);
        if !alive.step() {
            return Err(files::GIVEN_UP.into());
        }
        match started {
            Ok(sink) => Ok((sink, Claimed { part, done, mark })),
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                if let Some(mark) = mark {
                    mark.settle();
                }
                Err(e)
            }
        }
    }

    /// Finishes the file being written and keeps what there is of it. Given up while it does,
    /// it leaves the file, and the mark beside it, as they are.
    fn close(&mut self) {
        // Where the film is until it is finished, for a disk that stops answering meanwhile.
        self.publish();
        let Some(roll) = self.roll.take() else {
            return;
        };
        let alive = Arc::clone(&self.shared.alive);
        if !alive.step_for(FINISH) {
            return;
        }
        // After that sign: with no encoder to end, a writer that shows none is given up.
        *lock(&self.shared.killer) = None;
        let take = roll.take();
        if let Err(why) = roll.sink.finish(FINISH) {
            log::warn!("the encoder of {}: {why}", roll.part.display());
        }
        if !alive.step() {
            return;
        }
        let file = files::finish(&*self.encoders, &alive, &roll.part, &roll.done);
        if !alive.step() {
            return;
        }
        if let Some(mark) = roll.mark {
            mark.settle();
        }
        let Some(file) = file else {
            self.publish();
            return;
        };
        let mut report = lock(&self.shared.report);
        if report.first.is_none() {
            report.first = Some((roll.t0, roll.lumas));
        }
        report.takes.push(Take {
            file: file.clone(),
            ..take
        });
        drop(report);
        self.files.push(file);
        self.publish();
    }

    /// The file being written cannot go on (`why`): what there is of it is kept, and the
    /// recording goes on once in the next folder of the plan, when there is one and nobody
    /// asked it to stop.
    fn broke(&mut self, why: String, now: Instant, stopping: bool) -> Option<Duration> {
        let held = self.roll.as_ref().map(|r| Arc::clone(&r.held));
        self.close();
        if self.shared.alive.given_up() {
            return None;
        }
        let (Some(held), false, false) = (held, stopping, self.moved) else {
            return self.end(Some(why));
        };
        self.moved = true;
        match self.open(&held, now) {
            Ok(roll) => {
                let dir = roll
                    .part
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_default();
                self.notes
                    .push(format!("It went on in {} because {why}.", dir.display()));
                self.roll = Some(roll);
                self.publish();
                Some(Duration::ZERO)
            }
            Err(_) => self.end(Some(why)),
        }
    }

    fn publish(&self) {
        let (so_far, unfinished) = (self.so_far(), self.roll.as_ref().map(Roll::take));
        let mut report = lock(&self.shared.report);
        (report.frames, report.trouble) = (self.frames, self.trouble);
        (report.so_far, report.unfinished) = (so_far, unfinished);
    }

    /// The recording as it is now, the file being written among its files.
    fn so_far(&self) -> Outcome {
        let per = f64::from(FPS);
        let writing = self.roll.iter().map(|roll| roll.part.clone());
        Outcome {
            files: self.files.iter().cloned().chain(writing).collect(),
            seconds: self.frames as f64 / per,
            missing: self.skipped as f64 / per,
            no_picture: self.dark as f64 / per,
            notes: self.notes.clone(),
            ..Outcome::default()
        }
    }

    /// The recording is over: says how it went.
    fn end(&mut self, problem: Option<String>) -> Option<Duration> {
        self.over = true;
        if self.shared.alive.given_up() {
            // The recorder has said how it went.
            return None;
        }
        let outcome = Outcome {
            marks: self
                .watch
                .as_mut()
                .map_or_else(Vec::new, |watch| watch.finish(self.frames)),
            problem,
            ..self.so_far()
        };
        log::info!("{}", outcome.summary());
        let mut report = lock(&self.shared.report);
        (report.frames, report.trouble) = (self.frames, None);
        report.outcome = Some(outcome);
        None
    }
}

/// How bright a picture is, `0..=255`: the mean of its channels over a sample of its pixels
/// (one in eight, enough to tell a flash from the dark between), cheap enough for every new
/// picture the camera sends.
pub(super) fn luma(frame: &Frame) -> f64 {
    let (mut sum, mut count) = (0u64, 0u64);
    for px in frame.rgba.chunks_exact(4).step_by(8) {
        sum += u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2]);
        count += 3;
    }
    if count == 0 {
        0.0
    } else {
        sum as f64 / count as f64
    }
}

/// When slot `n` of a file is due, counted from its first.
fn slot_time(n: u64) -> Duration {
    Duration::from_micros(n.saturating_mul(1_000_000) / u64::from(FPS))
}

/// `frame` cut to the part of the picture recorded, when there is one.
fn framed(frame: Arc<Frame>, area: Option<[f64; 4]>) -> Arc<Frame> {
    match area {
        Some(area) => Arc::new(crate::record::crop::cut(&frame, area)),
        None => frame,
    }
}

/// `frame` at the recording's size: itself when it has that size, cut by the odd row or
/// column an even size leaves over, and otherwise scaled to fit with black around it (a camera
/// that came back at another size, or another camera).
pub(super) fn fitted(frame: Arc<Frame>, size: (u32, u32)) -> Arc<Frame> {
    let (w, h) = size;
    if (frame.width, frame.height) == size {
        return frame;
    }
    let mut out = Frame::solid(w, h, [0, 0, 0, 255]);
    let row = |y: u32, width: u32| (y * width * 4) as usize;
    if frame.width >= w && frame.height >= h && frame.width - w <= 1 && frame.height - h <= 1 {
        for y in 0..h {
            let (from, to) = (row(y, frame.width), row(y, w));
            let len = (w * 4) as usize;
            out.rgba[to..to + len].copy_from_slice(&frame.rgba[from..from + len]);
        }
        return Arc::new(out);
    }
    let (fw, fh) = (
        u64::from(frame.width.max(1)),
        u64::from(frame.height.max(1)),
    );
    let (sw, sh) = if fw * u64::from(h) >= fh * u64::from(w) {
        (
            w,
            u32::try_from(fh * u64::from(w) / fw)
                .unwrap_or(h)
                .clamp(1, h),
        )
    } else {
        (
            u32::try_from(fw * u64::from(h) / fh)
                .unwrap_or(w)
                .clamp(1, w),
            h,
        )
    };
    let Some(source) = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone())
    else {
        return Arc::new(out);
    };
    let scaled = image::imageops::resize(&source, sw, sh, image::imageops::FilterType::Triangle);
    let (ox, oy) = ((w - sw) / 2, (h - sh) / 2);
    let len = (sw * 4) as usize;
    for y in 0..sh {
        let from = row(y, sw);
        let to = row(oy + y, w) + (ox * 4) as usize;
        out.rgba[to..to + len].copy_from_slice(&scaled.as_raw()[from..from + len]);
    }
    Arc::new(out)
}

/// Runs a writer on a thread of its own until its recording is over.
pub(super) fn spawn(mut writer: Writer) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("lumap-record".into())
        .spawn(move || {
            let doing = lumap_core::flight::thread("recorder", "writing a picture");
            while let Some(wait) = {
                doing.now("writing a picture");
                writer.step(Instant::now())
            } {
                if !wait.is_zero() {
                    doing.now("waiting for the next slot");
                    std::thread::sleep(wait.min(LOOK));
                }
            }
        })
}
