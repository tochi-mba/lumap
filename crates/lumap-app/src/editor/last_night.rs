//! *Put last night's show back on the wall*, the welcome page's one bright button. It opens the
//! show, puts last night back with [`lumap_session::resume::resume_last_night`] (the projector
//! windows whose displays are there, a window waiting for a display that is off, master, cue,
//! ambient scene and workspace; never live by itself, never lifting Blackout), starts the quiet
//! position check of `placed_check.rs` on the scanned projectors it opened, and keeps a
//! [`LastNightNote`] beside the line about the wall until somebody presses its button or opens
//! another show.

use super::panels::shell::Workspace;
use super::{LumapApp, Pending};
use crate::recover::{LastNight, LastWorkspace};
use lumap_session::resume_note::{CheckWaits, LastNightNote};
use std::path::Path;

/// The workspace tab last night's snapshot names.
fn workspace(ws: LastWorkspace) -> Workspace {
    match ws {
        LastWorkspace::Rig => Workspace::Rig,
        LastWorkspace::Design => Workspace::Design,
        LastWorkspace::Ambient => Workspace::Ambient,
        LastWorkspace::Interactive => Workspace::Interactive,
        LastWorkspace::Perform => Workspace::Perform,
    }
}

impl LumapApp {
    /// Opens the show at `path` and puts back what last night's snapshot holds for it. False
    /// when the show would not open.
    pub(crate) fn continue_last_night(&mut self, path: &Path) -> bool {
        let (last, _) = self.settings.effective_last_night();
        self.continue_last_night_with(path, last)
    }

    /// [`Self::continue_last_night`] with the snapshot given. A snapshot of another show (it
    /// was written again since the welcome page read it) only opens the show.
    pub(crate) fn continue_last_night_with(
        &mut self,
        path: &Path,
        last: Option<LastNight>,
    ) -> bool {
        if !self.perform(Pending::Open(path.to_path_buf())) {
            return false;
        }
        let Some(last) = last.filter(|l| l.path.as_deref() == Some(path)) else {
            log::warn!(
                "last night's snapshot is not of {}: opened it without putting anything back",
                path.display()
            );
            return true;
        };
        let outcome = lumap_session::resume::resume_last_night(
            &mut self.editor,
            &last,
            &self.monitors,
            self.editor_monitor.as_deref(),
        );
        log::info!(
            "put last night back: {} open, {} waiting, {} missing: {}",
            outcome.open_outputs.len(),
            outcome.waiting_outputs.len(),
            outcome.missing_outputs.len(),
            outcome.status_line
        );
        self.panels.workspace = workspace(outcome.workspace);
        let mut note = LastNightNote::new(&last.display_show_name(), &outcome);
        if outcome.should_check_placed {
            self.last_night_check(&mut note, &outcome.open_outputs);
        }
        self.editor.stage.last_night = Some(note);
        true
    }

    /// Queues the position check of those of `projectors` that are scanned and open, unless
    /// Blackout is on or there is no camera; `note` says which.
    pub(crate) fn last_night_check(&mut self, note: &mut LastNightNote, projectors: &[String]) {
        let ids: Vec<String> = projectors
            .iter()
            .filter(|id| self.editor.open_outputs.contains(id))
            .filter(|id| {
                self.editor
                    .project
                    .output(id)
                    .is_some_and(|o| o.scan.is_some())
            })
            .cloned()
            .collect();
        if ids.is_empty() {
            return;
        }
        if self.editor.project.blackout {
            note.check_waits(CheckWaits::Blackout);
            return;
        }
        if self.camera_device().is_none() {
            note.check_waits(CheckWaits::NoCamera);
            return;
        }
        self.live.placed_checked_for_show = true;
        for id in &ids {
            if !self.live.auto_placed_queue.contains(id) {
                self.live.auto_placed_queue.push_back(id.clone());
            }
        }
        note.check_started(&ids);
    }

