//! Every scan taken into a show keeps a folder of its own, so undo and redo only point a
//! projector at another folder and the files there are always the scan the show says it has.
//!
//! A projector's new scan goes in its own folder `<show>.scan/<id>` only when no folder is
//! there; otherwise in a new folder beside it, `<id>.take-...` (see [`folders::take`]). An
//! existing folder is never replaced: another window, a draft on offer or a file from another
//! version may name it.
//!
//! Nothing is removed when a show is opened. When it is saved, only folders this window made
//! this session that no saved file or autosave was ever written naming go, and only when
//! nothing can name them any more: not the show, not its undo and redo history, not its
//! autosave. When the undo history is cleared, nothing made before is removed. A show whose file or autosave names a folder that is not
//! on this computer removes nothing. So what is left behind is at most the folder of a scan
//! taken in shortly before lumap stopped and never saved, and what another window made.

use super::folders;
use crate::state::Editor;
use lumap_core::Project;
use std::path::{Path, PathBuf};

/// True when `a` and `b` are one folder, by name or once links and `..` are resolved.
fn same(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (a.canonicalize(), b.canonicalize()),
            (Ok(a), Ok(b)) if a == b
        )
}

/// The scan folders `project` names, as found from its folder `base`.
fn names_in(project: &Project, base: &Path) -> Vec<PathBuf> {
    project
        .outputs
        .iter()
        .filter_map(|o| o.scan.as_deref())
        .map(|s| lumap_sources::resolve(s, base))
        .collect()
}

/// Where projector `id`'s new scan goes when it is taken into the show whose scans are in
/// `root`: its own folder when nothing is there, otherwise a new folder beside it, so that
/// whatever is there stays as it is. `None` when `id` cannot name a folder.
pub(crate) fn place_for(root: &Path, id: &str) -> Option<PathBuf> {
    let home = folders::folder_of(root, id)?;
    Some(if home.symlink_metadata().is_ok() {
        folders::take(&home)
    } else {
        home
    })
}

/// Notes the scan folders a spot just applied to the show made (the ones `editor`'s show
/// names now and `before` did not), so that saving may remove them once nothing names them.
pub fn note_applied(editor: &mut Editor, before: &Project) {
    let base = editor.base_dir();
    let had = names_in(before, &base);
    for at in names_in(&editor.project, &base) {
        if !had.contains(&at) {
            editor.scans.note_created(&at);
        }
    }
}

/// Called once a file naming `editor`'s show as it is now was written (the show saved, or its
/// autosave): every scan folder the show names is taken out of the folders this window made,
/// for good. Another window, a copy of the file or the draft may name it from now on, so it is
/// never removed: saving only removes folders made this session that never reached a file.
pub fn written(editor: &mut Editor) {
    let names = names_in(&editor.project, &editor.base_dir());
    editor
        .scans
        .forget_created_where(|c| names.iter().any(|n| same(n, c)));
}

/// Removes the scan folders this window made this session in the open show's scan folder
/// that nothing can name any more: not the show now, not a step of its undo or redo history
/// (when the redo steps cannot be read, every folder the show named this session counts), not
/// its autosave. Nothing goes when the show or its autosave names a folder that is not here
/// (a file from another computer or another version), or when the autosave cannot be read.
/// Called when the show is saved.
pub fn tidy(editor: &Editor) {
    let Some(path) = editor.path.as_deref() else {
        return;
    };
    let root = super::scan_root(path);
    let mine: Vec<PathBuf> = editor
        .scans
        .created()
        .filter(|c| c.symlink_metadata().is_ok() && folders::holds(&root, c))
        .map(Path::to_path_buf)
        .collect();
    if mine.is_empty() {
        return;
    }
    let base = editor.base_dir();
    let mut keep = names_in(&editor.project, &base);
    for auto in crate::autosave::written_places(path) {
        if auto.symlink_metadata().is_err() {
            continue;
        }
        match Project::load(&auto) {
            Ok(draft) => keep.extend(names_in(&draft, &base)),
            Err(e) => {
                log::warn!("the show's scans are all kept: its autosave did not read: {e}");
                return;
            }
        }
    }
    if let Some(gone) = keep.iter().find(|k| k.symlink_metadata().is_err()) {
        log::warn!(
            "the show's scans are all kept: it names {}, which is not here",
            gone.display()
        );
        return;
    }
    match editor.scans_in_history() {
        Some(names) => keep.extend(names.iter().map(|s| lumap_sources::resolve(s, &base))),
        None => keep.extend(editor.scans.named().map(Path::to_path_buf)),
    }
    for dir in mine {
        if keep.iter().any(|k| same(k, &dir)) {
            continue;
        }
        match folders::remove_inside(&dir, &root) {
            Ok(()) => log::info!(
                "removed the scan nothing names any more at {}",
                dir.display()
            ),
            Err(e) => log::warn!("a scan nothing names stays at {}: {e}", dir.display()),
        }
    }
}
