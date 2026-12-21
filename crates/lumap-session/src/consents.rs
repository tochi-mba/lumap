//! What this computer has agreed to, show by show: the companion looking through the camera,
//! listening through the microphone and a widget fetching from the internet.
//!
//! A show file still says yes or no to each (`companion.allow_camera_view`, `companion.mic.enabled`,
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

/// The file the consents are kept in, inside the settings folder.
pub const FILE_NAME: &str = "consents.toml";

/// The three consents of one show.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowConsents {
    /// The AI companion may look through the camera.
    pub camera_view: bool,
    /// The companion may listen through the microphone.
    pub microphone: bool,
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
        !self.camera_view && !self.microphone && self.internet.is_empty()
    }

    /// What `self` turns on that `given` does not.
    #[must_use]
    pub fn without(&self, given: &Self) -> Self {
        Self {
            camera_view: self.camera_view && !given.camera_view,
            microphone: self.microphone && !given.microphone,
            internet: self.internet.difference(&given.internet).cloned().collect(),
        }
    }

    /// Everything either turns on.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self {
            camera_view: self.camera_view || other.camera_view,
            microphone: self.microphone || other.microphone,
            internet: self.internet.union(&other.internet).cloned().collect(),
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
        for s in &mut project.sources {
            if let SourceKind::Widget(w) = &mut s.kind {
                if self.internet.contains(&s.id) {
                    w.allow_internet = false;
                }
            }
        }
    }

    /// The one sentence said on opening a show whose file turned on what `self` names, which
    /// this computer has not agreed to. `None` when it names nothing.
    #[must_use]
    pub fn opening_sentence(&self) -> Option<String> {
        let mut what = Vec::new();
        let mut companion_switches = Vec::new();
        if self.camera_view {
            what.push("the companion looking through the camera".to_string());
            companion_switches.push("Allow AI to access live camera");
        }
        if self.microphone {
            what.push("listening through the microphone".to_string());
            companion_switches.push("Listen through microphone");
        }
        if !self.internet.is_empty() {
            let ids: Vec<&str> = self.internet.iter().map(String::as_str).collect();
            what.push(format!("internet weather for {}", and_list(&ids)));
        }
        if what.is_empty() {
            return None;
        }
        let mut places = Vec::new();
        if !companion_switches.is_empty() {
            places.push(format!(
                "{} in the AI Companion card",
                and_list(&companion_switches)
            ));
        }
        if !self.internet.is_empty() {
            places.push("Allow internet fetch (opt-in) in the widget's settings".to_string());
        }
        Some(format!(
            "This show's file turns on {}, but this computer has not agreed to that for this \
             show, so it stays off until you tick {}.",
            and_list(&what),
            places.join(" and ")
        ))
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
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// Every show's consents on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
}

impl ConsentBook {
    /// The book in the settings folder `dir`, noting the shows opened here before (once) when
    /// it was never written. Unreadable is empty: nothing agreed.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        let file = dir.join(FILE_NAME);
        let mut book: Self = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        if !book.migrated {
            book.opened_before = opened_here_before(dir);
            book.migrated = true;
            book.save(dir);
        }
        book
    }

    /// Writes the book whole into the settings folder `dir` (best effort, logged).
    pub fn save(&self, dir: &Path) {
        let written = toml::to_string(self)
            .map_err(|e| e.to_string())
            .and_then(|text| crate::settings::write_whole(&dir.join(FILE_NAME), &text));
        if let Err(e) = written {
            log::warn!("consents not kept: {e}");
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

/// The editor's side of the consents: where they are kept, what was last kept, and the
/// sentence opening a show said.
#[derive(Debug, Clone, Default)]
pub struct Keeper {
    /// The settings folder they are kept in (`None`: kept nowhere, as for a show never saved).
    pub dir: Option<PathBuf>,
    /// The show and what it turned on when they were last looked at.
    pub last: Option<(Option<PathBuf>, ShowConsents)>,
    /// What opening the show turned off, said once in the opening status.
    pub opening: Option<String>,
}

/// Turns off in `project`, opened from `path`, what its file turns on that this computer has
/// not agreed to for it, and says so in one sentence. A show never saved (no `path`) or with
/// no settings folder is left as it is: it was made here.
pub fn gate(project: &mut Project, path: Option<&Path>, dir: Option<&Path>) -> Option<String> {
    let (Some(path), Some(dir)) = (path, dir) else {
        return None;
    };
    let says = ShowConsents::of(project);
    if says.is_empty() {
        return None;
    }
    let key = show_key(path);
    let mut book = ConsentBook::load(dir);
    let (given, changed) = book.given(&key, &says);
    if changed {
        book.save(dir);
    }
    let off = says.without(&given);
    off.turn_off_in(project);
    off.opening_sentence()
}

/// Keeps what `project`, open from `path`, turns on as what this computer agrees to for it.
pub fn keep(project: &Project, path: &Path, dir: &Path) {
    let mut book = ConsentBook::load(dir);
    book.set(&show_key(path), ShowConsents::of(project));
    book.save(dir);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn all_on(c: &mut Project) {
        c.companion.allow_camera_view = true;
        c.companion.mic.enabled = true;
    }

    #[test]
    fn a_file_alone_turns_nothing_on_and_says_what_is_off() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("sent.lumap.toml");
        let mut p = Project::default();
        all_on(&mut p);
        let said = gate(&mut p, Some(&show), Some(dir.path())).unwrap();
        assert!(!p.companion.allow_camera_view && !p.companion.mic.enabled);
        assert!(said.contains("Allow AI to access live camera"), "{said}");
        assert!(said.contains("Listen through microphone"), "{said}");
        assert!(ConsentBook::load(dir.path()).migrated);
    }

    #[test]
    fn a_show_opened_here_before_keeps_its_consent_once_and_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("mine.lumap.toml");
        std::fs::write(&show, "").unwrap();
        let mut settings = crate::settings::Settings::default();
        settings.push_recent(&show);
        settings.save_to(&dir.path().join("settings.toml")).unwrap();
        let mut p = Project::default();
        all_on(&mut p);
        assert_eq!(gate(&mut p, Some(&show), Some(dir.path())), None);
        assert!(p.companion.allow_camera_view && p.companion.mic.enabled);
        let book = ConsentBook::load(dir.path());
        assert!(book.opened_before.is_empty());
        assert!(book.shows[&show_key(&show)].camera_view);
    }

    #[test]
    fn the_sentence_names_each_switch_once() {
        let mut off = ShowConsents {
            internet: ["weather".to_string()].into(),
            ..ShowConsents::default()
        };
        let said = off.opening_sentence().unwrap();
        assert!(said.contains("internet weather for weather"), "{said}");
        assert!(!said.contains("AI Companion"), "{said}");
        off.camera_view = true;
        let said = off.opening_sentence().unwrap();
        assert!(said.ends_with("widget's settings."), "{said}");
        assert_eq!(ShowConsents::default().opening_sentence(), None);
        assert_eq!(and_list(&["a", "b", "c"]), "a, b and c");
    }
}
