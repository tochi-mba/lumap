//! Putting back what was open after lumap started itself again (see `crate::recover`).

use super::Editor;

/// What was open when lumap stopped answering (see `crate::recover`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resumed {
    /// Outputs that had a projector window open.
    pub windows: Vec<String>,
    /// Show mode was on.
    pub show: bool,
    /// The cue that was on the wall.
    pub cue: Option<String>,
    /// The part of a frame it was stuck in, when that is why.
    pub stuck: Option<String>,
}

impl Resumed {
    /// Back into the live show it was: show mode, and the cue that was on the wall from its
    /// start. Says what happened again, since going live says something of its own.
    pub fn go_live(&self, editor: &mut Editor) {
        if !self.show {
            return;
        }
        let said = std::mem::take(&mut editor.status);
        editor.enter_show_mode();
        let clock = editor.sources.time();
        if let Some(cue) = &self.cue {
            editor.cue_go_id(cue, clock);
        }
        editor.status = said;
    }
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
    let runs_on = resumed.show
        && resumed
            .cue
            .as_ref()
            .is_some_and(|cue| editor.project.cues.iter().any(|c| c.id == *cue));
    let said = crate::recover::said(resumed.stuck.as_deref(), runs_on);
    log::warn!("{said}");
    editor.status = said;
    if edits_lost {
        editor
            .status
            .push_str(" The edits that were not saved could not be read back.");
    }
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
            ..Resumed::default()
        };
        resume(&mut editor, &resumed);
        assert_eq!(editor.open_outputs, [first]);
        assert_eq!(editor.project.outputs[0].width, 1234);
        assert!(editor.recovery.is_none());
        assert_eq!(editor.status, crate::recover::said(None, false));
    }

    #[test]
    fn a_live_show_goes_on_with_the_cue_that_was_on_the_wall() {
        let mut editor = Editor::new(demo_project(), None);
        editor.store_cue("first", 0.0);
        editor.store_cue("second", 0.0);
        let resumed = Resumed {
            show: true,
            cue: Some(editor.project.cues.last().unwrap().id.clone()),
            stuck: Some("the panels".into()),
            ..Resumed::default()
        };
        let last = editor.project.cues.len() - 1;
        resume(&mut editor, &resumed);
        resumed.go_live(&mut editor);
        assert!(editor.show_mode);
        assert_eq!(editor.cues.current, Some(last));
        assert_eq!(editor.cue_on_the_wall(), resumed.cue.as_deref());
        assert_eq!(
            editor.status,
            crate::recover::said(Some("the panels"), true)
        );
        // A cue that is gone is not promised.
        let gone = Resumed {
            cue: Some("gone".into()),
            ..resumed
        };
        resume(&mut editor, &gone);
        assert!(editor.status.ends_with("Press GO to run it again."));
    }
}
