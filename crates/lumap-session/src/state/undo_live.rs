//! Undo and Redo take back a person's edits, never what was changed live.
//!
//! **The rule, in one sentence: Undo takes back what you edited; a value that a controller, a
//! phone, the desk or a cue has moved since stays where it is now.**
//!
//! Every address moved live is remembered ([`LiveSet`]). A step that is undone or redone puts
//! back the show as it was on the other side of the step, whole or in part; each remembered
//! value that is not what the step left it at was moved after it, and is put back as it was a
//! moment ago. A value the person edited after it was moved live is their edit, and goes back
//! like any other. When the undone step changed the very value that is kept, the status line
//! says that it stays.
//!
//! What a cue set goes with the cue: when Undo takes away the cue that moved a value last (Make
//! the show undone after the show was run), the value goes back with it, as the step says, and is
//! not left where a cue nobody has any more had put it. Which cue that was is remembered here,
//! while the show is open, and never in the show's file.
//!
//! A value of something that goes away with the step (a surface whose adding is undone) waits
//! aside, and comes back with it. A renamed surface keeps its live values under its other name.

use super::rule_steps::carry_restarts;
use super::Editor;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::Project;
use std::collections::{HashMap, HashSet};

/// What was changed live since the show was opened.
#[derive(Debug, Clone, Default)]
pub(super) struct LiveSet {
    /// The addresses moved. Only ones the show has are noted, so nothing sent from outside
    /// makes this grow past the show.
    touched: HashSet<ParamAddress>,
    /// Those of them a cue moved last, not a hand, with that cue's id.
    by_cue: HashMap<ParamAddress, String>,
    /// Live values of things a step took away, for when a step brings them back.
    aside: Vec<ParamPatch>,
    /// [`lumap_core::undo::History::recorded`] when they were put aside: after a new edit the
    /// same name may be another thing.
    aside_at: u64,
}

impl Editor {
    /// Notes values that were moved live, without a step in Undo.
    pub(super) fn note_live_values<'a>(
        &mut self,
        patches: impl IntoIterator<Item = &'a ParamPatch>,
    ) {
        for patch in patches {
            // A hand on it since: it is no longer where a cue left it.
            self.live_set.by_cue.remove(&patch.address);
            let known = self.live_set.touched.contains(&patch.address);
            // Game Mode is switched whole, with its receiver: Undo switches it back whole.
            if !known
                && self.project.get_param(&patch.address).is_some()
                && patch.address.to_string() != super::game::switch::ENABLED
            {
                self.live_set.touched.insert(patch.address.clone());
            }
        }
    }

    /// Notes values the cue `id` moved: live values like any other, that go with their cue.
    pub(super) fn note_cue_values(&mut self, id: &str, patches: &[ParamPatch]) {
        self.note_live_values(patches);
        for patch in patches {
            if self.live_set.touched.contains(&patch.address) {
                let address = patch.address.clone();
                self.live_set.by_cue.insert(address, id.to_string());
            }
        }
    }

    /// Undoes (`back`) or redoes one step of the history and keeps what was moved live since.
    /// `now` is the show as it is. False when there is no such step.
    pub(super) fn step_keeping_live(&mut self, now: &Project, back: bool) -> bool {
        let did = if back {
            self.history.undo(&mut self.project)
        } else {
            self.history.redo(&mut self.project)
        };
        if !did {
            return false;
        }
        // A film goes on playing, it is not started again.
        carry_restarts(&mut self.project, now);
        if self.live_set.touched.is_empty() {
            return true;
        }
        // The show as the step had left it: what differs from it now came later.
        let mut left = self.project.clone();
        let step = if back {
            let top = self.history.redo_len().checked_sub(1);
            top.and_then(|i| self.history.redo_command_at(i))
        } else {
            let top = self.history.undo_len().checked_sub(1);
            top.and_then(|i| self.history.command_at(i))
        };
        match step {
            Some(step) if back => step.apply(&mut left),
            Some(step) => step.revert(&mut left),
            None => return true,
        }
        self.bring_back_aside(now);
        let said = self.keep_live_values(now, &left, back);
        if !said.is_empty() {
            self.status = format!(
                "{}. {} stays as it was set live.",
                if back { "Undone" } else { "Redone" },
                capitalised(&said.join(", "))
            );
        }
        true
    }

    /// Puts the live values of `now` that are not as the step `left` them into the show.
    /// Returns, in words, those the step would have changed itself.
    fn keep_live_values(&mut self, now: &Project, left: &Project, back: bool) -> Vec<String> {
        let mut said = Vec::new();
        let mut renamed = Vec::new();
        // Redo of a step that deletes a cue leaves the wall as it is, as deleting it did.
        if back {
            let LiveSet {
                touched, by_cue, ..
            } = &mut self.live_set;
            by_cue.retain(|address, id| {
                let stays = self.project.cues.iter().any(|c| c.id == *id);
                if !stays {
                    touched.remove(address);
                }
                stays
            });
        }
        for address in &self.live_set.touched {
            let Some(value) = now.get_param(address) else {
                continue;
            };
            let left_at = left.get_param(address);
            if left_at.as_ref() == Some(&value) {
                continue;
            }
            let mut patch = ParamPatch {
                address: address.clone(),
                value,
            };
            if self.project.get_param(address).is_none() {
                let Some(other) = other_name(address, now, &self.project) else {
                    self.live_set.aside.push(patch);
                    continue;
                };
                renamed.push((address.clone(), other.clone()));
                patch.address = other;
            }
            let target = self.project.get_param(&patch.address);
            if target.as_ref() == Some(&patch.value) {
                continue;
            }
            if let Err(e) = self.project.apply_patch(&patch) {
                log::warn!("undo: a live value was not kept: {e}");
            } else if target != left_at {
                said.push(in_words(&patch.address));
            }
        }
        for (address, other) in renamed {
            if let Some(cue) = self.live_set.by_cue.get(&address).cloned() {
                self.live_set.by_cue.insert(other.clone(), cue);
            }
            self.live_set.touched.insert(other);
        }
        self.live_set.aside_at = self.history.recorded();
        said.sort_unstable();
        said
    }

    /// Gives a thing that is back in the show the live values it had when it went.
    fn bring_back_aside(&mut self, now: &Project) {
        if self.live_set.aside_at != self.history.recorded() {
            self.live_set.aside.clear();
        }
        let project = &mut self.project;
        self.live_set.aside.retain(|patch| {
            let back = now.get_param(&patch.address).is_none()
                && project.get_param(&patch.address).is_some();
            !(back && project.apply_patch(patch).is_ok())
        });
    }
}

