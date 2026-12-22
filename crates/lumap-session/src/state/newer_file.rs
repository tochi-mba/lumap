//! A show file that holds parts this lumap does not know: said on opening, and never saved over
//! without the person agreeing to lose them ([`parts_lost`] finds them).
//!
//! The file on the disk is asked each time, so nothing has to be remembered: once it was saved
//! over with the person's yes, or replaced by a newer save of the newer lumap, the answer is
//! right again.

use super::Editor;
use lumap_core::project::{parts_lost, Project, ProjectError};
use std::path::Path;

/// What saving over a file too new to open would drop.
const ALL_OF_IT: &str = "everything the newer lumap wrote in it";

/// What the file at `path` holds that saving over it from this lumap would drop, in words.
/// `None` when that is nothing, or there is no show to lose. A file too new to open at all loses
/// everything: an autosave or an earlier version of it may be what is open.
#[must_use]
pub fn lost_by_saving_over(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    parts_lost(&text).or_else(|| {
        let too_new = matches!(Project::from_toml(&text), Err(ProjectError::TooNew { .. }));
        too_new.then(|| ALL_OF_IT.to_string())
    })
}

/// Why such a file is not saved over.
#[must_use]
pub fn not_saved(lost: &str) -> String {
    format!(
        "Not saved: this show was made with a newer lumap, and saving here would drop what this \
         one does not know: {lost}. Save as a copy, or update lumap."
    )
}

/// The sentence of opening such a file.
pub(super) fn opened(path: &Path) -> Option<String> {
    lost_by_saving_over(path).map(|lost| {
        format!(
            "This show was made with a newer lumap. This one does not know {lost}: it stays in \
             the file until you save over it."
        )
    })
}

impl Editor {
    /// What saving this show in its own file would drop from it, in words.
    #[must_use]
    pub fn what_saving_loses(&self) -> Option<String> {
        self.path.as_deref().and_then(lost_by_saving_over)
    }

    /// Saves this show in its own file though that drops what [`Self::what_saving_loses`]
    /// names: the person was told, and agreed.
    pub fn save_and_lose_parts(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("no file name; use Save As".into());
        };
        self.write_and_adopt(&path)
    }

    /// Saves to `path` and adopts it. The show's scans and the names of its media come along
    /// (see `scan::home`). The show's own file is refused while saving over it would drop parts
    /// of it a newer lumap wrote; under another name the first file keeps them, and the status
    /// line says what the copy lacks.
    pub fn save_as(&mut self, path: &Path) -> Result<(), String> {
        let own = self.path.as_deref() == Some(path);
        let lost = self.what_saving_loses();
        if let (true, Some(lost)) = (own, &lost) {
            return Err(not_saved(lost));
        }
        self.write_and_adopt(path)?;
        if let Some(lost) = lost {
            self.status = format!(
                "{}. The copy is without {lost}; the first file still has it.",
                self.status.trim_end_matches('.')
            );
        }
        Ok(())
    }

    /// True when what was changed live cannot go into the show's file by itself, as that would
    /// drop parts of it: the changes stay in this window and in its autosave, and it is said.
    pub(super) fn kept_out_of_newer_file(&mut self) -> bool {
        let Some(lost) = self.what_saving_loses() else {
            return false;
        };
        self.dirty = true;
        self.autosave_now();
        self.status = format!(
            "What was changed live is not in the show's file yet: a newer lumap made it, and \
             saving there would drop {lost}. Save as a copy after the show."
        );
        log::warn!("{}", self.status);
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::params::{ParamPatch, ParamValue};
    use lumap_core::project::demo_project;
    use std::path::PathBuf;

    /// The demo show as a newer lumap would save it, with a setting of a surface that this one
    /// does not know.
    fn newer(dir: &Path) -> (PathBuf, String) {
        let path = dir.join("newer.lumap.toml");
        let mut doc: toml::Table = toml::from_str(&demo_project().to_toml().unwrap()).unwrap();
        doc.get_mut("surfaces")
            .and_then(|s| s.get_mut(0))
            .and_then(toml::Value::as_table_mut)
            .unwrap()
            .insert("glow_ring".into(), toml::Value::Float(0.4));
        let text = toml::to_string(&doc).unwrap();
        std::fs::write(&path, &text).unwrap();
        (path, text)
    }

    fn on_disk(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_newer_show_says_so_on_opening_and_is_not_saved_over_without_a_yes() {
        let dir = tempfile::tempdir().unwrap();
        let (path, text) = newer(dir.path());
        let mut e = Editor::open(&path).unwrap();
        assert!(e.status.contains("glow_ring"), "{}", e.status);
        e.edit(|p| p.name = "Friday".into());
        let why = e.save().unwrap_err();
        assert!(
            why.contains("glow_ring") && why.contains("Save as a copy"),
            "{why}"
        );
        assert_eq!(on_disk(&path), text, "the file is untouched");
        assert!(e.dirty);
        // Told and agreed: it is saved, and the next save asks nothing.
        e.save_and_lose_parts().unwrap();
        assert!(!e.dirty && !on_disk(&path).contains("glow_ring"));
        e.edit(|p| p.name = "Saturday".into());
        e.save().unwrap();
    }

    #[test]
    fn a_file_too_new_to_open_is_not_saved_over_with_an_earlier_version_without_a_yes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("newer.lumap.toml");
        let text = "schema_version = 9999\n";
        std::fs::write(&path, text).unwrap();
        let mut e = Editor::new(demo_project(), Some(path.clone()));
        e.edit(|p| p.name = "Friday".into());
        let why = e.save().unwrap_err();
        assert!(why.contains(ALL_OF_IT), "{why}");
        assert_eq!(on_disk(&path), text, "the file is untouched");
        e.save_and_lose_parts().unwrap();
        assert_eq!(Project::load(&path).unwrap().name, "Friday");
    }

    #[test]
    fn a_copy_leaves_the_newer_file_whole_and_goes_on_in_the_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (path, text) = newer(dir.path());
        let mut e = Editor::open(&path).unwrap();
        let copy = dir.path().join("copy.lumap.toml");
        e.save_as(&copy).unwrap();
        assert!(e.status.contains("glow_ring"), "{}", e.status);
        assert_eq!(on_disk(&path), text);
        assert_eq!(e.path.as_deref(), Some(copy.as_path()));
        e.edit(|p| p.name = "Friday".into());
        e.save().unwrap();
    }

    #[test]
    fn a_value_kept_from_a_live_show_does_not_drop_what_a_newer_lumap_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let (path, text) = newer(dir.path());
        let mut e = Editor::open(&path).unwrap();
        e.enter_show_mode();
        let output = e.project.outputs[0].id.clone();
        let address = format!("/output/{output}/blend/right/width");
        let patch = ParamPatch {
            address: address.parse().unwrap(),
            value: ParamValue::Number(0.31),
        };
        assert!(e.handle_control(&patch, 1.0));
        assert!(!e.write_kept(f64::INFINITY));
        assert_eq!(on_disk(&path), text);
        assert!(e.dirty, "it waits to be saved");
        assert!(e.status.contains("glow_ring"), "{}", e.status);
        assert_eq!(e.project.get_param(&patch.address), Some(patch.value));
    }
}
