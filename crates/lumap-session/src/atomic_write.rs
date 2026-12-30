//! Atomic file writes shared across `lumap-session` and `lumap-app`.
//!
//! Creates parent directories, writes to a unique sibling temp file
//! (`.{name}.{pid}.{seq}.tmp`), flushes with `sync_all`, renames into place with
//! bounded retries on Windows file-lock contention, and removes the temp file on any error.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static NEXT_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

const RENAME_RETRIES: usize = 5;
const RENAME_RETRY_DELAY: Duration = Duration::from_millis(10);

fn temp_path_for(path: &Path) -> PathBuf {
    let seq = NEXT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let name = path
        .file_name()
        .map_or_else(|| "file".to_string(), |n| n.to_string_lossy().into_owned());
    path.with_file_name(format!(".{name}.{pid}.{seq}.tmp"))
}

/// Atomically writes `bytes` to `path` via a synced sibling temporary file and rename.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let tmp = temp_path_for(path);
    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(format!("write {}: {e}", path.display()));
    }
    let mut last_err = None;
    for attempt in 0..RENAME_RETRIES {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let retryable = matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::AlreadyExists
                );
                last_err = Some(e);
                if !retryable || attempt + 1 == RENAME_RETRIES {
                    break;
                }
                std::thread::sleep(RENAME_RETRY_DELAY);
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    let err = last_err.map_or_else(|| "rename failed".to_string(), |e| e.to_string());
    Err(format!("replace {}: {err}", path.display()))
}

/// Atomically writes UTF-8 `text` to `path`.
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    write_bytes(path, text.as_bytes())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn write_text_and_bytes_replace_atomically_and_leave_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nested").join("state.toml");
        write_text(&target, "first = true\n").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "first = true\n");
        write_bytes(&target, b"second = true\n").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "second = true\n");
        let leftovers: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(leftovers, vec!["state.toml".to_string()]);
    }
}
