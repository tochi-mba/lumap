//! The local files widgets read: a folder of photos, a to-do text file, an `.ics` calendar and
//! `.lrc` lyrics.
//!
//! Widgets draw on the frame thread, so nothing here touches the disk there: a folder is
//! listed, a file read and a photo decoded on one loader thread, and a widget is handed what
//! the loader last found (nothing, the first time; it redraws at least once a second, so the
//! answer shows within a second of arriving). What is kept is checked again on the loader at
//! most every two seconds, and a file is only re-read, or a photo re-decoded, when its modified
//! time changes. A slow or sleeping disk (a network share, a USB stick) holds up the loader,
//! never a frame, and a file that does not answer at all holds up only its own widget
//! ([`loader`]). The photo after the one showing is decoded ahead, so it is ready to fade in.
//!
//! A folder or file a show names that is not on this computer (a network share such as
//! `\\host\share`, a device path or a web address; see [`crate::local_path`]) is never asked
//! for: the widget reads it as missing, and nothing connects out.
//!
//! Only regular files are opened ([`regular_file`]): a pipe, a terminal, a serial port or a
//! Windows device name (`CON`, `CONIN$`, `COM1`, `NUL.txt`) would never answer, and the one
//! loader thread would wait for it for ever. A regular file on a mapped drive that hangs,
//! where even asking for its size waits on the system, is left to a reader of its own after
//! [`loader::PATIENCE`], and the rest of the widgets' files go on being read.

#[path = "files_consent.rs"]
mod consent;
#[path = "files_loader.rs"]
mod loader;

pub use consent::{
    classify_widget_file, consent_question, file_name_of, human_path_label,
    not_this_one_button_label, show_it_button_label, ConsentActor, ConsentAnswer, FileReadOutcome,
    PathClass, ShowFileContext, WidgetFileConsentKey, WidgetFileConsents, NOT_THIS_ONE_LABEL,
    SHOW_IT_LABEL,
};

use crate::local_path::is_local;
use crate::Frame;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// The longest side a photo is kept at: plenty for a widget, small in memory.
const PHOTO_SIDE: u32 = 1080;
/// How many decoded photos are kept: per frame widget the one showing, the one fading in and
/// the one decoded ahead, for two widgets at once.
const KEPT: usize = 6;
/// How long a folder listing or a file read is trusted before it is checked again.
const RECHECK: Duration = Duration::from_secs(2);
/// How many folder listings and text files are kept (a few widgets reading at once).
const FILES_KEPT: usize = 8;
/// The most of a text file a widget reads, 1 MiB: far more than a to-do list, a year of an
/// `.ics` calendar or a song's `.lrc` lyrics. A longer file is not read whole: the read stops
/// one byte past this and the widget shows its typed *Text*, as for a file that is not there.
pub const TEXT_CAP: u64 = 1024 * 1024;
/// The longest a widget's text file read may take, two seconds: a regular file that comes
/// slower (a dying disk) is given up on, between chunks, and the widget shows its typed *Text*.
/// The clock is looked at only when a read returns, so it cannot end one that never does: that
/// is why only regular files are opened ([`regular_file`]), and why the loader stops waiting
/// for a read after [`loader::PATIENCE`]. A frame never waits for it.
pub const TEXT_TIME: Duration = Duration::from_secs(2);
/// How much of a text file is read at a time, between looks at the clock.
const TEXT_CHUNK: usize = 64 * 1024;

/// A decoded photo: `(width, height, rgba)`.
pub type Photo = Arc<(u32, u32, Vec<u8>)>;

/// Where the loader reads from: the disk, or a fake in tests.
trait Disk: Send + Sync {
    /// Every entry of `folder` (empty when it cannot be listed).
    fn list(&self, folder: &str) -> Vec<PathBuf>;
    /// When `path` was last changed, if that can be told.
    fn modified(&self, path: &Path) -> Option<SystemTime>;
    /// The text of `path`, if it reads.
    fn read_text(&self, path: &Path) -> Option<String>;
    /// The picture at `path`, if it decodes.
    fn load_photo(&self, path: &Path) -> Option<Frame>;
}

