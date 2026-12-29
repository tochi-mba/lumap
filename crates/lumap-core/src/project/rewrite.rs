//! Atomic cross-reference identifier rewriting for [`Project`], and the walk a delete shares.
//!
//! One walk describes every typed field that holds an id of each kind. A rename rewrites the id
//! there; a delete ([`Project::forget_id`], see `forget.rs` for what each place loses) takes it
//! out. Every place that meets an id goes through [`Ids`], so a rename and a delete can never
//! disagree about where ids live.

use super::{is_valid_id, Project, ProjectError, SourceKind};
use crate::cammap::CamKey;
use crate::rules::{RuleAction, RuleTrigger};

/// Which namespace an identifier belongs to inside a [`Project`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdKind {
    /// Mapped surface id (`Project::surfaces`).
    Surface,
    /// Output / projector id (`Project::outputs`).
    Output,
    /// Pixel source id (`Project::sources`).
    Source,
    /// Cue id (`Project::cues`).
    Cue,
    /// Camera trigger zone id (`Project::camera.zones`).
    Zone,
    /// 3D illusion viewpoint id (`Project::viewpoints`).
    Viewpoint,
}

/// What the walk does to the id it meets.
#[derive(Clone, Copy)]
pub(super) enum Op<'a> {
    /// Writes the new id in its place.
    Rename(&'a str),
    /// Reports where it was, so the caller can take it out.
    Delete,
}

/// One id and what happens to it. Every method returns true only when a delete found the id,
/// so the caller can drop what holds it; a rename rewrites in place and returns false.
#[derive(Clone, Copy)]
pub(super) struct Ids<'a> {
    pub(super) old: &'a str,
    pub(super) op: Op<'a>,
}

impl Ids<'_> {
    pub(super) fn hit(self, s: &mut String) -> bool {
        if s != self.old {
            return false;
        }
        match self.op {
            Op::Rename(new) => {
                *s = new.to_string();
                false
            }
            Op::Delete => true,
        }
    }

    /// An optional field: a delete sets it back to none.
    pub(super) fn hit_opt(self, s: &mut Option<String>) -> bool {
        let found = s.as_mut().is_some_and(|v| self.hit(v));
        if found {
            *s = None;
        }
        found
    }

    /// A list: a delete takes the id out; true when that left the list empty.
    pub(super) fn list(self, items: &mut Vec<String>) -> bool {
        let before = items.len();
        items.retain_mut(|v| !self.hit(v));
        items.len() < before && items.is_empty()
    }

    /// A `/<kind>/<id>/...` parameter address.
    pub(super) fn address(self, kind: IdKind, addr: &mut String) -> bool {
        let new = match self.op {
            Op::Rename(new) => new,
            Op::Delete => self.old,
        };
        let Some(updated) = rewrite_param_address(addr, kind, self.old, new) else {
            return false;
        };
        match self.op {
            Op::Rename(_) => {
                *addr = updated;
                false
            }
            Op::Delete => true,
        }
    }
}

/// What a delete took away besides the id itself, for the caller to follow.
#[derive(Default)]
pub(super) struct Fallout {
    /// Things that went with it (a projector's walls, the room sources drawn only for it).
    pub(super) things: Vec<(IdKind, String)>,
    /// Ambient pieces (and with a layer id, single layers) that went with it.
    pub(super) pieces: Vec<(String, Option<String>)>,
}

impl Project {
    /// Atomically renames `old` -> `new` within `kind` and updates every cross-reference
    /// across surfaces, outputs, sources, ambient pieces/layers, cues, MIDI/camera maps,
    /// IFTTT rules, game mode, AI Companion, followers, memory pins, 3D illusion viewpoints and
    /// the feature tables kept in [`Project::extra`] (see `rewrite_extra.rs`).
    pub fn rewrite_id(&mut self, kind: IdKind, old: &str, new: &str) -> Result<(), ProjectError> {
        self.check_rewrite_target(kind, old, new)?;
        if new == old {
            return Ok(());
        }
        let ids = Ids {
            old,
            op: Op::Rename(new),
        };
        self.walk_ids(kind, ids);
        self.rewrite_extra_ids(kind, old, new);
        Ok(())
    }

