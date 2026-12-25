//! A camera's own values, kept while lumap sets the camera, and put back afterwards.
//!
//! Whoever set the camera up (the owner, or the camera's own automatic) gets it back as it was,
//! however lumap's use of it ends. So the values are written to a small file beside lumap's
//! settings before the first change, with the last values lumap gave it after them. Putting back
//! reads the camera first: a control that still holds such a value goes back to what it
//! was, and one that holds anything else was changed by somebody meanwhile and stays theirs.
//! The file goes once that is done. A crash, or a camera unplugged part-way, leaves it, and it
//! is worked off when lumap next starts or next sets that camera.
//!
//! Everything here that asks the camera runs on a thread of its own: a webcam's helper takes a
//! second or two to start. A lock beside the file keeps two running lumaps apart.

use crate::folders::{hold_lock, Held};
use crate::settings::{settings_path, write_whole};
use lumap_sources::camera_hub::ControlsOf;
use lumap_sources::live_input::camera::{CameraControls, Control, ControlKind};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The file beside lumap's settings.
const FILE: &str = "camera-before-scan.toml";
/// How many of the values lumap gave a control are remembered: the newest, which a crash may
/// have kept from the camera, what the camera made of it, and the one before.
const LAST: usize = 3;
/// How long setting a camera waits for a put-back still under way.
const TURN: Duration = Duration::from_secs(8);
/// How long after a put-back that failed it is tried once more.
const AGAIN: Duration = Duration::from_secs(1);

/// Where the values of a camera that lumap sets are kept.
pub fn path() -> Option<PathBuf> {
    settings_path().map(|p| p.with_file_name(FILE))
}

/// The cameras lumap has set and not put back yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    cameras: Vec<KeptCamera>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct KeptCamera {
    /// What lumap opens it by.
    device: String,
    controls: Vec<KeptControl>,
}

/// One control as it was before lumap's first change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct KeptControl {
    /// [`ControlKind::key`].
    what: String,
    value: i32,
    auto: bool,
    step: i32,
    /// The last values lumap gave it (see [`LAST`]) and what the camera made of them, newest
    /// at the end.
    tried: Vec<i32>,
}

impl KeptControl {
    /// True when `now` is a value lumap set.
    fn ours(&self, now: &Control) -> bool {
        let step = self.step.max(1).unsigned_abs();
        !now.auto && self.tried.iter().any(|t| t.abs_diff(now.value) < step)
    }

    /// True when `now` is how it was before.
    fn as_before(&self, now: &Control) -> bool {
        now.auto == self.auto && (now.auto || now.value == self.value)
    }

    /// True when `now`, which the camera gave for putting this back, is how it was: by itself
    /// again, or within a step of its value.
    fn is_back(&self, now: &Control) -> bool {
        let step = self.step.max(1).unsigned_abs();
        now.auto == self.auto && (now.auto || now.value.abs_diff(self.value) < step)
    }

    fn note(&mut self, value: i32) {
        self.tried.retain(|t| *t != value);
        self.tried.push(value);
        let older = self.tried.len().saturating_sub(LAST);
        self.tried.drain(..older);
    }
}

impl Kept {
    /// What is kept at `path`: nothing when there is no file. One that cannot be read is told
    /// in the log and counts as nothing.
    fn read(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_else(|e| {
            log::warn!(
                "the file with a camera's own values cannot be read: {}",
                lumap_core::private_parts::toml_error_words(&text, &e)
            );
            Self::default()
        })
    }

    /// Writes it whole, or removes the file when nothing is kept.
    fn save(&self, path: &Path) -> Result<(), String> {
        if self.cameras.is_empty() {
            return match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            };
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_whole(path, &text)
    }

