//! Consent and path-safety checks for local files named by a widget in a shared show.
//!
//! Encodes the recommended policy and Decision D12 from `todo/a-sent-shows-widget-files-ask-first.md`:
//! - A clean relative file inside the show's own folder (no `..`, no escaping symlink) is read
//!   without asking because it came with the show.
//! - Any file outside the show folder (absolute, `..` traversal, or symlink leading out) needs
//!   explicit owner consent on **this computer**. Opening the same show on another computer asks
//!   again.
//! - Only the owner at lumap (`ConsentActor::OwnerAtEditor`) can grant or revoke consent.
//!   MCP, the lab, SDK clients, and automation can never grant it (Decision D12).
//! - While waiting or refused, widgets show their quiet empty state on the wall and expose
//!   nothing of the file to MCP or the lab.
//!
//! Pure, deterministic, no filesystem I/O, no platform `cfg`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Exact text for the positive consent button (accessible name appends the file name).
pub const SHOW_IT_LABEL: &str = "Show it";

/// Exact text for the negative consent button (accessible name appends the file name).
pub const NOT_THIS_ONE_LABEL: &str = "Not this one";

/// Who attempted to answer a widget-file consent prompt (Decision D12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsentActor {
    /// A real person clicking in lumap's own editor window.
    OwnerAtEditor,
    /// An MCP tool client (program).
    Mcp,
    /// The lab harness or test client (program).
    Lab,
    /// An SDK client (program).
    Sdk,
    /// Any other automated script or rule (program).
    Automation,
}

impl ConsentActor {
    /// True only for the owner at lumap's editor window.
    #[must_use]
    pub const fn is_owner(self) -> bool {
        matches!(self, Self::OwnerAtEditor)
    }
}

/// Stored owner decision for one widget file on one computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsentAnswer {
    /// Owner pressed "Show it".
    ShowIt,
    /// Owner pressed "Not this one".
    NotThisOne,
}

/// Structural classification of a file path named by a widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathClass {
    /// Clean file inside or below the show's folder (no `..`, no escaping symlink).
    BesideShow,
    /// Path sits outside the show's folder and requires explicit owner consent on this machine.
    OutsideShow,
    /// Path attempts parent traversal (`..`) and requires explicit owner consent if ever allowed.
    EscapesTraversal,
    /// On-disk symlink resolved outside the show's folder.
    EscapesSymlink,
    /// Unsafe or non-local path (empty, control chars, UNC share, or URL scheme).
    UnsafeNonLocal,
}

/// Classifies `requested_path` relative to `show_dir` without touching the filesystem.
///
/// Pass `symlink_escapes = true` when an on-disk symlink check found that the target resolves
/// outside `show_dir`.
#[must_use]
pub fn classify_widget_file(
    show_dir: &str,
    requested_path: &str,
    symlink_escapes: bool,
) -> PathClass {
    let raw = requested_path.trim();
    if is_unsafe_non_local(raw) {
        return PathClass::UnsafeNonLocal;
    }
    if symlink_escapes {
        return PathClass::EscapesSymlink;
    }
    let req_parts = split_parts(raw);
    if req_parts.iter().any(|p| *p == "..") {
        return PathClass::EscapesTraversal;
    }
    if is_absolute_like(raw) {
        let base_parts = split_parts(show_dir);
        if !base_parts.is_empty()
            && is_absolute_like(show_dir.trim())
            && req_parts.len() > base_parts.len()
            && req_parts[..base_parts.len()] == base_parts[..]
        {
            return PathClass::BesideShow;
        }
        return PathClass::OutsideShow;
    }
    PathClass::BesideShow
}

/// Extracts just the trailing file name (or the trimmed path if no separator exists).
#[must_use]
pub fn file_name_of(path: &str) -> String {
    let trimmed = path.trim();
    let parts = split_parts(trimmed);
    parts
        .last()
        .map_or_else(|| trimmed.to_owned(), |s| (*s).to_owned())
}

/// Formats a path the way a person says it: up to the last two folders and the file name.
///
/// Example: `"/home/alex/Documents/notes/todo.txt"` -> `"Documents, notes, todo.txt"`.
#[must_use]
pub fn human_path_label(path: &str) -> String {
    let parts: Vec<&str> = split_parts(path.trim())
        .into_iter()
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect();
    if parts.is_empty() {
        return path.trim().to_owned();
    }
    let start = parts.len().saturating_sub(3);
    parts[start..].join(", ")
}

/// Exact question copy shown on the widget settings and in the consents list.
#[must_use]
pub fn consent_question(path: &str) -> String {
    let short = human_path_label(path);
    format!("This show wants to put a file from this computer on the wall: {short}. Show it?")
}

/// Accessible name for the positive button including the file name.
#[must_use]
pub fn show_it_button_label(path: &str) -> String {
    format!("{SHOW_IT_LABEL}: {}", file_name_of(path))
}

