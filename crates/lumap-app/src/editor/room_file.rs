//! Per-room ambient scene file wiring for the editor.

use super::state::ambient_room::{room_id_for, RoomAmbient};
use super::Editor;
use std::path::{Path, PathBuf};

/// Settings directory holding `settings.toml`, legacy `ambient-room.toml`, and `rooms/<id>/`.
pub(super) fn settings_dir() -> PathBuf {
    RoomAmbient::settings_dir()
}

/// Attaches `editor` to its show's own room file inside `dir/rooms/<id>/ambient-room.toml`,
/// migrating a legacy single `ambient-room.toml` into `default` once without deleting it.
pub(super) fn attach_for_show_in(mut editor: Editor, dir: &Path) -> Editor {
    let room_id = room_id_for(&editor.project);
    editor.use_room_in(dir, &room_id);
    editor
}

/// Attaches `editor` to its show's own room file inside the active settings directory.
pub(super) fn attach_for_show(editor: Editor) -> Editor {
    let dir = settings_dir();
    attach_for_show_in(editor, &dir)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::state::ambient::{Content, Put};
    use crate::editor::state::ambient_room::{
        migrate_legacy_file, read_room_id, write_room_id, DEFAULT_ROOM_ID,
    };
    use lumap_core::project::{demo_project, ClockFace, Project, SourceKind};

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
    fn attach_for_show_uses_default_room_for_legacy_show_and_migrates_once() {
        let tmp = tempfile::tempdir().unwrap();
        let legacy = tmp.path().join("ambient-room.toml");
        let mut seed = Editor::new(demo_project(), None);
        seed.use_room_file(legacy.clone());
        let surf = seed.project.surfaces[0].id.clone();
        seed.ambient_put(put_clock(&surf, "legacy-clock")).unwrap();
        seed.ambient_settings(|a| a.enabled = true);
        let legacy_bytes = std::fs::read(&legacy).unwrap();

        let show = demo_project();
        assert_eq!(read_room_id(&show), None);
        let attached = attach_for_show_in(Editor::new(show, None), tmp.path());
        let default_file = RoomAmbient::room_path_in(tmp.path(), DEFAULT_ROOM_ID);
        assert_eq!(attached.room_file.as_deref(), Some(default_file.as_path()));
        assert_eq!(attached.project.ambient.pieces[0].id, "legacy-clock");
        assert_eq!(std::fs::read(&legacy).unwrap(), legacy_bytes);
        assert_eq!(migrate_legacy_file(tmp.path()).unwrap(), None);
    }

    #[test]
    fn editor_round_trip_bedroom_new_living_room_back_to_bedroom() {
        let tmp = tempfile::tempdir().unwrap();
        let bed_show = tmp.path().join("bedroom.lumap.toml");
        let mut bed_proj = demo_project();
        write_room_id(&mut bed_proj, "bedroom");
        let mut bed = attach_for_show_in(Editor::new(bed_proj, Some(bed_show.clone())), tmp.path());
        let surf = bed.project.surfaces[0].id.clone();
        bed.ambient_put(put_clock(&surf, "bed-clock")).unwrap();
        bed.ambient_settings(|a| a.enabled = true);
        bed.project.save(&bed_show).unwrap();

        let bed_file = RoomAmbient::room_path_in(tmp.path(), "bedroom");
        let bed_room_bytes = std::fs::read(&bed_file).unwrap();
        let bed_show_bytes = std::fs::read(&bed_show).unwrap();

        let mut liv_proj = Project::default();
        write_room_id(&mut liv_proj, "living-room");
        let mut liv = Editor::new(liv_proj, None);
        liv.adopt_services(&mut bed);
        liv.preserve_room_ambient_from(&bed);
        assert!(liv.project.ambient.pieces.is_empty());
        assert_eq!(
            liv.room_file.as_deref(),
            Some(RoomAmbient::room_path_in(tmp.path(), "living-room").as_path())
        );
        liv.edit(|p| {
            p.outputs.push(demo_project().outputs[0].clone());
            p.surfaces.push(demo_project().surfaces[0].clone());
        });
        liv.ambient_put(put_clock(&surf, "sofa-clock")).unwrap();
        liv.ambient_settings(|a| a.enabled = true);
        assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);

        let mut back = Editor::open(&bed_show).unwrap();
        back.adopt_services(&mut liv);
        back.preserve_room_ambient_from(&liv);
        assert_eq!(back.room_file.as_deref(), Some(bed_file.as_path()));
        assert_eq!(back.project.ambient.pieces[0].id, "bed-clock");
        assert!(!back.dirty);
        assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);
        assert_eq!(std::fs::read(&bed_show).unwrap(), bed_show_bytes);
    }
}
