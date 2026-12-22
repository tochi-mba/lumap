//! Earlier versions of a show: copies lumap keeps by itself, so "I broke it" is not the end of
//! the evening.
//!
//! The copies of `gala.lumap.toml` are in `gala.lumap.toml.history` beside it, each a show file
//! of its own whose first line says that lumap kept it, when and why ([`Version`]). One is made
//! of what a file holds just before a save writes over it, one of the show as it goes live, and
//! one of what is open just before an earlier version is put back. Which go again is the rule in
//! `versions/rule.rs`; a file lumap did not write, or that somebody gave another name, never
//! goes.
//!
//! What is promised, as this is people's own work:
//! - A copy is written whole or not at all: a file beside it first, then renamed.
//! - A copy that cannot be made never stops a save, and is said ([`NO_COPY`]). But for one: a file
//!   that does not open is never written over before a copy of it is kept ([`NEVER_OVER`]). One
//!   that opened and cannot be read just now (another program holds it) is no such file.
//! - Nothing is kept, listed or deleted through a link: the folder is a real one beside the show.
//! - The copies say whose they are. A show saved over another's file starts a list of its own;
//!   the other's stay, listed apart, as those of the show the file held before.
//! - A copy holds nothing a show's file may not: an access token or a home address an older
//!   lumap left in a file is taken out of the copy ([`fit_to_keep`]). Otherwise the copy is the
//!   file as it was, byte for byte, so one in an older format still opens in the older lumap.
//!
//! The scans an earlier version names are not copied: every scan taken in has a folder of its own
//! that nothing writes over (see `scan::takes`), so the version still finds its own.

pub mod picture;
pub mod reader;
pub mod rule;
pub mod words;

use lumap_core::project::Project;
use lumap_core::sun::civil_from_unix_secs;
use rule::Dated;
use std::collections::BTreeMap;
use std::fs::Metadata;
use std::io::{self, BufRead as _, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What the first line of a copy starts with. A TOML comment, so the copy opens as a show.
const MARK: &str = "# lumap kept this earlier version.";

/// What every copy's name ends in.
const ENDING: &str = ".lumap.toml";

/// The file in the folder that says what the folder is, and whose show it is now.
const ABOUT: &str = "about-this-folder.toml";

/// Said, once, when a copy could not be made; why follows.
pub const NO_COPY: &str =
    "lumap could not keep an earlier version of this show. Saving still works, but there may be \
     nothing to go back to:";

/// What the refusal to save over a file that does not open, and of which no copy could be kept,
/// starts with; why follows.
pub const NEVER_OVER: &str =
    "Not saved: the file on the disk does not open, and lumap could not keep a copy of it first, \
     so it was left as it is. Save as a copy under another name.";

/// Said for a show that has no file yet.
pub const NOT_SAVED: &str = "Save the show first: lumap keeps earlier versions beside a show's \
     file, and this one has no file yet.";

/// One write at a time: two would look for a free name at once.
static ONE: Mutex<()> = Mutex::new(());

/// The first lines read so far, by their files: looking through the versions again opens only
/// the new ones, as a folder on a slow share gives sizes and dates with the names.
static HEADS: Mutex<BTreeMap<PathBuf, Head>> = Mutex::new(BTreeMap::new());

/// What the first line of a file said when the file was this long and last changed then.
struct Head {
    len: u64,
    changed: Option<SystemTime>,
    version: Option<Version>,
}

/// The version in `file`, whose folder says `meta` of it. `None` for a file that is no copy of
/// lumap's, or that cannot be read just now.
fn version_in(file: &Path, meta: &Metadata) -> Option<Version> {
    let (len, changed) = (meta.len(), meta.modified().ok());
    {
        let heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
        let known = heads.get(file);
        if let Some(head) = known.filter(|h| h.len == len && h.changed == changed) {
            return head.version.clone();
        }
    }
    let version = Version::read(file).ok()?;
    let head = Head {
        len,
        changed,
        version: version.clone(),
    };
    let mut heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    heads.insert(file.to_path_buf(), head);
    version
}

/// Deletes the copy `file`.
fn delete(file: &Path) -> io::Result<()> {
    std::fs::remove_file(file)?;
    let mut heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    heads.remove(file);
    Ok(())
}

/// Why a copy was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The show was saved, and this is what its file held before.
    Saved,
    /// The show went live like this.
    Played,
    /// Another show was saved over the file, and this is what it held before.
    Replaced,
    /// An earlier version was put back, and this is what was open before.
    PutBack,
}

