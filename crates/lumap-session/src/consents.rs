//! What this computer has agreed to, show by show: the companion looking through the camera,
//! listening through the microphone, a look that is sung to hearing the room and a widget
//! fetching from the internet.
//!
//! A show file still says yes or no to each (`companion.allow_camera_view`, `companion.mic.enabled`, `room_ear`,
//! a widget's `allow_internet`), but a file someone sent must not arrive with consent given. So
//! each is on only when the file says yes and this computer said yes for that show. What this
//! computer said is kept in `consents.toml` beside the settings, keyed by the show file's full
//! path; a show never saved keeps its consents in the open project for the session.
//!
//! The book is its own file, not a field of [`crate::settings::Settings`]: the app holds one
//! copy of the settings and writes it whole, which would undo a consent the editor wrote.

use lumap_core::project::{Project, SourceKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub mod pending;
mod stored;
pub use stored::clear_stored_yes;

/// The file the consents are kept in, inside the settings folder.
pub const FILE_NAME: &str = "consents.toml";

/// A small file beside the book saying the shows opened here before consents were kept have
/// been noted. It outlives the book, so a book that is lost or cannot be read never takes
/// every recent show as agreed again. Its own file, for the reason the book is one.
pub const MIGRATED_FILE: &str = "consents.migrated";

/// Writes [`MIGRATED_FILE`] into the settings folder `dir` (best effort, logged).
fn note_migrated(dir: &Path) {
    let marker = dir.join(MIGRATED_FILE);
    if marker.exists() {
        return;
    }
    let text = "The shows opened on this computer before lumap kept consents were noted once. \
                This file stops that happening again if consents.toml is lost.\n";
    if let Err(e) = write_book(&marker, text) {
        log::warn!("consents marker not written: {e}");
    }
}

/// Writes `text` to `path` whole or not at all: a file beside it first, then renamed over it.
/// The old file is never removed before the rename has worked; a rename refused for a moment
/// (an indexer or an antivirus holding the file) is tried again a few times, then given up,
/// leaving the old file as it was.
fn write_book(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let name = path
        .file_name()
        .map_or_else(|| FILE_NAME.into(), |n| n.to_string_lossy().into_owned());
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let written = std::fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    let mut last = None;
    for attempt in 0..4u64 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(25 * attempt));
        }
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last.map_or_else(|| "not renamed".into(), |e| e.to_string()))
}

/// The consents of one show.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowConsents {
    /// The AI companion may look through the camera.
    pub camera_view: bool,
    /// The companion may listen through the microphone.
    pub microphone: bool,
    /// The looks that are sung to may hear the room through the microphone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub room_ear: bool,
    /// The widgets, by source id, that may fetch from the internet.
    pub internet: BTreeSet<String>,
}

impl ShowConsents {
    /// What `project` has turned on.
    #[must_use]
    pub fn of(project: &Project) -> Self {
        Self {
            camera_view: project.companion.allow_camera_view,
            microphone: project.companion.mic.enabled,
            room_ear: project.room_ear,
            internet: project
                .sources
                .iter()
                .filter_map(|s| match &s.kind {
                    SourceKind::Widget(w) if w.allow_internet => Some(s.id.clone()),
                    _ => None,
                })
                .collect(),
        }
    }