/// The real disk.
struct RealDisk;

impl Disk for RealDisk {
    fn list(&self, folder: &str) -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default()
    }

    fn modified(&self, path: &Path) -> Option<SystemTime> {
        if device_name(path) {
            return None;
        }
        std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
    }

    fn read_text(&self, path: &Path) -> Option<String> {
        if !regular_file(path) || std::fs::metadata(path).ok()?.len() > TEXT_CAP {
            return None;
        }
        read_capped(std::fs::File::open(path).ok()?, TEXT_CAP, TEXT_TIME)
    }

    fn load_photo(&self, path: &Path) -> Option<Frame> {
        regular_file(path).then(|| Frame::load(path).ok()).flatten()
    }
}

/// Whether `path`'s last part is a Windows device name, so it is refused by name before
/// anything asks the system about it (`local_path` says which they are).
fn device_name(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| crate::local_path::device_name(&name.to_string_lossy()))
}

/// Whether `path` is a regular file (a link is followed), so opening and reading it ends: not
/// a folder, a pipe, a terminal, a socket or a device, and not a Windows device name
/// ([`device_name`]), which is refused before the system is asked. A file swapped for a pipe
/// between this look and the open is not caught: that needs a way of opening that does not
/// wait, which the standard library gives only per system.
fn regular_file(path: &Path) -> bool {
    !device_name(path) && std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

/// The text `from` gives, read a chunk at a time: `None` when it is longer than `cap` bytes
/// (at most `cap` and one chunk are taken from it), takes longer than `limit`, fails or is not
/// UTF-8.
fn read_capped(from: impl std::io::Read, cap: u64, limit: Duration) -> Option<String> {
    use std::io::Read as _;
    let started = Instant::now();
    let mut from = from.take(cap.saturating_add(1));
    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; TEXT_CHUNK];
    loop {
        let n = match from.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        bytes.extend_from_slice(&chunk[..n]);
        if bytes.len() as u64 > cap || started.elapsed() > limit {
            return None;
        }
    }
    String::from_utf8(bytes).ok()
}

/// One piece of work for the loader.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    /// List `folder` for files ending in one of `exts`; kept under `key`.
    List {
        key: String,
        folder: String,
        exts: Vec<String>,
    },
    /// Decode the photo at this path (again only if it changed).
    Photo(PathBuf),
    /// Read the text file at this path (again only if it changed).
    Text(String),
}

struct Listing {
    /// The folder and the extensions listed, as one key.
    key: String,
    at: Instant,
    paths: Vec<PathBuf>,
}

struct Decoded {
    path: PathBuf,
    at: Instant,
    modified: Option<SystemTime>,
    photo: Option<Photo>,
    /// Whether a widget has been handed it yet (the photo after it is decoded ahead then).
    served: bool,
}

struct TextFile {
    path: String,
    at: Instant,
    modified: Option<SystemTime>,
    text: Option<String>,
}

#[derive(Default)]
struct Caches {
    listings: Vec<Listing>,
    photos: Vec<Decoded>,
    texts: Vec<TextFile>,
    /// Work queued or under way, so it is not asked for twice.
    pending: Vec<Job>,
    /// Work whose reader did not come back in time (a file that is not answering): not asked
    /// for again until that reader returns ([`loader`]).
    stuck: Vec<Job>,
    /// Counts every time the loader brought something new (a listing that changed, a photo
    /// decoded, a file read), so a widget drawn before it arrived knows to draw again.
    changes: u64,
}

