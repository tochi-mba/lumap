//! Storage helper for user pictures brought into a show via *Bring it to life*.
//!
//! Everything lumap keeps lives inside `<show>.media/` beside the show file, referenced only
//! by relative filename so moving the show folder keeps every picture working. Nothing is sent
//! anywhere, original files in the person's own folders are never modified or deleted, and
//! [`delete_everything_brought`] empties `<show>.media/` cleanly (refused during a live show).

use std::fs;
use std::path::{Component, Path, PathBuf};

/// One-line privacy summary shown on every *Bring it to life* tile.
pub const KEPT_NOTICE: &str = "Keeps: your picture, with the show, until you remove it.";
/// Refusal message when a picture cannot be opened or has an unsupported format.
pub const BAD_PICTURE_MSG: &str = "lumap could not open that picture. Try a JPEG or a PNG.";
/// Refusal message when attempting to delete brought media during a live show.
pub const LIVE_DELETE_MSG: &str = "Leave show mode before deleting brought media.";

const SUPPORTED_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Returns the `<show>.media/` directory beside `show_path` (`party.lumap.toml` -> `party.media`).
#[must_use]
pub fn media_dir_for_show(show_path: &Path) -> PathBuf {
    let parent = show_path.parent().unwrap_or_else(|| Path::new(""));
    let file_name = show_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("show");
    let stem = file_name
        .strip_suffix(".lumap.toml")
        .or_else(|| file_name.strip_suffix(".toml"))
        .unwrap_or(file_name);
    let safe_stem = if stem.is_empty() { "show" } else { stem };
    parent.join(format!("{safe_stem}.media"))
}

/// Validates a relative filename stored for `<show>.media/`, blocking absolute paths,
/// separators, and `..` traversal components.
#[must_use]
pub fn is_safe_media_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        return false;
    }
    let path = Path::new(trimmed);
    let mut comps = path.components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

/// Resolves a stored relative filename inside `show_path`'s `<show>.media/` directory.
/// Returns `None` if `stored` is unsafe (traversal/absolute) or points outside the folder.
#[must_use]
pub fn resolve_in_show(show_path: &Path, stored: &str) -> Option<PathBuf> {
    if !is_safe_media_name(stored) {
        return None;
    }
    Some(media_dir_for_show(show_path).join(stored.trim()))
}

fn sanitize_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "picture".into()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Copies a user-selected image into `<show>.media/` without touching the original file.
/// Returns the relative filename to store in the show so moving the show folder keeps it valid.
pub fn import_picture(show_path: &Path, source: &Path) -> Result<String, String> {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| SUPPORTED_EXTS.contains(&e.as_str()))
        .ok_or_else(|| BAD_PICTURE_MSG.to_string())?;
    let bytes = fs::read(source).map_err(|_| BAD_PICTURE_MSG.to_string())?;
    if bytes.is_empty() {
        return Err(BAD_PICTURE_MSG.into());
    }
    let dir = media_dir_for_show(show_path);
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create media folder: {e}"))?;
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .map_or_else(|| "picture".into(), sanitize_stem);
    let mut candidate = format!("{stem}.{ext}");
    let mut n = 2usize;
    while dir.join(&candidate).exists() {
        candidate = format!("{stem}-{n}.{ext}");
        n = n.saturating_add(1);
    }
    let dest = dir.join(&candidate);
    fs::write(&dest, bytes).map_err(|e| format!("Could not copy picture into show media: {e}"))?;
    Ok(candidate)
}

/// Counts regular files currently kept inside `<show>.media/`.
#[must_use]
pub fn count_files(show_path: &Path) -> usize {
    let dir = media_dir_for_show(show_path);
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|ft| ft.is_file()))
        .count()
}