    /// True when nothing is turned on.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.camera_view && !self.microphone && !self.room_ear && self.internet.is_empty()
    }

    /// What `self` turns on that `given` does not.
    #[must_use]
    pub fn without(&self, given: &Self) -> Self {
        Self {
            camera_view: self.camera_view && !given.camera_view,
            microphone: self.microphone && !given.microphone,
            room_ear: self.room_ear && !given.room_ear,
            internet: self.internet.difference(&given.internet).cloned().collect(),
        }
    }

    /// Everything either turns on.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self {
            camera_view: self.camera_view || other.camera_view,
            microphone: self.microphone || other.microphone,
            room_ear: self.room_ear || other.room_ear,
            internet: self.internet.union(&other.internet).cloned().collect(),
        }
    }

    /// `self` with one writer's change from `before` to `now` put on it, switch by switch:
    /// what that writer turned off is off, what it turned on is on, and every other switch
    /// stays as `self` has it. So a switch another writer changed meanwhile is never undone.
    #[must_use]
    pub fn changed_by(&self, before: &Self, now: &Self) -> Self {
        self.without(&before.without(now)).and(&now.without(before))
    }

    /// The name of each switch `self` turns on (`camera_view`, `microphone`, `room_ear`,
    /// `internet/<id>`).
    #[must_use]
    pub fn switches(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.camera_view {
            out.push("camera_view".to_string());
        }
        if self.microphone {
            out.push("microphone".to_string());
        }
        if self.room_ear {
            out.push("room_ear".to_string());
        }
        out.extend(self.internet.iter().map(|id| format!("internet/{id}")));
        out
    }

    /// What `self` turns on, keeping only the switches whose name `keep` says yes to.
    #[must_use]
    pub fn only(&self, keep: impl Fn(&str) -> bool) -> Self {
        Self {
            camera_view: self.camera_view && keep("camera_view"),
            microphone: self.microphone && keep("microphone"),
            room_ear: self.room_ear && keep("room_ear"),
            internet: self
                .internet
                .iter()
                .filter(|id| keep(&format!("internet/{id}")))
                .cloned()
                .collect(),
        }
    }

    /// Turns off in `project` what `self` names.
    pub fn turn_off_in(&self, project: &mut Project) {
        if self.camera_view {
            project.companion.allow_camera_view = false;
        }
        if self.microphone {
            project.companion.mic.enabled = false;
        }
        if self.room_ear {
            project.room_ear = false;
        }
        for s in &mut project.sources {
            if let SourceKind::Widget(w) = &mut s.kind {
                if self.internet.contains(&s.id) {
                    w.allow_internet = false;
                }
            }
        }
    }

    /// Turns on in `project` what `self` names (a widget only while it is still there).
    pub fn turn_on_in(&self, project: &mut Project) {
        if self.camera_view {
            project.companion.allow_camera_view = true;
        }
        if self.microphone {
            project.companion.mic.enabled = true;
        }
        if self.room_ear {
            project.room_ear = true;
        }
        for s in &mut project.sources {
            if let SourceKind::Widget(w) = &mut s.kind {
                if self.internet.contains(&s.id) {
                    w.allow_internet = true;
                }
            }
        }
    }

    /// The one sentence said on opening a show whose file turned on what `self` names, which
    /// this computer has not agreed to. `None` when it names nothing.
    #[must_use]
    pub fn opening_sentence(&self) -> Option<String> {
        let what = self.names()?;
        let mut companion_switches = Vec::new();
        if self.camera_view {
            companion_switches.push("Allow AI to access live camera");
        }
        if self.microphone {
            companion_switches.push("Listen through microphone");
        }
        let mut places = Vec::new();
        if !companion_switches.is_empty() {
            places.push(format!(
                "{} in the AI Companion card",
                and_list(&companion_switches)
            ));
        }
        if self.room_ear {
            places.push(format!(
                "{} in the settings of Sing to the door",
                crate::room_ear::LISTEN
            ));
        }
        if !self.internet.is_empty() {
            places.push("Allow internet fetch (opt-in) in the widget's settings".to_string());
        }
        Some(format!(
            "This show's file turns on {what}, but this computer has not agreed to that for \
             this show, so it stays off until you tick {}.",
            places.join(" and ")
        ))
    }

    /// What `self` names, in words (`the companion looking through the camera and listening
    /// through the microphone`). `None` when it names nothing.
    #[must_use]
    pub fn names(&self) -> Option<String> {
        let mut what = Vec::new();
        if self.camera_view {
            what.push("the companion looking through the camera".to_string());
        }
        if self.microphone {
            what.push("listening through the microphone".to_string());
        }
        if self.room_ear {
            what.push("listening for singing through the microphone".to_string());
        }
        if !self.internet.is_empty() {
            let ids: Vec<&str> = self.internet.iter().map(String::as_str).collect();
            what.push(format!("internet weather for {}", and_list(&ids)));
        }
        (!what.is_empty()).then(|| and_list(&what))
    }
}

/// `a`, `a and b`, `a, b and c`.
fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [rest @ .., last] => {
            let head: Vec<&str> = rest.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", head.join(", "), last.as_ref())
        }
    }
}