    fn check_rewrite_target(&self, kind: IdKind, old: &str, new: &str) -> Result<(), ProjectError> {
        if !is_valid_id(new) {
            return Err(ProjectError::Parse(format!(
                "id {new:?} must match [A-Za-z0-9_-]+"
            )));
        }
        // Make the show and Clear tell their own things by this start: none of yours gets it.
        let made = crate::autoshow::is_made;
        if matches!(kind, IdKind::Surface | IdKind::Source | IdKind::Cue) && made(new) && !made(old)
        {
            return Err(ProjectError::Parse(format!(
                "ids that start with {} are kept for the show lumap makes",
                crate::autoshow::PREFIX
            )));
        }
        let collision = match kind {
            IdKind::Surface | IdKind::Output | IdKind::Source => new != old && self.id_in_use(new),
            IdKind::Cue => new != old && self.cues.iter().any(|c| c.id == new),
            IdKind::Zone => new != old && self.camera.zones.iter().any(|z| z.id == new),
            IdKind::Viewpoint => new != old && self.viewpoints.iter().any(|v| v.id == new),
        };
        if collision {
            return Err(ProjectError::Parse(format!("id {new:?} is already used")));
        }
        let exists = match kind {
            IdKind::Surface => self.surface(old).is_some(),
            IdKind::Output => self.output(old).is_some(),
            IdKind::Source => self.source(old).is_some(),
            IdKind::Cue => self.cues.iter().any(|c| c.id == old),
            IdKind::Zone => self.camera.zones.iter().any(|z| z.id == old),
            IdKind::Viewpoint => self.viewpoints.iter().any(|v| v.id == old),
        };
        if !exists {
            return Err(ProjectError::UnknownParam(old.to_string()));
        }
        Ok(())
    }

    /// The one walk over every typed place that names an id of `kind`.
    pub(super) fn walk_ids(&mut self, kind: IdKind, ids: Ids<'_>) -> Fallout {
        let mut out = Fallout::default();
        match kind {
            IdKind::Surface => self.walk_surface(ids, &mut out),
            IdKind::Output => self.walk_output(ids, &mut out),
            IdKind::Source => self.walk_source(ids, &mut out),
            IdKind::Cue => self.cues.retain_mut(|c| !ids.hit(&mut c.id)),
            IdKind::Zone => self.walk_zone(ids),
            IdKind::Viewpoint => self.walk_viewpoint(ids),
        }
        self.walk_followers(kind, ids);
        self.walk_rules_and_addresses(kind, ids);
        out
    }

    fn walk_surface(&mut self, ids: Ids<'_>, out: &mut Fallout) {
        self.surfaces.retain_mut(|s| !ids.hit(&mut s.id));
        self.ambient.pieces.retain_mut(|p| {
            let gone = ids.hit(&mut p.surface);
            if gone {
                out.pieces.push((p.id.clone(), None));
            }
            !gone
        });
        if ids.hit_opt(&mut self.game.surface_id) {
            // No wall means the whole stage: the game stops instead of spreading over it.
            self.game.enabled = false;
        }
        if let Some(role) = self.game.surface_roles.remove(ids.old) {
            if let Op::Rename(new) = ids.op {
                self.game.surface_roles.insert(new.to_string(), role);
            }
        }
        for loc in self.game.places_mut() {
            ids.hit_opt(&mut loc.surface_id);
        }
        if ids.list(&mut self.companion.allowed_surfaces) {
            // An empty list would let the companion use every wall: it goes quiet instead.
            self.companion.enabled = false;
        }
        ids.list(&mut self.companion.blocked_surfaces);
        for g in &mut self.groups {
            g.members.retain_mut(|m| !ids.hit(m));
        }
        self.memory_pins
            .pins
            .retain_mut(|pin| !ids.hit(&mut pin.surface_id));
    }