    /// Keeps the note up to date, every frame: a waiting projector whose display came on is
    /// checked, and what the check says goes into the note.
    pub(crate) fn tick_last_night_note(&mut self) {
        let Some(mut note) = self.editor.stage.last_night.take() else {
            return;
        };
        // A window somebody closed is not waited for any more.
        note.waiting
            .retain(|id| self.editor.open_outputs.contains(id));
        if !note.waiting.is_empty() {
            let still =
                super::displays::missing(&self.editor.project, &note.waiting, &self.monitors);
            let back = note.displays_seen(&still);
            if !back.is_empty() {
                log::info!("last night's projector {} came on", back.join(", "));
                self.last_night_check(&mut note, &back);
            }
        }
        if !note.checking.is_empty() {
            note.take_verdicts(&self.live.placed_reports);
            // A check that was dropped (its window closed) is not waited for either.
            let running = self
                .live
                .auto_placed
                .as_ref()
                .map(|r| r.projector().to_string());
            let queued = &self.live.auto_placed_queue;
            note.checking
                .retain(|p| queued.contains(p) || running.as_deref() == Some(p.as_str()));
        }
        self.editor.stage.last_night = Some(note);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::state::PlacedReport;
    use crate::editor::{Editor, MonitorInfo};
    use crate::recover::LastWindow;
    use lumap_core::project::{demo_project, Placement};

    fn snapshot(path: &Path, left: &str, cue: Option<String>) -> LastNight {
        LastNight {
            path: Some(path.to_path_buf()),
            show_name: "Garden".into(),
            windows: vec![LastWindow {
                output_id: left.into(),
                display_name: Some("DISPLAY2".into()),
                width: 1280,
                height: 720,
            }],
            show_mode: true,
            ambient_enabled: false,
            master: 0.4,
            cue,
            cue_name: Some("Dusk".into()),
            workspace: LastWorkspace::Perform,
            saved_at_unix: 1_700_000_000,
        }
    }

    /// The demo with its first projector placed on the test displays' DISPLAY2 (1280x720).
    fn placed_demo() -> lumap_core::project::Project {
        let mut p = demo_project();
        p.name = "Garden".into();
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        p.outputs[0].width = 1280;
        p.outputs[0].height = 720;
        p
    }

    #[test]
    fn the_button_puts_the_show_back_on_its_projector_without_going_live() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("garden.lumap.toml");
        placed_demo().save(&path).unwrap();
        let mut saved = Editor::open(&path).unwrap();
        saved.store_cue("Dusk", 0.0);
        saved.save().unwrap();
        let cue = saved.project.cues[0].id.clone();
        let left = saved.project.outputs[0].id.clone();

        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor_monitor = Some("DISPLAY1".into());
        app.panels.home = true;
        assert!(app.continue_last_night_with(&path, Some(snapshot(&path, &left, Some(cue)))));

        assert_eq!(app.editor.path.as_deref(), Some(path.as_path()));
        assert!(!app.panels.home);
        assert!(!app.editor.show_mode, "must never go live by itself");
        assert_eq!(app.editor.open_outputs, vec![left]);
        assert!((app.editor.project.master - 0.4).abs() < 1e-9);
        assert_eq!(app.editor.selected_cue, Some(0));
        assert_eq!(app.panels.workspace, Workspace::Perform);
        let note = app.editor.stage.last_night.clone().unwrap();
        assert!(note.line().starts_with("Put Garden back on 1 projector."));
        // The demo's projector has no scan: nothing to check, nothing waits.
        assert!(note.checking.is_empty() && note.waiting.is_empty());
        assert_eq!(note.check_waits, None);
        assert!(app.live.auto_placed_queue.is_empty());

        // Another show opening takes the note away.
        assert!(app.perform(Pending::Open(path.clone())));
        assert!(app.editor.stage.last_night.is_none());
        // A snapshot of another show only opens this one.
        let other = dir.path().join("other.lumap.toml");
        assert!(app.continue_last_night_with(&path, Some(snapshot(&other, "left", None))));
        assert!(app.editor.stage.last_night.is_none() && app.editor.open_outputs.is_empty());
    }

