//! Remove unused scans: the scan folders in a show's `<show>.scan` folder that nothing names
//! any more, listed with their sizes and, when the person says so, moved out of the way.
//!
//! A room scan is hours of a person's work, so this refuses rather than guesses. A folder is
//! listed only when it is a projector's folder (`<id>`) or a scan taken in beside one
//! (`<id>.take-...`), a real folder (never a link or a junction) right inside the scan folder
//! holding a whole scan (its `scan.toml`), and named by none of: the open show as it is now, a step of its undo or redo history, a scan
//! the window loaded or named this session, and every show, autosave or room mapping file in the
//! show's own folder (`a.toml`, `a.lumap` and `a.lumap.toml` share `a.scan`, and so do copies a
//! file manager makes beside them). A file there counts by every scan and media name it holds
//! and by any path in its text that ends in the folder's name. Nothing is listed while the show
//! has never been saved, while a scan runs, during a show, while a file in the show's folder
//! cannot be read as a show or a room mapping, while the show or its autosave names a scan
//! folder that is not there, while the undo history cannot be read, or while a link or junction
//! stands where a scan folder would be.
//!
//! Removing moves each folder whole, by a rename on the same disk, into
//! `<show>.scan/deleted/<seconds>-<name>`. Folders there are deleted for good after
//! [`KEPT_DAYS`], the rule saved room spots follow (see `mappings::delete_in`), the next time
//! scans are removed.

use super::{folders, scan_root};
use crate::state::Editor;
use lumap_core::mapping::Mapping;
use lumap_core::Project;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// The folder inside the scan folder removed scans are moved to.
pub const DELETED: &str = "deleted";

/// Days a removed scan is kept in [`DELETED`] before it is deleted for good.
pub const KEPT_DAYS: u64 = crate::mappings::DELETED_DAYS;

/// Said when the show was never saved.
pub const NOT_SAVED: &str = "Save the show first: a show that was never saved has no scan \
     folder of its own, so lumap cannot tell which scans it uses.";
/// Said during a show.
pub const SHOW_RUNNING: &str = "Leave show mode first: scans are not removed during a show.";
/// Said while a scan runs.
pub const SCANNING: &str =
    "Wait for the scan to finish: its new folder is not named by the show until it is taken in.";
/// Said when the undo history cannot be read.
pub const HISTORY: &str = "lumap cannot read every step of Undo and Redo, so it cannot tell \
     which scans they bring back. Save and open the show again, then try again.";

/// A scan folder nothing names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unused {
    /// The folder.
    pub folder: PathBuf,
    /// Its name inside the scan folder.
    pub name: String,
    /// Every byte of every file in it.
    pub bytes: u64,
    /// When the newest file in it was last changed.
    pub newest: Option<SystemTime>,
}

impl Unused {
    /// One line for a person: `left.take-1a2b (340 MB, last changed 12 days ago)`.
    #[must_use]
    pub fn line(&self, now: SystemTime) -> String {
        let when = self.newest.map_or_else(
            || "nothing inside".to_string(),
            |at| {
                let days = now.duration_since(at).map_or(0, |d| d.as_secs() / 86_400);
                match days {
                    0 => "last changed today".to_string(),
                    1 => "last changed yesterday".to_string(),
                    n => format!("last changed {n} days ago"),
                }
            },
        );
        format!("{} ({}, {when})", self.name, size_words(self.bytes))
    }
}

/// What the scan folder holds that nothing names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Survey {
    /// The show's scan folder.
    pub root: PathBuf,
    /// The folders nothing names, by name.
    pub unused: Vec<Unused>,
}

impl Survey {
    /// Every byte the unused folders hold.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.unused.iter().map(|u| u.bytes).sum()
    }
}

/// What the open show holds besides its file: the show as it is now, every show its undo and
/// redo steps can bring back, and the scan folders the window loaded or named.
#[derive(Debug, Clone, Default)]
pub struct Open {
    /// The show as it is in the window, saved or not.
    pub current: Option<Project>,
    /// Both sides of every whole-show undo and redo step.
    pub history: Vec<Arc<Project>>,
    /// Scan folders the window loaded or named this session.
    pub folders: Vec<PathBuf>,
}

/// What was moved, and where to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Moved {
    /// The folder they went to.
    pub deleted: PathBuf,
    /// The folders moved.
    pub moved: Vec<Unused>,
    /// The folders that stayed, and why.
    pub stayed: Vec<(String, String)>,
}

impl Moved {
    /// The sentence that says what happened, where the scans went and for how long.
    #[must_use]
    pub fn said(&self) -> String {
        let mut out = if self.moved.is_empty() {
            "No scans were moved.".to_string()
        } else {
            let bytes = self.moved.iter().map(|u| u.bytes).sum();
            format!(
                "Moved {} ({}) to {}. lumap keeps them there for {KEPT_DAYS} days, then \
                 deletes them for good.",
                lumap_core::words::count(self.moved.len(), "unused scan"),
                size_words(bytes),
                self.deleted.display()
            )
        };
        for (name, why) in &self.stayed {
            let _ = write!(out, " {name} stayed where it was: {why}.");
        }
        out
    }
}

