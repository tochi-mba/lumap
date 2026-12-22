//! Writes a scan's photos beside it while it runs (see `scan::tape`), on a thread of its own.
//!
//! The scan hands each photo over and goes on: it never waits for the disk. What is waiting to
//! be written is held to [`WAITING`] bytes; when the disk cannot keep up, is full, or refuses,
//! the photos are given up, what was written of them is removed, and the scan goes on without
//! them. A scan that is stopped, fails or is put away takes its photos with it.

use super::folders;
use super::tape::{self, End, Head, Photo, FOLDER};
use lumap_vision::Rgba;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

/// The most photos that may wait to be written, in bytes of their pixels: twenty seconds or
/// more of a careful look at a 1080p camera.
const WAITING: usize = 192 << 20;
/// Free space the disk must have for a scan's photos to be kept.
pub(super) const ROOM: u64 = 500 << 20;

/// Said when the disk is too full to begin.
const TOO_FULL: &str = "The photos of this scan are not kept: the disk with the show on it has \
     less than 500 MB free. The scan itself is not affected.";
/// Said when the photos came faster than the disk took them.
const TOO_SLOW: &str = "The photos of this scan were not kept: the disk could not write them as \
     fast as they were taken. The scan itself is not affected.";

/// Said when the disk refused, and what it said.
fn refused(why: &str) -> String {
    format!(
        "The photos of this scan were not kept: the disk is full or could not be written to \
         ({why}). The scan itself is not affected."
    )
}

/// Writes one photo to a file.
pub(super) type Save = Arc<dyn Fn(&Path, &Rgba) -> Result<(), String> + Send + Sync>;

/// The disk the photos go to; tests put a full or a slow one in its place.
#[derive(Clone)]
pub(super) struct Disk {
    /// Reads its free space.
    pub space: lumap_sources::recorder::files::Space,
    /// Writes a photo.
    pub save: Save,
    /// The most that may wait to be written, in bytes.
    pub waiting: usize,
}

impl Default for Disk {
    fn default() -> Self {
        Self {
            space: lumap_sources::recorder::files::disk(),
            save: Arc::new(save_photo),
            waiting: WAITING,
        }
    }
}

/// Writes `photo` without its opacity, which a camera's picture has none of.
fn save_photo(path: &Path, photo: &Rgba) -> Result<(), String> {
    if photo.data.iter().skip(3).step_by(4).any(|a| *a != 255) {
        return super::store::save_rgba(path, photo);
    }
    let rgb: Vec<u8> = photo
        .data
        .chunks_exact(4)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let (w, h) = (photo.width, photo.height);
    image::save_buffer(path, &rgb, w, h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())
}

/// What the scan and its writer both know.
#[derive(Default)]
pub(super) struct Shared {
    /// Bytes handed over and not written yet.
    queued: AtomicUsize,
    /// Photos written.
    photos: AtomicUsize,
    /// What they take on the disk.
    bytes: AtomicU64,
    /// The rest is not wanted any more.
    stop: AtomicBool,
    /// Why the photos were given up, in words.
    lost: Mutex<Option<String>>,
}