/// Accessible name for the negative button including the file name.
#[must_use]
pub fn not_this_one_button_label(path: &str) -> String {
    format!("{NOT_THIS_ONE_LABEL}: {}", file_name_of(path))
}

/// Key tying a stored answer to one show, one normalised file path, and one computer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct WidgetFileConsentKey {
    /// Identifier of this computer (so copying a show to another PC asks again).
    pub machine_id: String,
    /// Stable key identifying the show file or folder.
    pub show_key: String,
    /// Canonicalised or normalised path string.
    pub file_path: String,
}

impl WidgetFileConsentKey {
    /// Creates a normalised consent key.
    #[must_use]
    pub fn new(machine_id: &str, show_key: &str, file_path: &str) -> Self {
        Self {
            machine_id: machine_id.trim().to_owned(),
            show_key: normalize_slashes(show_key.trim()),
            file_path: normalize_slashes(file_path.trim()),
        }
    }
}

/// Decision returned before a widget loader may read or expose a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileReadOutcome {
    /// File may be read and drawn on the wall.
    Allow,
    /// Show quiet empty state and ask the owner in editor settings (never on the wall).
    AskOwner {
        /// Plain-English consent question.
        question: String,
        /// Accessible label for the accept button.
        show_label: String,
        /// Accessible label for the refuse button.
        refuse_label: String,
        /// Full path for hover text and copying in the editor only.
        full_path: String,
    },
    /// During a live show nothing is asked; keep the widget empty and explain in status line.
    WaitQuietInLiveShow {
        /// Status line note for the owner (never drawn on the wall).
        owner_status: String,
    },
    /// Owner previously declined this file.
    Denied,
    /// Path is non-local or structurally unsafe and is always refused.
    RefusedUnsafe {
        /// Short refusal reason.
        reason: &'static str,
    },
}

impl FileReadOutcome {
    /// True only when the file contents may be read, rendered, or returned to MCP/lab views.
    #[must_use]
    pub const fn can_read_contents(&self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// Serializable per-computer consent book for external widget files.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WidgetFileConsents {
    entries: BTreeMap<WidgetFileConsentKey, ConsentAnswer>,
}

impl WidgetFileConsents {
    /// Creates an empty consent book.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of stored answers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no answers have been stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Stores an owner's answer for a widget file on this computer.
    ///
    /// Refuses non-owner actors (MCP, lab, SDK, automation) under Decision D12.
    pub fn set_answer(
        &mut self,
        actor: ConsentActor,
        key: WidgetFileConsentKey,
        answer: ConsentAnswer,
    ) -> Result<(), &'static str> {
        if !actor.is_owner() {
            return Err("Only the owner at lumap can allow or refuse a widget file.");
        }
        self.entries.insert(key, answer);
        Ok(())
    }

    /// Revokes any stored consent immediately so the widget clears from the wall at once.
    ///
    /// Refuses non-owner actors under Decision D12.
    pub fn revoke(
        &mut self,
        actor: ConsentActor,
        key: &WidgetFileConsentKey,
    ) -> Result<bool, &'static str> {
        if !actor.is_owner() {
            return Err("Only the owner at lumap can change a widget file consent.");
        }
        Ok(self.entries.remove(key).is_some())
    }

    /// Evaluates whether a widget may read `requested_path` right now.
    #[must_use]
    pub fn check_read(
        &self,
        machine_id: &str,
        show_key: &str,
        show_dir: &str,
        requested_path: &str,
        symlink_escapes: bool,
        live_show_running: bool,
    ) -> FileReadOutcome {
        let class = classify_widget_file(show_dir, requested_path, symlink_escapes);
        match class {
            PathClass::UnsafeNonLocal => {
                return FileReadOutcome::RefusedUnsafe {
                    reason: "Only local regular files on this computer are allowed.",
                };
            }
            PathClass::BesideShow => return FileReadOutcome::Allow,
            PathClass::OutsideShow | PathClass::EscapesTraversal | PathClass::EscapesSymlink => {}
        }

        let key = WidgetFileConsentKey::new(machine_id, show_key, requested_path);
        match self.entries.get(&key).copied() {
            Some(ConsentAnswer::ShowIt) => FileReadOutcome::Allow,
            Some(ConsentAnswer::NotThisOne) => FileReadOutcome::Denied,
            None if live_show_running => FileReadOutcome::WaitQuietInLiveShow {
                owner_status: format!(
                    "Waiting for permission to show {}.",
                    file_name_of(requested_path)
                ),
            },
            None => FileReadOutcome::AskOwner {
                question: consent_question(requested_path),
                show_label: show_it_button_label(requested_path),
                refuse_label: not_this_one_button_label(requested_path),
                full_path: requested_path.trim().to_owned(),
            },
        }
    }
}

fn is_unsafe_non_local(path: &str) -> bool {
    if path.is_empty() || path.chars().any(char::is_control) {
        return true;
    }
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("\\\\")
        || lower.starts_with("//")
    {
        return true;
    }
    false
}

