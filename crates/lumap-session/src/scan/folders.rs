//! Folders made from names in a show, and the only ways lumap replaces or removes one.
//!
//! A show file can come from anyone, so a projector's id is never trusted as a folder name:
//! [`folder_of`] is the one place a scan folder is made from an id. A folder is replaced or
//! removed only when it lies inside the folder it belongs to, once links and `..` are resolved.

use lumap_core::project::is_valid_id;
use std::path::{Path, PathBuf};

/// Why a projector's id cannot name its scan folder, as part of a sentence.
pub const NOT_A_FOLDER: &str = "a projector's name must be letters, digits, - and _ only, and \
     not one Windows keeps such as CON or COM1";

/// Said when a show is opened with a projector whose id cannot be a folder name.
pub fn odd_id(id: &str) -> String {
    format!("The projector named {id:?} has no scan folder: {NOT_A_FOLDER}. Rename it to scan it.")
}

/// Names Windows keeps for devices, refused everywhere so that a show moves between computers.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// True when `id` can be a folder's name on every computer: letters, digits, `-` and `_` (the
/// project's id rule), and not a name Windows keeps for a device.
pub fn is_plain_name(id: &str) -> bool {
    if !is_valid_id(id) {
        return false;
    }
    let upper = id.to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|p| {
        upper
            .strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()))
    });
    !numbered && !DEVICES.contains(&upper.as_str())
}

/// The folder of projector `id`'s scan under `root`, or `None` when `id` is not a plain name.
pub fn folder_of(root: &Path, id: &str) -> Option<PathBuf> {
    is_plain_name(id).then(|| root.join(id))
}

fn refused(what: &Path, within: &Path) -> std::io::Error {
    std::io::Error::other(format!(
        "{} is not inside {}, so lumap leaves it alone",
        what.display(),
        within.display()
    ))
}

/// Ok when `path` lies strictly inside `within` once both are resolved. `within` must exist,
/// and so must `path` or its parent.
pub fn strictly_inside(path: &Path, within: &Path) -> std::io::Result<()> {
    let base = within.canonicalize()?;
    let at = if path.symlink_metadata().is_ok() {
        path.canonicalize()?
    } else {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(refused(path, within));
        };
        if Path::new(name).components().count() != 1 || name == ".." || name == "." {
            return Err(refused(path, within));
        }
        parent.canonicalize()?.join(name)
    };
    if at != base && at.starts_with(&base) {
        Ok(())
    } else {
        Err(refused(path, within))
    }
}

/// True when `inner` is `outer` or lies inside it, once both are resolved. False when either
/// is not there.
pub fn holds(outer: &Path, inner: &Path) -> bool {
    match (outer.canonicalize(), inner.canonicalize()) {
        (Ok(outer), Ok(inner)) => inner.starts_with(outer),
        _ => false,
    }
}

/// `path` with links and `..` resolved; when it is not there yet, its parent resolved with its
/// name added. `None` when neither can be resolved.
fn resolved(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().or_else(|| {
        let name = path.file_name()?;
        Some(path.parent()?.canonicalize().ok()?.join(name))
    })
}

/// True when `a` and `b` are one folder or one lies inside the other, once both are resolved
/// (either may not be there yet, as long as its parent is).
pub fn overlap(a: &Path, b: &Path) -> bool {
    match (resolved(a), resolved(b)) {
        (Some(a), Some(b)) => a.starts_with(&b) || b.starts_with(&a),
        _ => false,
    }
}

/// Removes the folder `dir` and all in it, only when it lies strictly inside `within`. A
/// folder that is not there is not an error.
pub fn remove_inside(dir: &Path, within: &Path) -> std::io::Result<()> {
    if dir.symlink_metadata().is_err() {
        return Ok(());
    }
    strictly_inside(dir, within)?;
    std::fs::remove_dir_all(dir)
}

/// The folder beside `to` whose name is `to`'s with `suffix` added.
pub fn beside(to: &Path, suffix: &str) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    to.with_file_name(name)
}

/// What a new scan's folder is called while it is written beside `to`.
const STAGING: &str = ".scanning-";

/// A folder beside `to`, unlike any other, where a new scan of it is written whole before it
/// may replace `to` (see [`swap_in`]). A projector's id has no `.`, so the name is never
/// another projector's folder.
pub fn staging(to: &Path) -> PathBuf {
    fresh_beside(to, STAGING)
}

