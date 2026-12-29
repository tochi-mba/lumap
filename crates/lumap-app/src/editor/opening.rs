//! Opening a show, and what a person is told when its file will not open.
//!
//! Every way in (the Menu, a file dropped on the window, the recent list, the playlist, a
//! double-click and `lumap show`) says why through [`said`]: a plain first sentence and a next
//! step, with the parser's own words after them. A show that will not open when lumap starts
//! never ends lumap: the window opens on the welcome page with a card ([`NotOpened`]) that names
//! the file, says why, and offers what is left of the show: its autosave and its newest earlier
//! version, each only when there is one. None of it changes the file that would not open.

use super::{resume, untitled_show, with_room_file, Editor, Launch, LumapApp, Pending};
use crate::settings::Settings;
use lumap_core::project::{Project, ProjectError};
use lumap_session::versions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Said when the card's show cannot be opened over one with edits nobody saved.
pub const SAVE_FIRST: &str =
    "The show that is open has changes nobody saved. Save it first, then try again.";

/// Why a show did not open, for a person who barely uses computers.
#[must_use]
pub fn why(e: &ProjectError) -> &'static str {
    match e {
        ProjectError::Io(io) => match io.kind() {
            ErrorKind::NotFound => {
                "The file is not there any more. It may have been moved or its drive unplugged."
            }
            ErrorKind::PermissionDenied => {
                "This computer does not let lumap read the file. It may belong to someone else, \
                 or another program may be holding it."
            }
            ErrorKind::InvalidData => {
                "The file is damaged: it does not hold text the way a lumap show does."
            }
            _ => "The file could not be read. Its disk or drive may have stopped answering.",
        },
        ProjectError::TooNew { .. } => {
            "This show was made with a newer lumap. Update lumap to open it."
        }
        _ => "The file is damaged: something in it is not written the way lumap writes it.",
    }
}

/// What to do about it, when there is no card with buttons to say so.
#[must_use]
pub fn next_step(e: &ProjectError) -> &'static str {
    match e {
        ProjectError::Io(io) if io.kind() == ErrorKind::NotFound => {
            "Plug its drive in again, or choose Menu > Open and find where it is now."
        }
        ProjectError::Io(_) => "Check the drive it is on, then open it again.",
        ProjectError::TooNew { .. } => "Menu > Settings has the update. The file was not changed.",
        _ => {
            "The file was not changed. To get the show back, close lumap and double-click the file: \
             lumap then offers its autosave and its newest earlier version, when it has them."
        }
    }
}

/// The file's own name, as a person knows it.
#[must_use]
pub fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The first sentence of every message about a show that did not open.
#[must_use]
pub fn could_not_open(path: &Path) -> String {
    format!("lumap could not open {}.", name_of(path))
}

/// What the parser or the system said, with where the file is: for an expert, and the log.
#[must_use]
pub fn details(path: &Path, e: &ProjectError) -> String {
    format!("{}: {e}", path.display())
}

/// The whole message where there is no card: which file, why, what to do, then the details.
#[must_use]
pub fn said(path: &Path, e: &ProjectError) -> String {
    format!(
        "{} {} {}\n\nDetails: {}",
        could_not_open(path),
        why(e),
        next_step(e),
        details(path, e)
    )
}

/// A show that did not open when lumap started, and what is left of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotOpened {
    /// The file that would not open.
    pub path: PathBuf,
    /// Why, in plain words.
    pub why: &'static str,
    /// The parser's or the system's own words.
    pub details: String,
    /// Its autosave, when one reads as a show, and when that was written ("Today 21:40").
    pub autosave: Option<(PathBuf, String)>,
    /// When its newest earlier version that reads is from, when there is one.
    pub earlier: Option<String>,
}

/// What a person chose on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Open what the autosave holds.
    Autosave,
    /// Open the newest earlier version.
    Earlier,
    /// Pick another show file.
    Another,
    /// Start an empty show.
    New,
    /// Put the card away.
    Close,
}

impl NotOpened {
    /// What is known of the show at `path` that failed to open with `e`.
    #[must_use]
    pub fn of(path: &Path, e: &ProjectError) -> Self {
        // Never the unsaved work of another show this file held before: it is not this show's.
        let autosave = crate::autosave::recoverable(path)
            .filter(|auto| !crate::autosave::is_replaced(path, auto))
            .map(|auto| {
                let when = written(&auto);
                (auto, when)
            });
        Self {
            path: path.to_path_buf(),
            why: why(e),
            details: details(path, e),
            autosave,
            earlier: versions::newest_that_reads(path).map(|(_, when, _)| when),
        }
    }