    #[test]
    fn the_position_check_starts_and_what_it_found_stays_in_the_note() {
        let mut p = placed_demo();
        p.outputs[0].scan = Some("scans/left".into());
        p.camera.device = "Test camera".into();
        let left = p.outputs[0].id.clone();
        let mut app = crate::editor::ui_tests::app(Editor::new(p, None));
        app.editor.open_outputs = vec![left.clone()];

        let mut note = LastNightNote {
            show: "Garden".into(),
            said: "Put Garden back on 1 projector.".into(),
            ..LastNightNote::default()
        };
        app.last_night_check(&mut note, std::slice::from_ref(&left));
        assert_eq!(note.checking, vec![left.clone()]);
        assert!(app.live.auto_placed_queue.contains(&left));
        app.editor.stage.last_night = Some(note);

        app.live.placed_reports.push(PlacedReport {
            projector: left.clone(),
            moved: Some(true),
            say: "left has moved since its scan. Put it back or scan again.".into(),
        });
        app.tick_last_night_note();
        let note = app.editor.stage.last_night.clone().unwrap();
        assert!(note.checking.is_empty());
        assert!(note.needs_doing());
        assert!(note.line().contains("left has moved since its scan."));
        // It stays, frame after frame, until somebody deals with it.
        app.tick_last_night_note();
        assert_eq!(app.editor.stage.last_night, Some(note));

        // Under Blackout the check does not put its white up.
        app.live.auto_placed_queue.clear();
        app.editor.project.blackout = true;
        let mut dark = LastNightNote::default();
        app.last_night_check(&mut dark, std::slice::from_ref(&left));
        assert!(app.live.auto_placed_queue.is_empty());
        assert!(dark.checking.is_empty());
        assert_eq!(dark.check_waits, Some(CheckWaits::Blackout));
    }

    #[test]
    fn the_note_stays_beside_the_line_about_the_wall_until_it_is_noted() {
        use crate::editor::ui_tests::{click, harness, settle};
        use egui_kittest::kittest::Queryable as _;
        use lumap_session::resume::PROJECTOR_OFF_LINE;
        let mut h = harness(Editor::new(demo_project(), None));
        h.state_mut().panels.home = false;
        h.state_mut().editor.stage.last_night = Some(LastNightNote {
            show: "Garden".into(),
            said: PROJECTOR_OFF_LINE.into(),
            ..LastNightNote::default()
        });
        // Not for a few seconds: frame after frame.
        for _ in 0..4 {
            settle(&mut h);
            assert!(h.query_by_label_contains(PROJECTOR_OFF_LINE).is_some());
        }
        click(&mut h, lumap_session::resume_note::LAST_NIGHT_DONE);
        settle(&mut h);
        assert!(h.state().editor.stage.last_night.is_none());
        assert!(h.query_by_label_contains(PROJECTOR_OFF_LINE).is_none());
    }

    #[test]
    fn a_projector_that_was_off_starts_and_is_checked_when_its_display_comes_on() {
        let mut p = placed_demo();
        // Placed on a display the test machine does not have yet.
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY3".into(),
            x: 3200,
            y: 0,
        });
        p.outputs[0].scan = Some("scans/left".into());
        p.camera.device = "Test camera".into();
        let left = p.outputs[0].id.clone();
        let mut app = crate::editor::ui_tests::app(Editor::new(p, None));
        app.editor.open_outputs = vec![left.clone()];
        app.editor.stage.last_night = Some(LastNightNote {
            show: "Garden".into(),
            said: lumap_session::resume::PROJECTOR_OFF_LINE.into(),
            waiting: vec![left.clone()],
            ..LastNightNote::default()
        });

        app.tick_last_night_note();
        let note = app.editor.stage.last_night.clone().unwrap();
        assert_eq!(note.waiting, vec![left.clone()]);
        assert!(note
            .line()
            .starts_with(lumap_session::resume::PROJECTOR_OFF_LINE));
        assert!(app.live.auto_placed_queue.is_empty());

        app.monitors.push(MonitorInfo {
            name: "DISPLAY3".into(),
            x: 3200,
            y: 0,
            width: 1280,
            height: 720,
            scale: 1.0,
        });
        app.tick_last_night_note();
        let note = app.editor.stage.last_night.clone().unwrap();
        assert!(note.waiting.is_empty());
        assert_eq!(note.came_on, vec![left.clone()]);
        assert_eq!(note.checking, vec![left.clone()]);
        assert!(app.live.auto_placed_queue.contains(&left));
        assert!(note
            .line()
            .starts_with("Projector left came on: Garden is back on the wall."));
    }
}