/// What the folder of a scan taken into a show is called when its projector's own folder name
/// is in use (see [`take`]).
pub const TAKE: &str = ".take-";

/// A folder beside projector folder `to`, unlike any other, for a scan taken into the show
/// while the show or its undo history still names the scan in `to`: both stay, so undo and
/// redo only point the projector at one or the other. A projector's id has no `.`, so the name
/// is never another projector's folder, nor one [`clear_staging`] clears.
pub fn take(to: &Path) -> PathBuf {
    fresh_beside(to, TAKE)
}

/// A folder beside walkaround folder `to`, unlike any other, for a show's walkaround photos
/// when another show's are in `to` (see `scan::home::bring_home`). Never a projector's folder
/// nor a take of one ([`take_of`] does not read it).
pub fn photos(to: &Path) -> PathBuf {
    fresh_beside(to, ".photos-")
}

/// The projector whose taken scan the folder `name` holds (see [`take`]), when it is one.
pub fn take_of(name: &str) -> Option<&str> {
    let (id, rest) = name.split_once('.')?;
    (rest.starts_with(&TAKE[1..]) && is_plain_name(id)).then_some(id)
}

/// The folder beside `to` named `to`'s name, `tag` and a part unlike any other.
fn fresh_beside(to: &Path, tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static MADE: AtomicU32 = AtomicU32::new(0);
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    beside(
        to,
        &format!(
            "{tag}{:x}-{:x}-{}",
            since.as_nanos(),
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ),
    )
}

/// Removes the folders new scans of `to` were being written in when lumap stopped part-way
/// (see [`staging`]), all inside `within`. The scan in `to` itself is never touched.
pub fn clear_staging(to: &Path, within: &Path) {
    let (Some(name), Ok(entries)) = (to.file_name(), std::fs::read_dir(within)) else {
        return;
    };
    let mut prefix = name.to_os_string();
    prefix.push(STAGING);
    let prefix = prefix.to_string_lossy().into_owned();
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            if let Err(e) = remove_inside(&entry.path(), within) {
                log::warn!(
                    "a half-written scan stays at {}: {e}",
                    entry.path().display()
                );
            }
        }
    }
}

/// Makes sure every file in `dir` and the folders in it is on the disk, not only in the
/// computer's memory, before the folder is put in place of another.
pub fn sync_files(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            sync_files(&entry.path())?;
        } else if kind.is_file() {
            // Windows only flushes a file opened for writing; this opens it without changing it.
            std::fs::OpenOptions::new()
                .write(true)
                .open(entry.path())?
                .sync_all()?;
        }
    }
    Ok(())
}

/// Puts the whole folder `coming` in the place of `to`, which must lie strictly inside
/// `within`. The old `to` is moved aside first and removed only once `coming` is in its place;
/// when that fails, everything is as it was (and `coming` is removed).
pub fn swap_in(coming: &Path, to: &Path, within: &Path) -> std::io::Result<()> {
    let result = swap(coming, to, within);
    if result.is_err() {
        let _ = remove_inside(coming, within);
    }
    result
}

fn swap(coming: &Path, to: &Path, within: &Path) -> std::io::Result<()> {
    strictly_inside(to, within)?;
    strictly_inside(coming, within)?;
    let going = beside(to, ".going");
    if to.symlink_metadata().is_err() && going.symlink_metadata().is_ok() {
        // An earlier swap set the old folder aside and could not put it back: it is the only
        // copy, so it goes back in its place rather than being removed below.
        strictly_inside(&going, within)?;
        log::warn!(
            "putting the old scans at {} back at {}",
            going.display(),
            to.display()
        );
        std::fs::rename(&going, to)?;
    }
    if to.symlink_metadata().is_err() {
        return std::fs::rename(coming, to);
    }
    remove_inside(&going, within)?;
    std::fs::rename(to, &going)?;
    if let Err(e) = std::fs::rename(coming, to) {
        if let Err(back) = std::fs::rename(&going, to) {
            log::error!(
                "the old scans are at {}: they could not be put back at {}: {back}",
                going.display(),
                to.display()
            );
            return Err(std::io::Error::other(format!(
                "{e}. The old scans could not be put back and are at {}",
                going.display()
            )));
        }
        return Err(e);
    }
    if let Err(e) = remove_inside(&going, within) {
        log::warn!("an old scan folder stays at {}: {e}", going.display());
    }
    Ok(())
}

