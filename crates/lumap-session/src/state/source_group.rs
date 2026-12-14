//! Editing several sources as one. The same room effect on every projector of the room is a
//! source for each projector: a slider dragged on one of them moves them all, as one undo step.

use super::Editor;
use lumap_core::project::{Project, SourceKind};
use lumap_core::undo::Command;

/// Replaces several sources' kinds in place; a drag's steps run together like those of the
/// single-source edit.
#[derive(Debug, Clone)]
struct SetSourceKinds {
    /// Each source's id, its kind before and its kind after.
    edits: Vec<(String, SourceKind, SourceKind)>,
}

impl SetSourceKinds {
    fn put(&self, p: &mut Project, after: bool) {
        for (id, was, now) in &self.edits {
            if let Some(s) = p.sources.iter_mut().find(|s| s.id == *id) {
                s.kind.clone_from(if after { now } else { was });
            }
        }
    }
}

impl Command<Project> for SetSourceKinds {
    fn apply(&self, p: &mut Project) {
        self.put(p, true);
    }
    fn revert(&self, p: &mut Project) {
        self.put(p, false);
    }
    fn coalesce_key(&self) -> Option<String> {
        let ids: Vec<&str> = self.edits.iter().map(|e| e.0.as_str()).collect();
        Some(format!("sources:{}", ids.join(",")))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        let Some(later) = later.as_any().downcast_ref::<Self>() else {
            return false;
        };
        let same = later.edits.len() == self.edits.len()
            && later.edits.iter().zip(&self.edits).all(|(a, b)| a.0 == b.0);
        if same {
            for (mine, theirs) in self.edits.iter_mut().zip(&later.edits) {
                mine.2.clone_from(&theirs.2);
            }
        }
        same
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Edits the kinds of the sources `ids` the same way, as one undo step, and pushes the
    /// change into the live sources without opening them again. With `commit` false the
    /// steps of a drag run together until [`Editor::commit`]. Ids the show does not have are
    /// passed over. Refused in show mode, and for an edit that would make a source another
    /// kind of source or point it at another file: those open it again, and are for
    /// [`Editor::edit_source`].
    pub fn edit_sources_live(
        &mut self,
        ids: &[String],
        commit: bool,
        f: impl Fn(&mut SourceKind),
    ) -> bool {
        if self.show_mode {
            return false;
        }
        let mut edits = Vec::new();
        for id in ids {
            let Some(before) = self.project.source(id).map(|s| s.kind.clone()) else {
                continue;
            };
            let mut after = before.clone();
            f(&mut after);
            if std::mem::discriminant(&before) != std::mem::discriminant(&after)
                || before.path() != after.path()
            {
                return false;
            }
            if after != before {
                edits.push((id.clone(), before, after));
            }
        }
        if let Some(first) = edits.first() {
            let label = format!("Edit {}", first.0);
            self.history
                .push_named(&mut self.project, label, Box::new(SetSourceKinds { edits }));
            self.dirty = true;
            self.invalidate_frame_scenes();
            self.sources.sync(&self.project);
        }
        if commit {
            self.history.commit();
        }
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, RoomEffect, Source};

    fn snow(projector: &str, speed: f32) -> SourceKind {
        SourceKind::Room {
            projector: projector.into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed,
            text: String::new(),
        }
    }

    fn set_speed(to: f32) -> impl Fn(&mut SourceKind) {
        move |k| {
            if let SourceKind::Room { speed, .. } = k {
                *speed = to;
            }
        }
    }

    #[test]
    fn a_drag_on_several_sources_moves_them_all_and_is_one_step_back() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.edit(|p| {
            for (id, projector) in [("snow-l", "left"), ("snow-r", "right")] {
                p.sources.push(Source {
                    id: id.into(),
                    kind: snow(projector, 1.0),
                });
            }
        }));
        let kind = |e: &Editor, id: &str| e.project.source(id).unwrap().kind.clone();
        let ids: Vec<String> = ["snow-l", "snow-r", "nobody"].map(String::from).to_vec();
        let steps = e.history.undo_len();
        for speed in [1.5, 2.0, 2.5] {
            assert!(e.edit_sources_live(&ids, false, set_speed(speed)));
        }
        e.commit();
        // Every source took the change and kept its own projector; the drag is one step.
        assert_eq!(e.history.undo_len(), steps + 1);
        assert_eq!(kind(&e, "snow-l"), snow("left", 2.5));
        assert_eq!(kind(&e, "snow-r"), snow("right", 2.5));
        assert!(e.undo());
        assert_eq!(kind(&e, "snow-l"), snow("left", 1.0));
        assert_eq!(kind(&e, "snow-r"), snow("right", 1.0));
        assert!(e.redo());
        assert_eq!(kind(&e, "snow-r"), snow("right", 2.5));
        // An edit that changes nothing is no step; the next change is a step of its own.
        assert!(e.edit_sources_live(&ids, true, |_| {}));
        assert_eq!(e.history.undo_len(), steps + 1);
        assert!(e.edit_sources_live(&ids[..1], true, set_speed(3.0)));
        assert_eq!(e.history.undo_len(), steps + 2);
        assert_eq!(kind(&e, "snow-r"), snow("right", 2.5));
        // A change of kind is refused whole, and nothing is edited while the show is live.
        let solid = |k: &mut SourceKind| *k = SourceKind::Solid { color: [0.0; 4] };
        assert!(!e.edit_sources_live(&ids, true, solid));
        assert_eq!(kind(&e, "snow-l"), snow("left", 3.0));
        e.show_mode = true;
        assert!(!e.edit_sources_live(&ids, true, set_speed(4.0)));
        assert_eq!(kind(&e, "snow-l"), snow("left", 3.0));
    }

    #[test]
    fn edits_of_other_sources_do_not_run_together() {
        let edit = |ids: &[&str], to: f32| SetSourceKinds {
            edits: ids
                .iter()
                .map(|id| ((*id).to_string(), snow("left", 1.0), snow("left", to)))
                .collect(),
        };
        let mut first = edit(&["a", "b"], 2.0);
        assert_eq!(first.coalesce_key().as_deref(), Some("sources:a,b"));
        assert!(first.merge(&edit(&["a", "b"], 3.0)));
        assert_eq!(first.edits[1].2, snow("left", 3.0));
        assert_eq!(first.edits[1].1, snow("left", 1.0));
        assert!(!first.merge(&edit(&["a", "c"], 4.0)));
        assert!(!first.merge(&edit(&["a"], 4.0)));
        assert_eq!(first.edits[0].2, snow("left", 3.0));
    }
}
