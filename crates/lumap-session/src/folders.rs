//! Where lumap keeps the person's own files: the settings, the crash draft, the last night's
//! show, the logs, the lab folder, the downloaded voice models and live shows saved without a
//! name.
//!
//! A test build never answers the real folders. Under `cfg(test)` in this crate, and in any
//! crate that turns on the `test-sandbox` feature from its dev-dependencies (lumap-app does),
//! the folders answered when nothing overrides them are inside a temporary folder of this test
//! process. So a test that forgets to point lumap elsewhere cannot overwrite or delete the
//! show computer's draft or settings, and cannot pass or fail by what is on that machine.

use std::ffi::OsString;
use std::path::PathBuf;

/// True in a test build: the folders below then answer [`sandbox_root`], never the real ones.
pub const TEST_SANDBOX: bool = cfg!(any(test, feature = "test-sandbox"));

/// The temporary folder a test build keeps everything in, one per test process.
#[must_use]
pub fn sandbox_root() -> PathBuf {
    std::env::temp_dir().join(format!("lumap-test-sandbox-{}", std::process::id()))
}

/// The folder settings, the draft and the saved spots live in: `override_dir` when given
/// (`LUMAP_CONFIG_DIR`), else the platform config folder's `lumap`, or the sandbox's `config`
/// in a test build.
#[must_use]
pub fn config_dir_in(override_dir: Option<OsString>) -> Option<PathBuf> {
    config_dir_with(override_dir, TEST_SANDBOX)
}

/// [`config_dir_in`] with the test-build switch passed in, so both answers are testable.
#[must_use]
pub fn config_dir_with(override_dir: Option<OsString>, sandboxed: bool) -> Option<PathBuf> {
    match override_dir {
        Some(d) => Some(PathBuf::from(d)),
        None if sandboxed => Some(sandbox_root().join("config")),
        None => Some(dirs::config_dir()?.join("lumap")),
    }
}

/// The platform's local data folder (`%LOCALAPPDATA%` on Windows), or the sandbox's `data`
/// in a test build. Callers add `lumap` and their own folder below it.
#[must_use]
pub fn local_data_dir() -> Option<PathBuf> {
    local_data_dir_with(TEST_SANDBOX)
}

/// [`local_data_dir`] with the test-build switch passed in.
#[must_use]
pub fn local_data_dir_with(sandboxed: bool) -> Option<PathBuf> {
    if sandboxed {
        Some(sandbox_root().join("data"))
    } else {
        dirs::data_local_dir()
    }
}

/// The person's documents folder, where a live show with no file is saved, or the sandbox's
/// `documents` in a test build.
#[must_use]
pub fn documents_dir() -> Option<PathBuf> {
    if TEST_SANDBOX {
        Some(sandbox_root().join("documents"))
    } else {
        dirs::document_dir()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_test_build_never_answers_the_real_folders() {
        const { assert!(TEST_SANDBOX, "this crate's own tests are sandboxed") };
        let root = sandbox_root();
        assert!(root.starts_with(std::env::temp_dir()));
        assert_eq!(config_dir_in(None), Some(root.join("config")));
        assert_eq!(local_data_dir(), Some(root.join("data")));
        assert_eq!(documents_dir(), Some(root.join("documents")));
        assert!(crate::lab::lab_dir().starts_with(&root));
        if let Some(real) = dirs::config_dir() {
            assert!(!config_dir_in(None).unwrap().starts_with(real.join("lumap")));
        }
        let settings = crate::settings::settings_path().unwrap();
        assert!(
            settings.starts_with(&root) || std::env::var_os("LUMAP_CONFIG_DIR").is_some(),
            "settings resolve inside the sandbox: {}",
            settings.display()
        );
        let draft = crate::autosave::draft_autosave_path().unwrap();
        assert_eq!(
            draft.parent(),
            settings.parent(),
            "the draft sits beside them"
        );
    }

    #[test]
    fn an_override_wins_and_a_real_build_answers_the_platform_folders() {
        let dir = tempfile::tempdir().unwrap();
        let given = Some(dir.path().as_os_str().to_owned());
        assert_eq!(
            config_dir_with(given.clone(), true),
            Some(dir.path().into())
        );
        assert_eq!(config_dir_with(given, false), Some(dir.path().into()));
        assert_eq!(
            config_dir_with(None, false),
            dirs::config_dir().map(|d| d.join("lumap"))
        );
        assert_eq!(local_data_dir_with(false), dirs::data_local_dir());
    }
}