fn is_absolute_like(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/')
        || path.starts_with('\\')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

fn split_parts(path: &str) -> Vec<&str> {
    path.split(['/', '\\'])
        .filter(|seg| !seg.is_empty())
        .collect()
}

fn normalize_slashes(path: &str) -> String {
    path.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_beside_the_show_read_without_asking_while_escapes_ask() {
        let book = WidgetFileConsents::new();
        let ok_rel = book.check_read(
            "pc-1",
            "show-a",
            "/shows/demo",
            "notes/todo.txt",
            false,
            false,
        );
        assert!(ok_rel.can_read_contents());

        let ok_abs = book.check_read(
            "pc-1",
            "show-a",
            "/shows/demo",
            "/shows/demo/notes/todo.txt",
            false,
            false,
        );
        assert!(ok_abs.can_read_contents());

        let outside = book.check_read(
            "pc-1",
            "show-a",
            "/shows/demo",
            "/home/alex/Documents/todo.txt",
            false,
            false,
        );
        assert!(!outside.can_read_contents());
        assert!(matches!(outside, FileReadOutcome::AskOwner { .. }));

        let traversal = book.check_read(
            "pc-1",
            "show-a",
            "/shows/demo",
            "../secret/todo.txt",
            false,
            false,
        );
        assert!(!traversal.can_read_contents());

        let symlink = book.check_read("pc-1", "show-a", "/shows/demo", "link.txt", true, false);
        assert!(!symlink.can_read_contents());

        let unc = book.check_read(
            "pc-1",
            "show-a",
            "/shows/demo",
            "\\\\host\\share\\a.txt",
            false,
            false,
        );
        assert!(matches!(unc, FileReadOutcome::RefusedUnsafe { .. }));
    }

    #[test]
    fn only_owner_can_grant_or_revoke_and_consent_is_per_computer() {
        let mut book = WidgetFileConsents::new();
        let key_pc1 = WidgetFileConsentKey::new("pc-1", "show-a", "/home/alex/Documents/todo.txt");
        for non_owner in [
            ConsentActor::Mcp,
            ConsentActor::Lab,
            ConsentActor::Sdk,
            ConsentActor::Automation,
        ] {
            assert!(book
                .set_answer(non_owner, key_pc1.clone(), ConsentAnswer::ShowIt)
                .is_err());
        }
        assert!(book
            .set_answer(
                ConsentActor::OwnerAtEditor,
                key_pc1.clone(),
                ConsentAnswer::ShowIt
            )
            .is_ok());

        // Allowed on pc-1, still asks on pc-2.
        assert!(book
            .check_read(
                "pc-1",
                "show-a",
                "/shows/demo",
                "/home/alex/Documents/todo.txt",
                false,
                false
            )
            .can_read_contents());
        assert!(matches!(
            book.check_read(
                "pc-2",
                "show-a",
                "/shows/demo",
                "/home/alex/Documents/todo.txt",
                false,
                false
            ),
            FileReadOutcome::AskOwner { .. }
        ));

        // Revoking removes access immediately.
        assert_eq!(book.revoke(ConsentActor::OwnerAtEditor, &key_pc1), Ok(true));
        assert!(!book
            .check_read(
                "pc-1",
                "show-a",
                "/shows/demo",
                "/home/alex/Documents/todo.txt",
                false,
                false
            )
            .can_read_contents());
    }

    #[test]
    fn live_show_waits_quietly_and_declined_answer_is_remembered() {
        let mut book = WidgetFileConsents::new();
        let live = book.check_read(
            "pc-1",
            "show-a",
            "/shows/demo",
            "/tmp/list.txt",
            false,
            true,
        );
        assert!(matches!(live, FileReadOutcome::WaitQuietInLiveShow { .. }));
        assert!(!live.can_read_contents());

        let key = WidgetFileConsentKey::new("pc-1", "show-a", "/tmp/list.txt");
        assert!(book
            .set_answer(ConsentActor::OwnerAtEditor, key, ConsentAnswer::NotThisOne)
            .is_ok());
        assert_eq!(
            book.check_read(
                "pc-1",
                "show-a",
                "/shows/demo",
                "/tmp/list.txt",
                false,
                false
            ),
            FileReadOutcome::Denied
        );
    }

    #[test]
    fn human_labels_and_accessible_button_names_match_todo_copy() {
        let path = "/home/alex/Documents/notes/todo.txt";
        assert_eq!(human_path_label(path), "Documents, notes, todo.txt");
        assert_eq!(
            consent_question(path),
            "This show wants to put a file from this computer on the wall: Documents, notes, todo.txt. Show it?"
        );
        assert_eq!(show_it_button_label(path), "Show it: todo.txt");
        assert_eq!(not_this_one_button_label(path), "Not this one: todo.txt");
    }
}
