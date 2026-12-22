//! Where what a phone sends is written: a folder of this user's own under the settings folder,
//! never the temp folder every user of the computer shares, and in files only this user can
//! read (`platform::restrict_owner_only`).
//!
//! The app says where its settings are once, as it starts ([`keep_uploads_in`]). Until it has
//! (a test of this crate alone), the temp folder is used as before, in private files.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

static HOME: RwLock<Option<PathBuf>> = RwLock::new(None);

/// What a phone sends is written under `settings`, this user's settings folder, from now on.
pub fn keep_uploads_in(settings: &Path) {
    if let Ok(mut home) = HOME.write() {
        *home = Some(settings.join("uploads"));
    }
}

/// The folder for uploads of one sort: `sort` under the settings folder's `uploads`, or
/// `lumap-<sort>-uploads` in the temp folder while nobody said where the settings are.
#[must_use]
pub fn uploads_dir(sort: &str) -> PathBuf {
    let home = HOME.read().ok().and_then(|home| home.clone());
    match home {
        Some(home) => home.join(sort),
        None => shared_temp_dir(sort),
    }
}

/// Where uploads of `sort` were written before they had a folder of this user's own. A cast
/// kept by an older lumap may still live there.
#[must_use]
pub fn shared_temp_dir(sort: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lumap-{sort}-uploads"))
}

/// Opens a file at `path` that was not there before, for this user alone.
///
/// # Errors
/// `AlreadyExists` when something is at `path`, or the file could not be made.
pub fn create_new_private(path: &Path) -> std::io::Result<std::fs::File> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    crate::platform::restrict_owner_only(path);
    Ok(file)
}

/// Writes `bytes` to `path`, making its folder, in a file for this user alone. A file already
/// there is written over and made private too.
///
/// # Errors
/// The folder or the file could not be made or written.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = match create_new_private(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            crate::platform::restrict_owner_only(path);
            std::fs::File::create(path)?
        }
        made => made?,
    };
    file.write_all(bytes)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn uploads_are_written_for_this_user_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep").join("pic.png");
        write_private(&path, b"one").unwrap();
        write_private(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert!(create_new_private(&path).is_err(), "never over a file that is there");
        let fresh = dir.path().join("fresh.png");
        drop(create_new_private(&fresh).unwrap());
        for file in [&path, &fresh] {
            assert!(crate::platform::is_owner_only(file), "{}", file.display());
        }
    }

    #[test]
    fn the_temp_folder_is_only_where_older_uploads_were() {
        let old = shared_temp_dir("cast");
        assert_eq!(old, std::env::temp_dir().join("lumap-cast-uploads"));
        assert!(uploads_dir("made-up-sort").ends_with("made-up-sort")
            || uploads_dir("made-up-sort") == shared_temp_dir("made-up-sort"));
    }
}