/// `address` under the name its surface, projector or content has in `to`, when all that
/// happened to it between `from` and `to` is another name: the same place in a list as long.
fn other_name(address: &ParamAddress, from: &Project, to: &Project) -> Option<ParamAddress> {
    let id = address.seg(1)?;
    let ids = |p: &Project| -> Vec<String> {
        match address.seg(0) {
            Some("surface") => p.surfaces.iter().map(|s| s.id.clone()).collect(),
            Some("output") => p.outputs.iter().map(|o| o.id.clone()).collect(),
            Some("source") => p.sources.iter().map(|s| s.id.clone()).collect(),
            _ => Vec::new(),
        }
    };
    let (before, after) = (ids(from), ids(to));
    let at = before.iter().position(|b| b == id)?;
    let new = after.get(at)?;
    if before.len() != after.len() || before.contains(new) || after.iter().any(|a| a == id) {
        return None;
    }
    let mut segments = address.segments().to_vec();
    segments[1].clone_from(new);
    let other = ParamAddress::parse(&format!("/{}", segments.join("/"))).ok()?;
    to.get_param(&other).is_some().then_some(other)
}

/// An address as a person says it: `/surface/logo/opacity` is "logo opacity".
fn in_words(address: &ParamAddress) -> String {
    let segments = address.segments();
    let rest = match address.seg(0) {
        Some("show" | "surface" | "source" | "output") if segments.len() > 1 => &segments[1..],
        _ => segments,
    };
    rest.join(" ").replace('_', " ")
}