    fn walk_output(&mut self, ids: Ids<'_>, out: &mut Fallout) {
        self.outputs.retain_mut(|o| !ids.hit(&mut o.id));
        self.surfaces.retain_mut(|s| {
            let gone = ids.hit(&mut s.output);
            if gone {
                out.things.push((IdKind::Surface, s.id.clone()));
            }
            !gone
        });
        let mut drawn_for_it = Vec::new();
        for s in &mut self.sources {
            if let SourceKind::Room { projector, .. }
            | SourceKind::Paint { projector, .. }
            | SourceKind::RoomEdges { projector, .. }
            | SourceKind::BringToLife(super::BringToLife { projector, .. }) = &mut s.kind
            {
                if ids.hit(projector) {
                    drawn_for_it.push(s.id.clone());
                }
            }
        }
        for id in drawn_for_it {
            // One a surviving wall still shows stays, drawn for that wall's projector.
            match self.projector_still_showing(&id) {
                Some(projector) => self.redraw_for(&id, &projector),
                None => out.things.push((IdKind::Source, id)),
            }
        }
        if ids.hit(&mut self.companion.projector) {
            // Empty would pick the first projector and move it there: it goes quiet instead.
            self.companion.projector.clear();
            self.companion.enabled = false;
        }
        for loc in self.game.places_mut() {
            if ids.hit_opt(&mut loc.projector) {
                loc.projector_pos = None;
            }
        }
        self.groups.retain_mut(|g| !ids.hit(&mut g.output));
    }

    fn walk_source(&mut self, ids: Ids<'_>, out: &mut Fallout) {
        self.sources.retain_mut(|s| !ids.hit(&mut s.id));
        // A wall or room view that still shows a source keeps it: the editor refuses that
        // delete, and a delete never takes a wall away for its picture.
        for s in &mut self.sources {
            match &mut s.kind {
                SourceKind::RoomView { content } => {
                    ids.hit(content);
                }
                SourceKind::BringToLife(b) => {
                    ids.hit(&mut b.content);
                }
                SourceKind::Turns(turns) => turns.of.retain_mut(|of| !ids.hit(of)),
                _ => {}
            }
        }
        for s in &mut self.surfaces {
            ids.hit(&mut s.source);
        }
        self.ambient.pieces.retain_mut(|p| {
            let gone = ids.hit(&mut p.source);
            let piece = p.id.clone();
            p.layers.retain_mut(|layer| {
                let gone = ids.hit(&mut layer.source);
                if gone {
                    out.pieces.push((piece.clone(), Some(layer.id.clone())));
                }
                !gone
            });
            if gone {
                out.pieces.push((piece, None));
            }
            !gone
        });
    }

    fn walk_zone(&mut self, ids: Ids<'_>) {
        self.camera.zones.retain_mut(|z| !ids.hit(&mut z.id));
        self.camera.map.mappings.retain_mut(|m| match &mut m.key {
            CamKey::Zone { zone } => !ids.hit(zone),
            CamKey::Gesture { .. } => true,
        });
        self.followers
            .zone_overrides
            .retain_mut(|o| !ids.hit(&mut o.zone_id));
        for pin in &mut self.memory_pins.pins {
            // No zone only means nothing brightens the pin.
            ids.hit_opt(&mut pin.zone);
        }
    }

    fn walk_viewpoint(&mut self, ids: Ids<'_>) {
        self.viewpoints.retain_mut(|vp| !ids.hit(&mut vp.id));
        for s in &mut self.sources {
            if let SourceKind::Illusion(cfg) = &mut s.kind {
                if ids.hit(&mut cfg.viewpoint) {
                    // Drawn with no viewpoint, as a missing one already was.
                    cfg.viewpoint.clear();
                }
            }
        }
    }

    /// Follower slots fed by a source or bound to walls, and the walls a zone pins or wakes.
    /// A slot whose wall list a delete empties (empty means any wall) or whose pinned wall went
    /// goes, so no follower roams wider than before.
    fn walk_followers(&mut self, kind: IdKind, ids: Ids<'_>) {
        let mut slots_gone = Vec::new();
        self.followers.slots.retain_mut(|slot| {
            let gone = match kind {
                IdKind::Surface => {
                    let emptied = ids.list(&mut slot.surfaces);
                    ids.hit_opt(&mut slot.pinned_surface) || emptied
                }
                IdKind::Source => ids.hit(&mut slot.source),
                _ => false,
            };
            if gone {
                slots_gone.push(slot.id.clone());
            }
            !gone
        });
        for zone in &mut self.followers.zone_overrides {
            zone.pin_followers.retain(|slot, wall| {
                let wall_gone = kind == IdKind::Surface && ids.hit(wall);
                !wall_gone && !slots_gone.contains(slot)
            });
            if kind == IdKind::Surface {
                ids.list(&mut zone.activate_surfaces);
            }
        }
    }