/// What the frame thread and the loader share.
struct Shared {
    disk: Box<dyn Disk>,
    caches: Mutex<Caches>,
    consent: Mutex<consent::ConsentGate>,
    /// Told whenever a job finishes (tests wait on it).
    done: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Caches> {
        self.caches.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_consent(&self) -> MutexGuard<'_, consent::ConsentGate> {
        self.consent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn check_pre_queue(&self, path: &str) -> bool {
        self.lock_consent().check_pre_queue(path)
    }

    fn check_on_loader(&self, path: &str) -> bool {
        self.lock_consent().check_on_loader(path, true)
    }

    /// Does `job` on the loader: the disk is read with nothing locked.
    fn run(&self, job: &Job) {
        match job {
            Job::List { key, folder, exts } => {
                if !self.check_on_loader(folder) {
                    self.finish_job(job);
                    return;
                }
                let exts: Vec<&str> = exts.iter().map(String::as_str).collect();
                let mut paths: Vec<PathBuf> = self
                    .disk
                    .list(folder)
                    .into_iter()
                    .filter(|p| has_extension(p, &exts))
                    .collect();
                paths.sort_by(|a, b| crate::sequence::numbered_order(a, b));
                let mut c = self.lock();
                if c.listings.iter().find(|l| &l.key == key).map(|l| &l.paths) != Some(&paths) {
                    c.changes += 1;
                }
                c.listings.retain(|l| &l.key != key);
                if c.listings.len() >= FILES_KEPT {
                    c.listings.remove(0);
                }
                c.listings.push(Listing {
                    key: key.clone(),
                    at: Instant::now(),
                    paths,
                });
            }
            Job::Photo(path) => self.run_photo(path),
            Job::Text(path) => self.run_text(path),
        }
        self.finish_job(job);
    }

    fn finish_job(&self, job: &Job) {
        let mut c = self.lock();
        if let Some(i) = c.pending.iter().position(|p| p == job) {
            c.pending.remove(i);
        }
        c.stuck.retain(|s| s != job);
        drop(c);
        self.done.notify_all();
    }

    fn run_photo(&self, path: &Path) {
        if !self.check_on_loader(&path.to_string_lossy()) {
            return;
        }
        let modified = self.disk.modified(path);
        {
            let mut c = self.lock();
            if let Some(d) = c
                .photos
                .iter_mut()
                .find(|d| d.path == path && d.modified == modified)
            {
                d.at = Instant::now();
                return;
            }
        }
        let photo = self
            .disk
            .load_photo(path)
            .map(|f| Arc::new(shrink(&f, PHOTO_SIDE)));
        let mut c = self.lock();
        c.changes += 1;
        let served = c.photos.iter().any(|d| d.path == path && d.served);
        c.photos.retain(|d| d.path != path);
        if c.photos.len() >= KEPT {
            c.photos.remove(0);
        }
        c.photos.push(Decoded {
            path: path.to_path_buf(),
            at: Instant::now(),
            modified,
            photo,
            served,
        });
    }

    fn run_text(&self, path: &str) {
        if !self.check_on_loader(path) {
            return;
        }
        let modified = self.disk.modified(Path::new(path));
        {
            let mut c = self.lock();
            if let Some(t) = c
                .texts
                .iter_mut()
                .find(|t| t.path == path && t.modified == modified)
            {
                t.at = Instant::now();
                return;
            }
        }
        let text = self.disk.read_text(Path::new(path));
        let mut c = self.lock();
        c.changes += 1;
        c.texts.retain(|t| t.path != path);
        if c.texts.len() >= FILES_KEPT {
            c.texts.remove(0);
        }
        c.texts.push(TextFile {
            path: path.to_string(),
            at: Instant::now(),
            modified,
            text,
        });
    }
}

/// The widgets' files: answers at once from what is kept, and asks the loader for the rest.
struct Files {
    shared: Arc<Shared>,
    /// How long an answer is trusted before it is checked again ([`RECHECK`]; zero in tests).
    recheck: Duration,
    /// How long the loader waits for one job ([`loader::PATIENCE`]; shorter in tests).
    patience: Duration,
    /// The loader's queue, made with the loader when the first job comes.
    loader: Mutex<Option<Sender<Job>>>,
}

impl Files {
    fn new(disk: Box<dyn Disk>, recheck: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                disk,
                caches: Mutex::new(Caches::default()),
                consent: Mutex::new(consent::ConsentGate::default()),
                done: Condvar::new(),
            }),
            recheck,
            patience: loader::PATIENCE,
            loader: Mutex::new(None),
        }
    }

    fn set_show_context(&self, context: Option<ShowFileContext>) {
        self.shared.lock_consent().set_context(context);
        let mut c = self.shared.lock();
        c.listings.clear();
        c.photos.clear();
        c.texts.clear();
        c.changes += 1;
    }

    fn set_live_show(&self, running: bool) {
        self.shared.lock_consent().set_live_show(running);
    }

    fn check_widget_file(&self, path: &str) -> FileReadOutcome {
        let path = path.trim();
        if path.is_empty() || !is_local(path) {
            return FileReadOutcome::RefusedUnsafe {
                reason: "Only local regular files on this computer are allowed.",
            };
        }
        self.shared.lock_consent().check_with_symlink(path, false)
    }

    fn answer_widget_file(
        &self,
        actor: ConsentActor,
        path: &str,
        answer: ConsentAnswer,
    ) -> Result<(), &'static str> {
        let trimmed = path.trim();
        self.shared
            .lock_consent()
            .set_answer(actor, trimmed, answer)?;
        if answer == ConsentAnswer::NotThisOne {
            self.evict_path(trimmed);
        }
        Ok(())
    }

    fn revoke_widget_file(&self, actor: ConsentActor, path: &str) -> Result<bool, &'static str> {
        let trimmed = path.trim();
        let removed = self.shared.lock_consent().revoke(actor, trimmed)?;
        if removed {
            self.evict_path(trimmed);
        }
        Ok(removed)
    }

    fn pending_widget_files(&self) -> Vec<(String, FileReadOutcome)> {
        self.shared.lock_consent().pending()
    }

    fn consent_book_snapshot(&self) -> WidgetFileConsents {
        self.shared.lock_consent().snapshot_book()
    }

    fn load_consent_book(&self, book: WidgetFileConsents) {
        self.shared.lock_consent().replace_book(book);
        let mut c = self.shared.lock();
        c.listings.clear();
        c.photos.clear();
        c.texts.clear();
        c.changes += 1;
    }

    fn evict_path(&self, path: &str) {
        let mut c = self.shared.lock();
        let target = Path::new(path);
        c.texts.retain(|t| t.path != path);
        c.photos.retain(|d| d.path != target);
        c.listings
            .retain(|l| !l.key.starts_with(&format!("{path}\n")));
        c.changes += 1;
    }

    /// Whether an answer from `at` should be checked again.
    fn stale(&self, at: Instant) -> bool {
        Instant::now().saturating_duration_since(at) >= self.recheck
    }

    /// Hands `job` to the loader unless it is already queued, or waiting on a file that is not
    /// answering. `c` is the locked caches.
    fn ask(&self, c: &mut Caches, job: Job) {
        if c.pending.contains(&job) || c.stuck.contains(&job) {
            return;
        }
        c.pending.push(job.clone());
        let mut loader = self.loader.lock().unwrap_or_else(PoisonError::into_inner);
        if loader.is_none() {
            *loader = loader::start(Arc::clone(&self.shared), self.patience).ok();
        }
        let sent = match loader.as_ref() {
            Some(tx) => tx.send(job).map_err(|e| e.0),
            None => Err(job),
        };
        if let Err(job) = sent {
            // No loader to be had: the job is dropped and asked for again on a later frame.
            *loader = None;
            c.pending.retain(|p| p != &job);
        }
    }

    fn listing(&self, folder: &str, exts: &[&str]) -> Vec<PathBuf> {
        let folder = folder.trim();
        if folder.is_empty() || !is_local(folder) || !self.shared.check_pre_queue(folder) {
            return Vec::new();
        }
        let key = format!("{folder}\n{}", exts.join(","));
        let mut c = self.shared.lock();
        let (paths, stale) = match c.listings.iter().find(|l| l.key == key) {
            Some(l) => (l.paths.clone(), self.stale(l.at)),
            None => (Vec::new(), true),
        };
        if stale {
            let job = Job::List {
                key,
                folder: folder.to_string(),
                exts: exts.iter().map(|e| (*e).to_string()).collect(),
            };
            self.ask(&mut c, job);
        }
        paths
    }

    fn photo(&self, path: &Path) -> Option<Photo> {
        let path_str = path.to_string_lossy();
        if !is_local(&path_str) || !self.shared.check_pre_queue(&path_str) {
            return None;
        }
        let mut c = self.shared.lock();
        let Some(i) = c.photos.iter().position(|d| d.path == path) else {
            self.ask(&mut c, Job::Photo(path.to_path_buf()));
            return None;
        };
        // Most recently used goes last.
        let mut hit = c.photos.remove(i);
        let photo = hit.photo.clone();
        let first = !hit.served;
        hit.served = true;
        let stale = self.stale(hit.at);
        c.photos.push(hit);
        if stale {
            self.ask(&mut c, Job::Photo(path.to_path_buf()));
        }
        if first {
            if let Some(next) = next_in_listing(&c.listings, path) {
                if !c.photos.iter().any(|d| d.path == next) {
                    self.ask(&mut c, Job::Photo(next));
                }
            }
        }
        photo
    }

    fn text_file(&self, path: &str) -> Option<String> {
        let path = path.trim();
        if path.is_empty() || !is_local(path) || !self.shared.check_pre_queue(path) {
            return None;
        }
        let mut c = self.shared.lock();
        let (text, stale) = match c.texts.iter().find(|t| t.path == path) {
            Some(t) => (t.text.clone(), self.stale(t.at)),
            None => (None, true),
        };
        if stale {
            self.ask(&mut c, Job::Text(path.to_string()));
        }
        text
    }

    /// How many times the loader has brought something new.
    fn changes(&self) -> u64 {
        self.shared.lock().changes
    }

    /// Waits until the loader has nothing left to do, or `limit` has passed; whether it is idle.
    fn settle(&self, limit: Duration) -> bool {
        let c = self.shared.lock();
        let (c, _) = self
            .shared
            .done
            .wait_timeout_while(c, limit, |c| !c.pending.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        c.pending.is_empty()
    }
}

