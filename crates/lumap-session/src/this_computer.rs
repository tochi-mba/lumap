//! What belongs to this computer and never to a show: the smart home's access tokens, the
//! apps whose notifications count as safety alerts, which addresses each show's rules may
//! call, and which cameras at an address lumap may open. Kept in `this-computer.toml` beside the
//! settings and `consents.toml`, readable by this user only (`lumap_control::platform::write_owner_only`).
//!
//! The file is plain text: whoever can read this user's files can read it, and nothing here
//! pretends otherwise. On Windows it is as private as its folder
//! (`lumap_control::platform::folder_is_private`). It is a file of its own, not a field of the settings, because the app
//! holds one copy of the settings and writes it whole, and because a saved report holds the
//! settings and must never hold this.
//!
//! A token is kept under the address it is for ([`lumap_control::webhook::address_of`]), so a
//! show that names one of its targets like yours and points it elsewhere never gets the token.

use lumap_core::notice_manners::Shows;
use lumap_core::smart_home::REDACTED;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

/// The file, inside the settings folder.
pub const FILE_NAME: &str = "this-computer.toml";

/// Held locked while the file is read and written again (see [`crate::folders::hold_lock`]).
pub const LOCK_FILE: &str = "this-computer.lock";

/// A token a show's file held that nobody has answered about. It is never used before a yes.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferedToken {
    /// The target's name in the show.
    pub name: String,
    /// The address it is for.
    pub address: String,
    /// The token itself.
    pub token: String,
}

impl fmt::Debug for OfferedToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfferedToken")
            .field("name", &self.name)
            .field("token", &REDACTED)
            .finish_non_exhaustive()
    }
}

/// A window that was shared here. Neither its title nor a page's address is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedHere {
    /// The program's file name, as the show has it.
    pub app: String,
    /// It was a web page lumap opened itself.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub page: bool,
}

/// An app whose notifications came here. Nothing any of them said is ever kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoticeApp {
    /// Its name, as it came first.
    pub name: String,
    /// What a person picked for it; `None` until somebody does, which shows its name only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
}

/// What this computer keeps for one show, by its file's full path.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowHere {
    /// The targets' addresses a person here said yes to, or typed here.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub addresses: BTreeSet<String>,
    /// The calls a person here said yes to, or typed here: where each goes and a fingerprint of
    /// what is sent (`state::private_here`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub calls: BTreeSet<String>,
    /// The calls a person here said no to: not asked about again.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub refused: BTreeSet<String>,
    /// Fingerprints of the tokens in this show's file the person did not want here.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub tokens_refused: BTreeSet<String>,
    /// The safety alert sources this show's file listed, until the person says whether they
    /// belong here: the next save takes them out of the file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub safety_offered: Vec<String>,
    /// The person answered about this show's safety alert sources.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub safety_answered: bool,
    /// The tokens this show's file held, until the person says whether to keep them: the next
    /// save takes them out of the file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tokens_offered: Vec<OfferedToken>,
    /// The Home Assistant addresses that say which home it is, by target id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub homes: BTreeMap<String, String>,
    /// The windows a person here put on this show's wall, by source id: only these are looked
    /// for when the show opens again.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub windows: BTreeMap<String, SharedHere>,
    /// Room shortcut secret keys kept on this computer only, by shortcut id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shortcut_keys: BTreeMap<String, String>,
    /// Inbound webhook secrets kept on this computer only, by hook id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hook_secrets: BTreeMap<String, String>,
    /// What a newer lumap keeps here that this one does not know: written back as it was.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl fmt::Debug for ShowHere {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShowHere")
            .field("addresses", &self.addresses.len())
            .field("calls", &self.calls.len())
            .field("refused", &self.refused.len())
            .field("safety_offered", &self.safety_offered)
            .finish_non_exhaustive()
    }
}