    /// The entry for one control of `device`, made from `before` when it has none yet.
    fn entry(&mut self, device: &str, before: &Control) -> &mut KeptControl {
        let at = self
            .cameras
            .iter()
            .position(|c| c.device == device)
            .unwrap_or_else(|| {
                self.cameras.push(KeptCamera {
                    device: device.to_string(),
                    controls: Vec::new(),
                });
                self.cameras.len() - 1
            });
        let controls = &mut self.cameras[at].controls;
        let key = before.kind.key();
        let at = controls
            .iter()
            .position(|c| c.what == key)
            .unwrap_or_else(|| {
                controls.push(KeptControl {
                    what: key.to_string(),
                    value: before.value,
                    auto: before.auto,
                    step: before.step,
                    tried: Vec::new(),
                });
                controls.len() - 1
            });
        &mut controls[at]
    }
}

/// How putting a camera's own values back went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Returned {
    /// Nothing had been changed.
    Untouched,
    /// Its own values are back, but for these, which somebody changed meanwhile.
    Back(Vec<ControlKind>),
    /// The camera could not be asked (unplugged, say), or it stayed as lumap had set it: lumap
    /// tries again when it next starts.
    Later,
}

/// Puts one camera's values back. Gives the controls somebody else changed.
fn put_back(
    controls: &dyn CameraControls,
    camera: &KeptCamera,
) -> Result<Vec<ControlKind>, String> {
    let has = controls.list()?;
    let mut theirs = Vec::new();
    let mut refused = None;
    for kept in &camera.controls {
        let Some(kind) = ControlKind::from_key(&kept.what) else {
            continue;
        };
        let Some(now) = has.iter().find(|c| c.kind == kind) else {
            continue;
        };
        if kept.as_before(now) {
            continue;
        }
        if !kept.ours(now) {
            theirs.push(kind);
            continue;
        }
        // A camera can say yes and stay as it is, so what it says it has now is what counts.
        match controls.set(kind, kept.value, kept.auto) {
            Ok(is) if kept.is_back(&is) => {}
            Ok(is) => refused = Some(format!("its {} stayed at {}", kind.word(), is.value)),
            Err(why) => refused = Some(why),
        }
    }
    refused.map_or(Ok(theirs), Err)
}

/// Puts back what is kept at `path` for `device` and forgets it.
fn give_back(controls: &dyn CameraControls, device: &str, path: &Path) -> Returned {
    let mut kept = Kept::read(path);
    let Some(at) = kept.cameras.iter().position(|c| c.device == device) else {
        return Returned::Untouched;
    };
    let done = put_back(controls, &kept.cameras[at]).or_else(|_| {
        std::thread::sleep(AGAIN);
        put_back(controls, &kept.cameras[at])
    });
    match done {
        Ok(theirs) => {
            kept.cameras.remove(at);
            if let Err(why) = kept.save(path) {
                log::warn!("the file with a camera's own values stays: {why}");
            }
            Returned::Back(theirs)
        }
        Err(why) => {
            log::warn!("a camera's own values could not be put back yet: {why}");
            Returned::Later
        }
    }
}

/// Sets one control, with its value from before and the new one on disk first.
fn set_kept(
    controls: &dyn CameraControls,
    before: &Control,
    device: &str,
    path: &Path,
    (value, auto): (i32, bool),
) -> Result<Control, String> {
    let mut kept = Kept::read(path);
    let entry = kept.entry(device, before);
    if !auto {
        entry.note(value);
    }
    kept.save(path)?;
    let now = controls.set(before.kind, value, auto)?;
    if !now.auto && now.value != value {
        kept.entry(device, before).note(now.value);
        kept.save(path)?;
    }
    Ok(now)
}

/// Threads that may still have a camera to put back.
static OUT: Mutex<usize> = Mutex::new(0);
static ONE_LESS: Condvar = Condvar::new();

/// Counts a thread for as long as it may have something to put back.
struct Counted;

impl Counted {
    fn new() -> Self {
        *OUT.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Self
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        let mut out = OUT.lock().unwrap_or_else(PoisonError::into_inner);
        *out = out.saturating_sub(1);
        drop(out);
        ONE_LESS.notify_all();
    }
}