/// The path after `path` in a kept folder listing that holds it (round to the first).
fn next_in_listing(listings: &[Listing], path: &Path) -> Option<PathBuf> {
    listings.iter().find_map(|l| {
        let i = l.paths.iter().position(|p| p == path)?;
        let next = &l.paths[(i + 1) % l.paths.len()];
        (next != path).then(|| next.clone())
    })
}

/// The files of the running app, read through the real disk.
fn files() -> &'static Files {
    static FILES: OnceLock<Files> = OnceLock::new();
    FILES.get_or_init(|| Files::new(Box::new(RealDisk), RECHECK))
}

/// Whether `path` ends in one of `exts` (lower case).
fn has_extension(path: &Path, exts: &[&str]) -> bool {
    path.extension().is_some_and(|ext| {
        let ext = ext.to_string_lossy().to_ascii_lowercase();
        exts.contains(&ext.as_str())
    })
}

/// The files in `folder` ending in one of `exts` (lower case), sorted by name with numbers as
/// numbers (2 before 10), as the loader last listed them (empty when there is no such folder, or
/// it has not been listed yet).
pub fn listing(folder: &str, exts: &[&str]) -> Vec<PathBuf> {
    files().listing(folder, exts)
}

/// The photos in `folder`, sorted as [`listing`] sorts (empty when there is no such folder).
pub fn photo_paths(folder: &str) -> Vec<PathBuf> {
    listing(folder, &["png", "jpg", "jpeg"])
}

