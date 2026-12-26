//! Persistent hierarchical surface groups and gapless draw-order helpers for [`Project`].

use super::{default_true, is_valid_id, Project, ProjectError};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Whether a parent wall stays dark or fills back in when a linked child surface is hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutWhenHidden {
    /// Keep the cutout dark (default for objects standing in front of the wall).
    #[default]
    StayDark,
    /// Remove the cutout so the wall fills back in (default for flat panels on the wall).
    FillWall,
}

/// Records that a parent surface has an automatic cutout linked to `child`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutEntry {
    /// Surface id whose outline defines the cutout hole.
    pub child: String,
    /// What happens to the parent's cutout when `child` is hidden.
    #[serde(default)]
    pub when_hidden: CutWhenHidden,
}

/// Key inside `Project::extra` storing parent-to-child cutout links without bumping
/// `SCHEMA_VERSION` or breaking existing `Surface` struct literals.
pub const CUT_BY_EXTRA_KEY: &str = "cut_by";

/// A named collapsible folder grouping surfaces on one projector output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceGroup {
    /// Unique identifier matching `[A-Za-z0-9_-]+`.
    pub id: String,
    /// Human-readable group name shown in the Scene Outliner.
    #[serde(default)]
    pub name: String,
    /// Output projector id this group belongs to.
    pub output: String,
    /// Group-level visibility toggle (synced with members when toggled in Outliner).
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Group-level lock toggle (synced with members when toggled in Outliner).
    #[serde(default)]
    pub locked: bool,
    /// Whether this group is collapsed in the Scene Outliner.
    #[serde(default)]
    pub collapsed: bool,
    /// Surface ids contained in this group.
    #[serde(default)]
    pub members: Vec<String>,
}

impl Project {
    /// Finds a surface group by id.
    pub fn group(&self, id: &str) -> Option<&SurfaceGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Finds a surface group mutably by id.
    pub fn group_mut(&mut self, id: &str) -> Option<&mut SurfaceGroup> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// Returns the group containing `surface_id`, if any.
    pub fn group_of_surface(&self, surface_id: &str) -> Option<&SurfaceGroup> {
        self.groups
            .iter()
            .find(|g| g.members.iter().any(|m| m == surface_id))
    }

    /// Validates `raw` and returns a unique group id derived from `prefix`.
    pub fn fresh_group_id(&self, prefix: &str) -> String {
        let base: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let base = if base.is_empty() {
            "group".to_string()
        } else {
            base
        };
        let taken = |id: &str| self.id_in_use(id) || self.groups.iter().any(|g| g.id == id);
        if !taken(&base) {
            return base;
        }
        let limit =
            self.sources.len() + self.outputs.len() + self.surfaces.len() + self.groups.len() + 4;
        (2..limit)
            .map(|n| format!("{base}-{n}"))
            .find(|id| !taken(id))
            .unwrap_or(base)
    }

    /// Validates a group name or id target.
    pub fn validate_group_id(id: &str) -> Result<(), ProjectError> {
        if !is_valid_id(id) {
            return Err(ProjectError::Parse(format!(
                "group id {id:?} must match [A-Za-z0-9_-]+"
            )));
        }
        Ok(())
    }

    /// Next highest integer `z` for appending a new top surface onto `output`.
    pub fn next_z_for_output(&self, output: &str) -> i32 {
        self.surfaces_for_output(output)
            .last()
            .map_or(0, |s| s.z.saturating_add(1))
    }

    /// Stably assigns gapless `0, 1, ..., n - 1` draw orders to all surfaces on `output`.
    pub fn normalize_surface_order(&mut self, output: &str) {
        let mut indices: Vec<(usize, i32)> = self
            .surfaces
            .iter()
            .enumerate()
            .filter(|(_, s)| s.output == output)
            .map(|(idx, s)| (idx, s.z))
            .collect();
        indices.sort_by_key(|&(idx, z)| (z, idx));
        for (z, (idx, _)) in indices.into_iter().enumerate() {
            self.surfaces[idx].z = z as i32;
        }
    }

    /// Drops groups whose output no longer exists and prunes stale/duplicate member ids.
    pub fn prune_groups(&mut self) {
        let mut assigned = HashSet::new();
        let mut valid_groups = Vec::with_capacity(self.groups.len());
        for mut g in std::mem::take(&mut self.groups) {
            if self.output(&g.output).is_none() {
                continue;
            }
            let output = g.output.clone();
            g.members.retain(|mid| {
                let valid = self.surface(mid).is_some_and(|s| s.output == output);
                valid && assigned.insert(mid.clone())
            });
            valid_groups.push(g);
        }
        self.groups = valid_groups;
    }

    /// Returns the linked child cutouts recorded for `parent`.
    #[must_use]
    pub fn cut_by_of(&self, parent: &str) -> Vec<CutEntry> {
        let Some(toml::Value::Table(tbl)) = self.extra.get(CUT_BY_EXTRA_KEY) else {
            return Vec::new();
        };
        let Some(val) = tbl.get(parent) else {
            return Vec::new();
        };
        val.clone().try_into().unwrap_or_default()
    }