impl Why {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Saved, "saved"),
        (Self::Played, "played-live"),
        (Self::Replaced, "replaced"),
        (Self::PutBack, "put-back"),
    ];

    fn key(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(why, _)| *why == self)
            .map_or("saved", |(_, key)| *key)
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, k)| *k == key)
            .map(|(why, _)| *why)
    }
}

/// One copy, as its first line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The copy.
    pub file: PathBuf,
    /// When the show was like this, in seconds since 1970: when its file was saved, or when it
    /// went live.
    pub at: u64,
    /// When the copy was made, in milliseconds since 1970, and always after the one before it,
    /// also when the clock went back: the copies' order.
    pub kept: u64,
    /// The local day it was made on, counted from 1970-01-01, which the rule goes by: a show
    /// last saved a year ago and broken today was kept today. It is written down, as the same
    /// moment falls on another day once the clocks change or the show travels.
    day: i64,
    /// Why it was made.
    pub why: Why,
    /// Whose it is: the same for every copy of one show.
    of: String,
    /// The name lumap gave the file.
    name: String,
}

impl Version {
    fn first_line(&self) -> String {
        format!(
            "{MARK} at={} kept={} day={} why={} of={} name={}\n",
            self.at,
            self.kept,
            self.day,
            self.why.key(),
            self.of,
            self.name
        )
    }

    /// The copy in `file`; `None` when its first line does not say lumap made it.
    fn read(file: &Path) -> io::Result<Option<Self>> {
        let mut first = Vec::new();
        let open = std::fs::File::open(file)?;
        io::BufReader::new(open.take(1024)).read_until(b'\n', &mut first)?;
        Ok(Self::said(file, &String::from_utf8_lossy(&first)))
    }

    /// The copy in `file`, whose first line is `first`.
    fn said(file: &Path, first: &str) -> Option<Self> {
        let said = first.strip_prefix(MARK)?;
        let value = |key: &str| {
            said.split_whitespace()
                .find_map(|word| word.strip_prefix(key)?.strip_prefix('='))
        };
        let kept: u64 = value("kept")?.parse().ok()?;
        let day = value("day").and_then(|day| day.parse().ok());
        Some(Self {
            file: file.to_path_buf(),
            at: value("at")?.parse().ok()?,
            kept,
            day: day.unwrap_or_else(|| words::day_of(kept / 1000, 0)),
            why: Why::from_key(value("why")?)?,
            of: value("of")?.to_string(),
            name: value("name")?.to_string(),
        })
    }

    /// True while the file has the name lumap gave it: one a person renamed is theirs.
    fn is_ours(&self) -> bool {
        let name = self.file.file_name();
        name.is_some_and(|n| n.to_string_lossy() == self.name.as_str())
    }
}

/// `text` without the line lumap puts first in a copy.
fn without_mark(text: &str) -> &str {
    if text.starts_with(MARK) {
        text.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        text
    }
}

/// The show the copy `file` holds, as its text.
pub(crate) fn body_of(file: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|e| in_words(&e))?;
    Ok(without_mark(&text).to_string())
}

/// Where the picture of the copy `file` is.
fn picture_beside(file: &Path) -> PathBuf {
    file.with_extension("png")
}

/// What a file may leave behind in a copy: its text as it is, unless it holds what belongs to a
/// computer and not to a show (an access token, a home's address, the safety alert sources), or
/// may hold it. Then it is the show as lumap writes it now, without them. A file that does not
/// read as a show and may hold one of them is refused: nothing can tell them from the rest.
pub fn fit_to_keep(bytes: &[u8]) -> Result<String, String> {
    looked_at(bytes).0
}

