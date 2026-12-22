//! What hands do in the editor beside pointing: whether they are followed at all, wiping the
//! paint and bringing it back, and where the ring round a hand may show.

use super::Editor;
use crate::room;
use lumap_core::project::{PaintInput, SourceKind};

/// The hands' part of the [`Editor`].
#[derive(Debug, Clone, Default)]
pub struct Hands {
    /// True while the person has switched following hands off. It is on again with the next
    /// start: a switch set once and forgotten would look like a fault.
    pub off: bool,
    /// How far a closed fist has come towards wiping the paint, `0..=1`, while it is held.
    pub wiping: Option<f64>,
    /// The last wipe, while it can be undone.
    wiped: Option<Wiped>,
}

/// A wipe that can be undone, and where it stands among the steps of the undo history.
#[derive(Debug, Clone)]
struct Wiped {
    ids: Vec<String>,
    undo_len: usize,
    recorded: u64,
}

/// What Undo calls a wipe.
pub const WIPE: &str = "Wipe the paint";

impl Editor {
    /// Wipes the paint sources `ids`, as one step that [`Editor::undo`] takes back. False when
    /// none of them runs.
    pub fn wipe_paint(&mut self, ids: &[String]) -> bool {
        let painted: Vec<String> = ids
            .iter()
            .filter(|id| room::has_paint(id))
            .cloned()
            .collect();
        let mut any = false;
        for id in ids {
            any |= room::clear_paint(id);
        }
        // Nothing was painted: there is nothing to bring back, and what the wipe before took
        // still can be.
        if any && !painted.is_empty() {
            self.history.commit();
            self.hands.wiped = Some(Wiped {
                ids: painted,
                undo_len: self.history.undo_len(),
                recorded: self.history.recorded(),
            });
            self.status = "The paint is wiped. Undo brings it back.".into();
        }
        any
    }

    /// Wipes everything painted by hand: what a fist held long enough does.
    pub fn wipe_hand_paint(&mut self) -> bool {
        let ids: Vec<String> = self
            .project
            .sources
            .iter()
            .filter(|s| painted_by_hand(&s.kind))
            .map(|s| s.id.clone())
            .collect();
        self.wipe_paint(&ids)
    }

    /// Whether the last wipe can still be undone.
    #[must_use]
    pub fn can_bring_paint_back(&self) -> bool {
        self.hands
            .wiped
            .as_ref()
            .is_some_and(|w| w.ids.iter().any(|id| self.project.source(id).is_some()))
    }

    /// Puts back the paint the last wipe took. False when there is none.
    pub fn bring_paint_back(&mut self) -> bool {
        if !self.can_bring_paint_back() {
            return false;
        }
        for id in self.hands.wiped.take().map(|w| w.ids).unwrap_or_default() {
            room::bring_paint_back(&id);
        }
        self.status = "The paint is back.".into();
        true
    }

    /// Whether the next undo is of a wipe: nothing was changed since, or all of it is undone.
    pub(super) fn wipe_is_newest(&self) -> bool {
        let Some(wiped) = self.hands.wiped.as_ref() else {
            return false;
        };
        let (now, then) = (self.history.undo_len(), wiped.undo_len);
        let nothing_since =
            self.history.recorded() == wiped.recorded || self.history.redo_len() > 0;
        self.can_bring_paint_back() && (now < then || (now == then && nothing_since))
    }

    /// Whether [`Editor::undo`] has something to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.wipe_is_newest() || self.history.can_undo()
    }

    /// The name of the step [`Editor::undo`] undoes, if it has one.
    #[must_use]
    pub fn undo_name(&self) -> Option<&str> {
        if self.wipe_is_newest() {
            Some(WIPE)
        } else {
            self.history.undo_label()
        }
    }

    /// Whether the ring that follows a hand shows on a projector whose picture is made of
    /// `sources`. While a show is live only where somebody paints by hand: there the ring is the
    /// tip of their brush. Everywhere else it is a tool, and the audience sees none. A game
    /// draws its own pointer.
    pub fn hand_ring_on<'a>(&self, mut sources: impl Iterator<Item = &'a str>) -> bool {
        !self.show_mode
            || sources.any(|id| {
                self.project
                    .source(id)
                    .is_some_and(|s| painted_by_hand(&s.kind))
            })
    }
}

fn painted_by_hand(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Paint {
            input: PaintInput::Hand,
            ..
        }
    )
}

#[cfg(test)]
#[path = "hands_tests.rs"]
mod tests;