    /// The card's first sentence.
    #[must_use]
    pub fn headline(&self) -> String {
        could_not_open(&self.path)
    }

    /// The button that opens the autosave, when there is one.
    #[must_use]
    pub fn autosave_button(&self) -> Option<String> {
        let (_, when) = self.autosave.as_ref()?;
        let when = versions::words::in_a_sentence(when);
        Some(format!("Open the autosave from {when}"))
    }

    /// The button that opens the newest earlier version, when there is one.
    #[must_use]
    pub fn earlier_button(&self) -> Option<String> {
        let when = versions::words::in_a_sentence(self.earlier.as_ref()?);
        Some(format!("Open the earlier version from {when}"))
    }
}

/// When the file at `path` was last written, as a person says it.
fn written(path: &Path) -> String {
    let at = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let offset = versions::Store::of(path).offset();
    versions::words::when(at, versions::now_secs(), offset, false)
}

/// The show lumap starts with, with an autosave of it on offer, or with what was open put back
/// after lumap started itself again. A show that will not open leaves lumap with the one it
/// starts with when none is named, and what the welcome page says about the one that failed.
pub(super) fn first_show(launch: &Launch, settings: &Settings) -> (Editor, Option<NotOpened>) {
    // `lumap show` with no file: the show opened last.
    let last = launch
        .show
        .then(|| settings.existing_recent().into_iter().next());
    let mut trouble = None;
    let editor = match launch.project.as_ref().or(last.flatten().as_ref()) {
        Some(path) => match Editor::open(path) {
            Ok(mut editor) => {
                if let Some(auto) = crate::autosave::recoverable(path) {
                    editor.offer_recovery(auto);
                }
                if let Some(resumed) = &launch.resumed {
                    resume(&mut editor, resumed);
                }
                editor
            }
            Err(e) => {
                log::error!("the show did not open: {}", details(path, &e));
                trouble = Some(NotOpened::of(path, &e));
                untitled_show()
            }
        },
        None if launch.new_show && launch.resumed.is_none() => {
            Editor::new(Project::default(), None)
        }
        None => {
            let mut editor = untitled_show();
            if let Some(resumed) = &launch.resumed {
                resume(&mut editor, resumed);
            }
            editor
        }
    };
    (with_room_file(editor), trouble)
}

/// `launch` as the window is started with it once `editor` is the show: with no show to go live
/// with (none named, or one that did not open), the editor opens and nothing goes live, so no
/// projector shows anything. A restart in the middle of a show whose file then does not open
/// (`trouble`) has nothing to go back to either: what was live is not put on the show lumap
/// starts with instead.
pub(super) fn launch_with(
    launch: &Launch,
    editor: &Editor,
    trouble: Option<&NotOpened>,
    settings: &Settings,
) -> Launch {
    let mut launch_for_app = launch.clone();
    if trouble.is_some() {
        launch_for_app.resumed = None;
    }
    launch_for_app.show &= editor.path.is_some();
    launch_for_app.start_up &= editor.path.is_some();
    launch_for_app.osc_port = Some(launch.osc_port.unwrap_or(settings.osc_port));
    launch_for_app
}

impl LumapApp {
    /// Whether lumap starts on the welcome page: always when the show it was started with did
    /// not open, with the card about it.
    pub(super) fn welcome(&mut self, launch: &Launch, trouble: Option<NotOpened>) {
        self.panels.home = trouble.is_some()
            || (!launch.new_show
                && !launch.open_show
                && launch.project.is_none()
                && !self.settings.skip_welcome);
        self.not_opened = trouble;
    }

    /// Opens the show at `path` in place of the one that is open. False, with why on the screen,
    /// when it will not open: the open show is still there.
    pub(super) fn open_show(&mut self, path: &Path) -> bool {
        match Editor::open_with(path, self.editor.cameras.clone()) {
            Ok(mut e) => {
                if let Some(auto) = crate::autosave::recoverable(path) {
                    e.recovery = Some(auto);
                }
                self.put_opened(e);
                true
            }
            Err(e) => {
                log::warn!("the show did not open: {}", details(path, &e));
                self.panels.error = Some(said(path, &e));
                false
            }
        }
    }

    /// Makes `opened` the show, in place of the one that is open.
    fn put_opened(&mut self, mut opened: Editor) {
        self.record_ends_with_its_show();
        self.reset_placed_check();
        opened.adopt_services(&mut self.editor);
        super::room_file::switch_for_open(&mut opened, &self.editor);
        self.editor = opened;
        self.canvas.reset_view();
        self.panels.home = false;
        self.not_opened = None;
        self.set_initial_workspace();
        self.note_recent();
    }

