//! A [`Playlist`] as a file of its own, a setlist (`name.lumap-setlist.toml`): the shows of an
//! evening in order, kept beside them so the folder can move to another computer. Shows in the
//! setlist's folder (or below it) are written relative to it and read back against it; the
//! rest keep the full path. The reading and writing of the file is the app's business.

use super::Playlist;
use std::path::{Component, Path};

/// What a setlist file's name ends in.
pub const SETLIST_EXTENSION: &str = ".lumap-setlist.toml";

/// A file name for a setlist called `name`: its letters and digits in lower case, words joined
/// by `-`, and [`SETLIST_EXTENSION`] (`setlist` when nothing of the name is left).
#[must_use]
pub fn setlist_file_name(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "setlist" } else { slug };
    format!("{slug}{SETLIST_EXTENSION}")
}

/// `path` with [`SETLIST_EXTENSION`] at its end, unless it has it already (a save dialog
/// returns what was typed).
#[must_use]
pub fn with_setlist_extension(path: &str) -> String {
    if path.to_ascii_lowercase().ends_with(SETLIST_EXTENSION) {
        return path.to_string();
    }
    let stem = path
        .strip_suffix(".toml")
        .or_else(|| path.strip_suffix(".TOML"))
        .unwrap_or(path);
    format!("{stem}{SETLIST_EXTENSION}")
}

impl Playlist {
    /// The setlist as it is written into a file in `dir`: every show inside `dir` by its path
    /// from there, with `/` between folders whatever the computer.
    #[must_use]
    pub fn relative_to(&self, dir: &Path) -> Self {
        let mut out = self.clone();
        for entry in &mut out.entries {
            let path = Path::new(&entry.path);
            if let Ok(inside) = path.strip_prefix(dir) {
                let parts: Vec<String> = inside
                    .components()
                    .filter_map(|c| match c {
                        Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect();
                if !parts.is_empty() {
                    entry.path = parts.join("/");
                }
            }
        }
        out
    }

    /// The setlist read from a file in `dir`: every show that was written relative found
    /// against `dir` again.
    #[must_use]
    pub fn resolved_from(&self, dir: &Path) -> Self {
        let mut out = self.clone();
        for entry in &mut out.entries {
            let path = Path::new(&entry.path);
            if !path.is_absolute() && !entry.path.starts_with(['/', '\\']) {
                let mut full = dir.to_path_buf();
                for part in entry.path.split(['/', '\\']).filter(|p| !p.is_empty()) {
                    full.push(part);
                }
                entry.path = full.display().to_string();
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::PlaylistEntry;
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_setlist_is_named_after_itself() {
        assert_eq!(
            setlist_file_name("Friday Gala, 2nd set!"),
            "friday-gala-2nd-set.lumap-setlist.toml"
        );
        assert_eq!(setlist_file_name("  "), "setlist.lumap-setlist.toml");
        assert_eq!(setlist_file_name(""), "setlist.lumap-setlist.toml");
        assert_eq!(with_setlist_extension("a/b"), "a/b.lumap-setlist.toml");
        assert_eq!(with_setlist_extension("a/b.toml"), "a/b.lumap-setlist.toml");
        assert_eq!(
            with_setlist_extension("a/b.LUMAP-SETLIST.TOML"),
            "a/b.LUMAP-SETLIST.TOML"
        );
    }

    #[test]
    fn shows_beside_the_setlist_are_written_relative_and_found_again() {
        let dir = PathBuf::from("evening");
        let inside = dir.join("shows").join("opening.lumap.toml");
        let beside = dir.join("finale.lumap.toml");
        let elsewhere = PathBuf::from("other").join("encore.lumap.toml");
        let mut pl = Playlist {
            name: "Evening".into(),
            ..Playlist::default()
        };
        for p in [&inside, &beside, &elsewhere] {
            pl.add_entry(PlaylistEntry::new(p.display().to_string()));
        }
        pl.entries[1].record = true;
        let written = pl.relative_to(&dir);
        assert_eq!(written.entries[0].path, "shows/opening.lumap.toml");
        assert_eq!(written.entries[1].path, "finale.lumap.toml");
        assert_eq!(written.entries[2].path, elsewhere.display().to_string());
        assert!(written.entries[1].record, "only the paths change");
        // Through the file text and back: the same setlist.
        let text = written.to_toml().unwrap();
        let read = Playlist::from_toml(&text).unwrap();
        let back = read.resolved_from(&dir);
        assert_eq!(back.entries[0].path, inside.display().to_string());
        assert_eq!(back.entries[1].path, beside.display().to_string());
        // A relative path that is not inside the folder is read against the folder too.
        let mut expected = pl.clone();
        expected.entries[2].path = dir.join(&elsewhere).display().to_string();
        assert_eq!(back, expected);
        // A full path stays as it is.
        let mut full = Playlist::default();
        full.add_entry(PlaylistEntry::new("/srv/shows/a.lumap.toml"));
        assert_eq!(
            full.resolved_from(&dir).entries[0].path,
            "/srv/shows/a.lumap.toml"
        );
    }
}
