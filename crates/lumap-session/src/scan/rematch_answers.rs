//! The review while it is open: what was decided when the scans were compared, with the person's
//! answers and what they do to the show meanwhile laid over it. The decisions themselves are
//! kept, so an answer can be changed, and a surface that was deleted or renamed and brought back
//! by Undo goes where it would have gone.

use super::surfaces::{fills_the_picture, placed_anew};
use super::{RematchPlan, SurfaceAction, WhyStay};
use lumap_core::project::{Project, Surface};

/// A question the person has answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered<'a> {
    /// What was asked.
    pub question: &'a str,
    /// The answer.
    pub yes: bool,
    /// The surfaces it was about.
    pub surfaces: Vec<&'a str>,
}

/// The id of the thing `action` asks about.
fn asked_about(action: &SurfaceAction) -> Option<&str> {
    match action {
        SurfaceAction::Ask { to, .. } => Some(&to.old_face_id),
        _ => None,
    }
}

/// Whether `action` came of dragging the surface to its place, whatever was answered.
fn placed(action: &SurfaceAction) -> bool {
    matches!(
        action,
        SurfaceAction::Stay {
            why: WhyStay::AlreadyPlaced,
            ..
        }
    )
}

impl RematchPlan {
    /// Records the person's answer to `"Is this the same ...?"`, for `surface_id` and every
    /// other surface on the same thing.
    pub fn answer_question(&mut self, surface_id: &str, yes: bool) {
        self.set_answer(surface_id, Some(yes));
    }

    /// Takes the answer about `surface_id`'s thing back, so it is asked again.
    pub fn ask_again(&mut self, surface_id: &str) {
        self.set_answer(surface_id, None);
    }

    fn set_answer(&mut self, surface_id: &str, yes: Option<bool>) {
        let all = self.actions.iter().chain(&self.decided);
        let about = all
            .filter(|a| a.surface_id() == surface_id)
            .find_map(asked_about);
        let Some(face) = about.map(str::to_string) else {
            return;
        };
        self.answers.retain(|(of, _)| *of != face);
        self.answers.extend(yes.map(|yes| (face.clone(), yes)));
        let mut actions = std::mem::take(&mut self.actions);
        for action in actions.iter_mut().filter(|a| !placed(a)) {
            let first = self
                .decided
                .iter()
                .find(|a| a.surface_id() == action.surface_id());
            let asked = if asked_about(action) == Some(face.as_str()) {
                Some(action.clone())
            } else {
                first
                    .filter(|a| asked_about(a) == Some(face.as_str()))
                    .cloned()
            };
            if let Some(asked) = asked {
                *action = self.answered(asked);
            }
        }
        self.actions = actions;
        self.recount();
    }

    /// `action`, or what the person's answer makes of it.
    fn answered(&self, action: SurfaceAction) -> SurfaceAction {
        let SurfaceAction::Ask { to, .. } = &action else {
            return action;
        };
        match self.answers.iter().find(|(of, _)| *of == to.old_face_id) {
            Some((_, true)) => SurfaceAction::Move(to.clone()),
            Some((_, false)) => SurfaceAction::Stay {
                surface_id: to.surface_id.clone(),
                why: WhyStay::NotTheSame,
            },
            None => action,
        }
    }

    /// The questions answered so far, whose answers can still be changed.
    #[must_use]
    pub fn answered_questions(&self) -> Vec<Answered<'_>> {
        let still = |id: &str| {
            let now = self.actions.iter().find(|a| a.surface_id() == id);
            now.is_some_and(|a| !placed(a))
        };
        let of = |(face, yes): &(String, bool)| {
            let mut question = None;
            let mut surfaces = Vec::new();
            for action in &self.decided {
                let SurfaceAction::Ask {
                    to, question: q, ..
                } = action
                else {
                    continue;
                };
                if to.old_face_id == *face && still(&to.surface_id) {
                    question = question.or(Some(q.as_str()));
                    surfaces.push(to.surface_id.as_str());
                }
            }
            let yes = *yes;
            question.map(|question| Answered {
                question,
                yes,
                surfaces,
            })
        };
        self.answers.iter().filter_map(of).collect()
    }

    /// Leaves every surface where it is: *Keep the old places*, or a scan nobody was there to
    /// answer (`asked` false).
    pub fn keep_all(&mut self, asked: bool) {
        self.turn_off = false;
        self.keep = true;
        self.kept = asked;
        for action in &mut self.actions {
            keep(action);
        }
        self.recount();
    }

    /// Keeps up with what is done to the show while the review is open. A surface that left the
    /// projector is let go, one that came to it stays where it was put, and one dragged to its
    /// thing's new place is not moved again. Each is worked out from what was decided at first,
    /// so whatever is taken back is as it was.
    pub fn follow_show(&mut self, project: &Project) {
        let here = project.surfaces_for_output(&self.projector);
        self.actions = here.iter().map(|s| self.now_for(s)).collect();
        self.recount();
    }

    /// What happens to `s` as it is now.
    fn now_for(&self, s: &Surface) -> SurfaceAction {
        let stay = |why| SurfaceAction::Stay {
            surface_id: s.id.clone(),
            why,
        };
        let Some(first) = self.decided.iter().find(|a| a.surface_id() == s.id) else {
            return stay(if fills_the_picture(s) {
                WhyStay::WholePicture
            } else {
                WhyStay::Added
            });
        };
        let mut action = first.clone();
        if placed(first) && !self.already_placed(s) {
            // Put back to where it was before it was put right, it has to be moved after all.
            let again = self.decide(s);
            if !matches!(again, SurfaceAction::Stay { .. }) {
                action = again;
            }
        }
        action = self.answered(action);
        if let SurfaceAction::Move(to) | SurfaceAction::Ask { to, .. } = &action {
            if !to.stands_still() && placed_anew(&s.warp.outer_corners(), &to.from, &to.to) {
                return stay(WhyStay::AlreadyPlaced);
            }
        }
        if self.keep {
            keep(&mut action);
        }
        action
    }
}

/// Leaves a surface that would move, or is asked about, where it is.
fn keep(action: &mut SurfaceAction) {
    if action.moves() || matches!(action, SurfaceAction::Ask { .. }) {
        *action = SurfaceAction::Stay {
            surface_id: action.surface_id().to_string(),
            why: WhyStay::Kept,
        };
    }
}