    /// The card about the show that did not open, each frame: what was chosen on it is done,
    /// and the card goes once the welcome page does.
    pub(super) fn not_opened_frame(&mut self, chosen: Option<Choice>) {
        if !self.panels.home {
            self.not_opened = None;
        }
        let (Some(choice), Some(card)) = (chosen, self.not_opened.clone()) else {
            return;
        };
        match choice {
            Choice::Close => self.not_opened = None,
            Choice::Another => self.open_dialog(),
            Choice::New => {
                self.not_opened = None;
                self.request(Pending::New);
            }
            Choice::Autosave | Choice::Earlier if self.editor.dirty => {
                self.editor.problem(SAVE_FIRST);
            }
            Choice::Autosave => self.open_autosave_of(&card),
            Choice::Earlier => self.open_earlier_of(&card),
        }
    }

    /// Opens what the autosave of the card's show holds, as the show at that file: not saved
    /// yet, so the file that would not open is as it was until somebody saves over it.
    fn open_autosave_of(&mut self, card: &NotOpened) {
        let Some((auto, when)) = card.autosave.clone() else {
            return;
        };
        let cameras = self.editor.cameras.clone();
        let mut opened = Editor::with_cameras(Project::default(), Some(card.path.clone()), cameras);
        opened.offer_recovery(auto);
        if opened.recover() {
            opened.hold_opened_autosave();
            let when = versions::words::in_a_sentence(&when);
            // What opening it turned off or put right is still said, after what it is.
            let more = opened
                .status
                .trim_start_matches(crate::editor::state::RECOVERED)
                .trim_start_matches('.')
                .trim()
                .to_string();
            opened.status = format!(
                "This is the autosave from {when}. {} was not changed: save to put this in \
                 its place. {more}",
                name_of(&card.path)
            )
            .trim_end()
            .to_string();
            self.put_opened(opened);
        } else {
            self.panels.error = Some(format!(
                "The autosave could not be opened either. {}",
                opened.status
            ));
        }
    }

    /// Opens the newest earlier version of the card's show, as the show at that file: not saved
    /// yet, so the file that would not open is as it was until somebody saves over it.
    fn open_earlier_of(&mut self, card: &NotOpened) {
        let cameras = self.editor.cameras.clone();
        let Some(opened) = Editor::open_newest_version(&card.path, cameras) else {
            self.panels.error = Some("The earlier version could not be read any more.".into());
            return;
        };
        self.put_opened(opened);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::SCHEMA_VERSION;

    /// The error opening a file holding `text` ends in.
    fn opening(text: Option<&[u8]>) -> (tempfile::TempDir, PathBuf, ProjectError) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Birthday.lumap.toml");
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        let e = Project::load(&path).unwrap_err();
        (dir, path, e)
    }

    #[test]
    fn each_kind_of_failure_is_said_in_plain_words_with_a_next_step() {
        let newer = format!("schema_version = {}\n", SCHEMA_VERSION + 1);
        for (text, plain, next) in [
            (
                Some(&b"this is [not a show"[..]),
                "is damaged",
                "was not changed",
            ),
            (None, "not there any more", "Menu > Open"),
            (Some(newer.as_bytes()), "newer lumap", "update"),
            (Some(&[0xff, 0xfe, 0x00][..]), "is damaged", "drive"),
        ] {
            let (_dir, path, e) = opening(text);
            let all = said(&path, &e);
            assert!(
                all.starts_with("lumap could not open Birthday.lumap.toml. "),
                "{all}"
            );
            assert!(all.contains(plain) && all.contains(next), "{all}");
            // The first paragraph is for a person: the parser's words come after it.
            let (first, rest) = all.split_once("\n\nDetails: ").unwrap();
            assert!(!first.contains("error"), "{first}");
            assert!(rest.contains(&path.display().to_string()), "{rest}");
            assert!(rest.contains(&e.to_string()), "{rest}");
        }
    }

    #[test]
    fn a_folder_or_a_file_nobody_may_read_is_not_called_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let e = Project::load(dir.path()).unwrap_err();
        assert!(!why(&e).contains("damaged"), "{}", why(&e));
        let denied = ProjectError::Io(std::io::Error::from(ErrorKind::PermissionDenied));
        assert!(why(&denied).contains("does not let lumap read"));
    }

    #[test]
    fn the_card_offers_only_what_there_is() {
        let (_dir, path, e) = opening(Some(b"this is [not a show"));
        let card = NotOpened::of(&path, &e);
        assert_eq!(
            (card.autosave_button(), card.earlier_button()),
            (None, None)
        );
        assert_eq!(card.headline(), "lumap could not open Birthday.lumap.toml.");
    }
}