/// The name a show's consents are kept under: its file's full path, the same however it was
/// reached when the file exists.
#[must_use]
pub fn show_key(path: &Path) -> String {
    resolved_key(path).unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// [`show_key`] only when the file's full path can be found now: `None` while it cannot (a
/// network share or a USB stick gone for a moment), when nothing about the show may be decided.
#[must_use]
pub fn resolved_key(path: &Path) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

/// The marker beside the book that a writer holds locked (the system's file lock, see
/// [`crate::folders::hold_lock`]) while it reads the book again and writes it, so two lumaps,
/// or the editor and a `lumap` command, never write it at once.
pub const LOCK_FILE: &str = "consents.lock";

/// How long a writer waits for the lock before it gives up and writes nothing.
pub const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// What is said when the book is there but could not be read (or set aside): nothing is
/// written over it. What it says is all still there, so it claims only what is true now: a
/// show opened meanwhile starts with them off, and a change is not kept yet.
const UNREADABLE: &str = "This computer's consents book (consents.toml) is there but could not \
                          be read just now, so nothing was written over it: a show opened now \
                          starts with camera, microphone and internet permissions off, and a \
                          change you make to them is not kept until the book can be read again.";

/// A save that wrote nothing: what is on disk is as it was, and the change must be tried
/// again or it is lost.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotKept {
    /// The sentence for the person when the book there could not be read.
    pub said: Option<String>,
    /// Only this show's file could not be found just now: the changes of other shows may
    /// still be kept.
    pub show_lost: bool,
}

/// The one sentence said when the book could not be read and was kept as `aside`.
#[must_use]
pub fn set_aside_sentence(aside: &str) -> String {
    format!(
        "This computer's consents book could not be read, so it was kept as {aside} and \
         camera, microphone and internet permissions are off for shows until you tick them \
         again."
    )
}

/// Every show's consents on this computer.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConsentBook {
    /// True once the shows opened here before consents were kept have been noted, so it is
    /// done once.
    pub migrated: bool,
    /// Shows opened on this computer before this version (its recent list and last night's
    /// show): what their file turns on is taken as agreed to the first time each opens.
    pub opened_before: Vec<String>,
    /// What this computer agreed to, by [`show_key`].
    pub shows: BTreeMap<String, ShowConsents>,
    /// When each switch of each show was last ticked here, in milliseconds since 1970, by
    /// [`show_key`] and switch ([`ShowConsents::switches`]): an untick left waiting beside the
    /// book is put only on a switch ticked before it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ticked: BTreeMap<String, BTreeMap<String, u64>>,
    /// [`Self::shows`] as this process last read or wrote them: saving changes on disk only
    /// the shows that differ from these, so another lumap's ticks are never undone.
    #[serde(skip)]
    shows_read: BTreeMap<String, ShowConsents>,
    /// [`Self::opened_before`] as this process last read or wrote it.
    #[serde(skip)]
    opened_read: Vec<String>,
}

/// Two books are the same when they say the same; what each process read is not compared.
impl PartialEq for ConsentBook {
    fn eq(&self, other: &Self) -> bool {
        self.migrated == other.migrated
            && self.opened_before == other.opened_before
            && self.shows == other.shows
    }
}

impl Eq for ConsentBook {}

/// What reading the book on disk found.
struct Found {
    /// The book; empty when none could be read.
    book: ConsentBook,
    /// The sentence for the person when it could not be read.
    said: Option<String>,
    /// It is there but was neither read nor set aside: nothing may be written over it.
    hold: bool,
    /// It could not be read and was set aside.
    aside: bool,
}

/// Reads the book in the settings folder `dir` as it is on disk now. One that does not parse
/// is set aside (`consents.bad.toml`, then `consents.bad.2.toml`) and read as empty, nothing
/// agreed; one there but not readable now (held by another program) is read as empty too.
fn read_book(dir: &Path) -> Found {
    let file = dir.join(FILE_NAME);
    let empty = ConsentBook {
        migrated: true,
        ..ConsentBook::default()
    };
    let unreadable = |empty| Found {
        book: empty,
        said: Some(UNREADABLE.to_string()),
        hold: true,
        aside: false,
    };
    match std::fs::read_to_string(&file) {
        Ok(text) => match toml::from_str::<ConsentBook>(&text) {
            Ok(book) => Found {
                book: book.remembered(),
                said: None,
                hold: false,
                aside: false,
            },
            Err(e) => {
                match crate::settings::salvage::set_aside(
                    &file,
                    crate::settings::salvage::Aside::Move,
                ) {
                    Ok(aside) => {
                        log::warn!("consents could not be read ({e}); kept as {aside}");
                        Found {
                            book: empty,
                            said: Some(set_aside_sentence(&aside)),
                            hold: false,
                            aside: true,
                        }
                    }
                    Err(why) => {
                        log::warn!("consents could not be read ({e}) nor set aside: {why}");
                        unreadable(empty)
                    }
                }
            }
        },
        // No book: the shows opened here before were noted already if the marker says so, and
        // are never noted again from a copy some process still holds.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Found {
            book: ConsentBook {
                migrated: dir.join(MIGRATED_FILE).exists(),
                ..ConsentBook::default()
            },
            said: None,
            hold: false,
            aside: false,
        },
        Err(e) => {
            log::warn!("consents could not be read: {e}");
            unreadable(empty)
        }
    }
}

