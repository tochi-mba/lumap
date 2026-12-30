//! Atomic show-file writes with sharing-violation retries (e.g. `OneDrive` or antivirus).

use super::ProjectError;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

/// Error wording when another program holds a show file open past every retry.
pub const IN_USE_WORDS: &str = "The file is in use by another program (often OneDrive). Wait a moment and press Save again, or save somewhere else.";

static SHARING_CHECK: OnceLock<fn(&std::io::Error) -> bool> = OnceLock::new();

/// Installs the platform sharing-violation check used by [`super::Project::save`].
pub fn register_sharing_violation_check(check: fn(&std::io::Error) -> bool) {
    let _ = SHARING_CHECK.set(check);
}

/// Calls the registered platform sharing-violation check, returning `false` if none is installed.
pub(super) fn is_sharing_violation(e: &std::io::Error) -> bool {
    SHARING_CHECK.get().is_some_and(|f| f(e))
}

/// Renames `tmp` over `path`, retrying 3 times over ~1 s while `is_busy` holds.
pub fn retry_rename(
    path: &Path,
    is_busy: impl Fn(&std::io::Error) -> bool,
    wait: impl Fn(Duration),
    mut rename: impl FnMut() -> std::io::Result<()>,
) -> Result<(), ProjectError> {
    let mut res = rename();
    for ms in [150, 300, 550] {
        if res.as_ref().is_err_and(&is_busy) {
            wait(Duration::from_millis(ms));
            res = rename();
        } else {
            break;
        }
    }
    res.map_err(|e| {
        if is_busy(&e) {
            std::io::Error::new(e.kind(), format!("{}: {IN_USE_WORDS}", path.display())).into()
        } else {
            e.into()
        }
    })
}

/// Writes `bytes` to `path` atomically, retrying `rename` when `is_busy` holds.
pub fn write_atomic_retry(
    path: &Path,
    bytes: &[u8],
    is_busy: impl Fn(&std::io::Error) -> bool,
    wait: impl Fn(Duration),
) -> Result<(), ProjectError> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.tmp-{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    let res = retry_rename(path, is_busy, wait, || std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}
