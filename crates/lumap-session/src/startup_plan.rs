//! Pure startup restore planning (`RestorePlan` and `apply_restore_plan`), decoupled from eframe/UI.

use lumap_core::project::Project;
use std::path::{Path, PathBuf};

/// A deterministic restore plan built from a saved show file on disk: which outputs should
/// reopen on their remembered displays, the current local hour for ambient day parts, and the
/// configured room camera to reconnect.
#[derive(Debug, Clone, PartialEq)]
pub struct RestorePlan {
    /// Saved show file path.
    pub show: PathBuf,
    /// Enabled output ids to reopen onto their saved display placements.
    pub outputs: Vec<String>,
    /// Local clock hour (`0.0..24.0`) to restore ambient day-part matching at.
    pub ambient_hour: f64,
    /// Remembered camera device id/name to reconnect when available.
    pub camera: Option<String>,
}

impl RestorePlan {
    /// Computes the restore plan from `project` saved at `path` at local `hour`.
    #[must_use]
    pub fn from_saved(path: &Path, project: &Project, hour: f64) -> Self {
        let outputs = project
            .outputs
            .iter()
            .filter(|o| o.enabled && o.placement.is_some())
            .map(|o| o.id.clone())
            .collect();
        let camera =
            (!project.camera.device.trim().is_empty()).then(|| project.camera.device.clone());
        Self {
            show: path.to_path_buf(),
            outputs,
            ambient_hour: hour.rem_euclid(24.0),
            camera,
        }
    }
}

/// Applies `plan` to an opened [`crate::state::Editor`], reopening its remembered outputs,
/// restoring its ambient hour, and keeping its camera assignment ready to reconnect.
pub fn apply_restore_plan(editor: &mut crate::state::Editor, plan: &RestorePlan) {
    if let Some(cam) = &plan.camera {
        if editor.project.camera.device.trim().is_empty() {
            editor.project.camera.device.clone_from(cam);
        }
    }
    editor.ambient_hour = Some(plan.ambient_hour);
    editor.start_up();
    if !plan.outputs.is_empty() {
        let restored: Vec<String> = plan
            .outputs
            .iter()
            .filter(|id| editor.project.outputs.iter().any(|o| o.id == **id))
            .cloned()
            .collect();
        if !restored.is_empty() {
            editor.open_outputs = restored;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Placement};

    #[test]
    fn restore_plan_reopens_outputs_ambient_and_camera() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("room.lumap.toml");
        let mut proj = demo_project();
        proj.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        proj.camera.device = "Camo Virtual Camera".into();
        proj.save(&path).unwrap();

        let loaded = Project::load(&path).unwrap();
        let plan = RestorePlan::from_saved(&path, &loaded, 21.5);
        assert_eq!(plan.outputs, vec![loaded.outputs[0].id.clone()]);
        assert_eq!(plan.camera.as_deref(), Some("Camo Virtual Camera"));
        assert!((plan.ambient_hour - 21.5).abs() < 1e-9);

        let mut editor = crate::state::Editor::open(&path).unwrap();
        apply_restore_plan(&mut editor, &plan);
        assert_eq!(editor.open_outputs, vec![loaded.outputs[0].id.clone()]);
        assert!(editor.show_mode);
        assert_eq!(editor.ambient_hour, Some(21.5));
    }
}
