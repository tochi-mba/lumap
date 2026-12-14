//! The local files widgets read: a folder of photos, a to-do text file, an `.ics` calendar and
//! `.lrc` lyrics, cached so a widget redrawn every second (or a dozen times a second) does not
//! list a folder, read a file or decode a photo every time. A file is only re-read when its
//! modified time changes, checked at most every two seconds.

use crate::Frame;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// The longest side a photo is kept at: plenty for a widget, small in memory.
const PHOTO_SIDE: u32 = 720;
/// How many decoded photos are kept (the one showing, the one fading in, and a spare).
const KEPT: usize = 3;
/// How long a folder listing or a file read is trusted before it is checked again.
const RECHECK: Duration = Duration::from_secs(2);

/// A decoded photo: `(width, height, rgba)`.
pub type Photo = Arc<(u32, u32, Vec<u8>)>;

struct Listing {
    /// The folder and the extensions listed, as one key.
    folder: String,
    at: Instant,
    paths: Vec<PathBuf>,
}

struct Decoded {
    path: PathBuf,
    modified: Option<SystemTime>,
    photo: Option<Photo>,
}

struct TodoFile {
    path: String,
    at: Instant,
    modified: Option<SystemTime>,
    text: Option<String>,
}

/// How many folder listings and text files are kept (a few widgets reading at once).
const FILES_KEPT: usize = 8;

static LISTING: OnceLock<Mutex<Vec<Listing>>> = OnceLock::new();
static DECODED: OnceLock<Mutex<Vec<Decoded>>> = OnceLock::new();
static TEXT: OnceLock<Mutex<Vec<TodoFile>>> = OnceLock::new();

/// Whether `path` ends in one of `exts` (lower case).
fn has_extension(path: &Path, exts: &[&str]) -> bool {
    path.extension().is_some_and(|ext| {
        let ext = ext.to_string_lossy().to_ascii_lowercase();
        exts.contains(&ext.as_str())
    })
}

/// The files in `folder` ending in one of `exts` (lower case), sorted by name (empty when
/// there is no such folder).
pub fn listing(folder: &str, exts: &[&str]) -> Vec<PathBuf> {
    let folder = folder.trim();
    if folder.is_empty() {
        return Vec::new();
    }
    let key = format!("{folder}\n{}", exts.join(","));
    let cache = LISTING.get_or_init(|| Mutex::new(Vec::new()));
    let now = Instant::now();
    if let Ok(guard) = cache.lock() {
        if let Some(l) = guard.iter().find(|l| l.folder == key) {
            if now.saturating_duration_since(l.at) < RECHECK {
                return l.paths.clone();
            }
        }
    }
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| has_extension(p, exts))
                .collect()
        })
        .unwrap_or_default();
    paths.sort();
    if let Ok(mut guard) = cache.lock() {
        guard.retain(|l| l.folder != key);
        if guard.len() >= FILES_KEPT {
            guard.remove(0);
        }
        guard.push(Listing {
            folder: key,
            at: now,
            paths: paths.clone(),
        });
    }
    paths
}

/// The photos in `folder`, sorted by name (empty when there is no such folder).
pub fn photo_paths(folder: &str) -> Vec<PathBuf> {
    listing(folder, &["png", "jpg", "jpeg"])
}

/// The photo at `path`, decoded and shrunk to at most [`PHOTO_SIDE`] on its longest side;
/// `None` when it will not decode.
pub fn photo(path: &Path) -> Option<Photo> {
    let modified = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    let cache = DECODED.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut kept) = cache.lock() {
        if let Some(i) = kept
            .iter()
            .position(|d| d.path == path && d.modified == modified)
        {
            // Most recently used goes last.
            let hit = kept.remove(i);
            let photo = hit.photo.clone();
            kept.push(hit);
            return photo;
        }
    }
    let photo = Frame::load(path)
        .ok()
        .map(|f| Arc::new(shrink(&f, PHOTO_SIDE)));
    if let Ok(mut kept) = cache.lock() {
        kept.retain(|d| d.path != path);
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push(Decoded {
            path: path.to_path_buf(),
            modified,
            photo: photo.clone(),
        });
    }
    photo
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

/// The text of the to-do file at `path`, re-read when it changes; `None` when it cannot be read.
pub fn todo_text(path: &str) -> Option<String> {
    text_file(path)
}

/// The text of the file at `path` (a to-do list, an `.ics` calendar, `.lrc` lyrics), re-read
/// when it changes; `None` when it cannot be read.
pub fn text_file(path: &str) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let cache = TEXT.get_or_init(|| Mutex::new(Vec::new()));
    let now = Instant::now();
    if let Ok(guard) = cache.lock() {
        if let Some(t) = guard.iter().find(|t| t.path == path) {
            if now.saturating_duration_since(t.at) < RECHECK {
                return t.text.clone();
            }
        }
    }
    let modified = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    if let Ok(mut guard) = cache.lock() {
        if let Some(t) = guard.iter_mut().find(|t| t.path == path) {
            if t.modified == modified {
                t.at = now;
                return t.text.clone();
            }
        }
    }
    let text = std::fs::read_to_string(path).ok();
    if let Ok(mut guard) = cache.lock() {
        guard.retain(|t| t.path != path);
        if guard.len() >= FILES_KEPT {
            guard.remove(0);
        }
        guard.push(TodoFile {
            path: path.to_string(),
            at: now,
            modified,
            text: text.clone(),
        });
    }
    text
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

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
        assert!(photo_paths("this/folder/is/not/here").is_empty());
        assert!(photo(Path::new("this/photo/is/not/here.png")).is_none());
        assert_eq!(todo_text(""), None);
        assert_eq!(todo_text("this/file/is/not/here.txt"), None);
        assert!(listing("this/folder/is/not/here", &["lrc"]).is_empty());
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
        assert_eq!(text_file(&pa).as_deref(), Some("BEGIN:VCALENDAR"));
        assert_eq!(text_file(&pb).as_deref(), Some("[00:01]One"));
        assert_eq!(
            text_file(&pa).as_deref(),
            Some("BEGIN:VCALENDAR"),
            "both kept"
        );
        let found = listing(&dir.to_string_lossy(), &["lrc"]);
        assert_eq!(found, vec![b.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
