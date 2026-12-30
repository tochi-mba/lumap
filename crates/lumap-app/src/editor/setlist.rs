//! Setlists on the disk: a show playlist saved as `name.lumap-setlist.toml` and opened again,
//! with the shows beside it written relative so the folder can move (see
//! [`lumap_core::playlist::Playlist::relative_to`]). And the setlist's countdown to its next
//! show, handed to the editor so the projectors show it.

use lumap_core::playlist::{with_setlist_extension, Playlist, PlaylistPhase, PlaylistRunner};
use std::path::{Path, PathBuf};

/// Writes `playlist` to `path` (given the setlist extension when it lacks it). Returns the file
/// written.
pub fn save_setlist(playlist: &Playlist, path: &Path) -> Result<PathBuf, String> {
    let path = PathBuf::from(with_setlist_extension(&path.display().to_string()));
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let text = playlist
        .relative_to(dir)
        .to_toml()
        .map_err(|e| format!("The setlist could not be written: {e}"))?;
    lumap_session::atomic_write::write_text(&path, &text)
        .map_err(|e| format!("The setlist could not be saved to {}: {e}", path.display()))?;
    Ok(path)
}

/// Reads the setlist at `path`, its shows found against its folder. A setlist without a name
/// is called after its file.
pub fn load_setlist(path: &Path) -> Result<Playlist, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("The setlist {} could not be read: {e}", path.display()))?;
    let read = Playlist::from_toml(&text)
        .map_err(|e| format!("{} is not a setlist lumap can read: {e}", path.display()))?;
    // The list can be somebody else's, and opening a show on a share signs in to that machine.
    // As it is written: the shows beside a list on a share the person opened are beside it.
    let elsewhere = read
        .entries
        .iter()
        .find_map(|e| Some((&e.path, lumap_sources::local_path::remote(&e.path)?)));
    if let Some((show, why)) = elsewhere {
        return Err(format!(
            "The setlist {} names the show \"{show}\", which is {}, so lumap did not open the \
             setlist. Copy that show to this computer and make the setlist again with the copy.",
            path.display(),
            why.what()
        ));
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut playlist = read.resolved_from(dir);
    if playlist.name.trim().is_empty() {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let lower = file.to_ascii_lowercase();
        let cut = lower
            .strip_suffix(lumap_core::playlist::SETLIST_EXTENSION)
            .map_or(file.len(), str::len);
        playlist.name = file[..cut].to_string();
    }
    Ok(playlist)
}

/// The button that opens the setlist saved or opened last.
pub const OPEN_LAST: &str = "Open last setlist";

/// The setlist saved or opened last, as the Setlist card and LIVE LOCK offer it. Whether
/// its file is there is read when the path changes and again when it is opened, not every frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LastSetlist {
    /// Its file.
    pub path: Option<PathBuf>,
    /// The file was there when last looked at.
    pub there: bool,
}

impl LastSetlist {
    /// The last setlist at `path`, looked for on the disk now.
    #[must_use]
    pub fn of(path: Option<&Path>) -> Self {
        Self {
            path: path.map(Path::to_path_buf),
            there: path.is_some_and(Path::is_file),
        }
    }

    /// Why it cannot be opened, or `None` when it can.
    #[must_use]
    pub fn blocked(&self) -> Option<&'static str> {
        match (&self.path, self.there) {
            (None, _) => Some("No setlist has been saved or opened yet."),
            (Some(_), false) => Some("The last setlist's file is gone: it was moved or deleted."),
            (Some(_), true) => None,
        }
    }

    /// What the button's hover says: the file it opens.
    #[must_use]
    pub fn hover(&self) -> String {
        self.path.as_ref().map_or_else(String::new, |p| {
            format!("Open {} in place of this playlist", p.display())
        })
    }
}

