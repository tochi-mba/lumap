//! Editing several sources as one. The same room effect on every projector of the room is a
//! source for each projector: a slider dragged on one of them moves them all, as one undo step.

use super::Editor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Project, SourceKind};
use lumap_core::undo::{Command, KeyedValues};

/// Sets one parameter on every member of a whole-room family as one undo step; a drag's
/// steps run together like those of a single parameter.
#[derive(Debug, Clone)]
pub(super) struct SetKinValues {
    /// Each member's address, its value before and its value after.
    pub(super) edits: Vec<(String, ParamValue, ParamValue)>,
}

impl Command<Project> for SetKinValues {
    fn apply(&self, p: &mut Project) {
        for (key, _, after) in &self.edits {
            p.set_keyed(key, after);
        }
    }
    fn revert(&self, p: &mut Project) {
        for (key, before, _) in &self.edits {
            p.set_keyed(key, before);
        }
    }
    fn coalesce_key(&self) -> Option<String> {
        let keys: Vec<&str> = self.edits.iter().map(|e| e.0.as_str()).collect();
        Some(format!("kin:{}", keys.join(",")))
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
    /// The same change for the rest of a whole-room family. A room effect over the whole room
    /// is a source for each projector, so when `patch` sets a parameter of one of them
    /// (`/source/<id>/speed`, `/source/<id>/intensity`), these set it on the others, and a
    /// fader mapped to one member moves the whole room. Empty for any other address, and for
    /// a room or paint source that is on one projector alone. Ask before `patch` is applied:
    /// a family is the sources that are alike, and the patch makes this one different.
    pub(super) fn kin_patches(&self, patch: &ParamPatch) -> Vec<ParamPatch> {
        let segs = patch.address.segments();
        let (Some("source"), Some(id)) = (segs.first().map(String::as_str), segs.get(1)) else {
            return Vec::new();
        };
        let kin = crate::room::whole::family(&self.project, id);
        if kin.len() < 2 {
            return Vec::new();
        }
        let rest = segs[2..].join("/");
        kin.iter()
            .skip(1)
            .filter_map(|other| ParamAddress::parse(&format!("/source/{other}/{rest}")).ok())
            .map(|address| ParamPatch {
                address,
                value: patch.value.clone(),
            })
            .collect()
    }

    /// The undo step that sets `patch` (whose value was `before`) on its source and on the
    /// rest of its whole-room family (`kin`, from [`Editor::kin_patches`]): one step for
    /// all of them. A member whose value cannot be read is passed over.
    pub(super) fn kin_command(
        &self,
        patch: &ParamPatch,
        before: ParamValue,
        kin: &[ParamPatch],
    ) -> SetKinValues {
        let mut edits = vec![(patch.address.to_string(), before, patch.value.clone())];
        for k in kin {
            if let Some(was) = self.project.get_param(&k.address) {
                edits.push((k.address.to_string(), was, k.value.clone()));
            }
        }
        SetKinValues { edits }
    }

    /// Sets the same parameter (`rest`, as in `/source/<id>/<rest>`) of every source in `ids`,
    /// as one undo step; a drag's steps run together until [`Editor::commit`]. False when none
    /// of them has it, and in show mode.
    pub fn set_source_params(&mut self, ids: &[String], rest: &str, value: &ParamValue) -> bool {
        let mut patches = ids.iter().filter_map(|id| {
            let address = ParamAddress::parse(&format!("/source/{id}/{rest}")).ok()?;
            let was = self.project.get_param(&address)?;
            let value = value.clone();
            Some((ParamPatch { address, value }, was))
        });
        let Some((first, was)) = patches.next() else {
            return false;
        };
        let others: Vec<ParamPatch> = patches.map(|(patch, _)| patch).collect();
        if others.is_empty() {
            return self.set_param(&first.address.to_string(), value.clone());
        }
        if self.show_mode {
            return false;
        }
        let command = self.kin_command(&first, was, &others);
        if command.edits.iter().all(|(_, was, now)| was == now) {
            return true;
        }
        if let Some(feedback) = &self.feedback {
            for patch in std::iter::once(&first).chain(&others) {
                feedback.send(patch);
            }
        }
        let label = format!("Change {rest} of {} lights", command.edits.len());
        self.history
            .push_named(&mut self.project, label, Box::new(command));
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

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
            self.sync_live_sources();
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
            tuning: lumap_core::project::RoomTuning::default(),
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
    fn a_fader_on_one_projector_of_a_whole_room_effect_moves_the_whole_room() {
        use lumap_core::params::ParamValue::{Bool, Number};
        let mut e = Editor::new(demo_project(), None);
        assert!(e.edit(|p| {
            for (id, projector) in [("snow-l", "left"), ("snow-r", "right")] {
                p.sources.push(Source {
                    id: id.into(),
                    kind: snow(projector, 1.0),
                });
            }
            // Another effect, set up differently: on one projector alone.
            p.sources.push(Source {
                id: "slow".into(),
                kind: snow("left", 0.5),
            });
        }));
        let set = |e: &mut Editor, address: &str, value: ParamValue| {
            let address = ParamAddress::parse(address).unwrap();
            e.handle_control(&ParamPatch { address, value }, 0.0)
        };
        // A controller's value for one member lands on every member, and on nothing else.
        assert!(set(&mut e, "/source/snow-r/speed", Number(2.0)));
        assert_eq!(e.get_param("/source/snow-r/speed"), Some(Number(2.0)));
        assert_eq!(e.get_param("/source/snow-l/speed"), Some(Number(2.0)));
        assert_eq!(e.get_param("/source/slow/speed"), Some(Number(0.5)));
        // So the family is still one family, and the next value reaches it whole again.
        assert_eq!(crate::room::whole::family(&e.project, "snow-l").len(), 2);
        assert!(set(&mut e, "/source/snow-l/intensity", Number(0.25)));
        assert!(set(&mut e, "/source/snow-l/camera_react", Bool(true)));
        assert!(set(&mut e, "/source/snow-r/respect_clutter", Bool(false)));
        assert!(set(&mut e, "/source/snow-r/audio_react", Number(1.0)));
        for id in ["snow-l", "snow-r"] {
            let at = |name: &str| e.get_param(&format!("/source/{id}/{name}"));
            assert_eq!(at("intensity"), Some(Number(0.25)), "{id}");
            assert_eq!(at("camera_react"), Some(Bool(true)), "{id}");
            assert_eq!(at("respect_clutter"), Some(Bool(false)), "{id}");
            assert_eq!(at("audio_react"), Some(Number(1.0)), "{id}");
        }
        assert_eq!(e.get_param("/source/slow/intensity"), Some(Number(0.75)));
        assert_eq!(crate::room::whole::family(&e.project, "snow-r").len(), 2);
        // A value that is refused reaches nobody.
        assert!(!set(&mut e, "/source/snow-l/intensity", Number(f64::NAN)));
        assert_eq!(e.get_param("/source/snow-r/intensity"), Some(Number(0.25)));
        assert_eq!(e.get_param("/source/snow-l/intensity"), Some(Number(0.25)));
    }

    #[test]
    fn an_undoable_change_on_one_member_moves_the_whole_room_in_one_step() {
        use lumap_core::params::ParamValue::Number;
        let mut e = Editor::new(demo_project(), None);
        assert!(e.edit(|p| {
            for (id, projector) in [("snow-l", "left"), ("snow-r", "right")] {
                p.sources.push(Source {
                    id: id.into(),
                    kind: snow(projector, 1.0),
                });
            }
            p.sources.push(Source {
                id: "alone".into(),
                kind: snow("left", 3.0),
            });
        }));
        let steps = e.history.undo_len();
        // A drag on one member's speed: every member follows, and it is one step back.
        for speed in [1.5, 2.0, 2.5] {
            assert!(e.set_param("/source/snow-r/speed", Number(speed)));
        }
        e.commit();
        assert_eq!(e.history.undo_len(), steps + 1);
        assert_eq!(e.get_param("/source/snow-l/speed"), Some(Number(2.5)));
        assert_eq!(e.get_param("/source/snow-r/speed"), Some(Number(2.5)));
        assert_eq!(e.get_param("/source/alone/speed"), Some(Number(3.0)));
        assert_eq!(crate::room::whole::family(&e.project, "snow-l").len(), 2);
        assert!(e.undo());
        assert_eq!(e.get_param("/source/snow-l/speed"), Some(Number(1.0)));
        assert_eq!(e.get_param("/source/snow-r/speed"), Some(Number(1.0)));
        assert!(e.redo());
        assert_eq!(e.get_param("/source/snow-l/speed"), Some(Number(2.5)));
        // Another parameter is a step of its own, and still reaches the whole family.
        assert!(e.set_param("/source/snow-l/intensity", Number(0.25)));
        e.commit();
        assert_eq!(e.history.undo_len(), steps + 2);
        assert_eq!(e.get_param("/source/snow-r/intensity"), Some(Number(0.25)));
        // A source on one projector alone changes alone.
        assert!(e.set_param("/source/alone/speed", Number(4.0)));
        e.commit();
        assert_eq!(e.get_param("/source/alone/speed"), Some(Number(4.0)));
        assert_eq!(e.get_param("/source/snow-l/speed"), Some(Number(2.5)));
    }

    #[test]
    fn only_a_parameter_of_a_family_is_passed_on() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.edit(|p| {
            for (id, projector) in [("snow-l", "left"), ("snow-r", "right")] {
                p.sources.push(Source {
                    id: id.into(),
                    kind: snow(projector, 1.0),
                });
            }
            p.sources.push(Source {
                id: "alone".into(),
                kind: snow("left", 3.0),
            });
        }));
        let kin = |e: &Editor, address: &str| -> Vec<String> {
            let patch = ParamPatch {
                address: ParamAddress::parse(address).unwrap(),
                value: ParamValue::Number(0.5),
            };
            e.kin_patches(&patch)
                .iter()
                .map(|p| p.address.to_string())
                .collect()
        };
        assert_eq!(kin(&e, "/source/snow-l/speed"), ["/source/snow-r/speed"]);
        assert_eq!(
            kin(&e, "/source/snow-r/intensity"),
            ["/source/snow-l/intensity"]
        );
        // One projector alone, a source that is no room content, no such source, and
        // addresses that are not a source's: nothing to pass on.
        assert!(kin(&e, "/source/alone/speed").is_empty());
        assert!(kin(&e, "/source/grid/speed").is_empty());
        assert!(kin(&e, "/source/nobody/speed").is_empty());
        assert!(kin(&e, "/show/master").is_empty());
        assert!(kin(&e, "/surface/wall-left/opacity").is_empty());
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