    /// Replaces the linked child cutouts recorded for `parent` (removes the key when empty).
    pub fn set_cut_by(&mut self, parent: &str, entries: Vec<CutEntry>) {
        if entries.is_empty() {
            if let Some(toml::Value::Table(tbl)) = self.extra.get_mut(CUT_BY_EXTRA_KEY) {
                tbl.remove(parent);
                if tbl.is_empty() {
                    self.extra.remove(CUT_BY_EXTRA_KEY);
                }
            }
            return;
        }
        let Ok(val) = toml::Value::try_from(entries) else {
            return;
        };
        let entry = self
            .extra
            .entry(CUT_BY_EXTRA_KEY.to_string())
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        if let toml::Value::Table(tbl) = entry {
            tbl.insert(parent.to_string(), val);
        }
    }

    /// Records `entry` under `parent`, replacing any existing link for the same child id.
    pub fn add_cut_by(&mut self, parent: &str, entry: CutEntry) {
        let mut entries = self.cut_by_of(parent);
        entries.retain(|e| e.child != entry.child);
        entries.push(entry);
        self.set_cut_by(parent, entries);
    }

    /// Returns every `(parent_id, entries)` cutout link stored in the show.
    #[must_use]
    pub fn all_cut_by(&self) -> Vec<(String, Vec<CutEntry>)> {
        let Some(toml::Value::Table(tbl)) = self.extra.get(CUT_BY_EXTRA_KEY) else {
            return Vec::new();
        };
        tbl.keys()
            .filter_map(|k| {
                let entries = self.cut_by_of(k);
                (!entries.is_empty()).then(|| (k.clone(), entries))
            })
            .collect()
    }

    /// Drops cutout links whose parent or child surface no longer exists.
    pub fn prune_cut_by(&mut self) {
        let existing: HashSet<String> = self.surfaces.iter().map(|s| s.id.clone()).collect();
        for (parent, mut entries) in self.all_cut_by() {
            if !existing.contains(&parent) {
                self.set_cut_by(&parent, Vec::new());
                continue;
            }
            entries.retain(|e| existing.contains(&e.child));
            self.set_cut_by(&parent, entries);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    #[test]
    fn groups_round_trip_and_legacy_toml_without_groups_loads() {
        let mut project = demo_project();
        let legacy_toml = project.to_toml().unwrap();
        assert!(!legacy_toml.contains("[[groups]]"));
        let parsed_legacy = Project::from_toml(&legacy_toml).unwrap();
        assert!(parsed_legacy.groups.is_empty());

        project.groups.push(SurfaceGroup {
            id: "foreground".into(),
            name: "Foreground".into(),
            output: "right".into(),
            visible: true,
            locked: false,
            collapsed: true,
            members: vec!["logo".into()],
        });
        let toml = project.to_toml().unwrap();
        assert!(toml.contains("[[groups]]"));
        let round_tripped = Project::from_toml(&toml).unwrap();
        assert_eq!(round_tripped.groups, project.groups);
    }

    #[test]
    fn cut_by_round_trips_and_legacy_toml_without_cut_by_loads() {
        let mut project = demo_project();
        let legacy_toml = project.to_toml().unwrap();
        assert!(!legacy_toml.contains("[cut_by]"));
        let parsed_legacy = Project::from_toml(&legacy_toml).unwrap();
        assert!(parsed_legacy.all_cut_by().is_empty());

        project.add_cut_by(
            "wall-left",
            CutEntry {
                child: "logo".into(),
                when_hidden: CutWhenHidden::FillWall,
            },
        );
        let toml = project.to_toml().unwrap();
        let round_tripped = Project::from_toml(&toml).unwrap();
        assert_eq!(
            round_tripped.cut_by_of("wall-left"),
            vec![CutEntry {
                child: "logo".into(),
                when_hidden: CutWhenHidden::FillWall,
            }]
        );
        assert_eq!(round_tripped.schema_version, project.schema_version);
    }

    #[test]
    fn duplicate_surface_preserves_gapless_unique_z_even_for_bottom_layer() {
        let mut project = demo_project();
        let copy = project.duplicate_surface("wall-right").unwrap();
        let zs: Vec<(String, i32)> = project
            .surfaces_for_output("right")
            .into_iter()
            .map(|s| (s.id.clone(), s.z))
            .collect();
        assert_eq!(
            zs,
            vec![
                ("wall-right".to_string(), 0),
                (copy, 1),
                ("logo".to_string(), 2),
            ]
        );
    }

    #[test]
    fn rename_surface_and_output_update_groups() {
        let mut project = demo_project();
        project.groups.push(SurfaceGroup {
            id: "fg".into(),
            name: "Foreground".into(),
            output: "right".into(),
            visible: true,
            locked: false,
            collapsed: false,
            members: vec!["logo".into()],
        });
        project.rename_surface("logo", "emblem").unwrap();
        project.rename_output("right", "stage-right").unwrap();
        assert_eq!(project.groups[0].output, "stage-right");
        assert_eq!(project.groups[0].members, vec!["emblem".to_string()]);
    }
}