/// [`fit_to_keep`], and whether the file opens as a show.
fn looked_at(bytes: &[u8]) -> (Result<String, String>, bool) {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let Ok(text) = std::str::from_utf8(bytes) else {
        return (Err("the file is not text".into()), false);
    };
    let text = without_mark(text);
    let named = text.contains("bearer_token");
    match Project::from_toml(text) {
        Ok(mut show) => {
            let fit = if show.take_private().is_empty() && !named {
                Ok(text.to_string())
            } else {
                show.to_toml().map_err(|e| e.to_string())
            };
            (fit, true)
        }
        Err(_) if named || text.contains("smart_home") || text.contains("safety_sources") => {
            let why = "the file held before does not read as a show and may hold an access token \
                       or a home address, which lumap never copies";
            (Err(why.into()), false)
        }
        Err(_) => (Ok(text.to_string()), false),
    }
}

/// Seconds since 1970.
pub fn now_secs() -> u64 {
    now_ms() / 1000
}

fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// What went wrong with a file, for a person.
fn in_words(e: &io::Error) -> String {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "the disk is full".into(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "lumap may not write there".into()
        }
        ErrorKind::NotFound => "it is not there (a drive that is not plugged in?)".into(),
        _ => e.to_string(),
    }
}

/// Writes `bytes` to `path` whole or not at all: a file beside it, flushed, then renamed over
/// it. A rename refused for a moment (an antivirus looking at the new file) is tried again.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.tmp-{}", std::process::id()));
    let written = std::fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()));
    let mut done = written;
    if done.is_ok() {
        for wait in [0, 25, 50, 75] {
            std::thread::sleep(Duration::from_millis(wait));
            done = std::fs::rename(&tmp, path);
            if done.is_ok() {
                return Ok(());
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    done
}

/// The earlier versions of one show file.
#[derive(Debug, Clone)]
pub struct Store {
    show: PathBuf,
    dir: PathBuf,
    /// Seconds local time is east of UTC: what a day is.
    offset: i32,
}

impl Store {
    /// The versions of the show at `show`: beside it, in a folder of its whole name, so
    /// `gala.toml` and `gala.lumap.toml` never share one.
    #[must_use]
    pub fn of(show: &Path) -> Self {
        Self::at(show, lumap_sources::live_input::localtime::utc_offset())
    }

    fn at(show: &Path, offset: i32) -> Self {
        let mut name = show.file_name().unwrap_or_default().to_os_string();
        name.push(".history");
        Self {
            show: show.to_path_buf(),
            dir: show.with_file_name(name),
            offset,
        }
    }

    /// The show's own file.
    #[must_use]
    pub fn show(&self) -> &Path {
        &self.show
    }

    /// The folder the versions are in.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.dir
    }

    /// Seconds local time is east of UTC.
    #[must_use]
    pub fn offset(&self) -> i32 {
        self.offset
    }

    /// Why nothing could be kept or read here, for a person.
    fn trouble(&self, e: &io::Error) -> String {
        format!("{} ({})", in_words(e), self.dir.display())
    }

    /// True when the folder is there. An error when a link or a file has its name: a link could
    /// lead to any folder, and lumap deletes old copies.
    fn is_there(&self) -> io::Result<bool> {
        match self.dir.symlink_metadata() {
            Ok(meta) if meta.file_type().is_symlink() => Err(io::Error::other(
                "a link to another folder is in its place, and lumap keeps nothing through a link",
            )),
            Ok(meta) if meta.is_dir() => Ok(true),
            Ok(_) => Err(io::Error::other("a file is in its place")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Every copy lumap made here, newest first. Anything else in the folder is passed over.
    fn all(&self) -> io::Result<Vec<Version>> {
        if !self.is_there()? {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&self.dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !name.ends_with(ENDING) {
                continue;
            }
            // Of the entry itself, never of what a link leads to.
            if let Some(meta) = entry.metadata().ok().filter(Metadata::is_file) {
                found.extend(version_in(&entry.path(), &meta));
            }
        }
        found.sort_by(|a, b| (b.kept, &b.file).cmp(&(a.kept, &a.file)));
        Ok(found)
    }

    /// Reads what the versions here say of themselves, so the next save need not. For a thread.
    pub fn look_ahead(&self) {
        if let Err(e) = self.all() {
            log::info!("earlier versions were not read: {}", self.trouble(&e));
        }
    }

    /// Every version, newest first, each with whether it is from the show this file held before
    /// another was saved over it.
    pub fn listed(&self) -> Result<Vec<(Version, bool)>, String> {
        let all = self.all().map_err(|e| self.trouble(&e))?;
        let whose = self.whose(&all);
        // Also when whose the folder is could not be written after the other show came.
        let replaced = all.iter().position(|v| v.why == Why::Replaced);
        let marked = |(i, v): (usize, Version)| {
            let former = replaced.is_some_and(|r| i >= r) || whose.as_ref() != Some(&v.of);
            (v, former)
        };
        Ok(all.into_iter().enumerate().map(marked).collect())
    }

    /// Whose show the file is now, as the folder says, or as the newest of `all` does.
    fn whose(&self, all: &[Version]) -> Option<String> {
        std::fs::read_to_string(self.dir.join(ABOUT))
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok())
            .and_then(|about| Some(about.get("show")?.as_str()?.to_string()))
            .filter(|id| !id.is_empty() && !id.contains(char::is_whitespace))
            .or_else(|| all.first().map(|v| v.of.clone()))
    }

    /// Notes that the file is a show of its own from now on, and returns what it goes by.
    fn begin(&self) -> io::Result<String> {
        let id = crate::autosave::writer_id();
        let show = self.show.file_name().unwrap_or_default().to_string_lossy();
        let text = format!(
            "# lumap keeps earlier versions of {} here. To put one back, open the show in lumap\n\
             # and choose Menu > Earlier versions. Old ones go by themselves.\n\
             # Whoever gets this folder can read what was in the show then, also what was taken\n\
             # out of it since.\n\
             show = \"{id}\"\n",
            show.replace(char::is_control, " ")
        );
        write_whole(&self.dir.join(ABOUT), text.as_bytes())?;
        Ok(id)
    }

    /// Keeps `text` as the show was at `at` (seconds since 1970). `None` when the newest version,
    /// or one from that very second, already holds just that; one played live is kept all the same, once a day, as that is
    /// what it is looked for by.
    pub fn keep(&self, text: &str, at: u64, why: Why) -> Result<Option<PathBuf>, String> {
        self.keep_at(text, at, why, now_ms())
    }

    fn keep_at(&self, text: &str, at: u64, why: Why, now: u64) -> Result<Option<PathBuf>, String> {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        self.try_keeping(text, at, why, now)
            .map_err(|e| self.trouble(&e))
    }

    fn try_keeping(&self, text: &str, at: u64, why: Why, now: u64) -> io::Result<Option<PathBuf>> {
        let all = self.all()?;
        std::fs::create_dir_all(&self.dir)?;
        let of = match self.whose(&all) {
            Some(id) => id,
            None => self.begin()?,
        };
        let same = |v: &Version| body_of(&v.file).is_ok_and(|kept| kept == text);
        let day = words::day_of(now / 1000, self.offset);
        let mut its = all.iter().filter(|v| v.of == of);
        let twice = match why {
            // Or the very file kept before: a show gone live twice with the same unsaved edits.
            Why::Saved | Why::PutBack => {
                its.next().is_some_and(same) || its.any(|v| v.at == at && same(v))
            }
            Why::Played => its
                .find(|v| v.why == Why::Played)
                .is_some_and(|v| v.day == day && same(v)),
            Why::Replaced => false,
        };
        if twice {
            return Ok(None);
        }
        // Two within a millisecond, or after the clock went back however far, still have an
        // order: the one made last is never the first to go.
        let kept = all
            .first()
            .map_or(now, |v| now.max(v.kept.saturating_add(1)));
        let (file, name) = self.free_name(at, why);
        let version = Version {
            file,
            at,
            kept,
            day,
            why,
            of,
            name,
        };
        let whole = format!("{}{text}", version.first_line());
        write_whole(&version.file, whole.as_bytes())?;
        Ok(Some(version.file))
    }

    /// A name nothing here has: the day and the time, and that it was played live.
    fn free_name(&self, at: u64, why: Why) -> (PathBuf, String) {
        let secs = i64::try_from(at).unwrap_or(0);
        let (year, month, day) = civil_from_unix_secs(secs, self.offset);
        let clock = (secs + i64::from(self.offset)).rem_euclid(86_400);
        let (hour, minute, second) = (clock / 3600, clock / 60 % 60, clock % 60);
        let live = if why == Why::Played {
            "_played-live"
        } else {
            ""
        };
        let stem = format!("{year}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}{live}");
        let mut name = format!("{stem}{ENDING}");
        let mut n = 2;
        while self.dir.join(&name).symlink_metadata().is_ok() {
            name = format!("{stem}_{n}{ENDING}");
            n += 1;
        }
        (self.dir.join(&name), name)
    }

    /// Deletes the versions the rule lets go, and their pictures: only copies lumap made, under
    /// the name it gave them. The rule counts each show the file has held on its own, so a new
    /// one never pushes out the last versions of the one before. One that will not go stays for
    /// the next time.
    pub fn prune(&self) {
        self.prune_at(now_ms());
    }

    fn prune_at(&self, now: u64) {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let all = match self.all() {
            Ok(all) => all,
            Err(e) => {
                log::warn!("old versions were not looked at: {}", self.trouble(&e));
                return;
            }
        };
        let today = words::day_of(now / 1000, self.offset);
        let mut shows: Vec<&str> = all.iter().map(|v| v.of.as_str()).collect();
        shows.sort_unstable();
        shows.dedup();
        for show in shows {
            let its: Vec<&Version> = all.iter().filter(|v| v.of == show).collect();
            let dated: Vec<Dated> = its
                .iter()
                .map(|v| Dated {
                    day: v.day,
                    played: v.why == Why::Played,
                })
                .collect();
            for old in rule::to_go(&dated, today).into_iter().map(|i| its[i]) {
                if !old.is_ours() {
                    continue;
                }
                match delete(&old.file) {
                    Ok(()) => {
                        let _ = std::fs::remove_file(picture_beside(&old.file));
                    }
                    Err(e) => log::warn!("an old version stays: {}", self.trouble(&e)),
                }
            }
        }
    }
}

/// What a file holds just before a save writes over it, for a copy.
#[derive(Debug)]
pub struct Before {
    store: Store,
    /// What to keep; `None` when there is nothing, or a reason it cannot be kept.
    text: Result<Option<String>, String>,
    /// When the file was saved.
    at: u64,
    /// The save brings another show to this file.
    arrives: bool,
    /// The file is there and does not open: it is not written over before a copy is kept.
    must: bool,
    /// The file is there and could not be read, which says nothing of whether it opens.
    held: bool,
}

impl Before {
    /// Reads the file at `show`, about to be written over with `new`. `arrives` when what is
    /// saved is not the show that was opened from there (Save As, the first save of a new one).
    #[must_use]
    pub fn read(show: &Path, new: &str, arrives: bool) -> Self {
        let store = Store::of(show);
        let now = now_secs();
        let saved = std::fs::metadata(show).and_then(|m| m.modified()).ok();
        let at = saved
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(now, |d| d.as_secs().min(now));
        let mut held = false;
        let (text, opens) = match std::fs::read(show) {
            // What is saved again as it is leaves nothing behind.
            Ok(old) if old == new.as_bytes() => (Ok(None), true),
            Ok(old) => {
                let (fit, opens) = looked_at(&old);
                (fit.map(Some), opens)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => (Ok(None), true),
            Err(e) => {
                held = true;
                let why = format!("{} could not be read first: {e}", show.display());
                (Err(why), true)
            }
        };
        Self {
            store,
            text,
            at,
            arrives,
            must: !opens,
            held,
        }
    }

    /// True when the file is there and could not be read: another program may hold it for a
    /// moment.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// What was read here, of a file known not to have opened when it was last tried: while it
    /// cannot be read, it counts as one that still does not open.
    #[must_use]
    pub fn did_not_open(mut self) -> Self {
        self.must |= self.held;
        self
    }

    /// True when the file does not open: [`Self::keep_around`] then never writes over it before
    /// a copy is kept, so a save has to go through that.
    #[must_use]
    pub fn must_be_kept(&self) -> bool {
        self.must
    }

    /// Keeps what was read. The copy, when one was made.
    pub fn keep(&self) -> Result<Option<PathBuf>, String> {
        let why = if self.arrives {
            Why::Replaced
        } else {
            Why::Saved
        };
        match &self.text {
            Ok(Some(text)) => self.store.keep(text, self.at, why),
            Ok(None) => Ok(None),
            Err(why) => Err(why.clone()),
        }
    }

    /// Keeps what was read, then runs `save`. The outer answer is how the save went, the inner
    /// one how the copy did. A save that fails takes its copy back, which may have had the last
    /// room on the disk, and is tried once more; when it then works, what the file held is kept
    /// again from memory, so it never goes without a word. A file that does not open is only
    /// written over once its copy is on the disk: without one, `save` is not run.
    pub fn keep_around(
        &self,
        mut save: impl FnMut() -> Result<(), String>,
    ) -> Result<Result<(), String>, String> {
        let mut made = self.keep();
        if self.must {
            if let Err(why) = &made {
                return Err(format!("{NEVER_OVER} Why: {why}."));
            }
        }
        let mut written = save();
        // The copy of a file that does not open stays while the file may still go.
        if written.is_err() && !self.must {
            if let Ok(Some(copy)) = &made {
                take_back(copy);
                written = save();
                if written.is_ok() {
                    made = self.keep();
                }
            }
        }
        written?;
        // Also without a copy: a show new to this file still starts a list of its own.
        let settled = self.saved();
        Ok(made.and(settled))
    }

    /// Once the save has worked: a show that is new to this file starts a list of its own, and
    /// what the rule lets go goes.
    pub fn saved(&self) -> Result<(), String> {
        match self.store.is_there() {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(e) => return Err(self.store.trouble(&e)),
        }
        let begun = if self.arrives {
            let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
            self.store.begin().map(|_| ())
        } else {
            Ok(())
        };
        self.store.prune();
        begun.map_err(|e| self.store.trouble(&e))
    }
}

/// The newest earlier version of the show at `show` that still reads as a show, with when the
/// show was like that, in words, and what reading it put right: what is left to open when the
/// show's own file will not. A copy of another show this file held before is never taken for it.
/// Nothing is written or changed.
#[must_use]
pub fn newest_that_reads(show: &Path) -> Option<(Project, String, Vec<String>)> {
    let store = Store::of(show);
    let all = store.listed().ok()?;
    let its = all.iter().filter(|(_, former)| !former);
    its.map(|(v, _)| v).find_map(|v| {
        let text = body_of(&v.file).ok()?;
        let (mut project, repaired) = Project::from_toml_repaired(&text).ok()?;
        // No copy lumap makes holds any of these; one somebody changed by hand brings none in.
        project.take_private();
        let when = words::when(v.at, now_secs(), store.offset(), false);
        Some((project, when, repaired))
    })
}

/// Takes back the copy `file`, made for a save that then failed: the show's file still holds it.
pub fn take_back(file: &Path) {
    if let Err(e) = delete(file) {
        log::warn!("a version of a show that was not saved stays: {e}");
    }
}

/// The text of every show kept in a `.history` folder right inside `folder`, damaged ones and
/// ones somebody renamed too: they may name scans no show names any more (see `scan::unused`).
/// Refused when one cannot be read, as nothing then tells which scans it names.
pub fn texts_beside(folder: &Path) -> Result<Vec<String>, String> {
    let cannot = |at: &Path, e: &io::Error| {
        format!(
            "{} may hold earlier versions that name scans, and lumap cannot read it ({}). Nothing \
             is removed until it can.",
            at.display(),
            in_words(e)
        )
    };
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(|e| cannot(folder, &e))? {
        let entry = entry.map_err(|e| cannot(folder, &e))?;
        // Not a link: lumap neither keeps nor lists versions through one.
        let real = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let dir = entry.path();
        if !real || !entry.file_name().to_string_lossy().ends_with(".history") {
            continue;
        }
        for file in std::fs::read_dir(&dir).map_err(|e| cannot(&dir, &e))? {
            let file = file.map_err(|e| cannot(&dir, &e))?;
            let name = file.file_name().to_string_lossy().into_owned();
            let show = Path::new(&name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("toml") || e.eq_ignore_ascii_case("lumap"));
            if name.starts_with('.') || !show || !file.file_type().is_ok_and(|k| k.is_file()) {
                continue;
            }
            match std::fs::read(file.path()) {
                Ok(bytes) => texts.push(String::from_utf8_lossy(&bytes).into_owned()),
                // Another lumap let it go meanwhile.
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(cannot(&file.path(), &e)),
            }
        }
    }
    Ok(texts)
}

/// True when `a` and `b` are one file, however each is written.
#[must_use]
pub fn one_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "versions/tests.rs"]
mod tests;
