//! Where Remove unused scans puts a scan (see `scan::unused`): `<show>.scan/.lumap-removed/`, a
//! name no projector's folder can have. Each scan goes whole, by a rename, into a folder of its
//! own there, `<seconds>-<name>/<name>`, beside a marker file that says lumap moved it and when.
//! Only a folder with a readable marker whose time is believable (after 2020, not ahead of the
//! clock, more than [`KEPT_DAYS`] ago) is ever offered for deleting for good, and only when the
//! person agrees; anything else in there is never touched. A wrong clock keeps scans longer.

use super::folders;
use super::unused::KEPT_DAYS;
use super::unused_names::{mentions, Names};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The folder inside the scan folder removed scans are moved to.
pub const REMOVED: &str = ".lumap-removed";
/// The marker beside each removed scan.
pub const MARKER: &str = "removed-by-lumap.toml";
/// No marker dated before this (2020-01-01) is believed.
pub(super) const EARLIEST: u64 = 1_577_836_800;

/// A removed scan past its days, to delete for good if the person agrees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expired {
    /// Its folder in [`REMOVED`] (the marker and the scan).
    pub hold: PathBuf,
    /// The scan's name.
    pub name: String,
    /// Every byte in it.
    pub bytes: u64,
    /// When it was moved there, in seconds since 1970.
    pub moved_at: u64,
}

impl Expired {
    /// One line for a person.
    #[must_use]
    pub fn line(&self, now: u64) -> String {
        format!(
            "{} ({}, removed {} days ago)",
            self.name,
            super::unused::size_words(self.bytes),
            now.saturating_sub(self.moved_at) / 86_400
        )
    }
}

fn linked(path: &Path) -> String {
    super::unused::linked(path)
}

/// The [`REMOVED`] folder of `root` when it is there: `None` when it is not, refused when it
/// is a link or not a folder.
pub(super) fn removed_folder(root: &Path) -> Result<Option<PathBuf>, String> {
    let removed = root.join(REMOVED);
    match removed.symlink_metadata() {
        Err(_) => Ok(None),
        Ok(meta) if meta.file_type().is_symlink() => Err(linked(&removed)),
        Ok(meta) if !meta.is_dir() => {
            Err(format!("{} is a file, not a folder.", removed.display()))
        }
        Ok(_) => {
            folders::strictly_inside(&removed, root).map_err(|e| e.to_string())?;
            Ok(Some(removed))
        }
    }
}

/// True when `name` can be the folder of a scan and nothing else: a projector's own or a take
/// beside one, in one piece, with nothing in it that leads to another folder on any computer.
/// A marker is a file anybody may have edited, so its name is held to this.
pub(super) fn safe_name(name: &str) -> bool {
    let plain = |c: char| !c.is_control() && !"<>:\"/\\|?*".contains(c);
    name.chars().all(plain)
        && !name.ends_with(['.', ' '])
        && (folders::is_plain_name(name) || folders::take_of(name).is_some())
}

/// True when `hold` is a real folder right inside `removed`, not one a link leads to.
pub(super) fn inside_removed(hold: &Path, removed: &Path) -> bool {
    match (hold.canonicalize(), removed.canonicalize()) {
        (Ok(hold), Ok(removed)) => hold.parent() == Some(removed.as_path()),
        _ => false,
    }
}

/// When lumap moved the scan held in `hold`, and its name, from its marker. `None` when there
/// is no marker lumap wrote, it does not read, or its name could not be a scan's.
pub(super) fn marked_at(hold: &Path) -> Option<(u64, String)> {
    let marker = hold.join(MARKER);
    let meta = marker.symlink_metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let table: toml::Table = std::fs::read_to_string(&marker).ok()?.parse().ok()?;
    if table.get("by")?.as_str()? != "lumap" {
        return None;
    }
    let at = u64::try_from(table.get("moved_at")?.as_integer()?).ok()?;
    let name = table.get("name")?.as_str()?.to_string();
    safe_name(&name).then_some((at, name))
}

/// True when a scan moved at `at` is past its days at `now`, and both times are believable.
fn past_its_days(at: u64, now: u64) -> bool {
    at >= EARLIEST && at <= now && now - at > KEPT_DAYS * 86_400
}

