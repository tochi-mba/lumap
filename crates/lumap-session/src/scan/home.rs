//! A show's scans and media names go where its file goes.
//!
//! A show that was never saved has no folder, so its scans wait in a folder of their own among
//! lumap's settings ([`unsaved_dir`]). The first save brings them beside the show, and *Save as*
//! brings a copy of every scan along and rewrites the media names that were relative to the old
//! folder. Nothing is moved away: undo can still name the old place, and waiting folders nobody
//! names any more are removed after [`KEPT_DAYS`]. Nothing already in the new place is written
//! over: a scan folder there (another show's, as `a.toml`, `a.lumap` and `a.lumap.toml` all keep
//! theirs in `a.scan`, or a file Save As replaced) stays as it is, and the copy goes in a new
//! folder beside it. Walkaround photos too: when another show's are in the new scan folder,
//! this show's copy goes in a folder beside them that the show file names (`walkaround`).

use super::{folders, scan_root, walkaround_store};
use lumap_core::project::{Project, SourceKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

/// Days the scans of a show that was never saved are kept.
pub const KEPT_DAYS: u64 = 30;
/// Days ahead of removal that the start page warns the user.
pub const WARN_DAYS_BEFORE: u64 = 7;
/// Marker file placed inside a waiting folder once its removal warning has been shown.
const WARNED_MARKER: &str = ".removal-warned";

/// Warning shown on the start page before an unsaved show's scan is removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsavedWarning {
    /// Waiting scan folder.
    pub folder: PathBuf,
    /// Folder name.
    pub name: String,
    /// Human-readable date the scan was last modified (e.g. `"12 December"`).
    pub created_label: String,
    /// Human-readable date the scan will be removed (e.g. `"11 January"`).
    pub removes_label: String,
    /// Plain-English notice for the start page.
    pub message: String,
}

/// Formats a `SystemTime` as `"<day> <Month>"` (UTC, no external date crate).
#[must_use]
pub fn format_day_month(time: SystemTime) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let month_name = MONTHS[(month.saturating_sub(1) as usize).min(11)];
    format!("{day} {month_name}")
}

/// Sidecar marker path beside `folder` so writing it never resets `folder`'s modified time.
fn warned_marker_for(folder: &Path) -> Option<PathBuf> {
    let parent = folder.parent()?;
    let name = folder.file_name()?.to_str()?;
    Some(parent.join(format!(".{name}{WARNED_MARKER}")))
}

/// Records that the removal warning for `folder` has been shown once on the start page.
pub fn mark_unsaved_warned(folder: &Path) {
    if folder.is_dir() {
        if let Some(marker) = warned_marker_for(folder) {
            let _ = std::fs::write(marker, b"warned");
        }
    }
}