/// Mends what a swap (see [`swap_in`]) that stopped between its two renames left of the scan
/// folder `to`: the old scan it set aside as `<to>.going` goes back in its place when `to` is
/// not there, and is removed when `to` holds a whole scan (its `scan.toml`). Anything else is
/// left as it is. Called whenever a scan folder is loaded, so a stop part-way through a swap
/// costs nothing the next time the show is opened.
pub fn mend_swap(to: &Path) {
    let Some(within) = to.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return;
    };
    let going = beside(to, ".going");
    if going.symlink_metadata().is_err() {
        return;
    }
    let mended = if to.symlink_metadata().is_err() {
        log::warn!(
            "putting the scan left at {} back at {}",
            going.display(),
            to.display()
        );
        strictly_inside(&going, within).and_then(|()| std::fs::rename(&going, to))
    } else if to.join("scan.toml").is_file() {
        remove_inside(&going, within)
    } else {
        Ok(())
    };
    if let Err(e) = mended {
        log::warn!("the scan left at {} stays: {e}", going.display());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_become_folders() {
        let root = Path::new("scans");
        assert_eq!(folder_of(root, "left-1_a"), Some(root.join("left-1_a")));
        for odd in [
            "",
            "..",
            ".",
            "a/b",
            "a\\b",
            "..\\..\\Documents",
            "C:\\Users\\Public",
            "C:",
            "/etc",
            "con",
            "NUL",
            "com1",
            "Lpt9",
            "a b",
        ] {
            assert_eq!(folder_of(root, odd), None, "{odd:?}");
        }
        // Names that only start like a device are plain.
        assert!(is_plain_name("console") && is_plain_name("com10") && is_plain_name("aux-left"));
    }

    #[test]
    fn nothing_outside_the_folder_is_replaced_or_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        let canary = dir.path().join("canary");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&canary).unwrap();
        std::fs::write(canary.join("keep.txt"), "x").unwrap();
        assert!(remove_inside(&canary, &root).is_err());
        assert!(remove_inside(&root.join("..").join("canary"), &root).is_err());
        assert!(remove_inside(&root, &root).is_err());
        let coming = root.join("new");
        std::fs::create_dir_all(&coming).unwrap();
        assert!(swap_in(&coming, &canary, &root).is_err());
        assert!(canary.join("keep.txt").is_file());
        // Inside, the old folder is replaced whole.
        let to = root.join("left");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("old.txt"), "old").unwrap();
        std::fs::create_dir_all(&coming).unwrap();
        std::fs::write(coming.join("new.txt"), "new").unwrap();
        swap_in(&coming, &to, &root).unwrap();
        assert!(to.join("new.txt").is_file() && !to.join("old.txt").exists());
        assert!(!coming.exists() && !beside(&to, ".going").exists());
    }

    #[test]
    fn old_scans_left_set_aside_go_back_before_the_next_swap() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let to = root.join("gala.scan");
        // An earlier swap moved the old folder aside and could not put it back.
        let going = beside(&to, ".going");
        std::fs::create_dir_all(going.join("left")).unwrap();
        std::fs::write(going.join("left").join("scan.toml"), "old").unwrap();
        let coming = beside(&to, ".coming");
        std::fs::create_dir_all(&coming).unwrap();
        std::fs::write(coming.join("new.txt"), "new").unwrap();
        // The next swap puts it back first, then replaces it as a swap does, rather than
        // deleting it unseen as a leftover.
        swap_in(&coming, &to, root).unwrap();
        assert!(to.join("new.txt").is_file());
        assert!(!going.exists() && !coming.exists());
        // When the swap cannot go ahead, the old scans are back in their own place.
        std::fs::remove_dir_all(&to).unwrap();
        std::fs::create_dir_all(going.join("left")).unwrap();
        std::fs::write(going.join("left").join("scan.toml"), "old").unwrap();
        let outside = tempfile::tempdir().unwrap();
        assert!(swap_in(&outside.path().join("x"), &to, root).is_err());
        assert!(going.exists(), "a refused swap moves nothing");
        // With nothing coming, the rename fails and the old scans stay where they belong.
        assert!(swap_in(&coming, &to, root).is_err());
        assert_eq!(
            std::fs::read_to_string(to.join("left").join("scan.toml")).unwrap(),
            "old"
        );
        assert!(!going.exists());
    }
}