/// Takes the lock on the marker at `path`, trying again for `wait`.
pub(crate) fn wait_for_lock(
    path: &Path,
    wait: std::time::Duration,
) -> Result<crate::folders::Held, String> {
    let start = std::time::Instant::now();
    loop {
        match crate::folders::hold_lock(path) {
            Ok(held) => return Ok(held),
            Err(std::fs::TryLockError::WouldBlock) if start.elapsed() < wait => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "{} was held by another lumap for {} ms",
                    path.display(),
                    wait.as_millis()
                ));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e.to_string()),
        }
    }
}

impl ConsentBook {
    /// The book in the settings folder `dir`. The shows opened here before are noted once: only
    /// when the book was never written and [`MIGRATED_FILE`] says it never was. A book that
    /// cannot be read is set aside (`consents.bad.toml`, then `consents.bad.2.toml`) and read
    /// as empty, nothing agreed, and the shows opened before are not taken as agreed again.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        Self::load_saying(dir).0
    }

    /// [`Self::load`], with the one sentence for the person when the book could not be read.
    #[must_use]
    pub fn load_saying(dir: &Path) -> (Self, Option<String>) {
        let noted_before = dir.join(MIGRATED_FILE).exists();
        let mut found = read_book(dir);
        if found.hold || found.aside {
            if found.aside {
                note_migrated(dir);
            }
            found.book.take_off_waiting(dir);
            return (found.book, found.said);
        }
        let mut book = found.book;
        let mut said = None;
        book.take_off_waiting(dir);
        if !book.migrated && noted_before {
            book.migrated = true;
        } else if !book.migrated {
            book.opened_before = opened_here_before(dir);
            book.take_off_waiting(dir);
            book.migrated = true;
            // The marker only once the book holding the list is written: a first run whose
            // save failed notes the shows again next time instead of losing them.
            match book.save(dir) {
                Ok(s) => {
                    note_migrated(dir);
                    said = s;
                }
                Err(not) => said = not.said,
            }
        } else if !noted_before {
            // Kept by a lumap from before the marker: the marker now says it too.
            note_migrated(dir);
        }
        (book, said)
    }

    /// Takes off what this book agrees to the unticks waiting beside it in `dir` (see
    /// [`pending`]), as a change this process made: its next save writes them.
    fn take_off_waiting(&mut self, dir: &Path) {
        pending::take_off(self, &pending::waiting(dir));
    }

    /// This book, noting what it says now as what this process read.
    fn remembered(mut self) -> Self {
        self.shows_read.clone_from(&self.shows);
        self.opened_read.clone_from(&self.opened_before);
        self
    }

    /// The book on disk `fresh` with only what this process changed since it read the book
    /// put on it, switch by switch: for each show, what it turned off since it read is off and
    /// what it turned on is on, and every other switch is as `fresh` has it, so another lumap's
    /// untick of a switch this process never touched stays. The shows it took off the list of
    /// those opened before go too; nothing goes back on that list, so a merge never agrees to
    /// more.
    fn onto(&self, mut fresh: Self) -> Self {
        if self.migrated && !fresh.migrated {
            fresh.migrated = true;
            fresh.opened_before.clone_from(&self.opened_before);
        } else {
            fresh
                .opened_before
                .retain(|k| self.opened_before.contains(k) || !self.opened_read.contains(k));
        }
        let none = ShowConsents::default();
        let keys: BTreeSet<String> = self
            .shows
            .keys()
            .chain(self.shows_read.keys())
            .cloned()
            .collect();
        for key in keys {
            let now = self.shows.get(&key).unwrap_or(&none);
            let read = self.shows_read.get(&key).unwrap_or(&none);
            if now == read {
                continue;
            }
            let merged = fresh.shows.get(&key).unwrap_or(&none).changed_by(read, now);
            fresh.set(&key, merged);
            let at = pending::now_ms();
            for switch in now.without(read).switches() {
                fresh
                    .ticked
                    .entry(key.clone())
                    .or_default()
                    .insert(switch, at);
            }
        }
        let shows = &fresh.shows;
        fresh.ticked.retain(|key, _| shows.contains_key(key));
        fresh
    }

    /// Writes what this process changed into the book in the settings folder `dir`, whole.
    /// Under the lock beside it, the book is read again from disk and only this process's
    /// changes are put on it, switch by switch, so a tick or an untick another lumap kept
    /// meanwhile stays. A lock not had within [`LOCK_WAIT`], a book there that cannot be read,
    /// or a write refused writes nothing and says so: the caller must try again or the change
    /// is lost. `Ok` holds the sentence for the person when the book on disk could not be read
    /// and was set aside.
    ///
    /// # Errors
    /// [`NotKept`] when nothing was written.
    pub fn save(&mut self, dir: &Path) -> Result<Option<String>, NotKept> {
        self.save_within(dir, LOCK_WAIT)
    }

    /// [`Self::save`], waiting at most `wait` for the lock.
    ///
    /// # Errors
    /// [`NotKept`] when nothing was written.
    pub fn save_within(
        &mut self,
        dir: &Path,
        wait: std::time::Duration,
    ) -> Result<Option<String>, NotKept> {
        let held = match wait_for_lock(&dir.join(LOCK_FILE), wait) {
            Ok(held) => held,
            Err(e) => {
                log::warn!("consents not kept, nothing written: {e}");
                return Err(NotKept::default());
            }
        };
        let found = read_book(dir);
        if found.hold {
            log::warn!("consents not kept: the book there could not be read");
            return Err(NotKept {
                said: found.said,
                show_lost: false,
            });
        }
        if found.aside {
            note_migrated(dir);
        }
        // Unticks left by a lumap that closed are older than anything this one changes.
        let waiting = pending::waiting(dir);
        let mut fresh = found.book;
        pending::take_off(&mut fresh, &waiting);
        let merged = self.onto(fresh);
        let written = toml::to_string(&merged)
            .map_err(|e| e.to_string())
            .and_then(|text| write_book(&dir.join(FILE_NAME), &text));
        if written.is_ok() {
            pending::tidy(dir, &waiting);
        }
        drop(held);
        match written {
            Ok(()) => {
                *self = merged.remembered();
                Ok(found.said)
            }
            Err(e) => {
                log::warn!("consents not kept: {e}");
                Err(NotKept {
                    said: found.said,
                    show_lost: false,
                })
            }
        }
    }

    /// What this computer agreed to for the show `key`. A show opened here before this
    /// version is taken, this once, as agreeing to what `file_says`; that is then kept.
    pub fn given(&mut self, key: &str, file_says: &ShowConsents) -> (ShowConsents, bool) {
        let mut given = self.shows.get(key).cloned().unwrap_or_default();
        let before = self.opened_before.len();
        self.opened_before.retain(|k| k != key);
        let changed = before != self.opened_before.len();
        if changed {
            given = given.and(file_says);
            self.shows.insert(key.to_string(), given.clone());
        }
        (given, changed)
    }

    /// Keeps `now` as what this computer agrees to for the show `key`.
    pub fn set(&mut self, key: &str, now: ShowConsents) {
        if now.is_empty() {
            self.shows.remove(key);
        } else {
            self.shows.insert(key.to_string(), now);
        }
    }
}