/// Everything in the file.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThisComputer {
    /// The apps and topics whose notifications are safety alerts here, whatever show is open.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub safety_sources: Vec<String>,
    /// Access tokens, by the address each is for.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tokens: BTreeMap<String, String>,
    /// The addresses of cameras, and of games' messages, a person here said yes to, typed here
    /// or picked from those found, whatever show is open (`state::private_here`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub addresses: BTreeSet<String>,
    /// Those a person here said no to: not asked about again. One that needs several addresses
    /// has them all in one line, with a space between.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub addresses_refused: BTreeSet<String>,
    /// Where a camera is whose password this computer remembers: scheme, host and port. The
    /// password itself is in the computer's own password store, never here.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub camera_passwords: BTreeSet<String>,
    /// The apps that sent notifications here and what each may put on the wall, by
    /// [`lumap_core::notice_manners::app_key`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub notice_apps: BTreeMap<String, NoticeApp>,
    /// Friends are here until this many seconds since 1970: names only on the wall.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub friends_until: Option<i64>,
    /// Persistent phone remote, notify-only, and MCP keys for this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_keys: Option<lumap_control::web::auth::PersistedRemoteKeys>,
    /// What is kept for each show, by [`crate::consents::show_key`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shows: BTreeMap<String, ShowHere>,
    /// What a newer lumap keeps here that this one does not know: written back as it was.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl fmt::Debug for ThisComputer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tokens: Vec<&str> = self.tokens.iter().map(|_| REDACTED).collect();
        f.debug_struct("ThisComputer")
            .field("safety_sources", &self.safety_sources)
            .field("tokens", &tokens)
            .field("addresses", &self.addresses.len())
            .field("camera_passwords", &self.camera_passwords.len())
            .field("shows", &self.shows.len())
            .finish_non_exhaustive()
    }
}

/// Where a file that makes no sense is kept (the last one only).
const ASIDE_NAME: &str = "this-computer.bad.toml";

/// What is said when the file made no sense and was kept as `{aside}`.
const SET_ASIDE: &str = "This computer's smart home and safety settings could not be read, so \
                         they were kept as {aside}: enter your access token, safety alert \
                         sources and camera passwords again. lumap asks you again about every camera at an address and \
                         everything else a show wants to call, and calls nothing until you say so.";

/// What is said when the file is there but cannot be read, or cannot be written, just now.
pub const NOT_NOW: &str = "This computer's smart home and safety settings (this-computer.toml) \
                           could not be read or written just now, so your change was not kept. \
                           Try again in a moment.";

/// What reading the file found.
#[allow(clippy::large_enum_variant)]
enum Found {
    Missing,
    Book(ThisComputer),
    /// It made no sense and was set aside; the sentence says so.
    SetAside(String),
}

/// The file as it is now. `Err` when it is there but cannot be read: nothing may be written over
/// it.
fn read(dir: &Path) -> Result<Found, String> {
    let file = dir.join(FILE_NAME);
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Found::Missing),
        Err(e) => return Err(e.to_string()),
    };
    // Letters that are not UTF-8 are damage like any other, not a file to try again for ever.
    if let Some(found) = parsed(&bytes) {
        return Ok(Found::Book(found));
    }
    // Renamed, not copied: it stays as private as it was. Why it made no sense is not logged:
    // the parser quotes the line, which may hold a token.
    std::fs::rename(&file, dir.join(ASIDE_NAME)).map_err(|e| e.to_string())?;
    log::warn!("{FILE_NAME} could not be read; kept as {ASIDE_NAME}");
    Ok(Found::SetAside(SET_ASIDE.replace("{aside}", ASIDE_NAME)))
}

/// What the file's `bytes` say, when they make sense.
fn parsed(bytes: &[u8]) -> Option<ThisComputer> {
    toml::from_str(std::str::from_utf8(bytes).ok()?).ok()
}

/// Said when the file was gone while lumap had read it before.
const GONE: &str = "This computer's smart home and safety settings file (this-computer.toml) was \
                    gone. lumap wrote back what it had read before.";

/// Said when the file made no sense while lumap had read it well before.
const PUT_BACK: &str = "This computer's smart home and safety settings file was damaged. lumap \
                        wrote back what it had read before and kept the damaged one as \
                        this-computer.bad.toml.";

impl ThisComputer {
    /// What the file in the settings folder `dir` says, with a sentence for the person when it
    /// made no sense. Nothing is allowed that could not be read.
    ///
    /// # Errors
    /// The file is there and cannot be read just now.
    pub fn open(dir: &Path) -> Result<(Self, Option<String>), String> {
        Ok(match read(dir)? {
            Found::Missing => (Self::default(), None),
            Found::Book(book) => (book, None),
            Found::SetAside(said) => (Self::default(), Some(said)),
        })
    }

