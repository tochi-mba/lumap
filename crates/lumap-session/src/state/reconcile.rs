//! Post-edit / post-undo reconciliation keeping selection, sources, scans, companion, and
//! open output windows strictly consistent with [`Editor::project`].

use super::{Editor, Selection, Snapshot};
use lumap_core::project::Project;
use std::sync::Arc;

impl Editor {
    /// Applies a structural edit as one undo step.
    pub fn edit(&mut self, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_even_live_named(false, None, f)
    }

    /// Applies a repair the person asked for as one named undo step, also while live when no
    /// show is running (the room idling in its ambient scene): putting a bumped projector's
    /// picture back. Refused, like any edit, while a show runs.
    pub fn edit_repair(&mut self, label: impl Into<String>, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_even_live_named(true, Some(label.into()), f)
    }

    /// Applies a structural edit as one named undo step.
    pub fn edit_named(&mut self, label: impl Into<String>, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_even_live_named(false, Some(label.into()), f)
    }

    /// Applies a structural edit as one undo step, optionally while live when no show is running.
    pub(super) fn edit_even_live(
        &mut self,
        allow_live: bool,
        f: impl FnOnce(&mut Project),
    ) -> bool {
        self.edit_even_live_named(allow_live, None, f)
    }

    /// Applies a structural edit with an optional undo label, avoiding redundant whole-`Project`
    /// clones by staging `after` once and recording the already-applied `Snapshot` directly.
    pub(super) fn edit_even_live_named(
        &mut self,
        allow_live: bool,
        label: Option<String>,
        f: impl FnOnce(&mut Project),
    ) -> bool {
        if self.show_mode && (!allow_live || !self.wall_can_be_borrowed()) {
            return false;
        }
        self.stop_trying();
        let mut after = self.project.clone();
        f(&mut after);
        // A surface or source that went takes its ambient pieces with it, in the same step.
        after.tidy_ambient();
        crate::scan::beacon::forget_lost(Some(&self.project), &mut after);
        if after == self.project {
            return true;
        }
        let after_arc = Arc::new(after);
        let prev = std::mem::replace(&mut self.project, (*after_arc).clone());
        let before_arc = Arc::new(prev);
        self.history.commit();
        self.history.push_applied(
            label,
            Box::new(Snapshot {
                before: Arc::clone(&before_arc),
                after: after_arc,
            }),
        );
        self.history.commit();
        self.dirty = true;
        self.reconcile_after_project_change(&before_arc);
        if self.show_mode {
            self.autosave_now();
            self.keep_ambient_live();
        }
        true
    }

    /// Undo the latest edit and reconcile all derived runtime state with the restored project.
    /// What was changed live since stays as it is (see `undo_live.rs`).
    pub fn undo(&mut self) -> bool {
        if self.wipe_is_newest() {
            // Paint is part of what a show plays, not of what it is: its wipe can be undone live.
            return self.bring_paint_back();
        }
        if self.show_mode {
            return false;
        }
        self.stop_trying();
        let prev = self.project.clone();
        let did = self.step_keeping_live(&prev, true);
        if did {
            // Where the walkaround photos are is not an edit: only Save As moves them.
            self.project.walkaround.clone_from(&prev.walkaround);
            self.find_moved_files();
            self.dirty = true;
            self.reconcile_after_project_change(&prev);
            if prev.ambient != self.project.ambient {
                self.keep_room_ambient();
            }
        }
        did
    }

    /// Files an earlier step of the history names from a folder the show was in before are named
    /// from where it is now.
    fn find_moved_files(&mut self) {
        if !self.homes.before.is_empty() {
            let base = self.base_dir();
            crate::scan::home::find_again(&mut self.project, &base, &self.homes.before);
        }
    }

    /// Redo the last undone edit and reconcile all derived runtime state with the restored project.
    pub fn redo(&mut self) -> bool {
        if self.show_mode {
            return false;
        }
        self.stop_trying();
        let prev = self.project.clone();
        let did = self.step_keeping_live(&prev, false);
        if did {
            // Where the walkaround photos are is not an edit: only Save As moves them.
            self.project.walkaround.clone_from(&prev.walkaround);
            self.find_moved_files();
            self.dirty = true;
            self.reconcile_after_project_change(&prev);
            if prev.ambient != self.project.ambient {
                self.keep_room_ambient();
            }
        }
        did
    }