/// Waits, for `limit` at most, until every camera given back has its own values again: for
/// lumap closing, whose threads end with it. False when one still has not; its file is kept,
/// so the next start does it.
pub fn finish(limit: Duration) -> bool {
    let out = OUT.lock().unwrap_or_else(PoisonError::into_inner);
    let (out, _) = ONE_LESS
        .wait_timeout_while(out, limit, |out| *out > 0)
        .unwrap_or_else(PoisonError::into_inner);
    *out == 0
}

/// Takes the lock beside `path`, waiting up to `limit` for whoever has it.
fn alone(path: &Path, limit: Duration) -> Option<Held> {
    let marker = path.with_extension("lock");
    let asked = Instant::now();
    loop {
        if let Ok(held) = hold_lock(&marker) {
            return Some(held);
        }
        if asked.elapsed() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Puts back whatever a crash, or a camera that was away, left at `path`. On a thread; returns
/// at once. Another lumap that sets a camera now keeps the file to itself.
pub fn put_leftovers_back(find: ControlsOf, path: PathBuf) {
    let counted = Counted::new();
    let started = std::thread::Builder::new()
        .name("lumap-camera-put-back".into())
        .spawn(move || {
            let _counted = counted;
            if !path.is_file() {
                return;
            }
            let Some(_held) = alone(&path, Duration::ZERO) else {
                return;
            };
            for camera in Kept::read(&path).cameras {
                if let Some(controls) = find(&camera.device) {
                    let done = give_back(controls.as_ref(), &camera.device, &path);
                    log::info!("a camera set before lumap last ended: {done:?}");
                }
            }
        });
    if let Err(e) = started {
        log::warn!("a camera's own values could not be put back yet: {e}");
    }
}

/// What the camera said to the last question: the controls it has, or the one just set.
pub type Answer = Result<Vec<Control>, String>;

enum Job {
    List,
    /// Its own values go back, and more is set after that.
    Back,
    Set(ControlKind, i32, bool),
}

/// One camera while lumap sets it. Questions are answered later, by [`Keeper::poll`], one
/// answer for each. Its own values go back with [`Keeper::give_back`], or when this is dropped.
pub struct Keeper {
    jobs: Option<Sender<Job>>,
    answers: Receiver<Answer>,
    /// An answer taken in early (by tests, which wait for it).
    ahead: Option<Answer>,
    /// Nothing more is set: what still waits is passed over.
    over: Arc<AtomicBool>,
    /// How putting back went, once it is done.
    returned: Arc<Mutex<Option<Returned>>>,
    /// The mains here, once the camera has said it cares for them; 0 when not known.
    mains: Arc<AtomicI32>,
}

impl Keeper {
    /// Takes charge of the camera `device`, whose own values are kept at `path`, and asks it
    /// what it has.
    pub fn start(controls: Arc<dyn CameraControls>, device: &str, path: PathBuf) -> Self {
        let (jobs, asked) = channel();
        let (answer, answers) = channel();
        let returned = Arc::new(Mutex::new(None));
        let done = Arc::clone(&returned);
        let over = Arc::new(AtomicBool::new(false));
        let mains = Arc::new(AtomicI32::new(0));
        let shared = (Arc::clone(&over), Arc::clone(&mains));
        let (device, counted) = (device.to_string(), Counted::new());
        let _ = jobs.send(Job::List);
        // A thread that does not start drops `answer`, which `poll` tells as a failure.
        let _ = std::thread::Builder::new()
            .name("lumap-camera-set".into())
            .spawn(move || {
                let _counted = counted;
                let (over, mains) = shared;
                let told = (&*over, &*mains);
                let went = serve(controls.as_ref(), &device, &path, (&asked, &answer), told);
                *done.lock().unwrap_or_else(PoisonError::into_inner) = Some(went);
            });
        Self {
            jobs: Some(jobs),
            answers,
            ahead: None,
            over,
            returned,
            mains,
        }
    }

    /// Whether this still sets the camera: not once its own values are to go back for good.
    pub fn serves(&self) -> bool {
        self.jobs.is_some()
    }

    /// Puts the camera's own values back and asks what it has then, to set it anew.
    pub fn afresh(&self) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::Back);
        }
    }

    /// The mains frequency here (1 is 50 Hz and 2 is 60 Hz), for a camera that has a setting
    /// for it. Known, if at all, with the first answer.
    pub fn mains(&self) -> Option<i32> {
        Some(self.mains.load(Ordering::Acquire)).filter(|m| *m > 0)
    }

    /// Asks for `kind` to be set to `value`, or handed to the camera's own automatic.
    pub fn set(&self, kind: ControlKind, value: i32, auto: bool) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::Set(kind, value, auto));
        }
    }

    /// Asks what the camera has now.
    pub fn list(&self) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::List);
        }
    }

    /// The next answer, once it is there.
    pub fn poll(&mut self) -> Option<Answer> {
        if self.ahead.is_some() {
            return self.ahead.take();
        }
        match self.answers.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the camera is not being set".into())),
        }
    }

    /// Puts the camera's own values back, on its thread. Nothing more is set.
    pub fn give_back(&mut self) {
        self.over.store(true, Ordering::Release);
        self.jobs = None;
    }

    /// How putting back went, once it is done.
    pub fn returned(&self) -> Option<Returned> {
        self.returned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits for the next answer, so that a test's own clock need not.
    #[cfg(test)]
    pub(crate) fn wait(&mut self) {
        if self.ahead.is_none() {
            self.ahead = self.answers.recv_timeout(Duration::from_secs(20)).ok();
        }
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.give_back();
    }
}

