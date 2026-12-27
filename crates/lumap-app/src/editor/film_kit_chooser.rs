//! Targets and path validation for the shared Film & Story Kit picker.

use std::path::{Component, Path};

/// Which Film & Story Kit field a file picker fills.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FilmKitTarget {
    /// Destination for the exported kit.
    ExportFolder,
    /// Directory of per-surface renders.
    ImportFolder,
    /// Master video, image, or markers file.
    ImportMaster,
}

/// Rejects empty or malformed paths before a picked file is applied.
pub(super) fn validate_picked_path(target: FilmKitTarget, path: &Path) -> Result<(), &'static str> {
    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err("Choose a valid file or folder.");
    }
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err("Choose a path without parent folder jumps.");
    }
    if target == FilmKitTarget::ImportMaster {
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        let supported = extension.as_deref().is_some_and(|extension| {
            extension == "json" || super::state::MEDIA_EXTENSIONS.contains(&extension)
        });
        if !supported {
            return Err("Choose a supported video, image, or JSON markers file.");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_creator_media_and_markers_and_rejects_invalid_paths() {
        for path in ["master.MOV", "wall.PNG", "markers.json"] {
            assert!(validate_picked_path(FilmKitTarget::ImportMaster, Path::new(path)).is_ok());
        }
        for path in ["", "bad\0.png", "../wall.png", "wall.exe"] {
            assert!(validate_picked_path(FilmKitTarget::ImportMaster, Path::new(path)).is_err());
        }
        assert!(validate_picked_path(FilmKitTarget::ImportFolder, Path::new("renders")).is_ok());
    }
}