impl Shared {
    /// The photos are not kept, because of `why`. The first reason stays.
    fn lose(&self, why: String) {
        log::warn!(target: "lumap::scan", "{why}");
        let mut lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        lost.get_or_insert(why);
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Why the photos were given up, in words, when they were.
    pub(super) fn lost(&self) -> Option<String> {
        self.lost
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The photos on the disk, and what they take there.
    pub(super) fn written(&self) -> (usize, u64) {
        (
            self.photos.load(Ordering::SeqCst),
            self.bytes.load(Ordering::SeqCst),
        )
    }
}

enum Order {
    Write(Arc<Rgba>, Photo),
    End(End),
}

/// The photos of one projector's scan, being written. Dropped before [`Writer::finish`], they
/// are removed again, on the writer's own thread.
pub(super) struct Writer {
    orders: Option<Sender<Order>>,
    thread: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
    waiting: usize,
    count: usize,
}

impl Writer {
    /// Starts writing into the scan folder `scan`, which lies in `root`. With too little room
    /// on the disk nothing is written, and [`Shared::lost`] says so.
    pub(super) fn start(scan: PathBuf, root: PathBuf, head: Head, disk: Disk) -> Self {
        let shared = Arc::new(Shared::default());
        let mut writer = Self {
            orders: None,
            thread: None,
            shared: Arc::clone(&shared),
            waiting: disk.waiting,
            count: 0,
        };
        if (disk.space)(&root).is_some_and(|free| free < ROOM) {
            shared.lose(TOO_FULL.into());
            return writer;
        }
        let (tx, rx) = channel();
        writer.orders = Some(tx);
        writer.thread = Some(std::thread::spawn(move || {
            let ended = write(&scan, &head, &rx, &shared, &disk.save).unwrap_or_else(|why| {
                shared.lose(refused(&why));
                false
            });
            if !ended {
                if let Err(e) = folders::remove_inside(&scan.join(FOLDER), &root) {
                    log::warn!(target: "lumap::scan", "the photos at {} stay: {e}", scan.display());
                }
                // Gone only when nothing else is in it.
                let _ = std::fs::remove_dir(&scan);
            }
        }));
        writer
    }

    /// What the scan sheet tells of it, also once it is finished.
    pub(super) fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.shared)
    }

    /// Hands a photo over and returns the file it will be in. Never waits: with too much
    /// waiting already the photos are given up.
    pub(super) fn photo(&mut self, pixels: &Arc<Rgba>, mut photo: Photo) -> String {
        self.count += 1;
        let file = tape::photo_name(self.count);
        photo.file.clone_from(&file);
        let Some(orders) = &self.orders else {
            return file;
        };
        let size = pixels.data.len();
        let before = self.shared.queued.fetch_add(size, Ordering::SeqCst);
        if before > 0 && before + size > self.waiting {
            self.shared.lose(TOO_SLOW.into());
        }
        if self.shared.stop.load(Ordering::SeqCst)
            || orders
                .send(Order::Write(Arc::clone(pixels), photo))
                .is_err()
        {
            self.orders = None;
        }
        file
    }

    /// Writes the end of the list and waits until everything is on the disk, or removed again.
    /// For the thread that reads the scan, never the one that draws. True when they are kept.
    pub(super) fn finish(mut self, mut end: End) -> bool {
        end.photos = self.count;
        if let Some(orders) = self.orders.take() {
            let _ = orders.send(Order::End(end));
        }
        self.wait();
        self.shared.lost().is_none()
    }

    /// Removes what was written and waits until it is gone. For the thread that reads the scan.
    pub(super) fn discard(mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.orders = None;
        self.wait();
    }

    fn wait(&mut self) {
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                self.shared.lose(refused("writing them stopped"));
            }
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }
}

/// Writes what comes until the end of the list. True when that was written.
fn write(
    scan: &Path,
    head: &Head,
    orders: &Receiver<Order>,
    shared: &Shared,
    save: &Save,
) -> Result<bool, String> {
    let said = |e: std::io::Error| e.to_string();
    let dir = scan.join(FOLDER);
    std::fs::create_dir_all(&dir).map_err(said)?;
    let mut list = std::fs::File::create(tape::list_in(&dir)).map_err(said)?;
    list.write_all(tape::head_text(head)?.as_bytes())
        .map_err(said)?;
    for order in orders {
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(false);
        }
        match order {
            Order::Write(pixels, photo) => {
                let file = dir.join(&photo.file);
                save(&file, &pixels)?;
                list.write_all(tape::photo_text(&photo)?.as_bytes())
                    .map_err(said)?;
                let size = std::fs::metadata(&file).map_or(0, |m| m.len());
                shared.bytes.fetch_add(size, Ordering::SeqCst);
                shared.photos.fetch_add(1, Ordering::SeqCst);
                shared.queued.fetch_sub(pixels.data.len(), Ordering::SeqCst);
            }
            Order::End(end) => {
                list.write_all(tape::end_text(&end)?.as_bytes())
                    .map_err(said)?;
                list.sync_all().map_err(said)?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}
