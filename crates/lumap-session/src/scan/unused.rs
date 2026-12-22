//! Remove unused scans: the scan folders in a show's `<show>.scan` folder that nothing names
//! any more, listed with their sizes and, when the person says so, moved out of the way.
//!
//! A room scan is hours of a person's work, so this refuses rather than guesses. A folder is
//! listed only when it is a projector's folder (`<id>`) or a scan taken in beside one
//! (`<id>.take-...`), a real folder (never a link or a junction) right inside the scan folder
//! holding a whole scan (its `scan.toml`), and named by none of (see `unused_names`): the open
//! show as it is now; every state its undo and redo steps can bring back; the undo-tonight list;
//! a scan the window loaded or named this session; every show, autosave or room mapping file in
//! the show's own folder (`a.toml`, `a.lumap`, `a.lumap.toml` and copies a file manager makes
//! beside them share `a.scan`), and every earlier version kept there (see `crate::versions`);
//! and the shows on the recent list, in the playlist and in the
//! setlist saved last (see [`known_shows`]). No folder whose name starts with `walkaround` is
//! ever listed. A file
//! counts by every scan and media name it holds and by any path in its text that ends in the
//! folder's name.
//!
//! Nothing is listed while the show has never been saved, while a scan runs, during a show,
//! while a rule is being tried, while a file that could be a show does not read as one, while a
//! show lumap knows of is on a drive or in a folder that is not here, while the show or its
//! autosave names a scan folder that is not there, while the undo history cannot be read, or
//! while a link or junction stands where a scan folder would be.
//!
//! Removing moves each folder whole, by a rename on the same disk, into the scan folder's
//! [`REMOVED`] folder beside a marker (see `unused_removed`). After [`KEPT_DAYS`] (the rule
//! deleted rooms follow, `mappings::DELETED_DAYS`) they are listed again, to be deleted for good
//! only when the person agrees. Until then each can be put back (see `unused_back`).

use super::unused_names::{missing_in, read_folder, read_others, read_versions, Names};
use super::{folders, scan_root};
use crate::state::Editor;
use lumap_core::Project;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub use super::unused_back::{away, away_of, put_back, put_back_in, Away, Back, PutBack, Removed};
pub use super::unused_removed::{Expired, REMOVED};

/// Days a removed scan is kept in [`REMOVED`] before it is offered for deleting for good.
pub const KEPT_DAYS: u64 = crate::mappings::DELETED_DAYS;

/// Said when the show was never saved.
pub const NOT_SAVED: &str = "Save the show first: a show that was never saved has no scan \
     folder of its own, so lumap cannot tell which scans it uses.";
/// Said during a show.
pub const SHOW_RUNNING: &str = "Leave show mode first: scans are not moved during a show.";
/// Said while a scan runs.
pub const SCANNING: &str =
    "Wait for the scan to finish: its new folder is not named by the show until it is taken in.";
/// Said while a rule is being tried.
pub const TRYING: &str =
    "Put back or keep the rule you are trying first: the show it would put back may name scans.";
/// Said when the undo history cannot be read.
pub const HISTORY: &str = "lumap cannot read every step of Undo and Redo, so it cannot tell \
     which scans they bring back. Save and open the show again, then try again.";
/// What lumap cannot see, said every time scans are listed.
pub const UNSEEN: &str = "lumap cannot see a lumap started with another settings folder: close \
     any other lumap on this computer before you go on.";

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

/// What the scan folder holds that nothing names, and the removed scans past their days.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Survey {
    /// The show's scan folder.
    pub root: PathBuf,
    /// The folders nothing names, by name.
    pub unused: Vec<Unused>,
    /// Scans removed more than [`KEPT_DAYS`] ago, to delete for good.
    pub expired: Vec<Expired>,
}

impl Survey {
    /// Every byte the unused folders hold.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.unused.iter().map(|u| u.bytes).sum()
    }

    /// True when there is nothing to ask about.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.unused.is_empty() && self.expired.is_empty()
    }

    /// The unused scan folders, to move away.
    #[must_use]
    pub fn to_move(&self) -> Vec<PathBuf> {
        self.unused.iter().map(|u| u.folder.clone()).collect()
    }

    /// The removed scans past their days, to delete for good (only when asked for that).
    #[must_use]
    pub fn to_delete(&self) -> Vec<PathBuf> {
        self.expired.iter().map(|e| e.hold.clone()).collect()
    }
}

/// What the open show holds besides its file: the show as it is now, every show its history can
/// bring back, the scan folders the window loaded or named, and the other shows lumap knows of.
#[derive(Debug, Clone, Default)]
pub struct Open {
    /// The show as it is in the window, saved or not.
    pub current: Option<Project>,
    /// Every state the history (and the undo-tonight list) can bring back.
    pub history: Vec<Arc<Project>>,
    /// Scan folders the window loaded or named this session.
    pub folders: Vec<PathBuf>,
    /// Show files on the recent list and in the playlist.
    pub others: Vec<PathBuf>,
}