    /// Every scan folder name a step of the undo history holds, read from the steps
    /// themselves (only whole-show steps change a projector's scan). `None` when there are redo
    /// steps, which cannot be read: the caller then counts every folder named this session.
    pub(crate) fn scans_in_history(&self) -> Option<Vec<String>> {
        if self.history.redo_len() > 0 {
            return None;
        }
        let mut names = Vec::new();
        for i in 0..self.history.undo_len() {
            let step = self.history.command_at(i)?;
            if let Some(snap) = step.as_any().downcast_ref::<Snapshot>() {
                for p in [&snap.before, &snap.after] {
                    names.extend(p.outputs.iter().filter_map(|o| o.scan.clone()));
                }
            }
        }
        Some(names)
    }

    /// Every state of the show an undo or a redo step can bring back, rebuilt on copies of the
    /// show (each undo step reverted in turn, each redo step applied in turn), whatever kind of
    /// step it is, and both sides of every change on the undo-tonight list. `None` when a step
    /// cannot be read.
    pub(crate) fn shows_in_history(&self) -> Option<Vec<Arc<Project>>> {
        let mut shows = Vec::new();
        let mut back = self.project.clone();
        for i in (0..self.history.undo_len()).rev() {
            self.history.command_at(i)?.revert(&mut back);
            shows.push(Arc::new(back.clone()));
        }
        let mut ahead = self.project.clone();
        for i in (0..self.history.redo_len()).rev() {
            self.history.redo_command_at(i)?.apply(&mut ahead);
            shows.push(Arc::new(ahead.clone()));
        }
        for entry in &self.bus.tonight {
            if let super::command_bus::TonightRevert::Project { before, after } = &entry.revert {
                shows.push(Arc::clone(before));
                shows.push(Arc::clone(after));
            }
        }
        Some(shows)
    }

    /// True while a rule is being tried: the show it would put back is held aside.
    pub(crate) fn trying_a_rule(&self) -> bool {
        self.rules.tried.is_some()
    }

    /// Reconciles transient editor runtime state after `self.project` transitions from `prev`
    /// (on undo, redo, structural edit, recovery, or ambient undo).
    pub fn reconcile_after_project_change(&mut self, prev: &Project) {
        // First: a permission the restored project turns on without the person's tick is put
        // back off before anything below can act on it.
        self.keep_consents();
        // And the room before its file is written with what was brought back.
        self.follow_the_shows_room(prev);
        self.prune_selection();
        self.keep_cue_places(prev);
        self.prune_cue_state();
        self.open_outputs
            .retain(|id| self.project.output(id).is_some());

        if prev.sources != self.project.sources
            || prev.camera.main_camera() != self.project.camera.main_camera()
        {
            self.reload_sources();
        } else {
            self.sources.sync(&self.project);
        }
        // With the new colours, not a frame after them: a borrowed one runs in, taken or undone.
        self.tell_last_light();

        let outputs_scan_changed = prev.outputs.len() != self.project.outputs.len()
            || prev
                .outputs
                .iter()
                .zip(&self.project.outputs)
                .any(|(a, b)| a.id != b.id || a.scan != b.scan);
        if outputs_scan_changed {
            let base = self.base_dir();
            self.scans.sync(&self.project, &base);
        }
        // Any camera's picture turned, flipped or cut another way: the scans follow it.
        let camera = &self.project.camera;
        let turned = prev.camera.view != camera.view
            || camera.views.iter().any(|slot| {
                let was = prev.camera.views.iter().find(|s| s.id == slot.id);
                was.is_none_or(|was| was.view != slot.view)
            });
        if turned {
            self.scans.follow_cameras(camera);
        }

        if prev.companion != self.project.companion
            || prev.outputs != self.project.outputs
            || prev.surfaces != self.project.surfaces
        {
            self.companion.map_stamp = None;
            self.companion.zones_json_cache = None;
            self.sync_companion_source();
            self.rebuild_companion_safe_map();
            if let Some(map) = &self.companion.safe_map {
                let res = map.resolve(self.companion.target, self.companion.screen_size);
                self.companion.target = res.position;
                self.companion.last_placement = res;
            }
            self.push_companion_render_state(self.sources.time());
        }

        // Undo and Redo of Game Mode bring the wall and the receiver along with the flag.
        if prev.game.enabled != self.project.game.enabled {
            self.follow_game_flag(self.project.game.enabled);
        } else if prev.game != self.project.game {
            self.sync_game_source();
        }

        self.invalidate_frame_scenes();
    }