    /// [`Self::open`], with nothing in it when it cannot be read.
    #[must_use]
    pub fn load(dir: &Path) -> (Self, Option<String>) {
        Self::open(dir).unwrap_or_default()
    }

    /// What the file in the settings folder `dir` says at this moment, touching nothing: `None`
    /// when it is gone, cannot be read or makes no sense.
    #[must_use]
    pub fn on_disk(dir: &Path) -> Option<Self> {
        parsed(&std::fs::read(dir.join(FILE_NAME)).ok()?)
    }

    /// Takes out the shows nothing is kept for, as the file is written.
    pub fn drop_empty(&mut self) {
        self.shows.retain(|_, show| *show != ShowHere::default());
    }

    /// Reads the file again for somebody who has read it before: `self` stays as it is when the
    /// file is gone or cannot be read, and is written back when the file makes no sense. Returns
    /// what to say, if anything.
    pub fn refresh(&mut self, dir: &Path) -> Option<String> {
        match read(dir) {
            Ok(Found::Book(book)) => {
                *self = book;
                None
            }
            Ok(Found::Missing) => None,
            Ok(Found::SetAside(said)) => {
                if *self == Self::default() {
                    return Some(said);
                }
                let last = self.clone();
                let wait = std::time::Duration::ZERO;
                match Self::change_from(dir, &last.clone(), wait, |now| *now = last) {
                    Ok(_) => Some(PUT_BACK.to_string()),
                    Err(_) => Some(said),
                }
            }
            Err(e) => {
                log::warn!("{FILE_NAME} could not be read, what was read before stays: {e}");
                None
            }
        }
    }