/// The removed scans in `root`'s [`REMOVED`] folder past their days at `now` that nothing in
/// `names` names.
pub(super) fn expired(root: &Path, names: &Names, now: u64) -> Result<Vec<Expired>, String> {
    let Some(removed) = removed_folder(root)? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&removed).map_err(|e| e.to_string())? {
        let hold = entry.map_err(|e| e.to_string())?.path();
        let Ok(meta) = hold.symlink_metadata() else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        if !inside_removed(&hold, &removed) {
            continue;
        }
        let Some((at, name)) = marked_at(&hold) else {
            continue;
        };
        let hold_name = hold.file_name().map(|n| n.to_string_lossy().into_owned());
        // Kept when anything names it under its new name, or names a scan by its old one.
        let named = names.name(&hold, hold_name.as_deref().unwrap_or(""))
            || names.texts.iter().any(|t| mentions(t, &name));
        if !past_its_days(at, now) || named {
            continue;
        }
        let Ok((bytes, _)) = super::unused::measure(&hold) else {
            continue;
        };
        found.push(Expired {
            hold,
            name,
            bytes,
            moved_at: at,
        });
    }
    found.sort_by_key(|e| e.moved_at);
    Ok(found)
}

/// Deletes a removed scan for good: only a folder inside [`REMOVED`] with lumap's marker.
pub(super) fn delete(expired: &Expired, root: &Path) -> Result<(), String> {
    let removed = root.join(REMOVED);
    if marked_at(&expired.hold).is_none() {
        return Err("it has no marker lumap wrote".into());
    }
    folders::remove_inside(&expired.hold, &removed).map_err(|e| e.to_string())
}

/// Moves the scan folder `folder` (called `name`, inside `root`) whole, by a rename, into a new
/// folder of its own in [`REMOVED`] beside lumap's marker dated `now`. Returns where it is now.
pub(super) fn move_away(
    folder: &Path,
    name: &str,
    root: &Path,
    now: u64,
) -> Result<PathBuf, String> {
    let meta = folder.symlink_metadata().map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(linked(folder));
    }
    folders::strictly_inside(folder, root).map_err(|e| e.to_string())?;
    let removed = if let Some(removed) = removed_folder(root)? {
        removed
    } else {
        let removed = root.join(REMOVED);
        std::fs::create_dir(&removed).map_err(|e| e.to_string())?;
        removed
    };
    let hold = (now..now + 100)
        .map(|at| removed.join(format!("{at}-{name}")))
        .find(|p| std::fs::create_dir(p).is_ok())
        .ok_or("lumap could not make a folder for it")?;
    let mut table = toml::Table::new();
    table.insert("by".into(), "lumap".into());
    let at = i64::try_from(now).map_err(|e| e.to_string())?;
    table.insert("moved_at".into(), toml::Value::Integer(at));
    table.insert("name".into(), name.into());
    table.insert("from".into(), folder.display().to_string().into());
    let marker = format!(
        "# lumap moved this scan here with Remove unused scans.\n{}",
        toml::to_string(&table).map_err(|e| e.to_string())?
    );
    // Flushed through the handle that wrote it: Windows refuses to flush a file opened to read.
    let written = std::fs::File::create(hold.join(MARKER))
        .and_then(|mut f| f.write_all(marker.as_bytes()).and_then(|()| f.sync_all()));
    let to = hold.join(name);
    let moved = written.and_then(|()| std::fs::rename(folder, &to));
    if let Err(e) = moved {
        let _ = std::fs::remove_file(hold.join(MARKER));
        let _ = std::fs::remove_dir(&hold);
        return Err(e.to_string());
    }
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_only_names_a_scan_never_a_place() {
        for good in ["left", "left.take-18f-2", "left.take-a (copy)"] {
            assert!(safe_name(good), "{good:?}");
        }
        for odd in [
            "",
            "..",
            "left.take-/../../evil",
            "left.take-\\..\\..\\evil",
            "left.take-a:b",
            "left.take-a.",
            "C:\\left",
            "/left",
            "walkaround.photos-1",
        ] {
            assert!(!safe_name(odd), "{odd:?}");
        }
    }

    #[test]
    fn only_believable_times_past_their_days_count() {
        let month = KEPT_DAYS * 86_400;
        let now = EARLIEST + 10 * month;
        assert!(past_its_days(now - month - 1, now));
        assert!(
            !past_its_days(now - month + 1, now),
            "still within its days"
        );
        assert!(!past_its_days(now + 1, now), "dated ahead of the clock");
        assert!(!past_its_days(2024, now), "a year read as seconds");
        assert!(
            !past_its_days(EARLIEST - 1, EARLIEST + 2 * month),
            "before 2020"
        );
    }
}