/// Waiting scan folders older than `KEPT_DAYS - WARN_DAYS_BEFORE` (23 days) that no known show
/// names, formatted for the start page warning banner.
#[must_use]
pub fn unsaved_warnings(dir: &Path, shows: &[PathBuf], now: SystemTime) -> Vec<UnsavedWarning> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let warn_after = Duration::from_secs((KEPT_DAYS.saturating_sub(WARN_DAYS_BEFORE)) * 86_400);
    let keep_for = Duration::from_secs(KEPT_DAYS * 86_400);
    let texts: Vec<String> = shows
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect();
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let folder = entry.path();
        if !folder.is_dir() {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        let Ok(age) = now.duration_since(modified) else {
            continue;
        };
        if age < warn_after {
            continue;
        }
        let name = folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if texts.iter().any(|t| t.contains(name.as_str())) {
            continue;
        }
        let created_label = format_day_month(modified);
        let removes_label = format_day_month(modified + keep_for);
        let message = format!(
            "The scan of an unsaved show from {created_label} will be removed on {removes_label}. Save the show to keep it."
        );
        out.push(UnsavedWarning {
            folder,
            name,
            created_label,
            removes_label,
            message,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Removes waiting folders older than [`KEPT_DAYS`] ONLY when their warning banner was shown
/// at least once ([`mark_unsaved_warned`]).
pub fn clean_unsaved_after_warning(dir: &Path, shows: &[PathBuf], now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let limit = Duration::from_secs(KEPT_DAYS * 86_400);
    let texts: Vec<String> = shows
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect();
    for entry in entries.flatten() {
        let folder = entry.path();
        if !folder.is_dir() {
            continue;
        }
        let Some(marker) = warned_marker_for(&folder) else {
            continue;
        };
        if !marker.is_file() {
            continue;
        }
        let aged = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > limit));
        if !aged {
            continue;
        }
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if texts.iter().any(|t| t.contains(name.as_ref())) {
            continue;
        }
        if let Err(e) = std::fs::remove_dir_all(&folder) {
            log::warn!("an old unsaved scan stays: {e}");
        } else {
            let _ = std::fs::remove_file(marker);
        }
    }
}

/// The temporary folder earlier versions kept the scans of unsaved shows in.
fn old_unsaved_dir() -> PathBuf {
    std::env::temp_dir().join("lumap-scans")
}

/// Where the scans of shows that were never saved wait, a folder for each.
pub fn unsaved_dir() -> PathBuf {
    crate::settings::settings_path()
        .and_then(|p| p.parent().map(|dir| dir.join("unsaved")))
        .unwrap_or_else(old_unsaved_dir)
}

/// A folder for the scans of a new show, unlike any other.
pub fn new_unsaved_home() -> PathBuf {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let since = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    unsaved_dir().join(format!(
        "{:x}-{:x}-{}",
        since.as_nanos(),
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Where a show lived before it was where it is now.
#[derive(Debug)]
pub struct Homes {
    /// Where its scans wait until it is saved (see `Editor::scan_root`).
    pub unsaved: PathBuf,
    /// The folders its file was in before, the last one last.
    pub before: Vec<PathBuf>,
}

impl Default for Homes {
    fn default() -> Self {
        Self {
            unsaved: new_unsaved_home(),
            before: Vec::new(),
        }
    }
}

/// True for a scan folder that waits for its show to be saved.
pub fn is_unsaved(scan: &Path) -> bool {
    scan.starts_with(unsaved_dir()) || scan.starts_with(old_unsaved_dir())
}

/// Said when a show is opened whose scan is not beside it.
pub const WAITS: &str =
    "This show's room scan is still in a temporary folder. Save the show to keep it.";

/// True when a scan of `project` is still where unsaved shows keep theirs.
pub fn waits(project: &Project) -> bool {
    project
        .outputs
        .iter()
        .filter_map(|o| o.scan.as_deref())
        .map(Path::new)
        .any(|scan| is_unsaved(scan) && scan.join("scan.toml").is_file())
}

/// The folder names in a show are relative to.
fn base_of(show: Option<&Path>) -> PathBuf {
    show.and_then(Path::parent)
        .unwrap_or(Path::new("."))
        .to_path_buf()
}

/// How `full` is written in a show whose folder is `base`.
fn name_in(full: &Path, base: &Path) -> String {
    let full = std::path::absolute(full).unwrap_or_else(|_| full.to_path_buf());
    let base = std::path::absolute(base).unwrap_or_else(|_| base.to_path_buf());
    full.strip_prefix(&base).map_or_else(
        |_| full.to_string_lossy().into_owned(),
        |rel| rel.to_string_lossy().replace('\\', "/"),
    )
}

/// Copies the folder `from` to `to`, whole or not at all, in place of one that is there. `to`
/// must lie strictly inside `within`, and `from` must not be `to` or inside it.
///
/// Every copy lumap makes of a scan is made here (Save As, a saved or exported room, a room
/// loaded into a show), and none takes the photos kept with the scan along: they show
/// somebody's room, and were kept for this computer (see `scan::tape`).
pub(crate) fn copy_folder(from: &Path, to: &Path, within: &Path) -> std::io::Result<()> {
    fn copy_into(from: &Path, to: &Path) -> std::io::Result<()> {
        let is_scan = from.join("scan.toml").is_file();
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            if is_scan && entry.file_name() == super::tape::FOLDER {
                continue;
            }
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy_into(&entry.path(), &target)?;
            } else {
                std::fs::copy(entry.path(), target)?;
            }
        }
        Ok(())
    }
    std::fs::create_dir_all(within)?;
    folders::strictly_inside(to, within)?;
    if folders::holds(to, from) {
        return Err(std::io::Error::other(format!(
            "{} is inside the folder it would replace",
            from.display()
        )));
    }
    let coming = folders::beside(to, ".coming");
    folders::remove_inside(&coming, within)?;
    copy_into(from, &coming).inspect_err(|_| {
        let _ = folders::remove_inside(&coming, within);
    })?;
    folders::swap_in(&coming, to, within)
}

/// Every name of a file or folder in `project` that is relative to the show, scans aside.
fn each_media_name(project: &mut Project, f: &mut dyn FnMut(&mut String)) {
    for source in &mut project.sources {
        match &mut source.kind {
            SourceKind::Image { path }
            | SourceKind::Video { path, .. }
            | SourceKind::Sequence { path, .. } => f(path),
            SourceKind::Widget(widget) => f(&mut widget.path),
            _ => {}
        }
    }
    for track in &mut project.soundtrack.tracks {
        f(&mut track.path);
    }
    let sounds = project
        .ambient
        .pieces
        .iter_mut()
        .filter_map(|p| p.sound.as_mut());
    for sound in sounds {
        for path in std::iter::once(&mut sound.path).chain(sound.track.as_mut()) {
            let mut name = path.to_string_lossy().into_owned();
            f(&mut name);
            if *path != Path::new(&name) {
                *path = PathBuf::from(name);
            }
        }
    }
}

/// Every name of a file or folder in `project` that can be relative to the show, scans aside.
pub fn media_names(project: &Project) -> Vec<String> {
    let mut names = Vec::new();
    each_media_name(&mut project.clone(), &mut |name| names.push(name.clone()));
    names
}

/// A relative `name` from a show in `from`, as a show in `to` writes it. `None` when it is not
/// relative or names nothing there.
fn renamed(name: &str, from: &Path, to: &Path) -> Option<String> {
    if name.is_empty() || Path::new(name).is_absolute() {
        return None;
    }
    let at = from.join(name);
    at.exists().then(|| name_in(&at, to))
}

/// Brings what `project` names along as its file goes from `from` (`None`: never saved) to
/// `to`: scans are copied beside it, each into its projector's folder when none is there and
/// otherwise into a new one beside it (never over a folder that is there), and media names
/// rewritten. A scan already in `to`'s scan folder, by any name, is not copied. With the same
/// file it only fetches scans that still wait in [`unsaved_dir`]. Returns what could not be
/// brought, for the user; such a scan keeps its old place.
pub fn bring_home(project: &mut Project, from: Option<&Path>, to: &Path) -> Vec<String> {
    let (old, new) = (base_of(from), base_of(Some(to)));
    let moved = from != Some(to);
    let root = scan_root(to);
    let mut troubles = Vec::new();
    for output in &mut project.outputs {
        let Some(name) = &output.scan else {
            continue;
        };
        let at = lumap_sources::resolve(name, &old);
        if !(moved || is_unsaved(&at)) || !at.join("scan.toml").is_file() {
            continue;
        }
        // Already in the new show's scan folder, by this name or another (`a.toml` and
        // `a.lumap.toml` share `a.scan`; `..` or a link): named as it is, nothing copied.
        if at.starts_with(&root) || folders::holds(&root, &at) {
            output.scan = Some(name_in(&at, &new));
            continue;
        }
        // Its projector's own folder when nothing is there; otherwise a new folder beside it,
        // so a folder that is there (another show's scan, one Undo names, a leftover) is never
        // written over (see `scan::takes`). The copy is named by the file being saved, so it is
        // never one the next save may tidy away. An id from a show someone sent may name any
        // folder: it gets none, and keeps its scan where it was.
        let Some(home) = super::takes::place_for(&root, &output.id) else {
            troubles.push(format!(
                "the scan of {:?} ({})",
                output.id,
                folders::NOT_A_FOLDER
            ));
            output.scan = Some(name_in(&at, &new));
            continue;
        };
        output.scan = Some(match copy_folder(&at, &home, &root) {
            Ok(()) => name_in(&home, &new),
            Err(e) => {
                troubles.push(format!("the scan of {} ({e})", output.id));
                name_in(&at, &new)
            }
        });
    }
    if !moved {
        return troubles;
    }
    let spots = from.map(|from| walkaround_store::photos_of(project, &old, &scan_root(from)));
    if let Some(why) = bring_photos(project, spots.as_deref(), &new, &root) {
        troubles.push(format!("the walkaround photos ({why})"));
    }
    each_media_name(project, &mut |name| {
        if let Some(now) = renamed(name, &old, &new) {
            *name = now;
        }
    });
    troubles
}

/// Brings the walkaround photos at `spots` (`None`: an unsaved show, its photos not on disk yet)
/// into the scan folder `root` of the show whose folder is `new`, and names where they are in
/// `project`. Into `root`'s own walkaround folder when nothing is there; otherwise into a new
/// folder beside it, so another show's photos there are never written over or read as these.
/// The copy is whole or not there at all: when it fails, the show goes on naming its photos in
/// their old place, which nothing changes, and why is returned for the user.
fn bring_photos(
    project: &mut Project,
    spots: Option<&Path>,
    new: &Path,
    root: &Path,
) -> Option<String> {
    let there = walkaround_store::folder(root);
    let taken = there.symlink_metadata().is_ok();
    let spots = spots.filter(|dir| dir.is_dir());
    let (name, trouble) = match spots {
        // The same folder by another name has nothing to bring.
        Some(spots) if folders::overlap(spots, &there) => (None, None),
        // Already beside the new show's scans (`a.toml` and `a.lumap.toml` share `a.scan`).
        Some(spots) if folders::holds(root, spots) => (Some(name_in(spots, new)), None),
        Some(spots) => {
            let home = if taken {
                folders::photos(&there)
            } else {
                there.clone()
            };
            match copy_folder(spots, &home, root) {
                Ok(()) => ((home != there).then(|| name_in(&home, new)), None),
                Err(e) => (Some(name_in(spots, new)), Some(e.to_string())),
            }
        }
        // No photos yet: those there are another show's, so these get a place of their own.
        None => (taken.then(|| name_in(&folders::photos(&there), new)), None),
    };
    project.walkaround = name;
    trouble
}

/// After undo in a show that has moved: names that are relative to one of the folders it was in
/// before, and mean nothing in `base`, are written so that they are found again.
pub fn find_again(project: &mut Project, base: &Path, before: &[PathBuf]) {
    let find = |name: &str| {
        if base.join(name).exists() {
            return None;
        }
        before.iter().rev().find_map(|b| renamed(name, b, base))
    };
    each_media_name(project, &mut |name| {
        if let Some(now) = find(name) {
            *name = now;
        }
    });
    for output in &mut project.outputs {
        if let Some(now) = output.scan.as_deref().and_then(find) {
            output.scan = Some(now);
        }
    }
}

/// Removes the waiting folders that are older than [`KEPT_DAYS`] at `now` and that none of
/// `shows` names: the drafts and shows on this computer lumap knows of.
pub fn clean_unsaved(dir: &Path, shows: &[PathBuf], now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let limit = Duration::from_secs(KEPT_DAYS * 86_400);
    let old: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > limit))
        })
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    if old.is_empty() {
        return;
    }
    let texts: Vec<String> = shows
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect();
    for folder in old {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if texts.iter().any(|t| t.contains(name.as_ref())) {
            continue;
        }
        if let Err(e) = std::fs::remove_dir_all(&folder) {
            log::warn!("an old unsaved scan stays: {e}");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::Editor;
    use lumap_core::project::{demo_project, Source};

    /// A scan folder at `at` whose file says `what`.
    fn scan_at(at: &Path, what: &str) {
        std::fs::create_dir_all(at.join("captures")).unwrap();
        std::fs::write(at.join("scan.toml"), what).unwrap();
        std::fs::write(at.join("captures").join("one.png"), what).unwrap();
    }

    fn scan_of(show: &Path) -> (String, String) {
        let project = Project::load(show).unwrap();
        let name = project.outputs[0].scan.clone().unwrap();
        let folder = lumap_sources::resolve(&name, show.parent().unwrap());
        (
            name,
            std::fs::read_to_string(folder.join("scan.toml")).unwrap_or_default(),
        )
    }

    #[test]
    fn a_scan_made_before_the_first_save_moves_in_with_the_show() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = Editor::new(demo_project(), None);
        let waiting = e.scan_root();
        assert!(is_unsaved(&waiting));
        scan_at(&waiting.join("left"), "first");
        let full = waiting.join("left").to_string_lossy().into_owned();
        e.edit(|p| p.outputs[0].scan = Some(full));

        let show = dir.path().join("gala.lumap.toml");
        e.save_as(&show).unwrap();
        std::fs::remove_dir_all(&waiting).unwrap();
        assert_eq!(
            scan_of(&show),
            ("gala.scan/left".to_string(), "first".to_string())
        );
        assert!(dir.path().join("gala.scan/left/captures/one.png").is_file());

        // Save as, into another folder: its own copy, and the old show keeps its scan.
        let other = dir.path().join("tour").join("night.lumap.toml");
        e.save_as(&other).unwrap();
        assert_eq!(scan_of(&other).0, "night.scan/left");
        assert_eq!(scan_of(&show).0, "gala.scan/left");
        std::fs::remove_dir_all(dir.path().join("gala.scan")).unwrap();
        assert_eq!(scan_of(&other).1, "first");
    }

    #[test]
    fn media_is_found_from_the_new_folder_also_after_undo() {
        let dir = tempfile::tempdir().unwrap();
        let picture = dir.path().join("media").join("a.png");
        std::fs::create_dir_all(picture.parent().unwrap()).unwrap();
        std::fs::write(&picture, "x").unwrap();
        let mut e = Editor::new(demo_project(), None);
        e.save_as(&dir.path().join("a.lumap.toml")).unwrap();
        let kind = SourceKind::Image {
            path: "media/a.png".into(),
        };
        let id = String::from("pic");
        e.edit(|p| p.sources.push(Source { id, kind }));
        e.edit(|p| p.name = "later".into());
        let name = |e: &Editor| {
            let path = e.project.source("pic").unwrap().kind.path().unwrap();
            path.to_string()
        };
        // Into a folder above the media: still relative. Beside it: the full name.
        let tour = dir.path().join("tour").join("b.lumap.toml");
        e.save_as(&tour).unwrap();
        assert!(Path::new(&name(&e)).is_absolute());
        assert!(Path::new(&name(&e)).is_file());
        assert!(e.undo());
        assert!(
            lumap_sources::resolve(&name(&e), &e.base_dir()).is_file(),
            "{}",
            name(&e)
        );
    }

    #[test]
    fn a_show_that_names_the_old_waiting_folder_fetches_its_scan_when_saved() {
        let dir = tempfile::tempdir().unwrap();
        let waiting = new_unsaved_home();
        scan_at(&waiting.join("left"), "old");
        let show = dir.path().join("old.lumap.toml");
        let mut project = demo_project();
        project.outputs[0].scan = Some(waiting.join("left").to_string_lossy().into_owned());
        project.save(&show).unwrap();
        let file = std::fs::read(&show).unwrap();
        let mut e = Editor::open(&show).unwrap();
        // Opening it only says so: the file may be read-only, or open somewhere else.
        assert_eq!(e.status, WAITS);
        assert!(!e.dirty);
        assert_eq!(std::fs::read(&show).unwrap(), file);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        e.save().unwrap();
        std::fs::remove_dir_all(&waiting).unwrap();
        assert_eq!(
            scan_of(&show),
            ("old.scan/left".to_string(), "old".to_string())
        );
    }

    #[test]
    fn a_show_from_a_newer_lumap_is_not_opened_and_not_touched() {
        let dir = tempfile::tempdir().unwrap();
        let waiting = new_unsaved_home();
        scan_at(&waiting.join("left"), "new");
        let show = dir.path().join("new.lumap.toml");
        let mut project = demo_project();
        project.outputs[0].scan = Some(waiting.join("left").to_string_lossy().into_owned());
        project.save(&show).unwrap();
        let newer = std::fs::read_to_string(&show).unwrap().replacen(
            &format!("schema_version = {}", project.schema_version),
            "schema_version = 9999",
            1,
        );
        assert!(newer.contains("9999"));
        std::fs::write(&show, &newer).unwrap();
        assert!(Editor::open(&show).is_err());
        assert_eq!(std::fs::read_to_string(&show).unwrap(), newer);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        std::fs::remove_dir_all(&waiting).unwrap();
    }

    #[test]
    fn a_save_that_fails_leaves_the_show_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = Editor::new(demo_project(), None);
        let waiting = e.scan_root();
        scan_at(&waiting.join("left"), "x");
        let full = waiting.join("left").to_string_lossy().into_owned();
        e.edit(|p| p.outputs[0].scan = Some(full));
        let before = e.project.clone();
        // A folder of the show's own name is in the way, as a read-only place would be.
        let show = dir.path().join("gala.lumap.toml");
        std::fs::create_dir(&show).unwrap();
        assert!(e.save_as(&show).is_err());
        assert_eq!(e.project, before);
        assert_eq!(e.path, None);
        assert!(e.dirty && waiting.join("left").is_dir());
        std::fs::remove_dir_all(&waiting).unwrap();
    }

    #[test]
    fn a_sent_show_whose_projectors_name_other_folders_cannot_replace_them_on_save_as() {
        let dir = tempfile::tempdir().unwrap();
        // Folders of the person's own, outside any scan folder.
        let canaries = [dir.path().join("Documents"), dir.path().join("Pictures")];
        for canary in &canaries {
            std::fs::create_dir_all(canary).unwrap();
            std::fs::write(canary.join("mine.txt"), "mine").unwrap();
        }
        // A show someone sent, with a scan beside it, whose projectors are named after them:
        // one by its full name, one by climbing out of the scan folder Save As makes.
        let sent = dir.path().join("sent");
        scan_at(&sent.join("s"), "sent");
        let mut project = demo_project();
        let hostile = [
            canaries[0].to_string_lossy().into_owned(),
            "../../Pictures".to_string(),
        ];
        for (output, id) in project.outputs.iter_mut().zip(&hostile) {
            for surface in &mut project.surfaces {
                if surface.output == output.id {
                    surface.output.clone_from(id);
                }
            }
            output.id.clone_from(id);
            output.scan = Some("s".into());
        }
        let show = sent.join("gala.lumap.toml");
        project.save(&show).unwrap();

        let mut e = Editor::open(&show).unwrap();
        assert!(e.status.contains("has no scan folder"), "{}", e.status);
        let saved = dir.path().join("out").join("gala.lumap.toml");
        e.save_as(&saved).unwrap();
        for canary in &canaries {
            let left = std::fs::read_to_string(canary.join("mine.txt"));
            assert_eq!(left.ok().as_deref(), Some("mine"), "{}", canary.display());
            assert!(!canary.join("scan.toml").exists(), "{}", canary.display());
        }
        assert!(e.status.contains("Still in its old place"), "{}", e.status);
        // Each keeps the scan it had, named from the new folder.
        let base = saved.parent().unwrap();
        for output in &e.project.outputs {
            let scan = lumap_sources::resolve(output.scan.as_deref().unwrap(), base);
            assert!(scan.join("scan.toml").is_file(), "{}", scan.display());
        }
    }

    #[test]
    fn old_waiting_folders_go_unless_a_show_names_them() {
        let dir = tempfile::tempdir().unwrap();
        let unsaved = dir.path().join("unsaved");
        scan_at(&unsaved.join("aa-1").join("left"), "x");
        scan_at(&unsaved.join("bb-2").join("left"), "x");
        let draft = dir.path().join("draft");
        std::fs::write(&draft, "scan = \"unsaved/bb-2/left\"").unwrap();
        let shows = [draft];
        clean_unsaved(&unsaved, &shows, SystemTime::now());
        assert!(unsaved.join("aa-1").exists(), "still young");
        let later = SystemTime::now() + Duration::from_secs((KEPT_DAYS + 1) * 86_400);
        clean_unsaved(&unsaved, &shows, later);
        assert!(!unsaved.join("aa-1").exists());
        assert!(unsaved.join("bb-2").exists());
    }

    #[test]
    fn unsaved_scan_warns_seven_days_ahead_and_is_not_removed_before_warning() {
        let dir = tempfile::tempdir().unwrap();
        let unsaved = dir.path().join("unsaved");
        let old = unsaved.join("cc-3");
        scan_at(&old.join("left"), "x");
        let now = SystemTime::now();
        // At day 20: no warning yet.
        assert!(unsaved_warnings(&unsaved, &[], now + Duration::from_secs(20 * 86_400)).is_empty());
        // At day 24 (6 days left): warns with exact wording.
        let warns = unsaved_warnings(&unsaved, &[], now + Duration::from_secs(24 * 86_400));
        assert_eq!(warns.len(), 1);
        assert!(warns[0]
            .message
            .contains("The scan of an unsaved show from"));
        assert!(warns[0].message.contains("will be removed on"));
        assert!(warns[0].message.contains("Save the show to keep it."));

        // Even past day 30, clean_unsaved_after_warning refuses until warned once.
        let past = now + Duration::from_secs((KEPT_DAYS + 2) * 86_400);
        clean_unsaved_after_warning(&unsaved, &[], past);
        assert!(old.exists(), "must not delete before warning is shown");

        // Once warned, deletion proceeds past day 30.
        mark_unsaved_warned(&old);
        clean_unsaved_after_warning(&unsaved, &[], past);
        assert!(!old.exists(), "removes after warning was shown");
    }
}