    /// Reads the file again under its lock, makes `change` to it and writes it whole, so what
    /// another lumap kept meanwhile stays. Returns it as written.
    ///
    /// # Errors
    /// [`NOT_NOW`] when nothing was written.
    pub fn change(dir: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, String> {
        Self::change_from(dir, &Self::default(), crate::consents::LOCK_WAIT, change)
            .map(|(now, _)| now)
    }

    /// [`Self::change`] by somebody who read the file as `last` before: a file that is gone or
    /// makes no sense now is taken to say that, and the sentence for the person comes back too.
    /// So a change never drops every token, yes and safety alert source with it.
    ///
    /// # Errors
    /// [`NOT_NOW`] when nothing was written, the file being held for longer than `wait` among
    /// the reasons.
    pub fn change_from(
        dir: &Path,
        last: &Self,
        wait: std::time::Duration,
        change: impl FnOnce(&mut Self),
    ) -> Result<(Self, Option<String>), String> {
        let kept = crate::consents::wait_for_lock(&dir.join(LOCK_FILE), wait).and_then(|_held| {
            let (mut now, before, said) = match read(dir)? {
                Found::Missing => {
                    let said = (*last != Self::default()).then(|| GONE.to_string());
                    (last.clone(), Some(Self::default()), said)
                }
                Found::Book(book) => (book.clone(), Some(book), None),
                Found::SetAside(said) if *last == Self::default() => {
                    (Self::default(), Some(Self::default()), Some(said))
                }
                Found::SetAside(_) => (last.clone(), None, Some(PUT_BACK.to_string())),
            };
            change(&mut now);
            now.drop_empty();
            if before.as_ref() != Some(&now) {
                // Through a table: its plain values are written before its tables, whatever
                // a newer lumap added.
                let table = toml::Table::try_from(&now).map_err(|e| e.to_string())?;
                let text = toml::to_string(&table).map_err(|e| e.to_string())?;
                lumap_control::platform::write_owner_only(&dir.join(FILE_NAME), &text)
                    .map_err(|e| e.to_string())?;
            }
            Ok((now, said))
        });
        kept.map_err(|e| {
            log::warn!("{FILE_NAME} not written: {e}");
            NOT_NOW.to_string()
        })
    }

    /// The token for `address`, when this computer has one.
    #[must_use]
    pub fn token(&self, address: &str) -> Option<&str> {
        self.tokens.get(address).map(String::as_str)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_what_another_lumap_wrote_and_is_never_printed() {
        let dir = tempfile::tempdir().unwrap();
        ThisComputer::change(dir.path(), |c| {
            c.tokens.insert("http://a:80".into(), "SECRET".into());
        })
        .unwrap();
        // A second lumap that read nothing yet.
        let now =
            ThisComputer::change(dir.path(), |c| c.safety_sources = vec!["Bell".into()]).unwrap();
        assert_eq!(now.token("http://a:80"), Some("SECRET"));
        assert_eq!(ThisComputer::load(dir.path()), (now.clone(), None));
        assert!(!format!("{now:?}").contains("SECRET"));
        // Nothing half-written is left beside it.
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().all(|n| !n.contains(".tmp")), "{names:?}");
    }

    #[test]
    fn a_file_that_makes_no_sense_is_set_aside_and_allows_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE_NAME), "tokens = [half").unwrap();
        let (now, said) = ThisComputer::load(dir.path());
        assert_eq!(now, ThisComputer::default());
        assert!(said.unwrap().contains("this-computer.bad"));
        assert!(!dir.path().join(FILE_NAME).exists());
    }

    #[test]
    fn letters_that_are_not_utf_8_are_damage_and_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = b"safety_sources = [\"Caf\xe9\"]\n";
        std::fs::write(dir.path().join(FILE_NAME), bytes).unwrap();
        let (now, said) = ThisComputer::open(dir.path()).unwrap();
        assert_eq!(now, ThisComputer::default());
        assert!(said.unwrap().contains(ASIDE_NAME));
        assert_eq!(std::fs::read(dir.path().join(ASIDE_NAME)).unwrap(), bytes);
        // From here on it can be written again.
        ThisComputer::change(dir.path(), |c| c.safety_sources = vec!["Bell".into()]).unwrap();
    }

    #[test]
    fn a_change_after_the_file_went_keeps_what_was_read_before() {
        let dir = tempfile::tempdir().unwrap();
        let last = ThisComputer::change(dir.path(), |c| {
            c.tokens.insert("http://a:80".into(), "SECRET".into());
            c.safety_sources = vec!["Smoke alarm".into()];
        })
        .unwrap();
        std::fs::remove_file(dir.path().join(FILE_NAME)).unwrap();
        assert_eq!(ThisComputer::on_disk(dir.path()), None);
        let wait = std::time::Duration::ZERO;
        let add = |c: &mut ThisComputer| c.safety_sources.push("Bell".into());
        let (_, said) = ThisComputer::change_from(dir.path(), &last, wait, add).unwrap();
        assert_eq!(said.as_deref(), Some(GONE));
        let now = ThisComputer::on_disk(dir.path()).unwrap();
        assert_eq!(now.token("http://a:80"), Some("SECRET"));
        assert_eq!(now.safety_sources, ["Smoke alarm", "Bell"]);
    }

    #[test]
    fn what_a_newer_lumap_keeps_is_written_back() {
        let dir = tempfile::tempdir().unwrap();
        let newer =
            "later = 1\n\n[shows.a]\nsafety_answered = true\nsoon = \"x\"\n\n[more]\nb = 2\n";
        std::fs::write(dir.path().join(FILE_NAME), newer).unwrap();
        ThisComputer::change(dir.path(), |c| {
            c.tokens.insert("http://a:80".into(), "SECRET".into());
        })
        .unwrap();
        let text = std::fs::read_to_string(dir.path().join(FILE_NAME)).unwrap();
        let read: toml::Table = toml::from_str(&text).unwrap();
        assert_eq!(read["later"].as_integer(), Some(1));
        assert_eq!(read["more"]["b"].as_integer(), Some(2));
        assert_eq!(read["shows"]["a"]["soon"].as_str(), Some("x"));
        assert_eq!(read["tokens"]["http://a:80"].as_str(), Some("SECRET"));
    }

    #[test]
    fn nothing_is_written_while_another_lumap_holds_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let held = crate::folders::hold_lock(&dir.path().join(LOCK_FILE)).unwrap();
        let why = ThisComputer::change(dir.path(), |c| c.safety_sources = vec!["Bell".into()]);
        assert_eq!(why.unwrap_err(), NOT_NOW);
        assert!(!dir.path().join(FILE_NAME).exists());
        drop(held);
    }
}