/// The photo at `path`, decoded and shrunk to at most [`PHOTO_SIDE`] on its longest side;
/// `None` when it will not decode, or has not been decoded yet.
pub fn photo(path: &Path) -> Option<Photo> {
    files().photo(path)
}

/// `frame` box-averaged down by a whole factor until its longest side is at most `side`.
pub fn shrink(frame: &Frame, side: u32) -> (u32, u32, Vec<u8>) {
    let longest = frame.width.max(frame.height).max(1);
    let k = longest.div_ceil(side.max(1)).max(1);
    if k == 1 {
        return (frame.width, frame.height, frame.rgba.clone());
    }
    let (w, h) = ((frame.width / k).max(1), (frame.height / k).max(1));
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for sy in y * k..((y + 1) * k).min(frame.height) {
                for sx in x * k..((x + 1) * k).min(frame.width) {
                    let i = ((sy * frame.width + sx) * 4) as usize;
                    for (s, v) in sum.iter_mut().zip(&frame.rgba[i..i + 4]) {
                        *s += u32::from(*v);
                    }
                    n += 1;
                }
            }
            out.extend(sum.iter().map(|s| (s / n.max(1)) as u8));
        }
    }
    (w, h, out)
}

/// The text of the to-do file at `path`, re-read when it changes; `None` when it cannot be read
/// (or has not been read yet).
pub fn todo_text(path: &str) -> Option<String> {
    text_file(path)
}

