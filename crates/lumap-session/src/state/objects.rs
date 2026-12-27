//! Edits to outputs, surfaces, sources and masks.

use super::{AlignOp, Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::params::ParamValue;
use lumap_core::project::{
    Crop, Fit, GuessedShape, IdKind, Output, Overlay, Source, SourceKind, Surface, TestPattern,
};
use lumap_core::warp::{Quad, WarpKind};

/// What a show with nothing in it starts with, so that a new surface has something to show.
pub(crate) const fn starting_content() -> SourceKind {
    SourceKind::TestPattern {
        pattern: TestPattern::Grid,
    }
}

/// A surface called `id` with a shape (and cut-outs) found on the wall, and everything else as
/// a new surface has it.
pub(crate) fn surface_shaped(
    id: &str,
    output: &str,
    source: &str,
    z: i32,
    warp: WarpKind,
    masks: Vec<Mask>,
) -> Surface {
    Surface {
        id: id.to_string(),
        output: output.to_string(),
        source: source.to_string(),
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: lumap_core::project::BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        warp,
        masks,
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    }
}

impl Editor {
    /// Sets or clears the calibration overlay of an output. A Set up tool would cover a new
    /// one, so it comes off first.
    pub fn set_overlay(&mut self, id: &str, overlay: Option<Overlay>) -> bool {
        if overlay.is_some() {
            self.exit_tool_stage();
        }
        let label = format!("Set overlay on {id}");
        let id = id.to_string();
        self.edit_named(label, move |p| {
            if let Some(o) = p.output_mut(&id) {
                o.overlay = overlay;
            }
        })
    }

    /// Sets blend widths from the overlap of placed outputs. Returns how many edges changed.
    pub fn suggest_blends(&mut self) -> usize {
        let mut n = 0;
        self.edit_named("Suggest edge blends", |p| n = p.suggest_blends());
        self.status = if n == 0 {
            "No placed projectors overlap".into()
        } else {
            format!("set {n} blend edges from the overlaps")
        };
        n
    }

    /// Nudges an output's blend gamma (the gamma match tool), clamped to `1..=3`.
    pub fn adjust_blend_gamma(&mut self, id: &str, delta: f64) -> bool {
        let address = format!("/output/{id}/blend/gamma");
        let Some(ParamValue::Number(g)) = self.get_param(&address) else {
            return false;
        };
        let next = ((g + delta).clamp(1.0, 3.0) * 100.0).round() / 100.0;
        let ok = self.set_param(&address, ParamValue::Number(next));
        self.commit();
        ok
    }

    /// Moves a placed output on the virtual desktop by whole pixels.
    pub fn move_placement(&mut self, id: &str, dx: i32, dy: i32) -> bool {
        if dx == 0 && dy == 0 {
            return false;
        }
        let label = format!("Move projector {id}");
        let id = id.to_string();
        self.edit_named(label, move |p| {
            if let Some(o) = p.output_mut(&id) {
                if let Some(pl) = &mut o.placement {
                    pl.x = pl.x.saturating_add(dx);
                    pl.y = pl.y.saturating_add(dy);
                }
            }
        })
    }

    /// Adds an output and selects it.
    pub fn add_output(&mut self) {
        let id = self.fresh_id("output");
        let new_id = id.clone();
        self.edit_named(format!("Add projector {id}"), |p| {
            p.outputs.push(Output {
                id: new_id,
                width: 1920,
                height: 1080,
                enabled: true,
                blend: lumap_core::blend::EdgeBlend::none(),
                color: lumap_core::project::ColorAdjust::default(),
                placement: None,
                overlay: None,
                scan: None,
                display: None,
            });
        });
        self.selection = Selection::Output(id);
    }

    /// The content a new surface shows: the show's first, or a grid added for it when the show
    /// has none. `None` while the show is live, when nothing may be added.
    fn content_for_new_surface(&mut self) -> Option<String> {
        if self.show_mode {
            return None;
        }
        if self.project.sources.is_empty() {
            self.add_source(starting_content());
        }
        self.project.sources.first().map(|s| s.id.clone())
    }

    /// Adds a surface on `output` using the first source (or a grid pattern if none), selects
    /// it and returns its id. `None` while the show is live.
    pub fn add_surface(&mut self, output: &str) -> Option<String> {
        self.add_surface_named(output, None, None, false).ok()
    }

    /// Adds a surface on `output`, optionally named (`base` or `"surface"`) and with starting quad
    /// `corners`. When `allow_live` is true, also permitted while live if no show is running.
    pub fn add_surface_named(
        &mut self,
        output: &str,
        name: Option<&str>,
        corners: Option<[[f64; 2]; 4]>,
        allow_live: bool,
    ) -> Result<String, String> {
        if self.project.output(output).is_none() {
            return Err(format!("No projector {output}."));
        }
        if self.show_mode && (!allow_live || !self.wall_can_be_borrowed()) {
            return Err(if self.show_mode {
                "A show is running: wait for it to end, or leave show mode, to add a surface."
                    .into()
            } else {
                "locked in show mode".into()
            });
        }
        let base = match name {
            Some(raw) => {
                let trimmed = raw.trim();
                if !lumap_core::project::is_valid_id(trimmed) {
                    return Err("a surface name is letters, digits, - and _ only".into());
                }
                trimmed
            }
            None => "surface",
        };
        if let Some(cs) = corners {
            if cs.iter().flatten().any(|v| !v.is_finite()) {
                return Err("corners must be finite numbers".into());
            }
        }
        let warp = corners.map_or_else(WarpKind::default, |c| {
            WarpKind::Quad(Quad {
                corners: c.map(|[x, y]| Vec2::new(x, y)),
            })
        });
        let id = self.fresh_id(base);
        let new_id = id.clone();
        let output = output.to_string();
        let mut added_source = false;
        let ok = self.edit_even_live(allow_live, |p| {
            if p.sources.is_empty() {
                let kind = SourceKind::TestPattern {
                    pattern: TestPattern::Grid,
                };
                let sid = p.fresh_id(kind.label());
                p.sources.push(Source { id: sid, kind });
                added_source = true;
            }
            let Some(source) = p.sources.first().map(|s| s.id.clone()) else {
                return;
            };
            let z = p.next_z_for_output(&output);
            p.surfaces.push(Surface {
                id: new_id,
                output: output.clone(),
                source,
                z,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: Crop::default(),
                fit: Fit::default(),
                warp,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
            p.normalize_surface_order(&output);
        });
        if !ok {
            return Err("The surface could not be added.".into());
        }
        self.history.name_top(format!("Add surface {id}"));
        if added_source {
            self.open_new_sources();
        }
        self.selection = Selection::Surface {
            id: id.clone(),
            mask: None,
        };
        Ok(id)
    }

    /// Renames a surface, updating ambient pieces and selection. When `allow_live` is true, also
    /// permitted while live if no show is running.
    pub fn rename_surface_live(
        &mut self,
        old: &str,
        new: &str,
        allow_live: bool,
    ) -> Result<String, String> {
        if self.show_mode && (!allow_live || !self.wall_can_be_borrowed()) {
            return Err(if self.show_mode {
                "A show is running: wait for it to end, or leave show mode, to rename a surface."
                    .into()
            } else {
                "locked in show mode".into()
            });
        }
        if self.project.surface(old).is_none() {
            return Err(format!("No surface {old}."));
        }
        let new = new.trim().to_string();
        if new == old {
            return Ok(new);
        }
        let mut after = self.project.clone();
        after.rename_surface(old, &new).map_err(|e| e.to_string())?;
        let prev_sel = self.selection.clone();
        let prev_extra = self.extra_selected.clone();
        if let Selection::Surface { id, mask } = &self.selection {
            if id == old {
                self.selection = Selection::Surface {
                    id: new.clone(),
                    mask: *mask,
                };
            }
        }
        for id in &mut self.extra_selected {
            if id == old {
                id.clone_from(&new);
            }
        }
        if !self.edit_even_live_named(
            allow_live,
            Some(format!("Rename {old} to {new}")),
            move |p| *p = after,
        ) {
            self.selection = prev_sel;
            self.extra_selected = prev_extra;
            return Err("The surface could not be renamed.".into());
        }
        Ok(new)
    }

    /// Adds a surface on `output` with a shape (and cut-outs) found on the wall, showing the
    /// show's first content, and selects it. One undo step. Returns its id, or `None` while the
    /// show is live.
    pub fn add_surface_shaped(
        &mut self,
        output: &str,
        name: &str,
        warp: WarpKind,
        masks: Vec<Mask>,
    ) -> Option<String> {
        self.add_surface_guessed(output, name, warp, masks, None)
    }

    /// [`Editor::add_surface_shaped`] with a shape that may be a guess, which the surface then
    /// says of itself.
    pub(crate) fn add_surface_guessed(
        &mut self,
        output: &str,
        name: &str,
        warp: WarpKind,
        masks: Vec<Mask>,
        guessed: Option<GuessedShape>,
    ) -> Option<String> {
        let source = self.content_for_new_surface()?;
        let base = if lumap_core::project::is_valid_id(name) {
            name
        } else {
            "surface"
        };
        let id = self.fresh_id(base);
        let new_id = id.clone();
        let output = output.to_string();
        self.edit_named(format!("Add surface {id}"), |p| {
            let z = p.next_z_for_output(&output);
            p.surfaces.push(Surface {
                guessed,
                ..surface_shaped(&new_id, &output, &source, z, warp, masks)
            });
            p.normalize_surface_order(&output);
        });
        self.selection = Selection::Surface {
            id: id.clone(),
            mask: None,
        };
        Some(id)
    }

    /// Adds a source.
    pub fn add_source(&mut self, kind: SourceKind) -> String {
        let id = self.fresh_id(kind.label());
        let new_id = id.clone();
        self.edit_named(format!("Add source {id}"), |p| {
            p.sources.push(Source { id: new_id, kind });
        });
        id
    }

    /// Removes strictly what is shown as selected (a mask, a surface and its Shift/Ctrl-added
    /// surfaces, a source, or an output with its surfaces). Never deletes unshown `extra_selected`
    /// surfaces when a mask, output, source, or nothing is selected.
    pub fn delete_selection(&mut self) {
        // Show mode locks the project; without this a deleted output's window would still
        // close (the edit is refused, the window list is not).
        if self.show_mode {
            if matches!(self.selection, Selection::Output(_)) {
                self.status = "Not during a show. Leave show mode first.".into();
            }
            return;
        }
        match self.selection.clone() {
            Selection::None => {
                // Never delete unshown extra_selected surfaces when nothing is selected.
                self.extra_selected.clear();
            }
            Selection::Source(id) => {
                self.extra_selected.clear();
                if self.project.source_in_use(&id) {
                    self.problem(format!("{id} is still used by a surface or a room view"));
                    return;
                }
                self.edit_named(format!("Delete source {id}"), |p| {
                    p.forget_id(IdKind::Source, &id);
                });
                self.status = format!("Deleted {id}. Ctrl+Z brings it back.");
                self.selection = Selection::None;
            }
            Selection::Output(id) => {
                self.extra_selected.clear();
                let with_it = self.project.surfaces_for_output(&id).len();
                self.status = match with_it {
                    0 => format!("Deleted {id}. Ctrl+Z brings it back."),
                    1 => format!("Deleted {id} and its surface. Ctrl+Z brings them back."),
                    n => format!("Deleted {id} and its {n} surfaces. Ctrl+Z brings them back."),
                };
                // Its walls, and the room sources drawn only for it, go with it.
                self.edit_named(format!("Delete projector {id}"), |p| {
                    p.forget_id(IdKind::Output, &id);
                });
                self.open_outputs.retain(|o| *o != id);
                self.selection = Selection::None;
            }
            Selection::Surface { id, mask: Some(i) } => {
                self.extra_selected.clear();
                if self.refuse_if_locked(&id) {
                    return;
                }
                if let Some(mut masks) = self.project.surface(&id).map(|s| s.masks.clone()) {
                    if i < masks.len() {
                        masks.remove(i);
                        self.set_masks(&id, masks);
                        self.commit();
                        self.status = format!("Deleted cut-out on {id}. Ctrl+Z brings it back.");
                    }
                }
                self.selection = Selection::Surface { id, mask: None };
            }
            Selection::Surface { id, mask: None } => {
                let mut ids = vec![id.clone()];
                for extra in &self.extra_selected {
                    if extra != &id && !ids.contains(extra) {
                        ids.push(extra.clone());
                    }
                }
                if ids.len() == 1 {
                    if self.refuse_if_locked(&id) {
                        return;
                    }
                    self.edit_named(format!("Delete surface {id}"), |p| {
                        remove_surface_filling_parent(p, &id);
                    });
                    self.status = format!("Deleted {id}. Ctrl+Z brings it back.");
                } else {
                    if let Some(locked_id) = ids.iter().find(|sid| self.is_locked(sid)).cloned() {
                        self.refuse_if_locked(&locked_id);
                        return;
                    }
                    let more = ids.len() - 1;
                    let label = format!("Delete {} surfaces", ids.len());
                    self.edit_named(label, |p| {
                        for sid in &ids {
                            remove_surface_filling_parent(p, sid);
                        }
                    });
                    self.status = format!("Deleted {id} and {more} more. Ctrl+Z brings them back.");
                }
                self.extra_selected.clear();
                self.selection = Selection::None;
            }
        }
    }

    /// Adds a rectangular hole mask to a surface and selects it.
    pub fn add_mask(&mut self, surface: &str) {
        if self.refuse_if_locked(surface) {
            return;
        }
        let Some(mut masks) = self.project.surface(surface).map(|s| s.masks.clone()) else {
            return;
        };
        masks.push(Mask {
            points: vec![
                Vec2::new(0.3, 0.3),
                Vec2::new(0.7, 0.3),
                Vec2::new(0.7, 0.7),
                Vec2::new(0.3, 0.7),
            ],
            feather: 0.02,
            subtract: true,
        });
        let index = masks.len() - 1;
        self.set_masks(surface, masks);
        self.commit();
        self.selection = Selection::Surface {
            id: surface.into(),
            mask: Some(index),
        };
    }

    /// Surfaces that count as selected: the primary plus the Shift-selected extras.
    pub fn selected_surfaces(&self) -> Vec<String> {
        let mut ids = self.extra_selected.clone();
        if let Selection::Surface { id, .. } = &self.selection {
            if !ids.contains(id) {
                ids.insert(0, id.clone());
            }
        }
        ids
    }

    /// Selects a surface; with `extend` it joins the current selection instead.
    pub fn select_surface(&mut self, id: &str, extend: bool) {
        if extend {
            if let Selection::Surface { id: current, .. } = &self.selection {
                if current == id {
                    return;
                }
                let current = current.clone();
                if !self.extra_selected.contains(&current) {
                    self.extra_selected.push(current);
                }
            }
            self.extra_selected.retain(|s| s != id);
            self.selection = Selection::Surface {
                id: id.to_string(),
                mask: None,
            };
        } else {
            self.extra_selected.clear();
            self.selection = Selection::Surface {
                id: id.to_string(),
                mask: None,
            };
        }
    }

    /// Duplicates a surface and selects the copy.
    pub fn duplicate_surface(&mut self, id: &str) -> Option<String> {
        if self.show_mode || self.project.surface(id).is_none() {
            return None;
        }
        let mut new_id = None;
        let id = id.to_string();
        self.edit_named(format!("Duplicate {id}"), |p| {
            new_id = p.duplicate_surface(&id);
        });
        if let Some(n) = &new_id {
            self.selection = Selection::Surface {
                id: n.clone(),
                mask: None,
            };
            self.extra_selected.clear();
        }
        new_id
    }

    /// Locks or unlocks a surface.
    pub fn set_locked(&mut self, id: &str, locked: bool) {
        let label = format!("{} {id}", if locked { "Lock" } else { "Unlock" });
        let id = id.to_string();
        self.edit_named(label, |p| {
            if let Some(s) = p.surface_mut(&id) {
                s.locked = locked;
            }
        });
    }

    /// True when the surface exists and is locked.
    pub fn is_locked(&self, id: &str) -> bool {
        self.project.surface(id).is_some_and(|s| s.locked)
    }

    /// Refuses a shape, placement, mask, or delete edit on a locked surface with one status line.
    /// Returns `true` when the surface is locked and the caller must abort the edit.
    pub(super) fn refuse_if_locked(&mut self, id: &str) -> bool {
        if self.is_locked(id) {
            self.status = format!("{id} is locked. Press L to unlock it.");
            true
        } else {
            false
        }
    }

    /// Renames the selected kind of item, keeping the selection on it.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        if self.show_mode {
            return Err("locked in show mode".into());
        }
        let new = new.trim().to_string();
        if new == old {
            return Ok(());
        }
        let before = self.project.clone();
        let result = if self.project.surface(old).is_some() {
            self.project.rename_surface(old, &new)
        } else if self.project.output(old).is_some() {
            self.project.rename_output(old, &new)
        } else if self.project.source(old).is_some() {
            self.project.rename_source(old, &new)
        } else {
            return Err(format!("nothing is called {old:?}"));
        };
        match result {
            Ok(()) => {
                let after = std::mem::replace(&mut self.project, before);
                self.selection = match self.selection.clone() {
                    Selection::Surface { id, mask } if id == old => Selection::Surface {
                        id: new.clone(),
                        mask,
                    },
                    Selection::Output(id) if id == old => Selection::Output(new.clone()),
                    Selection::Source(id) if id == old => Selection::Source(new.clone()),
                    other => other,
                };
                for id in &mut self.extra_selected {
                    if id == old {
                        id.clone_from(&new);
                    }
                }
                for o in &mut self.open_outputs {
                    if *o == old {
                        o.clone_from(&new);
                    }
                }
                self.edit_named(format!("Rename {old} to {new}"), move |p| *p = after);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Moves a surface one step up (`+1`) or down (`-1`) in draw order among its output's
    /// surfaces, renumbering `z` so the order is unambiguous.
    pub fn move_surface(&mut self, id: &str, delta: i32) {
        let Some(output) = self.project.surface(id).map(|s| s.output.clone()) else {
            return;
        };
        let mut ordered: Vec<String> = self
            .project
            .surfaces_for_output(&output)
            .iter()
            .map(|s| s.id.clone())
            .collect();
        let Some(i) = ordered.iter().position(|s| s == id) else {
            return;
        };
        let j = (i as i32 + delta).clamp(0, ordered.len() as i32 - 1) as usize;
        if i == j {
            return;
        }
        let moved = ordered.remove(i);
        ordered.insert(j, moved);
        self.edit_named(format!("Reorder {id}"), |p| {
            for (z, sid) in ordered.iter().enumerate() {
                if let Some(s) = p.surface_mut(sid) {
                    s.z = z as i32;
                }
            }
        });
    }

    /// Sends a surface to the top or bottom of its output's stack.
    pub fn send_surface(&mut self, id: &str, to_front: bool) {
        let n = self.project.surfaces.len() as i32;
        self.move_surface(id, if to_front { n } else { -n });
    }

    /// Computes the aligned warp for `surface` under `op`.
    pub(super) fn aligned_warp(&self, surface: &Surface, op: AlignOp) -> Option<WarpKind> {
        let output = self.project.output(&surface.output)?;
        let output_aspect = f64::from(output.width.max(1)) / f64::from(output.height.max(1));
        Some(match op {
            AlignOp::FlipHorizontal => surface.warp.flip_horizontal(),
            AlignOp::FlipVertical => surface.warp.flip_vertical(),
            AlignOp::RotateQuarter => surface.warp.rotate_quarter(output_aspect),
            AlignOp::FitOutput => WarpKind::default(),
            AlignOp::Centre => surface.warp.centred(),
            AlignOp::MatchSourceAspect => {
                let source_aspect = self
                    .sources
                    .frame(&surface.source)
                    .map_or(output_aspect, |f| {
                        f64::from(f.width.max(1)) / f64::from(f.height.max(1))
                    });
                let crop_aspect =
                    source_aspect * surface.crop.w.max(1e-6) / surface.crop.h.max(1e-6);
                WarpKind::fit_aspect(crop_aspect, output_aspect)
            }
        })
    }

    /// Applies an Align operation to a surface's warp.
    pub fn align(&mut self, id: &str, op: AlignOp) -> bool {
        let Some(surface) = self.project.surface(id).cloned() else {
            return false;
        };
        let Some(warp) = self.aligned_warp(&surface, op) else {
            return false;
        };
        let ok = self.set_warp(id, warp);
        self.commit();
        ok
    }

    /// Inserts or replaces an audience viewpoint (`Project::viewpoints`) in one undo step.
    pub fn upsert_viewpoint(&mut self, vp: lumap_core::illusion::IllusionViewpoint) {
        let label = format!("Save viewpoint {}", vp.id);
        self.edit_named(label, move |p| {
            if let Some(slot) = p.viewpoints.iter_mut().find(|v| v.id == vp.id) {
                *slot = vp;
            } else {
                p.viewpoints.push(vp);
            }
        });
    }

    /// Removes an audience viewpoint by id in one undo step when present.
    pub fn remove_viewpoint(&mut self, id: &str) {
        if !self.project.viewpoints.iter().any(|v| v.id == id) {
            return;
        }
        let target = id.to_string();
        self.edit_named(format!("Remove viewpoint {target}"), move |p| {
            p.forget_id(IdKind::Viewpoint, &target);
        });
    }

    /// Converts a surface whose source is `SourceKind::RoomView { content }` back to the inner
    /// content source with an independent Quad warp (unlocking corner editing) in one undo step.
    pub fn convert_room_view_surface_to_quad(&mut self, surface_id: &str) -> bool {
        let Some(src_id) = self.project.surface(surface_id).map(|s| s.source.clone()) else {
            return false;
        };
        let Some(SourceKind::RoomView { content }) = self.project.source(&src_id).map(|s| &s.kind)
        else {
            return false;
        };
        let inner = content.clone();
        let target = surface_id.to_string();
        self.edit_named(format!("Convert {target} to Quad"), move |p| {
            p.put_on(&target, &inner);
            if let Some(s) = p.surface_mut(&target) {
                if let WarpKind::Bezier(b) = &s.warp {
                    s.warp = WarpKind::Quad(b.outer_quad());
                }
            }
        })
    }

    /// Clones `surface_id`'s source into a unique copy in one undo step so parameter edits no
    /// longer affect sibling surfaces that shared it. Returns the new source id.
    pub fn make_surface_source_unique(&mut self, surface_id: &str) -> Option<String> {
        if self.show_mode {
            return None;
        }
        let old_id = self.project.surface(surface_id)?.source.clone();
        let kind = self.project.source(&old_id)?.kind.clone();
        let mut new_id = String::new();
        let sid = surface_id.to_string();
        let ok = self.edit_named(format!("Make {surface_id} content unique"), |p| {
            let fresh = p.fresh_id(&old_id);
            new_id.clone_from(&fresh);
            p.sources.push(Source {
                id: fresh.clone(),
                kind,
            });
            if let Some(s) = p.surface_mut(&sid) {
                s.source = fresh;
            }
        });
        if !ok || new_id.is_empty() {
            return None;
        }
        self.reload_sources();
        self.status = format!("{surface_id} now uses its own source {new_id}");
        Some(new_id)
    }
}

#[cfg(test)]
#[path = "rename_extra_tests.rs"]
#[allow(clippy::unwrap_used)]
mod rename_extra_tests;

/// Deletes `sid`, removing any linked cutout holes from its parent walls first so keyboard,
/// context-menu, and bulk Delete all fill the wall back in inside the same undo step.
fn remove_surface_filling_parent(p: &mut lumap_core::Project, sid: &str) {
    if let Some(child_corners) = p.surface(sid).and_then(crate::outline_surface::lit_outline) {
        for (parent_id, entries) in p.all_cut_by() {
            if !entries.iter().any(|e| e.child == sid) {
                continue;
            }
            let Some(hole) = p.surface(&parent_id).and_then(|parent| {
                crate::outline_surface::cutout_in_surface(parent, &child_corners)
            }) else {
                continue;
            };
            if let Some(parent) = p.surface_mut(&parent_id) {
                parent.masks.retain(|m| {
                    !(m.subtract
                        && m.points.len() == hole.points.len()
                        && m.points
                            .iter()
                            .zip(&hole.points)
                            .all(|(a, b)| a.distance(*b) < 1e-5))
                });
            }
        }
    }
    p.forget_id(IdKind::Surface, sid);
    p.prune_cut_by();
}

#[cfg(test)]
#[path = "delete_extra_tests.rs"]
#[allow(clippy::unwrap_used)]
mod delete_extra_tests;

#[cfg(test)]
#[path = "delete_typed_tests.rs"]
#[allow(clippy::unwrap_used)]
mod delete_typed_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod delete_shown_tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn delete_selection_never_removes_unshown_extra_surfaces() {
        // Nothing shown as selected + stale extra_selected -> deletes nothing.
        let mut ed = Editor::new(demo_project(), None);
        let count_before = ed.project.surfaces.len();
        ed.selection = Selection::None;
        ed.extra_selected = vec!["logo".into()];
        ed.delete_selection();
        assert_eq!(ed.project.surfaces.len(), count_before);
        assert!(ed.extra_selected.is_empty());

        // Cut-out selected + stale extra_selected -> deletes ONLY the cut-out.
        let masks_before = ed.project.surface("logo").unwrap().masks.len();
        ed.add_mask("logo");
        assert_eq!(
            ed.project.surface("logo").unwrap().masks.len(),
            masks_before + 1
        );
        ed.extra_selected = vec!["wall-left".into()];
        ed.delete_selection();
        assert!(ed.project.surface("wall-left").is_some());
        assert_eq!(
            ed.project.surface("logo").unwrap().masks.len(),
            masks_before
        );
        assert_eq!(ed.status, "Deleted cut-out on logo. Ctrl+Z brings it back.");

        // Output selected + stale extra_selected -> deletes output, not extra surface first.
        ed.selection = Selection::Output("left".into());
        ed.extra_selected = vec!["logo".into()];
        ed.delete_selection();
        assert!(ed.project.output("left").is_none());
        assert!(ed.project.surface("logo").is_some());
        assert!(ed.status.contains("Ctrl+Z brings"));
    }

    #[test]
    fn delete_selection_status_names_what_went_and_refuses_projector_during_show() {
        let mut ed = Editor::new(demo_project(), None);
        ed.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        ed.extra_selected = vec!["wall-left".into()];
        ed.delete_selection();
        assert_eq!(
            ed.status,
            "Deleted logo and 1 more. Ctrl+Z brings them back."
        );
        assert!(ed.undo());

        ed.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        ed.delete_selection();
        assert_eq!(ed.status, "Deleted logo. Ctrl+Z brings it back.");
        assert!(ed.undo());

        ed.enter_show_mode();
        ed.selection = Selection::Output("left".into());
        ed.delete_selection();
        assert_eq!(ed.status, "Not during a show. Leave show mode first.");
        assert!(ed.project.output("left").is_some());
    }

    #[test]
    fn locked_surface_refuses_geometry_and_delete_but_allows_live_values() {
        let mut ed = Editor::new(demo_project(), None);
        let before = ed.project.surface("wall-left").unwrap().warp.clone();
        let want_msg = "wall-left is locked. Press L to unlock it.";
        ed.set_locked("wall-left", true);

        // Fill the whole picture / set_warp
        assert!(!ed.set_warp("wall-left", WarpKind::default()));
        assert_eq!(ed.status, want_msg);
        assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);

        // Every Align choice
        for op in [
            AlignOp::FlipHorizontal,
            AlignOp::FlipVertical,
            AlignOp::RotateQuarter,
            AlignOp::FitOutput,
            AlignOp::Centre,
            AlignOp::MatchSourceAspect,
        ] {
            ed.status.clear();
            assert!(!ed.align("wall-left", op), "{op:?}");
            assert_eq!(ed.status, want_msg, "{op:?}");
            assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);
        }

        // Precise corner parameter patch
        ed.status.clear();
        assert!(!ed.set_param("/surface/wall-left/corner/0/x", ParamValue::Number(0.42)));
        assert_eq!(ed.status, want_msg);
        assert_eq!(ed.project.surface("wall-left").unwrap().warp, before);

        // Mask edit & add
        ed.status.clear();
        assert!(!ed.set_masks("wall-left", Vec::new()));
        assert_eq!(ed.status, want_msg);
        ed.status.clear();
        ed.add_mask("wall-left");
        assert_eq!(ed.status, want_msg);
        assert!(ed.project.surface("wall-left").unwrap().masks.is_empty());

        // Delete single and multi-select containing a locked surface
        ed.selection = Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        };
        ed.status.clear();
        ed.delete_selection();
        assert_eq!(ed.status, want_msg);
        assert!(ed.project.surface("wall-left").is_some());

        // Scan leveling & edge snap refuse with the same status line
        ed.status.clear();
        assert_eq!(ed.make_surface_level("wall-left").unwrap_err(), want_msg);
        ed.status.clear();
        assert_eq!(
            ed.snap_surface_to_edges("wall-left", None).unwrap_err(),
            want_msg
        );

        // Live values (opacity, visible, level) still work on a locked surface.
        assert!(ed.set_param("/surface/wall-left/opacity", ParamValue::Number(0.5)));
        assert!(ed.set_param("/surface/wall-left/visible", ParamValue::Bool(false)));
        assert!(ed.set_param("/surface/wall-left/level", ParamValue::Number(0.75)));
        let s = ed.project.surface("wall-left").unwrap();
        assert_eq!((s.opacity, s.visible, s.level), (0.5, false, 0.75));
    }

    #[test]
    fn delete_selection_fills_parent_wall_cutouts_and_undo_restores() {
        let mut p = demo_project();
        p.surfaces.clear();
        let mut ed = Editor::new(p, None);
        ed.scans.put(crate::scan::map_room::scan_of(
            "left",
            &[
                ("Wall", [10.0, 10.0, 300.0, 160.0]),
                ("Panel", [40.0, 40.0, 60.0, 80.0]),
                ("Box TV", [180.0, 40.0, 80.0, 50.0]),
            ],
        ));
        crate::scan::map_room::map_room(
            &mut ed,
            crate::scan::map_room::Ask {
                projector: None,
                leave_out: &[],
                guard: true,
            },
        )
        .unwrap();
        let holes = |e: &Editor| {
            e.project
                .surface("wall")
                .unwrap()
                .masks
                .iter()
                .filter(|m| m.subtract)
                .count()
        };
        assert_eq!(holes(&ed), 2);

        // Single delete fills the wall back in and Undo restores both.
        ed.selection = Selection::Surface {
            id: "panel".into(),
            mask: None,
        };
        ed.extra_selected.clear();
        ed.delete_selection();
        assert!(ed.project.surface("panel").is_none());
        assert_eq!(holes(&ed), 1);
        assert_eq!(ed.project.cut_by_of("wall").len(), 1);
        assert!(ed.undo());
        assert!(ed.project.surface("panel").is_some());
        assert_eq!(holes(&ed), 2);

        // Bulk delete of both children fills the wall back in completely.
        ed.selection = Selection::Surface {
            id: "panel".into(),
            mask: None,
        };
        ed.extra_selected = vec!["box-tv".into()];
        ed.delete_selection();
        assert!(ed.project.surface("panel").is_none());
        assert!(ed.project.surface("box-tv").is_none());
        assert_eq!(holes(&ed), 0);
        assert!(ed.project.cut_by_of("wall").is_empty());
        assert!(ed.undo());
        assert_eq!(holes(&ed), 2);
    }
}