/// A size for a person: `12 KB`, `350 MB`, `1.4 GB`.
#[must_use]
pub fn size_words(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * MB;
    if bytes < MB {
        format!("{} KB", bytes.div_ceil(1024))
    } else if bytes < GB {
        format!("{} MB", bytes.div_ceil(MB))
    } else {
        format!("{}.{} GB", bytes / GB, (bytes % GB) * 10 / GB)
    }
}

/// What the open show in `editor` holds besides its file, and its file. Refused during a show,
/// while a scan runs (`scanning`, or a pattern is up), for a show never saved, and when an undo
/// or redo step cannot be read.
pub fn open_of(editor: &Editor, scanning: bool) -> Result<(PathBuf, Open), String> {
    if editor.show_mode {
        return Err(SHOW_RUNNING.into());
    }
    if scanning || editor.scan_pattern.is_some() {
        return Err(SCANNING.into());
    }
    let path = editor.path.clone().ok_or(NOT_SAVED)?;
    let history = editor.shows_in_history().ok_or(HISTORY)?;
    let mut held: Vec<PathBuf> = editor.scans.named().map(Path::to_path_buf).collect();
    held.extend(editor.scans.ready().iter().map(|s| s.folder.clone()));
    Ok((
        path,
        Open {
            current: Some(editor.project.clone()),
            history,
            folders: held,
        },
    ))
}

/// The scan folders of the show open in `editor` that nothing names (see the module).
pub fn survey(editor: &Editor, scanning: bool) -> Result<Survey, String> {
    let (path, open) = open_of(editor, scanning)?;
    survey_show(&path, &open)
}

/// Moves the folders in `chosen` that are still unused (looked at again now) out of the show
/// open in `editor`'s scan folder (see the module).
pub fn remove(editor: &Editor, scanning: bool, chosen: &[PathBuf]) -> Result<Moved, String> {
    let (path, open) = open_of(editor, scanning)?;
    remove_from_show(&path, &open, chosen, crate::mappings::now_unix())
}

/// A file in a show's folder that may name scans: a show, an autosave or a room mapping.
fn may_name_scans(file: &Path) -> bool {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    [".toml", ".lumap", ".autosave"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// The scan and media folders `project` names, from its folder `base`.
fn names_in(project: &Project, base: &Path) -> Vec<PathBuf> {
    let scans = project.outputs.iter().filter_map(|o| o.scan.clone());
    scans
        .chain(super::home::media_names(project))
        .filter(|n| !n.is_empty())
        .map(|n| lumap_sources::resolve(&n, base))
        .collect()
}

/// The scan folders `project` names, from `base`, that are not there.
fn missing_in(project: &Project, base: &Path) -> Option<PathBuf> {
    project
        .outputs
        .iter()
        .filter_map(|o| o.scan.as_deref())
        .map(|s| lumap_sources::resolve(s, base))
        .find(|at| at.symlink_metadata().is_err())
}

/// True when `text` holds a path that ends in the folder `name` (after `/` or `\`, and before
/// anything that cannot be part of a folder's name). Letters are compared without case, as
/// Windows does.
fn mentions(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    text.match_indices(&name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        matches!(before, Some('/' | '\\'))
            && !after.is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    })
}

/// Everything that names a scan folder: paths, and texts any path in which counts.
#[derive(Default)]
struct Names {
    paths: Vec<PathBuf>,
    texts: Vec<String>,
}

impl Names {
    fn add_show(&mut self, project: &Project, base: &Path) {
        self.paths.extend(names_in(project, base));
        if let Ok(text) = project.to_toml() {
            self.texts.push(text);
        }
    }

    /// True when anything names the folder `dir`, called `name`.
    fn name(&self, dir: &Path, name: &str) -> bool {
        self.paths
            .iter()
            .any(|p| p.starts_with(dir) || folders::overlap(p, dir))
            || self.texts.iter().any(|t| mentions(t, name))
    }
}

/// Reads every file in the show's folder `base` that may name scans (and `extra`, the show's
/// own file and autosave, whatever they are called). Refuses when one cannot be read as a show
/// or a room mapping, or when the show's file or autosave names a scan that is not there.
fn read_files(base: &Path, own: &[PathBuf], names: &mut Names) -> Result<(), String> {
    let entries = std::fs::read_dir(base).map_err(|e| {
        format!(
            "lumap could not read the show's folder {}: {e}",
            base.display()
        )
    })?;
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_file() && may_name_scans(&path) {
            files.push(path);
        }
    }
    for path in own {
        if path.symlink_metadata().is_ok() && !files.contains(path) {
            files.push(path.clone());
        }
    }
    for path in &files {
        let text = std::fs::read_to_string(path).map_err(|e| unreadable(path, &e.to_string()))?;
        if let Ok(project) = Project::from_toml(&text) {
            if own.contains(path) {
                if let Some(gone) = missing_in(&project, base) {
                    return Err(format!(
                        "{} names the scan {}, which is not on this computer. Nothing is \
                         removed while a scan the show names is missing.",
                        path.display(),
                        gone.display()
                    ));
                }
            }
            names.add_show(&project, base);
        } else if let Ok(mapping) = Mapping::load(path) {
            let scans = mapping.outputs.iter().filter_map(|o| o.scan.as_deref());
            names
                .paths
                .extend(scans.map(|s| lumap_sources::resolve(s, base)));
        } else {
            return Err(unreadable(
                path,
                "it is not a show or a room mapping lumap can read",
            ));
        }
        names.texts.push(text);
    }
    Ok(())
}