    /// Rules and parameter addresses (cue values, MIDI and camera mappings, rule parameters).
    fn walk_rules_and_addresses(&mut self, kind: IdKind, ids: Ids<'_>) {
        self.walk_addresses(|a| ids.address(kind, a));
        // A show-surface action may name an ambient piece instead, which keeps it.
        let piece_named = self.ambient.piece(ids.old).is_some();
        self.prune_rules(
            |trigger| match (trigger, kind) {
                (RuleTrigger::CueGo { cue }, IdKind::Cue) => ids.hit(cue),
                (RuleTrigger::CameraZone { zone }, IdKind::Zone) => ids.hit(zone),
                _ => false,
            },
            |action| match (action, kind) {
                (RuleAction::ShowSurface { surface, .. }, IdKind::Surface) => {
                    ids.hit(surface) && !piece_named
                }
                (RuleAction::FlashSurface { surface, .. }, IdKind::Surface) => ids.hit(surface),
                (RuleAction::PathLight { surfaces, .. }, IdKind::Surface) => ids.list(surfaces),
                (RuleAction::CreatureAct { creature, .. }, IdKind::Source) => ids.hit(creature),
                (RuleAction::EffectMoment { effect }, IdKind::Source) => ids.hit(effect),
                (RuleAction::CueGo { cue }, IdKind::Cue) => ids.hit(cue),
                (RuleAction::Param { address, .. }, _) => ids.address(kind, address),
                _ => false,
            },
        );
    }

    /// Passes every stored parameter address (cue values, MIDI and camera mappings) to
    /// `gone`, which may rewrite it; drops each one it returns true for.
    pub(super) fn walk_addresses(&mut self, mut gone: impl FnMut(&mut String) -> bool) {
        for cue in &mut self.cues {
            cue.values = std::mem::take(&mut cue.values)
                .into_iter()
                .filter_map(|(mut k, v)| (!gone(&mut k)).then_some((k, v)))
                .collect();
        }
        self.midi.mappings.retain_mut(|m| !gone(&mut m.address));
        self.camera
            .map
            .mappings
            .retain_mut(|m| !gone(&mut m.address));
    }

    /// Drops every rule whose trigger `trigger_gone` says went, and every action `action_gone`
    /// says went; a rule left with no action by that goes too. A rule that had none stays.
    pub(super) fn prune_rules(
        &mut self,
        mut trigger_gone: impl FnMut(&mut RuleTrigger) -> bool,
        mut action_gone: impl FnMut(&mut RuleAction) -> bool,
    ) {
        self.rules.retain_mut(|rule| {
            let started_by_gone = trigger_gone(&mut rule.trigger);
            let had = !rule.actions.is_empty();
            rule.actions.retain_mut(|a| !action_gone(a));
            let emptied = had && rule.actions.is_empty();
            !started_by_gone && !emptied
        });
    }
}

/// Rewrites an entity id segment in a `/<kind>/<id>/...` parameter address when it matches `old`.
pub(super) fn rewrite_param_address(
    addr: &str,
    kind: IdKind,
    old: &str,
    new: &str,
) -> Option<String> {
    let prefix = match kind {
        IdKind::Surface => "surface",
        IdKind::Output => "output",
        IdKind::Source => "source",
        IdKind::Cue => "cue",
        IdKind::Zone | IdKind::Viewpoint => return None,
    };
    let rest = addr.strip_prefix('/')?;
    let mut segs: Vec<&str> = rest.split('/').collect();
    if segs.len() < 3 || segs[0] != prefix || segs[1] != old {
        return None;
    }
    segs[1] = new;
    Some(format!("/{}", segs.join("/")))
}
