//! Atomic cross-reference identifier rewriting for [`Project`].

use super::{is_valid_id, Project, ProjectError, SourceKind};
use crate::cammap::CamKey;
use crate::rules::{RuleAction, RuleTrigger};
use std::collections::BTreeMap;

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
        match kind {
            IdKind::Surface => self.rewrite_surface_id(old, new),
            IdKind::Output => self.rewrite_output_id(old, new),
            IdKind::Source => self.rewrite_source_id(old, new),
            IdKind::Cue => self.rewrite_cue_id(old, new),
            IdKind::Zone => self.rewrite_zone_id(old, new),
            IdKind::Viewpoint => self.rewrite_viewpoint_id(old, new),
        }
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

    fn rewrite_surface_id(&mut self, old: &str, new: &str) {
        for s in &mut self.surfaces {
            if s.id == old {
                s.id = new.to_string();
            }
        }
        self.ambient.surface_renamed(old, new);
        if self.game.surface_id.as_deref() == Some(old) {
            self.game.surface_id = Some(new.to_string());
        }
        if let Some(role) = self.game.surface_roles.remove(old) {
            self.game.surface_roles.insert(new.to_string(), role);
        }
        for loc in self.game.places_mut() {
            if loc.surface_id.as_deref() == Some(old) {
                loc.surface_id = Some(new.to_string());
            }
        }
        rewrite_list(&mut self.companion.allowed_surfaces, old, new);
        rewrite_list(&mut self.companion.blocked_surfaces, old, new);
        for rule in &mut self.rules {
            for action in &mut rule.actions {
                match action {
                    RuleAction::ShowSurface { surface, .. }
                    | RuleAction::FlashSurface { surface, .. }
                        if surface == old =>
                    {
                        *surface = new.to_string();
                    }
                    RuleAction::PathLight { surfaces, .. } => rewrite_list(surfaces, old, new),
                    _ => {}
                }
            }
        }
        for g in &mut self.groups {
            for member in &mut g.members {
                if member == old {
                    *member = new.to_string();
                }
            }
        }
        self.rewrite_follower_surfaces(old, new);
        for pin in &mut self.memory_pins.pins {
            if pin.surface_id == old {
                pin.surface_id = new.to_string();
            }
        }
        self.rewrite_param_addresses(IdKind::Surface, old, new);
    }

    /// The followers' candidate walls, pins and the walls a zone wakes.
    fn rewrite_follower_surfaces(&mut self, old: &str, new: &str) {
        for slot in &mut self.followers.slots {
            rewrite_list(&mut slot.surfaces, old, new);
            if slot.pinned_surface.as_deref() == Some(old) {
                slot.pinned_surface = Some(new.to_string());
            }
        }
        for zone in &mut self.followers.zone_overrides {
            for surface in zone.pin_followers.values_mut() {
                if surface == old {
                    *surface = new.to_string();
                }
            }
            rewrite_list(&mut zone.activate_surfaces, old, new);
        }
    }

    fn rewrite_output_id(&mut self, old: &str, new: &str) {
        for o in &mut self.outputs {
            if o.id == old {
                o.id = new.to_string();
            }
        }
        for s in &mut self.surfaces {
            if s.output == old {
                s.output = new.to_string();
            }
        }
        for s in &mut self.sources {
            match &mut s.kind {
                SourceKind::Room { projector, .. }
                | SourceKind::Paint { projector, .. }
                | SourceKind::RoomEdges { projector, .. }
                    if projector == old =>
                {
                    *projector = new.to_string();
                }
                _ => {}
            }
        }
        if self.companion.projector == old {
            self.companion.projector = new.to_string();
        }
        for loc in self.game.places_mut() {
            if loc.projector.as_deref() == Some(old) {
                loc.projector = Some(new.to_string());
            }
        }
        for g in &mut self.groups {
            if g.output == old {
                g.output = new.to_string();
            }
        }
        self.rewrite_param_addresses(IdKind::Output, old, new);
    }

    fn rewrite_source_id(&mut self, old: &str, new: &str) {
        for s in &mut self.sources {
            if s.id == old {
                s.id = new.to_string();
            }
            if let SourceKind::RoomView { content } = &mut s.kind {
                if content == old {
                    *content = new.to_string();
                }
            }
        }
        for s in &mut self.surfaces {
            if s.source == old {
                s.source = new.to_string();
            }
        }
        for slot in &mut self.followers.slots {
            if slot.source == old {
                slot.source = new.to_string();
            }
        }
        self.ambient.source_renamed(old, new);
        self.rewrite_param_addresses(IdKind::Source, old, new);
    }

    fn rewrite_cue_id(&mut self, old: &str, new: &str) {
        for c in &mut self.cues {
            if c.id == old {
                c.id = new.to_string();
            }
        }
        for rule in &mut self.rules {
            if let RuleTrigger::CueGo { cue } = &mut rule.trigger {
                if cue == old {
                    *cue = new.to_string();
                }
            }
            for action in &mut rule.actions {
                if let RuleAction::CueGo { cue } = action {
                    if cue == old {
                        *cue = new.to_string();
                    }
                }
            }
        }
        self.rewrite_param_addresses(IdKind::Cue, old, new);
    }

    fn rewrite_zone_id(&mut self, old: &str, new: &str) {
        for z in &mut self.camera.zones {
            if z.id == old {
                z.id = new.to_string();
            }
        }
        for m in &mut self.camera.map.mappings {
            if let CamKey::Zone { zone } = &mut m.key {
                if zone == old {
                    *zone = new.to_string();
                }
            }
        }
        for rule in &mut self.rules {
            if let RuleTrigger::CameraZone { zone } = &mut rule.trigger {
                if zone == old {
                    *zone = new.to_string();
                }
            }
        }
        for o in &mut self.followers.zone_overrides {
            if o.zone_id == old {
                o.zone_id = new.to_string();
            }
        }
        for pin in &mut self.memory_pins.pins {
            if pin.zone.as_deref() == Some(old) {
                pin.zone = Some(new.to_string());
            }
        }
    }

    fn rewrite_viewpoint_id(&mut self, old: &str, new: &str) {
        for vp in &mut self.viewpoints {
            if vp.id == old {
                vp.id = new.to_string();
            }
        }
        for s in &mut self.sources {
            if let SourceKind::Illusion(cfg) = &mut s.kind {
                if cfg.viewpoint == old {
                    cfg.viewpoint = new.to_string();
                }
            }
        }
    }

    fn rewrite_param_addresses(&mut self, kind: IdKind, old: &str, new: &str) {
        for cue in &mut self.cues {
            let changed = cue
                .values
                .keys()
                .any(|k| rewrite_param_address(k, kind, old, new).is_some());
            if !changed {
                continue;
            }
            let old_map = std::mem::take(&mut cue.values);
            let mut next = BTreeMap::new();
            for (k, v) in old_map {
                let key = rewrite_param_address(&k, kind, old, new).unwrap_or(k);
                next.insert(key, v);
            }
            cue.values = next;
        }
        for m in &mut self.midi.mappings {
            if let Some(updated) = rewrite_param_address(&m.address, kind, old, new) {
                m.address = updated;
            }
        }
        for m in &mut self.camera.map.mappings {
            if let Some(updated) = rewrite_param_address(&m.address, kind, old, new) {
                m.address = updated;
            }
        }
        for rule in &mut self.rules {
            for action in &mut rule.actions {
                if let RuleAction::Param { address, .. } = action {
                    if let Some(updated) = rewrite_param_address(address, kind, old, new) {
                        *address = updated;
                    }
                }
            }
        }
    }
}

fn rewrite_list(items: &mut [String], old: &str, new: &str) {
    for item in items {
        if item == old {
            *item = new.to_string();
        }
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
