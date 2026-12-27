//! Shared-chooser gating, safe path validation, and outcome handling for the Film & Story Kit
//! export and import dialogs (`film-kit-picker-through-chooser`).
//!
//! Designed to sit behind `LumapApp::choose` over `FileDialogs` with zero direct `rfd::` calls:
//! - Refuses a second box while one is already open with [`CHOOSING_STATUS`].
//! - Treats Cancel as completely quiet (changes nothing, says nothing).
//! - Discards late answers if the show switched or live mode started while the box was open.
//! - Validates picked master video/image extensions and blocks unsafe paths.

use std::path::{Component, Path, PathBuf};

/// Exact status line shared with `chooser.rs` when a file box is already open.
pub const CHOOSING_STATUS: &str = "Choose a file in the box";
/// Exact status line when the show changed while a picker was open.
pub const SHOW_CHANGED_STATUS: &str = "The show changed. Choose the file again.";
/// Supported extensions for the single master video or image picker.
pub const MASTER_EXTENSIONS: [&str; 8] = ["mp4", "mov", "mkv", "webm", "png", "jpg", "jpeg", "webp"];

/// Which Film & Story Kit button requested a file or folder box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilmKitTarget {
    /// Destination folder for **Export Film & Story Kit...**.
    ExportFolder,
    /// Folder containing per-surface `<surface_id>.mp4/.png` renders.
    ImportFolder,
    /// Single 1920x1080 master video or image.
    ImportMaster,
}

impl FilmKitTarget {
    /// Whether this target asks for a folder or a single media file.
    #[must_use]
    pub const fn kind(self) -> PickKind {
        match self {
            Self::ExportFolder | Self::ImportFolder => PickKind::Folder,
            Self::ImportMaster => PickKind::MasterMedia,
        }
    }

    /// Plain dialog heading shown inside the shared chooser.
    #[must_use]
    pub const fn dialog_title(self) -> &'static str {
        match self {
            Self::ExportFolder => "Choose export folder",
            Self::ImportFolder => "Choose render folder",
            Self::ImportMaster => "Choose master video or image",
        }
    }

    /// File extension filter (empty for folder pickers).
    #[must_use]
    pub const fn allowed_extensions(self) -> &'static [&'static str] {
        match self {
            Self::ExportFolder | Self::ImportFolder => &[],
            Self::ImportMaster => &MASTER_EXTENSIONS,
        }
    }
}

/// Whether the shared chooser should open a folder box or a file box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickKind {
    /// Directory picker (`pick_folder`).
    Folder,
    /// File picker filtered to [`MASTER_EXTENSIONS`].
    MasterMedia,
}

/// Captures the originating show session id so late replies cannot mutate another show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingTarget {
    /// Requested Film & Story Kit target.
    pub target: FilmKitTarget,
    /// Editor `session_id` when the picker opened.
    pub session_id: u64,
}

/// Decision made before opening a native picker via `LumapApp::choose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeginPick {
    /// Safe to open the shared chooser now.
    Proceed(PendingTarget),
    /// Another file box is already open; show `status` and open nothing.
    Refused {
        /// Exact status text matching [`CHOOSING_STATUS`].
        status: &'static str,
    },
    /// Live show mode is active; do not pop a dialog.
    SilentSkip,
}

/// Checks whether a Film & Story Kit button may open a chooser box right now.
#[must_use]
pub const fn try_begin_pick(
    target: FilmKitTarget,
    session_id: u64,
    chooser_open: bool,
    show_mode: bool,
) -> BeginPick {
    if chooser_open {
        return BeginPick::Refused {
            status: CHOOSING_STATUS,
        };
    }
    if show_mode {
        return BeginPick::SilentSkip;
    }
    BeginPick::Proceed(PendingTarget { target, session_id })
}

/// Final outcome when a scripted or native chooser finishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickOutcome {
    /// User pressed Cancel: change nothing and keep the status line quiet.
    Cancelled,
    /// The show switched or live mode began while waiting; discard the path.
    StaleShow {
        /// Exact status line matching [`SHOW_CHANGED_STATUS`].
        status: &'static str,
    },
    /// Valid path ready to apply to the matching Film & Story Kit field.
    Accepted {
        /// Original target.
        target: FilmKitTarget,
        /// Safe picked path.
        path: PathBuf,
    },
    /// Picked path failed validation.
    Rejected {
        /// Plain explanation.
        reason: &'static str,
    },
}

