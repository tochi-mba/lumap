#![allow(clippy::unwrap_used)]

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
fn photos_numbered_without_zeros_are_listed_in_number_order() {
    let fake = Fake::new(&["show/10.png", "show/2.png", "show/1.png"], true);
    let files = fake_files(&fake, RECHECK);
    assert!(files.listing("show", &PICTURES).is_empty());
    assert!(files.settle(LIMIT));
    assert_eq!(
        files.listing("show", &PICTURES),
        ["show/1.png", "show/2.png", "show/10.png"].map(PathBuf::from)
    );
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