/// The shows the settings in `dir` say were opened here: the recent list and last night's.
fn opened_here_before(dir: &Path) -> Vec<String> {
    let Ok(settings) = crate::settings::Settings::load_from(&dir.join("settings.toml")) else {
        return Vec::new();
    };
    let mut keys: Vec<String> = Vec::new();
    let last_night = settings.last_night.as_ref().and_then(|l| l.path.clone());
    for path in settings.recent.iter().cloned().chain(last_night) {
        let key = show_key(&path);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// The settings folder consents are kept in when nothing else is said: the one the settings
/// file is in (`LUMAP_CONFIG_DIR`, the platform's, or the test sandbox's).
#[must_use]
pub fn default_dir() -> Option<PathBuf> {
    crate::folders::config_dir_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// The editor's side of the consents: where they are kept, what was last kept, the sentence
/// opening a show said, and what saving writes back into the show's file.
#[derive(Debug, Clone, Default)]
pub struct Keeper {
    /// The settings folder they are kept in (`None`: kept nowhere, as for a show never saved).
    pub dir: Option<PathBuf>,
    /// The show and what it turned on when they were last looked at.
    pub last: Option<(Option<PathBuf>, ShowConsents)>,
    /// What opening the show turned off, said once in the opening status.
    pub opening: Option<String>,
    /// What the show's file turned on when it was opened, before this computer's book was
    /// asked: saving writes it back for every switch the person has not changed here, so the
    /// file keeps saying what its author said.
    pub file_said: ShowConsents,
    /// The switches the person changed on this computer since the show was opened: saving
    /// writes their value as it is now.
    pub touched: ShowConsents,
    /// Changes made here that are not in the book yet (the lock was not had, the book could
    /// not be read or written): tried again on a later frame until kept, never dropped.
    pub unkept: Vec<Change>,
    /// Not before then is keeping [`Self::unkept`] tried again.
    pub retry_at: Option<std::time::Instant>,
    /// When the book was last read for a switch another window or lumap turned off.
    pub looked_at: Option<std::time::Instant>,
    /// True only while a consent control itself (a tick box a person clicks) is changing the
    /// switches: the one time a switch may go from off to on. See
    /// [`crate::state::Editor::by_consent_control`].
    pub from_control: bool,
    /// What the status line said when keeping a change first failed, so the sentence saying it
    /// is kept now replaces it.
    pub said_not_kept: Option<String>,
    /// While the show has never been saved: the switches turned on through their own tick box
    /// and on still. Only these are kept when it is first saved.
    pub ticked_unsaved: ShowConsents,
    /// The widget sources' ids when last looked at, so one that goes takes its yes with it.
    pub widget_ids: Option<BTreeSet<String>>,
}

impl Keeper {
    /// Notes as changed by the person each switch that differs between `before` and `now`.
    pub fn note_changes(&mut self, before: &ShowConsents, now: &ShowConsents) {
        self.touched.camera_view |= before.camera_view != now.camera_view;
        self.touched.microphone |= before.microphone != now.microphone;
        self.touched.room_ear |= before.room_ear != now.room_ear;
        let changed: Vec<String> = before
            .internet
            .symmetric_difference(&now.internet)
            .cloned()
            .collect();
        self.touched.internet.extend(changed);
    }

    /// Puts back into `project`, about to be written to the show's file, each yes the file
    /// said when it was opened for a switch the person has not changed here: what is saved is
    /// `file said OR on now` for those, and the person's value for the others.
    pub fn put_back(&self, project: &mut Project) {
        self.file_said.without(&self.touched).turn_on_in(project);
    }
}

/// Turns off in `project`, opened from `path`, what its file turns on that this computer has
/// not agreed to for it, and says so in one sentence; a book that could not be read is said
/// too, even for a show that turns nothing on. A show never saved (no `path`) or with no
/// settings folder is left as it is: it was made here.
pub fn gate(project: &mut Project, path: Option<&Path>, dir: Option<&Path>) -> Option<String> {
    if let Some(dir) = dir {
        pending::settle(dir);
    }
    let (Some(path), Some(dir)) = (path, dir) else {
        return None;
    };
    let says = ShowConsents::of(project);
    let key = show_key(path);
    // A file of waiting unticks that cannot be read could name this show: nothing is agreed.
    let broken = pending::waiting(dir).broken_sentence();
    if says.is_empty() {
        let (agreed, said) = if dir.join(FILE_NAME).exists() {
            let (book, said) = ConsentBook::load_saying(dir);
            (book.shows.get(&key).cloned().unwrap_or_default(), said)
        } else {
            (ShowConsents::default(), None)
        };
        let agreed = if broken.is_some() {
            ShowConsents::default()
        } else {
            agreed
        };
        clear_stored_yes(project, &agreed);
        return joined(said, broken);
    }
    let (mut book, mut trouble) = ConsentBook::load_saying(dir);
    let (mut given, changed) = book.given(&key, &says);
    if changed {
        // Not kept: the show stays on the list of those opened before and is taken as agreed
        // again next time, which is what it gets now; nothing is turned on that was not.
        let more = book.save(dir).unwrap_or_else(|not| not.said);
        trouble = trouble.or(more);
    }
    if broken.is_some() {
        given = ShowConsents::default();
    }
    clear_stored_yes(project, &given);
    let off = says.without(&given);
    off.turn_off_in(project);
    joined(joined(trouble, broken), off.opening_sentence())
}

/// Both sentences, the first first, or whichever there is.
fn joined(first: Option<String>, then: Option<String>) -> Option<String> {
    match (first, then) {
        (Some(a), Some(b)) => Some(format!("{a} {b}")),
        (a, b) => a.or(b),
    }
}

/// One show's switches as a person changed them here: from `before` (what this editor last
/// kept, or nothing for a show that just got this name) to `now`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The show's file.
    pub path: PathBuf,
    /// What its switches were when last kept.
    pub before: ShowConsents,
    /// What they are now.
    pub now: ShowConsents,
}

/// Puts each of `changes` on the book in the settings folder `dir`, switch by switch: only
/// what the person turned off or on here is changed, so a switch another window or lumap
/// changed meanwhile stays as it set it. Waits at most `wait` for the lock. `Ok` holds the
/// sentence for the person when the book was set aside, and the book as written.
///
/// # Errors
/// [`NotKept`] when nothing was written: the changes must be tried again.
pub fn keep(
    dir: &Path,
    changes: &[Change],
    wait: std::time::Duration,
) -> Result<(Option<String>, ConsentBook), NotKept> {
    // While a file of waiting unticks cannot be read, nothing more is agreed to.
    if let Some(said) = pending::waiting(dir).broken_sentence() {
        if changes.iter().any(|c| !c.now.without(&c.before).is_empty()) {
            return Err(NotKept {
                said: Some(said),
                show_lost: false,
            });
        }
    }
    // A show whose file cannot be found now is not written under another name: tried again.
    if let Some(lost) = changes.iter().find(|c| resolved_key(&c.path).is_none()) {
        log::warn!(
            "consents not kept yet: {} cannot be found just now",
            lost.path.display()
        );
        return Err(NotKept {
            said: None,
            show_lost: true,
        });
    }
    let (mut book, trouble) = ConsentBook::load_saying(dir);
    // As if this process had read `before` and set `now`: saving then puts exactly that
    // change on the book it reads under the lock, whatever this unlocked read said.
    for change in changes {
        let key = show_key(&change.path);
        book.shows_read.insert(key.clone(), change.before.clone());
        book.set(&key, change.now.clone());
    }
    match book.save_within(dir, wait) {
        Ok(more) => Ok((trouble.or(more), book)),
        Err(not) => Err(NotKept {
            said: not.said.or(trouble),
            show_lost: false,
        }),
    }
}

/// What the book in `dir` agrees to for the show at `path` now, read without the lock and
/// without changing anything, less the unticks waiting beside it. `None`, unknown, when there
/// is no book, it cannot be read, the show's file cannot be found just now (a network share or
/// a USB stick gone for a moment), or the show is still on the list of those opened before
/// (the book has not decided for it yet). Unknown changes nothing. Nothing at all is agreed
/// while a file of waiting unticks beside the book cannot be read.
#[must_use]
pub fn agreed_now(path: &Path, dir: &Path) -> Option<ShowConsents> {
    let key = resolved_key(path)?;
    let waiting = pending::waiting(dir);
    if !waiting.broken.is_empty() {
        return Some(ShowConsents::default());
    }
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).ok()?;
    let mut book = toml::from_str::<ConsentBook>(&text).ok()?;
    if book.opened_before.contains(&key) {
        return None;
    }
    pending::take_off(&mut book, &waiting);
    Some(book.shows.get(&key).cloned().unwrap_or_default())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

#[cfg(test)]
mod room_ear_tests {
    use super::{Keeper, ShowConsents};
    use lumap_core::project::Project;

    #[test]
    fn opting_out_of_room_ear_persists_across_put_back() {
        let before = ShowConsents {
            room_ear: true,
            ..ShowConsents::default()
        };
        let now = ShowConsents::default();
        let mut keeper = Keeper {
            file_said: before.clone(),
            ..Keeper::default()
        };
        keeper.note_changes(&before, &now);
        assert!(keeper.touched.room_ear);

        let mut project = Project {
            room_ear: false,
            ..Project::default()
        };
        keeper.put_back(&mut project);
        assert!(!project.room_ear);
    }
}
