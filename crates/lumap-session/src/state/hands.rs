//! What hands do in the editor beside pointing: the switch that says whether they are followed
//! at all, wiping the paint and bringing it back, and where the ring round a hand may show.

use super::Editor;
use crate::room;
use lumap_core::geom::Vec2;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{PaintInput, SourceKind};
use std::collections::HashMap;

/// The hands' part of the [`Editor`].
#[derive(Debug, Clone, Default)]
pub struct Hands {
    /// Somebody tries their hands in "Try your hands": they are followed and shown, and nothing
    /// in the show hears of them.
    pub trying: bool,
    /// Where the hand that is tried is on each projector, and whether it pinches: what
    /// [`Editor::hand_cursor`] is for a hand that does something.
    pub tried: HashMap<String, (Vec2, bool)>,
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

/// The address of the switch: 1 follows hands, 0 does not.
pub const HANDS: &str = "/camera/hands";

/// What Undo calls that switch.
const FOLLOW: &str = "Follow hands";

impl Editor {
    /// Whether this show follows hands. Off is kept with the show.
    #[must_use]
    pub fn hands_on(&self) -> bool {
        !self.project.camera.hands_off
    }

    /// Hands on or off. In the editor it is one undo step; in show mode, where edits are locked,
    /// it goes live like a controller would and is written into the show file by itself. The
    /// camera and a film are not touched.
    pub fn toggle_hands(&mut self, now: f64) -> bool {
        let value = ParamValue::Bool(!self.hands_on());
        let ok = if self.show_mode {
            let Ok(address) = ParamAddress::parse(HANDS) else {
                return false;
            };
            self.handle_control(&ParamPatch { address, value }, now)
        } else {
            self.history.commit();
            let ok = self.set_param(HANDS, value);
            if ok {
                self.history.name_top(FOLLOW);
            }
            self.commit();
            ok
        };
        if ok {
            self.status = if self.hands_on() {
                "Hands are on.".into()
            } else {
                "Hands are off: no hand draws or makes a sign until you turn them on.".into()
            };
        }
        ok
    }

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

    /// The ring that marks a hand on `projector`: where it is, across and down from 0 to 1, and
    /// whether thumb and finger are together. `None` when none is to be drawn: in a live show
    /// always, unless somebody asked for it there. A game draws its own pointer.
    #[must_use]
    pub fn hand_ring(&self, projector: &str) -> Option<(Vec2, bool)> {
        if self.show_mode && !self.project.camera.hand_ring_live {
            return None;
        }
        let rings = if self.hands.trying {
            &self.hands.tried
        } else {
            &self.hand_cursor
        };
        rings.get(projector).copied()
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
