//! Hierarchical surface group operations and gapless Z-order management for [`Editor`].

use super::Editor;
use lumap_core::project::SurfaceGroup;

/// Computes the insertion index after removing an item from `from` when targeting `target_pos`.
///
/// Indices are in bottom-to-top draw order (`0` = back, `len - 1` = front):
/// `insert_above = true` targets the slot directly above `target_pos` (`target_pos + 1`),
/// while `insert_above = false` targets directly below `target_pos`.
pub fn insert_index_after_removal(from: usize, target_pos: usize, insert_above: bool) -> usize {
    let raw_slot = if insert_above {
        target_pos + 1
    } else {
        target_pos
    };
    if from < raw_slot {
        raw_slot.saturating_sub(1)
    } else {
        raw_slot
    }
}

fn assign_order(p: &mut lumap_core::project::Project, ordered: &[String]) {
    for (z, sid) in ordered.iter().enumerate() {
        if let Some(s) = p.surface_mut(sid) {
            s.z = z as i32;
        }
    }
}

fn sync_surface_group_membership(
    p: &mut lumap_core::project::Project,
    surface_id: &str,
    target_group_id: Option<&str>,
) {
    for g in &mut p.groups {
        g.members.retain(|m| m != surface_id);
    }
    if let Some(gid) = target_group_id {
        if let Some(g) = p.group_mut(gid) {
            if !g.members.iter().any(|m| m == surface_id) {
                g.members.push(surface_id.to_string());
            }
        }
    }
}

/// Ensures every group's member block is contiguous in bottom-to-top `ordered`, anchored at the
/// highest-`z` member of that group.
fn pack_group_contiguous(
    p: &lumap_core::project::Project,
    ordered: &mut Vec<String>,
    group_id: &str,
) {
    let Some(group) = p.group(group_id) else {
        return;
    };
    let members: Vec<String> = ordered
        .iter()
        .filter(|sid| group.members.iter().any(|m| m == *sid))
        .cloned()
        .collect();
    if members.is_empty() {
        return;
    }
    let Some(top_idx) = ordered
        .iter()
        .rposition(|sid| group.members.iter().any(|m| m == sid))
    else {
        return;
    };
    let below_count = ordered[..top_idx]
        .iter()
        .filter(|sid| !group.members.iter().any(|m| m == *sid))
        .count();
    ordered.retain(|sid| !group.members.iter().any(|m| m == sid));
    for (offset, sid) in members.into_iter().enumerate() {
        ordered.insert(below_count + offset, sid);
    }
}