fn unreadable(path: &Path, why: &str) -> String {
    format!(
        "{} may name scans, and lumap cannot read it ({why}). Nothing is removed until it can: \
         move the file out of the show's folder, or open it in lumap and save it.",
        path.display()
    )
}

fn linked(path: &Path) -> String {
    format!(
        "{} is a link to another folder. lumap never removes scans through a link: remove it \
         yourself or put the folder there.",
        path.display()
    )
}

/// True when `name` can be a scan folder this lists: a projector's own, or a take beside one.
fn is_scan_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    // The walkaround photos' folder (`walkaround_store::folder`) is not a scan.
    if lower == DELETED || lower == "walkaround" {
        return false;
    }
    folders::is_plain_name(name) || folders::take_of(name).is_some()
}

/// The scan folders right inside `root`. Refuses a link or junction where one would be.
fn scan_folders(root: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    let real_root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink()
            && (is_scan_name(&name) || name.eq_ignore_ascii_case(DELETED))
        {
            return Err(linked(&path));
        }
        if !meta.is_dir() || !is_scan_name(&name) {
            continue;
        }
        let real = path.canonicalize().map_err(|e| e.to_string())?;
        if real.parent() != Some(real_root.as_path()) {
            return Err(linked(&path));
        }
        // Only a whole scan: a folder without its `scan.toml` may be something else lumap or
        // the person keeps there, and is left alone.
        let whole = path.join("scan.toml").symlink_metadata();
        if whole.is_ok_and(|m| m.is_file()) {
            found.push((path, name));
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(found)
}

/// The bytes in `dir` and when its newest file changed, never following a link.
fn measure(dir: &Path) -> std::io::Result<(u64, Option<SystemTime>)> {
    let (mut bytes, mut newest) = (0, None);
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = path.symlink_metadata()?;
        if meta.is_dir() {
            let (b, n) = measure(&path)?;
            bytes += b;
            newest = newest.max(n);
        } else {
            bytes += meta.len();
            newest = newest.max(meta.modified().ok());
        }
    }
    Ok((bytes, newest))
}

/// The scan folders of the show saved at `show` that nothing names, with `open` what the
/// window holds besides its file (empty from the command line). See the module for the rule
/// and every refusal.
pub fn survey_show(show: &Path, open: &Open) -> Result<Survey, String> {
    let show = std::path::absolute(show).map_err(|e| e.to_string())?;
    if !show.is_file() {
        return Err(NOT_SAVED.into());
    }
    let base = show.parent().unwrap_or(Path::new(".")).to_path_buf();
    let root = scan_root(&show);
    let mut survey = Survey {
        root: root.clone(),
        unused: Vec::new(),
    };
    match root.symlink_metadata() {
        Err(_) => return Ok(survey),
        Ok(meta) if meta.file_type().is_symlink() => return Err(linked(&root)),
        Ok(meta) if !meta.is_dir() => return Ok(survey),
        Ok(_) => {}
    }
    let mut names = Names::default();
    let own = [show.clone(), crate::autosave::autosave_path(&show)];
    read_files(&base, &own, &mut names)?;
    if let Some(current) = &open.current {
        if let Some(gone) = missing_in(current, &base) {
            return Err(format!(
                "The show names the scan {}, which is not on this computer. Nothing is removed \
                 while a scan the show names is missing.",
                gone.display()
            ));
        }
        names.add_show(current, &base);
    }
    for step in &open.history {
        names.add_show(step, &base);
    }
    names.paths.extend(open.folders.iter().cloned());
    let deleted = root.join(DELETED);
    if deleted.join("scan.toml").exists() || names.paths.iter().any(|p| p.starts_with(&deleted)) {
        return Err(format!(
            "A projector's scan is in {}, the folder removed scans go to. Rename that \
             projector first.",
            deleted.display()
        ));
    }
    for (dir, name) in scan_folders(&root)? {
        if names.name(&dir, &name) {
            continue;
        }
        let (bytes, newest) =
            measure(&dir).map_err(|e| format!("lumap could not read {}: {e}", dir.display()))?;
        survey.unused.push(Unused {
            folder: dir,
            name,
            bytes,
            newest,
        });
    }
    Ok(survey)
}

