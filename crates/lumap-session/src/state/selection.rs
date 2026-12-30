//! Multi-surface selection (`SelectionSet`), group transforms, and mask vertex editing.

use super::{AlignOp, Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::project::Project;
use lumap_core::undo::Command;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;

/// Ordered view over the active surface selection (`primary` + `extra_selected`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionSet {
    ids: Vec<String>,
}

impl SelectionSet {
    /// Primary selected surface id, if any.
    #[must_use]
    pub fn primary(&self) -> Option<&str> {
        self.ids.first().map(String::as_str)
    }

    /// All selected surface ids, primary first.
    #[must_use]
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Number of selected surfaces.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// True when no surfaces are selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// True when `id` is part of the selection.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.ids.iter().any(|s| s == id)
    }

    /// True when two or more surfaces are selected.
    #[must_use]
    pub fn is_multi(&self) -> bool {
        self.ids.len() > 1
    }
}

/// Coalescing command that translates multiple surface warps together in one undo step.
#[derive(Debug, Clone)]
struct ShiftSurfaces {
    key: String,
    before: Vec<(String, WarpKind)>,
    after: Vec<(String, WarpKind)>,
}

impl ShiftSurfaces {
    fn apply_warps(p: &mut Project, warps: &[(String, WarpKind)]) {
        let moved: std::collections::HashSet<&str> =
            warps.iter().map(|(id, _)| id.as_str()).collect();
        let before: Vec<(&str, Vec<Vec2>)> = warps
            .iter()
            .filter_map(|(id, _)| {
                let s = p.surface(id)?;
                let outline = crate::scan::map_room::cutouts::visible_outline(s)?;
                Some((id.as_str(), outline))
            })
            .collect();
        for (id, warp) in warps {
            if let Some(s) = p.surface_mut(id) {
                s.warp.clone_from(warp);
            }
        }
        for (id, old) in before {
            let parent_moved = p
                .all_cut_by()
                .iter()
                .any(|(pid, es)| moved.contains(pid.as_str()) && es.iter().any(|e| e.child == id));
            if !parent_moved {
                crate::scan::map_room::cutouts::sync_parent_cutouts(p, id, &old);
            }
        }
    }
}

impl Command<Project> for ShiftSurfaces {
    fn apply(&self, p: &mut Project) {
        Self::apply_warps(p, &self.after);
    }

    fn revert(&self, p: &mut Project) {
        Self::apply_warps(p, &self.before);
    }

    fn coalesce_key(&self) -> Option<String> {
        Some(self.key.clone())
    }

    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.key == self.key => {
                self.after.clone_from(&l.after);
                true
            }
            _ => false,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Returns the unified [`SelectionSet`] view across `selection` and `extra_selected`.
    #[must_use]
    pub fn selection_set(&self) -> SelectionSet {
        SelectionSet {
            ids: self.selected_surfaces(),
        }
    }

    /// `Ctrl/Cmd+click` toggle: removes `id` if already selected (promoting an extra surface
    /// to primary when removing the current primary), or adds `id` as the new primary.
    pub fn toggle_surface_selection(&mut self, id: &str) {
        if self.project.surface(id).is_none() {
            return;
        }
        if matches!(&self.selection, Selection::Surface { id: cur, .. } if cur == id) {
            if let Some(next_primary) = self.extra_selected.first().cloned() {
                self.extra_selected.remove(0);
                self.selection = Selection::Surface {
                    id: next_primary,
                    mask: None,
                };
            } else {
                self.selection = Selection::None;
                self.extra_selected.clear();
            }
            return;
        }
        if self.extra_selected.iter().any(|s| s == id) {
            self.extra_selected.retain(|s| s != id);
            return;
        }
        self.select_surface(id, true);
    }

