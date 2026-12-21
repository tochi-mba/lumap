//! Every scan taken into a show keeps a folder of its own for as long as the show, its undo
//! history, its file or its autosave names it, so undo and redo only point a projector at
//! another folder and the files there are always the scan the show says it has.
//!
//! A projector's scan goes in its own folder `<show>.scan/<id>` when nothing names the scan
//! there; otherwise in a new folder beside it, `<id>.take-...` (see [`folders::take`]), and the
//! old one stays. A taken-in folder nothing names any more, and a projector's own folder once its
//! scan has moved to one of those, are removed when the show is saved and when it is opened.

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

/// Every scan folder the open show names now or named this session (in a step of its undo
/// history, in the file it was opened from, or taken in).
fn named(editor: &Editor) -> Vec<PathBuf> {
    let mut out = names_in(&editor.project, &editor.base_dir());
    out.extend(editor.scans.named().map(Path::to_path_buf));
    out
}

/// Where projector `id`'s new scan goes when it is taken into the show whose scans are in
/// `root`: its own folder when no folder is there or nothing names the one there (it is then
/// replaced whole), otherwise a new folder beside it, so that the scan the show or its undo
/// history names stays as it is. `None` when `id` cannot name a folder.
pub(crate) fn place_for(editor: &Editor, root: &Path, id: &str) -> Option<PathBuf> {
    let home = folders::folder_of(root, id)?;
    let in_use = home.symlink_metadata().is_ok() && named(editor).iter().any(|n| same(n, &home));
    Some(if in_use { folders::take(&home) } else { home })
}

/// True when the folder `name` in the scan folder `root` of `project` (found from `base`) is
/// one lumap may clear when nothing names it: a scan taken in beside a projector's own folder,
/// or a projector's own folder once its scan is in such a folder. Nothing else (the spots
/// walked around, what a person put there) is ever touched.
fn may_go(project: &Project, base: &Path, root: &Path, name: &str) -> bool {
    if folders::take_of(name).is_some() {
        return true;
    }
    if same(&root.join(name), &super::walkaround_store::folder(root)) {
        return false;
    }
    project
        .output(name)
        .and_then(|o| o.scan.as_deref())
        .map(|s| lumap_sources::resolve(s, base))
        .is_some_and(|at| {
            let mine = at
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(folders::take_of)
                == Some(name);
            mine && at.parent().is_some_and(|p| same(p, root))
        })
}

/// Removes from the open show's scan folder the scans nothing names any more: not the show
/// now, not a step of its undo history this session, not its file, not its autosave (a draft
/// that cannot be read keeps them all). Called when the show is saved and when it is opened, so
/// the folder holds at most the scans those name. A show with no file keeps everything until
/// its first save (see `scan::home`).
pub fn tidy(editor: &Editor) {
    let Some(path) = editor.path.as_deref() else {
        return;
    };
    let root = super::scan_root(path);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return;
    };
    let base = editor.base_dir();
    let mut keep = named(editor);
    let auto = crate::autosave::autosave_path(path);
    if auto.symlink_metadata().is_ok() {
        match Project::load(&auto) {
            Ok(draft) => keep.extend(names_in(&draft, &base)),
            Err(e) => {
                log::warn!("the show's scans are all kept: its autosave did not read: {e}");
                return;
            }
        }
    }
    for entry in entries.flatten() {
        let dir = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        if !is_dir
            || !may_go(&editor.project, &base, &root, &name)
            || keep.iter().any(|k| same(k, &dir))
        {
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