/// `words` with a capital first letter.
fn capitalised(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::params::ParamValue;
    use lumap_core::project::{demo_project, SourceKind};

    const LOGO: &str = "/surface/logo/opacity";
    const MASTER: &str = "/show/master";

    fn editor() -> Editor {
        Editor::new(demo_project(), None)
    }

    fn at(e: &Editor, address: &str) -> f64 {
        let address = address.parse().unwrap();
        e.project.get_param(&address).unwrap().as_f64().unwrap()
    }

    /// A controller, a phone or the desk moving a value.
    fn live(e: &mut Editor, address: &str, value: f64) {
        let patch = ParamPatch {
            address: address.parse().unwrap(),
            value: ParamValue::Number(value),
        };
        assert!(e.handle_control(&patch, 1.0));
    }

    /// The person moving a value in the inspector.
    fn edit(e: &mut Editor, address: &str, value: f64) {
        assert!(e.set_param(address, ParamValue::Number(value)));
        e.commit();
    }

    #[test]
    fn undo_and_redo_of_a_whole_show_step_keep_what_a_controller_moved_since() {
        let mut e = editor();
        e.edit(|p| p.name = "Friday".into());
        live(&mut e, LOGO, 0.3);
        live(&mut e, MASTER, 0.4);
        assert!(e.undo());
        assert_ne!(e.project.name, "Friday");
        assert_eq!((at(&e, LOGO), at(&e, MASTER)), (0.3, 0.4));
        // Moved again between Undo and Redo, it stays there too.
        live(&mut e, LOGO, 0.6);
        assert!(e.redo());
        assert_eq!(e.project.name, "Friday");
        assert_eq!((at(&e, LOGO), at(&e, MASTER)), (0.6, 0.4));
        assert!(e.undo() && e.redo());
        assert_eq!((at(&e, LOGO), at(&e, MASTER)), (0.6, 0.4));
    }

    #[test]
    fn a_persons_own_edit_goes_back_also_when_it_followed_a_live_change() {
        let mut e = editor();
        live(&mut e, LOGO, 0.3);
        edit(&mut e, LOGO, 0.8);
        assert!(e.undo());
        assert_eq!(at(&e, LOGO), 0.3, "back to what the controller had set");
        assert!(e.redo());
        assert_eq!(at(&e, LOGO), 0.8);
    }

    #[test]
    fn a_value_edited_and_then_moved_live_stays_and_undo_says_so() {
        let mut e = editor();
        // The demo's logo is at 0.8: an edit to anything else is a step.
        edit(&mut e, LOGO, 0.6);
        live(&mut e, LOGO, 0.2);
        assert!(e.undo());
        assert_eq!(at(&e, LOGO), 0.2);
        assert_eq!(e.status, "Undone. Logo opacity stays as it was set live.");
        assert!(e.redo());
        assert_eq!(at(&e, LOGO), 0.2);
    }

    #[test]
    fn what_a_cue_set_stays_when_an_earlier_edit_is_undone() {
        let mut e = editor();
        edit(&mut e, LOGO, 0.25);
        e.store_cue("low", 0.0);
        edit(&mut e, LOGO, 1.0);
        e.edit(|p| p.name = "Friday".into());
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(10.0);
        assert_eq!(at(&e, LOGO), 0.25);
        assert!(e.undo());
        assert_ne!(e.project.name, "Friday");
        assert_eq!(at(&e, LOGO), 0.25, "the cue on the wall is not taken back");
    }

    #[test]
    fn what_a_cue_set_goes_back_when_the_step_that_made_the_cue_is_undone() {
        let mut e = editor();
        edit(&mut e, LOGO, 0.25);
        e.store_cue("low", 0.0);
        e.commit();
        // Back up by hand, a step of its own after the cue's.
        edit(&mut e, LOGO, 1.0);
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(10.0);
        assert_eq!(at(&e, LOGO), 0.25);
        // The edit goes, the cue is still there: what it set stays.
        assert!(e.undo());
        assert_eq!(at(&e, LOGO), 0.25);
        // The cue goes: so does what it set, and the show is as before it.
        assert!(e.undo());
        assert!(e.project.cues.is_empty());
        assert_eq!(at(&e, LOGO), 0.25, "as the person had edited it");
        assert!(e.undo());
        assert_eq!(at(&e, LOGO), 0.8, "nothing of the cue is left on the wall");
        // A hand on it after the cue: that is kept, cue or no cue.
        assert!(e.redo() && e.redo());
        assert!(e.cue_go(0, 20.0));
        e.tick_cues(20.0);
        live(&mut e, LOGO, 0.4);
        assert!(e.undo());
        assert!(e.project.cues.is_empty());
        assert_eq!(at(&e, LOGO), 0.4);
    }

    #[test]
    fn what_a_cue_set_goes_with_that_cue_though_another_names_it_and_its_surface_is_renamed() {
        let mut e = editor();
        e.store_cue("mine", 0.0);
        e.commit();
        e.edit(|p| {
            let mut low = p.cues[0].clone();
            low.id = "low".into();
            low.values.insert(LOGO.into(), ParamValue::Number(0.25));
            p.cues.push(low);
        });
        e.rename("logo", "badge").unwrap();
        assert!(e.cue_go(1, 10.0));
        e.tick_cues(10.0);
        assert_eq!(at(&e, "/surface/badge/opacity"), 0.25);
        // The name goes back: "low" is still there, and so is what it set.
        assert!(e.undo());
        assert_eq!(at(&e, LOGO), 0.25);
        // "low" goes, and what it set with it, though "mine" names the logo too.
        assert!(e.undo());
        assert_eq!(e.project.cues.len(), 1);
        assert_eq!(at(&e, LOGO), 0.8);
    }

    #[test]
    fn deleting_a_cue_again_by_redo_leaves_the_wall_as_deleting_it_did() {
        let mut e = editor();
        edit(&mut e, LOGO, 0.25);
        e.store_cue("low", 0.0);
        e.commit();
        edit(&mut e, LOGO, 0.6);
        e.edit(|p| p.cues.clear());
        assert!(e.undo());
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(10.0);
        assert_eq!(at(&e, LOGO), 0.25);
        assert!(e.redo());
        assert!(e.project.cues.is_empty());
        assert_eq!(at(&e, LOGO), 0.25, "the wall does not jump");
    }

    #[test]
    fn a_surface_that_goes_and_comes_back_has_its_live_value() {
        let mut e = editor();
        e.edit(|p| {
            let mut s = p.surfaces[0].clone();
            s.id = "extra".into();
            p.surfaces.push(s);
        });
        live(&mut e, "/surface/extra/opacity", 0.35);
        assert!(e.undo());
        assert!(e.project.surface("extra").is_none());
        assert!(e.redo());
        assert_eq!(at(&e, "/surface/extra/opacity"), 0.35);
        // After a new edit the same name is another surface: it starts afresh.
        assert!(e.undo());
        e.edit(|p| {
            let mut s = p.surfaces[0].clone();
            s.id = "extra".into();
            s.opacity = 1.0;
            p.surfaces.push(s);
        });
        assert!(e.undo() && e.redo());
        assert_eq!(at(&e, "/surface/extra/opacity"), 1.0);
    }

    #[test]
    fn a_renamed_surface_keeps_its_live_value_under_its_old_name() {
        let mut e = editor();
        e.rename("logo", "badge").unwrap();
        live(&mut e, "/surface/badge/opacity", 0.45);
        assert!(e.undo());
        assert_eq!(at(&e, LOGO), 0.45);
        live(&mut e, LOGO, 0.55);
        assert!(e.redo());
        assert_eq!(at(&e, "/surface/badge/opacity"), 0.55);
    }

    #[test]
    fn undo_never_starts_a_film_again() {
        let token = |e: &Editor| match &e.project.sources[0].kind {
            SourceKind::Video { playback, .. } => playback.restart_token,
            _ => unreachable!("a film"),
        };
        let mut p = demo_project();
        p.sources[0].kind = SourceKind::Video {
            path: "film.mp4".into(),
            playback: lumap_core::project::Playback::default(),
        };
        let restart = format!("/source/{}/restart", p.sources[0].id);
        let mut e = Editor::new(p, None);
        e.edit(|p| p.name = "Friday".into());
        live(&mut e, &restart, 1.0);
        let started = token(&e);
        assert_ne!(started, 0);
        assert!(e.undo());
        assert_eq!(token(&e), started);
        assert!(e.redo());
        assert_eq!(token(&e), started);
    }

    #[test]
    fn only_values_the_show_has_are_remembered() {
        let mut e = editor();
        for i in 0..50 {
            let patch = ParamPatch {
                address: format!("/surface/none-{i}/opacity").parse().unwrap(),
                value: ParamValue::Number(0.5),
            };
            e.handle_control(&patch, 1.0);
            e.note_live_values([&patch]);
        }
        assert!(e.live_set.touched.is_empty());
    }
}