/// What was moved or deleted, and where to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Moved {
    /// The folder they went to.
    pub removed: PathBuf,
    /// The folders moved.
    pub moved: Vec<Unused>,
    /// The removed scans deleted for good.
    pub deleted: Vec<Expired>,
    /// What stayed, and why.
    pub stayed: Vec<(String, String)>,
}

impl Moved {
    /// The sentence that says what happened, where the scans went and for how long.
    #[must_use]
    pub fn said(&self) -> String {
        let mut out = if self.moved.is_empty() {
            if self.deleted.is_empty() {
                "No scans were moved.".to_string()
            } else {
                String::new()
            }
        } else {
            let bytes = self.moved.iter().map(|u| u.bytes).sum();
            format!(
                "Moved {} ({}) to {}. To bring one back, press Put back beside it in Remove \
                 unused scans, in the Tools menu of the Map. Nothing there is deleted for \
                 {KEPT_DAYS} days, and then only when you say so.",
                lumap_core::words::count(self.moved.len(), "unused scan"),
                size_words(bytes),
                self.removed.display()
            )
        };
        if !self.deleted.is_empty() {
            let _ = write!(
                out,
                "{}Deleted {} removed more than {KEPT_DAYS} days ago for good.",
                if out.is_empty() { "" } else { " " },
                lumap_core::words::count(self.deleted.len(), "scan")
            );
        }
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

/// What the open show in `editor` holds besides its file, and its file. `others` are the show
/// files lumap knows of elsewhere. Refused during a show, while a scan runs (`scanning`, or a
/// pattern is up), while a rule is tried, for a show never saved, and when a step of the
/// history cannot be read.
pub fn open_of(
    editor: &Editor,
    scanning: bool,
    others: Vec<PathBuf>,
) -> Result<(PathBuf, Open), String> {
    if editor.show_mode {
        return Err(SHOW_RUNNING.into());
    }
    if scanning || (editor.scan_pattern.is_some() && !editor.tool_stage_active()) {
        return Err(SCANNING.into());
    }
    if editor.trying_a_rule() {
        return Err(TRYING.into());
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
            others,
        },
    ))
}

/// The scan folders of the show open in `editor` that nothing names (see the module).
pub fn survey(editor: &Editor, scanning: bool, others: Vec<PathBuf>) -> Result<Survey, String> {
    let (path, open) = open_of(editor, scanning, others)?;
    survey_show(&path, &open, crate::mappings::now_unix())
}

/// Moves the folders in `chosen` that are still unused, and deletes the removed scans in it
/// still past their days (all looked at again now), for the show open in `editor`.
pub fn remove(
    editor: &Editor,
    scanning: bool,
    others: Vec<PathBuf>,
    chosen: &[PathBuf],
) -> Result<Moved, String> {
    let (path, open) = open_of(editor, scanning, others)?;
    remove_from_show(&path, &open, chosen, crate::mappings::now_unix())
}

/// Said when a link stands where lumap would move a folder.
pub(super) fn linked(path: &Path) -> String {
    format!(
        "{} is a link to another folder. lumap never moves scans through a link: remove it \
         yourself or put the folder there.",
        path.display()
    )
}

/// True when `name` can be a scan folder this lists: a projector's own, or a take beside one.
fn is_scan_name(name: &str) -> bool {
    // The walkaround photos live in `walkaround` (`walkaround_store::folder`), and newer shows
    // name folders like `walkaround.photos-...` from a field this code does not read. None of
    // them is a scan this knows how to tell is unused, so no folder whose name starts with
    // `walkaround` is ever listed, moved or deleted.
    if name
        .get(..10)
        .is_some_and(|start| start.eq_ignore_ascii_case("walkaround"))
    {
        return false;
    }
    folders::is_plain_name(name) || folders::take_of(name).is_some()
}

