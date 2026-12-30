//! Path sanitization and allowed-directory validation for remote companion avatar commands.

use super::Editor;
use std::path::{Path, PathBuf};

/// Returns a sanitized basename (never a full path) for approval prompts.
pub(super) fn sanitized_basename(raw: &str) -> Option<String> {
    let name = raw
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>();
    let trimmed = name.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// All filesystem paths referenced by an [`lumap_core::companion::AvatarRig`].
pub(super) fn avatar_rig_paths(rig: &lumap_core::companion::AvatarRig) -> Vec<&str> {
    match rig {
        lumap_core::companion::AvatarRig::SpriteSheet(s) => vec![s.path.as_str()],
        lumap_core::companion::AvatarRig::Layered(l) => vec![
            l.base_path.as_str(),
            l.eyes_open_path.as_str(),
            l.eyes_closed_path.as_str(),
            l.mouth_closed_path.as_str(),
            l.mouth_open_path.as_str(),
        ],
    }
}

/// Validates that an avatar path sent by a remote/MCP `OutsideAi` caller resides inside an
/// allowed show, media, or avatar directory (rejecting remote/UNC paths and symlinks).
pub(super) fn validate_remote_avatar_path(editor: &Editor, raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if lumap_sources::local_path::remote(trimmed).is_some() {
        return Err("Refused remote avatar path outside allowed show or media folders.".into());
    }
    let path = Path::new(trimmed);
    let mut allowed: Vec<PathBuf> = Vec::new();
    if let Some(show_path) = editor.path.as_deref() {
        if let Some(parent) = show_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            allowed.push(parent.to_path_buf());
        }
        allowed.push(crate::brought_media::media_dir_for_show(show_path));
    }
    if let Some(room_file) = editor.room_file.as_deref() {
        if let Some(parent) = room_file.parent().filter(|p| !p.as_os_str().is_empty()) {
            allowed.push(parent.to_path_buf());
        }
    }
    if let Some(cfg) =
        crate::settings::settings_path().and_then(|p| p.parent().map(Path::to_path_buf))
    {
        allowed.push(cfg.join("avatars"));
    }
    if let Some(data) = crate::folders::local_data_dir() {
        allowed.push(data.join("lumap").join("avatars"));
    }
    let meta = std::fs::symlink_metadata(path)
        .map_err(|_| "Refused avatar path outside allowed show or media folders.".to_string())?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err("Refused avatar path: must be a regular file, not a symlink.".into());
    }
    let real = std::fs::canonicalize(path)
        .map_err(|_| "Refused avatar path outside allowed show or media folders.".to_string())?;
    let inside = allowed
        .iter()
        .any(|dir| std::fs::canonicalize(dir).is_ok_and(|real_dir| real.starts_with(real_dir)));
    if inside {
        Ok(())
    } else {
        Err("Refused avatar path outside allowed show or media folders.".into())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::companion_command_says;
    use crate::assistant::{AssistantState, PendingApproval};
    use crate::assistant_bus::COMMAND_TOOL;
    use crate::assistant_loop::{ToolCall, ToolPreview};
    use crate::assistant_native::ToolJob;
    use crate::settings::AssistantSettings;
    use crate::state::copilot_card::{YesFrom, NEEDS_YES_AT_COMPUTER};
    use crate::state::Editor;
    use lumap_core::companion::rights::CompanionAsker;
    use lumap_core::companion::CompanionCommand;
    use lumap_core::project::demo_project;
    use std::sync::mpsc::channel;

    fn room() -> Editor {
        let mut e = Editor::new(demo_project(), None);
        e.project.companion.enabled = true;
        e.project.companion.speak_audio = false;
        e
    }

    fn preview(s: &mut AssistantState, e: &mut Editor, call: ToolCall, now: f64) -> ToolPreview {
        let (reply, rx) = channel();
        s.waiting.push_back(ToolJob::Preview { call, reply });
        let _ = s.service_tools(e, &AssistantSettings::default(), now, None);
        rx.recv().unwrap()
    }

    #[test]
    fn non_companion_copilot_run_blocks_away_yes_for_local_ui_command() {
        let mut e = room();
        let mut s = AssistantState::default();
        assert!(!s.companion.active);
        let open = ToolCall {
            id: "c1".into(),
            name: COMMAND_TOOL.into(),
            input: serde_json::json!({ "command": { "cmd": "open_window", "output": "left" } }),
        };
        let card = preview(&mut s, &mut e, open.clone(), 1.0);
        assert!(
            !card.needs_approval
                && card
                    .refused
                    .as_deref()
                    .is_some_and(|r| r.contains("not authorized")),
            "{card:?}"
        );
        s.pending_approval = Some(PendingApproval {
            id: open.id,
            action: open.name,
            summary: "Open left window".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
            pending_needs_computer: true,
        });
        let err = s
            .decide_approval_from(true, false, YesFrom::Away)
            .unwrap_err();
        assert_eq!(err, NEEDS_YES_AT_COMPUTER);
        assert!(s.pending_approval.is_some(), "card stays up for local UI");
        assert_eq!(
            s.decide_approval_from(true, false, YesFrom::Computer),
            Ok(())
        );
    }

    #[test]
    fn companion_command_says_uses_sanitized_basename_and_outside_ai_rejects_arbitrary_avatar_paths(
    ) {
        let says = companion_command_says(&CompanionCommand::SetAvatar(
            r"C:\Users\alice\faces\smile.png".into(),
        ));
        assert!(says.contains("smile.png"), "{says}");
        assert!(!says.contains("alice") && !says.contains("Users"), "{says}");

        let mut e = room();
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("outside.png");
        std::fs::write(&secret, b"png").unwrap();
        let err = e
            .companion_command_as(
                CompanionCommand::SetAvatar(secret.to_string_lossy().into_owned()),
                CompanionAsker::OutsideAi,
                None,
                1.0,
                false,
            )
            .unwrap_err();
        assert!(err.contains("allowed show or media folders"), "{err}");

        let unc_err = e
            .companion_command_as(
                CompanionCommand::SetAvatar(r"\\evil-host\share\face.png".into()),
                CompanionAsker::OutsideAi,
                None,
                2.0,
                false,
            )
            .unwrap_err();
        assert!(
            unc_err.contains("allowed show or media folders"),
            "{unc_err}"
        );
    }
}
