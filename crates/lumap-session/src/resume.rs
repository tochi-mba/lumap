//! Putting back what was open after lumap started itself again (see `crate::recover`).

use super::Editor;

/// What was open when the graphics card stopped answering (see `crate::recover`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resumed {
    /// Outputs that had a projector window open.
    pub windows: Vec<String>,
    /// Show mode was on.
    pub show: bool,
}

/// Puts back what was open: the edits from the autosave, the projector windows that still
/// name an output, and a line that says what happened.
pub fn resume(editor: &mut Editor, resumed: &Resumed) {
    let edits_lost = editor.recovery.is_some() && !editor.recover();
    for id in &resumed.windows {
        let known = editor.project.outputs.iter().any(|o| o.id == *id);
        if known && !editor.open_outputs.contains(id) {
            editor.open_outputs.push(id.clone());
        }
    }
    editor.status = crate::recover::SAID.into();
    if edits_lost {
        editor
            .status
            .push_str(" The edits that were not saved could not be read back.");
    }
    log::warn!("{}", crate::recover::SAID);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn the_windows_and_the_autosaved_edits_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("room.lumap.toml");
        let mut saved = demo_project();
        saved.save(&path).unwrap();
        let first = saved.outputs[0].id.clone();
        saved.outputs[0].width = 1234;
        let auto = crate::autosave::autosave_path(&path);
        saved.save(&auto).unwrap();

        let mut editor = Editor::open(&path).unwrap();
        editor.recovery = Some(auto);
        let resumed = Resumed {
            windows: vec![first.clone(), "gone".into(), first.clone()],
            show: false,
        };
        resume(&mut editor, &resumed);
        assert_eq!(editor.open_outputs, [first]);
        assert_eq!(editor.project.outputs[0].width, 1234);
        assert!(editor.recovery.is_none());
        assert_eq!(editor.status, crate::recover::SAID);
    }
}