/// The [`DELETED`] folder of `root`, made when it is not there. Refused when it is a link or
/// not a folder.
fn deleted_folder(root: &Path) -> Result<PathBuf, String> {
    let deleted = root.join(DELETED);
    match deleted.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => return Err(linked(&deleted)),
        Ok(meta) if !meta.is_dir() => {
            return Err(format!("{} is a file, not a folder.", deleted.display()))
        }
        Ok(_) => {}
        Err(_) => std::fs::create_dir(&deleted).map_err(|e| e.to_string())?,
    }
    folders::strictly_inside(&deleted, root).map_err(|e| e.to_string())?;
    Ok(deleted)
}

/// When the folder `name` in [`DELETED`] was moved there, in seconds.
fn moved_at(name: &str) -> Option<u64> {
    name.split_once('-')?.0.parse().ok()
}

/// Deletes for good the folders moved into `deleted` more than [`KEPT_DAYS`] before `now`.
fn empty_deleted(deleted: &Path, now: u64) {
    let Ok(entries) = std::fs::read_dir(deleted) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(at) = moved_at(&name) else {
            continue;
        };
        let real_dir = entry
            .path()
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
        if real_dir && now.saturating_sub(at) > KEPT_DAYS * 86_400 {
            if let Err(e) = folders::remove_inside(&entry.path(), deleted) {
                log::warn!(
                    "an old removed scan stays at {}: {e}",
                    entry.path().display()
                );
            }
        }
    }
}

/// Moves the folders in `chosen` that are still unused when looked at again now (see
/// [`survey_show`]) into the scan folder's [`DELETED`] folder, each by a rename, at `now`
/// (seconds since 1970). Folders moved there more than [`KEPT_DAYS`] before are deleted first.
pub fn remove_from_show(
    show: &Path,
    open: &Open,
    chosen: &[PathBuf],
    now: u64,
) -> Result<Moved, String> {
    let survey = survey_show(show, open)?;
    let going: Vec<&Unused> = survey
        .unused
        .iter()
        .filter(|u| chosen.contains(&u.folder))
        .collect();
    let mut moved = Moved {
        deleted: survey.root.join(DELETED),
        ..Moved::default()
    };
    if going.is_empty() {
        return Ok(moved);
    }
    let deleted = deleted_folder(&survey.root)?;
    empty_deleted(&deleted, now);
    for unused in going {
        match move_one(unused, &survey.root, &deleted, now) {
            Ok(to) => {
                log::info!("moved the unused scan {} to {}", unused.name, to.display());
                moved.moved.push(unused.clone());
            }
            Err(e) => moved.stayed.push((unused.name.clone(), e)),
        }
    }
    Ok(moved)
}

/// Moves one folder into `deleted`, whole, by a rename: never a copy, never through a link.
fn move_one(unused: &Unused, root: &Path, deleted: &Path, now: u64) -> Result<PathBuf, String> {
    let meta = unused
        .folder
        .symlink_metadata()
        .map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(linked(&unused.folder));
    }
    folders::strictly_inside(&unused.folder, root).map_err(|e| e.to_string())?;
    let to = (now..now + 100)
        .map(|at| deleted.join(format!("{at}-{}", unused.name)))
        .find(|p| p.symlink_metadata().is_err())
        .ok_or("there is no free name for it in the deleted folder")?;
    std::fs::rename(&unused.folder, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_names_a_folder_only_when_it_ends_in_its_whole_name() {
        assert!(mentions("scan = \"gala.scan/left\"", "left"));
        assert!(mentions("scan = 'C:\\\\a\\\\gala.scan\\\\LEFT'", "left"));
        assert!(!mentions("scan = \"gala.scan/left.take-1\"", "left"));
        assert!(mentions("scan = \"gala.scan/left.take-1\"", "left.take-1"));
        assert!(!mentions("id = \"left\"", "left"));
        assert!(!mentions("scan = \"gala.scan/left-2\"", "left"));
    }

    #[test]
    fn sizes_read_as_a_person_says_them() {
        assert_eq!(size_words(1), "1 KB");
        assert_eq!(size_words(5 * 1024 * 1024), "5 MB");
        assert_eq!(size_words(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
        assert_eq!(moved_at("1766000000-left.take-1a-2-0"), Some(1_766_000_000));
        assert_eq!(moved_at("left"), None);
    }
}