/// The thread that asks the camera, until nobody asks any more; then its own values go back.
fn serve(
    controls: &dyn CameraControls,
    device: &str,
    path: &Path,
    (jobs, answers): (&Receiver<Job>, &Sender<Answer>),
    (over, mains): (&AtomicBool, &AtomicI32),
) -> Returned {
    let Some(_held) = alone(path, TURN) else {
        let _ = answers.send(Err("another lumap is setting a camera".into()));
        return Returned::Untouched;
    };
    // What an earlier scan could not put back is the owner's: it comes before anything new.
    let _ = give_back(controls, device, path);
    let mut has: Vec<Control> = Vec::new();
    let mut asked_mains = false;
    // What somebody else had changed when its values went back part-way.
    let (mut part_way, mut earlier) = (false, Vec::new());
    for job in jobs {
        if over.load(Ordering::Acquire) {
            continue;
        }
        let answer = match job {
            Job::List => controls.list().inspect(|list| has.clone_from(list)),
            Job::Back => match give_back(controls, device, path) {
                Returned::Later => Err("the camera did not take its own settings back".into()),
                Returned::Back(theirs) => {
                    part_way = true;
                    earlier.extend(theirs);
                    controls.list().inspect(|list| has.clone_from(list))
                }
                Returned::Untouched => controls.list().inspect(|list| has.clone_from(list)),
            },
            Job::Set(kind, value, auto) => has
                .iter()
                .find(|c| c.kind == kind)
                .ok_or_else(|| "the camera has no such control".to_string())
                .and_then(|before| set_kept(controls, before, device, path, (value, auto)))
                .map(|now| vec![now]),
        };
        if !asked_mains && has.iter().any(|c| c.kind == ControlKind::PowerLine) {
            asked_mains = true;
            mains.store(controls.mains().unwrap_or(0), Ordering::Release);
        }
        let _ = answers.send(answer);
    }
    let last = give_back(controls, device, path);
    with_earlier(part_way.then_some(earlier), last)
}

/// How putting back went in all: at the end, and before it when that was done part-way.
fn with_earlier(earlier: Option<Vec<ControlKind>>, last: Returned) -> Returned {
    match (earlier, last) {
        (Some(mut theirs), Returned::Back(more)) => {
            theirs.extend(more);
            Returned::Back(theirs)
        }
        (Some(theirs), Returned::Untouched) => Returned::Back(theirs),
        (_, last) => last,
    }
}

#[cfg(test)]
#[path = "keep_tests.rs"]
mod tests;
