//! A delete that takes an id out of every place in a [`Project`] that names it.
//!
//! It goes through the same walk a rename does (`rewrite.rs` for the typed fields,
//! `rewrite_extra.rs` for the feature tables in [`Project::extra`]), so there is one description
//! of where ids live. What taking out means depends on the place, and always takes the cautious
//! reading: nothing ever acts on more than it did before the delete.
//!
//! - The thing itself goes. A projector takes its walls with it, and the room, paint and
//!   room-edge sources drawn for it that nothing left shows; each is forgotten in turn. One that
//!   a surviving wall still shows (itself, through an ambient piece or layer on it, or through a
//!   follower slot that may land on it) stays, drawn for that wall's projector.
//! - An entry that exists only for the id goes: a cue value, a MIDI or camera mapping whose
//!   address or zone names it, a memory pin on the gone wall, a follower zone override for the
//!   gone zone, an ambient piece on the gone wall or showing the gone source, a layer showing the
//!   gone source, and every address and rule action that names such a piece or layer.
//! - A rule loses the actions that act on the id (a show or flash of the wall, a parameter of
//!   it, a go of the cue, a pet act of the source). A rule goes when that left it no action, or
//!   when the cue or zone that started it went; a rule with other actions stays.
//! - A list loses the id. Where an empty list would mean every wall, the thing that held it goes
//!   or is switched off instead: a path light action, a follower slot, the companion.
//! - Where none would mean more, the thing is switched off: the game when its wall goes (no wall
//!   maps it over the whole stage), the companion when its projector goes (none picks the first
//!   projector, which would move it).
//! - An optional setting goes back to none where none is no wider: a controller's wall or
//!   projector, a memory pin's zone, a game wall's role (it takes the one its name suggests), and
//!   an illusion's viewpoint, which draws it as a missing viewpoint already did.
//! - A wall or room view that still shows a source keeps it: the editor refuses to delete a
//!   source in use, and a delete never takes a wall away for its picture.

use super::rewrite::{IdKind, Ids, Op};
use super::{Project, SourceKind};
use crate::rules::RuleAction;

impl Project {
    /// Deletes the `kind` thing called `id` and takes the id out of every place that names it
    /// (see the module notes for what each place loses), feature tables included. Call it in
    /// the edit that deletes the thing, so one undo brings everything back. A thing that is
    /// already gone still has its references cleared.
    pub fn forget_id(&mut self, kind: IdKind, id: &str) {
        let ids = Ids {
            old: id,
            op: Op::Delete,
        };
        let fallout = self.walk_ids(kind, ids);
        self.forget_extra_ids(kind, id);
        for (piece, layer) in &fallout.pieces {
            self.forget_piece(piece, layer.as_deref());
        }
        for (kind, id) in &fallout.things {
            self.forget_id(*kind, id);
        }
    }

    /// Forgets everything the show keeps about the controller `id`. The lamps after it move up a
    /// number, and what names a lamp by its number (cue values, MIDI and camera mappings, rule
    /// actions) moves with them; what named the lamp that went goes.
    pub fn forget_pad(&mut self, id: &str) {
        let gone = self.game.forget_pad(id);
        self.renumber_lamps(gone);
    }

    /// The controller known as `old` until now is `new`: its part and its place in the room are
    /// that one's, unless `new` has a part of its own already. Lamp numbers as in
    /// [`Project::forget_pad`].
    pub fn same_pad(&mut self, old: &str, new: &str) {
        let gone = self.game.same_pad(old, new);
        self.renumber_lamps(gone);
    }

    /// Lamp `gone` left the list: every address of a lamp after it names the number before.
    fn renumber_lamps(&mut self, gone: Option<usize>) {
        let Some(gone) = gone else {
            return;
        };
        let went = |address: &mut String| {
            let lamp = address.strip_prefix("/game/lamp/");
            let Some((number, rest)) = lamp.and_then(|a| a.split_once('/')) else {
                return false;
            };
            let Ok(number) = number.parse::<usize>() else {
                return false;
            };
            if number > gone {
                *address = format!("/game/lamp/{}/{rest}", number - 1);
            }
            number == gone
        };
        self.walk_addresses(went);
        self.prune_rules(
            |_| false,
            |action| match action {
                RuleAction::Param { address, .. } => went(address),
                _ => false,
            },
        );
    }

    /// The projector of a wall that still shows the source `id`, read after a deleted
    /// projector's walls went: a wall showing it, an ambient piece (or one of its layers)
    /// showing it on a wall, a follower slot fed by it that may still land on a wall, else the
    /// first projector when a room view shows it. None when nothing left shows it.
    pub(super) fn projector_still_showing(&self, id: &str) -> Option<String> {
        let output_of = |wall: &str| self.surface(wall).map(|s| s.output.clone());
        let on_wall = self
            .surfaces
            .iter()
            .find(|s| s.source == id)
            .map(|s| s.output.clone());
        let by_piece = || {
            self.ambient
                .pieces
                .iter()
                .filter(|p| p.source == id || p.layers.iter().any(|l| l.source == id))
                .find_map(|p| output_of(&p.surface))
        };
        let by_slot = || {
            self.followers
                .slots
                .iter()
                .filter(|slot| slot.source == id)
                .find_map(|slot| match &slot.pinned_surface {
                    Some(wall) => output_of(wall),
                    // No list means any wall.
                    None if slot.surfaces.is_empty() => {
                        self.surfaces.first().map(|s| s.output.clone())
                    }
                    None => slot.surfaces.iter().find_map(|w| output_of(w)),
                })
        };
        let by_view = || {
            self.sources
                .iter()
                .any(|s| s.kind.shows(id))
                .then(|| self.outputs.first().map(|o| o.id.clone()))
                .flatten()
        };
        on_wall.or_else(by_piece).or_else(by_slot).or_else(by_view)
    }

    /// Points the room, paint or room-edge source `id` at `projector`.
    pub(super) fn redraw_for(&mut self, id: &str, projector: &str) {
        if let Some(s) = self.sources.iter_mut().find(|s| s.id == id) {
            if let SourceKind::Room { projector: p, .. }
            | SourceKind::Paint { projector: p, .. }
            | SourceKind::RoomEdges { projector: p, .. } = &mut s.kind
            {
                *p = projector.to_string();
            }
        }
    }

    /// Drops the addresses and rule actions that name an ambient piece (or one of its layers)
    /// that a delete took away.
    fn forget_piece(&mut self, piece: &str, layer: Option<&str>) {
        let prefix = match layer {
            None => format!("/ambient/piece/{piece}/"),
            Some(layer) => format!("/ambient/piece/{piece}/layer/{layer}/"),
        };
        let named = |a: &mut String| a.starts_with(&prefix);
        self.walk_addresses(named);
        let whole = layer.is_none();
        let wall_named = self.surface(piece).is_some();
        self.prune_rules(
            |_| false,
            |action| match action {
                RuleAction::Param { address, .. } => named(address),
                RuleAction::AmbientPieceVisible { piece: p, .. } => whole && p.as_str() == piece,
                RuleAction::ShowSurface { surface, .. } => {
                    whole && !wall_named && surface.as_str() == piece
                }
                _ => false,
            },
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::too_many_lines)]
#[path = "forget_tests.rs"]
mod tests;