/// Waits until the loader has read everything widgets have asked for, or `limit` has passed;
/// whether it is idle. For a headless render, which draws once and cannot wait for a redraw.
pub fn settle(limit: Duration) -> bool {
    files().settle(limit)
}

/// How many times the loader has brought something new (a changed folder, a photo, a file):
/// a widget drawn at a lower count draws again, so what arrived shows at once.
#[must_use]
pub fn changes() -> u64 {
    files().changes()
}

/// The text of the file at `path` (a to-do list, an `.ics` calendar, `.lrc` lyrics), re-read
/// when it changes; `None` when it cannot be read (or has not been read yet).
pub fn text_file(path: &str) -> Option<String> {
    files().text_file(path)
}

/// Sets the open show context used to gate local widget files on this computer.
pub fn set_show_context(
    machine_id: impl Into<String>,
    show_key: impl Into<String>,
    show_dir: impl Into<String>,
    live_show_running: bool,
) {
    files().set_show_context(Some(ShowFileContext {
        machine_id: machine_id.into(),
        show_key: show_key.into(),
        show_dir: show_dir.into(),
        live_show_running,
    }));
}

/// Updates whether a live show is running (so outside widget files wait quietly while live).
pub fn set_live_show(running: bool) {
    files().set_live_show(running);
}

/// Clears the active show context (for example when closing a show).
pub fn clear_show_context() {
    files().set_show_context(None);
}

/// Evaluates whether the widget loader may read `path` under the current show context.
#[must_use]
pub fn check_widget_file(path: &str) -> FileReadOutcome {
    files().check_widget_file(path)
}

/// Records an owner decision (`Show it` / `Not this one`) for a widget file.
///
/// Refuses non-owner actors (MCP, lab, SDK, automation) under Decision D12.
pub fn answer_widget_file(
    actor: ConsentActor,
    path: &str,
    answer: ConsentAnswer,
) -> Result<(), &'static str> {
    files().answer_widget_file(actor, path, answer)
}

/// Revokes a stored widget file decision and clears cached contents immediately.
///
/// Refuses non-owner actors under Decision D12.
pub fn revoke_widget_file(actor: ConsentActor, path: &str) -> Result<bool, &'static str> {
    files().revoke_widget_file(actor, path)
}

/// Lists all widget file paths currently waiting for or denied owner approval.
#[must_use]
pub fn pending_widget_files() -> Vec<(String, FileReadOutcome)> {
    files().pending_widget_files()
}

/// Returns a serializable snapshot of this computer's widget-file consent book.
#[must_use]
pub fn consent_book_snapshot() -> WidgetFileConsents {
    files().consent_book_snapshot()
}

/// Loads a persisted widget-file consent book and clears stale caches.
pub fn load_consent_book(book: WidgetFileConsents) {
    files().load_consent_book(book);
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