/// Resolves the reply from `LumapApp::choose` / `FileDialogs` for a Film & Story Kit target.
#[must_use]
pub fn resolve_pick(
    pending: PendingTarget,
    current_session_id: u64,
    show_mode: bool,
    picked: Option<PathBuf>,
) -> PickOutcome {
    if show_mode || current_session_id != pending.session_id {
        return PickOutcome::StaleShow {
            status: SHOW_CHANGED_STATUS,
        };
    }
    let Some(path) = picked else {
        return PickOutcome::Cancelled;
    };
    match validate_picked_path(pending.target, &path) {
        Ok(()) => PickOutcome::Accepted {
            target: pending.target,
            path,
        },
        Err(reason) => PickOutcome::Rejected { reason },
    }
}

/// Validates a picked path against NUL bytes, emptiness, parent traversal, and media extensions.
pub fn validate_picked_path(target: FilmKitTarget, path: &Path) -> Result<(), &'static str> {
    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err("Choose a valid file or folder.");
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Choose a path without parent folder jumps.");
    }
    if target.kind() == PickKind::MasterMedia {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        let ok = ext
            .as_deref()
            .is_some_and(|e| MASTER_EXTENSIONS.contains(&e));
        if !ok {
            return Err("Choose an MP4, MOV, MKV, WebM, PNG, JPG, or WebP file.");
        }
    }
    Ok(())
}

/// Checks whether Rust source text still calls `rfd::` directly outside the shared chooser.
#[must_use]
pub fn contains_direct_rfd(source_text: &str) -> bool {
    source_text
        .lines()
        .any(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("//") && trimmed.contains("rfd::")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_second_box_with_exact_choosing_status() {
        assert_eq!(
            try_begin_pick(FilmKitTarget::ExportFolder, 1, true, false),
            BeginPick::Refused {
                status: "Choose a file in the box"
            }
        );
        assert_eq!(
            try_begin_pick(FilmKitTarget::ImportMaster, 4, false, false),
            BeginPick::Proceed(PendingTarget {
                target: FilmKitTarget::ImportMaster,
                session_id: 4,
            })
        );
    }

    #[test]
    fn cancel_changes_nothing_and_says_nothing() {
        let pending = PendingTarget {
            target: FilmKitTarget::ExportFolder,
            session_id: 7,
        };
        assert_eq!(resolve_pick(pending, 7, false, None), PickOutcome::Cancelled);
    }

    #[test]
    fn stale_show_or_live_mode_discards_late_pick() {
        let pending = PendingTarget {
            target: FilmKitTarget::ImportFolder,
            session_id: 2,
        };
        assert_eq!(
            resolve_pick(pending, 3, false, Some(PathBuf::from("renders"))),
            PickOutcome::StaleShow {
                status: SHOW_CHANGED_STATUS
            }
        );
        assert_eq!(
            resolve_pick(pending, 2, true, Some(PathBuf::from("renders"))),
            PickOutcome::StaleShow {
                status: SHOW_CHANGED_STATUS
            }
        );
    }

    #[test]
    fn validates_master_media_extensions_and_rejects_unsafe_paths() {
        assert!(validate_picked_path(FilmKitTarget::ImportMaster, Path::new("show/master.MP4")).is_ok());
        assert!(validate_picked_path(FilmKitTarget::ImportMaster, Path::new("show/still.png")).is_ok());
        assert!(validate_picked_path(FilmKitTarget::ImportMaster, Path::new("show/notes.txt")).is_err());
        assert!(validate_picked_path(FilmKitTarget::ExportFolder, Path::new("../outside")).is_err());
        assert!(validate_picked_path(FilmKitTarget::ExportFolder, Path::new("   ")).is_err());
        assert!(validate_picked_path(FilmKitTarget::ExportFolder, Path::new("exports/kit")).is_ok());
    }

    #[test]
    fn silent_skip_during_live_show_on_begin() {
        assert_eq!(
            try_begin_pick(FilmKitTarget::ImportFolder, 1, false, true),
            BeginPick::SilentSkip
        );
        assert_eq!(FilmKitTarget::ExportFolder.kind(), PickKind::Folder);
        assert_eq!(FilmKitTarget::ImportMaster.allowed_extensions().len(), 8);
    }

    #[test]
    fn direct_rfd_audit_detects_bypasses_and_no_em_dashes() {
        assert!(contains_direct_rfd("let f = rfd::FileDialog::new();"));
        assert!(!contains_direct_rfd("// migrated off rfd::FileDialog\napp.choose(a, b);"));
        for text in [
            CHOOSING_STATUS,
            SHOW_CHANGED_STATUS,
            FilmKitTarget::ExportFolder.dialog_title(),
            FilmKitTarget::ImportFolder.dialog_title(),
            FilmKitTarget::ImportMaster.dialog_title(),
        ] {
            assert!(!text.contains('\u{2014}'));
        }
    }
}