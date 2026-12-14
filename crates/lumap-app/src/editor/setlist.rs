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
    std::fs::write(&path, text)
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
