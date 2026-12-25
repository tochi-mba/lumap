//! What names a scan folder, for Remove unused scans (see `scan::unused`): the shows, autosaves
//! and room mappings in the show's folder and in the recent list and the playlist, the open
//! show and every state its history can reach, each by its scan and media names and by any path
//! in its text that ends in a folder's name.

use super::folders;
use lumap_core::mapping::Mapping;
use lumap_core::Project;
use std::path::{Path, PathBuf};

/// Everything that names a scan folder: paths, and texts any path in which counts.
#[derive(Default)]
pub(super) struct Names {
    pub(super) paths: Vec<PathBuf>,
    pub(super) texts: Vec<String>,
}

/// A path as text to compare without case or the kind of slash, as Windows does.
fn folded(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// True when `a` is `b` or lies inside it, comparing the text of both without case.
fn inside_by_text(a: &Path, b: &Path) -> bool {
    let (a, b) = (folded(a), folded(b));
    let b = b.trim_end_matches('/');
    a == b || a.strip_prefix(b).is_some_and(|rest| rest.starts_with('/'))
}

/// True when `text` holds a path that ends in the folder `name` (after `/` or `\`, and before
/// anything that cannot be part of a folder's name). Letters are compared without case.
pub(super) fn mentions(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    text.match_indices(&name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        matches!(before, Some('/' | '\\'))
            && !after.is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    })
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
pub(super) fn missing_in(project: &Project, base: &Path) -> Option<PathBuf> {
    project
        .outputs
        .iter()
        .filter_map(|o| o.scan.as_deref())
        .map(|s| lumap_sources::resolve(s, base))
        .find(|at| at.symlink_metadata().is_err())
}

impl Names {
    pub(super) fn add_show(&mut self, project: &Project, base: &Path) {
        self.paths.extend(names_in(project, base));
        if let Ok(text) = project.to_toml() {
            self.texts.push(text);
        }
    }

    /// True when anything names `dir` (called `name`) or something inside it, or a folder it
    /// lies in: by the resolved paths, by their text without case, or by any path in a text.
    pub(super) fn name(&self, dir: &Path, name: &str) -> bool {
        self.paths
            .iter()
            .any(|p| inside_by_text(p, dir) || inside_by_text(dir, p) || folders::overlap(p, dir))
            || self.texts.iter().any(|t| mentions(t, name))
    }
}

/// What a file that may name scans turned out to be.
pub(super) enum Read {
    /// A show: its names count, and its text.
    Show(Box<Project>),
    /// Something else that is plainly not a show: only its text counts.
    Text,
}

/// True when a file's name says it is a show or an autosave of one.
fn named_like_a_show(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    [".lumap.toml", ".lumap", ".autosave"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// A file in a show's folder that may name scans: a show, an autosave or a room mapping.
pub(super) fn may_name_scans(file: &Path) -> bool {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    [".toml", ".lumap", ".autosave"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// Said when a file that may name scans cannot be read.
pub(super) fn unreadable(path: &Path, why: &str) -> String {
    format!(
        "{} may name scans, and lumap cannot read it ({why}). Nothing is removed until it can: \
         move the file away, or open it in lumap and save it.",
        path.display()
    )
}

/// Reads the file `path`, its names counted from `base`, into `names`. A show or a room
/// mapping counts by its names and its text; a TOML file that is plainly not a show (none of
/// `schema_version`, `sources`, `outputs`) by its text only. Refuses a file that could be a
/// show and does not read as one.
pub(super) fn read_into(path: &Path, base: &Path, names: &mut Names) -> Result<Read, String> {
    let text = std::fs::read_to_string(path).map_err(|e| unreadable(path, &e.to_string()))?;
    let read = if let Ok(project) = Project::from_toml(&text) {
        names.add_show(&project, base);
        Read::Show(Box::new(project))
    } else if let Ok(mapping) = Mapping::load(path) {
        let scans = mapping.outputs.iter().filter_map(|o| o.scan.as_deref());
        names
            .paths
            .extend(scans.map(|s| lumap_sources::resolve(s, base)));
        Read::Text
    } else {
        let showlike = match text.parse::<toml::Table>() {
            Ok(table) => ["schema_version", "sources", "outputs"]
                .iter()
                .any(|k| table.contains_key(*k)),
            Err(_) => named_like_a_show(path),
        };
        if showlike {
            return Err(unreadable(
                path,
                "it looks like a show but is not one lumap can read",
            ));
        }
        Read::Text
    };
    names.texts.push(text);
    Ok(read)
}

/// Reads every file in the show's folder `base` that may name scans, and `own` (the show's file
/// and its autosave, whatever they are called). Refuses as [`read_into`] does, and when one of
/// `own` names a scan that is not there.
pub(super) fn read_folder(base: &Path, own: &[PathBuf], names: &mut Names) -> Result<(), String> {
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
        if let Read::Show(project) = read_into(path, base, names)? {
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
        }
    }
    Ok(())
}

/// Reads every earlier version of the shows in the folder `base`: each still finds the scan it
/// was made with. One that does not open as a show (damaged, or from a newer lumap) counts by its
/// text; one that cannot be read at all refuses.
pub(super) fn read_versions(base: &Path, names: &mut Names) -> Result<(), String> {
    for text in crate::versions::texts_beside(base)? {
        if let Ok(project) = Project::from_toml(&text) {
            names.add_show(&project, base);
        }
        names.texts.push(text);
    }
    Ok(())
}

/// Reads the shows lumap knows of elsewhere (the recent list, the playlist), each from its own
/// folder. One that is gone from a folder that is still there is skipped; one on a drive or in
/// a folder that is not here, or that does not read, refuses.
pub(super) fn read_others(
    others: &[PathBuf],
    show: &Path,
    names: &mut Names,
) -> Result<(), String> {
    for other in others {
        let other = std::path::absolute(other).unwrap_or_else(|_| other.clone());
        if inside_by_text(&other, show) && inside_by_text(show, &other) {
            continue;
        }
        let base = other.parent().unwrap_or(Path::new(".")).to_path_buf();
        if other.symlink_metadata().is_err() {
            if base.is_dir() {
                continue;
            }
            return Err(format!(
                "lumap knows of the show {}, and its folder is not here (a drive that is not \
                 plugged in?). Nothing is removed while lumap cannot read it: plug it in, or \
                 take it off the recent list.",
                other.display()
            ));
        }
        match read_into(&other, &base, names)? {
            Read::Show(_) => {}
            Read::Text => {
                return Err(unreadable(
                    &other,
                    "it is on lumap's list of shows, and is not a show",
                ))
            }
        }
    }
    Ok(())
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
    fn paths_compare_without_case_or_the_kind_of_slash() {
        let dir = Path::new("C:/Shows/gala.scan/.lumap-removed");
        assert!(inside_by_text(
            Path::new("c:\\shows\\GALA.scan\\.Lumap-Removed\\1-left"),
            dir
        ));
        assert!(!inside_by_text(
            Path::new("C:/Shows/gala.scan/.lumap-removed2"),
            dir
        ));
    }
}
