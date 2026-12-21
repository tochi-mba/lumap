//! A delete that takes an id out of every place in a [`Project`] that names it.
//!
//! It goes through the same walk a rename does (`rewrite.rs` for the typed fields,
//! `rewrite_extra.rs` for the feature tables in [`Project::extra`]), so there is one description
//! of where ids live. What taking out means depends on the place, and always takes the cautious
//! reading: nothing ever acts on more than it did before the delete.
//!
//! - The thing itself goes. A projector takes its walls with it, and the room, paint and
//!   room-edge sources drawn for it that no other wall shows; each is forgotten in turn.
//! - An entry that exists only for the id goes: a cue value, a MIDI or camera mapping whose
//!   address or zone names it, a memory pin on the gone wall, a follower zone override for the
//!   gone zone, an ambient piece on the gone wall or showing the gone source, a layer showing the
//!   gone source, and every address and rule action that names such a piece or layer.
//! - A rule loses the actions that act on the id (a show or flash of the wall, a parameter of
//!   it, a go of the cue, a pet act of the source). A rule goes when that left it no action, or
//!   when the cue or zone that started it went; a rule with other actions stays.
//! - A list loses the id. Where an empty list would mean every wall, the thing that held it goes
//!   or is switched off instead: a path light action, a follower slot, the companion.
//! - An optional setting goes back to none: the game's wall (it already maps every wall when its
//!   wall is missing), a controller's wall or projector, a memory pin's zone; the companion's
//!   projector goes back to the first one, and an illusion's viewpoint to none, which draws it
//!   as a missing viewpoint already did.
//! - A wall or room view that still shows a source keeps it: the editor refuses to delete a
//!   source in use, and a delete never takes a wall away for its picture.

use super::rewrite::{IdKind, Ids, Op};
use super::Project;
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
