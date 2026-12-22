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

#[path = "files_loader.rs"]
mod loader;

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

/// Whether `path`'s last part is a Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`,
/// `CONOUT$`, `COM0` to `COM9`, `LPT0` to `LPT9`), with or without an extension and in any
/// case. Windows opens the device whatever folder it is named in, so it is refused by name
/// before anything asks the system about it (on every system: a file called `con.txt` is
/// refused on Linux too, the price of one rule everywhere).
fn device_name(path: &Path) -> bool {
    let Some(name) = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_uppercase())
    else {
        return false;
    };
    let stem = name.split('.').next().unwrap_or("").trim_end();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    matches!(stem, "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || numbered("COM")
        || numbered("LPT")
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
    /// Told whenever a job finishes (tests wait on it).
    done: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Caches> {
        self.caches.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does `job` on the loader: the disk is read with nothing locked.
    fn run(&self, job: &Job) {
        match job {
            Job::List { key, folder, exts } => {
                let exts: Vec<&str> = exts.iter().map(String::as_str).collect();
                let mut paths: Vec<PathBuf> = self
                    .disk
                    .list(folder)
                    .into_iter()
                    .filter(|p| has_extension(p, &exts))
                    .collect();
                paths.sort();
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
        let mut c = self.lock();
        if let Some(i) = c.pending.iter().position(|p| p == job) {
            c.pending.remove(i);
        }
        c.stuck.retain(|s| s != job);
        drop(c);
        self.done.notify_all();
    }

    fn run_photo(&self, path: &Path) {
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
                done: Condvar::new(),
            }),
            recheck,
            patience: loader::PATIENCE,
            loader: Mutex::new(None),
        }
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
        if folder.is_empty() || !is_local(folder) {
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
        if !is_local(&path.to_string_lossy()) {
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
        if path.is_empty() || !is_local(path) {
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

/// The files in `folder` ending in one of `exts` (lower case), sorted by name, as the loader
/// last listed them (empty when there is no such folder, or it has not been listed yet).
pub fn listing(folder: &str, exts: &[&str]) -> Vec<PathBuf> {
    files().listing(folder, exts)
}

/// The photos in `folder`, sorted by name (empty when there is no such folder).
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Long enough for any loader on CI; a pass never waits this long.
    const LIMIT: Duration = Duration::from_secs(20);

    /// A disk that answers only once it is opened, as a sleeping network share would.
    #[derive(Default)]
    struct Fake {
        open: Mutex<bool>,
        opened: Condvar,
        /// Each file and its version (its modified time, in seconds).
        files: Mutex<Vec<(PathBuf, u64)>>,
        decodes: AtomicUsize,
        reads: AtomicUsize,
    }

    impl Fake {
        fn new(files: &[&str], open: bool) -> Arc<Self> {
            let fake = Self::default();
            *fake.files.lock().unwrap() = files.iter().map(|f| (PathBuf::from(f), 1)).collect();
            *fake.open.lock().unwrap() = open;
            Arc::new(fake)
        }

        fn open(&self) {
            *self.open.lock().unwrap() = true;
            self.opened.notify_all();
        }

        fn wait(&self) {
            let open = self.open.lock().unwrap();
            drop(self.opened.wait_while(open, |open| !*open).unwrap());
        }

        fn version(&self, path: &Path) -> Option<u64> {
            let files = self.files.lock().unwrap();
            files.iter().find(|(p, _)| p == path).map(|(_, v)| *v)
        }

        /// The file at `path` changes.
        fn touch(&self, path: &str) {
            let mut files = self.files.lock().unwrap();
            for (p, v) in files.iter_mut() {
                if p == Path::new(path) {
                    *v += 1;
                }
            }
        }
    }

    struct FakeDisk(Arc<Fake>);

    impl Disk for FakeDisk {
        fn list(&self, folder: &str) -> Vec<PathBuf> {
            self.0.wait();
            let files = self.0.files.lock().unwrap();
            files
                .iter()
                .filter(|(p, _)| p.parent() == Some(Path::new(folder)))
                .map(|(p, _)| p.clone())
                .collect()
        }

        fn modified(&self, path: &Path) -> Option<SystemTime> {
            self.0.wait();
            let v = self.0.version(path)?;
            Some(SystemTime::UNIX_EPOCH + Duration::from_secs(v))
        }

        fn read_text(&self, path: &Path) -> Option<String> {
            self.0.wait();
            self.0.reads.fetch_add(1, Ordering::SeqCst);
            self.0.version(path).map(|v| format!("v{v}"))
        }

        fn load_photo(&self, path: &Path) -> Option<Frame> {
            self.0.wait();
            self.0.decodes.fetch_add(1, Ordering::SeqCst);
            let v = self.0.version(path)?;
            Some(Frame::solid(2, 1, [v as u8, 0, 0, 255]))
        }
    }

    fn fake_files(fake: &Arc<Fake>, recheck: Duration) -> Files {
        Files::new(Box::new(FakeDisk(Arc::clone(fake))), recheck)
    }

    const PICTURES: [&str; 2] = ["png", "jpg"];

    #[test]
    fn a_slow_disk_never_holds_up_a_frame() {
        let fake = Fake::new(&["show/a.png", "show/b.jpg", "show/notes.txt"], false);
        let files = fake_files(&fake, RECHECK);
        // The disk does not answer, yet every call comes back at once, with nothing yet.
        assert!(files.listing("show", &PICTURES).is_empty());
        assert!(files.photo(Path::new("show/a.png")).is_none());
        assert_eq!(files.text_file("show/notes.txt"), None);
        assert!(files.listing("show", &PICTURES).is_empty());
        assert_eq!(files.shared.lock().pending.len(), 3, "asked once each");
        assert!(
            !files.settle(Duration::from_millis(50)),
            "the loader waits on the disk"
        );
        fake.open();
        assert!(files.settle(LIMIT));
        assert_eq!(
            files.listing("show", &PICTURES),
            vec![PathBuf::from("show/a.png"), PathBuf::from("show/b.jpg")]
        );
        let photo = files.photo(Path::new("show/a.png")).unwrap();
        assert_eq!((photo.0, photo.1), (2, 1));
        assert_eq!(files.text_file("show/notes.txt").as_deref(), Some("v1"));
    }

    #[test]
    fn the_photo_after_the_one_showing_is_decoded_ahead() {
        let fake = Fake::new(&["show/a.png", "show/b.jpg"], true);
        let files = fake_files(&fake, RECHECK);
        let (a, b) = (Path::new("show/a.png"), Path::new("show/b.jpg"));
        assert!(files.listing("show", &PICTURES).is_empty());
        assert!(files.settle(LIMIT));
        assert!(files.photo(a).is_none());
        assert!(files.settle(LIMIT));
        assert_eq!(fake.decodes.load(Ordering::SeqCst), 1);
        assert!(files.photo(a).is_some());
        assert!(files.settle(LIMIT));
        assert_eq!(fake.decodes.load(Ordering::SeqCst), 2, "b decoded ahead");
        assert!(files.photo(b).is_some(), "b is ready to fade in");
        assert!(files.settle(LIMIT));
        assert!(files.photo(a).is_some());
        assert!(files.settle(LIMIT));
        assert_eq!(
            fake.decodes.load(Ordering::SeqCst),
            2,
            "nothing decoded twice"
        );
        assert_eq!(next_in_listing(&[], a), None);
    }

    #[test]
    fn a_changed_file_is_read_again_and_an_unchanged_one_is_not() {
        let fake = Fake::new(&["show/notes.txt", "show/a.png"], true);
        // Checked again on every call.
        let files = fake_files(&fake, Duration::ZERO);
        assert_eq!(files.text_file("show/notes.txt"), None);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file("show/notes.txt").as_deref(), Some("v1"));
        assert!(files.settle(LIMIT));
        assert_eq!(
            fake.reads.load(Ordering::SeqCst),
            1,
            "unchanged: not re-read"
        );
        fake.touch("show/notes.txt");
        assert_eq!(
            files.text_file("show/notes.txt").as_deref(),
            Some("v1"),
            "what is kept is handed out while the loader looks"
        );
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file("show/notes.txt").as_deref(), Some("v2"));
        assert_eq!(fake.reads.load(Ordering::SeqCst), 2);

        let a = Path::new("show/a.png");
        assert!(files.photo(a).is_none());
        assert!(files.settle(LIMIT));
        assert_eq!(files.photo(a).unwrap().2[0], 1);
        assert!(files.settle(LIMIT));
        assert_eq!(fake.decodes.load(Ordering::SeqCst), 1);
        fake.touch("show/a.png");
        assert_eq!(files.photo(a).unwrap().2[0], 1);
        assert!(files.settle(LIMIT));
        assert_eq!(files.photo(a).unwrap().2[0], 2, "the new picture");
        assert_eq!(fake.decodes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_big_photo_is_shrunk_by_a_whole_factor_and_averaged() {
        let f = Frame::from_fn(1500, 10, |x, _| {
            if x % 2 == 0 {
                [0, 0, 0, 255]
            } else {
                [200, 100, 50, 255]
            }
        });
        let (w, h, rgba) = shrink(&f, 720);
        // 1500 / 720 rounds up to 3: 500 x 3.
        assert_eq!((w, h), (500, 3));
        assert_eq!(rgba.len(), 500 * 3 * 4);
        // Columns 0, 1, 2 average two black and one lit.
        assert_eq!(&rgba[0..4], &[66, 33, 16, 255]);
        let small = Frame::solid(10, 10, [1, 2, 3, 4]);
        assert_eq!(shrink(&small, 720), (10, 10, small.rgba.clone()));
    }

    #[test]
    fn a_missing_folder_or_file_reads_as_nothing() {
        assert!(photo_paths("").is_empty());
        assert_eq!(todo_text(""), None);
        let files = Files::new(Box::new(RealDisk), RECHECK);
        let missing = Path::new("this/photo/is/not/here.png");
        assert!(files
            .listing("this/folder/is/not/here", &PICTURES)
            .is_empty());
        assert!(files.photo(missing).is_none());
        assert_eq!(files.text_file("this/file/is/not/here.txt"), None);
        assert!(files.settle(LIMIT));
        assert!(files
            .listing("this/folder/is/not/here", &PICTURES)
            .is_empty());
        assert!(files.photo(missing).is_none());
        assert_eq!(files.text_file("this/file/is/not/here.txt"), None);
        assert!(has_extension(Path::new("a/Song.LRC"), &["lrc"]));
        assert!(!has_extension(Path::new("a/song.mp3"), &["lrc"]));
    }

    #[test]
    fn text_files_are_read_and_kept_per_path() {
        let dir = std::env::temp_dir().join(format!("lumap-widget-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.ics");
        let b = dir.join("b.lrc");
        std::fs::write(&a, "BEGIN:VCALENDAR").unwrap();
        std::fs::write(&b, "[00:01]One").unwrap();
        let (pa, pb) = (
            a.to_string_lossy().to_string(),
            b.to_string_lossy().to_string(),
        );
        let files = Files::new(Box::new(RealDisk), RECHECK);
        let folder = dir.to_string_lossy().to_string();
        assert_eq!(files.text_file(&pa), None, "not read yet");
        files.text_file(&pb);
        files.listing(&folder, &["lrc"]);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file(&pa).as_deref(), Some("BEGIN:VCALENDAR"));
        assert_eq!(files.text_file(&pb).as_deref(), Some("[00:01]One"));
        assert_eq!(files.listing(&folder, &["lrc"]), vec![b.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_or_file_on_a_network_share_is_never_asked_of_the_disk() {
        let shares = [
            "\\\\203.0.113.9\\x\\a.png",
            "//203.0.113.9/x/a.png",
            "\\??\\UNC\\203.0.113.9\\x\\a.png",
            "\\\\?\\UNC\\203.0.113.9\\x\\a.png",
            "http://203.0.113.9/a.png",
        ];
        let fake = Fake::new(&shares, true);
        let files = fake_files(&fake, Duration::ZERO);
        for path in shares {
            let folder = path.rsplit_once(['/', '\\']).map_or(path, |(f, _)| f);
            assert!(files.listing(folder, &PICTURES).is_empty(), "{path}");
            assert!(files.listing(path, &PICTURES).is_empty(), "{path}");
            assert!(files.photo(Path::new(path)).is_none(), "{path}");
            assert_eq!(files.text_file(path), None, "{path}");
        }
        assert!(files.shared.lock().pending.is_empty(), "nothing was asked");
        assert!(files.settle(LIMIT));
        assert_eq!(fake.decodes.load(Ordering::SeqCst), 0);
        assert_eq!(fake.reads.load(Ordering::SeqCst), 0);
        assert_eq!(files.changes(), 0);
    }

    #[test]
    fn what_the_loader_brings_is_counted_and_a_check_that_finds_nothing_new_is_not() {
        let dir = std::env::temp_dir().join(format!("lumap-widget-changes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "one").unwrap();
        let folder = dir.to_string_lossy().to_string();
        let text = dir.join("a.txt").to_string_lossy().to_string();
        let files = Files::new(Box::new(RealDisk), Duration::ZERO);
        assert_eq!(files.changes(), 0);
        files.listing(&folder, &["txt"]);
        files.text_file(&text);
        assert!(files.settle(LIMIT));
        assert_eq!(files.changes(), 2, "a new listing and a file read");
        // Checked again with nothing changed on the disk: nothing new to draw.
        files.listing(&folder, &["txt"]);
        files.text_file(&text);
        assert!(files.settle(LIMIT));
        assert_eq!(files.changes(), 2);
        // The global loader answers the same questions.
        let before = changes();
        assert!(listing(&folder, &["txt"]).is_empty(), "not listed yet");
        assert!(settle(LIMIT));
        assert!(changes() > before);
        assert_eq!(listing(&folder, &["txt"]), vec![dir.join("a.txt")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Endless text that counts every byte taken from it, and can be slow.
    struct Endless<'a> {
        taken: &'a AtomicUsize,
        wait: Duration,
    }

    impl std::io::Read for Endless<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            std::thread::sleep(self.wait);
            buf.fill(b'a');
            self.taken.fetch_add(buf.len(), Ordering::SeqCst);
            Ok(buf.len())
        }
    }

    #[test]
    fn a_text_file_over_the_cap_or_too_slow_is_not_read_whole() {
        // The read stops one byte past the cap: the rest of an endless file is never taken.
        let taken = AtomicUsize::new(0);
        let endless = Endless {
            taken: &taken,
            wait: Duration::ZERO,
        };
        assert_eq!(read_capped(endless, TEXT_CAP, LIMIT), None);
        assert_eq!(taken.load(Ordering::SeqCst) as u64, TEXT_CAP + 1);
        // A file that comes slower than the time allowed is given up on.
        let slow = AtomicUsize::new(0);
        let endless = Endless {
            taken: &slow,
            wait: Duration::from_millis(20),
        };
        assert_eq!(
            read_capped(endless, TEXT_CAP, Duration::from_millis(1)),
            None
        );
        assert!(
            slow.load(Ordering::SeqCst) <= TEXT_CHUNK,
            "one chunk, then it stopped"
        );
        assert_eq!(
            read_capped(&b"[ ] Water the plants"[..], TEXT_CAP, LIMIT).as_deref(),
            Some("[ ] Water the plants")
        );
        assert_eq!(read_capped(&[0xff, 0xfe][..], TEXT_CAP, LIMIT), None);
        // Through the loader and the real disk: a to-do file over the cap shows the typed text.
        let dir = std::env::temp_dir().join(format!("lumap-widget-cap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.txt");
        let fits = dir.join("fits.txt");
        std::fs::write(&big, vec![b'x'; usize::try_from(TEXT_CAP).unwrap() + 10]).unwrap();
        std::fs::write(&fits, vec![b'y'; usize::try_from(TEXT_CAP).unwrap()]).unwrap();
        let (big, fits) = (big.to_string_lossy(), fits.to_string_lossy());
        let files = Files::new(Box::new(RealDisk), RECHECK);
        files.text_file(&big);
        files.text_file(&fits);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file(&big), None);
        assert_eq!(
            files.text_file(&fits).map(|t| t.len() as u64),
            Some(TEXT_CAP),
            "a file of exactly the cap is read"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_regular_files_are_opened() {
        for name in [
            "CON",
            "con.txt",
            "CONIN$",
            "conout$",
            "COM1",
            "com9.log",
            "LPT1",
            "NUL",
            "nul.ics",
            "AUX",
            "PRN.lrc",
            "C:/show/COM3",
            "notes/CON .txt",
        ] {
            assert!(device_name(Path::new(name)), "{name}");
            assert!(!regular_file(Path::new(name)), "{name}");
            assert_eq!(RealDisk.read_text(Path::new(name)), None, "{name}");
            assert_eq!(RealDisk.modified(Path::new(name)), None, "{name}");
        }
        for name in [
            "COM10",
            "console.txt",
            "notes/todo.txt",
            "LPT",
            "nullable.lrc",
        ] {
            assert!(!device_name(Path::new(name)), "{name}");
        }
        let dir = std::env::temp_dir().join(format!("lumap-widget-regular-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("todo.txt");
        std::fs::write(&file, "[ ] Encore").unwrap();
        assert!(regular_file(&file));
        assert_eq!(RealDisk.read_text(&file).as_deref(), Some("[ ] Encore"));
        // A folder named as the file is not read, and nothing waits on it.
        assert!(!regular_file(&dir));
        assert_eq!(RealDisk.read_text(&dir), None);
        assert!(RealDisk.load_photo(&dir.join("not-there.png")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A pipe nobody writes to would hold an open for ever: it is refused before opening, at
    /// once.
    #[cfg(unix)]
    #[test]
    fn a_pipe_named_as_the_file_is_refused_at_once() {
        let dir = std::env::temp_dir().join(format!("lumap-widget-fifo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("todo.txt");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status();
        if !made.is_ok_and(|s| s.success()) {
            // No `mkfifo` here: there is no pipe to try.
            return;
        }
        let asked = Instant::now();
        assert!(!regular_file(&fifo));
        assert_eq!(RealDisk.read_text(&fifo), None);
        assert!(RealDisk.load_photo(&fifo).is_none());
        assert!(
            asked.elapsed() < Duration::from_secs(1),
            "{:?}",
            asked.elapsed()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
