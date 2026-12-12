//! Room-persistent ambient layer (`ambient-room.toml`) so the room's ambient scene survives
//! opening another show unless the newly opened show defines its own ambient pieces.

use super::Editor;
use lumap_core::project::{Ambient, Project, Source, SourceKind, Surface};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Ambient configuration and referenced surfaces/sources stored at room level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomAmbient {
    /// Ambient toggle, fade/idle timings, and active pieces.
    pub ambient: Ambient,
    /// Surfaces referenced by `ambient.pieces`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<Surface>,
    /// Sources referenced by `ambient.pieces` (plus `RoomView` sub-sources).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
}

impl RoomAmbient {
    /// Captures the room ambient layer from `project` if ambient is enabled or has pieces.
    #[must_use]
    pub fn capture(project: &Project) -> Option<Self> {
        if project.ambient.pieces.is_empty() && !project.ambient.enabled {
            return None;
        }
        let mut surfaces = Vec::new();
        let mut sources = Vec::new();
        for piece in &project.ambient.pieces {
            if let Some(surf) = project.surface(&piece.surface) {
                if !surfaces.iter().any(|s: &Surface| s.id == surf.id) {
                    surfaces.push(surf.clone());
                }
            }
            if let Some(src) = project.source(&piece.source) {
                if !sources.iter().any(|s: &Source| s.id == src.id) {
                    sources.push(src.clone());
                }
                if let SourceKind::RoomView { content } = &src.kind {
                    if let Some(inner) = project.source(content) {
                        if !sources.iter().any(|s: &Source| s.id == inner.id) {
                            sources.push(inner.clone());
                        }
                    }
                }
            }
        }
        Some(Self {
            ambient: project.ambient.clone(),
            surfaces,
            sources,
        })
    }

    /// Merges the room ambient layer onto `project` when `project` has no ambient pieces of its own.
    /// Missing sources and surfaces are appended, remapping surfaces onto the first enabled output
    /// if their previous output id is absent in `project`. Returns `true` if `project` changed.
    pub fn apply_to(&self, project: &mut Project) -> bool {
        if !project.ambient.pieces.is_empty() {
            return false;
        }
        if self.ambient.pieces.is_empty() && !self.ambient.enabled {
            return false;
        }
        project.ambient = self.ambient.clone();
        for src in &self.sources {
            if project.source(&src.id).is_none() {
                project.sources.push(src.clone());
            }
        }
        let fallback_output = project
            .outputs
            .iter()
            .find(|o| o.enabled)
            .or_else(|| project.outputs.first())
            .map(|o| o.id.clone());
        for surf in &self.surfaces {
            if project.surface(&surf.id).is_none() {
                let mut cloned = surf.clone();
                if project.output(&cloned.output).is_none() {
                    if let Some(out) = &fallback_output {
                        cloned.output.clone_from(out);
                    }
                }
                project.surfaces.push(cloned);
            }
        }
        true
    }

    /// Default persistence path beside `settings.toml`.
    #[must_use]
    pub fn default_path() -> PathBuf {
        crate::settings::settings_path()
            .and_then(|p| p.parent().map(|d| d.join("ambient-room.toml")))
            .unwrap_or_else(|| PathBuf::from("ambient-room.toml"))
    }

    /// Serialises this room ambient layer to TOML on disk.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, raw).map_err(|e| e.to_string())
    }

    /// Loads the saved room ambient layer from disk, returning `None` when absent or unreadable.
    #[must_use]
    pub fn load_from_path(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        toml::from_str(&raw).ok()
    }
}

impl Editor {
    /// Carries the previous editor's room ambient scene onto a newly opened show if the opened show
    /// defines no ambient pieces of its own.
    pub fn preserve_room_ambient_from(&mut self, previous: &Self) {
        let Some(room) = RoomAmbient::capture(&previous.project) else {
            return;
        };
        if room.apply_to(&mut self.project) {
            self.reload_sources();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::state::ambient::{Content, Put};
    use lumap_core::project::{demo_project, ClockFace};

    fn put_clock(surface: &str, id: &str) -> Put {
        Put {
            id: id.into(),
            surface: surface.into(),
            content: Content::Kind(SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: Some(0.9),
            blend: None,
            hours: None,
            sound: None,
        }
    }

    #[test]
    fn ambient_scene_survives_opening_another_show() {
        let mut prev_proj = demo_project();
        let mut door_surf = prev_proj.surfaces[0].clone();
        door_surf.id = "door-frame".into();
        prev_proj.surfaces.push(door_surf);

        let mut prev = Editor::new(prev_proj, None);
        prev.edit(|p| p.ambient.enabled = true);
        prev.ambient_put(put_clock("door-frame", "hall-piece"))
            .unwrap();

        let mut next_proj = Project::default();
        let mut out = demo_project().outputs[0].clone();
        out.id = "main-proj".into();
        out.enabled = true;
        next_proj.outputs.push(out);

        let mut next = Editor::new(next_proj, None);
        next.preserve_room_ambient_from(&prev);

        assert!(next.project.ambient.enabled);
        assert_eq!(next.project.ambient.pieces.len(), 1);
        assert_eq!(next.project.ambient.pieces[0].id, "hall-piece");
        let src_id = &next.project.ambient.pieces[0].source;
        assert!(next.project.source(src_id).is_some());
        let carried_surf = next.project.surface("door-frame").unwrap();
        assert_eq!(carried_surf.output, "main-proj");
    }

    #[test]
    fn room_ambient_round_trips_through_toml_file() {
        let p = demo_project();
        let mut e = Editor::new(p, None);
        e.edit(|proj| proj.ambient.enabled = true);
        let target = e.project.surfaces[0].id.clone();
        e.ambient_put(put_clock(&target, "p1")).unwrap();
        let captured = RoomAmbient::capture(&e.project).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ambient-room.toml");
        captured.save_to_path(&file).unwrap();
        let reloaded = RoomAmbient::load_from_path(&file).unwrap();
        assert_eq!(reloaded, captured);
    }
}