    /// `Shift+click` range selection along `output`'s draw order from the current primary to `to_id`.
    pub fn select_surface_range(&mut self, output: &str, to_id: &str) {
        let ordered: Vec<String> = self
            .project
            .surfaces_for_output(output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let Some(end_idx) = ordered.iter().position(|s| s == to_id) else {
            return;
        };
        let start_idx = match &self.selection {
            Selection::Surface { id, .. } => {
                ordered.iter().position(|s| s == id).unwrap_or(end_idx)
            }
            _ => end_idx,
        };
        let (lo, hi) = if start_idx <= end_idx {
            (start_idx, end_idx)
        } else {
            (end_idx, start_idx)
        };
        let mut range: Vec<String> = ordered[lo..=hi]
            .iter()
            .filter(|id| *id != to_id)
            .cloned()
            .collect();
        range.reverse();
        self.extra_selected = range;
        self.selection = Selection::Surface {
            id: to_id.to_string(),
            mask: None,
        };
    }

    /// Selects all visible surfaces on `output`, making the topmost one primary.
    pub fn select_all_on_output(&mut self, output: &str) {
        let mut visible: Vec<String> = self
            .project
            .surfaces_for_output(output)
            .into_iter()
            .filter(|s| s.visible)
            .map(|s| s.id.clone())
            .collect();
        let Some(primary) = visible.pop() else {
            return;
        };
        visible.reverse();
        self.extra_selected = visible;
        self.selection = Selection::Surface {
            id: primary,
            mask: None,
        };
    }

    /// Replaces or extends the active selection with `ids` (filtered to existing visible surfaces).
    pub fn set_selected_surfaces(&mut self, ids: Vec<String>, extend: bool) {
        let mut combined = if extend {
            self.selected_surfaces()
        } else {
            Vec::new()
        };
        for id in ids {
            if self.project.surface(&id).is_some_and(|s| s.visible) && !combined.contains(&id) {
                combined.push(id);
            }
        }
        if combined.is_empty() {
            if !extend {
                self.selection = Selection::None;
                self.extra_selected.clear();
            }
            return;
        }
        let primary = combined.remove(0);
        self.extra_selected = combined;
        self.selection = Selection::Surface {
            id: primary,
            mask: None,
        };
    }

    /// Translates all unlocked selected surfaces by `delta`, coalescing drags/nudges until commit.
    pub fn translate_selected_surfaces(&mut self, delta: Vec2) -> bool {
        if self.show_mode || (delta.x == 0.0 && delta.y == 0.0) {
            return false;
        }
        let ids = self.selected_surfaces();
        let mut before = Vec::new();
        let mut after = Vec::new();
        let mut first_locked: Option<String> = None;
        for id in ids {
            let Some(surface) = self.project.surface(&id) else {
                continue;
            };
            if surface.locked {
                if first_locked.is_none() {
                    first_locked = Some(id);
                }
                continue;
            }
            before.push((id.clone(), surface.warp.clone()));
            after.push((id, surface.warp.map_points(|p| p + delta)));
        }
        if before.is_empty() {
            if let Some(locked_id) = first_locked {
                self.refuse_edit_if_locked(
                    &locked_id,
                    lumap_core::lock_guard::SurfaceEdit::ArrowNudge,
                );
            }
            return false;
        }
        let key_ids: Vec<&str> = before.iter().map(|(id, _)| id.as_str()).collect();
        let key = format!("shift-surfaces:{}", key_ids.join(","));
        let label = if before.len() == 1 {
            format!("Move {}", before[0].0)
        } else {
            format!("Move {} surfaces", before.len())
        };
        self.history.push_named(
            &mut self.project,
            label,
            Box::new(ShiftSurfaces { key, before, after }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Duplicates all selected surfaces in one undo step and selects the copies.
    pub fn duplicate_selected_surfaces(&mut self) -> Vec<String> {
        let ids = self.selected_surfaces();
        if self.show_mode || ids.is_empty() {
            return Vec::new();
        }
        let mut copies = Vec::new();
        let ok = self.edit_named(
            format!(
                "Duplicate {surfaces}",
                surfaces = count(ids.len(), "surface")
            ),
            |p| {
                for id in &ids {
                    if let Some(new_id) = p.duplicate_surface(id) {
                        copies.push(new_id);
                    }
                }
            },
        );
        if !ok || copies.is_empty() {
            return Vec::new();
        }
        let primary = copies[0].clone();
        self.extra_selected = copies[1..].to_vec();
        self.selection = Selection::Surface {
            id: primary,
            mask: None,
        };
        copies
    }

    /// Applies `op` to every unlocked selected surface in one undo step.
    pub fn align_selected(&mut self, op: AlignOp) -> bool {
        if self.show_mode {
            return false;
        }
        let ids = self.selected_surfaces();
        let mut updates = Vec::new();
        let mut first_locked: Option<String> = None;
        for id in &ids {
            let Some(surface) = self.project.surface(id) else {
                continue;
            };
            if surface.locked {
                if first_locked.is_none() {
                    first_locked = Some(id.clone());
                }
                continue;
            }
            if let Some(warp) = self.aligned_warp(surface, op) {
                updates.push((id.clone(), warp));
            }
        }
        if updates.is_empty() {
            if let Some(locked_id) = first_locked {
                self.refuse_edit_if_locked(&locked_id, lumap_core::lock_guard::SurfaceEdit::Align);
            }
            return false;
        }
        self.edit_named(
            format!(
                "Align {surfaces}",
                surfaces = count(updates.len(), "surface")
            ),
            |p| {
                for (id, warp) in updates {
                    if let Some(s) = p.surface_mut(&id) {
                        s.warp = warp;
                    }
                }
            },
        )
    }

    /// Sets visibility on every selected surface in one undo step.
    pub fn set_selected_visible(&mut self, visible: bool) -> bool {
        let ids = self.selected_surfaces();
        if self.show_mode || ids.is_empty() {
            return false;
        }
        let label = format!(
            "{} {surfaces}",
            if visible { "Show" } else { "Hide" },
            surfaces = count(ids.len(), "surface")
        );
        self.edit_named(label, |p| {
            for id in &ids {
                if let Some(s) = p.surface_mut(id) {
                    s.visible = visible;
                }
            }
        })
    }

    /// Sets locked state on every selected surface in one undo step.
    pub fn set_selected_locked(&mut self, locked: bool) -> bool {
        let ids = self.selected_surfaces();
        if self.show_mode || ids.is_empty() {
            return false;
        }
        let label = format!(
            "{} {surfaces}",
            if locked { "Lock" } else { "Unlock" },
            surfaces = count(ids.len(), "surface")
        );
        self.edit_named(label, |p| {
            for id in &ids {
                if let Some(s) = p.surface_mut(id) {
                    s.locked = locked;
                }
            }
        })
    }

    /// Sets opacity on every selected surface in one undo step.
    pub fn set_selected_opacity(&mut self, opacity: f64) -> bool {
        let ids = self.selected_surfaces();
        if self.show_mode || ids.is_empty() {
            return false;
        }
        let clamped = opacity.clamp(0.0, 1.0);
        self.edit_named(
            format!(
                "Set opacity on {surfaces}",
                surfaces = count(ids.len(), "surface")
            ),
            |p| {
                for id in &ids {
                    if let Some(s) = p.surface_mut(id) {
                        s.opacity = clamped;
                    }
                }
            },
        )
    }

    /// Inserts a mask polygon vertex at `uv` directly after `after_vertex` in one undo step.
    pub fn insert_mask_vertex(
        &mut self,
        surface_id: &str,
        mask_idx: usize,
        after_vertex: usize,
        uv: Vec2,
    ) -> Option<usize> {
        if self.show_mode {
            return None;
        }
        let mut masks = self.project.surface(surface_id)?.masks.clone();
        let mask = masks.get_mut(mask_idx)?;
        let insert_at = (after_vertex + 1).min(mask.points.len());
        mask.points.insert(
            insert_at,
            Vec2::new(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0)),
        );
        if !self.set_masks(surface_id, masks) {
            return None;
        }
        self.commit();
        Some(insert_at)
    }

    /// Removes `vertex_idx` from a surface mask polygon if at least 4 vertices remain (1 undo step).
    pub fn delete_mask_vertex(
        &mut self,
        surface_id: &str,
        mask_idx: usize,
        vertex_idx: usize,
    ) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(mut masks) = self.project.surface(surface_id).map(|s| s.masks.clone()) else {
            return false;
        };
        let Some(mask) = masks.get_mut(mask_idx) else {
            return false;
        };
        if mask.points.len() <= 3 {
            self.status =
                "A cut-out needs three points. To remove the whole cut-out, select it and press Delete."
                    .into();
            return false;
        }
        if vertex_idx >= mask.points.len() {
            return false;
        }
        mask.points.remove(vertex_idx);
        let ok = self.set_masks(surface_id, masks);
        self.commit();
        ok
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn toggle_range_and_select_all_handle_primary_promotion_and_hidden_skip() {
        let mut ed = Editor::new(demo_project(), None);
        ed.add_surface("right").unwrap();
        let top = ed
            .project
            .surfaces_for_output("right")
            .last()
            .unwrap()
            .id
            .clone();

        // Hide wall-right; Ctrl+A skips hidden surface.
        ed.edit(|p| p.surface_mut("wall-right").unwrap().visible = false);
        ed.select_all_on_output("right");
        assert_eq!(ed.selection_set().ids(), &[top.clone(), "logo".to_string()]);

        // Ctrl+click toggles off primary and promotes logo.
        ed.toggle_surface_selection(&top);
        assert_eq!(ed.selection_set().primary(), Some("logo"));
        assert_eq!(ed.selection_set().len(), 1);

        // Shift+click range selects contiguous span on output.
        ed.select_surface_range("right", "wall-right");
        assert_eq!(
            ed.selection_set().ids(),
            &["wall-right".to_string(), "logo".to_string()]
        );
    }

    #[test]
    fn multi_surface_translate_align_duplicate_and_mask_vertex_undo_cleanly() {
        let mut ed = Editor::new(demo_project(), None);
        ed.select_surface("wall-right", false);
        ed.select_surface("logo", true);

        let before_undo = ed.history.undo_len();
        assert!(ed.translate_selected_surfaces(Vec2::new(0.05, 0.0)));
        assert!(ed.translate_selected_surfaces(Vec2::new(0.05, 0.0)));
        ed.commit();
        assert_eq!(ed.history.undo_len(), before_undo + 1);
        ed.undo();
        assert_eq!(
            ed.project.surface("logo").unwrap().warp.centre(),
            demo_project().surface("logo").unwrap().warp.centre()
        );

        let copies = ed.duplicate_selected_surfaces();
        assert_eq!(copies.len(), 2);
        assert_eq!(ed.selection_set().len(), 2);
        assert!(ed.align_selected(AlignOp::FlipHorizontal));

        ed.add_mask("logo");
        let mask_idx = ed.project.surface("logo").unwrap().masks.len() - 1;
        assert_eq!(
            ed.project.surface("logo").unwrap().masks[mask_idx]
                .points
                .len(),
            4
        );
        let idx = ed
            .insert_mask_vertex("logo", mask_idx, 1, Vec2::new(0.8, 0.5))
            .unwrap();
        assert_eq!(idx, 2);
        assert_eq!(
            ed.project.surface("logo").unwrap().masks[mask_idx]
                .points
                .len(),
            5
        );
        assert!(ed.delete_mask_vertex("logo", mask_idx, idx));
        assert_eq!(
            ed.project.surface("logo").unwrap().masks[mask_idx]
                .points
                .len(),
            4
        );
        // Never shrink below 3 vertices, and explain why in plain words.
        assert!(ed.delete_mask_vertex("logo", mask_idx, 0));
        assert!(!ed.delete_mask_vertex("logo", mask_idx, 0));
        assert_eq!(
            ed.status,
            "A cut-out needs three points. To remove the whole cut-out, select it and press Delete."
        );
    }
}