    fn prune_selection(&mut self) {
        let next = match self.selection.clone() {
            Selection::None => Selection::None,
            Selection::Output(id) => {
                if self.project.output(&id).is_some() {
                    Selection::Output(id)
                } else {
                    Selection::None
                }
            }
            Selection::Surface { id, mask } => match self.project.surface(&id) {
                Some(s) => Selection::Surface {
                    id,
                    mask: mask.filter(|&i| i < s.masks.len()),
                },
                None => Selection::None,
            },
            Selection::Source(id) => {
                if self.project.source(&id).is_some() {
                    Selection::Source(id)
                } else {
                    Selection::None
                }
            }
        };
        self.selection = next;
        let primary = match &self.selection {
            Selection::Surface { id, .. } => Some(id.clone()),
            _ => None,
        };
        let mut seen = std::collections::HashSet::new();
        self.extra_selected.retain(|id| {
            primary.as_deref() != Some(id.as_str())
                && self.project.surface(id).is_some()
                && seen.insert(id.clone())
        });
    }

    fn prune_cue_state(&mut self) {
        let len = self.project.cues.len();
        if self.selected_cue.is_some_and(|i| i >= len) {
            self.selected_cue = None;
        }
        if self.cues.current.is_some_and(|i| i >= len) {
            self.cues.current = None;
            self.cues.since = None;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::companion::COMPANION_SOURCE_ID;
    use lumap_core::project::{demo_project, SourceKind, TestPattern};

    fn fake_editor() -> Editor {
        let cam: Arc<dyn lumap_sources::live_input::camera::CameraBackend> = Arc::new(
            lumap_sources::live_input::camera::FakeCamera::solid("cam", 4, 4, [0, 0, 0, 255]),
        );
        Editor::with_cameras(demo_project(), None, cam)
    }

    #[test]
    fn undo_and_redo_reconcile_selection_sources_open_outputs_and_companion() {
        let mut e = fake_editor();

        // Adding a source opens it in SourceSet; undo removes it; redo re-opens it.
        let src_id = e.add_source(SourceKind::TestPattern {
            pattern: TestPattern::Checker,
        });
        assert!(e.sources.contains(&src_id));
        e.selection = Selection::Source(src_id.clone());
        assert!(e.undo());
        assert!(!e.sources.contains(&src_id));
        assert_eq!(e.selection, Selection::None);
        assert!(e.redo());
        assert!(e.sources.contains(&src_id));

        // Deleting a selected output closes its open window; undo restores output.
        e.open_outputs.push("left".into());
        e.selection = Selection::Output("left".into());
        e.delete_selection();
        assert!(e.project.output("left").is_none());
        assert_eq!(e.selection, Selection::None);
        assert!(!e.open_outputs.contains(&"left".to_string()));
        assert!(e.undo());
        assert!(e.project.output("left").is_some());

        // Deleting a surface with an invalid mask or extra_selected prunes cleanly.
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: Some(0),
        };
        e.extra_selected = vec!["wall-right".into()];
        e.edit_named("Drop logo mask", |p| {
            if let Some(s) = p.surface_mut("logo") {
                s.masks.clear();
            }
        });
        assert_eq!(
            e.selection,
            Selection::Surface {
                id: "logo".into(),
                mask: None
            }
        );
        assert_eq!(e.extra_selected, vec!["wall-right".to_string()]);
        e.edit_named("Drop wall-right", |p| {
            p.surfaces.retain(|s| s.id != "wall-right");
        });
        assert!(e.extra_selected.is_empty());

        // Companion enable -> undo disables & unbinds COMPANION_SOURCE_ID; redo restores it.
        e.companion_settings(|c| c.enabled = true);
        assert!(e.companion.bound && e.sources.contains(COMPANION_SOURCE_ID));
        assert!(e.companion.safe_map.is_some());
        assert!(e.undo());
        assert!(!e.project.companion.enabled);
        assert!(!e.companion.bound && !e.sources.contains(COMPANION_SOURCE_ID));
        assert!(e.redo());
        assert!(e.project.companion.enabled && e.companion.bound);
    }

    #[test]
    fn reconcile_syncs_scans_after_undo_redo_of_scan_path() {
        // The scan loads on a thread: waits for it to land, and says why it did not load.
        fn landed(e: &mut Editor) -> Option<String> {
            for _ in 0..500 {
                e.scans.receive();
                if !e.scans.loading("left") {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(!e.scans.loading("left"), "the scan never finished loading");
            e.scans.error("left").map(str::to_string)
        }
        let dir = tempfile::tempdir().unwrap();
        let mut e = fake_editor();
        e.path = Some(dir.path().join("show.lumap.toml"));
        assert!(e.edit_named("Set missing scan folder", |p| {
            p.outputs[0].scan = Some("missing-scan".into());
        }));
        // A nonexistent scan folder is looked for, and fails with a reason under outputs[0].id.
        assert!(e.scans.loading("left") || e.scans.error("left").is_some());
        assert!(landed(&mut e).is_some(), "the missing scan has no error");
        assert!(e.scans.get("left").is_none());

        assert!(e.undo());
        assert_eq!(e.project.outputs[0].scan, None);
        assert!(e.scans.error("left").is_none());
        assert!(!e.scans.loading("left"));

        assert!(e.redo());
        assert_eq!(e.project.outputs[0].scan.as_deref(), Some("missing-scan"));
        assert!(
            landed(&mut e).is_some(),
            "redo looked for the missing scan again"
        );
        assert!(e.scans.get("left").is_none());
    }

    #[test]
    fn tick_show_drains_background_loaded_scans() {
        let dir = tempfile::tempdir().unwrap();
        let scan_dir = dir.path().join("left.scan");
        let (w, h) = (8u32, 6u32);
        let corr = lumap_vision::correspondence::Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: vec![[1.0, 1.0]; (w * h) as usize],
            confidence: vec![220; (w * h) as usize],
            band: Vec::new(),
        };
        let color = lumap_vision::Rgba::from_fn(w, h, |_, _| [180, 175, 170, 255]);
        let scan = crate::scan::ScanData::build(
            "left",
            scan_dir.clone(),
            "FakeCam",
            corr,
            lumap_vision::Gray::from_fn(w, h, |_, _| 210),
            lumap_vision::Gray::from_fn(w, h, |_, _| 20),
            &color,
            &lumap_vision::graycode::ScanStats::default(),
        );
        scan.save(&color).unwrap();

        let mut e = fake_editor();
        e.path = Some(dir.path().join("show.lumap.toml"));
        e.edit_named("Set scan folder", |p| {
            p.outputs[0].scan = Some("left.scan".into());
        });
        for _ in 0..100 {
            let _ = e.tick_show(0.0);
            if e.scans.get("left").is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            e.scans.get("left").is_some(),
            "tick_show should drain background ScanData::load into ready slot; err={:?}",
            e.scans.error("left")
        );
    }

    #[test]
    fn coalescing_batching_and_live_rules_preserve_clean_undo_steps() {
        let mut e = fake_editor();
        let before_undo = e.history.undo_len();

        // Ambient & companion continuous drags coalesce to 1 step each.
        assert!(e.ambient_settings_live(false, |a| a.after_seconds = 12.0));
        assert!(e.ambient_settings_live(false, |a| a.after_seconds = 25.0));
        assert_eq!(e.history.undo_len(), before_undo + 1);
        e.commit();

        assert!(e.companion_settings_live(false, |c| c.name = "Al".into()));
        assert!(e.companion_settings_live(false, |c| c.name = "Alex".into()));
        assert_eq!(e.history.undo_len(), before_undo + 2);
        e.commit();

        // Multi-file add is one undo step; undo removes all added sources and surfaces.
        let dir = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for name in ["one.png", "two.png", "three.png"] {
            let p = dir.path().join(name);
            image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 255, 255, 255]))
                .save(&p)
                .unwrap();
            paths.push(p);
        }
        e.selection = Selection::Output("left".into());
        let how = crate::state::dropped::Several::OneAfterAnother;
        assert_eq!(
            e.put_files(&paths, &crate::state::dropped::Place::Selected, how),
            3
        );
        assert_eq!(e.history.undo_len(), before_undo + 3);
        assert!(e.undo());
        assert_eq!(e.project.sources.len(), 2);
        assert_eq!(e.project.surfaces.len(), 3);

        // Live-mode rule edits still push undoable history entries.
        e.enter_show_mode();
        let rule = lumap_core::rules::Rule::preset("notification_rumble").unwrap();
        let rid = e.add_rule(rule);
        assert!(e.set_rule_enabled(&rid, false));
        assert!(e.remove_rule(&rid));
        e.exit_show_mode();
        assert!(e.project.rules.is_empty());
        assert!(e.undo());
        assert_eq!(e.project.rules.len(), 1);
        assert!(!e.project.rules[0].enabled);
    }
}
