//! Edits to outputs, surfaces, sources and masks.

use super::{source_kind_for, AlignOp, Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::params::ParamValue;
use lumap_core::project::{Crop, Output, Overlay, Source, SourceKind, Surface, TestPattern};
use lumap_core::warp::{Quad, WarpKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

impl Editor {
    /// Sets or clears the calibration overlay of an output.
    pub fn set_overlay(&mut self, id: &str, overlay: Option<Overlay>) -> bool {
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
            self.add_source(SourceKind::TestPattern {
                pattern: TestPattern::Grid,
            });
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
            p.surfaces.push(Surface {
                id: new_id,
                output,
                source,
                z: p.surfaces.len() as i32,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: Crop::default(),
                warp,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
            });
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

    /// Creates a surface snapped to a scanned physical room feature and lights it with white
    /// light in a single undo step. Returns the new surface id.
    pub fn put_light_on_feature(
        &mut self,
        output: &str,
        feat_id: &str,
        corners: [[f64; 2]; 4],
    ) -> Result<String, String> {
        if self.project.output(output).is_none() {
            return Err(format!("No projector {output}."));
        }
        if self.show_mode && !self.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to add a surface."
                    .into(),
            );
        }
        if corners.iter().flatten().any(|v| !v.is_finite()) {
            return Err("corners must be finite numbers".into());
        }
        let base = if lumap_core::project::is_valid_id(feat_id.trim()) {
            feat_id.trim()
        } else {
            "feature"
        };
        let warp = WarpKind::Quad(Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y)),
        });
        let id = self.fresh_id(base);
        let new_id = id.clone();
        let output = output.to_string();
        let mut added_source = false;
        let ok = self.edit_even_live(true, |p| {
            let white_kind = SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            };
            let white_id = if let Some(s) = p.sources.iter().find(|s| s.kind == white_kind) {
                s.id.clone()
            } else {
                let sid = p.fresh_id(white_kind.label());
                p.sources.push(Source {
                    id: sid.clone(),
                    kind: white_kind,
                });
                added_source = true;
                sid
            };
            p.surfaces.push(Surface {
                id: new_id,
                output,
                source: white_id,
                z: p.surfaces.len() as i32,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: Crop::default(),
                warp,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
            });
        });
        if !ok {
            return Err("The surface could not be added.".into());
        }
        self.history.name_top(format!("Put light on {id}"));
        if added_source {
            self.open_new_sources();
        }
        self.selection = Selection::Surface {
            id: id.clone(),
            mask: None,
        };
        self.extra_selected.clear();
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
            p.surfaces.push(Surface {
                id: new_id,
                output,
                source,
                z: p.surfaces.len() as i32,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: Crop::default(),
                warp,
                masks,
                locked: false,
                face_anchor: None,
            });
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

    /// Removes whatever is selected (a mask, a surface or an output with its surfaces),
    /// plus every extra Shift-selected surface.
    pub fn delete_selection(&mut self) {
        // Show mode locks the project; without this a deleted output's window would still
        // close (the edit is refused, the window list is not).
        if self.show_mode {
            return;
        }
        if !self.extra_selected.is_empty() {
            let mut ids = self.extra_selected.clone();
            if let Selection::Surface { id, mask: None } = &self.selection {
                ids.push(id.clone());
            }
            self.edit_named(format!("Delete {} surfaces", ids.len()), |p| {
                p.surfaces.retain(|s| !ids.contains(&s.id));
            });
            self.extra_selected.clear();
            if matches!(&self.selection, Selection::Surface { mask: None, .. }) {
                self.selection = Selection::None;
            }
            return;
        }
        match self.selection.clone() {
            Selection::None => {}
            Selection::Source(id) => {
                if self.project.source_in_use(&id) {
                    self.status = format!("{id} is still used by a surface or a room view");
                    return;
                }
                self.edit_named(format!("Delete source {id}"), |p| {
                    p.sources.retain(|s| s.id != id);
                });
                self.selection = Selection::None;
            }
            Selection::Output(id) => {
                self.edit_named(format!("Delete projector {id}"), |p| {
                    p.outputs.retain(|o| o.id != id);
                    p.surfaces.retain(|s| s.output != id);
                });
                self.open_outputs.retain(|o| *o != id);
                self.selection = Selection::None;
            }
            Selection::Surface { id, mask: Some(i) } => {
                if let Some(mut masks) = self.project.surface(&id).map(|s| s.masks.clone()) {
                    if i < masks.len() {
                        masks.remove(i);
                        self.set_masks(&id, masks);
                        self.commit();
                    }
                }
                self.selection = Selection::Surface { id, mask: None };
            }
            Selection::Surface { id, mask: None } => {
                self.edit_named(format!("Delete surface {id}"), |p| {
                    p.surfaces.retain(|s| s.id != id);
                });
                self.selection = Selection::None;
            }
        }
    }

    /// Adds a rectangular hole mask to a surface and selects it.
    pub fn add_mask(&mut self, surface: &str) {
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
            new_id = p.duplicate_surface(&id)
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

    /// Applies an Align operation to a surface's warp.
    pub fn align(&mut self, id: &str, op: AlignOp) -> bool {
        let Some(surface) = self.project.surface(id).cloned() else {
            return false;
        };
        let Some(output) = self.project.output(&surface.output) else {
            return false;
        };
        let output_aspect = f64::from(output.width.max(1)) / f64::from(output.height.max(1));
        let warp = match op {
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
        };
        let ok = self.set_warp(id, warp);
        self.commit();
        ok
    }

    /// Snaps a quad surface's four sides onto the strongest edges seen in its projector's scan.
    pub fn snap_surface_to_edges(&mut self, id: &str, reach: f64) -> Result<[[f64; 2]; 4], String> {
        if self.show_mode {
            return Err("Leave show mode to change the surfaces.".into());
        }
        let surface = self
            .project
            .surface(id)
            .cloned()
            .ok_or_else(|| format!("No surface {id}."))?;
        let scan = self
            .scans
            .get(&surface.output)
            .ok_or_else(|| format!("{} has no room scan yet.", surface.output))?;
        let corners = crate::editor::scan::surface::snap_surface_to_edges(&scan, &surface, reach)
            .ok_or_else(|| format!("No strong edges found near {id}."))?;
        let quad = Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y)),
        };
        let target = id.to_string();
        self.edit(move |p| {
            if let Some(s) = p.surface_mut(&target) {
                s.warp = WarpKind::Quad(quad);
            }
        });
        self.history.name_top(format!("Snap {id} to edges"));
        self.status = format!("Snapped {id} to scanned edges");
        Ok(corners)
    }

    /// Squares a quad surface to real horizontal and vertical on the wall from its projector's scan.
    pub fn make_surface_level(&mut self, id: &str) -> Result<[[f64; 2]; 4], String> {
        if self.show_mode {
            return Err("Leave show mode to change the surfaces.".into());
        }
        let surface = self
            .project
            .surface(id)
            .cloned()
            .ok_or_else(|| format!("No surface {id}."))?;
        let scan = self
            .scans
            .get(&surface.output)
            .ok_or_else(|| format!("{} has no room scan yet.", surface.output))?;
        let corners = crate::editor::scan::surface::level_surface_on_wall(&scan, &surface)
            .ok_or_else(|| format!("Scan cannot level {id} on {}.", surface.output))?;
        let quad = Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y)),
        };
        let target = id.to_string();
        self.edit(move |p| {
            if let Some(s) = p.surface_mut(&target) {
                s.warp = WarpKind::Quad(quad);
            }
        });
        self.history.name_top(format!("Make {id} level"));
        self.status = format!("Levelled {id} on wall");
        Ok(corners)
    }

    /// Flashes every output's identity for three seconds.
    pub fn identify(&mut self, now: Instant) {
        self.identify_until = Some(now + Duration::from_secs(3));
    }

    /// True while an identify flash is running (and clears it once it has expired).
    pub fn identify_active(&mut self, now: Instant) -> bool {
        match self.identify_until {
            Some(t) if now < t => true,
            Some(_) => {
                self.identify_until = None;
                false
            }
            None => false,
        }
    }

    /// Puts a projector on a display (full size, at the display's origin), or back to a
    /// floating window with `None`.
    pub fn place_output(&mut self, id: &str, monitor: Option<&super::super::MonitorInfo>) {
        let label = format!("Place projector {id}");
        let id = id.to_string();
        let target = monitor.map(|m| {
            (
                lumap_core::project::Placement {
                    monitor: m.name.clone(),
                    x: m.x,
                    y: m.y,
                },
                m.width,
                m.height,
            )
        });
        self.edit_named(label, move |p| {
            if let Some(o) = p.output_mut(&id) {
                match target {
                    Some((placement, w, h)) => {
                        o.placement = Some(placement);
                        o.width = w;
                        o.height = h;
                    }
                    None => o.placement = None,
                }
            }
        });
    }

    /// Puts each projector that is on in show mode but has no connected display onto a free
    /// display, avoiding `editor_monitor` when known (else avoiding display 0).
    pub fn place_on_free_displays_excluding(
        &mut self,
        monitors: &[super::super::MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> usize {
        let unplaced = self.unplaced_projectors(monitors);
        let free: Vec<super::super::MonitorInfo> = self
            .free_displays_excluding(monitors, editor_monitor)
            .into_iter()
            .cloned()
            .collect();
        let mut placed = 0;
        for (id, monitor) in unplaced.iter().zip(free) {
            self.place_output(id, Some(&monitor));
            placed += 1;
        }
        placed
    }

    /// Puts each projector that is on in show mode but has no connected display onto a free
    /// display (see [`Editor::free_displays`]). Returns how many it placed.
    pub fn place_on_free_displays(&mut self, monitors: &[super::super::MonitorInfo]) -> usize {
        self.place_on_free_displays_excluding(monitors, None)
    }

    /// Creates one full-size, placed output per monitor (skipping `editor_monitor`, or display 0
    /// if unknown, when `skip_editor` and more than one display exists), each with a grid surface
    /// in a single undo step.
    pub fn create_outputs_for_monitors_excluding(
        &mut self,
        monitors: &[super::super::MonitorInfo],
        editor_monitor: Option<&str>,
        skip_editor: bool,
    ) -> Vec<String> {
        let mut ids = Vec::new();
        let skip_idx = (skip_editor && monitors.len() > 1).then(|| {
            editor_monitor
                .and_then(|name| monitors.iter().position(|m| m.name == name))
                .unwrap_or(0)
        });
        let chosen: Vec<(String, i32, i32, u32, u32)> = monitors
            .iter()
            .enumerate()
            .filter(|&(i, _)| Some(i) != skip_idx)
            .map(|(_, m)| (m.name.clone(), m.x, m.y, m.width, m.height))
            .collect();
        if chosen.is_empty() {
            return ids;
        }
        let ok = self.edit_named("Set up projectors", |p| {
            if p.sources.is_empty() {
                let kind = SourceKind::TestPattern {
                    pattern: TestPattern::Grid,
                };
                let sid = p.fresh_id(kind.label());
                p.sources.push(Source { id: sid, kind });
            }
            let source = p.sources[0].id.clone();
            for (i, (name, x, y, w, h)) in chosen.into_iter().enumerate() {
                let id = p.fresh_id(&format!("projector-{}", i + 1));
                let surface_id = p.fresh_id(&format!("{id}-surface"));
                p.outputs.push(Output {
                    id: id.clone(),
                    width: w.max(1),
                    height: h.max(1),
                    enabled: true,
                    blend: lumap_core::blend::EdgeBlend::none(),
                    color: lumap_core::project::ColorAdjust::default(),
                    placement: Some(lumap_core::project::Placement {
                        monitor: name,
                        x,
                        y,
                    }),
                    overlay: None,
                    scan: None,
                });
                p.surfaces.push(Surface {
                    id: surface_id,
                    output: id.clone(),
                    source: source.clone(),
                    z: 0,
                    visible: true,
                    opacity: 1.0,
                    level: 1.0,
                    source_quad: None,
                    pins: Vec::new(),
                    blend_mode: lumap_core::project::BlendMode::Normal,
                    crop: Crop::default(),
                    warp: WarpKind::default(),
                    masks: Vec::new(),
                    locked: false,
                    face_anchor: None,
                });
                ids.push(id);
            }
        });
        if !ok {
            return Vec::new();
        }
        self.open_outputs.extend(ids.iter().cloned());
        if let Some(first) = ids.first() {
            self.selection = Selection::Output(first.clone());
        }
        ids
    }

    /// Creates one full-size, placed output per monitor (skipping the first when
    /// `skip_primary`), each with a grid surface. Returns the new output ids.
    pub fn create_outputs_for_monitors(
        &mut self,
        monitors: &[super::super::MonitorInfo],
        skip_primary: bool,
    ) -> Vec<String> {
        self.create_outputs_for_monitors_excluding(monitors, None, skip_primary)
    }

    /// Adds sources for dropped or picked files in one atomic undo step. Images become image
    /// sources; a surface is added for each on the selected output (or the first output). Returns
    /// how many were added.
    pub fn add_files(&mut self, paths: &[PathBuf]) -> usize {
        let target = match &self.selection {
            Selection::Output(id) => Some(id.clone()),
            Selection::Surface { id, .. } => self.project.surface(id).map(|s| s.output.clone()),
            Selection::None | Selection::Source(_) => {
                self.project.outputs.first().map(|o| o.id.clone())
            }
        };
        let mut prepared = Vec::new();
        for path in paths {
            let Some(kind) = source_kind_for(path) else {
                self.status = format!("{}: unsupported file type", path.display());
                continue;
            };
            let stem = path
                .file_stem()
                .map_or_else(|| "file".into(), |s| s.to_string_lossy().into_owned());
            let relative = self.relative_path(path);
            let kind = match kind {
                SourceKind::Image { .. } => SourceKind::Image { path: relative },
                SourceKind::Video { playback, .. } => SourceKind::Video {
                    path: relative,
                    playback,
                },
                SourceKind::Sequence { fps, playback, .. } => SourceKind::Sequence {
                    path: relative,
                    fps,
                    playback,
                },
                other => other,
            };
            prepared.push((stem, kind));
        }
        if prepared.is_empty() {
            return 0;
        }
        let added = prepared.len();
        let mut last_sid = None;
        let ok = self.edit_named(format!("Add {added} file(s)"), |p| {
            for (stem, kind) in prepared {
                let id = p.fresh_id(&stem);
                p.sources.push(Source {
                    id: id.clone(),
                    kind,
                });
                if let Some(output) = &target {
                    let sid = p.fresh_id(&format!("{id}-surface"));
                    let z = p.surfaces_for_output(output).len() as i32;
                    p.surfaces.push(Surface {
                        id: sid.clone(),
                        output: output.clone(),
                        source: id,
                        z,
                        visible: true,
                        opacity: 1.0,
                        level: 1.0,
                        source_quad: None,
                        pins: Vec::new(),
                        blend_mode: lumap_core::project::BlendMode::Normal,
                        crop: Crop::default(),
                        warp: WarpKind::default(),
                        masks: Vec::new(),
                        locked: false,
                        face_anchor: None,
                    });
                    last_sid = Some(sid);
                }
            }
        });
        if !ok {
            return 0;
        }
        if let Some(sid) = last_sid {
            self.selection = Selection::Surface {
                id: sid,
                mask: None,
            };
        }
        self.status = format!("Added {added} to the show");
        added
    }

    /// Path to store in the project: relative to the project folder when possible.
    pub fn relative_path(&self, path: &Path) -> String {
        let base = self.base_dir();
        let base = std::fs::canonicalize(&base).unwrap_or(base);
        let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        full.strip_prefix(&base)
            .unwrap_or(&full)
            .to_string_lossy()
            .into_owned()
    }
}