/// The show files lumap knows of besides the open one, any of which may name a scan here by
/// its full path: the recent list, the shows in `loaded` (the playlist open in the window) and
/// those in the setlist saved last. With them, a line to say when that setlist was deleted and
/// is skipped. Refused while the saved setlist's folder is not here (a drive that is not
/// plugged in), or the setlist is there and does not read.
pub fn known_shows(
    settings: &crate::settings::Settings,
    loaded: &[PathBuf],
) -> Result<(Vec<PathBuf>, Option<String>), String> {
    let mut shows = settings.recent.clone();
    shows.extend(loaded.iter().cloned());
    let Some(path) = settings.last_setlist.as_deref() else {
        return Ok((shows, None));
    };
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    if path.symlink_metadata().is_err() {
        if dir.is_dir() {
            let note = format!(
                "The setlist saved last, {}, is no longer there, so it was not read.",
                path.display()
            );
            return Ok((shows, Some(note)));
        }
        return Err(format!(
            "lumap knows of the setlist {}, and its folder is not here (a drive that is not \
             plugged in?). Nothing is removed while lumap cannot read it: plug it in, or open \
             another setlist in lumap.",
            path.display()
        ));
    }
    let read = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| lumap_core::playlist::Playlist::from_toml(&t).map_err(|e| e.to_string()));
    let Ok(playlist) = read else {
        return Err(format!(
            "The setlist {} does not read, so lumap cannot tell which shows it names. Open it \
             in lumap or remove it, then try again.",
            path.display()
        ));
    };
    // Looking in a show on a share would sign in to that machine because a file said so.
    let elsewhere = playlist
        .entries
        .iter()
        .find_map(|e| Some((&e.path, lumap_sources::local_path::remote(&e.path)?)));
    if let Some((show, why)) = elsewhere {
        return Err(format!(
            "The setlist {} names the show \"{show}\", which is {}. lumap does not look there, \
             so it cannot tell which scans that show names. Open another setlist in lumap, then \
             try again.",
            path.display(),
            why.what()
        ));
    }
    let playlist = playlist.resolved_from(dir);
    shows.extend(playlist.entries.iter().map(|e| PathBuf::from(&e.path)));
    Ok((shows, None))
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
        if meta.file_type().is_symlink() && is_scan_name(&name) {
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
pub(super) fn measure(dir: &Path) -> std::io::Result<(u64, Option<SystemTime>)> {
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

/// Everything that names a scan folder of the show at `show` (absolute), with `open`.
fn names_for(show: &Path, open: &Open) -> Result<Names, String> {
    let base = show.parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut names = Names::default();
    let own: Vec<PathBuf> = std::iter::once(show.to_path_buf())
        .chain(crate::autosave::written_places(show))
        .collect();
    read_folder(&base, &own, &mut names)?;
    read_versions(&base, &mut names)?;
    read_others(&open.others, show, &mut names)?;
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
    Ok(names)
}

/// The scan folders of the show saved at `show` that nothing names, and the removed scans past
/// their days at `now` (seconds since 1970), with `open` what lumap holds besides the show's
/// file (empty but for `others` from the command line). See the module for the rule and every
/// refusal.
pub fn survey_show(show: &Path, open: &Open, now: u64) -> Result<Survey, String> {
    let show = std::path::absolute(show).map_err(|e| e.to_string())?;
    if show.is_dir() {
        return Err(format!(
            "{} is a folder. Give the show's file, such as gala.lumap.toml.",
            show.display()
        ));
    }
    if !show.is_file() {
        return Err(NOT_SAVED.into());
    }
    let root = scan_root(&show);
    let mut survey = Survey {
        root: root.clone(),
        ..Survey::default()
    };
    match root.symlink_metadata() {
        Err(_) => return Ok(survey),
        Ok(meta) if meta.file_type().is_symlink() => return Err(linked(&root)),
        Ok(meta) if !meta.is_dir() => return Ok(survey),
        Ok(_) => {}
    }
    let names = names_for(&show, open)?;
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
    survey.expired = super::unused_removed::expired(&root, &names, now)?;
    Ok(survey)
}

/// Moves the folders in `chosen` that are still unused when looked at again now (see
/// [`survey_show`]) into the scan folder's [`REMOVED`] folder, each by a rename, at `now`
/// (seconds since 1970), and deletes for good the removed scans in `chosen` still past their
/// days. Nothing the person was not shown goes.
pub fn remove_from_show(
    show: &Path,
    open: &Open,
    chosen: &[PathBuf],
    now: u64,
) -> Result<Moved, String> {
    let survey = survey_show(show, open, now)?;
    let mut done = Moved {
        removed: survey.root.join(REMOVED),
        ..Moved::default()
    };
    for unused in survey.unused.iter().filter(|u| chosen.contains(&u.folder)) {
        match super::unused_removed::move_away(&unused.folder, &unused.name, &survey.root, now) {
            Ok(to) => {
                log::info!("moved the unused scan {} to {}", unused.name, to.display());
                done.moved.push(unused.clone());
            }
            Err(e) => done.stayed.push((unused.name.clone(), e)),
        }
    }
    for old in survey.expired.iter().filter(|e| chosen.contains(&e.hold)) {
        match super::unused_removed::delete(old, &survey.root) {
            Ok(()) => {
                log::info!("deleted the removed scan {} for good", old.hold.display());
                done.deleted.push(old.clone());
            }
            Err(e) => done.stayed.push((old.name.clone(), e)),
        }
    }
    // What was asked for and is no longer as it was listed is named, not passed over.
    let listed: Vec<PathBuf> = survey
        .to_move()
        .into_iter()
        .chain(survey.to_delete())
        .collect();
    for gone in chosen.iter().filter(|c| !listed.contains(c)) {
        let name = gone.file_name().map_or_else(
            || gone.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let why = "something names it now, or it is no longer there".to_string();
        done.stayed.push((name, why));
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_a_person_says_them() {
        assert_eq!(size_words(1), "1 KB");
        assert_eq!(size_words(5 * 1024 * 1024), "5 MB");
        assert_eq!(size_words(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }
}