/// What the projectors should count down while `runner` counts down to its next show: seconds
/// left, seconds in all and the words, or nothing.
#[must_use]
pub fn wall_countdown(runner: &PlaylistRunner) -> Option<(f64, f64, String)> {
    let PlaylistPhase::Countdown { index, remaining } = runner.phase else {
        return None;
    };
    let entry = runner.playlist.entries.get(index)?;
    Some((
        remaining.max(0.0),
        entry.countdown_seconds.max(remaining),
        format!("Next: {}", entry.display_name()),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::playlist::PlaylistEntry;

    #[test]
    fn a_setlist_saved_and_opened_again_is_the_same_setlist() {
        let dir = tempfile::tempdir().unwrap();
        let shows = dir.path().join("shows");
        let mut pl = Playlist {
            name: "Friday".into(),
            return_to_ambient: false,
            ..Playlist::default()
        };
        let mut first = PlaylistEntry::new(shows.join("a.lumap.toml").display().to_string());
        first.countdown_seconds = 10.0;
        first.label = "Opening".into();
        let mut second = PlaylistEntry::new(dir.path().join("b.lumap.toml").display().to_string());
        second.record = true;
        second.gap_seconds = 0.0;
        pl.add_entry(first);
        pl.add_entry(second);
        let written = save_setlist(&pl, &dir.path().join("friday")).unwrap();
        assert_eq!(written, dir.path().join("friday.lumap-setlist.toml"));
        let text = std::fs::read_to_string(&written).unwrap();
        assert!(text.contains("\"shows/a.lumap.toml\""), "{text}");
        assert!(text.contains("\"b.lumap.toml\""), "{text}");
        assert_eq!(load_setlist(&written).unwrap(), pl);
        // A setlist without a name is called after its file.
        let mut nameless = pl.clone();
        nameless.name.clear();
        let written = save_setlist(&nameless, &dir.path().join("late.lumap-setlist.toml")).unwrap();
        assert_eq!(load_setlist(&written).unwrap().name, "late");
        // What is not there, or not a setlist, says so.
        let missing = load_setlist(&dir.path().join("nope.lumap-setlist.toml")).unwrap_err();
        assert!(missing.contains("could not be read"), "{missing}");
        std::fs::write(dir.path().join("bad.lumap-setlist.toml"), "entries = 3").unwrap();
        let bad = load_setlist(&dir.path().join("bad.lumap-setlist.toml")).unwrap_err();
        assert!(bad.contains("not a setlist"), "{bad}");
    }

    /// `file` named another way, which the system opens as well and which could as easily be
    /// another machine: with two slashes in front, or through Windows' `//./`.
    fn odd(file: &Path) -> String {
        let plain = file.display().to_string().replace('\\', "/");
        let lead = if plain.starts_with('/') { "/" } else { "//./" };
        format!("{lead}{plain}")
    }

    #[test]
    fn a_setlist_that_names_a_show_on_another_machine_is_not_opened() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("a.lumap.toml");
        lumap_core::project::demo_project().save(&show).unwrap();
        let climbing =
            odd(&dir.path().join("..").join(dir.path().file_name().unwrap())) + "/a.lumap.toml";
        // It is there under that name, so only the check keeps it from being opened.
        assert!(Path::new(&climbing).is_file(), "{climbing}");
        let list = dir.path().join("sent.lumap-setlist.toml");
        for named in [
            climbing.as_str(),
            "//203.0.113.9/shows/a.lumap.toml",
            "\\\\.\\C:\\..\\UNC\\203.0.113.9\\shows\\a.lumap.toml",
        ] {
            std::fs::write(
                &list,
                format!("[[entries]]\npath = \"a.lumap.toml\"\n[[entries]]\npath = '{named}'\n"),
            )
            .unwrap();
            let why = load_setlist(&list).unwrap_err();
            assert!(why.contains(named), "{why}");
            assert!(why.contains("not a file on this computer"), "{why}");
            assert!(why.contains("Copy that show"), "{why}");
        }
        // The show beside the list is no trouble.
        std::fs::write(&list, "[[entries]]\npath = \"a.lumap.toml\"\n").unwrap();
        assert_eq!(load_setlist(&list).unwrap().entries.len(), 1);
    }

    #[test]
    fn the_last_setlist_says_why_it_cannot_be_opened() {
        let dir = tempfile::tempdir().unwrap();
        let none = LastSetlist::of(None);
        assert!(none.blocked().unwrap().contains("No setlist"));
        assert_eq!(none.hover(), "");
        let file = dir.path().join("friday.lumap-setlist.toml");
        let gone = LastSetlist::of(Some(&file));
        assert!(gone.blocked().unwrap().contains("gone"));
        std::fs::write(&file, "").unwrap();
        let there = LastSetlist::of(Some(&file));
        assert_eq!(there.blocked(), None);
        assert!(there.hover().contains("friday.lumap-setlist.toml"));
    }

    #[test]
    fn the_projectors_count_down_to_the_next_show_only_while_the_setlist_does() {
        let mut pl = Playlist::default();
        let mut entry = PlaylistEntry::new("shows/finale.lumap.toml");
        entry.countdown_seconds = 8.0;
        pl.add_entry(entry);
        let mut runner = PlaylistRunner::new(pl);
        assert_eq!(wall_countdown(&runner), None);
        assert_eq!(runner.start_from(0), None, "it counts down first");
        assert_eq!(
            wall_countdown(&runner),
            Some((8.0, 8.0, "Next: finale".to_string()))
        );
        runner.tick(3.0, false);
        assert_eq!(wall_countdown(&runner).unwrap().0, 5.0);
        runner.tick(6.0, false);
        assert_eq!(wall_countdown(&runner), None, "the show has started");
    }
}