/// Empties `<show>.media/` (never following symlinks, never touching original user folders).
/// Refused while `show_mode` is true. Returns the number of files deleted.
pub fn delete_everything_brought(show_path: &Path, show_mode: bool) -> Result<usize, String> {
    if show_mode {
        return Err(LIVE_DELETE_MSG.into());
    }
    let dir = media_dir_for_show(show_path);
    let meta = match fs::symlink_metadata(&dir) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(format!("Could not inspect media folder: {e}")),
    };
    let ft = meta.file_type();
    if ft.is_symlink() || !ft.is_dir() {
        return Err("Refused to delete brought media: folder is a link or not a directory.".into());
    }
    let entries = fs::read_dir(&dir).map_err(|e| format!("Could not read media folder: {e}"))?;
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_file() {
            fs::remove_file(entry.path())
                .map_err(|e| format!("Could not delete brought file: {e}"))?;
            removed = removed.saturating_add(1);
        }
    }
    let _ = fs::remove_dir(&dir);
    Ok(removed)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn show_moved_to_another_folder_still_finds_its_pictures() {
        let origin = tempfile::tempdir().unwrap();
        let folder_a = tempfile::tempdir().unwrap();
        let folder_b = tempfile::tempdir().unwrap();

        let src_pic = origin.path().join("My Cat!.PNG");
        let payload = b"fake-png-bytes-123";
        fs::write(&src_pic, payload).unwrap();

        let show_a = folder_a.path().join("party.lumap.toml");
        fs::write(&show_a, "name = \"Party\"\n").unwrap();
        let stored = import_picture(&show_a, &src_pic).unwrap();
        assert_eq!(stored, "my-cat.png");
        assert_eq!(count_files(&show_a), 1);

        // Move show file and its sibling <show>.media/ folder to a completely different directory.
        let show_b = folder_b.path().join("party.lumap.toml");
        let media_a = media_dir_for_show(&show_a);
        let media_b = media_dir_for_show(&show_b);
        fs::create_dir_all(&media_b).unwrap();
        fs::rename(media_a.join(&stored), media_b.join(&stored)).unwrap();
        fs::rename(&show_a, &show_b).unwrap();

        let found = resolve_in_show(&show_b, &stored).unwrap();
        assert_eq!(fs::read(found).unwrap(), payload);
        assert!(src_pic.exists(), "original picture stays in user folder");
    }

    #[test]
    fn delete_everything_brought_empties_folder_and_keeps_original() {
        let origin = tempfile::tempdir().unwrap();
        let show_dir = tempfile::tempdir().unwrap();
        let show = show_dir.path().join("room.lumap.toml");
        let p1 = origin.path().join("one.jpg");
        let p2 = origin.path().join("two.png");
        fs::write(&p1, b"jpg").unwrap();
        fs::write(&p2, b"png").unwrap();

        let _ = import_picture(&show, &p1).unwrap();
        let _ = import_picture(&show, &p2).unwrap();
        assert_eq!(count_files(&show), 2);

        // Refused during a live show.
        assert_eq!(
            delete_everything_brought(&show, true),
            Err(LIVE_DELETE_MSG.into())
        );
        assert_eq!(count_files(&show), 2);

        // Deletes only files inside <show>.media/, leaving user's originals untouched.
        assert_eq!(delete_everything_brought(&show, false), Ok(2));
        assert_eq!(count_files(&show), 0);
        assert!(!media_dir_for_show(&show).exists());
        assert!(p1.exists() && p2.exists());
    }

    #[test]
    fn resolve_in_show_rejects_traversal_and_absolute_paths() {
        let show = Path::new("/shows/demo.lumap.toml");
        for bad in [
            "",
            "  ",
            "../secret.png",
            "sub/a.png",
            "sub\\a.png",
            "/etc/passwd",
        ] {
            assert_eq!(resolve_in_show(show, bad), None, "must reject {bad:?}");
        }
        assert_eq!(
            resolve_in_show(show, "cat.png"),
            Some(PathBuf::from("/shows/demo.media/cat.png"))
        );
    }

    #[test]
    fn import_picture_refuses_bad_extension_with_plain_message() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("demo.lumap.toml");
        let bad = dir.path().join("notes.txt");
        fs::write(&bad, b"hello").unwrap();
        assert_eq!(import_picture(&show, &bad), Err(BAD_PICTURE_MSG.into()));
    }

    #[test]
    fn delete_everything_brought_refuses_non_directory_media_path() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("demo.lumap.toml");
        let fake_media = media_dir_for_show(&show);
        fs::write(&fake_media, b"not a dir").unwrap();
        assert!(delete_everything_brought(&show, false).is_err());
        assert!(fake_media.is_file());
    }
}
