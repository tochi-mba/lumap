//! Pure startup restore planning (`RestorePlan` and `apply_restore_plan`), decoupled from eframe/UI.

use lumap_core::project::{CameraRole, Project};
use std::path::{Path, PathBuf};

/// A deterministic restore plan built from a saved show file on disk: which outputs should
/// reopen on their remembered displays, and the configured room camera to reconnect.
#[derive(Debug, Clone, PartialEq)]
pub struct RestorePlan {
    /// Saved show file path.
    pub show: PathBuf,
    /// Enabled output ids to reopen onto their saved display placements.
    pub outputs: Vec<String>,
    /// Remembered camera device id/name to reconnect when available.
    pub camera: Option<String>,
}

impl RestorePlan {
    /// Computes the restore plan from `project` saved at `path`.
    #[must_use]
    pub fn from_saved(path: &Path, project: &Project) -> Self {
        let outputs = project
            .outputs
            .iter()
            .filter(|o| o.enabled && o.placement.is_some())
            .map(|o| o.id.clone())
            .collect();
        let camera = project
            .camera
            .camera_for(CameraRole::Main)
            .filter(|c| !c.trim().is_empty());
        Self {
            show: path.to_path_buf(),
            outputs,
            camera,
        }
    }
}

/// Applies `plan` to an opened [`crate::state::Editor`], reopening its remembered outputs and
/// keeping its camera assignment ready to reconnect. The hour is left to the clock: an hour set
/// here would hold the room in the part of the day the computer started in.
pub fn apply_restore_plan(editor: &mut crate::state::Editor, plan: &RestorePlan) {
    if let Some(cam) = &plan.camera {
        let has_main = editor
            .project
            .camera
            .camera_for(CameraRole::Main)
            .is_some_and(|c| !c.trim().is_empty());
        if !has_main {
            editor.project.camera.choose_main_camera(cam.clone());
        }
    }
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
    fn restore_plan_reopens_outputs_and_camera_and_leaves_the_clock_running() {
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
        let plan = RestorePlan::from_saved(&path, &loaded);
        assert_eq!(plan.outputs, vec![loaded.outputs[0].id.clone()]);
        assert_eq!(plan.camera.as_deref(), Some("Camo Virtual Camera"));

        let mut editor = crate::state::Editor::open(&path).unwrap();
        apply_restore_plan(&mut editor, &plan);
        assert_eq!(editor.open_outputs, vec![loaded.outputs[0].id.clone()]);
        assert!(editor.show_mode);
        assert_eq!(
            (editor.preview_hour, editor.held_hour),
            (None, None),
            "the room's clock must keep running"
        );
    }

    #[test]
    fn restore_plan_uses_main_role_slot_and_prefers_it_over_legacy_device() {
        use lumap_core::project::{CameraKind, CameraSlot, NightVisionMode};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("role-main.lumap.toml");
        let mut proj = demo_project();
        proj.camera.device.clear();
        proj.camera.views.push(CameraSlot {
            id: "wall-main".into(),
            name: "Wall Main".into(),
            kind: CameraKind::Device {
                device: "Role Main Camera".into(),
            },
            role: CameraRole::Main,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: NightVisionMode::default(),
        });
        proj.save(&path).unwrap();

        let loaded = Project::load(&path).unwrap();
        let plan = RestorePlan::from_saved(&path, &loaded);
        assert_eq!(plan.camera.as_deref(), Some("Role Main Camera"));

        let mut editor = crate::state::Editor::open(&path).unwrap();
        apply_restore_plan(&mut editor, &plan);
        assert!(editor.project.camera.device.is_empty());
        assert_eq!(
            editor
                .project
                .camera
                .camera_for(CameraRole::Main)
                .as_deref(),
            Some("Role Main Camera")
        );

        // When both legacy `device` and a `Main` role slot exist, the role slot wins.
        let mut both = loaded;
        both.camera.device = "Legacy Camera".into();
        let both_plan = RestorePlan::from_saved(&path, &both);
        assert_eq!(both_plan.camera.as_deref(), Some("Role Main Camera"));
    }
}