impl Editor {
    /// Moves surface `id` directly above (`insert_above = true`) or below `target_id` on the same
    /// output, keeping `z` gapless and adopting `target_id`'s group membership (1 undo step).
    pub fn reorder_surface_relative(&mut self, id: &str, target_id: &str, insert_above: bool) {
        if self.show_mode || id == target_id || self.refuse_locked(id) {
            return;
        }
        let Some(output) = self.project.surface(id).map(|s| s.output.clone()) else {
            return;
        };
        if self
            .project
            .surface(target_id)
            .is_none_or(|t| t.output != output)
        {
            return;
        }
        let mut ordered: Vec<String> = self
            .project
            .surfaces_for_output(&output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let (Some(from), Some(target_pos)) = (
            ordered.iter().position(|s| s == id),
            ordered.iter().position(|s| s == target_id),
        ) else {
            return;
        };
        let dst = insert_index_after_removal(from, target_pos, insert_above)
            .min(ordered.len().saturating_sub(1));
        let target_group = self
            .project
            .group_of_surface(target_id)
            .map(|g| g.id.clone());
        let same_group = self.project.group_of_surface(id).map(|g| g.id.clone()) == target_group;
        if from == dst && same_group {
            return;
        }
        let moved = ordered.remove(from);
        ordered.insert(dst, moved);
        let sid = id.to_string();
        self.edit_named(format!("Reorder {id}"), |p| {
            assign_order(p, &ordered);
            sync_surface_group_membership(p, &sid, target_group.as_deref());
            p.normalize_surface_order(&output);
        });
    }

    /// Moves `id` to the very bottom (`z = 0`) of its output and removes it from any group (1 undo step).
    pub fn move_surface_to_bottom_ungrouped(&mut self, id: &str) {
        if self.show_mode || self.refuse_locked(id) {
            return;
        }
        let Some(output) = self.project.surface(id).map(|s| s.output.clone()) else {
            return;
        };
        let mut ordered: Vec<String> = self
            .project
            .surfaces_for_output(&output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let Some(from) = ordered.iter().position(|s| s == id) else {
            return;
        };
        let in_group = self.project.group_of_surface(id).is_some();
        if from == 0 && !in_group {
            return;
        }
        let moved = ordered.remove(from);
        ordered.insert(0, moved);
        let sid = id.to_string();
        self.edit_named(format!("Send {id} to back"), |p| {
            assign_order(p, &ordered);
            sync_surface_group_membership(p, &sid, None);
            p.normalize_surface_order(&output);
        });
    }

    /// Creates a persistent [`SurfaceGroup`] on `output` containing `surface_ids` (1 undo step).
    pub fn create_group(
        &mut self,
        output: &str,
        name: &str,
        surface_ids: &[String],
    ) -> Option<String> {
        if self.show_mode || self.project.output(output).is_none() {
            return None;
        }
        let mut ordered: Vec<String> = self
            .project
            .surfaces_for_output(output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let members: Vec<String> = ordered
            .iter()
            .filter(|sid| surface_ids.iter().any(|wanted| wanted == *sid))
            .cloned()
            .collect();
        let clean_name = if name.trim().is_empty() {
            "Group"
        } else {
            name.trim()
        };
        let gid = self.project.fresh_group_id(clean_name);
        let visible = if members.is_empty() {
            true
        } else {
            members
                .iter()
                .any(|mid| self.project.surface(mid).is_some_and(|s| s.visible))
        };
        let locked = !members.is_empty()
            && members
                .iter()
                .all(|mid| self.project.surface(mid).is_some_and(|s| s.locked));
        let group = SurfaceGroup {
            id: gid.clone(),
            name: clean_name.to_string(),
            output: output.to_string(),
            visible,
            locked,
            collapsed: false,
            members: members.clone(),
        };
        let out_owned = output.to_string();
        let gid_owned = gid.clone();
        self.edit_named(format!("Create group {clean_name}"), |p| {
            for existing in &mut p.groups {
                existing.members.retain(|m| !members.iter().any(|x| x == m));
            }
            p.groups.push(group);
            pack_group_contiguous(p, &mut ordered, &gid_owned);
            assign_order(p, &ordered);
            p.normalize_surface_order(&out_owned);
        });
        Some(gid)
    }

    /// Removes `group_id` while leaving all member surfaces in place (1 undo step).
    pub fn ungroup(&mut self, group_id: &str) -> bool {
        if self.show_mode || self.project.group(group_id).is_none() {
            return false;
        }
        let gid = group_id.to_string();
        self.edit_named(format!("Ungroup {group_id}"), |p| {
            p.groups.retain(|g| g.id != gid);
        })
    }

    /// Renames `group_id` (1 undo step).
    pub fn rename_group(&mut self, group_id: &str, name: &str) -> bool {
        let trimmed = name.trim();
        if self.show_mode || trimmed.is_empty() {
            return false;
        }
        let Some(existing) = self.project.group(group_id) else {
            return false;
        };
        if existing.name == trimmed {
            return true;
        }
        let gid = group_id.to_string();
        let new_name = trimmed.to_string();
        self.edit_named(format!("Rename group {trimmed}"), |p| {
            if let Some(g) = p.group_mut(&gid) {
                g.name = new_name;
            }
        })
    }

    /// Sets visibility on a group and all its member surfaces in 1 undo step.
    pub fn set_group_visible(&mut self, group_id: &str, visible: bool) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(group) = self.project.group(group_id).cloned() else {
            return false;
        };
        let label = format!(
            "{} group {}",
            if visible { "Show" } else { "Hide" },
            group.name
        );
        let gid = group_id.to_string();
        self.edit_named(label, |p| {
            if let Some(g) = p.group_mut(&gid) {
                g.visible = visible;
                let members = g.members.clone();
                for mid in members {
                    if let Some(s) = p.surface_mut(&mid) {
                        s.visible = visible;
                    }
                }
            }
        })
    }

    /// Locks or unlocks a group and all its member surfaces in 1 undo step.
    pub fn set_group_locked(&mut self, group_id: &str, locked: bool) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(group) = self.project.group(group_id).cloned() else {
            return false;
        };
        let label = format!(
            "{} group {}",
            if locked { "Lock" } else { "Unlock" },
            group.name
        );
        let gid = group_id.to_string();
        self.edit_named(label, |p| {
            if let Some(g) = p.group_mut(&gid) {
                g.locked = locked;
                let members = g.members.clone();
                for mid in members {
                    if let Some(s) = p.surface_mut(&mid) {
                        s.locked = locked;
                    }
                }
            }
        })
    }

    /// Toggles collapsed view state of `group_id` without pushing an undo step.
    pub fn toggle_group_collapsed(&mut self, group_id: &str) {
        if let Some(g) = self.project.group_mut(group_id) {
            g.collapsed = !g.collapsed;
        }
    }

    /// Moves `surface_id` into `group_id` (or removes it from all groups when `None`) in 1 undo step.
    pub fn set_surface_group(&mut self, surface_id: &str, group_id: Option<&str>) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(surface) = self.project.surface(surface_id) else {
            return false;
        };
        let output = surface.output.clone();
        if let Some(gid) = group_id {
            if self.project.group(gid).is_none_or(|g| g.output != output) {
                return false;
            }
            // Joining a group moves it to the layers of the others.
            if self.refuse_locked(surface_id) {
                return false;
            }
        }
        let mut ordered: Vec<String> = self
            .project
            .surfaces_for_output(&output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let sid = surface_id.to_string();
        let gid_owned = group_id.map(ToString::to_string);
        self.edit_named(format!("Group {surface_id}"), |p| {
            sync_surface_group_membership(p, &sid, gid_owned.as_deref());
            if let Some(gid) = &gid_owned {
                pack_group_contiguous(p, &mut ordered, gid);
                assign_order(p, &ordered);
                p.normalize_surface_order(&output);
            }
        })
    }

    /// Shifts a group's contiguous member block by `delta` steps in draw order (1 undo step).
    pub fn move_group(&mut self, group_id: &str, delta: i32) -> bool {
        if self.show_mode || delta == 0 {
            return false;
        }
        let Some(group) = self.project.group(group_id).cloned() else {
            return false;
        };
        if self.refuse_locked_among(&group.members) {
            return false;
        }
        let ordered: Vec<String> = self
            .project
            .surfaces_for_output(&group.output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let members: Vec<String> = ordered
            .iter()
            .filter(|sid| group.members.iter().any(|m| m == *sid))
            .cloned()
            .collect();
        if members.is_empty() {
            return false;
        }
        let others: Vec<String> = ordered
            .iter()
            .filter(|sid| !group.members.iter().any(|m| m == *sid))
            .cloned()
            .collect();
        if others.is_empty() {
            return false;
        }
        let first_idx = ordered
            .iter()
            .position(|sid| group.members.iter().any(|m| m == sid))
            .unwrap_or(0);
        let others_below = ordered[..first_idx]
            .iter()
            .filter(|sid| !group.members.iter().any(|m| m == *sid))
            .count();
        let target_slot = (others_below as i32 + delta).clamp(0, others.len() as i32) as usize;
        if target_slot == others_below {
            return false;
        }
        let mut combined = others;
        for (offset, mid) in members.into_iter().enumerate() {
            combined.insert(target_slot + offset, mid);
        }
        let output = group.output;
        self.edit_named(format!("Reorder group {}", group.name), |p| {
            assign_order(p, &combined);
            p.normalize_surface_order(&output);
        })
    }

    /// Sends a group's contiguous member block to the very front or back of its output (1 undo step).
    pub fn send_group(&mut self, group_id: &str, to_front: bool) -> bool {
        let delta = self.project.surfaces.len() as i32;
        self.move_group(group_id, if to_front { delta } else { -delta })
    }

    /// Reorders `group_id`'s contiguous block directly above or below `target_surface_id` (1 undo step).
    pub fn reorder_group_relative(
        &mut self,
        group_id: &str,
        target_surface_id: &str,
        insert_above: bool,
    ) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(group) = self.project.group(group_id).cloned() else {
            return false;
        };
        if self.refuse_locked_among(&group.members) {
            return false;
        }
        if group.members.iter().any(|m| m == target_surface_id)
            || self
                .project
                .surface(target_surface_id)
                .is_none_or(|s| s.output != group.output)
        {
            return false;
        }
        let ordered: Vec<String> = self
            .project
            .surfaces_for_output(&group.output)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let members: Vec<String> = ordered
            .iter()
            .filter(|sid| group.members.iter().any(|m| m == *sid))
            .cloned()
            .collect();
        if members.is_empty() {
            return false;
        }
        let mut others: Vec<String> = ordered
            .iter()
            .filter(|sid| !group.members.iter().any(|m| m == *sid))
            .cloned()
            .collect();
        let Some(target_pos) = others.iter().position(|s| s == target_surface_id) else {
            return false;
        };
        let slot = if insert_above {
            target_pos + 1
        } else {
            target_pos
        };
        for (offset, mid) in members.into_iter().enumerate() {
            others.insert(slot + offset, mid);
        }
        let output = group.output;
        self.edit_named(format!("Reorder group {}", group.name), |p| {
            assign_order(p, &others);
            p.normalize_surface_order(&output);
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn insert_index_after_removal_handles_upward_and_downward_drops() {
        assert_eq!(insert_index_after_removal(1, 0, false), 0);
        assert_eq!(insert_index_after_removal(1, 0, true), 1);
        assert_eq!(insert_index_after_removal(0, 1, true), 1);
        assert_eq!(insert_index_after_removal(0, 1, false), 0);
        assert_eq!(insert_index_after_removal(2, 0, true), 1);
        assert_eq!(insert_index_after_removal(0, 2, false), 1);
    }

    #[test]
    fn group_create_hide_lock_reorder_ungroup_use_single_undo_steps() {
        let mut ed = Editor::new(demo_project(), None);
        ed.add_surface("right").unwrap();
        let extra = ed
            .project
            .surfaces_for_output("right")
            .last()
            .unwrap()
            .id
            .clone();

        let gid = ed
            .create_group("right", "Foreground", &["logo".into(), extra.clone()])
            .unwrap();
        assert!(ed.set_group_visible(&gid, false));
        assert!(!ed.project.surface("logo").unwrap().visible);
        assert!(!ed.project.surface(&extra).unwrap().visible);
        ed.undo();
        assert!(ed.project.surface("logo").unwrap().visible);
        assert!(ed.project.surface(&extra).unwrap().visible);

        assert!(ed.set_group_locked(&gid, true));
        assert!(ed.project.surface("logo").unwrap().locked);
        assert!(ed.project.surface(&extra).unwrap().locked);
        ed.undo();
        assert!(!ed.project.surface("logo").unwrap().locked);
        assert!(!ed.project.surface(&extra).unwrap().locked);

        assert!(ed.send_group(&gid, false));
        let zs: Vec<(String, i32)> = ed
            .project
            .surfaces_for_output("right")
            .into_iter()
            .map(|s| (s.id.clone(), s.z))
            .collect();
        assert_eq!(zs.last().unwrap().0, "wall-right");
        assert_eq!(zs.last().unwrap().1, 2);
        ed.undo();

        assert!(ed.ungroup(&gid));
        assert!(ed.project.group(&gid).is_none());
        assert!(ed.project.surface("logo").is_some());
    }

    #[test]
    fn downward_relative_reorder_moves_top_surface_to_bottom() {
        let mut ed = Editor::new(demo_project(), None);
        ed.reorder_surface_relative("logo", "wall-right", false);
        assert_eq!(ed.project.surface("logo").unwrap().z, 0);
        assert_eq!(ed.project.surface("wall-right").unwrap().z, 1);
    }
}
